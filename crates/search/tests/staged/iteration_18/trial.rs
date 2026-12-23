#![cfg(test)]
#![expect(
    clippy::indexing_slicing,
    reason = "a missing fixture field or expected test observation fails the check"
)]

use std::{cell::RefCell, collections::BTreeMap};

use rules::{Move, Position};

use crate::{
    CHECKMATE, DepthError, MoveOrderMemory, ScoreOrigin, SearchProgress, SearchValue,
    TranspositionTable, search_played_move, search_position,
};

use super::predecessor_history::{history, matches_staged_position, move_named};
use super::predicate::{CUTOFF, Question, bound, cases};

const NODES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/nodes.tsv"
));
const MATE_TRIALS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/mate-behind-a-null-move.tsv"
));

#[derive(Debug)]
pub(crate) enum Event {
    /// The real reached-position decision, before draw and search gates.
    Reached {
        hash: u64,
        ply: u8,
    },
    /// An entered search, before horizon handling or a probe.
    Interior {
        hash: u64,
        ply: u8,
        remaining: u8,
    },
    /// A reached position taking the trial branch, before any trial search.
    Trial {
        position: Position,
        ply: u8,
        remaining: u8,
        window: (i32, i32),
        evaluation: i32,
        nodes: u64,
        parents: usize,
        drawn: bool,
        probe_ended: bool,
    },
    Enter {
        position: Position,
        ply: u8,
        remaining: u8,
        nodes: u64,
    },
    Leave {
        returned: Option<(i32, ScoreOrigin, u8)>,
        cutoff: Option<(i32, u8)>,
        below_after: bool,
    },
    /// An entered legal node below the hypothesized position, after charging.
    Reply {
        ply: u8,
        nodes: u64,
    },
    /// An entered legal move belonging to the position asked about.
    LegalSearch {
        position: u64,
        ply: u8,
    },
    TableReadScore,
    TableWriteScore,
    HistoryWrite,
    KillerWrite,
    RepetitionAcross,
    /// A successful probe whose provenance is visible even at 0 or ±1.
    ProbeResult {
        hash: u64,
        ply: u8,
        score: i32,
        accepted_as_ordinary: bool,
    },
    /// Actual killer index and decision inputs at an interior move-order site.
    MoveOrder {
        ply: u8,
        killer_index: usize,
        remaining: u8,
        pvs_enabled: bool,
    },
}

thread_local! {
    static EVENTS: RefCell<Option<Vec<Event>>> = const { RefCell::new(None) };
}

pub(crate) fn record(make_event: impl FnOnce() -> Event) {
    EVENTS.with_borrow_mut(|events| {
        if let Some(events) = events {
            events.push(make_event());
        }
    });
}

fn observed<T>(run: impl FnOnce() -> T) -> (T, Vec<Event>) {
    EVENTS.with_borrow_mut(|events| assert!(events.replace(Vec::new()).is_none()));
    let result = run();
    (
        result,
        EVENTS.with_borrow_mut(|events| events.take().unwrap()),
    )
}

#[derive(Debug)]
pub(crate) struct Request<'a> {
    pub(crate) position: &'a Position,
    pub(crate) earlier: &'a [Position],
    pub(crate) last_move: Option<(&'a Position, Move)>,
    pub(crate) ply: u8,
    pub(crate) remaining: u8,
    pub(crate) window: (i32, i32),
    pub(crate) selective: bool,
    pub(crate) below: bool,
    pub(crate) limit: Option<u64>,
}

pub(crate) struct Answer {
    pub(crate) value: Result<SearchValue, DepthError>,
    pub(crate) origin: ScoreOrigin,
    pub(crate) nodes: u64,
    pub(crate) deepest: u8,
    tablebase_hits: u64,
}

fn request<'a>(
    case: &BTreeMap<&str, &str>,
    position: &'a Position,
    earlier: &'a [Position],
    selective: bool,
) -> Request<'a> {
    let (previous, last) = earlier
        .split_last()
        .map_or((&[][..], None), |(before, prior)| {
            let last_word = case["earlier-moves"]
                .split_ascii_whitespace()
                .last()
                .unwrap();
            (prior, Some((before, move_named(before, last_word))))
        });
    let ply = case.get("ply").map_or(1, |word| word.parse().unwrap());
    let beta = bound(case["beta"], ply);
    Request {
        position,
        earlier: previous,
        last_move: last,
        ply,
        remaining: case
            .get("remaining")
            .map_or(5, |word| word.parse().unwrap()),
        window: (
            case.get("alpha").map_or(beta - 1, |word| bound(word, ply)),
            beta,
        ),
        selective,
        below: case.get("below-a-null-move") == Some(&"yes"),
        limit: case.get("node-limit").and_then(|limit| limit.parse().ok()),
    }
}

fn ask(request: &Request<'_>) -> (Answer, Vec<Event>) {
    observe_question(request, None)
}

fn observe_question(
    request: &Request<'_>,
    tables: Option<&tablebase::Tablebase>,
) -> (Answer, Vec<Event>) {
    let (answer, events) = observed(|| search_question(request, tables));
    verify_events(&events, request.selective);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Reached { hash, ply }
        if (*hash, *ply) == (request.position.position_hash(), request.ply))),
        "staged position did not enter the real search decision: {request:?}"
    );
    if !matches!(
        answer.origin,
        ScoreOrigin::DrawByRule | ScoreOrigin::SecondOccurrence
    ) {
        assert!(events.iter().any(|event| matches!(event, Event::Interior { hash, ply, remaining }
            if (*hash, *ply, *remaining) == (request.position.position_hash(), request.ply, request.remaining))),
            "search did not enter at its staged depth: {request:?}");
    }
    (answer, events)
}

fn search_question(request: &Request<'_>, tables: Option<&tablebase::Tablebase>) -> Answer {
    let mut memory = MoveOrderMemory::default();
    memory.killers.resize(
        usize::from(request.ply) + usize::from(request.remaining) + 1,
        crate::move_order::KillerMoves::default(),
    );
    let mut table = TranspositionTable::with_entries(4096);
    let root = request
        .last_move
        .map_or(request.position, |(before, _)| before);
    let mut progress = SearchProgress::new(
        request.earlier,
        root,
        &mut memory.killers,
        &mut memory.history,
        &mut table,
    );
    progress.tablebase = tables
        .map(|tables| crate::syzygy::Probing::new(tables, crate::TablebaseProbing::default()));
    crate::iteration_18_set_state(&mut progress, request.selective, request.below);
    let mut lines = vec![Vec::new(); usize::from(request.remaining)];
    let edge = u64::from(request.last_move.is_some());
    let mut charged = 0;
    let mut before_node = || {
        if request.limit.is_some_and(|limit| charged == limit + edge) {
            return Err(DepthError::Interrupted);
        }
        charged += 1;
        Ok(())
    };
    let mut ask = |position: &Position,
                   progress: &mut SearchProgress<'_>,
                   before: &mut dyn FnMut() -> Result<(), DepthError>| {
        assert_eq!(position.position_hash(), request.position.position_hash());
        search_position(
            position,
            request.ply,
            request.window,
            progress,
            &mut lines,
            &[],
            before,
        )
    };
    let value = if let Some(last_move) = request.last_move {
        search_played_move(last_move, request.ply, &mut progress, &mut before_node, ask)
    } else {
        // The reached-position decision reads history before pushing the
        // current position. The normal constructor pushed the real root.
        progress.earlier.pop();
        crate::iteration_18_reached(
            request.position,
            request.ply,
            &mut progress,
            |position, progress| ask(position, progress, &mut before_node),
        )
    };
    Answer {
        value,
        origin: progress.score_origin,
        nodes: progress.nodes - edge,
        deepest: progress.selective_depth,
        tablebase_hits: progress.tablebase_hits,
    }
}

fn verify_events(events: &[Event], selective: bool) {
    let mut trial = None;
    for event in events {
        match event {
            Event::Trial {
                position,
                ply,
                remaining,
                window,
                evaluation,
                nodes,
                parents,
                drawn,
                probe_ended,
            } => {
                assert!(selective, "exact search took a trial branch");
                let question = Question {
                    position,
                    ply: *ply,
                    remaining: *remaining,
                    alpha: window.0,
                    beta: window.1,
                    evaluation: *evaluation,
                    below: *parents != 0 || trial.is_some(),
                    drawn: *drawn,
                    probe_ended: *probe_ended,
                };
                assert!(
                    question.forbidden().is_empty(),
                    "forbidden trial: {:?}: {event:?}",
                    question.forbidden()
                );
                trial = Some((*ply, *remaining, window.1, *nodes));
            }
            Event::Enter {
                ply,
                remaining,
                nodes,
                ..
            } => {
                let (parent_ply, parent_depth, _, before_nodes) =
                    trial.expect("trial had no eligibility observation");
                assert_eq!(
                    (*ply, *remaining),
                    (parent_ply, parent_depth - 3),
                    "{event:?}"
                );
                assert_eq!(*nodes, before_nodes, "trial consumed a node: {event:?}");
            }
            Event::Leave {
                returned,
                cutoff,
                below_after,
            } => {
                let (_, _, beta, _) = trial.take().expect("unpaired trial return");
                verify_cutoff(beta, *returned, *cutoff, *below_after);
            }
            Event::TableReadScore
            | Event::TableWriteScore
            | Event::HistoryWrite
            | Event::KillerWrite
            | Event::RepetitionAcross
            | Event::ProbeResult { .. }
            | Event::MoveOrder { .. } => verify_effect(event, trial.is_some()),
            Event::Reached { .. }
            | Event::Interior { .. }
            | Event::Reply { .. }
            | Event::LegalSearch { .. } => {}
        }
    }
    assert!(trial.is_none(), "trial did not report how it ended");
}

fn ordinary(score: i32, origin: ScoreOrigin) -> bool {
    score.unsigned_abs() <= 12_751 && origin != ScoreOrigin::Tablebase
}

fn verify_effect(event: &Event, trial: bool) {
    match event {
        Event::TableReadScore
        | Event::TableWriteScore
        | Event::HistoryWrite
        | Event::KillerWrite
        | Event::RepetitionAcross => {
            assert!(!trial, "forbidden effect below the trial: {event:?}");
        }
        Event::MoveOrder {
            ply,
            killer_index,
            remaining,
            pvs_enabled,
        } => {
            assert_eq!(*killer_index, usize::from(*ply), "{event:?}");
            assert_eq!(
                *pvs_enabled,
                u16::from(*ply) + u16::from(*remaining) >= 3,
                "{event:?}"
            );
        }
        Event::ProbeResult {
            score,
            accepted_as_ordinary,
            ..
        } if trial => {
            assert!(
                !accepted_as_ordinary,
                "tablebase result accepted below a trial: {score}"
            );
        }
        Event::Reached { .. }
        | Event::Interior { .. }
        | Event::Trial { .. }
        | Event::Enter { .. }
        | Event::Leave { .. }
        | Event::Reply { .. }
        | Event::LegalSearch { .. }
        | Event::ProbeResult { .. } => {}
    }
}

fn first_trial(events: &[Event], position: &Position, ply: u8) -> bool {
    events.iter().any(|event| {
        matches!(event, Event::Trial {position: seen, ply: at, ..}
        if seen.position_hash() == position.position_hash() && *at == ply)
    })
}

#[test]
fn real_windows_match_frozen_bounds_and_observed_trials() {
    for case in cases(CUTOFF) {
        let position = Position::from_fen(case["fen"]).unwrap();
        let earlier = history(&case, &position);
        for selective in [false, true] {
            let request = request(&case, &position, &earlier, selective);
            if request.ply == 0 {
                check_staged_root(&case, &request);
                continue;
            }
            let (answer, events) = ask(&request);
            check_window(&case, &request, answer, &events);
        }
    }
}

fn check_staged_root(case: &BTreeMap<&str, &str>, request: &Request<'_>) {
    let (result, _) =
        observed_depth_for_moves(request.position, &[], request.remaining, request.selective);
    let crate::Score::Centipawns(score) = result.score else {
        unreachable!("expected the staged root's ordinary score: {case:?}");
    };
    check_bound(case["exact-search"], score, request.window.1);
}

#[test]
fn repetitions_wholly_below_a_trial_still_draw() {
    for case in cases(CUTOFF).filter(|case| case["id"].starts_with("third-occurrence")) {
        let position = Position::from_fen(case["fen"]).unwrap();
        let earlier = history(&case, &position);
        let request = Request {
            below: true,
            ply: u8::try_from(earlier.len()).unwrap(),
            ..request(&case, &position, &earlier, true)
        };
        let (answer, events) = ask(&request);
        assert_eq!(answer.value.unwrap().score, 0);
        assert_eq!(answer.origin, ScoreOrigin::DrawByRule);
        assert!(!first_trial(&events, &position, request.ply));
        check_draw_ends_at_the_reached_position(&case, &request, answer.nodes, &events);
    }
}

fn check_bound(bound: &str, actual: i32, beta: i32) {
    match bound {
        "at least" => assert!(actual >= beta, "{actual} below {beta}"),
        "below" => assert!(actual < beta, "{actual} at least {beta}"),
        literal => assert_eq!(actual, literal.parse().unwrap()),
    }
}

#[test]
fn each_reply_counts_once_and_a_refused_reply_stops_the_trial() {
    for case in cases(NODES) {
        let position = Position::from_fen(case["fen"]).unwrap();
        let request = request(&case, &position, &[], true);
        let (answer, events) = ask(&request);
        assert!(first_trial(&events, &position, request.ply), "{case:?}");
        check_node_answer(&case, &request, &answer);
        if let Ok(value) = &answer.value {
            check_reply_length(&case, *value, &events);
        }
        let entered: Vec<_> = events
            .iter()
            .filter_map(|event| {
                let Event::Reply { ply, nodes } = event else {
                    return None;
                };
                Some((*ply, *nodes))
            })
            .collect();
        assert_eq!(
            entered,
            (1..=answer.nodes)
                .map(|node| (request.ply + 1, node))
                .collect::<Vec<_>>(),
            "{case:?}"
        );
        assert!(
            !events.iter().any(
                |event| matches!(event, Event::LegalSearch { position: hash, ply }
                    if (*hash, *ply) == (request.position.position_hash(), request.ply))
            ),
            "{case:?}"
        );
    }
}

#[test]
fn a_mate_from_a_trial_is_rejected_and_legal_search_continues() {
    let mut seen = std::collections::BTreeSet::new();
    for case in cases(MATE_TRIALS) {
        if !seen.insert(case["id"]) {
            continue;
        }
        let position = Position::from_fen(case["fen"]).unwrap();
        let request = request(&case, &position, &[], true);
        let (answer, events) = ask(&request);
        assert!(first_trial(&events, &position, request.ply), "{case:?}");
        check_mate_return(&case, &request, answer, &events);
    }
}

// Exercise a real probe in the reached-position decision and the same
// real boundary beneath a prior trial. Root ranking would turn off below-root
// probes for these small positions, so this question enters at interior ply 1.
#[test]
fn tablebase_provenance_is_preserved_even_inside_the_ordinary_score_range() {
    const OPTIONS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/syzygy/options/positions.tsv"
    ));
    const SCORES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/syzygy/search/root-scores.tsv"
    ));
    let table_dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/syzygy");
    let tables =
        tablebase::Tablebase::open(&[table_dir.clone(), table_dir.join("cursed-win")]).unwrap();
    let (fen, movement, score) = SCORES
        .lines()
        .find_map(|line| {
            let ["drawn-capture", fen, _, "2", movement @ "d3e5", score, ..] =
                line.split('\t').collect::<Vec<_>>()[..]
            else {
                return None;
            };
            Some((fen, movement, score))
        })
        .unwrap();
    let parent = Position::from_fen(fen).unwrap();
    let child = parent.play(move_named(&parent, movement)).unwrap();
    check_real_probe(
        &child,
        score.strip_prefix("cp ").unwrap().parse().unwrap(),
        &tables,
    );
    check_real_probe(
        &Position::from_fen("8/8/8/4k3/8/8/4P3/4K3 b - - 0 1").unwrap(),
        0,
        &tables,
    );
    for entry in
        cases(OPTIONS).filter(|entry| ["cursed-root", "blessed-root"].contains(&entry["id"]))
    {
        check_real_probe(
            &Position::from_fen(entry["fen"]).unwrap(),
            entry["wdl"].parse().unwrap(),
            &tables,
        );
    }
}

fn check_real_probe(position: &Position, score: i32, tables: &tablebase::Tablebase) {
    let request = Request {
        position,
        earlier: &[],
        last_move: None,
        ply: 1,
        remaining: 3,
        window: (score - 1, score),
        selective: true,
        below: false,
        limit: None,
    };
    check_probe_ends_search(&request, score, tables);
    let below = Request {
        below: true,
        ..request
    };
    let (answer, events) = observe_question(&below, Some(tables));
    assert!(answer.value.is_ok());
    assert_ne!(answer.origin, ScoreOrigin::Tablebase);
    assert_eq!(answer.tablebase_hits, 0);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ProbeResult { .. }))
    );
}

fn check_probe_ends_search(request: &Request<'_>, score: i32, tables: &tablebase::Tablebase) {
    let position = request.position;
    let (answer, events) = observe_question(request, Some(tables));
    assert_eq!(answer.value.unwrap().score, score);
    assert_eq!(answer.origin, ScoreOrigin::Tablebase);
    assert_eq!(answer.tablebase_hits, 1);
    assert!(
        events.iter().any(|event| matches!(event,
            Event::ProbeResult {hash, ply: 1, score: actual, accepted_as_ordinary: false}
            if *hash == position.position_hash() && *actual == score
        )),
        "successful probe was not observed at its real boundary"
    );
    assert!(!first_trial(&events, position, request.ply));
    assert!(!events.iter().any(|event| matches!(event, Event::LegalSearch { position: hash, ply: 1 } if *hash == position.position_hash())));
}

#[test]
fn an_initialized_root_search_reaches_a_selective_trial() {
    const POSITIONS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/perft/perft.epd"
    ));
    for selective in [false, true] {
        let mut attempted = false;
        for fen in POSITIONS
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| line.split_once(';').map(|(fen, _)| fen.trim()))
        {
            let position = Position::from_fen(fen).unwrap();
            let mut memory = MoveOrderMemory::default().with_selective_search(selective);
            let mut table = TranspositionTable::with_entries(4096);
            for depth in 1..=5 {
                let (answer, events) = observed(|| {
                    crate::minimax_variations_with_tablebase(
                        &position,
                        &[],
                        depth,
                        std::num::NonZeroU8::MIN,
                        &mut memory,
                        (&mut table, None),
                        &mut || false,
                    )
                });
                assert!(answer.unwrap().0.is_some());
                verify_events(&events, selective);
                attempted |= events.iter().enumerate().any(|(index, event)| {
                    let Event::Trial {
                        position,
                        ply,
                        remaining,
                        ..
                    } = event
                    else {
                        return false;
                    };
                    let hash = position.position_hash();
                    *ply > 0 && observed_entry(events.iter().take(index), hash, *ply, *remaining)
                });
            }
        }
        assert_eq!(
            attempted, selective,
            "initialized root search never delivered the selective setting to a trial"
        );
    }
}

#[test]
fn both_endgame_sets_reach_real_positions_where_a_trial_is_forbidden() {
    const ROOTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/iteration-18/endgames.tsv"
    ));
    const CONTRASTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/null-move/endgames.tsv"
    ));
    for case in cases(ROOTS).chain(cases(CONTRASTS)) {
        let position = Position::from_fen(case["fen"]).unwrap();
        let exact = finished_endgame_depths(&position, false);
        let selective = finished_endgame_depths(&position, true);
        assert_eq!(exact, selective, "{}: finished depths", case["id"]);
        if let Some(fen) = case.get("reached") {
            let reached = Position::from_fen(fen).unwrap();
            let edge = move_named(&position, case["best-move"]);
            let played = position.play(edge).unwrap();
            assert!(
                matches_staged_position(&played, fen),
                "{}: {}",
                case["id"],
                played.to_fen()
            );
            assert_eq!(
                played.position_hash(),
                reached.position_hash(),
                "{}",
                case["id"]
            );
            let (_, events) = observed_depth_for_moves(&position, &[edge], 5, true);
            assert!(
                reached_at_ply_one(&events, Some(reached.position_hash())),
                "{}: the named reached position was not searched",
                case["id"]
            );
        }
    }
}

fn finished_endgame_depths(position: &Position, selective: bool) -> Vec<crate::FinishedResult> {
    let mut memory = MoveOrderMemory::default().with_selective_search(selective);
    let mut table = TranspositionTable::with_entries(4096);
    let mut finished = Vec::new();
    for depth in 1..=5 {
        let (result, events) = observe_endgame(position, depth, &mut memory, &mut table, selective);
        if position.legal_moves().is_empty() {
            assert!(
                result.variations.is_empty(),
                "a terminal root reported a variation"
            );
            assert_eq!(result.nodes, 0, "a terminal root entered a node");
        } else {
            assert!(
                !result.variations.is_empty(),
                "a legal root did not finish a variation"
            );
            if depth == 5 {
                assert!(reached_at_ply_one(&events, None), "{}", position.to_fen());
            }
        }
        finished.push(result);
    }
    finished
}

fn observed_depth_for_moves(
    position: &Position,
    eligible: &[Move],
    depth: u8,
    selective: bool,
) -> (crate::FinishedResult, Vec<Event>) {
    let mut memory =
        MoveOrderMemory::with_tablebase_probing(crate::TablebaseProbing::default(), eligible)
            .with_selective_search(selective);
    let mut table = TranspositionTable::with_entries(4096);
    observe_endgame(position, depth, &mut memory, &mut table, selective)
}

fn observe_endgame(
    position: &Position,
    depth: u8,
    memory: &mut MoveOrderMemory,
    table: &mut TranspositionTable,
    selective: bool,
) -> (crate::FinishedResult, Vec<Event>) {
    let (answer, events) = observed(|| {
        crate::minimax_variations_with_tablebase(
            position,
            &[],
            depth,
            std::num::NonZeroU8::MIN,
            memory,
            (table, None),
            &mut || false,
        )
    });
    verify_events(&events, selective);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Trial { .. })),
        "{}: unexpected trial from the tested root",
        position.to_fen()
    );
    (
        answer
            .unwrap()
            .0
            .expect("uninterrupted endgame must finish"),
        events,
    )
}

fn reached_at_ply_one(events: &[Event], position: Option<u64>) -> bool {
    events.iter().enumerate().any(|(index, event)| {
        let Event::Interior { hash, ply: 1, remaining: 4 } = event else {
            return false;
        };
        position.is_none_or(|position| position == *hash) && events.iter().take(index)
            .any(|prior| matches!(prior, Event::Reached { hash: reached, ply: 1 } if reached == hash))
    })
}

fn observed_entry<'a>(
    mut events: impl Iterator<Item = &'a Event>,
    hash: u64,
    ply: u8,
    remaining: u8,
) -> bool {
    let reached = events.any(|event| {
        matches!(event, Event::Reached { hash: actual, ply: at }
        if (*actual, *at) == (hash, ply))
    });
    reached
        && events.any(|event| {
            matches!(event, Event::Interior { hash: actual, ply: at, remaining: depth }
        if (*actual, *at, *depth) == (hash, ply, remaining))
        })
}

#[test]
fn killer_and_principal_variation_decisions_use_the_legal_ply_below_a_trial() {
    for (id, enabled) in [
        ("less-3-not-2", false),
        ("no-second-null-move-after-a-reply", true),
    ] {
        let case = cases(CUTOFF).find(|case| case["id"] == id).unwrap();
        let position = Position::from_fen(case["fen"]).unwrap();
        let earlier = history(&case, &position);
        let (_, events) = ask(&request(&case, &position, &earlier, true));
        let start = events
            .iter()
            .position(|event| matches!(event, Event::Enter { .. }))
            .unwrap();
        assert!(events.iter().skip(start + 1).take_while(|event| !matches!(event, Event::Leave { .. }))
            .any(|event| matches!(event, Event::MoveOrder { pvs_enabled, .. } if *pvs_enabled == enabled)),
            "{id}: the actual ordering decision below the trial was not observed");
    }
}

fn verify_cutoff(
    beta: i32,
    returned: Option<(i32, ScoreOrigin, u8)>,
    cutoff: Option<(i32, u8)>,
    below_after: bool,
) {
    assert!(!below_after, "earlier-null-move state survived the trial");
    if let Some((score, plies)) = cutoff {
        assert_eq!(score, beta, "trial cutoff did not clamp to beta");
        let (returned, origin, dependency) = returned.expect("interrupted trial cut off");
        assert!(
            ordinary(returned, origin) && returned >= beta,
            "invalid score or provenance: {returned} {origin:?}"
        );
        assert_eq!(plies, dependency, "trial cutoff changes the D200 length");
    }
}

fn check_window(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    answer: Answer,
    events: &[Event],
) {
    let score = answer.value.unwrap().score;
    check_bound(
        case[if request.selective {
            "selective-search"
        } else {
            "exact-search"
        }],
        score,
        request.window.1,
    );
    let attempted = request.selective && case["null-move"] != "not tried";
    assert_eq!(
        first_trial(events, request.position, request.ply),
        attempted,
        "{case:?}, {events:?}"
    );
    if attempted {
        check_trial_outcome(case, request, events);
    }
    check_cutoff_score(case, request.selective, score, answer.origin);
    if case["forbidden-by"] == "draw-by-rule" {
        check_draw_ends_at_the_reached_position(case, request, answer.nodes, events);
    }
}

fn check_draw_ends_at_the_reached_position(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    nodes: u64,
    events: &[Event],
) {
    assert_eq!(nodes, 0, "rule draw entered more nodes: {case:?}");
    assert!(
        !events.iter().any(|event| matches!(event,
            Event::Interior { hash, ply, .. }
            if (*hash, *ply) == (request.position.position_hash(), request.ply)
        )),
        "rule draw entered search: {case:?}"
    );
}

fn check_node_answer(case: &BTreeMap<&str, &str>, request: &Request<'_>, answer: &Answer) {
    assert_eq!(answer.nodes, case["nodes"].parse().unwrap(), "{case:?}");
    assert_eq!(
        answer.deepest.saturating_sub(request.ply),
        case["deepest-ply"].parse().unwrap(),
        "{case:?}"
    );
    assert_eq!(answer.value.is_ok(), case["finishes"] == "yes", "{case:?}");
    if let Ok(value) = &answer.value {
        assert_eq!(value.score, request.window.1, "{case:?}");
    } else {
        assert!(
            matches!(answer.value, Err(DepthError::Interrupted)),
            "{case:?}"
        );
    }
}

fn check_mate_return(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    answer: Answer,
    events: &[Event],
) {
    let (value, origin, cutoff) = returned_trial_score(events);
    let ending = answer.value.unwrap();
    assert!(
        permitted_trial_return(case["id"], request.ply, value),
        "trial returned {value} outside the staged replies: {case:?}"
    );
    if value >= CHECKMATE - i32::from(u8::MAX) {
        check_rejected_trial_mate(case, request, ending, cutoff, events);
        return;
    }
    assert!(case["comes-back"].contains("ordinary"), "{case:?}");
    assert!(ordinary(value, origin), "{case:?}: {value} {origin:?}");
    assert_eq!(ending.score, request.window.1, "{case:?}");
    assert_eq!(
        cutoff,
        Some((ending.score, ending.plies_before_reset)),
        "{case:?}"
    );
}

fn check_rejected_trial_mate(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    ending: SearchValue,
    cutoff: Option<(i32, u8)>,
    events: &[Event],
) {
    assert!(case["comes-back"].contains("mate"), "{case:?}");
    assert!(cutoff.is_none(), "{case:?}");
    check_legal_continuation(request, events);
    assert!(ending.score < request.window.1, "{case:?}");
}

fn returned_trial_score(events: &[Event]) -> (i32, ScoreOrigin, Option<(i32, u8)>) {
    events
        .iter()
        .find_map(|event| {
            let Event::Leave {
                returned: Some((value, origin, _)),
                cutoff,
                ..
            } = event
            else {
                return None;
            };
            Some((*value, *origin, *cutoff))
        })
        .expect("missing score from the trial")
}

fn permitted_trial_return(id: &str, ply: u8, actual: i32) -> bool {
    cases(MATE_TRIALS).any(|entry| {
        entry["id"] == id && entry["reaches-beta"] == "yes" && bound(entry["score"], ply) == actual
    })
}

#[test]
fn a_mixed_trial_accepts_only_an_independently_staged_return() {
    let case = cases(MATE_TRIALS)
        .find(|entry| entry["comes-back"] == "mate,ordinary")
        .unwrap();
    let score = bound(case["beta"], 1);
    assert!(permitted_trial_return(case["id"], 1, score));
    assert!(!permitted_trial_return(case["id"], 1, score + 1));
}

fn check_trial_outcome(case: &BTreeMap<&str, &str>, request: &Request<'_>, events: &[Event]) {
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Enter {position, ..}
                    if position.to_fen() == case["after-null-move"])),
        "{case:?}"
    );
    let cuts_off = case["null-move"] == "cuts off";
    let first_return = events.iter().find_map(|event| {
        let Event::Leave { cutoff, .. } = event else {
            return None;
        };
        Some(cutoff.is_some())
    });
    assert_eq!(first_return, Some(cuts_off), "{case:?}");
    if !cuts_off {
        check_legal_continuation(request, events);
    }
}

fn check_legal_continuation(request: &Request<'_>, events: &[Event]) {
    let last = events
        .iter()
        .position(|event| matches!(event, Event::Leave { .. }))
        .unwrap();
    assert!(events[last + 1..].iter().any(|event| matches!(event,
                Event::LegalSearch { position: hash, ply } if *hash == request.position.position_hash() && *ply == request.ply)), "real legal search did not continue");
}

fn check_cutoff_score(
    case: &BTreeMap<&str, &str>,
    selective: bool,
    score: i32,
    origin: ScoreOrigin,
) {
    if selective && case["cutoff-score"] != "-" {
        assert_eq!(score, case["cutoff-score"].parse().unwrap(), "{case:?}");
    }
    if case["forbidden-by"] == "draw-by-rule" {
        assert_eq!(score, 0, "{case:?}");
        assert_eq!(origin, ScoreOrigin::DrawByRule, "{case:?}");
    }
}

// Every reply in nodes.tsv ends at once. The D200 length is the maximum
// number of those legal plies before a reset. The hypothetical position
// itself never adds to the length.
fn check_reply_length(case: &BTreeMap<&str, &str>, value: SearchValue, events: &[Event]) {
    let after = Position::from_fen(case["after-null-move"]).unwrap();
    let dependency = u8::from(
        case["replies"] != "0"
            && after
                .legal_moves()
                .iter()
                .any(|reply| after.play(*reply).unwrap().halfmove_clock() != 0),
    );
    assert_eq!(
        value.plies_before_reset, dependency,
        "D200 caller length: {case:?}"
    );
    assert!(
        events.iter().any(|event| matches!(event,
        Event::Leave { cutoff: Some((_, length)), .. } if *length == dependency)),
        "{case:?}"
    );
}

#[test]
fn a_valid_cutoff_event_does_not_excuse_a_wrong_caller_length() {
    for case in cases(NODES)
        .filter(|entry| entry["id"].starts_with("ten-replies") && entry["node-limit"] == "none")
    {
        let score = case["beta"].parse().unwrap();
        let events = [Event::Leave {
            returned: Some((score, ScoreOrigin::Evaluation, 1)),
            cutoff: Some((score, 1)),
            below_after: false,
        }];
        let correct = SearchValue {
            score,
            plies_before_reset: 1,
        };
        check_reply_length(&case, correct, &events);
        let wrong = SearchValue::at_position(score);
        assert!(std::panic::catch_unwind(|| check_reply_length(&case, wrong, &events)).is_err());
    }
}

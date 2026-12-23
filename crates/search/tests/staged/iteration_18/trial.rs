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

use super::predicate::{CUTOFF, Question, bound, cases};

const NODES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/nodes.tsv"
));
const AFTER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/null-move/positions.tsv"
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
        returned: Option<(i32, ScoreOrigin, usize)>,
        cutoff: Option<(i32, usize)>,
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

fn move_named(position: &Position, word: &str) -> Move {
    use rules::{Promotion, Square};
    let (from, rest) = word.split_at_checked(2).unwrap();
    let (to, promotion) = rest.split_at_checked(2).unwrap();
    let promotion = match promotion {
        "" => None,
        "q" => Some(Promotion::Queen),
        "r" => Some(Promotion::Rook),
        "b" => Some(Promotion::Bishop),
        "n" => Some(Promotion::Knight),
        _ => unreachable!("invalid promotion in {word}"),
    };
    position
        .legal_move(
            Square::parse(from).unwrap(),
            Square::parse(to).unwrap(),
            promotion,
        )
        .unwrap_or_else(|| unreachable!("missing legal move {word} at {}", position.to_fen()))
}

fn history(case: &BTreeMap<&str, &str>, position: &Position) -> Vec<Position> {
    let Some(start) = case.get("start").filter(|&&fen| fen != "-") else {
        return Vec::new();
    };
    let mut before = Position::from_fen(start).unwrap();
    let mut earlier = Vec::new();
    for word in case["earlier-moves"].split_ascii_whitespace() {
        let next = before.play(move_named(&before, word)).unwrap();
        earlier.push(before);
        before = next;
    }
    assert_eq!(before.to_fen(), position.to_fen(), "{case:?}");
    earlier
}

fn ask(request: &Request<'_>) -> (Answer, Vec<Event>) {
    let (answer, events) = observed(|| search_question(request));
    verify_events(&events, request.selective);
    assert!(events.iter().any(|event| matches!(event, Event::Reached { hash, ply, remaining }
        if (*hash, *ply, *remaining) == (request.position.position_hash(), request.ply, request.remaining))),
        "staged position did not enter the real search decision: {request:?}");
    (answer, events)
}

fn search_question(request: &Request<'_>) -> Answer {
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
            Event::Leave { returned, cutoff } => {
                let (_, _, beta, _) = trial.take().expect("unpaired trial return");
                verify_cutoff(beta, *returned, *cutoff);
            }
            Event::TableReadScore
            | Event::TableWriteScore
            | Event::HistoryWrite
            | Event::KillerWrite
            | Event::RepetitionAcross
            | Event::ProbeResult { .. }
            | Event::MoveOrder { .. } => verify_effect(event, trial.is_some()),
            Event::Reached { .. } | Event::Reply { .. } | Event::LegalSearch { .. } => {}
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
        } if trial => {
            assert!(
                !accepted_as_ordinary,
                "tablebase result accepted below a trial: {score}"
            );
        }
        Event::Reached { .. }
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
fn after_a_null_move_keeps_the_staged_position_and_fresh_hash() {
    for case in cases(AFTER) {
        let before = Position::from_fen(case["before"]).unwrap();
        let original = before.to_fen();
        let hash = before.position_hash();
        let actual = before.after_null_move();
        assert_eq!(before.to_fen(), original, "{case:?}");
        assert_eq!(before.position_hash(), hash, "{case:?}");
        if case["after"] == "rejected" {
            assert!(actual.is_none(), "{case:?}");
        } else {
            let actual = actual.expect("staged position permits a null move");
            assert_eq!(actual.to_fen(), case["after"], "{case:?}");
            let rebuilt = Position::from_fen(case["after"]).unwrap();
            assert_eq!(actual.position_hash(), rebuilt.position_hash(), "{case:?}");
        }
    }
}

#[test]
fn real_windows_match_frozen_bounds_and_observed_trials() {
    for case in cases(CUTOFF) {
        let position = Position::from_fen(case["fen"]).unwrap();
        let earlier = history(&case, &position);
        for selective in [false, true] {
            let request = request(&case, &position, &earlier, selective);
            let (answer, events) = ask(&request);
            check_window(&case, &request, answer, &events);
        }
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
        if answer.value.is_ok() {
            check_reply_length(&case, &events);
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

// D202 forbids every tablebase result below a null move. D200 keeps the
// result's provenance, including a draw, cursed win and blessed loss.
#[test]
fn tablebase_provenance_is_preserved_even_inside_the_ordinary_score_range() {
    let control = cases(CUTOFF)
        .find(|case| case["id"] == "beta-12751")
        .unwrap();
    let position = Position::from_fen(control["fen"]).unwrap();
    for score in [0, 1, -1] {
        // Call the private probe handoff used by the actual descendant
        // search, supplying a successful probe at the source boundary.
        let outside = crate::iteration_18_probe(&position, false, score);
        assert_eq!(
            outside,
            Some((score, ScoreOrigin::Tablebase)),
            "outside trial, {score}"
        );
        let inside = crate::iteration_18_probe(&position, true, score);
        assert_eq!(inside, None, "probe result from below a trial, {score}");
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
        let mut memory = crate::MoveOrderMemory::default().with_selective_search(true);
        let mut table = crate::TranspositionTable::with_entries(4096);
        let (answer, events) = observed(|| {
            crate::minimax_variations_with_tablebase(
                &position,
                &[],
                4,
                std::num::NonZeroU8::MIN,
                &mut memory,
                (&mut table, None),
                &mut || false,
            )
        });
        assert!(answer.unwrap().0.is_some(), "{case:?}");
        verify_events(&events, true);
        if !position.legal_moves().is_empty() {
            assert!(
                events.iter().any(|event| matches!(
                    event,
                    Event::Reached {
                        ply: 1,
                        remaining: 3,
                        ..
                    }
                )),
                "{case:?}"
            );
        }
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::Trial { .. })),
            "{case:?}"
        );
    }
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
    returned: Option<(i32, ScoreOrigin, usize)>,
    cutoff: Option<(i32, usize)>,
) {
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
    let returned = events
        .iter()
        .find_map(|event| {
            let Event::Leave {
                returned: Some((value, origin, _)),
                cutoff,
            } = event
            else {
                return None;
            };
            Some((*value, *origin, *cutoff))
        })
        .expect("missing score from the trial");
    let (value, origin, cutoff) = returned;
    let ending = answer.value.unwrap().score;
    if value >= CHECKMATE - i32::from(u8::MAX) {
        assert!(case["comes-back"].contains("mate"), "{case:?}");
        assert!(cutoff.is_none(), "{case:?}");
        check_legal_continuation(request, events);
        assert!(ending < request.window.1, "{case:?}");
    } else {
        assert!(
            case["comes-back"].contains("ordinary") && ordinary(value, origin),
            "{case:?}"
        );
        assert_eq!(ending, request.window.1, "{case:?}");
        assert!(cutoff.is_some(), "{case:?}");
    }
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
fn check_reply_length(case: &BTreeMap<&str, &str>, events: &[Event]) {
    let after = Position::from_fen(case["after-null-move"]).unwrap();
    let dependency = usize::from(
        case["replies"] != "0"
            && after
                .legal_moves()
                .iter()
                .any(|reply| after.play(*reply).unwrap().halfmove_clock() != 0),
    );
    assert!(
        events.iter().any(|event| matches!(event,
        Event::Leave { cutoff: Some((_, length)), .. } if *length == dependency)),
        "{case:?}"
    );
}

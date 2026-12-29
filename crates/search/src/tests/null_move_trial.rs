#![cfg(test)]
use std::{cell::RefCell, collections::BTreeMap};

use rules::{Move, Position};

use crate::{
    CHECKMATE, DepthError, MoveOrderMemory, ScoreOrigin, SearchProgress, SearchValue,
    TranspositionTable, search_played_move, search_position,
};

use super::late_move_reduction_receiving::Trace;
use super::observer::{self, TableAccess};
use super::predecessor_history::{history, matches_staged_position, move_named, replay_moves};
use super::predicate::{CUTOFF, Question, RequiredFields, bound, cases};

const NODES: &str = include_str!("../../tests/staged/iteration_20_futility/nodes.tsv");
const FUTILITY_REPLIES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-20/futility-pruning/replies.tsv"
));
const FUTILITY_WINDOWS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-20/futility-pruning/windows.tsv"
));
const MATE_TRIALS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/mate-behind-a-null-move.tsv"
));
const FAILED_TRIALS: &str = include_str!("failed-trial.tsv");
const LEGAL_DEPENDENCY: &str = include_str!("legal-dependency.tsv");
const REPEATED_ACROSS_LONG: &str = include_str!("repeated-across-long.tsv");
const RESTORED_HISTORY: &str = include_str!("restored-history.tsv");

#[derive(Clone, Debug)]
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
        history: Vec<u64>,
    },
    Enter {
        position: Position,
        ply: u8,
        remaining: u8,
        nodes: u64,
        has_previous: bool,
    },
    Leave {
        returned: Option<(i32, ScoreOrigin, u8)>,
        cutoff: Option<(i32, u8)>,
        below_after: bool,
        history: Vec<u64>,
    },
    /// An entered legal node below the hypothesized position, after charging.
    Reply {
        ply: u8,
        nodes: u64,
        movement: Move,
    },
    /// An entered legal move belonging to the position asked about.
    LegalSearch {
        position: u64,
        ply: u8,
    },
    /// The legal result before combining its length with a failed trial's.
    LegalResult {
        position: u64,
        ply: u8,
        score: i32,
        origin: ScoreOrigin,
        length: u8,
    },
    /// A lookup that asks the table for a score, even when it returns none.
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
        killer_index: Option<usize>,
        remaining: u8,
        pvs_enabled: bool,
        narrow: bool,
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

impl<'a> Request<'a> {
    fn direct(position: &'a Position, remaining: u8, window: (i32, i32), selective: bool) -> Self {
        Self {
            position,
            earlier: &[],
            last_move: None,
            ply: 1,
            remaining,
            window,
            selective,
            below: false,
            limit: None,
        }
    }
}

pub(crate) struct Answer {
    pub(crate) value: Result<SearchValue, DepthError>,
    at_position: Option<SearchValue>,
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
            let last_word = case
                .required("earlier-moves")
                .split_ascii_whitespace()
                .last()
                .expect("the staged predecessor must name its last move");
            (prior, Some((before, move_named(before, last_word))))
        });
    let ply = case.number("ply");
    Request {
        position,
        earlier: previous,
        last_move: last,
        ply,
        remaining: case.number("remaining"),
        window: (
            bound(case.required("alpha"), ply),
            bound(case.required("beta"), ply),
        ),
        selective,
        below: case.flag("below-a-null-move"),
        limit: None,
    }
}

fn node_request<'a>(case: &BTreeMap<&str, &str>, position: &'a Position) -> Request<'a> {
    let beta = case.number::<i32>("beta");
    Request {
        limit: (case.required("node-limit") != "none").then(|| case.number("node-limit")),
        ..Request::direct(position, case.number("remaining"), (beta - 1, beta), true)
    }
}

fn direct_window<'a>(
    case: &BTreeMap<&str, &str>,
    position: &'a Position,
    selective: bool,
) -> Request<'a> {
    Request {
        ply: case.number("ply"),
        ..Request::direct(
            position,
            case.number("remaining"),
            (case.number("alpha"), case.number("beta")),
            selective,
        )
    }
}

fn ask(request: &Request<'_>) -> (Answer, Vec<Event>) {
    observe_question(request, None)
}

fn observe_question(
    request: &Request<'_>,
    tables: Option<&tablebase::Tablebase>,
) -> (Answer, Vec<Event>) {
    let mut table = TranspositionTable::with_entries(4096);
    observe_question_in_table(request, tables, &mut table)
}

fn observe_question_in_table(
    request: &Request<'_>,
    tables: Option<&tablebase::Tablebase>,
    table: &mut TranspositionTable,
) -> (Answer, Vec<Event>) {
    observe_question_with_order(request, tables, table, |_| {})
}

fn observe_question_with_order(
    request: &Request<'_>,
    tables: Option<&tablebase::Tablebase>,
    table: &mut TranspositionTable,
    seed_order: impl FnOnce(&mut MoveOrderMemory),
) -> (Answer, Vec<Event>) {
    let (answer, events) = observed(|| search_question(request, tables, table, seed_order));
    verify_events(&events, request.selective, request.below);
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

fn search_question(
    request: &Request<'_>,
    tables: Option<&tablebase::Tablebase>,
    table: &mut TranspositionTable,
    seed_order: impl FnOnce(&mut MoveOrderMemory),
) -> Answer {
    let mut memory = MoveOrderMemory::default();
    memory.killers.resize(
        usize::from(request.ply) + usize::from(request.remaining) + 1,
        crate::move_order::KillerMoves::default(),
    );
    seed_order(&mut memory);
    let root = request
        .last_move
        .map_or(request.position, |(before, _)| before);
    let mut progress = SearchProgress::new(
        request.earlier,
        root,
        &mut memory.killers,
        &mut memory.history,
        table,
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
    let mut at_position = None;
    let mut ask = |position: &Position,
                   progress: &mut SearchProgress<'_>,
                   before: &mut dyn FnMut() -> Result<(), DepthError>| {
        assert_eq!(position.position_hash(), request.position.position_hash());
        assert_eq!(position.halfmove_clock(), request.position.halfmove_clock());
        let result = search_position(
            position,
            request.ply,
            request.window,
            progress,
            &mut lines,
            &memory.principal_variation,
            before,
        );
        at_position = result.as_ref().ok().copied();
        result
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
    if let (Some(_), Some(child)) = (request.last_move, at_position) {
        let caller = *value
            .as_ref()
            .expect("caller failed after a completed search of the played position");
        check_played_return(request.position, child, caller);
    }
    Answer {
        value,
        at_position,
        origin: progress.score_origin,
        nodes: progress.nodes - edge,
        deepest: progress.selective_depth,
        tablebase_hits: progress.tablebase_hits,
    }
}

fn check_played_return(reached: &Position, child: SearchValue, caller: SearchValue) {
    let length = if reached.halfmove_clock() == 0 {
        0
    } else {
        child.plies_before_reset + 1
    };
    assert_eq!(
        caller.score, child.score,
        "the played edge changed the score"
    );
    assert_eq!(
        caller.plies_before_reset,
        length,
        "wrong caller length for the played edge at {}",
        reached.to_fen()
    );
}

struct TrialObservation<'a> {
    position: &'a Position,
    ply: u8,
    remaining: u8,
    beta: i32,
    nodes: u64,
    history: &'a [u64],
    entered: bool,
}

impl TrialObservation<'_> {
    fn verify_return(
        self,
        history: &[u64],
        returned: Option<(i32, ScoreOrigin, u8)>,
        cutoff: Option<(i32, u8)>,
        below_after: bool,
    ) {
        assert!(self.entered, "trial ended without an Enter observation");
        assert_eq!(
            history, self.history,
            "the trial did not restore its caller's history"
        );
        verify_cutoff(self.beta, returned, cutoff, below_after);
    }
}

fn verify_events(events: &[Event], selective: bool, below: bool) {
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
                history,
            } => {
                assert!(selective, "exact search took a trial branch");
                let question = Question {
                    position,
                    ply: *ply,
                    remaining: *remaining,
                    alpha: window.0,
                    beta: window.1,
                    evaluation: *evaluation,
                    below: below || *parents != 0 || trial.is_some(),
                    drawn: *drawn,
                    probe_ended: *probe_ended,
                };
                assert!(
                    question.forbidden().is_empty(),
                    "forbidden trial: {:?}: {event:?}",
                    question.forbidden()
                );
                trial = Some(TrialObservation {
                    position,
                    ply: *ply,
                    remaining: *remaining,
                    beta: window.1,
                    nodes: *nodes,
                    history,
                    entered: false,
                });
            }
            Event::Enter {
                position,
                ply,
                remaining,
                nodes,
                has_previous,
            } => {
                verify_trial_entry(
                    trial
                        .as_mut()
                        .expect("trial had no eligibility observation"),
                    (*ply, *remaining, *nodes),
                    position,
                    *has_previous,
                );
            }
            Event::Reply { .. } => {
                assert!(
                    trial.as_ref().map_or(below, |trial| trial.entered),
                    "trial searched a Reply before its Enter observation"
                );
            }
            Event::Leave {
                returned,
                cutoff,
                below_after,
                history,
            } => {
                trial.take().expect("unpaired trial return").verify_return(
                    history,
                    *returned,
                    *cutoff,
                    *below_after,
                );
            }
            Event::TableReadScore
            | Event::TableWriteScore
            | Event::HistoryWrite
            | Event::KillerWrite
            | Event::RepetitionAcross
            | Event::ProbeResult { .. }
            | Event::MoveOrder { .. } => verify_effect(event, trial.is_some() || below),
            Event::Reached { .. }
            | Event::Interior { .. }
            | Event::LegalSearch { .. }
            | Event::LegalResult { .. } => {}
        }
    }
    assert!(trial.is_none(), "trial did not report how it ended");
}

fn verify_trial_entry(
    trial: &mut TrialObservation<'_>,
    (ply, remaining, nodes): (u8, u8, u64),
    entered_position: &Position,
    has_previous: bool,
) {
    assert!(!trial.entered, "trial has more than one Enter observation");
    assert_eq!((ply, remaining), (trial.ply, trial.remaining - 3));
    assert_eq!(nodes, trial.nodes, "trial consumed a node");
    assert!(!has_previous, "previous variation crossed the trial");
    check_entered_position(trial.position, entered_position);
    trial.entered = true;
}

fn check_entered_position(parent: &Position, entered: &Position) {
    let fen = parent.to_fen();
    let fields: Vec<_> = fen.split_ascii_whitespace().collect();
    let [placement, side, castling, _, halfmove, fullmove] = fields.as_slice() else {
        unreachable!("trial parent has an invalid FEN: {fen}");
    };
    let other = match *side {
        "w" => "b",
        "b" => "w",
        _ => unreachable!("trial parent has an invalid side to move: {fen}"),
    };
    let expected = format!("{placement} {other} {castling} - {halfmove} {fullmove}");
    assert_eq!(
        entered.to_fen(),
        expected,
        "the actual trial position differs from the D202 switch"
    );
    let parsed = Position::from_fen(&expected).expect("the independently switched FEN must parse");
    assert_eq!(
        entered.position_hash(),
        parsed.position_hash(),
        "the actual trial hash differs from the independently switched FEN"
    );
}

fn trial_trace(interrupted: bool) -> [Event; 3] {
    trial_trace_for("control-tried-and-failed", interrupted)
}

fn trial_trace_for(id: &str, interrupted: bool) -> [Event; 3] {
    let case = cases(CUTOFF)
        .find(|case| case.required("id") == id)
        .unwrap();
    let position = Position::from_fen(case.required("fen")).unwrap();
    let after = Position::from_fen(case.required("after-null-move")).unwrap();
    let request = request(&case, &position, &[], true);
    let cuts_off = !interrupted && case.trial_outcome() == Some(true);
    scripted_trial_trace(
        &request,
        after,
        case.number("evaluation"),
        (!interrupted).then(|| case.number("null-move-score")),
        cuts_off,
    )
}

fn scripted_trial_trace(
    request: &Request<'_>,
    after: Position,
    evaluation: i32,
    returned: Option<i32>,
    cuts_off: bool,
) -> [Event; 3] {
    let history = vec![request.position.position_hash()];
    [
        Event::Trial {
            position: *request.position,
            ply: request.ply,
            remaining: request.remaining,
            window: request.window,
            evaluation,
            nodes: 0,
            parents: 0,
            drawn: false,
            probe_ended: false,
            history: history.clone(),
        },
        Event::Enter {
            position: after,
            ply: request.ply,
            remaining: request.remaining - 3,
            nodes: 0,
            has_previous: false,
        },
        Event::Leave {
            returned: returned.map(|score| (score, ScoreOrigin::Evaluation, 0)),
            cutoff: cuts_off.then_some((request.window.1, 0)),
            below_after: false,
            history,
        },
    ]
}

fn scripted_reply(entry: &Event) -> Event {
    let Event::Enter {
        position,
        ply,
        nodes,
        ..
    } = entry
    else {
        unreachable!("missing trial entry");
    };
    Event::Reply {
        movement: position.legal_moves().into_iter().next().unwrap(),
        ply: ply + 1,
        nodes: nodes + 1,
    }
}

fn lone_king_trace(change_clock: bool) -> [Event; 3] {
    let case = cases(LEGAL_DEPENDENCY)
        .find(|case| case.required("id") == "king-alone-to-face")
        .unwrap();
    let position = Position::from_fen(case.required("fen")).unwrap();
    let request = direct_window(&case, &position, true);
    let switched = position.to_fen().replacen(" w ", " b ", 1);
    let fen = if change_clock {
        switched.replace(" 0 1", " 1 1")
    } else {
        switched
    };
    let after = Position::from_fen(&fen).unwrap();
    scripted_trial_trace(&request, after, request.window.1, None, false)
}

#[test]
fn completed_and_interrupted_trials_each_admit_one_entry() {
    for interrupted in [false, true] {
        verify_events(&trial_trace(interrupted), true, false);
        let [trial, entry, leave] = trial_trace(interrupted);
        let reply = scripted_reply(&entry);
        verify_events(&[trial, entry, reply, leave], true, false);
    }
    verify_events(&trial_trace_for("control-deeper", false), true, false);
    verify_events(&lone_king_trace(false), true, false);
}

#[test]
#[should_panic(expected = "trial searched a Reply before its Enter observation")]
fn a_trial_that_searches_a_reply_before_entering_fails() {
    let [trial, entry, leave] = trial_trace(true);
    let reply = scripted_reply(&entry);
    verify_events(&[trial, reply, entry, leave], true, false);
}

#[test]
#[should_panic(expected = "the actual trial position differs from the D202 switch")]
fn a_trial_that_keeps_the_parents_side_to_move_fails() {
    let mut events = lone_king_trace(false);
    let [
        Event::Trial {
            position: parent, ..
        },
        Event::Enter { position, .. },
        _,
    ] = &mut events
    else {
        unreachable!("missing trial parent or entry");
    };
    *position = *parent;
    verify_events(&events, true, false);
}

#[test]
#[should_panic(expected = "the actual trial position differs from the D202 switch")]
fn a_trial_that_alters_the_clock_against_a_lone_king_fails() {
    verify_events(&lone_king_trace(true), true, false);
}

#[test]
#[should_panic(expected = "the trial did not restore its caller's history")]
fn an_interrupted_trial_that_loses_its_caller_history_fails() {
    let mut events = trial_trace(true);
    let [_, _, Event::Leave { history, .. }] = &mut events else {
        unreachable!("missing trial return");
    };
    history.clear();
    verify_events(&events, true, false);
}

#[test]
#[should_panic(expected = "the trial did not restore its caller's history")]
fn a_trial_cutoff_that_leaves_the_switched_position_in_history_fails() {
    let mut events = trial_trace_for("control-deeper", false);
    let [
        _,
        Event::Enter { position, .. },
        Event::Leave { history, .. },
    ] = &mut events
    else {
        unreachable!("missing trial entry or return");
    };
    history.push(position.position_hash());
    verify_events(&events, true, false);
}

#[test]
#[should_panic(expected = "trial ended without an Enter observation")]
fn a_completed_trial_without_entry_fails() {
    let [trial, _, leave] = trial_trace(false);
    verify_events(&[trial, leave], true, false);
}

#[test]
#[should_panic(expected = "trial ended without an Enter observation")]
fn an_interrupted_trial_without_entry_fails() {
    let [trial, _, leave] = trial_trace(true);
    verify_events(&[trial, leave], true, false);
}

#[test]
#[should_panic(expected = "trial has more than one Enter observation")]
fn a_trial_with_two_entries_fails() {
    let [trial, entry, leave] = trial_trace(true);
    let [_, duplicate, _] = trial_trace(true);
    verify_events(&[trial, entry, duplicate, leave], true, false);
}

#[test]
#[should_panic(expected = "forbidden effect below the trial: TableReadScore")]
fn even_a_discarded_looked_up_score_fails_below_a_trial() {
    let [trial, entry, leave] = trial_trace(false);
    verify_events(&[trial, entry, Event::TableReadScore, leave], true, false);
}

#[test]
#[should_panic(expected = "forbidden effect below the trial: RepetitionAcross")]
fn a_trial_that_consults_earlier_positions_across_the_pass_fails() {
    let [trial, entry, leave] = trial_trace(false);
    verify_events(&[trial, entry, Event::RepetitionAcross, leave], true, false);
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
            narrow,
        } => {
            let expected_index = (!trial).then_some(usize::from(*ply));
            assert_eq!(*killer_index, expected_index, "{event:?}");
            assert_eq!(
                *pvs_enabled,
                u16::from(*ply) + u16::from(*remaining) >= 3,
                "{event:?}"
            );
            assert!(
                !narrow || *pvs_enabled,
                "narrowed with PVS disabled: {event:?}"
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
        | Event::LegalResult { .. }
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
    for case in cases(CUTOFF).chain(cases(REPEATED_ACROSS_LONG)) {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let earlier = history(&case, &position);
        for selective in [false, true] {
            let request = request(&case, &position, &earlier, selective);
            if request.ply == 0 {
                check_staged_root(&case, &request);
                continue;
            }
            let mut table = TranspositionTable::with_entries(4096);
            let (answer, events) = observe_question_in_table(&request, None, &mut table);
            check_window(&case, &request, answer, &events, &table);
        }
    }
}

#[test]
fn new_trial_windows_preserve_the_cutoff_and_full_exact_score() {
    let added: Vec<_> = cases(FUTILITY_WINDOWS).collect();
    assert_eq!(added.len(), 12, "new trial windows");
    for case in added {
        check_new_trial_window(&case);
    }
}

fn check_new_trial_window(case: &BTreeMap<&str, &str>) {
    let position = Position::from_fen(case.required("fen")).unwrap();
    let earlier = history(case, &position);
    let request = request(case, &position, &earlier, true);
    let mut table = TranspositionTable::with_entries(4096);
    let (answer, events) = observe_question_in_table(&request, None, &mut table);
    let returned = trial_return(&events);
    assert_eq!(
        returned.score,
        case.number("null-move-score"),
        "{case:?}: null move score"
    );
    assert_eq!(returned.length, 1, "{case:?}: null move dependency");
    let at_position = answer
        .at_position
        .as_ref()
        .unwrap_or_else(|| answer.value.as_ref().unwrap());
    assert_eq!(
        at_position.plies_before_reset, 1,
        "{case:?}: caller dependency"
    );
    assert_eq!(
        answer.origin,
        ScoreOrigin::Unresolved,
        "{case:?}: caller origin"
    );
    check_window(case, &request, answer, &events, &table);
    let exact = Request {
        selective: false,
        window: (-i32::MAX, i32::MAX),
        ..request
    };
    let (answer, _) = ask(&exact);
    assert_eq!(
        answer.value.unwrap().score,
        case.number("exact-score"),
        "{case:?}: full exact score"
    );
}

fn check_history_question(id: &str) {
    let mut rows = cases(FUTILITY_WINDOWS).filter(|case| case.required("id") == id);
    check_new_trial_window(&rows.next().expect("missing history question"));
    assert!(rows.next().is_none(), "{id}: duplicate history question");
}

#[test]
fn short_history_ends_at_the_null_move() {
    check_history_question("king-repeated-across");
}

#[test]
fn mirrored_short_history_ends_at_the_null_move() {
    check_history_question("king-repeated-across-mirrored");
}

#[test]
fn long_history_ends_at_the_null_move() {
    check_history_question("king-repeated-across-long");
}

#[test]
fn mirrored_long_history_ends_at_the_null_move() {
    check_history_question("king-repeated-across-long-mirrored");
}

#[test]
fn the_four_history_controls_keep_their_own_cutoffs() {
    let cases: Vec<_> = cases(FUTILITY_WINDOWS)
        .filter(|case| {
            case.required("id")
                .starts_with("king-same-without-earlier-positions")
        })
        .collect();
    assert_eq!(cases.len(), 4, "one control for each history question");
    for case in cases {
        check_new_trial_window(&case);
    }
}

#[test]
fn legal_search_after_a_failed_trial_keeps_the_callers_history() {
    for case in cases(RESTORED_HISTORY) {
        assert_eq!(case.trial_outcome(), Some(false), "{case:?}");
        let position = Position::from_fen(case.required("fen")).unwrap();
        let earlier = history(&case, &position);
        for selective in [false, true] {
            let request = request(&case, &position, &earlier, selective);
            assert!(
                request.last_move.is_some(),
                "missing staged last move: {case:?}"
            );
            let mut table = TranspositionTable::with_entries(4096);
            let (answer, events) = observe_question_in_table(&request, None, &mut table);
            check_window(&case, &request, answer, &events, &table);
            if selective {
                assert!(
                    trial_return(&events).score < request.window.1,
                    "the staged failed trial reached beta: {case:?}"
                );
            }
        }
    }
}

#[test]
fn a_played_capture_resets_the_callers_length() {
    let selected: Vec<_> = cases(CUTOFF)
        .filter(|case| case.required("id").starts_with("capture-leaves-seven"))
        .collect();
    assert_eq!(
        selected.len(),
        2,
        "E3 selection: a_played_capture_resets_the_callers_length"
    );
    for case in selected {
        let before = Position::from_fen(case.required("fen")).unwrap();
        let capture = before
            .legal_moves()
            .into_iter()
            .find(|movement| before.piece_at(movement.to()).is_some())
            .expect("the staged position has a legal capture");
        let reached = before.play(capture).unwrap();
        let request = Request {
            last_move: Some((&before, capture)),
            ..Request::direct(&reached, 1, (-i32::MAX, i32::MAX), false)
        };
        let (answer, _) = ask(&request);
        assert!(
            answer.at_position.unwrap().plies_before_reset > 0,
            "the capture control needs a positive child length: {case:?}"
        );
        assert_eq!(answer.value.unwrap().plies_before_reset, 0, "{case:?}");
    }
}

#[test]
fn loaded_tables_do_not_disable_a_trial_above_the_probe_limit() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/syzygy");
    let tables = tablebase::Tablebase::open(&[directory]).unwrap();
    assert!(tables.wdl_count() > 0);
    let probing = crate::syzygy::Probing::new(&tables, crate::TablebaseProbing::default());
    let selected: Vec<_> = cases(CUTOFF)
        .filter(|case| matches!(case.required("id"), "control" | "control-mirrored"))
        .collect();
    assert_eq!(
        selected.len(),
        2,
        "E3 selection: loaded_tables_do_not_disable_a_trial_above_the_probe_limit"
    );
    for case in selected {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let after = Position::from_fen(case.required("after-null-move")).unwrap();
        assert!(!probing.within_probe_limit(&position));
        assert!(!probing.within_probe_limit(&after));
        for selective in [false, true] {
            let request = request(&case, &position, &[], selective);
            let mut table = TranspositionTable::with_entries(4096);
            let (answer, events) = observe_question_in_table(&request, Some(&tables), &mut table);
            check_window(&case, &request, answer, &events, &table);
        }
    }
}

#[test]
fn a_failed_trial_contributes_its_legal_plies_to_the_returned_and_stored_score() {
    for case in cases(FAILED_TRIALS) {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let after = Position::from_fen(case.required("after-null-move")).unwrap();
        check_failed_trial_moves(&case, &position, &after);
        for selective in [false, true] {
            let request = direct_window(&case, &position, selective);
            check_failed_trial_dependency(&case, &request);
        }
    }
}

#[test]
fn a_failed_trial_keeps_the_longer_legal_dependency_in_the_return_and_table() {
    for case in cases(LEGAL_DEPENDENCY) {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let request = direct_window(&case, &position, true);
        let mut table = TranspositionTable::with_entries(4096);
        let (answer, events) = observe_question_in_table(&request, None, &mut table);
        check_legal_dependency(&case, &request, answer, &events, &table);
    }
}

fn check_legal_dependency(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    answer: Answer,
    events: &[Event],
    table: &TranspositionTable,
) {
    assert!(
        first_trial(events, request.position, request.ply),
        "{case:?}"
    );
    assert_eq!(case.trial_outcome(), Some(false), "{case:?}");
    let trial = trial_return(events);
    assert!(
        trial.score < request.window.1,
        "trial reached beta: {case:?}"
    );
    let value = answer.value.unwrap();
    check_bound(
        case.required("selective-search"),
        value.score,
        request.window.1,
    );
    let legal = check_failed_trial_result(request, (value, answer.origin), events, table);
    for (kind, length) in [
        ("trial", trial.length),
        ("legal", legal.plies_before_reset),
        ("returned", value.plies_before_reset),
    ] {
        let least = case.number(&format!("{kind}-at-least"));
        let most = case.number(&format!("{kind}-at-most"));
        assert!(
            (least..=most).contains(&length),
            "{kind} length {length} outside the staged range {least}..={most}: {case:?}"
        );
    }
}

fn check_failed_trial_moves(case: &BTreeMap<&str, &str>, before: &Position, after: &Position) {
    use rules::PieceKind;
    let legal = staged_moves(before, case.required("legal-moves"));
    assert!(
        legal.iter().all(|movement| {
            before
                .piece_at(movement.from())
                .is_some_and(|piece| piece.kind() == PieceKind::Pawn)
                && before.play(*movement).unwrap().halfmove_clock() == 0
        }),
        "the frozen legal moves must all reset the clock: {case:?}"
    );
    let replies = staged_moves(after, case.required("replies"));
    assert!(
        replies.iter().all(|movement| {
            after
                .piece_at(movement.from())
                .is_some_and(|piece| piece.kind() == PieceKind::King)
                && after.play(*movement).unwrap().halfmove_clock() == after.halfmove_clock() + 1
        }),
        "the frozen trial replies must all be quiet king moves: {case:?}"
    );
}

fn staged_moves(position: &Position, words: &str) -> Vec<Move> {
    let moves: Vec<_> = words
        .split_ascii_whitespace()
        .map(|word| move_named(position, word))
        .collect();
    let legal = position.legal_moves();
    assert_eq!(moves.len(), legal.len(), "{}", position.to_fen());
    assert!(
        legal.iter().all(|movement| moves.contains(movement)),
        "{}",
        position.to_fen()
    );
    moves
}

fn check_failed_trial_dependency(case: &BTreeMap<&str, &str>, request: &Request<'_>) {
    let (bound_field, length_field) = if request.selective {
        ("selective-search", "returned-plies")
    } else {
        ("exact-search", "legal-plies")
    };
    let mut table = TranspositionTable::with_entries(4096);
    let (answer, events) = observe_question_in_table(request, None, &mut table);
    let value = answer.value.unwrap();
    check_bound(case.required(bound_field), value.score, request.window.1);
    let length = case.number(length_field);
    assert_eq!(
        value.plies_before_reset, length,
        "returned length: {case:?}"
    );
    if request.selective {
        check_composed_failed_trial(case, request, (value, answer.origin), &events, &table);
    } else {
        check_stored_dependency(request, &table, value);
    }
}

fn check_composed_failed_trial(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    returned: (SearchValue, ScoreOrigin),
    events: &[Event],
    table: &TranspositionTable,
) {
    assert!(
        first_trial(events, request.position, request.ply),
        "{case:?}"
    );
    assert!(!check_trial_outcome(case, events), "{case:?}");
    let trial = trial_return(events);
    assert!(
        trial.score < request.window.1,
        "trial reached beta: {case:?}"
    );
    assert_eq!(
        trial.length,
        case.number("trial-plies"),
        "trial length: {case:?}"
    );
    let legal = check_failed_trial_result(request, returned, events, table);
    assert_eq!(
        legal.plies_before_reset,
        case.number("legal-plies"),
        "{case:?}"
    );
}

fn check_stored_dependency(
    request: &Request<'_>,
    table: &TranspositionTable,
    returned: SearchValue,
) {
    // D117 permits an ordinary score only if the clock plus depth is below 100.
    // The old clock-99 mate cases still check the return and the combination.
    if request
        .position
        .halfmove_clock()
        .saturating_add(u64::from(request.remaining))
        >= 100
    {
        return;
    }
    assert!(
        returned.score <= request.window.0 || returned.score >= request.window.1,
        "the staged window cannot read the stored score: {request:?}"
    );
    let (_, stored) = table.probe_value(
        request.position.position_hash(),
        (request.ply, request.remaining),
        request.position.halfmove_clock(),
        request.window,
        false,
        || false,
    );
    let stored = stored.unwrap_or_else(|| unreachable!("missing stored score: {request:?}"));
    assert_eq!(
        stored.plies_before_reset, returned.plies_before_reset,
        "stored length: {request:?}"
    );
    assert_eq!(
        stored.score, returned.score,
        "stored score differs from the return: {request:?}"
    );
}

fn check_failed_trial_result(
    request: &Request<'_>,
    returned: (SearchValue, ScoreOrigin),
    events: &[Event],
    table: &TranspositionTable,
) -> SearchValue {
    let trial = trial_return(events);
    assert!(trial.cutoff.is_none(), "the trial cut off: {request:?}");
    let legal = legal_result_after_trial(request, events);
    check_legal_combination(legal, trial.length, returned);
    check_stored_dependency(request, table, returned.0);
    legal.0
}

fn legal_result_after_trial(request: &Request<'_>, events: &[Event]) -> (SearchValue, ScoreOrigin) {
    let site = (request.position.position_hash(), request.ply);
    let mut continuation = after_trial(events);
    assert!(
        continuation.any(|event| matches!(event, Event::LegalSearch { position, ply }
            if (*position, *ply) == site)),
        "real legal search did not continue: {request:?}"
    );
    let mut results = continuation.filter_map(|event| {
        let Event::LegalResult {
            position,
            ply,
            score,
            origin,
            length,
        } = event
        else {
            return None;
        };
        ((*position, *ply) == site).then_some((
            SearchValue {
                score: *score,
                plies_before_reset: *length,
            },
            *origin,
        ))
    });
    let legal = results
        .next()
        .expect("the real continuation must choose a legal score and origin");
    assert!(
        results.next().is_none(),
        "more than one legal result: {request:?}"
    );
    legal
}

fn check_legal_combination(
    (legal, legal_origin): (SearchValue, ScoreOrigin),
    trial_length: u8,
    (returned, origin): (SearchValue, ScoreOrigin),
) {
    assert_eq!(
        (returned.score, origin),
        (legal.score, legal_origin),
        "failed trial changed the legal score or origin"
    );
    assert_eq!(
        returned.plies_before_reset,
        legal.plies_before_reset.max(trial_length),
        "returned length must be the maximum of legal length {} and trial length {trial_length}",
        legal.plies_before_reset,
    );
}

fn combination_control(trial_length: u8, returned_length: u8) {
    // Synthetic observations exercise the judge independently of search order.
    let legal = SearchValue {
        score: 0,
        plies_before_reset: 2,
    };
    let returned = SearchValue {
        plies_before_reset: returned_length,
        ..legal
    };
    check_legal_combination(
        (legal, ScoreOrigin::Evaluation),
        trial_length,
        (returned, ScoreOrigin::Evaluation),
    );
}

#[test]
fn the_combination_keeps_the_larger_of_two_positive_lengths() {
    combination_control(1, 2);
    combination_control(3, 3);
}

#[test]
#[should_panic(expected = "returned length must be the maximum")]
fn a_legal_dependency_replaced_by_a_smaller_trial_dependency_fails() {
    combination_control(1, 1);
}

#[test]
#[should_panic(expected = "returned length must be the maximum")]
fn summing_two_positive_dependencies_fails() {
    combination_control(1, 3);
}

#[test]
#[should_panic(expected = "failed trial changed the legal score or origin")]
fn raising_the_legal_score_with_a_rejected_trial_fails() {
    let legal = SearchValue::at_position(0);
    let raised = SearchValue::at_position(1);
    check_legal_combination(
        (legal, ScoreOrigin::Evaluation),
        0,
        (raised, ScoreOrigin::Evaluation),
    );
}

fn check_staged_root(case: &BTreeMap<&str, &str>, request: &Request<'_>) {
    let (result, _) =
        observed_depth_for_moves(request.position, &[], request.remaining, request.selective);
    let crate::Score::Centipawns(score) = result.score else {
        unreachable!("expected the staged root's ordinary score: {case:?}");
    };
    check_bound(case.required("exact-search"), score, request.window.1);
}

#[test]
fn repetitions_wholly_below_a_trial_still_draw() {
    let selected: Vec<_> = cases(CUTOFF)
        .filter(|case| case.required("id").starts_with("third-occurrence"))
        .collect();
    assert_eq!(
        selected.len(),
        2,
        "E3 selection: repetitions_wholly_below_a_trial_still_draw"
    );
    for case in selected {
        let position = Position::from_fen(case.required("fen")).unwrap();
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

#[test]
fn a_second_occurrence_after_root_keeps_its_legal_ply_below_a_trial() {
    let selected: Vec<_> = cases(CUTOFF)
        .filter(|case| case.required("id").starts_with("third-occurrence"))
        .collect();
    assert_eq!(
        selected.len(),
        2,
        "E3 selection: a_second_occurrence_after_root_keeps_its_legal_ply_below_a_trial"
    );
    for case in selected {
        let mut moves = case.required("earlier-moves").split_ascii_whitespace();
        let (before, earlier) = replay_moves(case.required("start"), moves.by_ref().take(3));
        let movement = move_named(&before, moves.next().unwrap());
        let reached = before.play(movement).unwrap();
        // The first position stands at legal ply 1. At ply 5 the real
        // four-ply cycle has one match strictly after the root.
        let first = earlier
            .first()
            .expect("the frozen repetition has a starting position");
        assert_eq!(reached.position_hash(), first.position_hash());
        assert_eq!(reached.halfmove_clock(), first.halfmove_clock() + 4);
        for below in [false, true] {
            let request = Request {
                position: &reached,
                earlier: &earlier,
                last_move: Some((&before, movement)),
                ply: 5,
                below,
                ..request(&case, &reached, &[], true)
            };
            check_second_occurrence(&case, &request);
        }
    }
}

fn check_second_occurrence(case: &BTreeMap<&str, &str>, request: &Request<'_>) {
    let (answer, events) = ask(request);
    assert_eq!(answer.origin, ScoreOrigin::SecondOccurrence, "{request:?}");
    assert_eq!(answer.value.unwrap().score, 0, "{request:?}");
    assert_eq!(answer.deepest, request.ply, "{request:?}");
    assert!(
        !first_trial(&events, request.position, request.ply),
        "{request:?}"
    );
    check_draw_ends_at_the_reached_position(case, request, answer.nodes, &events);
}

#[test]
fn a_trial_refuses_a_matching_score_that_answers_an_ordinary_search() {
    let selected: Vec<_> = cases(CUTOFF)
        .filter(|case| case.required("id").starts_with("control-tried-and-failed"))
        .collect();
    assert_eq!(
        selected.len(),
        2,
        "E3 selection: a_trial_refuses_a_matching_score_that_answers_an_ordinary_search"
    );
    for case in selected {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let after = Position::from_fen(case.required("after-null-move")).unwrap();
        let request = request(&case, &position, &[], true);
        let ordinary = Request {
            position: &after,
            remaining: request.remaining - 3,
            window: (-request.window.1, -request.window.0),
            selective: false,
            ..request
        };
        let mut table = seed_trial_score(&ordinary);
        let ((answer, _), trace) = observer::observe_root(&after, || {
            observe_question_in_table(&ordinary, None, &mut table)
        });
        assert_eq!(answer.value.unwrap().score, MISLEADING_SCORE);
        assert_eq!(answer.nodes, 0, "normal probe did not end the search");
        assert!(
            used_trial_score(&trace, &ordinary),
            "normal probe did not use the seed"
        );

        let mut table = seed_trial_score(&ordinary);
        let ((answer, events), trace) = observer::observe_root(&position, || {
            observe_question_in_table(&request, None, &mut table)
        });
        assert!(
            !used_trial_score(&trace, &ordinary),
            "trial used the seeded score"
        );
        check_window(&case, &request, answer, &events, &table);
    }
}

// A deliberately wrong value chosen in the independent score-read control.
const MISLEADING_SCORE: i32 = -500;

fn seed_trial_score(request: &Request<'_>) -> TranspositionTable {
    let mut table = TranspositionTable::with_entries(4096);
    let position = request.position;
    let movement = position.legal_moves().into_iter().next().unwrap();
    table.remember(
        position.position_hash(),
        Some((&movement).into()),
        (request.ply, request.remaining),
        position.halfmove_clock(),
        (
            MISLEADING_SCORE,
            (MISLEADING_SCORE - 1, MISLEADING_SCORE + 1),
        ),
    );
    table
}

fn used_trial_score(trace: &observer::Record, request: &Request<'_>) -> bool {
    trace.table.iter().any(|event| {
        (event.site.hash, event.site.ply, event.site.depth)
            == (
                request.position.position_hash(),
                request.ply,
                request.remaining,
            )
            && matches!(
                event.access,
                TableAccess::Read {
                    cutoff: Some(MISLEADING_SCORE),
                    ..
                }
            )
    })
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
    let rows: Vec<_> = cases(NODES).collect();
    assert_eq!(rows.len(), 90, "retained and new trial limit questions");
    for case in rows {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let request = node_request(&case, &position);
        let (answer, events) = ask(&request);
        assert!(first_trial(&events, &position, request.ply), "{case:?}");
        check_staged_replies(&case, &request, &events);
        check_node_answer(&case, &request, &answer);
        if let Ok(value) = &answer.value {
            check_reply_length(&case, *value, &events);
        }
        let entered: Vec<_> = events
            .iter()
            .filter_map(|event| {
                let Event::Reply { ply, nodes, .. } = event else {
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
fn a_trial_ignores_killers_in_both_relevant_slots() {
    let questions: Vec<_> = cases(NODES)
        .filter(|case| {
            is_new_reply_family(case.required("id")) && case.required("node-limit") == "none"
        })
        .collect();
    assert_eq!(questions.len(), 4, "unlimited killer questions");
    for case in questions {
        check_killer_question(&case);
    }
}

fn check_killer_question(case: &BTreeMap<&str, &str>) {
    let position = Position::from_fen(case.required("fen")).unwrap();
    let after = Position::from_fen(case.required("after-null-move")).unwrap();
    let question = node_request(case, &position);
    let ordinary = Request {
        position: &after,
        remaining: question.remaining - 3,
        window: (-i32::MAX, i32::MAX),
        selective: false,
        ..question
    };
    let (trial_order, events) = trial_reply_order(case, &question, None);
    check_previous_variation_fault(&events);
    assert!(
        trial_order.iter().all(|reply| {
            after
                .play(*reply)
                .is_some_and(|child| child.halfmove_clock() > after.halfmove_clock())
        }),
        "the observed trial replies must all be quiet: {case:?}"
    );
    let ordinary_order = ordinary_reply_order(&ordinary, None);
    let later = late_quiet_reply(&after, &trial_order, &ordinary_order);
    let legal_index = usize::from(question.ply);
    for index in [legal_index, legal_index + 1] {
        let (order, events) = trial_reply_order(case, &question, Some((index, later)));
        check_previous_variation_fault(&events);
        check_enter_faults(&events);
        assert_eq!(
            order, trial_order,
            "killer at index {index} reordered the trial: {case:?}"
        );
    }
    let order = ordinary_reply_order(&ordinary, Some((legal_index, later)));
    assert_eq!(
        order.first(),
        Some(&later),
        "ordinary search did not promote the killer: {case:?}"
    );
}

fn check_forwarding(id: &str, killer_offset: Option<usize>) {
    let mut questions = cases(NODES)
        .filter(|case| case.required("id") == id && case.required("node-limit") == "none");
    let case = questions
        .next()
        .expect("missing unlimited forwarding question");
    assert!(
        questions.next().is_none(),
        "{id}: unique forwarding question"
    );
    let position = Position::from_fen(case.required("fen")).unwrap();
    let after = Position::from_fen(case.required("after-null-move")).unwrap();
    let request = node_request(&case, &position);
    let replies: Vec<_> = cases(FUTILITY_REPLIES)
        .filter(|reply| reply.required("id") == id)
        .collect();
    assert_eq!(
        replies.len(),
        case.number("replies"),
        "{id}: staged forwarding replies"
    );
    let seed = killer_offset.map(|offset| {
        (
            usize::from(request.ply) + offset,
            move_named(&after, replies.last().unwrap().required("reply")),
        )
    });
    let (_, events) = trial_reply_order(&case, &request, seed);
    check_previous_variation_fault(&events);
    check_enter_faults(&events);
}

macro_rules! forwarding_questions {
    ($(($name:ident, $id:literal, $seed:expr)),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                check_forwarding($id, $seed);
            }
        )*
    };
}

forwarding_questions!(
    (
        forwarding_eight_king_replies_without_killer,
        "eight-king-replies",
        None
    ),
    (
        forwarding_eight_king_replies_killer_at_ply,
        "eight-king-replies",
        Some(0)
    ),
    (
        forwarding_eight_king_replies_killer_after_ply,
        "eight-king-replies",
        Some(1)
    ),
    (
        forwarding_eight_king_replies_mirrored_without_killer,
        "eight-king-replies-mirrored",
        None
    ),
    (
        forwarding_eight_king_replies_mirrored_killer_at_ply,
        "eight-king-replies-mirrored",
        Some(0)
    ),
    (
        forwarding_eight_king_replies_mirrored_killer_after_ply,
        "eight-king-replies-mirrored",
        Some(1)
    ),
    (
        forwarding_ten_quiet_replies_without_killer,
        "ten-quiet-replies",
        None
    ),
    (
        forwarding_ten_quiet_replies_killer_at_ply,
        "ten-quiet-replies",
        Some(0)
    ),
    (
        forwarding_ten_quiet_replies_killer_after_ply,
        "ten-quiet-replies",
        Some(1)
    ),
    (
        forwarding_ten_quiet_replies_mirrored_without_killer,
        "ten-quiet-replies-mirrored",
        None
    ),
    (
        forwarding_ten_quiet_replies_mirrored_killer_at_ply,
        "ten-quiet-replies-mirrored",
        Some(0)
    ),
    (
        forwarding_ten_quiet_replies_mirrored_killer_after_ply,
        "ten-quiet-replies-mirrored",
        Some(1)
    ),
);

fn check_killer_id(id: &str) {
    let mut rows = cases(NODES)
        .filter(|case| case.required("id") == id && case.required("node-limit") == "none");
    check_killer_question(&rows.next().expect("missing killer question"));
    assert!(rows.next().is_none(), "{id}: duplicate killer question");
}

#[test]
fn eight_king_replies_ignore_both_killer_slots() {
    check_killer_id("eight-king-replies");
}

#[test]
fn mirrored_eight_king_replies_ignore_both_killer_slots() {
    check_killer_id("eight-king-replies-mirrored");
}

#[test]
fn ten_quiet_replies_ignore_both_killer_slots() {
    check_killer_id("ten-quiet-replies");
}

#[test]
fn mirrored_ten_quiet_replies_ignore_both_killer_slots() {
    check_killer_id("ten-quiet-replies-mirrored");
}

fn late_quiet_reply(position: &Position, trial: &[Move], ordinary: &[Move]) -> Move {
    let [_, trial_later @ ..] = trial else {
        unreachable!("the trial did not play a reply");
    };
    let [_, ordinary_later @ ..] = ordinary else {
        unreachable!("the ordinary search did not play a reply");
    };
    trial_later
        .iter()
        .rev()
        .copied()
        .find(|reply| {
            ordinary_later.contains(reply)
                && position.play(*reply).unwrap().halfmove_clock() > position.halfmove_clock()
        })
        .expect("the fixture must play a later quiet reply in both searches")
}

fn trial_reply_order(
    case: &BTreeMap<&str, &str>,
    request: &Request<'_>,
    seed: Option<(usize, Move)>,
) -> (Vec<Move>, Vec<Event>) {
    let mut table = TranspositionTable::with_entries(4096);
    let (answer, events) = observe_question_with_order(request, None, &mut table, |memory| {
        // The real parent receives a previous variation on every run.
        // The pass must never hand it to the other side.
        memory
            .principal_variation
            .push(request.position.legal_moves().into_iter().next().unwrap());
        seed_killer(memory, seed);
    });
    assert!(
        first_trial(&events, request.position, request.ply),
        "{case:?}"
    );
    check_node_answer(case, request, &answer);
    let replies: Vec<_> = events
        .iter()
        .filter_map(|event| {
            let Event::Reply { movement, .. } = event else {
                return None;
            };
            Some(*movement)
        })
        .collect();
    assert_eq!(replies.len(), case.number("replies"), "{case:?}");
    check_staged_replies(case, request, &events);
    (replies, events)
}

fn ordinary_reply_order(request: &Request<'_>, seed: Option<(usize, Move)>) -> Vec<Move> {
    let mut table = TranspositionTable::with_entries(4096);
    let ((answer, _), trace) = observer::observe_root(request.position, || {
        observe_question_with_order(request, None, &mut table, |memory| {
            seed_killer(memory, seed)
        })
    });
    assert!(answer.value.is_ok());
    trace
        .plays
        .iter()
        .filter_map(|play| (play.from == observer::Reached::Root).then_some(play.movement))
        .collect()
}

fn seed_killer(memory: &mut MoveOrderMemory, seed: Option<(usize, Move)>) {
    if let Some((index, movement)) = seed {
        memory
            .killers
            .get_mut(index)
            .expect("the requested killer slot must exist")
            .remember(movement);
    }
}

#[test]
fn a_mate_from_a_trial_is_rejected_and_legal_search_continues() {
    let mut seen = std::collections::BTreeSet::new();
    for case in cases(MATE_TRIALS) {
        if !seen.insert(case.required("id")) {
            continue;
        }
        let position = Position::from_fen(case.required("fen")).unwrap();
        let beta = bound(case.required("beta"), 1);
        let request = Request::direct(&position, 5, (beta - 1, beta), true);
        let mut table = TranspositionTable::with_entries(4096);
        let (answer, events) = observe_question_in_table(&request, None, &mut table);
        assert!(first_trial(&events, &position, request.ply), "{case:?}");
        check_mate_return(&case, &request, answer, &events, &table);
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
            let fields: Vec<_> = line.split('\t').collect();
            let ["drawn-capture", fen, _, "2", movement @ "d3e5", score, ..] = fields.as_slice()
            else {
                return None;
            };
            Some((*fen, *movement, *score))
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
    for entry in cases(OPTIONS)
        .filter(|entry| ["cursed-root", "blessed-root"].contains(&entry.required("id")))
    {
        check_real_probe(
            &Position::from_fen(entry.required("fen")).unwrap(),
            entry.number("wdl"),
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
                verify_events(&events, selective, false);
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
    let named = cases(ROOTS).map(|case| (Some(case.required("reached")), case));
    let contrast = cases(CONTRASTS).map(|case| (None, case));
    for (fen, case) in named.chain(contrast) {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let exact = finished_endgame_depths(&position, false);
        let selective = finished_endgame_depths(&position, true);
        assert_eq!(exact, selective, "{}: finished depths", case.required("id"));
        if let Some(fen) = fen {
            let reached = Position::from_fen(fen).unwrap();
            let edge = move_named(&position, case.required("best-move"));
            let played = position.play(edge).unwrap();
            assert!(
                matches_staged_position(&played, fen),
                "{}: {}",
                case.required("id"),
                played.to_fen()
            );
            assert_eq!(
                played.position_hash(),
                reached.position_hash(),
                "{}",
                case.required("id")
            );
            let (_, events) = observed_depth_for_moves(&position, &[edge], 5, true);
            assert!(
                reached_at_ply_one(&events, Some(reached.position_hash())),
                "{}: the named reached position was not searched",
                case.required("id")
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
    verify_events(&events, selective, false);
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
fn pvs_below_a_trial_uses_the_legal_ply_and_remaining_depth() {
    for (id, enabled) in [
        ("less-3-not-2", false),
        ("no-second-null-move-after-a-reply", true),
    ] {
        let case = cases(CUTOFF)
            .find(|case| case.required("id") == id)
            .unwrap();
        let position = Position::from_fen(case.required("fen")).unwrap();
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
    table: &TranspositionTable,
) {
    let value = answer.value.unwrap();
    let score = value.score;
    check_bound(
        case.required(if request.selective {
            "selective-search"
        } else {
            "exact-search"
        }),
        score,
        request.window.1,
    );
    let attempted = case.trial_outcome().is_some() && request.selective;
    assert_eq!(
        first_trial(events, request.position, request.ply),
        attempted,
        "{case:?}, {events:?}"
    );
    if attempted && !check_trial_outcome(case, events) {
        let child = if request.last_move.is_some() {
            answer
                .at_position
                .expect("the trial had no completed search at the asked position")
        } else {
            value
        };
        check_failed_trial_result(request, (child, answer.origin), events, table);
    }
    check_cutoff_score(case, request.selective, score, answer.origin);
    if case.required("forbidden-by") == "draw-by-rule" {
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
    assert_eq!(
        answer.nodes,
        case.number("nodes"),
        "{} at limit {}: charged reply nodes",
        case.required("id"),
        case.required("node-limit")
    );
    assert_eq!(
        answer.deepest.saturating_sub(request.ply),
        case.number("deepest-ply"),
        "{case:?}"
    );
    assert_eq!(answer.value.is_ok(), case.flag("finishes"), "{case:?}");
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
    table: &TranspositionTable,
) {
    let TrialReturn {
        score: value,
        origin,
        cutoff,
        ..
    } = trial_return(events);
    let ending = answer.value.unwrap();
    assert!(
        permitted_trial_return(case.required("id"), request.ply, value),
        "trial returned {value} outside the staged replies: {case:?}"
    );
    if value >= CHECKMATE - i32::from(u8::MAX) {
        check_rejected_trial_mate(case, request, (ending, answer.origin), events, table);
        return;
    }
    assert!(case.required("comes-back").contains("ordinary"), "{case:?}");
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
    returned: (SearchValue, ScoreOrigin),
    events: &[Event],
    table: &TranspositionTable,
) {
    assert!(case.required("comes-back").contains("mate"), "{case:?}");
    assert!(returned.0.score < request.window.1, "{case:?}");
    check_failed_trial_result(request, returned, events, table);
}

struct TrialReturn {
    score: i32,
    origin: ScoreOrigin,
    length: u8,
    cutoff: Option<(i32, u8)>,
}

fn trial_return(events: &[Event]) -> TrialReturn {
    events
        .iter()
        .find_map(|event| {
            let Event::Leave {
                returned: Some((value, origin, length)),
                cutoff,
                ..
            } = event
            else {
                return None;
            };
            Some(TrialReturn {
                score: *value,
                origin: *origin,
                length: *length,
                cutoff: *cutoff,
            })
        })
        .expect("missing score from the trial")
}

fn permitted_trial_return(id: &str, ply: u8, actual: i32) -> bool {
    cases(MATE_TRIALS).any(|entry| {
        entry.required("id") == id
            && entry.flag("reaches-beta")
            && bound(entry.required("score"), ply) == actual
    })
}

#[test]
fn a_mixed_trial_accepts_only_an_independently_staged_return() {
    let case = cases(MATE_TRIALS)
        .find(|entry| entry.required("comes-back") == "mate,ordinary")
        .unwrap();
    let score = bound(case.required("beta"), 1);
    assert!(permitted_trial_return(case.required("id"), 1, score));
    assert!(!permitted_trial_return(case.required("id"), 1, score + 1));
}

fn check_trial_outcome(case: &BTreeMap<&str, &str>, events: &[Event]) -> bool {
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Enter {position, ..}
                    if position.to_fen() == case.required("after-null-move"))),
        "{case:?}"
    );
    let cuts_off = case
        .trial_outcome()
        .unwrap_or_else(|| unreachable!("expected a staged trial outcome: {case:?}"));
    let first_return = events.iter().find_map(|event| {
        let Event::Leave { cutoff, .. } = event else {
            return None;
        };
        Some(cutoff.is_some())
    });
    assert_eq!(first_return, Some(cuts_off), "{case:?}");
    cuts_off
}

fn after_trial(events: &[Event]) -> impl Iterator<Item = &Event> {
    let last = events
        .iter()
        .position(|event| matches!(event, Event::Leave { .. }))
        .expect("the trial must return before legal search continues");
    events.iter().skip(last + 1)
}

fn check_cutoff_score(
    case: &BTreeMap<&str, &str>,
    selective: bool,
    score: i32,
    origin: ScoreOrigin,
) {
    if selective && case.required("cutoff-score") != "-" {
        assert_eq!(score, case.number("cutoff-score"), "{case:?}");
    }
    if case.required("forbidden-by") == "draw-by-rule" {
        assert_eq!(score, 0, "{case:?}");
        assert_eq!(origin, ScoreOrigin::DrawByRule, "{case:?}");
    }
}

// Every reply in nodes.tsv ends at once. The D200 length is the maximum
// number of those legal plies before a reset. The hypothetical position
// itself never adds to the length.
fn check_reply_length(case: &BTreeMap<&str, &str>, value: SearchValue, events: &[Event]) {
    let after = Position::from_fen(case.required("after-null-move")).unwrap();
    let dependency = u8::from(
        case.required("replies") != "0"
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
    let questions: Vec<_> = cases(NODES)
        .filter(|entry| {
            let id = entry.required("id");
            (id.starts_with("ten-replies") || is_new_reply_family(id))
                && entry.required("node-limit") == "none"
        })
        .collect();
    assert_eq!(questions.len(), 6, "unlimited caller length questions");
    for case in questions {
        let score = case.number("beta");
        let events = [Event::Leave {
            returned: Some((score, ScoreOrigin::Evaluation, 1)),
            cutoff: Some((score, 1)),
            below_after: false,
            history: Vec::new(),
        }];
        let correct = SearchValue {
            score,
            plies_before_reset: 1,
        };
        check_reply_length(&case, correct, &events);
        let wrong = SearchValue::at_position(score);
        assert!(std::panic::catch_unwind(|| check_reply_length(&case, wrong, &events)).is_err());
        let position = Position::from_fen(case.required("fen")).unwrap();
        let request = node_request(&case, &position);
        let (answer, real) = ask(&request);
        let value = answer.value.unwrap();
        assert_eq!(value.score, score, "{case:?}: real caller score");
        assert_eq!(
            answer.origin,
            ScoreOrigin::Unresolved,
            "{case:?}: real caller origin"
        );
        check_reply_length(&case, value, &real);
        let trial = trial_return(&real);
        let staged_score = cases(FUTILITY_WINDOWS)
            .find(|entry| entry.required("id") == case.required("id"))
            .map_or(score, |entry| entry.number("null-move-score"));
        let origin = if case.required("id").starts_with("ten-quiet-replies") {
            ScoreOrigin::DrawByRule
        } else {
            ScoreOrigin::Evaluation
        };
        assert_eq!(
            (trial.score, trial.origin, trial.length),
            (staged_score, origin, 1),
            "{case:?}: real trial return"
        );
    }
}

#[test]
fn every_new_reply_and_refusal_reaches_the_staged_request() {
    let selected: Vec<_> = cases(NODES)
        .filter(|case| is_new_reply_family(case.required("id")))
        .collect();
    assert_eq!(selected.len(), 48, "all new reply limits and both colors");
    for case in selected {
        check_new_reply_requests(&case);
    }
}

fn check_new_reply_requests(case: &BTreeMap<&str, &str>) {
    let id = case.required("id");
    let position = Position::from_fen(case.required("fen")).unwrap();
    let request = node_request(case, &position);
    let ((answer, events), mut trace) =
        super::late_move_reduction_receiving::observe(|| ask(&request));
    check_node_answer(case, &request, &answer);
    check_staged_replies(case, &request, &events);
    let rows: Vec<_> = cases(FUTILITY_REPLIES)
        .filter(|entry| entry.required("id") == id)
        .collect();
    assert_eq!(
        rows.len(),
        case.number("replies"),
        "{id}: full staged reply list"
    );
    let accepted = usize::try_from(answer.nodes).unwrap();
    let refusal = usize::from(answer.value.is_err());
    assert_eq!(
        trace.admissions.len(),
        accepted + refusal,
        "{id}: actual requests"
    );
    assert_eq!(
        trace.draws.len(),
        accepted + 1,
        "{id}: initial draw and accepted reaches"
    );
    let initial = trace.draws.first().unwrap();
    assert_eq!(
        (initial.position, initial.ply, initial.charged),
        (position, request.ply, 0),
        "{id}: initial question draw"
    );
    for (index, entry) in rows.iter().take(accepted + refusal).enumerate() {
        let check = |trace: &Trace| {
            check_reply_request(trace, index, entry, request.limit, index < accepted);
        };
        check(&trace);
        fault_trial_request(&mut trace, index, check);
        if index < accepted {
            fault_trial_reach(&mut trace, index + 1, &position, check);
        }
        check(&trace);
    }
}

fn fault_trial_request(trace: &mut Trace, index: usize, check: impl Fn(&Trace)) {
    let choice = trace
        .admissions
        .get_mut(index)
        .unwrap()
        .choice
        .take()
        .unwrap();
    reply_fault(|| check(trace), "missing reply choice");
    trace.admissions.get_mut(index).unwrap().choice = Some(choice + 1);
    reply_fault(|| check(trace), "reply choice identity");
    let request = trace.admissions.get_mut(index).unwrap();
    request.choice = Some(choice);
    request.ply += 1;
    reply_fault(|| check(trace), "request ply");
    let request = trace.admissions.get_mut(index).unwrap();
    request.ply -= 1;
    request.charged += 1;
    reply_fault(|| check(trace), "charge before request");
    trace.admissions.get_mut(index).unwrap().charged -= 1;
}

fn with_clock(position: &Position, clock: u64) -> Position {
    let fen = position.to_fen();
    let mut fields = fen.split_whitespace().collect::<Vec<_>>();
    let clock = clock.to_string();
    *fields.get_mut(4).unwrap() = &clock;
    Position::from_fen(&fields.join(" ")).unwrap()
}

fn fault_trial_reach(trace: &mut Trace, index: usize, question: &Position, check: impl Fn(&Trace)) {
    let draw = trace.draws.get_mut(index).unwrap();
    let original = draw.position;
    draw.position = with_clock(question, original.halfmove_clock());
    reply_fault(|| check(trace), "actual reached position");
    trace.draws.get_mut(index).unwrap().position = with_clock(&original, 83);
    reply_fault(|| check(trace), "actual reached clock");
    let draw = trace.draws.get_mut(index).unwrap();
    draw.position = original;
    draw.ply += 1;
    reply_fault(|| check(trace), "actual reached ply");
    let draw = trace.draws.get_mut(index).unwrap();
    draw.ply -= 1;
    draw.charged += 1;
    reply_fault(|| check(trace), "actual reached charge");
    trace.draws.get_mut(index).unwrap().charged -= 1;
}

fn reply_fault(check: impl FnOnce(), expected: &str) {
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(check))
        .expect_err("altered reply observation passed");
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap();
    assert!(
        message.contains(expected),
        "expected {expected:?}, got {message:?}"
    );
}

fn check_reply_request(
    trace: &Trace,
    index: usize,
    entry: &BTreeMap<&str, &str>,
    limit: Option<u64>,
    accepted: bool,
) {
    let admission = trace.admissions.get(index).unwrap();
    let id = entry.required("id");
    assert_eq!(
        limit != Some(entry.number("refused-at-limit")),
        accepted,
        "{id}: limit at request"
    );
    assert!(
        matches_staged_position(&admission.from, entry.required("position")),
        "{id}: request position"
    );
    let movement = move_named(&admission.from, entry.required("reply"));
    assert_eq!(admission.movement, movement, "{id}: request move");
    assert_eq!(admission.ply, entry.number("ply"), "{id}: request ply");
    assert_eq!(
        admission.charged,
        entry.number("charged-when-refused"),
        "{id}: charge before request"
    );
    check_reply_selection(trace, admission, movement, entry);
    check_reply_reach(trace, index, accepted, entry);
}

fn check_reply_selection(
    trace: &Trace,
    admission: &super::late_move_reduction_receiving::Admission,
    movement: Move,
    entry: &BTreeMap<&str, &str>,
) {
    let id = entry.required("id");
    let choice = trace
        .moves
        .get(admission.choice.expect("missing reply choice"))
        .expect("reply choice identity outside the ordered selections");
    assert_eq!(
        (
            Some(choice.site),
            choice.movement,
            choice.place,
            choice.charged
        ),
        (
            admission.site,
            movement,
            entry.number("place"),
            admission.charged
        ),
        "{id}: reply choice identity"
    );
    let site = trace.sites.get(choice.site).unwrap();
    assert!(
        site.below_null
            && site.ply + 1 == admission.ply
            && matches_staged_position(&site.position, entry.required("position")),
        "{id}: reply choice receiver"
    );
}

fn check_reply_reach(trace: &Trace, index: usize, accepted: bool, entry: &BTreeMap<&str, &str>) {
    let id = entry.required("id");
    if accepted {
        let reached = trace.draws.get(index + 1).unwrap();
        assert_eq!(
            reached.position.halfmove_clock(),
            entry.number("halfmove-clock"),
            "{id}: actual reached clock"
        );
        assert!(
            matches_staged_position(&reached.position, entry.required("reached")),
            "{id}: actual reached position"
        );
        assert_eq!(reached.ply, entry.number("ply"), "{id}: actual reached ply");
        assert_eq!(
            reached.charged,
            entry.number("place"),
            "{id}: actual reached charge"
        );
    } else {
        assert!(
            trace.draws.get(index + 1).is_none(),
            "{id}: refused reply made no reach"
        );
    }
}

fn is_new_reply_family(id: &str) -> bool {
    matches!(
        id,
        "eight-king-replies"
            | "eight-king-replies-mirrored"
            | "ten-quiet-replies"
            | "ten-quiet-replies-mirrored"
    )
}

fn check_staged_replies(case: &BTreeMap<&str, &str>, request: &Request<'_>, events: &[Event]) {
    let id = case.required("id");
    if !is_new_reply_family(id) {
        return;
    }
    let wanted: Vec<_> = cases(FUTILITY_REPLIES)
        .filter(|entry| entry.required("id") == id)
        .collect();
    assert_eq!(
        wanted.len(),
        case.number("replies"),
        "{id}: full reply order"
    );
    let played: Vec<_> = events.iter().filter_map(reply_event).collect();
    let allowed = request.limit.map_or(wanted.len(), |limit| {
        wanted.len().min(usize::try_from(limit).unwrap())
    });
    assert_eq!(played.len(), allowed, "{id}: admitted replies");
    let after = Position::from_fen(case.required("after-null-move")).unwrap();
    for (event, entry) in played.into_iter().zip(wanted) {
        check_played_reply(&after, event, &entry, id);
    }
}

fn check_played_reply(
    after: &Position,
    (ply, nodes, movement): (u8, u64, Move),
    entry: &BTreeMap<&str, &str>,
    id: &str,
) {
    assert_eq!(
        movement,
        move_named(after, entry.required("reply")),
        "{id}: reply order"
    );
    assert_eq!(ply, entry.number("ply"), "{id}: reply ply");
    assert_eq!(nodes, entry.number("place"), "{id}: reply charge");
    let reached = after.play(movement).unwrap();
    assert!(
        matches_staged_position(&reached, entry.required("reached")),
        "{id}: reply position"
    );
    assert_eq!(
        reached.halfmove_clock(),
        entry.number("halfmove-clock"),
        "{id}: reply clock"
    );
}

fn reply_event(event: &Event) -> Option<(u8, u64, Move)> {
    if let Event::Reply {
        ply,
        nodes,
        movement,
    } = event
    {
        Some((*ply, *nodes, *movement))
    } else {
        None
    }
}

#[test]
fn interrupted_trials_keep_one_enter_before_any_reply() {
    let questions: Vec<_> = cases(NODES)
        .filter(|case| {
            is_new_reply_family(case.required("id")) && case.required("node-limit") == "2"
        })
        .collect();
    assert_eq!(questions.len(), 4, "interrupted trial questions");
    for case in questions {
        let position = Position::from_fen(case.required("fen")).unwrap();
        let after = Position::from_fen(case.required("after-null-move")).unwrap();
        let request = node_request(&case, &position);
        let rows: Vec<_> = cases(FUTILITY_REPLIES)
            .filter(|entry| entry.required("id") == case.required("id"))
            .collect();
        assert_eq!(rows.len(), case.number("replies"), "{case:?}");
        let seed = move_named(&after, rows.last().unwrap().required("reply"));
        let ply = usize::from(request.ply);
        for index in [None, Some(ply), Some(ply + 1)] {
            let mut table = TranspositionTable::with_entries(4096);
            let (answer, events) =
                observe_question_with_order(&request, None, &mut table, |memory| {
                    memory
                        .principal_variation
                        .push(position.legal_moves().into_iter().next().unwrap());
                    seed_killer(memory, index.map(|index| (index, seed)));
                });
            check_node_answer(&case, &request, &answer);
            check_staged_replies(&case, &request, &events);
            assert!(matches!(answer.value, Err(DepthError::Interrupted)));
            check_previous_variation_fault(&events);
            check_enter_faults(&events);
        }
    }
}

fn check_previous_variation_fault(events: &[Event]) {
    let mut forwarded = events.to_vec();
    let enter = the_enter(&forwarded);
    let Event::Enter { has_previous, .. } = forwarded.get_mut(enter).unwrap() else {
        unreachable!()
    };
    assert!(!*has_previous);
    *has_previous = true;
    rejects_entry_fault(&forwarded, "previous variation crossed the trial");
}

fn the_enter(events: &[Event]) -> usize {
    let entries: Vec<_> = events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| matches!(event, Event::Enter { .. }).then_some(index))
        .collect();
    assert_eq!(entries.len(), 1, "the real trial must record one Enter");
    *entries.first().unwrap()
}

fn check_enter_faults(events: &[Event]) {
    let enter = the_enter(events);
    let mut missing = events.to_vec();
    let entry = missing.remove(enter);
    rejects_entry_fault(
        &missing,
        "trial searched a Reply before its Enter observation",
    );

    let mut duplicate = events.to_vec();
    duplicate.insert(enter, entry.clone());
    rejects_entry_fault(&duplicate, "trial has more than one Enter observation");

    let reply = missing
        .iter()
        .position(|event| matches!(event, Event::Reply { .. }))
        .unwrap();
    missing.insert(reply + 1, entry);
    rejects_entry_fault(
        &missing,
        "trial searched a Reply before its Enter observation",
    );
}

fn rejects_entry_fault(events: &[Event], message: &str) {
    let error = std::panic::catch_unwind(|| verify_events(events, true, false))
        .expect_err("the changed events passed the trial checker");
    assert_eq!(error.downcast_ref::<&str>().copied(), Some(message));
}

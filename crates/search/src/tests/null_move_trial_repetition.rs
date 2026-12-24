#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};

use rules::{Color, Move, Position};

use crate::{KillerMoves, MoveOrderMemory, SearchProgress, TranspositionTable, search_move};

use super::observer::{self, Attempt, Reached, Record};
use super::predecessor_history::{move_named, replay_moves};
use super::predicate::{RequiredFields, cases};

type Site = (Color, u8, (i32, i32));

const TRIALS: &str = include_str!("../../tests/staged/search_mode/trial-repetition.tsv");

#[test]
fn the_original_trial_counts_a_return_to_its_switched_position() {
    let mut ids = BTreeSet::new();
    let mut requests = Vec::new();
    let mut decisions = Vec::new();
    let mut matched = 0;
    for case in cases(TRIALS) {
        let id = case.required("id");
        assert!(ids.insert(id), "duplicate staged case {id}");
        let (site @ (color, remaining, window), actual) = run_case(&case);
        requests.push(site);
        let expected = case.trial_outcome().unwrap();
        matched += usize::from(actual == expected);
        let verdict = if actual == expected { "PASS" } else { "FAIL" };
        let actual = if actual { "cuts off" } else { "fails" };
        decisions.push(format!(
            "{verdict} {id} ({color:?}, remaining {remaining}, window {window:?}): expected {}, observed {actual}",
            case.required("null-move"),
        ));
    }

    assert_eq!(ids.len(), 6, "expected six distinct staged cases");
    check_sites(&requests);
    assert_eq!(matched, decisions.len(), "\n{}", decisions.join("\n"));
}

fn check_sites(requests: &[Site]) {
    for color in [Color::White, Color::Black] {
        for (remaining, window) in [(7, (417, 418)), (6, (417, 418)), (7, (148, 149))] {
            assert!(
                requests.contains(&(color, remaining, window)),
                "missing staged case for {color:?}, remaining {remaining}, window {window:?}",
            );
        }
    }
}

fn run_case(case: &BTreeMap<&str, &str>) -> (Site, bool) {
    let id = case.required("id");
    let start = Position::from_fen(case.required("start")).unwrap();
    let movement = move_named(&start, case.required("played-move"));
    let reached = start.play(movement).unwrap();
    assert_eq!(reached.to_fen(), case.required("fen"), "{id}: played edge");
    let switched = check_cycle(case, &reached);

    let ply = case.number("ply");
    assert_eq!(ply, 1, "{id}: the played edge starts at the root");
    let remaining = case.number("remaining");
    let window = (case.number("alpha"), case.number("beta"));
    let trace = observe_trial(&start, movement, ply, remaining, window);
    let original = played_attempt(&trace, movement, &reached);
    assert_eq!(
        (original.ply, original.remaining, original.bounds),
        (ply, usize::from(remaining), window),
    );
    let cuts_off = original_trial_cuts_off(&trace, original, &switched);
    ((reached.side_to_move(), remaining, window), cuts_off)
}

fn check_cycle(case: &BTreeMap<&str, &str>, reached: &Position) -> Position {
    let id = case.required("id");
    let switch_fen = case.required("after-null-move");
    let switched = reached.after_null_move().unwrap();
    assert_eq!(switched.to_fen(), switch_fen, "{id}: switched position");
    let (returned, earlier) =
        replay_moves(switch_fen, case.required("cycle").split_ascii_whitespace());
    assert_eq!(earlier.len(), 4, "{id}: cycle length");
    assert_eq!(
        returned.position_hash(),
        switched.position_hash(),
        "{id}: cycle returns to the switched position",
    );
    switched
}

fn observe_trial(
    start: &Position,
    movement: Move,
    ply: u8,
    remaining: u8,
    window: (i32, i32),
) -> Record {
    let mut memory = MoveOrderMemory::default();
    memory.killers.resize_with(
        usize::from(ply) + usize::from(remaining),
        KillerMoves::default,
    );
    let mut table = TranspositionTable::with_entries(4096);
    let mut progress = SearchProgress::new(
        &[],
        start,
        &mut memory.killers,
        &mut memory.history,
        &mut table,
    );
    progress.selective_search = true;
    let mut variations = vec![Vec::new(); usize::from(remaining)];
    let (result, trace) = observer::observe(start, || {
        search_move(
            (start, movement),
            ply,
            (window, false),
            &mut progress,
            &mut variations,
            &[],
            &mut || Ok(()),
        )
    });

    assert!(result.is_ok(), "search interrupted after {movement:?}");
    trace
}

fn played_attempt<'a>(trace: &'a Record, movement: Move, reached: &Position) -> &'a Attempt {
    let predecessor = trace.plays.first().unwrap();
    assert_eq!(predecessor.from, Reached::Root);
    assert_eq!(predecessor.movement, movement);
    assert_eq!(predecessor.hash, reached.position_hash());

    let original = trace.attempts.first().unwrap();
    assert_eq!(original.parent, None);
    assert_eq!(original.reached, Reached::By(0));
    assert_eq!(original.entry.plays, 1);
    original
}

fn original_trial_cuts_off(trace: &Record, original: &Attempt, switched: &Position) -> bool {
    let exit = original.exit.unwrap();

    // The original attempt starts with a reply from the switched position.
    // The observer sees that position outside the variation of played moves.
    let first_reply = trace.plays.get(original.entry.plays).unwrap();
    assert_eq!(first_reply.attempt, Some(0));
    assert_eq!(
        first_reply.from,
        Reached::Elsewhere,
        "the trial did not run"
    );
    let after_reply = switched.play(first_reply.movement).unwrap();
    assert_eq!(first_reply.hash, after_reply.position_hash());

    // Only the original attempt's own legal replies establish continuation.
    // A descendant's trial can also play from outside the legal variation.
    !trace
        .plays
        .iter()
        .take(exit.plays)
        .skip(original.entry.plays)
        .any(|play| play.attempt == Some(0) && play.from == original.reached)
}

#![cfg(test)]

use std::cell::RefCell;

use rules::Position;

use crate::{
    KillerMoves, MoveOrderMemory, SearchProgress, TranspositionTable, search_position,
    search_reached,
};

use super::predicate::{CUTOFF, RequiredFields, cases};

const WINDOWS: &str = include_str!("../../tests/staged/search_mode/null-window.tsv");

struct Observation {
    ply: u8,
    window: Option<(i32, i32)>,
}

thread_local! {
    static OBSERVATION: RefCell<Option<Observation>> = const { RefCell::new(None) };
}

pub(crate) fn record(below_null_move: bool, ply: u8, window: (i32, i32)) {
    if !below_null_move {
        return;
    }
    OBSERVATION.with_borrow_mut(|observation| {
        if let Some(observation) = observation
            && observation.ply == ply
        {
            assert!(
                observation.window.replace(window).is_none(),
                "entered the reduced search twice at ply {ply}",
            );
        }
    });
}

fn received_window(
    position: &Position,
    ply: u8,
    remaining: u8,
    parent: (i32, i32),
) -> Option<(i32, i32)> {
    let mut memory = MoveOrderMemory::default();
    memory.killers.resize(
        usize::from(ply) + usize::from(remaining),
        KillerMoves::default(),
    );
    let mut table = TranspositionTable::with_entries(4096);
    let mut progress = SearchProgress::new(
        &[],
        position,
        &mut memory.killers,
        &mut memory.history,
        &mut table,
    );
    progress.selective_search = true;
    // The constructor records a root, but this question starts at a reached
    // position without earlier positions.
    progress.earlier.pop();
    let mut variations = vec![Vec::new(); usize::from(remaining)];

    OBSERVATION.with_borrow_mut(|observation| {
        assert!(
            observation
                .replace(Observation { ply, window: None })
                .is_none()
        );
    });
    let result = search_reached(position, ply, &mut progress, |position, progress| {
        search_position(
            position,
            ply,
            parent,
            progress,
            &mut variations,
            &[],
            &mut || Ok(()),
        )
    });
    let received = OBSERVATION.with_borrow_mut(|observation| observation.take().unwrap().window);
    result.expect("the window question must finish");
    received
}

#[test]
fn the_reduced_search_receives_both_staged_window_bounds() {
    let mut failures = Vec::new();
    for case in cases(WINDOWS) {
        let id = case.required("id");
        let original = cases(CUTOFF)
            .find(|case| case.required("id") == id)
            .unwrap_or_else(|| unreachable!("missing cutoff row {id}"));
        let parent = (case.number("alpha"), case.number("beta"));
        assert_eq!(
            parent,
            (original.number("alpha"), original.number("beta")),
            "{id}: parent window differs from cutoff.tsv",
        );
        assert_eq!(original.required("earlier-moves"), "-", "{id}");
        assert!(!original.flag("below-a-null-move"), "{id}");

        let position = Position::from_fen(original.required("fen")).unwrap();
        let expected = (case.number("child-alpha"), case.number("child-beta"));
        let received = received_window(
            &position,
            original.number("ply"),
            original.number("remaining"),
            parent,
        );
        if received != Some(expected) {
            failures.push(format!(
                "{id}: parent {parent:?}, expected {expected:?}, received {received:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

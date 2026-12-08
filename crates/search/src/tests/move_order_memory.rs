#![cfg(test)]

use std::{error::Error, num::NonZeroU8};

use rules::Position;

use crate::tests::{MemoryWithTable, search_depth};
use crate::{SearchResult, minimax};

#[test]
fn a_remembered_move_without_a_legal_match_leaves_the_result_unchanged()
-> Result<(), Box<dyn Error>> {
    let root = Position::starting();
    let mut memory = MemoryWithTable::default();
    let previous = search_depth(&root, 1, NonZeroU8::MIN, &mut memory, || false)
        .map(SearchResult::from)
        .ok_or("depth 1 did not finish")?;
    let next = previous
        .best_move
        .and_then(|movement| root.play(movement))
        .ok_or("missing legal root move")?;
    // The other color is now to move, so it cannot play the remembered move.
    // Prove the same search finishes within the budget before calling the
    // entry point that has no stop callback.
    crate::minimax_until_interrupted(&next, 2, super::node_budget::with_node_budget(|| false))
        .ok_or("search without remembered moves did not finish")?;
    let expected = minimax(&next, 2);
    let actual =
        search_depth(&next, 2, NonZeroU8::MIN, &mut memory, || false).map(SearchResult::from);
    assert_eq!(actual, Some(expected));
    Ok(())
}

#[test]
fn an_interrupted_reply_keeps_the_last_finished_principal_variation() {
    let position = Position::starting();
    let mut memory = MemoryWithTable::default();
    assert!(search_depth(&position, 1, NonZeroU8::MIN, &mut memory, || false).is_some());
    let previous = memory.order.principal_variation.clone();
    let mut checks = 0;
    let result = search_depth(&position, 2, NonZeroU8::MIN, &mut memory, || {
        checks += 1;
        checks == 2
    });

    assert!(result.is_none());
    assert_eq!(checks, 2);
    assert_eq!(memory.order.principal_variation, previous);
}

#![cfg(test)]

//! Draws and the ply limit when quiescence starts below the root.

use std::error::Error;

use crate::{SearchProgress, TranspositionTable, tests::draws::game_after};

#[test]
fn an_evasion_past_the_horizon_can_draw_by_second_occurrence() -> Result<(), Box<dyn Error>> {
    let (earlier, position) = game_after("7k/8/5K2/8/8/8/8/7R b - - 10 1", "h8g8 h1g1 g8h8 g1h1")?;
    let mut table = TranspositionTable::with_entries(0);
    let mut progress = SearchProgress::new(&earlier, &position, &mut [], &mut table);
    let mut variation = Vec::new();
    let score = crate::quiescence(
        &position,
        4,
        (-i32::MAX, i32::MAX),
        &mut progress,
        &mut variation,
        &mut crate::tests::before_test_node(|| false),
    )
    .map_err(|error| format!("{error:?}"))?;

    // The only evasion repeats ply 1 at ply 5, after the root (D121).
    assert_eq!(score, 0);
    assert_eq!(variation.len(), 1);
    assert_eq!(progress.nodes, 1);
    Ok(())
}

#[test]
fn quiescence_stands_on_material_at_the_maximum_ply() -> Result<(), Box<dyn Error>> {
    let (_, position) = game_after("7k/6p1/5KQ1/8/8/8/8/8 w - - 0 1", "-")?;
    let mut table = TranspositionTable::with_entries(0);
    let mut progress = SearchProgress::new(&[], &position, &mut [], &mut table);
    let mut variation = Vec::new();
    let score = crate::quiescence(
        &position,
        u8::MAX,
        (-i32::MAX, i32::MAX),
        &mut progress,
        &mut variation,
        &mut || Err(crate::DepthError::Interrupted),
    )
    .map_err(|error| format!("{error:?}"))?;

    // The queen is worth 900 against the pawn's 100. Qg7 would mate at ply 256.
    assert_eq!(score, 800);
    assert_eq!(variation, []);
    assert_eq!(progress.nodes, 0);
    Ok(())
}

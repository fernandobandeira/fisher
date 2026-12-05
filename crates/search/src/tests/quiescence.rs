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
fn quiescence_scores_check_as_a_draw_and_otherwise_uses_material_at_the_maximum_ply()
-> Result<(), Box<dyn Error>> {
    at_the_maximum_ply([800, -900])
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): the evaluations
/// of `7k/6p1/4K1Q1/8/8/8/8/8 w` and `7k/5Q2/6K1/8/8/8/8/8 b` are 921 and
/// -1055 (expectations/piece-square-tables/pesto.py); the two in check
/// still score 0.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn quiescence_scores_check_as_a_draw_and_otherwise_uses_the_evaluation_at_the_maximum_ply()
-> Result<(), Box<dyn Error>> {
    at_the_maximum_ply([921, -1055])
}

fn at_the_maximum_ply([queen_ahead, stalemated]: [i32; 2]) -> Result<(), Box<dyn Error>> {
    for (fen, expected) in [
        // The king on e6 is out of check. The queen outweighs the pawn by 800.
        ("7k/6p1/4K1Q1/8/8/8/8/8 w - - 0 1", queen_ahead),
        // The pawn checks the king on f6. Qxg7 would mate at ply 256.
        ("7k/6p1/5KQ1/8/8/8/8/8 w - - 0 1", 0),
        // Black is checkmated by Qg7.
        ("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1", 0),
        // Black is stalemated and down a queen.
        ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", stalemated),
    ] {
        let (_, position) = game_after(fen, "-")?;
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
        .map_err(|error| format!("{fen}: {error:?}"))?;

        assert_eq!(score, expected, "{fen}");
        assert_eq!(variation, [], "{fen}");
        assert_eq!(progress.nodes, 0, "{fen}");
    }
    Ok(())
}

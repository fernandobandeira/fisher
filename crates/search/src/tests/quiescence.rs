#![cfg(test)]

//! Draws and the ply limit when quiescence starts below the root.

use std::error::Error;

use rules::{Move, Position, Square};

use crate::{CHECKMATE, ScoreOrigin, SearchProgress, TranspositionTable, tests::draws::game_after};

use super::predicate::{CUTOFF, RequiredFields, cases};

#[test]
fn an_evasion_past_the_horizon_can_draw_by_second_occurrence() -> Result<(), Box<dyn Error>> {
    let (earlier, position) = game_after("7k/8/5K2/8/8/8/8/7R b - - 10 1", "h8g8 h1g1 g8h8 g1h1")?;
    let mut table = TranspositionTable::with_entries(0);
    let mut history = crate::History::default();
    let mut progress = SearchProgress::new(&earlier, &position, &mut [], &mut history, &mut table);
    let mut variation = Vec::new();
    let value = crate::search_horizon(
        &position,
        4,
        (-i32::MAX, i32::MAX),
        &mut progress,
        &mut variation,
        &mut crate::tests::before_test_node(|| false),
    )
    .map_err(|error| format!("{error:?}"))?;

    // The only evasion repeats ply 1 at ply 5, after the root (D121).
    assert_eq!(value.score, 0);
    assert_eq!(value.plies_before_reset, 1);
    assert_eq!(progress.score_origin, ScoreOrigin::SecondOccurrence);
    assert_eq!(variation.len(), 1);
    assert_eq!(progress.nodes, 1);
    Ok(())
}

#[test]
fn a_nonzero_stalemate_scores_zero_even_when_evaluation_reaches_beta() {
    let case = cases(CUTOFF)
        .find(|case| case.required("id") == "no-legal-move")
        .unwrap();
    let position = Position::from_fen(case.required("fen")).unwrap();
    let evaluation: i32 = case.number("evaluation");
    let at_beta = (case.number("alpha"), case.number("beta"));
    assert_eq!(crate::evaluate(&position), evaluation);
    assert_eq!(at_beta, (evaluation - 1, evaluation));

    // H001 and H002: standing pat would reach beta while the stalemate is at
    // most alpha. The third window checks the fallback below beta.
    for ply in [case.number("ply"), u8::MAX - 1] {
        for bounds in [at_beta, (0, 1), (evaluation, evaluation + 1)] {
            assert_eq!(
                horizon(&position, ply, bounds),
                (0, ScoreOrigin::Terminal, 0, vec![]),
                "ply {ply}, bounds {bounds:?}",
            );
        }
    }
    assert_eq!(
        horizon(&position, u8::MAX, at_beta),
        (evaluation, ScoreOrigin::Evaluation, 0, vec![]),
    );
}

#[test]
fn an_only_legal_move_allows_standing_pat_even_if_quiescence_skips_it() {
    for fen in [
        // The losing capture in static_exchange_evaluation/horizon_sites.rs.
        "B1k5/1p6/8/8/8/8/2q5/K7 w - - 1 2",
        // The quiet pawn move in verification/expectations/iteration-19/audit.py.
        "6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1",
    ] {
        let position = Position::from_fen(fen).unwrap();
        let evaluation = crate::evaluate(&position);
        for bounds in [(evaluation - 1, evaluation), (evaluation, evaluation + 1)] {
            assert_eq!(
                horizon(&position, 1, bounds),
                (evaluation, ScoreOrigin::Evaluation, 0, vec![]),
                "{fen}, bounds {bounds:?}",
            );
        }
    }
}

#[test]
fn a_capture_that_stalemates_is_tried_only_when_evaluation_is_below_beta() {
    // The capture in verification/expectations/past-the-horizon/exchanges.tsv
    // scores a draw, so it cannot improve on standing pat here.
    let position = Position::from_fen("k7/8/1p6/1Q6/8/8/8/7K w - - 0 1").unwrap();
    let evaluation = crate::evaluate(&position);
    assert!(evaluation > 0);
    assert_eq!(
        horizon(&position, 1, (evaluation - 1, evaluation)),
        (evaluation, ScoreOrigin::Evaluation, 0, vec![]),
    );
    assert_eq!(
        horizon(&position, 1, (evaluation, evaluation + 1)),
        (evaluation, ScoreOrigin::Evaluation, 1, vec![]),
    );
}

#[test]
fn a_quiet_evasion_is_searched_even_when_evaluation_reaches_beta() {
    // The only evasion is b7b5 in verification/expectations/losing-captures/sites.tsv.
    let position = Position::from_fen("K7/1p6/2k1p3/2P1Q3/B7/8/8/8 b - - 0 1").unwrap();
    let evasion = position
        .legal_move(
            Square::parse("b7").unwrap(),
            Square::parse("b5").unwrap(),
            None,
        )
        .unwrap();
    let after = position.play(evasion).unwrap();
    let expected = -crate::evaluate(&after);
    let evaluation = crate::evaluate(&position);
    // The pawn advance ends out of check at the ply limit. The full window
    // records the move even if the narrow window stops with a cutoff.
    assert_eq!(
        horizon(&position, u8::MAX - 1, (-i32::MAX, i32::MAX)),
        (expected, ScoreOrigin::Evaluation, 1, vec![evasion]),
    );
    let (score, origin, nodes, _) = horizon(&position, u8::MAX - 1, (evaluation - 1, evaluation));
    assert_eq!(
        (score, origin, nodes),
        (expected, ScoreOrigin::Evaluation, 1)
    );
}

#[test]
fn quiescence_scores_checkmate_with_its_distance_below_the_ply_limit() {
    // White is checkmated in verification/expectations/syzygy/published-6-7.tsv
    // and has a positive evaluation, so it cannot stand pat at these bounds.
    let position = Position::from_fen("6Q1/5NR1/8/8/8/2k5/3q4/3K4 w - - 0 1").unwrap();
    for ply in [1, u8::MAX - 1] {
        assert_eq!(
            horizon(&position, ply, (0, 1)),
            (i32::from(ply) - CHECKMATE, ScoreOrigin::Terminal, 0, vec![]),
            "ply {ply}",
        );
    }
}

fn horizon(position: &Position, ply: u8, bounds: (i32, i32)) -> (i32, ScoreOrigin, u64, Vec<Move>) {
    let mut table = TranspositionTable::with_entries(0);
    let mut history = crate::History::default();
    let mut progress = SearchProgress::new(&[], position, &mut [], &mut history, &mut table);
    let mut variation: Vec<_> = Position::starting()
        .legal_moves()
        .into_iter()
        .take(1)
        .collect();
    let value = crate::search_horizon(
        position,
        ply,
        bounds,
        &mut progress,
        &mut variation,
        &mut || {
            if ply == u8::MAX {
                return Err(crate::DepthError::Interrupted);
            }
            Ok(())
        },
    )
    .unwrap();
    (
        value.score,
        progress.score_origin,
        progress.nodes,
        variation,
    )
}

/// The evaluations of `7k/6p1/4K1Q1/8/8/8/8/8 w` and `7k/5Q2/6K1/8/8/8/8/8 b` are 921 and -1055
/// (verification/expectations/piece-square-tables/pesto.py); the two in check still score 0.
#[test]
fn quiescence_scores_check_as_a_draw_and_otherwise_uses_the_evaluation_at_the_maximum_ply()
-> Result<(), Box<dyn Error>> {
    at_the_maximum_ply([921, -1055])
}

fn at_the_maximum_ply([queen_ahead, stalemated]: [i32; 2]) -> Result<(), Box<dyn Error>> {
    for (fen, expected, origin) in [
        // The king on e6 is out of check. The queen outweighs the pawn by 800.
        (
            "7k/6p1/4K1Q1/8/8/8/8/8 w - - 0 1",
            queen_ahead,
            ScoreOrigin::Evaluation,
        ),
        // The pawn checks the king on f6. Qxg7 would mate at ply 256.
        (
            "7k/6p1/5KQ1/8/8/8/8/8 w - - 0 1",
            0,
            ScoreOrigin::Unresolved,
        ),
        // Black is checkmated by Qg7.
        ("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1", 0, ScoreOrigin::Unresolved),
        // Black is stalemated and down a queen.
        (
            "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
            stalemated,
            ScoreOrigin::Evaluation,
        ),
    ] {
        let (_, position) = game_after(fen, "-")?;
        assert_eq!(
            horizon(&position, u8::MAX, (-i32::MAX, i32::MAX)),
            (expected, origin, 0, vec![]),
            "{fen}",
        );
    }
    Ok(())
}

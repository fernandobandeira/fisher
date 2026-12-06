#![cfg(test)]
//! The replay of D5 for a variation that runs past the horizon (D141 to
//! D143), on variations reasoned by hand from the staged exchanges. The same
//! cases run on the copy in the tests of `fisher`.

use shakmaty::{CastlingMode, Chess, fen::Fen};

use crate::tests::principal_variation::{
    MATE_SCORE, verify, verify_after, verify_past_the_horizon,
};

fn chess(fen: &str) -> Result<Chess, String> {
    fen.parse::<Fen>()
        .map_err(|error| error.to_string())?
        .into_position(CastlingMode::Standard)
        .map_err(|error| error.to_string())
}

/// The queen takes a defended pawn: 7k/8/2p5/3p4/8/8/8/3Q3K w.
const QUEEN: &str = "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1";
/// The capture that gives check: r5k1/8/8/3p2p1/7n/8/8/1K5Q w.
const CHECK: &str = "r5k1/8/8/3p2p1/7n/8/8/1K5Q w - - 0 1";
/// The capture that stalemates: k7/8/1p6/1Q6/8/8/8/7K w.
const STALEMATE: &str = "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1";
/// The rook mate in two: d3c4, a5a4 forced, f6a6.
const ROOK_MATE: &str = "8/8/5R2/k7/8/3K4/8/8 w - - 0 1";

#[test]
fn a_capture_taken_back_past_the_depth_ends_where_the_material_is_the_score() -> Result<(), String>
{
    capture_taken_back(-100, "material")
}

/// The check above once the replay evaluates by `PeSTO`'s tables
/// (fisher-b2e.3): `7k/8/8/3p4/8/8/8/7K w`, after Qxd5 cxd5, evaluates to
/// -87 (expectations/piece-square-tables/pesto.py).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_capture_taken_back_past_the_depth_ends_where_the_evaluation_is_the_score() -> Result<(), String>
{
    capture_taken_back(-87, "evaluation")
}

fn capture_taken_back(end: i32, name: &str) -> Result<(), String> {
    // Qxd5 cxd5: no queen, one black pawn left.
    verify_past_the_horizon(&[], &chess(QUEEN)?, 1, end, ["d1d5", "c6d5"])?;
    assert_eq!(
        verify_past_the_horizon(&[], &chess(QUEEN)?, 1, 800, ["d1d5", "c6d5"]),
        Err(format!(
            "{QUEEN}: principal variation ends with {name} {end}, not the score 800"
        ))
    );
    // A search that stops at the horizon may not run past it.
    assert_eq!(
        verify_after(&[], &chess(QUEEN)?, 1, end, ["d1d5", "c6d5"]),
        Err(format!("{QUEEN}: principal variation exceeds depth 1"))
    );
    Ok(())
}

#[test]
fn past_the_depth_a_quiet_move_out_of_check_is_rejected() -> Result<(), String> {
    assert_eq!(
        verify_past_the_horizon(&[], &chess(QUEEN)?, 1, 700, ["d1d2", "h8g8"]),
        Err(format!(
            "{QUEEN}: principal variation plays h8g8 after 1 plies, past the horizon, \
             which is neither a capture nor a promotion to a queen, out of check"
        ))
    );
    Ok(())
}

#[test]
fn past_the_depth_a_side_in_check_plays_any_move_and_may_not_stand_pat() -> Result<(), String> {
    side_in_check_plays_any_move(500)
}

/// The check above once the replay evaluates by `PeSTO`'s tables
/// (fisher-b2e.3): after Qxd5+ Kh7 Qxa8, `Q7/7k/8/6p1/7n/8/8/1K6 b`
/// evaluates to -555 for Black, so cp 555 for White (pesto.py).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn past_the_depth_a_side_in_check_plays_any_move_and_may_not_stand_pat_under_the_tables()
-> Result<(), String> {
    side_in_check_plays_any_move(555)
}

fn side_in_check_plays_any_move(end: i32) -> Result<(), String> {
    // Qxd5+ Kh7 Qxa8: the king's move is quiet, and in check.
    verify_past_the_horizon(&[], &chess(CHECK)?, 1, end, ["h1d5", "g8h7", "d5a8"])?;
    assert_eq!(
        verify_past_the_horizon(&[], &chess(CHECK)?, 1, 0, ["h1d5"]),
        Err(format!(
            "{CHECK}: principal variation ends in check after 1 plies, \
             where the side to move may not stand pat"
        ))
    );
    Ok(())
}

#[test]
fn past_the_depth_a_stalemate_scores_0() -> Result<(), String> {
    stalemate_scores_0(900)
}

/// The check above once the replay evaluates by `PeSTO`'s tables
/// (fisher-b2e.3): stopping at the horizon, the stalemate
/// `k7/8/1Q6/8/8/8/8/7K b` is scored by its evaluation, -966 for Black, so
/// cp 966 for White (pesto.py).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn past_the_depth_a_stalemate_scores_0_under_the_tables() -> Result<(), String> {
    stalemate_scores_0(966)
}

fn stalemate_scores_0(at_the_horizon: i32) -> Result<(), String> {
    verify_past_the_horizon(&[], &chess(STALEMATE)?, 1, 0, ["b5b6"])?;
    assert_eq!(
        verify_past_the_horizon(&[], &chess(STALEMATE)?, 1, 900, ["b5b6"]),
        Err(format!(
            "{STALEMATE}: principal variation ends in stalemate after 1 plies, \
             so the score is 0, not 900"
        ))
    );
    // Stopping at the horizon, the stalemate is scored by the evaluation.
    verify_after(&[], &chess(STALEMATE)?, 1, at_the_horizon, ["b5b6"])?;
    Ok(())
}

#[test]
fn a_checkmate_at_the_horizon_is_a_mate_score() -> Result<(), String> {
    let mate = MATE_SCORE - 3;
    let line = ["d3c4", "a5a4", "f6a6"];
    verify_past_the_horizon(&[], &chess(ROOK_MATE)?, 3, mate, line)?;
    assert_eq!(
        verify(&chess(ROOK_MATE)?, 3, mate, line),
        Err(format!(
            "{ROOK_MATE}: principal variation does not end in the reported mate"
        ))
    );
    assert_eq!(
        verify_past_the_horizon(&[], &chess(ROOK_MATE)?, 3, 500, line),
        Err(format!(
            "{ROOK_MATE}: principal variation ends in checkmate after 3 plies, \
             so the score is a mate, not 500"
        ))
    );
    Ok(())
}

/// The clock reaches 100 on Qd4: a draw by rule. Bxd4 would then leave
/// insufficient material, which also scores 0.
const FIFTY: &str = "7k/6b1/8/8/8/8/8/K2Q4 w - - 99 1";

#[test]
fn a_variation_stops_at_a_draw_by_rule() -> Result<(), String> {
    verify_past_the_horizon(&[], &chess(FIFTY)?, 1, 0, ["d1d4"])?;
    verify_after(&[], &chess(FIFTY)?, 1, 0, ["d1d4"])?;
    let expected = Err(format!(
        "{FIFTY}: principal variation continues after a draw by rule after 1 plies"
    ));
    assert_eq!(
        verify_past_the_horizon(&[], &chess(FIFTY)?, 1, 0, ["d1d4", "g7d4"]),
        expected
    );
    // A search that stops at the horizon may still go on (fisher-1ei).
    verify_after(&[], &chess(FIFTY)?, 2, 0, ["d1d4", "g7d4"])?;
    Ok(())
}

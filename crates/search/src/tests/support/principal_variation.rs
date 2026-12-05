#![cfg(test)]
//! Replays a principal variation with shakmaty and checks the property of D5
//! in fisher-r6y, with the draws by rule of D119 and, given tables, the
//! table positions of D128. It uses no part of fisher.
//!
//! The forms named `..._past_the_horizon` replay a variation of a search
//! that looks past the horizon (fisher-esh.2, D141 to D143); the others
//! replay one that stops at it.
//!
//! A variation that ends at neither a draw, a table position, a checkmate
//! nor a stalemate ends where the evaluation equals the score (D5's fourth
//! check, as D166 words it). [`EVALUATE_BY_TABLES`] says which: the
//! material count until fisher-b2e.4 switches it to `PeSTO`'s tables
//! (fisher-b2e.2, D162).

use shakmaty::{Chess, EnPassantMode, Move, Position as _, Role, fen::Fen, uci::UciMove};

use super::draw_rules::drawn_by_rule;

#[path = "piece_square_tables.rs"]
pub(crate) mod piece_square_tables;

/// The switch of fisher-b2e.2: false while the search evaluates by the
/// material count, as today; fisher-b2e.4 sets it when the search evaluates
/// by `PeSTO`'s tables, read from `expectations/piece-square-tables/pesto.tsv`.
const EVALUATE_BY_TABLES: bool = false;

/// The evaluation a variation's end is checked against, for its side to
/// move, and the word a failure uses for it.
fn evaluation(position: &Chess) -> Result<(i32, &'static str), String> {
    if EVALUATE_BY_TABLES {
        Ok((piece_square_tables::evaluation(position)?, "evaluation"))
    } else {
        Ok((material(position), "material"))
    }
}

/// The magnitude of a score for checkmate at the root. A score for checkmate
/// `plies` away is `MATE_SCORE - plies`, signed for the root's side to move.
/// It is greater than any evaluation, even with promotions.
pub(super) const MATE_SCORE: i32 = 100_000;

/// Checks `variation` from a position given alone, with no earlier positions.
pub(super) fn verify(
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_after(&[], start, depth, score, variation)
}

/// Checks that every move of `variation` is legal in turn, and that the
/// variation supports `score`, from the side to move at `start`. `earlier`
/// holds the positions of the game before `start`, oldest first.
///
/// - a variation that ends at a draw by rule (fisher-r6y D119), at the depth
///   or before it, has a score of 0;
/// - any other variation of `depth` plies ends where the evaluation
///   ([`evaluation`]) equals the score;
/// - a shorter one ends in checkmate at the reported distance, or in stalemate
///   with a score of 0.
pub(super) fn verify_after(
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_with_tables(|_, _| None, earlier, start, depth, score, variation)
}

/// `verify_after` with the Syzygy tables of fisher-r6y D128 (fisher-wkh.4):
/// a variation may also end before the depth, with a remaining depth of at
/// least one ply, at a position that is neither checkmate nor stalemate and
/// for which `table_score` gives the table's score `ply` plies from `start`,
/// from the side to move there. Its score is then exactly that one, signed for
/// the side to move at `start`. A checkmate inside the depth still ends where
/// the mate is, with a mate score. With no table, or when D137 turns probing
/// off because `start` is in the tables (`table_rules::probes_inside`),
/// `table_score` gives `None` and this is `verify_after`.
pub(super) fn verify_with_tables(
    table_score: impl Fn(&Chess, u8) -> Option<i32>,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_drawn_by(
        drawn_by_rule,
        table_score,
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// `verify_with_tables` with the draws decided by `drawn_by`, which sees the
/// positions of the game, oldest first.
pub(super) fn verify_drawn_by(
    drawn_by: impl Fn(&[Chess]) -> bool,
    table_score: impl Fn(&Chess, u8) -> Option<i32>,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    replay(
        Horizon::Stops,
        drawn_by,
        table_score,
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// `verify_drawn_by` for a search that looks past the horizon (D141 to
/// D143). The variation may run past the depth:
///
/// - each move played from a position at the depth or past it is in the
///   Capture group (a capture, en passant included, or a promotion to a
///   queen), unless that position is in check;
/// - a checkmate ends it at the reported mate distance, at the depth or past
///   it too, and a stalemate with a score of 0;
/// - any other variation of `depth` plies or more ends at a position whose
///   side to move is not in check, since a side in check may not stand pat,
///   where the evaluation ([`evaluation`]) equals the score.
///
/// A draw by rule and a table position end it as in `verify_drawn_by`.
pub(super) fn verify_past_the_horizon_drawn_by(
    drawn_by: impl Fn(&[Chess]) -> bool,
    table_score: impl Fn(&Chess, u8) -> Option<i32>,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    replay(
        Horizon::LookedPast,
        drawn_by,
        table_score,
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// `verify_past_the_horizon_drawn_by` with the draws by rule of D119 and no
/// table.
pub(super) fn verify_past_the_horizon(
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_past_the_horizon_drawn_by(
        drawn_by_rule,
        |_, _| None,
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// Whether the search that gave the variation stops at the horizon or looks
/// past it.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Horizon {
    Stops,
    LookedPast,
}

#[expect(
    clippy::too_many_arguments,
    reason = "the replay's public forms each fix some of these"
)]
fn replay(
    horizon: Horizon,
    drawn_by: impl Fn(&[Chess]) -> bool,
    table_score: impl Fn(&Chess, u8) -> Option<i32>,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    let fen = Fen::from_position(start, EnPassantMode::Always);
    let mut game: Vec<_> = earlier.iter().chain([start]).cloned().collect();
    let mut position = start.clone();
    let mut ply = 0;
    let mut drawn = false;
    for movement in variation {
        let text = movement.as_ref();
        // A draw by rule ends the variation, as it ends the walk.
        // TODO(fisher-1ei): reject it for a search that stops at the horizon
        // too, once the tests whose stand-in knows no draw are moved.
        if drawn && horizon == Horizon::LookedPast {
            return Err(format!(
                "{fen}: principal variation continues after a draw by rule after {ply} plies"
            ));
        }
        let legal = position
            .legal_moves()
            .into_iter()
            .find(|&legal| UciMove::from_standard(legal).to_string() == text)
            .ok_or_else(|| {
                format!("{fen}: illegal principal variation move {text} after {ply} plies")
            })?;
        if ply >= depth {
            past_the_horizon_move(horizon, &fen, &position, legal, ply, depth)?;
        }
        position.play_unchecked(legal);
        ply += 1;
        game.push(position.clone());
        drawn = drawn_by(&game);
    }

    if drawn {
        return if score == 0 {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation ends at a draw by rule after {ply} plies, \
                 so the score is 0, not {score}"
            ))
        };
    }
    // A checkmate or a stalemate ends the variation whatever a table says.
    let terminal = position.is_checkmate() || position.is_stalemate();
    if let Some(at_end) = (!terminal && ply > 0 && ply < depth)
        .then(|| table_score(&position, ply))
        .flatten()
    {
        let expected = if ply.is_multiple_of(2) {
            at_end
        } else {
            -at_end
        };
        return if score == expected {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation ends at a table position after {ply} plies, \
                 so the score is {expected}, not {score}"
            ))
        };
    }
    verify_end(horizon, &fen, &position, ply, depth, score)
}

/// The end of a variation that is no draw by rule and no table position:
/// a checkmate at the reported distance, a stalemate with a score of 0, or
/// the position whose evaluation ([`evaluation`]) is the score.
fn verify_end(
    horizon: Horizon,
    fen: &Fen,
    position: &Chess,
    ply: u8,
    depth: u8,
    score: i32,
) -> Result<(), String> {
    if is_mate(score) {
        let expected = MATE_SCORE - score.abs();
        if i32::from(ply) != expected {
            return Err(format!(
                "{fen}: principal variation expected {expected} plies, got {ply}"
            ));
        }
        let at_the_horizon = ply == depth && horizon == Horizon::Stops;
        if at_the_horizon || !position.is_checkmate() || (score < 0) != ply.is_multiple_of(2) {
            return Err(format!(
                "{fen}: principal variation does not end in the reported mate"
            ));
        }
    } else if ply < depth {
        if !(score == 0 && position.is_stalemate()) {
            return Err(format!(
                "{fen}: principal variation expected {depth} plies, got {ply}"
            ));
        }
    } else if position.is_stalemate() && horizon == Horizon::LookedPast {
        if score != 0 {
            return Err(format!(
                "{fen}: principal variation ends in stalemate after {ply} plies, \
                 so the score is 0, not {score}"
            ));
        }
    } else {
        if position.is_checkmate() && horizon == Horizon::LookedPast {
            return Err(format!(
                "{fen}: principal variation ends in checkmate after {ply} plies, \
                 so the score is a mate, not {score}"
            ));
        }
        if position.is_check() && horizon == Horizon::LookedPast {
            return Err(format!(
                "{fen}: principal variation ends in check after {ply} plies, \
                 where the side to move may not stand pat"
            ));
        }
        let (at_end, name) = evaluation(position)?;
        let from_start = if ply.is_multiple_of(2) {
            at_end
        } else {
            -at_end
        };
        if from_start != score {
            return Err(format!(
                "{fen}: principal variation ends with {name} {from_start}, not the score {score}"
            ));
        }
    }
    Ok(())
}

/// A move played from `position`, `ply` plies from the start, at the depth
/// or past it: none when the search stops at the horizon, and a move of the
/// Capture group, or any move in check, when it looks past it.
fn past_the_horizon_move(
    horizon: Horizon,
    fen: &Fen,
    position: &Chess,
    legal: Move,
    ply: u8,
    depth: u8,
) -> Result<(), String> {
    if horizon == Horizon::Stops {
        return Err(format!("{fen}: principal variation exceeds depth {depth}"));
    }
    let capture_group = legal.is_capture() || legal.promotion() == Some(Role::Queen);
    if capture_group || position.is_check() {
        Ok(())
    } else {
        Err(format!(
            "{fen}: principal variation plays {} after {ply} plies, past the horizon, \
             which is neither a capture nor a promotion to a queen, out of check",
            UciMove::from_standard(legal)
        ))
    }
}

fn is_mate(score: i32) -> bool {
    score.unsigned_abs() >= (MATE_SCORE - i32::from(u8::MAX)).unsigned_abs()
}

/// The material count for the side to move, in centipawns.
fn material(position: &Chess) -> i32 {
    [
        (Role::Pawn, 100),
        (Role::Knight, 300),
        (Role::Bishop, 300),
        (Role::Rook, 500),
        (Role::Queen, 900),
    ]
    .into_iter()
    .map(|(kind, value)| {
        let ours: i32 = position.our(kind).into_iter().map(|_| value).sum();
        let theirs: i32 = position.their(kind).into_iter().map(|_| value).sum();
        ours - theirs
    })
    .sum()
}

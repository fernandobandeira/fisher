//! Replays a principal variation with shakmaty under D5 in fisher-r6y, with
//! the draws by rule of D119 and D120. Whether a position is drawn is
//! shakmaty's answer: no part of fisher decides it.
//!
//! `verify_with_tables` also accepts a variation that ends at a position the
//! Syzygy tables may hold (fisher-r6y D128, fisher-wkh.4). The runner reads
//! no table, so it checks only the form of the score there; the session's
//! literal score, from the reference in the tests of `search`, is the
//! expected value.

use std::num::NonZeroU32;

use shakmaty::{Chess, EnPassantMode, Position as _, Role, Setup, fen::Fen};

use super::reference_move;

/// The magnitude of a score for checkmate at the root. A score for checkmate
/// `plies` away is `MATE_SCORE - plies`, signed for the root's side to move.
/// It is greater than any material difference, even with promotions.
pub(super) const MATE_SCORE: i32 = 100_000;

/// A win the tables give at `ply` plies from the root scores
/// `TABLE_WIN - ply`, as Stockfish 19 writes it (`TB_CP`, `src/uci.cpp` line
/// 567 at `sf_19`).
pub(super) const TABLE_WIN: i32 = 20_000;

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
/// holds the positions of the game before `start`, oldest first: those the
/// moves of the `position` command pass through.
///
/// - a variation that ends at a draw by rule, at the depth or before it, has
///   a score of 0;
/// - any other variation of `depth` plies ends where the material count
///   equals the score;
/// - a shorter one ends in checkmate at the reported distance, or in stalemate
///   with a score of 0.
pub(super) fn verify_after(
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_under(None, earlier, start, depth, score, variation)
}

/// `verify_after` while tables of up to `largest` pieces are loaded. A
/// variation may also end before the depth, at a position with no more
/// pieces than `largest`, a halfmove clock of 0 and no castling right (D128's
/// conditions for a probe). Its score is then a table's score at that ply: 0
/// for a draw, 1 or -1 for a cursed win or a blessed loss, or
/// `TABLE_WIN - ply` for a win or a loss, with either sign. A checkmate inside
/// the depth still ends where the mate is.
pub(super) fn verify_with_tables(
    largest: usize,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_under(Some(largest), earlier, start, depth, score, variation)
}

fn verify_under(
    largest: Option<usize>,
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
        // TODO(fisher-1ei): reject a variation that continues past a draw by rule.
        let legal = reference_move(&position, text).ok_or_else(|| {
            format!("{fen}: illegal principal variation move {text} after {ply} plies")
        })?;
        position.play_unchecked(legal);
        ply += 1;
        if ply > depth {
            return Err(format!("{fen}: principal variation exceeds depth {depth}"));
        }
        game.push(position.clone());
        drawn = drawn_by_rule(&game);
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
    let at_table = largest.is_some_and(|largest| {
        ply > 0
            && ply < depth
            && position.board().occupied().count() <= largest
            && position.halfmoves() == 0
            && position.castles().castling_rights().is_empty()
    });
    if at_table && !is_mate(score) {
        let win = TABLE_WIN - i32::from(ply);
        return if [-1, 0, 1, win, -win].contains(&score) {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation ends at a table position after {ply} plies, \
                 so the score is 0, 1, -1 or {win} with either sign, not {score}"
            ))
        };
    }
    if is_mate(score) {
        let expected = MATE_SCORE - score.abs();
        if i32::from(ply) != expected {
            return Err(format!(
                "{fen}: principal variation expected {expected} plies, got {ply}"
            ));
        }
        if ply == depth || !position.is_checkmate() || (score < 0) != ply.is_multiple_of(2) {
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
    } else {
        let at_end = material(&position);
        let from_start = if ply.is_multiple_of(2) {
            at_end
        } else {
            -at_end
        };
        if from_start != score {
            return Err(format!(
                "{fen}: principal variation ends with material {from_start}, not the score {score}"
            ));
        }
    }
    Ok(())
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

/// What article 9.2.3 of the FIDE Laws of Chess compares: shakmaty's setup
/// of a position (the pieces on their squares, the side to move, the
/// castling rights) with an en passant square only where an en passant
/// capture is legal, and without the halfmove clock and fullmove number.
fn sameness(position: &Chess) -> Setup {
    let mut setup = position.to_setup(EnPassantMode::Legal);
    setup.halfmoves = 0;
    setup.fullmoves = NonZeroU32::MIN;
    setup
}

/// D119 for the newest position of `game`, which holds the positions of a
/// game, oldest first: its third occurrence; a halfmove clock of 100 or more
/// unless the side to move is checkmated; or insufficient material, in the
/// cases of D120 that shakmaty answers.
fn drawn_by_rule(game: &[Chess]) -> bool {
    let Some((newest, before)) = game.split_last() else {
        return false;
    };
    let newest_sameness = sameness(newest);
    let occurrences = 1 + before
        .iter()
        .filter(|&earlier| sameness(earlier) == newest_sameness)
        .count();
    occurrences >= 3
        || (newest.halfmoves() >= 100 && !newest.is_checkmate())
        || newest.is_insufficient_material()
}

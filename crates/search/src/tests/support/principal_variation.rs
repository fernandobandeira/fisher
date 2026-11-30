#![cfg(test)]
//! Replays a principal variation with shakmaty and checks the property of D5
//! in fisher-r6y, with the draws by rule of D119 and, given tables, the
//! table positions of D128. It uses no part of fisher.

use shakmaty::{Chess, EnPassantMode, Position as _, Role, fen::Fen, uci::UciMove};

use super::draw_rules::drawn_by_rule;

/// The magnitude of a score for checkmate at the root. A score for checkmate
/// `plies` away is `MATE_SCORE - plies`, signed for the root's side to move.
/// It is greater than any material difference, even with promotions.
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
    let fen = Fen::from_position(start, EnPassantMode::Always);
    let mut game: Vec<_> = earlier.iter().chain([start]).cloned().collect();
    let mut position = start.clone();
    let mut ply = 0;
    let mut drawn = false;
    for movement in variation {
        let text = movement.as_ref();
        // TODO(fisher-1ei): reject a variation that continues past a draw by rule.
        let legal = position
            .legal_moves()
            .into_iter()
            .find(|&legal| UciMove::from_standard(legal).to_string() == text)
            .ok_or_else(|| {
                format!("{fen}: illegal principal variation move {text} after {ply} plies")
            })?;
        position.play_unchecked(legal);
        ply += 1;
        if ply > depth {
            return Err(format!("{fen}: principal variation exceeds depth {depth}"));
        }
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

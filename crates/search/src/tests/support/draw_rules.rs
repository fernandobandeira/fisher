#![cfg(test)]
//! The draws by rule of fisher-r6y D119 and D120, decided by shakmaty. It
//! uses no part of fisher: not the position hash, and not the draw code of
//! `rules` or `search`.

use std::num::NonZeroU32;

use shakmaty::{Chess, EnPassantMode, Position as _, Setup};

/// What article 9.2.3 of the FIDE Laws of Chess compares: shakmaty's setup
/// of a position (the pieces on their squares, the side to move, the
/// castling rights) with an en passant square only where an en passant
/// capture is legal, and without the halfmove clock and fullmove number.
pub(super) fn sameness(position: &Chess) -> Setup {
    let mut setup = position.to_setup(EnPassantMode::Legal);
    setup.halfmoves = 0;
    setup.fullmoves = NonZeroU32::MIN;
    setup
}

/// The newest position of `game` occurs for at least the third time in it
/// (article 9.2). `game` holds the positions of a game, oldest first.
pub(super) fn third_occurrence(game: &[Chess]) -> bool {
    game.split_last().is_some_and(|(newest, before)| {
        let newest = sameness(newest);
        before
            .iter()
            .filter(|&earlier| sameness(earlier) == newest)
            .count()
            >= 2
    })
}

/// A halfmove clock of 100 or more, unless the side to move is checkmated:
/// a checkmate on that move stands (articles 9.3 and 5.1.1).
pub(super) fn fifty_move_rule(position: &Chess) -> bool {
    position.halfmoves() >= 100 && !position.is_checkmate()
}

/// Neither color has the material to checkmate, in the cases D120 names:
/// shakmaty's answer.
pub(super) fn insufficient_material(position: &Chess) -> bool {
    position.is_insufficient_material()
}

/// D119 at a position other than the root: whether the newest position of
/// `game` scores 0. `game` holds the positions of a game, oldest first.
pub(super) fn drawn_by_rule(game: &[Chess]) -> bool {
    game.last().is_some_and(|position| {
        third_occurrence(game) || fifty_move_rule(position) || insufficient_material(position)
    })
}

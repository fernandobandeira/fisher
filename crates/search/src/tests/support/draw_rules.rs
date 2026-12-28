#![cfg(test)]
//! The draws by rule of fisher-r6y D119 and D120, decided by shakmaty. It
//! uses no part of fisher: not the position hash, and not the draw code of
//! `rules` or `search`.

use shakmaty::{Chess, Position as _};

/// The newest position of `game` occurs for at least the third time in it
/// (article 9.2). `game` holds the positions of a game, oldest first.
pub(super) fn third_occurrence(game: &[Chess]) -> bool {
    game.split_last().is_some_and(|(newest, before)| {
        // Chess equality uses legal en passant and ignores the move counters,
        // as article 9.2.3 requires.
        before.iter().filter(|&earlier| earlier == newest).count() >= 2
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

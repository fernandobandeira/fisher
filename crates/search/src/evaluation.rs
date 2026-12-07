use rules::{Color, PieceKind, Position, Square};

mod pesto;

use pesto::{BISHOP, KING, KNIGHT, MAX_GAME_PHASE, PAWN, QUEEN, ROOK};

/// Evaluates from the side to move's view, mixing the opening and endgame
/// totals by the game phase. Integer division truncates toward zero.
pub(super) fn evaluate(position: &Position) -> i32 {
    let side_to_move = position.side_to_move();
    let mut opening = 0;
    let mut endgame = 0;
    let mut game_phase = 0;
    // Square::all starts at a1 and the tables start at a8. Mirror the rank
    // for White. For Black that mirror cancels the mirror of the table.
    for (from_a1, square) in Square::all().enumerate() {
        let Some(piece) = position.piece_at(square) else {
            continue;
        };
        let entry = match piece.color() {
            Color::White => from_a1 ^ 0b11_1000,
            Color::Black => from_a1,
        };
        let values = match piece.kind() {
            PieceKind::Pawn => &PAWN,
            PieceKind::Knight => &KNIGHT,
            PieceKind::Bishop => &BISHOP,
            PieceKind::Rook => &ROOK,
            PieceKind::Queen => &QUEEN,
            PieceKind::King => &KING,
        };
        let sign = if piece.color() == side_to_move { 1 } else { -1 };
        let opening_entry = values.opening_table.get(entry).copied().unwrap_or_default();
        let endgame_entry = values.endgame_table.get(entry).copied().unwrap_or_default();
        opening += sign * (values.opening_value + opening_entry);
        endgame += sign * (values.endgame_value + endgame_entry);
        game_phase += values.game_phase_weight;
    }
    let game_phase = game_phase.min(MAX_GAME_PHASE);
    (opening * game_phase + endgame * (MAX_GAME_PHASE - game_phase)) / MAX_GAME_PHASE
}

#[cfg(test)]
mod tests;

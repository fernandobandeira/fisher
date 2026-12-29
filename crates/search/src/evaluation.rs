use rules::{Color, Piece, PieceKind, Position, Square};

mod pesto;

use pesto::{BISHOP, KING, KNIGHT, MAX_GAME_PHASE, PAWN, QUEEN, ROOK};

/// Evaluates from the side to move's view, mixing the opening and endgame
/// totals by the game phase. Integer division truncates toward zero.
pub(super) fn evaluate(position: &Position) -> i32 {
    let mut evaluation = Evaluation::default();
    for (square, piece) in pieces(position) {
        evaluation.add(square, piece, position.side_to_move());
    }
    evaluation.centipawns()
}

fn pieces(position: &Position) -> impl Iterator<Item = (usize, Piece)> + '_ {
    Square::all()
        .enumerate()
        .filter_map(|(index, square)| position.piece_at(square).map(|piece| (index, piece)))
}

#[derive(Default)]
struct Evaluation {
    opening: i32,
    endgame: i32,
    game_phase: i32,
}

impl Evaluation {
    fn add(&mut self, from_a1: usize, piece: Piece, side_to_move: Color) {
        // Square::all starts at a1 and the tables start at a8. Mirror the rank
        // for White. For Black that mirror cancels the mirror of the table.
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
        self.opening += sign * (values.opening_value + opening_entry);
        self.endgame += sign * (values.endgame_value + endgame_entry);
        self.game_phase += values.game_phase_weight;
    }

    fn centipawns(&self) -> i32 {
        let game_phase = self.game_phase.min(MAX_GAME_PHASE);
        (self.opening * game_phase + self.endgame * (MAX_GAME_PHASE - game_phase)) / MAX_GAME_PHASE
    }
}

#[cfg(test)]
mod tests;

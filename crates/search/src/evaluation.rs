use rules::{Color, Move, Piece, PieceKind, Position, Square};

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

/// Predicts the evaluation for the mover and whether the move gives check.
/// Only the square of a moved piece changes in this view of a legal quiet
/// move without promotion. Castling changes the squares of two pieces.
pub(super) fn predict_quiet_move(position: &Position, movement: Move) -> (i32, bool) {
    let from = Square::all()
        .take_while(|&square| square != movement.from())
        .count();
    let to = Square::all()
        .take_while(|&square| square != movement.to())
        .count();
    let king_move = position
        .piece_at(movement.from())
        .is_some_and(|piece| piece.kind() == PieceKind::King);
    // A legal king move from the e-file to the g- or c-file is castling.
    let rook_move = match (king_move, from % 8, to % 8) {
        (true, 4, 6) => Some((from + 3, from + 1)),
        (true, 4, 2) => Some((from - 4, from - 1)),
        _ => None,
    };
    let mut evaluation = Evaluation::default();
    let moved_pieces = pieces(position).map(|(square, piece)| {
        let square = if square == from {
            to
        } else if let Some((rook_from, rook_to)) = rook_move
            && square == rook_from
        {
            rook_to
        } else {
            square
        };
        evaluation.add(square, piece, position.side_to_move());
        (square, piece)
    });
    let gives_check = crate::move_order::gives_check_from_pieces(position, moved_pieces);
    (evaluation.centipawns(), gives_check)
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

use std::ops::BitOr;

use rules::{Color, Move, Piece, PieceKind, Position, Promotion, Square};

mod attacks;
#[cfg(test)]
mod tests;

use attacks::BoardSquare;

/// Piece sets for the original position. During one exchange every square
/// other than the destination either keeps its original piece or is vacated.
pub(super) struct ExchangePosition {
    occupied: u64,
    white: u64,
    black: u64,
    pieces: Pieces,
    side: Color,
    en_passant: Option<Square>,
}

#[derive(Default)]
struct Pieces {
    pawns: u64,
    knights: u64,
    bishops: u64,
    rooks: u64,
    queens: u64,
    kings: u64,
}

impl Pieces {
    fn insert(&mut self, kind: PieceKind, square: u64) {
        match kind {
            PieceKind::Pawn => self.pawns |= square,
            PieceKind::Knight => self.knights |= square,
            PieceKind::Bishop => self.bishops |= square,
            PieceKind::Rook => self.rooks |= square,
            PieceKind::Queen => self.queens |= square,
            PieceKind::King => self.kings |= square,
        }
    }
}

impl ExchangePosition {
    pub(super) fn new(position: &Position) -> Self {
        Self::from_pieces(
            position,
            Square::all().enumerate().filter_map(|(index, square)| {
                position.piece_at(square).map(|piece| (index, piece))
            }),
        )
    }

    fn from_pieces(position: &Position, pieces: impl Iterator<Item = (usize, Piece)>) -> Self {
        let mut result = Self {
            occupied: 0,
            white: 0,
            black: 0,
            pieces: Pieces::default(),
            side: position.side_to_move(),
            en_passant: position.en_passant_square(),
        };
        for (square, piece) in pieces {
            let bit = 1 << square;
            result.occupied |= bit;
            match piece.color() {
                Color::White => result.white |= bit,
                Color::Black => result.black |= bit,
            }
            result.pieces.insert(piece.kind(), bit);
        }
        result
    }

    pub(super) fn gives_check(
        position: &Position,
        pieces: impl Iterator<Item = (usize, Piece)>,
    ) -> bool {
        let updated = Self::from_pieces(position, pieces);
        let mover = updated.side;
        let king = BoardSquare::king(updated.pieces.kings & updated.color(opposite(mover)));
        updated.attackers(king, mover, updated.occupied, king) != 0
    }

    /// Value of a legal capture, including the forced first move.
    pub(super) fn value(&self, movement: Move, taking: PieceKind, taken: PieceKind) -> i32 {
        let Some(taken) = material(taken) else {
            unreachable!("a legal capture never takes a king");
        };
        let Some((arriving, bonus)) = arriving_material(taking, movement.promotion()) else {
            return taken;
        };
        let target = BoardSquare::named(movement.to());
        let exchange = Exchange {
            position: self,
            target,
        };
        let occupied = self.occupied_after_capture(movement, target);
        taken + bonus - exchange.recapture(opposite(self.side), occupied, arriving)
    }

    fn occupied_after_capture(&self, movement: Move, target: BoardSquare) -> u64 {
        let origin = BoardSquare::named(movement.from()).number();
        let target = target.number();
        let occupied = (self.occupied & !(1 << origin)) | (1 << target);
        // An en passant target is empty, so no other legal capture can end there.
        if self.en_passant != Some(movement.to()) {
            return occupied;
        }
        // The pawn taken en passant is one rank behind the destination.
        let pawn = match self.side {
            Color::White => target - 8,
            Color::Black => target + 8,
        };
        occupied & !(1 << pawn)
    }

    fn color(&self, color: Color) -> u64 {
        match color {
            Color::White => self.white,
            Color::Black => self.black,
        }
    }

    fn attackers(
        &self,
        square: BoardSquare,
        color: Color,
        occupied: u64,
        target: BoardSquare,
    ) -> u64 {
        let attacks = square.attacks();
        let available = self.color(color) & occupied & !(1 << target.number());
        let diagonal = attacks.diagonals.first_pieces(occupied);
        let straight = attacks.straights.first_pieces(occupied);
        let attacks_by_kind = [
            (attacks.pawns(color), self.pieces.pawns),
            (attacks.knights, self.pieces.knights),
            (attacks.kings, self.pieces.kings),
            (diagonal, self.pieces.bishops),
            (straight, self.pieces.rooks),
            (diagonal, self.pieces.queens),
            (straight, self.pieces.queens),
        ];
        let attackers = attacks_by_kind
            .into_iter()
            .map(|(attacks, pieces)| attacks & pieces)
            .fold(0, BitOr::bitor);
        available & attackers
    }
}

struct Exchange<'a> {
    position: &'a ExchangePosition,
    target: BoardSquare,
}

impl Exchange<'_> {
    fn recapture(&self, color: Color, occupied: u64, taken: i32) -> i32 {
        let candidates = self
            .position
            .attackers(self.target, color, occupied, self.target);
        let Some((from, kind)) = self.least_valuable(candidates, color, occupied) else {
            return 0;
        };
        let promotion = recapture_promotion(kind, self.target.number(), color);
        let Some((arriving, bonus)) = arriving_material(kind, promotion) else {
            return taken;
        };
        let reply = self.recapture(opposite(color), occupied & !from, arriving);
        (taken + bonus - reply).max(0)
    }

    fn least_valuable(
        &self,
        candidates: u64,
        color: Color,
        occupied: u64,
    ) -> Option<(u64, PieceKind)> {
        if candidates == 0 {
            return None;
        }
        let pieces = &self.position.pieces;
        let king = BoardSquare::king(pieces.kings & self.position.color(color));
        // Only the value of the piece on the destination matters to the
        // next capture. Knights and bishops share one value and one group.
        let knights_and_bishops = [pieces.knights, pieces.bishops]
            .into_iter()
            .fold(0, BitOr::bitor);
        let groups = [
            (PieceKind::Pawn, pieces.pawns),
            (PieceKind::Knight, knights_and_bishops),
            (PieceKind::Rook, pieces.rooks),
            (PieceKind::Queen, pieces.queens),
            (PieceKind::King, pieces.kings),
        ];
        for (kind, group) in groups {
            let king = if kind == PieceKind::King {
                self.target
            } else {
                king
            };
            if let Some(origin) = self.legal_origin(group & candidates, king, color, occupied) {
                return Some((origin, kind));
            }
        }
        None
    }

    fn legal_origin(
        &self,
        mut candidates: u64,
        king: BoardSquare,
        color: Color,
        occupied: u64,
    ) -> Option<u64> {
        for _ in 1..=candidates.count_ones() {
            let origin = candidates.isolate_lowest_one();
            // The new piece on the destination belongs to the side whose king
            // we check. Its square still blocks attacks through it.
            if self
                .position
                .attackers(king, opposite(color), occupied & !origin, self.target)
                == 0
            {
                return Some(origin);
            }
            candidates &= !origin;
        }
        None
    }
}

fn recapture_promotion(kind: PieceKind, target: u32, color: Color) -> Option<Promotion> {
    let last_rank = if color == Color::White { 7 } else { 0 };
    (kind == PieceKind::Pawn && target / 8 == last_rank).then_some(Promotion::Queen)
}

const PAWN: i32 = 100;
const KNIGHT_OR_BISHOP: i32 = 300;
const ROOK: i32 = 500;
const QUEEN: i32 = 900;

fn arriving_material(kind: PieceKind, promotion: Option<Promotion>) -> Option<(i32, i32)> {
    let value = match promotion {
        Some(Promotion::Knight | Promotion::Bishop) => KNIGHT_OR_BISHOP,
        Some(Promotion::Rook) => ROOK,
        Some(Promotion::Queen) => QUEEN,
        None => return material(kind).map(|value| (value, 0)),
    };
    Some((value, value - PAWN))
}

fn material(kind: PieceKind) -> Option<i32> {
    match kind {
        PieceKind::Pawn => Some(PAWN),
        PieceKind::Knight | PieceKind::Bishop => Some(KNIGHT_OR_BISHOP),
        PieceKind::Rook => Some(ROOK),
        PieceKind::Queen => Some(QUEEN),
        PieceKind::King => None,
    }
}

fn opposite(color: Color) -> Color {
    match color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    }
}

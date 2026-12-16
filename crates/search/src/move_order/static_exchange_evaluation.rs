use std::{ops::BitOr, sync::LazyLock};

use rules::{Color, Move, PieceKind, Position, Promotion, Square};

mod attacks;
#[cfg(test)]
mod tests;

use attacks::Attacks;

/// Piece sets for the original position. During one exchange every square
/// other than the destination either keeps its original piece or is vacated.
pub(super) struct ExchangePosition {
    occupied: u64,
    white: u64,
    black: u64,
    kinds: [u64; 6],
    side: Color,
    en_passant: Option<Square>,
}

static ATTACKS: LazyLock<[Attacks; 64]> = LazyLock::new(|| std::array::from_fn(Attacks::new));

impl ExchangePosition {
    pub(super) fn new(position: &Position) -> Self {
        let mut result = Self {
            occupied: 0,
            white: 0,
            black: 0,
            kinds: [0; 6],
            side: position.side_to_move(),
            en_passant: position.en_passant_square(),
        };
        for (square, named) in Square::all().enumerate() {
            if let Some(piece) = position.piece_at(named) {
                let bit = 1 << square;
                result.occupied |= bit;
                match piece.color() {
                    Color::White => result.white |= bit,
                    Color::Black => result.black |= bit,
                }
                if let Some(kind) = result.kinds.get_mut(kind_index(piece.kind())) {
                    *kind |= bit;
                }
            }
        }
        result
    }

    /// Value of a legal capture, including the forced first move.
    pub(super) fn value(&self, movement: Move, taking: PieceKind, taken: PieceKind) -> i32 {
        let (arriving, bonus) = promotion_gain(taking, movement.promotion());
        let first_gain = material(taken) + bonus;
        if taking == PieceKind::King {
            return first_gain;
        }
        let target = square_number(movement.to());
        let exchange = Exchange {
            position: self,
            target,
        };
        let occupied = self.occupied_after_capture(movement, target);
        first_gain - exchange.recapture(opposite(self.side), occupied, material(arriving))
    }

    fn occupied_after_capture(&self, movement: Move, target: usize) -> u64 {
        let origin = square_number(movement.from());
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

    fn pieces(&self, kind: PieceKind) -> u64 {
        self.kinds.get(kind_index(kind)).copied().unwrap_or(0)
    }

    fn color(&self, color: Color) -> u64 {
        match color {
            Color::White => self.white,
            Color::Black => self.black,
        }
    }

    fn attackers(&self, square: usize, color: Color, occupied: u64, target: usize) -> u64 {
        let Some(attacks) = ATTACKS.get(square) else {
            unreachable!("exchange square is on the board");
        };
        let available = self.color(color) & occupied & !(1 << target);
        let diagonal = attacks.diagonals.first_pieces(occupied);
        let straight = attacks.straights.first_pieces(occupied);
        let attacks_by_kind = [
            (attacks.pawns(color), PieceKind::Pawn),
            (attacks.knights, PieceKind::Knight),
            (attacks.kings, PieceKind::King),
            (diagonal, PieceKind::Bishop),
            (straight, PieceKind::Rook),
            (diagonal, PieceKind::Queen),
            (straight, PieceKind::Queen),
        ];
        let attackers = attacks_by_kind
            .into_iter()
            .map(|(attacks, kind)| attacks & self.pieces(kind))
            .fold(0, BitOr::bitor);
        available & attackers
    }
}

struct Exchange<'a> {
    position: &'a ExchangePosition,
    target: usize,
}

impl Exchange<'_> {
    fn recapture(&self, color: Color, occupied: u64, taken: i32) -> i32 {
        let candidates = self
            .position
            .attackers(self.target, color, occupied, self.target);
        let Some((from, kind)) = self.least_valuable(candidates, color, occupied) else {
            return 0;
        };
        if kind == PieceKind::King {
            return taken;
        }
        let (arriving, bonus) = promotion_gain(kind, recapture_promotion(kind, self.target, color));
        let reply = self.recapture(opposite(color), occupied & !from, material(arriving));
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
        let pieces = |kind| self.position.pieces(kind);
        let king = square_of(pieces(PieceKind::King) & self.position.color(color));
        // Only the value of the piece on the destination matters to the
        // next capture. Knights and bishops share one value and one group.
        let knights_and_bishops = [PieceKind::Knight, PieceKind::Bishop]
            .into_iter()
            .map(pieces)
            .fold(0, BitOr::bitor);
        let groups = [
            (PieceKind::Pawn, pieces(PieceKind::Pawn)),
            (PieceKind::Knight, knights_and_bishops),
            (PieceKind::Rook, pieces(PieceKind::Rook)),
            (PieceKind::Queen, pieces(PieceKind::Queen)),
            (PieceKind::King, pieces(PieceKind::King)),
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
        king: usize,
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

fn recapture_promotion(kind: PieceKind, target: usize, color: Color) -> Option<Promotion> {
    let last_rank = if color == Color::White { 7 } else { 0 };
    (kind == PieceKind::Pawn && target / 8 == last_rank).then_some(Promotion::Queen)
}

fn promotion_gain(kind: PieceKind, promotion: Option<Promotion>) -> (PieceKind, i32) {
    let promoted = match promotion {
        Some(Promotion::Knight) => PieceKind::Knight,
        Some(Promotion::Bishop) => PieceKind::Bishop,
        Some(Promotion::Rook) => PieceKind::Rook,
        Some(Promotion::Queen) => PieceKind::Queen,
        None => return (kind, 0),
    };
    (promoted, material(promoted) - material(PieceKind::Pawn))
}

fn material(kind: PieceKind) -> i32 {
    match kind {
        PieceKind::Pawn => 100,
        PieceKind::Knight | PieceKind::Bishop => 300,
        PieceKind::Rook => 500,
        PieceKind::Queen => 900,
        PieceKind::King => unreachable!("a legal capture never takes a king"),
    }
}

fn kind_index(kind: PieceKind) -> usize {
    match kind {
        PieceKind::Pawn => 0,
        PieceKind::Knight => 1,
        PieceKind::Bishop => 2,
        PieceKind::Rook => 3,
        PieceKind::Queen => 4,
        PieceKind::King => 5,
    }
}

fn opposite(color: Color) -> Color {
    match color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    }
}

fn square_number(square: Square) -> usize {
    Square::all()
        .position(|named| named == square)
        .unwrap_or_else(|| unreachable!("all squares"))
}

fn square_of(bit: u64) -> usize {
    usize::try_from(bit.trailing_zeros()).unwrap_or_default()
}

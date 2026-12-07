use super::{DIAGONALS, KNIGHT_OFFSETS, ORTHOGONALS};
use crate::{Color, Piece, PieceKind, Position, Square};

type Direction = (i8, i8);

pub(super) struct KingSafety {
    king: Square,
    check: Check,
    pins: [Option<Direction>; 64],
}

#[derive(Clone, Copy)]
enum Check {
    None,
    Single {
        source: Square,
        direction: Option<Direction>,
    },
    Double,
}

impl KingSafety {
    pub(super) fn new(position: &Position, king: Square) -> Self {
        let defender = position.side_to_move;
        let piece_at = |square| position.piece_at(square);
        let mut safety = Self {
            king,
            check: Check::None,
            pins: [None; 64],
        };
        for source in leaper_attackers(king, defender.opposite(), piece_at) {
            safety.add_checker(source, None);
        }
        for direction in DIAGONALS.into_iter().chain(ORTHOGONALS) {
            safety.scan_direction(defender, direction, piece_at);
        }
        safety
    }

    fn scan_direction(
        &mut self,
        defender: Color,
        direction: Direction,
        piece_at: impl Fn(Square) -> Option<Piece> + Copy,
    ) {
        let Some((source, piece)) = first_piece_along(self.king, direction, piece_at) else {
            return;
        };
        if piece.color != defender {
            if slides_along(piece.kind, direction) {
                self.add_checker(source, Some(direction));
            }
        } else if first_piece_along(source, direction, piece_at).is_some_and(|(_, piece)| {
            piece.color != defender && slides_along(piece.kind, direction)
        }) && let Some(pin) = self.pins.get_mut(source.index())
        {
            *pin = Some(direction);
        }
    }

    fn add_checker(&mut self, source: Square, direction: Option<Direction>) {
        self.check = match self.check {
            Check::None => Check::Single { source, direction },
            Check::Single { .. } | Check::Double => Check::Double,
        };
    }

    pub(super) fn in_check(&self) -> bool {
        !matches!(self.check, Check::None)
    }

    pub(super) fn allows(&self, from: Square, to: Square) -> bool {
        let pin = self.pins.get(from.index()).copied().flatten();
        pin.is_none_or(|direction| on_direction(self.king, to, direction)) && self.answers_check(to)
    }

    fn answers_check(&self, to: Square) -> bool {
        match self.check {
            Check::None => true,
            Check::Double => false,
            Check::Single { source, direction } => direction.map_or(to == source, |direction| {
                on_direction(self.king, to, direction)
                    && distance(self.king, to) <= distance(self.king, source)
            }),
        }
    }
}

fn on_direction(from: Square, to: Square, direction: Direction) -> bool {
    from.direction_to(to) == Some(direction)
}

fn distance(from: Square, to: Square) -> u8 {
    from.file
        .0
        .abs_diff(to.file.0)
        .max(from.rank.0.abs_diff(to.rank.0))
}

pub(super) fn is_attacked(
    target: Square,
    attacker: Color,
    piece_at: impl Fn(Square) -> Option<Piece> + Copy,
) -> bool {
    leaper_attackers(target, attacker, piece_at)
        .next()
        .is_some()
        || DIAGONALS.into_iter().chain(ORTHOGONALS).any(|direction| {
            first_piece_along(target, direction, piece_at).is_some_and(|(_, piece)| {
                piece.color == attacker && slides_along(piece.kind, direction)
            })
        })
}

fn leaper_attackers(
    target: Square,
    attacker: Color,
    piece_at: impl Fn(Square) -> Option<Piece> + Copy,
) -> impl Iterator<Item = Square> {
    let pawn_rank = -attacker.pawn_advance();
    [(-1, pawn_rank), (1, pawn_rank)]
        .into_iter()
        .map(|offset| (offset, PieceKind::Pawn))
        .chain(
            KNIGHT_OFFSETS
                .into_iter()
                .map(|offset| (offset, PieceKind::Knight)),
        )
        .chain(
            DIAGONALS
                .into_iter()
                .chain(ORTHOGONALS)
                .map(|offset| (offset, PieceKind::King)),
        )
        .filter_map(move |((file, rank), kind)| {
            let source = target.offset(file, rank)?;
            (piece_at(source)
                == Some(Piece {
                    color: attacker,
                    kind,
                }))
            .then_some(source)
        })
}

fn first_piece_along(
    mut square: Square,
    (file, rank): Direction,
    piece_at: impl Fn(Square) -> Option<Piece>,
) -> Option<(Square, Piece)> {
    while let Some(source) = square.offset(file, rank) {
        if let Some(piece) = piece_at(source) {
            return Some((source, piece));
        }
        square = source;
    }
    None
}

pub(super) fn slides_along(kind: PieceKind, (file, rank): Direction) -> bool {
    let diagonal = file != 0 && rank != 0;
    kind == PieceKind::Queen
        || (diagonal && kind == PieceKind::Bishop)
        || (!diagonal && kind == PieceKind::Rook)
}

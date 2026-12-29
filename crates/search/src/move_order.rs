use std::{cmp::Reverse, sync::LazyLock};

use rules::{Color, Move, PieceKind, Position, Promotion, Square};

use crate::history::History;
mod static_exchange_evaluation;

use static_exchange_evaluation::ExchangePosition;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum MovePriority {
    LosingCapture { taken: u8, taking: Reverse<u8> },
    Quiet,
    History(i32),
    OlderKiller,
    LatestKiller,
    QueenPromotion,
    EqualCapture { taken: u8, taking: Reverse<u8> },
    Capture { taken: u8, taking: Reverse<u8> },
    Remembered,
    Table,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct MoveKey(Square, Square, Option<Promotion>);

impl From<&Move> for MoveKey {
    fn from(movement: &Move) -> Self {
        Self(movement.from(), movement.to(), movement.promotion())
    }
}

#[cfg(test)]
impl MoveKey {
    pub(super) const fn observed_parts(self) -> (Square, Square, Option<Promotion>) {
        (self.0, self.1, self.2)
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct KillerMoves {
    latest: Option<MoveKey>,
    older: Option<MoveKey>,
}

impl KillerMoves {
    #[cfg(test)]
    pub(super) const fn observed_slots(self) -> [Option<MoveKey>; 2] {
        [self.latest, self.older]
    }

    pub(super) fn remember(&mut self, movement: Move) {
        let key = Some(MoveKey::from(&movement));
        if self.latest != key {
            self.older = self.latest;
            self.latest = key;
            #[cfg(test)]
            crate::tests::late_move_reduction_receiving::killer_write(self, movement);
        }
    }

    pub(super) fn priority(self, movement: Move) -> MovePriority {
        let key = Some(MoveKey::from(&movement));
        if self.latest == key {
            MovePriority::LatestKiller
        } else if self.older == key {
            MovePriority::OlderKiller
        } else {
            MovePriority::Quiet
        }
    }
}

impl MovePriority {
    pub(super) fn is_quiet(self) -> bool {
        matches!(
            self,
            Self::Quiet | Self::History(_) | Self::OlderKiller | Self::LatestKiller
        )
    }

    pub(super) fn is_killer(self) -> bool {
        matches!(self, Self::LatestKiller | Self::OlderKiller)
    }
}

#[derive(Clone, Copy)]
pub(super) enum MoveOrder<'a> {
    Root(Option<&'a History>),
    Inside(&'a History),
    Quiescence,
}

pub(super) fn ordered_moves<'a>(
    position: &Position,
    moves: &'a [Move],
    previous: &'a [Move],
    killers: KillerMoves,
    table_move: Option<MoveKey>,
    phase: MoveOrder<'_>,
) -> impl Iterator<Item = (usize, Move, MovePriority, Option<&'a [Move]>)> + use<'a> {
    let (history, mut captures) = match phase {
        MoveOrder::Root(history) => (history, CaptureOrder::ByExchange(None)),
        MoveOrder::Inside(history) => (Some(history), CaptureOrder::ByExchange(None)),
        MoveOrder::Quiescence => (None, CaptureOrder::Retained),
    };
    let color = position.side_to_move();
    let mut origin = None;
    let mut destinations = &[][..];
    let previous_move = previous.first().map(MoveKey::from);
    let mut order: Vec<_> = moves
        .iter()
        .enumerate()
        .map(|(index, movement)| {
            let key = Some(MoveKey::from(movement));
            let follows_previous = key == previous_move;
            let priority = if key == table_move {
                MovePriority::Table
            } else if follows_previous {
                MovePriority::Remembered
            } else {
                let priority = captures.priority(position, *movement);
                if priority == MovePriority::Quiet {
                    let killer = killers.priority(*movement);
                    if let Some(history) = history
                        && !killer.is_killer()
                    {
                        let from = movement.from();
                        if origin != Some(from) {
                            origin = Some(from);
                            destinations = history.destinations(color, from);
                        }
                        destinations
                            .iter()
                            .find(|(to, _)| *to == movement.to())
                            .map_or(MovePriority::Quiet, |&(_, score)| {
                                MovePriority::History(score)
                            })
                    } else {
                        killer
                    }
                } else {
                    priority
                }
            };
            (Reverse(priority), index, movement, follows_previous)
        })
        .collect();
    order.sort_unstable_by_key(|&(priority, index, _, _)| (priority, index));
    order.into_iter().map(
        move |(Reverse(priority), index, movement, follows_previous)| {
            let replies = follows_previous.then(|| previous.get(1..).unwrap_or_default());
            (index, *movement, priority, replies)
        },
    )
}

pub(super) fn capture_priority(position: &Position, movement: Move) -> MovePriority {
    CaptureOrder::Retained.priority(position, movement)
}

pub(super) fn gives_check_from_pieces(
    position: &Position,
    pieces: impl Iterator<Item = (usize, rules::Piece)>,
) -> bool {
    ExchangePosition::gives_check(position, pieces)
}

pub(super) fn loses_exchange(position: &Position) -> impl FnMut(Move) -> bool + '_ {
    let mut captures = CaptureOrder::ByExchange(None);
    move |movement| {
        matches!(
            captures.priority(position, movement),
            MovePriority::LosingCapture { .. }
        )
    }
}

pub(super) fn priority_without_table(
    position: &Position,
    movement: Move,
    remembered: bool,
) -> MovePriority {
    if remembered {
        return MovePriority::Remembered;
    }
    CaptureOrder::ByExchange(None).priority(position, movement)
}

enum CaptureOrder {
    Retained,
    ByExchange(Option<ExchangePosition>),
}

impl CaptureOrder {
    fn priority(&mut self, position: &Position, movement: Move) -> MovePriority {
        let Some(victim) = piece_taken(position, movement) else {
            // Stockfish's capture stage gives a queen promotion on an empty square
            // zero captured-piece value. The other promotions on empty squares are quiet.
            return if movement.promotion() == Some(Promotion::Queen) {
                MovePriority::QueenPromotion
            } else {
                MovePriority::Quiet
            };
        };
        let Some(attacker) = position.piece_at(movement.from()).map(rules::Piece::kind) else {
            unreachable!("a legal capture has a piece at its origin");
        };
        let taken = piece_value(victim);
        let taking = Reverse(piece_value(attacker));
        let Self::ByExchange(exchange) = self else {
            return MovePriority::Capture { taken, taking };
        };
        let value = exchange
            .get_or_insert_with(|| ExchangePosition::new(position))
            .value(movement, attacker, victim);
        match value.cmp(&0) {
            std::cmp::Ordering::Greater => MovePriority::Capture { taken, taking },
            std::cmp::Ordering::Equal => MovePriority::EqualCapture { taken, taking },
            std::cmp::Ordering::Less => MovePriority::LosingCapture { taken, taking },
        }
    }
}

pub(super) fn piece_taken(position: &Position, movement: Move) -> Option<PieceKind> {
    if let Some(piece) = position.piece_at(movement.to()) {
        return Some(piece.kind());
    }
    position
        .piece_at(movement.from())
        .is_some_and(|piece| {
            piece.kind() == PieceKind::Pawn && is_en_passant(movement, piece.color())
        })
        .then_some(PieceKind::Pawn)
}

type EnPassantSquares = [(Option<Square>, Option<Square>); 8];

static EN_PASSANT_SQUARES: LazyLock<[EnPassantSquares; 2]> = LazyLock::new(|| {
    [
        [
            ("a5", "a6"),
            ("b5", "b6"),
            ("c5", "c6"),
            ("d5", "d6"),
            ("e5", "e6"),
            ("f5", "f6"),
            ("g5", "g6"),
            ("h5", "h6"),
        ],
        [
            ("a4", "a3"),
            ("b4", "b3"),
            ("c4", "c3"),
            ("d4", "d3"),
            ("e4", "e3"),
            ("f4", "f3"),
            ("g4", "g3"),
            ("h4", "h3"),
        ],
    ]
    .map(|squares| squares.map(|(from, to)| (Square::parse(from), Square::parse(to))))
});

/// A legal pawn move to an empty square on the en passant destination rank
/// either advances from the same file or captures en passant from another.
fn is_en_passant(movement: Move, color: Color) -> bool {
    let [white, black] = &*EN_PASSANT_SQUARES;
    let squares = match color {
        Color::White => white,
        Color::Black => black,
    };
    squares
        .iter()
        .any(|&(from, to)| to == Some(movement.to()) && from != Some(movement.from()))
}

fn piece_value(kind: PieceKind) -> u8 {
    match kind {
        PieceKind::Pawn => 1,
        PieceKind::Knight | PieceKind::Bishop => 2,
        PieceKind::Rook => 3,
        PieceKind::Queen => 4,
        PieceKind::King => 5,
    }
}

#[cfg(test)]
pub(super) fn exchange_value(position: &Position, movement: Move) -> i32 {
    let taking = position.piece_at(movement.from()).unwrap().kind();
    let taken = piece_taken(position, movement).unwrap();
    ExchangePosition::new(position).value(movement, taking, taken)
}

use std::{fmt, num::NonZeroU64};

mod fen;
mod legal_moves;
mod position_hash;

#[cfg(test)]
mod tests;

use position_hash::{WHITE_TO_MOVE, castling_key, en_passant_key, piece_key};

pub use fen::FenError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Color {
    White,
    Black,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Piece {
    color: Color,
    kind: PieceKind,
}

impl Piece {
    #[must_use]
    pub fn color(self) -> Color {
        self.color
    }

    #[must_use]
    pub fn kind(self) -> PieceKind {
        self.kind
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct File(u8);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Rank(u8);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Square {
    file: File,
    rank: Rank,
}

impl Square {
    /// Reads a square name such as `e4`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        // Store file and rank as offsets from a1. For e4, 'e' - 'a' gives file 4
        // and '4' - '1' gives rank 3, so the square holds (4, 3).
        match *text.as_bytes() {
            [file @ b'a'..=b'h', rank @ b'1'..=b'8'] => Some(Self::new(file - b'a', rank - b'1')),
            _ => None,
        }
    }

    const fn new(file: u8, rank: u8) -> Self {
        Self {
            file: File(file),
            rank: Rank(rank),
        }
    }

    fn index(self) -> usize {
        usize::from(self.rank.0) * 8 + usize::from(self.file.0)
    }

    fn is_adjacent_to(self, other: Self) -> bool {
        self != other
            && self.file.0.abs_diff(other.file.0) <= 1
            && self.rank.0.abs_diff(other.rank.0) <= 1
    }

    fn offset(self, file: i8, rank: i8) -> Option<Self> {
        let file = self
            .file
            .0
            .checked_add_signed(file)
            .filter(|&value| value < 8)?;
        let rank = self
            .rank
            .0
            .checked_add_signed(rank)
            .filter(|&value| value < 8)?;
        Some(Self::new(file, rank))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..8).flat_map(|rank| (0..8).map(move |file| Self::new(file, rank)))
    }
}

impl fmt::Display for Square {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "{}{}",
            char::from(b'a' + self.file.0),
            char::from(b'1' + self.rank.0)
        )
    }
}

/// The four piece kinds a pawn can promote to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Promotion {
    Knight,
    Bishop,
    Rook,
    Queen,
}

/// A move identified by its two squares and optional promotion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Move {
    from: Square,
    to: Square,
    promotion: Option<Promotion>,
}

impl Move {
    #[must_use]
    pub fn from(self) -> Square {
        self.from
    }

    #[must_use]
    pub fn to(self) -> Square {
        self.to
    }

    #[must_use]
    pub fn promotion(self) -> Option<Promotion> {
        self.promotion
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pieces: [Option<Piece>; 64],
    white_king: Square,
    black_king: Square,
    side_to_move: Color,
    castling_rights: CastlingRights,
    en_passant: Option<Square>,
    hashed_en_passant: bool,
    position_hash: u64,
    halfmove_clock: u64,
    fullmove_number: NonZeroU64,
}

impl Position {
    #[must_use]
    pub fn starting() -> Self {
        use PieceKind::{Bishop, King, Knight, Queen, Rook};

        let mut position = Self {
            pieces: [None; 64],
            white_king: Color::White.king_home(),
            black_king: Color::Black.king_home(),
            side_to_move: Color::White,
            castling_rights: CastlingRights::ALL,
            en_passant: None,
            hashed_en_passant: false,
            position_hash: WHITE_TO_MOVE ^ castling_key(CastlingRights::ALL),
            halfmove_clock: 0,
            fullmove_number: NonZeroU64::MIN,
        };
        let back_rank = [Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook];
        for (file, kind) in (0..8).zip(back_rank) {
            for (color, home, pawns) in [(Color::White, 0, 1), (Color::Black, 7, 6)] {
                position.put(Square::new(file, home), Piece { color, kind });
                position.put(
                    Square::new(file, pawns),
                    Piece {
                        color,
                        kind: PieceKind::Pawn,
                    },
                );
            }
        }
        position
    }

    #[must_use]
    pub fn side_to_move(&self) -> Color {
        self.side_to_move
    }

    /// The target square if the side to move has a legal en passant capture.
    /// A FEN target square with no legal en passant capture yields `None`.
    #[must_use]
    pub fn en_passant_square(&self) -> Option<Square> {
        if self.hashed_en_passant {
            self.en_passant
        } else {
            None
        }
    }

    /// The home square of each rook for which its color retains the castling
    /// right, even when castling is currently illegal.
    pub fn castling_rights(&self) -> impl Iterator<Item = Square> {
        [
            (Color::White, Castle::Kingside),
            (Color::White, Castle::Queenside),
            (Color::Black, Castle::Kingside),
            (Color::Black, Castle::Queenside),
        ]
        .into_iter()
        .filter(|&(color, castle)| self.castling_rights.has(color, castle))
        .map(|(color, castle)| castle.rook_home(color))
    }

    /// Returns the number of plies since the last capture or pawn move.
    #[must_use]
    pub fn halfmove_clock(&self) -> u64 {
        self.halfmove_clock
    }

    /// Whether neither color has the material to checkmate, as in shakmaty.
    #[must_use]
    pub fn is_insufficient_material(&self) -> bool {
        let mut knights = 0;
        let mut bishop_square_colors = 0;
        for square in Square::all() {
            match self.piece_at(square).map(Piece::kind) {
                Some(PieceKind::Pawn | PieceKind::Rook | PieceKind::Queen) => return false,
                Some(PieceKind::Knight) => knights += 1,
                Some(PieceKind::Bishop) => {
                    let square_color = (square.file.0 + square.rank.0) % 2;
                    bishop_square_colors |= 1 << square_color;
                }
                Some(PieceKind::King) | None => {}
            }
        }

        // Kings alone, kings with a single knight, or kings with bishops
        // that all stand on squares of one color.
        bishop_square_colors != 0b11
            && (knights == 0 || (knights == 1 && bishop_square_colors == 0))
    }

    /// The position hash covers pieces on squares, the side to move, castling
    /// rights and the en passant file when a legal capture exists.
    /// It excludes the halfmove clock and fullmove number. Different positions
    /// can share a hash, and the number may change between revisions.
    #[must_use]
    pub fn position_hash(&self) -> u64 {
        self.position_hash
    }

    fn put(&mut self, square: Square, piece: Piece) {
        self.set_piece(square, Some(piece));
    }

    fn set_piece(&mut self, square: Square, piece: Option<Piece>) {
        if let Some(occupant) = self.pieces.get_mut(square.index()) {
            if let Some(previous) = *occupant {
                self.position_hash ^= piece_key(previous, square);
            }
            if let Some(piece) = piece {
                self.position_hash ^= piece_key(piece, square);
            }
            *occupant = piece;
        }
    }

    fn has_piece_at(&self, square: Square, color: Color, kind: PieceKind) -> bool {
        self.piece_at(square) == Some(Piece { color, kind })
    }

    #[must_use]
    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        self.pieces.get(square.index()).copied().flatten()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Castle {
    Kingside,
    Queenside,
}

impl Castle {
    const fn rook_home(self, color: Color) -> Square {
        let file = match self {
            Self::Kingside => 7,
            Self::Queenside => 0,
        };
        Square::new(file, color.home_rank())
    }
}

impl Color {
    const fn home_rank(self) -> u8 {
        match self {
            Self::White => 0,
            Self::Black => 7,
        }
    }

    const fn king_home(self) -> Square {
        Square::new(4, self.home_rank())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CastlingRights(u8);

impl CastlingRights {
    const NONE: Self = Self(0);
    const ALL: Self = Self(0b1111);

    const fn mask(color: Color, castle: Castle) -> u8 {
        match (color, castle) {
            (Color::White, Castle::Kingside) => 1,
            (Color::White, Castle::Queenside) => 2,
            (Color::Black, Castle::Kingside) => 4,
            (Color::Black, Castle::Queenside) => 8,
        }
    }

    fn insert(&mut self, color: Color, castle: Castle) {
        self.0 |= Self::mask(color, castle);
    }

    const fn has(self, color: Color, castle: Castle) -> bool {
        self.0 & Self::mask(color, castle) != 0
    }
}

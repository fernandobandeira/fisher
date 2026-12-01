use rules::{Color, PieceKind, Position, Square};

pub(super) const WHITE_PAWN: u8 = 1;
pub(super) const BLACK_PAWN: u8 = 9;
const WHITE_KING: u8 = 6;
const BLACK_KING: u8 = 14;
pub(super) const COLOR_BIT: u8 = 8;
pub(super) const MAX_PIECES: usize = 7;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) struct Material([u8; 16]);

impl Material {
    pub(super) fn from_codes(codes: impl IntoIterator<Item = u8>) -> Option<Self> {
        let mut counts = [0u8; 16];
        for code in codes {
            let count = counts.get_mut(usize::from(code))?;
            *count = count.checked_add(1)?;
        }
        Some(Self(counts))
    }

    pub(super) fn from_name(name: &str) -> Option<Self> {
        let (white, black) = name.split_once('v')?;
        let white = side_codes(white, 0)?;
        let black = side_codes(black, COLOR_BIT)?;
        let material = Self::from_codes(white.into_iter().chain(black))?;
        (material.total() >= 3
            && material.total() <= MAX_PIECES
            && material.count(WHITE_KING) == 1
            && material.count(BLACK_KING) == 1)
            .then_some(material)
    }

    pub(super) fn name(self) -> String {
        [0, COLOR_BIT]
            .map(|color| {
                (1..=6)
                    .rev()
                    .zip("KQRBNP".chars())
                    .flat_map(|(code, letter)| {
                        std::iter::repeat_n(letter, self.count(color + code))
                    })
                    .collect::<String>()
            })
            .join("v")
    }

    pub(super) fn count(self, code: u8) -> usize {
        self.0
            .get(usize::from(code))
            .copied()
            .map_or(0, usize::from)
    }

    pub(super) fn total(self) -> usize {
        self.0.into_iter().map(usize::from).sum()
    }

    pub(super) fn pawn_counts(self) -> (usize, usize) {
        let white = self.count(WHITE_PAWN);
        let black = self.count(BLACK_PAWN);
        if black != 0 && (white == 0 || black < white) {
            (black, white)
        } else {
            (white, black)
        }
    }

    pub(super) fn has_three_unique_pieces(self) -> bool {
        self.0.into_iter().filter(|&count| count == 1).count() > 2
    }

    pub(super) fn swapped(mut self) -> Self {
        self.0.rotate_left(usize::from(COLOR_BIT));
        self
    }

    pub(super) fn key(self) -> Self {
        self.min(self.swapped())
    }
}

fn side_codes(side: &str, color: u8) -> Option<Vec<u8>> {
    side.strip_prefix('K')?;
    side.bytes()
        .map(|letter| {
            Some(
                color
                    + match letter {
                        b'P' => 1,
                        b'N' => 2,
                        b'B' => 3,
                        b'R' => 4,
                        b'Q' => 5,
                        b'K' => 6,
                        _ => return None,
                    },
            )
        })
        .collect()
}

pub(super) struct Board {
    pub(super) material: Material,
    squares: [u64; 16],
}

impl Board {
    pub(super) fn new(position: &Position) -> Self {
        let mut counts = [0; 16];
        let mut squares = [0; 16];
        for (index, square) in (0u32..64).zip(Square::all()) {
            if let Some(piece) = position.piece_at(square) {
                let code = piece_code(piece.kind()) + color_code(piece.color());
                if let Some(count) = counts.get_mut(code) {
                    *count += 1;
                }
                if let Some(positions) = squares.get_mut(code) {
                    *positions |= 1 << index;
                }
            }
        }
        Self {
            material: Material(counts),
            squares,
        }
    }

    pub(super) fn squares(&self, code: u8, flip: bool, mirror: u64) -> impl Iterator<Item = u64> {
        let code = code ^ if flip { COLOR_BIT } else { 0 };
        let mut occupied = self.squares.get(usize::from(code)).copied().unwrap_or(0);
        std::iter::from_fn(move || {
            if occupied == 0 {
                return None;
            }
            let square = u64::from(occupied.trailing_zeros()) ^ mirror;
            occupied &= occupied - 1;
            Some(square)
        })
    }
}

fn color_code(color: Color) -> usize {
    match color {
        Color::White => 0,
        Color::Black => usize::from(COLOR_BIT),
    }
}

fn piece_code(kind: PieceKind) -> usize {
    match kind {
        PieceKind::Pawn => 1,
        PieceKind::Knight => 2,
        PieceKind::Bishop => 3,
        PieceKind::Rook => 4,
        PieceKind::Queen => 5,
        PieceKind::King => 6,
    }
}

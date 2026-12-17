use std::{ops::BitOr, sync::LazyLock};

use rules::{Color, Square};

type Offset = (i8, i8);

const DIAGONALS: [Offset; 4] = [(1, 1), (-1, 1), (1, -1), (-1, -1)];
const STRAIGHTS: [Offset; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const KNIGHTS: [Offset; 8] = [
    (1, 2),
    (2, 1),
    (-1, 2),
    (-2, 1),
    (1, -2),
    (2, -1),
    (-1, -2),
    (-2, -1),
];

static ATTACKS: LazyLock<[[Attacks; 8]; 8]> = LazyLock::new(|| {
    std::array::from_fn(|rank| std::array::from_fn(|file| Attacks::new(rank * 8 + file)))
});

#[derive(Clone, Copy)]
pub(super) struct BoardSquare(u32);

impl BoardSquare {
    pub(super) fn named(square: Square) -> Self {
        let number = Square::all()
            .take_while(|&named| named != square)
            .fold(0, |number, _| number + 1);
        Self(number)
    }

    /// A position has one king of each color. A king capture ends the exchange.
    pub(super) fn king(king: u64) -> Self {
        Self(king.trailing_zeros())
    }

    pub(super) fn number(self) -> u32 {
        self.0
    }

    pub(super) fn attacks(self) -> &'static Attacks {
        let rank = axis(&ATTACKS, self.0 / 8);
        axis(rank, self.0)
    }
}

/// Each coordinate uses three bits of the square's rank-and-file number.
fn axis<T>([a, b, c, d, e, f, g, h]: &[T; 8], coordinate: u32) -> &T {
    match (
        coordinate & 4 != 0,
        coordinate & 2 != 0,
        coordinate & 1 != 0,
    ) {
        (false, false, false) => a,
        (false, false, true) => b,
        (false, true, false) => c,
        (false, true, true) => d,
        (true, false, false) => e,
        (true, false, true) => f,
        (true, true, false) => g,
        (true, true, true) => h,
    }
}

pub(super) struct Attacks {
    white_pawns: u64,
    black_pawns: u64,
    pub(super) knights: u64,
    pub(super) kings: u64,
    pub(super) diagonals: Rays,
    pub(super) straights: Rays,
}

impl Attacks {
    fn new(square: usize) -> Self {
        Self {
            white_pawns: leapers(square, [(-1, -1), (1, -1)]),
            black_pawns: leapers(square, [(-1, 1), (1, 1)]),
            knights: leapers(square, KNIGHTS),
            kings: leapers(square, DIAGONALS.into_iter().chain(STRAIGHTS)),
            diagonals: Rays::new(square, DIAGONALS),
            straights: Rays::new(square, STRAIGHTS),
        }
    }

    pub(super) fn pawns(&self, color: Color) -> u64 {
        match color {
            Color::White => self.white_pawns,
            Color::Black => self.black_pawns,
        }
    }
}

pub(super) struct Rays([u64; 4]);

impl Rays {
    fn new(square: usize, offsets: [Offset; 4]) -> Self {
        Self(offsets.map(|direction| ray(square, direction)))
    }

    pub(super) fn first_pieces(&self, occupied: u64) -> u64 {
        let [up, right, down, left] = self.0.map(|ray| occupied & ray);
        [
            up.isolate_lowest_one(),
            right.isolate_lowest_one(),
            down.isolate_highest_one(),
            left.isolate_highest_one(),
        ]
        .into_iter()
        .fold(0, BitOr::bitor)
    }
}

fn ray(square: usize, direction: Offset) -> u64 {
    // There are at most seven further squares in any one direction.
    std::iter::successors(Some(square), |&source| offset(source, direction))
        .skip(1)
        .take(7)
        .map(|source| 1 << source)
        .fold(0, BitOr::bitor)
}

fn leapers(square: usize, offsets: impl IntoIterator<Item = Offset>) -> u64 {
    offsets
        .into_iter()
        .filter_map(|direction| offset(square, direction))
        .map(|source| 1 << source)
        .fold(0, BitOr::bitor)
}

fn offset(square: usize, (file, rank): Offset) -> Option<usize> {
    let file = (square % 8).checked_add_signed(isize::from(file))?;
    let rank = (square / 8).checked_add_signed(isize::from(rank))?;
    (file < 8 && rank < 8).then_some(rank * 8 + file)
}

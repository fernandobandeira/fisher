use std::{cmp::Ordering, io::Result};

use crate::{
    material::{BLACK_PAWN, Board, Material, WHITE_PAWN},
    read::invalid,
};

mod king_pairs;

#[derive(Clone, Copy)]
enum Leading {
    Kings,
    ThreePieces,
    Pawns {
        file: u64,
        count: usize,
        other: usize,
    },
}

impl Leading {
    fn from_material(material: Material, file: u64) -> Self {
        let (count, other) = material.pawn_counts();
        if count > 0 {
            Self::Pawns { file, count, other }
        } else if material.has_three_unique_pieces() {
            Self::ThreePieces
        } else {
            Self::Kings
        }
    }

    fn counts(self) -> (usize, usize) {
        match self {
            Self::Kings => (2, 0),
            Self::ThreePieces => (3, 0),
            Self::Pawns { count, other, .. } => (count, other),
        }
    }

    fn placements(self) -> u64 {
        match self {
            Self::Kings => 462,
            Self::ThreePieces => 31_332,
            Self::Pawns { file, count, .. } => pawn_placements(file, 8, count),
        }
    }

    fn validate(self, pieces: &[u8], material: Material) -> Result<()> {
        let (count, other) = self.counts();
        let first = pieces.get(..count).ok_or_else(bad_pieces)?;
        let valid = match self {
            Self::Kings | Self::ThreePieces => first.iter().all(|&code| material.count(code) == 1),
            Self::Pawns { .. } => {
                let code = *first.first().ok_or_else(bad_pieces)?;
                let opposite = match code {
                    WHITE_PAWN => BLACK_PAWN,
                    BLACK_PAWN => WHITE_PAWN,
                    _ => return Err(bad_pieces()),
                };
                let expected =
                    std::iter::repeat_n(code, count).chain(std::iter::repeat_n(opposite, other));
                pieces.iter().copied().take(count + other).eq(expected)
            }
        };
        if valid { Ok(()) } else { Err(bad_pieces()) }
    }
}

struct Group {
    start: usize,
    end: usize,
    placements: u64,
    factor: u64,
}

pub(super) struct Encoding {
    pieces: Vec<u8>,
    leading: Leading,
    groups: Vec<Group>,
    pub(super) size: u64,
}

impl Encoding {
    pub(super) fn new(
        material: Material,
        file: u64,
        order: u8,
        order2: u8,
        pieces: Vec<u8>,
    ) -> Result<Self> {
        if Material::from_codes(pieces.iter().copied()) != Some(material) {
            return Err(bad_pieces());
        }
        let leading = Leading::from_material(material, file);
        leading.validate(&pieces, material)?;
        let mut groups = groups(leading, &pieces, material)?;
        let group_count = u8::try_from(groups.len()).map_err(std::io::Error::other)?;
        let valid_order2 = if leading.counts().1 == 0 {
            order2 == 15
        } else {
            order2 < group_count && order2 != order
        };
        if order >= group_count || !valid_order2 {
            return Err(bad_pieces());
        }
        let size = assign_factors(&mut groups, order, order2)?;
        Ok(Self {
            pieces,
            leading,
            groups,
            size,
        })
    }

    pub(super) fn pawn_file(&self, board: &Board, flip: bool) -> Result<u64> {
        let pawn = *self.pieces.first().ok_or_else(bad_pieces)?;
        let square = board
            .squares(pawn, flip, rank_mirror(flip))
            .min_by_key(|&square| pawn_order(square))
            .ok_or_else(bad_pieces)?;
        Ok(pawn_order(square) / 6)
    }

    pub(super) fn index(&self, board: &Board, flip: bool) -> Result<u64> {
        let mut squares = self.squares(board, flip)?;
        let size = self.leading.counts().0;
        let rank = match self.leading {
            Leading::Kings | Leading::ThreePieces => piece_index(&mut squares, size)?,
            Leading::Pawns { file, count, .. } => {
                let first = first_pawn(squares.get(..size).ok_or_else(bad_pieces)?)?;
                pawn_index(&mut squares, first, file, count)?
            }
        };
        let mut index = rank * self.groups.first().ok_or_else(bad_pieces)?.factor;
        for (number, group) in self.groups.iter().enumerate().skip(1) {
            let origin = if number == 1 && self.leading.counts().1 > 0 {
                8
            } else {
                0
            };
            index += group_index(&mut squares, group, origin)? * group.factor;
        }
        Ok(index)
    }

    fn squares(&self, board: &Board, flip: bool) -> Result<Vec<u64>> {
        let mirror = match self.leading {
            Leading::Pawns { .. } => rank_mirror(flip),
            Leading::Kings | Leading::ThreePieces => 0,
        };
        let mut squares = Vec::with_capacity(self.pieces.len());
        for same in self.pieces.chunk_by(|a, b| a == b) {
            let code = *same.first().ok_or_else(bad_pieces)?;
            squares.extend(board.squares(code, flip, mirror));
        }
        if squares.len() == self.pieces.len() {
            Ok(squares)
        } else {
            Err(bad_pieces())
        }
    }
}

fn groups(leading: Leading, pieces: &[u8], material: Material) -> Result<Vec<Group>> {
    let (count, other) = leading.counts();
    let mut result = vec![Group {
        start: 0,
        end: count,
        placements: leading.placements(),
        factor: 0,
    }];
    if other > 0 {
        result.push(Group {
            start: count,
            end: count + other,
            placements: choose(
                48 - u64::try_from(count).map_err(std::io::Error::other)?,
                other,
            ),
            factor: 0,
        });
    }
    let mut start = count + other;
    for same in pieces
        .get(start..)
        .ok_or_else(bad_pieces)?
        .chunk_by(|a, b| a == b)
    {
        let code = *same.first().ok_or_else(bad_pieces)?;
        if material.count(code) != same.len() {
            return Err(bad_pieces());
        }
        let available = 64 - u64::try_from(start).map_err(std::io::Error::other)?;
        let end = start + same.len();
        result.push(Group {
            start,
            end,
            placements: choose(available, same.len()),
            factor: 0,
        });
        start = end;
    }
    Ok(result)
}

fn assign_factors(groups: &mut [Group], order: u8, order2: u8) -> Result<u64> {
    let mut next = if order2 == 15 { 1 } else { 2 };
    let mut size = 1u64;
    for place in 0..groups.len() {
        let place = u8::try_from(place).map_err(std::io::Error::other)?;
        let group = match place {
            place if place == order => 0,
            place if place == order2 => 1,
            _ => {
                let group = next;
                next += 1;
                group
            }
        };
        let group = groups.get_mut(group).ok_or_else(bad_pieces)?;
        group.factor = size;
        size = size.checked_mul(group.placements).ok_or_else(bad_pieces)?;
    }
    Ok(size)
}

fn group_index(squares: &mut [u64], group: &Group, origin: u64) -> Result<u64> {
    let (placed, left) = squares.split_at_mut(group.start);
    let same = left
        .get_mut(..group.end - group.start)
        .ok_or_else(bad_pieces)?;
    same.sort_unstable();
    same.iter()
        .enumerate()
        .try_fold(0, |rank, (index, &square)| {
            let skipped = placed
                .iter()
                .filter(|&&earlier| earlier.cmp(&square).is_lt())
                .count();
            let skipped = u64::try_from(skipped).map_err(std::io::Error::other)?;
            let available = square
                .checked_sub(origin + skipped)
                .ok_or_else(bad_pieces)?;
            Ok(rank + choose(available, index + 1))
        })
}

fn rank_mirror(flip: bool) -> u64 {
    if flip { 56 } else { 0 }
}

fn first_pawn(pawns: &[u64]) -> Result<usize> {
    pawns
        .iter()
        .enumerate()
        .min_by_key(|&(_, &square)| pawn_order(square))
        .map(|(index, _)| index)
        .ok_or_else(bad_pieces)
}

fn pawn_order(square: u64) -> u64 {
    let file = square % 8;
    file.min(7 - file) * 6 + square / 8 - 1
}

// Within a file, every possible leading pawn accounts for all choices of
// the trailing pawns that follow it in the format's mirrored file order.
fn pawn_placements(file: u64, ranks: u64, count: usize) -> u64 {
    (1..ranks.min(7))
        .map(|rank| choose(pawn_twist(rank * 8 + file), count - 1))
        .sum()
}

fn pawn_twist(square: u64) -> u64 {
    let order = pawn_order(square);
    47 - 2 * order - u64::from(square % 8 >= 4)
}

fn pawn_index(squares: &mut [u64], first: usize, file: u64, count: usize) -> Result<u64> {
    squares.swap(0, first);
    mirror_file(squares)?;
    let Some((lead, rest)) = squares.split_first_mut() else {
        return Err(bad_pieces());
    };
    let trailing = rest.get_mut(..count - 1).ok_or_else(bad_pieces)?;
    trailing.sort_unstable_by_key(|&square| std::cmp::Reverse(pawn_twist(square)));
    let mut index = pawn_placements(file, *lead / 8, count);
    for (number, &square) in trailing.iter().enumerate() {
        index += choose(pawn_twist(square), count - 1 - number);
    }
    Ok(index)
}

fn mirror_file(squares: &mut [u64]) -> Result<()> {
    if *squares.first().ok_or_else(bad_pieces)? & 0x04 != 0 {
        for square in squares {
            *square ^= 0x07;
        }
    }
    Ok(())
}

fn piece_index(squares: &mut [u64], count: usize) -> Result<u64> {
    mirror_file(squares)?;
    if *squares.first().ok_or_else(bad_pieces)? & 0x20 != 0 {
        for square in &mut *squares {
            *square ^= 0x38;
        }
    }
    if squares
        .iter()
        .take(count)
        .map(|&square| off_diagonal(square))
        .find(|&side| side != Ordering::Equal)
        == Some(Ordering::Greater)
    {
        for square in &mut *squares {
            *square = *square % 8 * 8 + *square / 8;
        }
    }
    match *squares {
        [a, b, ..] if count == 2 => king_index(a, b),
        [a, b, c, ..] => Ok(triple_index(a, b, c)),
        _ => Err(bad_pieces()),
    }
}

fn off_diagonal(square: u64) -> Ordering {
    (square / 8).cmp(&(square % 8))
}

fn triangle(square: u64) -> u64 {
    let (rank, file) = (square / 8, square % 8);
    let (low, high) = (rank.min(file), rank.max(file));
    if low == high {
        6 + low
    } else {
        high - 1 + low * (5 - low) / 2
    }
}

fn king_index(a: u64, b: u64) -> Result<u64> {
    let first_index = usize::try_from(triangle(a)).map_err(std::io::Error::other)?;
    let second_index = usize::try_from(b).map_err(std::io::Error::other)?;
    let index = king_pairs::KING_PAIRS
        .get(first_index)
        .and_then(|indices| indices.get(second_index))
        .ok_or_else(bad_pieces)?;
    u64::try_from(*index).map_err(|_| bad_pieces())
}

fn lower(square: u64) -> u64 {
    let (rank, file) = (square / 8, square % 8);
    let (low, high) = (rank.min(file), rank.max(file));
    low * (15 - low) / 2 + high - low - 1
}

// The four regions encode the first leading square off the diagonal, or
// all three on it. Their offsets are the total placements in earlier regions.
fn triple_index(a: u64, b: u64, c: u64) -> u64 {
    let skip_b = u64::from(b.cmp(&a).is_gt());
    let skip_c = u64::from(c.cmp(&a).is_gt()) + u64::from(c.cmp(&b).is_gt());
    if off_diagonal(a) != Ordering::Equal {
        return triangle(a) * 63 * 62 + (b - skip_b) * 62 + c - skip_c;
    }
    let first = 6 * 63 * 62;
    if off_diagonal(b) != Ordering::Equal {
        return first + ((a >> 3) * 28 + lower(b)) * 62 + c - skip_c;
    }
    let second = first + 4 * 28 * 62;
    let diagonals = (a >> 3) * 7 + (b >> 3) - skip_b;
    if off_diagonal(c) != Ordering::Equal {
        return second + diagonals * 28 + lower(c);
    }
    second + 4 * 7 * 28 + diagonals * 6 + (c >> 3) - skip_c
}

fn choose(squares: u64, pieces: usize) -> u64 {
    (1..=u64::try_from(pieces).unwrap_or(0)).fold(1, |value, index| {
        value * squares.saturating_sub(index - 1) / index
    })
}

fn bad_pieces() -> std::io::Error {
    invalid("has an invalid piece layout")
}

mod tests;

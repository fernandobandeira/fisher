#![cfg(test)]
//! `PeSTO`'s evaluation on shakmaty, read from the staged data file
//! `verification/expectations/piece-square-tables/pesto.tsv` (fisher-b2e.2, fisher-r6y
//! D162 and D163). It uses no part of fisher, and holds none of the numbers:
//! they come from the file, read when the tests are built.
//!
//! The computation is the one `verification/expectations/piece-square-tables/README.md`
//! records from `PeSTO`'s code, with the lines it cites:
//!
//! 1. each piece adds its piece value and its piece-square table entry to
//!    its color's opening sum, and likewise to its endgame sum. The tables are
//!    laid out from a8; a White piece reads its own square, a Black piece the
//!    square mirrored from rank to rank on the same file;
//! 2. the game phase is the sum of the pieces' phase weights, at most the
//!    maximum (24);
//! 3. the opening and endgame scores are the side to move's sums less the
//!    other color's;
//! 4. the evaluation is (opening score * game phase + endgame score *
//!    (maximum - game phase)) / maximum, rounded toward zero, as Rust's `/`
//!    on `i32` rounds.
//!
//! [`Reading`] lets the tests of `search` build the broken copies the staged
//! values must catch. The principal variation replay declares this module, so
//! that every test target that replays a variation has it.

use std::sync::OnceLock;

use shakmaty::{Chess, Color, Position as _, Role, Square};

const TABLES: &str =
    include_str!("../../../../../verification/expectations/piece-square-tables/pesto.tsv");

/// The records `pesto.tsv` holds: 12 piece values, 12 tables of 8 ranks, 6
/// phase weights and the maximum.
const RECORDS: usize = 12 + 12 * 8 + 6 + 1;

/// How an evaluation reads the tables: `PeSTO`'s reading ([`PESTO`]), or a
/// broken copy's.
#[derive(Clone, Copy)]
pub(crate) struct Reading {
    /// The index, in a table laid out from a8, of the entry a Black piece on
    /// the square reads.
    pub(crate) black_entry: fn(Square) -> usize,
    /// Whether the game phase is capped at its maximum.
    pub(crate) capped: bool,
    /// The division of the mixed score by the maximum.
    pub(crate) divide: fn(i32, i32) -> i32,
    /// Whether the endgame score comes from the endgame values and tables;
    /// otherwise it is the opening score.
    pub(crate) endgame: bool,
}

/// `PeSTO`'s reading.
pub(crate) const PESTO: Reading = Reading {
    black_entry: mirrored_from_a8,
    capped: true,
    divide: toward_zero,
    endgame: true,
};

/// The index, in a table laid out from a8 (rank 8 first, file a first), of
/// the entry a White piece on `square` reads.
pub(crate) fn from_a8(square: Square) -> usize {
    (7 - square.rank().to_usize()) * 8 + square.file().to_usize()
}

/// The entry a Black piece reads: its square mirrored from rank to rank.
fn mirrored_from_a8(square: Square) -> usize {
    from_a8(square.flip_vertical())
}

fn toward_zero(numerator: i32, denominator: i32) -> i32 {
    numerator / denominator
}

/// `PeSTO`'s evaluation of `position` for its side to move, in centipawns.
pub(crate) fn evaluation(position: &Chess) -> Result<i32, String> {
    evaluation_by(position, PESTO)
}

/// The evaluation of `position` for its side to move, read by `reading`.
pub(crate) fn evaluation_by(position: &Chess, reading: Reading) -> Result<i32, String> {
    let tables = tables()?;
    let (mut opening, mut endgame, mut phase) = (0, 0, 0);
    for (square, piece) in position.board() {
        let entry = match piece.color {
            Color::White => from_a8(square),
            Color::Black => (reading.black_entry)(square),
        };
        let kind = tables.kind(piece.role);
        let sign = if position.us().contains(square) {
            1
        } else {
            -1
        };
        opening += sign * entry_of(&kind.opening, entry)?;
        endgame += sign * entry_of(&kind.endgame, entry)?;
        phase += kind.weight;
    }
    if !reading.endgame {
        endgame = opening;
    }
    if reading.capped {
        phase = phase.min(tables.maximum);
    }
    Ok((reading.divide)(
        opening * phase + endgame * (tables.maximum - phase),
        tables.maximum,
    ))
}

fn entry_of(squares: &[i32; 64], entry: usize) -> Result<i32, String> {
    squares
        .get(entry)
        .copied()
        .ok_or_else(|| format!("no table entry {entry}"))
}

/// One piece kind's numbers: for each square, laid out from a8, the piece
/// value plus the table entry, for the opening and for the endgame; and its
/// phase weight.
struct Kind {
    opening: [i32; 64],
    endgame: [i32; 64],
    weight: i32,
}

/// The numbers of `pesto.tsv`.
struct Tables {
    pawn: Kind,
    knight: Kind,
    bishop: Kind,
    rook: Kind,
    queen: Kind,
    king: Kind,
    /// The maximum game phase, which is also the divisor.
    maximum: i32,
}

impl Tables {
    fn kind(&self, role: Role) -> &Kind {
        match role {
            Role::Pawn => &self.pawn,
            Role::Knight => &self.knight,
            Role::Bishop => &self.bishop,
            Role::Rook => &self.rook,
            Role::Queen => &self.queen,
            Role::King => &self.king,
        }
    }
}

fn tables() -> Result<&'static Tables, String> {
    static PARSED: OnceLock<Result<Tables, String>> = OnceLock::new();
    PARSED
        .get_or_init(|| parse(TABLES))
        .as_ref()
        .map_err(Clone::clone)
}

/// Reads `pesto.tsv`. Every record must be one of those `Tables` needs, and
/// each must appear once.
fn parse(text: &str) -> Result<Tables, String> {
    let records: Vec<Vec<&str>> = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
        .collect();
    if records.len() != RECORDS {
        return Err(format!(
            "pesto.tsv: {} records, not {RECORDS}",
            records.len()
        ));
    }
    let kind = |name| parse_kind(&records, name);
    Ok(Tables {
        pawn: kind("pawn")?,
        knight: kind("knight")?,
        bishop: kind("bishop")?,
        rook: kind("rook")?,
        queen: kind("queen")?,
        king: kind("king")?,
        maximum: field(only(&records, &["maximum"])?, 1)?,
    })
}

fn parse_kind(records: &[Vec<&str>], name: &str) -> Result<Kind, String> {
    Ok(Kind {
        opening: squares(records, "opening", name)?,
        endgame: squares(records, "endgame", name)?,
        weight: field(only(records, &["weight", name])?, 2)?,
    })
}

/// The piece value plus the entry of each square, laid out from a8.
fn squares(records: &[Vec<&str>], phase: &str, kind: &str) -> Result<[i32; 64], String> {
    let value = field(only(records, &["value", phase, kind])?, 3)?;
    let mut squares = [0; 64];
    for (ranks_above, squares_of_rank) in squares.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let rank = (8 - ranks_above).to_string();
        let record = only(records, &["table", phase, kind, &rank])?;
        let entries = record
            .get(4..)
            .filter(|entries| entries.len() == 8)
            .ok_or_else(|| format!("pesto.tsv: {record:?} has not eight entries"))?;
        for (square, entry) in squares_of_rank.iter_mut().zip(entries) {
            *square = value + number(entry)?;
        }
    }
    Ok(squares)
}

/// The one record whose first fields are `prefix`.
fn only<'a>(records: &'a [Vec<&'a str>], prefix: &[&str]) -> Result<&'a [&'a str], String> {
    let mut found = records.iter().filter(|record| record.starts_with(prefix));
    match (found.next(), found.next()) {
        (Some(record), None) => Ok(record),
        (None, _) => Err(format!("pesto.tsv: no record {prefix:?}")),
        (Some(_), Some(_)) => Err(format!("pesto.tsv: more than one record {prefix:?}")),
    }
}

fn field(record: &[&str], index: usize) -> Result<i32, String> {
    let text = record
        .get(index)
        .ok_or_else(|| format!("pesto.tsv: {record:?} has no field {index}"))?;
    if record.len() == index + 1 {
        number(text)
    } else {
        Err(format!("pesto.tsv: {record:?} has more fields"))
    }
}

fn number(text: &str) -> Result<i32, String> {
    text.parse()
        .map_err(|error| format!("pesto.tsv: {text}: {error}"))
}

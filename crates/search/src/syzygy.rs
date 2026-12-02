use std::io;

use rules::{PieceKind, Position, Square};
use tablebase::{Tablebase, Wdl};

use crate::transposition_table::Bound;

mod root_tablebase;

pub(super) use root_tablebase::{Rank, RankedMoves, is_checkmate, rank_at, rank_moves};

pub(super) const TABLEBASE_WIN: i32 = 20_000;

#[derive(Clone, Copy)]
pub(super) struct Probe {
    pub(super) value: i32,
    pub(super) bound: Bound,
}

impl Probe {
    pub(super) fn from_wdl(wdl: Wdl, ply: u8) -> Self {
        let win = TABLEBASE_WIN - i32::from(ply);
        let (value, bound) = match wdl {
            Wdl::Win => (win, Bound::Lower),
            Wdl::CursedWin => (1, Bound::Exact),
            Wdl::Draw => (0, Bound::Exact),
            Wdl::BlessedLoss => (-1, Bound::Exact),
            Wdl::Loss => (-win, Bound::Upper),
        };
        Self { value, bound }
    }

    pub(super) fn ends_search(self, (alpha, beta): (i32, i32)) -> bool {
        match self.bound {
            Bound::Lower => self.value >= beta,
            Bound::Exact => true,
            Bound::Upper => self.value <= alpha,
        }
    }
}

pub(super) fn probe(tables: &Tablebase, position: &Position, ply: u8) -> io::Result<Option<Probe>> {
    if position.halfmove_clock() != 0 || exceeds_table_size(tables, position) {
        return Ok(None);
    }
    // The reader also checks the piece count and castling rights.
    Ok(tables
        .probe_wdl(position)?
        .map(|wdl| Probe::from_wdl(wdl, ply)))
}

pub(super) fn pieces(position: &Position) -> impl Iterator<Item = PieceKind> + '_ {
    Square::all().filter_map(|square| position.piece_at(square).map(rules::Piece::kind))
}

fn exceeds_table_size(tables: &Tablebase, position: &Position) -> bool {
    pieces(position).nth(tables.largest_piece_count()).is_some()
}

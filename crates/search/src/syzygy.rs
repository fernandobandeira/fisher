use std::io;

use rules::{Position, Square};
use tablebase::{Tablebase, Wdl};

use crate::{
    draws::{EarlierPositions, fifty_move_draw},
    transposition_table::Bound,
};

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

/// D137. Use the same availability checks as root ranking without selecting a
/// rank. Only the in-tree WDL probes count toward tbhits in this search.
pub(super) fn probes_inside(
    tables: &Tablebase,
    root: &Position,
    earlier: &EarlierPositions,
) -> io::Result<bool> {
    if root.castling_rights().next().is_some() || exceeds_table_size(tables, root) {
        return Ok(true);
    }

    let mut dtz_available = true;
    let mut winning = false;
    for movement in root.legal_moves() {
        let child = movement.play();
        if earlier.is_repetition_draw(&child, 1) || fifty_move_draw(&child) {
            continue;
        }
        let Some(wdl) = tables.probe_wdl(&child)? else {
            return Ok(true);
        };
        winning |= wdl < Wdl::Draw;
        if dtz_available && child.halfmove_clock() != 0 && wdl != Wdl::Draw {
            dtz_available = tables.probe_dtz(&child)?.is_some();
        }
    }
    Ok(!dtz_available && winning)
}

fn exceeds_table_size(tables: &Tablebase, position: &Position) -> bool {
    Square::all()
        .filter(|&square| position.piece_at(square).is_some())
        .nth(tables.largest_piece_count())
        .is_some()
}

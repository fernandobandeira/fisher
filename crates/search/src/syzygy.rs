use std::io;

use rules::{PieceKind, Position, Square};
use tablebase::{Tablebase, Wdl};

use crate::transposition_table::Bound;

mod root_tablebase;

pub(super) use root_tablebase::{Rank, RankedMoves, rank_at, rank_moves};

pub(super) const TABLEBASE_WIN: i32 = 20_000;

/// The requested Syzygy settings for a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TablebaseProbing {
    /// `SyzygyProbeDepth` as set. See **Probe depth** in the glossary for the value in use.
    pub syzygy_probe_depth: u8,
    /// Whether table results are scored under the fifty-move rule.
    pub fifty_move_rule: bool,
    /// `SyzygyProbeLimit` as set. See **Probe limit** in the glossary for the value in use.
    pub syzygy_probe_limit: usize,
}

impl Default for TablebaseProbing {
    fn default() -> Self {
        Self {
            syzygy_probe_depth: 1,
            fifty_move_rule: true,
            syzygy_probe_limit: 7,
        }
    }
}

impl TablebaseProbing {
    /// Whether these options change the settings in use for the loaded tables.
    #[must_use]
    pub fn changes_probing(self, previous: Self, tables: &Tablebase) -> bool {
        Probing::new(tables, self).settings != Probing::new(tables, previous).settings
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct EffectiveProbing {
    probe_limit: usize,
    probe_depth: u8,
    fifty_move_rule: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Probing<'a> {
    tables: &'a Tablebase,
    settings: EffectiveProbing,
}

impl<'a> Probing<'a> {
    pub(super) fn new(tables: &'a Tablebase, options: TablebaseProbing) -> Self {
        let largest = tables.largest_piece_count();
        Self {
            tables,
            settings: EffectiveProbing {
                probe_limit: options.syzygy_probe_limit.min(largest),
                probe_depth: if options.syzygy_probe_limit > largest {
                    0
                } else {
                    options.syzygy_probe_depth
                },
                fifty_move_rule: options.fifty_move_rule,
            },
        }
    }

    pub(super) fn probes_below_root(self) -> bool {
        self.settings.probe_limit != 0
    }

    pub(super) fn within_probe_limit(self, position: &Position) -> bool {
        let limit = self.settings.probe_limit;
        limit != 0 && pieces(position).take(limit + 1).count() <= limit
    }

    pub(super) fn probe(
        self,
        position: &Position,
        (ply, remaining_depth): (u8, u8),
    ) -> io::Result<Option<Probe>> {
        #[cfg(test)]
        crate::tests::observer::probe_started(position, (ply, remaining_depth));
        if self.settings.probe_limit == 0 || position.halfmove_clock() != 0 {
            return Ok(None);
        }
        let piece_count = pieces(position).take(self.settings.probe_limit + 1).count();
        if piece_count > self.settings.probe_limit
            || (piece_count == self.settings.probe_limit
                && remaining_depth < self.settings.probe_depth)
        {
            return Ok(None);
        }
        // The reader also checks castling rights.
        let answer = self
            .tables
            .probe_wdl(position)?
            .map(|wdl| Probe::from_wdl(wdl, ply, self.settings.fifty_move_rule));
        #[cfg(test)]
        if let Some(probe) = answer {
            crate::tests::observer::successful_probe(probe);
        }
        Ok(answer)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Probe {
    pub(super) value: i32,
    pub(super) bound: Bound,
}

impl Probe {
    pub(super) fn from_wdl(wdl: Wdl, ply: u8, fifty_move_rule: bool) -> Self {
        let win = TABLEBASE_WIN - i32::from(ply);
        let (value, bound) = match wdl {
            Wdl::Win => (win, Bound::Lower),
            Wdl::CursedWin if !fifty_move_rule => (win, Bound::Lower),
            Wdl::CursedWin => (1, Bound::Exact),
            Wdl::Draw => (0, Bound::Exact),
            Wdl::BlessedLoss if !fifty_move_rule => (-win, Bound::Upper),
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

pub(super) fn pieces(position: &Position) -> impl Iterator<Item = PieceKind> + '_ {
    Square::all().filter_map(|square| position.piece_at(square).map(rules::Piece::kind))
}

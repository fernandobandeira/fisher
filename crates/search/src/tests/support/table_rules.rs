#![cfg(test)]
//! The Syzygy tables of fisher-r6y D128, probed by shakmaty-syzygy 0.28.1, a
//! witness of D131. It uses no part of fisher: not its reader, and not the
//! draw or table code of `rules` or `search`.
//!
//! The numbers are Stockfish 19's, read at tag `sf_19` (revision
//! `edb0d9db6731067ec50ce619ff372b463bc4dd5d`) on 2026-11-30:
//!
//! - `src/search.cpp` lines 922 to 929: the probe conditions. Not the root,
//!   no more pieces than the largest table, a halfmove clock of 0, no
//!   castling right, and a remaining depth of at least one ply
//!   (`SyzygyProbeDepth` 1).
//! - `src/search.cpp` lines 942 to 953: `drawScore` is 1 under the default
//!   `Syzygy50MoveRule`, a win is `VALUE_TB - ss->ply` as a lower bound, a
//!   loss its negation as an upper bound, and a draw, a cursed win and a
//!   blessed loss are exact.
//! - `src/search.cpp` lines 955 to 970 and 1611 to 1612: an exact or cutting
//!   bound returns at once; at a PV node, a lower bound that does not cut
//!   raises the best score and alpha, and an upper bound that does not cut
//!   caps the best score once every move is searched.
//! - `src/uci.cpp` lines 566 to 581 and `src/score.cpp` lines 36 to 40: a
//!   win `VALUE_TB - ply` is written `cp 20000 - ply`, a loss
//!   `cp -20000 + ply`.
//!
//! In fisher's units (D128), a win at `ply` plies from the root scores
//! `TABLE_WIN - ply`, above every material score and below every mate score.
//! A draw scores 0. A cursed win scores 1 and a blessed loss -1, where
//! Stockfish's `VALUE_DRAW + 2 * wdl * drawScore` gives 2 and -2 internal
//! units: D128 sets fisher's values.

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

use shakmaty::{Chess, Position as _};
use shakmaty_syzygy::{SyzygyError, Tablebase, Wdl};

/// Stockfish 19's `TB_CP` (`src/uci.cpp` line 567): the score of a win the
/// table gives at the root. A win `ply` plies from the root scores
/// `TABLE_WIN - ply`.
pub(super) const TABLE_WIN: i32 = 20_000;

/// The 3 and 4 piece set committed in `test-data/syzygy/` (D131).
pub(super) const COMMITTED: &[&str] = &[concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/syzygy"
)];

/// A directory that holds no table (`test-data/syzygy/empty/`).
pub(super) const EMPTY: &[&str] = &[concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/syzygy/empty"
)];

/// The tables found in some directories, and the largest of them.
pub(super) struct Tables {
    tablebase: Tablebase<Chess>,
}

impl Tables {
    /// The largest number of pieces of any table loaded, 0 with none.
    pub(super) fn largest(&self) -> usize {
        self.tablebase.max_pieces()
    }

    /// D128's conditions, at a position that is not the root and has a
    /// remaining depth of at least one ply: no more pieces than the largest table,
    /// a halfmove clock of 0 and no castling right.
    pub(super) fn may_probe(&self, position: &Chess) -> bool {
        position.board().occupied().count() <= self.largest()
            && position.halfmoves() == 0
            && position.castles().castling_rights().is_empty()
    }

    /// The table's result for a position that meets the conditions, or
    /// `None` when no table loaded holds it, as Stockfish carries on after a
    /// failed probe.
    pub(super) fn wdl(&self, position: &Chess) -> Option<Wdl> {
        match self.tablebase.probe_wdl_after_zeroing(position) {
            Ok(wdl) => Some(wdl),
            Err(SyzygyError::MissingTable { .. }) => None,
            Err(error) => unreachable!("shakmaty-syzygy cannot probe {position:?}: {error}"),
        }
    }
}

impl Tables {
    /// D128's score for `position`, `ply` plies from the root, from its side
    /// to move, when it meets the conditions and a loaded table holds it: the
    /// score a variation that ends there must have. For the replay of a
    /// principal variation.
    pub(super) fn score_at(&self, position: &Chess, ply: u8) -> Option<i32> {
        if !self.may_probe(position) {
            return None;
        }
        let (Probe::Exact(score) | Probe::Lower(score) | Probe::Upper(score)) =
            probe_score(self.wdl(position)?, ply);
        Some(score)
    }
}

/// What a probe tells the search about a position `ply` plies from the root.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Probe {
    /// A draw, a cursed win or a blessed loss: the score, returned at once.
    Exact(i32),
    /// A win: the score is at least this.
    Lower(i32),
    /// A loss: the score is at most this.
    Upper(i32),
}

/// D128's score for a table result at `ply` plies from the root, from the
/// side to move.
pub(super) fn probe_score(wdl: Wdl, ply: u8) -> Probe {
    let win = TABLE_WIN - i32::from(ply);
    match wdl {
        Wdl::Win => Probe::Lower(win),
        Wdl::CursedWin => Probe::Exact(1),
        Wdl::Draw => Probe::Exact(0),
        Wdl::BlessedLoss => Probe::Exact(-1),
        Wdl::Loss => Probe::Upper(-win),
    }
}

/// The tables of `directories`, loaded once per test process.
pub(super) fn tables(directories: &'static [&'static str]) -> Arc<Tables> {
    static LOADED: OnceLock<Mutex<HashMap<&'static [&'static str], Arc<Tables>>>> = OnceLock::new();
    let mut loaded = LOADED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(loaded.entry(directories).or_insert_with(|| {
        let mut tablebase = Tablebase::new();
        for directory in directories {
            tablebase
                .add_directory(Path::new(directory))
                .unwrap_or_else(|error| unreachable!("cannot read {directory}: {error}"));
        }
        Arc::new(Tables { tablebase })
    }))
}

/// Decides what the table says about the newest position of a walk, `ply`
/// plies from the root with a remaining depth of `remaining` plies, or `None` when
/// it is not probed. The reference's rule is `d128`; a test may pass a
/// broken one to see a check fail.
pub(super) type TableRule = fn(&Tables, &Chess, u8, usize) -> Option<Probe>;

/// D128: a position with a remaining depth of at least one ply that meets the
/// conditions of `Tables::may_probe`, and that a loaded table holds.
pub(super) fn d128(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    if remaining == 0 || !tables.may_probe(position) {
        return None;
    }
    tables.wdl(position).map(|wdl| probe_score(wdl, ply))
}

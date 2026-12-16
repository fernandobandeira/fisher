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
//! - `src/syzygy/tbprobe.cpp` lines 1790 to 1960: `root_probe`,
//!   `root_probe_wdl` and `rank_root_moves`, which turn probing inside the
//!   search off when the root is in the tables (fisher-r6y D137).
//!
//! The three options of D155 (fisher-a2q.10 to fisher-a2q.12, staged on
//! 2026-12-03 by an author who implements none of them) are `Settings`,
//! read in the same revision (fisher-r6y D159):
//!
//! - `src/syzygy/tbprobe.cpp` lines 1916 to 1927 (`rank_root_moves`): the
//!   limit in use, Stockfish's `cardinality`, is the smaller of
//!   `SyzygyProbeLimit` and the largest table; when `SyzygyProbeLimit`
//!   exceeds the largest table the probe depth in use is 0, and otherwise
//!   it is `SyzygyProbeDepth`. A limit in use of 0 probes nothing.
//! - `src/search.cpp` lines 923 to 929: a position is probed only with no
//!   more pieces than the limit in use, and, when its pieces equal that
//!   limit, with a remaining depth of at least the probe depth in use.
//!   fisher's remaining depth at a position, its search depth less its ply,
//!   is Stockfish's `depth` there: both count plies, and Stockfish probes in
//!   `search` only, never in `qsearch`, where its depth has run out, as
//!   fisher probes nothing at the horizon (D128). Stockfish's reductions and
//!   extensions change which depth a node gets, not this mapping.
//! - `src/search.cpp` line 942: `drawScore` is 0 without
//!   `Syzygy50MoveRule`, so a cursed win is a lower bound and a blessed loss
//!   an upper bound, scored as a win and a loss are.
//! - `src/syzygy/tbprobe.cpp` line 1819 (`root_probe`): without the rule, a
//!   root move to a draw by the fifty-move rule is probed by DTZ, not taken
//!   as a draw.
//!
//! In fisher's units (D128), a win at `ply` plies from the root scores
//! `TABLE_WIN - ply`, above any evaluation and below every winning mate score.
//! A draw scores 0. A cursed win scores 1 and a blessed loss -1, where
//! Stockfish's `VALUE_DRAW + 2 * wdl * drawScore` gives 2 and -2 internal
//! units: D128 sets fisher's values.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

use shakmaty::{Chess, Position as _};
use shakmaty_syzygy::{SyzygyError, Tablebase, Wdl};

use super::draw_rules::{fifty_move_rule, third_occurrence};

/// Stockfish 19's `TB_CP` (`src/uci.cpp` line 567): the score of a win the
/// table gives at the root. A win `ply` plies from the root scores
/// `TABLE_WIN - ply`.
pub(super) const TABLE_WIN: i32 = 20_000;

/// The 3 and 4 piece set committed in `verification/fixtures/syzygy/` (D131).
pub(super) const COMMITTED: &[&str] = &[concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy"
)];

/// The committed set and the 5-piece pair of D158 that holds a cursed win
/// and a blessed loss (`verification/fixtures/syzygy/cursed-win/`, `KRBvKR`).
pub(super) const WITH_CURSED_WIN: &[&str] = &[
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/fixtures/syzygy"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/fixtures/syzygy/cursed-win"
    ),
];

/// The committed set and the WDL file of the pair alone
/// (`verification/fixtures/syzygy/cursed-win-wdl/`): a root in `KRBvKR` has no DTZ.
pub(super) const WITH_CURSED_WIN_WDL: &[&str] = &[
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/fixtures/syzygy"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/fixtures/syzygy/cursed-win-wdl"
    ),
];

/// A directory that holds no table (`verification/fixtures/syzygy/empty/`).
pub(super) const EMPTY: &[&str] = &[concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy/empty"
)];

/// The options of D155: `SyzygyProbeDepth`, `Syzygy50MoveRule` and
/// `SyzygyProbeLimit`, as the GUI sets them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Settings {
    pub(super) probe_depth: u8,
    pub(super) rule50: bool,
    pub(super) limit: u8,
}

impl Settings {
    /// Stockfish 19's defaults (D155), which are D128.
    pub(super) const DEFAULT: Self = Self {
        probe_depth: 1,
        rule50: true,
        limit: 7,
    };
}

/// The tables found in some directories, the largest of them, and the
/// options they are probed under.
pub(super) struct Tables {
    tablebase: Tablebase<Chess>,
    settings: Settings,
}

impl Tables {
    /// The largest number of pieces of any table loaded, 0 with none.
    pub(super) fn largest(&self) -> usize {
        self.tablebase.max_pieces()
    }

    /// Stockfish's `cardinality`: the smaller of the limit and the largest
    /// table.
    pub(super) fn limit_in_use(&self) -> usize {
        usize::from(self.settings.limit).min(self.largest())
    }

    /// Stockfish's `probeDepth`: 0 when the limit exceeds the largest table.
    pub(super) fn probe_depth_in_use(&self) -> usize {
        if usize::from(self.settings.limit) > self.largest() {
            0
        } else {
            usize::from(self.settings.probe_depth)
        }
    }

    /// The options of search.cpp lines 923 to 929, at a position that is
    /// not the root with `remaining` plies of depth: at least one, no more
    /// pieces than the limit in use, the probe depth in use where its pieces
    /// equal that limit, a halfmove clock of 0 and no castling right.
    pub(super) fn allows(&self, position: &Chess, remaining: usize) -> bool {
        // The cheap tests first: most positions a walk meets are at the
        // horizon or have a halfmove clock above 0.
        if remaining == 0
            || position.halfmoves() != 0
            || !position.castles().castling_rights().is_empty()
        {
            return false;
        }
        let pieces = position.board().occupied().count();
        let limit = self.limit_in_use();
        limit > 0 && pieces <= limit && (pieces < limit || remaining >= self.probe_depth_in_use())
    }

    /// search.cpp lines 942 to 953 under the options: `probe_score`, with a
    /// cursed win and a blessed loss scored as a win and a loss without
    /// `Syzygy50MoveRule`.
    pub(super) fn probe(&self, wdl: Wdl, ply: u8) -> Probe {
        let wdl = match wdl {
            Wdl::CursedWin if !self.settings.rule50 => Wdl::Win,
            Wdl::BlessedLoss if !self.settings.rule50 => Wdl::Loss,
            wdl @ (Wdl::Win | Wdl::CursedWin | Wdl::Draw | Wdl::BlessedLoss | Wdl::Loss) => wdl,
        };
        probe_score(wdl, ply)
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

    /// Whether a DTZ probe of `position` succeeds: false when the DTZ table
    /// it needs is not loaded. A drawn position, or one whose best move is a
    /// capture or pawn move, needs no DTZ table, as in Stockfish's
    /// `probe_dtz`.
    fn dtz_probe_succeeds(&self, position: &Chess) -> bool {
        self.dtz(position).is_some()
    }

    /// The DTZ table's distance for `position`, from its side to move, with
    /// its rounding ignored, or `None` when the DTZ table it needs is not
    /// loaded.
    pub(super) fn dtz(&self, position: &Chess) -> Option<i32> {
        match self.tablebase.probe_dtz(position) {
            Ok(dtz) => Some(dtz.ignore_rounding().0),
            Err(SyzygyError::MissingTable { .. }) => None,
            Err(error) => unreachable!("shakmaty-syzygy cannot probe {position:?}: {error}"),
        }
    }

    /// Whether `Syzygy50MoveRule` is on.
    pub(super) fn rule50(&self) -> bool {
        self.settings.rule50
    }
}

impl Tables {
    /// D128's score for `position`, `ply` plies from the root, from its side
    /// to move, when it meets the conditions and a loaded table holds it: the
    /// score a variation that ends there must have. For the replay of a
    /// principal variation.
    pub(super) fn score_at(&self, position: &Chess, ply: u8) -> Option<i32> {
        if !self.allows(position, usize::MAX) {
            return None;
        }
        let (Probe::Exact(score) | Probe::Lower(score) | Probe::Upper(score)) =
            self.probe(self.wdl(position)?, ply);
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

/// The tables of `directories`, WDL and DTZ, loaded once per test process.
pub(super) fn tables(directories: &'static [&'static str]) -> Arc<Tables> {
    load(directories, true, Settings::DEFAULT)
}

/// The WDL tables of `directories` alone, as if their DTZ files were
/// missing, loaded once per test process.
pub(super) fn wdl_tables(directories: &'static [&'static str]) -> Arc<Tables> {
    load(directories, false, Settings::DEFAULT)
}

/// The tables of `directories`, WDL and DTZ, probed under `settings`.
pub(super) fn tables_with(directories: &'static [&'static str], settings: Settings) -> Arc<Tables> {
    load(directories, true, settings)
}

type Loaded = HashMap<(&'static [&'static str], bool, Settings), Arc<Tables>>;

fn load(directories: &'static [&'static str], with_dtz: bool, settings: Settings) -> Arc<Tables> {
    static LOADED: OnceLock<Mutex<Loaded>> = OnceLock::new();
    let mut loaded = LOADED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(
        loaded
            .entry((directories, with_dtz, settings))
            .or_insert_with(|| {
                let mut tablebase = Tablebase::new();
                for directory in directories {
                    let files = std::fs::read_dir(directory)
                        .unwrap_or_else(|error| unreachable!("cannot read {directory}: {error}"));
                    for file in files {
                        let path = file
                            .unwrap_or_else(|error| {
                                unreachable!("cannot read {directory}: {error}")
                            })
                            .path();
                        let wanted = match path.extension().and_then(|extension| extension.to_str())
                        {
                            Some("rtbw") => true,
                            Some("rtbz") => with_dtz,
                            _ => false,
                        };
                        if wanted {
                            tablebase.add_file(&path).unwrap_or_else(|error| {
                                unreachable!("cannot read {}: {error}", path.display())
                            });
                        }
                    }
                }
                Arc::new(Tables {
                    tablebase,
                    settings,
                })
            }),
    )
}

/// Decides what the table says about the newest position of a walk, `ply`
/// plies from the root with a remaining depth of `remaining` plies, or `None` when
/// it is not probed. The reference's rule is `d128`; a test may pass a
/// broken one to see a check fail.
pub(super) type TableRule = fn(&Tables, &Chess, u8, usize) -> Option<Probe>;

/// D128: a position with a remaining depth of at least one ply that meets the
/// conditions of `Tables::may_probe`, and that a loaded table holds. Under
/// options other than the defaults, D159: `Tables::allows` and
/// `Tables::probe`; with the defaults they are D128's conditions and scores.
pub(super) fn d128(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    if !tables.allows(position, remaining) {
        return None;
    }
    tables.wdl(position).map(|wdl| tables.probe(wdl, ply))
}

/// fisher-r6y D137, as Stockfish 19's `Tablebases::rank_root_moves`
/// (`src/syzygy/tbprobe.cpp` lines 1904 to 1960) decides it: whether the
/// search probes inside the tree below the newest position of `game`, its
/// root. `game` holds the positions of the game, oldest first.
///
/// - A root with more pieces than the largest table, or with a castling
///   right, is not in the tables: D128 probes as usual (line 1932).
/// - Otherwise the root moves are ranked by DTZ, `root_probe` (lines 1790 to
///   1863). When every probe it needs succeeds, the root is in the tables
///   and DTZ is available: nothing is probed below it (line 1954).
/// - When one fails, a DTZ table is missing and the root moves are ranked by
///   WDL, `root_probe_wdl` (lines 1870 to 1902). When every WDL probe
///   succeeds, probing stays on only if the best root move's `tbScore` is
///   above `VALUE_DRAW`: a win, or a cursed win, whose `tbScore` is
///   `VALUE_DRAW + 2` (line 146).
/// - When a WDL probe fails too, the root is not in the tables: D128 as
///   usual.
pub(super) fn probes_inside(tables: &Tables, game: &[Chess]) -> bool {
    let Some(root) = game.last() else {
        return true;
    };
    // The limit in use (D159), the largest table under the defaults.
    if !(root.board().occupied().count() <= tables.limit_in_use()
        && root.castles().castling_rights().is_empty())
    {
        return true;
    }
    let lines: Vec<Vec<Chess>> = root
        .legal_moves()
        .into_iter()
        .map(|movement| {
            let mut child = root.clone();
            child.play_unchecked(movement);
            game.iter().cloned().chain([child]).collect()
        })
        .collect();
    if lines.iter().all(|line| root_probe_succeeds(tables, line)) {
        return false;
    }
    let ranked: Option<Vec<Wdl>> = lines
        .iter()
        .map(|line| root_move_wdl(tables, line))
        .collect();
    ranked.is_none_or(|wdls| wdls.into_iter().max().is_some_and(|best| best > Wdl::Draw))
}

/// The table scores a variation from the newest position of `game`, its
/// root, may end at in the replay of D5 (`principal_variation::verify_with_tables`):
/// `Tables::score_at`, or none when D137 turns probing below that root off
/// (`probes_inside`), as the reference's search does.
pub(super) fn replay_scores<'a>(
    tables: &'a Tables,
    game: &[Chess],
) -> impl Fn(&Chess, u8) -> Option<i32> + use<'a> {
    let probing = probes_inside(tables, game);
    move |position, ply| {
        if probing {
            tables.score_at(position, ply)
        } else {
            None
        }
    }
}

/// Whether `root_probe` gets a DTZ for the root move that reaches the newest
/// position of `line` (lines 1810 to 1835): a capture or pawn move needs the
/// WDL table, a draw by the fifty-move rule or by repetition needs none, and
/// any other move the DTZ table.
fn root_probe_succeeds(tables: &Tables, line: &[Chess]) -> bool {
    let Some(child) = line.last() else {
        return false;
    };
    if child.halfmoves() == 0 {
        tables.wdl(child).is_some()
    } else if (tables.settings.rule50 && fifty_move_rule(child)) || third_occurrence(line) {
        true
    } else {
        tables.dtz_probe_succeeds(child)
    }
}

/// `root_probe_wdl`'s result for the root move that reaches the newest
/// position of `line`, from the root's side to move (lines 1884 to 1890), or
/// `None` when the probe fails.
fn root_move_wdl(tables: &Tables, line: &[Chess]) -> Option<Wdl> {
    let child = line.last()?;
    if fifty_move_rule(child) || third_occurrence(line) {
        Some(Wdl::Draw)
    } else {
        tables.wdl(child).map(|wdl| -wdl)
    }
}

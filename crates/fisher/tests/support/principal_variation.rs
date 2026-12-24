//! Replays a principal variation with shakmaty under D5 in fisher-r6y, with
//! the draws by rule of D119 and D120, and the second occurrence after the
//! root of D121 (fisher-3gq6). Whether a position is drawn is
//! shakmaty's answer: no part of fisher decides it.
//!
//! `verify_with_tables` also accepts a variation that ends at a position the
//! Syzygy tables hold (fisher-r6y D128, fisher-wkh.4), with exactly the score
//! D128 gives it. The tables are read by shakmaty-syzygy 0.28.1, a witness of
//! D131: no part of fisher reads them here.
//!
//! At a root the tables rank (D154, fisher-wkh.6), both tables forms take
//! the root move's table result as the score and allow no move beyond the
//! searched depth, whichever horizon the search has.
//!
//! `verify_past_the_horizon_after` and `verify_past_the_horizon_with_tables`
//! replay a variation of a search that looks past the horizon (fisher-esh.2,
//! fisher-r6y D141 to D143); the other forms replay one that stops at it.
//!
//! A variation that ends at neither a draw, a table position, a checkmate
//! nor a stalemate ends where the evaluation equals the score (D5's fourth
//! check, as D166 words it). The replay reads `PeSTO`'s tables from the
//! staged data file (fisher-b2e.2, D162).

#[path = "horizon_eligibility.rs"]
mod horizon_eligibility;

use horizon_eligibility::eligible_outside_check;

use std::{io, num::NonZeroU32, path::Path};

use shakmaty::{
    CastlingMode, Chess, EnPassantMode, Move, Position as _, Setup, fen::Fen, uci::UciMove,
};
use shakmaty_syzygy::{SyzygyError, Tablebase, Wdl};

use super::reference_move;

/// The magnitude of a score for checkmate at the root. A score for checkmate
/// `plies` away is `MATE_SCORE - plies`, signed for the root's side to move.
/// It is greater than any evaluation, even with promotions.
pub(super) const MATE_SCORE: i32 = 100_000;

/// A win the tables give at `ply` plies from the root scores
/// `TABLE_WIN - ply`, as Stockfish 19 writes it (`TB_CP`, `src/uci.cpp` line
/// 567 at `sf_19`).
const TABLE_WIN: i32 = 20_000;

/// The options of fisher-r6y D155 a session sets for the tables:
/// `SyzygyProbeDepth`, `Syzygy50MoveRule` and `SyzygyProbeLimit`. Staged
/// on 2026-12-03 for fisher-a2q.10 to fisher-a2q.12 by an author who
/// implements none of them; their rules are D159's, Stockfish 19's at
/// `sf_19`: `Tablebases::rank_root_moves` (`src/syzygy/tbprobe.cpp` lines
/// 1904 to 1960) and the probe of `src/search.cpp` lines 922 to 953.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct TableOptions {
    pub(super) probe_depth: u8,
    pub(super) rule50: bool,
    pub(super) limit: u8,
}

impl TableOptions {
    /// Stockfish 19's defaults (D155), under which D128 holds unchanged.
    pub(super) const DEFAULT: Self = Self {
        probe_depth: 1,
        rule50: true,
        limit: 7,
    };
}

/// The Syzygy tables of a session's `SyzygyPath`, read by shakmaty-syzygy.
pub(super) struct Tables {
    tablebase: Tablebase<Chess>,
    options: TableOptions,
}

impl Tables {
    /// Every WDL and DTZ table in `directories`.
    pub(super) fn open<'a>(directories: impl IntoIterator<Item = &'a Path>) -> io::Result<Self> {
        Self::load(directories, true)
    }

    /// The WDL tables in `directories` alone, as if their DTZ files were
    /// missing.
    pub(super) fn wdl_only<'a>(
        directories: impl IntoIterator<Item = &'a Path>,
    ) -> io::Result<Self> {
        Self::load(directories, false)
    }

    fn load<'a>(directories: impl IntoIterator<Item = &'a Path>, dtz: bool) -> io::Result<Self> {
        let mut tablebase = Tablebase::new();
        for directory in directories {
            for file in std::fs::read_dir(directory)? {
                let path = file?.path();
                let wanted = match path.extension().and_then(|extension| extension.to_str()) {
                    Some("rtbw") => true,
                    Some("rtbz") => dtz,
                    _ => false,
                };
                if wanted {
                    tablebase.add_file(&path)?;
                }
            }
        }
        Ok(Self {
            tablebase,
            options: TableOptions::DEFAULT,
        })
    }

    pub(super) fn rank_of(
        &self,
        earlier: &[Chess],
        root: &Chess,
        eligible: &[String],
        movement: &str,
    ) -> io::Result<Option<i32>> {
        let mut game = earlier.to_vec();
        game.push(root.clone());
        let Some(ranking) = self.ranking(&game, eligible).map_err(io::Error::other)? else {
            return Ok(None);
        };
        // DTZ uses the reversible history through the root for every move.
        // A third occurrence reached by one particular move is judged separately.
        let repeated = game
            .iter()
            .rev()
            .take(1 + usize::try_from(root.halfmoves()).unwrap_or(usize::MAX / 2))
            .enumerate()
            .any(|(index, position)| {
                game.iter()
                    .rev()
                    .take(index)
                    .any(|later| sameness(later) == sameness(position))
            });
        let ranks = root_move_lines(&game, root, eligible)
            .into_iter()
            .map(|line| {
                self.rank_order(&line, root, ranking, repeated)
                    .map_err(io::Error::other)
            })
            .collect::<io::Result<Vec<_>>>()?;
        let mut child = root.clone();
        child.play_unchecked(
            reference_move(root, movement)
                .ok_or_else(|| io::Error::other("illegal ranked root move"))?,
        );
        game.push(child);
        let selected = self
            .rank_order(&game, root, ranking, repeated)
            .map_err(io::Error::other)?;
        let higher = ranks.iter().filter(|rank| **rank > selected).count();
        Ok(Some(-i32::try_from(higher).map_err(io::Error::other)?))
    }

    // The rank bands and the DTZ tie breaker come from the Stockfish 19
    // root probe described in verification/expectations/syzygy/search/.
    fn rank_order(
        &self,
        line: &[Chess],
        root: &Chess,
        ranking: Ranking,
        repeated: bool,
    ) -> Result<i64, String> {
        let child = line.last().ok_or_else(|| "empty root move".to_owned())?;
        if ranking == Ranking::Wdl {
            return if root_move_drawn(line) {
                Ok(0)
            } else {
                match self.wdl(child)? {
                    Some(Wdl::Loss) => Ok(2),
                    Some(Wdl::BlessedLoss) => Ok(1),
                    Some(Wdl::Draw) => Ok(0),
                    Some(Wdl::CursedWin) => Ok(-1),
                    Some(Wdl::Win) => Ok(-2),
                    None => Err("missing WDL for ranked root move".to_owned()),
                }
            };
        }
        if self.dtz_drawn(line) {
            return Ok(0);
        }
        let dtz = self.root_dtz(child)?;
        let distance = i64::from(dtz.unsigned_abs());
        let clock = i64::from(root.halfmoves());
        let distance_breaks_ties = root.board().pawns().is_empty()
            && (root.board().occupied().count() == 3
                || (root.board().occupied().count() == 4
                    && root.board().rooks().is_empty()
                    && root.board().queens().is_empty()));
        let tie = if distance_breaks_ties { distance } else { 0 };
        const BEST: i64 = 1 << 18;
        Ok(match dtz.cmp(&0) {
            std::cmp::Ordering::Greater if clock + distance < 100 && !repeated => BEST - tie,
            std::cmp::Ordering::Greater => BEST / 2 - clock - distance,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Less if clock + 2 * distance < 100 => -BEST + tie,
            std::cmp::Ordering::Less => -BEST / 2 + clock + distance,
        })
    }

    fn root_dtz(&self, child: &Chess) -> Result<i32, String> {
        let missing = || "tablebase rank needs the result for every eligible move".to_owned();
        if child.halfmoves() == 0 {
            return Ok(match -self.wdl(child)?.ok_or_else(missing)? {
                Wdl::Win => 1,
                Wdl::CursedWin => 101,
                Wdl::Draw => 0,
                Wdl::BlessedLoss => -101,
                Wdl::Loss => -1,
            });
        }
        let dtz = -self.dtz(child)?.ok_or_else(missing)?;
        if child.is_checkmate() {
            Ok(1)
        } else {
            Ok(dtz + dtz.signum())
        }
    }

    /// The same tables probed under `options` (D159).
    pub(super) fn with_options(self, options: TableOptions) -> Self {
        Self { options, ..self }
    }

    /// Stockfish's `cardinality`: the smaller of `SyzygyProbeLimit` and the
    /// largest table loaded.
    fn limit_in_use(&self) -> usize {
        usize::from(self.options.limit).min(self.tablebase.max_pieces())
    }

    /// Stockfish's `probeDepth`: 0 when `SyzygyProbeLimit` exceeds the
    /// largest table loaded, `SyzygyProbeDepth` otherwise.
    fn probe_depth_in_use(&self) -> u8 {
        if usize::from(self.options.limit) > self.tablebase.max_pieces() {
            0
        } else {
            self.options.probe_depth
        }
    }

    /// D128's score for `position`, `ply` plies from the root with
    /// `remaining` plies of depth below it, from its side to move: `None`
    /// unless it has no more pieces than the limit in use (the largest table
    /// under the defaults), at least the probe depth in use below it when
    /// its pieces equal that limit, a halfmove clock of 0 and no castling
    /// right, and a loaded table holds it. Without `Syzygy50MoveRule` a
    /// cursed win and a blessed loss score as a win and a loss (D159).
    fn score_at(&self, position: &Chess, ply: u8, remaining: u8) -> Result<Option<i32>, String> {
        let pieces = position.board().occupied().count();
        let limit = self.limit_in_use();
        if pieces > limit
            || (pieces == limit && remaining < self.probe_depth_in_use())
            || position.halfmoves() != 0
            || !position.castles().castling_rights().is_empty()
        {
            return Ok(None);
        }
        let win = TABLE_WIN - i32::from(ply);
        let rule50 = self.options.rule50;
        Ok(self.wdl(position)?.map(|wdl| match wdl {
            Wdl::Win => win,
            Wdl::CursedWin if !rule50 => win,
            Wdl::CursedWin => 1,
            Wdl::Draw => 0,
            Wdl::BlessedLoss if !rule50 => -win,
            Wdl::BlessedLoss => -1,
            Wdl::Loss => -win,
        }))
    }

    /// The WDL table's result for `position`, or `None` when no table
    /// loaded holds it.
    fn wdl(&self, position: &Chess) -> Result<Option<Wdl>, String> {
        match self.tablebase.probe_wdl_after_zeroing(position) {
            Ok(wdl) => Ok(Some(wdl)),
            Err(SyzygyError::MissingTable { .. }) => Ok(None),
            Err(error) => Err(format!(
                "shakmaty-syzygy cannot probe {position:?}: {error}"
            )),
        }
    }

    /// Whether a DTZ probe of `position` succeeds.
    fn dtz_probe_succeeds(&self, position: &Chess) -> Result<bool, String> {
        Ok(self.dtz(position)?.is_some())
    }

    /// The DTZ table's distance for `position`, from its side to move, or
    /// `None` when no table loaded holds it.
    fn dtz(&self, position: &Chess) -> Result<Option<i32>, String> {
        match self.tablebase.probe_dtz(position) {
            Ok(dtz) => Ok(Some(dtz.ignore_rounding().0)),
            Err(SyzygyError::MissingTable { .. }) => Ok(None),
            Err(error) => Err(format!(
                "shakmaty-syzygy cannot probe {position:?}: {error}"
            )),
        }
    }

    /// How the tables rank the newest position of `game`, its root, as
    /// Stockfish 19's `Tablebases::rank_root_moves` decides it
    /// (`src/syzygy/tbprobe.cpp` lines 1904 to 1960 at `sf_19`): by DTZ when
    /// `root_probe` knows every eligible root move, by WDL when only `root_probe_wdl`
    /// does, and not at all when the root has more pieces than the largest
    /// table, a castling right, no legal move, or an eligible root move no
    /// table holds.
    /// The same rule as `rank_moves` in `search`, written again here.
    fn ranking(
        &self,
        game: &[Chess],
        eligible_root_moves: &[String],
    ) -> Result<Option<Ranking>, String> {
        let Some(root) = game.last() else {
            return Ok(None);
        };
        if root.board().occupied().count() > self.limit_in_use()
            || !root.castles().castling_rights().is_empty()
        {
            return Ok(None);
        }
        let lines = root_move_lines(game, root, eligible_root_moves);
        if lines.is_empty() {
            return Ok(None);
        }
        // root_probe: the WDL after a capture or pawn move, nothing after a
        // draw by the fifty-move rule or repetition, the DTZ otherwise.
        let mut ranked_by_dtz = true;
        for line in &lines {
            let Some(child) = line.last() else { continue };
            let probed = if child.halfmoves() == 0 {
                self.wdl(child)?.is_some()
            } else if self.dtz_drawn(line) {
                true
            } else {
                self.dtz_probe_succeeds(child)?
            };
            ranked_by_dtz &= probed;
        }
        if ranked_by_dtz {
            return Ok(Some(Ranking::Dtz));
        }
        // root_probe_wdl: every root move's WDL, or no ranking.
        for line in &lines {
            let Some(child) = line.last() else { continue };
            if !root_move_drawn(line) && self.wdl(child)?.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(Ranking::Wdl))
    }

    /// D154's score for the root move that ends `line`, from the side to
    /// move at the root, `clock` its halfmove clock: 0 for a root move drawn
    /// by rule; otherwise, ranked by WDL, the WDL after the move (20000 for a
    /// win, 1 for a cursed win, 0, -1, -20000), and ranked by DTZ, the sign
    /// of the root move's DTZ, 20000 when its distance and the clock together
    /// stay within the fifty-move rule (`|dtz| + clock <= 100`) and 1
    /// otherwise. The root move's DTZ is Stockfish 19's `root_probe`'s
    /// (`../../../../verification/expectations/syzygy/search/README.md`, "The root
    /// positions"): `dtz_before_zeroing` of the WDL after a capture or pawn
    /// move (1, 101, 0, -101, -1), and otherwise the DTZ after the move,
    /// negated and moved one ply further from 0. The same rule as
    /// `table_score` in the tests of `search`, written again here, with the
    /// distances read by shakmaty-syzygy. A checkmating root move scores a
    /// mate instead (`verify_ranked_root`).
    fn root_move_score(&self, line: &[Chess], ranking: Ranking, clock: u32) -> Result<i32, String> {
        let Some(child) = line.last() else {
            return Err("no root move".to_owned());
        };
        let rule50 = self.options.rule50;
        let drawn = match ranking {
            Ranking::Dtz => self.dtz_drawn(line),
            Ranking::Wdl => root_move_drawn(line),
        };
        if drawn {
            return Ok(0);
        }
        let missing = || format!("no table holds {child:?}");
        let wdl = -self.wdl(child)?.ok_or_else(missing)?;
        if ranking == Ranking::Wdl {
            // root_probe_wdl, line 1896: without the rule, a cursed win and
            // a blessed loss take the values of a win and a loss.
            return Ok(match wdl {
                Wdl::Win => TABLE_WIN,
                Wdl::CursedWin if !rule50 => TABLE_WIN,
                Wdl::CursedWin => 1,
                Wdl::Draw => 0,
                Wdl::BlessedLoss if !rule50 => -TABLE_WIN,
                Wdl::BlessedLoss => -1,
                Wdl::Loss => -TABLE_WIN,
            });
        }
        let dtz = if child.halfmoves() == 0 {
            match wdl {
                Wdl::Win => 1,
                Wdl::CursedWin => 101,
                Wdl::Draw => 0,
                Wdl::BlessedLoss => -101,
                Wdl::Loss => -1,
            }
        } else {
            let after = -self.dtz(child)?.ok_or_else(missing)?;
            after + after.signum()
        };
        // root_probe's bound is 1 without the rule: every rank above 0 is
        // a win, and every rank below it a loss.
        let within = !rule50 || dtz.unsigned_abs() + clock.min(100) <= 100;
        Ok(dtz.signum() * if within { TABLE_WIN } else { 1 })
    }

    /// `root_probe`'s draw after a root move (line 1819): `(rule50 &&
    /// pos.is_draw(1)) || pos.is_repetition(1)`. Without the rule a root move
    /// to a halfmove clock of 100 is probed by DTZ.
    fn dtz_drawn(&self, line: &[Chess]) -> bool {
        if self.options.rule50 {
            root_move_drawn(line)
        } else {
            root_move_repeated(line)
        }
    }
}

/// Which table ranks a root (Stockfish 19's `root_probe` or
/// `root_probe_wdl`).
#[derive(Clone, Copy, Eq, PartialEq)]
enum Ranking {
    Dtz,
    Wdl,
}

/// The positions of `game`, then the position after each eligible move of
/// `root`, its newest.
fn root_move_lines(
    game: &[Chess],
    root: &Chess,
    eligible_root_moves: &[String],
) -> Vec<Vec<Chess>> {
    root.legal_moves()
        .into_iter()
        .filter(|&movement| {
            eligible_root_moves.is_empty()
                || eligible_root_moves.contains(&UciMove::from_standard(movement).to_string())
        })
        .map(|movement| {
            let mut child = root.clone();
            child.play_unchecked(movement);
            game.iter().cloned().chain([child]).collect()
        })
        .collect()
}

/// Stockfish's `is_draw(1)` after a root move: a halfmove clock of 100 or more
/// without checkmate, or a third occurrence.
fn root_move_drawn(line: &[Chess]) -> bool {
    let Some(newest) = line.last() else {
        return false;
    };
    root_move_repeated(line) || (newest.halfmoves() >= 100 && !newest.is_checkmate())
}

/// A third occurrence after a root move.
fn root_move_repeated(line: &[Chess]) -> bool {
    let Some((newest, before)) = line.split_last() else {
        return false;
    };
    let newest_sameness = sameness(newest);
    let occurrences = 1 + before
        .iter()
        .filter(|&earlier| sameness(earlier) == newest_sameness)
        .count();
    occurrences >= 3
}

/// Checks `variation` from a position given alone, with no earlier positions.
pub(super) fn verify(
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_after(&[], start, depth, score, variation)
}

/// Checks that every move of `variation` is legal in turn, and that the
/// variation supports `score`, from the side to move at `start`. `earlier`
/// holds the positions of the game before `start`, oldest first: those the
/// moves of the `position` command pass through.
///
/// - a variation that ends at a draw by rule or at a second occurrence after
///   the root (D121), at the depth or before it, has
///   a score of 0;
/// - any other variation of `depth` plies ends where the evaluation
///   ([`evaluation`]) equals the score;
/// - a shorter one ends in checkmate at the reported distance, or in stalemate
///   with a score of 0.
pub(super) fn verify_after(
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_under(
        Horizon::Stops,
        None,
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// `verify_after` for a search that looks past the horizon (D141 to D143).
/// The variation may run past the depth:
///
/// - each move played from a position at the depth or past it is in the
///   Capture group (a capture, en passant included, or a promotion to a
///   queen), unless that position is in check;
/// - a checkmate ends it at the reported mate distance, at the depth or past
///   it too, and a stalemate with a score of 0;
/// - any other variation of `depth` plies or more ends at a position whose
///   side to move is not in check, since a side in check may not stand pat,
///   where the evaluation ([`piece_square_tables::evaluation`]) equals the score.
///
/// A draw by rule ends it as in `verify_after`.
pub(super) fn verify_past_the_horizon_after(
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_under(
        Horizon::LookedPast,
        None,
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// Whether the search that gave the variation stops at the horizon or looks
/// past it.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Horizon {
    Stops,
    LookedPast,
}

/// `verify_after` while `tables` are loaded. A variation may also end before
/// the depth at a position that is neither checkmate nor stalemate, has no
/// more pieces than the largest table, a halfmove clock of 0 and no castling
/// right (D128's conditions for a probe), and that a loaded table holds. Its
/// score is then exactly D128's for the table's result at that ply, signed
/// for the side to move at `start`: `TABLE_WIN - ply` for a win, its negation
/// for a loss, 0 for a draw, 1 and -1 for a cursed win and a blessed loss. A
/// checkmate inside the depth still ends where the mate is, with a mate
/// score.
///
/// When the tables rank `start` (D154), the variation instead has at most
/// `depth` legal moves, and `score` is its root move's table score
/// (`Tables::root_move_score`), or the mate it reaches (`verify_ranked_root`).
pub(super) fn verify_with_tables(
    tables: &Tables,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_under(
        Horizon::Stops,
        Some((tables, &[])),
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

/// `verify_with_tables` for a search that looks past the horizon (D141 to
/// D143), whose root the tables do not rank: the variation may run past the
/// depth as in `verify_past_the_horizon_after`, and only a position inside
/// the depth can end it with a table score, since nothing is probed at the
/// horizon or past it (D142). At a ranked root D154 holds as in
/// `verify_with_tables`: no move beyond the searched depth.
pub(super) fn verify_past_the_horizon_with_tables(
    tables: &Tables,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    verify_under(
        Horizon::LookedPast,
        Some((tables, &[])),
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

pub(super) fn verify_under(
    horizon: Horizon,
    tables_at_root: Option<(&Tables, &[String])>,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    let fen = Fen::from_position(start, EnPassantMode::Always);
    let mut game: Vec<_> = earlier.iter().chain([start]).cloned().collect();
    if let Some((tables, eligible_root_moves)) = tables_at_root
        && let Some(ranking) = tables.ranking(&game, eligible_root_moves)?
    {
        return verify_ranked_root(
            horizon, tables, ranking, &fen, game, depth, score, variation,
        );
    }
    let probing = tables_at_root.map(|(tables, _)| tables);
    let mut position = start.clone();
    let mut ply = 0;
    let mut drawn = false;
    let mut repeated = false;
    let mut bounds = Vec::new();
    for movement in variation {
        let text = movement.as_ref();
        // A second occurrence after the root ends the variation (D121), as
        // the search scores it there whatever its horizon.
        if repeated {
            return Err(format!(
                "{fen}: principal variation continues after a second occurrence after the root \
                 after {ply} plies"
            ));
        }
        // A draw by rule ends the variation, as it ends the walk.
        if drawn {
            return Err(format!(
                "{fen}: principal variation continues after a draw by rule after {ply} plies"
            ));
        }
        // D128: the search probed this position before playing on from it.
        if let Some(probe) = interior_probe(probing, &position, ply, depth)? {
            if probe.bound == ProbeBound::Exact {
                return Err(format!(
                    "{fen}: principal variation continues after a table position with an \
                     exact result after {ply} plies"
                ));
            }
            bounds.push((ply, probe));
        }
        let legal = reference_move(&position, text).ok_or_else(|| {
            format!("{fen}: illegal principal variation move {text} after {ply} plies")
        })?;
        // Past the horizon a variation may run on; a ply count holds 255.
        let next_ply = ply
            .checked_add(1)
            .ok_or_else(|| format!("{fen}: principal variation runs past {} plies", u8::MAX))?;
        if ply >= depth {
            past_the_horizon_move(horizon, &fen, &position, legal, ply, depth)?;
        }
        position.play_unchecked(legal);
        ply = next_ply;
        game.push(position.clone());
        drawn = drawn_by_rule(&game);
        repeated = second_occurrence_after_root(&game, earlier.len());
    }
    for (at, probe) in bounds {
        probe.check_continuation(&fen, at, score)?;
    }

    if drawn || repeated {
        return if score == 0 {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation ends at a draw by rule after {ply} plies, \
                 so the score is 0, not {score}"
            ))
        };
    }
    if let Some(expected) = table_score_from_start(probing, &position, ply, depth)? {
        return if score == expected {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation ends at a table position after {ply} plies, \
                 so the score is {expected}, not {score}"
            ))
        };
    }
    verify_end(horizon, &fen, &position, ply, depth, score)
}

/// The end of a variation that is no draw by rule and no table position:
/// a checkmate at the reported distance, a stalemate with a score of 0, or
/// the position whose evaluation ([`piece_square_tables::evaluation`]) is the score.
fn verify_end(
    horizon: Horizon,
    fen: &Fen,
    position: &Chess,
    ply: u8,
    depth: u8,
    score: i32,
) -> Result<(), String> {
    if is_mate(score) {
        // Widened: a reported score may be any i32, i32::MIN included.
        let expected = i64::from(MATE_SCORE) - i64::from(score).abs();
        if i64::from(ply) != expected {
            return Err(format!(
                "{fen}: principal variation expected {expected} plies, got {ply}"
            ));
        }
        let at_the_horizon = ply == depth && horizon == Horizon::Stops;
        if at_the_horizon || !position.is_checkmate() || (score < 0) != ply.is_multiple_of(2) {
            return Err(format!(
                "{fen}: principal variation does not end in the reported mate"
            ));
        }
    } else if ply < depth {
        verify_short(fen, position, ply, depth, score)?;
    } else if position.is_stalemate() && horizon == Horizon::LookedPast {
        if score != 0 {
            return Err(format!(
                "{fen}: principal variation ends in stalemate after {ply} plies, \
                 so the score is 0, not {score}"
            ));
        }
    } else {
        if position.is_checkmate() && horizon == Horizon::LookedPast {
            return Err(format!(
                "{fen}: principal variation ends in checkmate after {ply} plies, \
                 so the score is a mate, not {score}"
            ));
        }
        if position.is_check() && horizon == Horizon::LookedPast {
            return Err(format!(
                "{fen}: principal variation ends in check after {ply} plies, \
                 where the side to move may not stand pat"
            ));
        }
        let at_end = piece_square_tables::evaluation(position)?;
        let from_start = if ply.is_multiple_of(2) {
            at_end
        } else {
            -at_end
        };
        if from_start != score {
            return Err(format!(
                "{fen}: principal variation ends with evaluation {from_start}, not the score {score}"
            ));
        }
    }
    Ok(())
}

/// A move played from `position`, `ply` plies from the start, at the depth
/// or past it: none when the search stops at the horizon, and a move of the
/// Capture group, or any move in check, when it looks past it.
fn past_the_horizon_move(
    horizon: Horizon,
    fen: &Fen,
    position: &Chess,
    legal: Move,
    ply: u8,
    depth: u8,
) -> Result<(), String> {
    if horizon == Horizon::Stops {
        return Err(format!("{fen}: principal variation exceeds depth {depth}"));
    }
    if position.is_check() || eligible_outside_check(position, legal) {
        Ok(())
    } else if legal.is_capture() {
        Err(format!(
            "{fen}: principal variation plays losing capture {} after {ply} plies, past the horizon, out of check",
            UciMove::from_standard(legal)
        ))
    } else {
        Err(format!(
            "{fen}: principal variation plays {} after {ply} plies, past the horizon, \
             which is neither a capture nor a promotion to a queen, out of check",
            UciMove::from_standard(legal)
        ))
    }
}

/// D154 at a root the tables rank, the newest position of `game`: every
/// move of `variation` is legal, none lies beyond `depth`, and none follows
/// a draw by rule or a second occurrence after the root (D119, D121), where
/// the search line ends. If the variation ends in a checkmate the search
/// sees, `score` is that mate, at its distance; otherwise it is no mate, and
/// it is the root move's table score (`Tables::root_move_score`). Below the
/// root the moves are not scored: the table backs the score.
///
/// The search sees a checkmate inside the depth, and a root move that mates,
/// either way, and past the horizon one at the depth or beyond it too
/// (D141, D143). A search that stops at the horizon uses the evaluation
/// there, so a checkmate on the horizon two plies or more from the
/// root leaves the root move's table score: from `8/8/8/8/8/6K1/4Q3/7k b`
/// at depth 2, main sends `cp -20000 pv h1g1 e2d1` (the review of pull
/// request #238).
#[expect(
    clippy::too_many_arguments,
    reason = "the replay's inputs, passed through from verify_under"
)]
fn verify_ranked_root(
    horizon: Horizon,
    tables: &Tables,
    ranking: Ranking,
    fen: &Fen,
    mut game: Vec<Chess>,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    let root = game.len() - 1;
    let Some(mut position) = game.last().cloned() else {
        return Err(format!("{fen}: no root to replay"));
    };
    let clock = position.halfmoves();
    let mut ply = 0;
    let mut root_move = None;
    let mut drawn = false;
    for movement in variation {
        let text = movement.as_ref();
        if drawn {
            return Err(format!(
                "{fen}: principal variation continues after a draw by rule after {ply} plies"
            ));
        }
        let legal = reference_move(&position, text).ok_or_else(|| {
            format!("{fen}: illegal principal variation move {text} after {ply} plies")
        })?;
        if ply >= depth {
            return Err(format!(
                "{fen}: principal variation exceeds depth {depth} at a root the tables rank"
            ));
        }
        position.play_unchecked(legal);
        ply += 1;
        game.push(position.clone());
        drawn = drawn_by_rule(&game) || second_occurrence_after_root(&game, root);
        if root_move.is_none() {
            root_move = Some((text.to_owned(), game.clone()));
        }
    }
    let Some((text, line)) = root_move else {
        return Err(format!("{fen}: principal variation has no root move"));
    };
    let seen = horizon == Horizon::LookedPast || ply < depth || ply == 1;
    if position.is_checkmate() && seen {
        let mated = MATE_SCORE - i32::from(ply);
        let expected = if ply.is_multiple_of(2) { -mated } else { mated };
        return if score == expected {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation ends in checkmate after {ply} plies, \
                 so the score is {expected}, not {score}"
            ))
        };
    }
    if is_mate(score) {
        return Err(format!(
            "{fen}: principal variation does not end in the reported mate"
        ));
    }
    let expected = tables.root_move_score(&line, ranking, clock)?;
    if score == expected {
        Ok(())
    } else {
        Err(format!(
            "{fen}: at a root the tables rank, {text} scores {expected} (D154), not {score}"
        ))
    }
}

/// D128's result for a position inside the depth that the search probes
/// before playing on from it, from its side to move.
#[derive(Clone, Copy)]
struct InteriorProbe {
    value: i32,
    bound: ProbeBound,
}

/// A draw, a cursed win and a blessed loss are exact and return at once; a
/// win is a lower bound and a loss an upper bound, which return only when
/// they cut (D128, Stockfish 19's `search`).
#[derive(Clone, Copy, Eq, PartialEq)]
enum ProbeBound {
    Exact,
    Lower,
    Upper,
}

impl InteriorProbe {
    /// A variation that plays on past this position, `at` plies from the
    /// start, did so because the bound did not cut: its score, from this
    /// position's side to move, lies on the bound's side of the table's
    /// value.
    fn check_continuation(self, fen: &Fen, at: u8, score: i32) -> Result<(), String> {
        // Widened: a reported score may be any i32, i32::MIN included.
        let ours = if at.is_multiple_of(2) {
            i64::from(score)
        } else {
            -i64::from(score)
        };
        let respected = match self.bound {
            ProbeBound::Exact => false,
            ProbeBound::Lower => ours >= i64::from(self.value),
            ProbeBound::Upper => ours <= i64::from(self.value),
        };
        if respected {
            Ok(())
        } else {
            Err(format!(
                "{fen}: principal variation plays on past a table bound of {} after {at} plies, \
                 but its score {score} does not respect it",
                self.value
            ))
        }
    }
}

/// D128's probe of `position`, `ply` plies from the start: `None` at the
/// start, at the depth or past it (D142), at a checkmate or a stalemate, and
/// where D128's conditions or the loaded tables leave it unprobed.
fn interior_probe(
    probing: Option<&Tables>,
    position: &Chess,
    ply: u8,
    depth: u8,
) -> Result<Option<InteriorProbe>, String> {
    let Some(tables) = probing else {
        return Ok(None);
    };
    if ply == 0 || ply >= depth || position.is_checkmate() || position.is_stalemate() {
        return Ok(None);
    }
    Ok(tables
        .score_at(position, ply, depth - ply)?
        .map(|value| InteriorProbe {
            value,
            bound: if value > 1 {
                ProbeBound::Lower
            } else if value < -1 {
                ProbeBound::Upper
            } else {
                ProbeBound::Exact
            },
        }))
}

/// D128's score where a variation ends before the depth at a table position,
/// signed for the side to move at the start: `None` at the start, at the
/// depth, where nothing is probed, and at a checkmate or a stalemate, which
/// ends the variation whatever a table says.
fn table_score_from_start(
    probing: Option<&Tables>,
    position: &Chess,
    ply: u8,
    depth: u8,
) -> Result<Option<i32>, String> {
    let Some(tables) = probing else {
        return Ok(None);
    };
    if ply == 0 || ply >= depth || position.is_checkmate() || position.is_stalemate() {
        return Ok(None);
    }
    Ok(tables.score_at(position, ply, depth - ply)?.map(|at_end| {
        if ply.is_multiple_of(2) {
            at_end
        } else {
            -at_end
        }
    }))
}

/// A variation without a mate score that ends before the depth, at no draw
/// by rule and no table position: only a stalemate with a score of 0. A
/// checkmate there needs a mate score.
fn verify_short(fen: &Fen, position: &Chess, ply: u8, depth: u8, score: i32) -> Result<(), String> {
    if score == 0 && position.is_stalemate() {
        Ok(())
    } else {
        Err(format!(
            "{fen}: principal variation expected {depth} plies, got {ply}"
        ))
    }
}

/// Whether `score` encodes a mate: `MATE_SCORE - plies` for any ply count a
/// `u8` holds, or its negation.
pub(super) fn is_mate(score: i32) -> bool {
    score.unsigned_abs() >= (MATE_SCORE - i32::from(u8::MAX)).unsigned_abs()
}

/// What article 9.2.3 of the FIDE Laws of Chess compares: shakmaty's setup
/// of a position (the pieces on their squares, the side to move, the
/// castling rights) with an en passant square only where an en passant
/// capture is legal, and without the halfmove clock and fullmove number.
fn sameness(position: &Chess) -> Setup {
    let mut setup = position.to_setup(EnPassantMode::Legal);
    setup.halfmoves = 0;
    setup.fullmoves = NonZeroU32::MIN;
    setup
}

/// D121 for the newest position of `game`, whose root is `game[root]`: it
/// occurred before at a position after the root. An occurrence at the root
/// or before it does not count; D119 needs a third there (Stockfish 19's
/// `Position::is_repetition`, as `draw_policy.rs` in the tests of `search`
/// states it). The same rule as `second_occurrence_after_root` there, written
/// again here: `scripts/checks/check-source-paths` lets no test of `fisher` compile
/// a source file of `search`.
/// Both suites run `checks_the_staged_second_occurrence` on the replays and
/// verdicts in `verification/fixtures/second-occurrence-fortress.tsv` (D161).
pub(super) fn second_occurrence_after_root(game: &[Chess], root: usize) -> bool {
    let Some((newest, before)) = game.split_last() else {
        return false;
    };
    let newest_sameness = sameness(newest);
    before
        .iter()
        .skip(root.saturating_add(1))
        .any(|earlier| sameness(earlier) == newest_sameness)
}

/// D119 for the newest position of `game`, which holds the positions of a
/// game, oldest first: its third occurrence; a halfmove clock of 100 or more
/// unless the side to move is checkmated; or insufficient material, in the
/// cases of D120 that shakmaty answers.
pub(super) fn drawn_by_rule(game: &[Chess]) -> bool {
    let Some((newest, before)) = game.split_last() else {
        return false;
    };
    let newest_sameness = sameness(newest);
    let occurrences = 1 + before
        .iter()
        .filter(|&earlier| sameness(earlier) == newest_sameness)
        .count();
    occurrences >= 3
        || (newest.halfmoves() >= 100 && !newest.is_checkmate())
        || newest.is_insufficient_material()
}

/// `PeSTO`'s evaluation on shakmaty, read from the staged data file
/// `verification/expectations/piece-square-tables/pesto.tsv` (fisher-b2e.2, fisher-r6y
/// D162 and D163), with none of its numbers kept here: they come from the
/// file, read when the tests are built. The computation is the one
/// `verification/expectations/piece-square-tables/README.md` records from `PeSTO`'s code.
/// The tests of `search` keep a second copy, with the broken copies the
/// staged values catch; the test below holds this one to every staged value.
mod piece_square_tables {
    use std::sync::OnceLock;

    use shakmaty::{Chess, Color, Position as _, Role, Square};

    const TABLES: &str =
        include_str!("../../../../verification/expectations/piece-square-tables/pesto.tsv");

    /// The records `pesto.tsv` holds: 12 piece values, 12 tables of 8 ranks,
    /// 6 phase weights and the maximum.
    const RECORDS: usize = 12 + 12 * 8 + 6 + 1;

    /// `PeSTO`'s evaluation of `position` for its side to move, in
    /// centipawns: each piece adds its piece value and table entry to its
    /// color's opening and endgame sums (a White piece reading its own
    /// square, a Black piece the square mirrored from rank to rank); the game
    /// phase is the sum of the phase weights, at most the maximum; the
    /// opening and endgame scores, side to move less the other color, are
    /// mixed by it and divided by the maximum, rounding toward zero.
    pub(super) fn evaluation(position: &Chess) -> Result<i32, String> {
        let tables = tables()?;
        let (mut opening, mut endgame, mut phase) = (0, 0, 0);
        for (square, piece) in position.board() {
            let entry = match piece.color {
                Color::White => from_a8(square),
                Color::Black => from_a8(square.flip_vertical()),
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
        let phase = phase.min(tables.maximum);
        Ok((opening * phase + endgame * (tables.maximum - phase)) / tables.maximum)
    }

    /// The index, in a table laid out from a8 (rank 8 first, file a first),
    /// of the entry a White piece on `square` reads.
    fn from_a8(square: Square) -> usize {
        (7 - square.rank().to_usize()) * 8 + square.file().to_usize()
    }

    fn entry_of(squares: &[i32; 64], entry: usize) -> Result<i32, String> {
        squares
            .get(entry)
            .copied()
            .ok_or_else(|| format!("no table entry {entry}"))
    }

    /// One piece kind's numbers: for each square, laid out from a8, the
    /// piece value plus the table entry, for the opening and for the endgame;
    /// and its phase weight.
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

    /// Reads `pesto.tsv`. Every record must be one of those `Tables` needs,
    /// and each must appear once.
    fn parse(text: &str) -> Result<Tables, String> {
        let records = data_records(text);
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

    /// The data lines of a staged file, split at tabs.
    fn data_records(text: &str) -> Vec<Vec<&str>> {
        text.lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.split('\t').collect())
            .collect()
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
        for (ranks_above, squares_of_rank) in squares.as_chunks_mut::<8>().0.iter_mut().enumerate()
        {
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

    /// The Python evaluation and this one agree on every staged position:
    /// the 2,300 nobody picked and the examples counted by hand
    /// (`verification/expectations/piece-square-tables/`).
    #[test]
    fn the_replay_s_evaluation_meets_every_staged_value() -> Result<(), String> {
        const EVALUATIONS: &str = include_str!(
            "../../../../verification/expectations/piece-square-tables/evaluations.tsv"
        );
        const COUNTED: &str =
            include_str!("../../../../verification/expectations/piece-square-tables/counted.tsv");
        let staged = data_records(EVALUATIONS)
            .into_iter()
            .map(|record| record.get(2..).map(<[&str]>::to_vec))
            .chain(
                data_records(COUNTED)
                    .into_iter()
                    .map(|record| record.get(1..).map(<[&str]>::to_vec)),
            );
        let mut checked = 0;
        let mut missed = Vec::new();
        for record in staged {
            let Some(&[fen, expected]) = record.as_deref() else {
                return Err(format!(
                    "a staged row is not a FEN and an evaluation: {record:?}"
                ));
            };
            let position: Chess = fen
                .parse::<shakmaty::fen::Fen>()
                .map_err(|error| format!("{fen}: {error}"))?
                .into_position(shakmaty::CastlingMode::Standard)
                .map_err(|error| format!("{fen}: {error}"))?;
            let got = evaluation(&position)?;
            if got != number(expected)? {
                missed.push(format!("{fen}: staged {expected}, got {got}"));
            }
            checked += 1;
        }
        assert_eq!(checked, 2_309);
        assert!(missed.is_empty(), "{}", missed.join("\n"));
        Ok(())
    }
}

#[test]
fn a_score_correct_principal_variation_cannot_use_a_losing_capture_at_the_horizon()
-> Result<(), String> {
    // The quiescence row of alone.tsv stages the two scores independently.
    const FEN: &str = "3q4/8/3p4/4p3/8/2Pk4/1K6/3QR3 b - - 0 1";
    let root: Chess = FEN
        .parse::<Fen>()
        .map_err(|error| error.to_string())?
        .into_position(CastlingMode::Standard)
        .map_err(|error| error.to_string())?;
    assert_eq!(
        verify_past_the_horizon_after(&[], &root, 1, -494, ["d3c4", "e1e5"]),
        Err(format!(
            "{FEN}: principal variation plays losing capture e1e5 after 1 plies, past the horizon, out of check"
        ))
    );
    verify_past_the_horizon_after(&[], &root, 1, -395, ["d3c4"])?;
    verify_past_the_horizon_after(&[], &root, 2, -494, ["d3c4", "e1e5"])?;
    Ok(())
}

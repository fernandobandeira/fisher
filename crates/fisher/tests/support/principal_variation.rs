//! Replays a principal variation with shakmaty under D5 in fisher-r6y, with
//! the draws by rule of D119 and D120. Whether a position is drawn is
//! shakmaty's answer: no part of fisher decides it.
//!
//! `verify_with_tables` also accepts a variation that ends at a position the
//! Syzygy tables hold (fisher-r6y D128, fisher-wkh.4), with exactly the score
//! D128 gives it. The tables are read by shakmaty-syzygy 0.28.1, a witness of
//! D131: no part of fisher reads them here.
//!
//! `verify_past_the_horizon_after` replays a variation of a search that
//! looks past the horizon (fisher-esh.2, fisher-r6y D141 to D143); the
//! other forms replay one that stops at it.

use std::{io, num::NonZeroU32, path::Path};

use shakmaty::{Chess, EnPassantMode, Move, Position as _, Role, Setup, fen::Fen, uci::UciMove};
use shakmaty_syzygy::{SyzygyError, Tablebase, Wdl};

use super::reference_move;

/// The magnitude of a score for checkmate at the root. A score for checkmate
/// `plies` away is `MATE_SCORE - plies`, signed for the root's side to move.
/// It is greater than any material difference, even with promotions.
pub(super) const MATE_SCORE: i32 = 100_000;

/// A win the tables give at `ply` plies from the root scores
/// `TABLE_WIN - ply`, as Stockfish 19 writes it (`TB_CP`, `src/uci.cpp` line
/// 567 at `sf_19`).
const TABLE_WIN: i32 = 20_000;

/// The Syzygy tables of a session's `SyzygyPath`, read by shakmaty-syzygy.
pub(super) struct Tables {
    tablebase: Tablebase<Chess>,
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
        Ok(Self { tablebase })
    }

    /// D128's score for `position`, `ply` plies from the root, from its side
    /// to move: `None` unless it has no more pieces than the largest table, a
    /// halfmove clock of 0 and no castling right, and a loaded table holds it.
    fn score_at(&self, position: &Chess, ply: u8) -> Result<Option<i32>, String> {
        if position.board().occupied().count() > self.tablebase.max_pieces()
            || position.halfmoves() != 0
            || !position.castles().castling_rights().is_empty()
        {
            return Ok(None);
        }
        let win = TABLE_WIN - i32::from(ply);
        Ok(self.wdl(position)?.map(|wdl| match wdl {
            Wdl::Win => win,
            Wdl::CursedWin => 1,
            Wdl::Draw => 0,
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
        match self.tablebase.probe_dtz(position) {
            Ok(_) => Ok(true),
            Err(SyzygyError::MissingTable { .. }) => Ok(false),
            Err(error) => Err(format!(
                "shakmaty-syzygy cannot probe {position:?}: {error}"
            )),
        }
    }

    /// fisher-r6y D137, as Stockfish 19's `Tablebases::rank_root_moves`
    /// decides it (`src/syzygy/tbprobe.cpp` lines 1904 to 1960 at `sf_19`):
    /// whether the search probes below the newest position of `game`, its
    /// root. A root the tables hold turns probing off, unless DTZ is missing
    /// and the best root move wins (a win, or a cursed win). The same rule as
    /// `probes_inside` in the tests of `search`, written again here.
    fn probes_inside(&self, game: &[Chess]) -> Result<bool, String> {
        let Some(root) = game.last() else {
            return Ok(true);
        };
        if root.board().occupied().count() > self.tablebase.max_pieces()
            || !root.castles().castling_rights().is_empty()
        {
            return Ok(true);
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
        // root_probe: the WDL after a capture or pawn move, nothing after a
        // draw by the fifty-move rule or repetition, the DTZ otherwise.
        let mut ranked_by_dtz = true;
        for line in &lines {
            let Some(child) = line.last() else { continue };
            let probed = if child.halfmoves() == 0 {
                self.wdl(child)?.is_some()
            } else if root_move_drawn(line) {
                true
            } else {
                self.dtz_probe_succeeds(child)?
            };
            ranked_by_dtz &= probed;
        }
        if ranked_by_dtz {
            return Ok(false);
        }
        // root_probe_wdl: probing stays on only above a draw.
        let mut best = None;
        for line in &lines {
            let Some(child) = line.last() else { continue };
            let wdl = if root_move_drawn(line) {
                Wdl::Draw
            } else {
                match self.wdl(child)? {
                    Some(wdl) => -wdl,
                    None => return Ok(true),
                }
            };
            best = best.max(Some(wdl));
        }
        Ok(best.is_some_and(|best| best > Wdl::Draw))
    }
}

/// Stockfish's `is_draw(1)` after a root move: a halfmove clock of 100 or more
/// without checkmate, or a third occurrence.
fn root_move_drawn(line: &[Chess]) -> bool {
    let Some((newest, before)) = line.split_last() else {
        return false;
    };
    let newest_sameness = sameness(newest);
    let occurrences = 1 + before
        .iter()
        .filter(|&earlier| sameness(earlier) == newest_sameness)
        .count();
    occurrences >= 3 || (newest.halfmoves() >= 100 && !newest.is_checkmate())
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
/// - a variation that ends at a draw by rule, at the depth or before it, has
///   a score of 0;
/// - any other variation of `depth` plies ends where the material count
///   equals the score;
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
///   where the material count equals the score.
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
enum Horizon {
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
/// score. When `start` itself is in the tables, D137 decides whether any
/// position below it is probed.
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
        Some(tables),
        earlier,
        start,
        depth,
        score,
        variation,
    )
}

fn verify_under(
    horizon: Horizon,
    tables: Option<&Tables>,
    earlier: &[Chess],
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    let fen = Fen::from_position(start, EnPassantMode::Always);
    let mut game: Vec<_> = earlier.iter().chain([start]).cloned().collect();
    let probing = probed_below(tables, &game)?;
    let mut position = start.clone();
    let mut ply = 0;
    let mut drawn = false;
    for movement in variation {
        let text = movement.as_ref();
        // A draw by rule ends the variation, as it ends the walk.
        // TODO(fisher-1ei): reject it for a search that stops at the horizon
        // too, once the tests whose stand-in knows no draw are moved.
        if drawn && horizon == Horizon::LookedPast {
            return Err(format!(
                "{fen}: principal variation continues after a draw by rule after {ply} plies"
            ));
        }
        let legal = reference_move(&position, text).ok_or_else(|| {
            format!("{fen}: illegal principal variation move {text} after {ply} plies")
        })?;
        if ply >= depth {
            past_the_horizon_move(horizon, &fen, &position, legal, ply, depth)?;
        }
        position.play_unchecked(legal);
        ply += 1;
        game.push(position.clone());
        drawn = drawn_by_rule(&game);
    }

    if drawn {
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
/// the position whose material is the score.
fn verify_end(
    horizon: Horizon,
    fen: &Fen,
    position: &Chess,
    ply: u8,
    depth: u8,
    score: i32,
) -> Result<(), String> {
    if is_mate(score) {
        let expected = MATE_SCORE - score.abs();
        if i32::from(ply) != expected {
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
        let at_end = material(position);
        let from_start = if ply.is_multiple_of(2) {
            at_end
        } else {
            -at_end
        };
        if from_start != score {
            return Err(format!(
                "{fen}: principal variation ends with material {from_start}, not the score {score}"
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
    let capture_group = legal.is_capture() || legal.promotion() == Some(Role::Queen);
    if capture_group || position.is_check() {
        Ok(())
    } else {
        Err(format!(
            "{fen}: principal variation plays {} after {ply} plies, past the horizon, \
             which is neither a capture nor a promotion to a queen, out of check",
            UciMove::from_standard(legal)
        ))
    }
}

/// The tables, when D137 leaves probing on below the newest position of
/// `game`, the root.
fn probed_below<'a>(
    tables: Option<&'a Tables>,
    game: &[Chess],
) -> Result<Option<&'a Tables>, String> {
    match tables {
        Some(tables) if tables.probes_inside(game)? => Ok(Some(tables)),
        _ => Ok(None),
    }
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
    Ok(tables.score_at(position, ply)?.map(|at_end| {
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

fn is_mate(score: i32) -> bool {
    score.unsigned_abs() >= (MATE_SCORE - i32::from(u8::MAX)).unsigned_abs()
}

/// The material count for the side to move, in centipawns.
fn material(position: &Chess) -> i32 {
    [
        (Role::Pawn, 100),
        (Role::Knight, 300),
        (Role::Bishop, 300),
        (Role::Rook, 500),
        (Role::Queen, 900),
    ]
    .into_iter()
    .map(|(kind, value)| {
        let ours: i32 = position.our(kind).into_iter().map(|_| value).sum();
        let theirs: i32 = position.their(kind).into_iter().map(|_| value).sum();
        ours - theirs
    })
    .sum()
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

/// D119 for the newest position of `game`, which holds the positions of a
/// game, oldest first: its third occurrence; a halfmove clock of 100 or more
/// unless the side to move is checkmated; or insufficient material, in the
/// cases of D120 that shakmaty answers.
fn drawn_by_rule(game: &[Chess]) -> bool {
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

use std::{
    collections::HashMap,
    fs,
    io::{self, ErrorKind, Result},
    path::Path,
};

use rules::{Move, PieceKind, Position};

use crate::{
    handles::Handles,
    material::{Board, Material},
    read::invalid,
    table::{Entry, Kind},
};

/// WDL from the side to move, ordered from loss to win.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Wdl {
    /// The other side can force checkmate within the fifty-move rule.
    Loss,
    /// The other side can force checkmate, but the fifty-move rule gives a draw.
    BlessedLoss,
    /// Neither side can force checkmate.
    Draw,
    /// The side to move can force checkmate, but the fifty-move rule gives a draw.
    CursedWin,
    /// The side to move can force checkmate within the fifty-move rule.
    Win,
}

impl Wdl {
    fn from_value(value: i32) -> Result<Self> {
        match value {
            -2 => Ok(Self::Loss),
            -1 => Ok(Self::BlessedLoss),
            0 => Ok(Self::Draw),
            1 => Ok(Self::CursedWin),
            2 => Ok(Self::Win),
            _ => Err(invalid("has an invalid WDL value")),
        }
    }
}

/// A catalog of standard Syzygy tables for up to seven pieces.
pub struct Tablebase {
    wdl: HashMap<Material, Entry>,
    dtz: HashMap<Material, Entry>,
    largest: usize,
    handles: Handles,
}

impl Tablebase {
    /// Catalogs tables in the directories in order. The first table of each
    /// kind for a material takes precedence. Contents are read on first probe.
    ///
    /// # Errors
    ///
    /// Returns an error for an unreadable directory or if no table was found.
    pub fn open<P: AsRef<Path>>(directories: &[P]) -> Result<Self> {
        let mut tables = Self {
            wdl: HashMap::new(),
            dtz: HashMap::new(),
            largest: 0,
            handles: Handles::default(),
        };
        for directory in directories {
            tables.add_directory(directory.as_ref(), Kind::Wdl)?;
        }
        if tables.largest == 0 {
            let paths = directories
                .iter()
                .map(|path| path.as_ref().display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(io::Error::new(
                ErrorKind::NotFound,
                format!("SyzygyPath {paths} holds no table"),
            ));
        }
        for directory in directories {
            tables.add_directory(directory.as_ref(), Kind::Dtz)?;
        }
        Ok(tables)
    }

    /// The number of WDL tables in the catalog.
    #[must_use]
    pub fn wdl_count(&self) -> usize {
        self.wdl.len()
    }

    /// The number of DTZ tables in the catalog.
    #[must_use]
    pub fn dtz_count(&self) -> usize {
        self.dtz.len()
    }

    /// The largest piece count of any cataloged table.
    #[must_use]
    pub fn largest_piece_count(&self) -> usize {
        self.largest
    }

    /// Probes WDL for the side to move, with the halfmove clock taken as zero.
    /// Castling rights or an uncataloged material yield `Ok(None)`.
    ///
    /// # Errors
    ///
    /// Returns an error if a cataloged file needed for the probe disappears,
    /// is unreadable or is malformed.
    pub fn probe_wdl(&self, position: &Position) -> Result<Option<Wdl>> {
        let board = Board::new(position);
        if !self.supports(position, &board) {
            return Ok(None);
        }
        self.wdl(position, &board)?
            .map(|result| Wdl::from_value(result.value))
            .transpose()
    }

    /// Probes signed DTZ for the side to move, with the halfmove clock taken
    /// as zero and the rounding stored in the tables. A draw is zero, and
    /// cursed wins and blessed losses carry the Syzygy 100-ply offset.
    /// Castling rights or a missing table needed for the probe yield `Ok(None)`.
    /// A draw or a result settled by a zeroing move can use WDL alone.
    ///
    /// # Errors
    ///
    /// Returns an error if a cataloged file needed for the probe disappears,
    /// is unreadable or is malformed.
    pub fn probe_dtz(&self, position: &Position) -> Result<Option<i32>> {
        let board = Board::new(position);
        if !self.supports(position, &board) {
            return Ok(None);
        }
        if board.material.total() == 2 {
            return Ok(Some(0));
        }
        self.dtz(position, &board, true)
    }

    fn supports(&self, position: &Position, board: &Board) -> bool {
        position.castling_rights().next().is_none() && board.material.total() <= self.largest
    }

    fn add_directory(&mut self, directory: &Path, kind: Kind) -> Result<()> {
        let entries = fs::read_dir(directory).map_err(|error| {
            let reason = if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) {
                "is not a directory".to_owned()
            } else {
                format!("could not be read ({error})")
            };
            io::Error::new(
                error.kind(),
                format!("SyzygyPath {} {reason}", directory.display()),
            )
        })?;
        let mut paths = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|error| catalog_error(directory, &error))?
                .path();
            let Some((file_kind, material)) = table_name(&path) else {
                continue;
            };
            if kind == file_kind && (kind == Kind::Wdl || self.wdl.contains_key(&material.key())) {
                paths.push((path, material));
            }
        }
        paths.sort_unstable();
        for (path, material) in paths {
            if !fs::metadata(&path)
                .map_err(|error| catalog_error(&path, &error))?
                .is_file()
            {
                continue;
            }
            let catalog = match kind {
                Kind::Wdl => {
                    self.largest = self.largest.max(material.total());
                    &mut self.wdl
                }
                Kind::Dtz => &mut self.dtz,
            };
            catalog
                .entry(material.key())
                .or_insert_with(|| Entry::new(path, material));
        }
        Ok(())
    }

    fn wdl(&self, position: &Position, board: &Board) -> Result<Option<WdlProbe>> {
        self.wdl_with_moves(position, board, || position.legal_moves())
    }

    fn wdl_with_moves(
        &self,
        position: &Position,
        board: &Board,
        moves: impl FnOnce() -> Vec<Move>,
    ) -> Result<Option<WdlProbe>> {
        if board.material.total() == 2 {
            return Ok(Some(WdlProbe {
                value: 0,
                zeroing: false,
            }));
        }

        let Some(entry) = self.wdl.get(&board.material.key()) else {
            return Ok(None);
        };

        let moves = moves();
        let ep = position.en_passant_square();
        let mut captures = -3;
        let mut en_passant = None;
        let mut en_passant_moves = 0;
        for &movement in &moves {
            if !is_capture(position, movement) {
                continue;
            }
            let child = position
                .play(movement)
                .unwrap_or_else(|| unreachable!("generated move must be legal"));
            let Some(value) = self.capture_wdl(&child, -2, -captures)? else {
                return Ok(None);
            };
            let value = -value;
            if value == 2 {
                return Ok(Some(WdlProbe {
                    value,
                    zeroing: true,
                }));
            }
            if ep == Some(movement.to()) {
                en_passant_moves += 1;
                en_passant = Some(en_passant.map_or(value, |best: i32| best.max(value)));
            } else {
                captures = captures.max(value);
            }
        }
        let table = entry
            .probe(&self.handles, board, position.side_to_move(), Kind::Wdl, 0)?
            .ok_or_else(|| invalid("WDL is missing the side to move"))?;
        Ok(Some(resolve_wdl(
            captures,
            en_passant,
            table,
            en_passant_moves == moves.len(),
        )))
    }

    // A capture reduces the piece count and cannot create a new en passant
    // right. Alpha-beta avoids probing captures that cannot improve the result.
    fn capture_wdl(&self, position: &Position, alpha: i32, beta: i32) -> Result<Option<i32>> {
        self.capture_wdl_with_moves(position, alpha, beta, || position.legal_moves())
    }

    fn capture_wdl_with_moves(
        &self,
        position: &Position,
        mut alpha: i32,
        beta: i32,
        moves: impl FnOnce() -> Vec<Move>,
    ) -> Result<Option<i32>> {
        let board = Board::new(position);
        if board.material.total() == 2 {
            return Ok(Some(0));
        }
        let Some(entry) = self.wdl.get(&board.material.key()) else {
            return Ok(None);
        };
        for movement in moves()
            .into_iter()
            .filter(|&movement| is_capture(position, movement))
        {
            let child = position
                .play(movement)
                .unwrap_or_else(|| unreachable!("generated move must be legal"));
            let Some(value) = self.capture_wdl(&child, -beta, -alpha)? else {
                return Ok(None);
            };
            let value = -value;
            if value >= beta {
                return Ok(Some(value));
            }
            alpha = alpha.max(value);
        }
        let table = entry
            .probe(&self.handles, &board, position.side_to_move(), Kind::Wdl, 0)?
            .ok_or_else(|| invalid("WDL is missing the side to move"))?;
        Ok(Some(alpha.max(table)))
    }

    fn dtz(&self, position: &Position, board: &Board, may_fallback: bool) -> Result<Option<i32>> {
        let Some(wdl) = self.wdl(position, board)? else {
            return Ok(None);
        };
        let base = base_dtz(wdl.value);
        if wdl.value == 0 || wdl.zeroing {
            return Ok(Some(base));
        }
        let moves = position.legal_moves();
        let Some(can_win) = self.can_win_with_pawn(position, &moves, wdl.value)? else {
            return Ok(None);
        };
        if can_win {
            return Ok(Some(base));
        }
        let Some(entry) = self.dtz.get(&board.material.key()) else {
            return Ok(None);
        };
        if let Some(distance) = entry.probe(
            &self.handles,
            board,
            position.side_to_move(),
            Kind::Dtz,
            wdl.value,
        )? {
            return Ok(Some(base + wdl.value.signum() * distance));
        }
        // Quiet non-pawn moves preserve the material and the leading pawn
        // file, so the child is on the side stored in the same DTZ subtable.
        if !may_fallback {
            return Err(invalid("DTZ is missing the side to move after one ply"));
        }
        self.dtz_other_side(position, &moves, base)
    }

    fn can_win_with_pawn(
        &self,
        position: &Position,
        moves: &[Move],
        value: i32,
    ) -> Result<Option<bool>> {
        if value.is_positive() {
            for &movement in moves {
                if is_pawn_move(position, movement) && !is_capture(position, movement) {
                    let child = position
                        .play(movement)
                        .unwrap_or_else(|| unreachable!("generated move must be legal"));
                    let Some(wdl) = self.wdl(&child, &Board::new(&child))? else {
                        return Ok(None);
                    };
                    if -wdl.value == value {
                        return Ok(Some(true));
                    }
                }
            }
        }
        Ok(Some(false))
    }

    fn dtz_other_side(
        &self,
        position: &Position,
        moves: &[Move],
        base: i32,
    ) -> Result<Option<i32>> {
        let winning = base.is_positive();
        let mut best = if winning { None } else { Some(base) };
        for &movement in moves {
            if is_pawn_move(position, movement) || is_capture(position, movement) {
                continue;
            }
            let child = position
                .play(movement)
                .unwrap_or_else(|| unreachable!("generated move must be legal"));
            let Some(next) = self.dtz(&child, &Board::new(&child), false)? else {
                return Ok(None);
            };
            let next = -next;
            if next == 1 && child.is_in_check() && child.legal_moves().is_empty() {
                return Ok(Some(1));
            }
            if !winning || next > 0 {
                let distance = next + base.signum();
                best = Some(best.map_or(distance, |old| old.min(distance)));
            }
        }
        best.map(Some)
            .ok_or_else(|| invalid("DTZ has no winning continuation"))
    }
}

fn catalog_error(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("{} could not be read ({error})", path.display()),
    )
}

fn table_name(path: &Path) -> Option<(Kind, Material)> {
    let kind = Kind::from_extension(path.extension()?.to_str()?)?;
    let material = Material::from_name(path.file_stem()?.to_str()?)?;
    Some((kind, material))
}

struct WdlProbe {
    value: i32,
    zeroing: bool,
}

fn resolve_wdl(captures: i32, ep: Option<i32>, table: i32, only_en_passant: bool) -> WdlProbe {
    let mut capture = captures;
    if let Some(ep) = ep {
        // When en passant is the only move, the table without that right
        // stores stalemate. Otherwise it takes priority only as a better move.
        if (table == 0 && only_en_passant) || (ep > captures && ep > table) {
            return WdlProbe {
                value: ep,
                zeroing: true,
            };
        }
        capture = capture.max(ep);
    }
    WdlProbe {
        value: table.max(capture),
        zeroing: capture >= table && capture > 0,
    }
}

fn is_capture(position: &Position, movement: Move) -> bool {
    position.piece_at(movement.to()).is_some()
        || (position.en_passant_square() == Some(movement.to()) && is_pawn_move(position, movement))
}

fn is_pawn_move(position: &Position, movement: Move) -> bool {
    position
        .piece_at(movement.from())
        .is_some_and(|piece| piece.kind() == PieceKind::Pawn)
}

fn base_dtz(wdl: i32) -> i32 {
    match wdl {
        -1 => -101,
        1 => 101,
        _ => wdl.signum(),
    }
}

mod tests;

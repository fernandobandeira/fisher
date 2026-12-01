use std::{
    collections::HashMap,
    fs,
    io::{self, ErrorKind, Result},
    path::Path,
};

use rules::{Move, PieceKind, Position};

use crate::{
    material::{Board, Material},
    read::invalid,
    table::{Entry, Kind},
};

/// A catalog of standard Syzygy tables for up to seven pieces.
pub struct Tablebase {
    wdl: HashMap<Material, Entry>,
    dtz: HashMap<Material, Entry>,
    largest: usize,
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
        };
        for directory in directories {
            tables.add_directory(directory.as_ref())?;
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
    /// From -2 through 2, the values are loss, blessed loss, draw, cursed win
    /// and win. Castling rights or too many pieces yield `Ok(None)`.
    ///
    /// # Errors
    ///
    /// Returns an error if a required table is missing, unreadable or malformed.
    pub fn probe_wdl(&self, position: &Position) -> Result<Option<i32>> {
        let board = Board::new(position);
        if !self.supports(position, &board) {
            return Ok(None);
        }
        self.wdl(position, &board).map(|result| Some(result.value))
    }

    /// Probes signed DTZ for the side to move, with the halfmove clock taken
    /// as zero and the rounding stored in the tables. A draw is zero, and
    /// cursed wins and blessed losses carry the Syzygy 100-ply offset.
    /// Castling rights or too many pieces yield `Ok(None)`.
    ///
    /// # Errors
    ///
    /// Returns an error if a required table is missing, unreadable or malformed.
    pub fn probe_dtz(&self, position: &Position) -> Result<Option<i32>> {
        let board = Board::new(position);
        if !self.supports(position, &board) {
            return Ok(None);
        }
        self.dtz(position, &board, true).map(Some)
    }

    fn supports(&self, position: &Position, board: &Board) -> bool {
        position.castling_rights().next().is_none() && board.material.total() <= self.largest
    }

    fn add_directory(&mut self, directory: &Path) -> Result<()> {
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
        let mut paths = entries
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>>>()?;
        paths.sort_unstable();
        for path in paths {
            let Some((kind, material)) = table_name(&path) else {
                continue;
            };
            if !fs::metadata(&path)?.is_file() {
                continue;
            }
            self.largest = self.largest.max(material.total());
            let catalog = match kind {
                Kind::Wdl => &mut self.wdl,
                Kind::Dtz => &mut self.dtz,
            };
            catalog
                .entry(material.key())
                .or_insert_with(|| Entry::new(path, material));
        }
        Ok(())
    }

    fn lookup(
        &self,
        position: &Position,
        board: &Board,
        kind: Kind,
        wdl: i32,
    ) -> Result<Option<i32>> {
        let (tables, extension) = match kind {
            Kind::Wdl => (&self.wdl, "rtbw"),
            Kind::Dtz => (&self.dtz, "rtbz"),
        };
        let entry = tables.get(&board.material.key()).ok_or_else(|| {
            io::Error::new(
                ErrorKind::NotFound,
                format!(
                    "table for {} ({extension}) is missing",
                    board.material.name()
                ),
            )
        })?;
        entry.probe(board, position.side_to_move(), kind, wdl)
    }

    fn wdl(&self, position: &Position, board: &Board) -> Result<Wdl> {
        if board.material.total() == 2 {
            return Ok(Wdl {
                value: 0,
                zeroing: false,
            });
        }

        let moves = position.legal_moves();
        let ep = position.en_passant_square();
        let (mut captures, mut en_passant) = (-3, -3);
        for &movement in &moves {
            if !is_capture(position, movement) {
                continue;
            }
            let child = movement.play();
            let value = -self.capture_wdl(&child, -2, -captures)?;
            if value == 2 {
                return Ok(Wdl {
                    value,
                    zeroing: true,
                });
            }
            let best = if ep == Some(movement.to()) {
                &mut en_passant
            } else {
                &mut captures
            };
            *best = (*best).max(value);
        }
        let table = self
            .lookup(position, board, Kind::Wdl, 0)?
            .ok_or_else(|| invalid("WDL is missing the side to move"))?;
        Ok(resolve_wdl(captures, en_passant, table, position, &moves))
    }

    // A capture reduces the piece count and cannot create a new en passant
    // right. Alpha-beta avoids probing captures that cannot improve the result.
    fn capture_wdl(&self, position: &Position, mut alpha: i32, beta: i32) -> Result<i32> {
        let board = Board::new(position);
        if board.material.total() == 2 {
            return Ok(0);
        }
        for movement in position
            .legal_moves()
            .into_iter()
            .filter(|&movement| is_capture(position, movement))
        {
            let value = -self.capture_wdl(&movement.play(), -beta, -alpha)?;
            if value >= beta {
                return Ok(value);
            }
            alpha = alpha.max(value);
        }
        let table = self
            .lookup(position, &board, Kind::Wdl, 0)?
            .ok_or_else(|| invalid("WDL is missing the side to move"))?;
        Ok(alpha.max(table))
    }

    fn dtz(&self, position: &Position, board: &Board, may_fallback: bool) -> Result<i32> {
        let wdl = self.wdl(position, board)?;
        let base = base_dtz(wdl.value);
        if wdl.value == 0 || wdl.zeroing {
            return Ok(base);
        }
        let moves = position.legal_moves();
        if self.can_win_with_pawn(position, &moves, wdl.value)? {
            return Ok(base);
        }
        if let Some(distance) = self.lookup(position, board, Kind::Dtz, wdl.value)? {
            return Ok(base + wdl.value.signum() * distance);
        }
        // Quiet non-pawn moves preserve the material and the leading pawn
        // file, so the child is on the side stored in the same DTZ subtable.
        if !may_fallback {
            return Err(invalid("DTZ is missing the side to move after one ply"));
        }
        self.dtz_other_side(position, &moves, base)
    }

    fn can_win_with_pawn(&self, position: &Position, moves: &[Move], value: i32) -> Result<bool> {
        if value > 0 {
            for &movement in moves {
                if is_pawn_move(position, movement) && !is_capture(position, movement) {
                    let child = movement.play();
                    if -self.wdl(&child, &Board::new(&child))?.value == value {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    fn dtz_other_side(&self, position: &Position, moves: &[Move], base: i32) -> Result<i32> {
        let mut best = if base > 0 { None } else { Some(base) };
        for &movement in moves {
            if is_pawn_move(position, movement) || is_capture(position, movement) {
                continue;
            }
            let child = movement.play();
            let next = -self.dtz(&child, &Board::new(&child), false)?;
            if next == 1 && child.is_in_check() && child.legal_moves().is_empty() {
                return Ok(1);
            }
            if base < 0 || next > 0 {
                let distance = next + base.signum();
                best = Some(best.map_or(distance, |old| old.min(distance)));
            }
        }
        best.ok_or_else(|| invalid("DTZ has no winning continuation"))
    }
}

fn table_name(path: &Path) -> Option<(Kind, Material)> {
    let kind = Kind::from_extension(path.extension()?.to_str()?)?;
    let material = Material::from_name(path.file_stem()?.to_str()?)?;
    Some((kind, material))
}

struct Wdl {
    value: i32,
    zeroing: bool,
}

fn resolve_wdl(captures: i32, ep: i32, table: i32, position: &Position, moves: &[Move]) -> Wdl {
    let must_take_ep = ep > -3
        && table == 0
        && moves.iter().all(|&movement| {
            Some(movement.to()) == position.en_passant_square() && is_pawn_move(position, movement)
        });
    if ep > captures && (ep > table || must_take_ep) {
        return Wdl {
            value: ep,
            zeroing: true,
        };
    }
    let capture = captures.max(ep);
    Wdl {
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
    if wdl.abs() == 1 {
        101 * wdl
    } else {
        wdl.signum()
    }
}

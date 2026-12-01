use std::{
    fs::File,
    io::{self, Result},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use rules::Color;

use crate::{
    encoding::Encoding,
    handles::{Handles, Identity, Lease, OpenFile, lock_error},
    material::{Board, Material},
    pairs::Pairs,
    read::{Reader, invalid, read_at},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Wdl,
    Dtz,
}

impl Kind {
    pub(super) fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            "rtbw" => Some(Self::Wdl),
            "rtbz" => Some(Self::Dtz),
            _ => None,
        }
    }

    fn magic(self) -> [u8; 4] {
        match self {
            Self::Wdl => [0x71, 0xe8, 0x23, 0x5d],
            Self::Dtz => [0xd7, 0x66, 0x0c, 0xa5],
        }
    }
}

pub(super) struct Entry {
    path: PathBuf,
    material: Material,
    table: OnceLock<Table>,
    initializing: Mutex<()>,
    #[cfg(test)]
    parses: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    before_first_open: Option<Box<dyn Fn() -> Result<()> + Send + Sync>>,
}

impl Entry {
    pub(super) fn new(path: PathBuf, material: Material) -> Self {
        Self {
            path,
            material,
            table: OnceLock::new(),
            initializing: Mutex::new(()),
            #[cfg(test)]
            parses: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            before_first_open: None,
        }
    }

    pub(super) fn probe(
        &self,
        handles: &Handles,
        board: &Board,
        side_to_move: Color,
        kind: Kind,
        wdl: i32,
    ) -> Result<Option<i32>> {
        self.probe_inner(handles, board, side_to_move, kind, wdl)
            .map_err(|error| table_error(&self.path, &error))
    }

    fn probe_inner(
        &self,
        handles: &Handles,
        board: &Board,
        side_to_move: Color,
        kind: Kind,
        wdl: i32,
    ) -> Result<Option<i32>> {
        let (table, mut lease) = self.load(handles, kind)?;
        let handle = lease.handle()?;
        if table.identity != handle.identity {
            lease.discard();
            return Err(invalid("has changed since its first probe"));
        }
        let symmetric = self.material == self.material.swapped();
        let flip = if symmetric {
            side_to_move == Color::Black
        } else {
            self.material != board.material
        };
        let black = !symmetric && ((side_to_move == Color::Black) != flip);
        table.probe(
            &handle.file,
            board,
            kind,
            wdl,
            Orientation {
                symmetric,
                flip,
                black,
            },
        )
    }

    fn load<'a>(&self, handles: &'a Handles, kind: Kind) -> Result<(&Table, Lease<'a>)> {
        if let Some(table) = self.table.get() {
            return Ok((table, handles.checkout(&self.path)?));
        }
        #[cfg(test)]
        if let Some(gate) = &self.before_first_open {
            gate()?;
        }
        let _initializing = self.initializing.lock().map_err(lock_error)?;
        let mut lease = handles.checkout(&self.path)?;
        if let Some(table) = self.table.get() {
            return Ok((table, lease));
        }
        #[cfg(test)]
        self.parses
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        match Table::open(lease.handle()?, self.material, kind) {
            Ok(table) => Ok((self.table.get_or_init(|| table), lease)),
            Err(error) => {
                lease.discard();
                Err(error)
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Orientation {
    symmetric: bool,
    flip: bool,
    black: bool,
}

struct Table {
    identity: Identity,
    subtables: Vec<Subtable>,
    split: bool,
    pawns: bool,
}

struct Subtable {
    encoding: Encoding,
    pairs: Pairs,
    flags: u8,
    maps: Option<[Map; 4]>,
}

impl Table {
    fn open(handle: &OpenFile, material: Material, kind: Kind) -> Result<Self> {
        let mut reader = Reader::new(&handle.file)?;
        if reader.take::<4>()? != kind.magic() {
            return Err(invalid("has a bad magic number"));
        }
        let [flags] = reader.take()?;
        let pawns = material.pawn_counts().0 > 0;
        let asymmetric = material != material.swapped();
        let piece_count = usize::from(flags >> 4);
        if piece_count != material.total()
            || (flags & 0x02 != 0) != pawns
            || (flags & 0x01 != 0) != asymmetric
        {
            return Err(invalid("has table flags inconsistent with its material"));
        }
        let split = kind == Kind::Wdl && asymmetric;
        let encodings = read_encodings(&mut reader, material, split)?;
        let mut subtables = read_subtables(&mut reader, encodings, kind)?;
        place_subtables(&mut reader, &mut subtables)?;
        Ok(Self {
            identity: handle.identity,
            subtables,
            split,
            pawns,
        })
    }

    fn probe(
        &self,
        file: &File,
        board: &Board,
        kind: Kind,
        wdl: i32,
        side: Orientation,
    ) -> Result<Option<i32>> {
        let subtable = self.subtable(board, side)?;
        if kind == Kind::Dtz && !side.symmetric && (subtable.flags & 1 != 0) != side.black {
            return Ok(None);
        }
        let index = subtable.encoding.index(board, side.flip)?;
        if index >= subtable.encoding.size {
            return Err(invalid("has an invalid position index"));
        }
        let value = subtable.pairs.value(file, index)?;
        match kind {
            Kind::Wdl if value <= 4 => Ok(Some(i32::from(value) - 2)),
            Kind::Wdl => Err(invalid("has an invalid WDL value")),
            Kind::Dtz => subtable.dtz(file, value, wdl).map(Some),
        }
    }

    fn subtable(&self, board: &Board, side: Orientation) -> Result<&Subtable> {
        let first = self.subtables.first().ok_or_else(bad_subtable)?;
        let file = if self.pawns {
            first.encoding.pawn_file(board, side.flip)?
        } else {
            0
        };
        let index = if self.split {
            file * 2 + u64::from(side.black)
        } else {
            file
        };
        self.subtables
            .get(usize::try_from(index).map_err(io::Error::other)?)
            .ok_or_else(bad_subtable)
    }
}

fn read_encodings(reader: &mut Reader, material: Material, split: bool) -> Result<Vec<Encoding>> {
    let (pawns, other) = material.pawn_counts();
    let files = if pawns > 0 { 4 } else { 1 };
    let mut encodings = Vec::new();
    for file in 0..files {
        let [order] = reader.take()?;
        let [order2] = if other > 0 { reader.take()? } else { [0xff] };
        let pieces = (0..material.total())
            .map(|_| reader.take::<1>())
            .collect::<Result<Vec<_>>>()?;
        for shift in [0, 4].into_iter().take(1 + usize::from(split)) {
            let nibble = |byte: u8| (byte >> shift) & 15;
            encodings.push(Encoding::new(
                material,
                file,
                nibble(order),
                nibble(order2),
                pieces.iter().map(|&[byte]| nibble(byte)).collect(),
            )?);
        }
    }
    reader.align(2)?;
    Ok(encodings)
}

fn read_subtables(
    reader: &mut Reader,
    encodings: Vec<Encoding>,
    kind: Kind,
) -> Result<Vec<Subtable>> {
    let mut subtables = encodings
        .into_iter()
        .map(|encoding| {
            let (flags, pairs) = Pairs::read(reader, encoding.size, kind == Kind::Wdl)?;
            Ok(Subtable {
                encoding,
                pairs,
                flags,
                maps: None,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if kind == Kind::Dtz {
        for subtable in &mut subtables {
            subtable.maps = read_maps(reader, subtable.flags)?;
        }
        reader.align(2)?;
    }
    Ok(subtables)
}

fn place_subtables(reader: &mut Reader, subtables: &mut [Subtable]) -> Result<()> {
    for subtable in &mut *subtables {
        subtable.pairs.place_indices(reader)?;
    }
    for subtable in &mut *subtables {
        subtable.pairs.place_lengths(reader)?;
    }
    for subtable in subtables {
        subtable.pairs.place_data(reader)?;
    }
    reader.finish()
}

struct Map {
    offset: u64,
    length: u16,
    wide: bool,
}

impl Map {
    fn read(reader: &mut Reader, wide: bool) -> Result<Self> {
        let length = if wide {
            u16::from_le_bytes(reader.take()?)
        } else {
            let [length] = reader.take()?;
            u16::from(length)
        };
        let offset = reader.skip(u64::from(length) * (1 + u64::from(wide)))?;
        Ok(Self {
            offset,
            length,
            wide,
        })
    }

    fn value(&self, file: &File, index: u16) -> Result<u16> {
        if index >= self.length {
            return Err(invalid("has an invalid DTZ map index"));
        }
        if self.wide {
            Ok(u16::from_le_bytes(read_at(
                file,
                self.offset + 2 * u64::from(index),
            )?))
        } else {
            let [value] = read_at(file, self.offset + u64::from(index))?;
            Ok(u16::from(value))
        }
    }
}

fn read_maps(reader: &mut Reader, flags: u8) -> Result<Option<[Map; 4]>> {
    if flags & 2 == 0 {
        return Ok(None);
    }
    let wide = flags & 16 != 0;
    if wide {
        reader.align(2)?;
    }
    Ok(Some([
        Map::read(reader, wide)?,
        Map::read(reader, wide)?,
        Map::read(reader, wide)?,
        Map::read(reader, wide)?,
    ]))
}

impl Subtable {
    fn dtz(&self, file: &File, value: u16, wdl: i32) -> Result<i32> {
        let (index, plies_flag) = match wdl {
            2 => (0, 4),
            -2 => (1, 8),
            1 => (2, 0),
            -1 => (3, 0),
            _ => return Err(invalid("has an invalid WDL for DTZ")),
        };
        let value = if let Some(maps) = &self.maps {
            maps.get(index)
                .ok_or_else(bad_subtable)?
                .value(file, value)?
        } else {
            value
        };
        Ok(i32::from(value) * if self.flags & plies_flag == 0 { 2 } else { 1 })
    }
}

fn bad_subtable() -> io::Error {
    invalid("has an invalid subtable layout")
}

fn table_error(path: &Path, error: &io::Error) -> io::Error {
    let kind = error.kind();
    let reason = if kind == io::ErrorKind::NotFound {
        "is missing".to_owned()
    } else if kind == io::ErrorKind::UnexpectedEof {
        "has the wrong size".to_owned()
    } else if kind == io::ErrorKind::InvalidData {
        error.to_string()
    } else {
        format!("could not be read ({error})")
    };
    io::Error::new(error.kind(), format!("{} {reason}", path.display()))
}

#[cfg(test)]
mod tests;

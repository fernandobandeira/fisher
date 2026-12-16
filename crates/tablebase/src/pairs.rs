use std::{fs::File, io::Result};

use crate::read::{Reader, invalid, read_at, read_exact_at};

pub(super) enum Pairs {
    Constant(u16),
    Compressed(Compressed),
}

pub(super) struct Compressed {
    stride: u64,
    block_bytes: u64,
    index_entries: u64,
    blocks: u64,
    real_blocks: u64,
    index_start: u64,
    lengths_start: u64,
    data_start: u64,
    codes: Vec<Code>,
    symbols: Vec<Symbol>,
}

struct Code {
    length: u8,
    base: u64,
    first_symbol: u16,
}

struct Symbol {
    first: u16,
    second: u16,
    // None is unvisited. Zero marks a visit whose children are still being counted.
    leaves: Option<u16>,
}

// The standard generator uses a maximum shift of 6 for WDL and 10 for DTZ.
// https://github.com/syzygy1/tb/blob/0bb8aeee525f364bb750f96df312a1a7c9b54398/src/tbgen.c#L1080-L1108
// https://github.com/syzygy1/tb/blob/0bb8aeee525f364bb750f96df312a1a7c9b54398/src/tbgenp.c#L1156-L1158
// Reproduce the Lichess header scan with scripts/maintenance/scan-tablebase-block-shifts.
const MAX_BLOCK_SHIFT: u8 = 10;
const MAX_BLOCK_BYTES: usize = 1 << MAX_BLOCK_SHIFT;

impl Pairs {
    pub(super) fn read(reader: &mut Reader, size: u64, wdl: bool) -> Result<(u8, Self)> {
        let [flags, value] = reader.take()?;
        let pairs = if flags & 128 != 0 {
            Self::Constant(if wdl { u16::from(value) } else { 0 })
        } else {
            Self::Compressed(Compressed::read(reader, size, value)?)
        };
        Ok((flags, pairs))
    }

    pub(super) fn place_indices(&mut self, reader: &mut Reader) -> Result<()> {
        if let Self::Compressed(pairs) = self {
            pairs.index_start = reader.skip(6 * pairs.index_entries)?;
        }
        Ok(())
    }

    pub(super) fn place_lengths(&mut self, reader: &mut Reader) -> Result<()> {
        if let Self::Compressed(pairs) = self {
            pairs.lengths_start = reader.skip(2 * pairs.blocks)?;
        }
        Ok(())
    }

    pub(super) fn place_data(&mut self, reader: &mut Reader) -> Result<()> {
        reader.align(64)?;
        if let Self::Compressed(pairs) = self {
            pairs.data_start = reader.skip(pairs.real_blocks * pairs.block_bytes)?;
        }
        Ok(())
    }

    pub(super) fn value(&self, file: &File, index: u64) -> Result<u16> {
        match self {
            Self::Constant(value) => Ok(*value),
            Self::Compressed(pairs) => pairs.value(file, index),
        }
    }
}

impl Compressed {
    fn read(reader: &mut Reader, size: u64, block_shift: u8) -> Result<Self> {
        let [index_shift, extra_blocks] = reader.take()?;
        let real_blocks = u64::from(u32::from_le_bytes(reader.take()?));
        let [max_length, min_length] = reader.take()?;
        if !(3..=MAX_BLOCK_SHIFT).contains(&block_shift)
            || !(1..=32).contains(&index_shift)
            || real_blocks == 0
        {
            return Err(invalid("has invalid compressed block geometry"));
        }
        let stride = 1u64
            .checked_shl(u32::from(index_shift))
            .ok_or_else(bad_block)?;
        let block_bytes = 1u64
            .checked_shl(u32::from(block_shift))
            .ok_or_else(bad_block)?;
        let index_entries = size.div_ceil(stride);
        let blocks = real_blocks + u64::from(extra_blocks);
        // The index keys and block references are 32-bit. Check the minimum
        // space for all three sections before reading tables for the decoder.
        if index_entries > u64::from(u32::MAX) + 1 || blocks > u64::from(u32::MAX) {
            return Err(bad_block());
        }
        let minimum_bytes = 6 * index_entries + 2 * blocks + real_blocks * block_bytes;
        reader
            .check_remaining(minimum_bytes)
            .map_err(|_| invalid("has compressed sections larger than the table"))?;
        Ok(Self {
            stride,
            block_bytes,
            index_entries,
            blocks,
            real_blocks,
            index_start: 0,
            lengths_start: 0,
            data_start: 0,
            codes: read_codes(reader, min_length, max_length)?,
            symbols: read_symbols(reader)?,
        })
    }

    fn value(&self, file: &File, index: u64) -> Result<u16> {
        let (block, literal) = self.locate(file, index)?;
        let size = usize::try_from(self.block_bytes).map_err(std::io::Error::other)?;
        // place_data checked the complete data region. locate limits block
        // to that region, and this bound caps the allocation independently.
        if size > MAX_BLOCK_BYTES {
            return Err(bad_block());
        }
        let offset = self.data_start + block * self.block_bytes;
        if offset + self.block_bytes > file.metadata()?.len() {
            return Err(bad_block());
        }
        #[cfg(test)]
        BLOCK_BUFFER_REQUESTS.with(|requests| requests.set(requests.get() + 1));
        let mut bytes = vec![0; size];
        read_exact_at(file, &mut bytes, offset)?;
        self.decode(&bytes, literal)
    }

    fn locate(&self, file: &File, index: u64) -> Result<(u64, u32)> {
        let entry = index / self.stride;
        if entry >= self.index_entries {
            return Err(bad_block());
        }
        let [a, b, c, d, e, f] = read_at(file, self.index_start + 6 * entry)?;
        let indexed_block = u64::from(u32::from_le_bytes([a, b, c, d]));
        if indexed_block >= self.blocks {
            return Err(bad_block());
        }
        let relative = i64::try_from((index % self.stride) + u64::from(u16::from_le_bytes([e, f])))
            .map_err(std::io::Error::other)?;
        let mut literal =
            relative - i64::try_from(self.stride / 2).map_err(std::io::Error::other)?;
        let mut block = indexed_block;
        for previous in (0..indexed_block).rev() {
            if literal >= 0 {
                break;
            }
            block = previous;
            literal += self.block_length(file, block)?;
        }
        if literal < 0 {
            return Err(bad_block());
        }
        for candidate in block..self.blocks {
            let length = self.block_length(file, candidate)?;
            if literal < length {
                if candidate >= self.real_blocks {
                    return Err(bad_block());
                }
                return Ok((
                    candidate,
                    u32::try_from(literal).map_err(std::io::Error::other)?,
                ));
            }
            literal -= length;
        }
        Err(bad_block())
    }

    fn block_length(&self, file: &File, block: u64) -> Result<i64> {
        if block >= self.blocks {
            return Err(bad_block());
        }
        Ok(1 + i64::from(u16::from_le_bytes(read_at(
            file,
            self.lengths_start + block * 2,
        )?)))
    }

    fn decode(&self, bytes: &[u8], mut literal: u32) -> Result<u16> {
        let mut bit = 0;
        for _ in 0..bytes.len() * 8 {
            let window = code_window(bytes, bit);
            let code = self
                .codes
                .iter()
                .find(|code| window >= code.base)
                .ok_or_else(bad_code)?;
            let delta = u16::try_from((window - code.base) >> (64 - code.length))
                .map_err(|_| bad_code())?;
            bit += usize::from(code.length);
            if bit > bytes.len() * 8 {
                return Err(bad_code());
            }
            let symbol = usize::from(code.first_symbol) + usize::from(delta);
            let leaves = self.leaves(symbol)?;
            if literal < leaves {
                return self.descend(symbol, literal);
            }
            literal -= leaves;
        }
        Err(bad_code())
    }

    fn leaves(&self, symbol: usize) -> Result<u32> {
        self.symbols
            .get(symbol)
            .and_then(|symbol| symbol.leaves)
            .map(u32::from)
            .ok_or_else(bad_code)
    }

    fn descend(&self, mut index: usize, mut literal: u32) -> Result<u16> {
        for _ in 0..self.symbols.len() {
            let symbol = self.symbols.get(index).ok_or_else(bad_code)?;
            if symbol.second == LEAF {
                return Ok(symbol.first);
            }
            let first = usize::from(symbol.first);
            let left = self.leaves(first)?;
            if literal < left {
                index = first;
            } else {
                literal -= left;
                index = usize::from(symbol.second);
            }
        }
        Err(bad_code())
    }
}

fn read_codes(reader: &mut Reader, min: u8, max: u8) -> Result<Vec<Code>> {
    if min == 0 || max < min || max > 64 {
        return Err(bad_code());
    }
    reader.check_remaining(2 * u64::from(max - min + 1))?;
    let mut codes = (min..=max)
        .map(|length| {
            Ok(Code {
                length,
                base: 0,
                first_symbol: u16::from_le_bytes(reader.take()?),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut base = 0i32;
    let mut next = None;
    for code in codes.iter_mut().rev() {
        if let Some(offset) = next {
            base = (base + i32::from(code.first_symbol) - offset) / 2;
        }
        code.base = u64::try_from(base)
            .map_err(|_| bad_code())?
            .checked_shl(u32::from(64 - code.length))
            .ok_or_else(bad_code)?;
        if code.base >> (64 - code.length) != u64::try_from(base).map_err(|_| bad_code())? {
            return Err(bad_code());
        }
        next = Some(i32::from(code.first_symbol));
    }
    Ok(codes)
}

const LEAF: u16 = 0x0fff;

fn read_symbols(reader: &mut Reader) -> Result<Vec<Symbol>> {
    let count = u16::from_le_bytes(reader.take()?);
    if !(1..=LEAF).contains(&count) {
        return Err(bad_code());
    }
    reader.check_remaining(3 * u64::from(count) + u64::from(count % 2))?;
    let mut symbols = (0..count)
        .map(|_| {
            let [a, b, c] = reader.take()?;
            Ok(Symbol {
                first: u16::from_le_bytes([a, b & 15]),
                second: u16::from_le_bytes([b, c]) >> 4,
                leaves: None,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    reader.align(2)?;
    for index in 0..symbols.len() {
        count_leaves(&mut symbols, index, 0)?;
    }
    Ok(symbols)
}

// A stored symbol expands to at most 256 literals. Mark the active visit
// before counting children so cycle detection is independent of depth.
fn count_leaves(symbols: &mut [Symbol], index: usize, depth: u16) -> Result<u16> {
    if depth >= 256 {
        return Err(invalid("has a compressed symbol deeper than 255"));
    }
    let symbol = symbols.get_mut(index).ok_or_else(bad_code)?;
    match symbol.leaves {
        Some(0) => return Err(invalid("has a cycle in compressed pairs")),
        Some(leaves) => return Ok(leaves),
        None => {}
    }
    symbol.leaves = Some(0);
    let leaves = if symbol.second == LEAF {
        1
    } else {
        let (first, second) = (usize::from(symbol.first), usize::from(symbol.second));
        count_leaves(symbols, first, depth + 1)? + count_leaves(symbols, second, depth + 1)?
    };
    if leaves > 256 {
        return Err(bad_code());
    }
    symbols.get_mut(index).ok_or_else(bad_code)?.leaves = Some(leaves);
    Ok(leaves)
}

// Look ahead with zero padding, then check that the selected code actually
// fits in the compressed block before consuming it.
fn code_window(bytes: &[u8], bit: usize) -> u64 {
    let remainder = bytes.get(bit / 8..).unwrap_or_default();
    let mut stream = remainder.iter().copied().chain(std::iter::repeat(0));
    let mut word = [0; 8];
    for byte in &mut word {
        *byte = stream.next().unwrap_or_default();
    }
    let shift = bit % 8;
    let next = u64::from(stream.next().unwrap_or_default());
    // The shifted word leaves the low bits clear for the ninth byte.
    (u64::from_be_bytes(word) << shift) + ((next << shift) >> 8)
}

fn bad_block() -> std::io::Error {
    invalid("has an invalid compressed block index")
}

fn bad_code() -> std::io::Error {
    invalid("has invalid compressed pairs")
}

#[cfg(test)]
thread_local! {
    pub(super) static BLOCK_BUFFER_REQUESTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

mod tests;

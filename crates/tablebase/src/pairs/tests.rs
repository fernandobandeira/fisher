#![cfg(test)]

use std::{fs::File, io::ErrorKind};

use super::{Code, Compressed, Reader, read_codes};
use crate::tests::TempDirectory;

const WDL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-data/syzygy/KRvKN.rtbw"
);

#[test]
fn index_accepts_the_full_range_of_four_byte_keys() -> Result<(), Box<dyn std::error::Error>> {
    let file = File::open(WDL)?;
    let mut reader = Reader::new(&file)?;
    reader.skip(11)?;
    let [block_shift, index_shift] = reader.take()?;
    // Fathom rounds the position count up to a whole stride. An index may
    // hold one entry for every 32-bit key, even though this file is too small.
    let stride = 1u64 << index_shift;
    for (size, expected) in [
        (
            stride << 32,
            "has compressed sections larger than the table",
        ),
        ((stride << 32) + 1, "has an invalid compressed block index"),
    ] {
        let mut header = Reader::new(&file)?;
        header.skip(12)?;
        let error = Compressed::read(&mut header, size, block_shift)
            .err()
            .ok_or("accepted a table smaller than its compressed sections")?;
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(error.to_string(), expected);
    }
    Ok(())
}

#[test]
fn one_code_length_reads_one_two_byte_offset() -> Result<(), Box<dyn std::error::Error>> {
    let file = File::open(WDL)?;
    let mut reader = Reader::new(&file)?;
    // Use the final two padding bytes before the checksum as an offset of
    // zero. Fathom stores one two-byte offset for each length, endpoints included.
    reader.skip(file.metadata()?.len() - 16 - 2)?;
    let codes = read_codes(&mut reader, 1, 1)?;
    assert_eq!(codes.len(), 1);
    let code = codes.first().ok_or("missing code")?;
    assert_eq!((code.length, code.base, code.first_symbol), (1, 0, 0));
    Ok(())
}

#[test]
fn oversized_symbol_index_from_a_code_is_invalid_data() -> Result<(), Box<dyn std::error::Error>> {
    let pairs = Compressed {
        stride: 1,
        block_bytes: 8,
        index_entries: 1,
        blocks: 1,
        real_blocks: 1,
        index_start: 0,
        lengths_start: 0,
        data_start: 0,
        codes: vec![Code {
            length: 64,
            base: 0,
            first_symbol: 1,
        }],
        symbols: Vec::new(),
    };
    let error = pairs
        .decode(&[u8::MAX; 8], 0)
        .err()
        .ok_or("the compressed code has no symbol")?;
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    Ok(())
}

#[test]
fn block_search_stays_inside_the_indexed_lengths() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("fisher-block-lengths-{}", std::process::id()));
    // Index points to block 1 with zero offset. Each block has two literals.
    std::fs::write(&path, [1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0])?;
    let result = check_block_search(&path);
    std::fs::remove_file(path)?;
    result
}

fn check_block_search(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::File::open(path)?;
    let mut pairs = Compressed {
        stride: 8,
        block_bytes: 8,
        index_entries: 1,
        blocks: 2,
        real_blocks: 2,
        index_start: 0,
        lengths_start: 6,
        data_start: 64,
        codes: Vec::new(),
        symbols: Vec::new(),
    };
    assert_eq!(pairs.locate(&file, 2)?, (0, 0));
    assert_eq!(pairs.locate(&file, 4)?, (1, 0));
    for index in [0, 6, 8] {
        let error = pairs
            .locate(&file, index)
            .err()
            .ok_or("index escaped the stored lengths")?;
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }
    pairs.blocks = 3;
    let error = pairs
        .locate(&file, 6)
        .err()
        .ok_or("an extra block returned a position")?;
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    Ok(())
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn with_bytes(name: &str, bytes: &[u8], check: impl FnOnce(&File) -> TestResult) -> TestResult {
    let folder = TempDirectory::new(name)?;
    let path = folder.path().join("table");
    std::fs::write(&path, bytes)?;
    let file = File::open(path)?;
    check(&file)
}

#[test]
fn block_references_can_use_the_full_four_byte_range() -> TestResult {
    for (extra, message) in [
        (0, "has compressed sections larger than the table"),
        (1, "has an invalid compressed block index"),
    ] {
        let mut bytes = vec![1, extra];
        bytes.extend(u32::MAX.to_le_bytes());
        bytes.extend([1, 1]);
        bytes.resize(80, 0);
        with_bytes("block-reference", &bytes, |file| {
            let error = Compressed::read(&mut Reader::new(file)?, 8, 3)
                .err()
                .ok_or("accepted more blocks than the file holds")?;
            assert_eq!(error.to_string(), message);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn section_sizes_are_checked_before_reading_code_offsets() -> TestResult {
    // Three six-byte index entries, four two-byte lengths, and four
    // eight-byte blocks need 58 bytes. Only 56 remain after the geometry.
    let mut bytes = vec![1, 0, 4, 0, 0, 0, 1, 1];
    bytes.resize(80, 0);
    with_bytes("sections", &bytes, |file| {
        let mut reader = Reader::new(file)?;
        let error = Compressed::read(&mut reader, 6, 3)
            .err()
            .ok_or("accepted sections larger than the file")?;
        assert_eq!(
            error.to_string(),
            "has compressed sections larger than the table"
        );
        assert_eq!(reader.skip(0)?, 8);
        Ok(())
    })
}

#[test]
fn the_largest_supported_block_can_be_decoded() -> TestResult {
    let bytes = [0; 64 + 1024];
    with_bytes("largest-block", &bytes, |file| {
        let pairs = Compressed {
            stride: 2,
            block_bytes: 1024,
            index_entries: 1,
            blocks: 1,
            real_blocks: 1,
            index_start: 0,
            lengths_start: 6,
            data_start: 64,
            codes: vec![Code {
                length: 1,
                base: 0,
                first_symbol: 0,
            }],
            symbols: vec![super::Symbol {
                first: 4,
                second: super::LEAF,
                leaves: Some(1),
            }],
        };
        assert_eq!(pairs.value(file, 1)?, 4);
        Ok(())
    })
}

#[test]
fn code_lengths_validate_both_endpoints_and_preflight_the_offsets() -> TestResult {
    with_bytes("code-length", &[0; 80], |file| {
        let mut reader = Reader::new(file)?;
        for (min, max) in [(0, 1), (2, 1), (63, 65)] {
            let error = read_codes(&mut reader, min, max)
                .err()
                .ok_or("accepted invalid code lengths")?;
            assert_eq!(error.kind(), ErrorKind::InvalidData);
            assert_eq!(reader.skip(0)?, 0);
        }
        assert_eq!(read_codes(&mut reader, 64, 64)?.len(), 1);
        reader.skip(58)?;
        // Only two offsets fit. Reject three before reading the first.
        let error = read_codes(&mut reader, 1, 3)
            .err()
            .ok_or("accepted incomplete code offsets")?;
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(reader.skip(0)?, 60);
        Ok(())
    })
}

#[test]
fn symbol_records_and_padding_are_checked_and_counted() -> TestResult {
    for count in [3u8, 4] {
        let mut bytes = vec![count, 0];
        // A two-literal branch followed by its two leaves. The second leaf
        // uses both bytes of the 12-bit value.
        bytes.extend([1, 0x20, 0, 4, 0xf0, 0xff, 0x34, 0xf2, 0xff]);
        if count == 4 {
            bytes.extend([8, 0xf0, 0xff]);
        }
        let offset = 64 - bytes.len().next_multiple_of(2);
        bytes.splice(..0, std::iter::repeat_n(0, offset));
        bytes.resize(80, 0);
        with_bytes("symbols", &bytes, |file| {
            let mut reader = Reader::new(file)?;
            reader.skip(u64::try_from(offset)?)?;
            let symbols = super::read_symbols(&mut reader)?;
            let summary: Vec<_> = symbols
                .iter()
                .map(|symbol| (symbol.first, symbol.second, symbol.leaves))
                .collect();
            let mut expected = vec![(1, 2, Some(2)), (4, 4095, Some(1)), (0x234, 4095, Some(1))];
            if count == 4 {
                expected.push((8, 4095, Some(1)));
            }
            assert_eq!(summary, expected);
            assert_eq!(reader.skip(0)?, 64);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn truncated_symbols_fail_before_reading_any_record() -> TestResult {
    // Three records need ten bytes including padding. Four records
    // need twelve. Neither fits in the eight or ten bytes left here.
    for (start, count) in [(54, 3), (52, 4)] {
        let mut bytes = vec![0; start];
        bytes.extend([count, 0]);
        bytes.resize(80, 0);
        with_bytes("short-symbols", &bytes, |file| {
            let mut reader = Reader::new(file)?;
            reader.skip(u64::try_from(start)?)?;
            let error = super::read_symbols(&mut reader)
                .err()
                .ok_or("accepted truncated symbols")?;
            assert_eq!(error.kind(), ErrorKind::InvalidData);
            assert_eq!(reader.skip(0)?, u64::try_from(start + 2)?);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn symbol_depth_is_bounded_on_either_child() -> TestResult {
    for reverse in [false, true] {
        // Fathom c9c6fef, src/tbprobe.c struct PairsData and calc_symLen:
        // an unsigned byte holds the literal count minus one. A chain
        // of depth 255 expands to 256 literals, while 256 needs 257.
        assert_eq!(
            super::count_leaves(&mut symbol_chain(255, reverse), 0, 0)?,
            256
        );
        // Starting the same chain one level down isolates the depth guard
        // from the limit on the number of literals.
        for (length, depth) in [(255, 1), (256, 0)] {
            let error = super::count_leaves(&mut symbol_chain(length, reverse), 0, depth)
                .err()
                .ok_or("accepted an excessively deep symbol")?;
            assert_eq!(error.kind(), ErrorKind::InvalidData);
        }
    }
    Ok(())
}

fn symbol_chain(length: u16, reverse: bool) -> Vec<super::Symbol> {
    let mut symbols: Vec<_> = (1..=length)
        .map(|next| {
            let (first, second) = if reverse {
                (length, next)
            } else {
                (next, length)
            };
            super::Symbol {
                first,
                second,
                leaves: None,
            }
        })
        .collect();
    symbols.push(super::Symbol {
        first: 0,
        second: super::LEAF,
        leaves: None,
    });
    symbols
}

#[test]
fn unaligned_code_window_consumes_bits_from_the_ninth_byte() {
    let bytes = [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0xa0];
    assert_eq!(super::code_window(&bytes, 4), 0x2345_6789_abcd_ef0a);
}

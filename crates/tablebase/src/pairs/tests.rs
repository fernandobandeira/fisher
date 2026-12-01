#![cfg(test)]

use std::{fs::File, io::ErrorKind};

use super::{Code, Compressed, Reader, read_codes};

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

#![cfg(test)]

use std::io::ErrorKind;

use super::{Code, Compressed};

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

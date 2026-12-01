#![cfg(test)]

use std::io::ErrorKind;

use super::{Code, Compressed};

#[test]
fn oversized_symbol_index_from_a_code_is_invalid_data() {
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
        .expect_err("the compressed code has no symbol");
    assert_eq!(error.kind(), ErrorKind::InvalidData);
}

#![cfg(test)]
//! The size of the table never changes a score (D16, D93). Run the ignored
//! comparison with `cargo test --release -p search -- --ignored`.
//!
//! A table of 1 MiB, the least Hash allows (D100), holds 43,688 entries,
//! against 699,048 at the default. Only searches that store far more than
//! that put it under pressure: the corpus compared on every commit stores
//! 6,984 entries in all, and throws out 4 (counted by the check author on
//! 2026-11-29 with a stand-in constructor). The deeper games stored 217,451
//! and threw out 91,981. So the every-commit check plays the deeper games and
//! compares their scores with the same games on a table of 16 MiB, which the
//! release-only comparison of `kept_table.rs` holds to plain minimax; the
//! release-only check here compares them with plain minimax directly.

use std::num::NonZeroU8;

use rules::Position;

use super::{
    super::transposition_table::table_size::table_of, TestResult, all_published_mate_records,
    records, seeded_walk,
};
use crate::tests::{MemoryWithTable, search_depth};
use crate::{MoveOrderMemory, Score, TranspositionTable};

/// The scores of one `go` at every finished depth, best first.
type Scores = Vec<Vec<Score>>;

/// Bound each depth so a broken cutoff cannot stall the test suite.
const NODES_PER_DEPTH: u64 = 1_000_000;

/// Deepens `root` to `depth` on `memory` after starting a new `go`, and
/// returns every finished depth's scores.
fn scores(memory: &mut MemoryWithTable, root: &Position, depth: u8) -> Result<Scores, String> {
    memory.next_go();
    (1..=depth)
        .map(|each| {
            let mut nodes = 0;
            search_depth(root, each, NonZeroU8::MIN, memory, || {
                nodes += 1;
                nodes > NODES_PER_DEPTH
            })
            .map(|result| {
                result
                    .variations
                    .into_iter()
                    .map(|(score, _)| score)
                    .collect()
            })
            .ok_or_else(|| {
                format!(
                    "{} at depth {each} did not finish within {NODES_PER_DEPTH} nodes",
                    root.to_fen()
                )
            })
        })
        .collect()
}

/// The perft positions to depth 5, the last position of each seeded walk to
/// depth 4, and the 100 published mates in two to depth 4, twice, as one
/// game on one table. The second pass over the mates reaches positions the
/// first pass stored, after many were thrown out.
fn deeper_game(memory: &mut MemoryWithTable) -> Result<Vec<Scores>, Box<dyn std::error::Error>> {
    let mut gos = Vec::new();
    for record in records()? {
        gos.push(scores(memory, &Position::from_fen(record.fen)?, 5)?);
    }
    for seed in 1..=3 {
        let last = seeded_walk(seed)?.pop().ok_or("an empty walk")?;
        gos.push(scores(memory, &last, 4)?);
    }
    let mates = all_published_mate_records()?;
    for _ in 0..2 {
        for record in &mates {
            gos.push(scores(memory, &Position::from_fen(record.fen)?, 4)?);
        }
    }
    Ok(gos)
}

/// D16, D93 on every commit: the deeper game reports the same score at every
/// finished depth on a table of 1 MiB as on the default table. Fails on the
/// copy whose replacement in a full cluster keeps the hash of the entry it
/// throws out.
#[test]
fn a_deeper_game_scores_the_same_on_one_mib_as_on_sixteen() -> TestResult {
    let mut small = MemoryWithTable {
        order: MoveOrderMemory::default(),
        table: table_of(1).ok_or("no table of 1 MiB")?,
    };
    let mut default = MemoryWithTable {
        order: MoveOrderMemory::default(),
        table: TranspositionTable::default(),
    };
    let expected = deeper_game(&mut default)?;
    for (go, (actual, expected)) in deeper_game(&mut small)?.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "go {go} of the deeper game");
    }
    Ok(())
}

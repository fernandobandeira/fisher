#![cfg(test)]
//! Staged by fisher-a2q.1.1: the size of the table never changes a score
//! (D16, D93), for fisher-a2q.1.2. Nothing declares this module yet.
//! fisher-a2q.1.2 activates it with `mod hash_size;` in `comparison.rs`,
//! together with `transposition_table/table_size.rs`, whose seam `table_of`
//! builds the table. Run the ignored part as the other release-only
//! comparisons are run, with `cargo test --release -p search -- --ignored`,
//! and report its line.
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

use std::{
    io::{self, Write},
    num::NonZeroU8,
};

use rules::Position;
use shakmaty::{CastlingMode, Chess, fen::Fen};

use super::{
    super::transposition_table::table_size::table_of, TestResult, all_published_mate_records,
    assert_published_mate_move, assert_score_and_best_move, check_principal_variation,
    plain_minimax, records, seeded_walk,
};
use crate::tests::{MemoryWithTable, search_depth};
use crate::{MoveOrderMemory, Score, SearchResult, TranspositionTable};

/// One game on a table of 1 MiB, and what it compared.
struct Game {
    memory: MemoryWithTable,
    gos: usize,
    finished_depths: usize,
}

impl Game {
    fn of_one_mib() -> Result<Self, String> {
        Ok(Self {
            memory: MemoryWithTable {
                order: MoveOrderMemory::default(),
                table: table_of(1).ok_or("no table of 1 MiB")?,
            },
            gos: 0,
            finished_depths: 0,
        })
    }

    /// A `go` at `root` that deepens from 1 to `depths.end()` and checks the
    /// depths in `depths` against plain minimax: the score, an equal-best
    /// root move, and a principal variation that replays and reaches the
    /// score through the best replies (D16, D71). Returns the last depth.
    fn go(
        &mut self,
        root: &Position,
        depths: std::ops::RangeInclusive<u8>,
    ) -> Result<SearchResult, Box<dyn std::error::Error>> {
        self.memory.next_go();
        let fen = root.to_fen();
        let chess = fen
            .parse::<Fen>()?
            .into_position::<Chess>(CastlingMode::Standard)?;
        let mut last = None;
        for depth in 1..=*depths.end() {
            let result = search_depth(root, depth, NonZeroU8::MIN, &mut self.memory, || false)
                .ok_or_else(|| format!("{fen}: depth {depth} did not finish"))?;
            let actual = SearchResult::from(result);
            if depths.contains(&depth) {
                let case = format!("{fen} at depth {depth}, go {} on 1 MiB", self.gos);
                assert_score_and_best_move(&actual, &plain_minimax(root, depth), &case);
                check_principal_variation(root, &chess, depth, &actual)
                    .map_err(|error| format!("{case}: {error}"))?;
                self.finished_depths += 1;
            }
            last = Some(actual);
        }
        self.gos += 1;
        last.ok_or_else(|| format!("{fen}: no depth finished").into())
    }
}

/// The scores of one `go` at every finished depth, best first.
type Scores = Vec<Vec<Score>>;

/// Deepens `root` to `depth` on `memory` after starting a new `go`, and
/// returns every finished depth's scores.
fn scores(memory: &mut MemoryWithTable, root: &Position, depth: u8) -> Result<Scores, String> {
    memory.next_go();
    (1..=depth)
        .map(|each| {
            search_depth(root, each, NonZeroU8::MIN, memory, || false)
                .map(|result| {
                    result
                        .variations
                        .into_iter()
                        .map(|(score, _)| score)
                        .collect()
                })
                .ok_or_else(|| format!("{} at depth {each} did not finish", root.to_fen()))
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

/// The release-only cases of `comparison.rs`, as `kept_table.rs` plays them
/// at 16 MiB, on one table of 1 MiB for each game: the seeded walks to depth
/// 4, the perft positions to depth 5, and the 100 published mates in two to
/// depth 4, twice, each `go` also playing the published move.
#[test]
#[ignore = "run in release mode for the deeper comparison on a table of 1 MiB"]
fn deeper_games_on_a_table_of_one_mib_keep_plain_minimax_scores() -> TestResult {
    let mut compared = (0, 0);
    let mut count = |game: &Game| {
        compared.0 += game.gos;
        compared.1 += game.finished_depths;
    };
    for seed in 1..=3 {
        let mut game = Game::of_one_mib()?;
        for position in seeded_walk(seed)? {
            game.go(&position, 1..=4)?;
        }
        count(&game);
    }
    let mut game = Game::of_one_mib()?;
    for record in records()? {
        game.go(&Position::from_fen(record.fen)?, 1..=5)?;
    }
    count(&game);
    let mut game = Game::of_one_mib()?;
    let mates = all_published_mate_records()?;
    for _ in 0..2 {
        for record in &mates {
            let result = game.go(&Position::from_fen(record.fen)?, 1..=4)?;
            assert_published_mate_move(&result, record);
        }
    }
    count(&game);
    writeln!(
        io::stdout().lock(),
        "{} finished depths in {} gos matched plain minimax for score, best move and every \
         principal variation prefix on tables of 1 MiB",
        compared.1,
        compared.0
    )?;
    Ok(())
}

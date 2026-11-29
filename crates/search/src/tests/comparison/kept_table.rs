#![cfg(test)]
//! Staged by the check author of fisher-cba.8: the comparison with plain
//! minimax in release, with every search starting from the table an earlier
//! search of the same game left. Nothing declares this module yet.
//! fisher-cba.8 activates it with `mod kept_table;` in `comparison.rs`, and
//! `mod game;` in `tests.rs` for its seam, `Game`, whose body fisher-cba.8
//! may change as its comment says. Run it as the other release-only
//! comparisons are run, with `cargo test --release -p search -- --ignored`,
//! and report its line.
//!
//! On every commit, the corpus checks of `table_positions/with_table.rs`
//! search from a table an earlier search left, and
//! `table_positions/for_a_game.rs` plays whole games. This is the deeper
//! part, on the release-only cases of `comparison.rs`, with the table of
//! the size `deepening` uses. Plain minimax supplies every expected value.

use std::{
    io::{self, Write},
    num::NonZeroU8,
};

use rules::Position;
use shakmaty::{CastlingMode, Chess, fen::Fen};

use super::{
    super::game::Game, TestResult, all_published_mate_records, assert_published_mate_move,
    assert_score_and_best_move, check_principal_variation, plain_minimax, records, seeded_walk,
};
use crate::SearchResult;

/// Counts what one run compared.
#[derive(Default)]
struct Compared {
    gos: usize,
    finished_depths: usize,
}

/// Starts the next `go` of `game` at `root`, deepens to `depth`, and checks
/// every finished depth: plain minimax's score, an equal-best root move, and
/// a principal variation that replays and leads to the score through the
/// best replies (D16, D71). Returns the last finished depth.
fn go(
    game: &mut Game,
    root: &Position,
    depth: u8,
    compared: &mut Compared,
) -> Result<SearchResult, Box<dyn std::error::Error>> {
    game.next_go();
    let fen = root.to_fen();
    let chess = fen
        .parse::<Fen>()?
        .into_position::<Chess>(CastlingMode::Standard)?;
    let finished = game.deepen(root, depth, NonZeroU8::MIN, || false);
    if finished.len() != usize::from(depth) {
        return Err(format!("{fen}: a depth up to {depth} did not finish").into());
    }
    let mut last = None;
    for (each, result) in (1..).zip(finished) {
        let case = format!("{fen} at depth {each}, go {} of its game", compared.gos);
        let actual = SearchResult::from(result);
        assert_score_and_best_move(&actual, &plain_minimax(root, each), &case);
        check_principal_variation(root, &chess, each, &actual)
            .map_err(|error| format!("{case}: {error}"))?;
        compared.finished_depths += 1;
        last = Some(actual);
    }
    compared.gos += 1;
    last.ok_or_else(|| format!("{fen}: no depth finished").into())
}

/// D83, D16, D71: games on one table each, kept from one `go` to the next.
/// - Each seeded walk of `comparison.rs`, a game of twelve plies: a `go` at
///   every position in the order the walk plays them, to depth 4.
/// - The perft positions in the order of their file, to depth 5.
/// - The 100 published mates in two, to depth 4, in the order of their
///   file, and then all again in the same order, so that every root of the
///   second pass is an earlier `go`'s root, and its root moves lead to the
///   positions the first pass searched at their remaining depths. Each
///   `go` also plays the published move.
#[test]
#[ignore = "run in release mode for the deeper comparison with a table kept through a game"]
fn a_table_kept_through_a_game_keeps_plain_minimax_scores() -> TestResult {
    let mut compared = Compared::default();
    for seed in 1..=3 {
        let mut game = Game::of_the_production_size();
        for position in seeded_walk(seed)? {
            go(&mut game, &position, 4, &mut compared)?;
        }
    }
    let mut game = Game::of_the_production_size();
    for record in records()? {
        go(
            &mut game,
            &Position::from_fen(record.fen)?,
            5,
            &mut compared,
        )?;
    }
    let mut game = Game::of_the_production_size();
    let mates = all_published_mate_records()?;
    for _ in 0..2 {
        for record in &mates {
            let result = go(
                &mut game,
                &Position::from_fen(record.fen)?,
                4,
                &mut compared,
            )?;
            assert_published_mate_move(&result, record);
        }
    }
    writeln!(
        io::stdout().lock(),
        "{} finished depths in {} gos matched plain minimax for score, best move and every \
         principal variation prefix with a table kept through each game",
        compared.finished_depths,
        compared.gos
    )?;
    Ok(())
}

#![cfg(test)]
//! Staged by fisher-cba.2: the checks the transposition table has to pass.
//! Nothing declares this module yet. fisher-cba.4 activates it with
//! `mod with_table;` in `table_positions.rs`, and fisher-cba.7 must pass it
//! unchanged.
//!
//! Waits for: a move order memory that holds a transposition table of a
//! chosen number of entries, so that a test need not create a table of
//! 16 MiB (fisher-cba.4). It is called in one place, `memory` below, against
//! the seam this ticket proposes: `MoveOrderMemory::with_table_entries`. If
//! fisher-cba.4 builds another seam, or fisher-cba.8 moves the table out of
//! the move order memory, change only that function. Every expected value
//! comes from plain minimax, never from a search with a table.
//!
//! Each test names the broken copies on which its activating ticket shows it
//! failing. fisher-cba.4: a copy that plays the remembered `Move` itself, the
//! position it carries included, instead of matching it against the legal
//! moves of the position in hand (D68). fisher-cba.7: a copy that uses a
//! score from an entry of a greater remaining depth; one that uses a bound
//! stored at alpha when the alpha in hand is one lower; one that stores a
//! mate distance from the root; one that uses an entry without comparing
//! its full hash (D88); one that stores an entry for an interrupted search;
//! and one that ends a reported variation with a remembered score.

use std::{cmp::Reverse, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    super::{
        comparison::{check_each_prefix, move_text, score_value, visit_comparison_corpus},
        plain_minimax::plain_minimax,
        several_variations::{check_first_variation, check_variations},
    },
    IS_MATED, MATES, MateAtTwoPlies, SHARED_SLOT, WINDOW_AT_THE_ROOT, WINDOW_BELOW_THE_ROOT,
};
use crate::{FinishedResult, MoveOrderMemory, Score, minimax_variations_until_interrupted};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The one call to the seam of fisher-cba.4: a move order memory whose
/// transposition table holds `entries` entries, all empty.
fn memory(entries: usize) -> MoveOrderMemory {
    MoveOrderMemory::with_table_entries(entries)
}

/// Enough entries that the corpus seldom throws one out.
const ROOMY: usize = 1 << 12;
/// So few that entries are thrown out all the time.
const SMALL: usize = 4;
/// Every position uses the one slot.
const ONE_SLOT: usize = 1;

fn search(
    root: &Position,
    depth: u8,
    setting: u8,
    memory: &mut MoveOrderMemory,
) -> Result<FinishedResult, String> {
    let setting = NonZeroU8::new(setting).ok_or("setting 0")?;
    minimax_variations_until_interrupted(root, depth, setting, memory, || false)
        .ok_or_else(|| format!("{} at depth {depth} did not finish", root.to_fen()))
}

/// Searches every depth from 1 to `depth` with one memory, as a `go` does.
fn deepen(
    root: &Position,
    depth: u8,
    setting: u8,
    memory: &mut MoveOrderMemory,
) -> Result<FinishedResult, String> {
    for earlier in 1..depth {
        search(root, earlier, setting, memory)?;
    }
    search(root, depth, setting, memory)
}

/// The score, an equal-best root move, and a first variation that leads to
/// the score through the best replies (D16, D71).
fn check_against_plain_minimax(
    root: &Position,
    depth: u8,
    result: &FinishedResult,
    case: &str,
) -> Result<(), String> {
    let expected = plain_minimax(root, depth);
    if result.score != expected.score {
        return Err(format!(
            "{case}: score {:?}, plain minimax {:?}",
            result.score, expected.score
        ));
    }
    match result.variations.first() {
        None if expected.root_moves.is_empty() => Ok(()),
        None => Err(format!("{case}: no variation")),
        Some((score, moves)) => {
            let root_move = moves
                .first()
                .ok_or_else(|| format!("{case}: no root move"))?;
            if *score != expected.score || !expected.root_moves.contains(&(*root_move, *score)) {
                return Err(format!(
                    "{case}: {} with {score:?} is not an equal best move",
                    move_text(*root_move)
                ));
            }
            check_each_prefix(root, depth, *score, moves)
                .map_err(|error| format!("{case}: {error}"))
        }
    }
}

/// From an empty table, deepening to each depth of the corpus of fisher-4yn.
/// fisher-cba.4: the D68 copy. fisher-cba.7: the copy that uses a greater
/// remaining depth.
#[test]
fn the_corpus_from_an_empty_table() -> TestResult {
    visit_comparison_corpus(|root, depth| {
        let result = deepen(root, depth, 1, &mut memory(ROOMY))?;
        check_against_plain_minimax(root, depth, &result, &case(root, depth, "an empty table"))?;
        Ok(())
    })
}

/// From the table an earlier search of the position two plies before left,
/// with the rest of its move order memory. fisher-cba.4: the D68 copy.
/// fisher-cba.7: the copy that uses a greater remaining depth.
#[test]
fn the_corpus_from_a_table_filled_two_plies_before() -> TestResult {
    visit_comparison_corpus(|earlier, depth| {
        let Some(root) = two_plies_after(earlier) else {
            return Ok(());
        };
        let mut memory = memory(ROOMY);
        deepen(earlier, depth, 1, &mut memory)?;
        let result = deepen(&root, depth, 1, &mut memory)?;
        let filled = format!("a table filled at {}", earlier.to_fen());
        check_against_plain_minimax(&root, depth, &result, &case(&root, depth, &filled))?;
        Ok(())
    })
}

/// The first legal move and the first legal reply, in legal order.
fn two_plies_after(position: &Position) -> Option<Position> {
    let first = position.legal_moves().first()?.play();
    Some(first.legal_moves().first()?.play())
}

/// From a table of four entries. fisher-cba.4: the D68 copy. fisher-cba.7:
/// the copies that use a greater remaining depth or skip the full hash.
#[test]
fn the_corpus_from_a_small_table() -> TestResult {
    visit_comparison_corpus(|root, depth| {
        let result = deepen(root, depth, 1, &mut memory(SMALL))?;
        check_against_plain_minimax(root, depth, &result, &case(root, depth, "a small table"))?;
        Ok(())
    })
}

/// From the table a search left when it was interrupted halfway through the
/// same depth. fisher-cba.7: the copy that stores an entry for an
/// interrupted search.
#[test]
fn the_corpus_after_an_interrupted_search() -> TestResult {
    visit_comparison_corpus(|root, depth| {
        let mut memory = memory(ROOMY);
        interrupt_halfway(root, depth, &mut memory)?;
        let result = search(root, depth, 1, &mut memory)?;
        let interrupted = "a table left by an interrupted search";
        check_against_plain_minimax(root, depth, &result, &case(root, depth, interrupted))?;
        Ok(())
    })
}

/// Deepens to `depth - 1`, then interrupts `depth` halfway through its nodes.
fn interrupt_halfway(root: &Position, depth: u8, memory: &mut MoveOrderMemory) -> TestResult {
    // An uninterrupted search is counted only to choose where to interrupt.
    // No expected value comes from it.
    let nodes = nodes_reached(root, depth)?;
    for earlier in 1..depth {
        search(root, earlier, 1, memory)?;
    }
    let mut seen = 0;
    let finished =
        minimax_variations_until_interrupted(root, depth, NonZeroU8::MIN, memory, || {
            seen += 1;
            seen > nodes / 2
        });
    if finished.is_some() && nodes > 0 {
        return Err(format!("{} at depth {depth}: not interrupted", root.to_fen()).into());
    }
    Ok(())
}

/// How many times a search deepening to `depth` asks whether to stop at it.
fn nodes_reached(root: &Position, depth: u8) -> Result<u32, String> {
    let mut memory = memory(ROOMY);
    for earlier in 1..depth {
        search(root, earlier, 1, &mut memory)?;
    }
    let mut nodes = 0;
    minimax_variations_until_interrupted(root, depth, NonZeroU8::MIN, &mut memory, || {
        nodes += 1;
        false
    })
    .ok_or_else(|| format!("{} at depth {depth} did not finish", root.to_fen()))?;
    Ok(nodes)
}

/// At every setting the corpus uses, deepening from an empty table: every
/// variation is full length, replays and leads to its exact score at its
/// place, and the first equals the result at a setting of 1 (D48, D73).
/// fisher-cba.7: the copy that ends a reported variation with a remembered
/// score.
#[test]
fn every_reported_variation_with_a_table() -> TestResult {
    visit_comparison_corpus(|root, depth| {
        let single = deepen(root, depth, 1, &mut memory(ROOMY))?;
        let single = single
            .variations
            .first()
            .map(|(score, moves)| (*score, moves.as_slice()));
        for setting in [2, 3, 255] {
            let result = deepen(root, depth, setting, &mut memory(ROOMY))?;
            let variations: Vec<_> = result
                .variations
                .iter()
                .map(|(score, moves)| (*score, moves.as_slice()))
                .collect();
            check_variations(root, depth, setting, &variations)
                .and_then(|()| check_first_variation(&variations, single))
                .map_err(|error| {
                    format!(
                        "{} at depth {depth}, setting {setting}: {error}",
                        root.to_fen()
                    )
                })?;
        }
        Ok(())
    })
}

/// The window-edge positions of D93, from a roomy and from a small table: at
/// every depth up to the chosen one, the root moves and scores at every
/// place are plain minimax's ranking, with ties kept in legal order behind
/// the previous best move (D48, D73), and the first variation equals the
/// result at a setting of 1. fisher-cba.7: the copy that uses a bound stored
/// at alpha when the alpha in hand is one lower.
#[test]
fn the_window_edges() -> TestResult {
    for (setting, last_depth, fen) in WINDOW_AT_THE_ROOT.into_iter().chain(WINDOW_BELOW_THE_ROOT) {
        let root = Position::from_fen(fen)?;
        for entries in [ROOMY, SMALL] {
            let mut ranked_memory = memory(entries);
            let mut single_memory = memory(entries);
            let mut previous_best = None;
            for depth in 1..=last_depth {
                let case = format!("{fen} at depth {depth}, setting {setting}, {entries} entries");
                let expected = ranking(&root, depth, previous_best);
                previous_best = expected.first().map(|&(movement, _)| movement);
                let result = search(&root, depth, setting, &mut ranked_memory)?;
                let actual: Vec<_> = result
                    .variations
                    .iter()
                    .filter_map(|(score, moves)| {
                        moves.first().map(|&root_move| (root_move, *score))
                    })
                    .collect();
                let expected: Vec<_> = expected.into_iter().take(usize::from(setting)).collect();
                assert_eq!(text(&actual), text(&expected), "{case}");

                let single = search(&root, depth, 1, &mut single_memory)?;
                let variations: Vec<_> = result
                    .variations
                    .iter()
                    .map(|(score, moves)| (*score, moves.as_slice()))
                    .collect();
                let single = single
                    .variations
                    .first()
                    .map(|(score, moves)| (*score, moves.as_slice()));
                check_variations(&root, depth, setting, &variations)
                    .and_then(|()| check_first_variation(&variations, single))
                    .map_err(|error| format!("{case}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// Plain minimax's root moves best first. Among equal scores the previous
/// best move comes first if it is still equal best, then legal order.
fn ranking(root: &Position, depth: u8, previous_best: Option<Move>) -> Vec<(Move, Score)> {
    let plain = plain_minimax(root, depth);
    let mut ranked = plain.root_moves;
    // The stable sort keeps plain minimax's legal order within a tie.
    ranked.sort_by_key(|&(movement, score)| {
        (
            Reverse(score_value(score)),
            score != plain.score || Some(movement) != previous_best,
        )
    });
    ranked
}

fn text(moves: &[(Move, Score)]) -> Vec<(String, Score)> {
    moves
        .iter()
        .map(|&(movement, score)| (move_text(movement), score))
        .collect()
}

/// The positions with a forced mate reached at two plies, deepened from one
/// table through the depth that reaches the mate at the later ply, at
/// settings 1 and 255. fisher-cba.7: the copy that stores a mate distance
/// from the root. With the mating side to move, it gives Rb1 the mate
/// distance of Rc1, and Rb1 wins the tie in legal order. With the mated side
/// to move, it gives ...a6 the distance of ...a5, and the root score becomes
/// mate in 4 where plain minimax finds 6.
#[test]
fn mates_reached_at_two_plies() -> TestResult {
    for MateAtTwoPlies {
        root, first_depth, ..
    } in [MATES, IS_MATED]
    {
        let position = Position::from_fen(root)?;
        for setting in [1, 255] {
            let mut memory = memory(ROOMY);
            for depth in 1..=first_depth + 2 {
                let result = search(&position, depth, setting, &mut memory)?;
                let case = format!("{root} at depth {depth}, setting {setting}");
                check_against_plain_minimax(&position, depth, &result, &case)?;
                let variations: Vec<_> = result
                    .variations
                    .iter()
                    .map(|(score, moves)| (*score, moves.as_slice()))
                    .collect();
                check_variations(&position, depth, setting, &variations)
                    .map_err(|error| format!("{case}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// Two positions with different hashes in a table of one slot, searched one
/// after the other with one memory, in both orders (D88). Neither gets the
/// other's score or bound, and the first position's best move, which is
/// not legal in the second, is not played there (D68). fisher-cba.4: the
/// D68 copy. fisher-cba.7: the copy that skips the full hash.
#[test]
fn two_positions_in_one_slot() -> TestResult {
    let [first, second] = SHARED_SLOT.map(Position::from_fen);
    let (first, second) = (first?, second?);
    for (earlier, later) in [(first, second), (second, first)] {
        let mut memory = memory(ONE_SLOT);
        for depth in 1..=3 {
            search(&earlier, depth, 1, &mut memory)?;
            let result = search(&later, depth, 1, &mut memory)?;
            let after = format!("one slot after {}", earlier.to_fen());
            check_against_plain_minimax(&later, depth, &result, &case(&later, depth, &after))?;
        }
    }
    Ok(())
}

fn case(root: &Position, depth: u8, table: &str) -> String {
    format!("{} at depth {depth} from {table}", root.to_fen())
}

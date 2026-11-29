#![cfg(test)]
//! What the search leaves in its transposition table: the remaining depth of
//! an entry (fisher-cba.4), and on a fail low an upper bound and no new move
//! (D92, D93, fisher-cba.7). Written by the check author; every expected
//! value comes from the glossary, D92, D93 or plain minimax, never from a
//! search with a table. No node count is pinned.

use std::num::NonZeroU8;

use rules::Position;

use super::{
    DEEPER_ENTRY,
    with_table::{FULL_WINDOW, PLY, ROOMY, at_ply, memory, search_to_the_end},
};
use crate::{
    MoveOrderMemory, Score, minimax_variations_until_interrupted,
    move_order::MoveKey,
    tests::{comparison::move_text, plain_minimax::plain_minimax},
    transposition_table::Entry,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn entry(memory: &MoveOrderMemory, position: &Position) -> Option<Entry> {
    memory.table_entry(position.position_hash())
}

/// The glossary's remaining depth: the plies left between a position and the
/// horizon, which at the root is the depth in hand. After a finished search
/// of a position with `remaining` plies left, and of a root to a depth, the
/// position's entry records that number.
#[test]
fn an_entry_records_the_remaining_depth_of_its_search() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    for remaining in 1..=3 {
        let mut memory = memory(ROOMY);
        search_to_the_end(&mut memory, &position, (PLY, remaining), FULL_WINDOW)?;
        assert_eq!(
            entry(&memory, &position).map(|entry| entry.remaining_depth),
            Some(remaining),
            "{remaining} plies below ply {PLY}"
        );
    }
    for depth in 1..=3 {
        let mut memory = memory(ROOMY);
        minimax_variations_until_interrupted(&position, depth, NonZeroU8::MIN, &mut memory, || {
            false
        })
        .ok_or("the depth did not finish")?;
        assert_eq!(
            entry(&memory, &position).map(|entry| entry.remaining_depth),
            Some(depth),
            "the root at depth {depth}"
        );
    }
    Ok(())
}

/// What the entry for `position` answers when the search of that position,
/// at `(ply, remaining)` with `window` in hand, asks the table's probe for
/// a score: the probe the search itself calls. `None` means the entry may
/// not end that search.
fn entry_answers(
    memory: &MoveOrderMemory,
    position: &Position,
    at: (u8, u8),
    window: (i32, i32),
) -> Option<i32> {
    memory.table.probe(position.position_hash(), at, window).1
}

/// D93: the root is searched with the whole window, so its score lies
/// strictly inside it and its entry holds that score, exact: plain
/// minimax's score at that depth. Read through the probe at the root's
/// remaining depth, the entry answers with that score both with alpha at
/// it, which an upper bound also answers, and with beta at it, which a
/// lower bound also answers; only an exact score answers both. The search
/// of this ticket never asks for the root's score at the root's remaining
/// depth, so only the entry shows it. fisher-cba.7: the copy that stores
/// the root's score against a window whose alpha is `i32::MAX`, as an upper
/// bound.
#[test]
fn a_finished_root_stores_its_score_as_exact() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    for depth in 1..=3 {
        let score = at_ply(plain_minimax(&position, depth).score, 0);
        let mut memory = memory(ROOMY);
        minimax_variations_until_interrupted(&position, depth, NonZeroU8::MIN, &mut memory, || {
            false
        })
        .ok_or("the depth did not finish")?;
        let at = (0, depth);
        assert_eq!(
            entry_answers(&memory, &position, at, (score, score + 1)),
            Some(score),
            "depth {depth}: the root's entry does not answer alpha at its score"
        );
        assert_eq!(
            entry_answers(&memory, &position, at, (score - 1, score)),
            Some(score),
            "depth {depth}: the root's entry does not answer beta at its score"
        );
    }
    Ok(())
}

/// D93: a search that fails low stores an upper bound, classified against
/// the window it was given. D92, after Stockfish: a fail low finds no best
/// move, so from an empty table its entry holds none. With alpha at the
/// plain minimax score and beta above it, no move scores above alpha. The
/// score returned is at most alpha and, being an upper bound, at least the
/// plain minimax score, so it is alpha, and so is the stored bound. Read
/// through the probe at the same remaining depth: with alpha at that score
/// the entry answers with it, and with beta at it, which an exact score
/// would reach, it does not, so it is an upper bound. fisher-cba.7: the
/// copies that store nothing on a fail low, classify a score at alpha as a
/// score, or store a move that only reached alpha.
#[test]
fn a_fail_low_from_an_empty_table_stores_an_upper_bound_and_no_move() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    for remaining in 1..=3 {
        let alpha = at_ply(plain_minimax(&position, remaining).score, PLY);
        let at = (PLY, remaining);
        let mut memory = memory(ROOMY);
        let result = search_to_the_end(&mut memory, &position, at, (alpha, alpha + 100))?;
        assert_eq!(result.score, alpha, "{remaining} plies: the returned score");
        let stored = entry(&memory, &position).ok_or(format!("{remaining} plies: no entry"))?;
        assert_eq!(stored.remaining_depth, remaining, "{remaining} plies");
        assert!(
            stored.movement().is_none(),
            "{remaining} plies: a fail low stored a move"
        );
        assert_eq!(
            entry_answers(&memory, &position, at, (alpha, alpha + 1)),
            Some(alpha),
            "{remaining} plies: the entry does not answer alpha at its bound"
        );
        assert_eq!(
            entry_answers(&memory, &position, at, (alpha - 1, alpha)),
            None,
            "{remaining} plies: the entry answers a beta at its bound"
        );
    }
    Ok(())
}

/// D92, after Stockfish: a fail low keeps the move of the entry the table
/// already held for the position, here from a search of another remaining
/// depth. Plain minimax says every best move to two plies is quiet and
/// scores +300 to one ply, below the +400 of the capture: so the remembered
/// move is not one that reaches alpha, and a search that stored the move
/// reaching alpha would change it. Only the move is checked: fisher-cba.7
/// stores a bound on a fail low.
#[test]
fn a_fail_low_keeps_the_move_of_an_existing_entry() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    let deeper = plain_minimax(&position, DEEPER_ENTRY.deeper);
    let shallower = plain_minimax(&position, DEEPER_ENTRY.shallower);
    assert_eq!(shallower.score, Score::Centipawns(400));
    for &(movement, score) in &deeper.root_moves {
        if score == deeper.score {
            assert!(
                shallower
                    .root_moves
                    .contains(&(movement, Score::Centipawns(300))),
                "{} does not score +300 to one ply",
                move_text(movement)
            );
        }
    }

    let mut memory = memory(ROOMY);
    search_to_the_end(
        &mut memory,
        &position,
        (PLY, DEEPER_ENTRY.deeper),
        FULL_WINDOW,
    )?;
    let remembered = entry(&memory, &position)
        .and_then(Entry::movement)
        .ok_or("no remembered move after the deeper search")?;
    let alpha = at_ply(shallower.score, PLY);
    let result = search_to_the_end(
        &mut memory,
        &position,
        (PLY, DEEPER_ENTRY.shallower),
        (alpha, alpha + 100),
    )?;
    assert!(result.score <= alpha, "not a fail low");
    let kept: Option<MoveKey> = entry(&memory, &position).and_then(Entry::movement);
    assert!(
        kept == Some(remembered),
        "the fail low changed the entry's move"
    );
    Ok(())
}

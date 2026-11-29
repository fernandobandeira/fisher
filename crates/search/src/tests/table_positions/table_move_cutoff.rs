#![cfg(test)]
//! A table move that causes a cutoff, and the killer moves of its ply.
//! Written by the check author. The expected values come from the glossary
//! entries Killer move and Quiet move, and from fisher-707.6, which defines a
//! killer move as a quiet move that caused a cutoff at the same ply: whether
//! the move came from the table does not matter. Stockfish does the same at
//! edb0d9d: `update_all_stats` in src/search.cpp updates its quiet-move
//! records for a quiet best move, table move or not, and not for a capture.
//! The window edges come from plain minimax.

use rules::{Move, Position};

use super::{
    DEEPER_ENTRY, is_quiet,
    with_table::{FULL_WINDOW, PLY, ROOMY, at_ply, memory, search_to_the_end},
};
use crate::{
    MoveOrderMemory, Score,
    move_order::KillerMoves,
    tests::{comparison::move_text, plain_minimax::plain_minimax},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Searches `position` to `filled` plies to leave its best move in the table,
/// forgets the killer moves, and searches it again to `remaining` plies with
/// beta at `beta`. Returns the moves the killer moves of its ply then hold.
fn killers_after_a_table_cutoff(
    position: &Position,
    filled: u8,
    remaining: u8,
    beta: Score,
) -> Result<Vec<Move>, String> {
    let mut memory: MoveOrderMemory = memory(ROOMY);
    search_to_the_end(&mut memory, position, (PLY, filled), FULL_WINDOW)?;
    memory.killers.fill(KillerMoves::default());
    let beta = at_ply(beta, PLY);
    let result = search_to_the_end(&mut memory, position, (PLY, remaining), (beta - 1, beta))?;
    if result.score < beta {
        return Err(format!("{}: no cutoff", position.to_fen()));
    }
    let killers = memory
        .killers
        .get(usize::from(PLY))
        .copied()
        .unwrap_or_default();
    Ok(position
        .legal_moves()
        .into_iter()
        .filter(|movement| killers.priority(movement).is_killer())
        .collect())
}

/// Plain minimax: every best move to two plies is quiet and scores +300 to
/// one ply. So with beta at +300 the remembered quiet move, tried first,
/// causes the cutoff at one ply, and becomes the latest killer move there.
#[test]
fn a_quiet_table_move_that_causes_a_cutoff_becomes_a_killer_move() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    let deeper = plain_minimax(&position, DEEPER_ENTRY.deeper);
    let shallower = plain_minimax(&position, DEEPER_ENTRY.shallower);
    let best: Vec<Move> = deeper
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == deeper.score)
        .map(|&(movement, _)| movement)
        .collect();
    for &movement in &best {
        assert!(is_quiet(&position, movement), "{}", move_text(movement));
        assert!(
            shallower
                .root_moves
                .contains(&(movement, Score::Centipawns(300)))
        );
    }

    let killers = killers_after_a_table_cutoff(
        &position,
        DEEPER_ENTRY.deeper,
        DEEPER_ENTRY.shallower,
        Score::Centipawns(300),
    )?;
    let [killer] = killers.as_slice() else {
        return Err(format!("killer moves {:?}", killers.len()).into());
    };
    assert!(best.contains(killer), "{}", move_text(*killer));
    Ok(())
}

/// Plain minimax: to one ply the capture of the pawn alone scores +400, so
/// the table remembers it, and with beta at +400 it causes the cutoff. A
/// capture is not a quiet move, so no killer move is remembered.
#[test]
fn a_table_move_that_captures_does_not_become_a_killer_move() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    let shallower = plain_minimax(&position, DEEPER_ENTRY.shallower);
    let best: Vec<Move> = shallower
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == Score::Centipawns(400))
        .map(|&(movement, _)| movement)
        .collect();
    let [capture] = best.as_slice() else {
        return Err(format!("{} moves score +400", best.len()).into());
    };
    assert!(!is_quiet(&position, *capture));

    let killers = killers_after_a_table_cutoff(
        &position,
        DEEPER_ENTRY.shallower,
        DEEPER_ENTRY.shallower,
        Score::Centipawns(400),
    )?;
    assert!(killers.is_empty(), "{} killer moves", killers.len());
    Ok(())
}

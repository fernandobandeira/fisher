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
use crate::tests::MemoryWithTable;
use crate::{
    Score,
    move_order::{KillerMoves, MoveKey},
    tests::{comparison::move_text, plain_minimax::plain_minimax},
    transposition_table::Entry,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// What the second search of `killers_after_a_table_cutoff` left.
struct TableCutoff {
    /// The moves the killer moves of its ply hold.
    killers: Vec<Move>,
    /// The move the position's entry holds: after a cutoff, the move that
    /// caused it.
    entry_move: Option<MoveKey>,
}

/// Searches `position` to `filled` plies to leave its best move in the table,
/// forgets the killer moves, and searches it again to `remaining` plies with
/// beta at `beta`. `remaining` differs from `filled`, so the entry cannot
/// end the second search on its score (D93), and the table's move is played
/// before the position's search can cut off; the probe the search calls
/// confirms it.
fn killers_after_a_table_cutoff(
    position: &Position,
    filled: u8,
    remaining: u8,
    beta: Score,
) -> Result<TableCutoff, String> {
    let mut memory: MemoryWithTable = memory(ROOMY);
    search_to_the_end(&mut memory, position, (PLY, filled), FULL_WINDOW)?;
    memory.order.killers.fill(KillerMoves::default());
    let beta = at_ply(beta, PLY);
    let window = (beta - 1, beta);
    let hash = position.position_hash();
    match memory.table.probe(hash, (PLY, remaining), 0, window) {
        (Some(_), None) => {}
        (None, _) => return Err(format!("{}: no table move", position.to_fen())),
        (Some(_), Some(score)) => {
            return Err(format!(
                "{}: the entry ends the search with {score}",
                position.to_fen()
            ));
        }
    }
    let result = search_to_the_end(&mut memory, position, (PLY, remaining), window)?;
    if result.score < beta {
        return Err(format!("{}: no cutoff", position.to_fen()));
    }
    let killers = memory
        .order
        .killers
        .get(usize::from(PLY))
        .copied()
        .unwrap_or_default();
    Ok(TableCutoff {
        killers: position
            .legal_moves()
            .into_iter()
            .filter(|movement| killers.priority(movement).is_killer())
            .collect(),
        entry_move: memory.table_entry(hash).and_then(Entry::movement),
    })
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

    let cutoff = killers_after_a_table_cutoff(
        &position,
        DEEPER_ENTRY.deeper,
        DEEPER_ENTRY.shallower,
        Score::Centipawns(300),
    )?;
    let [killer] = cutoff.killers.as_slice() else {
        return Err(format!("killer moves {:?}", cutoff.killers.len()).into());
    };
    assert!(best.contains(killer), "{}", move_text(*killer));
    assert!(
        cutoff.entry_move == Some(MoveKey::from(killer)),
        "the killer move did not cause the cutoff"
    );
    Ok(())
}

/// Plain minimax: to one ply the capture of the pawn alone scores +400, so
/// a search to one ply leaves it in the table. To two plies the capture
/// scores −100, since the pawn on c6 takes the rook back. Searched again to
/// two plies with beta at that score, the entry of one ply cannot end the
/// search (D93), so its capture is played first and reaches beta: it causes
/// the cutoff, and the entry then holds it. A capture is not a quiet move,
/// so no killer move is remembered. fisher-cba.4: the copy that remembers
/// every table move that causes a cutoff as a killer move.
#[test]
fn a_table_move_that_captures_does_not_become_a_killer_move() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    let shallower = plain_minimax(&position, DEEPER_ENTRY.shallower);
    let deeper = plain_minimax(&position, DEEPER_ENTRY.deeper);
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
    assert!(
        deeper
            .root_moves
            .contains(&(*capture, Score::Centipawns(-100))),
        "{} does not score -100 to two plies",
        move_text(*capture)
    );

    let cutoff = killers_after_a_table_cutoff(
        &position,
        DEEPER_ENTRY.shallower,
        DEEPER_ENTRY.deeper,
        Score::Centipawns(-100),
    )?;
    assert!(
        cutoff.entry_move == Some(MoveKey::from(capture)),
        "the table's capture did not cause the cutoff"
    );
    assert!(
        cutoff.killers.is_empty(),
        "{} killer moves",
        cutoff.killers.len()
    );
    Ok(())
}

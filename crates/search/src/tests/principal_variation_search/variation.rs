#![cfg(test)]
//! The variation of a move searched again must come from its second search.
//! In `quiet-moves-improve` the first search of the best move, Nd4, between
//! L and L + 1, leaves the same reply as the second search, so taking the
//! first search's variation would pass every staged node. Here a table entry
//! staged in `plays.tsv` (`seed`) answers that first search before it plays
//! anything, so it leaves no reply at all, and does not answer the second.
//! A variation taken from the first search is then Nd4 alone, which the
//! replay refuses; the second search's variation replays to the score.

use super::{
    PLY, ROOMY, StagedNode, TestResult, check_variation, legal_move,
    plays::{Seed, staged_plays},
    search_node, staged_nodes,
};
use crate::{play_legal_move, tests::MemoryWithTable};

/// The staged node of `seed` and a table that holds only the seed's entry.
pub(super) fn seeded() -> Result<(StagedNode, Seed, MemoryWithTable), Box<dyn std::error::Error>> {
    let (_, mut seeds) = staged_plays()?;
    let seed = seeds.pop().ok_or("no seed staged")?;
    let node = staged_nodes()?
        .into_iter()
        .find(|node| node.name == seed.name)
        .ok_or("the seed names no staged node")?;
    let after = play_legal_move(&node.position, legal_move(&node.position, seed.text)?);
    assert_eq!(after.position_hash(), seed.position.position_hash());
    let mut memory = MemoryWithTable::with_table_entries(ROOMY);
    // The seed's score from its own side to move, as an upper bound: a
    // result at or below the lower bound of the bounds it was stored with.
    memory.table.remember(
        after.position_hash(),
        None,
        (PLY + 1, seed.remaining),
        after.halfmove_clock(),
        (seed.score, (seed.score, i32::MAX)),
    );
    Ok((node, seed, memory))
}

#[test]
fn the_seed_answers_the_first_search_of_its_move_and_not_the_second() -> TestResult {
    let (node, seed, memory) = seeded()?;
    let searches: Vec<_> = node
        .searches
        .iter()
        .filter(|search| search.text == seed.text)
        .collect();
    let [narrow, again] = searches.as_slice() else {
        return Err(format!("{} is not searched twice", seed.text).into());
    };
    // From the position's own side, a search between L and L + 1 has bounds
    // (-L - 1, -L), the second (-beta, -L).
    let hash = seed.position.position_hash();
    let probe = |(low, high): (i32, i32)| {
        memory.table.probe(
            hash,
            (PLY + 1, seed.remaining),
            seed.position.halfmove_clock(),
            (-high, -low),
        )
    };
    let (first_move, first) = probe((narrow.low, narrow.high));
    assert!(first_move.is_none(), "the seed hands no move first");
    assert_eq!(first, Some(seed.score));
    assert_eq!(probe((again.low, again.high)).1, None);
    // The entry is still in place when the search reaches the move: storing
    // an entry for the node and for every position its moves lead to, as
    // the search does, leaves it.
    let mut stored = seeded()?.2;
    for movement in node.position.legal_moves() {
        let after = play_legal_move(&node.position, movement);
        if after.position_hash() != hash {
            stored
                .table
                .remember(after.position_hash(), None, (PLY + 1, 1), 0, (0, (-1, 1)));
        }
    }
    stored.table.remember(
        node.position.position_hash(),
        None,
        (PLY, node.remaining),
        0,
        (0, (-1, 1)),
    );
    assert_eq!(
        stored
            .table_entry(hash)
            .map(|entry| (entry.remaining_depth, entry.movement().is_none())),
        Some((seed.remaining, true))
    );
    Ok(())
}

#[test]
fn a_move_searched_again_gives_the_variation_of_its_second_search() -> TestResult {
    let (node, seed, mut memory) = seeded()?;
    let found = search_node(&mut memory, &node.position, node.remaining, node.window);
    assert_eq!(found.score, Some(node.score));
    assert_eq!(node.best_move, seed.text);
    check_variation(&node, &found.variation)?;
    assert!(found.variation.len() > 1, "{} alone", seed.text);
    // The variation a first search answered by the seed would leave.
    let alone = vec![legal_move(&node.position, seed.text)?];
    let refused = check_variation(&node, &alone)
        .err()
        .ok_or("the move alone passed the replay")?;
    assert!(
        refused.contains("principal variation expected 2 plies, got 1"),
        "the replay refused the move alone for another reason: {refused}"
    );
    Ok(())
}

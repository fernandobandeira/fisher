#![cfg(test)]
//! Staged by fisher-2a6.1 on 2026-12-13, by an author who implements neither
//! principal variation search nor aspiration windows, for fisher-2a6.2 to
//! move unchanged to
//! `crates/search/src/tests/principal_variation_search/observed.rs` and
//! declare with `mod observed;` in `principal_variation_search.rs`
//! (`expectations/principal-variation-search/README.md`, "Activation").
//!
//! It reads what the candidate records at the start of every search of a
//! position below the root, `SearchProgress::searched`: the ply, the
//! position hash, the bounds the position was entered with, its remaining
//! depth and the nodes counted so far. The search on main records nothing,
//! so this file is not compiled until the candidate adds that record.

use super::{
    NodeSearch, Observed, PLY, StagedNode, TestResult, check_refused, check_searches,
    measured_budget, move_text, search_node_then, staged_nodes, tables_for,
};
use crate::{SearchProgress, play_legal_move};

/// The searches the candidate made of the node's moves, in order: every
/// position it entered one ply below the node, named by the move that
/// leads there.
fn searches_of_its_moves(
    node: &StagedNode,
    progress: &SearchProgress<'_>,
) -> Result<Vec<Observed>, String> {
    let moves: Vec<(u64, String)> = node
        .position
        .legal_moves()
        .into_iter()
        .map(|movement| {
            let after = play_legal_move(&node.position, movement);
            (after.position_hash(), move_text(movement))
        })
        .collect();
    progress
        .searched
        .iter()
        .filter(|&&(ply, ..)| ply == PLY + 1)
        .map(|&(_, hash, window, remaining, nodes)| {
            let text = moves
                .iter()
                .find(|(after, _)| *after == hash)
                .map(|(_, text)| text.clone())
                .ok_or_else(|| format!("{}: a search two plies down left no move", node.name))?;
            Ok(Observed {
                text,
                window,
                remaining,
                nodes,
            })
        })
        .collect()
}

/// Searches `node` with `memory` and returns what it found and the searches
/// it made of its moves.
fn observe(
    node: &StagedNode,
    memory: &mut super::MemoryWithTable,
) -> Result<(NodeSearch, Vec<Observed>), String> {
    let (found, observed) = search_node_then(
        memory,
        &node.position,
        (node.remaining, node.window),
        u64::MAX,
        |progress| searches_of_its_moves(node, progress),
    );
    Ok((found, observed?))
}

#[test]
fn each_staged_node_searches_its_moves_as_the_rule_says() -> TestResult {
    let _budget = measured_budget(1_485, 420);
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let (found, observed) = observe(&node, &mut memory)?;
            check_searches(&node, &observed).map_err(|error| format!("{table}: {error}"))?;
            assert_eq!(found.asked, found.nodes, "{} with {table}", node.name);
        }
    }
    Ok(())
}

/// The first move played inside each second search that plays one, where
/// the next search of a move or the end of the node's search comes later.
fn inside_second_searches(found: &NodeSearch, observed: &[Observed]) -> Vec<u64> {
    let mut refusals = Vec::new();
    for (place, seen) in observed.iter().enumerate() {
        let again = place
            .checked_sub(1)
            .and_then(|before| observed.get(before))
            .is_some_and(|before| before.text == seen.text);
        let next = observed.get(place + 1).map_or(found.nodes + 1, |next| next.nodes);
        if again && next > seen.nodes + 1 {
            refusals.push(seen.nodes + 1);
        }
    }
    refusals
}

#[test]
fn an_interrupt_inside_a_second_search_leaves_no_score_and_no_entry() -> TestResult {
    let _budget = measured_budget(16_970, 114);
    let mut refused = 0;
    for node in staged_nodes()? {
        let (_, mut memory) = tables_for(&node)?.pop().ok_or("no table")?;
        let (found, observed) = observe(&node, &mut memory)?;
        for refuse_at in inside_second_searches(&found, &observed) {
            check_refused(&node, refuse_at)?;
            refused += 1;
        }
    }
    assert!(refused >= 3, "{refused} interrupts inside a second search");
    Ok(())
}

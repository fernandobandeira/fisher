#![cfg(test)]
//! Staged by fisher-2a6.1 on 2026-12-13, by an author who implements neither
//! principal variation search nor aspiration windows, for fisher-2a6.2 to
//! move unchanged to
//! `crates/search/src/tests/principal_variation_search/observed.rs` and
//! declare with `mod observed;` in `principal_variation_search.rs`
//! (`expectations/principal-variation-search/README.md`, "Activation").
//!
//! It reads two records the candidate keeps for tests only, which the
//! search on main does not keep, so this file is not compiled until the
//! candidate adds them:
//!
//! - `SearchProgress::searched`, written at the start of every search of a
//!   position below the root: the ply, the position hash, the bounds the
//!   position was entered with, its remaining depth and the nodes counted
//!   so far;
//! - `SearchProgress::played`, written right after every move the search
//!   plays, before anything else is done with the position: its ply and
//!   hash. It is kept apart from the node count and the interrupt callback,
//!   so it shows a move played and not counted, or counted and not played.

use rules::{Move, Position};

use super::{
    NodeSearch, Observed, PLY, SWEPT, StagedNode, TestResult, check_refused, check_searches,
    check_variation, measured_budget, move_text, narrow_nodes,
    plays::{Played, check_charged, check_plays, plays_of, staged_plays},
    search_node_then,
    shallow::{Searched, check_full_bounds_below, narrowed},
    staged_budget, staged_nodes, tables_for,
    variation::seeded,
};
use crate::{
    History, KillerMoves, SearchProgress, TranspositionTable, play_legal_move, search_root_moves,
};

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

/// What the candidate recorded for one search of a node: its searches of
/// the node's moves and every move it played.
struct Records {
    searches: Vec<Observed>,
    played: Vec<Played>,
}

/// Searches `node` with `memory`, refusing the move asked about at
/// `refuse_at`, and returns what it found and what it recorded.
fn observe_until(
    node: &StagedNode,
    memory: &mut super::MemoryWithTable,
    refuse_at: u64,
) -> Result<(NodeSearch, Records), String> {
    let (found, records) = search_node_then(
        memory,
        &node.position,
        (node.remaining, node.window),
        refuse_at,
        |progress| {
            Ok::<_, String>(Records {
                searches: searches_of_its_moves(node, progress)?,
                played: progress.played.clone(),
            })
        },
    );
    Ok((found, records?))
}

/// Searches `node` with `memory` and returns what it found and the searches
/// it made of its moves.
fn observe(
    node: &StagedNode,
    memory: &mut super::MemoryWithTable,
) -> Result<(NodeSearch, Vec<Observed>), String> {
    let (found, records) = observe_until(node, memory, u64::MAX)?;
    Ok((found, records.searches))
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
        let next = observed
            .get(place + 1)
            .map_or(found.nodes + 1, |next| next.nodes);
        if again && next > seen.nodes + 1 {
            refusals.push(seen.nodes + 1);
        }
    }
    refusals
}

#[test]
fn an_interrupt_inside_a_second_search_leaves_no_score_and_no_entry() -> TestResult {
    // Every staged node is searched once, then again for each refusal: not
    // the sweep of three nodes `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node`
    // measures (budgets.tsv).
    let _budget = staged_budget("interrupt_inside_a_second_search")?;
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

#[test]
fn every_move_played_is_asked_about_and_counted_once() -> TestResult {
    let _budget = staged_budget("played_asked_and_counted")?;
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let (found, records) = observe_until(&node, &mut memory, u64::MAX)?;
            check_charged(&found, &records.played, None)
                .map_err(|error| format!("{} with {table}: {error}", node.name))?;
        }
    }
    for node in staged_nodes()?
        .iter()
        .filter(|node| SWEPT.contains(&node.name))
    {
        let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
        let (all, _) = observe_until(node, &mut memory, u64::MAX)?;
        for refuse_at in 1..=all.nodes {
            let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
            let (found, records) = observe_until(node, &mut memory, refuse_at)?;
            check_charged(&found, &records.played, Some(refuse_at))
                .map_err(|error| format!("{}: {error}", node.name))?;
        }
    }
    Ok(())
}

#[test]
fn each_staged_node_plays_what_the_rule_says() -> TestResult {
    let _budget = staged_budget("plays_as_the_rule_says")?;
    let (plays, _) = staged_plays()?;
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let (_, records) = observe_until(&node, &mut memory, u64::MAX)?;
            check_plays(&node, &plays_of(&plays, &node), &records.played, None)
                .map_err(|error| format!("{table}: {error}"))?;
        }
    }
    Ok(())
}

#[test]
fn the_second_search_of_a_move_the_table_answers_first_supplies_its_variation() -> TestResult {
    let _budget = staged_budget("seeded_variation")?;
    let (plays, _) = staged_plays()?;
    let (node, seed, mut memory) = seeded()?;
    let (found, records) = observe_until(&node, &mut memory, u64::MAX)?;
    check_searches(&node, &records.searches)?;
    let its: Vec<&Observed> = records
        .searches
        .iter()
        .filter(|seen| seen.text == seed.text)
        .collect();
    let [first, second] = its.as_slice() else {
        return Err(format!("{} searched {} times", seed.text, its.len()).into());
    };
    // Nothing was played between the start of the first search and the
    // start of the second: the first search played no reply, so it left no
    // variation to take.
    assert_eq!(
        first.nodes, second.nodes,
        "the first search of {} played",
        seed.text
    );
    check_plays(
        &node,
        &plays_of(&plays, &node),
        &records.played,
        Some(seed.text),
    )?;
    assert_eq!(found.score, Some(node.score));
    check_variation(&node, &found.variation)?;
    Ok(())
}

/// Every search below the root of `root` at `depth`, searched as one depth
/// of `go` is, with no table and nothing remembered.
fn searched_at(root: &Position, eligible: &[Move], depth: u8) -> Result<Vec<Searched>, String> {
    let mut killers = vec![KillerMoves::default(); usize::from(depth)];
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(0);
    let mut progress = SearchProgress::new(&[], root, &mut killers, &mut history, &mut table);
    search_root_moves(
        root,
        eligible,
        depth,
        1,
        &[],
        &mut progress,
        &mut crate::tests::before_test_node(|| false),
    )
    .map_err(|error| format!("{}: {error:?}", root.to_fen()))?;
    Ok(progress.searched.clone())
}

/// A root and the moves it is restricted to, if any.
type Root = (Position, Vec<Move>);

/// The roots of `narrow-windows.tsv`, the starting position restricted to
/// c2c3 and the promotion position restricted to a7b8 of
/// `one-eligible-move.uci`.
fn shallow_roots() -> Result<Vec<Root>, Box<dyn std::error::Error>> {
    let mut roots: Vec<Root> = Vec::new();
    for line in narrow_nodes()? {
        if roots.iter().all(|(root, _)| *root != line.root) {
            roots.push((line.root, Vec::new()));
        }
    }
    for (fen, text) in [
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "c2c3",
        ),
        ("3N4/KP6/8/1p6/8/8/8/4k3 w - - 0 1", "a7b8"),
    ] {
        let root = Position::from_fen(fen)?;
        let movement = super::legal_move(&root, text)?;
        roots.push((root, vec![movement]));
    }
    Ok(roots)
}

#[test]
fn no_bounds_one_point_apart_at_root_depths_one_and_two() -> TestResult {
    let _budget = staged_budget("shallow_depths")?;
    let mut later = 0;
    for (root, eligible) in shallow_roots()? {
        let first = searched_at(&root, &eligible, 1)?;
        assert!(
            first.iter().all(|&(ply, ..)| ply == PLY),
            "{} at depth 1 searched below ply 1",
            root.to_fen()
        );
        let second = searched_at(&root, &eligible, 2)?;
        later += check_full_bounds_below(&second)
            .map_err(|error| format!("{} at depth 2: {error}", root.to_fen()))?;
    }
    // Later moves the rule would ask about with bounds one point apart at a
    // greater depth were searched here, so the check above could fail.
    assert!(later > 0, "no later move below ply 1 at depth 2");
    Ok(())
}

#[test]
fn bounds_one_point_apart_from_root_depth_three() -> TestResult {
    let _budget = staged_budget("depth_three")?;
    let mut narrow = 0;
    for (root, eligible) in shallow_roots()? {
        narrow += narrowed(&searched_at(&root, &eligible, 3)?);
    }
    assert!(narrow > 0, "no bounds one point apart at depth 3");
    Ok(())
}

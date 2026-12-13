#![cfg(test)]
//! What the search on main plays, asks about and counts, and how it bounds
//! each search below the root at depths 1 and 2, read from the observer's
//! record. These checks hold for the search as it is and must hold for a
//! candidate unchanged: none of them needs a second search.

use std::num::NonZeroU8;

use rules::{Move, Position};

use super::{
    NodeSearch, SWEPT, StagedNode, TestResult, check_entries_below, move_text, observe_node,
    observer, shallow_roots, sound, staged_budget, staged_nodes, structure::check_structure,
    tables_for, variation::seeded,
};
use crate::{
    MoveOrderMemory, TablebaseProbing,
    tests::{MemoryWithTable, search_depth},
};

/// The charges of one observed search of a node, and the result of every
/// finished search of its moves against the move's exact score in
/// `nodes.tsv`.
pub(super) fn check_node_search(
    node: &StagedNode,
    found: &NodeSearch,
    record: &observer::Record,
) -> Result<(), String> {
    observer::check_charges(record, found.nodes, found.asked)?;
    for child in record.children(Some(0)) {
        let Some(attempt) = record.attempts.get(child) else {
            continue;
        };
        let (Some(observer::Outcome::Score(value)), observer::Reached::By(play)) =
            (attempt.outcome, attempt.reached)
        else {
            continue;
        };
        let text = record
            .plays
            .get(play)
            .map(|play| move_text(play.movement))
            .ok_or("no play")?;
        let &(_, score) = node
            .scores
            .iter()
            .find(|&&(scored, _)| scored == text)
            .ok_or_else(|| format!("{text} has no staged score"))?;
        if !sound(value, attempt.bounds, -score) {
            return Err(format!(
                "the search of {text} between {:?} gave {value}; its exact score is {}",
                attempt.bounds, -score
            ));
        }
    }
    Ok(())
}

#[test]
fn every_move_played_is_asked_about_and_counted_once() -> TestResult {
    let _budget = staged_budget("played_asked_and_counted")?;
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let (found, record) = observe_node(
                &mut memory,
                &node.position,
                (node.remaining, node.window),
                u64::MAX,
            );
            check_node_search(&node, &found, &record)
                .map_err(|error| format!("{} with {table}: {error}", node.name))?;
        }
    }
    for node in staged_nodes()?
        .iter()
        .filter(|node| SWEPT.contains(&node.name))
    {
        let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
        let (all, _) = observe_node(
            &mut memory,
            &node.position,
            (node.remaining, node.window),
            u64::MAX,
        );
        for refuse_at in 1..=all.nodes {
            let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
            let (found, record) = observe_node(
                &mut memory,
                &node.position,
                (node.remaining, node.window),
                refuse_at,
            );
            observer::check_charges(&record, found.nodes, found.asked)
                .map_err(|error| format!("{} refused at {refuse_at}: {error}", node.name))?;
            assert_eq!(found.asked, refuse_at, "{}", node.name);
        }
    }
    Ok(())
}

#[test]
fn the_seeded_search_charges_each_play_and_leaves_every_entry_true() -> TestResult {
    let _budget = staged_budget("seeded_charges")?;
    let (node, _, mut memory) = seeded()?;
    let (all, record) = observe_node(
        &mut memory,
        &node.position,
        (node.remaining, node.window),
        u64::MAX,
    );
    check_node_search(&node, &all, &record)?;
    check_entries_below(&node, &memory)?;
    for refuse_at in 1..=all.nodes {
        let (_, _, mut memory) = seeded()?;
        let (found, record) = observe_node(
            &mut memory,
            &node.position,
            (node.remaining, node.window),
            refuse_at,
        );
        observer::check_charges(&record, found.nodes, found.asked)
            .map_err(|error| format!("refused at {refuse_at}: {error}"))?;
        check_entries_below(&node, &memory)
            .map_err(|error| format!("refused at {refuse_at}: {error}"))?;
        assert_eq!(found.asked, refuse_at, "refused at {refuse_at}");
        assert_eq!(found.score, None, "refused at {refuse_at}");
        // Only the child after Nd4 was seeded. The unfinished parent has no entry.
        assert!(
            memory.table_entry(node.position.position_hash()).is_none(),
            "refused at {refuse_at}: stored an entry for the unfinished parent"
        );
    }
    Ok(())
}

/// Where a search of a root at depths 1 and 2 starts: a fresh memory with
/// no table or with 4096 empty entries for each depth, or one memory kept
/// from depth 1 to depth 2 with either, or a second `go` on a table kept
/// from a first.
#[derive(Clone, Copy, Debug)]
pub(super) enum Start {
    Fresh(usize),
    Deepened(usize),
    SecondGo,
}

pub(super) const STARTS: [Start; 5] = [
    Start::Fresh(0),
    Start::Fresh(1 << 12),
    Start::Deepened(0),
    Start::Deepened(1 << 12),
    Start::SecondGo,
];

/// A memory restricted to `eligible`, if any, with a table of `entries`.
fn memory_for(eligible: &[Move], entries: usize) -> MemoryWithTable {
    MemoryWithTable {
        order: MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), eligible),
        ..MemoryWithTable::with_table_entries(entries)
    }
}

/// Searches `root` at each depth from 1 to `deepest` from `start`, observed,
/// and returns each depth's record after checking its charges.
pub(super) fn observed_depths(
    root: &Position,
    eligible: &[Move],
    deepest: u8,
    start: Start,
) -> Result<Vec<observer::Record>, String> {
    let mut kept = match start {
        Start::Fresh(entries) | Start::Deepened(entries) => memory_for(eligible, entries),
        Start::SecondGo => {
            let mut memory = memory_for(eligible, 1 << 12);
            for depth in 1..=deepest {
                search_depth(root, depth, NonZeroU8::MIN, &mut memory, || false)
                    .ok_or("the first go did not finish")?;
            }
            memory.next_go();
            memory.order =
                MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), eligible);
            memory
        }
    };
    let mut records = Vec::new();
    for depth in 1..=deepest {
        let mut fresh;
        let memory = match start {
            Start::Fresh(entries) => {
                fresh = memory_for(eligible, entries);
                &mut fresh
            }
            Start::Deepened(_) | Start::SecondGo => &mut kept,
        };
        let (found, record) = observer::observe(root, || {
            search_depth(
                root,
                depth,
                NonZeroU8::MIN,
                memory,
                observer::asking(|| false),
            )
        });
        let found = found.ok_or_else(|| format!("depth {depth} did not finish"))?;
        observer::check_charges(
            &record,
            found.nodes,
            u64::try_from(record.asks).unwrap_or(0),
        )
        .map_err(|error| format!("depth {depth}: {error}"))?;
        records.push(record);
    }
    Ok(records)
}

#[test]
fn every_search_below_the_root_keeps_the_bounds_of_main_at_depths_one_and_two() -> TestResult {
    let _budget = staged_budget("shallow_depths_from_each_start")?;
    let mut later = 0;
    for (root, eligible) in shallow_roots()? {
        for start in STARTS {
            let records = observed_depths(&root, &eligible, 2, start)
                .map_err(|error| format!("{} from {start:?}: {error}", root.to_fen()))?;
            for (depth, record) in (1..).zip(&records) {
                let coverage = check_structure(record).map_err(|error| {
                    format!("{} at depth {depth} from {start:?}: {error}", root.to_fen())
                })?;
                assert_eq!(
                    (coverage.narrowed_at.len(), coverage.again, coverage.probed),
                    (0, 0, 0),
                    "{} at depth {depth} from {start:?}",
                    root.to_fen()
                );
                if depth == 1 {
                    assert!(
                        record.attempts.iter().all(|attempt| attempt.remaining == 0),
                        "{} at depth 1 from {start:?} searched below ply 1",
                        root.to_fen()
                    );
                }
                later += coverage.later;
            }
        }
    }
    // Later moves the rule asks about with bounds one point apart at a
    // greater depth were searched here, so the check could fail.
    assert!(later > 0, "no later move below the root at depth 2");
    Ok(())
}

#[test]
fn the_record_places_every_play_on_its_variation_from_the_root() -> TestResult {
    let root = Position::from_fen("3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1")?;
    let records = observed_depths(&root, &[], 2, Start::Fresh(1 << 12))?;
    let record = records.last().ok_or("no depth")?;
    let deepest = record.plays.iter().filter_map(|play| play.depth).max();
    // Past the horizon: the variations reach below depth 2.
    assert!(deepest > Some(2), "{deepest:?}");
    for index in 0..record.plays.len() {
        let moves = record.variation(index).ok_or("a play off the variation")?;
        let mut position = root;
        for movement in &moves {
            position = crate::play_legal_move(&position, *movement);
        }
        let play = record.plays.get(index).ok_or("no play")?;
        assert_eq!(position.position_hash(), play.hash, "play {index}");
        assert_eq!(Some(moves.len()), play.depth, "play {index}");
    }
    Ok(())
}

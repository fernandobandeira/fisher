#![cfg(test)]
//! `each_staged_score_lies_beside_bounds_one_point_apart` searches the
//! three bounds of a node one after another on one memory, so only its
//! first search sees the state it names: the later ones see the entries the
//! earlier left. Here each of the three searches of each staged node starts
//! from a state built again for it, and the state is checked before the
//! search: no table, an empty table, or the table a search of the node's
//! root to one more ply left, built by that search each time.

use std::num::NonZeroU8;

use super::{FULL_WINDOW, NarrowNode, ROOMY, TestResult, narrow_nodes, search_node, staged_budget};
use crate::{
    move_order::MoveKey,
    tests::{MemoryWithTable, game::Game},
};

/// Where a search of a staged node starts.
#[derive(Clone, Copy, Debug)]
enum State {
    NoTable,
    EmptyTable,
    KeptFromTheRoot,
}

const STATES: [State; 3] = [State::NoTable, State::EmptyTable, State::KeptFromTheRoot];

/// Each slot of a table: the remaining depth and move of its entry, if any.
type Slots = Vec<Option<(u8, Option<MoveKey>)>>;

fn slots(memory: &MemoryWithTable) -> Slots {
    memory
        .table
        .entries
        .iter()
        .map(|slot| slot.map(|entry| (entry.remaining_depth, entry.movement())))
        .collect()
}

/// Builds `state` for `line` from nothing.
fn build(state: State, line: &NarrowNode) -> Result<Game, String> {
    Ok(match state {
        State::NoTable => Game::with_table_entries(0),
        State::EmptyTable => Game::with_table_entries(ROOMY),
        State::KeptFromTheRoot => {
            let mut game = Game::with_table_entries(ROOMY);
            let depth = line.remaining + 1;
            let finished = game.deepen(&line.root, depth, NonZeroU8::MIN, || false);
            if finished.len() != usize::from(depth) {
                return Err(format!("{} did not finish depth {depth}", line.name));
            }
            game.next_go();
            game
        }
    })
}

/// What `state` holds before each search: nothing to hold, nothing held,
/// or the same slots as the first time it was built for this root.
fn check_built(
    state: State,
    memory: &MemoryWithTable,
    kept: &mut Option<(String, Slots)>,
    line: &NarrowNode,
) -> Result<(), String> {
    let found = slots(memory);
    let as_built = match state {
        State::NoTable => found.is_empty(),
        State::EmptyTable => found.len() == ROOMY && found.iter().all(Option::is_none),
        State::KeptFromTheRoot => {
            let root = line.root.to_fen();
            match kept {
                Some((fen, first)) if *fen == root => *first == found,
                _ => {
                    let held = found.iter().flatten().count();
                    *kept = Some((root, found));
                    held > 0
                }
            }
        }
    };
    if as_built {
        Ok(())
    } else {
        Err(format!(
            "{} after {}: {state:?} was not as built",
            line.name, line.root_move
        ))
    }
}

#[test]
fn each_staged_score_lies_beside_bounds_one_point_apart_from_a_state_built_for_each_search()
-> TestResult {
    let _budget = staged_budget("fresh_state")?;
    let mut kept = None;
    let mut searched = 0;
    let mut entered_with_an_entry = 0;
    for line in narrow_nodes()? {
        let score = line.score;
        let bounds = [
            ("below", (score - 1, score)),
            ("above", (score, score + 1)),
            ("full", FULL_WINDOW),
        ];
        for (direction, window) in bounds {
            for state in STATES {
                let mut game = build(state, &line)?;
                check_built(state, game.memory(), &mut kept, &line)?;
                let hash = line.node.position_hash();
                entered_with_an_entry += usize::from(game.memory().table_entry(hash).is_some());
                let found = search_node(game.memory(), &line.node, line.remaining, window).score;
                let holds = match direction {
                    "below" => found.is_some_and(|found| found >= score),
                    "above" => found.is_some_and(|found| found <= score),
                    _ => found == Some(score),
                };
                if !holds {
                    return Err(format!(
                        "{} after {} from {state:?}: score {score}, {direction} {window:?} gave \
                         {found:?}",
                        line.name, line.root_move
                    )
                    .into());
                }
                searched += 1;
            }
        }
    }
    assert_eq!(searched, 170 * 3 * 3);
    // Some searches start from an entry for the node, kept from the root;
    // the others, and every search from no table or an empty table, start
    // from none.
    assert!(
        entered_with_an_entry > 0,
        "the kept table held no staged node"
    );
    assert!(
        entered_with_an_entry < 170 * 3,
        "every search started from an entry"
    );
    Ok(())
}

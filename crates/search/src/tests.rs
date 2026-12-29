#![cfg(test)]
//! The search that `search` exports, compared with fisher's own plain
//! minimax (fisher-4yn.4, D35). Both use the evaluation private to this crate,
//! so these tests live inside it.

mod aspiration_windows;
mod captures;
mod comparison;
mod draws;
mod evaluation;
mod game;
mod halfmove_clock;

mod killer_moves;
mod move_order_memory;
pub(super) mod observer;
mod past_the_horizon;
mod plain_minimax;
mod principal_variation_search;
mod quiescence;
mod remembered_move;
mod several_variations;
mod static_exchange_evaluation;
mod syzygy;
mod table_positions;
mod transposition_table;
mod within_class;

pub(super) mod search_mode;

pub(super) mod late_move_reduction;
pub(crate) mod late_move_reduction_receiving;

pub(super) mod null_move_trial;
mod null_move_trial_repetition;
pub(super) mod null_move_window;
mod predecessor_history;
mod predicate;

#[path = "tests/support/draw_policy.rs"]
mod draw_policy;
#[path = "tests/support/draw_rules.rs"]
mod draw_rules;
#[path = "tests/support/horizon_eligibility.rs"]
mod horizon_eligibility;
#[path = "tests/support/mate_in_two.rs"]
mod mate_in_two;
#[path = "tests/support/node_budget.rs"]
mod node_budget;
#[path = "tests/support/perft.rs"]
mod perft;
#[path = "tests/support/principal_variation.rs"]
mod principal_variation;
#[path = "tests/support/probe_timeout.rs"]
mod probe_timeout;
#[path = "tests/support/table_rules.rs"]
mod table_rules;

pub(super) use probe_timeout::with_probe_timeout;

use std::num::NonZeroU8;

use rules::Position;

use crate::{FinishedResult, MoveOrderMemory, TranspositionTable, transposition_table::Entry};

pub(super) fn root_score(score: crate::Score) -> i32 {
    comparison::score_value(score)
}

#[test]
#[should_panic(expected = "generated move must be legal")]
fn playing_a_move_generated_for_the_other_side_fails() {
    let start = Position::starting();
    let Some(movement) = start.legal_moves().into_iter().next() else {
        return;
    };
    let after = crate::play_legal_move(&start, movement);
    let _after = crate::play_legal_move(&after, movement);
}

/// Pairs the two memories for tests that search successive depths.
struct MemoryWithTable {
    order: MoveOrderMemory,
    table: TranspositionTable,
}

impl Default for MemoryWithTable {
    fn default() -> Self {
        Self::with_table_entries(1 << 12)
    }
}

impl MemoryWithTable {
    fn with_table_entries(entries: usize) -> Self {
        Self {
            order: MoveOrderMemory::default(),
            table: TranspositionTable::with_entries(entries),
        }
    }

    fn table_entry(&self, hash: u64) -> Option<Entry> {
        self.table.entry(hash)
    }

    fn next_go(&mut self) {
        self.order = MoveOrderMemory::default();
        self.table.next_go();
    }
}

/// Stops a private search at the same budget as the public entry point.
fn before_test_node(
    interrupted: impl FnMut() -> bool,
) -> impl FnMut() -> Result<(), crate::DepthError> {
    let mut interrupted = node_budget::with_node_budget(interrupted);
    move || {
        (!interrupted())
            .then_some(())
            .ok_or(crate::DepthError::Interrupted)
    }
}

fn search_depth(
    position: &Position,
    depth: u8,
    requested: NonZeroU8,
    memory: &mut MemoryWithTable,
    interrupted: impl FnMut() -> bool,
) -> Option<FinishedResult> {
    crate::minimax_variations_until_interrupted(
        position,
        &[],
        depth,
        requested,
        &mut memory.order,
        &mut memory.table,
        node_budget::with_node_budget(interrupted),
    )
}

mod remembered_mates;

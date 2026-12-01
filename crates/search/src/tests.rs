#![cfg(test)]
//! The search that `search` exports, compared with fisher's own plain
//! minimax (fisher-4yn.4, D35). Both use the evaluation private to this crate,
//! so these tests live inside it.

mod captures;
mod comparison;
mod draws;
mod game;
mod killer_moves;
mod move_order_memory;
mod past_the_horizon;
mod plain_minimax;
mod remembered_move;
mod several_variations;
mod syzygy;
mod table_positions;
mod tied_root_moves;
mod transposition_table;

#[path = "tests/support/draw_policy.rs"]
mod draw_policy;
#[path = "tests/support/draw_rules.rs"]
mod draw_rules;
#[path = "tests/support/mate_in_two.rs"]
mod mate_in_two;
#[path = "tests/support/perft.rs"]
mod perft;
#[path = "tests/support/principal_variation.rs"]
mod principal_variation;
#[path = "tests/support/table_rules.rs"]
mod table_rules;

use std::num::NonZeroU8;

use rules::Position;

use crate::{FinishedResult, MoveOrderMemory, TranspositionTable, transposition_table::Entry};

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
        interrupted,
    )
}

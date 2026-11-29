#![cfg(test)]
//! The search that `search` exports, compared with fisher's own plain
//! minimax (fisher-4yn.4, D35). Both use the evaluation private to this crate,
//! so these tests live inside it.

mod captures;
mod comparison;
mod game;
mod killer_moves;
mod move_order_memory;
mod plain_minimax;
mod remembered_move;
mod several_variations;
mod table_positions;
mod tied_root_moves;
mod transposition_table;

#[path = "tests/support/mate_in_two.rs"]
mod mate_in_two;
#[path = "tests/support/perft.rs"]
mod perft;
#[path = "tests/support/principal_variation.rs"]
mod principal_variation;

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
        depth,
        requested,
        &mut memory.order,
        &mut memory.table,
        interrupted,
    )
}

/// fisher-cba.4: a table built for `n` entries holds `n`, and no more. A
/// table of 0 entries is disabled, as `minimax` uses it, and finds nothing;
/// tables of 1, 4 and 26 entries, a part cluster, one cluster and a final
/// cluster of two slots, find exactly as many of many more distinct, well
/// spread hashes as they have entries (the seam of
/// `a_table_finds_as_many_positions_as_it_has_entries`). On the head this
/// takes well under a second.
///
/// Added by the check author of fisher-cba.8 for the mutation gate, which
/// timed out on a `with_entries` that returns `Default::default()`. The
/// default table is built by `with_entries`, so that mutant recurses
/// without end, and at the opt-level this crate's tests are built with the
/// recursion becomes a loop: building any table never returns, in this test
/// and in every other one that builds a table. So the tables are built on a
/// thread of their own, given `DEADLINE`, and a failure ends the test
/// process, because a failed assertion fails only its own test and would
/// leave the others spinning. The name sorts before every other test here,
/// so libtest starts it first.
#[test]
fn a_table_built_for_n_entries_holds_n() {
    use std::{io::Write, sync::mpsc, thread, time::Duration};
    const DEADLINE: Duration = Duration::from_secs(10);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for entries in [0, 1, 4, 26] {
            let hashes = transposition_table::spread_hashes(entries * 64 + 64, 6);
            let found = transposition_table::found_after_storing(entries, &hashes);
            if found != Ok(entries) {
                let report = format!(
                    "a table built for {entries} entries found {found:?} of {} hashes",
                    hashes.len()
                );
                sender.send(Err(report)).ok();
                return;
            }
        }
        sender.send(Ok(())).ok();
    });
    let failure = match receiver.recv_timeout(DEADLINE) {
        Ok(Ok(())) => return,
        Ok(Err(report)) => report,
        Err(error) => format!("building the tables did not finish in {DEADLINE:?}: {error}"),
    };
    writeln!(
        std::io::stderr(),
        "{failure}; ending the test process, since every other test here builds tables too"
    )
    .ok();
    std::process::exit(101);
}

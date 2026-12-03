#![cfg(test)]
//! A game keeps one transposition table from one `go` to the next (D83).
//! Each `go` starts with fresh move order memory (D91) and tells the table
//! a new search started. `deepen` searches every depth from 1 onward.

use std::num::NonZeroU8;

use rules::Position;

use super::{MemoryWithTable, search_depth};
use crate::{FinishedResult, MoveOrderMemory, TranspositionTable};

/// One game's transposition table, and the move order memory of its `go`
/// in hand.
pub(super) struct Game {
    memory: MemoryWithTable,
}

impl Game {
    /// A game whose table holds `entries` entries, all empty, before its
    /// first `go`.
    pub(super) fn with_table_entries(entries: usize) -> Self {
        Self {
            memory: MemoryWithTable::with_table_entries(entries),
        }
    }

    /// A game with the table of the size `deepening` uses.
    pub(super) fn of_the_production_size() -> Self {
        Self {
            memory: MemoryWithTable {
                order: MoveOrderMemory::default(),
                table: TranspositionTable::default(),
            },
        }
    }

    /// Starts the next `go` of the game: the table keeps every entry and
    /// learns that a new `go` has started; the killer moves and the
    /// principal variation of the last `go` are forgotten (D91).
    pub(super) fn next_go(&mut self) {
        self.memory.next_go();
    }

    /// Searches `root` at every depth from 1 to `depth` with `setting`
    /// variations, as a `go depth` does, and returns every finished depth.
    /// `interrupted` is asked before each move is played; once it says yes
    /// the depth in hand is thrown away and the `go` ends.
    pub(super) fn deepen(
        &mut self,
        root: &Position,
        depth: u8,
        setting: NonZeroU8,
        mut interrupted: impl FnMut() -> bool,
    ) -> Vec<FinishedResult> {
        let mut finished = Vec::new();
        for each in 1..=depth {
            let Some(result) =
                search_depth(root, each, setting, &mut self.memory, &mut interrupted)
            else {
                break;
            };
            finished.push(result);
        }
        finished
    }

    /// What `table_positions/with_table.rs` searches one position with: the
    /// memory of the `go` in hand, and the game's table.
    pub(super) fn memory(&mut self) -> &mut MemoryWithTable {
        &mut self.memory
    }
}

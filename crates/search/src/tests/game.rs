#![cfg(test)]
//! Staged by the check author of fisher-cba.8: the one seam through which
//! the staged checks of fisher-cba.8 in `search` play a game. Nothing
//! declares this module yet. fisher-cba.8 activates it with `mod game;` in
//! `tests.rs`, together with `table_positions/for_a_game.rs`,
//! `comparison/kept_table.rs` and `transposition_table/per_go.rs`.
//!
//! A game, as these checks use the word, is what lasts from one
//! `ucinewgame` to the next: one transposition table, kept from one `go` to
//! the next (D83). Each `go` starts with a move order memory of its own,
//! with no killer moves and no principal variation (D91), and tells the
//! table that a new `go` has started, as `deepening` does at each `go`.
//!
//! Written against `search` as fisher-cba.7 leaves it, where the move order
//! memory holds the table. fisher-cba.8 may change the body of every method
//! of `Game`, its field and the names of the calls inside them, to hand the
//! search the table the game value of `deepening` holds (D86). It may not
//! change what a method does: `next_go` keeps every entry and forgets the
//! rest of the move order memory, and `deepen` searches every depth from 1,
//! as a `go` does. No expected value is taken here.

use std::num::NonZeroU8;

use rules::Position;

use crate::{FinishedResult, MoveOrderMemory, minimax_variations_until_interrupted};

/// One game's transposition table, and the move order memory of its `go`
/// in hand.
pub(super) struct Game {
    memory: MoveOrderMemory,
}

impl Game {
    /// A game whose table holds `entries` entries, all empty, before its
    /// first `go`.
    pub(super) fn with_table_entries(entries: usize) -> Self {
        Self {
            memory: MoveOrderMemory::with_table_entries(entries),
        }
    }

    /// A game with the table of the size `deepening` uses.
    pub(super) fn of_the_production_size() -> Self {
        Self {
            memory: MoveOrderMemory::default(),
        }
    }

    /// Starts the next `go` of the game: the table keeps every entry and
    /// learns that a new `go` has started; the killer moves and the
    /// principal variation of the last `go` are forgotten (D91).
    pub(super) fn next_go(&mut self) {
        self.memory.principal_variation.clear();
        self.memory.killers.clear();
        self.memory.table.next_go();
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
            let Some(result) = minimax_variations_until_interrupted(
                root,
                each,
                setting,
                &mut self.memory,
                &mut interrupted,
            ) else {
                break;
            };
            finished.push(result);
        }
        finished
    }

    /// What `table_positions/with_table.rs` searches one position with: the
    /// memory of the `go` in hand, and the game's table.
    pub(super) fn memory(&mut self) -> &mut MoveOrderMemory {
        &mut self.memory
    }
}

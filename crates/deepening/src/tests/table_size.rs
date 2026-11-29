#![cfg(test)]
//! Staged by fisher-a2q.1.1: the size set on a `Game` reaches the
//! constructor of its table unchanged (D100, D103), for fisher-a2q.1.2.
//! Nothing declares this module yet. fisher-a2q.1.2 activates it with
//! `pub(super) mod table_size;` in `tests.rs`, writes the bodies of its two
//! seams, and makes the setter of D103 call `recording_table_of` in a test
//! build, as the comment of `recording_table_of` says.
//!
//! `deepening` cannot count the entries of a table: `search` exports
//! nothing that does, and D103 adds nothing that would. Comparing searches
//! does not work either: whether two sizes search alike depends on how the
//! search uses its table, so a wrong size can search as the right one and a
//! right one can search otherwise. So this check records the size the real
//! setter passes to the constructor, and requires exactly the size that was
//! set. `transposition_table/table_size.rs` in `search` checks what the
//! constructor builds for that size. What the setter then does with the
//! table it gets back, and the constructor a non-test build calls, are
//! seen through the binary by `a_hash_of_sixty_four_mib_holds_its_memory`
//! in `fisher`. No table here asks for more than 64 MiB (D100).

use std::cell::RefCell;

use ::search::TranspositionTable;

use crate::Game;

thread_local! {
    /// Each size `recording_table_of` was asked for on this thread, in order.
    static ASKED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// The first seam: sets the size of `game` in MiB through the operation of
/// D103, and says whether the memory was had. A direct call to the setter,
/// and nothing else.
fn set_size(game: &mut Game, mib: usize) -> bool {
    // fisher-a2q.1.2 replaces this body with a call to its operation.
    game.set_table_size(mib)
}

/// The recording constructor: records `mib`, then builds the table as the
/// constructor of D103 does. In a test build of `deepening`, and only
/// there, the setter of D103 calls this function where it would call the
/// constructor, and passes it the size it passes to the constructor. Every
/// other build calls the constructor itself, for example through a private
/// function pointer:
///
/// ```text
/// #[cfg(not(test))]
/// const TABLE_OF: fn(usize) -> Result<TranspositionTable, E> = TranspositionTable::of_mib;
/// #[cfg(test)]
/// const TABLE_OF: fn(usize) -> Result<TranspositionTable, E> = tests::table_size::recording_table_of;
/// ```
///
/// The second seam is its return type and its last line: fisher-a2q.1.2
/// writes the constructor's return type and calls the constructor with
/// `mib` unchanged. The line that records stays as it is.
pub(crate) fn recording_table_of(mib: usize) -> Result<TranspositionTable, ()> {
    ASKED.with_borrow_mut(|asked| asked.push(mib));
    // fisher-a2q.1.2 replaces this line with a call to its constructor.
    TranspositionTable::of_mib(mib)
}

/// The sizes the constructor was asked for on this thread since the last
/// call, which forgets them.
fn asked() -> Vec<usize> {
    ASKED.take()
}

/// D100, D103: a size set on a `Game` reaches the constructor of its table
/// unchanged, and the setter says the memory was had. 1 MiB is the
/// minimum, 16 MiB the default, and 64 MiB the most any check asks for
/// (D100). Fails on the copy whose setter caps the size at 63 MiB, which
/// searches from the starting position to depth 8 as 64 MiB does, on one
/// that caps it at 16 or at 32, and on one that skips a size equal to the
/// one it has.
#[test]
fn a_size_set_on_a_game_reaches_its_constructor() {
    let mut game = Game::default();
    asked();
    for mib in [1, 16, 64] {
        assert!(
            set_size(&mut game, mib),
            "the memory for {mib} MiB was not had"
        );
        assert_eq!(asked(), [mib], "the constructor, for {mib} MiB");
    }
}

/// D101, D103: the setter says when the memory was not had. 2^44 MiB on a
/// 64-bit target is the first size whose bytes do not fit a `usize`: the
/// constructor fails it before it asks for any memory, as `table_size.rs`
/// in `search` checks, and the setter must say so. Fails on the copy whose
/// setter returns true whatever the constructor returns.
#[test]
fn a_size_whose_memory_is_not_had_is_said() {
    let mib = (usize::MAX >> 20) + 1;
    let mut game = Game::default();
    asked();
    assert!(!set_size(&mut game, mib), "a table of {mib} MiB was had");
    assert_eq!(asked(), [mib], "the constructor, for {mib} MiB");
}

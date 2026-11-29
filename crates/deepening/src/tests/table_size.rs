#![cfg(test)]
//! Staged by fisher-a2q.1.1: the size set on a `Game` reaches its table
//! (D100, D103), for fisher-a2q.1.2. Nothing declares this module yet.
//! fisher-a2q.1.2 activates it with `mod table_size;` in `tests.rs` and
//! writes the bodies of its three seams.
//!
//! `deepening` cannot count the entries of a table: `search` exports
//! nothing that does, and D103 adds nothing that would. So the check
//! compares searches. A `Game` whose size was set to 64 MiB must search as
//! a `Game` built around the table `search` makes for 64 MiB, which
//! `transposition_table/table_size.rs` in `search` checks. Controls show
//! that this search tells a table of 64 MiB from one of 32 and one of 16.
//! It compares fisher with fisher, and no node count is written down. No
//! table asks for more than 64 MiB (D100).

use std::{
    num::NonZeroU8,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use ::search::TranspositionTable;
use rules::Position;

use crate::{FinishedDepth, Game, Limits, SearchReport, SearchRequest};

/// A search whose node total depends on the size of the table up to
/// 64 MiB. Measured by the check author on 2026-11-29 at 8035bb8 with a
/// stand-in constructor: from the starting position, depth 8 reports
/// 777389 nodes with 16 MiB, 777372 with 32 MiB and 777371 with 64 MiB.
/// The check does not use those numbers; its controls fail if a later
/// change to the search makes two of these sizes report the same, and then
/// this search must be made deeper.
const DEPTH: u64 = 8;

/// The first seam: sets the size of `game` in MiB through the operation of
/// D103, and says whether the memory was had.
fn set_size(game: &mut Game, mib: usize) -> bool {
    // fisher-a2q.1.2 replaces this body with a call to its operation.
    game.set_table_size(mib)
}

/// The second seam: the constructor of D103, as `table_of` in `search`
/// calls it.
fn table_of(mib: usize) -> Option<TranspositionTable> {
    // fisher-a2q.1.2 replaces this body with a call to its constructor.
    TranspositionTable::of_mib(mib).ok()
}

/// The third seam: a `Game` that holds `table` and nothing else of its
/// own, as a game holds a table it has just made.
fn game_with(table: TranspositionTable) -> Game {
    // fisher-a2q.1.2 replaces this body if `Game` holds more than its table.
    Game { table }
}

/// What `go depth DEPTH` from the starting position reports, apart from
/// the time each depth took.
fn searched(game: &mut Game) -> Vec<SearchReport> {
    let request = SearchRequest {
        position: Position::starting(),
        limits: Limits {
            depth: Some(DEPTH),
            ..Limits::default()
        },
        requested_variations: NonZeroU8::MIN,
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    let mut reports = Vec::new();
    crate::search(game, request, &mut |report| {
        reports.push(match report {
            SearchReport::FinishedDepth(finished) => SearchReport::FinishedDepth(FinishedDepth {
                elapsed: Duration::ZERO,
                ..finished
            }),
            SearchReport::BestMove(movement) => SearchReport::BestMove(movement),
        });
    });
    reports
}

/// What a `Game` built around the table of `mib` MiB reports.
fn searched_on(mib: usize) -> Result<Vec<SearchReport>, String> {
    let table = table_of(mib).ok_or_else(|| format!("no table of {mib} MiB"))?;
    Ok(searched(&mut game_with(table)))
}

/// D100, D103: a size set on a `Game` reaches its table unchanged. A
/// default `Game` set to 64 MiB searches as one built around the table of
/// 64 MiB, and the controls show that tables of 16 and 32 MiB search
/// otherwise here. Fails on the copy whose setter caps the size at 16 MiB
/// before it calls a correct constructor, and on one that caps it at 32.
#[test]
fn a_size_set_on_a_game_reaches_its_table() -> Result<(), String> {
    let expected = searched_on(64)?;
    for smaller in [16, 32] {
        assert_ne!(
            searched_on(smaller)?,
            expected,
            "control: a table of {smaller} MiB searches as one of 64 MiB does; make DEPTH deeper"
        );
    }
    let mut game = Game::default();
    assert!(set_size(&mut game, 64), "the memory for 64 MiB was not had");
    assert_eq!(searched(&mut game), expected);
    Ok(())
}

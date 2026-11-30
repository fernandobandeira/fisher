#![cfg(test)]
//! Staged by the check author of fisher-cba.8: what the transposition table
//! throws out once it is kept from one `go` to the next (D83, D92). Nothing
//! declares this module yet. fisher-cba.8 activates it with `mod per_go;`
//! in `tests/transposition_table.rs`.
//!
//! Waits for: a table that learns when a new `go` starts, and compares the
//! entries of a full cluster by remaining depth and by the number of `go`s
//! since each was stored. Two functions below are the seam, each the one
//! place its call is made: `next_go`, which calls the proposed
//! `TranspositionTable::next_go`, and `store`, which calls `remember` as
//! fisher-cba.7 leaves it. fisher-cba.8 may rename those calls or change
//! their arguments, and nothing else here.
//!
//! D92 starts what is thrown out from Stockfish's rule and settles it on the
//! sample. Stockfish 19 (edb0d9db6731067ec50ce619ff372b463bc4dd5d), read by
//! the check author:
//! - `src/search.cpp` line 204: `tt.new_search()` in
//!   `Search::Worker::start_searching`, once per `go`, before iterative
//!   deepening. Verified.
//! - `src/tt.cpp` lines 268 to 275: with no entry for the position in its
//!   cluster, the entry replaced is the one with the least depth minus 8
//!   times its relative age, the number of `go`s since it was stored (counted
//!   in five bits, so it wraps after 32); on a tie, the first in the cluster.
//!   Verified.
//! - `src/tt.cpp` lines 108 to 110: an entry for the same position is
//!   overwritten when it was stored in an earlier `go`, whatever its depth.
//!   Verified.
//! - `src/tt.cpp` line 205: clearing the table at `ucinewgame` also sets the
//!   count of `go`s back to 0. Verified; not observable here.
//!
//! The weight of a `go` against a ply of remaining depth is fisher-cba.8's
//! to settle (D92). So the checks pin only what holds for any positive
//! weight: at equal remaining depth the entry stored longer ago is thrown
//! out, an entry is never kept before a current one of no greater remaining
//! depth, entries of one `go` still compare by remaining depth, and a
//! position stored again replaces its own entry of an earlier `go`. No check
//! here passes `go`s enough for a count of five bits to wrap.
//!
//! fisher-cba.8 shows them failing on four broken copies, each failing the
//! checks named here on the check author's throwaway copy of fisher-cba.7 at
//! 8ad2ee5 with a stand-in that weighs each `go` as 8 plies:
//! - the table of fisher-cba.7, which throws out the least remaining depth
//!   whatever its age, and a copy that counts the age the wrong way round:
//!   `a_current_entry_outlasts_an_earlier_go_s_entry_of_no_greater_remaining_depth`
//!   and `at_equal_remaining_depth_the_entry_stored_longest_ago_goes_first`;
//! - a copy that throws out the oldest entry whatever its remaining depth:
//!   `entries_of_one_earlier_go_still_compare_by_remaining_depth`;
//! - a copy that keeps a deeper entry of the same position from an earlier
//!   `go`: `a_position_stored_again_in_a_later_go_replaces_its_own_entry`.
//!
//! The same stand-in with a weight of 1 and of 100 plies per `go` passed
//! them all.

use super::{TestResult, TranspositionTable, moves, spread_hashes, stored};
use crate::move_order::MoveKey;

/// The one call that tells the table a new `go` has started.
fn next_go(table: &mut TranspositionTable) {
    table.next_go();
}

/// The one call that stores `hash` with `movement` at `remaining` plies, as
/// the search stores a finished position.
fn store(table: &mut TranspositionTable, hash: u64, movement: MoveKey, remaining: u8) {
    table.remember(hash, Some(movement), (0, remaining), 0, (0, (-1, 1)));
}

/// The positions of one cluster in a table of four entries, and one more
/// for the same cluster.
fn five_hashes(seed: u64) -> Result<([u64; 4], u64), String> {
    let hashes = spread_hashes(5, seed);
    let at = |index: usize| hashes.get(index).copied().ok_or("five hashes");
    Ok(([at(0)?, at(1)?, at(2)?, at(3)?], at(4)?))
}

/// Fills a table of four entries with `held`, as `(hash, remaining,
/// stored_in)`, and leaves the table in `go` number `now` (0 for the
/// first). The first `go` stores every entry, in the order of `held`, and
/// each later `go` up to an entry's `stored_in` stores it again, so the
/// entry was last stored in `go` number `stored_in` and keeps the slot the
/// first `go` gave it, whatever its age.
fn fill(held: &[(u64, u8, usize)], now: usize, movement: MoveKey) -> TranspositionTable {
    let mut table = TranspositionTable::with_entries(4);
    for go in 0..=now {
        if go > 0 {
            next_go(&mut table);
        }
        for &(hash, remaining, stored_in) in held {
            if stored_in >= go {
                store(&mut table, hash, movement, remaining);
            }
        }
    }
    table
}

/// Stockfish's rule at any weight: in a full cluster of the current `go`'s
/// entries and one entry of the `go` before, the newcomer replaces the
/// older entry whenever its remaining depth is no greater than any current
/// one's. Every remaining depth from 1 to 3 for the older entry, the
/// current ones equal to it, one deeper and two deeper, in every slot.
/// fisher-cba.8: the table of fisher-cba.7, and the copy that keeps the
/// older of two entries of equal remaining depth.
#[test]
fn a_current_entry_outlasts_an_earlier_go_s_entry_of_no_greater_remaining_depth() -> TestResult {
    let [movement, newcomer_move, ..] = moves()?;
    let (cluster, newcomer) = five_hashes(11)?;
    for older in 1..=3 {
        for older_slot in 0..4 {
            let mut current_depths = [older, older + 1, older + 2].into_iter().cycle();
            let held: Vec<(u64, u8, usize)> = cluster
                .iter()
                .enumerate()
                .map(|(slot, &hash)| {
                    if slot == older_slot {
                        (hash, older, 0)
                    } else {
                        (hash, current_depths.next().unwrap_or(older), 1)
                    }
                })
                .collect();
            let mut table = fill(&held, 1, movement);
            store(&mut table, newcomer, newcomer_move, 1);
            let case = format!("older entry of {older} plies, stored {older_slot}th of four");
            assert!(
                stored(&table, newcomer) == Some((newcomer_move, 1)),
                "{case}: the newcomer was not stored"
            );
            for &(hash, remaining, stored_in) in &held {
                let kept = stored(&table, hash) == Some((movement, remaining));
                assert_eq!(
                    kept,
                    stored_in == 1,
                    "{case}: the entry of {remaining} plies from go {stored_in}"
                );
            }
        }
    }
    Ok(())
}

/// At equal remaining depth, the entry stored more `go`s ago is thrown out
/// first. Entries from the first and the second `go` and two from the third,
/// all of two plies, in the third `go`: the first newcomer replaces the
/// entry of the first `go`, the next the entry of the second, and the two
/// of the third remain. The two older entries take every pair of slots.
/// fisher-cba.8: the table of fisher-cba.7, and the copy that counts the
/// age the wrong way round.
#[test]
fn at_equal_remaining_depth_the_entry_stored_longest_ago_goes_first() -> TestResult {
    let [movement, newcomer_move, ..] = moves()?;
    let (cluster, first) = five_hashes(12)?;
    let second = spread_hashes(6, 12).last().copied().ok_or("six hashes")?;
    for oldest in 0..4 {
        for older in (0..4).filter(|&slot| slot != oldest) {
            let held = ages(&cluster, oldest, older);
            let mut table = fill(&held, 2, movement);
            let case = format!("last stored in go 0: entry {oldest}; in go 1: entry {older}");
            store(&mut table, first, newcomer_move, 2);
            assert_eq!(
                gos_kept(&table, &held, movement),
                [1, 2, 2],
                "{case}: after the first newcomer, the gos of the entries kept"
            );
            store(&mut table, second, newcomer_move, 2);
            assert_eq!(
                gos_kept(&table, &held, movement),
                [2, 2],
                "{case}: after the second newcomer, the gos of the entries kept"
            );
            assert!(
                [first, second]
                    .iter()
                    .all(|&hash| stored(&table, hash) == Some((newcomer_move, 2))),
                "{case}: a newcomer was thrown out"
            );
        }
    }
    Ok(())
}

/// The cluster's four entries, all of two plies: the one at `oldest` last
/// stored in `go` 0, the one at `older` in `go` 1, and the others in `go` 2.
fn ages(cluster: &[u64; 4], oldest: usize, older: usize) -> Vec<(u64, u8, usize)> {
    (0..)
        .zip(cluster)
        .map(|(slot, &hash)| {
            let go = match slot {
                _ if slot == oldest => 0,
                _ if slot == older => 1,
                _ => 2,
            };
            (hash, 2, go)
        })
        .collect()
}

/// The `go`s in which the entries of `held` the table still holds as they
/// were stored were last stored, in increasing order.
fn gos_kept(
    table: &TranspositionTable,
    held: &[(u64, u8, usize)],
    movement: MoveKey,
) -> Vec<usize> {
    let mut gos: Vec<usize> = held
        .iter()
        .filter(|&&(hash, remaining, _)| stored(table, hash) == Some((movement, remaining)))
        .map(|&(_, _, go)| go)
        .collect();
    gos.sort_unstable();
    gos
}

/// Entries that are all of one earlier `go` still compare by remaining
/// depth: after one more `go`, a full cluster of remaining depths 3, 1, 2
/// and 4 loses its entry of 1 ply, as within one `go`
/// (`a_full_cluster_throws_out_its_least_remaining_depth`). fisher-cba.8:
/// the copy that throws out the oldest entry whatever its remaining depth.
#[test]
fn entries_of_one_earlier_go_still_compare_by_remaining_depth() -> TestResult {
    let [movement, newcomer_move, ..] = moves()?;
    let (cluster, newcomer) = five_hashes(13)?;
    let held: Vec<(u64, u8, usize)> = cluster
        .iter()
        .zip([3, 1, 2, 4])
        .map(|(&hash, remaining)| (hash, remaining, 0))
        .collect();
    let mut table = fill(&held, 1, movement);
    store(&mut table, newcomer, newcomer_move, 2);
    for &(hash, remaining, _) in &held {
        let kept = stored(&table, hash) == Some((movement, remaining));
        assert_eq!(kept, remaining != 1, "the entry of {remaining} plies");
    }
    assert!(stored(&table, newcomer) == Some((newcomer_move, 2)));
    Ok(())
}

/// A position stored again in a later `go` replaces its own entry of an
/// earlier `go`, also with a lesser remaining depth, and the other entries
/// stay. In Stockfish the age alone allows it (`src/tt.cpp` lines 108 to
/// 110). fisher-cba.8: a copy that keeps a deeper entry of the same position
/// from an earlier `go`.
#[test]
fn a_position_stored_again_in_a_later_go_replaces_its_own_entry() -> TestResult {
    let [movement, again, ..] = moves()?;
    let (cluster, _) = five_hashes(14)?;
    for (slot, &hash) in cluster.iter().enumerate() {
        let held: Vec<(u64, u8, usize)> = cluster
            .iter()
            .map(|&each| (each, if each == hash { 4 } else { 2 }, 0))
            .collect();
        let mut table = fill(&held, 1, movement);
        store(&mut table, hash, again, 1);
        assert!(
            stored(&table, hash) == Some((again, 1)),
            "slot {slot}: the position's entry of the earlier go was kept"
        );
        for &(other, remaining, _) in held.iter().filter(|&&(other, ..)| other != hash) {
            assert!(
                stored(&table, other) == Some((movement, remaining)),
                "slot {slot}: another position's entry changed"
            );
        }
    }
    Ok(())
}

/// D117 keeps the matching score when a store reaches the fifty-move
/// threshold. For D92 replacement, the refreshed entry belongs to this `go`.
#[test]
fn a_guarded_refresh_outlasts_an_earlier_go_s_entry() -> TestResult {
    let [original, refreshed_move, ..] = moves()?;
    let ([refreshed, older, third, fourth], newcomer) = five_hashes(18)?;
    let mut table = TranspositionTable::with_entries(4);
    next_go(&mut table);
    for (hash, depth) in [(refreshed, 2), (older, 3), (third, 4), (fourth, 5)] {
        store(&mut table, hash, original, depth);
    }

    next_go(&mut table);
    table.remember(refreshed, Some(refreshed_move), (0, 2), 98, (0, (-1, 1)));
    store(&mut table, newcomer, original, 2);

    assert!(
        stored(&table, refreshed) == Some((refreshed_move, 2)),
        "the guarded refresh must survive replacement in the same go"
    );
    assert!(
        table.entry(older).is_none(),
        "the older entry must go first"
    );
    assert!(stored(&table, newcomer) == Some((original, 2)));
    Ok(())
}

/// D93: an entry answers whatever `go` stored it. Stockfish 19 (edb0d9d)
/// `src/tt.cpp` lines 270 to 279, `TranspositionTable::probe`: an entry is
/// found by its key alone, whatever its generation, and returned at once,
/// without writing its generation.
/// An entry stored in the first `go` as the score 0 from the window (-1, 1)
/// still holds its move in each of the next three `go`s, and at its own
/// remaining depth its score ends a search with the windows (0, 1) and
/// (-1, 0), where 0 is at an edge. At another remaining depth it gives its
/// move and no score. Added by the check author after review of PR #182:
/// it rejects a copy that uses only the current `go`'s entries, and a copy
/// that keeps an earlier `go`'s move but never its score.
#[test]
fn an_entry_of_an_earlier_go_still_answers_at_its_remaining_depth() -> TestResult {
    let [movement, ..] = moves()?;
    let (cluster, _) = five_hashes(16)?;
    for &hash in &cluster {
        let mut table = TranspositionTable::with_entries(4);
        store(&mut table, hash, movement, 2);
        for go in 1..=3 {
            next_go(&mut table);
            for window in [(0, 1), (-1, 0)] {
                let (found, cutoff) = table.probe(hash, (0, 2), 0, window);
                assert!(
                    found == Some(movement),
                    "go {go}, window {window:?}: the earlier go's move is gone"
                );
                assert_eq!(cutoff, Some(0), "go {go}, window {window:?}");
            }
            let (found, cutoff) = table.probe(hash, (0, 3), 0, (0, 1));
            assert!(found == Some(movement), "go {go}: deeper, the move is gone");
            assert_eq!(cutoff, None, "go {go}: a score at another remaining depth");
        }
    }
    Ok(())
}

/// D91: `ucinewgame` empties the table. A table of 400 entries holds entries
/// in every cluster after three `go`s, and none after `clear`. Stockfish
/// 19 (edb0d9d) `src/tt.cpp` line 205 also sets the count of `go`s back to
/// 0; no check can see that, because an entry's age is only ever compared
/// with the current count, and `clear` leaves no entry to compare. Added by
/// the check author after review of PR #182: it rejects a `clear` that only
/// resets the count, and one that empties only part of the table.
#[test]
fn clearing_the_table_throws_out_every_entry_of_every_go() -> TestResult {
    let [movement, ..] = moves()?;
    let hashes = spread_hashes(400 * 4, 15);
    let mut table = TranspositionTable::with_entries(400);
    for go in 0..3 {
        if go > 0 {
            next_go(&mut table);
        }
        for (&hash, remaining) in hashes.iter().zip((1..=4).cycle()) {
            store(&mut table, hash, movement, remaining);
        }
    }
    let found = |table: &TranspositionTable| {
        hashes
            .iter()
            .filter(|&&hash| table.entry(hash).is_some())
            .count()
    };
    assert_eq!(found(&table), 400, "before clearing, every slot is full");
    table.clear();
    assert_eq!(found(&table), 0, "entries left after clearing");
    Ok(())
}

/// D91: after `clear` the table compares entries as in a first `go`. Two
/// `go`s fill one cluster and `clear` empties it; the next `go` fills it
/// with remaining depths 3, 1, 2 and 4, and a fifth position of 2 plies
/// throws out the entry of 1 ply, and only that one, as
/// `a_full_cluster_throws_out_its_least_remaining_depth` says of a first
/// `go`. Added by the check author after review of PR #182.
#[test]
fn after_clearing_a_full_cluster_throws_out_its_least_remaining_depth() -> TestResult {
    let [movement, newcomer_move, ..] = moves()?;
    let (cluster, newcomer) = five_hashes(17)?;
    let earlier: Vec<(u64, u8, usize)> = cluster.iter().map(|&hash| (hash, 4, 1)).collect();
    let mut table = fill(&earlier, 1, movement);
    table.clear();
    next_go(&mut table);
    for (&hash, remaining) in cluster.iter().zip([3, 1, 2, 4]) {
        store(&mut table, hash, movement, remaining);
    }
    store(&mut table, newcomer, newcomer_move, 2);
    for (&hash, remaining) in cluster.iter().zip([3, 1, 2, 4]) {
        let kept = stored(&table, hash) == Some((movement, remaining));
        assert_eq!(kept, remaining != 1, "the entry of {remaining} plies");
    }
    assert!(stored(&table, newcomer) == Some((newcomer_move, 2)));
    Ok(())
}

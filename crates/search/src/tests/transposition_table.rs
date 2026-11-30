#![cfg(test)]
//! The transposition table of fisher-cba.4 on its own: its size, which slots
//! a position can use, and what is thrown out (D92). The check author chose
//! every expected value from the table's size and from D92, never from what
//! the table returned. Hashes are stored straight into the table here; the
//! search's use of it is checked in `table_positions/table_entries.rs`.

use std::{mem::size_of, num::NonZeroU8};

use rules::Position;

use crate::tests::{MemoryWithTable, search_depth};
use crate::{
    move_order::MoveKey,
    transposition_table::{Entry, PRODUCTION_ENTRIES, TranspositionTable},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Stockfish's default `Hash` of 16 MiB (D92), written out here rather than
/// read from the table.
const SIXTEEN_MIB: usize = 16_777_216;

/// Four distinct moves to remember: `MoveKey` has no constructor of its own.
fn moves() -> Result<[MoveKey; 4], String> {
    let legal = Position::starting().legal_moves();
    let mut keys = legal.iter().map(MoveKey::from);
    let mut next = || keys.next().ok_or("the starting position has 20 moves");
    Ok([next()?, next()?, next()?, next()?])
}

/// Distinct, well spread 64-bit numbers, as position hashes are: the outputs
/// of splitmix64 from a fixed seed, so that any way of choosing a cluster
/// from the whole hash spreads them over every cluster.
fn spread_hashes(count: usize, seed: u64) -> Vec<u64> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut mixed = state;
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            mixed ^ (mixed >> 31)
        })
        .collect()
}

/// Stores every hash in a table of `entries` entries and counts how many
/// the table still finds.
fn found_after_storing(entries: usize, hashes: &[u64]) -> Result<usize, String> {
    let [movement, ..] = moves()?;
    let mut table = TranspositionTable::with_entries(entries);
    for &hash in hashes {
        table.remember(hash, Some(movement), (0, 1), 0, (0, (-1, 1)));
    }
    Ok(hashes
        .iter()
        .filter(|&&hash| table.entry(hash).is_some())
        .count())
}

fn same_move(entry: Option<Entry>, movement: MoveKey) -> bool {
    entry.is_some_and(|entry| entry.movement() == Some(movement))
}

fn remaining_depth(entry: Option<Entry>) -> Option<u8> {
    entry.map(|entry| entry.remaining_depth)
}

/// D92: the table is 16 MiB, and the number of entries follows from the size
/// of an entry. The production entries fit in 16 MiB, and one more slot of
/// the same size would not.
#[test]
fn the_production_table_fills_sixteen_mib() {
    let slot = size_of::<Option<Entry>>();
    assert!(
        PRODUCTION_ENTRIES * slot <= SIXTEEN_MIB,
        "{PRODUCTION_ENTRIES} slots of {slot} bytes exceed 16 MiB"
    );
    assert!(
        (PRODUCTION_ENTRIES + 1) * slot > SIXTEEN_MIB,
        "{PRODUCTION_ENTRIES} slots of {slot} bytes leave room for another in 16 MiB"
    );
}

/// The move order memory each `go` builds holds a table: after a finished
/// depth it has an entry for the root, of that depth.
#[test]
fn the_memory_of_a_go_remembers_the_root() -> TestResult {
    let root = Position::starting();
    let mut memory = MemoryWithTable::default();
    search_depth(&root, 1, NonZeroU8::MIN, &mut memory, || false)
        .ok_or("depth 1 did not finish")?;
    assert_eq!(
        remaining_depth(memory.table_entry(root.position_hash())),
        Some(1)
    );
    Ok(())
}

/// A table of four entries is one cluster. Four positions fit in it, each
/// with its own move and remaining depth.
#[test]
fn four_positions_fit_in_one_cluster() -> TestResult {
    let keys = moves()?;
    let hashes = spread_hashes(4, 1);
    let mut table = TranspositionTable::with_entries(4);
    for ((&hash, &movement), depth) in hashes.iter().zip(&keys).zip(1..) {
        table.remember(hash, Some(movement), (0, depth), 0, (0, (-1, 1)));
    }
    for ((&hash, &movement), depth) in hashes.iter().zip(&keys).zip(1..) {
        let entry = table.entry(hash);
        assert!(same_move(entry, movement), "position {depth}: another move");
        assert_eq!(remaining_depth(entry), Some(depth), "position {depth}");
    }
    Ok(())
}

/// The move and remaining depth the table holds for `hash`.
fn stored(table: &TranspositionTable, hash: u64) -> Option<(MoveKey, u8)> {
    table
        .entry(hash)
        .and_then(|entry| Some((entry.movement()?, entry.remaining_depth)))
}

/// Four distinct hashes, which a table of four entries puts in one cluster.
fn four_hashes(seed: u64) -> [u64; 4] {
    let hashes = spread_hashes(4, seed);
    [0, 1, 2, 3].map(|index| hashes.get(index).copied().unwrap_or_default())
}

/// Storing a position again replaces its own move and remaining depth, in
/// its own slot, and leaves the other entry as it was, with two slots free.
#[test]
fn storing_a_position_again_replaces_its_own_entry() -> TestResult {
    let [first, second, third, _] = moves()?;
    let [a, b, ..] = four_hashes(2);
    let mut table = TranspositionTable::with_entries(4);
    table.remember(a, Some(first), (0, 2), 0, (0, (-1, 1)));
    table.remember(b, Some(second), (0, 1), 0, (0, (-1, 1)));
    table.remember(a, Some(third), (0, 3), 0, (0, (-1, 1)));
    assert!(stored(&table, a) == Some((third, 3)));
    assert!(stored(&table, b) == Some((second, 1)));
    Ok(())
}

/// The same in a full cluster, where the position stored again is not the
/// entry of least remaining depth: its own entry is replaced, and the three
/// others stay.
#[test]
fn storing_a_position_again_in_a_full_cluster_keeps_the_others() -> TestResult {
    let [first, second, ..] = moves()?;
    let [a, b, c, d] = four_hashes(2);
    let mut table = TranspositionTable::with_entries(4);
    for (hash, depth) in [(a, 1), (b, 3), (c, 2), (d, 4)] {
        table.remember(hash, Some(first), (0, depth), 0, (0, (-1, 1)));
    }
    table.remember(b, Some(second), (0, 4), 0, (0, (-1, 1)));
    assert!(stored(&table, b) == Some((second, 4)));
    for (hash, depth) in [(a, 1), (c, 2), (d, 4)] {
        assert!(
            stored(&table, hash) == Some((first, depth)),
            "depth {depth}"
        );
    }
    Ok(())
}

/// D92: within one `go`, a new position in a full cluster replaces the entry
/// of least remaining depth, and only that one.
#[test]
fn a_full_cluster_throws_out_its_least_remaining_depth() -> TestResult {
    let [first, second, ..] = moves()?;
    let hashes = spread_hashes(5, 3);
    let mut table = TranspositionTable::with_entries(4);
    for (&hash, depth) in hashes.iter().zip([3, 1, 2, 4]) {
        table.remember(hash, Some(first), (0, depth), 0, (0, (-1, 1)));
    }
    let newcomer = hashes.get(4).copied().ok_or("five hashes")?;
    table.remember(newcomer, Some(second), (0, 2), 0, (0, (-1, 1)));

    let found: Vec<_> = hashes
        .iter()
        .map(|&hash| remaining_depth(table.entry(hash)))
        .collect();
    assert_eq!(found, [Some(3), None, Some(2), Some(4), Some(2)]);
    assert!(same_move(table.entry(newcomer), second));
    Ok(())
}

/// D92, after Stockfish: a fail low keeps the move of its own position's
/// entry, never another position's. In a full cluster a fifth position
/// that fails low, storing an upper bound with no move, takes the slot of
/// least remaining depth, so the entry thrown out held a move. The new
/// entry holds no move, and the three positions left keep their own moves
/// and remaining depths. fisher-cba.7: the copy that keeps the move of
/// whichever entry the slot held, without comparing its position hash.
#[test]
fn a_fail_low_never_takes_another_position_s_move() -> TestResult {
    let [first, second, third, fourth] = moves()?;
    let hashes = spread_hashes(5, 3);
    let mut table = TranspositionTable::with_entries(4);
    let held = [(first, 3), (second, 1), (third, 2), (fourth, 4)];
    for (&hash, &(movement, depth)) in hashes.iter().zip(&held) {
        table.remember(hash, Some(movement), (0, depth), 0, (0, (-1, 1)));
    }
    let newcomer = hashes.get(4).copied().ok_or("five hashes")?;
    table.remember(newcomer, None, (0, 2), 0, (0, (0, 1)));

    let new_entry = table.entry(newcomer).ok_or("the fail low left no entry")?;
    assert!(
        new_entry.movement().is_none(),
        "the fail low took another position's move"
    );
    let thrown_out = hashes.get(1).copied().ok_or("five hashes")?;
    assert!(
        table.entry(thrown_out).is_none(),
        "the wrong entry was thrown out"
    );
    for (&hash, &(movement, depth)) in hashes.iter().zip(&held) {
        if hash != thrown_out {
            assert!(
                stored(&table, hash) == Some((movement, depth)),
                "depth {depth}: the fail low changed another position's entry"
            );
        }
    }
    Ok(())
}

/// Many more distinct hashes than slots, spread over the whole 64-bit range:
/// every slot ends up holding one, so the table finds exactly as many as it
/// has entries. The sizes include one cluster, a cluster count that is not a
/// power of two (100), and a final cluster of two slots (26 entries, 7
/// clusters). D92 does not say how a hash chooses its cluster, so the hashes
/// are not restricted to any part of the range: a family that is would fill
/// every cluster under one valid choice and not under another.
#[test]
fn a_table_finds_as_many_positions_as_it_has_entries() -> TestResult {
    for entries in [4, 26, 400, 1 << 12] {
        let hashes = spread_hashes(entries * 64, 4);
        assert_eq!(
            found_after_storing(entries, &hashes)?,
            entries,
            "{entries} entries"
        );
    }
    Ok(())
}

/// fisher-cba.4: a table built for `n` entries holds `n`, and no more. A
/// table of 0 entries is disabled, as `minimax` uses it, and finds nothing;
/// tables of 1, 4 and 26 entries, a part cluster, one cluster and a final
/// cluster of two slots, find exactly as many of many more distinct, well
/// spread hashes as they have entries. Added by the check author of
/// fisher-cba.8 for the mutation gate: it rejects a `with_entries` that
/// returns the production table, and one that builds `n + 4` entries.
#[test]
fn a_table_built_for_n_entries_holds_n() -> TestResult {
    for entries in [0, 1, 4, 26] {
        let hashes = spread_hashes(entries * 64 + 64, 6);
        assert_eq!(
            found_after_storing(entries, &hashes)?,
            entries,
            "a table built for {entries} entries, of {} hashes",
            hashes.len()
        );
    }
    Ok(())
}

/// Eight entries are two clusters. Four hashes even in both their lowest and
/// highest bit, and four odd in both, reach different clusters whether the
/// cluster comes from the hash's remainder or from its high bits, so all
/// eight are found.
#[test]
fn eight_positions_fill_both_clusters_of_eight_entries() -> TestResult {
    let hashes: Vec<_> = spread_hashes(8, 5)
        .into_iter()
        .zip([false, true].into_iter().cycle())
        .map(|(hash, odd)| {
            let even = hash & !(1 << 63 | 1);
            if odd { even | 1 << 63 | 1 } else { even }
        })
        .collect();
    assert_eq!(found_after_storing(8, &hashes)?, 8);
    Ok(())
}

mod per_go;

/// D117: reaching the hundredth ply disables a score in either direction,
/// even when the two positions have the same hash. The move can still order
/// the search.
#[test]
fn the_fifty_move_rule_limits_table_scores_but_keeps_move_hints() -> TestResult {
    let [movement, ..] = moves()?;
    let hash = 17;
    let depth = (1, 2);
    let window = (0, 1);
    let mut table = TranspositionTable::with_entries(1);

    table.remember(hash, Some(movement), depth, 97, (1, window));
    assert!(
        table.probe(hash, depth, 97, window) == (Some(movement), Some(1)),
        "a score just below the threshold is available"
    );
    assert!(
        table.probe(hash, depth, 98, window) == (Some(movement), None),
        "a probe at the threshold gives only a move hint"
    );
    assert!(
        table.probe(hash, depth, u64::MAX, window) == (Some(movement), None),
        "the largest halfmove clock gives only a move hint"
    );

    table.clear();
    table.remember(hash, Some(movement), depth, 98, (0, window));
    assert!(
        table.probe(hash, depth, 97, window) == (Some(movement), None),
        "a score found at the threshold is not stored"
    );
    Ok(())
}

#[test]
fn a_move_hint_without_a_score_keeps_the_matching_score_at_its_original_depth() -> TestResult {
    let [first, latest, ..] = moves()?;
    let hash = 17;
    let window = (0, 1);
    let mut table = TranspositionTable::with_entries(1);

    table.remember(hash, Some(first), (1, 2), 97, (1, window));
    table.remember(hash, Some(latest), (1, 3), 97, (0, window));

    assert_eq!(table.probe(hash, (1, 2), 97, window).1, Some(1));
    assert!(table.probe(hash, (1, 2), 98, window) == (Some(latest), None));
    assert!(table.probe(hash, (1, 3), 96, window) == (Some(latest), None));
    Ok(())
}

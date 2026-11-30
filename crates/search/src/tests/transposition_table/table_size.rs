#![cfg(test)]
//! Staged by fisher-a2q.1.1: the size of a table built for a Hash value, for
//! fisher-a2q.1.2 (D100, D101, D103). Nothing declares this module yet.
//! fisher-a2q.1.2 activates it with `pub(super) mod table_size;` in
//! `transposition_table.rs`, writes the body of the seam `table_of`, makes
//! the field that holds the entries of `TranspositionTable` visible to the
//! crate (`pub(super)`), and removes `the_production_table_fills_sixteen_mib`
//! from that file: that check pins 699,050 entries for 16 MiB, a last
//! cluster of two slots, and `the_default_table_is_a_table_of_sixteen_mib`
//! here replaces it.
//!
//! The rule of the parent ticket: a table of N MiB holds N × 2^20 bytes
//! divided by the size of an entry, rounded down to whole clusters, and
//! never more than was asked. Stockfish 19 rounds the same way, to whole
//! clusters of its own size (`sf_19`, edb0d9d, src/tt.cpp lines 184 and 185:
//! `clusterCount = mbSize * 1024 * 1024 / sizeof(Cluster)`).
//!
//! The arithmetic below assumes an entry of 24 bytes, its size at cce5740
//! (`size_of::<Option<Entry>>()`, read by the check author on 2026-11-29),
//! and four entries to a cluster. If either changes, redo the arithmetic
//! beside each size; the general check holds whatever they are.
//!
//! No table here asks for more than 64 MiB (D100). The sizes that must fail are
//! sizes whose bytes do not fit a `usize`: a constructor that checks its
//! arithmetic fails them before it asks for any memory, and one that does
//! not either panics on overflow or builds a table of the wrapped size,
//! which these checks reject. A size that fits but that the operating
//! system refuses cannot be checked without asking for it; the checks of
//! `uci` script that case instead.

use std::mem::{size_of, size_of_val};

use super::{Entry, TranspositionTable, moves};

type TestResult = Result<(), String>;

/// The one seam: the constructor of D103, which fisher-a2q.1.2 names and may
/// make return a `Result`: a table of `mib` MiB, empty, or `None` when its
/// memory cannot be had. It must not panic for any `mib`. If the
/// constructor takes a type narrower than `usize`, it cannot be asked for a
/// size whose bytes overflow, and the owner must agree before
/// `a_size_whose_bytes_do_not_fit_fails` is dropped.
pub(in crate::tests) fn table_of(mib: usize) -> Option<TranspositionTable> {
    // fisher-a2q.1.2 replaces this body with a call to its constructor.
    TranspositionTable::of_mib(mib).ok()
}

/// The bytes an allocation of entries holds, counted from the allocation
/// itself: its capacity, whether the table reaches every slot in it or not,
/// and never its length when the two can differ. Each type that can hold
/// the entries has its own measurement here, so a table that holds its
/// entries in another type does not compile until this file measures that
/// type too. That is a change to a check, which the owner reads: for a
/// `Vec<T>`, `capacity() * size_of::<T>()`; for several allocations, the
/// sum of theirs.
trait Reserved {
    fn reserved_bytes(&self) -> usize;
}

impl<T> Reserved for Box<[T]> {
    /// A boxed slice has no spare capacity: its allocation is exactly its
    /// slots.
    fn reserved_bytes(&self) -> usize {
        size_of_val::<[T]>(self)
    }
}

/// The bytes `table` has reserved for its entries. The call names the
/// trait, so the field's own type must implement `Reserved`: a type that
/// only dereferences to one that does, and may own another allocation,
/// does not compile, where a method call would measure through the
/// dereference and miss that allocation.
fn reserved_bytes(table: &TranspositionTable) -> usize {
    Reserved::reserved_bytes(&table.entries)
}

/// How many positions a table holds, seen from outside it: store far more
/// distinct, well spread hashes than it could hold, sixteen for every slot
/// the size could give, and count how many it still finds, as
/// `found_after_storing` does. A table that has the slots but cannot reach
/// them all holds fewer. The hashes are made again to count them, never
/// kept: at 64 MiB, 67,108,864 / 24 = 2,796,202 slots, so 44,739,232
/// hashes of 8 bytes, 357,913,856 bytes, more than five times the table.
fn held(table: &mut TranspositionTable, mib: usize) -> Result<usize, String> {
    let [movement, ..] = moves()?;
    let count = mib * MIB / size_of::<Option<Entry>>() * 16;
    for hash in spread(count, 7) {
        table.remember(hash, Some(movement), (0, 1), 0, (0, (-1, 1)));
    }
    Ok(spread(count, 7)
        .filter(|&hash| table.entry(hash).is_some())
        .count())
}

/// The hashes of `spread_hashes` in `transposition_table.rs`, the outputs
/// of splitmix64 from `seed`, made one at a time.
fn spread(count: usize, seed: u64) -> impl Iterator<Item = u64> {
    let mut state = seed;
    (0..count).map(move |_| {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    })
}

/// The entries a table of `mib` MiB holds, or `None` without a table.
fn entries(mib: usize) -> Result<Option<usize>, String> {
    table_of(mib)
        .map(|mut table| held(&mut table, mib))
        .transpose()
}

const ENTRY_BYTES: usize = 24;
const ENTRIES_PER_CLUSTER: usize = 4;
const MIB: usize = 1 << 20;

/// The sizes checked, with the entries each must hold, worked out by hand:
///
/// - 1 MiB = 1,048,576 bytes. 1,048,576 / 24 = 43,690 rest 16. 43,690 / 4 =
///   10,922 rest 2, so 10,922 clusters: 43,688 entries, 1,048,512 bytes.
/// - 2 MiB = 2,097,152 bytes. / 24 = 87,381 rest 8. / 4 = 21,845 rest 1, so
///   21,845 clusters: 87,380 entries, 2,097,120 bytes.
/// - 3 MiB = 3,145,728 bytes. / 24 = 131,072 exactly. / 4 = 32,768 exactly:
///   131,072 entries, 3,145,728 bytes, the whole size and no more.
/// - 16 MiB = 16,777,216 bytes. / 24 = 699,050 rest 16. / 4 = 174,762 rest
///   2, so 174,762 clusters: 699,048 entries, 16,777,152 bytes.
const SIZES: [(usize, usize); 4] = [(1, 43_688), (2, 87_380), (3, 131_072), (16, 699_048)];

/// The bytes the allocation of each size holds, worked out by hand: whole
/// clusters of 4 entries of 24 bytes, 96 bytes to a cluster.
///
/// - 1, 2, 3 and 16 MiB: the bytes worked out beside `SIZES`.
/// - 64 MiB = 64 × 1,048,576 = 67,108,864 bytes. 67,108,864 / 96 = 699,050
///   rest 64, so 699,050 whole clusters: 699,050 × 96 = 67,108,800 bytes,
///   2,796,200 entries. The 64 bytes left are less than a cluster.
const RESERVED: [(usize, usize); 5] = [
    (1, 1_048_512),
    (2, 2_097_120),
    (3, 3_145_728),
    (16, 16_777_152),
    (64, 67_108_800),
];

/// D100 and the rule of fisher-a2q.1: every entry of the table of 64 MiB,
/// the most any check asks for, can hold a position: 2,796,200 entries,
/// worked out beside `RESERVED`. `a_table_of_n_mib_reserves_its_whole_clusters`
/// shows the allocation; this shows the table reaches all of it. Fails on
/// the copy that allocates all 67,108,800 bytes but picks its clusters only
/// among the first 174,762, the clusters of 16 MiB: it holds 699,048.
#[test]
fn a_table_of_sixty_four_mib_holds_every_entry() -> TestResult {
    assert_eq!(entries(64)?, Some(2_796_200), "a table of 64 MiB");
    Ok(())
}

/// The rule of fisher-a2q.1 and D100: a table of N MiB reserves no more
/// than N × 2^20 bytes for its entries, counted from the allocation, not
/// from the entries it reaches. Fails on the copy that reserves one cluster
/// more than it reaches, which at 3 MiB still reaches exactly the 131,072
/// entries of `SIZES`, and on the copy that reserves the next power of two
/// of clusters.
#[test]
fn a_table_of_n_mib_reserves_no_more_than_n_mib() {
    for mib in SIZES.map(|(mib, _)| mib).into_iter().chain([5]) {
        let reserved = table_of(mib).map(|table| reserved_bytes(&table));
        assert!(
            reserved.is_some_and(|bytes| bytes <= mib * MIB),
            "a table of {mib} MiB reserved {reserved:?} bytes"
        );
    }
    let reserved = reserved_bytes(&TranspositionTable::default());
    assert!(
        reserved <= 16 * MIB,
        "the default table reserved {reserved} bytes"
    );
}

/// D100 and the rule of fisher-a2q.1: the allocation behind a table of
/// N MiB holds exactly the whole clusters worked out in `RESERVED`, 699,050
/// of them for 64 MiB, the most any check asks for (D100). Measured from
/// the allocation by `Reserved`, which this file owns. Fails on the copy
/// whose constructor caps the size at 48 MiB (50,331,648 bytes for
/// 64 MiB), on the copy that holds its entries in a `Vec` with one cluster
/// more reserved than its length (1,048,608 bytes at 1 MiB, 32 over), and
/// on a measurement that returns zero or a number it computed.
#[test]
fn a_table_of_n_mib_reserves_its_whole_clusters() {
    for (mib, expected) in RESERVED {
        assert_eq!(
            table_of(mib).map(|table| reserved_bytes(&table)),
            Some(expected),
            "the bytes reserved for a table of {mib} MiB"
        );
    }
}

/// `Reserved` counts the slots of a boxed slice, whatever their type: the
/// measurement itself, apart from any table.
#[test]
fn a_boxed_slice_reserves_its_slots() {
    let slots: Box<[Option<Entry>]> = vec![None; 3].into_boxed_slice();
    assert_eq!(slots.reserved_bytes(), 3 * ENTRY_BYTES);
    let bytes: Box<[u8]> = vec![0; 5].into_boxed_slice();
    assert_eq!(bytes.reserved_bytes(), 5);
}

/// The premise of the arithmetic in `SIZES` and `RESERVED`.
#[test]
fn an_entry_is_still_24_bytes() {
    assert_eq!(
        size_of::<Option<Entry>>(),
        ENTRY_BYTES,
        "the size of an entry changed: redo the arithmetic beside SIZES and RESERVED"
    );
}

/// D100 and the rule of fisher-a2q.1: each size holds the entries written
/// out in `SIZES`, counted from outside the table. Fails on the copy that
/// rounds to entries instead of whole clusters (43,690 at 1 MiB), on one
/// that rounds up (43,692), and on one that reads a megabyte as 10^6 bytes
/// (41,664).
#[test]
fn a_table_of_n_mib_holds_the_entries_worked_out_by_hand() -> TestResult {
    for (mib, expected) in SIZES {
        assert_eq!(entries(mib)?, Some(expected), "a table of {mib} MiB");
    }
    Ok(())
}

/// The same rule, whatever the size of an entry: whole clusters, no more
/// bytes than were asked, and not a whole cluster less than fits.
#[test]
fn a_table_of_n_mib_is_whole_clusters_within_its_size() -> TestResult {
    let entry = size_of::<Option<Entry>>();
    let cluster = entry * ENTRIES_PER_CLUSTER;
    for mib in [1, 5] {
        assert_eq!(
            entries(mib)?,
            Some(mib * MIB / cluster * ENTRIES_PER_CLUSTER),
            "a table of {mib} MiB with entries of {entry} bytes"
        );
    }
    Ok(())
}

/// D100: the default of Hash is 16 MiB, and the size is held in one place,
/// so the table `deepening` builds by default is the table of 16 MiB.
/// Replaces `the_production_table_fills_sixteen_mib`, and fails on today's
/// default of 699,050 entries. Measured by the check
/// author on 2026-11-29 at cce5740: the default table of 699,048 entries
/// instead of 699,050 leaves the bench signature at 240735, so this
/// rounding does not change how fisher searches at the default.
#[test]
fn the_default_table_is_a_table_of_sixteen_mib() -> TestResult {
    let mut table = TranspositionTable::default();
    assert_eq!(held(&mut table, 16)?, 699_048);
    Ok(())
}

/// D101: memory that cannot be had is said, not assumed. A size whose bytes
/// do not fit a `usize` fails without a table: the first such size, 2^44
/// MiB on a 64-bit target, whose bytes are exactly 2^64, and the largest.
/// Neither asks the operating system for memory: a constructor that checks
/// its arithmetic fails before it allocates. Fails on the copy that shifts
/// the size into bytes without checking (2^44 MiB wraps to a table of 0
/// entries), and on the copy that multiplies without checking, which
/// panics.
#[test]
fn a_size_whose_bytes_do_not_fit_fails() {
    for mib in [(usize::MAX >> 20) + 1, usize::MAX] {
        assert!(table_of(mib).is_none(), "a table of {mib} MiB was built");
    }
}

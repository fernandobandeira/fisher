#![cfg(test)]
//! Staged by fisher-a2q.1.1: the size of a table built for a Hash value, for
//! fisher-a2q.1.2 (D100, D101, D103). Nothing declares this module yet.
//! fisher-a2q.1.2 activates it with `mod table_size;` in
//! `transposition_table.rs`, writes the bodies of the seams `table_of` and
//! `reserved_bytes`, and removes `the_production_table_fills_sixteen_mib` from that file: that
//! check pins 699,050 entries for 16 MiB, a last cluster of two slots, and
//! `the_default_table_is_a_table_of_sixteen_mib` here replaces it.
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
//! No table here asks for more than 16 MiB. The sizes that must fail are
//! sizes whose bytes do not fit a `usize`: a constructor that checks its
//! arithmetic fails them before it asks for any memory, and one that does
//! not either panics on overflow or builds a table of the wrapped size,
//! which these checks reject. A size that fits but that the operating
//! system refuses cannot be checked without asking for it; the checks of
//! `uci` script that case instead.

use std::mem::size_of;

use super::{Entry, TranspositionTable, moves, spread_hashes};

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

/// The second seam: the bytes `table` has reserved for its entries, which
/// fisher-a2q.1.2 measures from the allocation itself, whether the table
/// reaches every slot in it or not. For entries held in a `Box<[T]>`, the
/// size of the slice, as the body below says; for a `Vec<T>`, its capacity
/// times the size of `T`; for several allocations, their sum.
pub(in crate::tests) fn reserved_bytes(table: &TranspositionTable) -> usize {
    // fisher-a2q.1.2 replaces this body if the entries are held another way.
    std::mem::size_of_val(&*table.entries)
}

/// How many positions a table holds, seen from outside it: store far more
/// distinct, well spread hashes than it could hold, sixteen for every slot
/// the size could give, and count how many it still finds, as
/// `found_after_storing` does. A table that has the slots but cannot reach
/// them all holds fewer.
fn held(table: &mut TranspositionTable, mib: usize) -> Result<usize, String> {
    let [movement, ..] = moves()?;
    let hashes = spread_hashes(mib * MIB / size_of::<Option<Entry>>() * 16, 7);
    for &hash in &hashes {
        table.remember(hash, Some(movement), (0, 1), (0, (-1, 1)));
    }
    Ok(hashes
        .iter()
        .filter(|&&hash| table.entry(hash).is_some())
        .count())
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

/// The premise of the arithmetic in `SIZES`.
#[test]
fn an_entry_is_still_24_bytes() {
    assert_eq!(
        size_of::<Option<Entry>>(),
        ENTRY_BYTES,
        "the size of an entry changed: redo the arithmetic beside SIZES"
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

use std::mem::size_of;

use crate::{CHECKMATE, draws::FIFTY_MOVE_PLIES, move_order::MoveKey};

const MIB: usize = 1 << 20;
const ENTRIES_PER_CLUSTER: usize = 4;
const CLUSTER_BYTES: usize = size_of::<[Option<Entry>; ENTRIES_PER_CLUSTER]>();
const DEFAULT_BYTES: usize = 16 * MIB;
const DEFAULT_CLUSTERS: usize = DEFAULT_BYTES / CLUSTER_BYTES;
const GENERATION_MASK: u8 = 31;
const AGE_WEIGHT: i32 = 8;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    hash: u64,
    movement: Option<MoveKey>,
    pub(super) remaining_depth: u8,
    score: Option<StoredScore>,
    generation: u8,
}

impl Entry {
    fn replacement_value(self, generation: u8) -> i32 {
        let age = generation.wrapping_sub(self.generation) & GENERATION_MASK;
        i32::from(self.remaining_depth) - AGE_WEIGHT * i32::from(age)
    }

    pub(super) fn movement(self) -> Option<MoveKey> {
        self.movement
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Upper,
    Lower,
    Exact,
}

#[derive(Clone, Copy)]
struct StoredScore {
    value: i32,
    bound: Bound,
}

impl StoredScore {
    fn from_search(value: i32, (alpha, beta): (i32, i32), ply: u8) -> Self {
        let bound = if value <= alpha {
            Bound::Upper
        } else if value >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        Self {
            value: Self::shift_mate(value, i32::from(ply)),
            bound,
        }
    }

    fn cutoff_at(self, ply: u8, (alpha, beta): (i32, i32)) -> Option<i32> {
        let value = Self::shift_mate(self.value, -i32::from(ply));
        match self.bound {
            Bound::Upper => (value <= alpha).then_some(value),
            Bound::Lower => (value >= beta).then_some(value),
            Bound::Exact => (value <= alpha || value >= beta).then_some(value),
        }
    }

    fn shift_mate(value: i32, plies: i32) -> i32 {
        if value.abs() >= CHECKMATE - i32::from(u8::MAX) {
            value + value.signum() * plies
        } else {
            value
        }
    }
}

/// The entries remembered across searches of a game.
pub struct TranspositionTable {
    pub(super) entries: Box<[Option<Entry>]>,
    generation: u8,
}

fn empty_entries(entries: usize) -> Vec<Option<Entry>> {
    vec![None; entries]
}

impl Default for TranspositionTable {
    #[expect(
        clippy::expect_used,
        reason = "Default requires a table and its whole clusters fit within the fixed size"
    )]
    fn default() -> Self {
        Self::with_slots_within_bytes(DEFAULT_CLUSTERS * ENTRIES_PER_CLUSTER, DEFAULT_BYTES)
            .expect("the default transposition table fits and can be allocated")
    }
}

impl TranspositionTable {
    /// Creates an empty table of whole clusters within the size in MiB.
    /// Returns `None` if the entries cannot fit within the size or the allocation is refused.
    #[must_use]
    pub fn of_mib(mib: usize) -> Option<Self> {
        let bytes = mib.checked_mul(MIB)?;
        let clusters = bytes / CLUSTER_BYTES;
        let slots = clusters * ENTRIES_PER_CLUSTER;
        Self::with_slots_within_bytes(slots, bytes)
    }

    pub(super) fn with_slots_within_bytes(slots: usize, bytes: usize) -> Option<Self> {
        if slots > bytes / size_of::<Option<Entry>>() {
            return None;
        }
        let mut entries = Vec::new();
        entries.try_reserve_exact(slots).ok()?;
        entries.resize(slots, None);
        Some(Self {
            entries: entries.into_boxed_slice(),
            generation: 0,
        })
    }

    /// Discards all entries and resets their generation.
    pub fn clear(&mut self) {
        self.entries.fill(None);
        self.generation = 0;
    }

    /// Advances the generation once at the start of a go.
    pub fn next_go(&mut self) {
        self.generation = (self.generation + 1) & GENERATION_MASK;
    }

    pub(super) fn with_entries(entries: usize) -> Self {
        Self {
            entries: empty_entries(entries).into_boxed_slice(),
            generation: 0,
        }
    }

    pub(super) fn entry(&self, hash: u64) -> Option<Entry> {
        self.cluster(hash)
            .iter()
            .flatten()
            .find(|entry| entry.hash == hash)
            .copied()
    }

    pub(super) fn probe(
        &self,
        hash: u64,
        (ply, remaining_depth): (u8, u8),
        halfmove_clock: u64,
        window: (i32, i32),
    ) -> (Option<MoveKey>, Option<i32>) {
        let Some(entry) = self.entry(hash) else {
            return (None, None);
        };
        let cutoff = if entry.remaining_depth == remaining_depth
            && score_can_be_reused(halfmove_clock, remaining_depth)
        {
            entry.score.and_then(|score| score.cutoff_at(ply, window))
        } else {
            None
        };
        (entry.movement(), cutoff)
    }

    pub(super) fn remember(
        &mut self,
        hash: u64,
        movement: Option<MoveKey>,
        (ply, remaining_depth): (u8, u8),
        halfmove_clock: u64,
        (score, window): (i32, (i32, i32)),
    ) {
        let generation = self.generation;
        let slot = self
            .cluster_mut(hash)
            .iter_mut()
            .min_by_key(|slot| match slot {
                Some(entry) if entry.hash == hash => (0, 0),
                None => (1, 0),
                Some(entry) => (2, entry.replacement_value(generation)),
            });
        if let Some(slot) = slot {
            let matching = slot.filter(|entry| entry.hash == hash);
            // A fail-low proves an upper bound and leaves any matching move in place.
            let movement = movement.or_else(|| matching.and_then(Entry::movement));
            let can_store_score = score_can_be_reused(halfmove_clock, remaining_depth);
            if !can_store_score
                && let Some(entry) = matching
                && entry.score.is_some()
            {
                // The retained score still belongs to its original remaining depth.
                *slot = Some(Entry {
                    movement,
                    generation,
                    ..entry
                });
                return;
            }
            *slot = Some(Entry {
                hash,
                movement,
                remaining_depth,
                score: can_store_score.then(|| StoredScore::from_search(score, window, ply)),
                generation,
            });
        }
    }

    fn cluster_start(&self, hash: u64) -> usize {
        // With no entries, the table is disabled and the selected slice is empty.
        let clusters = self.entries.len().div_ceil(ENTRIES_PER_CLUSTER).max(1);
        // Widen the count before taking the remainder. The result is smaller
        // than the original count, so it fits back into a usize on every target.
        let mut count_bytes = [0; size_of::<u64>()];
        count_bytes
            .split_at_mut(size_of::<usize>())
            .0
            .copy_from_slice(&clusters.to_le_bytes());
        let index = hash % u64::from_le_bytes(count_bytes);
        let mut index_bytes = [0; size_of::<usize>()];
        index_bytes.copy_from_slice(index.to_le_bytes().split_at(size_of::<usize>()).0);
        usize::from_le_bytes(index_bytes) * ENTRIES_PER_CLUSTER
    }

    fn cluster(&self, hash: u64) -> &[Option<Entry>] {
        let start = self.cluster_start(hash);
        let tail = self.entries.split_at(start).1;
        tail.split_at(tail.len().min(ENTRIES_PER_CLUSTER)).0
    }

    fn cluster_mut(&mut self, hash: u64) -> &mut [Option<Entry>] {
        let start = self.cluster_start(hash);
        let tail = self.entries.split_at_mut(start).1;
        tail.split_at_mut(tail.len().min(ENTRIES_PER_CLUSTER)).0
    }
}

// The hash omits the halfmove clock. Keep a move hint even when the depth
// can reach the fifty-move rule.
fn score_can_be_reused(halfmove_clock: u64, remaining_depth: u8) -> bool {
    halfmove_clock.saturating_add(u64::from(remaining_depth)) < FIFTY_MOVE_PLIES
}

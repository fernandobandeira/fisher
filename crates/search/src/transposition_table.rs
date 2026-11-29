use std::{mem::size_of, num::NonZeroU64};

use crate::{CHECKMATE, move_order::MoveKey};

const TABLE_BYTES: usize = 16 * 1024 * 1024;
const ENTRIES_PER_CLUSTER: usize = 4;
pub(super) const PRODUCTION_ENTRIES: usize = TABLE_BYTES / size_of::<Option<Entry>>();
const GENERATION_MASK: u8 = 31;
const AGE_WEIGHT: i32 = 8;

type Slot = [u64; 2];

// Keep the original 24-byte capacity unit on targets where u64 aligns to four.
#[repr(align(8))]
#[derive(Clone, Copy)]
pub(super) struct Entry {
    hash: u64,
    payload: NonZeroU64,
    pub(super) remaining_depth: u8,
}

impl Entry {
    fn from_slot([hash, payload]: Slot) -> Option<Self> {
        let [.., remaining_depth, _] = payload.to_le_bytes();
        Some(Self {
            hash,
            payload: NonZeroU64::new(payload)?,
            remaining_depth,
        })
    }

    fn replacement_value(self, generation: u8) -> i32 {
        let [.., flags] = self.payload.get().to_le_bytes();
        let age = generation.wrapping_sub(flags) & GENERATION_MASK;
        i32::from(self.remaining_depth) - AGE_WEIGHT * i32::from(age)
    }

    pub(super) fn movement(self) -> Option<MoveKey> {
        let [_, _, _, _, low, high, ..] = self.payload.get().to_le_bytes();
        MoveKey::from_table_code(u16::from_le_bytes([low, high]))
    }

    fn score(self) -> StoredScore {
        let [a, b, c, d, _, _, _, flags] = self.payload.get().to_le_bytes();
        let bound = match flags >> 5 {
            1 => Bound::Upper,
            2 => Bound::Lower,
            _ => Bound::Exact,
        };
        StoredScore {
            value: i32::from_le_bytes([a, b, c, d]),
            bound,
        }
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
    entries: Vec<Slot>,
    generation: u8,
}

fn empty_entries(entries: usize) -> Vec<Slot> {
    vec![[0; 2]; entries]
}

// A slot holds the full position hash and a payload. The bound has a
// nonzero code, so a zero payload always means the slot is empty.
fn pack(score: StoredScore, movement: u16, remaining_depth: u8, generation: u8) -> u64 {
    let [a, b, c, d] = score.value.to_le_bytes();
    let [low, high] = movement.to_le_bytes();
    let bound = match score.bound {
        Bound::Upper => 1,
        Bound::Lower => 2,
        Bound::Exact => 3,
    };
    u64::from_le_bytes([
        a,
        b,
        c,
        d,
        low,
        high,
        remaining_depth,
        (bound << 5) + generation,
    ])
}

impl Default for TranspositionTable {
    fn default() -> Self {
        Self {
            entries: empty_entries(PRODUCTION_ENTRIES),
            generation: 0,
        }
    }
}

impl TranspositionTable {
    /// Discards all entries and resets their generation.
    pub fn clear(&mut self) {
        self.entries = empty_entries(self.entries.len());
        self.generation = 0;
    }

    /// Advances the generation once at the start of a go.
    pub fn next_go(&mut self) {
        self.generation = (self.generation + 1) & GENERATION_MASK;
    }

    pub(super) fn with_entries(entries: usize) -> Self {
        Self {
            entries: empty_entries(entries),
            generation: 0,
        }
    }

    pub(super) fn entry(&self, hash: u64) -> Option<Entry> {
        self.cluster(hash)
            .iter()
            .copied()
            .filter_map(Entry::from_slot)
            .find(|entry| entry.hash == hash)
    }

    pub(super) fn probe(
        &self,
        hash: u64,
        (ply, remaining_depth): (u8, u8),
        window: (i32, i32),
    ) -> (Option<MoveKey>, Option<i32>) {
        let Some(entry) = self.entry(hash) else {
            return (None, None);
        };
        let cutoff = if entry.remaining_depth == remaining_depth {
            entry.score().cutoff_at(ply, window)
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
        (score, window): (i32, (i32, i32)),
    ) {
        let generation = self.generation;
        let slot =
            self.cluster_mut(hash)
                .iter_mut()
                .min_by_key(|slot| match Entry::from_slot(**slot) {
                    Some(entry) if entry.hash == hash => (0, 0),
                    None => (1, 0),
                    Some(entry) => (2, entry.replacement_value(generation)),
                });
        if let Some(slot) = slot {
            let [key, payload] = *slot;
            let [_, _, _, _, low, high, ..] = payload.to_le_bytes();
            // A fail-low keeps the move only when replacing its own entry.
            let movement = movement.map_or_else(
                || {
                    if key == hash {
                        u16::from_le_bytes([low, high])
                    } else {
                        0
                    }
                },
                MoveKey::table_code,
            );
            let score = StoredScore::from_search(score, window, ply);
            *slot = [hash, pack(score, movement, remaining_depth, generation)];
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

    fn cluster(&self, hash: u64) -> &[Slot] {
        let start = self.cluster_start(hash);
        let tail = self.entries.split_at(start).1;
        tail.split_at(tail.len().min(ENTRIES_PER_CLUSTER)).0
    }

    fn cluster_mut(&mut self, hash: u64) -> &mut [Slot] {
        let start = self.cluster_start(hash);
        let tail = self.entries.split_at_mut(start).1;
        tail.split_at_mut(tail.len().min(ENTRIES_PER_CLUSTER)).0
    }
}

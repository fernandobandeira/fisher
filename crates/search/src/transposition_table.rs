use std::mem::size_of;

use rules::Move;

use crate::move_order::MoveKey;

const TABLE_BYTES: usize = 16 * 1024 * 1024;
const ENTRIES_PER_CLUSTER: usize = 4;
// Stockfish 19 values a candidate by its remaining depth minus eight times
// its age. A finished-depth attempt is one generation within this go.
const AGE_WEIGHT: i32 = 8;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    hash: u64,
    movement: MoveKey,
    remaining_depth: u8,
    generation: u16,
}

impl Entry {
    pub(super) fn movement(self) -> MoveKey {
        self.movement
    }

    fn value(self, generation: u16) -> i32 {
        i32::from(self.remaining_depth)
            - AGE_WEIGHT * i32::from(generation.wrapping_sub(self.generation))
    }
}

#[derive(Default)]
pub(super) struct TranspositionTable {
    entries: Box<[Option<Entry>]>,
    generation: u16,
}

impl TranspositionTable {
    pub(super) fn for_go() -> Self {
        let entries = if cfg!(test) {
            1 << 12
        } else {
            TABLE_BYTES / size_of::<Option<Entry>>()
        };
        Self::with_entries(entries)
    }

    pub(super) fn with_entries(entries: usize) -> Self {
        Self {
            entries: vec![None; entries].into_boxed_slice(),
            generation: 0,
        }
    }

    pub(super) fn next_depth(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub(super) fn entry(&self, hash: u64) -> Option<Entry> {
        self.cluster(hash)?
            .iter()
            .flatten()
            .find(|entry| entry.hash == hash)
            .copied()
    }

    pub(super) fn remember(&mut self, hash: u64, movement: &Move, remaining_depth: u8) {
        let generation = self.generation;
        let Some(cluster) = self.cluster_mut(hash) else {
            return;
        };
        let slot = cluster.iter_mut().min_by_key(|slot| match slot {
            Some(entry) if entry.hash == hash => i32::MIN,
            None => i32::MIN + 1,
            Some(entry) => entry.value(generation),
        });
        if let Some(slot) = slot {
            *slot = Some(Entry {
                hash,
                movement: MoveKey::from(movement),
                remaining_depth,
                generation,
            });
        }
    }

    fn cluster_start(&self, hash: u64) -> usize {
        let clusters = self.entries.len().div_ceil(ENTRIES_PER_CLUSTER);
        let hash = u128::from(hash);
        // Use the high half of the product to index even a partial cluster.
        usize::try_from((hash * u128::from(u64::try_from(clusters).unwrap_or_default())) >> 64)
            .unwrap_or_default()
            * ENTRIES_PER_CLUSTER
    }

    fn cluster(&self, hash: u64) -> Option<&[Option<Entry>]> {
        let start = self.cluster_start(hash);
        let end = (start + ENTRIES_PER_CLUSTER).min(self.entries.len());
        self.entries.get(start..end)
    }

    fn cluster_mut(&mut self, hash: u64) -> Option<&mut [Option<Entry>]> {
        let start = self.cluster_start(hash);
        let end = (start + ENTRIES_PER_CLUSTER).min(self.entries.len());
        self.entries.get_mut(start..end)
    }
}

use std::mem::size_of;

use crate::move_order::MoveKey;

const TABLE_BYTES: usize = 16 * 1024 * 1024;
const ENTRIES_PER_CLUSTER: usize = 4;
pub(super) const PRODUCTION_ENTRIES: usize = TABLE_BYTES / size_of::<Option<Entry>>();
const ENTRIES_PER_GO: usize = if cfg!(test) {
    1 << 12
} else {
    PRODUCTION_ENTRIES
};

#[derive(Clone, Copy)]
pub(super) struct Entry {
    hash: u64,
    movement: MoveKey,
    pub(super) remaining_depth: u8,
}

impl Entry {
    pub(super) fn movement(self) -> MoveKey {
        self.movement
    }
}

#[derive(Default)]
pub(super) struct TranspositionTable {
    entries: Box<[Option<Entry>]>,
}

impl TranspositionTable {
    pub(super) fn for_go() -> Self {
        Self::with_entries(ENTRIES_PER_GO)
    }

    pub(super) fn with_entries(entries: usize) -> Self {
        Self {
            entries: vec![None; entries].into_boxed_slice(),
        }
    }

    pub(super) fn entry(&self, hash: u64) -> Option<Entry> {
        self.cluster(hash)
            .iter()
            .flatten()
            .find(|entry| entry.hash == hash)
            .copied()
    }

    pub(super) fn remember(&mut self, hash: u64, movement: MoveKey, remaining_depth: u8) {
        let slot = self
            .cluster_mut(hash)
            .iter_mut()
            .min_by_key(|slot| match slot {
                Some(entry) if entry.hash == hash => (0, 0),
                None => (1, 0),
                Some(entry) => (2, entry.remaining_depth),
            });
        if let Some(slot) = slot {
            *slot = Some(Entry {
                hash,
                movement,
                remaining_depth,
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

use std::mem::size_of;

use crate::move_order::MoveKey;

const TABLE_BYTES: usize = 16 * 1024 * 1024;
const ENTRIES_PER_CLUSTER: usize = 4;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    hash: u64,
    movement: MoveKey,
    remaining_depth: u8,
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
                Some(entry) if entry.hash == hash => 0,
                None => 1,
                Some(entry) => u16::from(entry.remaining_depth) + 2,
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
        let clusters = self.entries.len().div_ceil(ENTRIES_PER_CLUSTER);
        // With no entries, the table is disabled and the selected slice is empty.
        hash_index(hash) % clusters.max(1) * ENTRIES_PER_CLUSTER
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

#[cfg(target_pointer_width = "64")]
fn hash_index(hash: u64) -> usize {
    usize::from_ne_bytes(hash.to_ne_bytes())
}

#[cfg(target_pointer_width = "32")]
fn hash_index(hash: u64) -> usize {
    let [a, b, c, d, e, f, g, h] = hash.to_ne_bytes();
    usize::from_ne_bytes([a ^ e, b ^ f, c ^ g, d ^ h])
}

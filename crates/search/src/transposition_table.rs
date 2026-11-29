use std::mem::size_of;

use crate::{CHECKMATE, move_order::MoveKey};

const TABLE_BYTES: usize = 16 * 1024 * 1024;
const ENTRIES_PER_CLUSTER: usize = 4;
const ENTRIES_PER_PAGE: usize = 1024;
pub(super) const PRODUCTION_ENTRIES: usize = TABLE_BYTES / size_of::<Option<Entry>>();
const GENERATION_MASK: u8 = 31;
const AGE_WEIGHT: i32 = 8;

#[derive(Clone, Copy)]
pub(super) struct Entry {
    hash: u64,
    movement: Option<MoveKey>,
    pub(super) remaining_depth: u8,
    score: StoredScore,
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

struct Page {
    entries: usize,
    slots: Option<Box<[Option<Entry>]>>,
}

/// The entries remembered across searches of a game.
pub struct TranspositionTable {
    // Allocate each page's slots on first write. A page boundary never
    // splits a cluster, and the tail page holds exactly the remaining slots.
    pages: Box<[Page]>,
    entries: usize,
    generation: u8,
}

fn empty_pages(entries: usize) -> Box<[Page]> {
    let full = (0..entries / ENTRIES_PER_PAGE).map(|_| Page {
        entries: ENTRIES_PER_PAGE,
        slots: None,
    });
    let tail_entries = entries % ENTRIES_PER_PAGE;
    let tail = (tail_entries != 0).then_some(Page {
        entries: tail_entries,
        slots: None,
    });
    full.chain(tail).collect()
}

impl Default for TranspositionTable {
    fn default() -> Self {
        Self {
            pages: empty_pages(PRODUCTION_ENTRIES),
            entries: PRODUCTION_ENTRIES,
            generation: 0,
        }
    }
}

impl TranspositionTable {
    /// Discards all entries and resets their generation.
    pub fn clear(&mut self) {
        for page in &mut self.pages {
            page.slots = None;
        }
        self.generation = 0;
    }

    /// Advances the generation once at the start of a go.
    pub fn next_go(&mut self) {
        self.generation = (self.generation + 1) & GENERATION_MASK;
    }

    pub(super) fn with_entries(entries: usize) -> Self {
        Self {
            pages: empty_pages(entries),
            entries,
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
        window: (i32, i32),
    ) -> (Option<MoveKey>, Option<i32>) {
        let Some(entry) = self.entry(hash) else {
            return (None, None);
        };
        let cutoff = if entry.remaining_depth == remaining_depth {
            entry.score.cutoff_at(ply, window)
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
        let slot = self
            .cluster_mut(hash)
            .iter_mut()
            .min_by_key(|slot| match slot {
                Some(entry) if entry.hash == hash => (0, 0),
                None => (1, 0),
                Some(entry) => (2, entry.replacement_value(generation)),
            });
        if let Some(slot) = slot {
            // A fail-low proves an upper bound and leaves any matching move in place.
            let movement = movement.or_else(|| {
                slot.filter(|entry| entry.hash == hash)
                    .and_then(Entry::movement)
            });
            *slot = Some(Entry {
                hash,
                movement,
                remaining_depth,
                score: StoredScore::from_search(score, window, ply),
                generation,
            });
        }
    }

    fn cluster_start(&self, hash: u64) -> usize {
        // With no entries, the table is disabled and the selected slice is empty.
        let clusters = self.entries.div_ceil(ENTRIES_PER_CLUSTER).max(1);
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
        let Some(page) = self
            .pages
            .get(start / ENTRIES_PER_PAGE)
            .and_then(|page| page.slots.as_deref())
        else {
            return &[];
        };
        let tail = page.split_at(start % ENTRIES_PER_PAGE).1;
        tail.split_at(tail.len().min(ENTRIES_PER_CLUSTER)).0
    }

    fn cluster_mut(&mut self, hash: u64) -> &mut [Option<Entry>] {
        let start = self.cluster_start(hash);
        let Some(page) = self.pages.get_mut(start / ENTRIES_PER_PAGE) else {
            return &mut [];
        };
        let slots = page
            .slots
            .get_or_insert_with(|| vec![None; page.entries].into_boxed_slice());
        let tail = slots.split_at_mut(start % ENTRIES_PER_PAGE).1;
        tail.split_at_mut(tail.len().min(ENTRIES_PER_CLUSTER)).0
    }
}

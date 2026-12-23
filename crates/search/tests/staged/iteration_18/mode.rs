#![cfg(test)]

use std::{cell::RefCell, num::NonZeroU8};

use rules::Position;

use crate::{
    MoveOrderMemory, TranspositionTable, minimax_variations_with_tablebase,
    transposition_table::Entry,
};

use super::observer::{self, TableAccess};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Search(bool),
    Clear,
}

thread_local! {
    static EVENTS: RefCell<Option<Vec<Event>>> = const { RefCell::new(None) };
}

/// Called by the private search entry and by the physical table clear.
pub(crate) fn record(event: Event) {
    EVENTS.with_borrow_mut(|events| {
        if let Some(events) = events {
            events.push(event);
        }
    });
}

fn observe<T>(run: impl FnOnce() -> T) -> (T, Vec<Event>) {
    EVENTS.with_borrow_mut(|events| assert!(events.replace(Vec::new()).is_none()));
    let result = run();
    (
        result,
        EVENTS.with_borrow_mut(|events| events.take().unwrap()),
    )
}

#[test]
fn a_shared_table_clears_once_per_change_and_never_reuses_the_other_modes_entries() {
    let case = super::predicate::cases(super::predicate::CUTOFF)
        .find(|case| case["id"] == "wider-window")
        .unwrap();
    let root = Position::from_fen(case.get("fen").unwrap()).unwrap();
    let mut table = TranspositionTable::with_entries(4096);
    let mut mode = None;
    for (selective, explicit) in [
        (false, false),
        (false, true),
        (true, true),
        (true, true),
        (false, true),
    ] {
        let same = mode == Some(selective);
        let changed = mode.is_some() && !same;
        let mut memory = if explicit {
            MoveOrderMemory::default().with_selective_search(selective)
        } else {
            MoveOrderMemory::default()
        };
        // A deliberate same-depth score and a legal remembered move on each
        // child. A first full-window search may read the move without using
        // the score, so seed the other children for narrow-window reads too.
        let seeded = if mode.is_some() {
            seed_children(&root, &mut table)
        } else {
            std::collections::BTreeSet::new()
        };
        let ((result, trace), events) = observe(|| {
            observer::observe_root(&root, || {
                minimax_variations_with_tablebase(
                    &root,
                    &[],
                    2,
                    NonZeroU8::MIN,
                    &mut memory,
                    (&mut table, None),
                    &mut || false,
                )
            })
        });
        assert!(result.unwrap().0.is_some());
        check_mode_events(&events, selective, changed);
        if mode.is_some() {
            check_seeded_reads(&trace, seeded, same);
        }
        mode = Some(selective);
    }
    // The retained geometry in tests/transposition_table/table_size.rs uses
    // 24 bytes per slot, including Option's representation.
    assert_eq!(std::mem::size_of::<Option<Entry>>(), 24);
}

fn check_seeded_reads(
    trace: &observer::Record,
    mut seeded: std::collections::BTreeSet<u64>,
    same: bool,
) {
    let mut matched = false;
    let mut used = false;
    let before = seeded.len();
    for event in &trace.table {
        if let TableAccess::Read {
            movement,
            matched: slot,
            cutoff,
            ..
        } = &event.access
            && event.site.ply == 1
            && seeded.remove(&event.site.hash)
        {
            if same {
                matched |= movement.is_some() && slot.is_some();
                used |= *cutoff == Some(12_751);
            } else {
                assert!(
                    movement.is_none() && slot.is_none() && cutoff.is_none(),
                    "{event:?}"
                );
            }
        }
    }
    assert!(
        seeded.len() < before,
        "no real lookup of a poisoned position"
    );
    if same {
        assert!(
            matched && used,
            "same mode must use the seeded score and move"
        );
    }
}

fn seed_children(
    root: &Position,
    table: &mut TranspositionTable,
) -> std::collections::BTreeSet<u64> {
    let mut seeded = std::collections::BTreeSet::new();
    for movement in root.legal_moves() {
        let child = root.play(movement).unwrap();
        if let Some(reply) = child.legal_moves().into_iter().next() {
            table.remember(
                child.position_hash(),
                Some((&reply).into()),
                (1, 1),
                child.halfmove_clock(),
                (12_751, (12_750, 12_752)),
            );
            seeded.insert(child.position_hash());
        }
    }
    seeded
}

fn check_mode_events(events: &[Event], selective: bool, changed: bool) {
    assert_eq!(
        events
            .iter()
            .filter(|event| **event == Event::Clear)
            .count(),
        usize::from(changed),
        "{events:?}"
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, Event::Search(_)))
            .collect::<Vec<_>>(),
        [&Event::Search(selective)],
        "{events:?}"
    );
}

#[test]
fn a_mode_change_discards_entries_written_before_an_interrupt() {
    let root = Position::starting();
    for selective in [false, true] {
        let mut table = TranspositionTable::with_entries(4096);
        let old_hashes = interrupt_after_a_write(&root, selective, &mut table);
        let mut memory = MoveOrderMemory::default().with_selective_search(!selective);
        let ((result, trace), events) = observe(|| {
            observer::observe_root(&root, || {
                minimax_variations_with_tablebase(
                    &root,
                    &[],
                    3,
                    NonZeroU8::MIN,
                    &mut memory,
                    (&mut table, None),
                    &mut || false,
                )
            })
        });
        assert!(result.unwrap().0.is_some());
        check_mode_events(&events, !selective, true);
        check_unwritten_reads(&trace, old_hashes);
    }
}

fn interrupt_after_a_write(
    root: &Position,
    selective: bool,
    table: &mut TranspositionTable,
) -> std::collections::BTreeSet<u64> {
    let mut memory = MoveOrderMemory::default().with_selective_search(selective);
    // Give the normal search time to write before refusing a call. The
    // observer must show an interrupted depth and surviving physical entries.
    let mut allowed = 0..128;
    let ((result, trace), events) = observe(|| {
        observer::observe_root(root, || {
            minimax_variations_with_tablebase(
                root,
                &[],
                3,
                NonZeroU8::MIN,
                &mut memory,
                (table, None),
                &mut || allowed.next().is_none(),
            )
        })
    });
    assert!(result.unwrap().0.is_none(), "the depth did not interrupt");
    check_mode_events(&events, selective, false);
    assert!(
        trace
            .table
            .iter()
            .any(|event| matches!(event.access, TableAccess::Write { .. })),
        "the interrupted search did not write to the table"
    );
    let hashes: std::collections::BTreeSet<_> = table
        .observed_image()
        .entries
        .into_values()
        .map(|slot| slot.hash)
        .collect();
    assert!(!hashes.is_empty(), "no entry survived the interruption");
    hashes
}

fn check_unwritten_reads(
    trace: &observer::Record,
    mut old_hashes: std::collections::BTreeSet<u64>,
) {
    let mut looked_up = false;
    for event in &trace.table {
        match &event.access {
            TableAccess::Write { .. } => {
                old_hashes.remove(&event.site.hash);
            }
            TableAccess::Read {
                matched,
                movement,
                cutoff,
                ..
            } => {
                if old_hashes.contains(&event.site.hash) {
                    looked_up = true;
                    assert!(
                        matched.is_none() && movement.is_none() && cutoff.is_none(),
                        "entry from an interrupted search crossed the mode change: {event:?}"
                    );
                }
            }
        }
    }
    assert!(
        looked_up,
        "no lookup of a hash written before the interruption"
    );
}

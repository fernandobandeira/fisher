#![cfg(test)]

use std::{collections::BTreeSet, error::Error, num::NonZeroU8};

use rules::Position;

use crate::{
    MoveOrderMemory, TranspositionTable, minimax_variations_with_tablebase,
    tests::{
        observer::{Record, TableAccess, TableSlot, observe_root},
        perft,
    },
};

fn go(table: &mut TranspositionTable, root: &Position) -> Result<Record, Box<dyn Error>> {
    table.next_go();
    let (result, record) = observe_root(root, || {
        minimax_variations_with_tablebase(
            root,
            &[],
            2,
            NonZeroU8::MIN,
            &mut MoveOrderMemory::default(),
            (table, None),
            &mut crate::tests::node_budget::with_node_budget(|| false),
        )
    });
    assert!(result?.0.is_some(), "search to depth 2 did not finish");
    Ok(record)
}

fn writes(record: &Record) -> impl Iterator<Item = (u64, &[Option<TableSlot>])> {
    record.table.iter().filter_map(|event| {
        if let TableAccess::Write { slots, .. } = &event.access {
            Some((event.site.hash, slots.as_ref()))
        } else {
            None
        }
    })
}

/// D92 and Stockfish 19 (edb0d9d, src/tt.cpp) favor retaining current
/// entries when an earlier entry has no greater remaining depth.
#[test]
fn a_real_search_evicts_an_earlier_go_entry_before_a_current_one() -> Result<(), Box<dyn Error>> {
    let positions = perft::records()?;
    let second = Position::from_fen(positions.get(2).ok_or("missing perft position 3")?.fen)?;
    let mut table = TranspositionTable::with_entries(4);
    let earlier = go(&mut table, &Position::starting())?;
    let current = go(&mut table, &second)?;

    // This table has one cluster. Each write gives its contents after the
    // write, which are also its contents before the next write.
    let (_, mut before) = writes(&earlier)
        .last()
        .ok_or("the earlier go made no writes")?;
    let mut written_this_go = BTreeSet::new();
    let mut observed_replacement = false;

    for (incoming, after) in writes(&current) {
        let shallowest_current = before
            .iter()
            .flatten()
            .filter(|slot| written_this_go.contains(&slot.hash))
            .map(|slot| slot.entry.depth)
            .min();
        let held_after: BTreeSet<_> = after.iter().flatten().map(|slot| slot.hash).collect();

        if before.iter().all(Option::is_some)
            && before.iter().flatten().all(|slot| slot.hash != incoming)
            && shallowest_current.is_some_and(|depth| {
                before
                    .iter()
                    .flatten()
                    .any(|slot| !written_this_go.contains(&slot.hash) && slot.entry.depth <= depth)
            })
        {
            observed_replacement = true;
            assert!(held_after.contains(&incoming), "new entry was not stored");
            let removed: Vec<_> = before
                .iter()
                .flatten()
                .filter(|slot| !held_after.contains(&slot.hash))
                .map(|slot| slot.hash)
                .collect();
            let [removed_hash] = removed.as_slice() else {
                return Err("a write to the full cluster must replace one entry".into());
            };
            assert!(
                !written_this_go.contains(removed_hash),
                "the write removed a current entry when an earlier entry had no greater remaining depth"
            );
        }
        if held_after.contains(&incoming) {
            written_this_go.insert(incoming);
        }
        before = after;
    }
    assert!(
        observed_replacement,
        "the searches reached no full cluster with comparable earlier and current entries"
    );
    Ok(())
}

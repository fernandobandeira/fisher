#![cfg(test)]
//! Follow actual earlier root-reply slots through a ranked search.

use std::{collections::BTreeMap, num::NonZeroU8};

use rules::Position;
use tablebase::Tablebase;

use crate::{
    TranspositionTable,
    tests::{
        halfmove_clock::replay::reads::{ordinary_allowed, score_at_ply},
        observer::{Reached, Record, TableAccess, TableEvent, TableSlot},
        table_rules::COMMITTED,
    },
};

use super::{
    Go, TestResult, WdlDirectory, assert_fit, assert_hint_used, assert_return, assert_stored_state,
    bound_reaches, check_seed_writes, commands, enabled, go, go_observed, probing_fit,
    read_position, wdl_eligible, wdl_root,
};

/// Read every main-search reply to a ranked depth-two root. Each such
/// position is visited once, at depth one. The preceding depth is all
/// horizon replies and the ranked root stores no score.
pub(super) fn check(
    root: &Position,
    before: &TranspositionTable,
    record: &Record,
    (stored_on, receiving_on): (bool, bool),
    limit: usize,
    label: &str,
) -> TestResult<bool> {
    assert_eq!(
        record.probes_below_root,
        Some(receiving_on),
        "{label}: search state"
    );
    assert!(
        record.roots.iter().any(|attempt| attempt.ranked),
        "{label}: expected ranked root"
    );
    let slots: BTreeMap<_, _> = before
        .observed_image()
        .entries
        .into_values()
        .map(|slot| (slot.hash, slot))
        .collect();
    let mut saw_read = false;
    let mut used_ordinary = false;
    for event in &record.table {
        if event.site.ply == 1 && matches!(event.access, TableAccess::Read { .. }) {
            saw_read = true;
            let source = slots.get(&event.site.hash).copied();
            used_ordinary |= check_reply(
                root,
                record,
                event,
                source,
                (stored_on, receiving_on),
                limit,
                label,
            )?;
        }
    }
    assert!(saw_read, "{label}: ranked search did not visit a reply");
    Ok(used_ordinary)
}

fn check_reply(
    root: &Position,
    record: &Record,
    event: &TableEvent,
    source: Option<TableSlot>,
    states: (bool, bool),
    limit: usize,
    label: &str,
) -> TestResult<bool> {
    let TableAccess::Read {
        clock,
        bounds,
        cutoff,
        ..
    } = event.access
    else {
        return Err("expected a ranked table read".into());
    };
    let index = event.attempt.ok_or("missing ranked reply attempt")?;
    let attempt = record.attempts.get(index).ok_or("missing ranked reply")?;
    let Reached::By(play) = attempt.reached else {
        return Err("ranked reply had no played move".into());
    };
    let movement = record
        .plays
        .get(play)
        .ok_or("missing played ranked move")?
        .movement;
    let child = root.play(movement).ok_or("illegal ranked reply")?;
    assert_eq!(
        event.site.hash,
        child.position_hash(),
        "{label}: ranked read position"
    );
    assert_eq!(clock, child.halfmove_clock(), "{label}: ranked read clock");
    assert_eq!(bounds, attempt.bounds, "{label}: ranked read window");
    assert_eq!(
        (event.site.ply, event.site.depth),
        (attempt.ply, 1),
        "{label}: ranked read depth"
    );
    assert_eq!(attempt.remaining, 1);
    let within_limit = states.1 && crate::syzygy::pieces(&child).count() <= limit;
    let expected = reply_answer(event, source, states, within_limit, label)?;
    assert_eq!(cutoff, expected, "{label}: remembered score");
    if let Some(value) = expected {
        assert_return(record, index, attempt, value, label);
    }
    if let Some(slot) = source {
        assert_hint_used(record, &child, event, slot, label)?;
    }
    Ok(expected.is_some() && source.is_some_and(|slot| !slot.from_probe))
}

fn reply_answer(
    event: &TableEvent,
    source: Option<TableSlot>,
    states: (bool, bool),
    within_limit: bool,
    label: &str,
) -> TestResult<Option<i32>> {
    let TableAccess::Read { clock, bounds, .. } = event.access else {
        return Err("expected a ranked table read".into());
    };
    let fit = probing_fit(source, states);
    let ordinary = ordinary_verdict(source, event.site.depth, clock, within_limit)?;
    assert_fit(event, source, (ordinary, fit), label)?;
    let Some(slot) = source else {
        return Ok(None);
    };
    assert_stored_state(slot, states.0, label);
    let Some((stored, bound)) = slot.entry.score else {
        return Ok(None);
    };
    let eligible = ordinary.unwrap_or(clock == 0 && slot.entry.depth >= event.site.depth);
    let value = score_at_ply(stored, event.site.ply);
    Ok((eligible && fit == Some(true) && bound_reaches(bound, value, bounds)).then_some(value))
}

fn ordinary_verdict(
    source: Option<TableSlot>,
    depth: u8,
    clock: u64,
    within_limit: bool,
) -> TestResult<Option<bool>> {
    let Some(slot) = source.filter(|slot| !slot.from_probe && slot.entry.score.is_some()) else {
        return Ok(None);
    };
    let (stored_clock, plies) = slot
        .clock_and_plies
        .ok_or("ranked ordinary slot lacks clock and plies")?;
    Ok(Some(ordinary_allowed(
        (slot.entry.depth, stored_clock, plies),
        depth,
        clock,
        within_limit,
    )?))
}

#[test]
fn a_later_ranked_go_with_probing_off_uses_a_matching_ordinary_score() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [_, ranked] = commands("reverse-retained")?;
    let mut table = TranspositionTable::default();
    let probing = Some(enabled(&tables));
    let (_, seed) = go(&ranked, NonZeroU8::MIN, &mut table, probing)?;
    assert_eq!(seed.probes_below_root, Some(false));
    assert!(seed.roots.iter().any(|attempt| attempt.ranked));
    check_seed_writes(&seed, false, "ranked go with probing off")?;
    let (_, receiving) = go(&ranked, NonZeroU8::MIN, &mut table.clone(), probing)?;
    let used = check(
        &ranked.root,
        &table,
        &receiving,
        (false, false),
        tables.largest_piece_count(),
        "ranked go with probing off",
    )?;
    assert!(
        used,
        "no earlier ordinary score ended the ranked search with probing off"
    );
    Ok(())
}

#[test]
fn a_later_ranked_go_with_probing_on_uses_a_matching_direct_score() -> TestResult {
    let directory = WdlDirectory::copy_committed()?;
    let tables = Tablebase::open(&[&directory.0])?;
    assert_eq!(tables.dtz_count(), 0);
    let root = wdl_root()?;
    let command = Go {
        root,
        depth: 4,
        eligible: wdl_eligible(&root, "c6c5 a2b3")?,
    };
    let probing = Some(enabled(&tables));
    let mut table = TranspositionTable::default();
    let (_, seed) = go(&command, NonZeroU8::MIN, &mut table, probing)?;
    assert_eq!(seed.probes_below_root, Some(true));
    assert!(seed.roots.iter().any(|attempt| attempt.ranked));
    let image = table.observed_image();
    let mut earlier: BTreeMap<_, _> = image
        .entries
        .into_iter()
        .filter(|(_, slot)| slot.generation == image.generation && slot.from_probe)
        .map(|(index, slot)| (slot.hash, (index, slot)))
        .collect();
    assert!(
        !earlier.is_empty(),
        "ranked seed did not leave any direct slots"
    );

    let mut used_at_final_depth = false;
    go_observed(
        &command,
        NonZeroU8::MIN,
        &mut table,
        probing,
        |depth, record| {
            let used = check_earlier_direct(&root, record, image.capacity, &mut earlier)?;
            if depth == command.depth {
                assert_eq!(record.probes_below_root, Some(true));
                assert!(record.roots.iter().any(|attempt| attempt.ranked));
                used_at_final_depth = used;
            }
            Ok(())
        },
    )?;
    assert!(
        used_at_final_depth,
        "no earlier direct score ended a ranked reply with probing on"
    );
    Ok(())
}

fn check_earlier_direct(
    root: &Position,
    record: &Record,
    capacity: usize,
    earlier: &mut BTreeMap<u64, (usize, TableSlot)>,
) -> TestResult<bool> {
    let mut used = false;
    for event in &record.table {
        match &event.access {
            TableAccess::Write { slots, .. } => {
                // Each write exposes its full cluster. Keep an earlier score
                // only while its physical slot and generation survive every write.
                let width = slots.len();
                let clusters = capacity.div_ceil(width);
                let cluster = event.site.hash % u64::try_from(clusters)?;
                let start = usize::try_from(cluster)? * width;
                earlier.retain(|_, (index, slot)| {
                    index
                        .checked_sub(start)
                        .and_then(|offset| slots.get(offset))
                        .is_none_or(|current| *current == Some(*slot))
                });
            }
            TableAccess::Read { .. } if record.probes_below_root == Some(true) => {
                if let Some(&(_, slot)) = earlier.get(&event.site.hash) {
                    used |= check_direct_reply(root, record, event, slot)?;
                }
            }
            TableAccess::Read { .. } => {}
        }
    }
    Ok(used)
}

fn check_direct_reply(
    root: &Position,
    record: &Record,
    read: &TableEvent,
    slot: TableSlot,
) -> TestResult<bool> {
    let label = "ranked direct score with probing on";
    let TableAccess::Read {
        clock,
        bounds,
        cutoff,
        ..
    } = read.access
    else {
        return Err("expected a ranked direct read".into());
    };
    let position = read_position(root, record, read)?;
    let index = read.attempt.ok_or("missing direct read attempt")?;
    let attempt = record.attempts.get(index).ok_or("missing ranked attempt")?;
    assert_eq!(clock, position.halfmove_clock(), "{label}: clock");
    assert_eq!(bounds, attempt.bounds, "{label}: live window");
    assert_eq!(read.site.ply, attempt.ply, "{label}: ply");
    assert_eq!(
        usize::from(read.site.depth),
        attempt.remaining,
        "{label}: depth"
    );
    assert_stored_state(slot, true, label);
    assert_fit(read, Some(slot), (None, Some(true)), label)?;
    let (stored, bound) = slot.entry.score.ok_or("earlier direct slot has no score")?;
    let value = score_at_ply(stored, attempt.ply);
    let expected =
        (clock == 0 && slot.entry.depth >= read.site.depth && bound_reaches(bound, value, bounds))
            .then_some(value);
    assert_eq!(cutoff, expected, "{label}: remembered score");
    if let Some(value) = expected {
        assert_return(record, index, attempt, value, label);
    }
    assert_hint_used(record, &position, read, slot, label)?;
    Ok(expected.is_some())
}

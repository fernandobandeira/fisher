#![cfg(test)]

use super::{
    FULL, ProbeSettings, Tablebase, TablebaseProbing, TestResult, at_clock, effective_limit,
    first_read, inside_with_probes, observe_seed_with_probes, observer, real_slot, table_rules,
    w1_seed, w4_child, witnesses,
};
use crate::{CHECKMATE, syzygy::pieces};
use observer::TableBound;
use rules::Position;

#[test]
fn a_same_clock_upper_bound_can_end_search_at_the_length_boundary() -> TestResult {
    let w2 = witnesses()?
        .into_iter()
        .find(|case| case.name == "w2-98")
        .ok_or("missing W2")?
        .seed;
    assert_eq!(w2.halfmove_clock(), 98);
    // The W2 draw is at the end of the quiet branch. The ordinary
    // depth guard sees just one ply, while replay sees the branch to 100.
    check(
        &w2,
        98,
        None,
        (0, 1),
        TableBound::Upper,
        Some((0, 2)),
        "W2 same clock at the length boundary",
    )
}

#[test]
fn a_zero_clock_and_a_positive_clock_can_share_a_bound_above_the_loaded_limit() -> TestResult {
    let w1 = w1_seed()?;
    let tables = Tablebase::open(table_rules::COMMITTED)?;
    let probing = Some((&tables, TablebaseProbing::default()));
    assert_eq!(pieces(&w1).count(), 7);
    assert_eq!(tables.largest_piece_count(), 4);
    assert_eq!(effective_limit(probing), 4);
    for (stored_clock, clock) in [(0, 97), (97, 0)] {
        // The W1 mate takes three plies from this position, plus one
        // to reach it. Replay separately verifies the quiet length is two.
        let mate = CHECKMATE - 4;
        check(
            &at_clock(&w1, stored_clock)?,
            clock,
            probing,
            (-i32::MAX, mate),
            TableBound::Lower,
            Some((mate, 2)),
            &format!("W1 above the loaded limit from clock {stored_clock} to {clock}"),
        )?;
    }
    Ok(())
}

#[test]
fn a_zero_clock_and_a_positive_clock_can_share_a_score_above_the_configured_limit() -> TestResult {
    let child = w4_child()?;
    let tables = Tablebase::open(table_rules::COMMITTED)?;
    let probing = Some((
        &tables,
        TablebaseProbing {
            syzygy_probe_limit: 3,
            ..TablebaseProbing::default()
        },
    ));
    assert_eq!(pieces(&child).count(), 4);
    assert_eq!(tables.largest_piece_count(), 4);
    assert_eq!(effective_limit(probing), 3);
    for (stored_clock, clock) in [(0, 1), (1, 0)] {
        check(
            &at_clock(&child, stored_clock)?,
            clock,
            probing,
            FULL,
            TableBound::Exact,
            None,
            &format!("W4 above the configured limit from clock {stored_clock} to {clock}"),
        )?;
    }
    Ok(())
}

fn check(
    stored: &Position,
    clock: u64,
    probing: ProbeSettings<'_>,
    seed_window: (i32, i32),
    bound: TableBound,
    known: Option<(i32, usize)>,
    label: &str,
) -> TestResult {
    let (table, replay) = observe_seed_with_probes(stored, seed_window, probing)?;
    let source = real_slot(&table, stored)?;
    let (normalized, stored_bound) = source.entry.score.ok_or("no ordinary score in seed slot")?;
    assert_eq!(stored_bound, bound);
    assert_eq!(source.entry.depth, 1);
    assert!(!source.from_probe);
    assert!(
        bound == TableBound::Upper || source.entry.movement.is_some(),
        "{label}: seed has no move hint"
    );
    let value = seed_score(
        normalized,
        bound,
        replay.plies_at(source.hash)?,
        known,
        label,
    );
    let position = at_clock(stored, clock)?;
    let before = table.observed_image();
    let (answers, declines) = windows(bound, value);
    for (window, expected, kind) in [
        (answers, Some(value), "cutoff"),
        (declines, None, "open window"),
    ] {
        let label = format!("{label}, {kind}");
        let (score, record) = inside_with_probes(&position, &mut table.clone(), probing, window)?;
        let (hint, cutoff) = first_read(&record, &position, 1)?;
        let checked = replay.clone().walk_with_probes(
            &position,
            &record,
            &before,
            effective_limit(probing),
        )?;
        checked.compare_reads(&label)?;
        checked.compare_read_observations(&label)?;
        assert!(
            hint == source.entry.movement,
            "{label}: remembered move lost"
        );
        assert_eq!(cutoff, expected, "{label}: wrong table answer");
        check_result(&record, score, expected, &label);
    }
    Ok(())
}

fn seed_score(
    normalized: i32,
    bound: TableBound,
    length: usize,
    known: Option<(i32, usize)>,
    label: &str,
) -> i32 {
    if let Some((value, plies)) = known {
        assert_eq!(length, plies, "{label}: quiet length from legal replay");
        let normalized_expected = value + i32::from(bound == TableBound::Lower);
        assert_eq!(
            normalized, normalized_expected,
            "{label}: score normalized to its stored position"
        );
        return value;
    }
    // The ordinary W4 score has no mate distance. Check identity
    // with the remembered score without pinning an evaluation.
    assert!(normalized.abs() < crate::syzygy::TABLEBASE_WIN - i32::from(u8::MAX));
    normalized
}

fn windows(bound: TableBound, value: i32) -> ((i32, i32), (i32, i32)) {
    match bound {
        TableBound::Upper => ((value, value + 1), (value - 1, value + 1)),
        TableBound::Lower => ((-i32::MAX, value), (-i32::MAX, value + 1)),
        TableBound::Exact => ((-i32::MAX, value), (value - 1, value + 1)),
    }
}

fn check_result(record: &observer::Record, score: i32, expected: Option<i32>, label: &str) {
    if let Some(value) = expected {
        assert_eq!(score, value, "{label}: wrong result from the search");
        assert!(
            record.plays.is_empty(),
            "{label}: table answer played a move"
        );
        assert!(
            record.probe_calls.is_empty(),
            "{label}: table answer ran a probe"
        );
    } else {
        assert!(
            !record.plays.is_empty(),
            "{label}: window did not allow a cutoff"
        );
    }
}

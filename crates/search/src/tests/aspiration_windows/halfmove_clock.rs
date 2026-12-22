#![cfg(test)]
//! Replay the D190 positions and attempts and audit what each return carries.

use std::collections::{BTreeMap, BTreeSet};

use crate::{RootTablebase, TranspositionTable};

use crate::tests::halfmove_clock::replay::Table;

use super::{Go, ObservedDepth, Run, TestResult, data, measured_budget, observer, table_for};

#[test]
fn each_aspiration_attempt_and_actual_table_slot_carries_the_replayed_plies() -> TestResult {
    audit(true)
}

// The structural control uses real searches, actual slots and real callback
// refusals. The candidate check also reads the plies returned and stored by
// those searches. The retained search does not supply that observation.
#[test]
fn the_aspiration_audit_can_replay_the_observed_legal_moves_and_slots() -> TestResult {
    audit(false)
}

fn audit(compare: bool) -> TestResult {
    let _budget = measured_budget(260_696, 23_324);
    let mut tables = BTreeMap::new();
    let mut replays = BTreeMap::<_, Table>::new();
    let mut report = Report {
        compare,
        differences: Vec::new(),
        found: BTreeSet::new(),
    };
    let mut observed_attempts = 0;
    let mut refused = 0;
    for run in data::runs()?.into_iter().chain(data::supplemental_runs()?) {
        let table = table_for(&run, &mut tables)?;
        let mut audit = match run.table.strip_prefix("after ") {
            Some(source) => replays
                .get(source)
                .ok_or("source run was not replayed")?
                .clone(),
            None => Table::default(),
        };
        let mut go = Go::new(&run, table)?;
        for (&depth, expected) in &run.depths {
            let observed = go.search(depth, None)?;
            observed_attempts += observed.record.attempts.len();

            refused += check_depth(&go, &observed, depth, &mut audit, &mut tables, &mut report)?;
            // Keep all D190 rank and finished-depth checks in their existing
            // registrations. The replay above also includes terminal roots.
            assert_eq!(
                expected.terminal,
                run.root.position.legal_moves().is_empty()
            );
        }
        tables.insert(run.name, go.table);
        replays.insert(run.name, audit);
    }
    assert!(observed_attempts > 0, "no search attempts were replayed");
    assert!(refused > 0, "no staged interruptions were replayed");
    report.finish()
}

struct Report {
    compare: bool,
    differences: Vec<String>,
    found: BTreeSet<&'static str>,
}

impl Report {
    fn finish(self) -> TestResult {
        self.check_presence();
        if self.differences.is_empty() {
            Ok(())
        } else {
            Err(self.differences.join("\n").into())
        }
    }

    fn check_presence(&self) {
        if !self.compare {
            for name in [
                "a branch of a fail low",
                "a branch of a fail high",
                "transposition table return field",
                "a parent losing a table return",
                "quiet evasions past the horizon",
                "finished root field",
                "second full attempt of principal variation search",
            ] {
                assert!(
                    self.found.contains(name),
                    "no recorded search caught a lost contribution from {name}: {:?}",
                    self.found
                );
            }
        }
    }
}

fn check_depth(
    go: &Go<'_>,
    observed: &ObservedDepth,
    depth: u8,
    audit: &mut Table,
    tables: &mut BTreeMap<&str, TranspositionTable>,
    report: &mut Report,
) -> TestResult<usize> {
    let run = go.run;
    let probe_limit = effective_probe_limit(go);
    let mut refused = 0;
    for stop in run.interruptions.iter().filter(|stop| stop.depth == depth) {
        let initial = table_for(run, tables)?;
        let interrupted = refuse(run, initial, observed, stop)?;
        refused += 1;
        let checked = audit.clone().walk_with_probes(
            &run.root.position,
            &interrupted.record,
            &interrupted.table_before,
            probe_limit,
        )?;
        if report.compare
            && let Err(error) = checked.compare(&interrupted.record, run.name)
        {
            report
                .differences
                .push(format!("{} depth {depth} refused: {error}", run.name));
        }
    }

    let mut checked = audit.walk_with_probes(
        &run.root.position,
        &observed.record,
        &observed.table_before,
        probe_limit,
    )?;
    if !report.compare {
        checked.exercise_missing_plies(&run.root.position, &observed.record, &mut report.found)?;
    }
    if report.compare
        && let Err(error) = checked.compare(&observed.record, run.name)
    {
        report
            .differences
            .push(format!("{} depth {depth}: {error}", run.name));
    }
    Ok(refused)
}

pub(super) fn effective_probe_limit(go: &Go<'_>) -> usize {
    if matches!(&go.order.root_tablebase, RootTablebase::Ranked(ranked) if !ranked.probes_inside) {
        return 0;
    }
    go.tables.as_ref().map_or(0, |tables| {
        tables
            .largest_piece_count()
            .min(go.order.tablebase_probing.syzygy_probe_limit)
    })
}

fn refuse(
    run: &Run,
    initial: TranspositionTable,
    observed: &ObservedDepth,
    stop: &data::Interruption,
) -> TestResult<ObservedDepth> {
    let depth = stop.depth;
    let marked = observed
        .record
        .roots
        .get(stop.attempt.checked_sub(1).ok_or("root attempt zero")?)
        .ok_or("staged interrupted attempt was not observed")?;
    let attempt = observed
        .record
        .attempts
        .get(marked.index)
        .ok_or("missing marked attempt")?;
    let exit = attempt.exit.ok_or("attempt never returned")?;
    assert!(
        exit.asks > attempt.entry.asks,
        "attempt has no callback to refuse"
    );
    let refuse_at = observed.callbacks_before + u64::try_from(exit.asks)?;
    let mut stopped = Go::new(run, initial)?;
    for &earlier in run.depths.keys().take_while(|&&earlier| earlier < depth) {
        stopped.search(earlier, None)?;
    }
    let interrupted = stopped.search(depth, Some(refuse_at))?;
    let asked = stopped.callbacks - interrupted.callbacks_before;
    let nodes = u64::try_from(interrupted.record.plays.len())?;
    observer::check_charges(&interrupted.record, nodes, asked)?;
    assert!(
        interrupted.result.is_none(),
        "refusal published an unfinished depth"
    );
    assert_eq!(interrupted.record.refusals, 1, "no real callback refused");
    assert!(
        interrupted
            .record
            .root_writes
            .iter()
            .all(|write| write.ply != 0),
        "interrupted depth offered a root write"
    );
    Ok(interrupted)
}

#[test]
fn nested_principal_variation_retries_are_checked_by_play() -> TestResult {
    let _budget = measured_budget(130_348, 23_324);
    for run in data::runs()? {
        let mut go = Go::new(&run, TranspositionTable::with_entries(0))?;
        for &depth in run.depths.keys() {
            let observed = go.search(depth, None)?;
            let checked = Table::default().walk(
                &run.root.position,
                &observed.record,
                &observed.table_before,
            )?;
            if checked.exercise_nested_retries(&run.root.position, &observed.record)? {
                return Ok(());
            }
        }
    }
    Err("D190 corpus did not exercise nested retries".into())
}

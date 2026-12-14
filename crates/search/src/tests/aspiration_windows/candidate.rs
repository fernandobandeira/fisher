#![cfg(test)]
//! Apply the staged decisions to actual root attempts. Run the registrations
//! with `--ignored` on the retained search to see the missing attempts.

use std::collections::BTreeMap;

use super::{
    Depth, Go, ObservedDepth, ResultKind, Run, TestResult, check_matrix, check_terminal,
    data::{self, ExpectedAttempt, Interruption},
    decision::{Start, check_attempt_reason},
    first_move, measured_budget, table_for,
};
use crate::tests::observer::{Attempt, Outcome, RootAttempt, TableBound};

pub(super) fn natural_runs() -> TestResult {
    let _budget = measured_budget(130_348, 23_324);
    let mut failures = Vec::new();
    check_matrix(|go, depth, expected, attempts, observed| {
        if let Err(error) = check_attempts(go, &go.start(depth)?, expected, attempts, observed) {
            failures.push(format!("{} depth {depth}: {error}", go.run.name));
        }
        Ok(())
    })?;
    super::supplemental::check(|go, depth, expected, observed| {
        if let Err(error) = check_attempts(
            go,
            &go.start(depth)?,
            expected,
            &expected.attempts,
            observed,
        ) {
            failures.push(format!("{} depth {depth}: {error}", go.run.name));
        }
        Ok(())
    })?;
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n").into())
    }
}

fn check_attempts(
    go: &Go<'_>,
    start: &Start,
    expected: &Depth,
    attempts: &[ExpectedAttempt],
    observed: &ObservedDepth,
) -> TestResult {
    let roots = &observed.record.roots;
    let ranked = expected
        .finish
        .as_ref()
        .is_some_and(|finish| finish.score.is_none());
    for (wanted, root) in attempts.iter().zip(roots) {
        check_attempt(go, start, wanted, root, ranked, observed)?;
    }
    if roots.len() != attempts.len() {
        return Err(format!("{} attempts, expected {}", roots.len(), attempts.len()).into());
    }
    let result = observed
        .result
        .as_ref()
        .ok_or("completed attempt returned no result")?;
    assert_eq!(
        super::adapter::remembered_score(&go.order),
        Some(super::score_value(result.score)),
        "candidate memory at the actual finished return"
    );
    for pair in roots.windows(2) {
        if let [failed, retry] = pair {
            let after = failed
                .after
                .as_ref()
                .ok_or("a failed attempt did not leave")?;
            if after != &retry.before {
                return Err("the root's finished memory or slot changed between attempts".into());
            }
            if failed.writes_at_exit != retry.writes_at_entry {
                return Err("a root write was offered between failed and retry attempts".into());
            }
        }
    }
    Ok(())
}

fn check_attempt(
    go: &Go<'_>,
    start: &Start,
    wanted: &ExpectedAttempt,
    root: &RootAttempt,
    ranked: bool,
    observed: &ObservedDepth,
) -> TestResult {
    let attempt = observed
        .record
        .attempts
        .get(root.index)
        .ok_or("missing root attempt")?;
    if attempt.bounds != wanted.bounds {
        return Err(format!("bounds {:?}, expected {:?}", attempt.bounds, wanted.bounds).into());
    }
    let Some(Outcome::Score(score)) = attempt.outcome else {
        return Err("a root attempt did not return a score".into());
    };
    let kind = ResultKind::from_score(score, attempt.bounds);
    if kind != wanted.result {
        return Err(format!("{kind:?}, expected {:?}", wanted.result).into());
    }
    if let Some(exact) = wanted.exact {
        let sound = match kind {
            ResultKind::Exact => score == exact,
            ResultKind::FailLow => score >= exact,
            ResultKind::FailHigh => score <= exact,
        };
        if !sound {
            return Err(
                format!("{kind:?} returned {score} for plain minimax score {exact}").into(),
            );
        }
    }
    check_attempt_reason(start, wanted, &root.reason)?;
    check_remembered_score(go, root)?;
    assert_eq!(root.ranked, ranked, "wrong ranked-root precondition");
    if kind == ResultKind::Exact && !root.has_variation {
        return Err("a non-terminal root finished with no variation".into());
    }
    if kind != ResultKind::Exact {
        let exit = attempt.exit.ok_or("a failed attempt did not leave")?;
        if exit.plays == attempt.entry.plays {
            return Err("failed attempt at a legal root did no work".into());
        }
    }
    if kind != ResultKind::Exact {
        check_failed_attempt(root, observed)?;
    }
    Ok(())
}

fn check_remembered_score(go: &Go<'_>, root: &RootAttempt) -> TestResult {
    let previous = go
        .last
        .as_ref()
        .map(|(_, result)| super::score_value(result.score));
    if root.before.remembered_score != previous {
        return Err(
            "root attempt did not start with the score from the last finished depth".into(),
        );
    }
    Ok(())
}

fn check_failed_attempt(root: &RootAttempt, observed: &ObservedDepth) -> TestResult {
    let after = root.after.as_ref().ok_or("failed attempt did not leave")?;
    if (after.remembered_score, &after.remembered_variation)
        != (
            root.before.remembered_score,
            &root.before.remembered_variation,
        )
    {
        return Err("a failed attempt changed the last finished result in memory".into());
    }
    let writes = observed
        .record
        .root_writes
        .get(root.writes_at_entry..root.writes_at_exit)
        .ok_or("wrong root write range")?;
    if writes.iter().any(|write| {
        write.ply == 0
            && write
                .offered
                .score
                .is_some_and(|(_, bound)| bound == TableBound::Exact)
    }) {
        return Err("a failed attempt offered an exact root score".into());
    }
    Ok(())
}

/// Replay the same go, refusing the observed callback inside each named attempt.
pub(super) fn interruptions() -> TestResult {
    // Includes all twelve retained counterpart stops after an accepted play,
    // where the retained search has a single full attempt at the named depth.
    let _budget = measured_budget(137_168, 23_324);
    let runs = data::runs()?;
    let mut tables = BTreeMap::new();
    let mut failures = Vec::new();
    for run in &runs {
        let table = table_for(run, &mut tables)?;
        let mut go = Go::new(run, table.clone())?;
        for (&depth, expected) in &run.depths {
            if expected.terminal {
                check_terminal(&mut go)?;
                continue;
            }
            let observed = go.search(depth, None)?;
            for stop in run.interruptions.iter().filter(|stop| stop.depth == depth) {
                let checked = interruption(run, table.clone(), stop, &observed, Some(stop.attempt));
                if let Err(error) = checked {
                    failures.push(format!(
                        "{} depth {depth} attempt {}: {error}",
                        run.name, stop.attempt
                    ));
                }
            }
            go.check_finished(depth, expected, observed)?;
        }
        tables.insert(run.name, go.table);
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n").into())
    }
}

pub(super) fn interruption(
    run: &Run,
    table: crate::TranspositionTable,
    stop: &Interruption,
    uninterrupted: &ObservedDepth,
    windowed: Option<usize>,
) -> TestResult {
    let number = windowed.unwrap_or(1);
    let (refuse_at, bounds) = refusal(run, stop.depth, uninterrupted, windowed)?;
    let mut go = Go::new(run, table)?;
    for (&depth, expected) in run.depths.range(..stop.depth) {
        let found = go.search(depth, None)?;
        go.check_finished(depth, expected, found)?;
    }
    let interrupted = go.search(stop.depth, Some(refuse_at))?;
    assert_eq!(
        go.callbacks, refuse_at,
        "the refusal did not occur at the chosen callback"
    );
    go.check_record(stop.depth, &interrupted)?;
    check_kept(&go, stop, &interrupted, windowed.is_some())?;
    check_refusal(number, &interrupted, bounds)?;
    if windowed.is_some() {
        let expected = run
            .depths
            .get(&stop.depth)
            .ok_or("unstaged interruption depth")?;
        for (root, wanted) in interrupted
            .record
            .roots
            .iter()
            .take(number - 1)
            .zip(&expected.attempts)
        {
            check_attempt(
                &go,
                &go.start(stop.depth)?,
                wanted,
                root,
                false,
                &interrupted,
            )?;
            assert_ne!(
                wanted.result,
                ResultKind::Exact,
                "interruption followed a completed attempt"
            );
        }
        let (root, _) = named_attempt(&interrupted, number)?;
        let wanted = go
            .expected_attempts(stop.depth, expected)?
            .get(number - 1)
            .ok_or("no staged decision for interrupted attempt")?;
        check_attempt_reason(&go.start(stop.depth)?, wanted, &root.reason)?;
        check_remembered_score(&go, root)?;
    }
    Ok(())
}

fn refusal(
    run: &Run,
    depth: u8,
    uninterrupted: &ObservedDepth,
    windowed: Option<usize>,
) -> TestResult<(u64, (i32, i32))> {
    let (_, attempt) = named_attempt(uninterrupted, windowed.unwrap_or(1))?;
    let exit = attempt.exit.ok_or("the named attempt did not exit")?;
    if exit.asks - attempt.entry.asks < 2 {
        return Err("no callback after an accepted play inside the named attempt".into());
    }
    if let Some(number) = windowed {
        let expected = run
            .depths
            .get(&depth)
            .and_then(|depth| depth.attempts.get(number.saturating_sub(1)))
            .ok_or("no staged bounds for the named attempt")?;
        if attempt.bounds != expected.bounds {
            return Err(format!(
                "the named attempt searched {:?}, expected {:?}",
                attempt.bounds, expected.bounds
            )
            .into());
        }
    }
    // The second ask follows one accepted play of this attempt. The UCI
    // node budget in the identical configuration is the ask number minus one.
    let refuse_at = uninterrupted.callbacks_before + u64::try_from(attempt.entry.asks + 2)?;
    Ok((refuse_at, attempt.bounds))
}

fn check_kept(
    go: &Go<'_>,
    stop: &Interruption,
    interrupted: &ObservedDepth,
    candidate: bool,
) -> TestResult {
    let (kept, saved) = go
        .last
        .as_ref()
        .ok_or("no completed depth before interruption")?;
    let expected = &stop.finish;
    assert_eq!(*kept, stop.keeps, "interruption kept the wrong depth");
    assert_eq!(
        go.last_offer, expected.offer,
        "interruption kept the wrong completed root offer"
    );
    assert_eq!(
        Some(saved.score),
        expected.score.map(super::typed_score),
        "interruption kept the wrong score"
    );
    assert!(
        first_move(saved).is_some_and(|movement| expected
            .best_moves
            .contains(&super::move_text(movement).as_str())),
        "interruption kept the wrong best move"
    );
    assert_eq!(
        go.order.principal_variation,
        saved.variations.first().ok_or("no retained variation")?.1,
        "interruption changed the remembered variation"
    );
    check_interrupted_storage(go, interrupted, expected.score, candidate);
    Ok(())
}

fn check_interrupted_storage(
    go: &Go<'_>,
    interrupted: &ObservedDepth,
    expected_score: Option<i32>,
    candidate: bool,
) {
    let expected_slot = interrupted
        .record
        .root_writes
        .last()
        .map_or(interrupted.slot_before, |write| write.slot_after);
    assert_eq!(
        interrupted.slot_after, expected_slot,
        "actual root slot after interruption"
    );
    if candidate {
        assert_eq!(
            super::adapter::remembered_score(&go.order),
            expected_score,
            "interruption changed the remembered score at return"
        );
    }
}

fn check_refusal(number: usize, interrupted: &ObservedDepth, bounds: (i32, i32)) -> TestResult {
    let (stopped, stopped_attempt) = named_attempt(interrupted, number)?;
    let stopped_at = stopped_attempt
        .exit
        .ok_or("interrupted attempt did not exit")?;
    assert_eq!(
        stopped_attempt.bounds, bounds,
        "interrupted attempt used different bounds"
    );
    assert_eq!(stopped_attempt.outcome, Some(Outcome::Interrupted));
    assert_eq!(
        stopped_at.refusals - stopped_attempt.entry.refusals,
        1,
        "refusal was outside the named attempt"
    );
    assert_eq!(
        stopped_at.plays - stopped_attempt.entry.plays,
        1,
        "wrong number of accepted plays before the refusal"
    );
    assert_eq!(
        interrupted.record.roots.len(),
        number,
        "continued after interruption"
    );
    assert!(
        interrupted.result.is_none(),
        "interruption returned a finished depth"
    );
    assert!(
        interrupted
            .record
            .root_writes
            .iter()
            .all(|write| write.ply != 0),
        "interrupted depth offered a root write"
    );
    check_failed_attempt(stopped, interrupted)?;
    Ok(())
}

fn named_attempt(observed: &ObservedDepth, number: usize) -> TestResult<(&RootAttempt, &Attempt)> {
    let root = observed
        .record
        .roots
        .get(number.checked_sub(1).ok_or("invalid attempt number")?)
        .ok_or("the named attempt never started")?;
    let attempt = observed
        .record
        .attempts
        .get(root.index)
        .ok_or("missing root attempt")?;
    Ok((root, attempt))
}

pub(super) fn failed_attempt_preconditions() -> TestResult {
    let _budget = measured_budget(129_737, 23_324);
    let mut win = false;
    let mut loss = false;
    let mut probe = false;
    check_matrix(|go, depth, _, attempts, observed| {
        for ((number, root), staged) in observed.record.roots.iter().enumerate().zip(attempts) {
            if let Some(score) = failed_score(root, staged, observed) {
                match (go.run.name, depth, number) {
                    ("mate-entry", 6, 0 | 1) => win |= (99_992..=100_000).contains(&score),
                    ("mated-entry", 5, 0 | 1) => loss |= (-100_000..=-99_994).contains(&score),
                    ("tablebase-win-entry" | "tablebase-loss-entry", 5, 0 | 1)
                    | ("unrelated-probes", 5, 0) => {
                        probe |= root.probes_at_exit > root.probes_at_entry
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    })?;
    if !(win && loss && probe) {
        return Err(format!("positive witnesses on failed attempts: mate 4 {win}, mate -3 {loss}, successful probe {probe}").into());
    }
    Ok(())
}

fn failed_score(
    root: &RootAttempt,
    expected: &ExpectedAttempt,
    observed: &ObservedDepth,
) -> Option<i32> {
    let attempt = observed.record.attempts.get(root.index)?;
    let Outcome::Score(score) = attempt.outcome? else {
        return None;
    };
    let result = ResultKind::from_score(score, attempt.bounds);
    (attempt.bounds == expected.bounds && result == expected.result && result != ResultKind::Exact)
        .then_some(score)
}

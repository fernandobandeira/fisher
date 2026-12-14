#![cfg(test)]
//! A fresh go starting on another go's exact root entry.

use std::collections::BTreeMap;

use super::{
    Go, ObservedDepth, RootEntry, TableBound, TestResult, adapter,
    data::{self, Depth, ResultKind, Run},
    measured_budget, move_text,
    observer::Outcome,
    table_for,
};
use crate::move_order::MoveKey;

#[test]
fn a_fresh_go_does_not_start_from_the_previous_gos_depth_four_entry() -> TestResult {
    let _budget = measured_budget(611, 353);
    check(|_, _, _, _| Ok(()))
}

pub(super) fn check(
    mut candidate: impl FnMut(&Go<'_>, u8, &Depth, &ObservedDepth) -> TestResult,
) -> TestResult {
    let runs = data::supplemental_runs()?;
    let [seed, fresh] = runs.as_slice() else {
        return Err("supplemental input needs both the seed and fresh go".into());
    };
    let (&depth, expected) = only_next_depth(seed, fresh)?;
    let mut tables = BTreeMap::new();
    let mut go = Go::new(seed, table_for(seed, &mut tables)?)?;
    for (&depth, expected) in &seed.depths {
        check_depth(&mut go, depth, expected, &mut candidate)?;
    }
    let offer = expected_start_slot(&go)?;
    tables.insert(seed.name, go.table);

    let mut go = Go::new(fresh, table_for(fresh, &mut tables)?)?;
    assert_eq!(
        go.slot(),
        Some(offer),
        "fresh go precondition: actual slot must hold the staged exact entry"
    );
    assert!(go.last.is_none() && go.order.principal_variation.is_empty());
    assert_eq!(
        adapter::remembered_score(&go.order),
        None,
        "fresh go has a remembered score"
    );
    check_depth(&mut go, depth, expected, |go, depth, expected, observed| {
        assert_eq!(
            observed.slot_before,
            Some(offer),
            "fresh go's slot changed before its first call"
        );
        let root = observed
            .record
            .roots
            .first()
            .ok_or("fresh go did not start a root attempt")?;
        assert_eq!(
            root.before.slot,
            Some(offer),
            "fresh go's first attempt did not start on that slot"
        );
        assert!(
            root.before.remembered_variation.is_empty() && root.before.remembered_score.is_none(),
            "fresh go carried finished memory into its first attempt"
        );
        candidate(go, depth, expected, observed)
    })?;
    Ok(())
}

fn only_next_depth<'a>(seed: &Run, fresh: &'a Run) -> TestResult<(&'a u8, &'a Depth)> {
    assert_eq!(
        seed.table, "empty",
        "supplemental seed must start with empty slots"
    );
    assert_eq!(
        fresh.table.strip_prefix("after "),
        Some(seed.name),
        "missing independently staged predecessor"
    );
    assert_eq!(
        seed.root.position, fresh.root.position,
        "goes must share the staged root"
    );
    let (last, _) = seed
        .depths
        .last_key_value()
        .ok_or("supplemental seed did not finish a depth")?;
    let (first, expected) = fresh
        .depths
        .first_key_value()
        .ok_or("supplemental fresh go starts at no depth")?;
    assert_eq!(fresh.depths.len(), 1, "fresh go must have exactly one call");
    assert_eq!(
        last.checked_add(1),
        Some(*first),
        "the prior go's entry must have depth d−1"
    );
    Ok((first, expected))
}

fn expected_start_slot(go: &Go<'_>) -> TestResult<RootEntry> {
    let (&last, depth) = go
        .run
        .depths
        .last_key_value()
        .ok_or("supplemental seed did not finish a depth")?;
    let offer = depth
        .finish
        .as_ref()
        .and_then(|finish| finish.offer)
        .ok_or("seed has no staged exact offer")?;
    assert_eq!(
        offer.1, last,
        "expected entry was not offered at the seed's last depth"
    );
    assert_eq!(
        go.last_offer,
        Some(offer),
        "seed did not make its final exact offer"
    );
    let place = depth
        .ranks
        .first()
        .ok_or("no staged first move for the seed entry")?;
    let best = go
        .eligible
        .iter()
        .find(|&&movement| move_text(movement) == place.movement)
        .ok_or("staged seed move was not eligible")?;
    Ok(RootEntry {
        depth: offer.1,
        movement: Some(MoveKey::from(best)),
        score: Some((offer.0, TableBound::Exact)),
    })
}

fn check_depth(
    go: &mut Go<'_>,
    depth: u8,
    expected: &Depth,
    candidate: impl FnOnce(&Go<'_>, u8, &Depth, &ObservedDepth) -> TestResult,
) -> TestResult {
    let observed = go.search(depth, None)?;
    let [wanted] = expected.attempts.as_slice() else {
        return Err("supplemental depth has no single staged full attempt".into());
    };
    let root = observed
        .record
        .roots
        .first()
        .ok_or("no actual supplemental root attempt")?;
    let found = observed
        .record
        .attempts
        .get(root.index)
        .ok_or("supplemental root attempt missing")?;
    assert_eq!(
        found.bounds, wanted.bounds,
        "{} depth {depth}: first root bounds",
        go.run.name
    );
    assert_eq!(
        observed.record.roots.len(),
        expected.attempts.len(),
        "extra supplemental attempt"
    );
    let Some(Outcome::Score(score)) = found.outcome else {
        return Err("supplemental attempt did not return a score".into());
    };
    assert_eq!(
        ResultKind::from_score(score, found.bounds),
        wanted.result,
        "supplemental attempt outcome"
    );
    assert_eq!(Some(score), wanted.exact, "supplemental exact score");
    candidate(go, depth, expected, &observed)?;
    go.check_finished(depth, expected, observed)
}

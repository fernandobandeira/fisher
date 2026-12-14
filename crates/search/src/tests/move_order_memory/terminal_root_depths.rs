#![cfg(test)]
//! A stalemate root searched at depth 4 and then at depth 5 with one memory.
//!
//! Staged for fisher-2a6.4 as a case first found in review (D187). The
//! staged terminal check searches the stalemate root once, at depth 1, where
//! a missing depth and a depth below 5 both give full bounds. The worked
//! stalemate start of `expectations/aspiration-windows/worked.tsv` (line 28)
//! has a nonempty variation and tests the origin only. Neither has a finished
//! depth just before the searched one whose principal variation is empty.
//!
//! Expected values, none of them from fisher's search:
//!
//! - `7k/5Q2/6K1/8/8/8/8/8 b - - 0 1` (`roots.tsv` line 91) has no legal
//!   move and Black is not in check, a stalemate (python-chess 1.11.2).
//! - The plain minimax of D35 (`expectations/searchmoves/reference.py`,
//!   with and without `--past-the-horizon`) and `minimax.py` of the staging
//!   give the root no root move, score 0, no variation and 0 nodes at depths
//!   4 and 5. `minimax.terminal` tags the score `stalemate`.
//! - The search's own contract: a root with no legal move finishes with its
//!   score and no variations, and a finished depth replaces the remembered
//!   principal variation (the `FinishedResult` and
//!   `minimax_variations_with_tablebase` documentation). Depth 4 therefore
//!   finishes in this go with the exact score 0 and an empty variation.
//! - The rule of 80c773b8 as `rule.py` writes it. In a fresh go, depth 4 is
//!   full for "depth below 5" and "no finished depth d-1 in this go". After
//!   depth 4, depth 5 is full for "no principal variation at d-1" and "origin
//!   at d-1 not known to be ordinary" (reading 3 of 3f90c89e). The depth-5
//!   reasons do not include "no finished depth d-1 in this go" (03b09e2f: it
//!   means no adjacent finished depth) or "no exact score at d-1". A result of
//!   0 lies strictly inside full bounds, so each depth makes one attempt.
//!
//! The order of the true reasons is not prescribed. Any nonempty set of true
//! reasons without a duplicate passes, as `decision::check_start` accepts.
//! The derivation script and its output are in the staging comment on
//! fisher-2a6.4.

use std::{error::Error, num::NonZeroU8};

use rules::Position;

use crate::{
    FinishedResult, MoveOrderMemory, Score, TranspositionTable, minimax_variations_with_tablebase,
    tests::{
        node_budget::with_node_budget,
        observer::{self, Bypass, Outcome, Reached, Record, RootAttempt, RootReason},
    },
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
const FULL_BOUNDS: (i32, i32) = (-i32::MAX, i32::MAX);

/// What depth `depth` must show and which reasons for full bounds are true there.
struct Expected {
    depth: u8,
    true_reasons: &'static [Bypass],
    remembered_scores: &'static [Option<i32>],
}

/// A fresh go: no depth has finished, so nothing is remembered.
const DEPTH_FOUR: Expected = Expected {
    depth: 4,
    true_reasons: &[Bypass::DepthBelowFive, Bypass::NoPreviousDepth],
    remembered_scores: &[None],
};

/// Depth 4 finished with exact 0 from the stalemate and no variation. A
/// remembered score, where the search keeps one, can only be that 0.
const DEPTH_FIVE: Expected = Expected {
    depth: 5,
    true_reasons: &[Bypass::NoPreviousVariation, Bypass::OtherOrigin],
    remembered_scores: &[None, Some(0)],
};

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_stalemate_root_finished_at_depth_four_starts_depth_five_with_full_bounds() -> TestResult {
    let root = Position::from_fen(STALEMATE)?;
    assert!(
        root.legal_moves().is_empty() && !root.is_in_check(),
        "the root is a stalemate"
    );
    let mut memory = MoveOrderMemory::default();
    let mut table = TranspositionTable::with_entries(0);
    for expected in [DEPTH_FOUR, DEPTH_FIVE] {
        let (found, record) = search(&root, expected.depth, &mut memory, &mut table);
        let (result, hits) = found?;
        check_result(&expected, result.as_ref(), hits, &record);
        check_root_attempt(&expected, &record)?;
    }
    Ok(())
}

fn search(
    root: &Position,
    depth: u8,
    memory: &mut MoveOrderMemory,
    table: &mut TranspositionTable,
) -> (std::io::Result<(Option<FinishedResult>, u64)>, Record) {
    observer::observe_root(root, || {
        let mut stop = observer::asking(with_node_budget(|| false));
        minimax_variations_with_tablebase(
            root,
            &[],
            depth,
            NonZeroU8::MIN,
            memory,
            (table, None),
            &mut stop,
        )
    })
}

fn check_result(expected: &Expected, result: Option<&FinishedResult>, hits: u64, record: &Record) {
    let depth = expected.depth;
    assert_eq!(
        result,
        Some(&FinishedResult {
            score: Score::Centipawns(0),
            nodes: 0,
            selective_depth: 0,
            variations: Vec::new(),
        }),
        "depth {depth} finishes on the stalemate"
    );
    assert_eq!(hits, 0, "depth {depth} has no tables to probe");
    assert!(
        record.plays.is_empty() && record.probe_calls.is_empty(),
        "depth {depth} has no move to play and nothing to probe"
    );
}

fn check_root_attempt(expected: &Expected, record: &Record) -> TestResult {
    let depth = expected.depth;
    let [root] = record.roots.as_slice() else {
        return Err(format!(
            "depth {depth}: one root attempt expected, observed {}",
            record.roots.len()
        )
        .into());
    };
    let attempt = record
        .attempts
        .get(root.index)
        .ok_or_else(|| format!("depth {depth}: the root attempt is not recorded"))?;
    assert_eq!(
        (attempt.parent, attempt.reached, attempt.ply),
        (None, Reached::Root, 0),
        "depth {depth}: the attempt searches the root"
    );
    assert_eq!(
        (attempt.bounds, attempt.remaining),
        (FULL_BOUNDS, usize::from(depth)),
        "depth {depth}: full bounds at the requested depth"
    );
    assert_eq!(
        attempt.outcome,
        Some(Outcome::Score(0)),
        "depth {depth}: the attempt returns the stalemate's 0"
    );
    check_root_state(expected, root)?;
    check_bypass(depth, &root.reason, expected.true_reasons)
}

fn check_root_state(expected: &Expected, root: &RootAttempt) -> TestResult {
    let depth = expected.depth;
    assert!(
        !root.ranked && !root.has_variation,
        "depth {depth}: an unranked root with no variation"
    );
    assert!(
        root.before.remembered_variation.is_empty(),
        "depth {depth}: the previous variation is empty, found {:?}",
        root.before.remembered_variation
    );
    if expected
        .remembered_scores
        .contains(&root.before.remembered_score)
    {
        Ok(())
    } else {
        Err(format!(
            "depth {depth}: remembered score {:?}, expected one of {:?}",
            root.before.remembered_score, expected.remembered_scores
        )
        .into())
    }
}

fn check_bypass(depth: u8, found: &RootReason, true_reasons: &[Bypass]) -> TestResult {
    let RootReason::Bypass(grounds) = found else {
        return Err(
            format!("depth {depth}: full bounds need a bypass reason, got {found:?}").into(),
        );
    };
    if grounds.is_empty() {
        return Err(format!("depth {depth}: full bounds with no bypass reason").into());
    }
    for (index, ground) in grounds.iter().enumerate() {
        if !true_reasons.contains(ground) {
            return Err(format!(
                "depth {depth}: false bypass reason {ground:?}, true reasons are {true_reasons:?}"
            )
            .into());
        }
        if grounds
            .get(..index)
            .is_some_and(|earlier| earlier.contains(ground))
        {
            return Err(format!("depth {depth}: duplicate bypass reason {ground:?}").into());
        }
    }
    Ok(())
}

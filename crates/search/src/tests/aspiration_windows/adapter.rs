#![cfg(test)]
//! The bindings to retained search, replaced when the real rule is activated.

use super::{FULL_BOUNDS, ResultKind, TestResult, decision::Start, worked};
use crate::{MoveOrderMemory, tests::observer::RootReason};

pub(super) const HAS_REMEMBERED_SCORE: bool = false;

/// No prior score is stored by retained search.
pub(super) const fn remembered_score(_: &MoveOrderMemory) -> Option<i32> {
    None
}

// The retained root has no decision function. These adapters reproduce the
// unconditional full bounds witnessed for every one of its real searches.
// In .4 supply the actual start and widening decisions, using the same inputs
// and leaving `check` byte for byte as staged.
pub(super) fn worked_controls() -> TestResult {
    worked::check(
        |Start {
             depth,
             requested,
             clipped,
             ranked,
             previous,
         }| {
            let _ = (depth, requested, clipped, ranked, previous);
            Ok(RootReason::Retained)
        },
        |_, _| Ok(vec![(FULL_BOUNDS, ResultKind::Exact)]),
        |previous, tied| {
            let kept = tied
                .iter()
                .copied()
                .find(|&(movement, _)| Some(movement) == previous)
                .or_else(|| tied.first().copied())
                .ok_or("no tied moves")?;
            Ok((kept, RootReason::Retained))
        },
        |_, _| Ok(RootReason::Retained),
    )
}

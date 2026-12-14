#![cfg(test)]
//! Check the actual decision against the independent start and retry conditions.

use super::{TestResult, data::ExpectedAttempt, typed_score};
use crate::{
    Score,
    tests::observer::{Bypass, RootReason},
};

pub(super) struct Previous {
    pub(super) depth: u8,
    pub(super) score: Option<i32>,
    pub(super) origin: &'static str,
    pub(super) variation: bool,
}

pub(super) struct Start {
    pub(super) depth: u8,
    pub(super) requested: u8,
    pub(super) clipped: u8,
    pub(super) ranked: bool,
    pub(super) previous: Option<Previous>,
}

pub(super) fn check_start(input: &Start, narrow: bool, found: &RootReason) -> TestResult {
    if narrow {
        return check_reason(found, &RootReason::Narrow);
    }
    let RootReason::Bypass(grounds) = found else {
        return Err(format!("full bounds need an observed bypass reason, got {found:?}").into());
    };
    if grounds.is_empty() {
        return Err("full bounds have an empty bypass reason".into());
    }
    for (index, &ground) in grounds.iter().enumerate() {
        if !applies(input, ground) {
            return Err(format!("false or irrelevant bypass reason {ground:?}").into());
        }
        if grounds
            .get(..index)
            .is_some_and(|earlier| earlier.contains(&ground))
        {
            return Err(format!("duplicate bypass reason {ground:?}").into());
        }
    }
    Ok(())
}

fn applies(input: &Start, reason: Bypass) -> bool {
    let adjacent = input
        .previous
        .as_ref()
        .filter(|previous| previous.depth.checked_add(1) == Some(input.depth));
    match reason {
        Bypass::DepthBelowFive => input.depth < 5,
        Bypass::SeveralRequested => input.requested > 1,
        Bypass::Ranked => input.ranked,
        Bypass::NoPreviousDepth => adjacent.is_none(),
        Bypass::NoPreviousVariation => adjacent.is_some_and(|previous| !previous.variation),
        Bypass::NoPreviousScore => adjacent.is_some_and(|previous| previous.score.is_none()),
        Bypass::PreviousMate => adjacent
            .and_then(|previous| previous.score)
            .is_some_and(|score| matches!(typed_score(score), Score::Mate { .. })),
        Bypass::PreviousTableScore => {
            adjacent.is_some_and(|previous| matches!(previous.origin, "tb-exact" | "tb-bound"))
        }
        Bypass::UnresolvedOrigin => {
            adjacent.is_some_and(|previous| previous.origin == "unresolved")
        }
        Bypass::OtherOrigin => adjacent
            .is_some_and(|previous| matches!(previous.origin, "second-occurrence" | "stalemate")),
    }
}

pub(super) fn staged_start(narrow: bool, reasons: &str) -> TestResult<RootReason> {
    if narrow {
        assert_eq!(reasons, "-", "a narrow start has no bypass reasons");
        return Ok(RootReason::Narrow);
    }
    let reasons = reasons
        .split("; ")
        .map(|reason| match reason {
            "depth below 5" => Ok(Bypass::DepthBelowFive),
            "more than one variation requested" => Ok(Bypass::SeveralRequested),
            "tablebase rank at the root" => Ok(Bypass::Ranked),
            "no finished depth d-1 in this go" => Ok(Bypass::NoPreviousDepth),
            "no principal variation at d-1" => Ok(Bypass::NoPreviousVariation),
            "no exact score at d-1" => Ok(Bypass::NoPreviousScore),
            "mate distance at d-1" => Ok(Bypass::PreviousMate),
            "tablebase score at d-1" => Ok(Bypass::PreviousTableScore),
            "origin of the selected score at d-1 unresolved" => Ok(Bypass::UnresolvedOrigin),
            "origin at d-1 not known to be ordinary" => Ok(Bypass::OtherOrigin),
            other => Err(format!("unknown staged bypass reason {other:?}").into()),
        })
        .collect::<TestResult<_>>()?;
    Ok(RootReason::Bypass(reasons))
}

pub(super) fn check_attempt_reason(
    input: &Start,
    wanted: &ExpectedAttempt,
    found: &RootReason,
) -> TestResult {
    if let Some(reasons) = wanted.reason.strip_prefix("full: ") {
        check_start(input, false, &staged_start(false, reasons)?)?;
        return check_start(input, false, found);
    }
    let expected = match wanted.reason {
        "narrow start" => RootReason::Narrow,
        "after fail-low" => RootReason::AfterFailLow { second: false },
        "after fail-low, second failure" => RootReason::AfterFailLow { second: true },
        "after fail-high" => RootReason::AfterFailHigh { second: false },
        "after fail-high, second failure" => RootReason::AfterFailHigh { second: true },
        other => return Err(format!("unknown staged start or retry reason {other:?}").into()),
    };
    check_reason(found, &expected)
}

fn check_reason(found: &RootReason, expected: &RootReason) -> TestResult {
    if found == expected {
        Ok(())
    } else {
        Err(format!("observed decision {found:?}, expected {expected:?}").into())
    }
}

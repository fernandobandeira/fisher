#![cfg(test)]
//! Bind the staged controls to the search's decisions and finished depth.

use super::{ResultKind, TestResult, decision::Previous, worked};
use crate::{
    MoveOrderMemory, PreviousDepth, RequestedVariations, ScoreOrigin, Window, WindowFailure,
    aspiration_start, mate_within_depth_or_centipawns, observed_start, root_tie_order,
    tests::{observer::RootReason, root_score},
};

pub(super) const HAS_REMEMBERED_SCORE: bool = true;

pub(super) fn remembered_score(memory: &MoveOrderMemory) -> Option<i32> {
    memory
        .previous_depth
        .map(|previous| root_score(previous.score))
}

pub(super) fn worked_controls() -> TestResult {
    worked::check(
        |input| {
            observe_start(
                input.depth,
                input.requested,
                input.clipped,
                input.ranked,
                input.previous.as_ref(),
            )
        },
        |centre, score| {
            let mut attempts = Vec::new();
            let mut window = Window::Narrow(centre);
            loop {
                let Some((wider, failure)) = window.retry(score) else {
                    attempts.push((window.bounds(), ResultKind::Exact));
                    return Ok(attempts);
                };
                let kind = match failure {
                    WindowFailure::Low => ResultKind::FailLow,
                    WindowFailure::High => ResultKind::FailHigh,
                };
                attempts.push((window.bounds(), kind));
                window = wider;
            }
        },
        |previous, tied| {
            let previous = tied
                .iter()
                .position(|&(movement, _)| Some(movement) == previous);
            let (_, kept) = tied
                .iter()
                .copied()
                .enumerate()
                .min_by_key(|&(index, _)| root_tie_order(index, previous))
                .ok_or("no tied moves")?;
            Ok((kept, selected_start(kept.1)?))
        },
        |_, selected| selected_start(selected),
    )
}

fn selected_start(origin: &'static str) -> TestResult<RootReason> {
    observe_start(
        5,
        1,
        1,
        false,
        Some(&Previous {
            depth: 4,
            score: Some(0),
            origin,
            variation: true,
        }),
    )
}

fn observe_start(
    depth: u8,
    requested: u8,
    clipped: u8,
    ranked: bool,
    previous: Option<&Previous>,
) -> TestResult<RootReason> {
    let has_variation = previous.is_some_and(|previous| previous.variation);
    let previous = previous
        .map(|previous| {
            Ok::<_, &'static str>(PreviousDepth {
                depth: previous.depth,
                score: mate_within_depth_or_centipawns(
                    previous.score.ok_or("finished depth must have a score")?,
                    u8::MAX,
                ),
                origin: match previous.origin {
                    "eval" => ScoreOrigin::Evaluation,
                    "rule" => ScoreOrigin::DrawByRule,
                    "tb-exact" | "tb-bound" => ScoreOrigin::Tablebase,
                    "mate" | "stalemate" => ScoreOrigin::Terminal,
                    "second-occurrence" => ScoreOrigin::SecondOccurrence,
                    "unresolved" => ScoreOrigin::Unresolved,
                    _ => return Err("unknown worked score origin"),
                },
            })
        })
        .transpose()?;
    Ok(observed_start(aspiration_start(
        depth,
        RequestedVariations {
            requested: usize::from(requested),
            clipped: usize::from(clipped),
        },
        ranked,
        previous,
        has_variation,
    )))
}

#![cfg(test)]
//! Root attempts of real searches that the synthetic checks of equality and
//! origin do not reach.
//!
//! Staged for fisher-2a6.4 as cases first found in review (D187). The worked
//! cases test the decision to retry and the classification of a source apart
//! from the search that acts on them. Here the real search must act on them:
//!
//! - At depth 5 a wider attempt returns exactly its lower bound, or exactly
//!   its upper bound. Each is a failure, and the depth is searched again at
//!   full bounds. A search that publishes the wider return passes the
//!   decision checks and fails here.
//! - Depth 5 finishes at 0 on a second occurrence after the root, which is
//!   not a draw by rule, so depth 6 starts at full bounds. After earlier
//!   positions that make the same line a third occurrence, a draw by rule,
//!   depth 6 starts narrow about 0.
//!
//! Expected values, none of them from fisher's search:
//!
//! - Root scores and their origins at every depth: `minimax.py` of
//!   `expectations/aspiration-windows` (D35 rules, the `PeSTO` evaluation, D119,
//!   D121, past the horizon), on python-chess 1.11.2. Cross-checked against
//!   the exhaustive plain minimax of `expectations/searchmoves/reference.py`
//!   with D121 added as `expectations/past-the-horizon/second-occurrence.py`
//!   adds it. The origin is the union over every optimal variation of every
//!   best root move, so it does not depend on which variation the search
//!   selects.
//! - Starts, bounds and retries: `rule.py`, the rule of 80c773b8, with the
//!   readings of 3f90c89e (reading 3: a second occurrence is not ordinary),
//!   f60759f3 (the selected variation's source) and 03b09e2f (the fail-soft
//!   return of a failed attempt). The reasons are named as
//!   `aspiration_windows::decision` names them.
//! - The best move at each depth: the only best root move, or under D73 the
//!   previous finished best move while it is still equal best.
//! - A failed attempt's return is not staged, only the side of its bound it
//!   must lie on. A fail-soft return at or below a lower bound is at least
//!   the exact score, and one at or above an upper bound is at most the exact
//!   score. Where the exact score equals the bound, the return is that bound.
//!
//! The budgets are callback asks measured on 7ca0f9c8, used with the
//! existing fourfold test budget. They are not expected values.
//!
//! The derivation script and its output are in the staging comment on
//! fisher-2a6.4.

use std::{error::Error, num::NonZeroU8};

use rules::Position;

use crate::{
    FinishedResult, MoveOrderMemory, Score, TranspositionTable, minimax_variations_with_tablebase,
    play_legal_move,
    tests::{
        comparison::move_text,
        node_budget::{measured_budget, with_node_budget},
        observer::{self, Bypass, Outcome, Reached, Record, RootReason},
    },
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const FULL: (i32, i32) = (-i32::MAX, i32::MAX);
const FIRST: &[Bypass] = &[Bypass::DepthBelowFive, Bypass::NoPreviousDepth];
const BELOW_FIVE: &[Bypass] = &[Bypass::DepthBelowFive];

/// How an attempt starts: full bounds for any nonempty set of these true
/// reasons without a duplicate, or exactly this reason.
enum Start {
    Full(&'static [Bypass]),
    Exactly(RootReason),
}

struct Attempt {
    start: Start,
    bounds: (i32, i32),
    /// The least and the greatest return allowed, both included.
    returns: (i32, i32),
}

struct Depth {
    depth: u8,
    score: i32,
    best: &'static str,
    attempts: Vec<Attempt>,
}

/// How the last position of a finished depth's variation repeats.
#[derive(Clone, Copy, Debug)]
enum Ending {
    /// Its second occurrence, both after the root (D121).
    SecondAfterTheRoot,
    /// Its third occurrence, counting the earlier positions and the root.
    Third,
}

fn full(reasons: &'static [Bypass], score: i32) -> Vec<Attempt> {
    vec![Attempt {
        start: Start::Full(reasons),
        bounds: FULL,
        returns: (score, score),
    }]
}

fn depth(depth: u8, score: i32, best: &'static str, attempts: Vec<Attempt>) -> Depth {
    Depth {
        depth,
        score,
        best,
        attempts,
    }
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_wider_attempt_equal_to_its_lower_bound_is_searched_again_at_full_bounds() -> TestResult {
    let _budget = measured_budget(4_124, 3_609);
    // Depth 4 finishes at -29 with a2b3. Depth 5 is -157: a2b3 and a6a7 tie,
    // and D73 keeps a2b3. -157 is -29 - 128, the wider lower bound.
    let depths = [
        depth(1, 59, "a6a7", full(FIRST, 59)),
        depth(2, 49, "a6a7", full(BELOW_FIVE, 49)),
        depth(3, 18, "a2b3", full(BELOW_FIVE, 18)),
        depth(4, -29, "a2b3", full(BELOW_FIVE, -29)),
        depth(
            5,
            -157,
            "a2b3",
            vec![
                Attempt {
                    start: Start::Exactly(RootReason::Narrow),
                    bounds: (-61, 3),
                    returns: (-157, -61),
                },
                Attempt {
                    start: Start::Exactly(RootReason::AfterFailLow { second: false }),
                    bounds: (-157, 99),
                    returns: (-157, -157),
                },
                Attempt {
                    start: Start::Exactly(RootReason::AfterFailLow { second: true }),
                    bounds: FULL,
                    returns: (-157, -157),
                },
            ],
        ),
    ];
    go("2k5/6p1/P7/8/6p1/8/K7/8 w - - 0 1", &[], &depths, None)
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_wider_attempt_equal_to_its_upper_bound_is_searched_again_at_full_bounds() -> TestResult {
    let _budget = measured_budget(5_058, 4_215);
    // Depth 4 finishes at 806. Depth 5 is 934, 806 + 128, the wider upper
    // bound. h7h8q is the only best move at every depth.
    let depths = [
        depth(1, 657, "h7h8q", full(FIRST, 657)),
        depth(2, 797, "h7h8q", full(BELOW_FIVE, 797)),
        depth(3, 797, "h7h8q", full(BELOW_FIVE, 797)),
        depth(4, 806, "h7h8q", full(BELOW_FIVE, 806)),
        depth(
            5,
            934,
            "h7h8q",
            vec![
                Attempt {
                    start: Start::Exactly(RootReason::Narrow),
                    bounds: (774, 838),
                    returns: (838, 934),
                },
                Attempt {
                    start: Start::Exactly(RootReason::AfterFailHigh { second: false }),
                    bounds: (678, 934),
                    returns: (934, 934),
                },
                Attempt {
                    start: Start::Exactly(RootReason::AfterFailHigh { second: true }),
                    bounds: FULL,
                    returns: (934, 934),
                },
            ],
        ),
    ];
    go("6K1/7P/4p3/8/8/8/7p/3k4 w - - 0 1", &[], &depths, None)
}

const REPEATING: &str = "6k1/5pp1/8/5P2/8/8/rr6/3Q3K w - - 0 1";

/// Depths 1 to 5 of the repeating root, with or without the earlier cycle:
/// the cycle changes no score and no best move there, only the origin of 0.
fn repeating_depths() -> Vec<Depth> {
    vec![
        depth(1, -156, "d1d6", full(FIRST, -156)),
        depth(2, -169, "d1d8", full(BELOW_FIVE, -169)),
        depth(3, -142, "d1d8", full(BELOW_FIVE, -142)),
        depth(4, -177, "d1d8", full(BELOW_FIVE, -177)),
        depth(
            5,
            0,
            "d1d8",
            vec![
                Attempt {
                    start: Start::Exactly(RootReason::Narrow),
                    bounds: (-209, -145),
                    returns: (-145, 0),
                },
                Attempt {
                    start: Start::Exactly(RootReason::AfterFailHigh { second: false }),
                    bounds: (-305, -49),
                    returns: (-49, 0),
                },
                Attempt {
                    start: Start::Exactly(RootReason::AfterFailHigh { second: true }),
                    bounds: FULL,
                    returns: (0, 0),
                },
            ],
        ),
    ]
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_second_occurrence_at_zero_starts_the_next_depth_at_full_bounds() -> TestResult {
    let _budget = measured_budget(17_786, 8_997);
    // Every optimal variation at depths 5 and 6 ends on a second occurrence
    // after the root. It is not a draw by rule, so depth 6 is full for that
    // origin alone.
    let mut depths = repeating_depths();
    depths.push(depth(6, 0, "d1d8", full(&[Bypass::OtherOrigin], 0)));
    go(
        REPEATING,
        &[],
        &depths,
        Some((5, Ending::SecondAfterTheRoot)),
    )
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_third_occurrence_at_zero_starts_the_next_depth_narrow() -> TestResult {
    let _budget = measured_budget(16_761, 8_112);
    // The cycle d1d8 g8h7 d8d1 h7g8 returns to the root. Every optimal
    // variation at depths 5 and 6 then ends on a third occurrence, a draw by
    // rule, so depth 6 starts at (-32, 32) and finishes inside.
    let mut depths = repeating_depths();
    depths.push(depth(
        6,
        0,
        "d1d8",
        vec![Attempt {
            start: Start::Exactly(RootReason::Narrow),
            bounds: (-32, 32),
            returns: (0, 0),
        }],
    ));
    go(
        REPEATING,
        &["d1d8", "g8h7", "d8d1", "h7g8"],
        &depths,
        Some((5, Ending::Third)),
    )
}

/// Searches `depths` in order in one go from `fen` after `cycle`, with one
/// memory, one requested variation, no table slots and no Syzygy.
fn go(fen: &str, cycle: &[&str], depths: &[Depth], ending: Option<(u8, Ending)>) -> TestResult {
    let (root, earlier) = root_after(fen, cycle)?;
    let mut memory = MoveOrderMemory::default();
    let mut table = TranspositionTable::with_entries(0);
    for expected in depths {
        let (found, record) = search(&root, &earlier, expected.depth, &mut memory, &mut table);
        let (result, _) = found?;
        let result = result.ok_or_else(|| format!("depth {} did not finish", expected.depth))?;
        check_attempts(expected, &record)?;
        check_result(expected, &result)?;
        if let Some((at, ending)) = ending
            && at == expected.depth
        {
            check_ending(&root, &earlier, &result, ending)?;
        }
    }
    Ok(())
}

fn root_after(fen: &str, cycle: &[&str]) -> TestResult<(Position, Vec<Position>)> {
    let mut root = Position::from_fen(fen)?;
    let mut earlier = Vec::new();
    for &text in cycle {
        earlier.push(root);
        root = play_text(&root, text)?;
    }
    Ok((root, earlier))
}

fn play_text(position: &Position, text: &str) -> TestResult<Position> {
    let movement = position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{text} is not legal"))?;
    Ok(play_legal_move(position, movement))
}

fn search(
    root: &Position,
    earlier: &[Position],
    depth: u8,
    memory: &mut MoveOrderMemory,
    table: &mut TranspositionTable,
) -> (std::io::Result<(Option<FinishedResult>, u64)>, Record) {
    observer::observe_root(root, || {
        let mut stop = observer::asking(with_node_budget(|| false));
        minimax_variations_with_tablebase(
            root,
            earlier,
            depth,
            NonZeroU8::MIN,
            memory,
            (table, None),
            &mut stop,
        )
    })
}

fn check_result(expected: &Depth, result: &FinishedResult) -> TestResult {
    let depth = expected.depth;
    assert_eq!(
        result.score,
        Score::Centipawns(expected.score),
        "depth {depth}: finished score"
    );
    let [(score, variation)] = result.variations.as_slice() else {
        return Err(format!(
            "depth {depth}: one variation expected, found {}",
            result.variations.len()
        )
        .into());
    };
    assert_eq!(
        *score,
        Score::Centipawns(expected.score),
        "depth {depth}: score of the variation"
    );
    let first = variation
        .first()
        .map(|&movement| move_text(movement))
        .ok_or_else(|| format!("depth {depth}: empty variation"))?;
    assert_eq!(first, expected.best, "depth {depth}: best move");
    Ok(())
}

fn check_attempts(expected: &Depth, record: &Record) -> TestResult {
    let depth = expected.depth;
    let found: Vec<_> = record
        .roots
        .iter()
        .map(|root| {
            record.attempts.get(root.index).map_or_else(
                || "unrecorded".to_owned(),
                |attempt| {
                    format!(
                        "{:?} at {:?}: {:?}",
                        root.reason, attempt.bounds, attempt.outcome
                    )
                },
            )
        })
        .collect();
    if found.len() != expected.attempts.len() {
        return Err(format!(
            "depth {depth}: {} root attempts expected, observed {found:?}",
            expected.attempts.len()
        )
        .into());
    }
    for (number, (root, wanted)) in record.roots.iter().zip(&expected.attempts).enumerate() {
        let place = format!("depth {depth} attempt {}", number + 1);
        let attempt = record
            .attempts
            .get(root.index)
            .ok_or_else(|| format!("{place}: not recorded"))?;
        assert_eq!(
            (attempt.parent, attempt.reached, attempt.ply),
            (None, Reached::Root, 0),
            "{place}: searches the root"
        );
        assert_eq!(
            (attempt.bounds, attempt.remaining),
            (wanted.bounds, usize::from(depth)),
            "{place}: bounds and remaining depth; observed {found:?}"
        );
        let (least, greatest) = wanted.returns;
        match attempt.outcome {
            Some(Outcome::Score(value)) if (least..=greatest).contains(&value) => {}
            other => {
                return Err(format!(
                    "{place}: return {other:?}, expected a score from {least} to {greatest}"
                )
                .into());
            }
        }
        check_start(&place, &wanted.start, &root.reason)?;
    }
    Ok(())
}

fn check_start(place: &str, wanted: &Start, found: &RootReason) -> TestResult {
    let true_reasons = match wanted {
        Start::Exactly(reason) if reason == found => return Ok(()),
        Start::Exactly(reason) => {
            return Err(format!("{place}: observed {found:?}, expected {reason:?}").into());
        }
        Start::Full(true_reasons) => true_reasons,
    };
    let RootReason::Bypass(grounds) = found else {
        return Err(format!("{place}: full bounds need a bypass reason, got {found:?}").into());
    };
    if grounds.is_empty() {
        return Err(format!("{place}: full bounds with no bypass reason").into());
    }
    for (index, ground) in grounds.iter().enumerate() {
        if !true_reasons.contains(ground) {
            return Err(format!(
                "{place}: false bypass reason {ground:?}, true reasons are {true_reasons:?}"
            )
            .into());
        }
        if grounds
            .get(..index)
            .is_some_and(|before| before.contains(ground))
        {
            return Err(format!("{place}: duplicate bypass reason {ground:?}").into());
        }
    }
    Ok(())
}

/// The variation of the finished depth ends on the repetition that gives its
/// 0, whichever optimal variation the search selected.
fn check_ending(
    root: &Position,
    earlier: &[Position],
    result: &FinishedResult,
    ending: Ending,
) -> TestResult {
    let variation = result
        .variations
        .first()
        .map(|(_, moves)| moves.as_slice())
        .unwrap_or_default();
    let mut after_root = Vec::with_capacity(variation.len());
    let mut position = *root;
    for &movement in variation {
        if !position.legal_moves().contains(&movement) {
            return Err(format!("{} is not legal in the variation", move_text(movement)).into());
        }
        position = play_legal_move(&position, movement);
        after_root.push(position.position_hash());
    }
    let (last, before) = after_root.split_last().ok_or("the variation is empty")?;
    let after = before.iter().filter(|&hash| hash == last).count();
    let earlier_or_root = earlier
        .iter()
        .chain(std::iter::once(root))
        .filter(|position| position.position_hash() == *last)
        .count();
    let moves: Vec<_> = variation
        .iter()
        .map(|&movement| move_text(movement))
        .collect();
    let holds = match ending {
        Ending::SecondAfterTheRoot => (after, earlier_or_root) == (1, 0),
        Ending::Third => after + earlier_or_root == 2,
    };
    if holds {
        Ok(())
    } else {
        Err(format!(
            "{moves:?} does not end on a {ending:?} repetition: {after} earlier after the root, \
             {earlier_or_root} among the earlier positions and the root"
        )
        .into())
    }
}

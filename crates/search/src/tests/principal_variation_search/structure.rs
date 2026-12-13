#![cfg(test)]
//! The rule of fisher-2a6, judged at every node of an observed search from
//! what the record shows, without staged scores: the bounds each search of
//! a move was entered with, against the node's own bounds and the results
//! of the searches before it.
//!
//! The root depth of a node is its ply plus its remaining depth (exact
//! while the search neither extends nor reduces; the coordinator accepted
//! this reading on 2026-12-13). Below it:
//!
//! - At the root, every root move is searched once, with a lower bound of
//!   `-i32::MAX` from the reply's side (the root keeps its own loop).
//! - At a node of root depth 1 or 2, every move is searched once, between
//!   the effective lower bound `L` and `beta`, as on main.
//! - At a node of root depth 3 or more, the first move is searched between
//!   the node's bounds; a later move between `L` and `L + 1` when
//!   `L + 1 < beta`, then again between `L` and `beta`, at the same
//!   remaining depth, exactly when the first result lies strictly between
//!   `L` and `beta`; and once between `L` and `beta` when `L + 1 >= beta`.
//! - `L` is the greater of the node's lower bound and the best result so
//!   far, or one less than that when the best result so far is above the
//!   node's lower bound (the tie allowance of `BestReply::wins_tie`, whose
//!   inputs the record does not hold). A result at or above `beta` ends the
//!   node.
//!
//! A move drawn by rule is played and never searched, so it has no
//! attempt; its result is 0. A node whose search found a tablebase answer
//! before its first move may have raised its lower bound by an amount the
//! record does not hold: it is not judged here and is counted apart
//! (`tablebase-bound.tsv` stages one such node with its bound).

use std::collections::BTreeSet;

use super::{
    TestResult,
    observer::{Attempt, Outcome, Reached, Record},
    traces::{Trace, some_move},
};

/// What the check saw across the nodes it judged.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Coverage {
    /// Later moves judged.
    pub(super) later: usize,
    /// The plies of the nodes where a later move was asked about with
    /// bounds one point apart.
    pub(super) narrowed_at: BTreeSet<u8>,
    /// Narrow searches at a node with one ply left before quiescence
    /// search.
    pub(super) narrowed_last: usize,
    /// Second searches.
    pub(super) again: usize,
    /// Narrow searches whose result needed no second search.
    pub(super) settled: usize,
    /// Moves searched once between `L` and `beta` because `L + 1 >= beta`.
    pub(super) one_point_left: usize,
    /// Nodes not judged because a tablebase answer came before their moves.
    pub(super) probed: usize,
}

fn score(attempt: &Attempt) -> Option<i32> {
    match attempt.outcome {
        Some(Outcome::Score(value)) => Some(value),
        _ => None,
    }
}

/// The record's moves at the root and every node below it follow the rule.
pub(super) fn check_structure(record: &Record) -> Result<Coverage, String> {
    let mut coverage = Coverage::default();
    check_root(record)?;
    for (number, attempt) in record.attempts.iter().enumerate() {
        if attempt.remaining == 0 || attempt.outcome == Some(Outcome::Tablebase) {
            continue;
        }
        check_node(record, number, &mut coverage)
            .map_err(|error| format!("node {number} at ply {}: {error}", attempt.ply))?;
    }
    Ok(coverage)
}

/// The attempts of each move played from `reached` inside `parent`.
fn searches_of_moves(record: &Record, parent: Option<usize>, moves: &[usize]) -> Vec<Vec<usize>> {
    let children = record.children(parent);
    moves
        .iter()
        .map(|&play| {
            children
                .iter()
                .copied()
                .filter(|&child| {
                    record
                        .attempts
                        .get(child)
                        .is_some_and(|attempt| attempt.reached == Reached::By(play))
                })
                .collect()
        })
        .collect()
}

fn check_root(record: &Record) -> Result<(), String> {
    let moves: Vec<usize> = (0..record.plays.len())
        .filter(|&place| {
            record
                .plays
                .get(place)
                .is_some_and(|play| play.from == Reached::Root && play.attempt.is_none())
        })
        .collect();
    for (play, searches) in moves.iter().zip(searches_of_moves(record, None, &moves)) {
        if searches.len() > 1 {
            return Err(format!(
                "root move {play} searched {} times",
                searches.len()
            ));
        }
        if let Some(attempt) = searches
            .first()
            .and_then(|&first| record.attempts.get(first))
            && attempt.bounds.0 != -i32::MAX
        {
            return Err(format!(
                "root move {play} entered with {:?}, not from -i32::MAX",
                attempt.bounds
            ));
        }
    }
    Ok(())
}

/// The effective lower bounds a later move may be asked about from.
fn allowed(alpha: i32, best: Option<i32>) -> Vec<i32> {
    let most = best.map_or(alpha, |best| best.max(alpha));
    if best.is_some_and(|best| best > alpha) {
        vec![most, most - 1]
    } else {
        vec![most]
    }
}

fn check_node(record: &Record, node: usize, coverage: &mut Coverage) -> Result<(), String> {
    let Some(searched) = record.attempts.get(node) else {
        return Ok(());
    };
    let (alpha, beta) = searched.bounds;
    let narrows = usize::from(searched.ply) + searched.remaining >= 3;
    let moves = record.moves_of(node);
    let searches = searches_of_moves(record, Some(node), &moves);
    if let Some(&first) = searches.iter().flatten().next()
        && record
            .attempts
            .get(first)
            .is_some_and(|child| child.entry.tablebase_hits != searched.entry.tablebase_hits)
    {
        coverage.probed += 1;
        return Ok(());
    }
    let mut best: Option<i32> = None;
    for (number, attempts) in searches.iter().enumerate() {
        let children: Vec<&Attempt> = attempts
            .iter()
            .filter_map(|&child| record.attempts.get(child))
            .collect();
        if children
            .iter()
            .any(|child| child.remaining + 1 != searched.remaining)
        {
            return Err(format!("move {number} searched at another remaining depth"));
        }
        let result = if number == 0 {
            check_first(&children, (alpha, beta))?
        } else {
            coverage.later += 1;
            check_later(
                &children,
                (alpha, beta),
                best,
                (narrows, searched.ply, searched.remaining),
                coverage,
            )
            .map_err(|error| format!("move {number}: {error}"))?
        };
        let Some(result) = result else {
            return Ok(());
        };
        if result >= beta && number + 1 < searches.len() {
            return Err(format!("move {number} reached beta and the node went on"));
        }
        best = Some(best.map_or(result, |best| best.max(result)));
    }
    Ok(())
}

/// The first move: once, between the node's bounds. Its result from the
/// node's side, or `None` when it was interrupted.
fn check_first(children: &[&Attempt], (alpha, beta): (i32, i32)) -> Result<Option<i32>, String> {
    match children {
        [] => Ok(Some(0)),
        [first] if first.bounds == (-beta, -alpha) => Ok(score(first).map(|value| -value)),
        [first] => Err(format!(
            "the first move entered with {:?}, the node's bounds are {:?}",
            first.bounds,
            (alpha, beta)
        )),
        _ => Err(format!("the first move searched {} times", children.len())),
    }
}

fn check_later(
    children: &[&Attempt],
    (alpha, beta): (i32, i32),
    best: Option<i32>,
    (narrows, ply, remaining): (bool, u8, usize),
    coverage: &mut Coverage,
) -> Result<Option<i32>, String> {
    let Some((first, again)) = children.split_first() else {
        return Ok(Some(0));
    };
    let low = -first.bounds.1;
    let lows = allowed(alpha, best);
    if !lows.contains(&low) {
        return Err(format!(
            "entered with {:?}: its lower bound {low} is not one of {lows:?} (bounds {:?}, best \
             {best:?})",
            first.bounds,
            (alpha, beta)
        ));
    }
    let room = i64::from(low) + 1 < i64::from(beta);
    if !narrows || !room {
        if first.bounds.0 != -beta || !again.is_empty() {
            return Err(format!(
                "searched {} times, first with {:?}; the rule asks for {:?} once",
                children.len(),
                first.bounds,
                (-beta, -low)
            ));
        }
        coverage.one_point_left += usize::from(narrows);
        return Ok(score(first).map(|value| -value));
    }
    if i64::from(first.bounds.0) != -(i64::from(low) + 1) {
        return Err(format!(
            "entered with {:?}; the rule asks first for {:?}",
            first.bounds,
            (-(low + 1), -low)
        ));
    }
    coverage.narrowed_at.insert(ply);
    coverage.narrowed_last += usize::from(remaining == 1);
    let Some(narrow) = score(first).map(|value| -value) else {
        return if again.is_empty() {
            Ok(None)
        } else {
            Err("searched again after an interrupt".to_owned())
        };
    };
    let open = low < narrow && narrow < beta;
    match again {
        [] if open => Err(format!(
            "the narrow search gave {narrow}, between {low} and {beta}, and no second search \
             followed"
        )),
        [] => {
            coverage.settled += 1;
            Ok(Some(narrow))
        }
        [second] if open && second.bounds == (-beta, -low) => {
            coverage.again += 1;
            Ok(score(second).map(|value| -value))
        }
        [second] if open => Err(format!(
            "searched again with {:?}; the rule asks for {:?}",
            second.bounds,
            (-beta, -low)
        )),
        [_] => Err(format!(
            "the narrow search gave {narrow}, not between {low} and {beta}, and a second search \
             followed"
        )),
        _ => Err(format!("searched {} times", children.len())),
    }
}

/// What breaks the hand-written search of root depth 3 in [`followed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    /// The move asked about with `L - 1`, as the tie allowance permits.
    Tie,
    /// No bounds one point apart at a node with one ply left (F1).
    NotAtTheLastPly,
    /// Bounds one point apart only at ply 1 (F2).
    OnlyAtPlyOne,
    /// Bounds one point apart at the root (F3).
    AtTheRoot,
    /// The second search left out.
    NoSecondSearch,
    /// A second search after a result at or below `L`.
    SecondSearchWithoutNeed,
    /// The second search between the node's own bounds.
    SecondSearchFromAlpha,
    /// The second search a ply shallower.
    SecondSearchShallower,
    /// The narrow search asked from the node's lower bound alone, without
    /// the best result so far.
    FromAlphaAlone,
    /// The first move asked about with bounds one point apart.
    FirstMoveNarrowed,
    /// A move searched after a result at or above `beta`.
    PastBeta,
    /// A second search after an interrupted narrow search.
    AgainAfterInterrupt,
}

const MAX: i32 = i32::MAX;

/// A search of root depth 3 that follows the rule, written out by hand,
/// with `fault` made in it. Two root moves; below the first, a node at
/// ply 1 whose later move is searched again, and nodes at ply 2 (one ply
/// before quiescence search) whose later moves are asked about with
/// bounds one point apart, one with no room for them.
fn followed(fault: Fault) -> Record {
    let mut trace = Trace::new();
    follow_a(&mut trace, fault);
    follow_b(&mut trace, fault);
    trace.record
}

/// Bounds one point apart at a node with one ply left, unless `fault`
/// leaves them out there.
fn at_the_last_ply(fault: Fault, bounds: (i32, i32)) -> (i32, i32) {
    if matches!(fault, Fault::NotAtTheLastPly | Fault::OnlyAtPlyOne) {
        (-MAX, bounds.1)
    } else {
        bounds
    }
}

/// Root move a, and below it node A at ply 1 with two plies left. A's first
/// move a1 is searched between A's bounds; node A1 below it has one ply
/// left, and its later move is asked about between L = -10 and -9 and
/// gives -20, at or below L, so it needs no second search.
fn follow_a(trace: &mut Trace, fault: Fault) {
    use Reached::{By, Root};
    let a = trace.play(Root, some_move(0), 0);
    let node_a = trace.enter(By(a), 1, (-MAX, MAX), 2);
    let a1 = trace.play(By(a), some_move(1), 0);
    let node_a1 = trace.enter(By(a1), 2, (-MAX, MAX), 1);
    trace.searched(By(a1), some_move(2), (3, 0), &[((-MAX, MAX), 10)]);
    let mut searches = vec![(at_the_last_ply(fault, (9, 10)), 20)];
    if fault == Fault::SecondSearchWithoutNeed {
        searches.push(((-MAX, 10), 20));
    }
    trace.searched(By(a1), some_move(3), (3, 0), &searches);
    trace.leave(node_a1, Outcome::Score(-10));
    follow_a2(trace, fault, a);
    trace.leave(node_a, Outcome::Score(15));
}

/// A's later move a2, asked about between L = 10 and 11. It gives 15,
/// between L and beta, so it is searched again between 10 and beta.
/// Inside its first search the second move has no room for bounds one
/// point apart: L = -11 and beta = -10.
fn follow_a2(trace: &mut Trace, fault: Fault, a: usize) {
    use Reached::By;
    let a2 = trace.play(By(a), some_move(4), 0);
    let low = if fault == Fault::Tie { 9 } else { 10 };
    let narrow = if fault == Fault::FromAlphaAlone {
        (MAX - 1, MAX)
    } else {
        (-(low + 1), -low)
    };
    let first = trace.enter(By(a2), 2, narrow, 1);
    let reply = if fault == Fault::PastBeta { 5 } else { 15 };
    trace.searched(By(a2), some_move(5), (3, 0), &[((low, low + 1), reply)]);
    trace.searched(By(a2), some_move(6), (3, 0), &[((low, low + 1), 20)]);
    let outcome = if fault == Fault::AgainAfterInterrupt {
        Outcome::Interrupted
    } else {
        Outcome::Score(-15)
    };
    trace.leave(first, outcome);
    if fault != Fault::NoSecondSearch {
        follow_a2_again(trace, fault, (a2, low));
    }
}

/// The second search of a2, between L and beta.
fn follow_a2_again(trace: &mut Trace, fault: Fault, (a2, low): (usize, i32)) {
    use Reached::By;
    let (bounds, remaining) = match fault {
        Fault::SecondSearchFromAlpha => ((-MAX, MAX), 1),
        Fault::SecondSearchShallower => ((-MAX, -low), 0),
        Fault::None
        | Fault::Tie
        | Fault::NotAtTheLastPly
        | Fault::OnlyAtPlyOne
        | Fault::AtTheRoot
        | Fault::NoSecondSearch
        | Fault::SecondSearchWithoutNeed
        | Fault::FromAlphaAlone
        | Fault::FirstMoveNarrowed
        | Fault::PastBeta
        | Fault::AgainAfterInterrupt => ((-MAX, -low), 1),
    };
    let again = trace.enter(By(a2), 2, bounds, remaining);
    if remaining > 0 {
        trace.searched(By(a2), some_move(5), (3, 0), &[((low, MAX), 15)]);
        trace.searched(
            By(a2),
            some_move(6),
            (3, 0),
            &[(at_the_last_ply(fault, (14, 15)), 30)],
        );
    }
    trace.leave(again, Outcome::Score(-15));
}

/// Root move b, from the root's lower bound -15. Node B and its first
/// move's node B1 each search one move.
fn follow_b(trace: &mut Trace, fault: Fault) {
    use Reached::{By, Root};
    let b = trace.play(Root, some_move(7), 0);
    let alpha = if fault == Fault::AtTheRoot { -16 } else { -MAX };
    let node_b = trace.enter(By(b), 1, (alpha, 15), 2);
    let b1 = trace.play(By(b), some_move(8), 0);
    let node_b1 = trace.enter(By(b1), 2, (-15, -alpha), 1);
    let bounds = if fault == Fault::FirstMoveNarrowed {
        (14, 15)
    } else {
        (alpha, 15)
    };
    trace.searched(By(b1), some_move(9), (3, 0), &[(bounds, -20)]);
    trace.leave(node_b1, Outcome::Score(20));
    trace.leave(node_b, Outcome::Score(-20));
}

#[test]
fn the_structure_check_accepts_a_search_that_follows_the_rule() -> TestResult {
    let coverage = check_structure(&followed(Fault::None))?;
    assert_eq!(
        coverage,
        Coverage {
            later: 4,
            narrowed_at: BTreeSet::from([1, 2]),
            narrowed_last: 2,
            again: 1,
            settled: 2,
            one_point_left: 1,
            probed: 0,
        }
    );
    check_structure(&followed(Fault::Tie))?;
    Ok(())
}

#[test]
fn the_structure_check_rejects_each_broken_search() -> TestResult {
    for (fault, says) in [
        (Fault::NotAtTheLastPly, "the rule asks first for (9, 10)"),
        (Fault::OnlyAtPlyOne, "the rule asks first for (9, 10)"),
        (Fault::AtTheRoot, "not from -i32::MAX"),
        (Fault::NoSecondSearch, "no second search followed"),
        (
            Fault::SecondSearchWithoutNeed,
            "and a second search followed",
        ),
        (
            Fault::SecondSearchFromAlpha,
            "the rule asks for (-2147483647, -10)",
        ),
        (Fault::SecondSearchShallower, "another remaining depth"),
        (Fault::FromAlphaAlone, "is not one of [10, 9]"),
        (
            Fault::FirstMoveNarrowed,
            "the first move entered with (14, 15)",
        ),
        (Fault::PastBeta, "reached beta and the node went on"),
        (
            Fault::AgainAfterInterrupt,
            "searched again after an interrupt",
        ),
    ] {
        let error = check_structure(&followed(fault))
            .err()
            .ok_or_else(|| format!("{fault:?} passed"))?;
        assert!(error.contains(says), "{fault:?}: {error}");
    }
    Ok(())
}

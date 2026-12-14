#![cfg(test)]
//! The source of the selected variation on real searches, where the worked
//! cases name the source but no search has to find it.
//!
//! Staged for fisher-2a6.4 as cases first found in review (D187), after the
//! cases of `real_root_attempts`:
//!
//! - A nonempty variation ending on an interior stalemate: the root is
//!   restricted to the one move that stalemates. Depth 4 finishes at 0 with
//!   that variation, and depth 5 is full for its origin alone. The existing
//!   terminal check has an empty variation, so its depth 5 has another true
//!   reason.
//! - The fortress after the earlier cycle d1d8 g8h7 d8h4 h7g8: every
//!   optimal variation at depth 5 ends on a third occurrence, a draw by
//!   rule, so depth 6 starts narrow about 0.
//! - Every reply ties at 0 below a root restricted to g8h8. A table hint
//!   puts the stalemating reply first. A later reply that ends on the
//!   fifty-move rule takes the tie and becomes the selected variation, so
//!   depth 5 starts from its source, a draw by rule, and not from the
//!   stalemate the first reply found. The table is primed by hand, a test
//!   of the search, not a state UCI is claimed to reach.
//!
//! Expected values, none of them from fisher's search:
//!
//! - Root scores and their origins: `minimax.py` of
//!   `expectations/aspiration-windows` (D35 rules, the `PeSTO` evaluation,
//!   D119, D121, past the horizon) on python-chess 1.11.2, restricted at the
//!   root where a case says so. The fortress roots are cross-checked by an
//!   alpha-beta form of `expectations/searchmoves/reference.py` with D121
//!   added as `expectations/past-the-horizon/second-occurrence.py` adds it.
//! - The fate of every reply below g8h8: python-chess. f1f7 stalemates.
//!   After any other reply, every Black move reaches a halfmove clock of
//!   100 without checkmate.
//! - Which reply takes the tie: fisher's legal order as
//!   `expectations/aspiration-windows/legal_order.py` writes it from the
//!   `rules` source (f1e2 first, f1f7 eighteenth), and the tie rule staged
//!   in `expectations/principal-variation-search` (`tie-after-table-move`):
//!   the table's move is tried first, and a later move entitled to the tie,
//!   one earlier in the order the node has without the table, takes the best
//!   move. Every reply is quiet, and a fresh go has no killer move and no
//!   history, so f1e2 is tried second and takes it.
//! - The stored hint has no score: its clock of 98 and remaining depth of 3
//!   reach the fifty-move rule (`score_can_be_reused`).
//! - Starts and attempts: `rule.py`, the rule of 80c773b8, given the source
//!   of the selected variation (f60759f3), with 3f90c89e reading 3 for a
//!   stalemate and a second occurrence.
//!
//! The budgets are callback asks measured on 7ca0f9c8, used with the
//! existing fourfold test budget. They are not expected values.
//!
//! The derivation script and its output are in the staging comment on
//! fisher-2a6.4.

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};

use crate::{
    FinishedResult, MoveOrderMemory, Score, TablebaseProbing, TranspositionTable,
    minimax_variations_with_tablebase,
    move_order::MoveKey,
    play_legal_move,
    tests::{
        comparison::move_text,
        node_budget::{measured_budget, with_node_budget},
        observer::{self, Bypass, Outcome, Reached, Record, RootReason},
    },
    transposition_table::Entry,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const FULL: (i32, i32) = (-i32::MAX, i32::MAX);
const FIRST: &[Bypass] = &[Bypass::DepthBelowFive, Bypass::NoPreviousDepth];
const BELOW_FIVE: &[Bypass] = &[Bypass::DepthBelowFive];

/// How a depth's single attempt starts: full bounds for any nonempty set of
/// these true reasons without a duplicate, or narrow about 0.
#[derive(Clone, Copy)]
enum Start {
    Full(&'static [Bypass]),
    Narrow,
}

/// One depth that finishes in one attempt, or, with `retries`, in the three
/// attempts after failing high twice about `centre`.
struct Depth {
    depth: u8,
    score: i32,
    best: &'static str,
    start: Start,
    retries: Option<i32>,
}

const fn single(depth: u8, score: i32, best: &'static str, start: Start) -> Depth {
    Depth {
        depth,
        score,
        best,
        start,
        retries: None,
    }
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_variation_ending_on_a_stalemate_starts_the_next_depth_at_full_bounds() -> TestResult {
    let _budget = measured_budget(2, 1);
    let root = Position::from_fen("7k/8/6K1/5Q2/8/8/8/8 w - - 0 1")?;
    let only = find_move(&root, "f5f7")?;
    let mut memory = MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &[only]);
    let mut table = TranspositionTable::with_entries(0);
    // f5f7 stalemates. Depth 4 finishes at 0 with the variation f5f7, so at
    // depth 5 only the origin of that 0 is a reason for full bounds.
    for expected in [
        single(4, 0, "f5f7", Start::Full(FIRST)),
        single(5, 0, "f5f7", Start::Full(&[Bypass::OtherOrigin])),
    ] {
        let (result, record) = search(&root, &[], &expected, &mut memory, &mut table)?;
        check(&expected, &result, &record)?;
        let ending = replay(&root, &result)?;
        assert!(
            ending.legal_moves().is_empty() && !ending.is_in_check(),
            "depth {}: the variation ends on a stalemate",
            expected.depth
        );
    }
    Ok(())
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_third_occurrence_after_the_queen_cycle_starts_depth_six_narrow() -> TestResult {
    let _budget = measured_budget(15_397, 9_715);
    let mut root = Position::from_fen("6k1/5pp1/8/5P2/8/8/rr6/3Q3K w - - 0 1")?;
    let mut earlier = Vec::new();
    for text in ["d1d8", "g8h7", "d8h4", "h7g8"] {
        earlier.push(root);
        root = play_legal_move(&root, find_move(&root, text)?);
    }
    let mut memory = MoveOrderMemory::default();
    let mut table = TranspositionTable::with_entries(0);
    for expected in [
        single(1, -142, "f5f6", Start::Full(FIRST)),
        single(2, -169, "h4d8", Start::Full(BELOW_FIVE)),
        single(3, -142, "h4d8", Start::Full(BELOW_FIVE)),
        single(4, -177, "h4d8", Start::Full(BELOW_FIVE)),
        Depth {
            retries: Some(-177),
            ..single(5, 0, "h4d8", Start::Narrow)
        },
        single(6, 0, "h4d8", Start::Narrow),
    ] {
        let (result, record) = search(&root, &earlier, &expected, &mut memory, &mut table)?;
        check(&expected, &result, &record)?;
        if expected.depth == 5 {
            check_third_occurrence(&root, &earlier, &result)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "activate in fisher-2a6.4 after its failure on a broken copy is recorded"]
fn a_reply_that_takes_the_tie_also_takes_its_origin() -> TestResult {
    let _budget = measured_budget(123, 63);
    let root = Position::from_fen("6k1/8/8/3K4/8/8/8/5Q2 b - - 97 50")?;
    let only = find_move(&root, "g8h8")?;
    let child = play_legal_move(&root, only);
    let hint = find_move(&child, "f1f7")?;
    let mut memory = MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &[only]);
    let mut table = TranspositionTable::with_entries(1 << 12);
    table.remember(
        child.position_hash(),
        Some(MoveKey::from(&hint)),
        (1, 3),
        child.halfmove_clock(),
        (0, FULL),
    );
    let primed = table
        .entry(child.position_hash())
        .map(Entry::observed)
        .ok_or("the hint is not stored")?;
    assert!(
        primed.movement == Some(MoveKey::from(&hint)) && primed.score.is_none(),
        "the hint is a move with no usable score: {primed:?}"
    );
    table.next_go();
    // Depth 4 selects f1e2, a draw by the fifty-move rule, so depth 5 starts
    // narrow about 0 and finishes inside.
    let depth_four = single(4, 0, "g8h8", Start::Full(FIRST));
    let (result, record) = search(&root, &[], &depth_four, &mut memory, &mut table)?;
    check(&depth_four, &result, &record)?;
    let replies: Vec<_> = record
        .plays
        .iter()
        .filter(|play| play.from == Reached::By(0))
        .map(|play| move_text(play.movement))
        .take(2)
        .collect();
    assert_eq!(
        (
            record
                .plays
                .first()
                .map(|play| (move_text(play.movement), play.from)),
            replies
        ),
        (
            Some(("g8h8".to_owned(), Reached::Root)),
            vec!["f1f7".to_owned(), "f1e2".to_owned()]
        ),
        "the hint is tried first below g8h8, and f1e2 next"
    );
    let moves = variation_text(&result);
    assert_eq!(moves.get(1).map(String::as_str), Some("f1e2"), "{moves:?}");
    let ending = replay(&root, &result)?;
    assert!(
        ending.halfmove_clock() >= 100 && !ending.legal_moves().is_empty(),
        "{moves:?} ends on the fifty-move rule"
    );
    let depth_five = single(5, 0, "g8h8", Start::Narrow);
    let (result, record) = search(&root, &[], &depth_five, &mut memory, &mut table)?;
    check(&depth_five, &result, &record)
}

fn find_move(position: &Position, text: &str) -> TestResult<Move> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{text} is not legal").into())
}

fn search(
    root: &Position,
    earlier: &[Position],
    expected: &Depth,
    memory: &mut MoveOrderMemory,
    table: &mut TranspositionTable,
) -> TestResult<(FinishedResult, Record)> {
    let (found, record) = observer::observe_root(root, || {
        let mut stop = observer::asking(with_node_budget(|| false));
        minimax_variations_with_tablebase(
            root,
            earlier,
            expected.depth,
            NonZeroU8::MIN,
            memory,
            (table, None),
            &mut stop,
        )
    });
    let result = found?
        .0
        .ok_or_else(|| format!("depth {} did not finish", expected.depth))?;
    Ok((result, record))
}

/// The attempts, then the finished score, its one variation and first move.
fn check(expected: &Depth, result: &FinishedResult, record: &Record) -> TestResult {
    let depth = expected.depth;
    let wanted = attempts(expected);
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
    if found.len() != wanted.len() {
        return Err(format!(
            "depth {depth}: {} root attempts expected, observed {found:?}",
            wanted.len()
        )
        .into());
    }
    for (number, (root, (start, bounds, returns))) in record.roots.iter().zip(&wanted).enumerate() {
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
            (*bounds, usize::from(depth)),
            "{place}: bounds and remaining depth; observed {found:?}"
        );
        match attempt.outcome {
            Some(Outcome::Score(value)) if returns.contains(&value) => {}
            other => {
                return Err(
                    format!("{place}: return {other:?}, expected one of {returns:?}").into(),
                );
            }
        }
        check_reason(&place, start, &root.reason)?;
    }
    assert_eq!(
        result.score,
        Score::Centipawns(expected.score),
        "depth {depth}: finished score"
    );
    let [(score, variation)] = result.variations.as_slice() else {
        return Err(format!("depth {depth}: one variation expected").into());
    };
    assert_eq!(*score, Score::Centipawns(expected.score), "depth {depth}");
    assert_eq!(
        variation
            .first()
            .map(|&movement| move_text(movement))
            .as_deref(),
        Some(expected.best),
        "depth {depth}: best move"
    );
    Ok(())
}

/// The attempts a depth makes: its reason, its bounds and the returns its
/// bound allows. After a narrow start about `centre` that fails high twice,
/// a fail-soft return lies at or above each bound and at most the score.
fn attempts(expected: &Depth) -> Vec<(RootReason, (i32, i32), std::ops::RangeInclusive<i32>)> {
    let score = expected.score;
    let first = match expected.start {
        Start::Full(reasons) => RootReason::Bypass(reasons.to_vec()),
        Start::Narrow => RootReason::Narrow,
    };
    match (expected.start, expected.retries) {
        (Start::Full(_), _) => vec![(first, FULL, score..=score)],
        (Start::Narrow, None) => vec![(first, (score - 32, score + 32), score..=score)],
        (Start::Narrow, Some(centre)) => vec![
            (first, (centre - 32, centre + 32), centre + 32..=score),
            (
                RootReason::AfterFailHigh { second: false },
                (centre - 128, centre + 128),
                centre + 128..=score,
            ),
            (
                RootReason::AfterFailHigh { second: true },
                FULL,
                score..=score,
            ),
        ],
    }
}

/// For a full start the expected reason holds the true reasons; any
/// nonempty set of them without a duplicate passes.
fn check_reason(place: &str, wanted: &RootReason, found: &RootReason) -> TestResult {
    let RootReason::Bypass(true_reasons) = wanted else {
        return if wanted == found {
            Ok(())
        } else {
            Err(format!("{place}: observed {found:?}, expected {wanted:?}").into())
        };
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

fn variation_text(result: &FinishedResult) -> Vec<String> {
    result
        .variations
        .first()
        .map(|(_, moves)| moves.iter().map(|&movement| move_text(movement)).collect())
        .unwrap_or_default()
}

/// Plays the first variation from the root, refusing an illegal move, and
/// returns the position it ends on.
fn replay(root: &Position, result: &FinishedResult) -> TestResult<Position> {
    let moves = result
        .variations
        .first()
        .map(|(_, moves)| moves.as_slice())
        .unwrap_or_default();
    let mut position = *root;
    for &movement in moves {
        if !position.legal_moves().contains(&movement) {
            return Err(format!("{} is not legal in the variation", move_text(movement)).into());
        }
        position = play_legal_move(&position, movement);
    }
    Ok(position)
}

/// The variation ends on a third occurrence, counting the earlier positions,
/// the root and the positions after it.
fn check_third_occurrence(
    root: &Position,
    earlier: &[Position],
    result: &FinishedResult,
) -> TestResult {
    let moves = result
        .variations
        .first()
        .map(|(_, moves)| moves.as_slice())
        .unwrap_or_default();
    let mut seen: Vec<_> = earlier
        .iter()
        .chain([root])
        .map(Position::position_hash)
        .collect();
    let mut position = *root;
    for &movement in moves {
        position = play_legal_move(&position, movement);
        seen.push(position.position_hash());
    }
    let ending = seen.pop().ok_or("no position")?;
    let before = seen.iter().filter(|&&hash| hash == ending).count();
    if before == 2 {
        Ok(())
    } else {
        Err(format!(
            "{:?} ends on a position seen {before} times before, not on a third occurrence",
            variation_text(result)
        )
        .into())
    }
}

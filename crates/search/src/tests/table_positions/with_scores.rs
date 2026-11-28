#![cfg(test)]
//! Staged by fisher-cba.2: the checks of remembered scores and bounds
//! (D88, D93). Nothing declares this module yet. fisher-cba.7 activates it
//! with `mod with_scores;` in `table_positions.rs`, beside `with_table`,
//! which fisher-cba.4 activated. Its seam is the one of `with_table.rs`:
//! `memory`, `search_node` and the score conversions there.
//!
//! These checks do not depend on which positions a particular table happens
//! to reach. Each searches one position through `search_node`, so that the
//! entry it leaves is known, and then searches the same position again.
//! Where a check needs that entry to be there, it says so first: a position
//! with legal moves, searched to a remaining depth of one or more, plays no
//! move only when the table ends its search. Every expected value comes from
//! plain minimax.
//!
//! fisher-cba.7 shows each test failing on the broken copy it names.

use rules::{Move, Position};

use super::{
    super::plain_minimax::plain_minimax,
    BOUND_AT_ALPHA, DEEPER_ENTRY, INTERRUPTED, IS_MATED, MATES, MateAtTwoPlies,
    with_table::{
        FULL_WINDOW, NodeResult, PLY, ROOMY, at_ply, check_exact, memory, search_node,
        search_to_the_end,
    },
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Plain minimax's score of `position` to `remaining` plies, as the search
/// holds it `ply` plies below the root.
fn plain_at_ply(position: &Position, (ply, remaining): (u8, u8)) -> i32 {
    at_ply(plain_minimax(position, remaining).score, ply)
}

fn check_ended_in_the_table(result: &NodeResult, case: &str) -> Result<(), String> {
    if result.nodes == 0 {
        Ok(())
    } else {
        Err(format!(
            "{case}: the entry did not end the search; {} moves played",
            result.nodes
        ))
    }
}

/// A position searched to a greater remaining depth, then searched again to
/// a lesser one with a window that the deeper score lies outside (D93).
/// Plain minimax scores the two depths differently, and the shallower score
/// lies inside the window (`a_deeper_entry_scores_its_position_differently`).
/// First, at the deeper remaining depth, the entry ends the search: it is
/// there. Then the shallower search must not use it. fisher-cba.7: the copy
/// that uses a score from an entry of a greater remaining depth.
#[test]
fn a_deeper_entry_does_not_answer_a_lesser_remaining_depth() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    let deep = (PLY, DEEPER_ENTRY.deeper);
    let shallow = (PLY, DEEPER_ENTRY.shallower);
    let mut memory = memory(ROOMY);

    let filled = search_to_the_end(&mut memory, &position, deep, FULL_WINDOW)?;
    check_exact(&position, deep, &filled, "the deeper search")?;
    let deep_score = plain_at_ply(&position, deep);
    let window = (deep_score, i32::MAX);

    let again = search_to_the_end(&mut memory, &position, deep, window)?;
    check_ended_in_the_table(&again, "the deeper remaining depth again")?;
    if again.score > deep_score {
        return Err(format!("the deeper entry gave {} above alpha", again.score).into());
    }

    let lesser = search_to_the_end(&mut memory, &position, shallow, window)?;
    check_exact(&position, shallow, &lesser, "the lesser remaining depth")?;
    Ok(())
}

/// A mate found for one position at one ply, then asked for at another,
/// for each sign (D93): the side to move mates, and is mated. The second
/// search's window holds only the mate distance for its own ply, so an
/// entry restored for the ply it was stored at falls outside it. First, with
/// the window's other edge at that mate distance, the entry ends the search:
/// it is there. fisher-cba.7: the copy that stores a mate distance from the
/// root.
#[test]
fn a_mate_is_restored_for_the_ply_in_hand() -> TestResult {
    for MateAtTwoPlies {
        root,
        fast,
        first_depth,
        ..
    } in [MATES, IS_MATED]
    {
        let root = Position::from_fen(root)?;
        let position = fast.iter().try_fold(root, |position, text| {
            super::play(&position, text).map(Move::play)
        })?;
        let remaining = first_depth - 2;
        for (stored, asked) in [(2, 4), (4, 2)] {
            let case = format!(
                "{} stored at ply {stored}, asked at ply {asked}",
                position.to_fen()
            );
            let mut memory = memory(ROOMY);
            let filled = search_to_the_end(&mut memory, &position, (stored, remaining), FULL_WINDOW)?;
            check_exact(&position, (stored, remaining), &filled, &case)?;

            let mate = plain_at_ply(&position, (asked, remaining));
            let at_the_edge = search_to_the_end(
                &mut memory,
                &position,
                (asked, remaining),
                (-i32::MAX, mate),
            )?;
            check_ended_in_the_table(&at_the_edge, &format!("{case}, beta at the mate"))?;

            let inside = search_to_the_end(
                &mut memory,
                &position,
                (asked, remaining),
                (mate - 1, mate + 1),
            )?;
            check_exact(&position, (asked, remaining), &inside, &case)?;
        }
    }
    Ok(())
}

/// A bound stored at the edge of a window, asked for with that edge moved
/// one further, as the search moves alpha down by one so that an earlier
/// move can prove a tie (D93). The position's score equals the stored
/// edge, so it lies inside the second window and its variation can be
/// reported. Two cases: an upper bound stored at alpha, asked with alpha one
/// lower; and, as the reply searched with the negated window sees it, a
/// lower bound stored at beta, asked with beta one higher. First, with the
/// same window again, the entry ends the search: it is there.
/// fisher-cba.7: the copy that uses a bound stored at alpha when the alpha
/// in hand is one lower.
#[test]
fn a_bound_at_alpha_does_not_answer_alpha_minus_one() -> TestResult {
    let position = Position::from_fen(BOUND_AT_ALPHA.fen)?;
    let at = (PLY, BOUND_AT_ALPHA.remaining);
    let score = plain_at_ply(&position, at);
    for (stored, asked, bound) in [
        ((score, i32::MAX), (score - 1, i32::MAX), "an upper bound"),
        ((-i32::MAX, score), (-i32::MAX, score + 1), "a lower bound"),
    ] {
        let mut memory = memory(ROOMY);
        let filled = search_to_the_end(&mut memory, &position, at, stored)?;
        let outside = if bound == "an upper bound" {
            filled.score <= score
        } else {
            filled.score >= score
        };
        if !outside {
            return Err(format!("{bound}: the first search gave {}", filled.score).into());
        }
        let again = search_to_the_end(&mut memory, &position, at, stored)?;
        check_ended_in_the_table(&again, &format!("{bound} with the same window"))?;

        let moved = search_to_the_end(&mut memory, &position, at, asked)?;
        check_exact(&position, at, &moved, &format!("{bound} asked one further"))?;
    }
    Ok(())
}

/// A position whose search is interrupted gets no entry for its remaining
/// depth (D93); entries of positions below it that finished may stay. The
/// same position is then searched to the same remaining depth, once with a
/// window that any score at or below plain minimax's lies outside, once
/// with one that any score at or above it lies outside, each after its own
/// interrupted search. Whatever score an entry held, one of the two would
/// end the search in the table. fisher-cba.7: the copy that stores an entry
/// for an interrupted search.
#[test]
fn an_interrupted_position_gets_no_entry() -> TestResult {
    let position = Position::from_fen(INTERRUPTED.fen)?;
    let at = (PLY, INTERRUPTED.remaining);
    let score = plain_at_ply(&position, at);
    for (window, side) in [
        ((score, i32::MAX), "alpha at plain minimax's score"),
        ((-i32::MAX, score), "beta at plain minimax's score"),
    ] {
        let mut memory = memory(ROOMY);
        let mut asked = 0;
        let interrupted = search_node(&mut memory, &position, at, FULL_WINDOW, || {
            asked += 1;
            asked >= INTERRUPTED.interrupt_at
        });
        if interrupted.is_some() {
            return Err(format!("{side}: the search was not interrupted").into());
        }
        let after = search_to_the_end(&mut memory, &position, at, window)?;
        if after.nodes == 0 {
            return Err(format!("{side}: an entry ended the search").into());
        }
        let right_side = if window.0 == score {
            after.score <= score
        } else {
            after.score >= score
        };
        if !right_side {
            return Err(format!("{side}: the search gave {}", after.score).into());
        }
    }
    Ok(())
}

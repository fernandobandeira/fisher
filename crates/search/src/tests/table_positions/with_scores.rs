#![cfg(test)]
//! Staged by fisher-cba.2: the checks of remembered scores and bounds
//! (D88, D93). Nothing declares this module yet. fisher-cba.7 activates it
//! with `mod with_scores;` in `table_positions.rs`, beside `with_table`,
//! which fisher-cba.4 activated; that also activates `with_scores/one_entry.rs`
//! and `with_scores/sequence.rs`. It uses the seams of `with_table.rs`
//! (`memory`, `search_node`, `has_entry` and the score conversions there),
//! one of its own at the table's probe, `stored_then_asked`, and `next_go` in
//! `sequence.rs`.
//!
//! D93 says when a remembered score may end the search of a position, not
//! that the search must use it at a particular one. So these checks ask the
//! probe itself whether an entry may end the search, and the search is
//! never required to end in the table. Four kinds of check:
//! - At the probe, through `stored_then_asked`: an entry the rule allows must
//!   be allowed, with a score it can prove, and an entry it forbids must be
//!   refused. The expected answers come from D93, reasoned by hand, and the
//!   scores from plain minimax. `one_entry.rs` asks the same seam over a
//!   grid of every way of storing one entry and reading it back (D97).
//! - End to end, through `search_node`: a position searched twice with one
//!   table, the second time where the first one's entry must not answer,
//!   gives plain minimax's score and a variation from the search.
//! - What the search stores, end to end: named fills, each from an empty
//!   table, by searches with narrow windows, which store lower bounds, upper
//!   bounds and scores, some of them not the position's score, and then
//!   asked with the windows that would show a wrong entry being used. Every
//!   search says only what plain minimax's score allows
//!   (`check_on_its_side`).
//! - Sequences of searches drawn from a fixed seed on tables that are never
//!   emptied, below the root and at the root (`sequence.rs`, D97).
//!
//! The broken copies, one for each clause of D93, on which fisher-cba.7
//! shows these checks failing, with the checks that catch each:
//! 1. Stored only for a finished position: a copy that stores what an
//!    interrupted search had found. `an_interrupted_position_gets_no_entry`,
//!    `an_interrupted_search_leaves_nothing_false_below_it`, the sequence
//!    below the root.
//! 2. Classified against the window the search was given: a copy that
//!    classifies a score at beta as a score. `one_entry`,
//!    `a_bound_at_alpha_does_not_answer_alpha_minus_one`,
//!    `a_filled_table_says_only_what_is_true`, the sequence below the root.
//! 3. A bound used only when it reaches the edge in hand: a copy that uses a
//!    bound stored at alpha when the alpha in hand is one lower. `one_entry`,
//!    `a_bound_at_alpha_does_not_answer_alpha_minus_one`,
//!    `a_mate_is_restored_for_the_ply_in_hand`, the sequence below the root,
//!    `with_table::every_reported_variation_with_a_table`.
//! 4. A mate distance stored from the position and restored for the ply in
//!    hand: a copy that stores it from the root. `one_entry`,
//!    `a_mate_is_restored_for_the_ply_in_hand`,
//!    `a_filled_table_says_only_what_is_true`, the sequence below the root.
//! 5. Every reported variation comes from the search: a copy that ends the
//!    search with a score that lies strictly inside the window. `one_entry`,
//!    both sequences, `a_mate_is_restored_for_the_ply_in_hand`, and the
//!    variation checks of `with_table.rs`.
//! 6. The root move of the last finished depth keeps its place among
//!    equal-best root moves, and a move from the table only changes which
//!    move is tried first: a copy that gives the table's move for the root
//!    that place. The sequence at the root.
//! 7. A node is counted also when its search ends in the table: a copy that
//!    does not count it. The sequence at the root.
//!
//! Beside them: a score from an entry of another remaining depth (the rule
//! of fisher-cba.7): `one_entry`, `a_deeper_entry_does_not_answer_a_lesser_remaining_depth`,
//! both sequences. An entry used without comparing its full position hash
//! (D88): `two_positions_in_one_slot`, both sequences. And the two copies
//! that passed every check after the fourth review of fisher-cba.2: a
//! replacement that keeps the old entry's kind of bound (the sequence below
//! the root), and every result from a window wider than one centipawn
//! stored as a score (`one_entry`, the sequence below the root). Broken
//! copies found from here on are listed in fisher-cba.7 (D97).

mod one_entry;
mod sequence;

use crate::play_legal_move;

use rules::Position;

use super::{
    BOUND_AT_ALPHA, LOSING_CAPTURE, MateAtTwoPlies, Reference,
    with_table::{
        FULL_WINDOW, NodeResult, PLY, ROOMY, at_ply, check_exact, has_entry, interrupt, memory,
        search_node, search_to_the_end,
    },
};
use crate::tests::MemoryWithTable;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// What a search found about its position's score (D93), in this module's
/// words. `ends_the_search` hands the seam a window that makes a search
/// that returned the score find it.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// The search ended strictly inside its window.
    Exact,
    /// The search ended at or above beta.
    LowerBound,
    /// The search ended at or below alpha.
    UpperBound,
}

impl Kind {
    /// Whether an entry of this kind can show a score at or above beta.
    fn reaches_beta(self) -> bool {
        matches!(self, Self::Exact | Self::LowerBound)
    }

    /// Whether an entry of this kind can show a score at or below alpha.
    fn reaches_alpha(self) -> bool {
        matches!(self, Self::Exact | Self::UpperBound)
    }

    /// A window one centipawn from `score` in which a search that returned
    /// `score` found this kind: around it, with beta at it, or with alpha at
    /// it.
    fn window(self, score: i32) -> (i32, i32) {
        match self {
            Self::Exact => (score - 1, score + 1),
            Self::LowerBound => (score - 1, score),
            Self::UpperBound => (score, score + 1),
        }
    }
}

/// An entry as the table stores it when the search of a position `ply`
/// plies below the root finished to `remaining` plies: `score` as the search
/// returned it there (see `at_ply`), and what kind of score that search
/// found.
#[derive(Clone, Copy, Debug)]
struct Stored {
    score: i32,
    kind: Kind,
    ply: u8,
    remaining: u8,
}

/// For the probe checks of this module: `stored` handed to the seam as the
/// score a search returned and a window in which that search found its kind.
fn ends_the_search(stored: Stored, asked: (u8, u8), window: (i32, i32)) -> Option<i32> {
    let returned = (stored.score, stored.kind.window(stored.score));
    stored_then_asked(returned, (stored.ply, stored.remaining), asked, window)
}

/// The one call to the seam of fisher-cba.7 at the table's probe, proposed
/// as `crate::remembered_score`: private to `search`, compiled only for its
/// tests, and made of the functions the search itself uses, so a copy that
/// changes any of them changes what this answers (D97).
///
/// The stored side is what a search hands the table when the search of a
/// position `stored_ply` plies below the root finished to
/// `stored_remaining` plies: `returned`, the score it returned there as the
/// search holds it (see `at_ply`), and `given`, the window that search was
/// given. The seam classifies that score against that window as the search
/// does when it stores an entry, and stores it as the table stores one, a
/// mate distance counted from the position. Then it asks, as the search asks
/// its probe in the position `ply` plies below the root with `remaining`
/// plies left and `window` in hand, whether that entry may end the
/// position's search, and with what score. `None` means it may not. Whether
/// the search then uses an entry it may use is the search's to decide;
/// nothing here requires it.
///
/// The kind of bound is not an input: the step that classifies a score
/// against its window is the one the search uses, so `one_entry.rs` checks
/// it. fisher-cba.7 may adapt this signature if its seam differs, but the
/// classification stays inside the seam. Change only this function.
///
/// Each thread builds its one-entry table once and reuses it (fisher-u67):
/// `one_entry.rs` asks this seam 166,698 times, and a copy that builds every
/// table at production size must not spend the mutation gate's time building
/// one per question. Every call is still a question about its own entry
/// alone. Every call stores the same position hash, 0, with no move, and
/// never starts a go, so the table's one slot is always the matching slot,
/// `remember` overwrites the whole entry in it, the move it keeps is `None`
/// either way, and the generation stays 0. What `probe` then reads is
/// exactly what this call stored, as in a new table. A copy that never
/// stores leaves the table as empty as a new one. In a copy that builds a
/// larger table, the matching slot is still the one overwritten and the one
/// read.
fn stored_then_asked(
    (returned, given): (i32, (i32, i32)),
    (stored_ply, stored_remaining): (u8, u8),
    (ply, remaining): (u8, u8),
    window: (i32, i32),
) -> Option<i32> {
    use std::cell::RefCell;

    use crate::transposition_table::TranspositionTable;

    thread_local! {
        static TABLE: RefCell<TranspositionTable> =
            RefCell::new(TranspositionTable::with_entries(1));
    }
    TABLE.with_borrow_mut(|table| {
        table.remember(
            0,
            None,
            (stored_ply, stored_remaining),
            0,
            (returned, given),
        );
        table.probe(0, (ply, remaining), 0, window).1
    })
}

/// The entry may end the search (D93): its score, restored for the ply in
/// hand as `restored`, reaches the window's edge in the direction its kind
/// allows. The answer must be a score the entry proves: between that edge
/// and `restored`, both included, so a search that returns the edge and one
/// that returns the entry's own score both pass.
fn check_may_end(
    stored: Stored,
    asked: (u8, u8),
    window: (i32, i32),
    restored: i32,
    case: &str,
) -> Result<(), String> {
    let (alpha, beta) = window;
    let proven = if restored >= beta {
        beta..=restored
    } else if restored <= alpha {
        restored..=alpha
    } else {
        return Err(format!("{case}: {restored} lies inside {window:?}"));
    };
    match ends_the_search(stored, asked, window) {
        Some(score) if proven.contains(&score) => Ok(()),
        Some(score) => Err(format!(
            "{case}: {stored:?} asked at {asked:?} with {window:?} gave {score}, not within {proven:?}"
        )),
        None => Err(format!(
            "{case}: {stored:?} may end the search at {asked:?} with {window:?}, but was refused"
        )),
    }
}

/// The entry may not end the search (D93).
fn check_may_not_end(
    stored: Stored,
    asked: (u8, u8),
    window: (i32, i32),
    case: &str,
) -> Result<(), String> {
    match ends_the_search(stored, asked, window) {
        None => Ok(()),
        Some(score) => Err(format!(
            "{case}: {stored:?} asked at {asked:?} with {window:?} ended the search with {score}"
        )),
    }
}

/// The reference's score of `position` to `remaining` plies, as the search
/// holds it `ply` plies below the root.
fn plain_at_ply(reference: Reference, position: &Position, (ply, remaining): (u8, u8)) -> i32 {
    at_ply(reference.minimax_at(position, (ply, remaining)).score, ply)
}

/// Runs a check against the reference past the horizon.
macro_rules! past_the_horizon {
    ($(#[$attribute:meta])* fn $past:ident => $check:ident;) => {
        $(#[$attribute])*
        #[test]
        fn $past() -> TestResult {
            $check(Reference::PastTheHorizon)
        }
    };
}

/// An entry of one remaining depth does not answer another (D93). Plain
/// minimax scores the position differently at the two depths
/// (`a_deeper_entry_scores_its_position_differently`).
///
/// At the probe: an entry of the deeper remaining depth, of each kind that
/// reaches the edge of the window, may end the search at that remaining
/// depth and may not at the lesser one; and an entry of the lesser one may
/// not at the deeper one.
///
/// End to end: the position searched to the deeper remaining depth, then to
/// the lesser one with alpha at the deeper score, which the lesser score
/// lies above, gives plain minimax's lesser score and variation.
///
/// fisher-cba.7: the copy that uses a score from an entry of a greater
/// remaining depth.
fn check_a_deeper_entry(reference: Reference) -> TestResult {
    let entry = Reference::deeper_entry();
    let position = Position::from_fen(entry.fen)?;
    let deep = (PLY, entry.deeper);
    let shallow = (PLY, entry.shallower);
    let deep_score = plain_at_ply(reference, &position, deep);
    let shallow_score = plain_at_ply(reference, &position, shallow);

    let at_alpha = (deep_score, i32::MAX);
    let at_beta = (-i32::MAX, deep_score);
    for (kind, window) in [
        (Kind::Exact, at_alpha),
        (Kind::UpperBound, at_alpha),
        (Kind::Exact, at_beta),
        (Kind::LowerBound, at_beta),
    ] {
        let case = format!("{kind:?} at the deeper remaining depth");
        let stored = Stored {
            score: deep_score,
            kind,
            ply: PLY,
            remaining: entry.deeper,
        };
        check_may_end(stored, deep, window, deep_score, &case)?;
        check_may_not_end(stored, shallow, window, &case)?;
    }
    for window in [(shallow_score, i32::MAX), (-i32::MAX, shallow_score)] {
        let stored = Stored {
            score: shallow_score,
            kind: Kind::Exact,
            ply: PLY,
            remaining: entry.shallower,
        };
        check_may_not_end(stored, deep, window, "Exact at the lesser remaining depth")?;
    }

    let mut memory = memory(ROOMY);
    let filled = search_to_the_end(&mut memory, &position, deep, FULL_WINDOW)?;
    check_exact(reference, &position, deep, &filled, "the deeper search")?;
    let lesser = search_to_the_end(&mut memory, &position, shallow, at_alpha)?;
    check_exact(
        reference,
        &position,
        shallow,
        &lesser,
        "the lesser remaining depth",
    )?;
    Ok(())
}

past_the_horizon! {
    fn a_deeper_entry_does_not_answer_a_lesser_remaining_depth_past_the_horizon
        => check_a_deeper_entry;
}

/// A mate found for one position at one ply is restored for the ply in
/// hand, for each sign (the side to move mates, and is mated), and for each
/// kind of entry: a score, a lower bound and an upper bound (D93).
///
/// At the probe: the entry, stored at ply 2 and asked at ply 4 and the
/// other way round, may end the search with the window's edge at the mate
/// distance plain minimax gives for the ply in hand, in each direction its
/// kind allows, and gives that score; with the edge one further, it may
/// not. An entry that kept the mate distance of the ply it was stored at
/// fails one of the two.
///
/// End to end: the position searched at one ply with the full window, then
/// at the other with a window that holds only the mate distance for that
/// ply, gives plain minimax's score and variation.
///
/// fisher-cba.7: the copy that stores a mate distance from the root, also
/// the one that does so only for a bound.
fn check_a_mate_restored(reference: Reference) -> TestResult {
    for MateAtTwoPlies {
        root,
        fast,
        first_depth,
        ..
    } in [Reference::mates(), Reference::is_mated()]
    {
        let root = Position::from_fen(root)?;
        let position = fast.iter().try_fold(root, |position, text| {
            super::play(&position, text).map(|movement| play_legal_move(&position, movement))
        })?;
        let remaining = first_depth - 2;
        for (stored_ply, asked_ply) in [(2, 4), (4, 2)] {
            let case = format!(
                "{} stored at ply {stored_ply}, asked at ply {asked_ply}",
                position.to_fen()
            );
            let stored_at = (stored_ply, remaining);
            let asked = (asked_ply, remaining);
            let mate = plain_at_ply(reference, &position, asked);

            for kind in [Kind::Exact, Kind::LowerBound, Kind::UpperBound] {
                let case = format!("{case}, {kind:?}");
                let stored = Stored {
                    score: plain_at_ply(reference, &position, stored_at),
                    kind,
                    ply: stored_ply,
                    remaining,
                };
                if kind.reaches_beta() {
                    check_may_end(stored, asked, (-i32::MAX, mate), mate, &case)?;
                    check_may_not_end(stored, asked, (-i32::MAX, mate + 1), &case)?;
                }
                if kind.reaches_alpha() {
                    check_may_end(stored, asked, (mate, i32::MAX), mate, &case)?;
                    check_may_not_end(stored, asked, (mate - 1, i32::MAX), &case)?;
                }
            }

            let mut memory = memory(ROOMY);
            let filled = search_to_the_end(&mut memory, &position, stored_at, FULL_WINDOW)?;
            check_exact(reference, &position, stored_at, &filled, &case)?;
            let inside = search_to_the_end(&mut memory, &position, asked, (mate - 1, mate + 1))?;
            check_exact(reference, &position, asked, &inside, &case)?;
        }
    }
    Ok(())
}

past_the_horizon! {
    fn a_mate_is_restored_for_the_ply_in_hand_past_the_horizon
        => check_a_mate_restored;
}

/// A bound stored at the edge of a window, asked for with that edge moved
/// one further, as the search moves alpha down by one so that an earlier
/// move can prove a tie (D93). Two cases: an upper bound stored at alpha,
/// asked with alpha one lower; and, as the reply searched with the negated
/// window sees it, a lower bound stored at beta, asked with beta one higher.
///
/// At the probe: the bound may end the search with the same window, and may
/// not with the edge one further. Nor may it at the other edge: an upper
/// bound never shows a score at or above beta, nor a lower bound one at or
/// below alpha.
///
/// End to end: the position searched with the first window gives a score
/// on the side of plain minimax's that its bound allows. Searched again
/// with the edge one further, which holds plain minimax's score inside, it
/// gives that score and a full-length variation from the search.
///
/// fisher-cba.7: the copy that uses a bound stored at alpha when the alpha
/// in hand is one lower.
fn check_a_bound_at_alpha(reference: Reference) -> TestResult {
    let position = Position::from_fen(BOUND_AT_ALPHA.fen)?;
    let at = (PLY, BOUND_AT_ALPHA.remaining);
    let score = plain_at_ply(reference, &position, at);
    for (kind, stored_window, asked_window, other_edge) in [
        (
            Kind::UpperBound,
            (score, i32::MAX),
            (score - 1, i32::MAX),
            (-i32::MAX, score),
        ),
        (
            Kind::LowerBound,
            (-i32::MAX, score),
            (-i32::MAX, score + 1),
            (score, i32::MAX),
        ),
    ] {
        let case = format!("{kind:?} stored with {stored_window:?}");
        let stored = Stored {
            score,
            kind,
            ply: PLY,
            remaining: BOUND_AT_ALPHA.remaining,
        };
        check_may_end(stored, at, stored_window, score, &case)?;
        check_may_not_end(stored, at, asked_window, &format!("{case}, one further"))?;
        check_may_not_end(stored, at, other_edge, &format!("{case}, the other edge"))?;

        let mut memory = memory(ROOMY);
        let filled = search_to_the_end(&mut memory, &position, at, stored_window)?;
        let on_its_side = if kind.reaches_alpha() {
            filled.score <= score
        } else {
            filled.score >= score
        };
        if !on_its_side {
            return Err(format!("{case}: the first search gave {}", filled.score).into());
        }
        let moved = search_to_the_end(&mut memory, &position, at, asked_window)?;
        check_exact(
            reference,
            &position,
            at,
            &moved,
            &format!("{case}, asked one further"),
        )?;
    }
    Ok(())
}

past_the_horizon! {
    fn a_bound_at_alpha_does_not_answer_alpha_minus_one_past_the_horizon
        => check_a_bound_at_alpha;
}

/// `with_table::an_interrupted_search_leaves_no_entry_for_its_position` for
/// every kind of score an entry could hold (D93). The interrupted search is
/// given, in turn, the full window and windows with alpha and with beta at
/// plain minimax's score, so a table that classified whatever the search
/// had found when it was interrupted would store a score, an upper bound or
/// a lower bound. Its position must get no entry of any kind. Then it is
/// searched to the end with the same window, and its score lies where plain
/// minimax's allows. fisher-cba.7: the copy that stores an entry for an
/// interrupted search, of whatever kind.
fn check_an_interrupted_position(reference: Reference) -> TestResult {
    let interrupted = Reference::interrupted();
    let position = Position::from_fen(interrupted.fen)?;
    let at = (PLY, interrupted.remaining);
    let score = plain_at_ply(reference, &position, at);
    for (window, case) in [
        (FULL_WINDOW, "the full window"),
        ((score, i32::MAX), "alpha at plain minimax's score"),
        ((-i32::MAX, score), "beta at plain minimax's score"),
    ] {
        let mut memory = memory(ROOMY);
        interrupt(&mut memory, &position, at, window)?;
        if has_entry(&memory, &position) {
            return Err(format!("{case}: the interrupted search left an entry").into());
        }
        let after = search_to_the_end(&mut memory, &position, at, window)?;
        if window == FULL_WINDOW {
            check_exact(reference, &position, at, &after, case)?;
        } else {
            let on_its_side = if window.0 == score {
                after.score <= score
            } else {
                after.score >= score
            };
            if !on_its_side {
                return Err(format!("{case}: the search gave {}", after.score).into());
            }
        }
    }
    Ok(())
}

past_the_horizon! {
    fn an_interrupted_position_gets_no_entry_past_the_horizon
        => check_an_interrupted_position;
}

/// Where a check searches a position below the root: the ply, and the
/// remaining depth.
type At = (u8, u8);

/// The two windows one centipawn wide that hold `score` at an edge: beta in
/// the first, alpha in the second. Every entry that is not true of its
/// position, and that the probe may use, is used wrongly in one of them,
/// where `score` is plain minimax's. An entry that may show a score at or
/// above beta and holds more than `score` ends the second, where plain
/// minimax's score is at alpha. One that may show a score at or below alpha
/// and holds less ends the first, where plain minimax's score is at beta. A
/// lower bound below `score` and an upper bound above it are true, and the
/// probe may not use them in either.
fn beside(score: i32) -> [(i32, i32); 2] {
    [(score - 1, score), (score, score + 1)]
}

/// The search of `position` at `at` with `window` says what the window lets
/// it say about `plain`, plain minimax's score there, and nothing false:
/// strictly inside the window, `plain` itself with a variation from the
/// search (`check_exact`); at or above beta, a score from beta up to
/// `plain`; at or below alpha, a score from `plain` up to alpha. A score
/// outside the window is a bound, so it may stop short of `plain`, but it
/// never passes it.
fn check_on_its_side(
    reference: Reference,
    position: &Position,
    (at, plain): (At, i32),
    window: (i32, i32),
    result: &NodeResult,
    case: &str,
) -> Result<(), String> {
    let (alpha, beta) = window;
    let allowed = if plain >= beta {
        beta..=plain
    } else if plain <= alpha {
        plain..=alpha
    } else {
        return check_exact(reference, position, at, result, case);
    };
    if allowed.contains(&result.score) {
        Ok(())
    } else {
        Err(format!(
            "{case}: {} at {at:?} with {window:?} gave {}, and the reference {plain}, so not \
             within {allowed:?}",
            position.to_fen(),
            result.score
        ))
    }
}

/// A position the search fills a table for, where, and the plies at which a
/// later search asks it again.
struct Fill {
    position: Position,
    at: At,
    asked_at_plies: [u8; 2],
}

/// Three positions with a score in centipawns, and each mating position at
/// the two plies it is reached at, for both signs.
fn fills() -> Result<Vec<Fill>, Box<dyn std::error::Error>> {
    let mut fills = Vec::new();
    let entry = Reference::deeper_entry();
    for (fen, remaining) in [
        (entry.fen, entry.deeper),
        (BOUND_AT_ALPHA.fen, BOUND_AT_ALPHA.remaining),
        (LOSING_CAPTURE.fen, LOSING_CAPTURE.remaining),
    ] {
        fills.push(Fill {
            position: Position::from_fen(fen)?,
            at: (PLY, remaining),
            asked_at_plies: [PLY, PLY + 2],
        });
    }
    for MateAtTwoPlies {
        root,
        fast,
        first_depth,
        ..
    } in [Reference::mates(), Reference::is_mated()]
    {
        let root = Position::from_fen(root)?;
        let position = fast.iter().try_fold(root, |position, text| {
            super::play(&position, text).map(|movement| play_legal_move(&position, movement))
        })?;
        for ply in [2, 4] {
            fills.push(Fill {
                position,
                at: (ply, first_depth - 2),
                asked_at_plies: [2, 4],
            });
        }
    }
    Ok(fills)
}

/// The windows a fill searches `position` with, around `plain`, plain
/// minimax's score there, each with the score the fill gives: one centipawn
/// wide with beta at `plain` and 1, 100 and 500 below it, so that the
/// position's score is at or above beta and its entry a lower bound; the
/// same with alpha at and above it, for an upper bound; one around it, for a
/// score; and the full window. A search that ends at beta or alpha returns
/// the score that proved it, which can stop short of `plain`
/// (`LOSING_CAPTURE`), so a bound that holds less than the score, or more,
/// is stored. Then, for each such bound, a window with its edge at that
/// bound, so that a search that ends exactly at the edge of its window is
/// filled too. Each fill is checked (`check_on_its_side`).
fn fill_windows(
    reference: Reference,
    position: &Position,
    at: At,
    plain: i32,
) -> Result<Vec<(i32, i32)>, String> {
    let mut windows = vec![(plain - 1, plain + 1), FULL_WINDOW];
    for gap in [0, 1, 100, 500] {
        windows.push((plain - gap - 1, plain - gap));
        windows.push((plain + gap, plain + gap + 1));
    }
    let mut at_the_bound = Vec::new();
    for &window in &windows {
        let filled = search_to_the_end(&mut memory(ROOMY), position, at, window)?;
        check_on_its_side(
            reference,
            position,
            (at, plain),
            window,
            &filled,
            &format!("filled with {window:?}"),
        )?;
        let (alpha, beta) = window;
        if filled.score >= beta && filled.score != plain {
            at_the_bound.push((filled.score - 1, filled.score));
        } else if filled.score <= alpha && filled.score != plain {
            at_the_bound.push((filled.score, filled.score + 1));
        }
    }
    for &window in &at_the_bound {
        let filled = search_to_the_end(&mut memory(ROOMY), position, at, window)?;
        check_on_its_side(
            reference,
            position,
            (at, plain),
            window,
            &filled,
            &format!("filled with {window:?}"),
        )?;
    }
    windows.extend(at_the_bound);
    windows.sort_unstable();
    windows.dedup();
    Ok(windows)
}

/// What a later search asks after a fill at `at`: the position itself at
/// each of `plies`, to its remaining depth, one more and one less; and
/// each position one legal move after it, at the next ply, to the remaining
/// depth the fill searched it to and one more. Each comes with plain
/// minimax's score there.
fn asked(
    reference: Reference,
    position: &Position,
    (ply, remaining): At,
    plies: [u8; 2],
) -> Vec<(Position, At, i32)> {
    let mut asked = Vec::new();
    for asked_ply in plies {
        for asked_remaining in remaining.saturating_sub(1).max(1)..=remaining + 1 {
            asked.push((*position, (asked_ply, asked_remaining)));
        }
    }
    for movement in position.legal_moves() {
        for asked_remaining in remaining.saturating_sub(1).max(1)..=remaining {
            asked.push((
                play_legal_move(position, movement),
                (ply + 1, asked_remaining),
            ));
        }
    }
    asked
        .into_iter()
        .map(|(position, at)| {
            let plain = plain_at_ply(reference, &position, at);
            (position, at, plain)
        })
        .collect()
}

/// Whatever the search stores, it stores only what is true of the position
/// it stores it for (D93). Each position of `fills` is searched with each of
/// `fill_windows` from an empty table, so that it stores a lower bound, an
/// upper bound or a score, with the positions below it: among them a bound
/// that is not the position's score, and one at the very edge of its window.
/// Then, with what that left, each position of `asked` is searched with each
/// window `beside` plain minimax's score there, the windows that show
/// whether a wrong entry is used. Every search, the fill included, says only
/// what plain minimax's score allows (`check_on_its_side`).
///
/// The probe is asked nothing here: a search that calls the probe correctly
/// fails this when it stores the wrong thing. Each fill is a named case from
/// an empty table; `sequence.rs` adds fills on tables never emptied.
/// fisher-cba.7: the copies of clauses 2 and 4 in the list at the top of
/// this module.
fn check_a_filled_table(reference: Reference) -> TestResult {
    for Fill {
        position,
        at,
        asked_at_plies,
    } in fills()?
    {
        let plain = plain_at_ply(reference, &position, at);
        let asked = asked(reference, &position, at, asked_at_plies);
        for fill in fill_windows(reference, &position, at, plain)? {
            for (target, target_at, target_plain) in &asked {
                for window in beside(*target_plain) {
                    // The fill again, from an empty table, so that no other
                    // search changed what it left.
                    let mut memory = memory(ROOMY);
                    search_to_the_end(&mut memory, &position, at, fill)?;
                    let result = search_to_the_end(&mut memory, target, *target_at, window)?;
                    let case = format!("{} filled at {at:?} with {fill:?}", position.to_fen());
                    check_on_its_side(
                        reference,
                        target,
                        (*target_at, *target_plain),
                        window,
                        &result,
                        &case,
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn a_filled_table_says_only_what_is_true_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(1_080_298, 6_827);
    check_a_filled_table(Reference::PastTheHorizon)
}

/// `an_interrupted_position_gets_no_entry` below the position whose search
/// was interrupted (D93). A position below it whose search was still running
/// did not finish either, and gets no entry; nor is a score or a bound stored
/// for it from what its search had found by then. In `LOSING_CAPTURE` that
/// is less than its score once Black has tried only the losing capture.
///
/// The search of `LOSING_CAPTURE` is refused the move it asks to play at
/// each count from the first until it finishes, each time from an empty
/// table and with the full window and windows with alpha and with beta at
/// plain minimax's score. Then the position and each position one legal
/// move after it are searched with each window `beside` plain minimax's
/// score there, and say only what plain minimax's score allows. An entry a
/// finished search below left is true, so it passes. fisher-cba.7: the copy
/// that stores, for a position whose search was interrupted below the first
/// one, what that search had found.
fn check_nothing_false_below(reference: Reference) -> TestResult {
    let position = Position::from_fen(LOSING_CAPTURE.fen)?;
    let at = (PLY, LOSING_CAPTURE.remaining);
    let plain = plain_at_ply(reference, &position, at);
    let mut asked = vec![(position, at, plain)];
    for movement in position.legal_moves() {
        let below = play_legal_move(&position, movement);
        let below_at = (PLY + 1, LOSING_CAPTURE.remaining - 1);
        asked.push((below, below_at, plain_at_ply(reference, &below, below_at)));
    }
    // Whether the search is interrupted when it is refused its move number
    // `refused`, with what it leaves in `memory`.
    let interrupted = |memory: &mut MemoryWithTable, window, refused| {
        let mut asks = 0;
        search_node(memory, &position, at, window, || {
            asks += 1;
            asks >= refused
        })
        .is_none()
    };
    for interrupted_window in [FULL_WINDOW, (plain, i32::MAX), (-i32::MAX, plain)] {
        for refused in 1.. {
            if !interrupted(&mut memory(ROOMY), interrupted_window, refused) {
                break;
            }
            let case = format!("interrupted with {interrupted_window:?} at its move {refused}");
            for (target, target_at, target_plain) in &asked {
                for window in beside(*target_plain) {
                    let mut memory = memory(ROOMY);
                    interrupted(&mut memory, interrupted_window, refused);
                    let result = search_to_the_end(&mut memory, target, *target_at, window)?;
                    check_on_its_side(
                        reference,
                        target,
                        (*target_at, *target_plain),
                        window,
                        &result,
                        &case,
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn an_interrupted_search_leaves_nothing_false_below_it_past_the_horizon() -> TestResult {
    // Measured by GPT-6.2 Astra in the review of #284 (fisher-b2e.3): by the
    // material count 309,841 nodes in all and at most 133 in one search;
    // under `PeSTO`'s tables 1,272,360 in all and at most 278. The total
    // grows past four times the material count's, so it takes the tables'
    // total; the largest search keeps the material count's, 532 after the
    // factor of four, which the tables' 278 stays within.
    let _budget = crate::tests::node_budget::measured_budget(1_272_360, 133);
    check_nothing_false_below(Reference::PastTheHorizon)
}

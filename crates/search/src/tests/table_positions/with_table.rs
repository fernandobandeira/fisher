#![cfg(test)]
//! Staged by fisher-cba.2: the checks the transposition table has to pass.
//! Nothing declares this module yet. fisher-cba.4 activates it with
//! `mod with_table;` in `table_positions.rs`, and fisher-cba.7 must pass it
//! unchanged. The checks of remembered scores, which a table of best moves
//! alone cannot pass, are staged beside it in `with_scores.rs`, which
//! fisher-cba.7 activates.
//!
//! Waits for: a move order memory that holds a transposition table of a
//! chosen number of entries (fisher-cba.4). Three functions below are the
//! seam for both modules, and each is the one place its call is made:
//! - `memory` calls `MemoryWithTable::with_table_entries(entries)`. That
//!   constructor is private to `search` and compiled only for its tests
//!   (`#[cfg(test)]`): these tests live inside `search`, and no other crate
//!   needs a small table, so it is not an export. It spares each test a
//!   table of 16 MiB.
//! - `has_entry` calls `MemoryWithTable::table_entry(hash)`, proposed in the
//!   same way: private, compiled only for the tests, it reads the table by
//!   position hash and returns the entry whose full hash is `hash`, of
//!   whatever kind, if the table holds one.
//! - `search_node` searches one position below the root as the search does
//!   at that ply, with the memory's table. It is written against the private
//!   `search` as it stands, and fisher-cba.4 changes it to hand that search
//!   the table. `at_ply` and `seen_from_the_node` beside it follow how that
//!   search holds a score today; if fisher-cba.7 changes that, it changes
//!   them with it.
//!
//! If fisher-cba.4 builds another seam, change only those functions. If
//! fisher-cba.8 moves the table out of the move order memory, it may have to
//! adapt `search_node` as well as `memory`.
//!
//! Every expected value comes from plain minimax, never from a search with a
//! table: at the horizon, and past it for the successors of fisher-qd7 (see
//! `Reference`).
//!
//! Each test names the broken copies on which its activating ticket shows it
//! failing. fisher-cba.4: a copy that plays the remembered `Move` itself, the
//! position it carries included, instead of matching it against the legal
//! moves of the position in hand (D68); one that stores an entry, a best
//! move alone included, for a position whose search was interrupted (D93);
//! and one that ignores the table's move.
//! fisher-cba.7 shows these tests and those of `with_scores.rs` failing on
//! the broken copies listed at the top of `with_scores.rs`, one for each
//! clause of D93.

use std::{cmp::Reverse, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    super::{
        comparison::{move_text, score_value},
        several_variations::check_first_variation,
    },
    MateAtTwoPlies, Reference, SAME_HASH, SHARED_SLOT, TRANSPOSED, WINDOW_AT_THE_ROOT,
    WINDOW_BELOW_THE_ROOT, is_quiet,
};
use crate::tests::{MemoryWithTable, search_depth};
use crate::{CHECKMATE, FinishedResult, Score, SearchProgress, move_order::KillerMoves};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The one call to the seam of fisher-cba.4: a move order memory whose
/// transposition table holds `entries` entries, all empty.
pub(super) fn memory(entries: usize) -> MemoryWithTable {
    MemoryWithTable::with_table_entries(entries)
}

/// The one call to the second seam of fisher-cba.4: whether `memory`'s
/// table holds an entry, of any kind, for `position`'s full position hash.
pub(super) fn has_entry(memory: &MemoryWithTable, position: &Position) -> bool {
    memory.table_entry(position.position_hash()).is_some()
}

/// What the search of one position below the root returned.
pub(super) struct NodeResult {
    /// As the search holds it: see `at_ply`.
    pub(super) score: i32,
    /// The position's best variation, empty when no move was best.
    pub(super) variation: Vec<Move>,
}

/// The one call to the search of a position below the root: `position`,
/// `ply` plies below a root, searched to `remaining` plies with the window
/// `(alpha, beta)` and `memory`'s table, as the search does at that ply.
/// `interrupted` is asked before each move is played; `None` means it
/// refused one and the search of `position` did not finish.
pub(super) fn search_node(
    memory: &mut MemoryWithTable,
    position: &Position,
    (ply, remaining): (u8, u8),
    window: (i32, i32),
    mut interrupted: impl FnMut() -> bool,
) -> Option<NodeResult> {
    memory
        .order
        .killers
        .resize(usize::from(ply + remaining), KillerMoves::default());
    let mut progress =
        SearchProgress::new(&[], position, &mut memory.order.killers, &mut memory.table);
    let mut variations: Vec<Vec<Move>> = (0..remaining).map(|_| Vec::new()).collect();
    let score = crate::search(
        position,
        ply,
        window,
        &mut progress,
        &mut variations,
        &[],
        &mut || {
            (!interrupted())
                .then_some(())
                .ok_or(crate::DepthError::Interrupted)
        },
    )
    .ok()?;
    Some(NodeResult {
        score,
        variation: variations.into_iter().next().unwrap_or_default(),
    })
}

/// A score from a position's side to move, as the search holds it for a
/// position `ply` plies below the root: centipawns as they are, and a mate
/// counted in plies from the root.
pub(super) fn at_ply(score: Score, ply: u8) -> i32 {
    match score {
        Score::Centipawns(value) => value,
        Score::Mate { plies, winning } => {
            let from_the_root = i32::from(ply) + i32::from(plies);
            if winning {
                CHECKMATE - from_the_root
            } else {
                from_the_root - CHECKMATE
            }
        }
    }
}

/// The opposite of `at_ply`: a mate counted in plies from the position.
pub(super) fn seen_from_the_node(value: i32, ply: u8) -> Score {
    let from_the_root = CHECKMATE - value.abs();
    match u8::try_from(from_the_root - i32::from(ply)) {
        Ok(plies) if from_the_root < 1_000 => Score::Mate {
            plies,
            winning: value > 0,
        },
        _ => Score::Centipawns(value),
    }
}

/// The count at which `interrupt` refuses a move.
const INTERRUPT_AT: u32 = super::INTERRUPTED.interrupt_at;
const _: () = assert!(INTERRUPT_AT == super::INTERRUPTED_PAST_THE_HORIZON.interrupt_at);

pub(super) const FULL_WINDOW: (i32, i32) = (-i32::MAX, i32::MAX);

/// The ply below the root at which a check that probes one position searches
/// it, unless it compares two plies.
pub(super) const PLY: u8 = 1;

fn never() -> bool {
    false
}

/// Searches `position` with `window` and refuses the move it asks to play at
/// `interrupt_at` of `Reference::interrupted`, the same 20 for both
/// references, which comes before its search finishes
/// (`the_interrupted_position_has_more_moves_than_the_refusal`).
pub(super) fn interrupt(
    memory: &mut MemoryWithTable,
    position: &Position,
    at: (u8, u8),
    window: (i32, i32),
) -> Result<(), String> {
    let mut asked = 0;
    let result = search_node(memory, position, at, window, || {
        asked += 1;
        asked >= INTERRUPT_AT
    });
    match result {
        None => Ok(()),
        Some(_) => Err(format!(
            "{}: the search was not interrupted",
            position.to_fen()
        )),
    }
}

pub(super) fn search_to_the_end(
    memory: &mut MemoryWithTable,
    position: &Position,
    at: (u8, u8),
    window: (i32, i32),
) -> Result<NodeResult, String> {
    search_node(memory, position, at, window, never)
        .ok_or_else(|| format!("{} did not finish", position.to_fen()))
}

/// A score strictly inside the window is exact, so the position's variation
/// can be reported. It must come from the search (D93): it replays through
/// the legal moves of each position it reaches, is as long as the remaining
/// depth or ends where no legal move is left (past the horizon: where
/// `Reference::check_each_prefix` allows it to end), and leads to the score.
pub(super) fn check_exact(
    reference: Reference,
    position: &Position,
    (ply, remaining): (u8, u8),
    result: &NodeResult,
    case: &str,
) -> Result<(), String> {
    let expected = reference.minimax_at(position, (ply, remaining)).score;
    let actual = seen_from_the_node(result.score, ply);
    if actual != expected {
        return Err(format!(
            "{case}: score {actual:?}, the reference {expected:?}"
        ));
    }
    reference
        .check_each_prefix_at(position, (ply, remaining), expected, &result.variation)
        .map_err(|error| format!("{case}: {error}"))?;
    if reference != Reference::AtTheHorizon {
        return Ok(());
    }
    let end = result
        .variation
        .iter()
        .last()
        .map_or(*position, |movement| movement.play());
    if result.variation.len() < usize::from(remaining) && !end.legal_moves().is_empty() {
        return Err(format!(
            "{case}: a variation of {} plies, not {remaining}",
            result.variation.len()
        ));
    }
    Ok(())
}

fn search_root(
    root: &Position,
    depth: u8,
    setting: u8,
    memory: &mut MemoryWithTable,
) -> Result<FinishedResult, String> {
    let setting = NonZeroU8::new(setting).ok_or("setting 0")?;
    search_depth(root, depth, setting, memory, || false)
        .ok_or_else(|| format!("{} at depth {depth} did not finish", root.to_fen()))
}

/// Searches every depth from 1 to `depth` with one memory, as a `go` does,
/// and checks every depth against the reference, not only the last.
fn deepen_and_check(
    reference: Reference,
    root: &Position,
    depth: u8,
    memory: &mut MemoryWithTable,
    table: &str,
) -> TestResult {
    for each in 1..=depth {
        let result = search_root(root, each, 1, memory)?;
        check_against_the_reference(reference, root, each, &result, &case(root, each, table))?;
    }
    Ok(())
}

/// The score, an equal-best root move, and a first variation that leads to
/// the score through the best replies (D16, D71).
fn check_against_the_reference(
    reference: Reference,
    root: &Position,
    depth: u8,
    result: &FinishedResult,
    case: &str,
) -> Result<(), String> {
    let expected = reference.minimax(root, depth);
    if result.score != expected.score {
        return Err(format!(
            "{case}: score {:?}, the reference {:?}",
            result.score, expected.score
        ));
    }
    match result.variations.first() {
        None if expected.root_moves.is_empty() => Ok(()),
        None => Err(format!("{case}: no variation")),
        Some((score, moves)) => {
            let root_move = moves
                .first()
                .ok_or_else(|| format!("{case}: no root move"))?;
            if *score != expected.score || !expected.root_moves.contains(&(*root_move, *score)) {
                return Err(format!(
                    "{case}: {} with {score:?} is not an equal best move",
                    move_text(*root_move)
                ));
            }
            reference
                .check_each_prefix(root, depth, *score, moves)
                .map_err(|error| format!("{case}: {error}"))
        }
    }
}

/// fisher-esh.11, from the review of pull request #236: a position the
/// search enters below the root lies after the root, so its own second
/// occurrence is a draw (D121). The white fortress of
/// `draws::second_occurrence`, entered at ply 1 with four plies left: every
/// move of White's king steps out, Black's forced replies come back, and
/// White's king steps back at ply 4 below it, so the fortress occurs again
/// at ply 5. The search on main scores it cp 0 (`search_node`), and the
/// reference below the root agrees, score and variation (`check_exact`).
/// The reference that took the position as the root, where an occurrence
/// does not count, gave cp -200, and `check_exact` failed with it.
#[test]
fn below_the_root_the_position_entered_counts_for_the_second_occurrence() -> TestResult {
    const FORTRESS: &str = "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1";
    let fortress = Position::from_fen(FORTRESS)?;
    let at = (PLY, 4);
    let result = search_to_the_end(&mut memory(ROOMY), &fortress, at, FULL_WINDOW)?;
    assert_eq!(seen_from_the_node(result.score, PLY), Score::Centipawns(0));
    for reference in [
        Reference::PastTheHorizon,
        Reference::PastTheHorizonWithCutoffsInside,
    ] {
        check_exact(reference, &fortress, at, &result, FORTRESS)?;
        assert_eq!(
            reference.minimax_at(&fortress, at).score,
            Score::Centipawns(0)
        );
        // Taken as the root, the fortress's own occurrence does not count.
        assert_eq!(
            reference.minimax(&fortress, 4).score,
            Score::Centipawns(-200)
        );
    }
    Ok(())
}

/// Two positions with the same position hash that differ only in their move
/// counters (D86). The first's entry holds its best move, which is legal in
/// the second; the second's search must play its own legal move, so every
/// move of its variation is one of the legal moves of the position it is
/// played from, and reaches that position's counters (D68). fisher-cba.4:
/// the copy that plays the remembered `Move` itself.
#[test]
fn a_remembered_move_is_played_from_the_position_in_hand() -> TestResult {
    check_a_remembered_move(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn a_remembered_move_is_played_from_the_position_in_hand_past_the_horizon() -> TestResult {
    check_a_remembered_move(Reference::PastTheHorizon)
}

fn check_a_remembered_move(reference: Reference) -> TestResult {
    let [first, second] = SAME_HASH.fens.map(Position::from_fen);
    let (first, second) = (first?, second?);
    let at = (PLY, SAME_HASH.remaining);
    let mut memory = memory(ROOMY);
    let filled = search_to_the_end(&mut memory, &first, at, FULL_WINDOW)?;
    check_exact(reference, &first, at, &filled, "the first position")?;
    let result = search_to_the_end(&mut memory, &second, at, FULL_WINDOW)?;
    check_exact(
        reference,
        &second,
        at,
        &result,
        "the second position after the first",
    )?;
    Ok(())
}

/// The table's move is tried first, before a capture, also when its entry
/// comes from a greater remaining depth than the position in hand needs.
/// The implementer of fisher-cba.4 wrote this check; the check author took
/// its expected values from plain minimax instead. Every move plain minimax
/// scores best to the deeper depth is quiet, so the move the deeper search
/// leaves is quiet, whichever it is. To the shallower depth each of those
/// scores +300 and the capture of the pawn +400 (`DEEPER_ENTRY`). With beta
/// at +300 the remembered move, tried first, reaches beta at the first move
/// played: the score is +300 after one node. A capture tried first would
/// reach beta too, with +400. fisher-cba.4: the copy that ignores the
/// table's move. Past the horizon the scores are those of
/// `DEEPER_ENTRY_PAST_THE_HORIZON`, +100 and +200, and after the remembered
/// move the other side has no capture, so nothing is played past the
/// horizon (`a_deeper_entry_scores_its_position_differently`).
#[test]
fn the_table_move_is_tried_before_a_capture() -> TestResult {
    check_the_table_move_first(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_table_move_is_tried_before_a_capture_past_the_horizon() -> TestResult {
    check_the_table_move_first(Reference::PastTheHorizon)
}

fn check_the_table_move_first(reference: Reference) -> TestResult {
    let entry = reference.deeper_entry();
    let position = Position::from_fen(entry.fen)?;
    let deeper = reference.minimax_at(&position, (PLY, entry.deeper));
    let shallower = reference.minimax_at(&position, (PLY, entry.shallower));
    let shallower_score = |movement: Move| {
        shallower
            .root_moves
            .iter()
            .find(|&&(candidate, _)| candidate == movement)
            .map(|&(_, score)| score)
    };
    let remembered: Vec<_> = deeper
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == deeper.score)
        .map(|&(movement, _)| movement)
        .collect();
    assert_ne!(remembered.len(), 0, "no best move to the deeper depth");
    for &movement in &remembered {
        assert!(is_quiet(&position, movement), "{}", move_text(movement));
        assert_eq!(
            shallower_score(movement),
            Some(entry.quiet_at_shallower),
            "{}",
            move_text(movement)
        );
    }
    assert_eq!(shallower.score, entry.shallower_score);
    let beta = at_ply(entry.quiet_at_shallower, PLY);

    let mut memory = memory(ROOMY);
    search_to_the_end(&mut memory, &position, (PLY, entry.deeper), FULL_WINDOW)?;
    let mut nodes = 0;
    let result = search_node(
        &mut memory,
        &position,
        (PLY, entry.shallower),
        (beta - 1, beta),
        || {
            nodes += 1;
            nodes > 1
        },
    )
    .ok_or("the first move played did not reach beta")?;
    assert_eq!((result.score, nodes), (beta, 1));
    Ok(())
}

/// Enough entries that the corpus seldom throws one out.
pub(super) const ROOMY: usize = 1 << 12;
/// So few that entries are thrown out all the time.
const SMALL: usize = 4;
/// Every position uses the one slot.
const ONE_SLOT: usize = 1;

/// From an empty table, deepening to each depth of the corpus of fisher-4yn,
/// and to its depth the sample position whose variation passes a position
/// reached before with other counters (`TRANSPOSED`). fisher-cba.4: the D68
/// copy, through that position alone; the corpus does not show it.
/// fisher-cba.7: the copy that uses a greater remaining depth.
#[test]
fn the_corpus_from_an_empty_table() -> TestResult {
    check_the_corpus_from_an_empty_table(Reference::AtTheHorizon)?;
    check_the_transposed_position(Reference::AtTheHorizon)
}

/// Past the horizon, the small corpus of `Reference::visit_corpus`, judged
/// by the reference without cutoffs.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_corpus_from_an_empty_table_past_the_horizon() -> TestResult {
    check_the_corpus_from_an_empty_table(Reference::PastTheHorizon)
}

/// The whole corpus at today's depths and `TRANSPOSED`, judged by the third
/// form (D153), as the test at the horizon judges them. The search of
/// fisher-esh.5 sends `TRANSPOSED`'s variation another way, so past the
/// horizon the position no longer shows the D68 copy, and no other position
/// scanned does (`TRANSPOSED` says where the copy is caught instead).
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn the_corpus_from_an_empty_table_on_the_whole_corpus_past_the_horizon() -> TestResult {
    check_the_corpus_from_an_empty_table(Reference::PastTheHorizonWithCutoffsInside)?;
    check_the_transposed_position(Reference::PastTheHorizonWithCutoffsInside)
}

fn check_the_corpus_from_an_empty_table(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        deepen_and_check(reference, root, depth, &mut memory(ROOMY), "an empty table")
    })
}

fn check_the_transposed_position(reference: Reference) -> TestResult {
    let root = Position::from_fen(TRANSPOSED.fen)?;
    deepen_and_check(
        reference,
        &root,
        TRANSPOSED.depth,
        &mut memory(ROOMY),
        "an empty table",
    )
}

/// From the table an earlier search of the position two plies before left,
/// with the rest of its move order memory. Every depth of the later search
/// is checked, because an entry of the earlier search has a greater
/// remaining depth than the later search's shallower depths need.
/// fisher-cba.4: the D68 copy. fisher-cba.7: the copy that uses a greater
/// remaining depth.
#[test]
fn the_corpus_from_a_table_filled_two_plies_before() -> TestResult {
    check_the_corpus_filled_two_plies_before(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_corpus_from_a_table_filled_two_plies_before_past_the_horizon() -> TestResult {
    check_the_corpus_filled_two_plies_before(Reference::PastTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn the_corpus_from_a_table_filled_two_plies_before_on_the_whole_corpus_past_the_horizon()
-> TestResult {
    check_the_corpus_filled_two_plies_before(Reference::PastTheHorizonWithCutoffsInside)
}

/// Past the horizon the roots two plies after the corpus's are judged by
/// the third form (D153), whose every root move's score is exact: the form
/// without cutoffs plays every capture sequence of positions it was not
/// chosen for, and did not finish one of them in nine minutes in release.
fn check_the_corpus_filled_two_plies_before(reference: Reference) -> TestResult {
    let judge = if reference == Reference::AtTheHorizon {
        reference
    } else {
        Reference::PastTheHorizonWithCutoffsInside
    };
    reference.visit_corpus(|earlier, depth| {
        let Some(root) = two_plies_after(earlier) else {
            return Ok(());
        };
        let mut memory = memory(ROOMY);
        for each in 1..=depth {
            search_root(earlier, each, 1, &mut memory)?;
        }
        let filled = format!("a table filled at {}", earlier.to_fen());
        deepen_and_check(judge, &root, depth, &mut memory, &filled)
    })
}

/// From the table a search of the same root to the corpus depth left, every
/// lesser depth searched again and checked. fisher-cba.7: the copy that
/// uses a greater remaining depth.
#[test]
fn the_corpus_from_a_table_a_deeper_search_filled() -> TestResult {
    check_the_corpus_a_deeper_search_filled(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_corpus_from_a_table_a_deeper_search_filled_past_the_horizon() -> TestResult {
    check_the_corpus_a_deeper_search_filled(Reference::PastTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn the_corpus_from_a_table_a_deeper_search_filled_on_the_whole_corpus_past_the_horizon()
-> TestResult {
    check_the_corpus_a_deeper_search_filled(Reference::PastTheHorizonWithCutoffsInside)
}

fn check_the_corpus_a_deeper_search_filled(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        let mut memory = memory(ROOMY);
        for each in 1..=depth {
            search_root(root, each, 1, &mut memory)?;
        }
        let filled = format!("a table filled to depth {depth}");
        deepen_and_check(
            reference,
            root,
            depth.saturating_sub(1),
            &mut memory,
            &filled,
        )
    })
}

/// The first legal move and the first legal reply, in legal order.
fn two_plies_after(position: &Position) -> Option<Position> {
    let first = position.legal_moves().first()?.play();
    Some(first.legal_moves().first()?.play())
}

/// From a table of four entries. fisher-cba.7: the copies that use a
/// greater remaining depth or skip the full position hash. Not the D68 copy
/// of fisher-cba.4: four entries throw out the entry a position leaves
/// before the search reaches it again by another path, so the copy's
/// remembered `Move` is never played where its counters differ. On that
/// copy at 9ad1cba this check passed, and so did a search of all 300
/// positions of `strength/ordering-sample.tsv` at depths 4 and 5 with four
/// entries. `a_remembered_move_is_played_from_the_position_in_hand`, the
/// corpus checks from an empty table and from a table filled two plies
/// before, and `mates_reached_at_two_plies` are its checks.
#[test]
fn the_corpus_from_a_small_table() -> TestResult {
    check_the_corpus_from_a_small_table(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_corpus_from_a_small_table_past_the_horizon() -> TestResult {
    check_the_corpus_from_a_small_table(Reference::PastTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn the_corpus_from_a_small_table_on_the_whole_corpus_past_the_horizon() -> TestResult {
    check_the_corpus_from_a_small_table(Reference::PastTheHorizonWithCutoffsInside)
}

fn check_the_corpus_from_a_small_table(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        deepen_and_check(reference, root, depth, &mut memory(SMALL), "a small table")
    })
}

/// A position whose own search is interrupted gets no entry of any kind,
/// not even a best move (D93). Entries of positions below it whose searches
/// finished may stay, so the table is read for this position's hash alone.
/// First, the same position searched to the end from an empty table gets an
/// entry: the table is read where one would be. Then, from another empty
/// table, its search is interrupted, it has no entry, and searched to the
/// end with what the interrupted search left, it agrees with plain minimax.
/// fisher-cba.4 and fisher-cba.7: the copy that stores an entry for an
/// interrupted search.
#[test]
fn an_interrupted_search_leaves_no_entry_for_its_position() -> TestResult {
    check_an_interrupted_search(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn an_interrupted_search_leaves_no_entry_for_its_position_past_the_horizon() -> TestResult {
    check_an_interrupted_search(Reference::PastTheHorizon)
}

fn check_an_interrupted_search(reference: Reference) -> TestResult {
    let interrupted = reference.interrupted();
    let position = Position::from_fen(interrupted.fen)?;
    let at = (PLY, interrupted.remaining);

    let mut finished = memory(ROOMY);
    search_to_the_end(&mut finished, &position, at, FULL_WINDOW)?;
    if !has_entry(&finished, &position) {
        return Err("a finished search left no entry for its position".into());
    }

    let mut memory = memory(ROOMY);
    interrupt(&mut memory, &position, at, FULL_WINDOW)?;
    if has_entry(&memory, &position) {
        return Err("the interrupted search left an entry for its position".into());
    }
    let after = search_to_the_end(&mut memory, &position, at, FULL_WINDOW)?;
    check_exact(
        reference,
        &position,
        at,
        &after,
        "after the interrupted search",
    )?;
    Ok(())
}

/// From the table a search left when it was interrupted halfway through the
/// same depth. `an_interrupted_search_leaves_no_entry_for_its_position` is
/// the check of the copy that stores an entry for an interrupted search;
/// this one runs the whole corpus after one.
#[test]
fn the_corpus_after_an_interrupted_search() -> TestResult {
    check_the_corpus_after_an_interrupted_search(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_corpus_after_an_interrupted_search_past_the_horizon() -> TestResult {
    check_the_corpus_after_an_interrupted_search(Reference::PastTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn the_corpus_after_an_interrupted_search_on_the_whole_corpus_past_the_horizon() -> TestResult {
    check_the_corpus_after_an_interrupted_search(Reference::PastTheHorizonWithCutoffsInside)
}

fn check_the_corpus_after_an_interrupted_search(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        let mut memory = memory(ROOMY);
        interrupt_halfway(root, depth, &mut memory)?;
        let result = search_root(root, depth, 1, &mut memory)?;
        let interrupted = "a table left by an interrupted search";
        check_against_the_reference(
            reference,
            root,
            depth,
            &result,
            &case(root, depth, interrupted),
        )?;
        Ok(())
    })
}

/// Deepens to `depth - 1`, then interrupts `depth` halfway through its nodes.
fn interrupt_halfway(root: &Position, depth: u8, memory: &mut MemoryWithTable) -> TestResult {
    // An uninterrupted search is counted only to choose where to interrupt.
    // No expected value comes from it.
    let nodes = nodes_reached(root, depth)?;
    for earlier in 1..depth {
        search_root(root, earlier, 1, memory)?;
    }
    let mut seen = 0;
    let finished = search_depth(root, depth, NonZeroU8::MIN, memory, || {
        seen += 1;
        seen > nodes / 2
    });
    if finished.is_some() && nodes > 0 {
        return Err(format!("{} at depth {depth}: not interrupted", root.to_fen()).into());
    }
    Ok(())
}

/// How many times a search deepening to `depth` asks whether to stop at it.
fn nodes_reached(root: &Position, depth: u8) -> Result<u32, String> {
    let mut memory = memory(ROOMY);
    for earlier in 1..depth {
        search_root(root, earlier, 1, &mut memory)?;
    }
    let mut nodes = 0;
    search_depth(root, depth, NonZeroU8::MIN, &mut memory, || {
        nodes += 1;
        false
    })
    .ok_or_else(|| format!("{} at depth {depth} did not finish", root.to_fen()))?;
    Ok(nodes)
}

/// At every setting the corpus uses, deepening from an empty table: every
/// variation is full length, replays and leads to its exact score at its
/// place, and the first equals the result at a setting of 1 (D48, D73).
/// fisher-cba.7: the copy that ends a reported variation with a remembered
/// score.
#[test]
fn every_reported_variation_with_a_table() -> TestResult {
    check_every_reported_variation(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn every_reported_variation_with_a_table_past_the_horizon() -> TestResult {
    check_every_reported_variation(Reference::PastTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn every_reported_variation_with_a_table_on_the_whole_corpus_past_the_horizon() -> TestResult {
    check_every_reported_variation(Reference::PastTheHorizonWithCutoffsInside)
}

fn check_every_reported_variation(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        let single = deepen(root, depth, 1, &mut memory(ROOMY))?;
        let single = single
            .variations
            .first()
            .map(|(score, moves)| (*score, moves.as_slice()));
        for setting in [2, 3, 255] {
            let result = deepen(root, depth, setting, &mut memory(ROOMY))?;
            let variations: Vec<_> = result
                .variations
                .iter()
                .map(|(score, moves)| (*score, moves.as_slice()))
                .collect();
            reference
                .check_variations(root, depth, setting, &variations)
                .and_then(|()| check_first_variation(&variations, single))
                .map_err(|error| {
                    format!(
                        "{} at depth {depth}, setting {setting}: {error}",
                        root.to_fen()
                    )
                })?;
        }
        Ok(())
    })
}

/// Searches every depth from 1 to `depth` with one memory, as a `go` does.
fn deepen(
    root: &Position,
    depth: u8,
    setting: u8,
    memory: &mut MemoryWithTable,
) -> Result<FinishedResult, String> {
    for earlier in 1..depth {
        search_root(root, earlier, setting, memory)?;
    }
    search_root(root, depth, setting, memory)
}

/// The window-edge positions, from a roomy and from a small table: at every
/// depth up to the chosen one, the root moves and scores at every place are
/// plain minimax's ranking, with ties kept in legal order behind the
/// previous best move (D48, D73), and the first variation equals the result
/// at a setting of 1. This runs the whole search where it moves alpha down
/// by one; whether a table reaches a bound stored at the old alpha there
/// depends on the table, so
/// `with_scores::a_bound_at_alpha_does_not_answer_alpha_minus_one` is the
/// check of that copy.
#[test]
fn the_window_edges() -> TestResult {
    check_the_window_edges(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_window_edges_past_the_horizon() -> TestResult {
    check_the_window_edges(Reference::PastTheHorizon)
}

fn check_the_window_edges(reference: Reference) -> TestResult {
    for (setting, last_depth, fen) in WINDOW_AT_THE_ROOT.into_iter().chain(WINDOW_BELOW_THE_ROOT) {
        let root = Position::from_fen(fen)?;
        for entries in [ROOMY, SMALL] {
            let mut ranked_memory = memory(entries);
            let mut single_memory = memory(entries);
            let mut previous_best = None;
            for depth in 1..=last_depth {
                let case = format!("{fen} at depth {depth}, setting {setting}, {entries} entries");
                let expected = ranking(reference, &root, depth, previous_best);
                previous_best = expected.first().map(|&(movement, _)| movement);
                let result = search_root(&root, depth, setting, &mut ranked_memory)?;
                let actual: Vec<_> = result
                    .variations
                    .iter()
                    .filter_map(|(score, moves)| {
                        moves.first().map(|&root_move| (root_move, *score))
                    })
                    .collect();
                let expected: Vec<_> = expected.into_iter().take(usize::from(setting)).collect();
                assert_eq!(text(&actual), text(&expected), "{case}");

                let single = search_root(&root, depth, 1, &mut single_memory)?;
                let variations: Vec<_> = result
                    .variations
                    .iter()
                    .map(|(score, moves)| (*score, moves.as_slice()))
                    .collect();
                let single = single
                    .variations
                    .first()
                    .map(|(score, moves)| (*score, moves.as_slice()));
                reference
                    .check_variations(&root, depth, setting, &variations)
                    .and_then(|()| check_first_variation(&variations, single))
                    .map_err(|error| format!("{case}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// The reference's root moves best first. Among equal scores the previous
/// best move comes first if it is still equal best, then legal order.
fn ranking(
    reference: Reference,
    root: &Position,
    depth: u8,
    previous_best: Option<Move>,
) -> Vec<(Move, Score)> {
    let plain = reference.minimax(root, depth);
    let mut ranked = plain.root_moves;
    // The stable sort keeps the reference's legal order within a tie.
    ranked.sort_by_key(|&(movement, score)| {
        (
            Reverse(score_value(score)),
            score != plain.score || Some(movement) != previous_best,
        )
    });
    ranked
}

fn text(moves: &[(Move, Score)]) -> Vec<(String, Score)> {
    moves
        .iter()
        .map(|&(movement, score)| (move_text(movement), score))
        .collect()
}

/// The positions with a forced mate reached at two plies, deepened from one
/// table through the depth that reaches the mate at the later ply, at
/// settings 1 and 255: every depth's score, root move and variations agree
/// with plain minimax. Whether the search meets the first entry again at
/// the later ply with a window it can end depends on the table, so
/// `with_scores::a_mate_is_restored_for_the_ply_in_hand` is the check of
/// the copy that stores a mate distance from the root.
#[test]
fn mates_reached_at_two_plies() -> TestResult {
    check_mates_reached_at_two_plies(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn mates_reached_at_two_plies_past_the_horizon() -> TestResult {
    check_mates_reached_at_two_plies(Reference::PastTheHorizon)
}

fn check_mates_reached_at_two_plies(reference: Reference) -> TestResult {
    for MateAtTwoPlies {
        root, first_depth, ..
    } in [reference.mates(), reference.is_mated()]
    {
        let position = Position::from_fen(root)?;
        for setting in [1, 255] {
            let mut memory = memory(ROOMY);
            for depth in 1..=first_depth + 2 {
                let result = search_root(&position, depth, setting, &mut memory)?;
                let case = format!("{root} at depth {depth}, setting {setting}");
                check_against_the_reference(reference, &position, depth, &result, &case)?;
                let variations: Vec<_> = result
                    .variations
                    .iter()
                    .map(|(score, moves)| (*score, moves.as_slice()))
                    .collect();
                reference
                    .check_variations(&position, depth, setting, &variations)
                    .map_err(|error| format!("{case}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// Two positions with different position hashes in a table of one slot,
/// searched one after the other with one memory, in both orders (D88).
/// Neither gets the other's score or bound. fisher-cba.7: the copy that
/// skips the full position hash. A correct comparison of the full hash turns
/// the other position's entry away before its move could be played, so the
/// D68 copy is `a_remembered_move_is_played_from_the_position_in_hand`'s.
#[test]
fn two_positions_in_one_slot() -> TestResult {
    check_two_positions_in_one_slot(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn two_positions_in_one_slot_past_the_horizon() -> TestResult {
    check_two_positions_in_one_slot(Reference::PastTheHorizon)
}

fn check_two_positions_in_one_slot(reference: Reference) -> TestResult {
    let [first, second] = SHARED_SLOT.map(Position::from_fen);
    let (first, second) = (first?, second?);
    for (earlier, later) in [(first, second), (second, first)] {
        let mut memory = memory(ONE_SLOT);
        for depth in 1..=3 {
            search_root(&earlier, depth, 1, &mut memory)?;
            let result = search_root(&later, depth, 1, &mut memory)?;
            let after = format!("one slot after {}", earlier.to_fen());
            check_against_the_reference(
                reference,
                &later,
                depth,
                &result,
                &case(&later, depth, &after),
            )?;
        }
    }
    Ok(())
}

fn case(root: &Position, depth: u8, table: &str) -> String {
    format!("{} at depth {depth} from {table}", root.to_fen())
}

/// The cases of the six checks on the whole corpus above with the reference
/// standing in for the search: every root of the corpus at today's depths,
/// each root two plies after it, and `TRANSPOSED`, each depth checked as
/// `check_against_the_reference` checks a search's, and the last depth at
/// settings 2, 3 and 255 as `check_every_reported_variation` does. It times
/// the reference's share of those checks, which ask it the same questions,
/// in the weekly published suite until fisher-esh.5 activates them; they
/// run the search with a table, so the reference cannot stand in for it
/// there.
#[test]
#[ignore = "run in release mode by the weekly published suite (D153)"]
fn the_reference_standing_in_passes_the_table_checks_on_the_whole_corpus() -> TestResult {
    let reference = Reference::PastTheHorizonWithCutoffsInside;
    reference.visit_corpus(|root, depth| {
        check_standing_in(reference, root, depth)?;
        match two_plies_after(root) {
            Some(after) => check_standing_in(reference, &after, depth),
            None => Ok(()),
        }
    })?;
    check_standing_in(
        reference,
        &Position::from_fen(TRANSPOSED.fen)?,
        TRANSPOSED.depth,
    )
}

/// The reference's own answer at `setting` as a finished depth.
fn standing_in(reference: Reference, root: &Position, depth: u8, setting: u8) -> FinishedResult {
    let found = reference.minimax(root, depth);
    FinishedResult {
        score: found.score,
        nodes: found.nodes,
        variations: reference.variations(root, depth, setting),
    }
}

fn check_standing_in(reference: Reference, root: &Position, depth: u8) -> TestResult {
    for each in 1..=depth {
        let single = standing_in(reference, root, each, 1);
        let case = case(root, each, "the reference standing in");
        check_against_the_reference(reference, root, each, &single, &case)?;
        if each < depth {
            continue;
        }
        let single = single
            .variations
            .first()
            .map(|(score, moves)| (*score, moves.as_slice()));
        for setting in [2, 3, 255] {
            let result = standing_in(reference, root, each, setting);
            let variations: Vec<_> = result
                .variations
                .iter()
                .map(|(score, moves)| (*score, moves.as_slice()))
                .collect();
            reference
                .check_variations(root, each, setting, &variations)
                .and_then(|()| check_first_variation(&variations, single))
                .map_err(|error| format!("{case}, setting {setting}: {error}"))?;
        }
    }
    Ok(())
}

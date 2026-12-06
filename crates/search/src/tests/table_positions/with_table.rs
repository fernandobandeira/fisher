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

use std::{
    cmp::Reverse,
    env,
    io::{self, Write},
    num::NonZeroU8,
};

use rules::{Move, Position};

use super::{
    super::{
        comparison::{move_text, score_value},
        several_variations::check_first_variation,
    },
    DEEPER_ENTRY_UNDER_THE_TABLES, DeeperEntry, MORE_TRANSPOSED_ON_EACH_COMMIT,
    MORE_TRANSPOSED_WEEKLY, MateAtTwoPlies, Reference, SAME_HASH, SHARED_SLOT, TRANSPOSED,
    WINDOW_AT_THE_ROOT, WINDOW_BELOW_THE_ROOT, is_quiet,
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
    interrupted: impl FnMut() -> bool,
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
        &mut crate::tests::before_test_node(interrupted),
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
const INTERRUPT_AT: u32 = super::INTERRUPTED_PAST_THE_HORIZON.interrupt_at;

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
    position_entered_counts_for_the_second_occurrence(
        "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1",
        -200,
    )
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05), at `FORTRESS_UNDER_THE_TABLES`: entered at ply 1 with four
/// plies left it still scores 0, and taken as the root at depth 4 it scores
/// cp -28, h1g2's score (`expectations/piece-square-tables/fortress.py
/// --evaluation=tables`). fisher-b2e.4 removes the `ignore` and deletes the
/// test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn below_the_root_the_position_entered_counts_for_the_second_occurrence_under_the_tables()
-> TestResult {
    position_entered_counts_for_the_second_occurrence(
        crate::tests::draws::second_occurrence::FORTRESS_UNDER_THE_TABLES,
        -28,
    )
}

fn position_entered_counts_for_the_second_occurrence(
    fortress_fen: &str,
    as_the_root: i32,
) -> TestResult {
    let fortress = Position::from_fen(fortress_fen)?;
    let at = (PLY, 4);
    let result = search_to_the_end(&mut memory(ROOMY), &fortress, at, FULL_WINDOW)?;
    assert_eq!(seen_from_the_node(result.score, PLY), Score::Centipawns(0));
    for reference in [
        Reference::PastTheHorizon,
        Reference::PastTheHorizonWithCutoffsInside,
    ] {
        check_exact(reference, &fortress, at, &result, fortress_fen)?;
        assert_eq!(
            reference.minimax_at(&fortress, at).score,
            Score::Centipawns(0)
        );
        // Taken as the root, the fortress's own occurrence does not count.
        assert_eq!(
            reference.minimax(&fortress, 4).score,
            Score::Centipawns(as_the_root)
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

#[test]
fn the_table_move_is_tried_before_a_capture_past_the_horizon() -> TestResult {
    check_the_table_move_first(Reference::PastTheHorizon)
}

fn check_the_table_move_first(reference: Reference) -> TestResult {
    check_the_table_move_first_of(reference, &Reference::deeper_entry())
}

/// `check_the_table_move_first` at `DEEPER_ENTRY_UNDER_THE_TABLES` (fisher-b2e.3).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_table_move_is_tried_before_a_capture_under_the_tables() -> TestResult {
    check_the_table_move_first_of(Reference::PastTheHorizon, &DEEPER_ENTRY_UNDER_THE_TABLES)
}

fn check_the_table_move_first_of(reference: Reference, entry: &DeeperEntry) -> TestResult {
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

/// Past the horizon, the small corpus of `Reference::visit_corpus`, judged
/// by the reference without cutoffs.
#[test]
fn the_corpus_from_an_empty_table_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(8_118, 2_694);
    check_the_corpus_from_an_empty_table(Reference::PastTheHorizon)
}

/// `TRANSPOSED` from an empty table, judged by the reference without
/// cutoffs. fisher-esh.13: the D68 copy, a table that plays the remembered
/// `Move` as stored, fails it at depth 5.
#[test]
fn the_transposed_position_from_an_empty_table_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(793, 535);
    check_the_transposed_positions(
        Reference::PastTheHorizon,
        &[(TRANSPOSED.fen, TRANSPOSED.depth)],
    )
}

/// D162: `TRANSPOSED` and `MORE_TRANSPOSED_ON_EACH_COMMIT` from an empty
/// table, judged by the third form (D153). The reference without cutoffs
/// takes 6 s on these five in debug, the third form 0.5 s.
#[test]
fn five_transposed_positions_from_an_empty_table_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(12_814, 3_169);
    let mut roots = vec![(TRANSPOSED.fen, TRANSPOSED.depth)];
    roots.extend(MORE_TRANSPOSED_ON_EACH_COMMIT);
    check_the_transposed_positions(Reference::PastTheHorizonWithCutoffsInside, &roots)
}

/// The whole corpus at today's depths, judged by the third form (D153), as
/// the test at the horizon judges it.
#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn the_corpus_from_an_empty_table_on_the_whole_corpus_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    check_the_corpus_from_an_empty_table(Reference::PastTheHorizonWithCutoffsInside)
}

/// D162: all seven roots that showed the D68 copy, `TRANSPOSED`,
/// `MORE_TRANSPOSED_ON_EACH_COMMIT` and `MORE_TRANSPOSED_WEEKLY`, each from
/// an empty table and judged by the third form. The weekly suite runs it,
/// and `expectations/past-the-horizon/d68-copy` runs it on the copy, where
/// each root should fail.
#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn all_seven_transposed_positions_from_an_empty_table_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    check_the_transposed_positions(
        Reference::PastTheHorizonWithCutoffsInside,
        &all_seven_transposed_positions(),
    )
}

/// fisher-esh.13, from the review of pull request #267: the seven roots
/// are seven positions. A root listed twice deepens one position twice, and
/// the check on all seven, on main or on the D68 copy, would count it as
/// two. The positions are compared on their placement, side to move,
/// castling rights and en passant square, without the move counters.
#[test]
fn the_seven_transposed_positions_are_distinct() -> TestResult {
    let roots = all_seven_transposed_positions();
    let mut positions = Vec::new();
    for (fen, _) in &roots {
        let fen = Position::from_fen(fen)?.to_fen();
        let position: Vec<String> = fen.split(' ').take(4).map(str::to_owned).collect();
        if positions.contains(&position) {
            return Err(format!("{fen} is listed twice among the roots").into());
        }
        positions.push(position);
    }
    if positions.len() != 7 {
        return Err(format!("{} roots, not 7", positions.len()).into());
    }
    Ok(())
}

fn all_seven_transposed_positions() -> Vec<(&'static str, u8)> {
    let mut roots = vec![(TRANSPOSED.fen, TRANSPOSED.depth)];
    roots.extend(MORE_TRANSPOSED_ON_EACH_COMMIT);
    roots.extend(MORE_TRANSPOSED_WEEKLY);
    roots
}

fn check_the_corpus_from_an_empty_table(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        deepen_and_check(reference, root, depth, &mut memory(ROOMY), "an empty table")
    })
}

/// Deepens every root, even after one fails, and names the roots that
/// passed beside the failures, so that a run on the D68 copy shows which
/// roots no longer catch it. With `FISHER_NAME_PASSED_ROOTS` set, as
/// `expectations/past-the-horizon/d68-copy` sets it, it also prints them,
/// failures or none, on a line starting with `roots passed:`. The outcome
/// is the same either way.
fn check_the_transposed_positions(reference: Reference, roots: &[(&str, u8)]) -> TestResult {
    let mut passed = Vec::new();
    let mut failures = Vec::new();
    for &(fen, depth) in roots {
        let root = Position::from_fen(fen)?;
        match deepen_and_check(
            reference,
            &root,
            depth,
            &mut memory(ROOMY),
            "an empty table",
        ) {
            Ok(()) => passed.push(fen),
            Err(error) => failures.push(error.to_string()),
        }
    }
    if env::var_os("FISHER_NAME_PASSED_ROOTS").is_some() {
        // Best effort: an error writing the line, such as a closed pipe,
        // must not decide the outcome. The script rejects a run without it.
        writeln!(
            io::stdout().lock(),
            "roots passed: {} of {}: {passed:?}",
            passed.len(),
            roots.len()
        )
        .unwrap_or_default();
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} of {} roots failed\npassed: {passed:?}\n{}",
        failures.len(),
        roots.len(),
        failures.join("\n")
    )
    .into())
}

#[test]
fn the_corpus_from_a_table_filled_two_plies_before_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(19_845, 3_777);
    check_the_corpus_filled_two_plies_before(Reference::PastTheHorizon)
}

#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn the_corpus_from_a_table_filled_two_plies_before_on_the_whole_corpus_past_the_horizon()
-> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    check_the_corpus_filled_two_plies_before(Reference::PastTheHorizonWithCutoffsInside)
}

/// Past the horizon the roots two plies after the corpus's are judged by
/// the third form (D153), whose every root move's score is exact: the form
/// without cutoffs plays every capture sequence of positions it was not
/// chosen for, and did not finish one of them in nine minutes in release.
fn check_the_corpus_filled_two_plies_before(reference: Reference) -> TestResult {
    let judge = Reference::PastTheHorizonWithCutoffsInside;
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

#[test]
fn the_corpus_from_a_table_a_deeper_search_filled_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(9_523, 2_694);
    check_the_corpus_a_deeper_search_filled(Reference::PastTheHorizon)
}

#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn the_corpus_from_a_table_a_deeper_search_filled_on_the_whole_corpus_past_the_horizon()
-> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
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

#[test]
fn the_corpus_from_a_small_table_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(8_797, 2_961);
    check_the_corpus_from_a_small_table(Reference::PastTheHorizon)
}

#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn the_corpus_from_a_small_table_on_the_whole_corpus_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    check_the_corpus_from_a_small_table(Reference::PastTheHorizonWithCutoffsInside)
}

fn check_the_corpus_from_a_small_table(reference: Reference) -> TestResult {
    reference.visit_corpus(|root, depth| {
        deepen_and_check(reference, root, depth, &mut memory(SMALL), "a small table")
    })
}

#[test]
fn an_interrupted_search_leaves_no_entry_for_its_position_past_the_horizon() -> TestResult {
    check_an_interrupted_search(Reference::PastTheHorizon)
}

fn check_an_interrupted_search(reference: Reference) -> TestResult {
    let interrupted = Reference::interrupted();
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

#[test]
fn the_corpus_after_an_interrupted_search_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(17_196, 2_694);
    check_the_corpus_after_an_interrupted_search(Reference::PastTheHorizon)
}

#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn the_corpus_after_an_interrupted_search_on_the_whole_corpus_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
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

#[test]
fn every_reported_variation_with_a_table_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(48_641, 8_349);
    check_every_reported_variation(Reference::PastTheHorizon)
}

#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn every_reported_variation_with_a_table_on_the_whole_corpus_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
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

#[test]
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

#[test]
fn mates_reached_at_two_plies_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(36_703, 10_181);
    check_mates_reached_at_two_plies(Reference::PastTheHorizon)
}

fn check_mates_reached_at_two_plies(reference: Reference) -> TestResult {
    for MateAtTwoPlies {
        root, first_depth, ..
    } in [Reference::mates(), Reference::is_mated()]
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

#[test]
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

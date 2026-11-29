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
//! - `memory` calls `MoveOrderMemory::with_table_entries(entries)`. That
//!   constructor is private to `search` and compiled only for its tests
//!   (`#[cfg(test)]`): these tests live inside `search`, and no other crate
//!   needs a small table, so it is not an export. It spares each test a
//!   table of 16 MiB.
//! - `has_entry` calls `MoveOrderMemory::table_entry(hash)`, proposed in the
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
//! table.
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
        comparison::{check_each_prefix, move_text, score_value, visit_comparison_corpus},
        plain_minimax::plain_minimax,
        several_variations::{check_first_variation, check_variations},
    },
    DEEPER_ENTRY, INTERRUPTED, IS_MATED, MATES, MateAtTwoPlies, SAME_HASH, SHARED_SLOT, TRANSPOSED,
    WINDOW_AT_THE_ROOT, WINDOW_BELOW_THE_ROOT, is_quiet,
};
use crate::{
    CHECKMATE, FinishedResult, MoveOrderMemory, Score, SearchProgress,
    minimax_variations_until_interrupted, move_order::KillerMoves,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The one call to the seam of fisher-cba.4: a move order memory whose
/// transposition table holds `entries` entries, all empty.
pub(super) fn memory(entries: usize) -> MoveOrderMemory {
    MoveOrderMemory::with_table_entries(entries)
}

/// The one call to the second seam of fisher-cba.4: whether `memory`'s
/// table holds an entry, of any kind, for `position`'s full position hash.
pub(super) fn has_entry(memory: &MoveOrderMemory, position: &Position) -> bool {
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
    memory: &mut MoveOrderMemory,
    position: &Position,
    (ply, remaining): (u8, u8),
    window: (i32, i32),
    mut interrupted: impl FnMut() -> bool,
) -> Option<NodeResult> {
    memory
        .killers
        .resize(usize::from(ply + remaining), KillerMoves::default());
    let mut progress = SearchProgress {
        nodes: 0,
        killers: &mut memory.killers,
        history: &mut memory.history,
        table: &mut memory.table,
    };
    let mut variations: Vec<Vec<Move>> = (0..remaining).map(|_| Vec::new()).collect();
    let score = crate::search(
        position,
        ply,
        window,
        &mut progress,
        &mut variations,
        &[],
        &mut || (!interrupted()).then_some(()).ok_or(()),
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
fn seen_from_the_node(value: i32, ply: u8) -> Score {
    let from_the_root = CHECKMATE - value.abs();
    match u8::try_from(from_the_root - i32::from(ply)) {
        Ok(plies) if from_the_root < 1_000 => Score::Mate {
            plies,
            winning: value > 0,
        },
        _ => Score::Centipawns(value),
    }
}

pub(super) const FULL_WINDOW: (i32, i32) = (-i32::MAX, i32::MAX);

/// The ply below the root at which a check that probes one position searches
/// it, unless it compares two plies.
pub(super) const PLY: u8 = 1;

fn never() -> bool {
    false
}

/// Searches `position` with `window` and refuses the move it asks to play at
/// `INTERRUPTED.interrupt_at`, which comes before its search finishes
/// (`the_interrupted_position_has_more_moves_than_the_refusal`).
pub(super) fn interrupt(
    memory: &mut MoveOrderMemory,
    position: &Position,
    at: (u8, u8),
    window: (i32, i32),
) -> Result<(), String> {
    let mut asked = 0;
    let result = search_node(memory, position, at, window, || {
        asked += 1;
        asked >= INTERRUPTED.interrupt_at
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
    memory: &mut MoveOrderMemory,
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
/// depth or ends where no legal move is left, and leads to the score.
pub(super) fn check_exact(
    position: &Position,
    (ply, remaining): (u8, u8),
    result: &NodeResult,
    case: &str,
) -> Result<(), String> {
    let expected = plain_minimax(position, remaining).score;
    let actual = seen_from_the_node(result.score, ply);
    if actual != expected {
        return Err(format!(
            "{case}: score {actual:?}, plain minimax {expected:?}"
        ));
    }
    check_each_prefix(position, remaining, expected, &result.variation)
        .map_err(|error| format!("{case}: {error}"))?;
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
    memory: &mut MoveOrderMemory,
) -> Result<FinishedResult, String> {
    let setting = NonZeroU8::new(setting).ok_or("setting 0")?;
    minimax_variations_until_interrupted(root, depth, setting, memory, || false)
        .ok_or_else(|| format!("{} at depth {depth} did not finish", root.to_fen()))
}

/// Searches every depth from 1 to `depth` with one memory, as a `go` does,
/// and checks every depth against plain minimax, not only the last.
fn deepen_and_check(
    root: &Position,
    depth: u8,
    memory: &mut MoveOrderMemory,
    table: &str,
) -> TestResult {
    for each in 1..=depth {
        let result = search_root(root, each, 1, memory)?;
        check_against_plain_minimax(root, each, &result, &case(root, each, table))?;
    }
    Ok(())
}

/// The score, an equal-best root move, and a first variation that leads to
/// the score through the best replies (D16, D71).
fn check_against_plain_minimax(
    root: &Position,
    depth: u8,
    result: &FinishedResult,
    case: &str,
) -> Result<(), String> {
    let expected = plain_minimax(root, depth);
    if result.score != expected.score {
        return Err(format!(
            "{case}: score {:?}, plain minimax {:?}",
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
            check_each_prefix(root, depth, *score, moves)
                .map_err(|error| format!("{case}: {error}"))
        }
    }
}

/// Two positions with the same position hash that differ only in their move
/// counters (D86). The first's entry holds its best move, which is legal in
/// the second; the second's search must play its own legal move, so every
/// move of its variation is one of the legal moves of the position it is
/// played from, and reaches that position's counters (D68). fisher-cba.4:
/// the copy that plays the remembered `Move` itself.
#[test]
fn a_remembered_move_is_played_from_the_position_in_hand() -> TestResult {
    let [first, second] = SAME_HASH.fens.map(Position::from_fen);
    let (first, second) = (first?, second?);
    let at = (PLY, SAME_HASH.remaining);
    let mut memory = memory(ROOMY);
    let filled = search_to_the_end(&mut memory, &first, at, FULL_WINDOW)?;
    check_exact(&first, at, &filled, "the first position")?;
    let result = search_to_the_end(&mut memory, &second, at, FULL_WINDOW)?;
    check_exact(&second, at, &result, "the second position after the first")?;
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
/// table's move.
#[test]
fn the_table_move_is_tried_before_a_capture() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY.fen)?;
    let deeper = plain_minimax(&position, DEEPER_ENTRY.deeper);
    let shallower = plain_minimax(&position, DEEPER_ENTRY.shallower);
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
            Some(Score::Centipawns(300)),
            "{}",
            move_text(movement)
        );
    }
    assert_eq!(shallower.score, Score::Centipawns(400));
    let beta = at_ply(Score::Centipawns(300), PLY);

    let mut memory = memory(ROOMY);
    search_to_the_end(
        &mut memory,
        &position,
        (PLY, DEEPER_ENTRY.deeper),
        FULL_WINDOW,
    )?;
    let mut nodes = 0;
    let result = search_node(
        &mut memory,
        &position,
        (PLY, DEEPER_ENTRY.shallower),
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
    visit_comparison_corpus(|root, depth| {
        deepen_and_check(root, depth, &mut memory(ROOMY), "an empty table")
    })?;
    let root = Position::from_fen(TRANSPOSED.fen)?;
    deepen_and_check(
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
    visit_comparison_corpus(|earlier, depth| {
        let Some(root) = two_plies_after(earlier) else {
            return Ok(());
        };
        let mut memory = memory(ROOMY);
        for each in 1..=depth {
            search_root(earlier, each, 1, &mut memory)?;
        }
        let filled = format!("a table filled at {}", earlier.to_fen());
        deepen_and_check(&root, depth, &mut memory, &filled)
    })
}

/// From the table a search of the same root to the corpus depth left, every
/// lesser depth searched again and checked. fisher-cba.7: the copy that
/// uses a greater remaining depth.
#[test]
fn the_corpus_from_a_table_a_deeper_search_filled() -> TestResult {
    visit_comparison_corpus(|root, depth| {
        let mut memory = memory(ROOMY);
        for each in 1..=depth {
            search_root(root, each, 1, &mut memory)?;
        }
        let filled = format!("a table filled to depth {depth}");
        deepen_and_check(root, depth.saturating_sub(1), &mut memory, &filled)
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
    visit_comparison_corpus(|root, depth| {
        deepen_and_check(root, depth, &mut memory(SMALL), "a small table")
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
    let position = Position::from_fen(INTERRUPTED.fen)?;
    let at = (PLY, INTERRUPTED.remaining);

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
    check_exact(&position, at, &after, "after the interrupted search")?;
    Ok(())
}

/// From the table a search left when it was interrupted halfway through the
/// same depth. `an_interrupted_search_leaves_no_entry_for_its_position` is
/// the check of the copy that stores an entry for an interrupted search;
/// this one runs the whole corpus after one.
#[test]
fn the_corpus_after_an_interrupted_search() -> TestResult {
    visit_comparison_corpus(|root, depth| {
        let mut memory = memory(ROOMY);
        interrupt_halfway(root, depth, &mut memory)?;
        let result = search_root(root, depth, 1, &mut memory)?;
        let interrupted = "a table left by an interrupted search";
        check_against_plain_minimax(root, depth, &result, &case(root, depth, interrupted))?;
        Ok(())
    })
}

/// Deepens to `depth - 1`, then interrupts `depth` halfway through its nodes.
fn interrupt_halfway(root: &Position, depth: u8, memory: &mut MoveOrderMemory) -> TestResult {
    // An uninterrupted search is counted only to choose where to interrupt.
    // No expected value comes from it.
    let nodes = nodes_reached(root, depth)?;
    for earlier in 1..depth {
        search_root(root, earlier, 1, memory)?;
    }
    let mut seen = 0;
    let finished =
        minimax_variations_until_interrupted(root, depth, NonZeroU8::MIN, memory, || {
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
    minimax_variations_until_interrupted(root, depth, NonZeroU8::MIN, &mut memory, || {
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
    visit_comparison_corpus(|root, depth| {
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
            check_variations(root, depth, setting, &variations)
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
    memory: &mut MoveOrderMemory,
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
    for (setting, last_depth, fen) in WINDOW_AT_THE_ROOT.into_iter().chain(WINDOW_BELOW_THE_ROOT) {
        let root = Position::from_fen(fen)?;
        for entries in [ROOMY, SMALL] {
            let mut ranked_memory = memory(entries);
            let mut single_memory = memory(entries);
            let mut previous_best = None;
            for depth in 1..=last_depth {
                let case = format!("{fen} at depth {depth}, setting {setting}, {entries} entries");
                let expected = ranking(&root, depth, previous_best);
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
                check_variations(&root, depth, setting, &variations)
                    .and_then(|()| check_first_variation(&variations, single))
                    .map_err(|error| format!("{case}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// Plain minimax's root moves best first. Among equal scores the previous
/// best move comes first if it is still equal best, then legal order.
fn ranking(root: &Position, depth: u8, previous_best: Option<Move>) -> Vec<(Move, Score)> {
    let plain = plain_minimax(root, depth);
    let mut ranked = plain.root_moves;
    // The stable sort keeps plain minimax's legal order within a tie.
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
    for MateAtTwoPlies {
        root, first_depth, ..
    } in [MATES, IS_MATED]
    {
        let position = Position::from_fen(root)?;
        for setting in [1, 255] {
            let mut memory = memory(ROOMY);
            for depth in 1..=first_depth + 2 {
                let result = search_root(&position, depth, setting, &mut memory)?;
                let case = format!("{root} at depth {depth}, setting {setting}");
                check_against_plain_minimax(&position, depth, &result, &case)?;
                let variations: Vec<_> = result
                    .variations
                    .iter()
                    .map(|(score, moves)| (*score, moves.as_slice()))
                    .collect();
                check_variations(&position, depth, setting, &variations)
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
    let [first, second] = SHARED_SLOT.map(Position::from_fen);
    let (first, second) = (first?, second?);
    for (earlier, later) in [(first, second), (second, first)] {
        let mut memory = memory(ONE_SLOT);
        for depth in 1..=3 {
            search_root(&earlier, depth, 1, &mut memory)?;
            let result = search_root(&later, depth, 1, &mut memory)?;
            let after = format!("one slot after {}", earlier.to_fen());
            check_against_plain_minimax(&later, depth, &result, &case(&later, depth, &after))?;
        }
    }
    Ok(())
}

fn case(root: &Position, depth: u8, table: &str) -> String {
    format!("{} at depth {depth} from {table}", root.to_fen())
}

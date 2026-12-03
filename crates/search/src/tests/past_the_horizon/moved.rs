#![cfg(test)]
//! Staged by fisher-esh.3 for fisher-esh.5: the comparisons that judged the
//! exported search against plain minimax stopping at the horizon, moved to
//! the reference that looks past it (D71, D152).
//!
//! Once the search looks past the horizon, the comparisons of
//! `comparison.rs`, `comparison/hash_size.rs`, `comparison/kept_table.rs`,
//! `several_variations.rs`, `move_order_memory.rs`, `tied_root_moves.rs` and
//! `remembered_move/` fail against plain minimax that stops at the horizon.
//! Each check they made at a root and depth is made here against the
//! reference that looks past it, by `check_case`:
//!
//! - `comparison.rs`: the score, the chosen root move, the node bound, the
//!   replay of the principal variation and every prefix of it, and each root
//!   move's score (`compare`, D152), and that `minimax` and
//!   `minimax_until_interrupted` give the result of one variation;
//! - `several_variations.rs`: at settings 2, 3 and 255, the count, distinct
//!   root moves, each with the reference's score, ranked best first, each
//!   variation replaying past the horizon with every prefix, and the first
//!   variation equal to the result at setting 1;
//! - `move_order_memory.rs`: with the move order memory and table carried
//!   from depth 1 up, the exact ranking at settings 2, 3 and 255, ties kept
//!   by the previous best and then legal order (D48, D73), and at setting 1
//!   the score, an equal-best root move and every prefix.
//!
//! By D152 the reference without cutoffs judges the small corpus of
//! `staged.rs`. By D153 (fisher-esh.7) the reference with cutoffs inside the
//! depth, pinned to the slower forms in `cutoffs_inside.rs`, judges the whole
//! corpus of `comparison.rs` at today's depths and the deeper cases that ran
//! in release, at their depths: the perft positions at depths 4 and 5, the
//! walk endpoints and the published mates at depth 4, each with the move
//! order memory carried from depth 1, and the games on a table of 1 MiB and on
//! a table kept through a game. The reference with cutoffs past the horizon
//! only did not finish them within the weekly suite's limit.
//! `../../../../../expectations/past-the-horizon/README.md` holds the timings.
//!
//! Every check here applies the draws of the search on main: D119 and the
//! second occurrence after the root (D121, fisher-01c.7), the carried
//! rankings included (fisher-esh.11). Under D119 alone the fortress of
//! `draws::second_occurrence` in the small corpus scored cp -200 at depth 5,
//! where the search scores the draw, cp 0.
//!
//! Every test that runs the exported search is ignored until fisher-esh.5,
//! which deletes the comparisons above against the reference that stops at
//! the horizon and the ignores here, as the README says. The deep weekly
//! checks also run now with the reference standing in for the search
//! (`Judged::StandingIn`): they pass on its own answers, and the weekly suite
//! times them.

use std::{cmp::Reverse, error::Error, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    Draws, check_each_prefix, compare, exported, reference, staged::small_corpus, standing_in,
};
use crate::{
    FinishedResult, Score, SearchResult, minimax, minimax_until_interrupted,
    tests::{
        MemoryWithTable,
        comparison::{move_text, score_value, visit_comparison_corpus},
        game::Game,
        mate_in_two,
        perft::records,
        plain_minimax::{Horizon, PlainMinimax, chess_position},
        principal_variation, search_depth,
        transposition_table::table_size::table_of,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

/// The settings `several_variations.rs` and `move_order_memory.rs` ask for.
const SETTINGS: [u8; 3] = [2, 3, 255];

/// The reference that judges the whole corpus and the deep cases (D153).
const DEEP: Horizon = Horizon::LookPastWithCutoffsInside;

/// The draws of the search on main for a root given alone: D119 and the
/// second occurrence after the root (D121, fisher-01c.7). Every check of the
/// search judges with them, so a staged value takes a second occurrence after
/// the root as the search does (`expectations/past-the-horizon/README.md`,
/// "The second occurrence in the staged successors").
const ALONE: Draws = Draws::SecondOccurrence;

/// The search a moved check judges.
#[derive(Clone, Copy)]
enum Judged {
    /// The search that `search` exports.
    Exported,
    /// The reference under this horizon, standing in for the search: its root
    /// moves best first with the legal order kept among equals, and with
    /// carried memory the ranking of `carried_rankings`. It has no `minimax`
    /// or `minimax_until_interrupted` of its own.
    StandingIn(Horizon),
}

impl Judged {
    /// One finished depth from fresh memory, with `requested` variations.
    fn finished(
        self,
        draws: Draws,
        earlier: &[Position],
        position: &Position,
        depth: u8,
        requested: NonZeroU8,
    ) -> Option<FinishedResult> {
        match self {
            Self::Exported => exported(earlier, position, depth, requested),
            Self::StandingIn(horizon) => {
                standing_in(draws, horizon)(earlier, position, depth, requested)
            }
        }
    }

    /// One finished depth of a root given alone, with the memory carried
    /// from the depths before it.
    fn carried(
        self,
        draws: Draws,
        position: &Position,
        depth: u8,
        requested: NonZeroU8,
        memory: &mut MemoryWithTable,
    ) -> Option<FinishedResult> {
        let Self::StandingIn(horizon) = self else {
            return search_depth(position, depth, requested, memory, || false);
        };
        let answer = reference(draws, horizon, &[], position, depth);
        let ranked = carried_rankings(horizon, draws, position, depth).pop()?;
        let variations = ranked
            .into_iter()
            .take(usize::from(requested.get()))
            .map(|(movement, score)| {
                let place = answer
                    .minimax
                    .root_moves
                    .iter()
                    .position(|&(root_move, _)| root_move == movement);
                let moves = place
                    .and_then(|place| answer.variations.get(place))
                    .cloned()
                    .unwrap_or_default();
                (score, moves)
            })
            .collect();
        Some(FinishedResult {
            score: answer.minimax.score,
            nodes: answer.minimax.nodes,
            variations,
        })
    }
}

/// The reference's answer for a position given alone, under `draws`.
fn root_moves(horizon: Horizon, draws: Draws, position: &Position, depth: u8) -> PlainMinimax {
    reference(draws, horizon, &[], position, depth).minimax
}

/// The root moves the search chose in the checks that `assert_published_mate_move`
/// of `comparison.rs` looked at: with one variation from fresh memory, and at
/// setting 1 with the memory carried from depth 1.
struct Chosen {
    single: Option<Move>,
    carried: Option<Move>,
}

/// Every moved check of `judged` at one root, given after `earlier` under
/// `draws`, and depth (the module's comment lists them), against the
/// reference under `horizon`. `minimax`, `minimax_until_interrupted` and the
/// carried memory take no earlier positions, so a root with history gets
/// `compare` and the settings only.
fn check_case(
    judged: Judged,
    horizon: Horizon,
    draws: Draws,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<Option<Chosen>, String> {
    let search = move |earlier: &[Position], position: &Position, depth, requested| {
        judged.finished(draws, earlier, position, depth, requested)
    };
    compare(&search, draws, horizon, earlier, position, depth)?;
    for setting in SETTINGS {
        check_setting(judged, horizon, draws, earlier, position, depth, setting)?;
    }
    if !earlier.is_empty() {
        return Ok(None);
    }
    let single = match judged {
        Judged::Exported => check_exported_forms(position, depth)?,
        Judged::StandingIn(_) => judged
            .finished(draws, earlier, position, depth, NonZeroU8::MIN)
            .and_then(|result| result.variations.first()?.1.first().copied()),
    };
    let carried = check_carried_memory(judged, horizon, draws, position, depth)?;
    Ok(Some(Chosen { single, carried }))
}

/// `check_case` for a root given alone, with the draws of the search.
fn check_alone(
    judged: Judged,
    horizon: Horizon,
    position: &Position,
    depth: u8,
) -> Result<Chosen, String> {
    check_case(judged, horizon, ALONE, &[], position, depth)?
        .ok_or_else(|| "no result for a root given alone".to_owned())
}

/// `minimax` and `minimax_until_interrupted` give the result of one
/// variation of the search the comparison judged. Returns its chosen move.
fn check_exported_forms(position: &Position, depth: u8) -> Result<Option<Move>, String> {
    let case = format!("{} at depth {depth}", position.to_fen());
    let one = exported(&[], position, depth, NonZeroU8::MIN)
        .map(SearchResult::from)
        .ok_or_else(|| format!("{case}: no finished depth"))?;
    let plain = minimax(position, depth);
    if plain != one {
        return Err(format!("{case}: minimax differs from one variation"));
    }
    if minimax_until_interrupted(position, depth, || false).as_ref() != Some(&plain) {
        return Err(format!(
            "{case}: the search that can be interrupted differs"
        ));
    }
    Ok(plain.best_move)
}

/// `several_variations.rs` at one setting, from fresh memory, after the
/// root's earlier positions.
fn check_setting(
    judged: Judged,
    horizon: Horizon,
    draws: Draws,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    setting: u8,
) -> Result<(), String> {
    let case = format!(
        "{} after {} earlier positions at depth {depth}, setting {setting}",
        position.to_fen(),
        earlier.len()
    );
    let requested = NonZeroU8::new(setting).ok_or("a setting of 0")?;
    let result = judged
        .finished(draws, earlier, position, depth, requested)
        .ok_or_else(|| format!("{case}: no finished depth"))?;
    check_variations(horizon, draws, earlier, position, depth, setting, &result)
        .map_err(|error| format!("{case}: {error}"))?;
    let single = judged
        .finished(draws, earlier, position, depth, NonZeroU8::MIN)
        .ok_or_else(|| format!("{case}: no finished depth at setting 1"))?;
    if result.variations.first() != single.variations.first() {
        return Err(format!(
            "{case}: first variation differs from the result at setting 1"
        ));
    }
    Ok(())
}

/// The variations of one finished depth against the reference: the count,
/// distinct root moves with the reference's scores, ranked best first, the
/// result's score the first variation's, each replaying past the horizon
/// with the score of every prefix, after the root's earlier positions.
fn check_variations(
    horizon: Horizon,
    draws: Draws,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    setting: u8,
    result: &FinishedResult,
) -> Result<(), String> {
    let expected = reference(draws, horizon, earlier, position, depth).minimax;
    let count = usize::from(setting).min(expected.root_moves.len());
    if result.variations.len() != count {
        return Err(format!(
            "expected {count} variations, got {}",
            result.variations.len()
        ));
    }
    if let Some(&(first, _)) = result.variations.first()
        && first != result.score
    {
        return Err(format!(
            "the score is {:?}, but the first variation scores {first:?}",
            result.score
        ));
    }
    let mut ranked: Vec<_> = expected
        .root_moves
        .iter()
        .map(|&(_, score)| score)
        .collect();
    ranked.sort_by_key(|&score| Reverse(score_value(score)));
    let root = earlier.len();
    let game: Vec<_> = earlier.iter().map(chess_position).collect();
    let mut seen = Vec::with_capacity(count);
    for (number, ((score, moves), ranked)) in (1..).zip(result.variations.iter().zip(ranked)) {
        let root_move = *moves
            .first()
            .ok_or_else(|| format!("variation {number} has no root move"))?;
        let text = move_text(root_move);
        if seen.contains(&root_move) {
            return Err(format!("variation {number}: repeated root move {text}"));
        }
        seen.push(root_move);
        let exact = expected
            .root_moves
            .iter()
            .find(|&&(movement, _)| movement == root_move)
            .map(|&(_, score)| score)
            .ok_or_else(|| format!("variation {number}: {text} is not a root move"))?;
        if *score != exact {
            return Err(format!(
                "variation {number}: the reference scores {text} {exact:?}, got {score:?}"
            ));
        }
        if *score != ranked {
            return Err(format!(
                "variation {number}: expected score {ranked:?} at this rank, got {score:?}"
            ));
        }
        principal_variation::verify_past_the_horizon_drawn_by(
            |game: &[shakmaty::Chess]| draws.drawn(game, root),
            |_, _| None,
            &game,
            &chess_position(position),
            depth,
            score_value(*score),
            moves.iter().copied().map(move_text),
        )
        .map_err(|error| format!("variation {number}: {error}"))?;
        check_each_prefix(draws, horizon, earlier, position, depth, *score, moves)
            .map_err(|error| format!("variation {number}: {error}"))?;
    }
    Ok(())
}

/// The ranking a memory carried through depths `1..=last` must give at each
/// depth, ties kept by the previous best and then legal order (D48, D73).
fn carried_rankings(
    horizon: Horizon,
    draws: Draws,
    position: &Position,
    last: u8,
) -> Vec<Vec<(Move, Score)>> {
    let mut previous_best = None;
    (1..=last)
        .map(|each| {
            let expected = root_moves(horizon, draws, position, each);
            let mut ranked = expected.root_moves.clone();
            // The stable sort keeps the reference's legal order within a tie.
            ranked.sort_by_key(|&(movement, score)| {
                (
                    Reverse(score_value(score)),
                    score != expected.score || Some(movement) != previous_best,
                )
            });
            previous_best = ranked.first().map(|&(movement, _)| movement);
            ranked
        })
        .collect()
}

/// The root move and score of each variation; an empty variation is an
/// error, as `move_order_memory.rs` made it.
fn ranking_of(result: &FinishedResult) -> Result<Vec<(String, Score)>, String> {
    result
        .variations
        .iter()
        .enumerate()
        .map(|(index, (score, moves))| {
            moves
                .first()
                .map(|&root| (move_text(root), *score))
                .ok_or_else(|| format!("variation {} has no root move", index + 1))
        })
        .collect()
}

/// `move_order_memory.rs`: at each setting, one memory carried from depth 1
/// to `last` gives the reference's exact ranking at every depth.
fn check_carried_rankings(
    judged: Judged,
    horizon: Horizon,
    draws: Draws,
    position: &Position,
    last: u8,
    settings: &[u8],
) -> Result<(), String> {
    let rankings = carried_rankings(horizon, draws, position, last);
    for &setting in settings {
        let requested = NonZeroU8::new(setting).ok_or("a setting of 0")?;
        let mut memory = MemoryWithTable::default();
        for (each, ranked) in (1..=last).zip(&rankings) {
            let case = format!("{} at depth {each}, setting {setting}", position.to_fen());
            let result = judged
                .carried(draws, position, each, requested, &mut memory)
                .ok_or_else(|| format!("{case}: did not finish"))?;
            let expected = root_moves(horizon, draws, position, each);
            if result.score != expected.score {
                return Err(format!(
                    "{case}: the search scores {:?}, the reference {:?}",
                    result.score, expected.score
                ));
            }
            let actual = ranking_of(&result).map_err(|error| format!("{case}: {error}"))?;
            let wanted: Vec<_> = ranked
                .iter()
                .take(usize::from(setting))
                .map(|&(movement, score)| (move_text(movement), score))
                .collect();
            if actual != wanted {
                return Err(format!(
                    "{case}: ranking {actual:?}, the reference {wanted:?}"
                ));
            }
        }
    }
    Ok(())
}

/// `move_order_memory.rs`: the carried rankings at settings 2, 3 and 255,
/// and at setting 1 with memory carried from depth 1, the reference's score,
/// an equal-best root move and every prefix at each depth. Returns the move
/// chosen at the last depth.
fn check_carried_memory(
    judged: Judged,
    horizon: Horizon,
    draws: Draws,
    position: &Position,
    depth: u8,
) -> Result<Option<Move>, String> {
    check_carried_rankings(judged, horizon, draws, position, depth, &SETTINGS)?;
    let mut single = MemoryWithTable::default();
    let mut chosen = None;
    for each in 1..=depth {
        let case = format!("{} at depth {each}, setting 1", position.to_fen());
        let result = judged
            .carried(draws, position, each, NonZeroU8::MIN, &mut single)
            .ok_or_else(|| format!("{case}: did not finish"))?;
        let expected = root_moves(horizon, draws, position, each);
        chosen = check_finished(horizon, draws, position, each, &result, &expected)
            .map_err(|error| format!("{case} with carried memory: {error}"))?;
    }
    Ok(chosen)
}

/// A finished depth with one variation against the reference: the result's
/// score and its first variation's score, checked before the conversion to
/// `SearchResult` drops the second, then `check_single`. Returns the chosen
/// root move.
fn check_finished(
    horizon: Horizon,
    draws: Draws,
    position: &Position,
    depth: u8,
    result: &FinishedResult,
    expected: &PlainMinimax,
) -> Result<Option<Move>, String> {
    if let Some(&(first, _)) = result.variations.first()
        && first != expected.score
    {
        return Err(format!(
            "the first variation scores {first:?}, the reference {:?}",
            expected.score
        ));
    }
    let result = SearchResult::from(result.clone());
    check_single(horizon, draws, position, depth, &result, expected)?;
    Ok(result.best_move)
}

/// One variation against the reference: its score, an equal-best root move
/// or none at a root with no legal move, its replay past the horizon and
/// every prefix, under `draws`.
fn check_single(
    horizon: Horizon,
    draws: Draws,
    position: &Position,
    depth: u8,
    result: &SearchResult,
    expected: &PlainMinimax,
) -> Result<(), String> {
    if result.score != expected.score {
        return Err(format!(
            "the search scores {:?}, the reference {:?}",
            result.score, expected.score
        ));
    }
    match result.best_move {
        Some(movement) if !expected.root_moves.contains(&(movement, expected.score)) => {
            return Err(format!("{} is not an equal-best move", move_text(movement)));
        }
        None if !expected.root_moves.is_empty() => return Err("no chosen move".to_owned()),
        _ => {}
    }
    principal_variation::verify_past_the_horizon_drawn_by(
        |game: &[shakmaty::Chess]| draws.drawn(game, 0),
        |_, _| None,
        &[],
        &chess_position(position),
        depth,
        score_value(result.score),
        result.principal_variation.iter().copied().map(move_text),
    )?;
    check_each_prefix(
        draws,
        horizon,
        &[],
        position,
        depth,
        result.score,
        &result.principal_variation,
    )
}

/// The published move is what the search chose, in each result looked at.
fn assert_published_move(chosen: &[Option<Move>], record: &mate_in_two::Record) {
    for &movement in chosen {
        assert_eq!(
            movement.map(move_text).as_deref(),
            Some(record.published_move),
            "{}",
            record.id
        );
    }
}

/// The small corpus of `staged.rs`, the roots of the draw comparisons after
/// their earlier positions included, judged by the reference without
/// cutoffs, node bound included.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn every_moved_check_passes_on_the_small_corpus() -> TestResult {
    for case in small_corpus()? {
        check_case(
            Judged::Exported,
            Horizon::LookPast,
            case.draws,
            &case.earlier,
            &case.position,
            case.depth,
        )?;
    }
    Ok(())
}

/// The whole corpus of `comparison.rs` at today's depths, judged by the
/// reference with cutoffs inside the depth (D153). It replaces
/// `the_search_passes_the_comparison_on_the_corpus_with_cutoffs_past_the_horizon`
/// of `staged.rs` in the weekly published suite.
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn every_moved_check_passes_on_the_corpus_with_cutoffs_inside() -> TestResult {
    corpus(Judged::Exported)
}

/// `perft_positions_at_depths_four_and_five` of `comparison.rs`, and its
/// cases of `carried_move_order_memory_keeps_plain_minimax_scores`.
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn every_moved_check_passes_on_the_perft_positions_at_depths_four_and_five() -> TestResult {
    perft_positions_at_depths_four_and_five(Judged::Exported)
}

/// `last_position_of_each_seeded_walk_at_depth_four` of `comparison.rs`, and
/// its cases of `carried_move_order_memory_keeps_plain_minimax_scores`.
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn every_moved_check_passes_on_the_last_position_of_each_seeded_walk_at_depth_four() -> TestResult {
    walk_endpoints_at_depth_four(Judged::Exported)
}

/// `all_published_mates_in_two_at_depth_four` of `comparison.rs`, and its
/// cases of `carried_move_order_memory_keeps_plain_minimax_scores`.
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn every_moved_check_passes_on_all_published_mates_at_depth_four() -> TestResult {
    published_mates_at_depth_four(Judged::Exported)
}

/// The whole corpus above with the reference standing in for the search:
/// the checks pass on the reference's own answers. The weekly suite times
/// this and the three below until fisher-esh.5 activates the tests above.
#[test]
#[ignore = "run in release mode by the weekly published suite (D153)"]
fn the_reference_standing_in_passes_the_corpus() -> TestResult {
    corpus(Judged::StandingIn(DEEP))
}

/// The perft positions at depths 4 and 5 with the reference standing in.
#[test]
#[ignore = "run in release mode by the weekly published suite (D153)"]
fn the_reference_standing_in_passes_the_perft_positions_at_depths_four_and_five() -> TestResult {
    perft_positions_at_depths_four_and_five(Judged::StandingIn(DEEP))
}

/// The walk endpoints at depth 4 with the reference standing in.
#[test]
#[ignore = "run in release mode by the weekly published suite (D153)"]
fn the_reference_standing_in_passes_the_last_position_of_each_seeded_walk_at_depth_four()
-> TestResult {
    walk_endpoints_at_depth_four(Judged::StandingIn(DEEP))
}

/// The 100 published mates at depth 4 with the reference standing in.
#[test]
#[ignore = "run in release mode by the weekly published suite (D153)"]
fn the_reference_standing_in_passes_all_published_mates_at_depth_four() -> TestResult {
    published_mates_at_depth_four(Judged::StandingIn(DEEP))
}

/// The whole corpus of `comparison.rs` at today's depths.
fn corpus(judged: Judged) -> TestResult {
    visit_comparison_corpus(|position, depth| {
        check_alone(judged, DEEP, position, depth)
            .map(drop)
            .map_err(Into::into)
    })
}

/// The six perft positions at depths 4 and 5.
fn perft_positions_at_depths_four_and_five(judged: Judged) -> TestResult {
    for record in records()? {
        let position = Position::from_fen(record.fen)?;
        for depth in 4..=5 {
            check_alone(judged, DEEP, &position, depth)?;
        }
    }
    Ok(())
}

/// The last position of each seeded walk at depth 4.
fn walk_endpoints_at_depth_four(judged: Judged) -> TestResult {
    for last in walk_endpoints()? {
        check_alone(judged, DEEP, &last, 4)?;
    }
    Ok(())
}

/// The 100 published mates in two at depth 4, each choosing the published
/// move from fresh memory and with carried memory.
fn published_mates_at_depth_four(judged: Judged) -> TestResult {
    let records = mate_in_two::records()?;
    assert_eq!(records.len(), 100);
    for record in records {
        let position = Position::from_fen(record.fen)?;
        let chosen = check_alone(judged, DEEP, &position, 4)?;
        assert_published_move(&[chosen.single, chosen.carried], &record);
    }
    Ok(())
}

/// The last position of each seeded walk of `comparison.rs`.
fn walk_endpoints() -> Result<Vec<Position>, Box<dyn Error>> {
    let mut endpoints = Vec::new();
    for seed in 1..=3 {
        let walk = crate::tests::comparison::seeded_walk(seed)?;
        endpoints.push(*walk.last().ok_or("an empty walk")?);
    }
    Ok(endpoints)
}

/// `hash_size.rs` and `kept_table.rs`: the deeper games, each on one table
/// of 1 MiB and each on a table of the size `deepening` uses kept from one
/// `go` to the next, every finished depth judged by the reference with
/// cutoffs inside the depth (D153): each seeded walk, a `go` at every
/// position to depth 4; the perft positions to depth 5; the 100 published
/// mates in two to depth 4, twice, each `go` playing the published move.
#[test]
#[ignore = "fisher-esh.5 activates it; run in release mode, by hand, as \
            `comparison/hash_size.rs` and `comparison/kept_table.rs` ran"]
fn deeper_games_on_kept_tables_keep_the_reference_s_scores() -> TestResult {
    let mates = mate_in_two::records()?;
    for game in deeper_games(&mates)? {
        play_on_kept_tables(&game, &mates)?;
    }
    Ok(())
}

/// The roots of one game's `go`s, each with the depth it deepens to.
type Gos = Vec<(Position, u8)>;

/// The roots and depths of each deeper game of `hash_size.rs` and
/// `kept_table.rs`, in the order they are played.
fn deeper_games(mates: &[mate_in_two::Record]) -> Result<Vec<Gos>, Box<dyn Error>> {
    let mut games: Vec<Gos> = Vec::new();
    for seed in 1..=3 {
        let walk = crate::tests::comparison::seeded_walk(seed)?;
        games.push(walk.into_iter().map(|position| (position, 4)).collect());
    }
    let mut perft = Vec::new();
    for record in records()? {
        perft.push((Position::from_fen(record.fen)?, 5));
    }
    games.push(perft);
    let mut twice = Vec::new();
    for _ in 0..2 {
        for record in mates {
            twice.push((Position::from_fen(record.fen)?, 4));
        }
    }
    games.push(twice);
    Ok(games)
}

/// Plays one game on a table of 1 MiB and on a kept table of the production
/// size, and judges every finished depth of every `go`.
fn play_on_kept_tables(game: &[(Position, u8)], mates: &[mate_in_two::Record]) -> TestResult {
    let mut one_mib = MemoryWithTable {
        order: crate::MoveOrderMemory::default(),
        table: table_of(1).ok_or("no table of 1 MiB")?,
    };
    let mut kept = Game::of_the_production_size();
    for (root, depth) in game {
        one_mib.next_go();
        kept.next_go();
        let deepened = kept.deepen(root, *depth, NonZeroU8::MIN, || false);
        if deepened.len() != usize::from(*depth) {
            return Err(format!("{}: a depth did not finish", root.to_fen()).into());
        }
        let mut chosen = Vec::new();
        for (each, kept_result) in (1..=*depth).zip(deepened) {
            let small = search_depth(root, each, NonZeroU8::MIN, &mut one_mib, || false)
                .ok_or_else(|| format!("{}: depth {each} did not finish", root.to_fen()))?;
            let expected = root_moves(DEEP, ALONE, root, each);
            chosen.clear();
            for (name, result) in [("1 MiB", small), ("a kept table", kept_result)] {
                let movement = check_finished(DEEP, ALONE, root, each, &result, &expected)
                    .map_err(|error| {
                        format!("{} at depth {each} on {name}: {error}", root.to_fen())
                    })?;
                chosen.push(movement);
            }
        }
        if let Some(record) = mates.iter().find(|record| record.fen == root.to_fen()) {
            assert_published_move(&chosen, record);
        }
    }
    Ok(())
}

/// `tied_root_moves.rs`: the two D73 positions keep their ties past the
/// horizon. `expectations/past-the-horizon/tied-root-moves.txt` holds them:
/// past the horizon the first position of `test-data/tied-root-moves.txt`
/// ties at depth 1 already, so a new one stands for setting 2. At depth
/// 2 the depth-1 best move still has the best score but no longer comes first
/// in legal order among the equal best, and at setting 2 the tie crosses the
/// last requested place.
#[test]
fn the_tied_positions_tie_past_the_horizon() -> TestResult {
    for (setting, position) in tied_positions()? {
        let fen = position.to_fen();
        let previous = root_moves(Horizon::LookPast, ALONE, &position, 1)
            .chosen_root_move()
            .ok_or("depth 1 has no best move")?;
        let next = root_moves(Horizon::LookPast, ALONE, &position, 2);
        assert!(
            next.root_moves.contains(&(previous, next.score)),
            "{fen}: the depth-1 best move no longer has the best score at depth 2"
        );
        assert_ne!(next.chosen_root_move(), Some(previous), "{fen}");
        if setting.get() == 2 {
            let equal_best: Vec<_> = next
                .root_moves
                .iter()
                .filter_map(|&(movement, score)| (score == next.score).then_some(movement))
                .collect();
            let place = equal_best
                .iter()
                .position(|&movement| movement == previous)
                .ok_or("the depth-1 best move is not equal best")?;
            assert!(equal_best.len() > 2 && place + 1 > 2, "{fen}");
        }
    }
    Ok(())
}

/// The settings and positions of `expectations/past-the-horizon/tied-root-moves.txt`.
fn tied_positions() -> Result<Vec<(NonZeroU8, Position)>, Box<dyn Error>> {
    include_str!("../../../../../expectations/past-the-horizon/tied-root-moves.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (setting, fen) = line.split_once(' ').ok_or("expected setting and FEN")?;
            Ok((setting.parse()?, Position::from_fen(fen)?))
        })
        .collect()
}

/// `move_order_memory.rs`: after depth 1, depth 2 keeps the previous best
/// first among the equal best, then legal order, at each position's setting.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn ties_keep_the_previous_best_then_follow_legal_order_past_the_horizon() -> TestResult {
    for (setting, root) in tied_positions()? {
        let previous = root_moves(Horizon::LookPast, ALONE, &root, 1)
            .chosen_root_move()
            .ok_or("depth 1 has no best move")?;
        let expected = root_moves(Horizon::LookPast, ALONE, &root, 2);
        let tied = std::iter::once(previous).chain(expected.root_moves.iter().filter_map(
            |&(movement, score)| {
                (score == expected.score && movement != previous).then_some(movement)
            },
        ));
        let mut memory = MemoryWithTable::default();
        search_depth(&root, 1, setting, &mut memory, || false).ok_or("depth 1 did not finish")?;
        let result = search_depth(&root, 2, setting, &mut memory, || false)
            .ok_or("depth 2 did not finish")?;
        check_variations(
            Horizon::LookPast,
            ALONE,
            &[],
            &root,
            2,
            setting.get(),
            &result,
        )?;
        let actual: Vec<_> = result
            .variations
            .iter()
            .take_while(|(score, _)| *score == expected.score)
            .filter_map(|(_, moves)| moves.first().copied())
            .collect();
        assert_eq!(
            actual,
            tied.take(usize::from(setting.get())).collect::<Vec<_>>(),
            "{}",
            root.to_fen()
        );
    }
    Ok(())
}

/// `remembered_move/at_the_same_ply.rs`: the same quiet reply after two root
/// moves leads to positions the reference scores differently, and the search
/// keeps the reference's result at depths 1 to 3, with fresh memory at each
/// depth and with memory carried across them.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn a_remembered_reply_keeps_the_reference_s_result() -> TestResult {
    use crate::tests::remembered_move::at_the_same_ply::{
        FIRST_ROOT_MOVE, ROOT, SECOND_ROOT_MOVE, SHARED_REPLY,
    };
    let root = Position::from_fen(ROOT)?;
    let after = |root_move: &str| -> Result<Position, String> {
        let mut position = root;
        for text in [root_move, SHARED_REPLY] {
            position = position
                .legal_moves()
                .into_iter()
                .find(|&movement| move_text(movement) == text)
                .ok_or_else(|| format!("{text} is not legal at {}", position.to_fen()))?
                .play();
        }
        Ok(position)
    };
    assert_ne!(
        root_moves(Horizon::LookPast, ALONE, &after(FIRST_ROOT_MOVE)?, 1).score,
        root_moves(Horizon::LookPast, ALONE, &after(SECOND_ROOT_MOVE)?, 1).score
    );
    let mut carried = MemoryWithTable::default();
    for depth in 1..=3 {
        let expected = root_moves(Horizon::LookPast, ALONE, &root, depth);
        for memory in [&mut MemoryWithTable::default(), &mut carried] {
            let result = search_depth(&root, depth, NonZeroU8::MIN, memory, || false)
                .ok_or("search did not finish")?;
            check_finished(Horizon::LookPast, ALONE, &root, depth, &result, &expected)?;
        }
    }
    Ok(())
}

/// `remembered_move/from_previous_root.rs`: a move remembered from a previous
/// root is played as the matching legal move of the position in hand, and the
/// second search keeps the reference's result.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_remembered_move_keeps_the_reference_s_result_from_the_position_in_hand() -> TestResult {
    use crate::tests::remembered_move::{FIRST, SECOND, SHARED_MOVE};
    let first = Position::from_fen(FIRST)?;
    let second = Position::from_fen(SECOND)?;
    let mut remembered = MemoryWithTable::default();
    let previous = search_depth(&first, 1, NonZeroU8::MIN, &mut remembered, || false)
        .ok_or("first search did not finish")?;
    let previous_root_move = previous
        .variations
        .first()
        .and_then(|(_, moves)| moves.first());
    assert_eq!(
        previous_root_move.copied().map(move_text).as_deref(),
        Some(SHARED_MOVE)
    );
    let result = search_depth(&second, 1, NonZeroU8::MIN, &mut remembered, || false)
        .ok_or("second search did not finish")?;
    let expected = root_moves(Horizon::LookPast, ALONE, &second, 1);
    check_finished(Horizon::LookPast, ALONE, &second, 1, &result, &expected)?;
    Ok(())
}

/// `move_order_memory.rs`'s `a_previous_best_loses_priority_when_it_is_no_longer_equal_best`
/// past the horizon. Its position, `4kb2/8/7B/8/8/N7/8/R3K3 b`, no longer
/// shows the rule: past the horizon f8h6 is the only best move at depths 1
/// and 2. Chosen against the reference (`print`, and reference.py
/// `--past-the-horizon`): Black's e3f2 is the only best move at depth 1 (cp
/// 100); at depth 2 e3d2 overtakes it alone (cp 0), and e3c1 comes before
/// e3f2 in legal order at their tied cp -200. So at setting 2 the ranking is
/// e3d2 then e3c1; a memory that kept e3f2's priority would give e3d2 then
/// e3f2.
const LOSES_PRIORITY: &str = "5n2/8/8/8/1K6/4b3/2k2B2/4R3 b - - 0 1";

/// The reference gives `LOSES_PRIORITY` the ranking above, and a ranking that
/// kept the previous best's priority in its tie differs from it.
#[test]
fn a_previous_best_loses_priority_in_the_reference_s_ranking() -> TestResult {
    let position = Position::from_fen(LOSES_PRIORITY)?;
    let rankings = carried_rankings(Horizon::LookPast, ALONE, &position, 2);
    let top = |ranked: &[(Move, Score)], count: usize| -> Vec<String> {
        ranked
            .iter()
            .take(count)
            .map(|&(movement, _)| move_text(movement))
            .collect()
    };
    let [first, second] = &rankings[..] else {
        return Err("expected two depths".into());
    };
    assert_eq!(top(first, 2), ["e3f2", "e3d2"]);
    assert_eq!(top(second, 3), ["e3d2", "e3c1", "e3f2"]);
    let kept_priority: Vec<_> = {
        let mut ranked = second.clone();
        ranked.sort_by_key(|&(movement, score)| {
            (Reverse(score_value(score)), move_text(movement) != "e3f2")
        });
        top(&ranked, 2)
    };
    assert_eq!(kept_priority, ["e3d2", "e3f2"]);
    assert_ne!(kept_priority, top(second, 2));
    Ok(())
}

/// The search ranks `LOSES_PRIORITY` as the reference does with carried
/// memory at setting 2.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn a_previous_best_loses_priority_when_it_is_no_longer_equal_best_past_the_horizon() -> TestResult {
    let position = Position::from_fen(LOSES_PRIORITY)?;
    check_carried_rankings(
        Judged::Exported,
        Horizon::LookPast,
        ALONE,
        &position,
        2,
        &[2],
    )?;
    Ok(())
}

/// fisher-esh.11: the carried rankings take the second occurrence after the
/// root (D121), as the search on main does. At the fortress of
/// `draws::second_occurrence`, White to move, at depth 5 every root move
/// repeats its position at ply 5 (h1g1 a8b8 g1h1 b8a8 h1g1), so the ranking
/// with carried memory expects cp 0 for each, the score worked out by hand
/// there. Staged with D119 alone, it expected cp -200, which a search that
/// applies D121 cannot give.
#[test]
fn the_carried_rankings_take_the_second_occurrence_at_the_fortress() -> TestResult {
    let fortress = Position::from_fen("k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1")?;
    let last = |draws| -> Result<Vec<(String, Score)>, String> {
        let ranked = carried_rankings(Horizon::LookPast, draws, &fortress, 5)
            .pop()
            .ok_or("no depth 5")?;
        // The order is D73's, the previous best first; the scores are
        // what this check is about.
        let mut scores: Vec<_> = ranked
            .into_iter()
            .map(|(movement, score)| (move_text(movement), score))
            .collect();
        scores.sort_by(|left, right| left.0.cmp(&right.0));
        Ok(scores)
    };
    let every = |score| {
        ["h1g1", "h1g2", "h1h2"]
            .map(|root_move| (root_move.to_owned(), Score::Centipawns(score)))
            .to_vec()
    };
    assert_eq!(last(ALONE)?, every(0));
    assert_eq!(last(Draws::ByRule)?, every(-200));
    Ok(())
}

/// Broken copies for the review of pull request #225: an empty variation in
/// a carried ranking is an error, not a variation left out; a first
/// variation whose score differs from the reference's fails `check_finished`
/// though `SearchResult`, which drops that score, would pass `check_single`.
#[test]
fn an_empty_variation_or_a_wrong_first_score_fails() -> TestResult {
    let position = Position::from_fen(crate::tests::remembered_move::FIRST)?;
    let honest = standing_in(ALONE, Horizon::LookPast);
    let result = honest(&[], &position, 1, NonZeroU8::MIN).ok_or("no finished depth")?;
    let expected = root_moves(Horizon::LookPast, ALONE, &position, 1);
    assert!(ranking_of(&result).is_ok());
    assert!(check_finished(Horizon::LookPast, ALONE, &position, 1, &result, &expected).is_ok());

    let mut empty = result.clone();
    empty.variations.push((result.score, Vec::new()));
    assert_eq!(
        ranking_of(&empty),
        Err("variation 2 has no root move".to_owned())
    );

    let mut wrong = result;
    if let Some((score, _)) = wrong.variations.first_mut() {
        *score = Score::Centipawns(-9999);
    }
    let converted = SearchResult::from(wrong.clone());
    assert_eq!(
        check_single(
            Horizon::LookPast,
            ALONE,
            &position,
            1,
            &converted,
            &expected
        ),
        Ok(())
    );
    let error = check_finished(Horizon::LookPast, ALONE, &position, 1, &wrong, &expected)
        .err()
        .ok_or("a wrong first score passed")?;
    assert!(
        error.starts_with("the first variation scores Centipawns(-9999)"),
        "{error}"
    );
    Ok(())
}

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
//! `staged.rs`, and the reference with cutoffs past the horizon judges the
//! whole corpus of `comparison.rs` at today's depths. The deeper cases that
//! ran in release (perft positions to depth 5, the walk endpoints and the
//! published mates to depth 4, the games on a table of 1 MiB and on a table
//! kept through a game) keep their depths here; they do not finish within the
//! weekly suite's limit with the reference past the horizon, so where they
//! run is the owner's decision (D152). `../../../../../expectations/past-the-horizon/README.md`
//! holds the timings.
//!
//! Every test that runs the exported search is ignored until fisher-esh.5,
//! which deletes the comparisons above against the reference that stops at
//! the horizon and the ignores here, as the README says.

use std::{cmp::Reverse, error::Error, num::NonZeroU8};

use rules::Position;

use super::{Draws, check_each_prefix, compare, exported, reference, staged::small_corpus};
use crate::{
    FinishedResult, SearchResult, minimax, minimax_until_interrupted,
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

/// The reference's answer for a position given alone, with the draws by rule.
fn root_moves(horizon: Horizon, position: &Position, depth: u8) -> PlainMinimax {
    reference(Draws::ByRule, horizon, &[], position, depth).minimax
}

/// Every moved check at one root and depth (the module's comment lists them).
fn check_case(horizon: Horizon, position: &Position, depth: u8) -> Result<(), String> {
    compare(&exported, Draws::ByRule, horizon, &[], position, depth)?;
    check_exported_forms(position, depth)?;
    for setting in SETTINGS {
        check_setting(horizon, position, depth, setting)?;
    }
    check_carried_memory(horizon, position, depth)
}

/// `minimax` and `minimax_until_interrupted` give the result of one
/// variation of the search the comparison judged.
fn check_exported_forms(position: &Position, depth: u8) -> Result<(), String> {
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
    Ok(())
}

/// `several_variations.rs` at one setting, from fresh memory.
fn check_setting(
    horizon: Horizon,
    position: &Position,
    depth: u8,
    setting: u8,
) -> Result<(), String> {
    let case = format!("{} at depth {depth}, setting {setting}", position.to_fen());
    let requested = NonZeroU8::new(setting).ok_or("a setting of 0")?;
    let result = exported(&[], position, depth, requested)
        .ok_or_else(|| format!("{case}: no finished depth"))?;
    check_variations(horizon, position, depth, setting, &result)
        .map_err(|error| format!("{case}: {error}"))?;
    let single = exported(&[], position, depth, NonZeroU8::MIN)
        .ok_or_else(|| format!("{case}: no finished depth at setting 1"))?;
    if result.variations.first() != single.variations.first() {
        return Err(format!(
            "{case}: first variation differs from the result at setting 1"
        ));
    }
    Ok(())
}

/// The variations of one finished depth against the reference: the count,
/// distinct root moves with the reference's scores, ranked best first, each
/// replaying past the horizon with the score of every prefix.
fn check_variations(
    horizon: Horizon,
    position: &Position,
    depth: u8,
    setting: u8,
    result: &FinishedResult,
) -> Result<(), String> {
    let expected = root_moves(horizon, position, depth);
    let count = usize::from(setting).min(expected.root_moves.len());
    if result.variations.len() != count {
        return Err(format!(
            "expected {count} variations, got {}",
            result.variations.len()
        ));
    }
    let mut ranked: Vec<_> = expected
        .root_moves
        .iter()
        .map(|&(_, score)| score)
        .collect();
    ranked.sort_by_key(|&score| Reverse(score_value(score)));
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
        principal_variation::verify_past_the_horizon(
            &[],
            &chess_position(position),
            depth,
            score_value(*score),
            moves.iter().copied().map(move_text),
        )
        .map_err(|error| format!("variation {number}: {error}"))?;
        check_each_prefix(Draws::ByRule, horizon, &[], position, depth, *score, moves)
            .map_err(|error| format!("variation {number}: {error}"))?;
    }
    Ok(())
}

/// `move_order_memory.rs`: one memory per setting, carried from depth 1 to
/// `depth`, gives the reference's exact ranking at every depth, ties kept by
/// the previous best and then legal order; at setting 1, the last depth has
/// the reference's score, an equal-best root move and every prefix.
fn check_carried_memory(horizon: Horizon, position: &Position, depth: u8) -> Result<(), String> {
    let mut memories = SETTINGS.map(|_| MemoryWithTable::default());
    let mut single = MemoryWithTable::default();
    let mut previous_best = None;
    for each in 1..=depth {
        let case = |setting| format!("{} at depth {each}, setting {setting}", position.to_fen());
        let expected = root_moves(horizon, position, each);
        let mut ranked = expected.root_moves.clone();
        // The stable sort keeps the reference's legal order within a tie.
        ranked.sort_by_key(|&(movement, score)| {
            (
                Reverse(score_value(score)),
                score != expected.score || Some(movement) != previous_best,
            )
        });
        previous_best = ranked.first().map(|&(movement, _)| movement);
        for (setting, memory) in SETTINGS.into_iter().zip(&mut memories) {
            let requested = NonZeroU8::new(setting).ok_or("a setting of 0")?;
            let result = search_depth(position, each, requested, memory, || false)
                .ok_or_else(|| format!("{}: did not finish", case(setting)))?;
            if result.score != expected.score {
                return Err(format!(
                    "{}: the search scores {:?}, the reference {:?}",
                    case(setting),
                    result.score,
                    expected.score
                ));
            }
            let actual: Vec<_> = result
                .variations
                .iter()
                .filter_map(|(score, moves)| moves.first().map(|&root| (move_text(root), *score)))
                .collect();
            let wanted: Vec<_> = ranked
                .iter()
                .take(usize::from(setting))
                .map(|&(movement, score)| (move_text(movement), score))
                .collect();
            if actual != wanted {
                return Err(format!(
                    "{}: ranking {actual:?}, the reference {wanted:?}",
                    case(setting)
                ));
            }
        }
        let result = search_depth(position, each, NonZeroU8::MIN, &mut single, || false)
            .map(SearchResult::from)
            .ok_or_else(|| format!("{}: did not finish", case(1)))?;
        check_single(horizon, position, each, &result, &expected)
            .map_err(|error| format!("{} with carried memory: {error}", case(1)))?;
    }
    Ok(())
}

/// One variation against the reference: its score, an equal-best root move
/// or none at a root with no legal move, its replay past the horizon and
/// every prefix.
fn check_single(
    horizon: Horizon,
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
    principal_variation::verify_past_the_horizon(
        &[],
        &chess_position(position),
        depth,
        score_value(result.score),
        result.principal_variation.iter().copied().map(move_text),
    )?;
    check_each_prefix(
        Draws::ByRule,
        horizon,
        &[],
        position,
        depth,
        result.score,
        &result.principal_variation,
    )
}

/// The small corpus of `staged.rs` given alone, judged by the reference
/// without cutoffs, node bound included.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn every_moved_check_passes_on_the_small_corpus() -> TestResult {
    for case in small_corpus()? {
        if case.earlier.is_empty() {
            check_case(Horizon::LookPast, &case.position, case.depth)?;
        }
    }
    Ok(())
}

/// The whole corpus of `comparison.rs` at today's depths, judged by the
/// reference with cutoffs past the horizon (D152). It replaces
/// `the_search_passes_the_comparison_on_the_corpus_with_cutoffs_past_the_horizon`
/// of `staged.rs` in the weekly published suite.
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn every_moved_check_passes_on_the_corpus_with_cutoffs_past_the_horizon() -> TestResult {
    visit_comparison_corpus(|position, depth| {
        check_case(Horizon::LookPastWithCutoffs, position, depth).map_err(Into::into)
    })
}

/// The cases `comparison.rs` ran in release, at their depths: the perft
/// positions at depths 4 and 5, the last position of each seeded walk at
/// depth 4, and the 100 published mates in two at depth 4 with the published
/// move.
#[test]
#[ignore = "fisher-esh.5 activates it; where it runs is the owner's decision (D152): \
            perft positions 2, 4 and 6 at depth 4 alone take over 20 minutes each"]
fn every_moved_check_passes_on_the_deeper_cases_with_cutoffs_past_the_horizon() -> TestResult {
    let horizon = Horizon::LookPastWithCutoffs;
    for record in records()? {
        let position = Position::from_fen(record.fen)?;
        for depth in 4..=5 {
            check_case(horizon, &position, depth)?;
        }
    }
    for last in walk_endpoints()? {
        check_case(horizon, &last, 4)?;
    }
    for record in mate_in_two::records()? {
        let position = Position::from_fen(record.fen)?;
        check_case(horizon, &position, 4)?;
        let chosen = minimax(&position, 4).best_move.map(move_text);
        assert_eq!(
            chosen.as_deref(),
            Some(record.published_move),
            "{}",
            record.id
        );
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
/// cutoffs past the horizon: each seeded walk, a `go` at every position to
/// depth 4; the perft positions to depth 5; the 100 published mates in two to
/// depth 4, twice, each `go` playing the published move.
#[test]
#[ignore = "fisher-esh.5 activates it; where it runs is the owner's decision (D152): \
            it plays the perft positions to depth 5"]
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
        for (each, kept_result) in (1..=*depth).zip(deepened) {
            let small = search_depth(root, each, NonZeroU8::MIN, &mut one_mib, || false)
                .map(SearchResult::from)
                .ok_or_else(|| format!("{}: depth {each} did not finish", root.to_fen()))?;
            let expected = root_moves(Horizon::LookPastWithCutoffs, root, each);
            for (name, result) in [("1 MiB", small), ("a kept table", kept_result.into())] {
                check_single(Horizon::LookPastWithCutoffs, root, each, &result, &expected)
                    .map_err(|error| {
                        format!("{} at depth {each} on {name}: {error}", root.to_fen())
                    })?;
            }
        }
        if let Some(record) = mates.iter().find(|record| record.fen == root.to_fen()) {
            let chosen = minimax(root, *depth).best_move.map(move_text);
            assert_eq!(
                chosen.as_deref(),
                Some(record.published_move),
                "{}",
                record.id
            );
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
        let previous = root_moves(Horizon::LookPast, &position, 1)
            .chosen_root_move()
            .ok_or("depth 1 has no best move")?;
        let next = root_moves(Horizon::LookPast, &position, 2);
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
        let previous = root_moves(Horizon::LookPast, &root, 1)
            .chosen_root_move()
            .ok_or("depth 1 has no best move")?;
        let expected = root_moves(Horizon::LookPast, &root, 2);
        let tied = std::iter::once(previous).chain(expected.root_moves.iter().filter_map(
            |&(movement, score)| {
                (score == expected.score && movement != previous).then_some(movement)
            },
        ));
        let mut memory = MemoryWithTable::default();
        search_depth(&root, 1, setting, &mut memory, || false).ok_or("depth 1 did not finish")?;
        let result = search_depth(&root, 2, setting, &mut memory, || false)
            .ok_or("depth 2 did not finish")?;
        check_variations(Horizon::LookPast, &root, 2, setting.get(), &result)?;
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
        root_moves(Horizon::LookPast, &after(FIRST_ROOT_MOVE)?, 1).score,
        root_moves(Horizon::LookPast, &after(SECOND_ROOT_MOVE)?, 1).score
    );
    let mut carried = MemoryWithTable::default();
    for depth in 1..=3 {
        let expected = root_moves(Horizon::LookPast, &root, depth);
        for memory in [&mut MemoryWithTable::default(), &mut carried] {
            let result = search_depth(&root, depth, NonZeroU8::MIN, memory, || false)
                .map(SearchResult::from)
                .ok_or("search did not finish")?;
            check_single(Horizon::LookPast, &root, depth, &result, &expected)?;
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
        .map(SearchResult::from)
        .ok_or("second search did not finish")?;
    let expected = root_moves(Horizon::LookPast, &second, 1);
    check_single(Horizon::LookPast, &second, 1, &result, &expected)?;
    Ok(())
}

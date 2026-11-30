#![cfg(test)]
//! Staged for fisher-01c.7: the search that `search` exports, given the
//! earlier positions, against plain minimax that also scores a second
//! occurrence after the root (fisher-r6y D121), with a table of no entries
//! (D117), on the chosen roots of `super::CHOSEN`.
//!
//! Every test here that searches is ignored until fisher-01c.7 activates it.
//! It calls the search through `search_after` of `draws::staged`, which
//! fisher-01c.4 points at the export it adds:
//! `minimax_variations_until_interrupted` with `earlier: &[Position]`. To
//! activate, once fisher-01c.4 has done so:
//!
//! 1. Delete each `#[ignore = "fisher-01c.7 ..."]` below.
//!
//! Nothing else here changes. Run with `--ignored` after fisher-01c.4 and
//! before fisher-01c.7, the test fails at the fortress with White to move at
//! depth 5: the search knows the third occurrence only, so its root moves
//! score `cp -200`, not `cp 0`. That is the error
//! `a_search_without_the_second_occurrence_fails` shows below, with the
//! reference of fisher-01c.3 standing in for that search.
//!
//! The tests that are not ignored run each check on plain minimax standing
//! in for the search: once with the second occurrence, where it passes, and
//! with broken policies, where it fails.

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use shakmaty::Chess;

use super::{CHOSEN, Chosen, FORTRESS_BLACK_TO_MOVE, any_second_occurrence};
use crate::{
    FinishedResult, Score, SearchResult,
    tests::{
        comparison::{assert_score_and_best_move, move_text, score_value, seen_from_root},
        draw_policy::drawn_by_rule_or_second_occurrence,
        draw_rules::drawn_by_rule,
        draws::{game_after, staged::search_after, uci_score},
        plain_minimax::{
            DrawPolicy, chess_position, plain_minimax_second_occurrence,
            plain_minimax_second_occurrence_inside, scored_variations_under_policy,
        },
        principal_variation,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

/// A search as the comparisons call it: the earlier positions, the root, the
/// depth and the number of variations requested.
type Search = dyn Fn(&[Position], &Position, u8, NonZeroU8) -> Option<FinishedResult>;

/// Replays a variation under D5, where it may end at a draw by rule or at a
/// second occurrence after the root, with a score of 0.
fn verify(
    earlier: &[Position],
    root: &Position,
    depth: u8,
    score: Score,
    variation: &[Move],
) -> Result<(), String> {
    let root_index = earlier.len();
    let earlier: Vec<Chess> = earlier.iter().map(chess_position).collect();
    principal_variation::verify_drawn_by(
        |game: &[Chess]| drawn_by_rule_or_second_occurrence(game, root_index),
        &earlier,
        &chess_position(root),
        depth,
        score_value(score),
        variation.iter().copied().map(move_text),
    )
}

/// Plays the variation one move at a time. After each move, the position
/// reached is scored as the reference scores it inside the tree: 0 at a draw
/// by rule or a second occurrence after the root, and otherwise by the
/// reference over what is left of the depth, given every position before it,
/// with the root where it was. Seen from the root, the score must equal the
/// reported one.
fn check_each_prefix(
    earlier: &[Position],
    root: &Position,
    depth: u8,
    score: Score,
    variation: &[Move],
) -> Result<(), String> {
    let root_index = earlier.len();
    let mut before = earlier.to_vec();
    let mut game: Vec<_> = earlier.iter().map(chess_position).collect();
    let mut position = *root;
    game.push(chess_position(root));
    for (ply, &movement) in (1_u8..).zip(variation) {
        let text = move_text(movement);
        if !position.legal_moves().contains(&movement) {
            return Err(format!(
                "{}: {text} is not legal after {} plies",
                root.to_fen(),
                ply - 1
            ));
        }
        before.push(position);
        position = movement.play();
        game.push(chess_position(&position));
        let remaining = depth
            .checked_sub(ply)
            .ok_or_else(|| format!("{}: the variation exceeds depth {depth}", root.to_fen()))?;
        let reached = if drawn_by_rule_or_second_occurrence(&game, root_index) {
            Score::Centipawns(0)
        } else {
            plain_minimax_second_occurrence_inside(&before, root_index, &position, remaining).score
        };
        let from_root = seen_from_root(reached, ply);
        if from_root != score {
            return Err(format!(
                "{} at depth {depth}: after {text}, {ply} plies into the variation, \
                 the reference scores {from_root:?}, not {score:?}",
                root.to_fen()
            ));
        }
    }
    Ok(())
}

/// The variations are best first, and the result's score is the first
/// variation's.
fn check_best_first(case: &str, result: &FinishedResult) -> Result<(), String> {
    let scores: Vec<_> = result.variations.iter().map(|&(score, _)| score).collect();
    if scores
        .windows(2)
        .any(|pair| matches!(pair, [above, below] if score_value(*above) < score_value(*below)))
    {
        let texts: Vec<_> = scores.into_iter().map(uci_score).collect();
        return Err(format!(
            "{case}: the variations are not best first: {}",
            texts.join(", ")
        ));
    }
    match scores.first() {
        Some(&first) if first != result.score => Err(format!(
            "{case}: the score is {}, but the first variation scores {}",
            uci_score(result.score),
            uci_score(first)
        )),
        _ => Ok(()),
    }
}

/// Every root move of one chosen root, requested all at once: one variation
/// for each, best first, each root move's score as worked out by hand, and
/// the replay and prefixes of every variation.
fn compare_chosen(search: &Search, chosen: &Chosen) -> Result<(), String> {
    let case = format!("{} at depth {}", chosen.name, chosen.depth);
    let (earlier, root) =
        game_after(chosen.fen, chosen.moves).map_err(|error| format!("{case}: {error}"))?;
    let root_moves = root.legal_moves();
    let requested = u8::try_from(root_moves.len())
        .ok()
        .and_then(NonZeroU8::new)
        .ok_or_else(|| format!("{case}: {} root moves", root_moves.len()))?;
    let result = search(&earlier, &root, chosen.depth, requested)
        .ok_or_else(|| format!("search did not finish for {case}"))?;
    if result.variations.len() != root_moves.len() {
        return Err(format!(
            "{case}: {} variations, not one for each of the {} root moves",
            result.variations.len(),
            root_moves.len()
        ));
    }
    check_best_first(&case, &result)?;
    for root_move in root_moves {
        let text = move_text(root_move);
        let starting: Vec<_> = result
            .variations
            .iter()
            .filter(|(_, moves)| moves.first() == Some(&root_move))
            .collect();
        let [(score, _)] = starting[..] else {
            return Err(format!(
                "{case}: {} variations start with {text}",
                starting.len()
            ));
        };
        let expected = chosen.expected(&text);
        if uci_score(*score) != expected {
            return Err(format!(
                "{case}: {text} scores {}, not {expected}",
                uci_score(*score)
            ));
        }
    }
    for (score, moves) in &result.variations {
        verify(&earlier, &root, chosen.depth, *score, moves)?;
        check_each_prefix(&earlier, &root, chosen.depth, *score, moves)?;
    }
    Ok(())
}

/// One variation: the score, the chosen root move, the bounds on the node
/// count, the principal variation under D5, and the score of every prefix.
fn compare_with_one_variation(search: &Search, chosen: &Chosen) -> TestResult {
    let case = format!("{} at depth {}", chosen.name, chosen.depth);
    let (earlier, root) = game_after(chosen.fen, chosen.moves)?;
    let expected = plain_minimax_second_occurrence(&earlier, &root, chosen.depth);
    let result = SearchResult::from(
        search(&earlier, &root, chosen.depth, NonZeroU8::MIN)
            .ok_or_else(|| format!("search did not finish for {case}"))?,
    );
    assert_score_and_best_move(&result, &expected, &case);
    let root_moves = u64::try_from(expected.root_moves.len())?;
    assert!(
        (root_moves..=expected.nodes).contains(&result.nodes),
        "nodes of {case}: {} is outside {root_moves} to {}",
        result.nodes,
        expected.nodes
    );
    verify(
        &earlier,
        &root,
        chosen.depth,
        result.score,
        &result.principal_variation,
    )?;
    check_each_prefix(
        &earlier,
        &root,
        chosen.depth,
        result.score,
        &result.principal_variation,
    )?;
    Ok(())
}

/// Plain minimax with the draws decided by `policy`, standing in for the
/// search: its variations best first, and the node count of the reference.
fn reference_under(
    policy: DrawPolicy,
) -> impl Fn(&[Position], &Position, u8, NonZeroU8) -> Option<FinishedResult> + Copy {
    move |earlier, position, depth, requested| {
        let requested = usize::from(requested.get());
        let variations =
            scored_variations_under_policy(policy, earlier, position, depth, requested);
        let expected = plain_minimax_second_occurrence(earlier, position, depth);
        Some(FinishedResult {
            score: variations
                .first()
                .map_or(expected.score, |&(score, _)| score),
            nodes: expected.nodes,
            variations,
        })
    }
}

/// The first error of `compare_chosen` for each chosen root, or an empty
/// string where it passes.
fn errors_of(search: &Search) -> Vec<String> {
    CHOSEN
        .iter()
        .map(|chosen| compare_chosen(search, chosen).err().unwrap_or_default())
        .collect()
}

#[test]
#[ignore = "fisher-01c.7 activates it: the search scores a second occurrence after the root"]
fn the_chosen_roots_with_earlier_positions_and_a_table_of_no_entries() -> TestResult {
    for chosen in &CHOSEN {
        compare_chosen(&search_after, chosen)?;
        compare_with_one_variation(&search_after, chosen)?;
    }
    Ok(())
}

#[test]
fn the_reference_passes_the_checks_of_the_chosen_roots() -> TestResult {
    let reference = reference_under(drawn_by_rule_or_second_occurrence);
    for chosen in &CHOSEN {
        compare_chosen(&reference, chosen)?;
        compare_with_one_variation(&reference, chosen)?;
    }
    Ok(())
}

/// The search of fisher-01c.4, which knows the third occurrence only, fails
/// at depth 5 in the fortress, as the ignored test does before fisher-01c.7.
#[test]
fn a_search_without_the_second_occurrence_fails() {
    let third_only: DrawPolicy = |game, _| drawn_by_rule(game);
    assert_eq!(
        errors_of(&reference_under(third_only)),
        [
            "",
            "the fortress, White to move at depth 5: h1g2 scores cp -200, not cp 0",
            "",
            "the fortress, Black to move at depth 5: a8b8 scores cp 200, not cp 0",
            "",
            "",
            "",
            "",
            "",
        ]
    );
}

/// A search that counts a second occurrence before the root, or at it, fails
/// the scores at the return to the root at ply 4 and after two returns at
/// depth 1. Where its scores happen to be right, its variations end early,
/// at a second occurrence that does not count, and fail the replay.
#[test]
fn a_search_that_counts_a_second_occurrence_before_the_root_fails() {
    let after_two_returns = "1k1b4/p1pPp3/P1P1P3/8/8/8/8/6K1 w - - 6 4";
    let ends_early =
        |depth| format!("{after_two_returns}: principal variation expected {depth} plies, got 1");
    assert_eq!(
        errors_of(&reference_under(any_second_occurrence)),
        [
            "the fortress, White to move at depth 4: h1g2 scores cp 0, not cp -200".to_owned(),
            String::new(),
            "the fortress, Black to move at depth 4: a8b8 scores cp 0, not cp 200".to_owned(),
            format!("{FORTRESS_BLACK_TO_MOVE}: principal variation expected 5 plies, got 4"),
            "the fortress after two returns at depth 1: g1h1 scores cp 0, not cp -200".to_owned(),
            ends_early(2),
            ends_early(3),
            ends_early(4),
            ends_early(5),
        ]
    );
}

/// A search that ends a variation at a second occurrence but reports the
/// material there fails the replay: such a variation scores 0.
#[test]
fn a_search_that_scores_the_second_occurrence_by_material_fails_the_replay() -> TestResult {
    let chosen = CHOSEN
        .iter()
        .find(|chosen| chosen.name == "the fortress, White to move" && chosen.depth == 5)
        .ok_or("no fortress at depth 5")?;
    let (earlier, root) = game_after(chosen.fen, chosen.moves)?;
    let (score, variation) = reference_under(drawn_by_rule_or_second_occurrence)(
        &earlier,
        &root,
        chosen.depth,
        NonZeroU8::MIN,
    )
    .and_then(|result| result.variations.into_iter().next())
    .ok_or("no variation")?;
    assert_eq!(score, Score::Centipawns(0));
    assert_eq!(variation.len(), 5, "a variation that ends at ply 5");
    verify(&earlier, &root, chosen.depth, score, &variation)?;
    let error = verify(
        &earlier,
        &root,
        chosen.depth,
        Score::Centipawns(-200),
        &variation,
    )
    .err()
    .unwrap_or_default();
    assert!(
        error.ends_with("ends at a draw by rule after 5 plies, so the score is 0, not -200"),
        "{error}"
    );
    Ok(())
}

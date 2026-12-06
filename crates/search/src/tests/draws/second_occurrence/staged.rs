#![cfg(test)]
//! Staged for fisher-01c.7: the search that `search` exports, given the
//! earlier positions, against plain minimax that also scores a second
//! occurrence after the root (fisher-r6y D121), with a table of no entries
//! (D117), on the chosen roots of `super::CHOSEN`.
//!
//! The exported search is checked on these roots by the moved
//! past-the-horizon corpus. The tests here exercise the draw reference and
//! show the faults that its replay rejects.

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use shakmaty::Chess;

use super::{
    CHOSEN, CHOSEN_UNDER_THE_TABLES, COUNTING_BEFORE_THE_ROOT,
    COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES, Chosen, FORTRESS_BLACK_TO_MOVE,
    FORTRESS_UNDER_THE_TABLES, FORTRESS_UNDER_THE_TABLES_BLACK_TO_MOVE, PASSES,
    WITHOUT_THE_SECOND_OCCURRENCE, WITHOUT_THE_SECOND_OCCURRENCE_UNDER_THE_TABLES,
    any_second_occurrence, assert_errors, check_root_move,
};
use crate::{
    FinishedResult, Score, SearchResult,
    tests::{
        comparison::{assert_score_and_best_move, move_text, score_value, seen_from_root},
        draw_policy::{drawn_by_rule_or_second_occurrence, second_occurrence_after_root},
        draw_rules::drawn_by_rule,
        draws::{data_lines, game_after, replayed_by_shakmaty, uci_score, yes},
        plain_minimax::{
            DrawPolicy, chess_position, plain_minimax_second_occurrence,
            plain_minimax_second_occurrence_inside, scored_variations_under_policy,
        },
        principal_variation,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn checks_the_staged_second_occurrence() -> TestResult {
    let fixture = include_str!("../../../../../../test-data/second-occurrence-fortress.tsv");
    let mut rows = data_lines(fixture).enumerate().peekable();
    if rows.peek().is_none() {
        return Err("second-occurrence-fortress.tsv has no data rows".into());
    }
    let mut errors = Vec::new();
    for (line_index, fields) in rows {
        let [kind, name, fen, earlier, after, number, expected] = fields.as_slice() else {
            return Err(format!(
                "second-occurrence-fortress.tsv row {}: expected seven fields",
                line_index + 1
            )
            .into());
        };
        if let Err(error) =
            check_second_occurrence_line(kind, fen, earlier, after, number, expected)
        {
            errors.push(format!(
                "second-occurrence-fortress.tsv row {} ({name}): {error}",
                line_index + 1
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}

fn check_second_occurrence_line(
    kind: &str,
    fen: &str,
    earlier: &str,
    after: &str,
    number: &str,
    expected: &str,
) -> TestResult {
    let earlier: Vec<_> = earlier
        .split_ascii_whitespace()
        .filter(|&text| text != "-")
        .collect();
    let root_index = earlier.len();
    let after = after.split_ascii_whitespace();
    match kind {
        "replay" => {
            let game = replayed_by_shakmaty(fen, &earlier)?;
            let (root, before) = game.split_last().ok_or("missing root position")?;
            principal_variation::verify_past_the_horizon_drawn_by(
                |game| drawn_by_rule_or_second_occurrence(game, root_index),
                |_, _| None,
                before,
                root,
                number.parse()?,
                expected.parse()?,
                after,
            )?;
        }
        "verdict" => {
            let root: usize = number.parse()?;
            if root != root_index {
                return Err(
                    format!("root index {root} differs from {root_index} earlier moves").into(),
                );
            }
            let moves: Vec<_> = earlier.into_iter().chain(after).collect();
            if moves.len() == root {
                return Err("verdict requires moves after the root".into());
            }
            let game = replayed_by_shakmaty(fen, &moves)?;
            let actual = second_occurrence_after_root(&game, root);
            if actual != yes(expected)? {
                return Err(format!("expected {expected}, got {actual}").into());
            }
        }
        _ => return Err(format!("unknown row kind {kind:?}").into()),
    }
    Ok(())
}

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
        |_, _| None,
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
/// reported one. A position that scores 0 by rule or by the second
/// occurrence ends the variation, with plies left or not.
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
            if usize::from(ply) < variation.len() {
                return Err(format!(
                    "{} at depth {depth}: after {text}, {ply} plies into the variation, \
                     the position scores 0, but the variation goes on",
                    root.to_fen()
                ));
            }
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
        let [(score, moves)] = starting[..] else {
            return Err(format!(
                "{case}: {} variations start with {text}",
                starting.len()
            ));
        };
        check_root_move(&case, &text, *score, moves, chosen.expected(&text))?;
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
    let best = result
        .principal_variation
        .first()
        .ok_or_else(|| format!("{case}: no principal variation"))?;
    let text = move_text(*best);
    check_root_move(
        &case,
        &text,
        result.score,
        &result.principal_variation,
        chosen.expected(&text),
    )?;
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
            selective_depth: depth,
            variations,
        })
    }
}

/// The first error of `compare_chosen` for each chosen root, or an empty
/// string where it passes.
fn errors_of(chosen_roots: &[Chosen], search: &Search) -> Vec<String> {
    chosen_roots
        .iter()
        .map(|chosen| compare_chosen(search, chosen).err().unwrap_or_default())
        .collect()
}

#[test]
fn the_reference_passes_the_checks_of_the_chosen_roots() -> TestResult {
    reference_passes_the_checks_of(&CHOSEN)
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05), on `CHOSEN_UNDER_THE_TABLES`. fisher-b2e.4 removes the
/// `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_reference_passes_the_checks_of_the_chosen_roots_under_the_tables() -> TestResult {
    reference_passes_the_checks_of(&CHOSEN_UNDER_THE_TABLES)
}

fn reference_passes_the_checks_of(chosen_roots: &[Chosen]) -> TestResult {
    let reference = reference_under(drawn_by_rule_or_second_occurrence);
    for chosen in chosen_roots {
        compare_chosen(&reference, chosen)?;
        compare_with_one_variation(&reference, chosen)?;
    }
    Ok(())
}

/// The search of fisher-01c.4, which knows the third occurrence only, fails
/// at depths 5 and 6 in the fortress, as the ignored test does before
/// fisher-01c.7, and as the reference without the second occurrence does.
#[test]
fn a_search_without_the_second_occurrence_fails() {
    let third_only: DrawPolicy = |game, _| drawn_by_rule(game);
    assert_errors(
        &errors_of(&CHOSEN, &reference_under(third_only)),
        &WITHOUT_THE_SECOND_OCCURRENCE,
    );
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05). fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_search_without_the_second_occurrence_fails_under_the_tables() {
    let third_only: DrawPolicy = |game, _| drawn_by_rule(game);
    assert_errors(
        &errors_of(&CHOSEN_UNDER_THE_TABLES, &reference_under(third_only)),
        &WITHOUT_THE_SECOND_OCCURRENCE_UNDER_THE_TABLES,
    );
}

/// A search that counts a second occurrence before the root, or at it, fails
/// as the reference that does: the scores at the return to the root at
/// ply 4 and after two returns at depth 1, and elsewhere the lengths of its
/// variations, which end early at a second occurrence that does not count.
#[test]
fn a_search_that_counts_a_second_occurrence_before_the_root_fails() {
    assert_errors(
        &errors_of(&CHOSEN, &reference_under(any_second_occurrence)),
        &COUNTING_BEFORE_THE_ROOT,
    );
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05). fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_search_that_counts_a_second_occurrence_before_the_root_fails_under_the_tables() {
    assert_errors(
        &errors_of(
            &CHOSEN_UNDER_THE_TABLES,
            &reference_under(any_second_occurrence),
        ),
        &COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES,
    );
}

/// A search that ends a variation at a second occurrence but reports the
/// material there fails the replay: such a variation scores 0.
///
/// fisher-b2e.3 (2026-12-05) moved it to `FORTRESS_UNDER_THE_TABLES`, where
/// the line draws at ply 5 under the material count and the tables alike
/// (`expectations/piece-square-tables/fortress.py`), so it holds before and
/// after fisher-b2e.4. In `FORTRESS` the tables put White ahead, and the
/// draw is no longer the best line. Any score other than 0 is wrong here;
/// cp -200 stands for the material.
#[test]
fn a_search_that_scores_the_second_occurrence_by_material_fails_the_replay() -> TestResult {
    let reported = -200;
    let chosen = CHOSEN_UNDER_THE_TABLES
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
        Score::Centipawns(reported),
        &variation,
    )
    .err()
    .unwrap_or_default();
    assert!(
        error.ends_with(&format!(
            "ends at a draw by rule after 5 plies, so the score is 0, not {reported}"
        )),
        "{error}"
    );
    Ok(())
}

/// D119, and D121 only at the horizon: a second occurrence after the root
/// scores 0 at ply `DEPTH`, the depth searched, and is played through before
/// it.
fn second_occurrence_at_the_horizon<const DEPTH: usize>(game: &[Chess], root: usize) -> bool {
    drawn_by_rule(game)
        || (game.len() == root + 1 + DEPTH && second_occurrence_after_root(game, root))
}

/// A search that asks for the second occurrence only at the horizon, as a
/// search might that checks it where it would evaluate a position.
fn search_at_the_horizon_only(
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: NonZeroU8,
) -> Option<FinishedResult> {
    let policy: DrawPolicy = match depth {
        1 => second_occurrence_at_the_horizon::<1>,
        2 => second_occurrence_at_the_horizon::<2>,
        3 => second_occurrence_at_the_horizon::<3>,
        4 => second_occurrence_at_the_horizon::<4>,
        5 => second_occurrence_at_the_horizon::<5>,
        6 => second_occurrence_at_the_horizon::<6>,
        _ => return None,
    };
    reference_under(policy)(earlier, position, depth, requested)
}

/// A search that scores a second occurrence after the root only at the
/// horizon gives every chosen score, but in the fortress with White to move
/// at depth 6 it plays through the second occurrence at ply 5 and ends at
/// ply 6, on the second occurrence of the position after Black's first
/// reply, at the horizon. The length catches it, and so would the prefixes
/// (shown below). With Black to move at depth 6 it may pass, or break the tie
/// for `a8b8 h1g1 b8a8 g1h1 a8b8 h1g1`, which plays through the second
/// occurrence at ply 5 to the one at ply 6: 6 plies is a length the root
/// allows, so only the prefixes catch it.
#[test]
fn a_search_that_scores_the_second_occurrence_only_at_the_horizon_fails() {
    second_occurrence_only_at_the_horizon_fails(&CHOSEN, FORTRESS_BLACK_TO_MOVE);
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): `expectations/piece-square-tables/fortress.py
/// --evaluation=tables`, with the second occurrence scored only at the
/// horizon, gives the same errors on `CHOSEN_UNDER_THE_TABLES`.
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_search_that_scores_the_second_occurrence_only_at_the_horizon_fails_under_the_tables() {
    second_occurrence_only_at_the_horizon_fails(
        &CHOSEN_UNDER_THE_TABLES,
        FORTRESS_UNDER_THE_TABLES_BLACK_TO_MOVE,
    );
}

fn second_occurrence_only_at_the_horizon_fails(chosen_roots: &[Chosen], black_to_move: &str) {
    let goes_on_after_ply_5 = format!(
        "{black_to_move} at depth 6: after a8b8, 5 plies into the variation, \
         the position scores 0, but the variation goes on"
    );
    assert_errors(
        &errors_of(chosen_roots, &search_at_the_horizon_only),
        &[
            PASSES,
            PASSES,
            &["the fortress, White to move at depth 6: * has a variation of 6 plies, not 5"],
            PASSES,
            PASSES,
            &["", &goes_on_after_ply_5],
            PASSES,
            PASSES,
            PASSES,
            PASSES,
            PASSES,
        ],
    );
}

/// A variation that goes on after a second occurrence after the root fails
/// the prefixes even when its score and its end are right: the position at
/// ply 5 scores 0, so the variation ends there.
///
/// fisher-b2e.3 (2026-12-05) moved it to `FORTRESS_UNDER_THE_TABLES`, where
/// the same line draws at ply 5 under the material count and the tables
/// alike, so it holds before and after fisher-b2e.4.
#[test]
fn a_variation_that_goes_on_after_the_second_occurrence_fails_the_prefixes() -> TestResult {
    let fortress = FORTRESS_UNDER_THE_TABLES;
    let (earlier, root) = game_after(fortress, "-")?;
    let variation: Vec<_> = ["h1g1", "a8b8", "g1h1", "b8a8", "h1g1", "a8b8"]
        .into_iter()
        .scan(root, |position, text| {
            let movement = position
                .legal_moves()
                .into_iter()
                .find(|&legal| move_text(legal) == text)?;
            *position = movement.play();
            Some(movement)
        })
        .collect();
    assert_eq!(variation.len(), 6, "every move of the variation is legal");
    let score = Score::Centipawns(0);
    verify(&earlier, &root, 6, score, &variation)?;
    let error = check_each_prefix(&earlier, &root, 6, score, &variation)
        .err()
        .unwrap_or_default();
    assert_eq!(
        error,
        format!(
            "{fortress} at depth 6: after h1g1, 5 plies into the variation, \
             the position scores 0, but the variation goes on"
        )
    );
    Ok(())
}

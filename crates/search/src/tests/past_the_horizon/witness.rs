#![cfg(test)]
//! The reference's own witnesses. Nothing here runs the exported search.
//!
//! - python-chess's reference, which shares no code with it, gives every
//!   root move's score, the node count and the deepest ply of
//!   `expectations/past-the-horizon/root-scores.tsv`.
//! - Remembering the positions past the horizon changes no result.
//! - With the horizon scored by material, the walk gives every score, root
//!   move, node count and variation of the forms that stop at the horizon:
//!   the rules inside the depth are theirs.
//! - The form with cutoffs past the horizon, and the form with cutoffs
//!   inside the depth too, give the same score to every root move
//!   (`cutoffs_inside.rs` pins the second on the corpora).
//! - With the tables of D128, nothing is probed past the horizon.
//!
//! The witnesses against python-chess keep D119 alone, as python-chess's
//! reference scores it. The forms that judge the search on main add the
//! second occurrence after the root (D121): with no table, the table form
//! with D121 is the form with D121, and at the fortress of
//! `draws::second_occurrence` at depth 5 D121 changes the score.

use std::{collections::HashMap, error::Error};

use rules::Position;
use shakmaty::Chess;

use super::{Draws, reference};
use crate::tests::{
    comparison::{EXAMPLES, move_text, score_value, visit_comparison_corpus},
    draws::{data_lines, game_after, second_occurrence::CHOSEN, uci_score},
    plain_minimax::{
        Horizon, PastTheHorizon, Rules, chess_position, past_the_horizon_after,
        past_the_horizon_answer, past_the_horizon_remembering_nothing,
        past_the_horizon_with_tables, plain_minimax_after, plain_minimax_second_occurrence,
        plain_minimax_with_tables, scored_variations_after,
    },
    principal_variation,
    table_rules::{COMMITTED, EMPTY, probes_inside, tables},
};

type TestResult = Result<(), Box<dyn Error>>;

const ROOT_SCORES: &str =
    include_str!("../../../../../expectations/past-the-horizon/root-scores.tsv");

/// The position and depth of every line of `root-scores.tsv` at a depth of
/// at most `most`: the lines of the default tests, which the mutation job
/// runs once per mutant.
pub(super) fn staged_roots_to(most: u8) -> Result<Vec<(Position, u8)>, Box<dyn Error>> {
    Ok(staged_roots()?
        .into_iter()
        .filter(|&(_, depth)| depth <= most)
        .collect())
}

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn every_form_of_the_reference_agrees_on_every_line_of_root_scores() -> TestResult {
    assert_eq!(python_chess_lines_to(u8::MAX)?, 42);
    let roots = staged_roots()?;
    remembering_changes_nothing_on(&roots);
    with_cutoffs_past_the_horizon_every_root_move_scores_the_same_on(&roots)?;
    with_no_table_the_tables_form_is_the_form_with_the_draws_on(&roots);
    for (position, depth) in roots {
        super::cutoffs_inside::pin(
            Horizon::LookPast,
            Horizon::LookPastWithCutoffsInside,
            Draws::ByRule,
            &[],
            &position,
            depth,
        )?;
    }
    Ok(())
}

/// The position and depth of every line of `root-scores.tsv`.
fn staged_roots() -> Result<Vec<(Position, u8)>, Box<dyn Error>> {
    data_lines(ROOT_SCORES)
        .map(|fields| match fields.as_slice() {
            [_, fen, depth, ..] => Ok((Position::from_fen(fen)?, depth.parse()?)),
            _ => Err("root-scores.tsv: a short line".into()),
        })
        .collect()
}

#[test]
fn the_reference_gives_every_score_node_count_and_deepest_ply_of_python_chess() -> TestResult {
    // The lines of depth 3 run once in release, in
    // `every_form_of_the_reference_agrees_on_every_line_of_root_scores`.
    assert_eq!(python_chess_lines_to(2)?, 33);
    Ok(())
}

/// The lines of `root-scores.tsv` at a depth of at most `most`, each checked
/// against the reference: the root's score, the node count, the deepest ply
/// and every root move's score. How many lines that was.
fn python_chess_lines_to(most: u8) -> Result<usize, Box<dyn Error>> {
    let mut lines = 0;
    for fields in data_lines(ROOT_SCORES) {
        let [name, fen, depth, score, nodes, deepest, moves @ ..] = fields.as_slice() else {
            return Err("root-scores.tsv: a short line".into());
        };
        // A root with no legal move leaves an empty field.
        let moves: Vec<_> = moves.iter().filter(|text| !text.is_empty()).collect();
        let depth: u8 = depth.parse()?;
        if depth > most {
            continue;
        }
        let case = format!("{name}, {fen} at depth {depth}");
        let answer = past_the_horizon_after(&[], &Position::from_fen(fen)?, depth);
        // A root with no legal move has no root move: this tells checkmate
        // from stalemate.
        assert_eq!(uci_score(answer.minimax.score), *score, "score of {case}");
        assert_eq!(
            answer.minimax.nodes,
            nodes.parse::<u64>()?,
            "nodes of {case}"
        );
        assert_eq!(
            answer.selective_depth,
            deepest.parse::<u8>()?,
            "deepest ply of {case}"
        );
        let scores: HashMap<String, String> = answer
            .minimax
            .root_moves
            .iter()
            .map(|&(movement, score)| (move_text(movement), uci_score(score)))
            .collect();
        assert_eq!(scores.len(), moves.len(), "root moves of {case}");
        for staged in moves {
            let (movement, score) = staged
                .split_once(' ')
                .ok_or("root-scores.tsv: a root move without a score")?;
            assert_eq!(
                scores.get(movement).map(String::as_str),
                Some(score),
                "{movement} in {case}"
            );
        }
        lines += 1;
    }
    Ok(lines)
}

/// The score, root moves, node count, variations and selective depth.
fn same(left: &PastTheHorizon, right: &PastTheHorizon, case: &str) {
    assert!(left.minimax.score == right.minimax.score, "score of {case}");
    assert!(
        left.minimax.root_moves == right.minimax.root_moves,
        "root moves of {case}"
    );
    assert_eq!(left.minimax.nodes, right.minimax.nodes, "nodes of {case}");
    assert_eq!(left.variations, right.variations, "variations of {case}");
    assert_eq!(
        left.selective_depth, right.selective_depth,
        "selective depth of {case}"
    );
}

#[test]
fn remembering_changes_nothing() -> TestResult {
    remembering_changes_nothing_on(&staged_roots_to(1)?);
    Ok(())
}

fn remembering_changes_nothing_on(roots: &[(Position, u8)]) {
    for &(position, depth) in roots {
        same(
            &past_the_horizon_after(&[], &position, depth),
            &past_the_horizon_remembering_nothing(&[], &position, depth),
            &format!("{} at depth {depth}", position.to_fen()),
        );
    }
}

/// The walk with the horizon scored by material gives the score, root moves
/// and node count of `plain_minimax_after`.
fn the_form_before(position: &Position, depth: u8) {
    let case = format!("{} at depth {depth}", position.to_fen());
    let walk = past_the_horizon_answer(Rules::ByRule, Horizon::Material, &[], position, depth);
    let before = plain_minimax_after(&[], position, depth);
    assert!(walk.minimax.score == before.score, "score of {case}");
    assert!(
        walk.minimax.root_moves == before.root_moves,
        "root moves of {case}"
    );
    assert_eq!(walk.minimax.nodes, before.nodes, "nodes of {case}");
}

#[test]
fn scored_by_material_at_the_horizon_the_walk_is_the_form_before() -> TestResult {
    // Perft position 3 and the examples of the comparison corpus.
    for fen in EXAMPLES
        .into_iter()
        .chain(["8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"])
    {
        let position = Position::from_fen(fen)?;
        for depth in 1..=3 {
            the_form_before(&position, depth);
        }
    }
    Ok(())
}

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn scored_by_material_at_the_horizon_the_walk_is_the_form_before_on_the_corpus() -> TestResult {
    visit_comparison_corpus(|position, depth| {
        the_form_before(position, depth);
        Ok(())
    })
}

#[test]
fn scored_by_material_at_the_horizon_the_walk_gives_the_variations_before() -> TestResult {
    for fen in EXAMPLES {
        let position = Position::from_fen(fen)?;
        for depth in 1..=3 {
            let walk =
                past_the_horizon_answer(Rules::ByRule, Horizon::Material, &[], &position, depth);
            let mut before = scored_variations_after(&[], &position, depth, usize::MAX);
            before.sort_by_key(|(_, moves)| {
                let first = moves.first().copied();
                walk.minimax
                    .root_moves
                    .iter()
                    .position(|&(movement, _)| Some(movement) == first)
            });
            let walked: Vec<_> = walk
                .minimax
                .root_moves
                .iter()
                .map(|&(_, score)| score)
                .zip(walk.variations.iter().cloned())
                .collect();
            assert!(walked == before, "{fen} at depth {depth}");
        }
    }
    Ok(())
}

#[test]
fn scored_by_material_at_the_horizon_the_walk_is_the_form_before_with_the_second_occurrence()
-> TestResult {
    for chosen in &CHOSEN {
        let (earlier, root) = game_after(chosen.fen, chosen.moves)?;
        let walk = past_the_horizon_answer(
            Rules::SecondOccurrenceAfter(earlier.len()),
            Horizon::Material,
            &earlier,
            &root,
            chosen.depth,
        );
        let before = plain_minimax_second_occurrence(&earlier, &root, chosen.depth);
        assert!(walk.minimax.score == before.score, "{}", chosen.name);
        assert!(
            walk.minimax.root_moves == before.root_moves,
            "{}",
            chosen.name
        );
        assert_eq!(walk.minimax.nodes, before.nodes, "{}", chosen.name);
    }
    Ok(())
}

/// Roots outside the tables whose root moves enter positions the committed
/// 3 and 4 piece tables hold (`expectations/syzygy/search/`).
pub(super) const TABLE_ROOTS: [&str; 2] = [
    "8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1",
    "8/8/P1R5/2k4P/7K/8/8/8 b - - 0 1",
];

#[test]
fn scored_by_material_at_the_horizon_the_walk_is_the_form_before_with_the_tables() -> TestResult {
    for fen in TABLE_ROOTS {
        let position = Position::from_fen(fen)?;
        for depth in 1..=3 {
            let walk = past_the_horizon_answer(
                Rules::Tables(COMMITTED),
                Horizon::Material,
                &[],
                &position,
                depth,
            );
            let before = plain_minimax_with_tables(COMMITTED, &[], &position, depth);
            assert!(walk.minimax.score == before.score, "{fen} at depth {depth}");
            assert!(
                walk.minimax.root_moves == before.root_moves,
                "{fen} at depth {depth}"
            );
            assert_eq!(walk.minimax.nodes, before.nodes, "{fen} at depth {depth}");
        }
    }
    Ok(())
}

#[test]
fn with_cutoffs_past_the_horizon_every_root_move_scores_the_same() -> TestResult {
    with_cutoffs_past_the_horizon_every_root_move_scores_the_same_on(&staged_roots_to(1)?)
}

fn with_cutoffs_past_the_horizon_every_root_move_scores_the_same_on(
    roots: &[(Position, u8)],
) -> TestResult {
    for &(position, depth) in roots {
        let case = format!("{} at depth {depth}", position.to_fen());
        let with_cutoffs = past_the_horizon_answer(
            Rules::ByRule,
            Horizon::LookPastWithCutoffs,
            &[],
            &position,
            depth,
        );
        let without = past_the_horizon_after(&[], &position, depth);
        assert!(
            with_cutoffs.minimax.root_moves == without.minimax.root_moves,
            "root moves of {case}"
        );
        assert!(
            with_cutoffs.minimax.score == without.minimax.score,
            "score of {case}"
        );
        assert!(
            with_cutoffs.minimax.nodes <= without.minimax.nodes,
            "nodes of {case}"
        );
        // Each variation still supports its score.
        for (&(_, score), variation) in with_cutoffs
            .minimax
            .root_moves
            .iter()
            .zip(&with_cutoffs.variations)
        {
            principal_variation::verify_past_the_horizon(
                &[],
                &chess_position(&position),
                depth,
                score_value(score),
                variation.iter().copied().map(move_text),
            )?;
        }
    }
    Ok(())
}

#[test]
fn with_no_table_the_tables_form_is_the_form_with_the_draws() -> TestResult {
    with_no_table_the_tables_form_is_the_form_with_the_draws_on(&staged_roots_to(1)?);
    Ok(())
}

fn with_no_table_the_tables_form_is_the_form_with_the_draws_on(roots: &[(Position, u8)]) {
    for &(position, depth) in roots {
        let case = format!("{} at depth {depth}", position.to_fen());
        same(
            &past_the_horizon_with_tables(EMPTY, &[], &position, depth),
            &reference(Draws::ByRule, Horizon::LookPast, &[], &position, depth),
            &case,
        );
        same(
            &past_the_horizon_answer(
                Rules::TablesSecondOccurrenceAfter(EMPTY, 0),
                Horizon::LookPast,
                &[],
                &position,
                depth,
            ),
            &reference(
                Draws::SecondOccurrence,
                Horizon::LookPast,
                &[],
                &position,
                depth,
            ),
            &format!("{case}, with the second occurrence"),
        );
    }
}

/// The table forms with the second occurrence apply it: at the fortress of
/// `draws::second_occurrence`, White to move, at depth 5 every root move
/// repeats its position at ply 5 and scores 0 under D121, where D119 alone
/// gives -200 (`CHOSEN`, worked out by hand). The table forms that lack D121
/// give -200, so the check sees a table form that drops it.
#[test]
fn the_table_forms_with_the_second_occurrence_score_the_fortress_draw() -> TestResult {
    table_forms_with_the_second_occurrence_score_the_draw(
        "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1",
        "cp -200",
    )
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05), at `FORTRESS_UNDER_THE_TABLES`: D121 gives 0 at depth 5, and
/// D119 alone cp -19, h1g2's score
/// (`expectations/piece-square-tables/fortress.py --evaluation=tables`).
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_table_forms_with_the_second_occurrence_score_the_fortress_draw_under_the_tables()
-> TestResult {
    table_forms_with_the_second_occurrence_score_the_draw(
        crate::tests::draws::second_occurrence::FORTRESS_UNDER_THE_TABLES,
        "cp -19",
    )
}

fn table_forms_with_the_second_occurrence_score_the_draw(
    fen: &str,
    by_rule_alone: &str,
) -> TestResult {
    let fortress = Position::from_fen(fen)?;
    let score = |rules| {
        uci_score(
            past_the_horizon_answer(rules, Horizon::LookPast, &[], &fortress, 5)
                .minimax
                .score,
        )
    };
    assert_eq!(score(Rules::TablesSecondOccurrenceAfter(EMPTY, 0)), "cp 0");
    assert_eq!(
        score(Rules::WdlTablesSecondOccurrenceAfter(EMPTY, 0)),
        "cp 0"
    );
    assert_eq!(score(Rules::Tables(EMPTY)), by_rule_alone);
    Ok(())
}

#[test]
fn with_the_tables_every_variation_replays_and_nothing_is_probed_past_the_horizon() -> TestResult {
    let committed = tables(COMMITTED);
    for fen in TABLE_ROOTS {
        let position = Position::from_fen(fen)?;
        let root = chess_position(&position);
        let probing = probes_inside(&committed, std::slice::from_ref(&root));
        for depth in 1..=3 {
            let answer = past_the_horizon_with_tables(COMMITTED, &[], &position, depth);
            for (&(_, score), variation) in answer.minimax.root_moves.iter().zip(&answer.variations)
            {
                principal_variation::verify_past_the_horizon_drawn_by(
                    crate::tests::draw_rules::drawn_by_rule,
                    |chess: &Chess, ply| probing.then(|| committed.score_at(chess, ply)).flatten(),
                    &[],
                    &root,
                    depth,
                    score_value(score),
                    variation.iter().copied().map(move_text),
                )?;
            }
        }
    }
    Ok(())
}

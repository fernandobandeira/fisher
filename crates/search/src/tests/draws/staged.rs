#![cfg(test)]
//! Staged for fisher-01c.4: the search that `search` exports, given the
//! earlier positions, against plain minimax with the draws by rule, with a
//! table of no entries (fisher-r6y D117, D118, D119).
//!
//! The staged past-the-horizon root scores check the real search with its
//! earlier positions. The original reference comparisons remain witnesses
//! for the deliberate draw faults exercised here.

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use shakmaty::{Chess, Position as _};

use super::{StagedDepth, game_after, staged_depths, staged_depths_past_the_horizon, uci_score};
use crate::{
    FinishedResult, Score, SearchResult,
    tests::{
        comparison::{assert_score_and_best_move, move_text, score_value, seen_from_root},
        draw_rules::drawn_by_rule,
        past_the_horizon::{Draws, compare, exported},
        plain_minimax::{
            DrawRule, Horizon, chess_position, plain_minimax_after, scored_variations_after,
            scored_variations_under,
        },
        principal_variation,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

/// A search as the comparisons call it: the earlier positions, the root, the
/// depth and the number of variations requested.
type Search = dyn Fn(&[Position], &Position, u8, NonZeroU8) -> Option<FinishedResult>;

/// The earlier positions and a position, as shakmaty holds them.
struct Game {
    earlier: Vec<Chess>,
    root: Chess,
}

impl Game {
    fn of(earlier: &[Position], position: &Position) -> Self {
        Self {
            earlier: earlier.iter().map(chess_position).collect(),
            root: chess_position(position),
        }
    }

    /// Replays a variation under D5, with the draws by rule.
    fn verify(&self, depth: u8, score: Score, variation: &[Move]) -> Result<(), String> {
        principal_variation::verify_after(
            &self.earlier,
            &self.root,
            depth,
            score_value(score),
            variation.iter().copied().map(move_text),
        )
    }
}

/// Plays the variation one move at a time. After each move, the position
/// reached is scored as the reference scores it inside the tree: 0 at a draw
/// by rule, and otherwise by plain minimax with the draws over what is left of
/// the depth, given every position before it. Seen from the root, the score
/// must equal the reported one.
pub(in crate::tests) fn check_each_prefix(
    earlier: &[Position],
    root: &Position,
    depth: u8,
    score: Score,
    variation: &[Move],
) -> Result<(), String> {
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
        let reached = if drawn_by_rule(&game) {
            Score::Centipawns(0)
        } else {
            plain_minimax_after(&before, &position, remaining).score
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

/// The score, the chosen root move, the bounds on the node count, the
/// principal variation under D5, and the score of every prefix of it.
fn compare_with_one_variation(
    search: &Search,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> TestResult {
    let case = format!(
        "{} after {} earlier positions at depth {depth}",
        position.to_fen(),
        earlier.len()
    );
    let expected = plain_minimax_after(earlier, position, depth);
    let result = SearchResult::from(
        search(earlier, position, depth, NonZeroU8::MIN)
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
    Game::of(earlier, position).verify(depth, result.score, &result.principal_variation)?;
    check_each_prefix(
        earlier,
        position,
        depth,
        result.score,
        &result.principal_variation,
    )?;
    Ok(())
}

/// Every root move of one staged depth: its score as `root-scores.tsv` and
/// the reference give it, its principal variation where only one reaches
/// the score, and the replay of every variation.
fn compare_staged_depth(search: &Search, staged: &StagedDepth<'_>) -> TestResult {
    let (earlier, root) = game_after(staged.fen, staged.moves)?;
    let case = format!("{} at depth {}", staged.session, staged.depth);
    let count = u8::try_from(staged.root_moves.len())?;
    let requested = NonZeroU8::new(count).ok_or("no root move")?;
    let result = search(&earlier, &root, staged.depth, requested)
        .ok_or_else(|| format!("search did not finish for {case}"))?;
    assert_eq!(
        result.variations.len(),
        staged.root_moves.len(),
        "variations of {case}"
    );
    check_best_first(&case, &result)?;
    let best = staged.root_moves.first().map(|&(_, score, _)| score);
    assert_eq!(
        Some(uci_score(result.score)),
        best.map(str::to_owned),
        "score of {case}"
    );
    let game = Game::of(&earlier, &root);
    for &(root_move, score, variation) in &staged.root_moves {
        let (actual, moves) = result
            .variations
            .iter()
            .find(|(_, moves)| {
                moves.first().map(|&first| move_text(first)).as_deref() == Some(root_move)
            })
            .ok_or_else(|| format!("{case}: no variation starts with {root_move}"))?;
        assert_eq!(uci_score(*actual), score, "score of {root_move} in {case}");
        let texts: Vec<_> = moves.iter().copied().map(move_text).collect();
        if variation != "{pv}" {
            assert_eq!(
                texts.join(" "),
                variation,
                "variation of {root_move} in {case}"
            );
        }
        game.verify(staged.depth, *actual, moves)?;
        check_each_prefix(&earlier, &root, staged.depth, *actual, moves)?;
    }
    compare_with_one_variation(search, &earlier, &root, staged.depth)
}

/// The variations are best first, with equal scores in any order, and the
/// result's score is the first variation's. Finding each variation by its
/// root move does not see the order.
fn check_best_first(case: &str, result: &FinishedResult) -> Result<(), String> {
    let first_move = |moves: &[Move]| moves.first().map_or_else(String::new, |&m| move_text(m));
    for pair in result.variations.windows(2) {
        if let [(above, above_moves), (below, below_moves)] = pair
            && score_value(*above) < score_value(*below)
        {
            return Err(format!(
                "{case}: {} at {} comes before {} at {}",
                first_move(above_moves),
                uci_score(*above),
                first_move(below_moves),
                uci_score(*below)
            ));
        }
    }
    match result.variations.first() {
        Some(&(first, _)) if first != result.score => Err(format!(
            "{case}: the score is {}, but the first variation scores {}",
            uci_score(result.score),
            uci_score(first)
        )),
        _ => Ok(()),
    }
}

/// A root, given by a FEN and the moves of the position command, whose root
/// moves reach a draw by rule, and the scores D119 gives them at one depth.
pub(in crate::tests) struct Root {
    pub(in crate::tests) name: &'static str,
    pub(in crate::tests) fen: &'static str,
    /// The moves from `fen` to the root, `-` for none.
    pub(in crate::tests) moves: &'static str,
    pub(in crate::tests) depth: u8,
    /// The only root move that reaches the root's score, and that score.
    best: (&'static str, &'static str),
    /// Other root moves and their scores.
    named: &'static [(&'static str, &'static str)],
    /// The score of every root move not named, or `None` for the score the
    /// reference gives it.
    rest: Option<&'static str>,
}

/// The roots that D119's exceptions reach. Each score was worked out by hand
/// from the laws; the reference agrees (`the_reference_passes_the_checks_of_the_roots`).
pub(in crate::tests) const ROOTS: [Root; 6] = [
    // Ra8 is checkmate on the hundredth ply. The checkmate stands (articles
    // 5.1.1 and 9.3): mate in 1 move. Every other move reaches a halfmove
    // clock of 100 without checkmate: 0.
    Root {
        name: "checkmate on the hundredth ply",
        fen: "6k1/8/6K1/8/8/8/8/R7 w - - 99 71",
        moves: "-",
        depth: 2,
        best: ("a1a8", "mate 1"),
        named: &[],
        rest: Some("cp 0"),
    },
    // The same checkmate at the horizon. It is not a draw (Stockfish 19's
    // `Position::is_draw` asks for a legal move first, revision `edb0d9d`),
    // and the horizon scores it by material: the rook, 500.
    Root {
        name: "checkmate on the hundredth ply at the horizon",
        fen: "6k1/8/6K1/8/8/8/8/R7 w - - 99 71",
        moves: "-",
        depth: 1,
        best: ("a1a8", "cp 500"),
        named: &[],
        rest: Some("cp 0"),
    },
    // The root's halfmove clock is 100, so the root could be claimed, but
    // the root is never scored as a draw. Rxc2 resets the clock and wins
    // the rook: queen and rook against nothing, 1400. Every other move
    // reaches a clock of 101: 0.
    Root {
        name: "a halfmove clock of 100 at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 100 80",
        moves: "-",
        depth: 1,
        best: ("c1c2", "cp 1400"),
        named: &[],
        rest: Some("cp 0"),
    },
    Root {
        name: "a halfmove clock of 100 at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 100 80",
        moves: "-",
        depth: 2,
        best: ("c1c2", "cp 1400"),
        named: &[],
        rest: Some("cp 0"),
    },
    // The root is the third occurrence of the position after the moves, so
    // it could be claimed, but it is never scored as a draw. Rxc2 wins the
    // rook, 1400. Kd1 reaches the third occurrence of the position after
    // Kd1: 0. The other root moves reach new positions and score as plain
    // minimax does.
    Root {
        name: "a third occurrence at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 0 72",
        moves: "e1d1 e5f5 d1e1 f5e5 e1d1 e5f5 d1e1 f5e5",
        depth: 1,
        best: ("c1c2", "cp 1400"),
        named: &[("e1d1", "cp 0")],
        rest: None,
    },
    Root {
        name: "a third occurrence at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 0 72",
        moves: "e1d1 e5f5 d1e1 f5e5 e1d1 e5f5 d1e1 f5e5",
        depth: 2,
        best: ("c1c2", "cp 1400"),
        named: &[("e1d1", "cp 0")],
        rest: None,
    },
];

/// `ROOTS` under `PeSTO`'s tables (fisher-b2e.3): the same roots and moves,
/// the checkmates and draws by rule as they were, and the evaluation where
/// the material count scored. At the horizon Ra8 ends at 585 for White
/// (expectations/piece-square-tables/pesto.py); Rxc2 scores cp 1385 to depth
/// 1 and cp 1375 to depth 2 (c1c2 e5f4), from the clock of 100 and from the
/// third occurrence alike (expectations/searchmoves/reference.py
/// `--evaluation=tables`, at the horizon, as `reference_under`).
const ROOTS_UNDER_THE_TABLES: [Root; 6] = [
    Root {
        name: "checkmate on the hundredth ply",
        fen: "6k1/8/6K1/8/8/8/8/R7 w - - 99 71",
        moves: "-",
        depth: 2,
        best: ("a1a8", "mate 1"),
        named: &[],
        rest: Some("cp 0"),
    },
    Root {
        name: "checkmate on the hundredth ply at the horizon",
        fen: "6k1/8/6K1/8/8/8/8/R7 w - - 99 71",
        moves: "-",
        depth: 1,
        best: ("a1a8", "cp 585"),
        named: &[],
        rest: Some("cp 0"),
    },
    Root {
        name: "a halfmove clock of 100 at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 100 80",
        moves: "-",
        depth: 1,
        best: ("c1c2", "cp 1385"),
        named: &[],
        rest: Some("cp 0"),
    },
    Root {
        name: "a halfmove clock of 100 at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 100 80",
        moves: "-",
        depth: 2,
        best: ("c1c2", "cp 1375"),
        named: &[],
        rest: Some("cp 0"),
    },
    Root {
        name: "a third occurrence at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 0 72",
        moves: "e1d1 e5f5 d1e1 f5e5 e1d1 e5f5 d1e1 f5e5",
        depth: 1,
        best: ("c1c2", "cp 1385"),
        named: &[("e1d1", "cp 0")],
        rest: None,
    },
    Root {
        name: "a third occurrence at the root",
        fen: "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 0 72",
        moves: "e1d1 e5f5 d1e1 f5e5 e1d1 e5f5 d1e1 f5e5",
        depth: 2,
        best: ("c1c2", "cp 1375"),
        named: &[("e1d1", "cp 0")],
        rest: None,
    },
];

/// Every root move of `root`, requested all at once: one variation for each
/// root move, best first, the root's score and best move, each root move's
/// score, and the replay and prefixes of every variation.
fn compare_root(search: &Search, root: &Root) -> Result<(), String> {
    let case = format!("{} at depth {}", root.name, root.depth);
    let (earlier, position) =
        game_after(root.fen, root.moves).map_err(|error| format!("{case}: {error}"))?;
    let root_moves = position.legal_moves();
    let requested = u8::try_from(root_moves.len())
        .ok()
        .and_then(NonZeroU8::new)
        .ok_or_else(|| format!("{case}: {} root moves", root_moves.len()))?;
    let result = search(&earlier, &position, root.depth, requested)
        .ok_or_else(|| format!("search did not finish for {case}"))?;
    if result.variations.len() != root_moves.len() {
        return Err(format!(
            "{case}: {} variations, not one for each of the {} root moves",
            result.variations.len(),
            root_moves.len()
        ));
    }
    check_best_first(&case, &result)?;
    let (best_move, best_score) = root.best;
    if uci_score(result.score) != best_score {
        return Err(format!(
            "{case}: the score is {}, not {best_score}",
            uci_score(result.score)
        ));
    }
    let first = result
        .variations
        .first()
        .and_then(|(_, moves)| moves.first());
    if first.copied().map(move_text).as_deref() != Some(best_move) {
        return Err(format!(
            "{case}: the first variation starts with {:?}, not {best_move}",
            first.copied().map(move_text)
        ));
    }
    let reference = scored_variations_after(&earlier, &position, root.depth, usize::MAX);
    let game = Game::of(&earlier, &position);
    for root_move in root_moves {
        let text = move_text(root_move);
        let starting = |variations: &[(Score, Vec<Move>)]| {
            variations
                .iter()
                .filter(|(_, moves)| moves.first() == Some(&root_move))
                .map(|&(score, _)| score)
                .collect::<Vec<_>>()
        };
        let [actual] = starting(&result.variations)[..] else {
            return Err(format!(
                "{case}: {} variations start with {text}",
                starting(&result.variations).len()
            ));
        };
        let expected = if text == best_move {
            best_score.to_owned()
        } else if let Some(&(_, score)) = root.named.iter().find(|&&(named, _)| named == text) {
            score.to_owned()
        } else if let Some(score) = root.rest {
            score.to_owned()
        } else {
            starting(&reference)
                .first()
                .copied()
                .map(uci_score)
                .unwrap_or_default()
        };
        if uci_score(actual) != expected {
            return Err(format!(
                "{case}: {text} scores {}, not {expected}",
                uci_score(actual)
            ));
        }
    }
    for (score, moves) in &result.variations {
        game.verify(root.depth, *score, moves)?;
        check_each_prefix(&earlier, &position, root.depth, *score, moves)?;
    }
    Ok(())
}

/// Plain minimax with the draws decided by `rule`, standing in for the
/// search: its variations best first, and the node count of the reference.
fn reference_under(
    rule: DrawRule,
) -> impl Fn(&[Position], &Position, u8, NonZeroU8) -> Option<FinishedResult> + Copy {
    move |earlier, position, depth, requested| {
        let variations =
            scored_variations_under(rule, earlier, position, depth, usize::from(requested.get()));
        let expected = plain_minimax_after(earlier, position, depth);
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

/// Whether the root is itself a draw by rule, as a search that scores the
/// root as a draw would ask.
fn root_drawn(earlier: &[Position], position: &Position) -> bool {
    let game: Vec<Chess> = earlier
        .iter()
        .chain([position])
        .map(chess_position)
        .collect();
    drawn_by_rule(&game)
}

/// `compare_staged_depth` once the search looks past the horizon: every
/// finished depth of `draws-root-scores.tsv` with its earlier positions,
/// each root move's score and literal variation as staged there, the
/// variations best first, and `past_the_horizon::compare`: the score, the
/// chosen root move, the node bound, the replay past the horizon and the
/// prefixes of every variation, against the reference under `horizon`.
fn compare_staged_depth_past_the_horizon(staged: &StagedDepth<'_>, horizon: Horizon) -> TestResult {
    let (earlier, root) = game_after(staged.fen, staged.moves)?;
    let case = format!("{} at depth {}", staged.session, staged.depth);
    let count = u8::try_from(staged.root_moves.len())?;
    let requested = NonZeroU8::new(count).ok_or("no root move")?;
    let result = exported(&earlier, &root, staged.depth, requested)
        .ok_or_else(|| format!("search did not finish for {case}"))?;
    assert_eq!(
        result.variations.len(),
        staged.root_moves.len(),
        "variations of {case}"
    );
    check_best_first(&case, &result)?;
    for &(root_move, score, variation) in &staged.root_moves {
        let (actual, moves) = result
            .variations
            .iter()
            .find(|(_, moves)| {
                moves.first().map(|&first| move_text(first)).as_deref() == Some(root_move)
            })
            .ok_or_else(|| format!("{case}: no variation starts with {root_move}"))?;
        assert_eq!(uci_score(*actual), score, "score of {root_move} in {case}");
        if variation != "{pv}" {
            let texts: Vec<_> = moves.iter().copied().map(move_text).collect();
            assert_eq!(
                texts.join(" "),
                variation,
                "variation of {root_move} in {case}"
            );
        }
    }
    // The search on main scores the second occurrence after the root (D121)
    // as well; it changes no row of `draws-root-scores.tsv`
    // (`the_staged_root_scores_hold_with_the_second_occurrence`).
    compare(
        &exported,
        Draws::SecondOccurrence,
        horizon,
        &earlier,
        &root,
        staged.depth,
    )?;
    Ok(())
}

/// The finished depths with small roots, judged by the reference without
/// cutoffs, node bound included.
#[test]
fn the_staged_root_scores_past_the_horizon_with_earlier_positions() -> TestResult {
    let mut depths = 0;
    for staged in staged_depths_past_the_horizon(false)? {
        compare_staged_depth_past_the_horizon(&staged, Horizon::LookPast)?;
        depths += 1;
    }
    assert_eq!(depths, 5, "finished depths of the small roots");
    Ok(())
}

/// The two openings, judged by the third form (D153); the replay of every
/// variation's prefixes at depth 4 asks it many times, so it runs in
/// release.
#[test]
#[ignore = "run in release mode by the weekly published suite"]
fn the_staged_root_scores_of_the_openings_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    let mut depths = 0;
    for staged in staged_depths_past_the_horizon(true)? {
        compare_staged_depth_past_the_horizon(&staged, Horizon::LookPastWithCutoffsInside)?;
        depths += 1;
    }
    assert_eq!(depths, 8, "finished depths of the openings");
    Ok(())
}

#[test]
fn the_reference_passes_the_checks_of_the_roots() -> TestResult {
    reference_passes_the_checks_of(&ROOTS)
}

/// The check above at `ROOTS_UNDER_THE_TABLES`.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_reference_passes_the_checks_of_the_roots_under_the_tables() -> TestResult {
    reference_passes_the_checks_of(&ROOTS_UNDER_THE_TABLES)
}

fn reference_passes_the_checks_of(roots: &[Root]) -> TestResult {
    let reference = reference_under(drawn_by_rule);
    for root in roots {
        compare_root(&reference, root)?;
        let (earlier, position) = game_after(root.fen, root.moves)?;
        compare_with_one_variation(&reference, &earlier, &position, root.depth)?;
    }
    Ok(())
}

/// The first error of `compare_root` for each root, or an empty string
/// where it passes.
fn errors_of_roots(search: &Search, roots: &[Root]) -> Vec<String> {
    roots
        .iter()
        .map(|root| compare_root(search, root).err().unwrap_or_default())
        .collect()
}

/// A search that scores a halfmove clock of 100 as a draw before it looks
/// for checkmate fails at Ra8, on the hundredth ply and at the horizon.
#[test]
fn a_search_that_draws_at_a_clock_of_100_before_checkmate_fails() {
    clock_of_100_before_checkmate(&ROOTS, "cp 500");
}

/// The check above at `ROOTS_UNDER_THE_TABLES`, where Ra8 at the horizon
/// scores cp 585.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_search_that_draws_at_a_clock_of_100_before_checkmate_fails_under_the_tables() {
    clock_of_100_before_checkmate(&ROOTS_UNDER_THE_TABLES, "cp 585");
}

fn clock_of_100_before_checkmate(roots: &[Root], at_the_horizon: &str) {
    let clock_first: DrawRule = |game| {
        drawn_by_rule(game)
            || game
                .last()
                .is_some_and(|position| position.halfmoves() >= 100)
    };
    let errors = errors_of_roots(&reference_under(clock_first), roots);
    assert_eq!(
        errors,
        [
            "checkmate on the hundredth ply at depth 2: the score is cp 0, not mate 1".to_owned(),
            format!(
                "checkmate on the hundredth ply at the horizon at depth 1: the score is cp 0, \
                 not {at_the_horizon}"
            ),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]
    );
}

/// A search that scores a root it could claim as a draw fails at every such
/// root, whether it scores every root move 0 or reports none.
#[test]
fn a_search_that_scores_the_root_as_a_draw_fails() {
    root_scored_as_a_draw(&ROOTS, ["cp 1400", "cp 1400"]);
}

/// The check above at `ROOTS_UNDER_THE_TABLES`, where Rxc2 scores cp 1385
/// to depth 1 and cp 1375 to depth 2.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_search_that_scores_the_root_as_a_draw_fails_under_the_tables() {
    root_scored_as_a_draw(&ROOTS_UNDER_THE_TABLES, ["cp 1385", "cp 1375"]);
}

fn root_scored_as_a_draw(roots: &[Root], [at_one, at_two]: [&str; 2]) {
    let reference = reference_under(drawn_by_rule);
    let every_root_move_0 = move |earlier: &[Position], position: &Position, depth, requested| {
        let mut result = reference(earlier, position, depth, requested)?;
        if root_drawn(earlier, position) {
            result.score = Score::Centipawns(0);
            for (score, _) in &mut result.variations {
                *score = Score::Centipawns(0);
            }
        }
        Some(result)
    };
    let no_root_move = move |earlier: &[Position], position: &Position, depth, requested| {
        let mut result = reference(earlier, position, depth, requested)?;
        if root_drawn(earlier, position) {
            result.score = Score::Centipawns(0);
            result.variations.clear();
        }
        Some(result)
    };
    let errors = errors_of_roots(&every_root_move_0, roots);
    assert_eq!(
        errors,
        [
            String::new(),
            String::new(),
            format!(
                "a halfmove clock of 100 at the root at depth 1: the score is cp 0, not {at_one}"
            ),
            format!(
                "a halfmove clock of 100 at the root at depth 2: the score is cp 0, not {at_two}"
            ),
            format!("a third occurrence at the root at depth 1: the score is cp 0, not {at_one}"),
            format!("a third occurrence at the root at depth 2: the score is cp 0, not {at_two}"),
        ]
    );
    let none = ": 0 variations, not one for each of the 22 root moves";
    assert_eq!(
        errors_of_roots(&no_root_move, roots),
        [
            String::new(),
            String::new(),
            format!("a halfmove clock of 100 at the root at depth 1{none}"),
            format!("a halfmove clock of 100 at the root at depth 2{none}"),
            format!("a third occurrence at the root at depth 1{none}"),
            format!("a third occurrence at the root at depth 2{none}"),
        ]
    );
}

/// In opening 4, a search that puts a2b1 (`cp 0`) first and keeps the best
/// score fails the order of the variations, and one that keeps the order but
/// reports the score of the last variation fails the score of the first.
#[test]
fn a_search_that_puts_the_variations_out_of_order_fails() -> TestResult {
    variations_out_of_order_fail_with(
        "opening-4-moves at depth 1: a2b1 at cp 0 comes before h8h7 at cp 1400",
        "opening-4-moves at depth 1: the score is cp 0, but the first variation scores cp 1500",
    )
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): in `expectations/piece-square-tables/draws/root-scores.tsv`
/// opening 4 at depth 1 ranks e8d8 at cp 1376 just above a2b1 at cp 0, and its
/// first variation, a2d2, scores cp 1522. fisher-b2e.4 removes the `ignore`
/// and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_search_that_puts_the_variations_out_of_order_fails_under_the_tables() -> TestResult {
    variations_out_of_order_fail_with(
        "opening-4-moves at depth 1: a2b1 at cp 0 comes before e8d8 at cp 1376",
        "opening-4-moves at depth 1: the score is cp 0, but the first variation scores cp 1522",
    )
}

fn variations_out_of_order_fail_with(order: &str, score: &str) -> TestResult {
    let reference = reference_under(drawn_by_rule);
    let reversed = move |earlier: &[Position], position: &Position, depth, requested| {
        let mut result = reference(earlier, position, depth, requested)?;
        result.variations.reverse();
        Some(result)
    };
    let score_of_the_last = move |earlier: &[Position], position: &Position, depth, requested| {
        let mut result = reference(earlier, position, depth, requested)?;
        result.score = result.variations.last()?.0;
        Some(result)
    };
    let opening_4 = staged_depths()?
        .into_iter()
        .find(|staged| staged.session == "opening-4-moves" && staged.depth == 1)
        .ok_or("no opening-4-moves at depth 1 in root-scores.tsv")?;
    let error_of = |search: &Search| {
        compare_staged_depth(search, &opening_4)
            .map_or_else(|error| error.to_string(), |()| String::new())
    };
    compare_staged_depth(&reference, &opening_4)?;
    assert_eq!(error_of(&reversed), order);
    assert_eq!(error_of(&score_of_the_last), score);
    Ok(())
}

#![cfg(test)]
//! Staged for fisher-01c.4: the search that `search` exports, given the
//! earlier positions, against plain minimax with the draws by rule, with a
//! table of no entries (fisher-r6y D117, D118, D119).
//!
//! Every test here is ignored until fisher-01c.4 activates it. To activate:
//!
//! 1. In `search_after`, pass `earlier` to `minimax_variations_until_interrupted`
//!    as D118 adds it, and delete the line that discards it and the comment
//!    above that line.
//! 2. Delete each `#[ignore = "fisher-01c.4 ..."]` below.
//!
//! Nothing else here changes. Run with `--ignored` before fisher-01c.4, both
//! fail: the search knows no draw by rule and ignores the earlier positions.
//! The corpus fails on the node count, where the search plays on past king
//! against king (`k7/8/1QK5/8/8/8/8/8 w` at depth 3: 411 nodes, more than the
//! 399 of the reference), and the staged root scores fail at a2b1 in opening
//! 4 (`cp 1400`, not `cp 0`).

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use shakmaty::Chess;

use super::{StagedDepth, game_after, staged_depths, uci_score};
use crate::{
    FinishedResult, MoveOrderMemory, Score, SearchResult, TranspositionTable,
    tests::{
        comparison::{
            assert_score_and_best_move, move_text, score_value, seen_from_root,
            visit_comparison_corpus,
        },
        draw_rules::drawn_by_rule,
        plain_minimax::{chess_position, plain_minimax_after},
        principal_variation,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

/// One finished depth of the exported search, given the earlier positions,
/// with a table of no entries and fresh move order memory.
fn search_after(
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: NonZeroU8,
) -> Option<FinishedResult> {
    // TODO(fisher-01c.4): pass `earlier` to the search as D118 adds it, then delete this line.
    let _ = earlier;
    crate::minimax_variations_until_interrupted(
        position,
        depth,
        requested,
        &mut MoveOrderMemory::default(),
        &mut TranspositionTable::with_entries(0),
        || false,
    )
}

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
fn check_each_prefix(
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
fn compare_with_one_variation(earlier: &[Position], position: &Position, depth: u8) -> TestResult {
    let case = format!(
        "{} after {} earlier positions at depth {depth}",
        position.to_fen(),
        earlier.len()
    );
    let expected = plain_minimax_after(earlier, position, depth);
    let result = SearchResult::from(
        search_after(earlier, position, depth, NonZeroU8::MIN)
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
fn compare_staged_depth(staged: &StagedDepth<'_>) -> TestResult {
    let (earlier, root) = game_after(staged.fen, staged.moves)?;
    let case = format!("{} at depth {}", staged.session, staged.depth);
    let count = u8::try_from(staged.root_moves.len())?;
    let requested = NonZeroU8::new(count).ok_or("no root move")?;
    let result = search_after(&earlier, &root, staged.depth, requested)
        .ok_or_else(|| format!("search did not finish for {case}"))?;
    assert_eq!(
        result.variations.len(),
        staged.root_moves.len(),
        "variations of {case}"
    );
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
    compare_with_one_variation(&earlier, &root, staged.depth)
}

#[test]
#[ignore = "fisher-01c.4 activates it: the search takes the earlier positions"]
fn the_corpus_with_no_earlier_positions_and_a_table_of_no_entries() -> TestResult {
    visit_comparison_corpus(|position, depth| compare_with_one_variation(&[], position, depth))
}

#[test]
#[ignore = "fisher-01c.4 activates it: the search takes the earlier positions"]
fn the_staged_root_scores_with_earlier_positions_and_a_table_of_no_entries() -> TestResult {
    let mut depths = 0;
    for staged in staged_depths()? {
        compare_staged_depth(&staged)?;
        depths += 1;
    }
    assert_eq!(depths, 13, "finished depths in root-scores.tsv");
    Ok(())
}

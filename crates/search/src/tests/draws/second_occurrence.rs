#![cfg(test)]
//! The reference's own witness for the second occurrence (fisher-01c.6,
//! fisher-r6y D121): plain minimax that also scores 0 a position at its
//! second occurrence when its earlier occurrence lies after the root gives
//! the scores worked out by hand below. Nothing here runs the search that
//! `search` exports; its comparison is staged in `staged`.
//!
//! Stockfish's rule, read at `sf_19` (revision
//! `edb0d9db6731067ec50ce619ff372b463bc4dd5d`), is `st->repetition < ply` with
//! the root at ply 0: an earlier occurrence at the root does not count. A
//! position recurs four plies later at the soonest, so the first position
//! after the root that can recur is the one at ply 1, at ply 5. Depth 5 is the smallest at which the rule changes a score, and every
//! check of D119 alone, at depth 4 or less, is left as it was.

use std::error::Error;

use rules::{Move, Position};
use shakmaty::Chess;

use super::{game_after, staged_depths, uci_score};
use crate::{
    Score,
    tests::{
        comparison::{move_text, visit_comparison_corpus},
        draw_policy::{drawn_by_rule_or_second_occurrence, occurred_at_or_after},
        draw_rules::drawn_by_rule,
        plain_minimax::{
            DrawPolicy, plain_minimax_after, plain_minimax_second_occurrence,
            scored_variations_under_policy,
        },
    },
};

mod staged;

type TestResult = Result<(), Box<dyn Error>>;

/// A fortress in which only the kings move and nothing can be captured.
///
/// Black has the king on a8, a bishop on d8 and pawns on a7, c7 and e7;
/// White has the king on h1 and pawns on a6, c6, d7 and e6. Every pawn is
/// blocked, no pawn attacks an occupied square, and the bishop's two
/// diagonals hold Black's own pawns. The black king has one legal move on
/// a8, to b8, and one on b8, back to a8: b7 and c8 are attacked, a7 and c7
/// are its own. The white king is six moves from any black piece. So every
/// position within five plies has the material of the root, Black 200 ahead,
/// and Black's moves are forced.
const FORTRESS: &str = "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1";

/// The same fortress with Black to move.
const FORTRESS_BLACK_TO_MOVE: &str = "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K b - - 0 1";

/// The fortress reached by playing out the cycle once and a half: the
/// position after `h1g1` occurs twice before the root, and so does the
/// fortress itself.
const TWICE_ROUND: &str = "h1g1 a8b8 g1h1 b8a8 h1g1 a8b8";

/// A root, given by a FEN and the moves of the position command, and the
/// score of every root move at one depth, worked out by hand from D119 and
/// D121.
pub(super) struct Chosen {
    pub(super) name: &'static str,
    pub(super) fen: &'static str,
    /// The moves from `fen` to the root, `-` for none.
    pub(super) moves: &'static str,
    pub(super) depth: u8,
    /// Root moves whose score is not `rest`, and their scores.
    pub(super) named: &'static [(&'static str, &'static str)],
    /// The score of every other root move.
    pub(super) rest: &'static str,
}

impl Chosen {
    /// The score `root_move` must have.
    pub(super) fn expected(&self, root_move: &str) -> &'static str {
        self.named
            .iter()
            .find(|&&(named, _)| named == root_move)
            .map_or(self.rest, |&(_, score)| score)
    }
}

/// The roots, each score worked out by hand.
pub(super) const CHOSEN: [Chosen; 9] = [
    // White's king steps from h1 and back at ply 3, and Black's forced moves
    // bring the root back at ply 4. That is the root's second occurrence,
    // and the earlier occurrence is the root itself: it does not count, and
    // nothing else can recur within four plies. Material: -200.
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS,
        moves: "-",
        depth: 4,
        named: &[],
        rest: "cp -200",
    },
    // After any root move to x, Black plays b8, White any move to y, Black
    // a8, and White back to x: the position after the root move occurs again
    // at ply 5, its earlier occurrence at ply 1. White, 200 behind, takes the
    // draw with every root move: 0. D119 alone gives -200.
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS,
        moves: "-",
        depth: 5,
        named: &[],
        rest: "cp 0",
    },
    // Black's one root move, a8b8, then White to x, Black a8, and White back
    // to h1: the root again at ply 4, which does not count. Material: 200.
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_BLACK_TO_MOVE,
        moves: "-",
        depth: 4,
        named: &[],
        rest: "cp 200",
    },
    // Black's moves are forced, so after a8b8 White steps out and back, and
    // Black's fifth ply, a8b8 again, repeats the position after the root
    // move: 0 for Black, though 200 ahead. D119 alone gives 200.
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_BLACK_TO_MOVE,
        moves: "-",
        depth: 5,
        named: &[],
        rest: "cp 0",
    },
    // From here the earlier occurrences lie before the root, so only a third
    // occurrence counts, and the scores are those of D119 alone. The root,
    // White's king on g1 and Black's on b8, is itself a second occurrence.
    // g1h1 reaches the position after the game's third ply, also g1h1: its
    // second occurrence, the earlier one before the root. It does not count,
    // and no root move reaches a draw. Material: -200.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 1,
        named: &[],
        rest: "cp -200",
    },
    // g1h1 b8a8 reaches the fortress itself for the third time: 0. Every
    // other root move reaches new positions after Black's forced reply:
    // -200.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 2,
        named: &[("g1h1", "cp 0")],
        rest: "cp -200",
    },
    // After any other root move, b8a8 and the king back to g1 reach the
    // position after h1g1 for the third time: 0 for every root move.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 3,
        named: &[],
        rest: "cp 0",
    },
    // White can still reach those draws, and every other end is -200.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 4,
        named: &[],
        rest: "cp 0",
    },
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 5,
        named: &[],
        rest: "cp 0",
    },
];

/// A reference as these checks call it: every variation, best first.
type Reference = dyn Fn(&[Position], &Position, u8) -> Vec<(Score, Vec<Move>)>;

/// Checks every root move of one chosen root against `reference`.
fn check_chosen(reference: &Reference, chosen: &Chosen) -> Result<(), String> {
    let case = format!("{} at depth {}", chosen.name, chosen.depth);
    let (earlier, root) =
        game_after(chosen.fen, chosen.moves).map_err(|error| format!("{case}: {error}"))?;
    let variations = reference(&earlier, &root, chosen.depth);
    let root_moves = root.legal_moves();
    if variations.len() != root_moves.len() {
        return Err(format!(
            "{case}: {} variations, not {}",
            variations.len(),
            root_moves.len()
        ));
    }
    for root_move in root_moves {
        let text = move_text(root_move);
        let (score, _) = variations
            .iter()
            .find(|(_, moves)| moves.first() == Some(&root_move))
            .ok_or_else(|| format!("{case}: no variation starts with {text}"))?;
        let expected = chosen.expected(&text);
        if uci_score(*score) != expected {
            return Err(format!(
                "{case}: {text} scores {}, not {expected}",
                uci_score(*score)
            ));
        }
    }
    Ok(())
}

/// The first error of `check_chosen` for each chosen root, or an empty
/// string where it passes.
fn errors_of(reference: &Reference) -> Vec<String> {
    CHOSEN
        .iter()
        .map(|chosen| check_chosen(reference, chosen).err().unwrap_or_default())
        .collect()
}

/// Every variation of the reference with the draws decided by `policy`.
fn under(policy: DrawPolicy) -> impl Fn(&[Position], &Position, u8) -> Vec<(Score, Vec<Move>)> {
    move |earlier, position, depth| {
        scored_variations_under_policy(policy, earlier, position, depth, usize::MAX)
    }
}

#[test]
fn the_reference_gives_the_chosen_scores() {
    let errors = errors_of(&under(drawn_by_rule_or_second_occurrence));
    assert_eq!(errors, [""; CHOSEN.len()]);
}

/// The cached form that the comparisons call scores every root move as the
/// variations above do, and its root score is the best of them.
#[test]
fn the_cached_form_agrees_with_the_variations() -> TestResult {
    for chosen in &CHOSEN {
        let (earlier, root) = game_after(chosen.fen, chosen.moves)?;
        let answer = plain_minimax_second_occurrence(&earlier, &root, chosen.depth);
        let variations = scored_variations_under_policy(
            drawn_by_rule_or_second_occurrence,
            &earlier,
            &root,
            chosen.depth,
            usize::MAX,
        );
        let case = format!("{} at depth {}", chosen.name, chosen.depth);
        for &(root_move, score) in &answer.root_moves {
            let expected = chosen.expected(&move_text(root_move));
            assert_eq!(
                uci_score(score),
                expected,
                "{} in {case}",
                move_text(root_move)
            );
        }
        assert_eq!(
            Some(answer.score),
            variations.first().map(|&(score, _)| score),
            "score of {case}"
        );
        assert_eq!(
            answer.root_moves.len(),
            variations.len(),
            "root moves of {case}"
        );
    }
    Ok(())
}

/// D119 alone, the reference of fisher-01c.3, fails only at depth 5 in the
/// fortress, where the second occurrence after the root changes the score.
/// After two returns it passes at every depth: there only the third counts.
#[test]
fn the_reference_without_the_second_occurrence_fails_only_where_it_matters() {
    let errors = errors_of(&|earlier, position, depth| {
        let answer = plain_minimax_after(earlier, position, depth);
        let first = |&(root_move, score): &(Move, Score)| (score, vec![root_move]);
        answer.root_moves.iter().map(first).collect()
    });
    assert_eq!(
        errors,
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

/// After two returns, every earlier occurrence a root move can reach lies
/// before the root: with or without the second occurrence, the reference
/// gives every root move the same score, at every depth to 5.
#[test]
fn before_the_root_only_the_third_occurrence_counts() -> TestResult {
    let (earlier, root) = game_after(FORTRESS, TWICE_ROUND)?;
    for depth in 1..=5 {
        let with_second = plain_minimax_second_occurrence(&earlier, &root, depth);
        let without = plain_minimax_after(&earlier, &root, depth);
        assert_eq!(with_second.score, without.score, "score at depth {depth}");
        assert_eq!(
            with_second.root_moves, without.root_moves,
            "root moves at depth {depth}"
        );
    }
    Ok(())
}

/// A policy that counts a second occurrence wherever its earlier occurrence
/// lies, before the root included.
fn any_second_occurrence(game: &[Chess], _root: usize) -> bool {
    drawn_by_rule(game) || occurred_at_or_after(game, 0)
}

/// The check above, seen failing: a reference that counts a second
/// occurrence before the root scores g1h1 0 after two returns, and one that
/// counts the root among them takes the return to the root at ply 4 for a
/// draw.
#[test]
fn a_reference_that_counts_a_second_occurrence_before_the_root_fails() {
    let errors = errors_of(&under(any_second_occurrence));
    assert_eq!(
        errors,
        [
            "the fortress, White to move at depth 4: h1g2 scores cp 0, not cp -200",
            "",
            "the fortress, Black to move at depth 4: a8b8 scores cp 0, not cp 200",
            "",
            "the fortress after two returns at depth 1: g1h1 scores cp 0, not cp -200",
            "",
            "",
            "",
            "",
        ]
    );
}

/// A reference that counts an earlier occurrence at the root, Stockfish's
/// rule with `<=` in place of `<`, fails only the return to the root at
/// ply 4.
#[test]
fn a_reference_that_counts_the_root_as_after_it_fails() {
    let at_or_after_root: DrawPolicy =
        |game, root| drawn_by_rule(game) || occurred_at_or_after(game, root);
    let errors = errors_of(&under(at_or_after_root));
    assert_eq!(
        errors,
        [
            "the fortress, White to move at depth 4: h1g2 scores cp 0, not cp -200",
            "",
            "the fortress, Black to move at depth 4: a8b8 scores cp 0, not cp 200",
            "",
            "",
            "",
            "",
            "",
            "",
        ]
    );
}

/// The checks of D119 alone search to depth 4 at most, where no position
/// after the root can occur a second time. So the second occurrence changes
/// none of their expected values, and they hold for a search that scores it.
#[test]
fn the_checks_of_the_draws_by_rule_search_no_deeper_than_4_plies() -> TestResult {
    let mut deepest = 0;
    visit_comparison_corpus(|_, depth| {
        deepest = deepest.max(depth);
        Ok(())
    })?;
    for staged in staged_depths()? {
        deepest = deepest.max(staged.depth);
    }
    assert_eq!(deepest, 4, "the deepest check of D119 alone");
    Ok(())
}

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
//! after the root that can recur is the one at ply 1, at ply 5. Depth 5 is
//! the smallest at which the rule changes a score, and every check of D119
//! alone, at depth 4 or less, is left as it was. At depth 6 the second
//! occurrence comes with a ply of depth left, so a search that scores it only
//! at the horizon plays through it: each root move's variation must end at
//! its first draw, with the length worked out by hand.

use std::error::Error;

use rules::{Move, Position};
use shakmaty::{Chess, uci::UciMove};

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

/// What one root move must give: its score, and the lengths in plies its
/// variation may have. A variation ends at a draw, so a drawing variation
/// ends at the first position that scores 0, and any other at the depth.
#[derive(Clone, Copy)]
pub(super) struct Expected {
    pub(super) score: &'static str,
    /// Every length a variation of the score can have, shortest first.
    pub(super) plies: &'static [u8],
}

impl Expected {
    /// Whether a variation of `plies` moves has an expected length.
    pub(super) fn allows(&self, plies: usize) -> bool {
        self.plies
            .iter()
            .any(|&length| usize::from(length) == plies)
    }

    /// The expected lengths, as an error names them.
    pub(super) fn lengths(&self) -> String {
        let texts: Vec<_> = self.plies.iter().map(u8::to_string).collect();
        texts.join(" or ")
    }
}

/// A root, given by a FEN and the moves of the position command, and what
/// every root move gives at one depth, worked out by hand from D119 and
/// D121.
pub(in crate::tests) struct Chosen {
    pub(in crate::tests) name: &'static str,
    pub(in crate::tests) fen: &'static str,
    /// The moves from `fen` to the root, `-` for none.
    pub(in crate::tests) moves: &'static str,
    pub(in crate::tests) depth: u8,
    /// Root moves that do not give `rest`, and what they give.
    pub(super) named: &'static [(&'static str, Expected)],
    /// What every other root move gives.
    pub(super) rest: Expected,
}

impl Chosen {
    /// What `root_move` must give.
    pub(super) fn expected(&self, root_move: &str) -> Expected {
        self.named
            .iter()
            .find(|&&(named, _)| named == root_move)
            .map_or(self.rest, |&(_, expected)| expected)
    }
}

/// Every root move gives `score`, with a variation of one of `plies`.
const fn all(score: &'static str, plies: &'static [u8]) -> Expected {
    Expected { score, plies }
}

/// The roots, each score and each length worked out by hand.
///
/// Below, `x`, `y` and `z` stand for the squares the white king moves to,
/// and a position is named by the two kings and the color to move: the root
/// of the fortress is h1 a8 White. A position at ply `n` can equal one at
/// ply `n - 4` or earlier, and only when the kings stand on the same squares
/// with the same color to move.
pub(in crate::tests) const CHOSEN: [Chosen; 11] = [
    // White's king steps from h1 and back at ply 3, and Black's forced moves
    // bring the root back at ply 4. That is the root's second occurrence,
    // and the earlier occurrence is the root itself: it does not count, and
    // nothing else can recur within four plies. Material: -200, at the end
    // of every 4-ply variation.
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS,
        moves: "-",
        depth: 4,
        named: &[],
        rest: all("cp -200", &[4]),
    },
    // After any root move to x, Black plays b8, White any move to y, Black
    // a8, and White back to x: the position after the root move occurs again
    // at ply 5, its earlier occurrence at ply 1. White, 200 behind, takes the
    // draw with every root move: 0. D119 alone gives -200. Plies 2 to 4 hold
    // no draw (above), so every drawing variation ends at ply 5.
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS,
        moves: "-",
        depth: 5,
        named: &[],
        rest: all("cp 0", &[5]),
    },
    // One ply after the second occurrence of the position after the root
    // move, with one ply of depth left there. The draw is still 0, and no
    // position at ply 6 is a draw that ply 5 did not reach first: ply 6,
    // z b8 White, equals ply 2, x b8 White, only when z is x, and then ply 5,
    // z a8 Black, was already the second occurrence of ply 1. So every
    // drawing variation ends at ply 5, not at the horizon. D119 alone gives
    // -200: a third occurrence needs ply 8 at the soonest.
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS,
        moves: "-",
        depth: 6,
        named: &[],
        rest: all("cp 0", &[5]),
    },
    // Black's one root move, a8b8, then White to x, Black a8, and White back
    // to h1: the root again at ply 4, which does not count. Material: 200.
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_BLACK_TO_MOVE,
        moves: "-",
        depth: 4,
        named: &[],
        rest: all("cp 200", &[4]),
    },
    // Black's moves are forced, so after a8b8 White steps out and back, and
    // Black's fifth ply, a8b8 again, repeats the position after the root
    // move: 0 for Black, though 200 ahead. D119 alone gives 200. The draw
    // ends the variation at ply 5.
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_BLACK_TO_MOVE,
        moves: "-",
        depth: 5,
        named: &[],
        rest: all("cp 0", &[5]),
    },
    // White can draw at ply 5 as above, with one ply of depth left, or by
    // stepping to y other than h1 at ply 4 and back to x at ply 6: x b8
    // Black occurs again, its earlier occurrence at ply 2, and ply 5, y b8
    // White, did not recur. Either ends at its draw: 5 or 6 plies.
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_BLACK_TO_MOVE,
        moves: "-",
        depth: 6,
        named: &[],
        rest: all("cp 0", &[5, 6]),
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
        rest: all("cp -200", &[1]),
    },
    // g1h1 b8a8 reaches the fortress itself for the third time: 0, at ply 2.
    // Every other root move reaches new positions after Black's forced
    // reply: -200 at the end of 2 plies.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 2,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp -200", &[2]),
    },
    // After any other root move to x, b8a8 and the king back to g1 reach the
    // position after h1g1 for the third time, at ply 3: 0 for every root
    // move. Every line after g1h1 reaches its draw at ply 2, Black's reply
    // being forced.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 3,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp 0", &[3]),
    },
    // White can still reach those draws, and every other end is -200. Ply 4,
    // y b8 White, could only equal the root, with y on g1, where ply 3 was
    // already the draw.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 4,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp 0", &[3]),
    },
    // As at depth 4, and one more draw: after x, b8a8, y other than g1 and
    // a8b8, White back to x repeats x b8 Black, its earlier occurrence at
    // ply 1, after the root. So a variation of a root move other than g1h1
    // ends at ply 3 or ply 5.
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS,
        moves: TWICE_ROUND,
        depth: 5,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp 0", &[3, 5]),
    },
];

/// The fortress under `PeSTO`'s tables (fisher-b2e.3, 2026-12-05). The tables
/// value White's advanced pawns above Black's bishop, so in [`FORTRESS`]
/// White is ahead and no longer takes the draw. Here Black has a second
/// bishop on f8 and a pawn on g7, blocked by White's pawn on g6. The bishop
/// is shut in by its own pawns on e7 and g7, and covers g7, as the bishop on
/// d8 covers e7. So only the kings move, nothing can be captured, Black's
/// moves are forced as before, and White is behind under the tables: cp -78
/// at the root.
pub(in crate::tests) const FORTRESS_UNDER_THE_TABLES: &str =
    "k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1";

/// The same fortress with Black to move.
const FORTRESS_UNDER_THE_TABLES_BLACK_TO_MOVE: &str =
    "k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K b - - 0 1";

/// [`CHOSEN`] for [`FORTRESS_UNDER_THE_TABLES`] under `PeSTO`'s tables
/// (fisher-b2e.3, 2026-12-05), from
/// `expectations/piece-square-tables/fortress.py --evaluation=tables`:
/// `expectations/searchmoves/reference.py` past the horizon, without cutoffs,
/// with `expectations/past-the-horizon/second-occurrence.py`'s D121. Run
/// with `--evaluation=material` on [`FORTRESS`], the same script gives
/// [`CHOSEN`] as worked out by hand. The kings move as in [`FORTRESS`], so
/// every draw falls where it falls there, and every variation has the same
/// lengths. Only the scores of the lines that end without a draw change:
/// they follow the kings' squares, so they differ by root move.
pub(in crate::tests) const CHOSEN_UNDER_THE_TABLES: [Chosen; 11] = [
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: "-",
        depth: 4,
        named: &[
            ("h1g1", all("cp -38", &[4])),
            ("h1g2", all("cp -28", &[4])),
            ("h1h2", all("cp -35", &[4])),
        ],
        rest: all("cp -28", &[4]),
    },
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: "-",
        depth: 5,
        named: &[],
        rest: all("cp 0", &[5]),
    },
    Chosen {
        name: "the fortress, White to move",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: "-",
        depth: 6,
        named: &[],
        rest: all("cp 0", &[5]),
    },
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_UNDER_THE_TABLES_BLACK_TO_MOVE,
        moves: "-",
        depth: 4,
        named: &[],
        rest: all("cp 28", &[4]),
    },
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_UNDER_THE_TABLES_BLACK_TO_MOVE,
        moves: "-",
        depth: 5,
        named: &[],
        rest: all("cp 0", &[5]),
    },
    Chosen {
        name: "the fortress, Black to move",
        fen: FORTRESS_UNDER_THE_TABLES_BLACK_TO_MOVE,
        moves: "-",
        depth: 6,
        named: &[],
        rest: all("cp 0", &[5, 6]),
    },
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: TWICE_ROUND,
        depth: 1,
        named: &[
            ("g1f1", all("cp -77", &[1])),
            ("g1f2", all("cp -59", &[1])),
            ("g1g2", all("cp -65", &[1])),
            ("g1h1", all("cp -100", &[1])),
            ("g1h2", all("cp -76", &[1])),
        ],
        rest: all("cp -59", &[1]),
    },
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: TWICE_ROUND,
        depth: 2,
        named: &[
            ("g1f1", all("cp -55", &[2])),
            ("g1f2", all("cp -38", &[2])),
            ("g1g2", all("cp -44", &[2])),
            ("g1h1", all("cp 0", &[2])),
            ("g1h2", all("cp -55", &[2])),
        ],
        rest: all("cp -38", &[2]),
    },
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: TWICE_ROUND,
        depth: 3,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp 0", &[3]),
    },
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: TWICE_ROUND,
        depth: 4,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp 0", &[3]),
    },
    Chosen {
        name: "the fortress after two returns",
        fen: FORTRESS_UNDER_THE_TABLES,
        moves: TWICE_ROUND,
        depth: 5,
        named: &[("g1h1", all("cp 0", &[2]))],
        rest: all("cp 0", &[3, 5]),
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
        let (score, moves) = variations
            .iter()
            .find(|(_, moves)| moves.first() == Some(&root_move))
            .ok_or_else(|| format!("{case}: no variation starts with {text}"))?;
        check_root_move(&case, &text, *score, moves, chosen.expected(&text))?;
    }
    Ok(())
}

/// One root move's variation against what the root move must give: the
/// score first, then the length.
pub(super) fn check_root_move(
    case: &str,
    text: &str,
    score: Score,
    variation: &[Move],
    expected: Expected,
) -> Result<(), String> {
    if uci_score(score) != expected.score {
        return Err(format!(
            "{case}: {text} scores {}, not {}",
            uci_score(score),
            expected.score
        ));
    }
    if !expected.allows(variation.len()) {
        let unit = if variation.len() == 1 { "ply" } else { "plies" };
        return Err(format!(
            "{case}: {text} has a variation of {} {unit}, not {}",
            variation.len(),
            expected.lengths()
        ));
    }
    Ok(())
}

/// Asserts that each error is one of those allowed for its chosen root.
///
/// The errors of a broken reference or search come in fisher's legal order,
/// which these checks leave free. A `*` in place of the root move accepts any
/// root move. Where root moves that score alike lead to variations of
/// different lengths, a row allows each error the order can give.
pub(super) fn assert_errors(errors: &[String], allowed: &[&[&str]]) {
    let matches = errors.len() == allowed.len()
        && errors
            .iter()
            .zip(allowed)
            .all(|(error, allowed)| allowed.iter().any(|expected| is_error(error, expected)));
    assert!(matches, "errors:\n{errors:#?}\nallowed:\n{allowed:#?}");
}

/// The row of a chosen root at which the check passes.
pub(super) const PASSES: &[&str] = &[""];

/// Whether `error` is `expected`, where `expected` may hold `: * ` in place
/// of `: ` and a root move.
fn is_error(error: &str, expected: &str) -> bool {
    match expected.split_once(": * ") {
        Some((case, tail)) => error
            .strip_prefix(case)
            .and_then(|rest| rest.strip_prefix(": "))
            .and_then(|rest| rest.split_once(' '))
            .is_some_and(|(root_move, rest)| root_move.parse::<UciMove>().is_ok() && rest == tail),
        None => error == expected,
    }
}

/// The first error of `check_chosen` for each chosen root, or an empty
/// string where it passes.
fn errors_of(chosen_roots: &[Chosen], reference: &Reference) -> Vec<String> {
    chosen_roots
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
    reference_gives_the_chosen_scores(&CHOSEN);
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05), on [`CHOSEN_UNDER_THE_TABLES`]. fisher-b2e.4 removes the
/// `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_reference_gives_the_chosen_scores_under_the_tables() {
    reference_gives_the_chosen_scores(&CHOSEN_UNDER_THE_TABLES);
}

fn reference_gives_the_chosen_scores(chosen_roots: &[Chosen]) {
    let errors = errors_of(chosen_roots, &under(drawn_by_rule_or_second_occurrence));
    assert_eq!(errors, vec![String::new(); chosen_roots.len()]);
}

/// The cached form that the comparisons call scores every root move as the
/// variations above do, and its root score is the best of them.
#[test]
fn the_cached_form_agrees_with_the_variations() -> TestResult {
    cached_form_agrees_with_the_variations(&CHOSEN)
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05), on [`CHOSEN_UNDER_THE_TABLES`]. fisher-b2e.4 removes the
/// `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_cached_form_agrees_with_the_variations_under_the_tables() -> TestResult {
    cached_form_agrees_with_the_variations(&CHOSEN_UNDER_THE_TABLES)
}

fn cached_form_agrees_with_the_variations(chosen_roots: &[Chosen]) -> TestResult {
    for chosen in chosen_roots {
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
                expected.score,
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

/// D119 alone, the reference of fisher-01c.3, fails only at depths 5 and 6
/// in the fortress, where the second occurrence after the root changes the
/// score. After two returns it passes at every depth: there only the third
/// counts. Every root move of the fortress with White to move is affected.
pub(super) const WITHOUT_THE_SECOND_OCCURRENCE: [&[&str]; CHOSEN.len()] = [
    PASSES,
    &["the fortress, White to move at depth 5: * scores cp -200, not cp 0"],
    &["the fortress, White to move at depth 6: * scores cp -200, not cp 0"],
    PASSES,
    &["the fortress, Black to move at depth 5: a8b8 scores cp 200, not cp 0"],
    &["the fortress, Black to move at depth 6: a8b8 scores cp 200, not cp 0"],
    PASSES,
    PASSES,
    PASSES,
    PASSES,
    PASSES,
];

/// [`WITHOUT_THE_SECOND_OCCURRENCE`] for [`CHOSEN_UNDER_THE_TABLES`], from
/// `expectations/piece-square-tables/fortress.py --evaluation=tables` with
/// D119 alone. Where every root move fails, each move's error is listed:
/// which comes first depends on fisher's legal order.
pub(super) const WITHOUT_THE_SECOND_OCCURRENCE_UNDER_THE_TABLES: [&[&str]; CHOSEN.len()] = [
    PASSES,
    &[
        "the fortress, White to move at depth 5: h1g1 scores cp -22, not cp 0",
        "the fortress, White to move at depth 5: h1g2 scores cp -19, not cp 0",
        "the fortress, White to move at depth 5: h1h2 scores cp -22, not cp 0",
    ],
    &[
        "the fortress, White to move at depth 6: h1g1 scores cp -44, not cp 0",
        "the fortress, White to move at depth 6: h1g2 scores cp -41, not cp 0",
        "the fortress, White to move at depth 6: h1h2 scores cp -44, not cp 0",
    ],
    PASSES,
    &["the fortress, Black to move at depth 5: a8b8 scores cp 49, not cp 0"],
    &["the fortress, Black to move at depth 6: a8b8 scores cp 41, not cp 0"],
    PASSES,
    PASSES,
    PASSES,
    PASSES,
    PASSES,
];

#[test]
fn the_reference_without_the_second_occurrence_fails_only_where_it_matters() {
    let errors = errors_of(&CHOSEN, &under(|game, _| drawn_by_rule(game)));
    assert_errors(&errors, &WITHOUT_THE_SECOND_OCCURRENCE);
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05). fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_reference_without_the_second_occurrence_fails_only_where_it_matters_under_the_tables() {
    let errors = errors_of(
        &CHOSEN_UNDER_THE_TABLES,
        &under(|game, _| drawn_by_rule(game)),
    );
    assert_errors(&errors, &WITHOUT_THE_SECOND_OCCURRENCE_UNDER_THE_TABLES);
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

/// What a reference or search gives that counts a second occurrence before
/// the root, or at it.
///
/// It scores the return to the root at ply 4 as 0 and g1h1 after two returns
/// as 0 at depth 1. Where its scores are right, its variations end early, at
/// a second occurrence that does not count: forced after two returns, where
/// every line of g1h1 reaches the position after the game's third ply at
/// once, and with Black to move at depth 5, where White's only draw is the
/// return to the root. In the fortress at depth 5 or 6, White may draw at
/// the root at ply 4 or later as D121 does; which it reports depends on the
/// order of the king's moves, so either error is allowed.
pub(super) const COUNTING_BEFORE_THE_ROOT: [&[&str]; CHOSEN.len()] = [
    &["the fortress, White to move at depth 4: * scores cp 0, not cp -200"],
    &[
        "",
        "the fortress, White to move at depth 5: * has a variation of 4 plies, not 5",
    ],
    &[
        "",
        "the fortress, White to move at depth 6: * has a variation of 4 plies, not 5",
    ],
    &["the fortress, Black to move at depth 4: a8b8 scores cp 0, not cp 200"],
    &["the fortress, Black to move at depth 5: a8b8 has a variation of 4 plies, not 5"],
    &[
        "",
        "the fortress, Black to move at depth 6: a8b8 has a variation of 4 plies, not 5 or 6",
    ],
    &["the fortress after two returns at depth 1: g1h1 scores cp 0, not cp -200"],
    &["the fortress after two returns at depth 2: g1h1 has a variation of 1 ply, not 2"],
    &["the fortress after two returns at depth 3: g1h1 has a variation of 1 ply, not 2"],
    &["the fortress after two returns at depth 4: g1h1 has a variation of 1 ply, not 2"],
    &["the fortress after two returns at depth 5: g1h1 has a variation of 1 ply, not 2"],
];

/// [`COUNTING_BEFORE_THE_ROOT`] for [`CHOSEN_UNDER_THE_TABLES`], from
/// `expectations/piece-square-tables/fortress.py --evaluation=tables` with
/// any second occurrence counted. As above, each root move's error is
/// listed where the order decides which comes first.
pub(super) const COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES: [&[&str]; CHOSEN.len()] = [
    &[
        "the fortress, White to move at depth 4: h1g1 scores cp 0, not cp -38",
        "the fortress, White to move at depth 4: h1g2 scores cp 0, not cp -28",
        "the fortress, White to move at depth 4: h1h2 scores cp 0, not cp -35",
    ],
    &[
        "",
        "the fortress, White to move at depth 5: * has a variation of 4 plies, not 5",
    ],
    &[
        "",
        "the fortress, White to move at depth 6: * has a variation of 4 plies, not 5",
    ],
    &["the fortress, Black to move at depth 4: a8b8 scores cp 0, not cp 28"],
    &["the fortress, Black to move at depth 5: a8b8 has a variation of 4 plies, not 5"],
    &[
        "",
        "the fortress, Black to move at depth 6: a8b8 has a variation of 4 plies, not 5 or 6",
    ],
    &["the fortress after two returns at depth 1: g1h1 scores cp 0, not cp -100"],
    &["the fortress after two returns at depth 2: g1h1 has a variation of 1 ply, not 2"],
    &["the fortress after two returns at depth 3: g1h1 has a variation of 1 ply, not 2"],
    &["the fortress after two returns at depth 4: g1h1 has a variation of 1 ply, not 2"],
    &["the fortress after two returns at depth 5: g1h1 has a variation of 1 ply, not 2"],
];

/// The check above, seen failing on a reference that counts a second
/// occurrence before the root.
#[test]
fn a_reference_that_counts_a_second_occurrence_before_the_root_fails() {
    let errors = errors_of(&CHOSEN, &under(any_second_occurrence));
    assert_errors(&errors, &COUNTING_BEFORE_THE_ROOT);
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05). fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_reference_that_counts_a_second_occurrence_before_the_root_fails_under_the_tables() {
    let errors = errors_of(&CHOSEN_UNDER_THE_TABLES, &under(any_second_occurrence));
    assert_errors(&errors, &COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES);
}

/// A reference that counts an earlier occurrence at the root, Stockfish's
/// rule with `<=` in place of `<`, fails the return to the root at ply 4,
/// and passes after two returns, where the root recurs only after a third
/// occurrence has ended the variation.
#[test]
fn a_reference_that_counts_the_root_as_after_it_fails() {
    reference_that_counts_the_root_as_after_it_fails(&CHOSEN, COUNTING_BEFORE_THE_ROOT);
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05); `fortress.py` with an earlier occurrence at the root counted
/// gives these rows. fisher-b2e.4 removes the `ignore` and deletes the test
/// above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_reference_that_counts_the_root_as_after_it_fails_under_the_tables() {
    reference_that_counts_the_root_as_after_it_fails(
        &CHOSEN_UNDER_THE_TABLES,
        COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES,
    );
}

fn reference_that_counts_the_root_as_after_it_fails(
    chosen_roots: &[Chosen],
    mut allowed: [&[&str]; CHOSEN.len()],
) {
    let at_or_after_root: DrawPolicy =
        |game, root| drawn_by_rule(game) || occurred_at_or_after(game, root);
    let errors = errors_of(chosen_roots, &under(at_or_after_root));
    allowed[6..].fill(PASSES);
    assert_errors(&errors, &allowed);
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

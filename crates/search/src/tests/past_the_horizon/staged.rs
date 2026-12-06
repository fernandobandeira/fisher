#![cfg(test)]
//! Staged for fisher-esh.5: every finished depth of the exported search, with
//! a table of no entries, against the reference that looks past the horizon
//! (D140, D152): the score, the chosen root move, the node count, the replay
//! of the principal variation past the horizon and the score of every prefix
//! of it.
//!
//! The reference without cutoffs plays every move, and past the horizon that
//! is too slow for a position with many pieces: perft position 2 at depth 1
//! did not finish its first root move in six minutes. So, by D152:
//!
//! - `small_corpus`: the cases where the reference without cutoffs finishes,
//!   the roots of `draws::staged` given after their earlier positions, and the
//!   roots of `draws::second_occurrence` with D121. It judges them, node bound
//!   included, and the reference with cutoffs past the horizon gives the same
//!   scores there.
//! - `visit_comparison_corpus`: the reference with cutoffs past the horizon
//!   judges every case at today's depths, the score of every root move and
//!   the chosen root move, with the number of root moves as the lower bound
//!   on nodes. With the reference standing in for the search that takes
//!   126 s in release without perft positions 2, 4 and 6 at depth 3, and
//!   the mutation job runs the tests of this crate once per mutant, so the
//!   whole comparison runs in the weekly published suite. `scripts/check`
//!   keeps the small corpus.

use std::{error::Error, num::NonZeroU8};

use rules::Position;

use super::{Draws, Search, compare, reference, standing_in};
use crate::{
    Score,
    tests::{
        comparison::{EXAMPLES, move_text},
        draws::{game_after, second_occurrence::CHOSEN, staged::ROOTS},
        plain_minimax::{Breakage, Horizon},
    },
};

type TestResult = Result<(), Box<dyn Error>>;

/// A root after its earlier positions, the draws that apply, and a depth.
pub(in crate::tests) struct Case {
    pub(in crate::tests) earlier: Vec<Position>,
    pub(in crate::tests) position: Position,
    pub(in crate::tests) draws: Draws,
    pub(in crate::tests) depth: u8,
}

/// The cases where the reference without cutoffs finishes in every build.
/// Every case has the draws of the search on main, D119 and the second
/// occurrence after the root (D121): the roots of `draws::staged` were
/// chosen for D119, and the second occurrence changes none of their scores,
/// but the search they judge applies it.
pub(in crate::tests) fn small_corpus() -> Result<Vec<Case>, Box<dyn Error>> {
    let mut cases = Vec::new();
    let mut alone = |fen: &str, depths: &[u8]| -> TestResult {
        let position = Position::from_fen(fen)?;
        for &depth in depths {
            cases.push(Case {
                earlier: Vec::new(),
                position,
                draws: Draws::SecondOccurrence,
                depth,
            });
        }
        Ok(())
    };
    // The starting position, and perft position 3 of expectations/perft.epd.
    alone(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        &[1, 2],
    )?;
    alone("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", &[1, 2, 3])?;
    // A draw by rule and cutoffs can end the search before the horizon
    // even when the reference reaches past it (D160).
    alone("8/8/8/5p2/8/8/7k/Q2K4 w - - 98 1", &[3])?;
    for fen in EXAMPLES {
        alone(fen, &[1, 2, 3])?;
    }
    // The positions of the open scores at depths 1 to 4 with few pieces.
    for fen in [
        "3Q4/k7/1N6/3K4/8/1R6/8/8 b - - 2 2",
        "8/8/3P1B2/6K1/4k3/8/5Q2/4N3 b - - 0 1",
        "7k/8/5K1Q/8/8/8/8/8 b - - 0 1",
    ] {
        alone(fen, &[1, 2, 3])?;
    }
    for root in &ROOTS {
        let (earlier, position) = game_after(root.fen, root.moves)?;
        cases.push(Case {
            earlier,
            position,
            draws: Draws::SecondOccurrence,
            depth: root.depth,
        });
    }
    for chosen in &CHOSEN {
        let (earlier, position) = game_after(chosen.fen, chosen.moves)?;
        cases.push(Case {
            earlier,
            position,
            draws: Draws::SecondOccurrence,
            depth: chosen.depth,
        });
    }
    Ok(cases)
}

/// The first error of the small corpus with the reference standing in for
/// the search under `horizon`, or `None` where every case passes. The
/// reference's draws follow each case.
fn first_error_standing_in(horizon: Horizon) -> Result<Option<String>, Box<dyn Error>> {
    for case in small_corpus()? {
        let search = standing_in(case.draws, horizon);
        if let Err(error) = compare(
            &search,
            case.draws,
            Horizon::LookPast,
            &case.earlier,
            &case.position,
            case.depth,
        ) {
            return Ok(Some(error));
        }
    }
    Ok(None)
}

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn the_reference_passes_the_comparison_on_the_small_corpus() -> TestResult {
    assert_eq!(first_error_standing_in(Horizon::LookPast)?, None);
    Ok(())
}

#[test]
fn stopping_at_the_horizon_fails_the_comparison_on_the_small_corpus() -> TestResult {
    stopping_at_the_horizon_fails(STOPPING)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3), with the message
/// of `STOPPING_UNDER_THE_TABLES`.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn stopping_at_the_horizon_fails_the_comparison_on_the_small_corpus_under_the_tables() -> TestResult
{
    stopping_at_the_horizon_fails(STOPPING_UNDER_THE_TABLES)
}

fn stopping_at_the_horizon_fails(expected: &str) -> TestResult {
    assert_eq!(
        first_error_standing_in(Horizon::Material)?.as_deref(),
        Some(expected)
    );
    Ok(())
}

/// The first case the reference that stops at the horizon fails.
const STOPPING: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1: principal variation \
                        ends in check after 1 plies, where the side to move may not stand pat";

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn every_broken_reference_fails_the_comparison_on_the_small_corpus() -> TestResult {
    broken_references_on_the_small_corpus(&BROKEN)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3), with
/// `BROKEN_UNDER_THE_TABLES`; in release, as the check above runs.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn every_broken_reference_fails_the_comparison_on_the_small_corpus_under_the_tables() -> TestResult
{
    broken_references_on_the_small_corpus(&BROKEN_UNDER_THE_TABLES)
}

fn broken_references_on_the_small_corpus(expected: &[&str; 4]) -> TestResult {
    let failures = Breakage::ALL
        .into_iter()
        .map(|breakage| first_error_standing_in(Horizon::Broken(breakage)))
        .collect::<Result<Vec<_>, _>>()?;
    let failures: Vec<_> = failures.iter().map(Option::as_deref).collect();
    assert_eq!(failures, expected.map(Some));
    Ok(())
}

/// For each broken reference of `Breakage::ALL`, the first case it fails.
const BROKEN: [&str; 4] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: the search scores b1c3 cp -200, the reference cp 0",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1: principal variation ends in check after 1 plies, \
     where the side to move may not stand pat",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 after 0 earlier positions at depth 1: \
     the search scores g2g4 cp 0, the reference cp -100",
    "7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1 at depth 3: after g6c6, 2 plies into the variation, \
     the reference scores mate 2, not cp 1500",
];

/// `STOPPING` and `BROKEN` under `PeSTO`'s tables (fisher-b2e.3), from
/// expectations/piece-square-tables/broken-small-corpus.py, which builds the
/// references, their broken copies and the comparison in Python and prints
/// `STOPPING` and `BROKEN` as committed when run by the material count. The
/// first case each fails moves: standing pat in check now first fails at the
/// free queen at depth 2, and scoring a checkmate by the evaluation at the
/// free knight's root, a score of its own rather than a prefix.
const STOPPING_UNDER_THE_TABLES: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 after 0 \
     earlier positions at depth 1: the search scores cp 128, the reference cp 85";
const BROKEN_UNDER_THE_TABLES: [&str; 4] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: the search scores b1c3 cp -236, the reference cp -3",
    "7k/q7/8/8/8/8/8/R6K w - - 0 1 after 0 earlier positions at depth 2: \
     the search scores a1b1 cp -499, the reference cp -935",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 after 0 earlier positions at depth 1: \
     the search scores g2g4 cp 33, the reference cp -85",
    "7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1 after 0 earlier positions at depth 3: \
     the search scores a1a7 cp 1589, the reference cp 1594",
];

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn with_cutoffs_past_the_horizon_the_reference_scores_the_small_corpus_the_same() -> TestResult {
    for case in small_corpus()? {
        let description = format!(
            "{} after {} earlier positions at depth {}",
            case.position.to_fen(),
            case.earlier.len(),
            case.depth
        );
        let with_cutoffs = reference(
            case.draws,
            Horizon::LookPastWithCutoffs,
            &case.earlier,
            &case.position,
            case.depth,
        );
        let without = reference(
            case.draws,
            Horizon::LookPast,
            &case.earlier,
            &case.position,
            case.depth,
        );
        assert!(
            with_cutoffs.minimax.root_moves == without.minimax.root_moves,
            "root moves of {description}"
        );
        assert!(
            with_cutoffs.minimax.score == without.minimax.score,
            "score of {description}"
        );
    }
    Ok(())
}

/// The reference standing in for the search, with the score of d1d5, a root
/// move it does not choose, changed to `cp -9999` (the review of pull request
/// #223). The comparison under either form of the reference sees it.
#[test]
fn a_wrong_score_for_an_unchosen_root_move_fails() -> TestResult {
    wrong_score_for_an_unchosen_root_move("cp -100")
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): the reference
/// scores d1d5 cp -87 (reference.py `--past-the-horizon
/// --evaluation=tables`).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_wrong_score_for_an_unchosen_root_move_fails_under_the_tables() -> TestResult {
    wrong_score_for_an_unchosen_root_move("cp -87")
}

fn wrong_score_for_an_unchosen_root_move(reference: &str) -> TestResult {
    const QUEEN: &str = "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1";
    let honest = standing_in(Draws::ByRule, Horizon::LookPast);
    let wrong = move |earlier: &[Position], position: &Position, depth, requested| {
        honest(earlier, position, depth, requested).map(|mut result| {
            for (score, moves) in &mut result.variations {
                if moves.first().copied().map(move_text).as_deref() == Some("d1d5") {
                    *score = Score::Centipawns(-9999);
                }
            }
            result
        })
    };
    let position = Position::from_fen(QUEEN)?;
    for horizon in [Horizon::LookPast, Horizon::LookPastWithCutoffs] {
        assert_eq!(
            compare(&honest, Draws::ByRule, horizon, &[], &position, 1),
            Ok(())
        );
        assert_eq!(
            compare(&wrong, Draws::ByRule, horizon, &[], &position, 1),
            Err(format!(
                "{QUEEN} after 0 earlier positions at depth 1: \
                 the search scores d1d5 cp -9999, the reference {reference}"
            )),
            "{horizon:?}"
        );
    }
    Ok(())
}

/// The review of pull request #225: on a root given after earlier positions,
/// a search whose variations each carry the reference's score fails when it
/// lists them worst first, or when its result's score is not the first
/// variation's, as `check_best_first` of the draw comparisons failed before.
#[test]
fn variations_out_of_order_fail_on_a_root_with_history() -> TestResult {
    let case = small_corpus()?
        .into_iter()
        .find(|case| {
            !case.earlier.is_empty() && {
                let answer = reference(
                    case.draws,
                    Horizon::LookPast,
                    &case.earlier,
                    &case.position,
                    case.depth,
                );
                let first = answer.minimax.root_moves.first().map(|&(_, score)| score);
                answer
                    .minimax
                    .root_moves
                    .iter()
                    .any(|&(_, score)| Some(score) != first)
            }
        })
        .ok_or("no root with history and two scores")?;
    let honest = standing_in(case.draws, Horizon::LookPast);
    let check = |search: &Search| {
        compare(
            search,
            case.draws,
            Horizon::LookPast,
            &case.earlier,
            &case.position,
            case.depth,
        )
    };
    assert_eq!(check(&honest), Ok(()));
    let reversed = move |earlier: &[Position], position: &Position, depth, requested: NonZeroU8| {
        honest(earlier, position, depth, requested).map(|mut result| {
            if requested.get() > 1 {
                result.variations.reverse();
            }
            result
        })
    };
    let error = check(&reversed).err().ok_or("reversed variations passed")?;
    assert!(error.contains(" comes before "), "{error}");
    let other_score =
        move |earlier: &[Position], position: &Position, depth, requested: NonZeroU8| {
            honest(earlier, position, depth, requested).map(|mut result| {
                if requested.get() > 1
                    && let Some((worst, _)) = result.variations.last()
                {
                    result.score = *worst;
                }
                result
            })
        };
    let error = check(&other_score)
        .err()
        .ok_or("a wrong result score passed")?;
    assert!(error.contains("but the first variation scores"), "{error}");
    Ok(())
}

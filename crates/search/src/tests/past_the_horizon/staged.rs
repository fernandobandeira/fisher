#![cfg(test)]
//! Staged for fisher-esh.5: every finished depth of the exported search, with
//! a table of no entries, against the reference that looks past the horizon
//! (D140): the score, the chosen root move, the node count, the replay of the
//! principal variation past the horizon and the score of every prefix of it.
//!
//! The reference plays every move, and past the horizon that is too slow for
//! a position with many pieces: perft position 2 at depth 1 did not finish its
//! first root move in six minutes. So the corpus splits in two:
//!
//! - `visit_small_corpus`: the positions of the comparison corpus where the
//!   reference without cutoffs finishes, the staged exchanges, the roots of
//!   `draws::staged` given after their earlier positions, and the roots of
//!   `draws::second_occurrence` with D121. Staged for fisher-esh.5.
//! - The rest of `visit_comparison_corpus`, against the reference with
//!   cutoffs past the horizon, which gives the same scores and plays fewer
//!   moves. That awaits the owner's decision (D140).

use std::error::Error;

use rules::Position;

use super::{Draws, Search, compare, exported, standing_in};
use crate::tests::{
    comparison::{EXAMPLES, visit_comparison_corpus},
    draws::{game_after, second_occurrence::CHOSEN, staged::ROOTS},
    plain_minimax::{Breakage, Horizon},
};

type TestResult = Result<(), Box<dyn Error>>;

/// A root after its earlier positions, the draws that apply, and a depth.
struct Case {
    earlier: Vec<Position>,
    position: Position,
    draws: Draws,
    depth: u8,
}

/// The cases where the reference without cutoffs finishes in every build.
fn small_corpus() -> Result<Vec<Case>, Box<dyn Error>> {
    let mut cases = Vec::new();
    let mut alone = |fen: &str, depths: &[u8]| -> TestResult {
        let position = Position::from_fen(fen)?;
        for &depth in depths {
            cases.push(Case {
                earlier: Vec::new(),
                position,
                draws: Draws::ByRule,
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
            draws: Draws::ByRule,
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

/// The first error of every case of the small corpus, or "" where it passes.
fn small_corpus_errors(search: &Search) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(small_corpus()?
        .iter()
        .map(|case| {
            compare(
                search,
                case.draws,
                Horizon::LookPast,
                &case.earlier,
                &case.position,
                case.depth,
            )
            .err()
            .unwrap_or_default()
        })
        .collect())
}

/// The errors of the small corpus, those that are not "", with the
/// reference standing in for the search under `horizon`. The reference's
/// draws follow each case.
fn errors_standing_in(horizon: Horizon) -> Result<Vec<String>, Box<dyn Error>> {
    let cases = small_corpus()?;
    let mut errors = Vec::new();
    for case in &cases {
        let search = standing_in(case.draws, horizon);
        if let Err(error) = compare(
            &search,
            case.draws,
            Horizon::LookPast,
            &case.earlier,
            &case.position,
            case.depth,
        ) {
            errors.push(error);
        }
    }
    Ok(errors)
}

#[test]
fn the_reference_passes_the_comparison_on_the_small_corpus() -> TestResult {
    assert_eq!(errors_standing_in(Horizon::LookPast)?, Vec::<String>::new());
    Ok(())
}

/// The first case the reference under `horizon` fails, and how many fail.
fn first_and_count(horizon: Horizon) -> Result<(String, usize), Box<dyn Error>> {
    let errors = errors_standing_in(horizon)?;
    Ok((errors.first().cloned().unwrap_or_default(), errors.len()))
}

#[test]
fn stopping_at_the_horizon_fails_the_comparison_on_the_small_corpus() -> TestResult {
    let (first, count) = first_and_count(Horizon::Material)?;
    assert_eq!((first.as_str(), count), STOPPING);
    Ok(())
}

/// The first case the reference that stops at the horizon fails, and how
/// many fail.
const STOPPING: (&str, usize) = (
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1: principal variation ends in check after 1 plies, \
     where the side to move may not stand pat",
    13,
);

#[test]
fn every_broken_reference_fails_the_comparison_on_the_small_corpus() -> TestResult {
    let failures = Breakage::ALL
        .into_iter()
        .map(|breakage| first_and_count(Horizon::Broken(breakage)))
        .collect::<Result<Vec<_>, _>>()?;
    let failures: Vec<_> = failures
        .iter()
        .map(|(first, count)| (first.as_str(), *count))
        .collect();
    assert_eq!(failures, BROKEN);
    Ok(())
}

/// For each broken reference of `Breakage::ALL`, the first case it fails and
/// how many fail.
const BROKEN: [(&str, usize); 4] = [
    (
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 after 0 earlier positions at depth 1: \
         the search scores cp 400, the reference cp 100",
        2,
    ),
    (
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1: principal variation ends in check after 1 plies, \
         where the side to move may not stand pat",
        6,
    ),
    (
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 after 0 earlier positions at depth 3: \
         the search chooses e2e3, not one of b4f4",
        7,
    ),
    (
        "7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1 at depth 3: after g6c6, 2 plies into the variation, \
         the reference scores mate 2, not cp 1500",
        5,
    ),
];

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_search_passes_the_comparison_on_the_small_corpus() -> TestResult {
    let errors: Vec<_> = small_corpus_errors(&exported)?
        .into_iter()
        .filter(|error| !error.is_empty())
        .collect();
    assert_eq!(errors, Vec::<String>::new());
    Ok(())
}

#[test]
#[ignore = "the owner's decision (D140): the reference with cutoffs past the horizon; \
            run in release mode"]
fn the_search_passes_the_comparison_on_the_whole_corpus_with_cutoffs_past_the_horizon() -> TestResult
{
    visit_comparison_corpus(|position, depth| {
        compare(
            &exported,
            Draws::ByRule,
            Horizon::LookPastWithCutoffs,
            &[],
            position,
            depth,
        )
        .map_err(Into::into)
    })
}

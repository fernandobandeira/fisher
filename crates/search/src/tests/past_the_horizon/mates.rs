#![cfg(test)]
//! The mates in two of `expectations/mate-in-two.tsv` at depth 3 (D147).
//! The checkmate stands on the horizon, three plies from the root, so a
//! search that looks past it finds the published move with `mate 2`, a mate
//! of three plies. Today the search needs depth 4.

use std::error::Error;

use rules::Position;

use super::{Search, exported, one_variation, standing_in};
use crate::{
    Score,
    tests::{
        comparison::move_text,
        draws::uci_score,
        mate_in_two,
        plain_minimax::{Breakage, Horizon},
    },
};

use super::Draws;

type TestResult = Result<(), Box<dyn Error>>;

/// A checkmate three plies from the root, for the root's side to move.
const MATE_IN_TWO: Score = Score::Mate {
    plies: 3,
    winning: true,
};

/// At depth 3 the search chooses `published` and scores `mate 2`.
fn check_mate(search: &Search, id: &str, fen: &str, published: &str) -> Result<(), String> {
    let position = Position::from_fen(fen).map_err(|error| error.to_string())?;
    let result = one_variation(search, &[], &position, 3)
        .ok_or_else(|| format!("{id}: no finished depth"))?;
    let chosen = result.best_move.map(move_text).unwrap_or_default();
    if result.score != MATE_IN_TWO || chosen != published {
        return Err(format!(
            "{id} at depth 3: {chosen} {}, not {published} mate 2",
            uci_score(result.score)
        ));
    }
    Ok(())
}

/// A rook mate in two small enough for the reference without cutoffs in
/// every build (`expectations/go-mate/`): d3c4, a5a4 forced, f6a6.
const ROOK_MATE: (&str, &str, &str) = ("rook mate", "8/8/5R2/k7/8/3K4/8/8 w - - 0 1", "d3c4");

#[test]
fn the_reference_finds_a_rook_mate_in_two_at_depth_three() {
    let (id, fen, published) = ROOK_MATE;
    let reference = standing_in(Draws::ByRule, Horizon::LookPast);
    assert_eq!(check_mate(&reference, id, fen, published), Ok(()));
}

#[test]
fn stopping_at_the_horizon_misses_the_rook_mate_at_depth_three() {
    misses_the_rook_mate("rook mate at depth 3: d3c2 cp 500, not d3c4 mate 2");
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): stopping at the
/// horizon, d3c4 is best alone at cp 546 to depth 3, where the material
/// count tied twenty moves at cp 500 (expectations/searchmoves/reference.py
/// `--evaluation=tables`, without `--past-the-horizon`). It chooses the
/// published move and still misses the mate.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn stopping_at_the_horizon_misses_the_rook_mate_at_depth_three_under_the_tables() {
    misses_the_rook_mate("rook mate at depth 3: d3c4 cp 546, not d3c4 mate 2");
}

fn misses_the_rook_mate(error: &str) {
    let (id, fen, published) = ROOK_MATE;
    let reference = standing_in(Draws::ByRule, Horizon::Material);
    assert_eq!(
        check_mate(&reference, id, fen, published),
        Err(error.to_owned())
    );
}

#[test]
fn every_broken_reference_is_seen_by_the_rook_mate() {
    broken_references_seen_by_the_rook_mate(&BROKEN);
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3). The three
/// breakages that keep a checkmate's score still find the mate. Scoring the
/// checkmate by the evaluation, d3c4 is best alone at cp 546 to depth 3: a
/// copy of expectations/searchmoves/reference.py `--past-the-horizon
/// --evaluation=tables` whose `past_the_horizon` returns the evaluation of a
/// checkmated position gives it (the README of
/// expectations/piece-square-tables/ has the copy), where the material count
/// tied twenty moves at cp 500.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn every_broken_reference_is_seen_by_the_rook_mate_under_the_tables() {
    broken_references_seen_by_the_rook_mate(&[
        "",
        "",
        "",
        "rook mate at depth 3: d3c4 cp 546, not d3c4 mate 2",
    ]);
}

fn broken_references_seen_by_the_rook_mate(expected: &[&str; 4]) {
    let (id, fen, published) = ROOK_MATE;
    let errors: Vec<_> = Breakage::ALL
        .into_iter()
        .map(|breakage| {
            let reference = standing_in(Draws::ByRule, Horizon::Broken(breakage));
            check_mate(&reference, id, fen, published)
                .err()
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(errors, expected);
}

/// What each broken reference of `Breakage::ALL` gives for the rook mate:
/// only scoring the checkmate on the horizon by material misses it.
const BROKEN: [&str; 4] = [
    "",
    "",
    "",
    "rook mate at depth 3: d3c2 cp 500, not d3c4 mate 2",
];

/// Every published mate in two, the first error of each, or "" where it is
/// found.
fn errors(search: &Search) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(mate_in_two::records()?
        .iter()
        .map(|record| {
            check_mate(search, record.id, record.fen, record.published_move)
                .err()
                .unwrap_or_default()
        })
        .collect())
}

#[test]
#[ignore = "run in release mode in the weekly published suite: 385 s here, 702 s on the \
            Ubuntu runner (D152)"]
fn the_reference_finds_every_published_mate_in_two_at_depth_three() -> TestResult {
    let errors = errors(&standing_in(Draws::ByRule, Horizon::LookPastWithCutoffs))?;
    assert_eq!(errors.len(), 100);
    assert!(errors.iter().all(String::is_empty), "{errors:?}");
    Ok(())
}

#[test]
fn the_search_finds_every_published_mate_in_two_at_depth_three() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(235_693, 36_479);
    let errors = errors(&exported)?;
    assert_eq!(errors.len(), 100);
    assert!(errors.iter().all(String::is_empty), "{errors:?}");
    Ok(())
}

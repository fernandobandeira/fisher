#![cfg(test)]
//! Compares the search that `search` exports with plain minimax, on the
//! corpus of fisher-4yn. Plain minimax supplies every expected value here.

mod hash_size;

use crate::play_legal_move;

use std::error::Error;

use rules::{Move, Position, Promotion};

use super::{
    mate_in_two,
    perft::records,
    plain_minimax::{PlainMinimax, plain_minimax},
    principal_variation::MATE_SCORE,
};
use crate::{Score, SearchResult};

type TestResult = Result<(), Box<dyn Error>>;

pub(super) fn assert_score_and_best_move(
    result: &SearchResult,
    expected: &PlainMinimax,
    case: &str,
) {
    assert_eq!(result.score, expected.score, "score of {case}");
    assert!(
        result.best_move.map_or_else(
            || expected.root_moves.is_empty(),
            |best_move| expected.root_moves.contains(&(best_move, expected.score))
        ),
        "chosen root move {:?} of {case} is not an equal best move",
        result.best_move.map(move_text)
    );
}

/// Plays the principal variation one move at a time. After each move, plain
/// minimax searches what is left of the depth, and its score, seen from the
/// root, must equal the score the search reported. A variation that reaches
/// the score through a reply worse than the best one fails here.
pub(super) fn check_each_prefix(
    root: &Position,
    depth: u8,
    score: Score,
    variation: &[Move],
) -> Result<(), String> {
    let mut position = *root;
    for (ply, &movement) in (1_u8..).zip(variation) {
        let text = move_text(movement);
        if !position.legal_moves().contains(&movement) {
            return Err(format!(
                "{}: {text} is not legal after {} plies",
                root.to_fen(),
                ply - 1
            ));
        }
        position = play_legal_move(&position, movement);
        let remaining = depth.checked_sub(ply).ok_or_else(|| {
            format!(
                "{}: the principal variation exceeds depth {depth}",
                root.to_fen()
            )
        })?;
        let from_root = seen_from_root(plain_minimax(&position, remaining).score, ply);
        if from_root != score {
            return Err(format!(
                "{} at depth {depth}: after {text}, {ply} plies into the principal variation, \
                 plain minimax scores {from_root:?}, not {score:?}",
                root.to_fen()
            ));
        }
    }
    Ok(())
}

/// Turns a score from the side to move `ply` plies after the root into a score
/// from the root's color, counting those plies in the distance to checkmate.
pub(super) fn seen_from_root(score: Score, ply: u8) -> Score {
    let same_color = ply.is_multiple_of(2);
    match score {
        Score::Centipawns(value) => Score::Centipawns(if same_color { value } else { -value }),
        Score::Mate { plies, winning } => Score::Mate {
            plies: plies.saturating_add(ply),
            winning: winning == same_color,
        },
    }
}

pub(super) fn score_value(score: Score) -> i32 {
    match score {
        Score::Centipawns(value) => value,
        Score::Mate { plies, winning } => {
            let value = MATE_SCORE - i32::from(plies);
            if winning { value } else { -value }
        }
    }
}

pub(super) fn move_text(movement: Move) -> String {
    let promotion = match movement.promotion() {
        Some(Promotion::Knight) => "n",
        Some(Promotion::Bishop) => "b",
        Some(Promotion::Rook) => "r",
        Some(Promotion::Queen) => "q",
        None => "",
    };
    format!("{}{}{promotion}", movement.from(), movement.to())
}

fn visit_at_depths(
    fen: &str,
    depths: impl IntoIterator<Item = u8>,
    visit: &mut impl FnMut(&Position, u8) -> TestResult,
) -> TestResult {
    let position = Position::from_fen(fen)?;
    for depth in depths {
        visit(&position, depth)?;
    }
    Ok(())
}

/// Every position of a walk of twelve plies from the starting position, each
/// move picked by a seeded generator from fisher's own legal moves.
pub(super) fn seeded_walk(mut seed: u64) -> Result<Vec<Position>, Box<dyn Error>> {
    let mut position = Position::starting();
    let mut walk = Vec::new();
    for _ in 0..12 {
        let moves = position.legal_moves();
        if moves.is_empty() {
            break;
        }
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let index = usize::try_from((seed >> 32) % u64::try_from(moves.len())?)?;
        position = play_legal_move(&position, *moves.get(index).ok_or("missing legal move")?);
        walk.push(position);
    }
    Ok(walk)
}

/// The positions of the examples reasoned by hand in `tests/search.rs`.
pub(super) const EXAMPLES: [&str; 8] = [
    // A free capture.
    "7k/q7/8/8/8/8/8/R6K w - - 0 1",
    // A free capture with a reply that captures nothing.
    "7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1",
    // A capture that allows a recapture.
    "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1",
    // A capture that stalemates.
    "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1",
    // Checkmated roots.
    "k7/1Q6/2K5/8/8/8/8/8 b - - 0 1",
    "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1",
    // A stalemated root.
    "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
    // Mate in one.
    "k7/8/1QK5/8/8/8/8/8 w - - 0 1",
];

/// The corpus exercised on every commit by the plain minimax comparison.
/// The deeper release-only cases below are run separately.
pub(super) fn visit_comparison_corpus(
    mut visit: impl FnMut(&Position, u8) -> TestResult,
) -> TestResult {
    visit_perft_positions(&mut visit)?;
    visit_seeded_walks(&mut visit)?;
    visit_examples(&mut visit)?;
    visit_open_scores(&mut visit)?;
    visit_published_mate_in_two(&mut visit)?;
    visit_published_mates_on_the_horizon(&mut visit)
}

fn visit_perft_positions(visit: &mut impl FnMut(&Position, u8) -> TestResult) -> TestResult {
    for record in records()? {
        visit_at_depths(record.fen, 1..=3, visit)?;
    }
    Ok(())
}

fn visit_seeded_walks(visit: &mut impl FnMut(&Position, u8) -> TestResult) -> TestResult {
    for seed in 1..=3 {
        for position in seeded_walk(seed)? {
            for depth in 1..=2 {
                visit(&position, depth)?;
            }
        }
    }
    Ok(())
}

fn visit_examples(visit: &mut impl FnMut(&Position, u8) -> TestResult) -> TestResult {
    for fen in EXAMPLES {
        visit_at_depths(fen, 1..=3, visit)?;
    }
    Ok(())
}

/// The positions where a transcript leaves the score open. The transcript
/// runner reads the same file and requires a position there for every
/// `{score}` at depths 1 to 4.
const OPEN_SCORES: &str = include_str!("../../../../verification/fixtures/open-scores.txt");

fn visit_open_scores(visit: &mut impl FnMut(&Position, u8) -> TestResult) -> TestResult {
    let mut positions = 0;
    for fen in OPEN_SCORES.lines() {
        if fen.is_empty() || fen.starts_with('#') {
            continue;
        }
        visit_at_depths(fen, 1..=4, visit)?;
        positions += 1;
    }
    assert!(positions > 0, "open-scores.txt lists no position");
    Ok(())
}

fn visit_published_mate_in_two(visit: &mut impl FnMut(&Position, u8) -> TestResult) -> TestResult {
    let records = mate_in_two::records()?;
    let record = records
        .iter()
        .find(|record| record.id == "000Zo")
        .ok_or("missing puzzle 000Zo")?;
    visit_at_depths(record.fen, [4], visit)
}

fn visit_published_mates_on_the_horizon(
    visit: &mut impl FnMut(&Position, u8) -> TestResult,
) -> TestResult {
    // At depth 3 the checkmate lies on the horizon, where the stopping
    // reference uses the evaluation.
    for record in mate_in_two::records()?.into_iter().take(10) {
        visit_at_depths(record.fen, [3], visit)?;
    }
    Ok(())
}

fn all_published_mate_records() -> Result<Vec<mate_in_two::Record>, String> {
    let records = mate_in_two::records()?;
    // The published table is documented as containing 100 positions.
    assert_eq!(records.len(), 100);
    Ok(records)
}

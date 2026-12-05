#![cfg(test)]

//! The staged evaluations of fisher-b2e.2 (fisher-r6y D162, D163 and the
//! first claim of D165): fisher's evaluation equals `PeSTO`'s published tables,
//! read through the staged data file, on positions nobody picked and on
//! examples counted by hand.
//!
//! The values are in `expectations/piece-square-tables/`, which says where
//! they come from: `evaluations.tsv` (the 300 positions of
//! `strength/ordering-sample.tsv` and the 2,000 of
//! `strength/series-openings.epd`, by the Python evaluation) and
//! `counted.tsv` (counted by hand). Nothing here came from fisher.
//!
//! The check of fisher's evaluation is ignored until fisher-b2e.4 activates
//! it. The checks that run now hold the same comparison to account: the
//! shakmaty evaluation that the principal variation replay reads from the
//! data file meets every staged value, and each broken copy of it fails.

use std::error::Error;

use rules::Position;
use shakmaty::{CastlingMode, Chess, fen::Fen};

use super::{
    draws::data_lines,
    principal_variation::piece_square_tables::{self, PESTO, Reading, from_a8},
};

const EVALUATIONS: &str =
    include_str!("../../../../expectations/piece-square-tables/evaluations.tsv");
const COUNTED: &str = include_str!("../../../../expectations/piece-square-tables/counted.tsv");

/// A staged value: where it comes from, the position, and its evaluation
/// for the side to move.
struct Staged {
    label: String,
    fen: &'static str,
    evaluation: i32,
}

fn staged() -> Result<Vec<Staged>, Box<dyn Error>> {
    let mut values = Vec::new();
    for fields in data_lines(EVALUATIONS) {
        let [source, line, fen, evaluation] = fields[..] else {
            return Err(format!("evaluations.tsv: bad row {fields:?}").into());
        };
        values.push(Staged {
            label: format!("{source}:{line}"),
            fen,
            evaluation: evaluation.parse()?,
        });
    }
    for fields in data_lines(COUNTED) {
        let [name, fen, evaluation] = fields[..] else {
            return Err(format!("counted.tsv: bad row {fields:?}").into());
        };
        values.push(Staged {
            label: name.to_owned(),
            fen,
            evaluation: evaluation.parse()?,
        });
    }
    Ok(values)
}

/// Every staged value that `evaluate` misses, as "label: FEN: staged, got".
fn misses(
    evaluate: impl Fn(&'static str) -> Result<i32, Box<dyn Error>>,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut missed = Vec::new();
    for value in staged()? {
        let got = evaluate(value.fen)?;
        if got != value.evaluation {
            missed.push(format!(
                "{}: {}: staged {}, got {got}",
                value.label, value.fen, value.evaluation
            ));
        }
    }
    Ok(missed)
}

fn chess(fen: &str) -> Result<Chess, Box<dyn Error>> {
    Ok(fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?)
}

/// The shakmaty evaluation of the replay, read by `reading`: `PESTO`, or one
/// of the broken copies below.
fn replay_evaluation(reading: Reading) -> impl Fn(&'static str) -> Result<i32, Box<dyn Error>> {
    move |fen| Ok(piece_square_tables::evaluation_by(&chess(fen)?, reading)?)
}

/// A Black piece reads the square turned half round the board (a1 reads h8)
/// instead of the square mirrored from rank to rank.
const BLACK_ROTATED: Reading = Reading {
    black_entry: |square| 63 - from_a8(square),
    ..PESTO
};

/// The game phase is not capped at its maximum.
const PHASE_UNCAPPED: Reading = Reading {
    capped: false,
    ..PESTO
};

/// The division floors instead of rounding toward zero.
const FLOORED: Reading = Reading {
    divide: i32::div_euclid,
    ..PESTO
};

/// The endgame values and tables are ignored: the evaluation is the opening
/// score.
const ENDGAME_IGNORED: Reading = Reading {
    endgame: false,
    ..PESTO
};

/// fisher's own evaluation of the position. fisher-b2e.4 points this at the
/// evaluation by `PeSTO`'s tables when it activates the check below.
fn fisher_evaluation(fen: &'static str) -> Result<i32, Box<dyn Error>> {
    Ok(crate::material(&Position::from_fen(fen)?))
}

#[test]
fn every_position_nobody_picked_and_every_counted_example_is_staged() -> Result<(), Box<dyn Error>>
{
    let values = staged()?;
    let sample = values
        .iter()
        .filter(|value| value.label.starts_with("ordering-sample:"));
    let openings = values
        .iter()
        .filter(|value| value.label.starts_with("series-openings:"));
    assert_eq!(sample.count(), 300);
    assert_eq!(openings.count(), 2_000);
    assert_eq!(values.len(), 2_309);
    Ok(())
}

#[test]
fn the_replay_s_evaluation_meets_every_staged_value() -> Result<(), Box<dyn Error>> {
    let missed = misses(replay_evaluation(PESTO))?;
    assert!(missed.is_empty(), "{}", missed.join("\n"));
    Ok(())
}

/// The broken copy `reading`, called `name`, misses a staged value, and
/// every example counted by hand named in `counted`.
fn assert_caught(name: &str, reading: Reading, counted: &[&str]) -> Result<(), Box<dyn Error>> {
    let missed = misses(replay_evaluation(reading))?;
    assert!(!missed.is_empty(), "{name} meets every staged value");
    for example in counted {
        let prefix = format!("{example}: ");
        assert!(
            missed.iter().any(|miss| miss.starts_with(&prefix)),
            "{name} meets the counted example {example}"
        );
    }
    Ok(())
}

#[test]
fn a_black_piece_on_the_square_turned_half_round_fails_the_staged_values()
-> Result<(), Box<dyn Error>> {
    assert_caught(
        "BLACK_ROTATED",
        BLACK_ROTATED,
        &[
            "mirrored-white",
            "mirrored-colors-black",
            "kings-and-pawns-white",
        ],
    )
}

#[test]
fn a_game_phase_left_above_its_maximum_fails_the_staged_values() -> Result<(), Box<dyn Error>> {
    assert_caught("PHASE_UNCAPPED", PHASE_UNCAPPED, &["phase-above-maximum"])
}

#[test]
fn a_division_that_floors_fails_the_staged_values() -> Result<(), Box<dyn Error>> {
    assert_caught("FLOORED", FLOORED, &["negative-mix", "mirrored-black"])
}

#[test]
fn an_evaluation_that_ignores_the_endgame_table_fails_the_staged_values()
-> Result<(), Box<dyn Error>> {
    assert_caught(
        "ENDGAME_IGNORED",
        ENDGAME_IGNORED,
        &["kings-and-pawns-white", "negative-mix"],
    )
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn fisher_s_evaluation_meets_every_staged_value() -> Result<(), Box<dyn Error>> {
    let missed = misses(fisher_evaluation)?;
    assert!(missed.is_empty(), "{}", missed.join("\n"));
    Ok(())
}

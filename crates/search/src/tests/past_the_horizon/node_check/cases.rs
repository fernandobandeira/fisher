#![cfg(test)]
use std::error::Error;

use rules::Position;

use super::{Below, Draws, Game, Variations, variations};
use crate::tests::draws::{data_lines, game_after};

const CASES: &str = include_str!(
    "../../../../../../verification/expectations/past-the-horizon/node-check/iteration-17/cases.tsv"
);
const OUTSIDE: &str = include_str!(
    "../../../../../../verification/expectations/past-the-horizon/node-check/outside.tsv"
);
const SAME_POSITION: &str = include_str!(
    "../../../../../../verification/expectations/past-the-horizon/node-check/same-position.tsv"
);

pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) earlier: Vec<Position>,
    pub(super) root: Position,
    pub(super) depth: u8,
    pub(super) expected: Variations,
}

impl Case {
    pub(super) fn game(&self) -> Game<'_> {
        Game {
            draws: Draws::SecondOccurrence,
            earlier: &self.earlier,
            root: &self.root,
        }
    }
}

fn staged_variations(name: &str) -> Result<Variations, Box<dyn Error>> {
    macro_rules! staged {
        ($case:literal) => {
            include_str!(concat!(
                "../../../../../../verification/expectations/past-the-horizon/node-check/variations/",
                $case,
                ".tsv"
            ))
        };
    }
    let text = match name {
        "fortress-depth-4" => staged!("fortress-depth-4"),
        "fortress-depth-6" => staged!("fortress-depth-6"),
        "fortress-after-a-return-depth-6" => staged!("fortress-after-a-return-depth-6"),
        "fortress-black-to-move-depth-3" => staged!("fortress-black-to-move-depth-3"),
        "fortress-black-to-move-depth-5" => staged!("fortress-black-to-move-depth-5"),
        "promotion-depth-1" => staged!("promotion-depth-1"),
        "promotion-depth-2" => include_str!(
            "../../../../../../verification/expectations/past-the-horizon/node-check/iteration-17/variations/promotion-depth-2.tsv"
        ),
        "checkmate-on-the-hundredth-ply-depth-2" => {
            staged!("checkmate-on-the-hundredth-ply-depth-2")
        }
        "halfmove-clock-of-100-at-the-root-depth-2" => {
            staged!("halfmove-clock-of-100-at-the-root-depth-2")
        }
        "third-occurrence-at-the-root-depth-1" => staged!("third-occurrence-at-the-root-depth-1"),
        "last-pawn-depth-3" => include_str!(
            "../../../../../../verification/expectations/past-the-horizon/node-check/iteration-17/variations/last-pawn-depth-3.tsv"
        ),
        _ => return Err(format!("unknown case {name}").into()),
    };
    let mut found = Variations::new();
    for fields in data_lines(text) {
        let [variation, below] = fields.as_slice() else {
            return Err(format!("{name}: expected variation and what follows it").into());
        };
        let below = match *below {
            "moves" => Below::Moves,
            "only-quiet-moves" => Below::OnlyQuietMoves,
            "every-capture-loses" => Below::EveryCaptureLoses,
            "checkmate" => Below::Checkmate,
            "stalemate" => Below::Stalemate,
            "third-occurrence" => Below::ThirdOccurrence,
            "halfmove-clock" => Below::HalfmoveClock,
            "insufficient-material" => Below::InsufficientMaterial,
            "second-occurrence" => Below::SecondOccurrence,
            _ => return Err(format!("{name}: unknown stop {below}").into()),
        };
        assert_eq!(
            found.insert((*variation).to_owned(), below),
            None,
            "{name}: {variation}"
        );
    }
    Ok(found)
}

pub(super) fn cases() -> Result<Vec<Case>, Box<dyn Error>> {
    data_lines(CASES)
        .map(|fields| {
            let [name, fen, moves, depth, count, deepest, ..] = fields.as_slice() else {
                return Err("invalid staged case".into());
            };
            let (earlier, root) = game_after(fen, moves)?;
            let expected = staged_variations(name)?;
            assert_eq!(expected.len(), count.parse::<usize>()?, "{name}");
            assert_eq!(
                expected
                    .keys()
                    .map(|variation| variation.split_whitespace().count())
                    .max(),
                Some(deepest.parse()?),
                "{name}",
            );
            Ok(Case {
                name,
                earlier,
                root,
                depth: depth.parse()?,
                expected,
            })
        })
        .collect()
}

#[test]
fn every_staged_variation_and_stop_agrees_with_plain_minimax() -> Result<(), Box<dyn Error>> {
    let cases = cases()?;
    for case in &cases {
        let actual = variations(
            Draws::SecondOccurrence,
            &case.earlier,
            &case.root,
            case.depth,
        );
        same_variations(case.name, "expected", &case.expected, &actual);
        same_variations(case.name, "observed", &actual, &case.expected);
    }
    assert_eq!(cases.len(), 11);
    assert_eq!(
        cases.iter().map(|case| case.expected.len()).sum::<usize>(),
        1790
    );
    for fields in data_lines(OUTSIDE) {
        let [name, variation, reason] = fields.as_slice() else {
            return Err("invalid variation outside the reference".into());
        };
        let case = cases
            .iter()
            .find(|case| case.name == *name)
            .ok_or("unknown case")?;
        assert!(
            !case.expected.contains_key(*variation),
            "{name}: {variation}, {reason}"
        );
    }
    let fortress = cases
        .iter()
        .find(|case| case.name == "fortress-depth-4")
        .ok_or("missing fortress")?;
    for fields in data_lines(SAME_POSITION) {
        let [fen, variation] = fields.as_slice() else {
            return Err("invalid variation reaching the same position".into());
        };
        assert!(fortress.expected.contains_key(*variation), "{variation}");
        let (_, reached) = game_after(&fortress.root.to_fen(), variation)?;
        assert_eq!(reached.to_fen(), *fen, "{variation}");
    }
    Ok(())
}

fn same_variations(name: &str, what: &str, left: &Variations, right: &Variations) {
    for (variation, stop) in left {
        assert_eq!(
            right.get(variation),
            Some(stop),
            "{name}: {what} path {variation}"
        );
    }
}

#[test]
fn the_search_obeys_the_node_check_on_the_staged_cases() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        super::super::compare(
            &super::super::exported,
            Draws::SecondOccurrence,
            crate::tests::plain_minimax::Horizon::LookPast,
            &case.earlier,
            &case.root,
            case.depth,
        )
        .map_err(|error| format!("{}: {error}", case.name))?;
    }
    Ok(())
}

#[test]
fn observing_the_search_rejects_a_missing_staged_variation() -> Result<(), Box<dyn Error>> {
    let mut case = cases()?
        .into_iter()
        .find(|case| case.name == "checkmate-on-the-hundredth-ply-depth-2")
        .ok_or("missing staged case")?;
    assert_eq!(case.expected.remove("a1a2"), Some(Below::HalfmoveClock));
    let error = super::observe(
        &super::super::exported,
        case.game(),
        case.depth,
        std::num::NonZeroU8::MIN,
        &case.expected,
    )
    .expect_err("observe accepted a real search with a missing staged variation");
    assert!(error.contains("a1a2 outside plain minimax"), "{error}");
    Ok(())
}

#![cfg(test)]
use std::{collections::BTreeSet, error::Error};

use shakmaty::{CastlingMode, Chess, Move, Position as _, uci::UciMove};

use super::{
    Below,
    cases::{Case, cases},
};
use crate::tests::{
    draws::{data_lines, game_after},
    horizon_eligibility::{eligible_outside_check, exchange},
    plain_minimax::chess_position,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const EXCLUDED: &str = include_str!(
    "../../../../../../verification/expectations/past-the-horizon/node-check/iteration-17/losing-captures.tsv"
);

fn position_before(case: &Case, path: &str) -> TestResult<Chess> {
    let (_, before) = game_after(&case.root.to_fen(), path)?;
    Ok(chess_position(&before))
}

fn last_move(position: &Chess, uci: &str) -> TestResult<Move> {
    Ok(uci.parse::<UciMove>()?.to_move(position)?)
}

fn parent(path: &str) -> TestResult<(&str, &str)> {
    path.rsplit_once(' ')
        .ok_or_else(|| format!("empty parent for {path}").into())
}

struct Group<'a> {
    name: &'a str,
    case: &'a str,
    excluded: &'a str,
    loss: i32,
    quiet: &'a str,
    retained: &'a str,
    value: i32,
    reason: &'a str,
}

impl<'a> Group<'a> {
    fn read(records: &[Vec<&'a str>]) -> TestResult<Self> {
        let [capture, quiet, retained] = records else {
            return Err("incomplete excluded group".into());
        };
        let [
            name,
            case,
            "left-out",
            excluded,
            loss,
            "a-losing-capture-past-the-horizon",
            "-",
        ] = capture.as_slice()
        else {
            return Err("invalid excluded capture record".into());
        };
        let [
            quiet_name,
            quiet_case,
            "left-out",
            quiet,
            "-",
            "a-quiet-move-past-the-horizon",
            "-",
        ] = quiet.as_slice()
        else {
            return Err("invalid excluded quiet record".into());
        };
        let [
            retained_name,
            retained_case,
            "played",
            retained,
            value,
            reason,
            "moves",
        ] = retained.as_slice()
        else {
            return Err("invalid retained counterexample".into());
        };
        assert_eq!((name, case), (quiet_name, quiet_case));
        assert_eq!((name, case), (retained_name, retained_case));
        Ok(Self {
            name,
            case,
            excluded,
            loss: loss.parse()?,
            quiet,
            retained,
            value: value.parse()?,
            reason,
        })
    }

    fn check_excluded(&self, case: &Case) -> TestResult {
        let (prefix, capture_text) = parent(self.excluded)?;
        let (quiet_prefix, quiet_text) = parent(self.quiet)?;
        assert_eq!(prefix, quiet_prefix, "{}", self.name);
        let position = position_before(case, prefix)?;
        let capture = last_move(&position, capture_text)?;
        let quiet = last_move(&position, quiet_text)?;
        assert!(!position.is_check());
        assert!(prefix.split_whitespace().count() >= usize::from(case.depth));
        assert!(!quiet.is_capture());
        assert!(!eligible_outside_check(&position, quiet));
        assert_eq!(exchange(&position, capture), self.loss, "{}", self.name);
        assert!(!eligible_outside_check(&position, capture));
        self.check_stop(case, prefix);
        Ok(())
    }

    fn check_stop(&self, case: &Case, prefix: &str) {
        assert_eq!(case.expected.get(prefix), Some(&Below::EveryCaptureLoses));
        assert_eq!(case.expected.get(self.excluded), None);
        assert_eq!(case.expected.get(self.quiet), None);
    }

    fn check_retained(&self, case: &Case) -> TestResult {
        let (excluded_prefix, excluded_capture) = parent(self.excluded)?;
        let (prefix, capture_text) = parent(self.retained)?;
        assert_eq!(capture_text, excluded_capture, "{}", self.name);
        let played = prefix.split_whitespace();
        let omitted = excluded_prefix.split_whitespace();
        assert_eq!(played.clone().count(), omitted.clone().count());
        assert_eq!(played.zip(omitted).filter(|(a, b)| a != b).count(), 1);
        let position = position_before(case, prefix)?;
        let capture = last_move(&position, capture_text)?;
        assert_eq!(exchange(&position, capture), self.value, "{}", self.name);
        assert!(position.is_check() || eligible_outside_check(&position, capture));
        let reason = retained_reason(position.is_check(), self.value);
        assert_eq!(self.reason, reason, "{}", self.name);
        assert_eq!(
            case.expected.get(self.retained),
            Some(&Below::Moves),
            "{}",
            self.name
        );
        Ok(())
    }
}

fn retained_reason(in_check: bool, value: i32) -> &'static str {
    if in_check {
        "every-legal-move-in-check"
    } else if value == 0 {
        "an-equal-capture"
    } else {
        "a-winning-capture"
    }
}

#[test]
fn the_nine_groups_distinguish_losing_captures_from_quiet_moves_and_plays() -> TestResult {
    let cases = cases()?;
    let records: Vec<_> = data_lines(EXCLUDED).collect();
    let mut excluded = BTreeSet::new();
    let mut stops = BTreeSet::new();
    for records in records.chunks(3) {
        let group = Group::read(records)?;
        let case = cases
            .iter()
            .find(|entry| entry.name == group.case)
            .ok_or("unknown excluded case")?;
        group.check_excluded(case)?;
        group.check_retained(case)?;
        assert!(
            excluded.insert((case.name, group.excluded.to_owned())),
            "duplicate group {}",
            group.name
        );
        stops.insert((case.name, parent(group.excluded)?.0));
    }
    assert_eq!(excluded.len(), 9);
    assert_eq!(excluded, captures_left_out(&cases)?);
    let all_stops: BTreeSet<_> = cases
        .iter()
        .flat_map(|case| {
            case.expected
                .iter()
                .filter(|(_, stop)| **stop == Below::EveryCaptureLoses)
                .map(|(path, _)| (case.name, path.as_str()))
        })
        .collect();
    assert_eq!(stops, all_stops);
    Ok(())
}

fn captures_left_out(cases: &[Case]) -> TestResult<BTreeSet<(&str, String)>> {
    let mut found = BTreeSet::new();
    for case in cases {
        for (prefix, below) in &case.expected {
            if prefix.split_whitespace().count() < usize::from(case.depth) || below.drawn() {
                continue;
            }
            let position = position_before(case, prefix)?;
            if position.is_check() {
                continue;
            }
            for capture in position.capture_moves() {
                if exchange(&position, capture) < 0 {
                    let text = UciMove::from_move(capture, CastlingMode::Standard);
                    found.insert((case.name, format!("{prefix} {text}")));
                }
            }
        }
    }
    Ok(found)
}

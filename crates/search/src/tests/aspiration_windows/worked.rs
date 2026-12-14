#![cfg(test)]
//! Chosen scores and origins exercise the same rule as the real root searches.

use super::{ResultKind, TestResult, data::WORKED};
use crate::tests::draws::data_lines;

pub(super) struct Start {
    pub(super) depth: u8,
    pub(super) requested: u8,
    pub(super) clipped: u8,
    pub(super) ranked: bool,
    /// Depth, raw score and origin of the preceding finished result in this go.
    pub(super) previous: Option<(u8, i32, &'static str)>,
}

type Attempts = Vec<((i32, i32), ResultKind)>;
type Origin = (&'static str, &'static str);
type StartChoice = (bool, &'static str);

pub(super) fn check(
    mut start: impl FnMut(Start) -> TestResult<StartChoice>,
    mut attempts: impl FnMut(i32, i32) -> TestResult<Attempts>,
    mut select: impl FnMut(Option<&'static str>, &[Origin]) -> TestResult<(Origin, StartChoice)>,
    mut selected_source: impl FnMut(&[&'static str], &'static str) -> TestResult<StartChoice>,
) -> TestResult {
    let mut failures = Vec::new();
    let mut checked_sources = false;
    for fields in data_lines(WORKED) {
        match fields.as_slice() {
            [
                "start",
                depth,
                requested,
                clipped,
                ranked,
                previous,
                narrow,
                reason,
                what,
            ] => {
                let input = Start {
                    depth: depth.parse()?,
                    requested: requested.parse()?,
                    clipped: clipped.parse()?,
                    ranked: match *ranked {
                        "yes" => true,
                        "no" => false,
                        _ => return Err("unknown rank setting".into()),
                    },
                    previous: previous_result(previous)?,
                };
                let found = start(input)?;
                let expected = (*narrow == "narrow", *reason);
                if found != expected {
                    failures.push(format!("{what}: start {found:?}, expected {expected:?}"));
                }
            }
            ["attempts", centre, score, count, sequence] => {
                let expected: Attempts = sequence
                    .split_ascii_whitespace()
                    .map(expected_attempt)
                    .collect::<TestResult<_>>()?;
                assert_eq!(
                    expected.len(),
                    count.parse::<usize>()?,
                    "worked sequence count"
                );
                let found = attempts(centre.parse()?, score.parse()?)?;
                if found != expected {
                    failures.push(format!(
                        "centre {centre}, score {score}: {found:?}, expected {expected:?}"
                    ));
                }
            }
            ["select", previous, tied, kept, origin, narrow, reason, what] => {
                let tied = tied
                    .split_ascii_whitespace()
                    .map(|entry| entry.split_once('=').ok_or("tied move has no score origin"))
                    .collect::<Result<Vec<_>, _>>()?;
                let found = select((*previous != "-").then_some(*previous), &tied)?;
                let expected = ((*kept, *origin), (*narrow == "narrow", *reason));
                if found != expected {
                    failures.push(format!("{what}: selected {found:?}, expected {expected:?}"));
                }
            }
            ["variation", sources, chosen, narrow, reason, what] => {
                let sources = variation_sources(sources, chosen, what)?;
                checked_sources = true;
                let found = selected_source(&sources, chosen)?;
                let expected = (*narrow == "narrow", *reason);
                failures.extend((found != expected).then(|| {
                    format!(
                        "{what}: selected source {chosen} gave {found:?}, expected {expected:?}"
                    )
                }));
            }
            _ => return Err(format!("bad worked line: {fields:?}").into()),
        }
    }
    assert!(
        checked_sources,
        "worked.tsv has no selected variation source cases"
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n").into())
    }
}

fn variation_sources(
    sources: &'static str,
    selected: &str,
    case: &str,
) -> TestResult<Vec<&'static str>> {
    let sources: Vec<_> = sources.split(',').collect();
    if sources.contains(&"") || (selected != "unresolved" && !sources.contains(&selected)) {
        return Err(
            format!("{case}: selected source {selected} is missing from {sources:?}").into(),
        );
    }
    Ok(sources)
}

fn previous_result(text: &'static str) -> TestResult<Option<(u8, i32, &'static str)>> {
    if text == "-" {
        return Ok(None);
    }
    let fields: Vec<_> = text.split(':').collect();
    let [depth, score, origin] = fields.as_slice() else {
        return Err(format!("bad preceding result: {text}").into());
    };
    Ok(Some((depth.parse()?, score.parse()?, origin)))
}

fn expected_attempt(text: &str) -> TestResult<((i32, i32), ResultKind)> {
    let (bounds, result) = text.split_once(':').ok_or("worked attempt has no result")?;
    let (low, high) = bounds
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .and_then(|text| text.split_once(','))
        .ok_or("bad bounds of worked attempt")?;
    Ok(((low.parse()?, high.parse()?), ResultKind::parse(result)?))
}

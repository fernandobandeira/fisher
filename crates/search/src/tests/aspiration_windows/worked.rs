#![cfg(test)]
//! Chosen scores and origins exercise the same rule as the real root searches.

use super::{
    ResultKind, TestResult,
    data::WORKED,
    decision::{Previous, Start, check_start, staged_start},
};
use crate::tests::{draws::data_lines, observer::RootReason};

type Attempts = Vec<((i32, i32), ResultKind)>;
type Origin = (&'static str, &'static str);

pub(super) fn check(
    mut start: impl FnMut(&Start) -> TestResult<RootReason>,
    mut attempts: impl FnMut(i32, i32) -> TestResult<Attempts>,
    mut select: impl FnMut(Option<&'static str>, &[Origin]) -> TestResult<(Origin, RootReason)>,
    mut selected_source: impl FnMut(&[&'static str], &'static str) -> TestResult<RootReason>,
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
                let input = start_input(depth, requested, clipped, ranked, previous)?;
                let found = start(&input)?;
                if let Err(error) = check_decision(&input, narrow, reason, &found) {
                    failures.push(format!("{what}: {error}"));
                }
            }
            ["attempts", centre, score, count, sequence] => {
                let expected = attempt_sequence(count, sequence)?;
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
                let (found, decision) = select((*previous != "-").then_some(*previous), &tied)?;
                let expected = (*kept, *origin);
                if found != expected {
                    failures.push(format!("{what}: selected {found:?}, expected {expected:?}"));
                }
                if let Err(error) = check_decision(&selected(origin), narrow, reason, &decision) {
                    failures.push(format!("{what}: {error}"));
                }
            }
            ["variation", sources, chosen, narrow, reason, what] => {
                let sources = variation_sources(sources, chosen, what)?;
                checked_sources = true;
                let found = selected_source(&sources, chosen)?;
                if let Err(error) = check_decision(&selected(chosen), narrow, reason, &found) {
                    failures.push(format!("{what}: selected source {chosen}: {error}"));
                }
            }
            _ => return Err(format!("bad worked line: {fields:?}").into()),
        }
    }
    assert!(
        checked_sources,
        "worked.tsv has no selected variation source cases"
    );
    failures
        .first()
        .map_or(Ok(()), |_| Err(failures.join("\n").into()))
}

#[test]
fn the_candidate_rejects_the_retained_placeholder_for_either_start() -> TestResult {
    use super::{data, decision::check_attempt_reason};

    let runs = data::runs()?;
    for (name, narrow, diagnostic) in [
        (
            "fail-high-fresh",
            false,
            "full bounds need an observed bypass reason",
        ),
        ("fail-high", true, "expected Narrow"),
    ] {
        let run = runs
            .iter()
            .find(|run| run.name == name)
            .ok_or("missing staged start run")?;
        let (depth, wanted) = run
            .depths
            .iter()
            .find_map(|(&depth, expected)| {
                let attempt = expected.attempts.first()?;
                (narrow == (attempt.reason == "narrow start")).then_some((depth, attempt))
            })
            .ok_or("missing staged first attempt")?;

        let depth = depth.to_string();
        let count = run.requested.get().to_string();
        let mode = if narrow { "narrow" } else { "full" };
        let input = data_lines(WORKED)
            .find_map(|fields| match fields.as_slice() {
                ["start", at, requested, clipped, "no", previous, kind, _, ..]
                    if *at == depth
                        && *requested == count
                        && *clipped == count
                        && *kind == mode =>
                {
                    Some(start_input(at, requested, clipped, "no", previous))
                }
                _ => None,
            })
            .ok_or("no worked context for the staged start")??;
        let reasons = wanted.reason.strip_prefix("full: ").unwrap_or("-");
        check_attempt_reason(&input, wanted, &staged_start(narrow, reasons)?)?;
        let Err(error) = check_attempt_reason(&input, wanted, &RootReason::Retained) else {
            return Err(
                format!("candidate accepted the retained placeholder on a {mode} start").into(),
            );
        };
        let error = error.to_string();
        assert!(
            error.contains("Retained") && error.contains(diagnostic),
            "{mode}: {error}"
        );
    }
    Ok(())
}

fn start_input(
    depth: &str,
    requested: &str,
    clipped: &str,
    ranked: &str,
    previous: &'static str,
) -> TestResult<Start> {
    Ok(Start {
        depth: depth.parse()?,
        requested: requested.parse()?,
        clipped: clipped.parse()?,
        ranked: match ranked {
            "yes" => true,
            "no" => false,
            _ => return Err("unknown rank setting".into()),
        },
        previous: previous_result(previous)?,
    })
}

fn attempt_sequence(count: &str, sequence: &str) -> TestResult<Attempts> {
    let expected: Attempts = sequence
        .split_ascii_whitespace()
        .map(expected_attempt)
        .collect::<TestResult<_>>()?;
    assert_eq!(
        expected.len(),
        count.parse::<usize>()?,
        "worked sequence count"
    );
    Ok(expected)
}

fn check_decision(input: &Start, narrow: &str, reasons: &str, found: &RootReason) -> TestResult {
    let narrow = match narrow {
        "narrow" => true,
        "full" => false,
        _ => return Err("unknown worked start decision".into()),
    };
    check_start(input, narrow, &staged_start(narrow, reasons)?)?;
    check_start(input, narrow, found)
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

fn selected(origin: &'static str) -> Start {
    Start {
        depth: 5,
        requested: 1,
        clipped: 1,
        ranked: false,
        previous: Some(Previous {
            depth: 4,
            score: Some(0),
            origin,
            variation: true,
        }),
    }
}

fn previous_result(text: &'static str) -> TestResult<Option<Previous>> {
    if text == "-" {
        return Ok(None);
    }
    let fields: Vec<_> = text.split(':').collect();
    let [depth, score, origin] = fields.as_slice() else {
        return Err(format!("bad preceding result: {text}").into());
    };
    Ok(Some(Previous {
        depth: depth.parse()?,
        score: Some(score.parse()?),
        origin,
        variation: true,
    }))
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

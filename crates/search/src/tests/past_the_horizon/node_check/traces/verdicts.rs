#![cfg(test)]

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    Case, RETRIES, Rule, TRACES, TestResult, Trace, attempts, bound, cases, check, data_lines,
    move_text, observed, observer, trace,
};
use crate::{
    DepthError, play_legal_move,
    tests::{
        draws::game_after,
        observer::{Attempt, Event, Outcome, Reached, Record},
    },
};

const ONCE: &str = "every-variation-once";
const RETRY: &str = "a-reply-again-under-a-permitted-retry";
const NESTED: &str = "a-reply-three-times-under-a-retry-inside-a-retry";
const REFUSAL: &str = "a-refusal-ends-the-search";
const NO_RETRY: &str = "a-variation-played-again-with-no-permitted-retry";

struct Staged {
    events: Trace<'static>,
    nodes: u64,
    verdict: &'static str,
}

impl Staged {
    fn read(name: &str, case: &Case) -> Result<Self, Box<dyn Error>> {
        let mut events = trace(name)?;
        assert_eq!(events.pop_front(), Some(("case", case.name)), "{name}");
        let Some(("verdict", verdict)) = events.pop_back() else {
            return Err(format!("{name}: missing staged verdict").into());
        };
        let Some(("finished" | "interrupted", nodes)) = events.pop_back() else {
            return Err(format!("{name}: missing staged node count").into());
        };
        Ok(Self {
            events,
            nodes: nodes.parse()?,
            verdict,
        })
    }

    fn retry(&self) -> Result<[&str; 17], Box<dyn Error>> {
        let [name] = self
            .events
            .iter()
            .filter_map(|&(event, name)| (event == "retry").then_some(name))
            .collect::<Vec<_>>()[..]
        else {
            return Err("expected one staged retry".into());
        };
        retry_fields(name)
    }
}

fn retry_fields(name: &str) -> Result<[&'static str; 17], Box<dyn Error>> {
    data_lines(RETRIES)
        .find(|fields| fields.first() == Some(&name))
        .ok_or_else(|| format!("unknown staged retry {name}"))?
        .try_into()
        .map_err(|_| format!("invalid staged retry for {name}").into())
}

fn disprove(name: &str, result: Result<(), String>, diagnostic: &str) {
    let error = result.err();
    assert!(
        error
            .as_ref()
            .is_some_and(|error| error.contains(diagnostic)),
        "{name}: expected {diagnostic:?}, got {error:?}"
    );
}

/// The trace alone does not describe each attempt. Borrow ordinary attempts
/// from a worked control and explicitly move, split or omit their boundaries.
/// The observer supplies play identities, attempt identities and marks again.
#[derive(Clone)]
enum Step {
    Ask(bool),
    Play(String),
    Enter(String, Attempt),
    Leave(Outcome),
    Retry(&'static str),
}

impl Step {
    fn staged(&self) -> Option<(&str, &str)> {
        match self {
            Self::Ask(false) => Some(("ask", "allowed")),
            Self::Ask(true) => Some(("ask", "refused")),
            Self::Play(variation) => Some(("play", variation)),
            Self::Retry(name) => Some(("retry", name)),
            Self::Enter(..) | Self::Leave(_) => None,
        }
    }
}

fn variation(record: &Record, play: usize) -> Result<String, Box<dyn Error>> {
    Ok(record
        .variation(play)
        .ok_or("control play is off the variation")?
        .into_iter()
        .map(move_text)
        .collect::<Vec<_>>()
        .join(" "))
}

fn control(case: &Case, name: &str) -> Result<Vec<Step>, Box<dyn Error>> {
    let staged = Staged::read(name, case)?;
    let (nodes, record) = observed(case, name, trace(name)?)?;
    check(case, nodes, &record)?;
    let mut markers = staged
        .events
        .iter()
        .filter_map(|&(event, name)| (event == "retry").then_some(name));
    let mut seen = Vec::new();
    let mut steps = Vec::new();
    for &event in &record.events {
        match event {
            Event::Ask { refused } => steps.push(Step::Ask(refused)),
            Event::Play(play) => steps.push(Step::Play(variation(&record, play)?)),
            Event::Enter(at) => {
                let attempt = *record.attempts.get(at).ok_or("missing control attempt")?;
                let Reached::By(play) = attempt.reached else {
                    return Err("control attempt has no play".into());
                };
                if seen.contains(&play) {
                    steps.push(Step::Retry(markers.next().ok_or("missing control retry")?));
                }
                seen.push(play);
                steps.push(Step::Enter(variation(&record, play)?, attempt));
            }
            Event::Leave(at) => steps.push(Step::Leave(
                record
                    .attempts
                    .get(at)
                    .and_then(|attempt| attempt.outcome)
                    .ok_or("control attempt has no outcome")?,
            )),
        }
    }
    assert!(markers.next().is_none(), "{name}: unused control retry");
    agree(&staged, &steps);
    Ok(steps)
}

fn agree(staged: &Staged, steps: &[Step]) {
    assert!(
        steps
            .iter()
            .filter_map(Step::staged)
            .eq(staged.events.iter().copied()),
        "reconstruction differs from the staged asks, plays or retry locations"
    );
}

fn play_at(steps: &[Step], number: usize) -> Result<usize, Box<dyn Error>> {
    steps
        .iter()
        .enumerate()
        .filter(|(_, step)| matches!(step, Step::Play(_)))
        .nth(number - 1)
        .map(|(index, _)| index)
        .ok_or_else(|| format!("missing staged play {number}").into())
}

fn movement(case: &Case, variation: &str) -> Result<(Position, Move), Box<dyn Error>> {
    let (prefix, text) = variation.rsplit_once(' ').unwrap_or(("-", variation));
    let (_, before) = game_after(&case.root.to_fen(), prefix)?;
    let movement = before
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("illegal staged play {variation}"))?;
    Ok((before, movement))
}

fn reached(case: &Case, variation: &str) -> Result<Position, Box<dyn Error>> {
    let (before, movement) = movement(case, variation)?;
    before
        .play(movement)
        .ok_or_else(|| format!("illegal staged play {variation}").into())
}

fn replay(case: &Case, staged: &Staged, steps: &[Step]) -> Result<Record, Box<dyn Error>> {
    replay_with_counts(case, staged, steps, |nodes| nodes)
}

fn replay_with_counts(
    case: &Case,
    staged: &Staged,
    steps: &[Step],
    count: impl Fn(u64) -> u64,
) -> Result<Record, Box<dyn Error>> {
    agree(staged, steps);
    // Resolve positions before opening the observer, since game_after plays moves.
    let positions = steps
        .iter()
        .map(|step| match step {
            Step::Enter(variation, _) => {
                reached(case, variation).map(|position| Some((position, None)))
            }
            Step::Play(variation) => movement(case, variation)
                .map(|(position, movement)| Some((position, Some(movement)))),
            Step::Ask(_) | Step::Leave(_) | Step::Retry(_) => Ok(None),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (result, record) = observer::observe(&case.root, || -> TestResult {
        let mut open = Vec::new();
        let mut nodes = 0;
        for (step, place) in steps.iter().zip(positions) {
            match (step, place) {
                (Step::Ask(refused), None) => observer::asked(*refused),
                (Step::Play(_), Some((from, Some(movement)))) => {
                    play_legal_move(&from, movement);
                    nodes += 1;
                    observer::counted(count(nodes));
                }
                (Step::Enter(_, attempt), Some((position, None))) => open.push(observer::enter(
                    &position,
                    attempt.ply,
                    attempt.bounds,
                    attempt.remaining,
                    (nodes, 0),
                )),
                (Step::Leave(outcome), None) => {
                    let at = open.pop().ok_or("unmatched reconstructed leave")?;
                    let result = match outcome {
                        Outcome::Score(score) => Ok(*score),
                        Outcome::Interrupted => Err(DepthError::Interrupted),
                        Outcome::Tablebase => return Err("unexpected tablebase result".into()),
                    };
                    observer::leave(at, &result, (nodes, 0));
                }
                (Step::Retry(_), None) => {}
                _ => return Err("missing reconstructed position".into()),
            }
        }
        assert!(open.is_empty(), "unclosed reconstructed attempt");
        Ok(())
    });
    result?;
    Ok(record)
}

fn case_for<'a>(corpus: &'a [Case], name: &str) -> Result<&'a Case, Box<dyn Error>> {
    let trace = trace(name)?;
    let Some(("case", name)) = trace.front() else {
        return Err("missing staged case".into());
    };
    corpus
        .iter()
        .find(|case| case.name == *name)
        .ok_or_else(|| "unknown staged case".into())
}

#[test]
fn every_staged_trace_has_an_active_verdict() -> TestResult {
    let corpus = cases()?;
    for fields in data_lines(TRACES) {
        let [name, "verdict", _] = fields.as_slice() else {
            continue;
        };
        let case = case_for(&corpus, name)?;
        let staged = Staged::read(name, case)?;
        let (record, verdict, diagnostic) = witness(case, name, &staged)?;
        assert_eq!(staged.verdict, verdict, "{name}");
        // This trace also repeats a reply later in the same attempt. Judge
        // the earlier misplaced retry before the charge check finds that play.
        let result = if *name == "the-inner-retry-seen-in-the-first-search-of-the-outer-move" {
            check_attempts(case, &record)
        } else {
            check(case, staged.nodes, &record)
        };
        match diagnostic {
            Some(diagnostic) => disprove(name, result, diagnostic),
            None => result.map_err(|error| format!("{name}: {error}"))?,
        }
    }
    Ok(())
}

type Witness = (Record, &'static str, Option<&'static str>);

fn witness(case: &Case, name: &str, staged: &Staged) -> Result<Witness, Box<dyn Error>> {
    let (verdict, diagnostic) = match name {
        ONCE | RETRY | NESTED => ("accepted", None),
        "a-charge-too-many" => (
            "a-node-counted-with-no-move-played",
            Some("7 moves played, 8 nodes counted"),
        ),
        "a-charge-missing" => (
            "a-move-played-and-not-counted",
            Some("7 moves played, 6 nodes counted"),
        ),
        "a-reply-again-and-not-counted" => (
            "a-move-played-and-not-counted",
            Some("8 moves played, 7 nodes counted"),
        ),
        _ => return reconstructed(case, name, staged),
    };
    let evaluation = match name {
        "a-charge-too-many" | "a-charge-missing" => ONCE,
        "a-reply-again-and-not-counted" => RETRY,
        _ => name,
    };
    let (nodes, record) = observed(case, evaluation, trace(name)?)?;
    assert_eq!(nodes, staged.nodes);
    Ok((record, verdict, diagnostic))
}

fn reconstructed(case: &Case, name: &str, staged: &Staged) -> Result<Witness, Box<dyn Error>> {
    let (steps, verdict, diagnostic) = match name {
        "a-move-played-without-asking" | "allowed-and-not-played" => callback_fault(case, name)?,
        REFUSAL | "a-refused-move-charged" | "a-refused-move-played" => {
            refusal(case, name, staged)?
        }
        "a-quiet-move-past-the-horizon-in-place-of-a-reply" => outside(case, staged)?,
        "a-reply-again-under-a-retry-at-beta" => (
            at_beta(case, staged)?,
            NO_RETRY,
            Some("unexpected additional attempt"),
        ),
        "the-same-retry-seen-twice-and-the-reply-played-three-times" => {
            let mut steps = control(case, RETRY)?;
            let at = play_at(&steps, 6)?;
            let third = steps
                .get(at - 3..at + 4)
                .ok_or("missing complete retry")?
                .to_vec();
            steps.splice(at + 4..at + 4, third);
            (steps, NO_RETRY, Some("unexpected additional attempt"))
        }
        "the-inner-retry-seen-in-the-first-search-of-the-outer-move" => (
            inner_too_early(case)?,
            NO_RETRY,
            Some("unexpected additional attempt"),
        ),
        "the-inner-retry-before-its-parent-is-reached-again" => (
            inner_before_parent(case)?,
            NO_RETRY,
            Some("a position off the variation searched"),
        ),
        "a-retry-seen-after-the-next-move-is-searched" => (
            misplaced_retry(case, name, staged)?,
            NO_RETRY,
            Some("a position off the variation searched"),
        ),
        _ => (
            misplaced_retry(case, name, staged)?,
            NO_RETRY,
            Some("played twice from one place in one search"),
        ),
    };
    Ok((replay(case, staged, &steps)?, verdict, diagnostic))
}

type Reconstruction = (Vec<Step>, &'static str, Option<&'static str>);

fn callback_fault(case: &Case, name: &str) -> Result<Reconstruction, Box<dyn Error>> {
    let mut steps = control(case, ONCE)?;
    if name == "a-move-played-without-asking" {
        let at = play_at(&steps, 5)?;
        steps.remove(at - 1);
        Ok((
            steps,
            "a-move-played-without-asking",
            Some("play 4: played with no allowed ask"),
        ))
    } else {
        steps.push(Step::Ask(false));
        Ok((
            steps,
            "allowed-and-no-move-played",
            Some("the last ask was allowed and nothing was played"),
        ))
    }
}

fn refusal(case: &Case, name: &str, staged: &Staged) -> Result<Reconstruction, Box<dyn Error>> {
    let mut steps = control(case, ONCE)?;
    let at = play_at(&steps, 5)?;
    steps.truncate(at - 1);
    steps.push(Step::Ask(true));
    let (verdict, diagnostic) = match name {
        REFUSAL => ("accepted", None),
        "a-refused-move-charged" => (
            "a-refused-move-charged",
            Some("4 moves played, 5 nodes counted"),
        ),
        _ => {
            let Some(&("play", variation)) = staged.events.back() else {
                return Err("missing staged refused play".into());
            };
            steps.push(Step::Play(variation.to_owned()));
            (
                "a-refused-move-played",
                Some("play 4: played with no allowed ask"),
            )
        }
    };
    steps.extend([
        Step::Leave(Outcome::Interrupted),
        Step::Leave(Outcome::Interrupted),
    ]);
    Ok((steps, verdict, diagnostic))
}

fn outside(case: &Case, staged: &Staged) -> Result<Reconstruction, Box<dyn Error>> {
    let mut steps = control(case, ONCE)?;
    let Some(&("play", variation)) = staged.events.get(7) else {
        return Err("missing staged move past the horizon".into());
    };
    assert!(!case.expected.contains_key(variation));
    let quiet = play_at(&steps, 3)? + 2; // Inside the quiescence attempt.
    steps.splice(
        quiet..quiet,
        [Step::Ask(false), Step::Play(variation.to_owned())],
    );
    let omitted = play_at(&steps, 8)?;
    steps.drain(omitted - 1..omitted + 3);
    Ok((
        steps,
        "a-variation-outside-the-reference",
        Some("play 3: a8b8 h1g1 b8a8 g1f1 outside plain minimax"),
    ))
}

fn at_beta(case: &Case, staged: &Staged) -> Result<Vec<Step>, Box<dyn Error>> {
    let fields = staged.retry()?;
    assert_eq!(fields[15], "not-permitted");
    assert_eq!(fields[16], "result-at-or-above-beta");
    assert_eq!(bound(fields[11])?, bound(fields[7])?);
    let mut steps = control(case, RETRY)?;
    let at = play_at(&steps, 6)?;
    let [
        Step::Leave(result),
        Step::Retry(marker),
        Step::Enter(_, second),
    ] = steps
        .get_mut(at - 4..at - 1)
        .ok_or("missing retry boundary")?
    else {
        return Err("missing the staged first return and second attempt".into());
    };
    // The single root move in this worked search gives its child the widest
    // beta. Use the staged equality at that actual bound; borrowing its literal
    // beta would fail the window check before it could test the retry decision.
    *result = Outcome::Score(second.bounds.0);
    *marker = "result-at-beta";
    Ok(steps)
}

fn misplaced_retry(case: &Case, name: &str, staged: &Staged) -> Result<Vec<Step>, Box<dyn Error>> {
    let mut steps = control(case, RETRY)?;
    let first = play_at(&steps, 5)?;
    let second = play_at(&steps, 6)?;
    let marker = steps.remove(second - 3);
    if name == "the-retried-move-played-again-for-its-retry" {
        let repeated = steps.get(first - 3).ok_or("missing play of h1g2")?.clone(); // Play of h1g2.
        steps.splice(second - 3..second - 3, [marker, Step::Ask(false), repeated]);
        return Ok(steps);
    }
    let close_first = steps.remove(second - 4);
    let second_attempt = steps.remove(second - 4);
    match name {
        "a-reply-again-with-no-retry" => {}
        "a-retry-seen-after-both-plays-of-the-reply" => {
            steps.splice(second..second, [close_first, marker, second_attempt]);
        }
        "a-retry-seen-before-either-play-of-the-reply" => {
            steps.splice(first - 1..first - 1, [close_first, marker, second_attempt]);
        }
        "a-retry-seen-after-the-next-move-is-searched" => {
            let root_close = steps.len() - 1;
            steps.splice(
                root_close..root_close,
                [marker, second_attempt, close_first],
            );
        }
        _ => return Err(format!("no witness for {name}: {}", staged.verdict).into()),
    }
    Ok(steps)
}

fn inner_too_early(case: &Case) -> Result<Vec<Step>, Box<dyn Error>> {
    let mut steps = control(case, NESTED)?;
    let first = play_at(&steps, 21)?;
    let inner = play_at(&steps, 29)?;
    // At the earlier point the retry is empty. Keep the later reply in
    // the first attempt after that play of g2f3, where the trace puts it.
    let retry = [
        steps.remove(inner - 3),
        steps.remove(inner - 3),
        steps.remove(inner + 1),
    ];
    let close = steps.remove(inner - 4); // Close of the later first attempt.
    steps.insert(inner, close);
    steps.splice(first + 4..first + 4, retry);
    Ok(steps)
}

fn check_attempts(case: &Case, record: &Record) -> Result<(), String> {
    attempts::check(
        record,
        case.game(),
        case.depth,
        NonZeroU8::MIN,
        &case.expected,
        Rule::StagedTrace {
            allow_retries: true,
        },
    )
}

fn inner_before_parent(case: &Case) -> Result<Vec<Step>, Box<dyn Error>> {
    let mut steps = control(case, NESTED)?;
    let outer = play_at(&steps, 22)?;
    let inner = play_at(&steps, 29)?;
    let retry: Vec<_> = steps.drain(inner - 3..=inner + 1).collect();
    steps.splice(outer - 1..outer - 1, retry);
    Ok(steps)
}

fn shallow_retry(case: &Case) -> Result<(u64, Record, usize, usize), Box<dyn Error>> {
    let (nodes, record) = observed(case, RETRY, trace(RETRY)?)?;
    check(case, nodes, &record)?;
    let [first, second] = record
        .attempts
        .iter()
        .enumerate()
        .filter_map(|(at, attempt)| (attempt.reached == Reached::By(3)).then_some(at))
        .collect::<Vec<_>>()[..]
    else {
        return Err("expected two attempts after the fourth play".into());
    };
    Ok((nodes, record, first, second))
}

#[test]
fn a_retry_requires_the_same_play_and_parent() -> TestResult {
    let corpus = cases()?;
    let case = case_for(&corpus, RETRY)?;
    let (nodes, record, _, second) = shallow_retry(case)?;
    for (name, place, parent) in [
        ("another play at the same ply", Reached::By(1), Some(0)),
        ("the right play in another attempt", Reached::By(3), Some(1)),
    ] {
        let mut broken = record.clone();
        let attempt = broken
            .attempts
            .get_mut(second)
            .ok_or("missing second attempt")?;
        attempt.reached = place;
        attempt.parent = parent;
        observer::check_charges(&broken, nodes, nodes)?;
        disprove(
            name,
            check(case, nodes, &broken),
            "expected the current play 3 and parent Some(0)",
        );
    }
    Ok(())
}

#[test]
fn a_retry_requires_the_staged_bounds_outcome_and_remaining_depth() -> TestResult {
    let corpus = cases()?;
    let case = case_for(&corpus, RETRY)?;
    let (nodes, record, first, second) = shallow_retry(case)?;
    for (name, changed, diagnostic) in [
        ("first-search-with-the-full-bounds", first, "bounds"),
        ("result-at-lower", first, "unexpected additional attempt"),
        (
            "no-first-search-seen",
            first,
            "outcome does not agree with the events",
        ),
        ("second-search-from-the-result", second, "bounds"),
        (
            "second-search-deeper",
            second,
            "wrong ply or remaining depth",
        ),
    ] {
        let fields = retry_fields(name)?;
        assert_eq!(fields[15], "not-permitted");
        let mut broken = record.clone();
        let attempt = broken
            .attempts
            .get_mut(changed)
            .ok_or("missing attempt to change")?;
        match name {
            "result-at-lower" => attempt.outcome = Some(Outcome::Score(-bound(fields[11])?)),
            "no-first-search-seen" => attempt.outcome = None,
            _ => {
                let (low, high, depth) = if changed == first {
                    (fields[8], fields[9], fields[10])
                } else {
                    (fields[12], fields[13], fields[14])
                };
                attempt.bounds = (-bound(high)?, -bound(low)?);
                attempt.remaining = depth.parse()?;
            }
        }
        observer::check_charges(&broken, nodes, nodes)?;
        disprove(name, check(case, nodes, &broken), diagnostic);
    }
    Ok(())
}

#[test]
fn a_third_attempt_is_rejected_even_when_it_plays_nothing() -> TestResult {
    let corpus = cases()?;
    let case = case_for(&corpus, RETRY)?;
    let staged = Staged::read(RETRY, case)?;
    let mut steps = control(case, RETRY)?;
    let at = play_at(&steps, 6)?;
    let third = [
        steps.get(at - 2).ok_or("missing retry entry")?.clone(),
        steps.get(at + 3).ok_or("missing retry exit")?.clone(),
    ];
    steps.splice(at + 4..at + 4, third);
    let record = replay(case, &staged, &steps)?;
    observer::check_charges(&record, staged.nodes, staged.nodes)?;
    disprove(
        "empty third attempt",
        check(case, staged.nodes, &record),
        "unexpected additional attempt",
    );
    Ok(())
}

#[test]
fn enabling_retries_keeps_full_bounds_at_depth_two() -> TestResult {
    let corpus = cases()?;
    let fields = retry_fields("at-depth-2")?;
    assert_eq!(fields[16], "root-depth-below-3");
    let case = corpus
        .iter()
        .find(|case| case.name == fields[1])
        .ok_or("missing shallow case")?;
    assert_eq!(case.depth, fields[2].parse::<u8>()?);
    let (result, record) = observer::observe(&case.root, || {
        super::super::super::exported(&case.earlier, &case.root, case.depth, NonZeroU8::MIN)
    });
    let result = result.ok_or("no finished depth")?;
    observer::check_charges(&record, result.nodes, result.nodes)?;
    attempts::check(
        &record,
        case.game(),
        case.depth,
        NonZeroU8::MIN,
        &case.expected,
        Rule::Search {
            principal_variation_search: true,
        },
    )?;
    Ok(())
}

#[test]
fn a_missing_charge_cannot_be_made_up_on_the_next_play() -> TestResult {
    let corpus = cases()?;
    let case = case_for(&corpus, ONCE)?;
    let staged = Staged::read(ONCE, case)?;
    let steps = control(case, ONCE)?;
    // Charge zero for the first play and two for the next. All callbacks,
    // search boundaries and the reported total still agree with the control.
    let record = replay_with_counts(
        case,
        &staged,
        &steps,
        |nodes| {
            if nodes == 1 { 0 } else { nodes }
        },
    )?;
    observer::check_charges(&record, staged.nodes, staged.nodes)?;
    disprove(
        ONCE,
        check(case, staged.nodes, &record),
        "0 nodes just after the play, expected 1",
    );
    Ok(())
}

#[test]
fn the_live_verifier_checks_charges_before_attempts() -> TestResult {
    let corpus = cases()?;
    let case = case_for(&corpus, ONCE)?;
    let (result, record) = observer::observe(&case.root, || {
        super::super::super::exported(&case.earlier, &case.root, case.depth, NonZeroU8::MIN)
    });
    let result = result.ok_or("no finished depth")?;
    let verify = |record: &Record, nodes| {
        super::super::check(
            record,
            nodes,
            case.game(),
            case.depth,
            NonZeroU8::MIN,
            &case.expected,
        )
    };
    verify(&record, result.nodes)?;
    // A permitted retry may add plays to the live search. Apply the
    // staged one-node discrepancies to its actual number of plays.
    let played = u64::try_from(record.plays.len())?;
    for (name, wrong) in [
        ("a-charge-too-many", played + 1),
        ("a-charge-missing", played - 1),
    ] {
        let diagnostic = format!("{played} moves played, {wrong} nodes counted");
        disprove(name, verify(&record, wrong), &diagnostic);
    }
    // Keep every charge intact but give the first root move a narrower
    // window. The live verifier must reach the attempt check as well.
    let mut early_charge = record.clone();
    *early_charge
        .nodes_before_ask
        .first_mut()
        .ok_or("no first ask")? = Some(1);
    disprove(
        "a node charged before the callback",
        verify(&early_charge, result.nodes),
        "ask 0: 1 nodes before the callback, expected 0",
    );
    let mut broken = record;
    let first = broken.attempts.first_mut().ok_or("no root attempt")?;
    first.bounds.0 += 1;
    disprove(
        "narrowed first root move",
        verify(&broken, result.nodes),
        "attempt 0 for play 0 at ply 1: bounds",
    );
    Ok(())
}

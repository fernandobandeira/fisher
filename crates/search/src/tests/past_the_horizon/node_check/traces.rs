#![cfg(test)]
//! Expand the worked searches in the staged traces into the shared
//! observer's events. The trace supplies the plays and retry locations.
//! Its hand-chosen evaluation only supplies the missing attempt outcomes.
//! The node counts sampled here belong to the worked search.

mod verdicts;

use std::{collections::VecDeque, error::Error, num::NonZeroU8};

use rules::Position;

use super::{
    attempts::{self, Rule},
    cases::{Case, cases},
    observer::{self, Record},
};
use crate::{
    DepthError, play_legal_move,
    tests::{comparison::move_text, draws::data_lines},
};

const TRACES: &str =
    include_str!("../../../../../../expectations/past-the-horizon/node-check/traces.tsv");
const RETRIES: &str =
    include_str!("../../../../../../expectations/past-the-horizon/node-check/retries.tsv");

type TestResult = Result<(), Box<dyn Error>>;
type Trace<'a> = VecDeque<(&'a str, &'a str)>;

fn trace(name: &str) -> Result<Trace<'static>, Box<dyn Error>> {
    let mut events = Trace::new();
    for fields in data_lines(TRACES) {
        let [search, event, argument] = fields.as_slice() else {
            return Err("invalid staged trace event".into());
        };
        if *search == name {
            events.push_back((*event, *argument));
        }
    }
    Ok(events)
}

fn bound(value: &str) -> Result<i32, Box<dyn Error>> {
    Ok(match value.parse()? {
        30_000 => i32::MAX,
        -30_000 => -i32::MAX,
        value => value,
    })
}

fn reply_variation<'a>(prefix: &str, variation: &'a str) -> Option<&'a str> {
    let reply = if prefix.is_empty() {
        variation
    } else {
        variation.strip_prefix(prefix)?.strip_prefix(' ')?
    };
    (!reply.contains(' ')).then_some(reply)
}

struct Expand<'a> {
    events: Trace<'a>,
    case: &'a Case,
    name: &'a str,
    nodes: u64,
}

impl Expand<'_> {
    fn marks(&self) -> (u64, u64) {
        (self.nodes, 0)
    }

    fn leaf(&self, prefix: &str) -> Result<i32, Box<dyn Error>> {
        let movement = prefix
            .split_whitespace()
            .rev()
            .nth(1)
            .ok_or("missing king move")?;
        let square = movement.get(2..).ok_or("missing king destination")?;
        // The accepted traces use the two depth-3 evaluations and the
        // depth-5 evaluation in "One retry inside another".
        let score = match (self.case.depth, square) {
            (3, "g1") if self.name == "every-variation-once" => -150,
            (3, "g2") if self.name != "every-variation-once" => -150,
            (3, "g1" | "g2") => -180,
            (3, "h2") => -200,
            (5, "g2") => 60,
            (5, "f1") => 40,
            (5, "f2") => 50,
            (5, "h2") => 45,
            (5, "f3") => 90,
            (5, "g1") => 70,
            (5, "g3") => 80,
            (5, "h3") => 65,
            _ => return Err(format!("no worked evaluation at {prefix}").into()),
        };
        Ok(score)
    }

    fn attempt(
        &mut self,
        position: &Position,
        prefix: &str,
        ply: u8,
        (alpha, beta): (i32, i32),
    ) -> Result<i32, Box<dyn Error>> {
        let attempt = observer::enter(
            position,
            ply,
            (alpha, beta),
            usize::from(self.case.depth - ply),
            self.marks(),
        );
        let score = if ply == self.case.depth {
            self.leaf(prefix)?
        } else {
            self.replies(position, prefix, ply, (alpha, beta))?
        };
        observer::leave(attempt, &Ok::<_, DepthError>(score), self.marks());
        Ok(score)
    }

    fn replies(
        &mut self,
        position: &Position,
        prefix: &str,
        ply: u8,
        (alpha, beta): (i32, i32),
    ) -> Result<i32, Box<dyn Error>> {
        let mut results = Vec::new();
        while let (Some(&("ask", "allowed")), Some(&("play", variation))) =
            (self.events.front(), self.events.get(1))
        {
            let Some(text) = reply_variation(prefix, variation) else {
                break;
            };
            self.events.pop_front();
            self.events.pop_front();
            let movement = position
                .legal_moves()
                .into_iter()
                .find(|&movement| move_text(movement) == text)
                .ok_or_else(|| format!("illegal staged play {variation}"))?;
            observer::asked(false);
            let after = play_legal_move(position, movement);
            self.nodes += 1;
            observer::counted(self.nodes);
            let Some(stop) = self.case.expected.get(variation) else {
                return Err(format!("unstaged play {variation}").into());
            };
            if stop.drawn() {
                results.push(0);
                continue;
            }
            let low = results
                .iter()
                .copied()
                .max()
                .map_or(alpha, |best: i32| best.max(alpha));
            let high = if ply > 0 && !results.is_empty() && low + 1 < beta {
                low + 1
            } else {
                beta
            };
            let first = -self.attempt(&after, variation, ply + 1, (-high, -low))?;
            let score = if let Some(&("retry", name)) = self.events.front() {
                self.retry(&after, prefix, text, variation, ply, name)?
                    .unwrap_or(first)
            } else {
                first
            };
            results.push(score);
        }
        results
            .into_iter()
            .max()
            .ok_or_else(|| format!("no staged replies at {prefix}").into())
    }

    fn retry(
        &mut self,
        after: &Position,
        prefix: &str,
        movement: &str,
        variation: &str,
        ply: u8,
        name: &str,
    ) -> Result<Option<i32>, Box<dyn Error>> {
        let fields = data_lines(RETRIES)
            .find(|fields| fields.first() == Some(&name))
            .ok_or("unknown staged retry")?;
        let [
            _,
            case,
            _,
            parent,
            tried,
            _,
            _,
            _,
            _,
            _,
            _,
            _,
            low,
            beta,
            ..,
        ] = fields.as_slice()
        else {
            return Err("invalid staged retry".into());
        };
        if (*parent, *tried) != (prefix, movement) {
            return Ok(None);
        }
        if *case != self.case.name {
            return Err(format!("retry {name} belongs to {case}, not {}", self.case.name).into());
        }
        self.events.pop_front();
        self.attempt(after, variation, ply + 1, (-bound(beta)?, -bound(low)?))
            .map(|score| Some(-score))
    }
}

fn observed(
    case: &Case,
    name: &str,
    mut events: Trace<'_>,
) -> Result<(u64, Record), Box<dyn Error>> {
    assert_eq!(events.pop_front(), Some(("case", case.name)), "{name}");
    let mut expand = Expand {
        events,
        case,
        name,
        nodes: 0,
    };
    let (result, record) = observer::observe(&case.root, || {
        expand.replies(&case.root, "", 0, (-i32::MAX, i32::MAX))
    });
    result?;
    let Some(("finished", nodes)) = expand.events.pop_front() else {
        return Err(
            format!("{name}: missing finished depth after expanding the staged trace").into(),
        );
    };
    Ok((nodes.parse()?, record))
}

fn check(case: &Case, nodes: u64, record: &Record) -> Result<(), String> {
    observer::check_charges(
        record,
        nodes,
        u64::try_from(record.asks).unwrap_or(u64::MAX),
    )?;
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

#[test]
fn the_staged_searches_accept_both_permitted_retries_and_one_search_per_move() -> TestResult {
    let cases = cases()?;
    for name in [
        "every-variation-once",
        "a-reply-again-under-a-permitted-retry",
        "a-reply-three-times-under-a-retry-inside-a-retry",
    ] {
        let events = trace(name)?;
        let Some(("case", case)) = events.front() else {
            return Err(format!("{name}: no case").into());
        };
        let case = cases
            .iter()
            .find(|example| example.name == *case)
            .ok_or("unknown case")?;
        let (nodes, record) = observed(case, name, events)?;
        check(case, nodes, &record).map_err(|error| format!("{name}: {error}"))?;
        if name != "every-variation-once" {
            // Keep the trace's order and first search bounds. Only withhold
            // permission for its second search.
            let error = attempts::check(
                &record,
                case.game(),
                case.depth,
                NonZeroU8::MIN,
                &case.expected,
                Rule::StagedTrace {
                    allow_retries: false,
                },
            )
            .expect_err("the worked retry was accepted with retries disabled");
            assert!(
                error.contains("unexpected additional attempt"),
                "{name}: expected rejection at the retry, got {error}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_refusal_charges_only_the_plays_before_it() -> TestResult {
    let events = trace("a-refusal-ends-the-search")?;
    let Some(("case", name)) = events.front() else {
        return Err("the refusal trace has no case".into());
    };
    let expected = events
        .iter()
        .find_map(|&(event, count)| (event == "interrupted").then_some(count))
        .ok_or("the refusal trace has no interrupted count")?
        .parse::<u64>()?;
    let case = cases()?
        .into_iter()
        .find(|case| case.name == *name)
        .ok_or("unknown case")?;
    refuse_after(&case, expected)?;
    Ok(())
}

// D38 and D190. In the staged promotion-depth-1 case, python-chess
// 1.11.2 confirms that b7c8q checks the king and leaves h8g7 and h8h7.
// Refusing the first reply in quiescence leaves only the promotion played.
#[test]
#[ignore = "fisher-3zv7 D187: prove the charge on a refused reply before activation"]
fn refusing_the_first_reply_in_quiescence_charges_only_the_promotion() -> TestResult {
    let case = cases()?
        .into_iter()
        .find(|case| case.name == "promotion-depth-1")
        .ok_or("missing staged promotion")?;
    let record = refuse_after(&case, 1)?;
    let [promotion] = record.plays.as_slice() else {
        return Err("expected only the promotion to be played".into());
    };
    assert_eq!(move_text(promotion.movement), "b7c8q");
    assert_eq!(record.asks_in(0), (1, 1));
    Ok(())
}

fn refuse_after(case: &Case, expected: u64) -> Result<Record, Box<dyn Error>> {
    let mut table = crate::TranspositionTable::with_entries(0);
    let mut killers = vec![crate::KillerMoves::default(); usize::from(case.depth)];
    let mut history = crate::history::History::default();
    let mut progress = crate::SearchProgress::new(
        &case.earlier,
        &case.root,
        &mut killers,
        &mut history,
        &mut table,
    );
    let mut asks = 0;
    let (result, record) = observer::observe(&case.root, || {
        let mut before_node = crate::tests::before_test_node(observer::asking(|| {
            asks += 1;
            asks > expected
        }));
        crate::search_root_moves(
            &case.root,
            &[],
            case.depth,
            1,
            &[],
            &mut progress,
            &mut before_node,
        )
    });
    assert!(matches!(result, Err(DepthError::Interrupted)));
    assert_eq!(asks, expected + 1);
    assert_eq!(record.refusals, 1);
    assert_eq!(progress.nodes, expected);
    observer::check_charges(&record, progress.nodes, asks)?;
    attempts::check(
        &record,
        case.game(),
        case.depth,
        NonZeroU8::MIN,
        &case.expected,
        attempts::SEARCH_RULE,
    )?;
    Ok(record)
}

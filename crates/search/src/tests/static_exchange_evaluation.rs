#![cfg(test)]

use std::{collections::BTreeMap, error::Error, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    comparison::move_text,
    draws::{game_after, uci_score},
    observer::{self, Outcome, Reached, Record},
    past_the_horizon::exported,
    plain_minimax::{Horizon, Rules, past_the_horizon_answer},
};
use crate::{
    DepthError, FinishedResult, History, SearchProgress, TranspositionTable, evaluate,
    move_order::exchange_value, quiescence,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ALONE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/static-exchange-evaluation/alone.tsv"
));
const ELIGIBLE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/static-exchange-evaluation/eligible.tsv"
));
const FULL_BOUNDS: (i32, i32) = (-i32::MAX, i32::MAX);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Site<'a> {
    name: &'a str,
    fen: &'a str,
    depth: u8,
    path: &'a str,
    score: &'a str,
}

impl Site<'_> {
    fn root(self) -> TestResult<Position> {
        Ok(Position::from_fen(self.fen)?)
    }
}

#[derive(Clone, Copy)]
struct StagedMove<'a> {
    movement: &'a str,
    value: Option<i32>,
    without: &'a str,
}

fn tsv_fields<const FIELDS: usize>(data: &str) -> impl Iterator<Item = TestResult<[&str; FIELDS]>> {
    data.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            line.split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| format!("expected {FIELDS} tab-separated fields: {line}").into())
        })
}

fn alone() -> TestResult<Vec<(Site<'static>, StagedMove<'static>)>> {
    tsv_fields(ALONE)
        .map(|fields| {
            let [name, fen, depth, path, movement, value, score, without] = fields?;
            Ok((
                Site {
                    name,
                    fen,
                    depth: depth.parse()?,
                    path,
                    score,
                },
                StagedMove {
                    movement,
                    value: Some(value.parse()?),
                    without,
                },
            ))
        })
        .collect()
}

struct Eligible<'a> {
    site: Site<'a>,
    moves: Vec<StagedMove<'a>>,
}

fn capture_class(value: i32) -> &'static str {
    match value.cmp(&0) {
        std::cmp::Ordering::Less => "losing",
        std::cmp::Ordering::Equal => "equal",
        std::cmp::Ordering::Greater => "winning",
    }
}

fn eligible() -> TestResult<BTreeMap<&'static str, Eligible<'static>>> {
    let mut cases = BTreeMap::new();
    for fields in tsv_fields(ELIGIBLE) {
        let [
            name,
            fen,
            depth,
            path,
            score,
            movement,
            class,
            value,
            without,
        ] = fields?;
        let site = Site {
            name,
            fen,
            depth: depth.parse()?,
            path,
            score,
        };
        let value = (value != "-").then(|| value.parse::<i32>()).transpose()?;
        assert_eq!(value.map_or("-", capture_class), class, "{name} {movement}");
        let case = cases.entry(name).or_insert_with(|| Eligible {
            site,
            moves: Vec::new(),
        });
        assert_eq!(case.site, site, "site fields differ for {name} {movement}");
        assert!(
            !case
                .moves
                .iter()
                .any(|expected| expected.movement == movement),
            "duplicate staged move for {name}: {movement}"
        );
        case.moves.push(StagedMove {
            movement,
            value,
            without,
        });
    }
    Ok(cases)
}

fn check_score(site: Site<'_>, root: &Position, search: &FinishedResult) {
    let reference = past_the_horizon_answer(
        Rules::SecondOccurrenceAfter(0),
        Horizon::LookPast,
        &[],
        root,
        site.depth,
    );
    assert_eq!(
        uci_score(reference.minimax.score),
        site.score,
        "{}: plain minimax",
        site.name
    );
    assert_eq!(uci_score(search.score), site.score, "{}: search", site.name);
}

fn search_once(site: Site<'_>, root: &Position) -> TestResult<FinishedResult> {
    exported(&[], root, site.depth, NonZeroU8::MIN)
        .ok_or_else(|| format!("{}: search did not finish", site.name).into())
}

fn play_here(record: &Record, path: &str) -> TestResult<Reached> {
    if path == "-" {
        return Ok(Reached::Root);
    }
    let targets: Vec<_> = (0..record.plays.len())
        .filter(|&index| {
            record
                .variation(index)
                .is_some_and(|moves| moves.into_iter().map(move_text).eq(path.split_whitespace()))
        })
        .collect();
    let [target] = targets.as_slice() else {
        return Err(format!("expected one play reaching {path}, saw {targets:?}").into());
    };
    Ok(Reached::By(*target))
}

fn moves_at_site(site: Site<'_>, record: &Record) -> TestResult<Vec<Move>> {
    let from = play_here(record, site.path)?;
    let Reached::By(_) = from else {
        return Ok(record
            .plays
            .iter()
            .filter(|play| play.from == from)
            .map(|play| play.movement)
            .collect());
    };
    let attempts: Vec<_> = record
        .attempts
        .iter()
        .filter(|attempt| attempt.reached == from)
        .collect();
    let [attempt] = attempts.as_slice() else {
        return Err(format!(
            "{}: expected one attempt at {}, saw {attempts:?}",
            site.name, site.path
        )
        .into());
    };
    assert_eq!(
        attempt.bounds, FULL_BOUNDS,
        "{}: bounds at {}",
        site.name, site.path
    );
    assert_eq!(
        usize::from(attempt.ply),
        site.path.split_whitespace().count()
    );
    assert_eq!(
        attempt.remaining + usize::from(attempt.ply),
        usize::from(site.depth),
        "{}: depth at {}",
        site.name,
        site.path
    );
    assert!(
        matches!(attempt.outcome, Some(Outcome::Score(score)) if score > attempt.bounds.0 && score < attempt.bounds.1),
        "{}: no cutoff must end {}: {attempt:?}",
        site.name,
        site.path
    );
    Ok(record
        .plays
        .iter()
        .filter(|play| play.from == from)
        .map(|play| play.movement)
        .collect())
}

fn observed_moves(site: Site<'_>) -> TestResult<Vec<Move>> {
    let root = site.root()?;
    let (result, record) = observer::observe(&root, || search_once(site, &root));
    let _finished = result?;
    moves_at_site(site, &record)
}

fn check_moves(case: &Eligible<'_>, played: &[Move]) {
    let mut actual: Vec<_> = played.iter().copied().map(move_text).collect();
    actual.sort_unstable();
    let mut expected: Vec<_> = case
        .moves
        .iter()
        .map(|movement| movement.movement)
        .collect();
    expected.sort_unstable();
    assert_eq!(
        actual, expected,
        "{}: moves played at {}",
        case.site.name, case.site.path
    );
}

#[test]
fn a_losing_capture_can_alone_reach_the_reference_score() -> TestResult {
    for (site, capture) in alone()? {
        let root = site.root()?;
        let (result, record) = observer::observe(&root, || search_once(site, &root));
        let omitted_at_horizon = site.name == "quiescence-search";
        let expected_score = if omitted_at_horizon {
            capture.without
        } else {
            site.score
        };
        check_score(
            Site {
                score: expected_score,
                ..site
            },
            &root,
            &result?,
        );
        assert!(
            capture.value.is_some_and(|value| value < 0),
            "{}",
            site.name
        );
        assert_ne!(site.score, capture.without, "{}", site.name);
        let played = moves_at_site(site, &record)?;
        assert_eq!(
            played
                .into_iter()
                .map(move_text)
                .filter(|movement| movement == capture.movement)
                .count(),
            usize::from(!omitted_at_horizon),
            "{}: {}",
            site.name,
            capture.movement,
        );
    }
    Ok(())
}

#[test]
fn the_reference_scores_hold_even_where_missing_moves_could_go_unnoticed() -> TestResult {
    for case in eligible()?.values() {
        let root = case.site.root()?;
        check_score(case.site, &root, &search_once(case.site, &root)?);
        assert!(
            case.moves.iter().any(|movement| {
                movement.value.is_some_and(|value| value < 0) && movement.without == case.site.score
            }),
            "{}: a staged losing capture must leave the score unchanged when omitted",
            case.site.name
        );
    }
    Ok(())
}

#[test]
fn every_eligible_move_is_played_once_without_a_cutoff() -> TestResult {
    for case in eligible()?.values() {
        let played = observed_moves(case.site)?;
        if case.site.name == "quiescence-search" {
            let retained = Eligible {
                site: case.site,
                moves: case
                    .moves
                    .iter()
                    .copied()
                    .filter(|movement| movement.movement != "f1b5")
                    .collect(),
            };
            assert_eq!(retained.moves.len() + 1, case.moves.len());
            check_moves(&retained, &played);
        } else {
            check_moves(case, &played);
        }
    }
    Ok(())
}

#[test]
fn quiescence_can_stand_pat_only_out_of_check() -> TestResult {
    let cases = eligible()?;
    for (name, in_check) in [
        ("quiescence-search", false),
        ("quiescence-search-in-check", true),
    ] {
        let site = cases
            .get(name)
            .ok_or_else(|| format!("missing {name}"))?
            .site;
        check_standing_pat(site, in_check)?;
    }
    Ok(())
}

fn check_standing_pat(site: Site<'_>, in_check: bool) -> TestResult {
    let name = site.name;
    let (earlier, position) = game_after(site.fen, site.path)?;
    assert_eq!(position.is_in_check(), in_check, "{name}");
    let static_score = evaluate(&position);
    let mut table = TranspositionTable::with_entries(0);
    let mut history = History::default();
    let mut progress = SearchProgress::new(&earlier, &position, &mut [], &mut history, &mut table);
    // The evaluation reaches beta. Refuse the first move if the search
    // asks to play one. In check it must ask even at these bounds.
    let score = quiescence(
        &position,
        u8::try_from(earlier.len())?,
        (static_score - 1, static_score),
        &mut progress,
        &mut Vec::new(),
        &mut || Err(DepthError::Interrupted),
    );
    if in_check {
        assert!(
            matches!(score, Err(DepthError::Interrupted)),
            "{name}: {score:?}"
        );
    } else {
        assert!(
            matches!(score, Ok(score) if score == static_score),
            "{name}: {score:?}"
        );
    }
    Ok(())
}

mod horizon_sites;
mod inside;
mod value;

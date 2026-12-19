#![cfg(test)]
//! The independent cases in verification/expectations/aspiration-windows.

use std::{collections::BTreeMap, num::NonZeroU8};

use rules::Position;

use crate::tests::{draws::data_lines, table_rules};

use super::{
    TestError, TestResult,
    variations::{Cases, next_depth},
};

const ROOTS: &str = include_str!(
    "../../../../../verification/expectations/past-the-horizon/iteration-17/active/aspiration-roots.tsv"
);
const RUNS: &str = include_str!(
    "../../../../../verification/expectations/past-the-horizon/iteration-17/active/aspiration-runs.tsv"
);
const VARIATIONS: &str =
    include_str!("../../../../../verification/expectations/aspiration-windows/variations.tsv");
pub(super) const WORKED: &str =
    include_str!("../../../../../verification/expectations/aspiration-windows/worked.tsv");
const CURSED_WIN_ONLY: &[&str] = &[concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy/cursed-win"
)];

pub(super) struct Root {
    pub(super) position: Position,
    pub(super) directories: &'static [&'static str],
    pub(super) scores: BTreeMap<u8, BTreeMap<&'static str, RootMove>>,
}

pub(super) struct RootMove {
    pub(super) score: i32,
    pub(super) origin: &'static str,
}

pub(super) struct Run {
    pub(super) name: &'static str,
    pub(super) root: Root,
    pub(super) requested: NonZeroU8,
    pub(super) eligible: Vec<&'static str>,
    pub(super) table: &'static str,
    pub(super) depths: BTreeMap<u8, Depth>,
    pub(super) interruptions: Vec<Interruption>,
    pub(super) selected_variations: Cases,
}

#[derive(Default)]
pub(super) struct Depth {
    pub(super) attempts: Vec<ExpectedAttempt>,
    pub(super) finish: Option<Finish>,
    pub(super) ranks: Vec<Rank>,
    pub(super) terminal: bool,
}

pub(super) struct Rank {
    pub(super) movement: &'static str,
    pub(super) score: i32,
    pub(super) origin: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ResultKind {
    Exact,
    FailLow,
    FailHigh,
}

impl ResultKind {
    pub(super) fn parse(text: &str) -> Result<Self, TestError> {
        match text {
            "exact" => Ok(Self::Exact),
            "fail-low" => Ok(Self::FailLow),
            "fail-high" => Ok(Self::FailHigh),
            _ => Err(format!("unknown root result {text:?}").into()),
        }
    }

    pub(super) const fn from_score(score: i32, bounds: (i32, i32)) -> Self {
        if score <= bounds.0 {
            Self::FailLow
        } else if score >= bounds.1 {
            Self::FailHigh
        } else {
            Self::Exact
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct ExpectedAttempt {
    pub(super) bounds: (i32, i32),
    pub(super) result: ResultKind,
    pub(super) exact: Option<i32>,
    pub(super) reason: &'static str,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Finish {
    pub(super) score: Option<i32>,
    pub(super) best_moves: Vec<&'static str>,
    pub(super) offer: Option<(i32, u8)>,
}

pub(super) struct Interruption {
    pub(super) depth: u8,
    pub(super) attempt: usize,
    pub(super) keeps: u8,
    pub(super) finish: Finish,
}

fn root(name: &str) -> TestResult<Root> {
    let cases: Vec<_> = data_lines(ROOTS)
        .filter(|fields| fields.get(1) == Some(&name))
        .collect();
    let Some(["root", _, fen, table, ..]) = cases.first().map(Vec::as_slice) else {
        return Err(format!("no staged root {name}").into());
    };
    let directories = match *table {
        "none" => table_rules::EMPTY,
        "syzygy" => table_rules::COMMITTED,
        "cursed-win" => CURSED_WIN_ONLY,
        _ => return Err(format!("{name}: unknown tables {table}").into()),
    };
    let mut scores = BTreeMap::new();
    for fields in cases.iter().skip(1) {
        let ["depth", _, depth, _, _, _, moves] = fields.as_slice() else {
            return Err(format!("bad root line: {fields:?}").into());
        };
        let mut by_move = BTreeMap::new();
        for entry in moves.split_ascii_whitespace().filter(|&entry| entry != "-") {
            let (movement, value) = entry.split_once('=').ok_or("no root move score")?;
            let (score, origin) = value.split_once('/').ok_or("no root move origin")?;
            if by_move
                .insert(
                    movement,
                    RootMove {
                        score: score.parse()?,
                        origin,
                    },
                )
                .is_some()
            {
                return Err(format!("{name}: duplicate root move {movement}").into());
            }
        }
        if scores.insert(depth.parse()?, by_move).is_some() {
            return Err(format!("{name}: duplicate depth {depth}").into());
        }
    }
    Ok(Root {
        position: Position::from_fen(fen)?,
        directories,
        scores,
    })
}

fn moves(text: &str) -> Vec<&str> {
    if text == "-" {
        Vec::new()
    } else {
        text.split(',').collect()
    }
}

fn finish(score: &str, best: &'static str, entry: &str) -> TestResult<Finish> {
    let score = (score != "-").then(|| score.parse()).transpose()?;
    let offer = if entry == "none" || entry == "-" {
        None
    } else {
        let fields: Vec<_> = entry.split_ascii_whitespace().collect();
        let ["exact", value, "at", "depth", depth] = fields.as_slice() else {
            return Err(format!("bad root entry {entry}").into());
        };
        Some((value.parse()?, depth.parse()?))
    };
    Ok(Finish {
        score,
        best_moves: moves(best),
        offer,
    })
}

fn declared_depths(text: &str) -> TestResult<Vec<u8>> {
    let mut depths = Vec::new();
    for part in text.split(',') {
        if let Some((first, last)) = part.split_once('-') {
            depths.extend(first.parse::<u8>()?..=last.parse::<u8>()?);
        } else {
            depths.push(part.parse()?);
        }
    }
    Ok(depths)
}

pub(super) fn runs() -> TestResult<Vec<Run>> {
    runs_with_variations(VARIATIONS)
}

fn runs_with_variations(text: &'static str) -> TestResult<Vec<Run>> {
    let mut conditional = Cases::parse(text)?;
    let runs = parse_runs(RUNS, &mut conditional)?;
    if !conditional.is_empty() {
        return Err(format!(
            "variations.tsv names unknown runs: {:?}",
            conditional.keys()
        )
        .into());
    }
    if !runs
        .iter()
        .any(|run| !run.selected_variations.variations.is_empty())
    {
        return Err("no run with a linked selected variation".into());
    }
    Ok(runs)
}

pub(super) fn supplemental_runs() -> TestResult<Vec<Run>> {
    const SUPPLEMENTAL: &str = include_str!(
        "../../../../../verification/expectations/aspiration-windows/supplemental/fail-high-seed.tsv"
    );
    parse_runs(SUPPLEMENTAL, &mut BTreeMap::new())
}

fn parse_runs(
    text: &'static str,
    conditional: &mut BTreeMap<&'static str, Cases>,
) -> TestResult<Vec<Run>> {
    let lines: Vec<_> = data_lines(text).collect();
    let mut runs = Vec::new();
    for fields in &lines {
        let [
            "run",
            name,
            root_name,
            requested,
            eligible,
            table,
            declared,
            ..,
        ] = fields.as_slice()
        else {
            continue;
        };
        let mut run = run(
            name, root_name, requested, eligible, table, declared, &lines,
        )?;
        if let Some(cases) = conditional.remove(name) {
            check_conditional_depths(&run, &cases)?;
            run.selected_variations = cases;
        }
        runs.push(run);
    }
    Ok(runs)
}

fn check_conditional_depths(run: &Run, cases: &Cases) -> TestResult {
    for &depth in cases.variations.keys() {
        let next = next_depth(depth)?;
        if !run.depths.get(&depth).is_some_and(|depth| {
            depth
                .finish
                .as_ref()
                .is_some_and(|finish| finish.score.is_some())
        }) || run
            .depths
            .get(&next)
            .is_none_or(|depth| depth.attempts.is_empty())
        {
            return Err(format!(
                "{}: selected variation at depth {depth} has no staged finish and following search",
                run.name
            )
            .into());
        }
    }
    Ok(())
}

fn run(
    name: &'static str,
    root_name: &str,
    requested: &str,
    eligible: &'static str,
    table: &'static str,
    declared: &str,
    lines: &[Vec<&'static str>],
) -> TestResult<Run> {
    let mut depths: BTreeMap<u8, Depth> = BTreeMap::new();
    let mut interruptions = Vec::new();
    for fields in lines.iter().filter(|fields| fields.get(1) == Some(&name)) {
        match fields.as_slice() {
            [
                "attempt",
                _,
                depth,
                number,
                low,
                high,
                outcome,
                exact,
                reason,
            ] => {
                let attempts = &mut depths.entry(depth.parse()?).or_default().attempts;
                if number.parse::<usize>()? != attempts.len() + 1 {
                    return Err(format!("{name}/{depth}: attempt {number} out of order").into());
                }
                attempts.push(ExpectedAttempt {
                    bounds: (low.parse()?, high.parse()?),
                    result: ResultKind::parse(outcome)?,
                    exact: (*exact != "-").then(|| exact.parse()).transpose()?,
                    reason,
                });
            }
            ["finish", _, depth, score, best, entry] => {
                let depth = depths.entry(depth.parse()?).or_default();
                if depth.finish.replace(finish(score, best, entry)?).is_some() {
                    return Err(format!("{name}: repeated finish fields").into());
                }
            }
            ["rank", _, depth, place, movement, score, origin, _] => {
                let ranks = &mut depths.entry(depth.parse()?).or_default().ranks;
                if place.parse::<usize>()? != ranks.len() + 1 {
                    return Err(format!("{name}/{depth}: rank {place} out of order").into());
                }
                ranks.push(Rank {
                    movement,
                    score: score.parse()?,
                    origin,
                });
            }
            ["terminal", ..] => depths.entry(0).or_default().terminal = true,
            ["interrupt", _, depth, attempt, keeps, score, best, entry] => {
                interruptions.push(Interruption {
                    depth: depth.parse()?,
                    attempt: attempt.parse()?,
                    keeps: keeps.parse()?,
                    finish: finish(score, best, entry)?,
                });
            }
            ["run", ..] => {}
            _ => return Err(format!("bad run line: {fields:?}").into()),
        }
    }
    if !depths.contains_key(&0) && !depths.keys().copied().eq(declared_depths(declared)?) {
        return Err(format!("{name}: attempted depths disagree with {declared}").into());
    }
    Ok(Run {
        name,
        root: root(root_name)?,
        requested: requested.parse()?,
        eligible: moves(eligible),
        table,
        depths,
        interruptions,
        selected_variations: Cases::default(),
    })
}

#[test]
fn every_staged_aspiration_root_record_is_present() -> TestResult {
    let mut roots = std::collections::BTreeSet::new();
    let mut scored_depths = 0;
    let mut terminal_depths = 0;
    let mut root_scores = 0;
    for fields in data_lines(ROOTS) {
        match fields.as_slice() {
            ["root", name, ..] => assert!(roots.insert(*name), "duplicate root {name}"),
            ["depth", _, _, _, _, _, "-"] => terminal_depths += 1,
            ["depth", _, _, _, _, _, scores] => {
                scored_depths += 1;
                root_scores += scores.split_ascii_whitespace().count();
            }
            _ => return Err(format!("invalid staged root fields {fields:?}").into()),
        }
    }
    assert_eq!(
        (roots.len(), scored_depths, terminal_depths, root_scores),
        (26, 125, 5, 930)
    );
    Ok(())
}

#[test]
fn every_staged_aspiration_run_record_is_present() -> TestResult {
    let runs = runs()?;
    assert_eq!(runs.len(), 40);
    assert!(runs.iter().any(|run| run.name == "selected-origin"));
    assert!(runs.iter().any(|run| run.name == "selected-origin-tie"));
    assert_eq!(
        runs.iter()
            .map(|run| run.interruptions.len())
            .sum::<usize>(),
        12
    );
    assert_eq!(supplemental_runs()?.len(), 2);
    let depths: Vec<_> = runs.iter().flat_map(|run| run.depths.values()).collect();
    check_attempts(&depths);
    check_finishes(&depths);
    Ok(())
}

fn check_attempts(depths: &[&Depth]) {
    assert_eq!(
        depths
            .iter()
            .map(|depth| depth.attempts.len())
            .sum::<usize>(),
        232
    );
    assert_eq!(depths.iter().filter(|depth| depth.terminal).count(), 1);
    assert_eq!(
        depths.iter().map(|depth| depth.ranks.len()).sum::<usize>(),
        198
    );
}

fn check_finishes(depths: &[&Depth]) {
    let finishes: Vec<_> = depths
        .iter()
        .filter_map(|depth| depth.finish.as_ref())
        .collect();
    assert_eq!(
        finishes
            .iter()
            .filter(|finish| finish.score.is_some())
            .count(),
        187
    );
    assert_eq!(
        finishes
            .iter()
            .filter(|finish| finish.score.is_none())
            .count(),
        12
    );
}

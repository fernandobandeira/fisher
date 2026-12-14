#![cfg(test)]
//! Independent complete variations and their required attempts at the next depth.

use std::collections::{BTreeMap, BTreeSet};

use rules::{Move, Position, Promotion};

use super::{
    Go, TestResult,
    data::{ExpectedAttempt, ResultKind},
    move_text,
};
use crate::tests::draws::data_lines;

#[derive(Default)]
pub(super) struct Cases {
    pub(super) variations: BTreeMap<u8, Vec<Variation>>,
    pub(super) branches: BTreeMap<(u8, &'static str), Vec<ExpectedAttempt>>,
}

pub(super) struct Variation {
    moves: Vec<&'static str>,
    source: &'static str,
    start: &'static str,
}

impl Cases {
    pub(super) fn parse(text: &'static str) -> TestResult<BTreeMap<&'static str, Self>> {
        let mut by_run: BTreeMap<_, Self> = BTreeMap::new();
        for fields in data_lines(text) {
            match fields.as_slice() {
                [
                    "variation",
                    run,
                    depth,
                    movement,
                    number,
                    moves,
                    source,
                    start,
                ] => {
                    let variations = by_run
                        .entry(*run)
                        .or_default()
                        .variations
                        .entry(depth.parse()?)
                        .or_default();
                    check_number(run, number, variations.len())?;
                    let moves: Vec<_> = moves.split(' ').collect();
                    if moves.first() != Some(movement)
                        || moves.contains(&"")
                        || variations.iter().any(|variation| variation.moves == moves)
                    {
                        return Err(format!(
                            "{run} depth {depth}: invalid or duplicate complete variation {moves:?}"
                        )
                        .into());
                    }
                    variations.push(Variation {
                        moves,
                        source,
                        start,
                    });
                }
                [
                    "branch",
                    run,
                    depth,
                    source,
                    number,
                    low,
                    high,
                    outcome,
                    exact,
                    reason,
                ] => {
                    let attempts = by_run
                        .entry(*run)
                        .or_default()
                        .branches
                        .entry((depth.parse()?, *source))
                        .or_default();
                    check_number(run, number, attempts.len())?;
                    attempts.push(ExpectedAttempt {
                        bounds: (low.parse()?, high.parse()?),
                        result: ResultKind::parse(outcome)?,
                        exact: Some(exact.parse()?),
                        reason,
                    });
                }
                _ => return Err(format!("bad selected variation record: {fields:?}").into()),
            }
        }
        if by_run.is_empty() {
            return Err("variations.tsv has no cases".into());
        }
        for cases in by_run.values() {
            cases.check_links()?;
        }
        Ok(by_run)
    }

    fn check_links(&self) -> TestResult {
        let mut linked = BTreeSet::new();
        for (&depth, variations) in &self.variations {
            let next = next_depth(depth)?;
            for variation in variations {
                self.attempts(next, variation)?;
                linked.insert((next, variation.source));
            }
        }
        if linked.is_empty() || !linked.into_iter().eq(self.branches.keys().copied()) {
            return Err("missing or unmatched selected variation branch".into());
        }
        Ok(())
    }

    pub(super) fn requires_branch(&self, depth: u8) -> bool {
        self.branches.keys().any(|&(next, _)| next == depth)
    }

    pub(super) fn selected(
        &self,
        depth: u8,
        variation: &[Move],
        source: &str,
    ) -> TestResult<&Variation> {
        let text: Vec<_> = variation.iter().copied().map(move_text).collect();
        let chosen = self
            .variations
            .get(&depth)
            .and_then(|variations| {
                variations.iter().find(|staged| {
                    staged
                        .moves
                        .iter()
                        .copied()
                        .eq(text.iter().map(String::as_str))
                })
            })
            .ok_or_else(|| {
                format!(
                    "depth {depth}: no independently staged complete variation matching {text:?}"
                )
            })?;
        if chosen.source != source {
            return Err(format!(
                "depth {depth}: selected variation has verified source {source}, staged {}",
                chosen.source
            )
            .into());
        }
        Ok(chosen)
    }

    pub(super) fn attempts(
        &self,
        depth: u8,
        variation: &Variation,
    ) -> TestResult<&[ExpectedAttempt]> {
        let attempts = self
            .branches
            .get(&(depth, variation.source))
            .ok_or("selected variation has no linked branch")?;
        let first = attempts.first().ok_or("empty attempt branch")?;
        let start = if first.bounds == super::FULL_BOUNDS {
            "full"
        } else {
            "narrow"
        };
        if start != variation.start {
            return Err(format!(
                "depth {depth}: source {} requires {}, linked branch starts {start}",
                variation.source, variation.start
            )
            .into());
        }
        Ok(attempts)
    }
}

fn check_number(run: &str, text: &str, prior: usize) -> TestResult {
    if text.parse::<usize>()? == prior + 1 {
        Ok(())
    } else {
        Err(format!("{run}: number {text} out of order").into())
    }
}

pub(super) fn next_depth(depth: u8) -> TestResult<u8> {
    depth
        .checked_add(1)
        .ok_or_else(|| "no depth follows the selected variation".into())
}

#[test]
fn every_staged_complete_variation_selects_its_own_attempt_branch() -> TestResult {
    let mut sources = BTreeSet::new();
    let mut rook_promotion = false;
    for run in super::data::runs()? {
        let go = Go::new(&run, crate::TranspositionTable::with_entries(0))?;
        for (&depth, variations) in &run.selected_variations.variations {
            for variation in variations {
                let (source, promotes_to_rook) = check_variation(&go, depth, variation)?;
                sources.insert(source);
                rook_promotion |= promotes_to_rook;
            }
        }
    }
    assert!(
        sources.contains("rule"),
        "no independently staged draw by rule branch"
    );
    assert!(
        sources.contains("tb-exact"),
        "no independently staged exact table draw branch"
    );
    assert!(rook_promotion, "no independently staged underpromotion");
    Ok(())
}

fn check_variation(go: &Go<'_>, depth: u8, staged: &Variation) -> TestResult<(&'static str, bool)> {
    let run = go.run;
    let score = run
        .depths
        .get(&depth)
        .and_then(|depth| depth.finish.as_ref())
        .and_then(|finish| finish.score)
        .ok_or("complete variations require a staged score")?;
    let variation = play_variation(&run.root.position, &staged.moves)?;
    go.check_prefix_scores(depth, score, &variation)?;
    let source = go.replayed_origin(depth, &variation)?;
    let cases = &run.selected_variations;
    let selected = cases.selected(depth, &variation, source)?;
    cases.attempts(next_depth(depth)?, selected)?;
    let other_source = if source == "rule" { "tb-exact" } else { "rule" };
    assert!(
        cases.selected(depth, &variation, other_source).is_err(),
        "wrong source accepted for a complete variation"
    );
    let (last, prefix) = variation.split_last().ok_or("empty variation")?;
    assert!(
        cases.selected(depth, prefix, source).is_err(),
        "a truncated variation matched"
    );
    let surplus: Vec<_> = variation.iter().chain([last]).copied().collect();
    assert!(
        cases.selected(depth, &surplus, source).is_err(),
        "a variation with a surplus move matched"
    );
    Ok((
        source,
        variation
            .iter()
            .any(|movement| movement.promotion() == Some(Promotion::Rook)),
    ))
}

fn play_variation(root: &Position, texts: &[&str]) -> TestResult<Vec<Move>> {
    let mut position = *root;
    texts
        .iter()
        .map(|text| {
            let movement = position
                .legal_moves()
                .into_iter()
                .find(|&movement| move_text(movement) == *text)
                .ok_or_else(|| {
                    format!("illegal move {text} in an independently staged variation")
                })?;
            position = position
                .play(movement)
                .ok_or("staged move could not be played")?;
            Ok(movement)
        })
        .collect()
}

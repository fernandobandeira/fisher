#![cfg(test)]
//! Exercise each observation check with a single lost contribution on a
//! disposable copy of a real observation.

use std::collections::{BTreeMap, BTreeSet};

use rules::Position;

use shakmaty::Position as _;

use crate::tests::observer::Event;

use super::{Attempt, Checked, Outcome, Reached, Record, TestResult, Walk};

pub(super) enum Loss {
    Attempt(&'static str, usize, usize),
    Retried(&'static str, usize, usize),
    Finished(&'static str, usize),
}

impl Loss {
    fn diagnostic(&self) -> String {
        match *self {
            Self::Attempt(_, index, _) => format!("attempt {index},"),
            Self::Retried(_, play, _) => format!("play {play} returned"),
            Self::Finished(_, _) => "finished root return across attempts".to_owned(),
        }
    }

    fn apply(&self, record: &mut Record) -> TestResult<&'static str> {
        match *self {
            Self::Attempt(name, index, length) => {
                let attempt = record
                    .attempts
                    .get_mut(index)
                    .ok_or("missing attempt to break")?;
                attempt.plies_before_reset = Some(length);
                Ok(name)
            }
            Self::Retried(name, play, length) => {
                let outcome = record
                    .retried_move_plies
                    .iter_mut()
                    .find(|entry| entry.0 == play)
                    .ok_or("missing retried move to break")?;
                outcome.1 = length;
                Ok(name)
            }
            Self::Finished(name, length) => {
                record.finished_plies_before_reset = Some(length);
                Ok(name)
            }
        }
    }
}

impl Walk<'_> {
    pub(super) fn losses(
        &self,
        lengths: &[Option<usize>],
        finished: Option<usize>,
    ) -> TestResult<Vec<Loss>> {
        let mut losses = Vec::new();
        for (index, attempt) in self.record.attempts.iter().enumerate() {
            let Some(length) = lengths
                .get(index)
                .copied()
                .flatten()
                .filter(|&length| length > 0)
            else {
                continue;
            };
            let Some(Outcome::Score(value)) = attempt.outcome else {
                return Err("a finished attempt has no returned value".into());
            };
            let entry = attempt.entry.plays;
            let exit = attempt.exit.ok_or("a finished attempt has no exit")?.plays;
            if let Some(loss) = self.bound_branch(index, length, value, &losses)? {
                losses.push(loss);
            }
            if entry == exit
                && self
                    .returns
                    .iter()
                    .any(|returned| returned.attempt == index)
            {
                losses.push(Loss::Attempt("transposition table return field", index, 0));
            }
            let without_evasions = self.without_edges(index, None, |play| {
                self.paths
                    .depth(play)
                    .map(|ply| ply > usize::from(attempt.ply) + attempt.remaining)
            })?;
            if without_evasions < length {
                losses.push(Loss::Attempt(
                    "quiet evasions past the horizon",
                    index,
                    without_evasions,
                ));
            }
            let without_edge = self.without_edges(index, None, |play| {
                self.paths
                    .position(play)
                    .map(|position| position.halfmoves() == 100)
            })?;
            if without_edge < length {
                losses.push(Loss::Attempt(
                    "the edge at a halfmove clock of 100",
                    index,
                    without_edge,
                ));
            }
        }
        if let Some(plies) = finished.filter(|&plies| plies > 0) {
            losses.push(Loss::Finished("finished root field", 0));
            if let Some(last) = self.record.roots.last()
                && let Some(last_length) = lengths.get(last.index).copied().flatten()
                && last_length < plies
            {
                losses.push(Loss::Finished("an aspiration retry", last_length));
            }
        }
        if let Some(lost) = self.parent_without_table_return()? {
            losses.push(lost);
        }
        Ok(losses)
    }

    fn bound_branch(
        &self,
        index: usize,
        length: usize,
        value: i32,
        losses: &[Loss],
    ) -> TestResult<Option<Loss>> {
        let attempt = self.attempt(index)?;
        let label = if value <= attempt.bounds.0 {
            "a branch of a fail low"
        } else if value >= attempt.bounds.1 {
            "a branch of a fail high"
        } else {
            return Ok(None);
        };
        if losses
            .iter()
            .any(|loss| matches!(loss, Loss::Attempt(name, ..) if *name == label))
        {
            return Ok(None);
        }
        for play in self.record.moves_of(index) {
            let shortened =
                self.without_edges(index, None, |reached| self.reached_through(reached, play))?;
            if shortened < length {
                return Ok(Some(Loss::Attempt(label, index, shortened)));
            }
        }
        Ok(None)
    }

    fn reached_through(&self, mut reached: Reached, branch: usize) -> TestResult<bool> {
        while let Reached::By(index) = reached {
            if index == branch {
                return Ok(true);
            }
            reached = self
                .record
                .plays
                .get(index)
                .ok_or("missing branch play")?
                .from;
        }
        Ok(false)
    }

    fn parent_without_table_return(&self) -> TestResult<Option<Loss>> {
        for returned in self.returns.iter().filter(|returned| returned.plies > 0) {
            let Some(parent) = self.attempt(returned.attempt)?.parent else {
                continue;
            };
            let shorter = self.without_edges(parent, Some(returned.attempt), |_| Ok(false))?;
            if shorter < self.length(parent)? {
                return Ok(Some(Loss::Attempt(
                    "a parent losing a table return",
                    parent,
                    shorter,
                )));
            }
        }
        Ok(None)
    }

    pub(super) fn parent_without_first(&self, first: usize) -> TestResult<Option<Loss>> {
        let first = self.attempt(first)?;
        let Some(parent) = first.parent else {
            return Err("a principal variation search attempt has no parent".into());
        };
        let exit = first.exit.ok_or("a retry followed an unclosed attempt")?;
        let discarded = first.entry.plays..exit.plays;
        let length = self.length(parent)?;
        let shortened = self.without_edges(parent, None, |play| {
            Ok(matches!(play, Reached::By(index) if discarded.contains(&index)))
        })?;
        Ok((length > shortened).then_some(Loss::Attempt(
            "first narrow attempt lost at the parent",
            parent,
            shortened,
        )))
    }

    fn without_edges(
        &self,
        index: usize,
        dropped_return: Option<usize>,
        lost: impl Fn(Reached) -> TestResult<bool>,
    ) -> TestResult<usize> {
        let attempt = self.attempt(index)?;
        let exit = attempt.exit.ok_or("missing attempted exit")?;
        let depth = self.paths.depth(attempt.reached)?;
        let mut longest = 0;
        for play in attempt.entry.plays..exit.plays {
            let reached = Reached::By(play);
            if !lost(reached)?
                && let Some(quiet) = self.quiet_from(depth, reached)?
            {
                longest = longest.max(quiet);
            }
        }
        for returned in &self.returns {
            let reached = self.attempt(returned.attempt)?.reached;
            if Some(returned.attempt) != dropped_return
                && self.inside(returned.attempt, index)?
                && !lost(reached)?
                && let Some(quiet) = self.quiet_from(depth, reached)?
            {
                longest = longest.max(quiet + returned.plies);
            }
        }
        Ok(longest)
    }
}

impl Checked {
    pub(in crate::tests) fn exercise_missing_plies(
        &mut self,
        root: &Position,
        record: &Record,
        found: &mut BTreeSet<&'static str>,
    ) -> TestResult {
        if self.losses.iter().all(|loss| match *loss {
            Loss::Attempt(name, ..) | Loss::Retried(name, ..) | Loss::Finished(name, ..) => {
                found.contains(name)
            }
        }) {
            return Ok(());
        }
        // Fill only the observation fields. This control tests the
        // comparisons independently of the future adapter.
        let mut projected = record.clone();
        for (attempt, expected) in projected.attempts.iter_mut().zip(&self.attempts) {
            attempt.plies_before_reset = *expected;
        }
        for slot in &mut self.slots {
            slot.slot.clock_and_plies = slot.expected;
        }
        projected.retried_move_plies = retry_returns(root, record, |index, _| {
            self.attempts
                .get(index)
                .copied()
                .ok_or("missing projected attempt".into())
        })?
        .into_iter()
        .map(|(_, play, plies)| (play, plies))
        .collect();
        projected.finished_plies_before_reset = self.finished;
        self.compare_plies(&projected, "intact observation control")?;
        for loss in &self.losses {
            let mut broken = projected.clone();
            let name = loss.apply(&mut broken)?;
            if !found.contains(name) {
                let error = self
                    .compare_plies(&broken, "single omitted contribution")
                    .err()
                    .ok_or("a dropped contribution passed")?;
                assert!(
                    error.to_string().contains(&loss.diagnostic()),
                    "wrong diagnostic: {error}"
                );
                found.insert(name);
            }
        }
        Ok(())
    }
}

// Make observations in the order the real search left its attempts. The
// clock after the incoming move tells this control whether it was a reset.
fn retry_returns(
    root: &Position,
    record: &Record,
    length: impl Fn(usize, &Attempt) -> TestResult<Option<usize>>,
) -> TestResult<Vec<(usize, usize, usize)>> {
    let positions = played_positions(root, record)?;
    let mut first_by_play = BTreeMap::new();
    let mut returns = Vec::new();
    for event in &record.events {
        let Event::Leave(index) = *event else {
            continue;
        };
        let attempt = record
            .attempts
            .get(index)
            .ok_or("left an unknown attempt")?;
        let Reached::By(play) = attempt.reached else {
            continue;
        };
        if let Some(plies) = length(index, attempt)?
            && let Some(first) = first_by_play.insert(play, plies)
        {
            let position = positions.get(play).ok_or("retried an unknown play")?;
            let plies = if position.halfmove_clock() == 0 {
                0
            } else {
                1 + first.max(plies)
            };
            returns.push((index, play, plies));
        }
    }
    Ok(returns)
}

fn played_positions(root: &Position, record: &Record) -> TestResult<Vec<Position>> {
    let mut positions = Vec::new();
    for play in &record.plays {
        let before = match play.from {
            Reached::Root => root,
            Reached::By(index) => positions.get(index).ok_or("missing earlier position")?,
            Reached::Elsewhere => return Err("play left the observed search".into()),
        };
        positions.push(
            before
                .play(play.movement)
                .ok_or("could not replay legal move")?,
        );
    }
    Ok(positions)
}

// This control has no table entries. Derive the length from actual move
// clocks and absolute plies while the attempt was open. It never reads the
// verifier's expected attempts, expected retries, or shakmaty replay.
fn played_length(
    record: &Record,
    positions: &[Position],
    attempt: &Attempt,
) -> TestResult<Option<usize>> {
    if !matches!(attempt.outcome, Some(Outcome::Score(_))) {
        return Ok(None);
    }
    let exit = attempt.exit.ok_or("retry did not leave")?;
    let mut longest = 0;
    for play in attempt.entry.plays..exit.plays {
        let depth = record
            .plays
            .get(play)
            .and_then(|move_| move_.depth)
            .ok_or("missing play depth")?;
        let distance = depth
            .checked_sub(usize::from(attempt.ply))
            .ok_or("play above retry")?;
        let clock = positions
            .get(play)
            .ok_or("missing position below retry")?
            .halfmove_clock();
        if clock >= u64::try_from(distance)? {
            longest = longest.max(distance);
        }
    }
    Ok(Some(longest))
}

impl Checked {
    pub(in crate::tests) fn exercise_nested_retries(
        &self,
        root: &Position,
        record: &Record,
    ) -> TestResult<bool> {
        assert!(
            record.table.iter().all(|event| {
                !matches!(
                    event.access,
                    super::TableAccess::Read {
                        cutoff: Some(_),
                        ..
                    }
                )
            }),
            "nested retry control needs a table of zero entries"
        );
        let positions = played_positions(root, record)?;
        let returns = retry_returns(root, record, |_, attempt| {
            played_length(record, &positions, attempt)
        })?;
        let Some([(outer, play, _), _]) = returns
            .windows(2)
            .find(|pair| matches!(pair, [(first, _, _), (second, _, _)] if first > second))
        else {
            return Ok(false);
        };
        let intact = returns
            .iter()
            .map(|&(_, play, plies)| (play, plies))
            .collect::<Vec<_>>();
        self.compare_retries(&intact, "nested retry control")?;
        for (fault, diagnostic) in [
            (RetryFault::Wrong, "returned"),
            (RetryFault::Missing, "missing return"),
            (RetryFault::Duplicated, "duplicate return"),
        ] {
            let mut broken = intact.clone();
            fault.apply(&mut broken, *play)?;
            let error = self
                .compare_retries(&broken, "nested retry control")
                .err()
                .ok_or("nested retry fault passed")?;
            assert!(
                error.to_string().contains(diagnostic),
                "wrong nested retry diagnostic at attempt {outer}: {error}"
            );
        }
        Ok(true)
    }
}

enum RetryFault {
    Wrong,
    Missing,
    Duplicated,
}

impl RetryFault {
    fn apply(self, returns: &mut Vec<(usize, usize)>, play: usize) -> TestResult {
        let index = returns
            .iter()
            .position(|&(index, _)| index == play)
            .ok_or("missing nested return")?;
        match self {
            Self::Wrong => {
                returns.get_mut(index).ok_or("missing nested return")?.1 += 1;
            }
            Self::Missing => {
                returns.remove(index);
            }
            Self::Duplicated => {
                let duplicate = *returns.get(index).ok_or("missing nested return")?;
                returns.push(duplicate);
            }
        }
        Ok(())
    }
}

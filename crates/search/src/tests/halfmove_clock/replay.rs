#![cfg(test)]
//! Read the legal paths, independently of the search's return values.

use std::{collections::BTreeMap, ops::Range};

use rules::Position;
use shakmaty::{Chess, Position as _, uci::UciMove};

use crate::tests::{
    comparison::move_text,
    observer::{
        Attempt, Outcome, Reached, Record, TableAccess, TableEvent, TableImage, TableOffer,
        TableSlot,
    },
    plain_minimax::chess_position,
};

use super::TestResult;

struct Played {
    position: Chess,
    depth: usize,
    quiet: usize,
}

struct Paths {
    root: Chess,
    played: Vec<Played>,
}

impl Paths {
    fn replay(root: &Position, record: &Record) -> TestResult<Self> {
        let mut paths = Self {
            root: chess_position(root),
            played: Vec::new(),
        };
        for play in &record.plays {
            let before = paths.position(play.from)?;
            let movement = move_text(play.movement)
                .parse::<UciMove>()?
                .to_move(before)?;
            let depth = paths.depth(play.from)? + 1;
            assert_eq!(play.depth, Some(depth), "played move at wrong ply");
            let quiet = if movement.is_zeroing() {
                0
            } else {
                paths.quiet(play.from)? + 1
            };
            paths.played.push(Played {
                position: before.clone().play(movement)?,
                depth,
                quiet,
            });
        }
        Ok(paths)
    }

    fn position(&self, reached: Reached) -> TestResult<&Chess> {
        match reached {
            Reached::Root => Ok(&self.root),
            Reached::By(play) => self
                .played
                .get(play)
                .map(|play| &play.position)
                .ok_or("missing played position".into()),
            Reached::Elsewhere => Err("search left its legal path".into()),
        }
    }

    fn depth(&self, reached: Reached) -> TestResult<usize> {
        match reached {
            Reached::Root => Ok(0),
            Reached::By(play) => self
                .played
                .get(play)
                .map(|play| play.depth)
                .ok_or("missing played ply".into()),
            Reached::Elsewhere => Err("search left its legal path".into()),
        }
    }

    fn quiet(&self, reached: Reached) -> TestResult<usize> {
        match reached {
            Reached::Root => Ok(0),
            Reached::By(play) => self
                .played
                .get(play)
                .map(|play| play.quiet)
                .ok_or("missing played move".into()),
            Reached::Elsewhere => Err("search left its legal path".into()),
        }
    }
}

#[derive(Clone, Copy)]
struct Returned {
    attempt: usize,
    plies: usize,
}

/// Track the independently derived plies for the real slots. A table return
/// brings the plies derived from its own search, including earlier returns.
/// Neither this map nor its computation reads the candidate's plies.
#[derive(Clone, Default)]
pub(in crate::tests) struct Table {
    slots: BTreeMap<usize, Slot>,
}

fn cluster(capacity: usize, hash: u64) -> TestResult<Range<usize>> {
    let start = 4 * usize::try_from(hash % u64::try_from(capacity.div_ceil(4).max(1))?)?;
    Ok(start..capacity.min(start + 4))
}

struct Walk<'a> {
    paths: Paths,
    record: &'a Record,
    capacity: usize,
    returns: Vec<Returned>,
    reads: Vec<reads::ReadCheck>,
    probe_limit: usize,
}

impl Walk<'_> {
    fn length(&self, index: usize) -> TestResult<usize> {
        let attempt = self.attempt(index)?;
        let exit = attempt.exit.ok_or("attempt has no exit")?;
        let depth = self.paths.depth(attempt.reached)?;
        let mut length = 0;
        for play in attempt.entry.plays..exit.plays {
            if let Some(quiet) = self.quiet_from(depth, Reached::By(play))? {
                length = length.max(quiet);
            }
        }
        for returned in &self.returns {
            if self.inside(returned.attempt, index)?
                && let Some(quiet) =
                    self.quiet_from(depth, self.attempt(returned.attempt)?.reached)?
            {
                length = length.max(quiet + returned.plies);
            }
        }
        Ok(length)
    }

    fn quiet_from(&self, from: usize, to: Reached) -> TestResult<Option<usize>> {
        let distance = self
            .paths
            .depth(to)?
            .checked_sub(from)
            .ok_or("played above the attempt")?;
        Ok((self.paths.quiet(to)? >= distance).then_some(distance))
    }

    fn attempt(&self, index: usize) -> TestResult<&Attempt> {
        self.record
            .attempts
            .get(index)
            .ok_or("missing attempt".into())
    }

    fn inside(&self, mut at: usize, ancestor: usize) -> TestResult<bool> {
        while at != ancestor {
            let Some(parent) = self.attempt(at)?.parent else {
                return Ok(false);
            };
            assert!(parent < at, "a parent must be entered before the child");
            at = parent;
        }
        Ok(true)
    }

    fn for_write(&self, attempt: usize, ply: u8) -> TestResult<usize> {
        if ply == 0 {
            // Every attempt at this depth can affect the result, including
            // attempts whose bounds forced another search.
            let earlier = self
                .record
                .roots
                .iter()
                .filter(|root| root.index <= attempt);
            earlier
                .map(|root| self.length(root.index))
                .try_fold(0, |max, value| value.map(|value| max.max(value)))
        } else {
            self.length(attempt)
        }
    }
}

#[derive(Clone, Copy)]
struct Slot {
    seen: TableSlot,
    derived: Option<(u64, usize)>,
}

#[derive(Clone, Copy)]
struct SlotCheck {
    event: Option<usize>,
    slot: TableSlot,
    expected: Option<(u64, usize)>,
}

pub(in crate::tests) struct Checked {
    attempts: Vec<Option<usize>>,
    losses: Vec<Loss>,
    slots: Vec<SlotCheck>,
    reads: Vec<reads::ReadCheck>,
    retried_moves: BTreeMap<usize, usize>,
    finished: Option<usize>,
}

impl Checked {
    pub(in crate::tests) fn compare(&self, record: &Record, name: &str) -> TestResult {
        self.compare_reads(name)?;
        self.compare_read_observations(name)?;
        self.compare_plies(record, name)
    }

    fn compare_plies(&self, record: &Record, name: &str) -> TestResult {
        for (index, (attempt, expected)) in record.attempts.iter().zip(&self.attempts).enumerate() {
            if attempt.plies_before_reset != *expected {
                return Err(format!(
                    "{name}: attempt {index}, ply {}, bounds {:?}: plies before the first capture or pawn move {:?}, expected {expected:?}",
                    attempt.ply, attempt.bounds, attempt.plies_before_reset
                ).into());
            }
        }
        self.compare_slots(name)?;
        self.compare_retries(&record.retried_move_plies, name)?;
        if record.finished_plies_before_reset != self.finished {
            return Err(format!("{name}: finished root return across attempts").into());
        }
        Ok(())
    }

    pub(in crate::tests) fn compare_slots(&self, name: &str) -> TestResult {
        for check in &self.slots {
            if check.slot.clock_and_plies != check.expected {
                return Err(format!(
                    "{name}: event {:?} slot {:016x}: stored clock and plies {:?}, expected {:?}",
                    check.event, check.slot.hash, check.slot.clock_and_plies, check.expected
                )
                .into());
            }
        }
        Ok(())
    }

    pub(super) fn root_write(
        &self,
        record: &Record,
        hash: u64,
    ) -> TestResult<(TableSlot, usize, usize)> {
        let last = record
            .roots
            .last()
            .ok_or("missing finished root attempt")?
            .index;
        let final_attempt = self
            .attempts
            .get(last)
            .copied()
            .flatten()
            .ok_or("last root attempt did not finish")?;
        let finished = self.finished.ok_or("depth did not finish")?;
        assert!(
            finished > final_attempt,
            "no earlier root attempt was longer"
        );
        let slot = self
            .slots
            .iter()
            .find(|slot| {
                slot.slot.hash == hash
                    && slot.event.is_some_and(|event| {
                        record
                            .table
                            .get(event)
                            .is_some_and(|event| event.site.hash == hash && event.site.ply == 0)
                    })
            })
            .ok_or("finished root offered no score to an actual slot")?;
        assert_eq!(
            slot.slot.entry.score.map(|(_, bound)| bound),
            Some(super::TableBound::Exact)
        );
        assert_eq!(
            slot.expected.map(|(_, plies)| plies),
            Some(finished),
            "root write did not use every attempt in replay"
        );
        Ok((slot.slot, finished, final_attempt))
    }

    fn compare_retries(&self, returns: &[(usize, usize)], name: &str) -> TestResult {
        let site = "principal variation search returns after two attempts";
        let mut observed = BTreeMap::new();
        for &(play, plies) in returns {
            if observed.insert(play, plies).is_some() {
                return Err(format!("{name}: {site}: duplicate return for play {play}").into());
            }
            let expected = self
                .retried_moves
                .get(&play)
                .ok_or_else(|| format!("{name}: {site}: unexpected return for play {play}"))?;
            if plies != *expected {
                return Err(format!(
                    "{name}: {site}: play {play} returned {plies} plies, expected {expected}"
                )
                .into());
            }
        }
        if let Some(play) = self
            .retried_moves
            .keys()
            .find(|play| !observed.contains_key(play))
        {
            return Err(format!("{name}: {site}: missing return for play {play}").into());
        }
        Ok(())
    }
}

impl Table {
    pub(in crate::tests) fn walk(
        &mut self,
        root: &Position,
        record: &Record,
        before: &TableImage,
    ) -> TestResult<Checked> {
        self.walk_with_probes(root, record, before, 0)
    }

    pub(in crate::tests) fn walk_with_probes(
        &mut self,
        root: &Position,
        record: &Record,
        before: &TableImage,
        probe_limit: usize,
    ) -> TestResult<Checked> {
        let paths = Paths::replay(root, record)?;
        let mut walk = Walk {
            paths,
            record,
            capacity: before.capacity,
            returns: Vec::new(),
            reads: Vec::new(),
            probe_limit,
        };
        assert_eq!(
            self.slots.len(),
            before.entries.len(),
            "unexpected entries before search"
        );
        let mut checks = self.check_initial_slots(before)?;
        for (event, access) in record.table.iter().enumerate() {
            self.access(&mut walk, &mut checks, event, access)?;
        }
        walk.checked(checks)
    }

    fn check_initial_slots(&self, before: &TableImage) -> TestResult<Vec<SlotCheck>> {
        before
            .entries
            .iter()
            .map(|(index, actual)| {
                let source = self
                    .slots
                    .get(index)
                    .ok_or("real starting slot had no earlier write")?;
                assert_eq!(
                    source.seen.hash, actual.hash,
                    "real starting slots disagree with preceding writes"
                );
                Ok(SlotCheck {
                    event: None,
                    slot: *actual,
                    expected: source.derived,
                })
            })
            .collect()
    }

    pub(super) fn plies_at(&self, hash: u64) -> TestResult<usize> {
        self.slots
            .values()
            .find(|slot| slot.seen.hash == hash)
            .and_then(|slot| slot.derived.map(|(_, plies)| plies))
            .ok_or("no independently replayed ordinary score in the real slot".into())
    }

    fn access(
        &mut self,
        walk: &mut Walk<'_>,
        checks: &mut Vec<SlotCheck>,
        event: usize,
        access: &TableEvent,
    ) -> TestResult {
        let site = access.site;
        let index = access.attempt.ok_or("table access has no actual attempt")?;
        let slots = cluster(walk.capacity, site.hash)?;
        match &access.access {
            TableAccess::Read {
                clock,
                bounds,
                movement,
                cutoff,
                ..
            } => {
                let source = self
                    .slots
                    .range(slots)
                    .map(|(_, slot)| *slot)
                    .find(|slot| slot.seen.hash == site.hash);
                walk.check_read(
                    event,
                    index,
                    access,
                    (*clock, *bounds),
                    (*movement, *cutoff),
                    source,
                )?;
                if cutoff.is_some() {
                    let source = source.ok_or("table returned a score with no earlier store")?;
                    walk.returns.push(Returned {
                        attempt: index,
                        plies: source.derived.map_or(0, |(_, plies)| plies),
                    });
                }
            }
            TableAccess::Write {
                offer,
                slots: actual,
                ..
            } => {
                assert_eq!(slots.len(), actual.len(), "table geometry changed");
                let expected = match offer {
                    TableOffer::Search { clock, .. }
                        if *clock < 100_u64.saturating_sub(u64::from(site.depth)) =>
                    {
                        let reached = walk.attempt(index)?.reached;
                        assert_eq!(
                            *clock,
                            u64::from(walk.paths.position(reached)?.halfmoves()),
                            "event {event}: write clock"
                        );
                        Some((*clock, walk.for_write(index, site.ply)?))
                    }
                    TableOffer::Search { .. } | TableOffer::Probe { .. } => None,
                };
                self.written_slots(
                    checks,
                    event,
                    site.hash,
                    slots.zip(actual),
                    *offer,
                    expected,
                );
            }
        }
        Ok(())
    }

    fn written_slots<'a>(
        &mut self,
        checks: &mut Vec<SlotCheck>,
        event: usize,
        hash: u64,
        slots: impl Iterator<Item = (usize, &'a Option<TableSlot>)>,
        offer: TableOffer,
        expected: Option<(u64, usize)>,
    ) {
        for (slot, actual) in slots {
            let previous = self.slots.remove(&slot);
            if let Some(actual) = actual {
                let stored = match offer {
                    TableOffer::Search { .. } if actual.hash == hash && expected.is_some() => {
                        expected
                    }
                    TableOffer::Probe { .. } if actual.hash == hash => None,
                    TableOffer::Search { .. } | TableOffer::Probe { .. } => previous
                        .filter(|slot| slot.seen.hash == actual.hash)
                        .and_then(|slot| slot.derived),
                };
                assert_eq!(
                    stored.is_some(),
                    actual.entry.score.is_some() && !actual.from_probe,
                    "event {event}: ordinary score missing or unexpected in slot {slot}"
                );
                checks.push(SlotCheck {
                    event: Some(event),
                    slot: *actual,
                    expected: stored,
                });
                self.slots.insert(
                    slot,
                    Slot {
                        seen: *actual,
                        derived: stored,
                    },
                );
            }
        }
    }
}

impl Walk<'_> {
    fn checked(&self, checks: Vec<SlotCheck>) -> TestResult<Checked> {
        let record = self.record;
        let attempts = record
            .attempts
            .iter()
            .enumerate()
            .map(|(index, attempt)| {
                if matches!(attempt.outcome, Some(Outcome::Score(_))) {
                    self.length(index).map(Some)
                } else {
                    Ok(None)
                }
            })
            .collect::<TestResult<Vec<_>>>()?;
        let mut retried_moves = BTreeMap::new();
        let mut losses = Vec::new();
        let mut first_by_play = BTreeMap::new();
        for (index, (attempt, length)) in record.attempts.iter().zip(&attempts).enumerate() {
            let Reached::By(play) = attempt.reached else {
                continue;
            };
            if let Some((first_index, first)) = first_by_play.insert(play, (index, *length))
                && let (Some(first), Some(second)) = (first, *length)
            {
                let plies = if self.paths.quiet(attempt.reached)? == 0 {
                    0
                } else {
                    1 + first.max(second)
                };
                assert!(
                    retried_moves.insert(play, plies).is_none(),
                    "more than two successful attempts for play {play}"
                );
                if plies > 0 && first != second {
                    let (name, shortened) = if first > second {
                        (
                            "first narrow attempt of principal variation search",
                            second + 1,
                        )
                    } else {
                        (
                            "second full attempt of principal variation search",
                            first + 1,
                        )
                    };
                    losses.push(Loss::Retried(name, play, shortened));
                    if first > second
                        && self.capacity == 0
                        && let Some(loss) = self.parent_without_first(first_index)?
                    {
                        losses.push(loss);
                    }
                }
            }
        }
        let finished = record
            .roots
            .last()
            .and_then(|root| attempts.get(root.index).copied().flatten())
            .map(|_| {
                record
                    .roots
                    .iter()
                    .filter_map(|root| attempts.get(root.index).copied().flatten())
                    .max()
                    .unwrap_or_default()
            });
        losses.extend(self.losses(&attempts, finished)?);
        Ok(Checked {
            losses,
            attempts,
            slots: checks,
            reads: self.reads.clone(),
            retried_moves,
            finished,
        })
    }
}

mod controls;
pub(in crate::tests) mod reads;
use controls::Loss;

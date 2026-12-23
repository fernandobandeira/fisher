#![cfg(test)]
//! Judge table answers from an earlier write and its independently replayed plies.

use crate::{
    CHECKMATE,
    move_order::MoveKey,
    syzygy::TABLEBASE_WIN,
    tests::observer::{TableAccess, TableBound, TableEvent, TableSite, TableSlot},
};

use super::{Checked, Slot, TestResult, Walk};

type Answer = (Option<MoveKey>, Option<i32>);
type Window = (i32, i32);

#[derive(Clone, Copy)]
pub(super) struct ReadCheck {
    event: usize,
    site: TableSite,
    clock: u64,
    bounds: Window,
    slot: Option<Slot>,
    observed: Answer,
    matched: Option<TableSlot>,
    expected: Answer,
    observed_eligibility: Option<bool>,
    expected_eligibility: Option<bool>,
}

impl Walk<'_> {
    pub(super) fn check_read(
        &mut self,
        event: usize,
        index: usize,
        access: &TableEvent,
        (clock, bounds): (u64, Window),
        observed: Answer,
        slot: Option<Slot>,
    ) -> TestResult {
        use shakmaty::Position as _;

        let TableAccess::Read { matched, .. } = access.access else {
            return Err("cannot check a write as a read".into());
        };
        let site = access.site;
        let attempt = self.attempt(index)?;
        let position = self.paths.position(attempt.reached)?;
        assert_eq!(
            clock,
            u64::from(position.halfmoves()),
            "event {event}: read clock"
        );
        assert_eq!(bounds, attempt.bounds, "event {event}: read bounds");
        assert_eq!(site.ply, attempt.ply, "event {event}: read ply");
        assert_eq!(
            usize::from(site.depth),
            attempt.remaining,
            "event {event}: read remaining depth"
        );
        let within_limit = position.board().occupied().count() <= self.probe_limit;
        let (expected, expected_eligibility) = answer(slot, site, clock, bounds, within_limit)?;
        self.reads.push(ReadCheck {
            event,
            site,
            clock,
            bounds,
            slot,
            observed,
            matched,
            expected,
            observed_eligibility: access.ordinary_eligible,
            expected_eligibility,
        });
        Ok(())
    }
}

impl Checked {
    pub(in crate::tests) fn compare_reads(&self, name: &str) -> TestResult {
        for read in &self.reads {
            if read.matched != read.slot.map(|slot| slot.seen) {
                return Err(format!(
                    "{name}: table read {} matched source {:?}, expected {:?}",
                    read.event,
                    read.matched,
                    read.slot.map(|slot| slot.seen)
                )
                .into());
            }
            if read.observed != read.expected {
                let source = read
                    .slot
                    .map(|slot| (slot.seen.entry.depth, slot.seen.entry.score, slot.derived));
                return Err(format!(
                    "{name}: table read {} of {:016x} at clock {}, remaining depth {}, bounds {:?}, source {source:?}: cutoff {:?}, expected {:?}; hint matches {}",
                    read.event, read.site.hash, read.clock, read.site.depth, read.bounds,
                    read.observed.1, read.expected.1, read.observed.0 == read.expected.0,
                ).into());
            }
        }
        Ok(())
    }

    pub(in crate::tests) fn compare_read_observations(&self, name: &str) -> TestResult {
        for read in &self.reads {
            let metadata = read.matched.and_then(|slot| slot.clock_and_plies);
            let expected = read.slot.and_then(|slot| slot.derived);
            if metadata != expected {
                return Err(format!(
                    "{name}: table read {} source clock and plies {metadata:?}, expected {expected:?}",
                    read.event
                ).into());
            }
            if read.observed_eligibility != read.expected_eligibility {
                return Err(format!(
                    "{name}: table read {} ordinary eligibility {:?}, expected {:?}",
                    read.event, read.observed_eligibility, read.expected_eligibility
                )
                .into());
            }
        }
        Ok(())
    }
}

fn answer(
    slot: Option<Slot>,
    site: TableSite,
    clock: u64,
    (alpha, beta): Window,
    within_limit: bool,
) -> TestResult<(Answer, Option<bool>)> {
    let Some(slot) = slot else {
        return Ok(((None, None), None));
    };
    let movement = slot.seen.entry.movement;
    let Some((score, bound)) = slot.seen.entry.score else {
        return Ok(((movement, None), None));
    };
    let stored_depth = slot.seen.entry.depth;
    let usable = if slot.seen.from_probe {
        clock == 0 && stored_depth >= site.depth
    } else {
        let (stored_clock, plies) = slot
            .derived
            .ok_or("ordinary table read has no replayed source")?;
        ordinary_allowed(
            (stored_depth, stored_clock, plies),
            site.depth,
            clock,
            within_limit,
        )?
    };
    let value = score_at_ply(score, site.ply);
    let reaches_edge = match bound {
        TableBound::Exact => value <= alpha || value >= beta,
        TableBound::Upper => value <= alpha,
        TableBound::Lower => value >= beta,
    };
    Ok((
        (movement, (usable && reaches_edge).then_some(value)),
        (!slot.seen.from_probe).then_some(usable),
    ))
}

pub(in crate::tests) fn score_at_ply(score: i32, ply: u8) -> i32 {
    // Mate and tablebase distances in a slot are relative to its position.
    let magnitude = score.abs();
    if (CHECKMATE - i32::from(u8::MAX)..).contains(&magnitude)
        || (TABLEBASE_WIN - i32::from(u8::MAX)..=TABLEBASE_WIN).contains(&magnitude)
    {
        score - i32::from(ply) * score.signum()
    } else {
        score
    }
}

pub(in crate::tests) fn ordinary_allowed(
    (stored_depth, stored_clock, plies): (u8, u64, usize),
    remaining_depth: u8,
    clock: u64,
    within_limit: bool,
) -> TestResult<bool> {
    Ok(stored_depth == remaining_depth
        && clock < 100_u64.saturating_sub(u64::from(remaining_depth))
        && (stored_clock == clock
            || !(within_limit && (clock == 0 || stored_clock == 0))
                && u64::try_from(plies)? < 100_u64.saturating_sub(stored_clock.max(clock))))
}

#![cfg(test)]
//! Verify table slots, writes, and successful probe opportunities.

use std::collections::BTreeSet;

use rules::Position;

use super::{
    Go, ObservedDepth, TestResult, chess_position, halfmove_clock::effective_probe_limit,
    table_rules,
};
use crate::{
    CHECKMATE,
    syzygy::TABLEBASE_WIN,
    tests::{
        halfmove_clock::replay::reads::ordinary_allowed,
        observer::{
            Outcome, Reached, Record, RootEntry, TableAccess, TableBound, TableImage, TableOffer,
            TableSite, TableSlot,
        },
    },
};

use TableBound::{Exact, Lower, Upper};

pub(super) struct AttemptEvidence {
    pub(super) read: Option<(Option<crate::move_order::MoveKey>, Option<i32>)>,
    pub(super) probe: Option<(i32, TableBound)>,
    pub(super) write: Option<(TableOffer, RootEntry)>,
}

pub(super) struct Audit {
    positions: Vec<Position>,
    pub(super) attempts: Vec<AttemptEvidence>,
}

impl Audit {
    pub(super) fn position<'a>(
        &'a self,
        root: &'a Position,
        reached: Reached,
    ) -> TestResult<&'a Position> {
        match reached {
            Reached::Root => Ok(root),
            Reached::By(play) => self
                .positions
                .get(play)
                .ok_or("play has no position".into()),
            Reached::Elsewhere => Err("search left its variation".into()),
        }
    }
}

pub(super) fn check(go: &Go<'_>, observed: &ObservedDepth, depth: u8) -> TestResult<Audit> {
    let record = &observed.record;
    let root = &go.run.root.position;
    let mut audit = Audit {
        positions: Vec::with_capacity(record.plays.len()),
        attempts: record
            .attempts
            .iter()
            .map(|_| AttemptEvidence {
                read: None,
                write: None,
                probe: None,
            })
            .collect(),
    };
    for play in &record.plays {
        let position = audit
            .position(root, play.from)?
            .play(play.movement)
            .ok_or("cannot replay table position")?;
        assert_eq!(position.position_hash(), play.hash, "played position hash");
        audit.positions.push(position);
    }
    check_table(go, observed, depth, &mut audit)?;
    check_probes(go, record, depth, &mut audit)?;
    Ok(audit)
}

fn check_table(go: &Go<'_>, observed: &ObservedDepth, depth: u8, audit: &mut Audit) -> TestResult {
    let root = &go.run.root.position;
    let record = &observed.record;
    let mut image = observed.table_before.clone();
    let root_hash = root.position_hash();
    assert_eq!(root_slot(&image, root_hash), observed.slot_before);
    let last = record.roots.last().ok_or("missing root attempt")?.index;
    let unrestricted = go.ranks.is_none() && go.eligible.len() == root.legal_moves().len();
    let mut context = AccessCheck {
        root,
        record,
        depth,
        exact_root_write: false,
        probe_limit: effective_probe_limit(go),
    };
    let mut cursor = 0;
    for (number, attempt) in record.roots.iter().enumerate() {
        assert_eq!(
            cursor, attempt.table_at_entry,
            "table work outside its actual root attempt"
        );
        assert_eq!(
            root_slot(&image, root_hash),
            attempt.before.slot,
            "slot at attempt entry"
        );
        let end = record
            .roots
            .get(number + 1)
            .map_or(record.attempts.len(), |next| next.index);
        let events = record
            .table
            .get(cursor..attempt.table_at_exit)
            .ok_or("invalid attempt table range")?;
        context.attempt_accesses(
            audit,
            &mut image,
            events,
            attempt.index..end,
            unrestricted && observed.result.is_some() && attempt.index == last,
        )?;
        cursor = attempt.table_at_exit;
        let after = attempt
            .after
            .as_ref()
            .ok_or("missing attempt return state")?;
        assert_eq!(
            root_slot(&image, root_hash),
            after.slot,
            "slot at attempt return"
        );
    }
    // The caller may offer the exact root score after the root attempt returns.
    context.final_access(
        audit,
        &mut image,
        cursor,
        last,
        unrestricted && observed.result.is_some(),
    )?;
    assert_eq!(
        root_slot(&image, root_hash),
        observed.slot_after,
        "independently reconstructed root slot at return"
    );
    Ok(())
}

struct AccessCheck<'a> {
    root: &'a Position,
    record: &'a Record,
    depth: u8,
    exact_root_write: bool,
    probe_limit: usize,
}

impl AccessCheck<'_> {
    fn final_access(
        &mut self,
        audit: &mut Audit,
        image: &mut TableImage,
        cursor: usize,
        last: usize,
        allow_root_write: bool,
    ) -> TestResult {
        let tail = self
            .record
            .table
            .get(cursor..)
            .ok_or("invalid final table range")?;
        match tail {
            [] => Ok(()),
            [event] => {
                assert!(event.attempt.is_none(), "table work after the last attempt");
                self.exact_root_write = allow_root_write;
                self.check(audit, image, event, last)
            }
            _ => Err("extra table writes after the final attempt".into()),
        }
    }

    fn attempt_accesses(
        &mut self,
        audit: &mut Audit,
        image: &mut TableImage,
        events: &[crate::tests::observer::TableEvent],
        attempts: std::ops::Range<usize>,
        allow_root_write: bool,
    ) -> TestResult {
        self.exact_root_write = allow_root_write;
        for event in events {
            let index = event.attempt.ok_or("table access outside active search")?;
            assert!(
                attempts.contains(&index),
                "table access attributed to a different root attempt"
            );
            self.check(audit, image, event, index)?;
        }
        Ok(())
    }

    fn check(
        &self,
        audit: &mut Audit,
        image: &mut TableImage,
        event: &crate::tests::observer::TableEvent,
        index: usize,
    ) -> TestResult {
        let attempt = self
            .record
            .attempts
            .get(index)
            .ok_or("table access has no live attempt")?;
        let position = audit.position(self.root, attempt.reached)?;
        let site = site(
            self.root,
            self.record,
            attempt.reached,
            self.depth,
            position,
        )?;
        assert_eq!(
            site, event.site,
            "table access used the wrong position, ply or depth"
        );
        let halfmove_clock = position.halfmove_clock();
        let within_limit = event.ordinary_eligible.is_some() && {
            use shakmaty::Position as _;
            chess_position(position).board().occupied().count() <= self.probe_limit
        };
        assert!(site.depth > 0, "table access past the main search horizon");
        let evidence = audit
            .attempts
            .get_mut(index)
            .ok_or("missing table evidence")?;

        match &event.access {
            TableAccess::Read {
                clock,
                bounds,
                matched,
                movement,
                cutoff,
            } => {
                check_read_site(event, attempt, index, (*clock, *bounds), halfmove_clock);
                let expected = read(
                    (matching(image, site.hash), *matched),
                    site,
                    *clock,
                    *bounds,
                    event.ordinary_eligible,
                    within_limit,
                )?;
                assert!(
                    expected == (*movement, *cutoff),
                    "table read ignored independently replayed slots"
                );
                assert!(
                    evidence.read.replace(expected).is_none(),
                    "duplicate table read"
                );
            }
            TableAccess::Write {
                offer,
                offered,
                slots,
            } => {
                assert_eq!(
                    Some(event.plays),
                    attempt.exit.map(|exit| exit.plays),
                    "table write before search completed"
                );
                assert!(
                    evidence.write.replace((*offer, *offered)).is_none(),
                    "duplicate table write for one attempt"
                );
                self.check_write(attempt, site)?;
                verify_and_store(image, site, halfmove_clock, *offer, *offered, slots);
            }
        }
        Ok(())
    }

    fn check_write(
        &self,
        attempt: &crate::tests::observer::Attempt,
        site: TableSite,
    ) -> TestResult {
        let Some(Outcome::Score(score)) = attempt.outcome else {
            return Err("an unfinished attempt wrote to the table".into());
        };
        if site.ply == 0 {
            assert!(
                self.exact_root_write && score > attempt.bounds.0 && score < attempt.bounds.1,
                "ineligible root write"
            );
        }
        Ok(())
    }
}

fn check_read_site(
    event: &crate::tests::observer::TableEvent,
    attempt: &crate::tests::observer::Attempt,
    index: usize,
    (clock, bounds): (u64, (i32, i32)),
    halfmove_clock: u64,
) {
    assert_eq!(
        event.attempt,
        Some(index),
        "a table read must be inside its attempt"
    );
    assert_ne!(
        attempt.reached,
        Reached::Root,
        "root tried to cut off from the table"
    );
    assert_eq!(
        (clock, bounds, event.plays),
        (halfmove_clock, attempt.bounds, attempt.entry.plays)
    );
}

fn site(
    root: &Position,
    record: &Record,
    reached: Reached,
    depth: u8,
    position: &Position,
) -> TestResult<TableSite> {
    let ply = match reached {
        Reached::Root => {
            assert_eq!(root, position);
            0
        }
        Reached::By(play) => u8::try_from(
            record
                .variation(play)
                .ok_or("table access left the variation")?
                .len(),
        )?,
        Reached::Elsewhere => return Err("table access left the variation".into()),
    };
    Ok(TableSite {
        hash: position.position_hash(),
        ply,
        depth: depth.saturating_sub(ply),
    })
}

fn cluster(image: &TableImage, hash: u64) -> std::ops::Range<usize> {
    let clusters = image.capacity.div_ceil(4).max(1);
    let divisor =
        u64::try_from(clusters).unwrap_or_else(|_| unreachable!("the cluster count fits in u64"));
    let index = usize::try_from(hash % divisor)
        .unwrap_or_else(|_| unreachable!("the remainder fits in the original cluster count"));
    let start = index * 4;
    start..(start + 4).min(image.capacity)
}

fn matching(image: &TableImage, hash: u64) -> Option<TableSlot> {
    cluster(image, hash)
        .filter_map(|index| image.entries.get(&index).copied())
        .find(|slot| slot.hash == hash)
}

fn root_slot(image: &TableImage, hash: u64) -> Option<RootEntry> {
    matching(image, hash).map(|slot| slot.entry)
}

fn shift_distance(value: i32, delta: i32) -> i32 {
    let magnitude = value.abs();
    if (CHECKMATE - i32::from(u8::MAX)..).contains(&magnitude)
        || (TABLEBASE_WIN - i32::from(u8::MAX)..=TABLEBASE_WIN).contains(&magnitude)
    {
        value + delta * value.signum()
    } else {
        value
    }
}

fn fits_clock(clock: u64, depth: u8) -> bool {
    clock < 100 - u64::from(depth.min(100))
}

fn read(
    (source, matched): (Option<TableSlot>, Option<TableSlot>),
    site: TableSite,
    clock: u64,
    (alpha, beta): (i32, i32),
    ordinary_eligible: Option<bool>,
    within_limit: bool,
) -> TestResult<(Option<crate::move_order::MoveKey>, Option<i32>)> {
    assert_eq!(matched, source, "table read matched the wrong source");
    let Some(slot) = source else {
        return Ok((None, None));
    };
    let usable = if slot.from_probe {
        clock == 0 && slot.entry.depth >= site.depth
    } else if let Some(actual) = ordinary_eligible {
        let (stored_clock, plies) = slot
            .clock_and_plies
            .ok_or("D190 read has no ordinary slot metadata")?;
        let expected = ordinary_allowed(
            (slot.entry.depth, stored_clock, plies),
            site.depth,
            clock,
            within_limit,
        )?;
        assert_eq!(
            actual, expected,
            "wrong ordinary eligibility before the window"
        );
        expected
    } else {
        slot.entry.depth == site.depth && fits_clock(clock, site.depth)
    };
    let cutoff = slot
        .entry
        .score
        .filter(|_| usable)
        .and_then(|(score, bound)| {
            let score = shift_distance(score, -i32::from(site.ply));
            let cuts = match bound {
                Exact => score <= alpha || score >= beta,
                Upper => score <= alpha,
                Lower => score >= beta,
            };
            cuts.then_some(score)
        });
    Ok((slot.entry.movement, cutoff))
}

fn bound(value: i32, (alpha, beta): (i32, i32)) -> TableBound {
    if value <= alpha {
        Upper
    } else if value >= beta {
        Lower
    } else {
        Exact
    }
}

fn verify_and_store(
    image: &mut TableImage,
    site: TableSite,
    clock: u64,
    offer: TableOffer,
    offered: RootEntry,
    slots: &[Option<TableSlot>],
) {
    let (score, stored_depth, from_probe, usable) = match offer {
        TableOffer::Search {
            value,
            bounds,
            clock: offered_clock,
        } => {
            assert_eq!(offered_clock, clock, "wrong clock on table write");
            (
                (value, bound(value, bounds)),
                site.depth,
                false,
                fits_clock(clock, site.depth),
            )
        }
        TableOffer::Probe { value, bound } => {
            assert!(
                offered.movement.is_none(),
                "a tablebase write offered a move"
            );
            ((value, bound), site.depth.min(248) + 6, true, true)
        }
    };
    let expected = RootEntry {
        depth: stored_depth,
        movement: offered.movement,
        score: Some((shift_distance(score.0, i32::from(site.ply)), score.1)),
    };
    assert_eq!(
        offered, expected,
        "wrong score, bound or depth offered to the table"
    );
    let cluster = cluster(image, site.hash);
    let entry = RootEntry {
        score: expected.score.filter(|_| usable),
        ..expected
    };
    replace(
        image,
        cluster.clone(),
        TableSlot {
            hash: site.hash,
            generation: image.generation,
            from_probe,
            entry,
            clock_and_plies: None,
            probes_below_root: None,
        },
    );
    verify_written_cluster(image, cluster, slots);
}

fn verify_written_cluster(
    image: &mut TableImage,
    cluster: std::ops::Range<usize>,
    slots: &[Option<TableSlot>],
) {
    assert_eq!(
        cluster.len(),
        slots.len(),
        "wrong transposition cluster size"
    );
    for (index, actual) in cluster.zip(slots) {
        // Compare all original fields even for neighbours in an occupied
        // cluster. Only after that comparison carry the observed D200 fields.
        let structure = |slot: TableSlot| TableSlot {
            clock_and_plies: None,
            probes_below_root: None,
            ..slot
        };
        assert_eq!(
            image.entries.get(&index).copied().map(structure),
            actual.map(structure),
            "wrong transposition slot after write"
        );
        if let (Some(expected), Some(actual)) = (image.entries.get_mut(&index), actual) {
            expected.clock_and_plies = actual.clock_and_plies;
            expected.probes_below_root = actual.probes_below_root;
        }
    }
}

fn replace(image: &mut TableImage, cluster: std::ops::Range<usize>, slot: TableSlot) {
    let replacement = cluster.min_by_key(|index| {
        image.entries.get(index).map_or((1, 0), |old| {
            if old.hash == slot.hash {
                (0, 0)
            } else {
                let age = (32 + i32::from(slot.generation) - i32::from(old.generation)) % 32;
                (2, i32::from(old.entry.depth) - 8 * age)
            }
        })
    });
    if let Some(index) = replacement {
        let old = image
            .entries
            .get(&index)
            .copied()
            .filter(|old| old.hash == slot.hash);
        let movement = slot
            .entry
            .movement
            .or(old.and_then(|old| old.entry.movement));
        let mut kept = old
            .filter(|old| slot.entry.score.is_none() && old.entry.score.is_some())
            .unwrap_or(slot);
        kept.generation = slot.generation;
        kept.entry.movement = movement;
        image.entries.insert(index, kept);
    }
}

fn check_probes(go: &Go<'_>, record: &Record, depth: u8, audit: &mut Audit) -> TestResult {
    let rooted = AccessCheck {
        root: &go.run.root.position,
        record,
        depth,
        exact_root_write: false,
        probe_limit: effective_probe_limit(go),
    };
    let tables = table_rules::tables(go.run.root.directories);
    let enabled =
        go.tables.is_some() && table_rules::probes_inside(&tables, &[chess_position(rooted.root)]);
    let (calls, successes) = rooted.recorded_probes(audit, &tables)?;
    rooted.probe_opportunities(audit, enabled, &calls)?;
    assert_eq!(
        record.probes, successes,
        "successful Syzygy probe accounting"
    );
    Ok(())
}

impl AccessCheck<'_> {
    fn recorded_probes(
        &self,
        audit: &mut Audit,
        tables: &table_rules::Tables,
    ) -> TestResult<(
        BTreeSet<usize>,
        Vec<crate::tests::observer::SuccessfulProbe>,
    )> {
        let Self {
            root,
            record,
            depth,
            ..
        } = *self;
        let mut calls = BTreeSet::new();
        let mut successes = Vec::new();
        for call in &record.probe_calls {
            let index = call.attempt.ok_or("probe outside an attempt")?;
            let attempt = record
                .attempts
                .get(index)
                .ok_or("probe without a live attempt")?;
            let position = audit.position(root, attempt.reached)?;
            let site = site(root, record, attempt.reached, depth, position)?;
            assert_eq!(
                (call.reached, call.depth, call.plays),
                (attempt.reached, (site.ply, site.depth), attempt.entry.plays),
                "probe at the wrong position, depth or time"
            );
            assert!(
                calls.insert(index),
                "duplicate attempt at actual Syzygy probe boundary"
            );
            let expected = table_rules::d128(
                tables,
                &chess_position(position),
                site.ply,
                usize::from(site.depth),
            )
            .map(|probe| match probe {
                table_rules::Probe::Exact(value) => (value, Exact),
                table_rules::Probe::Lower(value) => (value, Lower),
                table_rules::Probe::Upper(value) => (value, Upper),
            });
            assert_eq!(
                call.answered, expected,
                "D128 answer at actual Syzygy probe boundary"
            );
            audit
                .attempts
                .get_mut(index)
                .ok_or("missing probe evidence")?
                .probe = expected;
            if let Some((value, bound)) = expected {
                successes.push(crate::tests::observer::SuccessfulProbe {
                    reached: call.reached,
                    ply: site.ply,
                    value,
                    bound,
                });
            }
        }
        Ok((calls, successes))
    }

    fn probe_opportunities(
        &self,
        audit: &Audit,
        enabled: bool,
        calls: &BTreeSet<usize>,
    ) -> TestResult {
        let Self {
            root,
            record,
            depth,
            ..
        } = *self;
        for (index, attempt) in record.attempts.iter().enumerate() {
            let position = audit.position(root, attempt.reached)?;
            let site = site(root, record, attempt.reached, depth, position)?;
            let evidence = audit.attempts.get(index).ok_or("missing read evidence")?;
            let main_search = site.ply > 0 && site.depth > 0;
            assert_eq!(
                evidence.read.is_some(),
                main_search,
                "missing or extra table read"
            );
            let opportunity = enabled
                && main_search
                && evidence.read.is_some_and(|(_, cutoff)| cutoff.is_none())
                && !position.legal_moves().is_empty();
            assert_eq!(
                calls.contains(&index),
                opportunity,
                "missing or extra D128/D137 probe opportunity at search {index}"
            );
        }
        Ok(())
    }
}

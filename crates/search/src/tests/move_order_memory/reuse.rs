#![cfg(test)]

//! Direct callers can select the kind of search on an already used memory.
//! The relations come from fisher-d4k.2.5 comment b90f2761.

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use tablebase::Tablebase;

use crate::tests::{
    MemoryWithTable,
    comparison::move_text,
    draws::data_lines,
    node_budget::{measured_budget, with_node_budget},
    observer::{self, Reached, Record, RootAttempt, RootReason},
    table_rules::COMMITTED,
};
use crate::{FinishedResult, MoveOrderMemory, TablebaseProbing, minimax_variations_with_tablebase};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ROOTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/aspiration-windows/roots.tsv"
));

fn root(name: &str) -> TestResult<Position> {
    let fen = data_lines(ROOTS)
        .find_map(|fields| match fields.as_slice() {
            ["root", id, fen, ..] if *id == name => Some(*fen),
            _ => None,
        })
        .ok_or_else(|| format!("missing staged root {name}"))?;
    Ok(Position::from_fen(fen)?)
}

fn eligible(root: &Position, names: &[&str]) -> TestResult<Vec<Move>> {
    let legal = root.legal_moves();
    names
        .iter()
        .map(|name| {
            legal
                .iter()
                .copied()
                .find(|&movement| move_text(movement) == *name)
                .ok_or_else(|| format!("ineligible witness move {name}").into())
        })
        .collect()
}

struct DepthRun {
    result: Option<FinishedResult>,
    hits: u64,
    trace: Record,
}

impl DepthRun {
    fn first_attempt(&self) -> TestResult<&RootAttempt> {
        self.trace
            .roots
            .first()
            .ok_or_else(|| "no root attempt".into())
    }

    fn first_bounds(&self) -> TestResult<(i32, i32)> {
        self.trace
            .attempts
            .get(self.first_attempt()?.index)
            .map(|attempt| attempt.bounds)
            .ok_or_else(|| "no bounds at the first root attempt".into())
    }

    fn finished(&self) -> TestResult<&FinishedResult> {
        self.result
            .as_ref()
            .ok_or_else(|| "depth did not finish".into())
    }

    fn assert_same_search(&self, twin: &Self) {
        assert_eq!(self.result, twin.result, "finished result");
        assert_eq!(self.hits, twin.hits, "tablebase hits");
        assert_eq!(self.trace.asks, twin.trace.asks, "callback asks");
        let plays = |play: &observer::Play| (play.from, play.movement);
        assert!(
            self.trace
                .plays
                .iter()
                .map(plays)
                .eq(twin.trace.plays.iter().map(plays)),
            "moves played differ"
        );
    }
}

fn search(
    root: &Position,
    depth: u8,
    memory: &mut MemoryWithTable,
    tables: Option<&Tablebase>,
    interrupted: impl FnMut() -> bool,
) -> TestResult<DepthRun> {
    let (answer, trace) = observer::observe_root(root, || {
        minimax_variations_with_tablebase(
            root,
            &[],
            depth,
            NonZeroU8::MIN,
            &mut memory.order,
            (&mut memory.table, tables),
            &mut observer::asking(with_node_budget(interrupted)),
        )
    });
    let (result, hits) = answer?;
    Ok(DepthRun {
        result,
        hits,
        trace,
    })
}

fn new_memory(selective: bool) -> MemoryWithTable {
    let mut memory = MemoryWithTable::with_table_entries(0);
    if selective {
        memory.order = memory.order.with_selective_search(true);
    }
    memory
}

fn finish_through(root: &Position, memory: &mut MemoryWithTable, depth: u8) -> TestResult {
    for depth in 1..=depth {
        search(root, depth, memory, None, || false)?.finished()?;
    }
    Ok(())
}

fn interrupt(root: &Position, memory: &mut MemoryWithTable) -> TestResult {
    // Use the allowance from the staged interrupted-table check. The
    // first-interrupted twin below also has to exhibit usable move order.
    let mut allowed = 0..128;
    let run = search(root, 5, memory, None, || allowed.next().is_none())?;
    assert!(run.result.is_none(), "depth finished before the refusal");
    assert_eq!(run.trace.refusals, 1);
    Ok(())
}

fn used(
    root: &Position,
    selective: bool,
    finished: u8,
    interrupted: bool,
) -> TestResult<MemoryWithTable> {
    let mut memory = new_memory(selective);
    finish_through(root, &mut memory, finished)?;
    if interrupted {
        interrupt(root, &mut memory)?;
    }
    Ok(memory)
}

#[test]
fn a_used_memory_keeps_its_previous_depth_only_for_the_same_search() -> TestResult {
    let _budget = measured_budget(47_842, 2_700);
    let root = root("fail-high")?;
    for selective in [false, true] {
        for interrupted in [false, true] {
            check_depth_reuse(&root, selective, interrupted)?;
        }
    }
    Ok(())
}

fn check_depth_reuse(root: &Position, selective: bool, interrupted: bool) -> TestResult {
    let mut unchanged = used(root, selective, 4, interrupted)?;
    let mut same = used(root, selective, 4, interrupted)?;
    let mut changed = used(root, selective, 4, interrupted)?;
    let mut fresh = new_memory(!selective);
    same.order = same.order.with_selective_search(selective);
    changed.order = changed.order.with_selective_search(!selective);

    let warm = search(root, 5, &mut unchanged, None, || false)?;
    let same = search(root, 5, &mut same, None, || false)?;
    let started = search(root, 5, &mut changed, None, || false)?;
    let cold = search(root, 5, &mut fresh, None, || false)?;
    let warm_start = warm.first_attempt()?;
    assert_eq!(warm_start.reason, RootReason::Narrow);
    assert_ne!(warm.first_bounds()?, cold.first_bounds()?);
    assert!(warm_start.before.remembered_score.is_some());
    assert_ne!(warm_start.before.remembered_variation, []);
    assert_eq!(same.first_attempt()?.before, warm_start.before);
    assert_eq!(same.first_bounds()?, warm.first_bounds()?);
    same.assert_same_search(&warm);
    assert_cold_start(&started, &cold, selective, interrupted)?;
    started.finished()?;
    started.assert_same_search(&cold);

    let continued = search(root, 6, &mut changed, None, || false)?;
    let cold_continued = search(root, 6, &mut fresh, None, || false)?;
    assert_eq!(continued.first_attempt()?.reason, RootReason::Narrow);
    continued.finished()?;
    continued.assert_same_search(&cold_continued);
    Ok(())
}

fn assert_cold_start(
    started: &DepthRun,
    cold: &DepthRun,
    selective: bool,
    interrupted: bool,
) -> TestResult {
    let start = started.first_attempt()?;
    let cold_start = cold.first_attempt()?;
    // Full bounds alone cannot detect the score when its variation is gone.
    assert_eq!(
        start.before.remembered_score, cold_start.before.remembered_score,
        "previous score crossed the search change (from selective={selective}, interrupted={interrupted})"
    );
    assert_eq!(
        start.before.remembered_variation, cold_start.before.remembered_variation,
        "previous variation crossed the search change (from selective={selective}, interrupted={interrupted})"
    );
    assert_eq!(started.first_bounds()?, cold.first_bounds()?);
    Ok(())
}

#[test]
fn the_first_interrupted_depth_leaves_move_order_only_for_the_same_search() -> TestResult {
    let _budget = measured_budget(16_786, 2_015);
    let root = root("fail-high")?;
    for selective in [false, true] {
        let mut unchanged = used(&root, selective, 0, true)?;
        let mut same = used(&root, selective, 0, true)?;
        let mut changed = used(&root, selective, 0, true)?;
        same.order = same.order.with_selective_search(selective);
        changed.order = changed.order.with_selective_search(!selective);

        let warm = search(&root, 5, &mut unchanged, None, || false)?;
        let same = search(&root, 5, &mut same, None, || false)?;
        let cold = search(&root, 5, &mut new_memory(!selective), None, || false)?;
        let started = search(&root, 5, &mut changed, None, || false)?;
        let warm_start = warm.first_attempt()?;
        assert!(warm_start.before.remembered_score.is_none());
        assert_eq!(warm_start.before.remembered_variation, []);
        warm.finished()?;
        cold.finished()?;
        assert_ne!(
            warm.trace.plays, cold.trace.plays,
            "no usable move order survived"
        );
        same.assert_same_search(&warm);
        started.assert_same_search(&cold);
    }
    Ok(())
}

#[test]
fn a_search_change_restores_legal_order_in_a_restricted_root_tie() -> TestResult {
    let root = root("mates-next")?;
    let eligible = eligible(&root, &["b1a1", "b1b2", "b1c1"])?;
    for selective in [false, true] {
        let configured =
            || MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &eligible);
        let mut changed = new_memory(selective);
        changed.order = configured().with_selective_search(selective);
        finish_through(&root, &mut changed, 4)?;
        changed.order = changed.order.with_selective_search(!selective);
        let mut cold = new_memory(!selective);
        cold.order = configured().with_selective_search(!selective);
        let cold = search(&root, 5, &mut cold, None, || false)?;
        let mut allowed = 0..cold.finished()?.nodes;
        let started = search(&root, 5, &mut changed, None, || allowed.next().is_none())?;
        let mut root_moves = started
            .trace
            .plays
            .iter()
            .filter(|play| play.from == Reached::Root);
        assert!(
            root_moves.clone().next().is_some(),
            "no eligible move was played"
        );
        assert!(
            root_moves.all(|play| eligible.contains(&play.movement)),
            "played an ineligible root move"
        );
        let first = started
            .finished()?
            .variations
            .first()
            .and_then(|(_, moves)| moves.first());
        // All three eligible moves tie at this depth in the frozen root.
        assert_eq!(first, eligible.first());
        started.assert_same_search(&cold);
    }
    Ok(())
}

#[test]
fn the_setting_keeps_prepared_root_ranking_and_syzygy_settings() -> TestResult {
    let root = root("ranked")?;
    let tables = Tablebase::open(COMMITTED)?;
    let eligible = eligible(&root, &["e7e8", "f6g6"])?;
    let ranking = Some((
        *eligible.last().ok_or("no eligible move")?,
        u64::try_from(eligible.len())?,
    ));
    for selective in [false, true] {
        for (limit, expected_rank) in [(0, None), (3, ranking)] {
            let settings = TablebaseProbing {
                syzygy_probe_limit: limit,
                syzygy_probe_depth: 2,
                fifty_move_rule: false,
            };
            let mut memory = new_memory(selective);
            memory.order = MoveOrderMemory::with_tablebase_probing(settings, &eligible)
                .with_selective_search(selective);
            let prepared = memory.order.prepare_tablebase(&root, &[], &tables)?;
            assert_eq!(prepared, expected_rank);
            search(&root, 1, &mut memory, Some(&tables), || false)?.finished()?;
            memory.order = memory.order.with_selective_search(!selective);
            let (prepared_again, trace) = observer::observe_root(&root, || {
                memory.order.prepare_tablebase(&root, &[], &tables)
            });
            assert_eq!(trace.ranking_starts, 0, "root ranking was attempted again");
            assert_eq!(prepared_again?, prepared.map(|(best, _)| (best, 0)));
            assert_eq!(
                memory.order.tablebase_probing, settings,
                "Syzygy settings changed"
            );
            let mut twin = new_memory(!selective);
            twin.order = MoveOrderMemory::with_tablebase_probing(settings, &eligible)
                .with_selective_search(!selective);
            twin.order.prepare_tablebase(&root, &[], &tables)?;
            let expected = search(&root, 2, &mut twin, Some(&tables), || false)?;
            let actual = search(&root, 2, &mut memory, Some(&tables), || false)?;
            assert_eq!(
                actual.trace.probes_below_root,
                expected.trace.probes_below_root
            );
            actual.finished()?;
            actual.assert_same_search(&expected);
        }
    }
    Ok(())
}

fn searched_table(root: &Position, selective: bool) -> TestResult<crate::TranspositionTable> {
    let mut owner = MemoryWithTable::default();
    owner.order = owner.order.with_selective_search(selective);
    finish_through(root, &mut owner, 1)?;
    assert!(
        owner.table_entry(root.position_hash()).is_some(),
        "root slot must be warm"
    );
    Ok(owner.table)
}

#[test]
fn the_table_and_move_order_memory_follow_their_own_last_search() -> TestResult {
    let root = root("fail-high")?;
    for selective in [false, true] {
        // The receiving table last saw the new kind through another memory.
        let mut changed = used(&root, !selective, 1, false)?;
        changed.table = searched_table(&root, selective)?;
        changed.order = changed.order.with_selective_search(selective);
        let mut fresh = new_memory(selective);
        fresh.table = searched_table(&root, selective)?;
        let expected = search(&root, 2, &mut fresh, None, || false)?;
        let actual = search(&root, 2, &mut changed, None, || false)?;
        assert!(expected.first_attempt()?.before.slot.is_some());
        assert_eq!(
            actual.first_attempt()?.before,
            expected.first_attempt()?.before,
            "changing the memory affected a table already used by the new kind"
        );
        actual.assert_same_search(&expected);

        // The memory stays in its kind, but the receiving table saw the other.
        let mut unchanged = used(&root, selective, 1, false)?;
        let mut twin = used(&root, selective, 1, false)?;
        unchanged.table = searched_table(&root, !selective)?;
        twin.table = MemoryWithTable::default().table;
        let expected = search(&root, 2, &mut twin, None, || false)?;
        let actual = search(&root, 2, &mut unchanged, None, || false)?;
        let before = &expected.first_attempt()?.before;
        assert!(before.slot.is_none());
        assert!(before.remembered_score.is_some());
        assert_ne!(before.remembered_variation, []);
        assert_eq!(
            &actual.first_attempt()?.before,
            before,
            "clearing the table affected the unchanged memory or retained an old entry"
        );
        actual.assert_same_search(&expected);
    }
    Ok(())
}

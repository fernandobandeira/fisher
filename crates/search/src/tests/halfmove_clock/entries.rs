#![cfg(test)]

use rules::Position;
use tablebase::Tablebase;

use crate::{
    DepthError, MoveOrderMemory, SearchProgress, TablebaseProbing, TranspositionTable,
    move_order::MoveKey, search, syzygy::Probing,
};

use super::{TestResult, at_clock, deepen, observer, replay, table_rules, witnesses};

const FULL: (i32, i32) = (-i32::MAX, i32::MAX);

type ProbeSettings<'a> = Option<(&'a Tablebase, TablebaseProbing)>;

fn with_default_probing(tables: Option<&Tablebase>) -> ProbeSettings<'_> {
    tables.map(|tables| (tables, TablebaseProbing::default()))
}

fn inside(
    position: &Position,
    table: &mut TranspositionTable,
    tables: Option<&Tablebase>,
    window: (i32, i32),
) -> TestResult<(i32, observer::Record)> {
    inside_with_probes(position, table, with_default_probing(tables), window)
}

fn inside_with_probes(
    position: &Position,
    table: &mut TranspositionTable,
    probing: ProbeSettings<'_>,
    window: (i32, i32),
) -> TestResult<(i32, observer::Record)> {
    let mut order = MoveOrderMemory::default();
    let mut progress =
        SearchProgress::new(&[], position, &mut order.killers, &mut order.history, table);
    progress.tablebase = probing.map(|(tables, options)| Probing::new(tables, options));
    let (score, record) = observer::observe_root(position, || {
        let mut interrupted = observer::asking(|| false);
        let attempt = observer::enter(position, 1, window, 1, (0, 0));
        let score = search(
            position,
            1,
            window,
            &mut progress,
            &mut [Vec::new()],
            &[],
            &mut || {
                if interrupted() {
                    Err(DepthError::Interrupted)
                } else {
                    Ok(())
                }
            },
        );
        observer::leave(attempt, &score, (progress.nodes, progress.tablebase_hits));
        score
    });
    Ok((score.map_err(|_| "inside search failed")?, record))
}

type Read = (Option<MoveKey>, Option<i32>);

fn first_read(record: &observer::Record, root: &Position, depth: u8) -> TestResult<Read> {
    let read = record.table.first().ok_or("missing table read")?;
    assert_eq!(read.site.hash, root.position_hash());
    assert_eq!(read.site.depth, depth);
    let observer::TableAccess::Read {
        clock,
        movement,
        cutoff,
        ..
    } = read.access
    else {
        return Err("first table access was not a read".into());
    };
    assert_eq!(clock, root.halfmove_clock());
    Ok((movement, cutoff))
}

fn real_slot(table: &TranspositionTable, position: &Position) -> TestResult<observer::TableSlot> {
    let hash = position.position_hash();
    table
        .observed_image()
        .entries
        .into_values()
        .find(|slot| slot.hash == hash)
        .ok_or_else(|| format!("no real slot for {}", position.to_fen()).into())
}

#[test]
fn a_safe_different_clock_and_the_exact_clock_can_end_search() -> TestResult {
    let witness = witnesses()?
        .into_iter()
        .find(|case| case.name == "w1-97")
        .ok_or("missing W1")?;
    let position = witness.seed;
    let mut table = TranspositionTable::default();
    deepen(&position, &[], 1, &mut table, None)?;
    let source = real_slot(&table, &position)?;
    // The W1 rules proof puts the white checkmate three plies away.
    // The entry counts from its own position, and the read is at ply 1.
    let expected = crate::CHECKMATE - 4;
    for clock in [0, 1] {
        let at = at_clock(&position, clock)?;
        let (answer, observed) = inside(&at, &mut table, None, (-i32::MAX, expected))?;
        let (movement, cutoff) = first_read(&observed, &at, 1)?;
        assert!(movement == source.entry.movement && movement.is_some());
        assert_eq!(
            cutoff,
            Some(expected),
            "safe reuse at halfmove clock {clock}"
        );
        assert_eq!(answer, expected);
        assert!(
            observed.plays.is_empty(),
            "safe reuse at clock {clock} played a reply"
        );
    }
    Ok(())
}

#[test]
fn a_clock_zero_score_cannot_end_a_positive_clock_search_within_the_probe_limit() -> TestResult {
    check_zero_transition(0, 1)
}

#[test]
fn a_positive_clock_score_cannot_end_a_clock_zero_search_within_the_probe_limit() -> TestResult {
    check_zero_transition(1, 0)
}

fn w4_child() -> TestResult<Position> {
    let witness = witnesses()?
        .into_iter()
        .find(|case| case.name == "w4-tables")
        .ok_or("missing W4")?;
    Ok(witness
        .root
        .play(witness.incoming)
        .ok_or("illegal root move")?)
}

#[test]
fn positive_clocks_can_share_an_ordinary_score_with_probing_enabled() -> TestResult {
    let tables = Tablebase::open(table_rules::COMMITTED)?;
    check_permitted_w4_read(1, 2, Some(&tables))
}

#[test]
fn no_loaded_tables_allow_a_safe_zero_clock_transition() -> TestResult {
    check_permitted_w4_read(0, 1, None)
}

fn check_permitted_w4_read(
    stored_clock: u64,
    read_clock: u64,
    enabled: Option<&Tablebase>,
) -> TestResult {
    let child = w4_child()?;
    let limit = enabled.map_or(0, probe_limit);
    let stored = at_clock(&child, stored_clock)?;
    let position = at_clock(&child, read_clock)?;
    let (mut table, mut replay) = observe_seed_with_tables(&stored, FULL, enabled)?;
    let before = table.observed_image();
    let source = real_slot(&table, &stored)?;
    let (value, bound) = source.entry.score.ok_or("no ordinary W4 score")?;
    assert_eq!(bound, observer::TableBound::Exact);
    assert!(!source.from_probe);
    let (_, record) = inside(&position, &mut table, enabled, (-i32::MAX, value))?;
    let (movement, cutoff) = first_read(&record, &position, 1)?;
    assert!(
        movement.is_some() && movement == source.entry.movement,
        "W4 move hint was lost"
    );
    assert_eq!(
        cutoff,
        Some(value),
        "safe W4 table answer from clock {stored_clock} to {read_clock} with effective limit {}",
        limit
    );
    assert!(
        record.plays.is_empty(),
        "allowed read did not end the search of the position"
    );
    replay
        .walk_with_probes(&position, &record, &before, limit)?
        .compare_reads("permitted W4 clock transition")
}

fn probe_limit(tables: &Tablebase) -> usize {
    effective_limit(with_default_probing(Some(tables)))
}

fn effective_limit(probing: ProbeSettings<'_>) -> usize {
    probing.map_or(0, |(tables, options)| {
        tables.largest_piece_count().min(options.syzygy_probe_limit)
    })
}

fn check_zero_transition(stored_clock: u64, clock: u64) -> TestResult {
    let child = w4_child()?;
    let tables = Tablebase::open(table_rules::COMMITTED)?;
    let stored = at_clock(&child, stored_clock)?;
    let position = at_clock(&child, clock)?;
    // At zero, a real clock-0 probe would store a probe result instead
    // of the ordinary score this direction needs. At a positive clock
    // the seed can keep the same tables and probing context as the read.
    let (mut table, replay) =
        observe_seed_with_tables(&stored, FULL, (stored_clock > 0).then_some(&tables))?;
    let source = real_slot(&table, &stored)?;
    let wide = source
        .entry
        .score
        .ok_or("no ordinary score in the real slot")?
        .0;
    let bounds = (-i32::MAX, wide);
    let (_, baseline) = inside(&position, &mut table.clone(), None, bounds)?;
    assert!(
        first_read(&baseline, &position, 1)?.1.is_some(),
        "safe reuse with no tables"
    );
    let before = table.observed_image();
    let (_, observed) = inside(&position, &mut table, Some(&tables), bounds)?;
    let (movement, cutoff) = first_read(&observed, &position, 1)?;
    assert!(
        movement == source.entry.movement && movement.is_some(),
        "missing hint {stored_clock} to {clock}"
    );
    assert_eq!(
        cutoff, None,
        "mixed clocks {stored_clock} to {clock} within the probe limit"
    );
    replay
        .clone()
        .walk_with_probes(&position, &observed, &before, probe_limit(&tables))?
        .compare_reads("ordinary score across zero within the probe limit")?;
    if clock == 0 {
        assert!(
            observed
                .probe_calls
                .iter()
                .any(|probe| probe.answered == Some((0, observer::TableBound::Exact))),
            "the clock-0 read was refused, but D128 did not find its answer"
        );
    }
    Ok(())
}

#[test]
fn a_move_alone_refresh_keeps_the_actual_stored_clock_and_plies() -> TestResult {
    let witness = witnesses()?
        .into_iter()
        .find(|case| case.name == "w1-97")
        .ok_or("missing W1")?;
    let mut table = TranspositionTable::default();
    deepen(&witness.seed, &[], 1, &mut table, None)?;
    let source = real_slot(&table, &witness.seed)?;
    let (clock, plies) = source
        .clock_and_plies
        .ok_or("the real seed slot has no clock and plies observation")?;
    assert_eq!(clock, witness.seed.halfmove_clock());
    assert!(plies > 0, "the seed searched a legal quiet move");
    let next = witness
        .seed
        .legal_moves()
        .into_iter()
        .map(|movement| MoveKey::from(&movement))
        .find(|movement| Some(*movement) != source.entry.movement)
        .ok_or("no second legal move to refresh the hint")?;
    for clock in [99, u64::MAX] {
        refresh(&mut table, &witness.seed, next, source, clock)?;
    }
    Ok(())
}

fn refresh(
    table: &mut TranspositionTable,
    position: &Position,
    next: MoveKey,
    source: observer::TableSlot,
    clock: u64,
) -> TestResult {
    let hash = position.position_hash();
    table.next_go();
    table.remember(hash, Some(next), (1, 2), clock, (0, FULL));
    let refreshed = real_slot(table, position)?;
    assert!(
        refreshed.entry.movement == Some(next),
        "the move alone did not refresh"
    );
    assert_eq!(
        refreshed.entry.score, source.entry.score,
        "the score changed"
    );
    assert_eq!(
        refreshed.entry.depth, source.entry.depth,
        "the remaining depth changed"
    );
    assert_eq!(refreshed.generation, table.observed_image().generation);
    assert_eq!(
        refreshed.clock_and_plies, source.clock_and_plies,
        "the score's clock or plies changed"
    );
    assert_eq!(
        table.probe(hash, (1, 1), clock, (-i32::MAX, 0)).1,
        None,
        "D117 allowed reuse at clock {clock}"
    );
    Ok(())
}

#[test]
fn a_write_or_read_at_the_fifty_move_guard_keeps_only_the_hint() -> TestResult {
    let witness = witnesses()?
        .into_iter()
        .find(|case| case.name == "w1-97")
        .ok_or("missing W1")?;
    let hash = witness.seed.position_hash();
    let movement = witness
        .seed
        .legal_moves()
        .first()
        .copied()
        .ok_or("no legal move")?;
    let movement = Some(MoveKey::from(&movement));
    for clock in [99, u64::MAX] {
        let mut table = TranspositionTable::default();
        table.remember(hash, movement, (0, 1), clock, (0, FULL));
        let entry = real_slot(&table, &witness.seed)?;
        assert!(
            entry.entry.movement == movement,
            "write lost hint at clock {clock}"
        );
        assert_eq!(
            entry.entry.score, None,
            "write kept a score at clock {clock}"
        );
        table.remember(hash, movement, (0, 1), 0, (0, FULL));
        let (found, cutoff) = table.probe(hash, (1, 1), clock, (-1, 0));
        assert!(found == movement, "read lost hint at clock {clock}");
        assert_eq!(
            cutoff, None,
            "read used a score beyond D117 at clock {clock}"
        );
    }
    Ok(())
}

fn w1_seed() -> TestResult<Position> {
    witnesses()?
        .into_iter()
        .find(|case| case.name == "w1-97")
        .map(|case| case.seed)
        .ok_or_else(|| "missing W1".into())
}

fn observe_seed(
    position: &Position,
    window: (i32, i32),
) -> TestResult<(TranspositionTable, replay::Table)> {
    observe_seed_with_tables(position, window, None)
}

fn observe_seed_with_tables(
    position: &Position,
    window: (i32, i32),
    tables: Option<&Tablebase>,
) -> TestResult<(TranspositionTable, replay::Table)> {
    observe_seed_with_probes(position, window, with_default_probing(tables))
}

fn observe_seed_with_probes(
    position: &Position,
    window: (i32, i32),
    probing: ProbeSettings<'_>,
) -> TestResult<(TranspositionTable, replay::Table)> {
    let mut table = TranspositionTable::default();
    let before = table.observed_image();
    let (_, record) = inside_with_probes(position, &mut table, probing, window)?;
    let mut replay = replay::Table::default();
    replay
        .walk_with_probes(position, &record, &before, effective_limit(probing))?
        .compare_reads("unseeded search")?;
    Ok((table, replay))
}

fn read_replay(
    position: &Position,
    mut table: TranspositionTable,
    mut replay: replay::Table,
    bounds: (i32, i32),
    label: &str,
) -> TestResult<i32> {
    let before = table.observed_image();
    let (score, record) = inside(position, &mut table, None, bounds)?;
    let (_, cutoff) = first_read(&record, position, 1)?;
    replay
        .walk(position, &record, &before)?
        .compare_reads(label)?;
    if let Some(cutoff) = cutoff {
        assert_eq!(
            score, cutoff,
            "{label}: search did not return its table answer"
        );
        assert!(
            record.plays.is_empty(),
            "{label}: table answer did not end the search"
        );
    } else {
        assert!(
            !record.plays.is_empty(),
            "{label}: search did not try a move after refusing the score"
        );
    }
    Ok(score)
}

#[test]
fn the_lower_bound_from_w1_cannot_cross_the_fifty_move_rule() -> TestResult {
    let position = w1_seed()?;
    let window = (-i32::MAX, crate::CHECKMATE - 4);
    let (table, replay) = observe_seed(&position, window)?;
    let source = real_slot(&table, &position)?;
    assert_eq!(
        source.entry.score.map(|(_, bound)| bound),
        Some(observer::TableBound::Lower)
    );
    assert!(
        replay.plies_at(source.hash)? >= 2,
        "W1 bound must depend on a quiet branch reaching the draw"
    );
    let score = read_replay(
        &at_clock(&position, 98)?,
        table,
        replay,
        window,
        "unsafe W1 Lower",
    )?;
    assert_eq!(score, 0, "W1 independently stages a draw at this clock");
    Ok(())
}

#[test]
fn the_upper_bound_from_w2_cannot_cross_the_fifty_move_rule() -> TestResult {
    let position = witnesses()?
        .into_iter()
        .find(|case| case.name == "w2-98")
        .ok_or("missing W2")?
        .seed;
    let (table, replay) = observe_seed(&position, (0, 1))?;
    let source = real_slot(&table, &position)?;
    assert_eq!(
        source.entry.score.map(|(_, bound)| bound),
        Some(observer::TableBound::Upper)
    );
    assert!(
        replay.plies_at(source.hash)? >= 2,
        "W2 bound must depend on a quiet branch reaching the draw"
    );
    let score = read_replay(
        &at_clock(&position, 1)?,
        table,
        replay,
        (0, 1),
        "unsafe W2 Upper",
    )?;
    assert!(
        score < 0,
        "W2 independently stages a negative score for the side to move"
    );
    Ok(())
}

#[test]
fn ordinary_scores_and_bounds_still_answer_just_below_the_fifty_move_rule() -> TestResult {
    let position = w1_seed()?;
    let mate = crate::CHECKMATE - 4;
    for (window, stored_bound, read_window) in [
        (FULL, observer::TableBound::Exact, (-i32::MAX, mate)),
        (
            (-i32::MAX, mate),
            observer::TableBound::Lower,
            (-i32::MAX, mate),
        ),
        (
            (mate, mate + 1),
            observer::TableBound::Upper,
            (mate, mate + 1),
        ),
    ] {
        let (table, replay) = observe_seed(&position, window)?;
        let source = real_slot(&table, &position)?;
        assert_eq!(
            source.entry.score.map(|(_, bound)| bound),
            Some(stored_bound)
        );
        let length = u64::try_from(replay.plies_at(source.hash)?)?;
        assert!(
            (2..99).contains(&length),
            "the staged occurrence must distinguish D200 from D117"
        );
        let clock = 99 - length;
        read_replay(
            &at_clock(&position, clock)?,
            table.clone(),
            replay.clone(),
            read_window,
            "legal before 100",
        )?;
        read_replay(
            &at_clock(&position, clock + 1)?,
            table,
            replay,
            read_window,
            "reaches 100",
        )?;
    }
    Ok(())
}

mod permitted;

#![cfg(test)]

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use tablebase::Tablebase;

use crate::{
    DepthError, FinishedResult, MoveOrderMemory, ScoreOrigin, SearchProgress, TablebaseProbing,
    TranspositionTable, minimax_variations_with_tablebase, move_order::MoveKey, search_position,
    syzygy::Probing,
};

use super::{
    super::{
        comparison::move_text,
        observer::{
            self, Record, TableAccess, TableBound, TableEvent, TableImage, TableOffer, TableSlot,
        },
    },
    COMMITTED, WdlDirectory,
};

mod ranked_reads;

const SESSIONS: &str =
    include_str!("../../../../../verification/expectations/ranked-root-memory/sessions.tsv");
const BOUNDS: &str =
    include_str!("../../../../../verification/expectations/probing-below-the-root/bounds.tsv");
const ELIGIBLE: &str = include_str!(
    "../../../../../verification/expectations/probing-below-the-root/eligible-moves.tsv"
);

const FULL: (i32, i32) = (-i32::MAX, i32::MAX);
type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type Probes<'a> = Option<(&'a Tablebase, TablebaseProbing)>;
type Window = (i32, i32);

struct Go {
    root: Position,
    depth: u8,
    eligible: Vec<Move>,
}

fn movement(position: &Position, text: &str) -> TestResult<Move> {
    position
        .legal_moves()
        .into_iter()
        .find(|&candidate| move_text(candidate) == text)
        .ok_or_else(|| format!("{} has no legal move {text}", position.to_fen()).into())
}

fn after(mut position: Position, path: &str) -> TestResult<Position> {
    for word in path.split_whitespace() {
        position = position
            .play(movement(&position, word)?)
            .ok_or("illegal move")?;
    }
    Ok(position)
}

fn commands(name: &str) -> TestResult<[Go; 2]> {
    let mut root = None;
    let mut gos = Vec::new();
    for line in SESSIONS.lines() {
        let mut fields = line.split('\t');
        if fields.next() != Some(name) || fields.nth(2) != Some("send") {
            continue;
        }
        let text = fields.next().ok_or("missing merged command")?;
        if let Some(fen) = text.strip_prefix("position fen ") {
            root = Some(Position::from_fen(fen)?);
        }
        if let Some(command) = text.strip_prefix("go depth ") {
            let root = root.ok_or("go without position")?;
            let (depth, moves) = command.split_once(" searchmoves ").unwrap_or((command, ""));
            let eligible = moves
                .split_whitespace()
                .map(|word| movement(&root, word))
                .collect::<TestResult<Vec<_>>>()?;
            gos.push(Go {
                root,
                depth: depth.parse()?,
                eligible,
            });
        }
    }
    gos.try_into()
        .map_err(|_| format!("{name}: expected two go commands").into())
}

fn go(
    command: &Go,
    count: NonZeroU8,
    table: &mut TranspositionTable,
    probing: Probes<'_>,
) -> TestResult<(FinishedResult, Record)> {
    go_observed(command, count, table, probing, |_, _| Ok(()))
}

fn go_observed(
    command: &Go,
    count: NonZeroU8,
    table: &mut TranspositionTable,
    probing: Probes<'_>,
    mut check_depth: impl FnMut(u8, &Record) -> TestResult,
) -> TestResult<(FinishedResult, Record)> {
    let mut memory = MoveOrderMemory::with_tablebase_probing(
        probing.map_or_else(TablebaseProbing::default, |(_, options)| options),
        &command.eligible,
    );
    table.next_go();
    let mut last = None;
    for depth in 1..=command.depth {
        let (result, record) = observer::observe_root(&command.root, || {
            minimax_variations_with_tablebase(
                &command.root,
                &[],
                depth,
                count,
                &mut memory,
                (table, probing.map(|(tables, _)| tables)),
                &mut observer::asking(|| false),
            )
        });
        let (result, _) = result?;
        let result = result.ok_or("interrupted")?;
        check_depth(depth, &record)?;
        last = Some((result, record));
    }
    last.ok_or_else(|| "missing finished result".into())
}

fn inside(
    position: &Position,
    depth: u8,
    window: Window,
    table: &mut TranspositionTable,
    probing: Probes<'_>,
) -> TestResult<(i32, ScoreOrigin, Record)> {
    table.next_go();
    let mut order = MoveOrderMemory::default();
    let mut progress =
        SearchProgress::new(&[], position, &mut order.killers, &mut order.history, table);
    progress.tablebase = probing.map(|(tables, options)| Probing::new(tables, options));
    let (score, record) = observer::observe_root(position, || {
        progress.observe_probing();
        let attempt = observer::enter(position, 1, window, usize::from(depth), (0, 0));
        let mut variation = vec![Vec::new(); usize::from(depth)];
        let score = search_position(
            position,
            1,
            window,
            &mut progress,
            &mut variation,
            &[],
            &mut || Ok::<(), DepthError>(()),
        );
        observer::leave_search(
            attempt,
            &score,
            progress.score_origin,
            (progress.nodes, progress.tablebase_hits),
        );
        score
    });
    Ok((
        score.map_err(|_| "interior search failed")?.score,
        progress.score_origin,
        record,
    ))
}

fn physical_slot(table: &TranspositionTable, position: &Position) -> TestResult<TableSlot> {
    table
        .observed_image()
        .entries
        .into_values()
        .find(|slot| slot.hash == position.position_hash())
        .ok_or_else(|| format!("missing physical slot at {}", position.to_fen()).into())
}

fn write(record: &Record, source: TableSlot, ply: u8) -> TestResult<(&TableEvent, TableOffer)> {
    record
        .table
        .iter()
        .find_map(|event| {
            if event.site.hash != source.hash || event.site.ply != ply {
                return None;
            }
            let TableAccess::Write { offer, slots, .. } = &event.access else {
                return None;
            };
            slots.contains(&Some(source)).then_some((event, *offer))
        })
        .ok_or_else(|| "no observed write of the physical slot".into())
}

fn read_at<'a>(record: &'a Record, position: &Position, depth: u8) -> TestResult<&'a TableEvent> {
    record
        .table
        .iter()
        .find(|event| {
            event.site.hash == position.position_hash()
                && event.site.ply == 1
                && event.site.depth == depth
                && matches!(event.access, TableAccess::Read { .. })
        })
        .ok_or_else(|| format!("missing read at depth {depth} of {}", position.to_fen()).into())
}

fn assert_stored_state(source: TableSlot, expected_on: bool, label: &str) {
    let ordinary = source.entry.score.is_some() && !source.from_probe;
    assert_eq!(
        source.probes_below_root,
        ordinary.then_some(expected_on),
        "{label}: stored probing state for {:016x}",
        source.hash,
    );
    assert_eq!(
        source.clock_and_plies.is_some(),
        ordinary,
        "{label}: ordinary clock and plies"
    );
}

fn probing_fit(source: Option<TableSlot>, (stored_on, receiving_on): (bool, bool)) -> Option<bool> {
    let source = source?;
    source.entry.score?;
    Some(if source.from_probe {
        receiving_on
    } else {
        stored_on == receiving_on
    })
}

fn assert_probing_report(
    read: &TableEvent,
    source: Option<TableSlot>,
    (stored_on, receiving_on): (bool, bool),
    label: &str,
) {
    if let Some(slot) = source {
        assert_stored_state(slot, stored_on, label);
    }
    assert_eq!(
        read.probing_fits,
        probing_fit(source, (stored_on, receiving_on)),
        "{label}: probing verdict"
    );
}

/// Every score written during these seeds came from one known probing state.
fn check_seed_writes(record: &Record, active: bool, label: &str) -> TestResult {
    for event in &record.table {
        if let TableAccess::Write { slots, .. } = &event.access {
            let written = slots
                .iter()
                .flatten()
                .find(|slot| slot.hash == event.site.hash)
                .ok_or("seed write did not leave a physical slot")?;
            assert_stored_state(*written, active, label);
        }
    }
    Ok(())
}

fn assert_fit(
    read: &TableEvent,
    expected_slot: Option<TableSlot>,
    (ordinary, fit): (Option<bool>, Option<bool>),
    label: &str,
) -> TestResult {
    let TableAccess::Read {
        matched, movement, ..
    } = read.access
    else {
        return Err("expected a read for the probing verdict".into());
    };
    assert_eq!(
        matched, expected_slot,
        "{label}: matching slot for probing verdict"
    );
    assert!(
        movement == expected_slot.and_then(|slot| slot.entry.movement),
        "{label}: remembered move"
    );
    assert_eq!(
        read.ordinary_eligible, ordinary,
        "{label}: separate clock and depth verdict"
    );
    assert_eq!(read.probing_fits, fit, "{label}: probing verdict");
    Ok(())
}

fn at_clock(position: &Position, clock: u64) -> TestResult<Position> {
    let fen = position.to_fen();
    let (prefix, fullmove) = fen.rsplit_once(' ').ok_or("missing fullmove number")?;
    let (board, _) = prefix.rsplit_once(' ').ok_or("missing halfmove clock")?;
    Ok(Position::from_fen(&format!("{board} {clock} {fullmove}"))?)
}

fn read_answer(
    record: &Record,
    position: &Position,
    (depth, source): (u8, TableSlot),
    expected: Option<i32>,
    states: (bool, bool),
    label: &str,
) -> TestResult {
    let read = read_at(record, position, depth)?;
    let TableAccess::Read {
        clock,
        bounds,
        matched,
        movement,
        cutoff,
    } = read.access
    else {
        return Err("expected a read".into());
    };
    assert_eq!(clock, position.halfmove_clock(), "{label}: read clock");
    assert_eq!(matched, Some(source), "{label}: matching slot");
    assert!(
        movement == source.entry.movement,
        "{label}: remembered move"
    );
    assert_eq!(
        cutoff, expected,
        "{label}: remembered score at window {bounds:?}"
    );
    let attempt = read.attempt.ok_or("read had no attempt")?;
    let reached = record.attempts.get(attempt).ok_or("missing read attempt")?;
    assert_eq!(reached.bounds, bounds, "{label}: live window");
    if let Some(value) = expected {
        assert_return(record, attempt, reached, value, label);
    }
    assert_probing_report(read, Some(source), states, label);
    assert_hint_used(record, position, read, source, label)
}

fn first_read_move(record: &Record, read: &TableEvent) -> TestResult<Option<Move>> {
    let attempt = read.attempt.ok_or("read had no attempt")?;
    let moves = record.moves_of(attempt);
    let Some(&index) = moves.first() else {
        return Ok(None);
    };
    let play = record.plays.get(index).ok_or("missing first play")?;
    assert_eq!(
        play.attempt,
        Some(attempt),
        "first play came from another attempt"
    );
    Ok(Some(play.movement))
}

fn assert_hint_used(
    record: &Record,
    position: &Position,
    read: &TableEvent,
    source: TableSlot,
    label: &str,
) -> TestResult {
    let Some(hint) = source.entry.movement else {
        return Ok(());
    };
    if let Some(first) = first_read_move(record, read)?
        && position
            .legal_moves()
            .iter()
            .any(|movement| MoveKey::from(movement) == hint)
    {
        assert!(
            MoveKey::from(&first) == hint,
            "{label}: remembered move was not tried first"
        );
    }
    Ok(())
}

fn read_position(root: &Position, record: &Record, read: &TableEvent) -> TestResult<Position> {
    let index = read.attempt.ok_or("read had no attempt")?;
    let attempt = record.attempts.get(index).ok_or("missing read attempt")?;
    let position = match attempt.reached {
        observer::Reached::Root => *root,
        observer::Reached::By(play) => {
            let line = record
                .variation(play)
                .ok_or("missing path to a table read")?;
            let mut position = *root;
            for movement in line {
                position = position
                    .play(movement)
                    .ok_or("illegal move on the read path")?;
            }
            position
        }
        observer::Reached::Elsewhere => return Err("table read has no observed position".into()),
    };
    assert_eq!(
        position.position_hash(),
        read.site.hash,
        "hash of the read position"
    );
    Ok(position)
}

fn assert_earlier_hint_used(
    root: &Position,
    record: &Record,
    read: &TableEvent,
    matched: TableSlot,
    before: &TableImage,
    label: &str,
) -> TestResult {
    let source = before
        .entries
        .values()
        .find(|slot| slot.hash == read.site.hash)
        .ok_or("missing physical slot from the earlier search")?;
    assert_eq!(matched, *source, "{label}: earlier physical slot");
    let position = read_position(root, record, read)?;
    assert_hint_used(record, &position, read, *source, label)
}

fn first_without_hint(
    position: &Position,
    depth: u8,
    window: Window,
    probing: Probes<'_>,
) -> TestResult<Move> {
    let (_, _, record) = inside(
        position,
        depth,
        window,
        &mut TranspositionTable::default(),
        probing,
    )?;
    let read = read_at(&record, position, depth)?;
    assert_fit(read, None, (None, None), "search with an empty table")?;
    first_read_move(&record, read)?.ok_or("search with an empty table played no move".into())
}

fn require_first_move(
    record: &Record,
    position: &Position,
    depth: u8,
    movement: Move,
    label: &str,
) -> TestResult {
    let first = first_read_move(record, read_at(record, position, depth)?)?;
    assert_eq!(
        first,
        Some(movement),
        "{label}: remembered move was not tried first"
    );
    Ok(())
}

fn assert_return(
    record: &Record,
    attempt: usize,
    reached: &observer::Attempt,
    value: i32,
    label: &str,
) {
    assert_eq!(
        reached.outcome,
        Some(observer::Outcome::Score(value)),
        "{label}: score was not used"
    );
    assert_eq!(
        reached.origin,
        Some(ScoreOrigin::Unresolved),
        "{label}: origin of a table read"
    );
    assert!(
        record.moves_of(attempt).is_empty(),
        "{label}: score did not end search"
    );
    assert!(
        !record
            .probe_calls
            .iter()
            .any(|probe| probe.attempt == Some(attempt))
    );
}

fn enabled(tables: &Tablebase) -> (&Tablebase, TablebaseProbing) {
    (tables, TablebaseProbing::default())
}

fn limit_zero(tables: &Tablebase) -> (&Tablebase, TablebaseProbing) {
    (
        tables,
        TablebaseProbing {
            syzygy_probe_limit: 0,
            ..TablebaseProbing::default()
        },
    )
}

fn origin(record: &Record, attempt: Option<usize>) -> Option<ScoreOrigin> {
    attempt
        .and_then(|index| record.attempts.get(index))
        .and_then(|attempt| attempt.origin)
}

fn assert_hint(source: TableSlot, position: &Position, word: &str) -> TestResult {
    let expected = MoveKey::from(&movement(position, word)?);
    assert!(
        source.entry.movement == Some(expected),
        "remembered move is not {word}"
    );
    Ok(())
}

fn check_forward_seed(
    seeded: &Record,
    source: TableSlot,
    position: &Position,
    hint: &str,
    ordinary: i32,
) -> TestResult {
    let (write, offer) = write(seeded, source, 1)?;
    assert!(matches!(offer, TableOffer::Search { value, clock: 0, .. } if value == ordinary));
    assert_eq!(origin(seeded, write.attempt), Some(ScoreOrigin::Evaluation));
    assert!(!source.from_probe);
    assert_eq!(source.entry.score, Some((ordinary, TableBound::Exact)));
    assert_hint(source, position, hint)?;
    check_seed_writes(seeded, false, "ordinary write below a ranked seed")
}

fn check_draw(observed: &Record, position: &Position, form: &str) -> TestResult {
    let receiver = read_at(observed, position, 1)?.attempt;
    assert!(
        observed.probe_calls.iter().any(|probe| {
            probe.attempt == receiver && probe.answered == Some((0, TableBound::Exact))
        }),
        "{form}: the restored draw probe did not run"
    );
    assert_eq!(origin(observed, receiver), Some(ScoreOrigin::Tablebase),);
    Ok(())
}

fn forward(form: &str, route: (&str, &str), hint: &str, ordinary: i32) -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [seed, receiving] = commands(form)?;
    let (from, to) = route;
    let source_position = after(seed.root, from)?;
    let position = after(receiving.root, to)?;
    assert_eq!(source_position.to_fen(), position.to_fen());
    let mut table = TranspositionTable::default();
    let (_, seeded) = go(&seed, NonZeroU8::MIN, &mut table, Some(enabled(&tables)))?;
    let source = physical_slot(&table, &position)?;
    assert_eq!(seeded.probes_below_root, Some(false));
    assert_eq!(seeded.probe_calls, []);
    check_forward_seed(&seeded, source, &position, hint, ordinary)?;
    let (_, observed) = go(
        &receiving,
        NonZeroU8::MIN,
        &mut table,
        Some(enabled(&tables)),
    )?;
    assert_eq!(observed.probes_below_root, Some(true));
    read_answer(&observed, &position, (1, source), None, (false, true), form)?;
    check_draw(&observed, &position, form)
}

#[test]
fn a_score_from_the_ranked_forward_seed_cannot_end_the_search_that_probes() -> TestResult {
    forward("forward-retained", ("b4b3", "c4b3"), "c2b3", 139)
}

#[test]
fn a_score_from_the_ranked_forward_all_seed_cannot_end_the_search_that_probes() -> TestResult {
    forward("forward-all-retained", ("b4b3", "c4b3"), "c2b3", 139)
}

#[test]
fn a_score_from_the_ranked_c2_seed_cannot_end_the_search_that_probes() -> TestResult {
    forward("c2-retained", ("f2f3", "e2f3"), "c5d3", 219)
}

fn check_reverse_seed(record: &Record, source: TableSlot) -> TestResult {
    let (event, direct) = write(record, source, 2)?;
    assert_eq!(
        direct,
        TableOffer::Probe {
            value: 19998,
            bound: TableBound::Lower
        }
    );
    assert_eq!(origin(record, event.attempt), Some(ScoreOrigin::Tablebase),);
    assert!(source.from_probe);
    assert_eq!(source.entry.score, Some((20000, TableBound::Lower)));
    assert!(source.entry.movement.is_none());
    assert_eq!(source.clock_and_plies, None);
    assert_eq!(source.probes_below_root, None);
    check_seed_writes(record, true, "reverse seed write")
}

fn check_reverse_parent(
    record: &Record,
    table: &TranspositionTable,
    parent: &Position,
    tables: &Tablebase,
) -> TestResult {
    let parent_slot = physical_slot(table, parent)?;
    let (event, ordinary) = write(record, parent_slot, 1)?;
    assert!(!parent_slot.from_probe && parent_slot.entry.movement.is_some());
    assert_eq!(origin(record, event.attempt), Some(ScoreOrigin::Tablebase));
    let TableOffer::Search { value, .. } = ordinary else {
        return Err("reverse parent write was not ordinary".into());
    };
    assert_eq!(value, -19999);
    assert_eq!(parent_slot.entry.depth, 2);
    assert_eq!(
        parent_slot.probes_below_root,
        Some(true),
        "reverse parent stored probing state"
    );
    assert!(
        record
            .probe_calls
            .iter()
            .any(|probe| probe.attempt == event.attempt
                && probe.answered == Some((-19999, TableBound::Upper)))
    );
    let window = (value, value + 1);
    check_probing_write_reads(
        parent,
        table,
        parent_slot,
        tables,
        (window, value),
        "reverse parent",
    )
}

fn reverse(word: &str) -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let count_two = NonZeroU8::new(2).ok_or("MultiPV 2")?;
    for (form, count) in [
        ("reverse-retained", NonZeroU8::MIN),
        ("reverse-retained-multipv2", count_two),
    ] {
        let [seed, receiving] = commands(form)?;
        let parent = after(seed.root, "b1f5")?;
        assert_eq!(parent.to_fen(), receiving.root.to_fen());
        let position = after(parent, word)?;
        let mut table = TranspositionTable::default();
        let (_, record) = go(&seed, count, &mut table, Some(enabled(&tables)))?;
        assert_eq!(record.probes_below_root, Some(true));
        let source = physical_slot(&table, &position)?;
        check_reverse_seed(&record, source)?;
        let (_, observed) = go(
            &receiving,
            count,
            &mut table.clone(),
            Some(enabled(&tables)),
        )?;
        assert_eq!(observed.probes_below_root, Some(false));
        read_answer(
            &observed,
            &position,
            (1, source),
            None,
            (true, false),
            &format!("reverse {word}, {form}"),
        )?;
        let visit = read_at(&observed, &position, 1)?
            .attempt
            .ok_or("read attempt")?;
        assert!(
            !observed.moves_of(visit).is_empty(),
            "reverse {word}: no ordinary replies"
        );
        assert!(
            observed.probe_calls.is_empty(),
            "reverse {word}: probed below a ranked root"
        );
        check_reverse_parent(&record, &table, &parent, &tables)?;
    }
    Ok(())
}

#[test]
fn reverse_e7e6_refuses_its_direct_probe_score() -> TestResult {
    reverse("e7e6")
}

#[test]
fn reverse_e7e5_refuses_its_direct_probe_score() -> TestResult {
    reverse("e7e5")
}

#[test]
fn an_ordinary_write_after_a_non_ending_probe_keeps_its_state() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [seed, _] = commands("reverse-retained")?;
    let parent = after(seed.root, "b1f5")?;
    let mut table = TranspositionTable::default();
    let (_, record) = go(&seed, NonZeroU8::MIN, &mut table, Some(enabled(&tables)))?;
    check_reverse_parent(&record, &table, &parent, &tables)
}

fn check_probing_write_reads(
    position: &Position,
    table: &TranspositionTable,
    slot: TableSlot,
    tables: &Tablebase,
    (window, value): (Window, i32),
    label: &str,
) -> TestResult {
    let depth = slot.entry.depth;
    let (_, _, same) = inside(
        position,
        depth,
        window,
        &mut table.clone(),
        Some(enabled(tables)),
    )?;
    read_answer(
        &same,
        position,
        (depth, slot),
        Some(value),
        (true, true),
        label,
    )?;
    assert_fit(
        read_at(&same, position, depth)?,
        Some(slot),
        (Some(true), Some(true)),
        label,
    )?;

    let (_, _, other) = inside(position, depth, window, &mut table.clone(), None)?;
    read_answer(&other, position, (depth, slot), None, (true, false), label)?;
    let read = read_at(&other, position, depth)?;
    assert_fit(read, Some(slot), (Some(true), Some(false)), label)?;
    assert!(
        !other
            .moves_of(read.attempt.ok_or("missing refusal attempt")?)
            .is_empty(),
        "{label}: refusal did not reach the move loop"
    );
    check_intervening_reads(position, &other, &table.observed_image(), label)
}

fn check_intervening_reads(
    root: &Position,
    record: &Record,
    before: &TableImage,
    label: &str,
) -> TestResult {
    for event in &record.table {
        if let TableAccess::Read {
            matched: Some(slot),
            cutoff,
            ..
        } = event.access
            && slot.generation == before.generation
            && slot.entry.score.is_some()
        {
            assert_probing_report(event, Some(slot), (true, false), label);
            assert_eq!(
                cutoff, None,
                "{label}: an intervening read used an incompatible score"
            );
            assert_earlier_hint_used(root, record, event, slot, before, label)?;
        }
    }
    Ok(())
}

#[test]
fn an_unrestricted_root_write_keeps_its_state_for_an_interior_read() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [seed, next] = commands("forward-all-retained")?;
    assert!(
        next.eligible.is_empty(),
        "use the actual unrestricted second go"
    );
    let mut table = TranspositionTable::default();
    let probing = Some(enabled(&tables));
    let (_, seeded) = go(&seed, NonZeroU8::MIN, &mut table, probing)?;
    check_seed_writes(&seeded, false, "forward-all first go")?;
    let (_, record) = go(&next, NonZeroU8::MIN, &mut table, probing)?;
    let slot = physical_slot(&table, &next.root)?;
    assert_eq!(record.probes_below_root, Some(true));
    assert_eq!(
        slot.probes_below_root,
        Some(true),
        "unrestricted root stored probing state"
    );
    assert!(!slot.from_probe);
    let (_, offer) = write(&record, slot, 0)?;
    let TableOffer::Search { value, .. } = offer else {
        return Err("unrestricted root write was not ordinary".into());
    };
    assert_eq!(slot.entry.score, Some((value, TableBound::Exact)));
    assert_eq!(slot.entry.depth, 2);
    assert_hint(slot, &next.root, "c4b3")?;
    check_probing_write_reads(
        &next.root,
        &table,
        slot,
        &tables,
        ((-1, 0), value),
        "unrestricted root",
    )
}

fn direct_seed(tables: &Tablebase) -> TestResult<(Position, TranspositionTable, TableSlot)> {
    let [seed, _] = commands("reverse-retained")?;
    let position = after(seed.root, "b1f5 e7e6")?;
    let mut table = TranspositionTable::default();
    let (_, seeded) = go(&seed, NonZeroU8::MIN, &mut table, Some(enabled(tables)))?;
    let source = physical_slot(&table, &position)?;
    check_reverse_seed(&seeded, source)?;
    Ok((position, table, source))
}

#[test]
fn a_direct_upper_requires_probing_on_at_the_same_decisive_window() -> TestResult {
    let mut table = TranspositionTable::with_entries(4);
    super::remember_direct_loss(&mut table);
    let source = table
        .observed_image()
        .entries
        .into_values()
        .find(|slot| slot.hash == 1)
        .ok_or("missing D128 Loss slot")?;
    assert!(source.from_probe);
    assert!(matches!(source.entry.score, Some((_, TableBound::Upper))));
    assert_stored_state(source, true, "D128 Loss");
    let position = Position::starting();
    let window = super::DIRECT_LOSS_WINDOW;
    for on in [true, false] {
        let ((movement, answer), record) = observer::observe_root(&position, || {
            table.clone().probe_with_probing(1, (4, 8), 0, window, on)
        });
        assert!(movement.is_none());
        assert_eq!(
            answer,
            on.then_some(window.0),
            "D128 Loss: remembered score with probing {on}"
        );
        let read = record.table.first().ok_or("missing D128 Loss read")?;
        assert_fit(read, Some(source), (None, Some(on)), "D128 Loss")?;
    }
    Ok(())
}

#[test]
fn a_direct_probe_score_still_requires_a_zero_clock_and_sufficient_depth() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let (position, table, source) = direct_seed(&tables)?;
    check_direct_reads(&position, &table, source, &tables)
}

fn check_direct_reads(
    position: &Position,
    table: &TranspositionTable,
    source: TableSlot,
    tables: &Tablebase,
) -> TestResult {
    assert!(source.from_probe);
    assert_eq!(source.probes_below_root, None);
    assert_eq!(source.clock_and_plies, None);
    assert_eq!(source.entry.depth, 7);
    let positive = at_clock(position, 1)?;
    assert_eq!(positive.halfmove_clock(), 1);
    let narrow = (-i32::MAX, 19999);
    for (label, at, depth, window, answer) in [
        (
            "matching direct probe",
            *position,
            source.entry.depth,
            narrow,
            Some(19999),
        ),
        (
            "direct probe beyond stored depth",
            *position,
            source.entry.depth + 1,
            narrow,
            None,
        ),
        ("direct probe at open window", *position, 1, FULL, None),
        ("direct probe at positive clock", positive, 1, narrow, None),
    ] {
        for (probing, fits) in [(Some(enabled(tables)), true), (None, false)] {
            let (_, _, record) = inside(&at, depth, window, &mut table.clone(), probing)?;
            read_answer(
                &record,
                &at,
                (depth, source),
                answer.filter(|_| fits),
                (true, fits),
                label,
            )?;
            assert_fit(
                read_at(&record, &at, depth)?,
                Some(source),
                (None, Some(fits)),
                label,
            )?;
        }
    }
    check_direct_limit(position, table, source, tables, narrow)
}

fn check_direct_limit(
    position: &Position,
    table: &TranspositionTable,
    source: TableSlot,
    tables: &Tablebase,
    window: Window,
) -> TestResult {
    let depth = source.entry.depth;
    for (probing, fits, label) in [
        (enabled(tables), true, "direct probe at positive limit"),
        (
            limit_zero(tables),
            false,
            "direct probe at effective limit zero",
        ),
    ] {
        let (_, _, record) = inside(position, depth, window, &mut table.clone(), Some(probing))?;
        assert_eq!(
            record.probes_below_root,
            Some(fits),
            "{label}: search state"
        );
        read_answer(
            &record,
            position,
            (depth, source),
            fits.then_some(window.1),
            (true, fits),
            label,
        )?;
        assert_fit(
            read_at(&record, position, depth)?,
            Some(source),
            (None, Some(fits)),
            label,
        )?;
    }
    Ok(())
}

#[test]
fn a_same_state_score_ends_a_later_go_with_the_move_preserved() -> TestResult {
    let [seed, receiving] = commands("control-no-tables-retained")?;
    let position = after(seed.root, "b4b3")?;
    assert_eq!(position.to_fen(), after(receiving.root, "c4b3")?.to_fen());
    let mut table = TranspositionTable::default();
    let (_, seeded) = go(&seed, NonZeroU8::MIN, &mut table, None)?;
    let source = physical_slot(&table, &position)?;
    assert!(source.entry.movement.is_some());
    assert_eq!(source.entry.score, Some((139, TableBound::Exact)));
    let (_, record) = go(&receiving, NonZeroU8::MIN, &mut table, None)?;
    assert_eq!(record.probes_below_root, Some(false));
    read_answer(
        &record,
        &position,
        (1, source),
        Some(139),
        (false, false),
        "retained compatible score",
    )?;
    check_seed_writes(&seeded, false, "no-table seed write")
}

#[test]
fn an_effective_limit_of_zero_and_no_tables_both_allow_reuse() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let zero = Some(limit_zero(&tables));
    let [seed, _] = commands("control-no-tables-retained")?;
    let position = after(seed.root, "b4b3")?;
    for (write, read, label) in [
        (None, zero, "no tables to limit zero"),
        (zero, None, "limit zero to no tables"),
    ] {
        let mut table = TranspositionTable::default();
        let (_, _, record) = inside(&position, 1, FULL, &mut table, write)?;
        assert_eq!(record.probes_below_root, Some(false));
        check_seed_writes(&record, false, label)?;
        let source = physical_slot(&table, &position)?;
        assert!(source.entry.movement.is_some());
        assert_eq!(source.entry.score, Some((139, TableBound::Exact)));
        let (_, _, record) = inside(&position, 1, (-i32::MAX, 139), &mut table, read)?;
        assert_eq!(record.probes_below_root, Some(false));
        read_answer(
            &record,
            &position,
            (1, source),
            Some(139),
            (false, false),
            label,
        )?;
    }
    Ok(())
}

fn bound_reaches(bound: TableBound, value: i32, window: Window) -> bool {
    match bound {
        TableBound::Lower => value >= window.1,
        TableBound::Upper => value <= window.0,
        TableBound::Exact => value <= window.0 || value >= window.1,
    }
}

fn stored_ordinary(
    record: &Record,
    source: TableSlot,
    value: i32,
    (bound, active): (TableBound, bool),
    window: Window,
) -> TestResult {
    assert!(!source.from_probe);
    assert_eq!(source.entry.depth, 2);
    assert_eq!(source.entry.score, Some((value, bound)));
    assert!(
        bound_reaches(bound, value, window),
        "{bound:?} {value} misses {window:?}"
    );
    let (_, offer) = write(record, source, 1)?;
    assert!(matches!(offer, TableOffer::Search { value: offered, .. } if offered == value));
    check_seed_writes(record, active, "ordinary seed write")
}

fn above_limit(write_on: bool) -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [_, receiving] = commands("forward-all-retained")?;
    let position = receiving.root;
    assert!(crate::syzygy::pieces(&position).count() > tables.largest_piece_count());
    let window = (-1, 0);
    let tablebase = Some(enabled(&tables));
    let (seed, other, bound, opposite, label) = if write_on {
        (
            tablebase,
            None,
            TableBound::Lower,
            TableBound::Upper,
            "above-limit on to off",
        )
    } else {
        (
            None,
            tablebase,
            TableBound::Upper,
            TableBound::Lower,
            "above-limit off to on",
        )
    };
    let mut table = TranspositionTable::default();
    let (score, _, record) = inside(&position, 2, window, &mut table, seed)?;
    assert_eq!(record.probes_below_root, Some(write_on));
    let slot = physical_slot(&table, &position)?;
    stored_ordinary(&record, slot, score, (bound, write_on), window)?;
    if bound == TableBound::Lower {
        assert_hint(slot, &position, "c4b3")?;
    }
    let (_, _, compatible) = inside(&position, 2, window, &mut table.clone(), seed)?;
    read_answer(
        &compatible,
        &position,
        (2, slot),
        Some(score),
        (write_on, write_on),
        label,
    )?;
    let (searched, _, mixed) = inside(&position, 2, window, &mut table, other)?;
    assert_eq!(mixed.probes_below_root, Some(!write_on));
    read_answer(
        &mixed,
        &position,
        (2, slot),
        None,
        (write_on, !write_on),
        label,
    )?;
    assert!(
        bound_reaches(opposite, searched, window),
        "{label}: refused the slot but searched to the wrong side of the window"
    );
    Ok(())
}

#[test]
fn a_probing_score_is_refused_above_the_limit_with_probing_off() -> TestResult {
    above_limit(true)
}

#[test]
fn a_score_from_searching_without_probes_is_refused_above_the_limit_with_probing_on() -> TestResult
{
    above_limit(false)
}

fn staged_bounds() -> TestResult<(Position, Window)> {
    let fen = BOUNDS
        .lines()
        .find_map(|line| line.split_once("Node "))
        .and_then(|(_, rest)| rest.split_once(", ply 1").map(|(fen, _)| fen))
        .ok_or("no staged interior position")?;
    let edge = |prefix: &str, sign: &str| -> TestResult<i32> {
        let value = BOUNDS
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .and_then(|rest| rest.split_once(sign).map(|(_, number)| number))
            .ok_or("no staged window edge")?;
        Ok(value.parse()?)
    };
    let alpha = edge("on\tnode\t", "Upper <= ")?;
    let beta = edge("off\tnode\t", "Lower >= ")?;
    assert_eq!(beta, alpha + 1);
    Ok((Position::from_fen(fen)?, (alpha, beta)))
}

fn check_descendant_seed(
    record: &Record,
    position: &Position,
    slot: TableSlot,
    write_on: bool,
    label: &str,
) -> TestResult {
    assert!(
        !record
            .probe_calls
            .iter()
            .any(|probe| { probe.reached == observer::Reached::Root && probe.answered.is_some() }),
        "{label}: the positive-clock node itself gave a probe score"
    );
    if write_on {
        for word in ["e7e6", "e7e5"] {
            let daughter = after(*position, word)?;
            assert!(
                record.probe_calls.iter().any(|probe| {
                    let observer::Reached::By(index) = probe.reached else {
                        return false;
                    };
                    record
                        .plays
                        .get(index)
                        .is_some_and(|play| play.hash == daughter.position_hash())
                        && probe.answered == Some((19998, TableBound::Lower))
                }),
                "{label}: no descendant probe after {word}"
            );
        }
    } else {
        assert_hint(slot, position, "e7e6")?;
        assert_eq!(record.probe_calls, []);
    }
    Ok(())
}

fn check_descendant_reads(
    root: &Position,
    observed: &Record,
    before: &TableImage,
    write_on: bool,
    label: &str,
) -> TestResult {
    let mut saw_descendant = false;
    for read in observed.table.iter().filter(|read| read.site.ply > 1) {
        if let TableAccess::Read {
            matched: Some(source),
            cutoff,
            ..
        } = read.access
            && source.generation == before.generation
            && source.entry.score.is_some()
        {
            saw_descendant = true;
            assert_eq!(
                cutoff, None,
                "{label}: accepted an incompatible descendant score"
            );
            assert_probing_report(read, Some(source), (write_on, !write_on), label);
            assert_earlier_hint_used(root, observed, read, source, before, label)?;
        }
    }
    assert!(
        saw_descendant,
        "{label}: no retained descendant score was read"
    );
    Ok(())
}

fn descendant(write_on: bool) -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let (position, window) = staged_bounds()?;
    let tablebase = Some(enabled(&tables));
    let (seed, other, recorded_bound, searched_bound, label) = if write_on {
        (
            tablebase,
            None,
            TableBound::Upper,
            TableBound::Lower,
            "descendant on to off",
        )
    } else {
        (
            None,
            tablebase,
            TableBound::Lower,
            TableBound::Upper,
            "descendant off to on",
        )
    };
    let mut table = TranspositionTable::default();
    let (score, _, record) = inside(&position, 2, window, &mut table, seed)?;
    assert_eq!(record.probes_below_root, Some(write_on));
    let slot = physical_slot(&table, &position)?;
    stored_ordinary(&record, slot, score, (recorded_bound, write_on), window)?;
    check_descendant_seed(&record, &position, slot, write_on, label)?;
    let (_, _, compatible) = inside(&position, 2, window, &mut table.clone(), seed)?;
    read_answer(
        &compatible,
        &position,
        (2, slot),
        Some(score),
        (write_on, write_on),
        label,
    )?;
    let before = table.observed_image();
    let (searched, _, mixed) = inside(&position, 2, window, &mut table, other)?;
    read_answer(
        &mixed,
        &position,
        (2, slot),
        None,
        (write_on, !write_on),
        label,
    )?;
    if !write_on {
        let remembered = movement(&position, "e7e6")?;
        assert_ne!(first_without_hint(&position, 2, window, other)?, remembered);
        require_first_move(&mixed, &position, 2, remembered, label)?;
    }
    check_descendant_reads(&position, &mixed, &before, write_on, label)?;
    assert!(
        bound_reaches(searched_bound, searched, window),
        "{label}: wrong side after refusal"
    );
    Ok(())
}

#[test]
fn an_ordinary_upper_after_descendant_probes_is_refused_with_probing_off() -> TestResult {
    descendant(true)
}

#[test]
fn an_ordinary_lower_is_refused_when_descendants_can_probe() -> TestResult {
    descendant(false)
}

fn wdl_eligible(root: &Position, words: &str) -> TestResult<Vec<Move>> {
    if words == "all" {
        Ok(Vec::new())
    } else {
        words
            .split_whitespace()
            .map(|word| movement(root, word))
            .collect()
    }
}

fn check_wdl_slot(
    root: Position,
    tables: &Tablebase,
    (words, expected): (&str, bool),
    table: &TranspositionTable,
    record: &Record,
) -> TestResult {
    let child = after(root, "c6c5")?;
    let slot = physical_slot(table, &child)?;
    let (_, offer) = write(record, slot, 1)?;
    assert!(
        matches!(offer, TableOffer::Search { .. }),
        "{words}: c6c5 did not write an ordinary score"
    );
    assert!(!slot.from_probe && slot.entry.score.is_some());
    assert_eq!(slot.entry.depth, 1);
    assert_eq!(
        slot.probes_below_root,
        Some(expected),
        "{words}: c6c5 stored probing state"
    );
    check_seed_writes(record, expected, "WDL-only seed write")?;
    check_wdl_wide_reads(&child, tables, table, slot, expected)?;
    check_ranked_reads(root, tables, (words, expected), table, &child, slot)
}

fn check_wdl_wide_reads(
    child: &Position,
    tables: &Tablebase,
    table: &TranspositionTable,
    slot: TableSlot,
    expected: bool,
) -> TestResult {
    for (probing, receiving) in [(enabled(tables), true), (limit_zero(tables), false)] {
        let (_, _, observed) = inside(child, 1, FULL, &mut table.clone(), Some(probing))?;
        assert_eq!(observed.probes_below_root, Some(receiving));
        read_answer(
            &observed,
            child,
            (1, slot),
            None,
            (expected, receiving),
            "WDL-only child at open window",
        )?;
        assert_fit(
            read_at(&observed, child, 1)?,
            Some(slot),
            (Some(true), Some(expected == receiving)),
            "WDL-only child at open window",
        )?;
    }
    Ok(())
}

fn check_ranked_reads(
    root: Position,
    tables: &Tablebase,
    (words, expected): (&str, bool),
    table: &TranspositionTable,
    child: &Position,
    slot: TableSlot,
) -> TestResult {
    let alternative = if expected { "c6c5" } else { "c6c5 a2b3" };
    for (receiving, fits) in [(words, true), (alternative, false)] {
        let command = Go {
            root,
            depth: 2,
            eligible: wdl_eligible(&root, receiving)?,
        };
        let (_, observed) = go(
            &command,
            NonZeroU8::MIN,
            &mut table.clone(),
            Some(enabled(tables)),
        )?;
        assert_eq!(
            observed.probes_below_root,
            Some(expected == fits),
            "{receiving}: receiving search state"
        );
        let read = read_at(&observed, child, 1)?;
        assert_fit(
            read,
            Some(slot),
            (Some(true), Some(fits)),
            &format!("{words} to {receiving}: ranked c6c5 read"),
        )?;
        if !fits {
            read_answer(
                &observed,
                child,
                (1, slot),
                None,
                (expected, !expected),
                "incompatible ranked c6c5 read",
            )?;
        }
        let label = format!("{words} to {receiving}: ranked ordinary score");
        let recalls = ranked_reads::check(
            &root,
            table,
            &observed,
            (expected, expected == fits),
            tables.largest_piece_count(),
            &label,
        )?;
        if words == "all" && fits {
            assert!(
                recalls,
                "{label}: no earlier ordinary score could end a ranked search"
            );
        }
    }
    Ok(())
}

fn check_wdl_go(root: Position, tables: &Tablebase, words: &str, expected: bool) -> TestResult {
    use std::collections::BTreeSet;
    let eligible = wdl_eligible(&root, words)?;
    let mut table = TranspositionTable::default();
    // Root preparation records the moves during depth 1. The saved ranking
    // decides the actual state during depth 2 of the same go.
    let mut order = MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &eligible);
    let (first, ranking) = observer::observe_root(&root, || {
        minimax_variations_with_tablebase(
            &root,
            &[],
            1,
            NonZeroU8::MIN,
            &mut order,
            (&mut table, Some(tables)),
            &mut || false,
        )
    });
    let _finished = first?.0.ok_or("unfinished ranking search")?;
    let ranked: BTreeSet<_> = ranking.ranking_plays.into_iter().map(move_text).collect();
    let wanted: BTreeSet<_> = if words == "all" {
        ELIGIBLE
            .lines()
            .filter_map(|line| line.strip_prefix("child\t"))
            .filter_map(|line| line.split('\t').next())
            .map(str::to_owned)
            .collect()
    } else {
        words.split_whitespace().map(str::to_owned).collect()
    };
    assert_eq!(ranked, wanted, "{words}: actual ranked moves");
    let (second, record) = observer::observe_root(&root, || {
        minimax_variations_with_tablebase(
            &root,
            &[],
            2,
            NonZeroU8::MIN,
            &mut order,
            (&mut table, Some(tables)),
            &mut || false,
        )
    });
    let _finished = second?.0.ok_or("unfinished ranked search")?;
    assert!(
        record.roots.iter().any(|root| root.ranked),
        "{words}: root was not ranked"
    );
    assert_eq!(
        record.probes_below_root,
        Some(expected),
        "{words}: effective D137 probing"
    );
    assert_eq!(
        record
            .probe_calls
            .iter()
            .any(|probe| probe.answered.is_some()),
        expected,
        "{words}: actual probes below root"
    );
    check_wdl_slot(root, tables, (words, expected), &table, &record)
}

fn wdl_root() -> TestResult<Position> {
    let fen = ELIGIBLE
        .lines()
        .find_map(|line| line.split_once("random-3:320, "))
        .and_then(|(_, rest)| rest.split_once(", with").map(|(fen, _)| fen))
        .ok_or("missing staged WDL root")?;
    Ok(Position::from_fen(fen)?)
}

#[test]
fn wdl_ranking_decides_probing_from_the_eligible_moves() -> TestResult {
    let directory = WdlDirectory::copy_committed()?;
    let tables = Tablebase::open(&[&directory.0])?;
    assert_eq!(tables.wdl_count(), 35);
    assert_eq!(tables.dtz_count(), 0);
    let root = wdl_root()?;
    let mut count = 0;
    for line in ELIGIBLE
        .lines()
        .filter_map(|line| line.strip_prefix("state\t"))
    {
        let mut fields = line.split('\t');
        let words = fields.next().ok_or("no eligible moves")?;
        let expected = match fields.next() {
            Some("on") => true,
            Some("off") => false,
            _ => return Err("missing effective probing expectation".into()),
        };
        check_wdl_go(root, &tables, words, expected)?;
        count += 1;
    }
    assert_eq!(count, 3);
    Ok(())
}

fn refresh_hint(
    table: &mut TranspositionTable,
    position: &Position,
    source: TableSlot,
    movement: Move,
    writing_on: bool,
) -> TestResult<TableSlot> {
    table.next_go();
    let ((), refresh) = observer::observe_root(position, || {
        // Supply the writing search's state independently of the retained slot.
        table.remember_with_probing(
            position.position_hash(),
            Some(MoveKey::from(&movement)),
            (1, 2),
            99,
            (0, FULL),
            writing_on,
        );
    });
    let refreshed = physical_slot(table, position)?;
    let (_, offer) = write(&refresh, refreshed, 1)?;
    assert!(matches!(offer, TableOffer::Search { clock: 99, .. }));
    assert!(refreshed.entry.movement == Some(MoveKey::from(&movement)));
    assert_ne!(refreshed.generation, source.generation);
    assert_eq!(refreshed.generation, table.observed_image().generation);
    check_retained_metadata(source, refreshed);
    Ok(refreshed)
}

fn check_retained_metadata(source: TableSlot, refreshed: TableSlot) {
    assert_eq!(
        refreshed.from_probe, source.from_probe,
        "refresh changed the score's kind"
    );
    assert_eq!(refreshed.entry.score, source.entry.score);
    assert_eq!(refreshed.entry.depth, source.entry.depth);
    assert_eq!(refreshed.clock_and_plies, source.clock_and_plies);
    assert_eq!(
        refreshed.probes_below_root, source.probes_below_root,
        "refresh changed the score's state"
    );
}

fn check_move_order(
    position: &Position,
    table: &TranspositionTable,
    refreshed: TableSlot,
    movement: Move,
) -> TestResult {
    assert_ne!(first_without_hint(position, 2, FULL, None)?, movement);
    let (_, _, wide) = inside(position, 2, FULL, &mut table.clone(), None)?;
    read_answer(
        &wide,
        position,
        (2, refreshed),
        None,
        (true, false),
        "refreshed open window",
    )?;
    require_first_move(&wide, position, 2, movement, "refreshed open window")
}

#[test]
fn a_move_only_write_keeps_the_state_of_the_score_it_leaves_in_place() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [_, next] = commands("forward-all-retained")?;
    let position = next.root;
    let window = (-1, 0);
    let mut table = TranspositionTable::default();
    let (value, _, record) = inside(&position, 2, window, &mut table, Some(enabled(&tables)))?;
    let source = physical_slot(&table, &position)?;
    stored_ordinary(&record, source, value, (TableBound::Lower, true), window)?;
    let movement = movement(&position, "a5b4")?;
    assert!(
        source
            .entry
            .movement
            .is_some_and(|hint| hint != MoveKey::from(&movement))
    );
    let refreshed = refresh_hint(&mut table, &position, source, movement, false)?;
    let (_, _, compatible) = inside(
        &position,
        2,
        window,
        &mut table.clone(),
        Some(enabled(&tables)),
    )?;
    read_answer(
        &compatible,
        &position,
        (2, refreshed),
        Some(value),
        (true, true),
        "refreshed compatible read",
    )?;

    check_move_order(&position, &table, refreshed, movement)?;
    let (_, _, mixed) = inside(&position, 2, window, &mut table, None)?;
    read_answer(
        &mixed,
        &position,
        (2, refreshed),
        None,
        (true, false),
        "refreshed incompatible read",
    )?;
    assert!(
        mixed
            .plays
            .first()
            .is_some_and(|play| play.movement == movement),
        "refusal dropped the non-default move"
    );
    assert_eq!(
        source.probes_below_root,
        Some(true),
        "missing stored probing state"
    );
    Ok(())
}

#[test]
fn a_move_only_write_with_probing_on_keeps_an_ordinary_score_from_probing_off() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [_, next] = commands("forward-all-retained")?;
    let position = next.root;
    let window = (-1, 0);
    let mut table = TranspositionTable::default();
    let (value, _, seed) = inside(&position, 2, window, &mut table, None)?;
    assert_eq!(seed.probes_below_root, Some(false));
    let source = physical_slot(&table, &position)?;
    stored_ordinary(&seed, source, value, (TableBound::Upper, false), window)?;

    let writer = at_clock(&position, 98)?;
    let probing = Some(enabled(&tables));
    let (_, _, refresh) = inside(&writer, 2, FULL, &mut table, probing)?;
    assert_eq!(refresh.probes_below_root, Some(true));
    read_answer(
        &refresh,
        &writer,
        (2, source),
        None,
        (false, true),
        "probing-on move writer",
    )?;
    let refreshed = physical_slot(&table, &position)?;
    assert_eq!(refreshed.generation, table.observed_image().generation);
    assert_refresh_from_search(&refresh, source, refreshed)?;

    let (_, _, compatible) = inside(&position, 2, window, &mut table.clone(), None)?;
    read_answer(
        &compatible,
        &position,
        (2, refreshed),
        Some(value),
        (false, false),
        "off score after on refresh: compatible read",
    )?;
    let (searched, _, mixed) = inside(&position, 2, window, &mut table.clone(), probing)?;
    let label = "off score after on refresh: incompatible read";
    read_answer(
        &mixed,
        &position,
        (2, refreshed),
        None,
        (false, true),
        label,
    )?;
    assert!(
        searched >= window.1,
        "on search failed to reach the lower bound"
    );

    let refreshed_hint = refreshed
        .entry
        .movement
        .ok_or("clock-98 refresh kept no move")?;
    let read = read_at(&mixed, &position, 2)?;
    let first = first_read_move(&mixed, read)?;
    assert!(
        first.as_ref().map(MoveKey::from) == Some(refreshed_hint),
        "clock-98 refreshed hint was not tried first"
    );

    // The actual clock-98 writer can offer the move an empty search tries
    // first. Refresh a separate copy with a move that distinguishes use.
    let hint = movement(&position, "a5b4")?;
    assert_ne!(first_without_hint(&position, 2, window, probing)?, hint);
    let refreshed = refresh_hint(&mut table, &position, refreshed, hint, true)?;
    let (searched, _, mixed) = inside(&position, 2, window, &mut table, probing)?;
    read_answer(
        &mixed,
        &position,
        (2, refreshed),
        None,
        (false, true),
        label,
    )?;
    assert!(
        searched >= window.1,
        "on search failed to reach the lower bound"
    );
    require_first_move(&mixed, &position, 2, hint, label)
}

fn assert_refresh_from_search(
    record: &Record,
    source: TableSlot,
    refreshed: TableSlot,
) -> TestResult {
    let (event, offer) = write(record, refreshed, 1)?;
    assert!(matches!(offer, TableOffer::Search { clock: 98, .. }));
    assert_eq!(event.site.depth, 2);
    let TableAccess::Write { offered, .. } = &event.access else {
        return Err("expected the clock-98 write".into());
    };
    let movement = offered
        .movement
        .ok_or("the probing-on write offered no move")?;
    assert!(refreshed.entry.movement == Some(movement));
    assert!(source.entry.movement != Some(movement));
    assert_ne!(refreshed.generation, source.generation);
    check_retained_metadata(source, refreshed);
    Ok(())
}

#[test]
fn a_move_only_write_keeps_a_direct_probe_score() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let (position, mut table, source) = direct_seed(&tables)?;
    let hint = movement(&position, "c1d2")?;
    let refreshed = refresh_hint(&mut table, &position, source, hint, false)?;
    let positive = at_clock(&position, 1)?;
    for (probing, receiving_on, label) in [
        (None, false, "refreshed direct hint with probing off"),
        (
            Some(enabled(&tables)),
            true,
            "refreshed direct hint with probing on",
        ),
    ] {
        assert_ne!(first_without_hint(&positive, 1, FULL, probing)?, hint);
        let (_, _, record) = inside(&positive, 1, FULL, &mut table.clone(), probing)?;
        read_answer(
            &record,
            &positive,
            (1, refreshed),
            None,
            (true, receiving_on),
            label,
        )?;
        require_first_move(&record, &positive, 1, hint, label)?;
    }
    check_direct_reads(&position, &table, refreshed, &tables)
}

#[test]
fn a_move_only_write_with_probing_on_keeps_a_direct_probe_score() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let (position, mut table, source) = direct_seed(&tables)?;
    let writer = at_clock(&position, 98)?;
    let (_, _, refresh) = inside(&writer, 2, FULL, &mut table, Some(enabled(&tables)))?;
    assert_eq!(refresh.probes_below_root, Some(true));
    let refreshed = physical_slot(&table, &position)?;
    assert_eq!(refreshed.generation, table.observed_image().generation);
    assert_refresh_from_search(&refresh, source, refreshed)?;
    check_direct_reads(&position, &table, refreshed, &tables)
}

#[test]
fn probing_fit_is_observed_independently_of_the_clock_depth_and_window() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [_, next] = commands("forward-all-retained")?;
    let probing = Some(enabled(&tables));
    for (seed, active) in [(probing, true), (None, false)] {
        check_fit(&next.root, seed, probing, active)?;
    }
    Ok(())
}

fn check_fit(
    position: &Position,
    seed: Probes<'_>,
    probing: Probes<'_>,
    active: bool,
) -> TestResult {
    let mut table = TranspositionTable::default();
    let (_, _, seeded) = inside(position, 2, (-1, 0), &mut table, seed)?;
    check_seed_writes(&seeded, active, "probing fit seed")?;
    let source = physical_slot(&table, position)?;
    let positive = at_clock(position, 99)?;
    for (at, depth, allowed, label) in [
        (*position, 2, true, "open window"),
        (*position, 3, false, "ordinary score at different depth"),
        (positive, 2, false, "ordinary score at clock 99"),
    ] {
        for (probes, receiving) in [(probing, true), (None, false)] {
            let (_, _, record) = inside(&at, depth, FULL, &mut table.clone(), probes)?;
            let fits = active == receiving;
            read_answer(
                &record,
                &at,
                (depth, source),
                None,
                (active, receiving),
                label,
            )?;
            assert_fit(
                read_at(&record, &at, depth)?,
                Some(source),
                (Some(allowed), Some(fits)),
                label,
            )?;
        }
    }
    assert_eq!(
        source.probes_below_root,
        Some(active),
        "actual stored probing state"
    );
    Ok(())
}

#[test]
fn a_miss_and_a_move_only_slot_have_no_probing_verdict() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [_, next] = commands("forward-all-retained")?;
    let position = next.root;
    let mut empty = TranspositionTable::default();
    let movement = movement(&position, "a5b4")?;
    let mut move_only = TranspositionTable::default();
    move_only.remember(
        position.position_hash(),
        Some(MoveKey::from(&movement)),
        (1, 1),
        99,
        (0, FULL),
    );
    let slot = physical_slot(&move_only, &position)?;
    assert!(slot.entry.score.is_none() && slot.entry.movement.is_some());
    assert_eq!(slot.probes_below_root, None);
    for (table, expected) in [(&mut empty, None), (&mut move_only, Some(slot))] {
        let (_, _, record) = inside(&position, 1, FULL, table, Some(enabled(&tables)))?;
        assert_fit(
            read_at(&record, &position, 1)?,
            expected,
            (None, None),
            "read without a score",
        )?;
    }
    Ok(())
}

#[test]
fn a_later_go_with_tables_uses_a_matching_probe_score() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let [seed, _] = commands("reverse-retained")?;
    let position = after(seed.root, "b1f5 e7e6")?;
    let probing = Some(enabled(&tables));
    let mut table = TranspositionTable::default();
    let (_, seeded) = go(&seed, NonZeroU8::MIN, &mut table, probing)?;
    check_seed_writes(&seeded, true, "compatible direct probe seed")?;
    let source = physical_slot(&table, &position)?;
    assert!(source.from_probe);
    assert_eq!(source.entry.score, Some((20000, TableBound::Lower)));
    let (_, receiving) = go(&seed, NonZeroU8::MIN, &mut table, probing)?;
    assert_eq!(receiving.probes_below_root, Some(true));
    let read = receiving
        .table
        .iter()
        .find(|event| {
            event.site.hash == source.hash && event.site.ply == 2 && event.site.depth == 1
        })
        .ok_or("missing later go read")?;
    let TableAccess::Read {
        clock,
        matched,
        cutoff,
        movement,
        ..
    } = read.access
    else {
        return Err("first access must be a read".into());
    };
    assert_eq!(clock, 0);
    assert_eq!(matched, Some(source));
    assert!(movement == source.entry.movement);
    assert_eq!(
        cutoff,
        Some(19998),
        "later go did not use the matching probe score"
    );
    let attempt = read.attempt.ok_or("missing attempt of later go")?;
    let reached = receiving
        .attempts
        .get(attempt)
        .ok_or("missing return from later go")?;
    assert_return(&receiving, attempt, reached, 19998, "later go with tables");
    assert_probing_report(read, Some(source), (true, true), "later go with tables");
    Ok(())
}

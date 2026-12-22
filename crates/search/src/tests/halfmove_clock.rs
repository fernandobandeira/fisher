#![cfg(test)]
//! The staged halfmove-clock cases through the actual search and observer.

use std::{error::Error, num::NonZeroU8};

use rules::{Move, Position};
use tablebase::Tablebase;

use crate::{
    FinishedResult, MoveOrderMemory, TablebaseProbing, TranspositionTable,
    minimax_variations_with_tablebase, move_order::MoveKey,
};

pub(super) mod replay;

use super::{
    comparison::move_text,
    observer::{self, Outcome, Reached, Record, TableAccess, TableBound, TableOffer, TableSlot},
    table_rules,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const CASES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/halfmove-clock-reuse/cases.tsv"
));

struct Witness {
    name: &'static str,
    seed: Position,
    seed_depth: u8,
    seed_moves: Vec<Move>,
    root: Position,
    root_moves: Vec<Move>,
    incoming: Move,
    tables: bool,
}

fn legal_move(position: &Position, text: &str) -> TestResult<Move> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{}: illegal move {text}", position.to_fen()).into())
}

fn searchmoves(position: &Position, command: &str) -> TestResult<Vec<Move>> {
    command
        .split_once(" searchmoves ")
        .map_or("", |(_, moves)| moves)
        .split_whitespace()
        .map(|word| legal_move(position, word))
        .collect()
}

fn witnesses() -> TestResult<Vec<Witness>> {
    let mut found = Vec::new();
    for line in CASES.lines().filter(|line| !line.starts_with('#')).skip(1) {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [name, seed, seed_go, root, root_go, tables, _, _, best, _] = fields[..] else {
            return Err(format!("invalid staged fields: {line}").into());
        };
        let stem = name.strip_suffix("-mirrored").unwrap_or(name);
        if !matches!(stem, "w1-97" | "w2-98" | "w3-97" | "w3-98" | "w4-tables") {
            continue;
        }
        let seed = Position::from_fen(seed)?;
        let root = Position::from_fen(root)?;
        found.push(Witness {
            name,
            seed,
            seed_depth: if stem == "w4-tables" { 2 } else { 1 },
            seed_moves: searchmoves(&seed, seed_go)?,
            root,
            root_moves: searchmoves(&root, root_go)?,
            incoming: legal_move(&root, best)?,
            tables: tables != "-",
        });
    }
    assert_eq!(found.len(), 10);
    Ok(found)
}

fn deepen(
    position: &Position,
    eligible: &[Move],
    depth: u8,
    table: &mut TranspositionTable,
    tables: Option<&Tablebase>,
) -> TestResult<(FinishedResult, Record)> {
    table.next_go();
    let mut memory = MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), eligible);
    let mut last = None;
    for depth in 1..=depth {
        let (result, record) = observer::observe_root(position, || {
            minimax_variations_with_tablebase(
                position,
                &[],
                depth,
                NonZeroU8::MIN,
                &mut memory,
                (table, tables),
                &mut observer::asking(|| false),
            )
        });
        let (finished, _) = result?;
        last = Some((finished.ok_or("interrupted witness")?, record));
    }
    last.ok_or_else(|| "witness ran no depth".into())
}

fn stored_by_seed(
    record: &Record,
    position: &Position,
    ply: u8,
    name: &str,
) -> TestResult<TableSlot> {
    let hash = position.position_hash();
    let mut stored = None;
    for event in &record.table {
        if event.site.hash != hash || event.site.ply != ply || event.site.depth != 1 {
            continue;
        }
        let TableAccess::Write {
            offer: TableOffer::Search { clock, .. },
            offered,
            slots,
        } = &event.access
        else {
            continue;
        };
        assert_eq!(
            *clock,
            position.halfmove_clock(),
            "{name}: seed store clock"
        );
        let slot = slots
            .iter()
            .flatten()
            .find(|slot| slot.hash == hash)
            .ok_or("seed write left no matching slot")?;
        assert!(!slot.from_probe, "{name}: seed stored a probe's score");
        assert_eq!(slot.entry.score, offered.score, "{name}: seed slot score");
        assert_eq!(slot.entry.depth, 1, "{name}: seed slot depth");
        stored = Some(*slot);
    }
    stored.ok_or_else(|| format!("{name}: seed made no ordinary score write").into())
}

fn root_child(record: &Record, movement: Move) -> TestResult<(usize, usize)> {
    let (play, _) = record
        .plays
        .iter()
        .enumerate()
        .find(|(_, play)| play.from == Reached::Root && play.movement == movement)
        .ok_or("root did not play the staged move")?;
    let (attempt, _) = record
        .attempts
        .iter()
        .enumerate()
        .find(|(_, attempt)| attempt.reached == Reached::By(play) && attempt.remaining == 1)
        .ok_or("root did not search the child at remaining depth 1")?;
    Ok((play, attempt))
}

fn probe_at_child(record: &Record, played: usize, attempt: usize, name: &str) {
    let calls = record
        .probe_calls
        .iter()
        .filter(|call| call.attempt == Some(attempt))
        .collect::<Vec<_>>();
    assert!(
        matches!(calls.as_slice(), [call]
        if call.reached == Reached::By(played) && call.depth == (1, 1)
            && call.answered == Some((0, TableBound::Exact))),
        "{name}: expected one successful D128 probe of the clock-0 child: {calls:?}"
    );
}

fn run_witness(witness: &Witness) -> TestResult {
    let tables = witness
        .tables
        .then(|| Tablebase::open(table_rules::COMMITTED))
        .transpose()?;
    let mut table = TranspositionTable::default();
    let (_, seed_record) = deepen(
        &witness.seed,
        &witness.seed_moves,
        witness.seed_depth,
        &mut table,
        tables.as_ref(),
    )?;
    let (seed_position, seed_ply) = if let [movement] = witness.seed_moves.as_slice() {
        (witness.seed.play(*movement).ok_or("illegal seed move")?, 1)
    } else {
        (witness.seed, 0)
    };
    let incoming = witness
        .root
        .play(witness.incoming)
        .ok_or("illegal root move")?;
    let name = witness.name;
    let hash = incoming.position_hash();
    assert_eq!(
        seed_position.position_hash(),
        hash,
        "{name}: position hash changed"
    );
    assert_ne!(
        seed_position.halfmove_clock(),
        incoming.halfmove_clock(),
        "{name}: clocks"
    );
    let source = stored_by_seed(&seed_record, &seed_position, seed_ply, name)?;
    let before = table.observed_image();
    assert!(
        before.entries.values().any(|slot| *slot == source),
        "{name}: seed slot did not survive"
    );

    let (result, record) = deepen(
        &witness.root,
        &witness.root_moves,
        2,
        &mut table,
        tables.as_ref(),
    )?;
    let (played, attempt) = root_child(&record, witness.incoming)?;
    let movement = check_read(&record, &incoming, attempt, source, name).map_err(|error| {
        let hint = seed_position.legal_moves().into_iter()
            .find(|movement| Some(MoveKey::from(movement)) == source.entry.movement)
            .map_or_else(|| "missing".to_owned(), move_text);
        format!("{error}; seed ply {seed_ply}, clock {}, slot {:?}, hint {hint}; receiving root move {}",
            seed_position.halfmove_clock(), source.entry.score, move_text(witness.incoming))
    })?;

    if witness.tables {
        check_ranked_seed(&seed_position, &incoming, &seed_record, &record, name);
        probe_at_child(&record, played, attempt, name);
    } else {
        check_move_order(&record, played, attempt, movement, name)?;
    }
    assert_eq!(
        result
            .variations
            .first()
            .and_then(|(_, moves)| moves.first()),
        Some(&witness.incoming),
        "{name}: best move"
    );
    Ok(())
}

fn check_ranked_seed(
    seed: &Position,
    incoming: &Position,
    seed_record: &Record,
    record: &Record,
    name: &str,
) {
    assert_eq!(seed.halfmove_clock(), 1, "{name}: seed clock");
    assert_eq!(incoming.halfmove_clock(), 0, "{name}: root child clock");
    assert!(
        seed_record.roots.iter().all(|root| root.ranked),
        "{name}: seed root was not ranked"
    );
    assert!(
        seed_record.probe_calls.is_empty(),
        "{name}: the ranked seed probed below the root"
    );
    assert!(
        record.roots.iter().all(|root| !root.ranked),
        "{name}: the root was ranked"
    );
}

fn check_move_order(
    record: &Record,
    played: usize,
    attempt: usize,
    movement: Option<MoveKey>,
    name: &str,
) -> TestResult {
    let first = record
        .plays
        .iter()
        .find(|play| play.attempt == Some(attempt) && play.from == Reached::By(played))
        .ok_or_else(|| format!("{name}: search did not try a move after refusing the score"))?;
    assert!(
        Some(MoveKey::from(&first.movement)) == movement,
        "{name}: search did not try the remembered move first"
    );
    Ok(())
}

fn check_read(
    record: &Record,
    incoming: &Position,
    attempt: usize,
    source: TableSlot,
    name: &str,
) -> TestResult<Option<MoveKey>> {
    let hash = incoming.position_hash();
    let reads = record
        .table
        .iter()
        .filter(|event| {
            event.attempt == Some(attempt)
                && event.site.hash == hash
                && event.site.ply == 1
                && event.site.depth == 1
        })
        .filter_map(|event| match event.access {
            TableAccess::Read {
                clock,
                bounds,
                movement,
                cutoff,
                ..
            } => Some((clock, bounds, movement, cutoff)),
            TableAccess::Write { .. } => None,
        })
        .collect::<Vec<_>>();
    let [(clock, bounds, movement, cutoff)] = reads.as_slice() else {
        return Err(format!("{name}: expected one table read, found {}", reads.len()).into());
    };
    assert_eq!(*clock, incoming.halfmove_clock(), "{name}: probe clock");
    assert!(
        *movement == source.entry.movement && movement.is_some(),
        "{name}: seed hint missing"
    );
    let attempt_record = record.attempts.get(attempt).ok_or("missing attempt")?;
    assert_eq!(*bounds, attempt_record.bounds, "{name}: table read bounds");

    if let Some(answer) = cutoff {
        assert_eq!(
            attempt_record.outcome,
            Some(Outcome::Score(*answer)),
            "{name}: actual answer"
        );
        assert_eq!(
            attempt_record.exit.map(|exit| exit.plays),
            Some(attempt_record.entry.plays),
            "{name}: the remembered score returned after a reply was played"
        );
        return Err(format!(
            "{name}: incompatible seed score ended the search at hash {hash:016x}, clock {clock}, bounds {bounds:?}, returned {answer}"
        ).into());
    }
    Ok(*movement)
}

#[test]
fn retained_scores_are_refused_but_their_moves_are_kept() -> TestResult {
    let differences = witnesses()?
        .iter()
        .filter_map(|witness| run_witness(witness).err().map(|error| error.to_string()))
        .collect::<Vec<_>>();
    if differences.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} incompatible reads:\n{}",
            differences.len(),
            differences.join("\n")
        )
        .into())
    }
}

#[test]
fn the_clock_zero_child_can_probe_without_a_seed() -> TestResult {
    for witness in witnesses()?.iter().filter(|w| w.tables) {
        let tables = Tablebase::open(table_rules::COMMITTED)?;
        let incoming = witness
            .root
            .play(witness.incoming)
            .ok_or("illegal root move")?;
        assert_eq!(incoming.halfmove_clock(), 0, "{}", witness.name);
        let (_, record) = deepen(
            &witness.root,
            &witness.root_moves,
            2,
            &mut TranspositionTable::default(),
            Some(&tables),
        )?;
        let (play, attempt) = root_child(&record, witness.incoming)?;
        probe_at_child(&record, play, attempt, witness.name);
    }
    Ok(())
}

mod entries;

mod repetition;

pub(super) fn at_clock(position: &Position, clock: u64) -> TestResult<Position> {
    let fen = position.to_fen();
    let fields = fen.split_whitespace().collect::<Vec<_>>();
    let [board, side, castling, en_passant, _, count] = fields.as_slice() else {
        return Err("FEN should have six fields".into());
    };
    Ok(Position::from_fen(&format!(
        "{board} {side} {castling} {en_passant} {clock} {count}"
    ))?)
}

#[test]
fn the_search_counts_the_edge_to_a_fifty_move_draw() -> TestResult {
    let mut faults = std::collections::BTreeSet::new();
    let mut differences = Vec::new();
    for witness in witnesses()?
        .into_iter()
        .filter(|w| w.name.starts_with("w3-"))
    {
        let mut table = TranspositionTable::default();
        let before = table.observed_image();
        let (_, record) = deepen(&witness.seed, &[], 1, &mut table, None)?;
        let mut checked = replay::Table::default().walk(&witness.seed, &record, &before)?;
        if let Err(error) = checked.compare(&record, witness.name) {
            differences.push(error.to_string());
        }
        checked.exercise_missing_plies(&witness.seed, &record, &mut faults)?;
    }

    assert!(
        faults.contains("the edge at a halfmove clock of 100"),
        "W3 did not end a legal quiet branch at 100"
    );
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n").into())
    }
}

fn d139_position(id: &str) -> TestResult<Position> {
    const PUZZLES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/tactical-puzzles/tactical-puzzles.tsv"
    ));
    let fen = PUZZLES
        .lines()
        .find_map(|line| {
            let (found, rest) = line.split_once('\t')?;
            if found == id {
                rest.split_once('\t').map(|(fen, _)| fen)
            } else {
                None
            }
        })
        .ok_or_else(|| format!("D139 puzzle {id} is absent"))?;
    Ok(Position::from_fen(fen)?)
}

fn replay_puzzle_attempts(compare: bool) -> TestResult {
    for (id, required) in [
        (
            "000mr",
            &[
                "first narrow attempt of principal variation search",
                "first narrow attempt lost at the parent",
            ][..],
        ),
        ("003aS", &["an aspiration retry"][..]),
        ("00IDw", &["an aspiration retry"][..]),
    ] {
        let root = d139_position(id)?;
        let mut table = TranspositionTable::with_entries(0);
        let empty = table.observed_image();
        let (_, record) = deepen(&root, &[], 5, &mut table, None)?;
        let mut checked = replay::Table::default().walk(&root, &record, &empty)?;
        observer::check_charges(
            &record,
            u64::try_from(record.plays.len())?,
            u64::try_from(record.asks)?,
        )?;
        if compare {
            checked.compare(&record, id)?;
        } else {
            let mut caught = std::collections::BTreeSet::new();
            checked.exercise_missing_plies(&root, &record, &mut caught)?;
            for name in required {
                assert!(caught.contains(name), "{id} did not catch losing {name}");
            }
        }
    }
    Ok(())
}

#[test]
fn d139_puzzles_expose_the_loss_of_earlier_attempts() -> TestResult {
    replay_puzzle_attempts(false)
}

#[test]
fn the_plies_from_an_earlier_attempt_reach_its_caller() -> TestResult {
    replay_puzzle_attempts(true)
}

#[test]
fn the_search_counts_the_edge_to_checkmate_on_the_hundredth_ply() -> TestResult {
    let mut faults = std::collections::BTreeSet::new();
    let mut differences = Vec::new();
    for (name, first, second) in [
        ("w1-98-hundredth-ply", "d8e8", "c1b2"),
        ("w1-98-hundredth-ply-mirrored", "d1e1", "c8b7"),
    ] {
        let (root, first, reply) = hundredth_ply_checkmate(name, first, second)?;
        let mut table = TranspositionTable::with_entries(0);
        let before = table.observed_image();
        let (finished, record) = deepen(&root, &[first], 2, &mut table, None)?;
        assert_eq!(
            finished.score,
            crate::Score::Mate {
                plies: 2,
                winning: false
            }
        );
        assert!(
            record.plays.iter().enumerate().any(|(number, _)| {
                record.variation(number).as_deref() == Some(&[first, reply])
            }),
            "{name}: the search did not play the staged checkmate"
        );
        let mut checked = replay::Table::default().walk(&root, &record, &before)?;
        if let Err(error) = checked.compare(&record, name) {
            differences.push(error.to_string());
        }
        checked.exercise_missing_plies(&root, &record, &mut faults)?;
    }
    assert!(
        faults.contains("the edge at a halfmove clock of 100"),
        "W1 did not count the last move"
    );
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n").into())
    }
}

fn hundredth_ply_checkmate(
    name: &str,
    first: &str,
    second: &str,
) -> TestResult<(Position, Move, Move)> {
    let fields = CASES
        .lines()
        .find_map(|line| {
            let (id, fields) = line.split_once('\t')?;
            (id == name).then_some(fields)
        })
        .ok_or("missing hundredth-ply case")?;
    let fen = fields.split('\t').nth(2).ok_or("missing root FEN")?;
    let root = Position::from_fen(fen)?;
    let first = legal_move(&root, first)?;
    let checked = root.play(first).ok_or("invalid staged check")?;
    let reply = legal_move(&checked, second)?;
    let mate = checked.play(reply).ok_or("invalid staged checkmate")?;
    assert_eq!(mate.halfmove_clock(), 100);
    assert!(mate.is_in_check() && mate.legal_moves().is_empty());

    Ok((root, first, reply))
}

#[test]
fn a_real_root_slot_carries_the_plies_from_earlier_aspiration_attempts() -> TestResult {
    for id in ["00IDw", "003aS"] {
        let root = d139_position(id)?;
        let (slot, length, _) = observe_d139_root_write(&root)?;
        assert_eq!(
            slot.clock_and_plies,
            Some((root.halfmove_clock(), length)),
            "{id}: actual root slot at depth five lost an earlier aspiration attempt"
        );
    }
    Ok(())
}

#[test]
fn four_real_slots_expose_an_earlier_aspiration_attempt_at_the_root_write() -> TestResult {
    for id in ["00IDw", "003aS"] {
        let root = d139_position(id)?;
        let (_, length, final_attempt) = observe_d139_root_write(&root)?;
        assert!(length > final_attempt, "{id}: no distinguishing root write");
    }
    Ok(())
}

fn observe_d139_root_write(root: &Position) -> TestResult<(TableSlot, usize, usize)> {
    let _budget = super::node_budget::measured_budget(400_000, 150_000);
    let mut memory = super::MemoryWithTable::with_table_entries(4);
    let mut replay = replay::Table::default();
    let mut write = None;
    for depth in 1..=5 {
        let before = memory.table.observed_image();
        let (result, record) = observer::observe_root(root, || {
            super::search_depth(
                root,
                depth,
                NonZeroU8::MIN,
                &mut memory,
                observer::asking(|| false),
            )
        });
        let result = result.ok_or("D139 interrupted before its root write")?;
        let checked = replay.walk(root, &record, &before)?;
        if depth == 5 {
            let checked = checked.root_write(&record, root.position_hash())?;
            assert_eq!(checked.0.entry.depth, depth);
            assert_eq!(
                checked.0.entry.score,
                Some((super::root_score(result.score), TableBound::Exact))
            );
            let image = memory.table.observed_image();
            assert_eq!(image.capacity, 4);
            assert!(
                image.entries.values().any(|slot| *slot == checked.0),
                "the root write did not survive in the actual table"
            );
            write = Some(checked);
        }
    }
    write.ok_or_else(|| "D139 did not reach the depth-five root write".into())
}

#[test]
fn the_only_eligible_root_move_counts_when_it_checkmates_at_100() -> TestResult {
    let mut differences = Vec::new();
    for (name, first, second) in [
        ("w1-98-hundredth-ply", "d8e8", "c1b2"),
        ("w1-98-hundredth-ply-mirrored", "d1e1", "c8b7"),
    ] {
        if let Err(error) = check_only_mating_reply(name, first, second) {
            differences.push(error.to_string());
        }
    }
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n").into())
    }
}

fn check_only_mating_reply(name: &str, first: &str, second: &str) -> TestResult {
    let (root, first, reply) = hundredth_ply_checkmate(name, first, second)?;
    let checked = root.play(first).ok_or("illegal staged check")?;
    assert_eq!(checked.halfmove_clock(), 99);
    let mate = checked.play(reply).ok_or("illegal staged checkmate")?;
    assert_eq!(mate.halfmove_clock(), 100);
    assert!(mate.is_in_check() && mate.legal_moves().is_empty());

    // The staged checkmate is the only eligible move, so a quiet draw
    // cannot supply the same length when the search drops this ply.
    let mut table = TranspositionTable::with_entries(0);
    let before = table.observed_image();
    assert_eq!(before.capacity, 0);
    let (finished, record) = deepen(&checked, &[reply], 1, &mut table, None)?;
    check_sole_play(name, &record, reply, &mate, finished.score)?;
    replay::Table::default()
        .walk(&checked, &record, &before)?
        .compare(&record, name)
}

fn check_sole_play(
    name: &str,
    record: &Record,
    reply: Move,
    mate: &Position,
    score: crate::Score,
) -> TestResult {
    let [play] = record.plays.as_slice() else {
        return Err(format!("{name}: expected only the checkmate").into());
    };
    assert!(
        record.variation(0).as_deref() == Some(&[reply]),
        "{name}: the sole play was not the staged mating reply"
    );
    assert_eq!(play.hash, mate.position_hash(), "{name}: terminal position");
    assert_eq!(
        score,
        crate::Score::Mate {
            plies: 1,
            winning: true
        },
        "{name}: expected checkmate on the only played move"
    );
    Ok(())
}

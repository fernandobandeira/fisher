#![cfg(test)]

use std::ops::Range;

use rules::{Move, Position};
use shakmaty::{Chess, Position as _, uci::UciMove};

use crate::tests::{comparison::move_text, plain_minimax::chess_position};

use super::{
    MoveKey, TestResult, TranspositionTable, at_clock, deepen, first_read, inside,
    observer::{Attempt, Outcome, Reached, Record, TableBound},
    real_slot, refresh, replay, witnesses,
};

#[test]
fn a_move_only_refresh_keeps_the_nonzero_clock_of_w2() -> TestResult {
    refresh_w2("w2-98")
}

#[test]
fn a_move_only_refresh_keeps_the_nonzero_clock_of_mirrored_w2() -> TestResult {
    refresh_w2("w2-98-mirrored")
}

fn refresh_w2(name: &str) -> TestResult {
    let witness = witnesses()?
        .into_iter()
        .find(|witness| witness.name == name)
        .ok_or_else(|| format!("missing staged case {name}"))?;
    // Use the receiving clock, where the staged score has a negative sign
    // for the side to move, to seed both an actual clock and a nonzero score.
    let root = at_clock(&witness.seed, 1)?;
    let mut table = TranspositionTable::with_entries(4);
    let before = table.observed_image();
    let (_, record) = deepen(&root, &[], 1, &mut table, None)?;
    let mut replay = replay::Table::default();
    replay
        .walk(&root, &record, &before)?
        .compare(&record, name)?;
    let source = real_slot(&table, &root)?;
    let (score, bound) = source.entry.score.ok_or("W2 seed has no ordinary score")?;
    assert!(score < 0, "{name}: W2 is behind at the receiving clock");
    assert_eq!(bound, TableBound::Exact);
    let length = replay.plies_at(source.hash)?;
    assert!(length > 0, "{name}: W2 must search a quiet move");
    assert_eq!(source.clock_and_plies, Some((1, length)));
    let next = root
        .legal_moves()
        .into_iter()
        .map(|movement| MoveKey::from(&movement))
        .find(|&movement| Some(movement) != source.entry.movement)
        .ok_or("no different legal move for the refresh")?;
    refresh(&mut table, &root, next, source, 99)
}

#[test]
fn a_horizon_cutoff_for_white_keeps_earlier_quiet_evasions() -> TestResult {
    let root = Position::from_fen("k7/8/K7/8/8/8/2r5/2Q5 w - - 97 9")?;
    let (table, replay) = check_horizon(&root, "c1h1", "c2g2")?;
    check_white_read(&root, table, replay)
}

#[test]
fn a_horizon_cutoff_for_black_keeps_earlier_quiet_evasions() -> TestResult {
    let root = Position::from_fen("k7/8/8/1K6/2Q5/8/5r2/8 b - - 94 5")?;
    check_horizon(&root, "f2f5", "b5a6")?;
    Ok(())
}

fn check_horizon(
    root: &Position,
    root_move: &str,
    cutoff_move: &str,
) -> TestResult<(TranspositionTable, replay::Table)> {
    let mut table = TranspositionTable::with_entries(4);
    let before = table.observed_image();
    let (_, record) = deepen(root, &[], 1, &mut table, None)?;
    let (index, attempt) = horizon_after(&record, root_move)?;
    let length = earlier_horizon_plies(root, &record, index, attempt, cutoff_move)?;
    assert_eq!(
        attempt.plies_before_reset,
        Some(length),
        "{root_move} {cutoff_move}: horizon cutoff lost an earlier quiet evasion"
    );

    let mut replay = replay::Table::default();
    let checked = replay.walk(root, &record, &before)?;
    checked.compare(&record, root_move)?;
    let slot = real_slot(&table, root)?;
    assert_eq!(
        slot.entry.score.map(|(_, bound)| bound),
        Some(TableBound::Exact)
    );
    assert_eq!(slot.entry.depth, 1);
    let length = replay.plies_at(slot.hash)?;
    assert_eq!(record.finished_plies_before_reset, Some(length));
    assert_eq!(slot.clock_and_plies, Some((root.halfmove_clock(), length)));
    Ok((table, replay))
}

fn horizon_after<'a>(record: &'a Record, root_move: &str) -> TestResult<(usize, &'a Attempt)> {
    record
        .attempts
        .iter()
        .enumerate()
        .find(|(_, attempt)| {
            let Reached::By(play) = attempt.reached else {
                return false;
            };
            attempt.ply == 1
                && attempt.remaining == 0
                && record.plays.get(play).is_some_and(|play| {
                    play.from == Reached::Root && move_text(play.movement) == root_move
                })
        })
        .ok_or_else(|| format!("missing horizon attempt after {root_move}").into())
}

fn earlier_horizon_plies(
    root: &Position,
    record: &Record,
    index: usize,
    attempt: &Attempt,
    cutoff_move: &str,
) -> TestResult<usize> {
    let (score, beta) = match attempt.outcome {
        Some(Outcome::Score(score)) => (score, attempt.bounds.1),
        _ => return Err("horizon attempt has no score".into()),
    };
    assert!(score >= beta, "the horizon attempt did not cut");
    let Reached::By(parent) = attempt.reached else {
        return Err("horizon attempt has no root move".into());
    };
    let path = record
        .variation(parent)
        .ok_or("missing path to the horizon")?;
    let (position, _) = replay_path(root, &path)?;
    assert!(position.is_check(), "expected quiet evasions in check");

    let direct = record.moves_of(index);
    let &cutoff = direct.last().ok_or("horizon cutoff did not play a move")?;
    let played = record.plays.get(cutoff).ok_or("missing cutting reply")?;
    assert_eq!(move_text(played.movement), cutoff_move);
    let end = attempt.exit.ok_or("missing horizon exit")?.plays;
    let earlier = quiet_plies_after_root(root, record, attempt.entry.plays..cutoff)?;
    let cutting = quiet_plies_after_root(root, record, cutoff..end)?;
    assert!(
        earlier > cutting,
        "the earlier quiet evasion was not longer"
    );
    Ok(earlier)
}

fn quiet_plies_after_root(
    root: &Position,
    record: &Record,
    range: Range<usize>,
) -> TestResult<usize> {
    let mut longest = 0;
    for play in range {
        let path = record.variation(play).ok_or("missing horizon variation")?;
        let (_, non_resetting) = replay_path(root, &path)?;
        let length = non_resetting
            .into_iter()
            .skip(1)
            .take_while(|&quiet| quiet)
            .count();
        longest = longest.max(length);
    }
    Ok(longest)
}

fn replay_path(root: &Position, path: &[Move]) -> TestResult<(Chess, Vec<bool>)> {
    let mut position = chess_position(root);
    let mut non_resetting = Vec::new();
    for &played in path {
        let movement = move_text(played).parse::<UciMove>()?.to_move(&position)?;
        non_resetting.push(!movement.is_zeroing());
        position = position.play(movement)?;
    }
    Ok((position, non_resetting))
}

fn check_white_read(
    root: &Position,
    mut table: TranspositionTable,
    mut replay: replay::Table,
) -> TestResult {
    let slot = real_slot(&table, root)?;
    let length = u64::try_from(replay.plies_at(slot.hash)?)?;
    let receiving = at_clock(root, 96)?;
    assert_eq!(root.halfmove_clock() + length, 100);
    assert!(receiving.halfmove_clock() + length < 100);

    // The slot's exact value gives an answer window without assuming an evaluation.
    let (value, _) = slot.entry.score.ok_or("no ordinary score to refuse")?;
    assert!(value.abs() < crate::syzygy::TABLEBASE_WIN - i32::from(u8::MAX));
    let window = (-i32::MAX, value);
    let (_, same_clock) = inside(root, &mut table.clone(), None, window)?;
    assert_eq!(first_read(&same_clock, root, 1)?.1, Some(value));

    let before = table.observed_image();
    let (_, record) = inside(&receiving, &mut table, None, window)?;
    let (hint, cutoff) = first_read(&record, &receiving, 1)?;
    let checked = replay.walk(&receiving, &record, &before)?;
    checked.compare_reads("white horizon slot at clock 96")?;
    checked.compare_read_observations("white horizon slot at clock 96")?;
    assert_eq!(
        cutoff, None,
        "the storing clock reaches 100 with a quiet evasion"
    );
    assert!(hint.is_some() && hint == slot.entry.movement);
    Ok(())
}

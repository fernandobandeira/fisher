#![cfg(test)]

use std::{collections::BTreeMap, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    Eligible, FULL_BOUNDS, TestResult, alone, check_moves, eligible, move_text, observed_moves,
};
use crate::{
    History, KillerMoves, MoveKey, SearchProgress, TranspositionTable, search,
    tests::{
        before_test_node,
        draws::game_after,
        observer::{self, Reached},
        past_the_horizon::exported,
    },
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Class {
    Winning,
    Equal,
    Quiet,
    Losing,
}

fn classes<'a>(case: &Eligible<'a>) -> BTreeMap<&'a str, Option<Class>> {
    case.moves
        .iter()
        .map(|movement| {
            let class = movement.value.map(|value| match value.cmp(&0) {
                std::cmp::Ordering::Greater => Class::Winning,
                std::cmp::Ordering::Equal => Class::Equal,
                std::cmp::Ordering::Less => Class::Losing,
            });
            (movement.movement, class)
        })
        .collect()
}

fn check_order(played: &[Move], class_of: impl Fn(Move) -> Option<Class>) {
    let classes: Vec<_> = played.iter().copied().filter_map(class_of).collect();
    assert!(
        classes.is_sorted(),
        "expected winning, equal, quiet, then losing; played {:?} as {classes:?}",
        played.iter().copied().map(move_text).collect::<Vec<_>>()
    );
}

#[test]
fn the_search_inside_the_depth_orders_the_staged_moves_by_class() -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("inside-the-depth")
        .ok_or("missing inside-the-depth case")?;
    let played = observed_moves(case.site)?;
    check_moves(case, &played);
    let staged = classes(case);
    check_order(&played, |movement| {
        Some(
            staged
                .get(move_text(movement).as_str())
                .copied()
                .flatten()
                .unwrap_or(Class::Quiet),
        )
    });
    Ok(())
}

fn moves_from(record: &observer::Record) -> Vec<Move> {
    record
        .plays
        .iter()
        .filter(|play| play.from == Reached::Root)
        .map(|play| play.movement)
        .collect()
}

#[test]
fn the_root_orders_winning_and_equal_captures_before_quiet_moves() -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("quiescence-search")
        .ok_or("missing mixed capture and promotion case")?;
    let (_, position) = game_after(case.site.fen, case.site.path)?;
    let (result, record) =
        observer::observe(&position, || exported(&[], &position, 1, NonZeroU8::MIN));
    let _finished = result.ok_or("root search did not finish")?;
    let played = moves_from(&record);
    assert_all_legal(&played, &position.legal_moves());
    let staged = classes(case);
    check_order(&played, |movement| {
        staged
            .get(move_text(movement).as_str())
            .copied()
            .unwrap_or(Some(Class::Quiet))
    });
    Ok(())
}

fn inside(
    position: &Position,
    killers: &mut [KillerMoves],
    history: &mut History,
    table: &mut TranspositionTable,
    previous: &[Move],
) -> TestResult<Vec<Move>> {
    let mut progress = SearchProgress::new(&[], position, killers, history, table);
    let (score, record) = observer::observe(position, || {
        search(
            position,
            0,
            FULL_BOUNDS,
            &mut progress,
            &mut [Vec::new()],
            previous,
            &mut before_test_node(|| false),
        )
    });
    let _score = score.map_err(|error| format!("{error:?}"))?;
    Ok(moves_from(&record))
}

#[test]
fn table_and_remembered_moves_precede_capture_classes_and_the_existing_quiet_order() -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("quiescence-search")
        .ok_or("missing mixed capture and promotion case")?;
    // Search the staged quiescence position again with one ply still left.
    // Its staged capture classes also apply inside the depth.
    let (_, position) = game_after(case.site.fen, case.site.path)?;
    let staged = classes(case);
    let class_of = |movement| {
        staged
            .get(move_text(movement).as_str())
            .copied()
            .unwrap_or(Some(Class::Quiet))
    };
    let legal = position.legal_moves();
    let mut quiet: Vec<_> = legal
        .iter()
        .copied()
        .filter(|&movement| class_of(movement) == Some(Class::Quiet))
        .collect();
    let killer = quiet.pop().ok_or("missing quiet move for killer")?;
    let historical = quiet.pop().ok_or("missing quiet move for history")?;
    let table_move = quiet.pop().ok_or("missing quiet move for table")?;
    let remembered = legal
        .iter()
        .copied()
        .find(|&movement| class_of(movement) == Some(Class::Losing))
        .ok_or("missing losing capture for remembered move")?;

    let mut killers = [KillerMoves::default()];
    killers[0].remember(killer);
    let mut history = History::default();
    history.remember(position.side_to_move(), historical, 1);
    let mut table = TranspositionTable::with_entries(256);
    table.remember(
        position.position_hash(),
        Some(MoveKey::from(&table_move)),
        (0, 0),
        position.halfmove_clock(),
        (0, FULL_BOUNDS),
    );
    let played = inside(
        &position,
        &mut killers,
        &mut history,
        &mut table,
        &[remembered],
    )?;
    let expected: Vec<_> = std::iter::once(table_move)
        .chain([killer, historical])
        .chain(quiet)
        .collect();
    check_precedence(&played, &legal, &expected, remembered, class_of)
}

fn check_precedence(
    played: &[Move],
    legal: &[Move],
    quiet: &[Move],
    remembered: Move,
    class_of: impl Fn(Move) -> Option<Class>,
) -> TestResult {
    let [table_move, remembered_move, rest @ ..] = played else {
        return Err("missing the two priority moves".into());
    };
    assert_eq!(
        Some(table_move),
        quiet.first(),
        "the table's move goes first"
    );
    assert_eq!(
        *remembered_move, remembered,
        "the remembered move goes next"
    );
    check_order(rest, &class_of);
    let quiet_played: Vec<_> = played
        .iter()
        .copied()
        .filter(|&movement| class_of(movement) == Some(Class::Quiet))
        .collect();
    assert_eq!(quiet_played, quiet, "quiet moves retain their order");
    assert_all_legal(played, legal);
    Ok(())
}

fn assert_all_legal(played: &[Move], legal: &[Move]) {
    // This includes the non-capturing queen promotion.
    assert_eq!(played.len(), legal.len(), "number of moves played");
    assert!(
        legal.iter().all(|movement| played.contains(movement)),
        "a legal move was left out"
    );
}

#[test]
fn a_cutoff_by_a_losing_capture_does_not_update_quiet_move_memory() -> TestResult {
    let (site, capture) = alone()?
        .into_iter()
        .find(|(site, _)| site.name == "inside-the-depth")
        .ok_or("missing losing capture witness")?;
    let (earlier, position) = game_after(site.fen, site.path)?;
    let ply = u8::try_from(earlier.len())?;
    assert_eq!(ply, 1, "scores below are from the opposite side's view");
    let score = |text: &str| -> TestResult<i32> {
        Ok(text
            .strip_prefix("cp ")
            .ok_or("expected a centipawn score")?
            .parse()?)
    };
    let beta = -score(site.score)?;
    assert!(
        -score(capture.without)? < beta,
        "{} must cause the cutoff alone",
        capture.movement
    );

    let mut killers = [KillerMoves::default(); 2];
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(0);
    let mut progress =
        SearchProgress::new(&earlier, &position, &mut killers, &mut history, &mut table);
    let (result, record) = observer::observe(&position, || {
        search(
            &position,
            ply,
            (FULL_BOUNDS.0, beta),
            &mut progress,
            &mut [Vec::new()],
            &[],
            &mut before_test_node(|| false),
        )
    });
    assert!(result.map_err(|error| format!("{error:?}"))? >= beta);
    let played = moves_from(&record);
    let movement = *played.last().ok_or("no cutoff move was played")?;
    assert_eq!(move_text(movement), capture.movement);
    let killers_at_ply = killers
        .get(usize::from(ply))
        .ok_or("missing killer moves at the cutoff ply")?;
    assert!(
        !killers_at_ply.priority(movement).is_killer(),
        "a capture became a killer move"
    );
    assert!(
        history
            .destinations(position.side_to_move(), movement.from())
            .is_empty(),
        "a capture entered quiet move history"
    );
    Ok(())
}

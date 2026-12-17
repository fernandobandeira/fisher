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
        observer::{self, Attempt, Outcome, Reached, Record},
        past_the_horizon::exported,
    },
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Class {
    Winning,
    Equal,
    QueenPromotion,
    Quiet,
    Losing,
}

fn classes<'a>(case: &Eligible<'a>) -> impl Fn(Move) -> Class + use<'a> {
    let staged: BTreeMap<_, _> = case
        .moves
        .iter()
        .map(|movement| {
            let class = match movement.value {
                Some(value) => match value.cmp(&0) {
                    std::cmp::Ordering::Greater => Class::Winning,
                    std::cmp::Ordering::Equal => Class::Equal,
                    std::cmp::Ordering::Less => Class::Losing,
                },
                None if movement.movement.ends_with('q') => Class::QueenPromotion,
                None => Class::Quiet,
            };
            (movement.movement, class)
        })
        .collect();
    move |movement| {
        staged
            .get(move_text(movement).as_str())
            .copied()
            .unwrap_or(Class::Quiet)
    }
}

fn check_order(played: &[Move], class_of: impl Fn(Move) -> Class) {
    let classes: Vec<_> = played.iter().copied().map(class_of).collect();
    assert!(
        classes
            .iter()
            .filter(|&&class| class != Class::QueenPromotion)
            .is_sorted(),
        "expected winning, equal, quiet, then losing; played {:?} as {classes:?}",
        played.iter().copied().map(move_text).collect::<Vec<_>>()
    );
    assert!(
        !classes
            .iter()
            .skip_while(|&&class| class < Class::Quiet)
            .any(|&class| class == Class::QueenPromotion),
        "a non-capturing queen promotion followed a quiet move or losing capture: {classes:?}"
    );
}

#[test]
fn the_search_inside_the_depth_orders_the_staged_moves_by_class() -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("inside-the-depth")
        .ok_or("missing inside-the-depth case")?;
    let (_, position) = game_after(case.site.fen, case.site.path)?;
    let played = observed_moves(case.site)?;
    check_moves(case, &played);
    let class_of = classes(case);
    check_order(&played, &class_of);
    check_quiet_order(&played, &position.legal_moves(), &[], &class_of);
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
    let legal = position.legal_moves();
    assert_all_legal(&played, &legal);
    let class_of = classes(case);
    check_order(&played, &class_of);
    check_quiet_order(&played, &legal, &[], &class_of);
    Ok(())
}

fn inside(
    position: &Position,
    ply: u8,
    progress: &mut SearchProgress<'_>,
    previous: &[Move],
) -> TestResult<(i32, Record)> {
    let (score, record) = observer::observe(position, || {
        search(
            position,
            ply,
            FULL_BOUNDS,
            progress,
            &mut [Vec::new()],
            previous,
            &mut before_test_node(|| false),
        )
    });
    Ok((score.map_err(|error| format!("{error:?}"))?, record))
}

#[test]
fn killer_then_history_precede_the_remaining_quiet_moves_with_a_losing_capture_last() -> TestResult
{
    let cases = eligible()?;
    let case = cases
        .get("inside-the-depth")
        .ok_or("missing inside-the-depth case")?;
    let (earlier, position) = game_after(case.site.fen, case.site.path)?;
    let ply = u8::try_from(earlier.len())?;
    let legal = position.legal_moves();
    let class_of = classes(case);
    let mut quiet = quiet_moves(&legal, &class_of).rev();
    let killer = quiet.next().ok_or("missing quiet move for killer")?;
    let historical = quiet.next().ok_or("missing quiet move for history")?;

    let mut killers = vec![KillerMoves::default(); earlier.len() + 1];
    killers
        .last_mut()
        .ok_or("missing killer moves")?
        .remember(killer);
    let mut history = History::default();
    history.remember(position.side_to_move(), historical, 1);
    let mut table = TranspositionTable::with_entries(0);
    let mut progress =
        SearchProgress::new(&earlier, &position, &mut killers, &mut history, &mut table);
    let (_, record) = inside(&position, ply, &mut progress, &[])?;
    let played = moves_from(&record);
    check_moves(case, &played);
    check_order(&played, &class_of);
    check_quiet_order(&played, &legal, &[killer, historical], &class_of);
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Hint {
    Remembered,
    Table,
    Killer,
    History,
}

#[test]
fn remembered_and_table_moves_go_first_but_killer_and_history_do_not_promote_captures() -> TestResult
{
    let cases = eligible()?;
    let case = cases
        .get("inside-the-depth")
        .ok_or("missing inside-the-depth case")?;
    let (earlier, position) = game_after(case.site.fen, case.site.path)?;
    let losing = staged_losing_capture(case, &position)?;
    for hint in [Hint::Remembered, Hint::Table, Hint::Killer, Hint::History] {
        let played = with_hint(&earlier, &position, losing, hint)?;
        check_moves(case, &played);
        let expected = match hint {
            Hint::Remembered | Hint::Table => played.first(),
            Hint::Killer | Hint::History => played.last(),
        };
        assert_eq!(
            expected,
            Some(&losing),
            "losing capture with only the {hint:?} hint"
        );
    }
    Ok(())
}

fn with_hint(
    earlier: &[Position],
    position: &Position,
    losing: Move,
    hint: Hint,
) -> TestResult<Vec<Move>> {
    let ply = u8::try_from(earlier.len())?;
    let mut killers = vec![KillerMoves::default(); earlier.len() + 1];
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(usize::from(matches!(hint, Hint::Table)));
    let remembered = [losing];
    let mut previous = &[][..];
    match hint {
        Hint::Remembered => previous = &remembered,
        Hint::Table => table.remember(
            position.position_hash(),
            Some(MoveKey::from(&losing)),
            (ply, 0),
            position.halfmove_clock(),
            (0, FULL_BOUNDS),
        ),
        Hint::Killer => killers
            .last_mut()
            .ok_or("missing killer moves")?
            .remember(losing),
        Hint::History => history.remember(position.side_to_move(), losing, 1),
    }
    let mut progress =
        SearchProgress::new(earlier, position, &mut killers, &mut history, &mut table);
    let (_, record) = inside(position, ply, &mut progress, previous)?;
    Ok(moves_from(&record))
}

fn staged_losing_capture(case: &Eligible<'_>, position: &Position) -> TestResult<Move> {
    let losing = case
        .moves
        .iter()
        .find(|movement| movement.value.is_some_and(|value| value < 0))
        .ok_or("missing staged losing capture")?;
    legal_move(position, losing.movement)
}

fn legal_move(position: &Position, text: &str) -> TestResult<Move> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("missing legal move {text}").into())
}

#[test]
fn a_losing_capture_does_not_get_the_quiet_tie_allowance() -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("inside-the-depth")
        .ok_or("missing inside-the-depth case")?;
    let (earlier, position) = game_after(case.site.fen, case.site.path)?;
    let ply = u8::try_from(earlier.len())?;
    assert_eq!(
        (ply, case.site.depth),
        (1, 2),
        "observe the full reply bounds below the root"
    );
    let decisive_quiet = case
        .moves
        .iter()
        .find(|movement| movement.value.is_none() && movement.without != case.site.score)
        .ok_or("missing quiet move that alone reaches the staged score")?;
    let killer = legal_move(&position, decisive_quiet.movement)?;
    let losing = staged_losing_capture(case, &position)?;
    let mut killers = vec![KillerMoves::default(); earlier.len() + 1];
    killers
        .last_mut()
        .ok_or("missing killer moves")?
        .remember(killer);
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(0);
    let mut progress =
        SearchProgress::new(&earlier, &position, &mut killers, &mut history, &mut table);
    let (_, record) = inside(&position, ply, &mut progress, &[])?;
    let staged_score = centipawns(case.site.score)?;
    let played = moves_from(&record);
    check_moves(case, &played);
    let class_of = classes(case);
    check_order(&played, &class_of);
    check_quiet_order(&played, &position.legal_moves(), &[killer], &class_of);
    let killer_attempt = reply_attempt(&record, killer)?;
    let losing_attempt = reply_attempt(&record, losing)?;
    // The killer alone sets the best score before the losing capture is tried.
    assert_eq!(killer_attempt.outcome, Some(Outcome::Score(staged_score)));
    assert!(killer_attempt.entry.plays < losing_attempt.entry.plays);
    assert_eq!(
        losing_attempt.bounds,
        (-FULL_BOUNDS.1, staged_score),
        "the losing capture received the quiet tie allowance"
    );
    Ok(())
}

fn reply_attempt(record: &Record, movement: Move) -> TestResult<&Attempt> {
    let index = record
        .plays
        .iter()
        .position(|play| play.from == Reached::Root && play.movement == movement)
        .ok_or_else(|| format!("{} was not played", move_text(movement)))?;
    let attempts: Vec<_> = record
        .attempts
        .iter()
        .filter(|attempt| attempt.reached == Reached::By(index))
        .collect();
    let [attempt] = attempts.as_slice() else {
        return Err(format!(
            "expected one attempt after {}, got {attempts:?}",
            move_text(movement)
        )
        .into());
    };
    Ok(attempt)
}

#[test]
fn table_tie_without_remembered_priority_preserves_quiet_precedence() -> TestResult {
    check_table_tie(false)
}

#[test]
fn table_tie_with_remembered_priority_keeps_the_remembered_move_first() -> TestResult {
    check_table_tie(true)
}

fn check_table_tie(remembered: bool) -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("quiescence-search-in-check")
        .ok_or("missing in-check case")?;
    let (earlier, position) = game_after(case.site.fen, case.site.path)?;
    let ply = u8::try_from(earlier.len())?;
    assert_eq!(ply, 1, "observe full reply bounds one ply below the root");
    assert!(position.is_in_check());
    let losing = staged_losing_capture(case, &position)?;
    let mut table = TranspositionTable::with_entries(1);
    table.remember(
        position.position_hash(),
        Some(MoveKey::from(&losing)),
        (ply, 0),
        position.halfmove_clock(),
        (0, FULL_BOUNDS),
    );
    let previous: Vec<_> = remembered.then_some(losing).into_iter().collect();
    let mut history = History::default();
    let mut progress = SearchProgress::new(&earlier, &position, &mut [], &mut history, &mut table);
    let (_, record) = inside(&position, ply, &mut progress, &previous)?;
    let played = moves_from(&record);
    check_moves(case, &played);
    let [first, next, ..] = played.as_slice() else {
        return Err("missing the table move or its next reply".into());
    };
    assert_eq!(*first, losing, "the losing table move must be played first");
    assert_eq!(classes(case)(*next), Class::Quiet);
    let first_attempt = reply_attempt(&record, *first)?;
    assert_eq!(first_attempt.bounds, FULL_BOUNDS);
    let Some(Outcome::Score(child_score)) = first_attempt.outcome else {
        return Err("the full-window table reply did not return a score".into());
    };
    assert!(
        child_score > FULL_BOUNDS.0 && child_score < FULL_BOUNDS.1,
        "the table reply must return a score inside the full window"
    );
    // The table changes which move is tried first. Only the remembered
    // variation gives the losing capture precedence over a quiet reply in a tie.
    let next_attempt = reply_attempt(&record, *next)?;
    assert_eq!(
        next_attempt.bounds,
        (-FULL_BOUNDS.1, child_score + i32::from(!remembered)),
        "next quiet reply bounds with a losing table move, remembered: {remembered}"
    );
    Ok(())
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
    let class_of = classes(case);
    let legal = position.legal_moves();
    let mut quiet = quiet_moves(&legal, &class_of).rev();
    let killer = quiet.next().ok_or("missing quiet move for killer")?;
    let historical = quiet.next().ok_or("missing quiet move for history")?;
    let table_move = quiet.next().ok_or("missing quiet move for table")?;
    let remembered = legal
        .iter()
        .copied()
        .find(|&movement| class_of(movement) == Class::Losing)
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
    let mut progress = SearchProgress::new(&[], &position, &mut killers, &mut history, &mut table);
    let (_, record) = inside(&position, 0, &mut progress, &[remembered])?;
    let played = moves_from(&record);
    check_precedence(
        &played,
        &legal,
        &[table_move, killer, historical],
        remembered,
        &class_of,
    )
}

fn check_precedence(
    played: &[Move],
    legal: &[Move],
    preferred: &[Move],
    remembered: Move,
    class_of: impl Fn(Move) -> Class,
) -> TestResult {
    let [table_move, remembered_move, rest @ ..] = played else {
        return Err("missing the two priority moves".into());
    };
    assert_eq!(
        Some(table_move),
        preferred.first(),
        "the table's move goes first"
    );
    assert_eq!(
        *remembered_move, remembered,
        "the remembered move goes next"
    );
    check_order(rest, &class_of);
    check_quiet_order(played, legal, preferred, &class_of);
    assert_all_legal(played, legal);
    Ok(())
}

fn quiet_moves(
    moves: &[Move],
    class_of: impl Fn(Move) -> Class,
) -> impl DoubleEndedIterator<Item = Move> {
    moves
        .iter()
        .copied()
        .filter(move |&movement| class_of(movement) == Class::Quiet)
}

fn check_quiet_order(
    played: &[Move],
    legal: &[Move],
    preferred: &[Move],
    class_of: impl Fn(Move) -> Class,
) {
    let actual: Vec<_> = quiet_moves(played, &class_of).map(move_text).collect();
    let expected: Vec<_> = preferred
        .iter()
        .copied()
        .chain(quiet_moves(legal, &class_of).filter(|movement| !preferred.contains(movement)))
        .map(move_text)
        .collect();
    assert_eq!(actual, expected, "quiet moves retain their order");
}

fn assert_all_legal(played: &[Move], legal: &[Move]) {
    // This includes the non-capturing queen promotion.
    assert_eq!(played.len(), legal.len(), "number of moves played");
    assert!(
        legal.iter().all(|movement| played.contains(movement)),
        "a legal move was left out"
    );
}

fn centipawns(score: &str) -> TestResult<i32> {
    Ok(score
        .strip_prefix("cp ")
        .ok_or("expected a centipawn score")?
        .parse()?)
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
    let beta = -centipawns(site.score)?;
    assert!(
        -centipawns(capture.without)? < beta,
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

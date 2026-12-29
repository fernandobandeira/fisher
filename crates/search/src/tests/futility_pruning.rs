#![cfg(test)]
//! Verify the staged questions and predictions at the point where search uses them.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};

use rules::PieceKind;

use crate::MovePriority;

use super::*;

const CASES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-20/futility-pruning/cases.tsv"
));
const CORPUS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-20/futility-pruning/corpus.tsv"
));

type Predict = fn(&Position, Move) -> (i32, bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Omission {
    pub(crate) position: Position,
    pub(crate) movement: Move,
    pub(crate) ply: u8,
    pub(crate) evaluation: i32,
    pub(crate) plies_before_reset: u8,
    pub(crate) charged: u64,
}

thread_local! {
    static PREDICTOR: Cell<Option<Predict>> = const { Cell::new(None) };
    static OMISSIONS: RefCell<Option<Vec<Omission>>> = const { RefCell::new(None) };
}

/// The production search supplies its actual prediction function here under test.
/// The same function must supply E and the exact check used by the move decision.
pub(crate) fn observe_predictor(predict: Predict) {
    PREDICTOR.set(Some(predict));
}

/// The production search records the actual value it uses for an unplayed move.
pub(crate) fn observe_omission(omission: Omission) {
    OMISSIONS.with_borrow_mut(|active| {
        if let Some(omissions) = active {
            omissions.push(omission);
        }
    });
}

pub(super) fn with_omissions<T>(run: impl FnOnce() -> T) -> (T, Vec<Omission>) {
    OMISSIONS.with_borrow_mut(|active| assert!(active.replace(Vec::new()).is_none()));
    let output = run();
    (
        output,
        OMISSIONS.with_borrow_mut(|active| active.take().unwrap()),
    )
}

fn play_list(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split(", ")
        .filter(|field| *field != "-")
        .map(|field| field.split_once(' ').unwrap())
}

fn questions() -> Vec<StagedCase> {
    let rows: Vec<_> = cases(CASES).collect();
    assert_eq!(rows.len(), 122, "both colors of every direct question");
    rows
}

fn direct_case(entry: &StagedCase, limit: u64) -> (Question<'static>, Run) {
    let mut position = Question::new(entry, None);
    let mut arrangement = entry.clone();
    arrangement.insert("table-entries", "-");
    arrangement.insert("history", "-");
    let mut memory = arrange(&mut position, &arrangement);
    if let Some(movement) = optional_move(&position.position, entry.field("table-move")) {
        memory.table.remember(
            position.position.position_hash(),
            Some(MoveKey::from(&movement)),
            (position.ply, 0),
            position.position.halfmove_clock(),
            (0, (-1, 1)),
        );
    }
    for (place, name) in words(entry.field("history")).enumerate() {
        memory.history.seed_iteration_19(
            position.position.side_to_move(),
            Square::parse(&name[..2]).unwrap(),
            Square::parse(&name[2..4]).unwrap(),
            1_000 - i32::try_from(place).unwrap() * 100,
        );
    }
    let previous = previous(&position.position, entry.field("previous-variation"));
    let run = ask(&position, &mut memory, &previous, limit);
    (position, run)
}

fn check_direct_plays(entry: &StagedCase, question: &Question<'_>, run: &Run) {
    let id = entry.field("id");
    let observed: Vec<_> = run
        .trace
        .admissions
        .iter()
        .filter(|entry| entry.site == Some(0) && entry.ply == question.ply + 1)
        .map(|entry| {
            assert_eq!(entry.from, question.position, "{id}: admission position");
            move_name(entry.movement)
        })
        .collect();
    let expected: Vec<_> = play_list(entry.field("played"))
        .map(|(movement, _)| movement)
        .collect();
    assert_eq!(observed, expected, "{id}: admitted moves in order");
    let checked = &run.omissions;
    let expected: Vec<_> = play_list(entry.field("unplayed"))
        .map(|(movement, evaluation)| (movement.to_owned(), number::<i32>(evaluation)))
        .collect();
    let omitted: Vec<_> = checked
        .iter()
        .filter(|(site, _)| *site == 0)
        .map(|(_, event)| (move_name(event.movement), event.evaluation))
        .collect();
    assert_eq!(
        omitted, expected,
        "{id}: omitted moves and exact evaluations in order"
    );
    assert_eq!(
        checked.len() - omitted.len(),
        number(entry.field("unplayed-below")),
        "{id}: omissions below the question"
    );
    check_direct_accounting(question, run, id);
}

fn check_direct_accounting(question: &Question<'_>, run: &Run, id: &str) {
    check_direct_record(question, &run.record, &run.trace, run.nodes, id);
}

fn check_direct_record(
    question: &Question<'_>,
    record: &Record,
    trace: &Trace,
    nodes: u64,
    id: &str,
) {
    check_event_charges(record, id);
    // A receiver records the number of preceding admissions. Reconcile
    // requests first so a missing admission cannot masquerade as bad ancestry.
    assert!(
        record.asks <= trace.admissions.len(),
        "{id}: ask without admission ({} asks, {} admissions)",
        record.asks,
        trace.admissions.len(),
    );
    assert_eq!(
        trace.admissions.len(),
        record.asks,
        "{id}: admission without an ask",
    );
    check_question_receipts(question, record, trace, id);
    check_accounting(record, trace, nodes, u64::try_from(record.asks).unwrap());
    check_attempt_charges(question, record, trace, id);
    check_play_paths(question, record, trace, id);
}

fn check_event_charges(record: &Record, id: &str) {
    let mut events = record.events.iter().copied();
    let mut accepted = 0;
    let mut refused = 0;
    while let Some(event) = events.next() {
        assert!(
            refused == 0 || matches!(event, observer::Event::Leave(_)),
            "{id}: only unwind after a refused request"
        );
        match event {
            observer::Event::Ask { refused: false } => {
                let next = events.next();
                assert_eq!(
                    next,
                    Some(observer::Event::Play(accepted)),
                    "{id}: accepted ask must be followed by its unique play"
                );
                assert_eq!(
                    record.nodes_after_play(accepted),
                    Some(u64::try_from(accepted).unwrap() + 1),
                    "{id}: charge immediately after play"
                );
                accepted += 1;
            }
            observer::Event::Ask { refused: true } => refused += 1,
            observer::Event::Play(_) => unreachable!("{id}: play without an accepted ask"),
            observer::Event::Enter(_) => {}
            observer::Event::Leave(attempt) => check_refusal_unwind(record, attempt, refused, id),
        }
    }
    assert_eq!(
        (accepted, refused, accepted + refused, record.unbalanced),
        (record.plays.len(), record.refusals, record.asks, 0),
        "{id}: accounted observer events and balanced attempts"
    );
}

fn check_refusal_unwind(record: &Record, attempt: usize, refused: usize, id: &str) {
    assert!(
        refused == 0 || record.attempts.get(attempt).unwrap().outcome == Some(Outcome::Interrupted),
        "{id}: attempt returned a value after refusal"
    );
}

fn check_attempt_charges(question: &Question<'_>, record: &Record, trace: &Trace, id: &str) {
    for (index, attempt) in record.attempts.iter().enumerate() {
        let exit = attempt.exit.expect("accounted attempt must leave");
        let (asked, refused) = record.asks_in(index);
        let played = exit.plays - attempt.entry.plays;
        assert_eq!(
            (asked - refused, exit.nodes - attempt.entry.nodes),
            (played, u64::try_from(played).unwrap()),
            "{id}: one charge per play within the attempt"
        );
        let received = trace
            .sites
            .iter()
            .find(|site| site.attempt == Some(index))
            .expect("a legal attempt entered a receiving site");
        match attempt.reached {
            Reached::Root => check_play_position(
                &received.position,
                &question.position,
                format_args!("{id}: attempt at root"),
            ),
            Reached::By(play) => assert_eq!(
                received.admission,
                Some(play),
                "{id}: attempt reached by its own play"
            ),
            Reached::Elsewhere => assert!(
                on_null_path(trace, received),
                "{id}: off-variation attempt without a verified null path"
            ),
        }
    }
}

fn check_play_paths(question: &Question<'_>, record: &Record, trace: &Trace, id: &str) {
    let mut places = BTreeSet::new();
    for (index, ((play, draw), request)) in record
        .plays
        .iter()
        .zip(&trace.draws)
        .zip(&trace.admissions)
        .enumerate()
    {
        assert_eq!(
            play.hash,
            draw.position.position_hash(),
            "{id}: played hash"
        );
        check_play_origin(question, record, trace, index, request, id);
        assert!(
            places.insert((
                request.site,
                request.parent_play,
                request.attempt,
                move_name(request.movement)
            )),
            "{id}: repeated play from one place in one attempt"
        );
    }
}

fn check_play_origin(
    question: &Question<'_>,
    record: &Record,
    trace: &Trace,
    index: usize,
    request: &receiving::Admission,
    id: &str,
) {
    let play = record.plays.get(index).unwrap();
    match play.from {
        Reached::Root => {
            check_play_position(
                &request.from,
                &question.position,
                format_args!("{id}: played from root"),
            );
            assert_eq!(play.depth, Some(1), "{id}: depth from observed root");
        }
        Reached::By(parent) => {
            assert!(parent < index, "{id}: the parent play was earlier");
            check_play_position(
                &request.from,
                &trace.draws.get(parent).unwrap().position,
                format_args!("{id}: played from earlier receipt"),
            );
            assert_eq!(
                play.depth,
                record
                    .plays
                    .get(parent)
                    .unwrap()
                    .depth
                    .map(|depth| depth + 1),
                "{id}: depth from earlier receipt"
            );
        }
        Reached::Elsewhere => {
            assert!(
                request
                    .site
                    .is_some_and(|site| on_null_path(trace, trace.sites.get(site).unwrap())),
                "{id}: off-variation play without a verified null path"
            );
            assert_eq!(play.depth, None, "{id}: null path has no ordinary depth");
        }
    }
}

fn on_null_path<'a>(trace: &'a Trace, mut site: &'a receiving::Site) -> bool {
    while let Some(parent) = site.parent {
        let parent = trace.sites.get(parent).unwrap();
        if site.admission == parent.admission {
            return true;
        }
        site = parent;
    }
    false
}

pub(super) fn check_omissions(
    trace: &Trace,
    events: &[Omission],
    id: &str,
) -> Vec<(usize, Omission)> {
    let admitted: BTreeSet<_> = trace
        .admissions
        .iter()
        .filter_map(|request| request.choice)
        .collect();
    let missing: Vec<_> = trace
        .moves
        .iter()
        .enumerate()
        .filter_map(|(choice, ordered)| (!admitted.contains(&choice)).then_some(ordered))
        .collect();
    assert_eq!(
        events.len(),
        missing.len(),
        "{id}: one omission per unadmitted selection"
    );
    events
        .iter()
        .zip(missing)
        .map(|(event, choice)| {
            check_omission(trace, event, choice, id);
            (choice.site, *event)
        })
        .collect()
}

fn check_omission(trace: &Trace, event: &Omission, choice: &OrderedMove, id: &str) {
    let site = trace.sites.get(choice.site).unwrap();
    let context = format_args!(
        "{id}: omission at site {} selection {}",
        choice.site, choice.place
    );
    check_play_position(
        &event.position,
        &site.position,
        format_args!("{context}: position"),
    );
    assert_eq!(event.movement, choice.movement, "{context}: selected move");
    assert_eq!(event.ply, site.ply, "{context}: ply");
    assert_eq!(
        event.charged, choice.charged,
        "{context}: charge at selection"
    );
    assert!(
        site.selective && site.ply > 0 && site.remaining == 1 && choice.place > 1,
        "{context}: later choice inside a selective depth-one receiver"
    );
    check_unplayed_effects(trace, choice, site, context);
    let after = site
        .position
        .play(choice.movement)
        .expect("the unplayed selection must be legal");
    assert_eq!(
        event.evaluation,
        -evaluate(&after),
        "{context}: evaluation after play"
    );
    assert_eq!(
        event.plies_before_reset,
        u8::from(after.halfmove_clock() != 0),
        "{context}: D200 length after play"
    );
    check_unplayed_return(trace, event, choice, context);
}

fn check_unplayed_effects(
    trace: &Trace,
    choice: &OrderedMove,
    site: &receiving::Site,
    context: std::fmt::Arguments<'_>,
) {
    assert!(
        !trace.admissions.iter().any(|request| {
            request.site == Some(choice.site)
                && request.parent_play == site.admission
                && request.movement == choice.movement
        }),
        "{context}: unplayed choice had an admission"
    );
    assert!(
        !trace
            .credits
            .iter()
            .any(|credit| { credit.site == choice.site && credit.movement == choice.movement }),
        "{context}: unplayed choice received credit"
    );
}

fn check_unplayed_return(
    trace: &Trace,
    event: &Omission,
    choice: &OrderedMove,
    context: std::fmt::Arguments<'_>,
) {
    let mut returns = trace
        .returned
        .iter()
        .filter(|returned| returned.site == choice.site && returned.movement == choice.movement);
    let returned = returns
        .next()
        .expect("unplayed choice needs a value return");
    assert!(
        returns.next().is_none(),
        "{context}: duplicate value return"
    );
    assert_eq!(
        (
            returned.score,
            returned.length,
            returned.origin,
            returned.charged,
            returned.variation.is_empty()
        ),
        (
            -event.evaluation,
            event.plies_before_reset,
            ScoreOrigin::Evaluation,
            event.charged,
            true
        ),
        "{context}: unplayed value, origin and empty child variation"
    );
}

fn check_direct_answer(entry: &StagedCase, question: &Question<'_>, run: &Run) {
    let id = entry.field("id");
    let answer = run.answer.as_ref().expect("unlimited search must finish");
    assert_eq!(
        run.nodes,
        number(entry.field("nodes")),
        "{id}: total charge"
    );
    assert_eq!(answer.score, number(entry.field("score")), "{id}: score");
    assert_eq!(
        answer.plies_before_reset,
        number(entry.field("length")),
        "{id}: D200 length"
    );
    assert_eq!(
        origin_name(run.origin),
        entry.field("origin"),
        "{id}: score origin"
    );
    check_answer(answer.score, question.window, entry.field("answer"), id);
    check_immediate_mate(question, run, answer.score, id);
    if entry.field("variation") != "-" {
        assert_eq!(
            run.variation,
            previous(&question.position, entry.field("variation")),
            "{id}: variation"
        );
    }
}

fn check_immediate_mate(question: &Question<'_>, run: &Run, score: i32, id: &str) {
    if score == crate::CHECKMATE - i32::from(question.ply) - 1 {
        let mate_found = run
            .record
            .plays
            .iter()
            .filter(|play| play.from == Reached::Root)
            .filter_map(|play| question.position.play(play.movement))
            .any(|after| after.is_in_check() && after.legal_moves().is_empty());
        assert!(
            mate_found,
            "{id}: immediate mate must be a real play and allow no defence"
        );
    }
}

#[test]
fn staged_questions_match_the_play_order_values_and_exact_limits() {
    for entry in questions() {
        let id = entry.field("id");
        let nodes: u64 = number(entry.field("nodes"));
        let (question, run) = direct_case(&entry, u64::MAX);
        check_direct_plays(&entry, &question, &run);
        check_direct_answer(&entry, &question, &run);
        let (_, at_limit) = direct_case(&entry, nodes);
        check_direct_plays(&entry, &question, &at_limit);
        check_direct_answer(&entry, &question, &at_limit);
        if let Some(limit) = nodes.checked_sub(1) {
            let (_, stopped) = direct_case(&entry, limit);
            assert!(
                matches!(stopped.answer, Err(DepthError::Interrupted)),
                "{id}: one play fewer"
            );
            assert_eq!(stopped.nodes, limit, "{id}: refused without charging");
            assert_eq!(stopped.record.refusals, 1, "{id}: one refused request");
            check_direct_accounting(&question, &stopped, id);
        }
    }
}

#[test]
fn the_white_first_move_that_loses_by_mate_still_leaves_later_moves_unplayed() {
    check_mate_first("first-move-loses-by-mate");
}

#[test]
fn the_black_first_move_that_loses_by_mate_still_leaves_later_moves_unplayed() {
    check_mate_first("first-move-loses-by-mate-mirrored");
}

fn check_mate_first(id: &str) {
    let mut selected = questions()
        .into_iter()
        .filter(|entry| entry.field("id") == id);
    let entry = selected.next().expect("missing staged mate-first question");
    assert!(selected.next().is_none(), "duplicate mate-first question");
    let (question, run) = direct_case(&entry, u64::MAX);
    let [first, mate, ..] = run.record.plays.as_slice() else {
        unreachable!("missing real first move and mating reply");
    };
    let expected = play_list(entry.field("played")).next().unwrap().0;
    assert_eq!(first.movement, move_named(&question.position, expected));
    let after_first = question.position.play(first.movement).unwrap();
    assert_eq!(mate.from, Reached::By(0));
    let mated = after_first.play(mate.movement).unwrap();
    assert!(mated.is_in_check() && mated.legal_moves().is_empty());
    assert_eq!(
        run.nodes,
        number(entry.field("nodes")),
        "{}: charge after the mating reply",
        entry.field("id")
    );
    assert_eq!(
        run.record.plays.len(),
        2,
        "{}: no later play",
        entry.field("id")
    );
    check_direct_plays(&entry, &question, &run);
    check_direct_answer(&entry, &question, &run);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Prediction {
    evaluation: i32,
    check: bool,
}

fn prediction(value: &str) -> Prediction {
    let mut fields = value.split_ascii_whitespace();
    let evaluation = number(fields.next().unwrap());
    let check = fields.next().is_some_and(|word| {
        assert_eq!(word, "check");
        true
    });
    assert!(fields.next().is_none());
    Prediction { evaluation, check }
}

fn compare_prediction(
    before: &Position,
    movement: Move,
    staged: Prediction,
    observed: Prediction,
) -> Result<(), &'static str> {
    let after = before.play(movement).expect("staged legal play");
    if staged.evaluation != -evaluate(&after) || observed.evaluation != staged.evaluation {
        return Err("exact mover-view evaluation differs");
    }
    if staged.check != after.is_in_check() || observed.check != staged.check {
        return Err("exact check prediction differs");
    }
    Ok(())
}

fn corpus() -> Vec<StagedCase> {
    let rows: Vec<_> = cases(CORPUS).collect();
    assert_eq!(rows.len(), 98, "generated legal positions");
    rows
}

fn piece_count(position: &Position) -> usize {
    Square::all()
        .filter(|&square| position.piece_at(square).is_some())
        .count()
}

fn legal_prediction_positions(entry: &StagedCase, check: impl Fn(&Position, Move, Prediction)) {
    let before = Position::from_fen(entry.field("fen")).unwrap();
    assert_eq!(
        before.halfmove_clock(),
        number(entry.field("halfmove-clock"))
    );
    let expected: BTreeMap<_, _> = play_list(entry.field("moves")).collect();
    assert!(!expected.is_empty());
    assert_eq!(expected.len(), play_list(entry.field("moves")).count());
    let mut seen = 0;
    for movement in before.legal_moves() {
        let after = before.play(movement).unwrap();
        if movement.promotion().is_none() && piece_count(&after) == piece_count(&before) {
            let name = move_name(movement);
            let staged = prediction(expected.get(name.as_str()).unwrap());
            check(&before, movement, staged);
            seen += 1;
        }
    }
    assert_eq!(
        seen,
        expected.len(),
        "{}: full generated move set",
        entry.field("id")
    );
}

#[test]
fn generated_evaluations_and_checks_match_frozen_values_after_play() {
    for entry in corpus() {
        legal_prediction_positions(&entry, |before, movement, staged| {
            assert_eq!(
                compare_prediction(before, movement, staged, staged),
                Ok(()),
                "{} {}",
                entry.field("id"),
                move_name(movement)
            );
        });
    }
}

#[test]
fn production_predictions_match_exact_evaluation_and_check_after_play() {
    PREDICTOR.set(None);
    let entry = questions()
        .into_iter()
        .find(|entry| entry.field("id") == "control")
        .unwrap();
    let _ = direct_case(&entry, u64::MAX);
    let predict = PREDICTOR
        .take()
        .expect("the search did not supply its pre-play predictor");
    for entry in corpus() {
        legal_prediction_positions(&entry, |before, movement, staged| {
            let (evaluation, check) = predict(before, movement);
            assert_eq!(
                compare_prediction(before, movement, staged, Prediction { evaluation, check }),
                Ok(()),
                "{} {}",
                entry.field("id"),
                move_name(movement)
            );
        });
    }
}

#[test]
fn the_prediction_checker_refuses_wrong_castling_e_and_both_check_errors() {
    let mut castled = 0;
    let mut checking = 0;
    let mut quiet = 0;
    for entry in corpus() {
        let before = Position::from_fen(entry.field("fen")).unwrap();
        for (name, expected) in play_list(entry.field("moves")) {
            let movement = move_named(&before, name);
            let staged = prediction(expected);
            castled += usize::from(check_wrong_rook(&before, movement, staged, name));
            checking += usize::from(staged.check);
            quiet += usize::from(!staged.check);
            assert_eq!(
                compare_prediction(
                    &before,
                    movement,
                    staged,
                    Prediction {
                        check: !staged.check,
                        ..staged
                    }
                ),
                Err("exact check prediction differs")
            );
        }
    }
    assert!(castled > 0 && checking > 0 && quiet > 0);
}

fn check_wrong_rook(before: &Position, movement: Move, staged: Prediction, name: &str) -> bool {
    if before.piece_at(movement.from()).unwrap().kind() != PieceKind::King {
        return false;
    }
    let (original, castled) = match name {
        "e1c1" | "e8c8" => (0, 3),
        "e1g1" | "e8g8" => (7, 5),
        _ => return false,
    };
    let mut after = before.play(movement).unwrap().to_fen();
    let (board, rest) = after.split_once(' ').unwrap();
    let mut ranks: Vec<_> = board.split('/').map(expand_rank).collect();
    let rank = if before.side_to_move() == Color::White {
        7
    } else {
        0
    };
    let pieces = ranks.get_mut(rank).unwrap();
    assert_eq!(pieces.get(original), Some(&'1'));
    assert!(matches!(pieces.get(castled), Some('R' | 'r')));
    pieces.swap(original, castled);
    let board = ranks
        .iter()
        .map(|rank| compact_rank(rank))
        .collect::<Vec<_>>()
        .join("/");
    after = format!("{board} {rest}");
    let king_only = Position::from_fen(&after).unwrap();
    let evaluation = -evaluate(&king_only);
    if staged.evaluation == evaluation {
        return false;
    }
    assert_eq!(
        compare_prediction(
            before,
            movement,
            staged,
            Prediction {
                evaluation,
                ..staged
            }
        ),
        Err("exact mover-view evaluation differs")
    );
    true
}

fn expand_rank(rank: &str) -> Vec<char> {
    rank.chars()
        .flat_map(|piece| {
            piece.to_digit(10).map_or_else(
                || vec![piece],
                |count| vec!['1'; usize::try_from(count).unwrap()],
            )
        })
        .collect()
}

fn compact_rank(rank: &[char]) -> String {
    let mut output = String::new();
    let mut count = 0;
    for piece in rank.iter().copied().chain(['/']) {
        if piece == '1' {
            count += 1;
        } else {
            if count > 0 {
                output.push(char::from_digit(count, 10).unwrap());
                count = 0;
            }
            if piece != '/' {
                output.push(piece);
            }
        }
    }
    output
}

#[test]
fn a_wrong_mover_view_is_refused_by_the_prediction_checker() {
    PREDICTOR.set(None);
    observe_predictor(|position, movement| {
        let reached = position.play(movement).unwrap();
        (evaluate(&reached), reached.is_in_check())
    });
    let entry = corpus().into_iter().next().unwrap();
    let rejected = Cell::new(0);
    legal_prediction_positions(&entry, |before, movement, staged| {
        let predict = PREDICTOR.get().unwrap();
        let (evaluation, check) = predict(before, movement);
        if staged.evaluation != 0 {
            assert_eq!(
                compare_prediction(before, movement, staged, Prediction { evaluation, check }),
                Err("exact mover-view evaluation differs")
            );
            rejected.set(rejected.get() + 1);
        }
    });
    assert!(
        rejected.get() > 0,
        "mover-view control needs a nonzero evaluation"
    );
    PREDICTOR.take();
}

fn rejects_observation(change: impl FnOnce(), expected: &str) {
    let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(change))
        .expect_err("altered observation was accepted");
    let message = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .unwrap();
    assert!(
        message.contains(expected),
        "expected {expected:?}, got {message:?}"
    );
}

#[test]
fn direct_accounting_includes_the_real_plays_below_null() {
    let mut limited = 0;
    for entry in questions() {
        let id = entry.field("id");
        let (question, run) = direct_case(&entry, u64::MAX);
        check_direct_accounting(&question, &run, id);
        let null = run.trace.sites.iter().any(|site| {
            site.parent.is_some_and(|parent| {
                run.trace.sites.get(parent).unwrap().admission == site.admission
            })
        });
        if null {
            let (question, run) = direct_case(&entry, 1);
            assert_eq!(run.nodes, 1, "{id}: the first real reply is charged");
            check_direct_accounting(&question, &run, id);
            limited += 1;
        }
    }
    assert_eq!(
        limited, 6,
        "one-play limits include both colors of all three null paths"
    );
}

fn staged_question<'a>(questions: &'a [StagedCase], id: &str) -> &'a StagedCase {
    let mut selected = questions.iter().filter(|entry| entry.field("id") == id);
    let entry = selected.next().expect("missing staged question");
    assert!(selected.next().is_none(), "{id}: duplicate staged question");
    entry
}

#[test]
fn direct_accounting_refuses_bad_plays_and_admissions() {
    let rows = questions();
    for id in ["null-move-above", "null-move-above-mirrored"] {
        check_live_accounting_faults(staged_question(&rows, id), false);
    }
    for id in ["clock-99", "clock-99-mirrored"] {
        check_live_accounting_faults(staged_question(&rows, id), true);
    }
    for id in ["beta-less-12752", "beta-less-12752-mirrored"] {
        check_completed_admission_faults(staged_question(&rows, id));
    }

    // A separate fixture with an actual null transition and no second
    // admission exercises the same mutations with only one accepted play.
    let parent = null_fixture_parent(&rows);
    let entry = staged_question(&rows, "below-a-null-move");
    let question = Question::new(entry, None);
    let mut fixture =
        record_omission_fixture(&question, Some(FixtureParent::Null(&parent)), entry, None);
    assert_eq!((fixture.trace.admissions.len(), fixture.nodes), (1, 1));
    assert_eq!(fixture.record.refusals, 0);
    assert!(
        fixture.events.len() > 1,
        "the completed null fixture has later choices"
    );
    let id = "completed null fixture";
    check_accounting_faults(
        &parent,
        &mut fixture.record,
        &mut fixture.trace,
        fixture.nodes,
        id,
    );
    check_choice_faults(
        &parent,
        &fixture.record,
        &mut fixture.trace,
        fixture.nodes,
        id,
    );
}

fn check_live_accounting_faults(entry: &StagedCase, must_interrupt: bool) {
    let id = entry.field("id");
    let (question, mut run) = direct_case(entry, 1);
    assert_eq!(run.nodes, 1, "{id}: one real play");
    if must_interrupt {
        assert!(matches!(run.answer, Err(DepthError::Interrupted)), "{id}");
        assert_eq!(
            (
                run.record.asks,
                run.record.refusals,
                run.trace.admissions.len()
            ),
            (2, 1, 2),
            "{id}: one accepted and one refused request in either search"
        );
    }
    check_accounting_faults(&question, &mut run.record, &mut run.trace, run.nodes, id);
    check_choice_faults(&question, &run.record, &mut run.trace, run.nodes, id);
}

fn check_completed_admission_faults(entry: &StagedCase) {
    let id = entry.field("id");
    let (question, mut run) = direct_case(entry, 1);
    assert!(run.answer.is_ok(), "{id}: completes at one play");
    assert_eq!(
        (
            run.nodes,
            run.record.asks,
            run.record.refusals,
            run.trace.admissions.len()
        ),
        (1, 1, 0, 1),
        "{id}: the accepted request is the only request",
    );
    // The first play cuts off, so this case supplies no later choice to mislink.
    check_accounting_faults(&question, &mut run.record, &mut run.trace, run.nodes, id);
}

fn check_accounting_faults(
    question: &Question<'_>,
    record: &mut Record,
    trace: &mut Trace,
    nodes: u64,
    id: &str,
) {
    check_direct_record(question, record, trace, nodes, id);
    record.events.insert(0, observer::Event::Play(0));
    rejects_observation(
        || check_direct_record(question, record, trace, nodes, id),
        "play without an accepted ask",
    );
    record.events.remove(0);
    let played = record
        .events
        .iter()
        .position(|event| *event == observer::Event::Play(0))
        .unwrap();
    record.events.remove(played);
    rejects_observation(
        || check_direct_record(question, record, trace, nodes, id),
        "followed by its unique play",
    );
    record.events.insert(played, observer::Event::Play(0));
    rejects_observation(
        || check_direct_record(question, record, trace, nodes + 1, id),
        "one charge and draw decision per play",
    );
    let admission = trace.admissions.pop().unwrap();
    rejects_observation(
        || check_direct_record(question, record, trace, nodes, id),
        "ask without admission",
    );
    trace.admissions.push(admission);
    check_direct_record(question, record, trace, nodes, id);
    check_receiver_fault(question, record, trace, nodes, id);
}

fn check_receiver_fault(
    question: &Question<'_>,
    record: &Record,
    trace: &mut Trace,
    nodes: u64,
    id: &str,
) {
    let first = trace.admissions.first().unwrap();
    let child = trace
        .sites
        .iter()
        .position(|site| site.admission == Some(0) && site.parent == first.site)
        .expect("the first accepted play entered its child receiver");
    let received = trace.sites.get_mut(child).unwrap();
    assert_eq!(
        (
            received.admissions_before_entry,
            received.remaining,
            received.ply
        ),
        (1, 0, first.ply),
        "{id}: the real play enters its horizon receiver"
    );
    received.admissions_before_entry = trace.admissions.len() + 1;
    rejects_observation(
        || check_direct_record(question, record, trace, nodes, id),
        "receiver outside the trace",
    );
    trace.sites.get_mut(child).unwrap().admissions_before_entry = 1;
    check_direct_record(question, record, trace, nodes, id);
}

fn check_choice_faults(
    question: &Question<'_>,
    record: &Record,
    trace: &mut Trace,
    nodes: u64,
    id: &str,
) {
    let first = trace.admissions.first().unwrap();
    let choice = first.choice.expect("first request has a selection");
    // A later selection can be unplayed, accepted or refused. Its choice
    // identity is wrong for the first request in all three cases.
    let wrong = trace
        .moves
        .iter()
        .position(|selected| {
            Some(selected.site) == first.site && selected.movement != first.movement
        })
        .expect("another selected move at the same receiver");
    trace.admissions.first_mut().unwrap().choice = None;
    rejects_observation(
        || check_direct_record(question, record, trace, nodes, id),
        "missing selection",
    );
    trace.admissions.first_mut().unwrap().choice = Some(wrong);
    rejects_observation(
        || check_direct_record(question, record, trace, nodes, id),
        "selected move and charge",
    );
    trace.admissions.first_mut().unwrap().choice = Some(choice);
    check_direct_record(question, record, trace, nodes, id);
}

struct RecordedOmissions {
    record: Record,
    trace: Trace,
    events: Vec<Omission>,
    nodes: u64,
}

fn null_fixture_parent(questions: &[StagedCase]) -> Question<'static> {
    let mut parent = Question::new(staged_question(questions, "control-mirrored"), None);
    let child = Question::new(staged_question(questions, "below-a-null-move"), None);
    assert_eq!(parent.position.after_null_move(), Some(child.position));
    assert_eq!(parent.ply, child.ply);
    parent.remaining = child.remaining + 3;
    parent.window = (-child.window.1, -child.window.0);
    parent
}

#[derive(Clone, Copy)]
enum FixtureParent<'a> {
    Null(&'a Question<'static>),
    Shorter(&'a Question<'static>, Move),
}

impl<'a> FixtureParent<'a> {
    fn question(self) -> &'a Question<'static> {
        match self {
            Self::Null(question) | Self::Shorter(question, _) => question,
        }
    }
}

fn shorter_fixture_parent(entry: &StagedCase) -> (Question<'static>, Move) {
    let child = Question::new(entry, None);
    let line: Vec<_> = words(entry.field("moves-played")).collect();
    let (movement, prefix) = line.split_last().expect("staged game reaches the receiver");
    let (position, earlier) = replay_moves(entry.field("start"), prefix.iter().copied());
    let movement = move_named(&position, movement);
    assert_eq!(position.play(movement), Some(child.position));
    let parent = Question {
        position,
        earlier,
        ply: child.ply - 1,
        remaining: child.remaining + 2,
        window: (-child.window.1, -child.window.0),
        ..child
    };
    (parent, movement)
}

// Replay explicitly named choices through the test observers. The protected
// lists supply the unplayed moves and their E. No search or pruning decision
// runs here. The first play and any refusal follow the staged played list.
fn record_omission_fixture(
    question: &Question<'static>,
    parent: Option<FixtureParent<'_>>,
    entry: &StagedCase,
    refused: Option<Move>,
) -> RecordedOmissions {
    let start = parent.map_or(question, FixtureParent::question);
    let mut memory = Memory::new();
    let mut progress = SearchProgress::new(
        &start.earlier,
        &start.position,
        &mut memory.killers,
        &mut memory.history,
        &mut memory.table,
    );
    progress.selective_search = start.selective;
    let ((((), record), trace), events) = with_omissions(|| {
        receiving::observe(|| {
            observer::observe_root(&start.position, || {
                record_fixture_receivers(question, parent, entry, refused, &mut progress);
            })
        })
    });
    RecordedOmissions {
        record,
        trace,
        events,
        nodes: progress.nodes,
    }
}

fn record_fixture_receivers(
    question: &Question<'_>,
    parent: Option<FixtureParent<'_>>,
    entry: &StagedCase,
    refused: Option<Move>,
    progress: &mut SearchProgress<'_>,
) {
    let opening = parent.map(|parent| enter_fixture_site(parent.question(), progress));
    if let Some(FixtureParent::Shorter(parent, movement)) = parent {
        assert!(refused.is_none(), "the shortened fixture completes");
        fixture_choice(&parent.position, movement, 1, progress.nodes);
        let (_playing, draw) = fixture_request(parent, movement, progress, false);
        progress.earlier.push(&question.position);
        let attempt = observer::enter(
            &question.position,
            question.ply,
            question.window,
            question.remaining,
            (progress.nodes, 0),
        );
        record_fixture_site(question, entry, refused, progress);
        observer::leave(
            attempt,
            &Ok(number(entry.field("score"))),
            (progress.nodes, 0),
        );
        progress.earlier.pop();
        receiving::restored(draw, progress);
    } else if matches!(parent, Some(FixtureParent::Null(_))) {
        let earlier = std::mem::take(&mut progress.earlier);
        progress.earlier.push(&question.position);
        record_fixture_site(question, entry, refused, progress);
        progress.earlier = earlier;
    } else {
        record_fixture_site(question, entry, refused, progress);
    }
    drop(opening);
}

fn enter_fixture_site(
    question: &Question<'_>,
    progress: &SearchProgress<'_>,
) -> receiving::Receiving {
    receiving::enter(
        &question.position,
        question.ply,
        question.window,
        question.remaining,
        progress,
    )
}

fn record_fixture_site(
    question: &Question<'_>,
    entry: &StagedCase,
    refused: Option<Move>,
    progress: &mut SearchProgress<'_>,
) {
    progress.below_null_move = question.below_null;
    let _site = enter_fixture_site(question, progress);
    record_fixture_choices(question, entry, refused, progress);
}

fn record_fixture_choices(
    question: &Question<'_>,
    entry: &StagedCase,
    refused: Option<Move>,
    progress: &mut SearchProgress<'_>,
) {
    let position = &question.position;
    let mut played = play_list(entry.field("played"));
    let first = move_named(position, played.next().unwrap().0);
    fixture_choice(position, first, 1, progress.nodes);
    fixture_first_reply(question, first, progress);
    let mut place = 1;
    for (movement, evaluation) in play_list(entry.field("unplayed")) {
        place += 1;
        let movement = move_named(position, movement);
        fixture_choice(position, movement, place, progress.nodes);
        fixture_omission(question, movement, number(evaluation), progress);
    }
    if let Some(movement) = refused {
        assert_eq!(move_named(position, played.next().unwrap().0), movement);
        fixture_choice(position, movement, place + 1, progress.nodes);
        drop(fixture_request(question, movement, progress, true));
    }
}

fn fixture_choice(position: &Position, movement: Move, place: usize, charged: u64) {
    let legal_place = position
        .legal_moves()
        .into_iter()
        .position(|legal| legal == movement)
        .unwrap()
        + 1;
    receiving::chosen((place, legal_place), movement, MovePriority::Quiet, charged);
}

fn fixture_first_reply(question: &Question<'_>, movement: Move, progress: &mut SearchProgress<'_>) {
    let (_playing, draw) = fixture_request(question, movement, progress, false);
    let reached = question.position.play(movement).unwrap();
    let ply = question.ply + 1;
    let bounds = (-question.window.1, -question.window.0);
    progress.earlier.push(&reached);
    let attempt = observer::enter(&reached, ply, bounds, 0, (progress.nodes, 0));
    {
        let _received = receiving::enter(&reached, ply, bounds, 0, progress);
    }
    observer::leave(attempt, &Ok(evaluate(&reached)), (progress.nodes, 0));
    progress.earlier.pop();
    receiving::restored(draw, progress);
}

fn fixture_request(
    question: &Question<'_>,
    movement: Move,
    progress: &mut SearchProgress<'_>,
    refused: bool,
) -> (receiving::Playing, Option<usize>) {
    let ply = question.ply + 1;
    let playing = receiving::admission(&question.position, movement, ply, progress.nodes);
    observer::before_ask(progress.nodes);
    observer::asked(refused);
    let draw = if refused {
        None
    } else {
        let reached = question.position.play(movement).unwrap();
        progress.nodes += 1;
        observer::played(&question.position, movement, &reached);
        observer::counted(progress.nodes);
        receiving::draw(&reached, ply, progress)
    };
    (playing, draw)
}

fn fixture_omission(
    question: &Question<'_>,
    movement: Move,
    evaluation: i32,
    progress: &mut SearchProgress<'_>,
) {
    let length =
        u8::from(question.position.piece_at(movement.from()).unwrap().kind() != PieceKind::Pawn);
    observe_omission(Omission {
        position: question.position,
        movement,
        ply: question.ply,
        evaluation,
        plies_before_reset: length,
        charged: progress.nodes,
    });
    let value = progress.scored(
        SearchValue {
            score: -evaluation,
            plies_before_reset: length,
        },
        ScoreOrigin::Evaluation,
    );
    receiving::returned(movement, value, progress, &[]);
}

#[test]
fn an_omission_observation_keeps_its_full_identity() {
    let rows = questions();
    let parent = null_fixture_parent(&rows);
    let (prior, incoming) = shorter_fixture_parent(staged_question(&rows, "second-occurrence"));
    for (id, enclosing, interrupted) in [
        ("control", None, false),
        ("control-mirrored", None, false),
        (
            "below-a-null-move",
            Some(FixtureParent::Null(&parent)),
            false,
        ),
        (
            "second-occurrence",
            Some(FixtureParent::Shorter(&prior, incoming)),
            false,
        ),
        ("clock-99-mirrored", None, true),
    ] {
        let entry = staged_question(&rows, id);
        let question = Question::new(entry, None);
        let refusal = interrupted.then(|| {
            let (_, stopped) = direct_case(entry, 1);
            assert!(
                matches!(stopped.answer, Err(DepthError::Interrupted)),
                "{id}"
            );
            check_direct_accounting(&question, &stopped, id);
            move_named(
                &question.position,
                play_list(entry.field("played")).nth(1).unwrap().0,
            )
        });
        let mut fixture = record_omission_fixture(&question, enclosing, entry, refusal);
        let start = enclosing.map_or(&question, FixtureParent::question);
        check_direct_record(start, &fixture.record, &fixture.trace, fixture.nodes, id);
        assert_eq!(fixture.record.refusals, usize::from(interrupted), "{id}");
        if let Some(movement) = refusal {
            let last = fixture.trace.admissions.last().unwrap();
            assert_eq!(
                (last.movement, last.charged),
                (movement, fixture.nodes),
                "{id}"
            );
            assert_eq!(
                fixture.trace.draws.len(),
                1,
                "{id}: refusal makes no draw observation"
            );
        }
        check_omission_fixture(&mut fixture, usize::from(enclosing.is_some()), id);
    }
}

fn check_omission_fixture(fixture: &mut RecordedOmissions, site: usize, id: &str) {
    let events = &fixture.events;
    let trace = &mut fixture.trace;
    let expected: Vec<_> = events.iter().map(|event| (site, *event)).collect();
    assert!(
        events.len() >= 2,
        "{id}: two distinct choices for an order fault"
    );
    assert_eq!(check_omissions(trace, events, id), expected);
    for (index, observation) in events.iter().enumerate() {
        check_omission_fields(trace, events, index, *observation, id);
    }
    check_omission_sequence_faults(trace, events, id);

    let observation = events.first().unwrap();
    trace.admissions.push(receiving::Admission {
        parent_play: trace.sites.get(site).unwrap().admission,
        attempt: trace.sites.get(site).unwrap().attempt,
        choice: None,
        site: Some(site),
        from: observation.position,
        movement: observation.movement,
        ply: observation.ply + 1,
        charged: observation.charged,
    });
    rejects_observation(
        || {
            check_omissions(trace, events, id);
        },
        "unplayed choice had an admission",
    );
    trace.admissions.pop().unwrap();
    assert_eq!(check_omissions(trace, events, id), expected);
}

fn check_omission_fields(
    trace: &Trace,
    events: &[Omission],
    index: usize,
    observation: Omission,
    id: &str,
) {
    let different_clock = observation
        .position
        .to_fen()
        .split_whitespace()
        .enumerate()
        .map(|(index, word)| if index == 4 { "83" } else { word })
        .collect::<Vec<_>>()
        .join(" ");
    let other_move = observation
        .position
        .legal_moves()
        .into_iter()
        .find(|movement| *movement != observation.movement)
        .unwrap();
    let mut events = events.to_vec();
    for (altered, assertion) in [
        (
            Omission {
                position: Position::starting(),
                ..observation
            },
            ": position: enclosing position",
        ),
        (
            Omission {
                position: Position::from_fen(&different_clock).unwrap(),
                ..observation
            },
            ": position: enclosing position",
        ),
        (
            Omission {
                movement: other_move,
                ..observation
            },
            "selected move",
        ),
        (
            Omission {
                ply: observation.ply + 1,
                ..observation
            },
            ": ply",
        ),
        (
            Omission {
                evaluation: observation.evaluation + 1,
                ..observation
            },
            "evaluation after play",
        ),
        (
            Omission {
                plies_before_reset: observation.plies_before_reset ^ 1,
                ..observation
            },
            "D200 length",
        ),
        (
            Omission {
                charged: observation.charged + 1,
                ..observation
            },
            "charge at selection",
        ),
    ] {
        *events.get_mut(index).unwrap() = altered;
        rejects_observation(
            || {
                check_omissions(trace, &events, id);
            },
            assertion,
        );
    }
}

fn check_omission_sequence_faults(trace: &Trace, events: &[Omission], id: &str) {
    let mut altered = events.to_vec();
    altered.swap(0, 1);
    rejects_observation(
        || {
            check_omissions(trace, &altered, id);
        },
        "selected move",
    );
    let missing = events.split_last().unwrap().1;
    rejects_observation(
        || {
            check_omissions(trace, missing, id);
        },
        "one omission per unadmitted selection",
    );
    let mut extra = events.to_vec();
    extra.push(*events.first().unwrap());
    rejects_observation(
        || {
            check_omissions(trace, &extra, id);
        },
        "one omission per unadmitted selection",
    );
}

#[test]
fn live_completions_and_refusals_take_separate_paths() {
    let entry = questions().into_iter().next().unwrap();
    let (_, complete) = direct_case(&entry, u64::MAX);
    let (_, limited) = direct_case(&entry, 0);
    let stops = staged_stops();
    for (case, stop) in stops {
        let id = case.field("id");
        match stop {
            StagedStop::Finished => {
                stop.check_kind(&complete, id);
                rejects_observation(
                    || stop.check_kind(&limited, id),
                    "completed stop has no refusal",
                );
            }
            StagedStop::Refused(_) => {
                stop.check_kind(&limited, id);
                rejects_observation(
                    || stop.check_kind(&complete, id),
                    "actual stop has one refusal",
                );
            }
        }
    }
}

#[test]
fn asked_again_and_its_mirror_accept_a_value_return_without_a_play() {
    let rows = questions();
    for (id, first) in [
        ("asked-again", "control"),
        ("asked-again-mirrored", "control-mirrored"),
    ] {
        let later = staged_question(&rows, id);
        let first = staged_question(&rows, first);
        let question = Question::new(first, None);
        assert_eq!(
            first.field("fen"),
            later.field("fen"),
            "{id}: same preparatory position"
        );
        assert_eq!(
            first.field("score"),
            later.field("score"),
            "{id}: score reused"
        );
        let mut memory = Memory::new();
        let real = ask(&question, &mut memory, &[], u64::MAX);
        check_parent_result(&real, &question, &memory, id);
        check_direct_accounting(&question, &real, id);
        let real_first = first_choice_return(&question, first, real, id);
        check_asked_again_fixture(&question, first, later, real_first);
    }
}

fn first_choice_return(
    question: &Question<'_>,
    first: &StagedCase,
    real: Run,
    id: &str,
) -> ReturnedMove {
    let chosen = move_named(
        &question.position,
        play_list(first.field("played")).next().unwrap().0,
    );
    let admission = real.trace.admissions.first().unwrap();
    assert_eq!(
        (admission.site, admission.movement),
        (Some(0), chosen),
        "{id}: actual first play"
    );
    let mut answers = real
        .trace
        .returned
        .into_iter()
        .filter(|returned| returned.site == 0 && returned.movement == chosen);
    let reply = answers.next().expect("actual first play yields a value");
    assert!(answers.next().is_none(), "{id}: unique first value");
    reply
}

fn check_asked_again_fixture(
    question: &Question<'static>,
    first: &StagedCase,
    later: &StagedCase,
    played_return: ReturnedMove,
) {
    let id = later.field("id");
    let fixture = record_omission_fixture(question, None, first, None);
    check_direct_record(question, &fixture.record, &fixture.trace, fixture.nodes, id);
    assert_eq!(
        check_omissions(&fixture.trace, &fixture.events, id).len(),
        fixture.events.len()
    );

    // Exercise the parent-result checker with the frozen answer and real
    // table offer. Only the first return comes from the live search. These
    // observations never replace the live warm-up or reuse assertions.
    let score = number(later.field("score"));
    let value = SearchValue {
        score,
        plies_before_reset: number(first.field("length")),
    };
    assert_ne!(
        -played_return.score, score,
        "{id}: the real play alone is insufficient"
    );
    let mut stored = Memory::new();
    let ((), offer) = observer::observe_root(&question.position, || {
        stored.table.remember_value(
            question.position.position_hash(),
            None,
            (question.ply, u8::try_from(question.remaining).unwrap()),
            question.position.halfmove_clock(),
            (value, question.window),
            false,
        );
    });
    let mut record = fixture.record;
    record.table = offer.table;
    let mut trace = fixture.trace;
    trace.question_writes.push(None);
    let unplayed = std::mem::replace(&mut trace.returned, vec![played_return]);
    let mut fixture = Run {
        answer: Ok(value),
        origin: ScoreOrigin::Evaluation,
        variation: previous(&question.position, first.field("variation")),
        nodes: fixture.nodes,
        record,
        trace,
        omissions: Vec::new(),
    };
    rejects_observation(
        || check_parent_result(&fixture, question, &stored, id),
        "parent result from the completed replies",
    );
    fixture.trace.returned.extend(unplayed);
    check_parent_result(&fixture, question, &stored, id);
}

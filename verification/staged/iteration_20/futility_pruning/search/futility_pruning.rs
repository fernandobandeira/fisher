//! Verify the staged questions and predictions at the point where search uses them.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

use rules::PieceKind;

use super::*;
use crate::tests::observer::check_charges;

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

fn omissions<T>(run: impl FnOnce() -> T) -> (T, Vec<Omission>) {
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

fn direct_case(entry: &StagedCase, limit: u64) -> (Question<'static>, Run, Vec<Omission>) {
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
    let (run, events) = omissions(|| ask(&position, &mut memory, &previous, limit));
    (position, run, events)
}

fn check_direct_plays(entry: &StagedCase, question: &Question<'_>, run: &Run, events: &[Omission]) {
    let id = entry.field("id");
    let admissions: BTreeMap<_, _> = run
        .trace
        .admissions
        .iter()
        .filter(|entry| entry.site == Some(0) && entry.ply == question.ply + 1)
        .map(|entry| (entry.charged, entry))
        .collect();
    let observed: Vec<_> = admissions
        .values()
        .map(|entry| {
            assert_eq!(entry.from, question.position, "{id}: admission position");
            move_name(entry.movement)
        })
        .collect();
    let expected: Vec<_> = play_list(entry.field("played"))
        .map(|(movement, _)| movement)
        .collect();
    assert_eq!(observed, expected, "{id}: admitted moves in order");
    let (omitted, expected_events) = expected_omissions(question, run, &observed, id);
    let expected: Vec<_> = play_list(entry.field("unplayed"))
        .map(|(movement, evaluation)| (movement.to_owned(), number::<i32>(evaluation)))
        .collect();
    assert_eq!(
        omitted, expected,
        "{id}: omitted moves and exact evaluations in order"
    );
    let seen_here: Vec<_> = events
        .iter()
        .copied()
        .filter(|event| event.position == question.position && event.ply == question.ply)
        .collect();
    assert_eq!(
        seen_here, expected_events,
        "{id}: values and lengths used by the search"
    );
    assert_eq!(
        events.len() - seen_here.len(),
        number(entry.field("unplayed-below")),
        "{id}: omissions below the question"
    );
    check_question_trace(question, run, id);
    check_charges(
        &run.record,
        run.nodes,
        u64::try_from(run.record.asks).unwrap(),
    )
    .unwrap();
}

fn expected_omissions(
    question: &Question<'_>,
    run: &Run,
    admitted: &[String],
    id: &str,
) -> (Vec<(String, i32)>, Vec<Omission>) {
    let ordered: Vec<_> = run
        .trace
        .moves
        .iter()
        .filter(|entry| entry.site == 0)
        .collect();
    let mut omitted = Vec::new();
    let mut expected_events = Vec::new();
    for entry in ordered {
        let movement = move_name(entry.movement);
        if !admitted.contains(&movement) {
            assert!(
                !run.record
                    .plays
                    .iter()
                    .any(|play| play.from == Reached::Root && play.movement == entry.movement),
                "{id}: omitted move was played"
            );
            assert!(
                !run.trace
                    .credits
                    .iter()
                    .any(|credit| credit.site == 0 && credit.movement == entry.movement),
                "{id}: omitted move received credit"
            );
            let after = question.position.play(entry.movement).unwrap();
            let evaluation = -evaluate(&after);
            omitted.push((movement, evaluation));
            expected_events.push(Omission {
                position: question.position,
                movement: entry.movement,
                ply: question.ply,
                evaluation,
                plies_before_reset: u8::from(after.halfmove_clock() != 0),
                charged: entry.charged,
            });
        }
    }
    (omitted, expected_events)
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
        let (question, run, events) = direct_case(&entry, u64::MAX);
        check_direct_plays(&entry, &question, &run, &events);
        check_direct_answer(&entry, &question, &run);
        let (_, at_limit, events) = direct_case(&entry, nodes);
        check_direct_plays(&entry, &question, &at_limit, &events);
        check_direct_answer(&entry, &question, &at_limit);
        if let Some(limit) = nodes.checked_sub(1) {
            let (_, stopped, _) = direct_case(&entry, limit);
            assert!(
                matches!(stopped.answer, Err(DepthError::Interrupted)),
                "{id}: one play fewer"
            );
            assert_eq!(stopped.nodes, limit, "{id}: refused without charging");
            assert_eq!(stopped.record.refusals, 1, "{id}: one refused request");
            check_question_trace(&question, &stopped, id);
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
    let (question, run, events) = direct_case(&entry, u64::MAX);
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
    check_direct_plays(&entry, &question, &run, &events);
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

#[test]
fn an_omission_observation_keeps_its_full_identity() {
    let question = questions().into_iter().next().unwrap();
    let position = Position::from_fen(question.field("fen")).unwrap();
    let (name, value) = play_list(question.field("unplayed")).next().unwrap();
    let movement = move_named(&position, name);
    let observation = Omission {
        position,
        movement,
        ply: number(question.field("ply")),
        evaluation: number(value),
        plies_before_reset: u8::from(position.play(movement).unwrap().halfmove_clock() != 0),
        charged: number(question.field("nodes")),
    };
    let ((), events) = omissions(|| observe_omission(observation));
    assert_eq!(events, [observation]);
}

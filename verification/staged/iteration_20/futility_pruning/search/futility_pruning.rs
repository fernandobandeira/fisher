//! Verify the staged questions and predictions at the point where search uses them.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};

use rules::PieceKind;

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
    let record = &run.record;
    let trace = &run.trace;
    check_event_charges(record, id);
    check_question_trace(question, run, id);
    check_accounting(
        record,
        trace,
        run.nodes,
        u64::try_from(record.asks).unwrap(),
    );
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

#[test]
fn direct_accounting_refuses_bad_plays_and_admissions() {
    let entry = questions()
        .into_iter()
        .find(|candidate| candidate.field("id") == "null-move-above")
        .unwrap();
    let (question, mut run) = direct_case(&entry, 1);
    let id = entry.field("id");
    check_direct_accounting(&question, &run, id);
    run.record.events.insert(0, observer::Event::Play(0));
    rejects_observation(
        || check_direct_accounting(&question, &run, id),
        "play without an accepted ask",
    );
    run.record.events.remove(0);
    let played = run
        .record
        .events
        .iter()
        .position(|event| *event == observer::Event::Play(0))
        .unwrap();
    run.record.events.remove(played);
    rejects_observation(
        || check_direct_accounting(&question, &run, id),
        "followed by its unique play",
    );
    run.record.events.insert(played, observer::Event::Play(0));
    run.nodes += 1;
    rejects_observation(
        || check_direct_accounting(&question, &run, id),
        "one charge and draw decision per play",
    );
    run.nodes -= 1;
    let admission = run.trace.admissions.pop().unwrap();
    rejects_observation(
        || check_direct_accounting(&question, &run, id),
        "ask without admission",
    );
    run.trace.admissions.push(admission);
    let choice = run
        .trace
        .admissions
        .first_mut()
        .unwrap()
        .choice
        .take()
        .unwrap();
    rejects_observation(
        || check_direct_accounting(&question, &run, id),
        "missing selection",
    );
    run.trace.admissions.first_mut().unwrap().choice = run.trace.admissions.get(1).unwrap().choice;
    rejects_observation(
        || check_direct_accounting(&question, &run, id),
        "selected move",
    );
    run.trace.admissions.first_mut().unwrap().choice = Some(choice);
    check_direct_accounting(&question, &run, id);
}

fn projected_selection(run: &Run, entry: &StagedCase, is_control: bool) -> (usize, usize) {
    run.trace
        .admissions
        .iter()
        .enumerate()
        .find_map(|(index, request)| {
            let choice = request.choice?;
            let ordered = run.trace.moves.get(choice).unwrap();
            let site = run.trace.sites.get(ordered.site).unwrap();
            let child = request.from.play(request.movement).unwrap();
            (ordered.place > 1
                && site.remaining == 1
                && !child.is_in_check()
                && is_control != site.parent.is_some()
                && (!is_control
                    || Some(move_name(ordered.movement).as_str())
                        == play_list(entry.field("unplayed"))
                            .next()
                            .map(|(name, _)| name)))
            .then_some((index, choice))
        })
        .expect("a real later selection at the intended depth")
}

#[test]
fn an_omission_observation_keeps_its_full_identity() {
    let rows = questions();
    for (id, limit) in [
        ("control", u64::MAX),
        ("control-mirrored", 4),
        ("null-move-above", u64::MAX),
        ("shorter-attempt-mirrored", u64::MAX),
    ] {
        let entry = rows
            .iter()
            .find(|candidate| candidate.field("id") == id)
            .unwrap();
        let (question, run) = direct_case(entry, limit);
        assert_eq!(
            matches!(run.answer, Err(DepthError::Interrupted)),
            limit != u64::MAX
        );
        check_direct_accounting(&question, &run, id);
        let is_control = id.starts_with("control");
        let moved = projected_selection(&run, entry, is_control);
        // Project one retained choice onto an unplayed return. Keep its real
        // selection and site. Its independently recorded receipt supplies the
        // control's child, and the live charge was sampled before the ask.
        let (index, choice) = moved;
        let mut trace = run.trace;
        let request = trace.admissions.remove(index);
        let reached = trace.draws.remove(index);
        let ordered = trace.moves.get(choice).unwrap();
        let observation = Omission {
            position: request.from,
            movement: request.movement,
            ply: request.ply - 1,
            evaluation: -evaluate(&reached.position),
            plies_before_reset: u8::from(reached.position.halfmove_clock() != 0),
            charged: run
                .record
                .nodes_before_ask
                .get(index)
                .copied()
                .flatten()
                .unwrap(),
        };
        if is_control {
            assert_eq!(
                observation.evaluation,
                number(play_list(entry.field("unplayed")).next().unwrap().1)
            );
        }
        trace
            .credits
            .retain(|credit| credit.site != ordered.site || credit.movement != request.movement);
        trace
            .returned
            .retain(|event| event.site != ordered.site || event.movement != request.movement);
        trace.returned.push(ReturnedMove {
            site: ordered.site,
            movement: request.movement,
            score: -observation.evaluation,
            length: observation.plies_before_reset,
            origin: ScoreOrigin::Evaluation,
            variation: vec![],
            charged: observation.charged,
            credit: None,
        });
        let ((), events) = with_omissions(|| observe_omission(observation));
        assert_eq!(
            check_omissions(&trace, &events, id),
            [(ordered.site, observation)]
        );
        check_omission_faults(&trace, observation, id);
        let mut unlinked = request;
        unlinked.choice = None;
        trace.admissions.insert(index, unlinked);
        rejects_observation(
            || {
                check_omissions(&trace, &events, id);
            },
            "unplayed choice had an admission",
        );
        trace.admissions.remove(index);
        assert_eq!(
            check_omissions(&trace, &events, id),
            [(ordered.site, observation)]
        );
    }
}

fn check_omission_faults(trace: &Trace, observation: Omission, id: &str) {
    let different_clock = observation
        .position
        .to_fen()
        .split_whitespace()
        .enumerate()
        .map(|(index, word)| if index == 4 { "83" } else { word })
        .collect::<Vec<_>>()
        .join(" ");
    for (altered, assertion) in [
        (
            Omission {
                position: Position::starting(),
                ..observation
            },
            "position",
        ),
        (
            Omission {
                position: Position::from_fen(&different_clock).unwrap(),
                ..observation
            },
            "position",
        ),
        (
            Omission {
                movement: Position::starting()
                    .legal_moves()
                    .into_iter()
                    .next()
                    .unwrap(),
                ..observation
            },
            "selected move",
        ),
        (
            Omission {
                ply: observation.ply + 1,
                ..observation
            },
            "ply",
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
        rejects_observation(
            || {
                check_omissions(trace, &[altered], id);
            },
            assertion,
        );
    }
    rejects_observation(
        || {
            check_omissions(trace, &[], id);
        },
        "one omission per unadmitted selection",
    );
    rejects_observation(
        || {
            check_omissions(trace, &[observation; 2], id);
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
        let entry = rows
            .iter()
            .find(|candidate| candidate.field("id") == id)
            .unwrap();
        let first = rows
            .iter()
            .find(|candidate| candidate.field("id") == first)
            .unwrap();
        let question = Question::new(entry, None);
        let mut memory = Memory::new();
        let run = ask(&question, &mut memory, &[], u64::MAX);
        check_parent_result(&run, &question, &memory, id);
        // Project the preparatory ask to the #414 answer and its upper-bound
        // table write. Keep the real first return, then supply the frozen
        // unplayed values explicitly as separate returns, with no child line.
        assert_eq!(
            first.field("fen"),
            entry.field("fen"),
            "{id}: same preparatory position"
        );
        assert_eq!(
            first.field("score"),
            entry.field("score"),
            "{id}: score reused"
        );
        let mut run = run;
        let kept = number::<usize>(first.field("nodes"));
        let answers = play_list(first.field("unplayed")).collect::<Vec<_>>();
        assert_eq!(
            run.trace.returned.len(),
            kept + answers.len(),
            "{id}: full retained choices"
        );
        let returns = run.trace.returned.split_off(kept);
        let score = number(entry.field("score"));
        let value = SearchValue {
            score,
            plies_before_reset: number(first.field("length")),
        };
        run.answer = Ok(value);
        run.origin = ScoreOrigin::Evaluation;
        run.variation = previous(&question.position, first.field("variation"));
        let mut stored = Memory::new();
        let ((), record) = observer::observe_root(&question.position, || {
            stored.table.remember_value(
                question.position.position_hash(),
                None,
                (question.ply, u8::try_from(question.remaining).unwrap()),
                question.position.halfmove_clock(),
                (value, question.window),
                false,
            );
        });
        run.record.table = record.table;
        rejects_observation(
            || check_parent_result(&run, &question, &stored, id),
            "parent result from the completed replies",
        );
        let returned_score = run.trace.returned.first().unwrap();
        assert_ne!(
            -returned_score.score, score,
            "{id}: cannot reach the answer from the real play alone"
        );
        for (mut returned, (name, evaluation)) in returns.into_iter().zip(answers) {
            assert_eq!(
                move_name(returned.movement),
                name,
                "{id}: live choice order"
            );
            returned.score = -number::<i32>(evaluation);
            returned.charged = u64::try_from(kept).unwrap();
            returned.variation.clear();
            returned.origin = ScoreOrigin::Evaluation;
            returned.credit = None;
            run.trace.returned.push(returned);
        }
        check_parent_result(&run, &question, &stored, id);
    }
}

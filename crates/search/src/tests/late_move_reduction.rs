#![cfg(test)]
//! Questions and receiving search traces staged by fisher-d4k.3.1.

#[path = "futility_pruning.rs"]
pub(crate) mod futility_pruning;

use std::{collections::BTreeMap, num::NonZeroU8};

use rules::{Color, Move, Position, Promotion, Square};
use tablebase::Tablebase;

use crate::tests::{
    observer::{self, Outcome, Reached, Record, TableAccess, TableBound, TableOffer, TableSlot},
    predecessor_history::{matches_staged_position, move_named, replay_moves},
    predicate::cases,
};
use crate::{
    Bound, DepthError, History, KillerMoves, MoveKey, MoveOrderMemory, ScoreOrigin, SearchProgress,
    SearchValue, TablebaseProbing, TranspositionTable, evaluate, minimax_variations_with_tablebase,
    search_position, syzygy,
};

use super::late_move_reduction_receiving::{
    self as receiving, Credit, OrderedMove, ReturnedMove, Trace,
};

macro_rules! corpus {
    ($file:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/iteration-19/",
            $file,
            ".tsv"
        ))
    };
}

const FUTILITY_REFUSALS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-20/futility-pruning/refusals.tsv"
));

type StagedCase = BTreeMap<&'static str, &'static str>;

trait StagedField {
    fn field(&self, name: &str) -> &'static str;
}

impl StagedField for StagedCase {
    fn field(&self, name: &str) -> &'static str {
        self.get(name).copied().expect("missing staged field")
    }
}

struct Question<'a> {
    position: Position,
    earlier: Vec<Position>,
    ply: u8,
    remaining: usize,
    window: (i32, i32),
    selective: bool,
    below_null: bool,
    tables: Option<&'a Tablebase>,
}

impl<'a> Question<'a> {
    fn new(case: &StagedCase, tables: Option<&'a Tablebase>) -> Self {
        let words = match case.get("previous-move") {
            Some(word) => words(word),
            None => words(case["moves-played"]),
        };
        let (position, earlier) = replay_moves(case["start"], words);
        assert!(
            matches_staged_position(&position, case.field("fen")),
            "{case:?}"
        );
        Self {
            position,
            earlier,
            ply: number(case["ply"]),
            remaining: number(case["remaining"]),
            window: (number(case["alpha"]), number(case["beta"])),
            selective: case.get("selective-search") != Some(&"off"),
            below_null: case.get("below-a-null-move") == Some(&"yes"),
            tables,
        }
    }
}

struct Memory {
    table: TranspositionTable,
    killers: [KillerMoves; 256],
    history: History,
}

impl Memory {
    fn new() -> Self {
        Self {
            table: TranspositionTable::with_entries(4096),
            killers: [KillerMoves::default(); 256],
            history: History::default(),
        }
    }

    fn slot(&self, position: &Position) -> Option<TableSlot> {
        self.table
            .observed_image()
            .entries
            .into_values()
            .find(|slot| slot.hash == position.position_hash())
    }

    fn at_question(&self, question: &Question<'_>) -> QuestionMemory {
        QuestionMemory {
            entry: self.slot(&question.position),
            killers: self
                .killers
                .get(usize::from(question.ply))
                .unwrap()
                .observed_slots(),
        }
    }

    fn seed(&mut self, question: &Question<'_>, case: &StagedCase) {
        for seed in case["table-entries"]
            .split("; ")
            .filter(|&seed| seed != "-")
        {
            let (line, seed) = seed.split_once(" remaining ").unwrap();
            let position = if line == "the question" {
                question.position
            } else {
                replay_moves(
                    &question.position.to_fen(),
                    words(line.strip_prefix("after ").unwrap()),
                )
                .0
            };
            let fields: Vec<_> = seed.split_ascii_whitespace().collect();
            let [
                depth,
                movement,
                bound,
                score,
                "clock",
                clock,
                "length",
                length,
            ] = fields[..]
            else {
                unreachable!("unrecognized staged entry: {seed}");
            };
            let score: i32 = number(score);
            let window = match bound {
                "upper" => (score, score + 1),
                "lower" => (score - 1, score),
                "exact" => (score - 1, score + 1),
                _ => unreachable!("unrecognized staged bound: {seed}"),
            };
            self.table.remember_value(
                position.position_hash(),
                optional_move(&position, movement)
                    .as_ref()
                    .map(MoveKey::from),
                (0, number(depth)),
                number(clock),
                (
                    SearchValue {
                        score,
                        plies_before_reset: number(length),
                    },
                    window,
                ),
                false,
            );
        }
        let killers: Vec<_> = words(case["killer-moves"]).collect();
        for name in killers.into_iter().rev() {
            self.killers
                .get_mut(usize::from(question.ply))
                .unwrap()
                .remember(move_named(&question.position, name));
        }
        for (name, value) in history_fields(case["history"]) {
            let from = Square::parse(&name[..2]).unwrap();
            let to = Square::parse(&name[2..4]).unwrap();
            let side = question.position.piece_at(from).unwrap().color();
            self.history.seed_iteration_19(side, from, to, value);
        }
    }
}

struct Run {
    answer: Result<SearchValue, DepthError>,
    origin: ScoreOrigin,
    variation: Vec<Move>,
    nodes: u64,
    record: Record,
    trace: Trace,
    omissions: Vec<(usize, futility_pruning::Omission)>,
}

fn ask(question: &Question<'_>, memory: &mut Memory, previous: &[Move], limit: u64) -> Run {
    let position = &question.position;
    let mut progress = SearchProgress::new(
        &question.earlier,
        position,
        &mut memory.killers,
        &mut memory.history,
        &mut memory.table,
    );
    progress.selective_search = question.selective;
    progress.below_null_move = question.below_null;
    progress.tablebase = question
        .tables
        .map(|tables| syzygy::Probing::new(tables, TablebaseProbing::default()));
    let path = progress.earlier.hashes();
    let mut variations = vec![Vec::new(); question.remaining];
    let mut admitted = 0;
    let (((answer, record), trace), omissions) = futility_pruning::with_omissions(|| {
        receiving::observe(|| {
            observer::observe_root(position, || {
                let mut refuse = observer::asking(|| {
                    admitted += 1;
                    admitted > limit
                });
                search_position(
                    position,
                    question.ply,
                    question.window,
                    &mut progress,
                    &mut variations,
                    previous,
                    &mut || {
                        if refuse() {
                            Err(DepthError::Interrupted)
                        } else {
                            Ok(())
                        }
                    },
                )
            })
        })
    });
    let omissions = futility_pruning::check_omissions(&trace, &omissions, &position.to_fen());
    assert_eq!(
        progress.earlier.hashes(),
        path,
        "earlier positions leaked at {}",
        position.to_fen()
    );
    assert_eq!(progress.below_null_move, question.below_null);
    check_accounting(&record, &trace, progress.nodes, admitted);
    let deepest_play = trace.draws.iter().map(|draw| draw.ply).max().unwrap_or(0);
    assert_eq!(
        progress.selective_depth,
        deepest_play,
        "selective depth follows actual plays at {}",
        position.to_fen()
    );
    let received = trace.sites.first().unwrap();
    assert_eq!(
        (
            received.position,
            received.ply,
            received.remaining,
            received.bounds,
            received.selective,
            received.below_null
        ),
        (
            *position,
            question.ply,
            question.remaining,
            question.window,
            question.selective,
            question.below_null
        ),
        "the direct question at the receiver",
    );
    let variation = variations
        .into_iter()
        .next()
        .unwrap_or(progress.horizon_variation);
    Run {
        answer,
        origin: progress.score_origin,
        variation,
        nodes: progress.nodes,
        record,
        trace,
        omissions,
    }
}

fn check_retained_table(table: &TranspositionTable, trace: &Trace) {
    let before = trace
        .table_at_failure
        .as_ref()
        .expect("missing table at failure");
    let after = table.observed_image();
    assert_eq!(
        (after.capacity, after.generation, after.entries.len()),
        (before.capacity, before.generation, before.entries.len()),
        "table at failure changed during unwind"
    );
    assert_eq!(
        after.entries, before.entries,
        "table at failure changed during unwind"
    );
}

fn words(value: &str) -> impl Iterator<Item = &str> {
    value.split_ascii_whitespace().filter(|&word| word != "-")
}

fn number<N: std::str::FromStr>(s: &str) -> N {
    s.parse()
        .unwrap_or_else(|_| unreachable!("expected a number: {s}"))
}

fn move_name(movement: Move) -> String {
    coordinates(movement.from(), movement.to(), movement.promotion())
}

fn coordinates(from: Square, to: Square, promotion: Option<Promotion>) -> String {
    let promotion = match promotion {
        None => "",
        Some(Promotion::Queen) => "q",
        Some(Promotion::Rook) => "r",
        Some(Promotion::Bishop) => "b",
        Some(Promotion::Knight) => "n",
    };
    format!("{from}{to}{promotion}")
}

fn optional_move(position: &Position, word: &str) -> Option<Move> {
    (word != "-").then(|| move_named(position, word))
}

fn previous(position: &Position, value: &str) -> Vec<Move> {
    let mut position = *position;
    words(value)
        .map(|word| {
            let movement = move_named(&position, word);
            position = position.play(movement).unwrap();
            movement
        })
        .collect()
}

fn history_fields(value: &str) -> BTreeMap<&str, i32> {
    value
        .split(", ")
        .filter(|name| !matches!(*name, "-" | "none"))
        .map(|field| {
            let (name, value) = field.split_once(' ').unwrap();
            (name, number(value))
        })
        .collect()
}

fn history_value(history: &History, color: Color, name: &str) -> Option<i32> {
    let from = Square::parse(&name[..2]).unwrap();
    let to = Square::parse(&name[2..4]).unwrap();
    history
        .destinations(color, from)
        .iter()
        .find_map(|&(square, value)| (square == to).then_some(value))
}

fn other_color(color: Color) -> Color {
    match color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    }
}

fn arrange(question: &mut Question<'_>, case: &StagedCase) -> Memory {
    let mut memory = Memory::new();
    for earlier in case["asked-first"]
        .split(", ")
        .filter(|&field| field != "-")
    {
        let (remaining, beta) = earlier
            .strip_prefix("R ")
            .unwrap()
            .split_once(" beta ")
            .unwrap();
        let saved = (question.remaining, question.window);
        question.remaining = number(remaining);
        let beta = number::<i32>(beta);
        question.window = (beta - 1, beta);
        let run = ask(question, &mut memory, &[], u64::MAX);
        assert!(run.answer.is_ok(), "{case:?}");
        check_parent_result(&run, question, &memory, case.field("id"));
        check_question_trace(question, &run, case.field("id"));
        (question.remaining, question.window) = saved;
    }
    memory.seed(question, case);
    memory
}

fn relation(score: i32, beta: i32) -> &'static str {
    use std::cmp::Ordering::{Equal, Greater, Less};
    match score.cmp(&beta) {
        Less => "below",
        Equal => "equal",
        Greater => "above",
    }
}

fn check_answer(score: i32, bounds: (i32, i32), expected: &str, context: &str) {
    let actual = if score <= bounds.0 {
        "below"
    } else if score >= bounds.1 {
        "at least"
    } else {
        "inside"
    };
    assert_eq!(actual, expected, "{context}: {score} in {bounds:?}");
}

fn band(score: i32) -> &'static str {
    match score.unsigned_abs() {
        99_745..=100_000 => "mate",
        19_745..=20_000 => "tablebase",
        _ => "none",
    }
}

fn origin_name(origin: ScoreOrigin) -> &'static str {
    match origin {
        ScoreOrigin::Evaluation => "evaluation",
        ScoreOrigin::Terminal => "terminal",
        ScoreOrigin::DrawByRule => "draw",
        ScoreOrigin::SecondOccurrence => "second",
        ScoreOrigin::Unresolved => "unresolved",
        ScoreOrigin::Tablebase => "tablebase",
    }
}

fn window(value: &str) -> (i32, i32) {
    let (alpha, beta) = value.split_once("..").unwrap();
    (number(alpha), number(beta))
}

fn attempts(value: &str) -> Vec<(&str, usize)> {
    if matches!(value, "-" | "none, a draw") {
        return Vec::new();
    }
    value
        .split(" then ")
        .map(|attempt| {
            let (kind, remaining) = attempt.split_once(' ').unwrap();
            (kind, number(remaining))
        })
        .collect()
}

struct Reply<'a> {
    run: &'a Run,
    ordered: &'a OrderedMove,
    play: usize,
    position: Position,
    searches: Vec<(usize, &'a observer::Attempt)>,
}

impl<'a> Reply<'a> {
    fn at(run: &'a Run, ordered: &'a OrderedMove) -> Self {
        let parent = run.trace.sites.get(ordered.site).unwrap();
        let play = usize::try_from(ordered.charged).unwrap();
        let played = run.record.plays.get(play).unwrap();
        assert_eq!(played.movement, ordered.movement);
        let position = parent.position.play(ordered.movement).unwrap();
        let searches = run
            .trace
            .sites
            .iter()
            .filter(|site| {
                site.admission == Some(play)
                    && site.parent == Some(ordered.site)
                    && site.ply > parent.ply
            })
            .map(|site| {
                let index = site
                    .attempt
                    .expect("a receiving reply must have an attempt");
                (index, run.record.attempts.get(index).unwrap())
            })
            .collect();
        Self {
            run,
            ordered,
            play,
            position,
            searches,
        }
    }

    fn receiving(&self, index: usize) -> &receiving::Site {
        let attempt = self.searches.get(index).unwrap().0;
        let mut received =
            self.run.trace.sites.iter().filter(|site| {
                site.attempt == Some(attempt) && site.parent == Some(self.ordered.site)
            });
        let first = received.next().expect("the reply did not reach the search");
        assert!(received.next().is_none(), "the same attempt entered twice");
        first
    }

    fn check_attempts(
        &self,
        expected: &[(&str, usize)],
        bounds: Option<(i32, i32)>,
        context: &str,
    ) {
        assert_eq!(
            self.searches.len(),
            expected.len(),
            "{context}: number of receiving attempts"
        );
        let parent = self.run.trace.sites.get(self.ordered.site).unwrap();
        let mut path = parent.path.clone();
        path.push(self.position.position_hash());
        let decision = self.run.trace.draws.get(self.play).unwrap();
        assert_eq!(
            decision.path, parent.path,
            "{context}: earlier positions at draw decision"
        );
        self.check_receipts(expected, bounds, context, parent, &path);
    }

    fn tables(&self, index: usize, expected: Option<&str>, context: &str) {
        let site = self.receiving(index);
        let attempt = self.searches.get(index).unwrap().0;
        let parent = self.run.trace.sites.get(self.ordered.site).unwrap();
        let mut reads = self.run.record.table.iter().filter(|event| {
            event.attempt == Some(attempt)
                && event.site.hash == self.position.position_hash()
                && event.site.ply == site.ply
                && matches!(event.access, TableAccess::Read { .. })
        });
        if parent.below_null || site.remaining == 0 {
            assert!(
                reads.next().is_none(),
                "{context}: ordinary read below a null move or at the horizon"
            );
            return;
        }
        let read = reads.next().unwrap_or_else(|| {
            unreachable!("{context}: missing actual lookup on attempt {}", index + 1)
        });
        assert!(reads.next().is_none(), "{context}: repeated lookup");
        let TableAccess::Read {
            clock,
            bounds,
            movement,
            cutoff,
            ..
        } = read.access
        else {
            unreachable!("only looked at reads");
        };
        assert_eq!(
            (usize::from(read.site.depth), clock, bounds),
            (site.remaining, site.position.halfmove_clock(), site.bounds),
            "{context}: receiving lookup depth, clock and bounds",
        );
        if let Some(expected) = expected {
            check_lookup(&self.position, expected, movement, cutoff, context);
        } else {
            assert!(
                cutoff.is_none(),
                "{context}: lookup at the reply must not end the attempt"
            );
        }
        assert_eq!(
            read.plays,
            self.searches.get(index).unwrap().1.entry.plays,
            "{context}: lookup before play"
        );
        self.check_writes(index, read, site, context);
    }
}

fn check_move(run: &Run, seen: &OrderedMove, case: &StagedCase) {
    let context = format!("{} #{} {}", case.field("id"), case["place"], case["move"]);
    let parent = run.trace.sites.get(seen.site).unwrap();
    assert_eq!(
        (seen.place, seen.legal_place, seen.group, seen.movement),
        (
            number(case["place"]),
            number(case["legal-place"]),
            case["group"],
            move_named(&parent.position, case["move"])
        ),
        "{context}: ordered move, group and legal place",
    );
    let reply = Reply::at(run, seen);
    let expected = attempts(case["attempts"]);
    reply.check_attempts(
        &expected,
        (case["window"] != "-").then(|| window(case["window"])),
        &context,
    );

    check_wide_window(&reply, &expected, case, &context);

    let returned = reply.parent_return(&context);
    let charges: Vec<u64> = case["plays"].split(" then ").map(number).collect();
    assert_eq!(
        returned.charged - seen.charged,
        charges.iter().sum(),
        "{context}: complete move charge"
    );
    if reply.searches.is_empty() {
        check_adjustment(&reply, returned.length, &context);
        assert_eq!(
            (
                origin_name(returned.origin),
                returned.score,
                returned.credit
            ),
            (case["drawn"], 0, None),
            "{context}: draw ended the play",
        );
        return;
    }

    check_attempt_charges(&reply, &charges, case, &context);
    let first = reply.searches.first().unwrap().1;
    let last = reply.searches.last().unwrap().1;
    check_beta(first, last, parent.bounds.1, case, &context);
    reply.check_parent_return(returned, &context);
}

fn outcome_score(attempt: &observer::Attempt) -> i32 {
    let Some(Outcome::Score(score)) = attempt.outcome else {
        unreachable!("search did not finish: {attempt:?}")
    };
    score
}

fn parent_credits(run: &Run) -> impl Iterator<Item = &Credit> {
    run.trace.credits.iter().filter(|event| event.site == 0)
}

fn check_credit_timing(run: &Run, question: &Question<'_>, credit: &Credit, id: &str) {
    let returned = credit
        .after_return
        .and_then(|index| run.trace.returned.get(index))
        .unwrap_or_else(|| {
            unreachable!("{id}: parent history credit preceded its final move return")
        });
    assert_eq!(
        (credit.color, credit.site, credit.movement),
        (
            question.position.side_to_move(),
            returned.site,
            returned.movement
        ),
        "{id}: parent history credit must belong to the returned move and color",
    );
    assert!(
        -returned.score >= question.window.1,
        "{id}: parent history credit without a final cutoff",
    );
}

fn check_effect_credits(
    run: &Run,
    question: &Question<'_>,
    history: &History,
    returned: &[&ReturnedMove],
    case: &StagedCase,
) {
    let id = case.field("id");
    let expected: Vec<_> = case["credited"]
        .split(", ")
        .filter(|&credit| credit != "none")
        .collect();
    let events: Vec<_> = parent_credits(run)
        .map(|credit| {
            (
                credit.color,
                format!("{} {}", move_name(credit.movement), credit.value),
            )
        })
        .collect();
    let expected_events: Vec<_> = expected
        .iter()
        .map(|&credit| (question.position.side_to_move(), credit.to_owned()))
        .collect();
    assert_eq!(
        events, expected_events,
        "{id}: actual parent history credits"
    );
    for credit in parent_credits(run) {
        check_credit_timing(run, question, credit, id);
    }
    let attributed: Vec<_> = returned
        .iter()
        .filter_map(|event| {
            event
                .credit
                .map(|credit| format!("{} {credit}", move_name(event.movement)))
        })
        .collect();
    assert_eq!(attributed, expected, "{id}: parent credit");
    for (name, value) in history_fields(case["credited"]) {
        check_retained_credit(history, question.position.side_to_move(), name, value, id);
    }
}

fn check_retained_credit(history: &History, color: Color, name: &str, value: i32, id: &str) {
    assert_eq!(
        history_value(history, color, name),
        Some(value),
        "{id}: retained parent history credit for {color:?} {name}"
    );
}

fn check_parent_write_timing(run: &Run, question: &Question<'_>, id: &str) {
    assert!(
        run.trace.early_killers.is_empty(),
        "{id}: killer write before the parent move returned: {:?}",
        run.trace.early_killers
    );
    if !run.trace.moves.iter().any(|movement| movement.site == 0) {
        return;
    }
    let expected = usize::from(!question.below_null && run.answer.is_ok());
    assert_eq!(
        run.trace.question_writes,
        vec![None; expected],
        "{id}: table write before the parent move returned"
    );
    assert_eq!(
        parent_search_writes(run, question).count(),
        expected,
        "{id}: actual parent table writes"
    );
}

fn parent_search_writes<'a>(
    run: &'a Run,
    question: &Question<'_>,
) -> impl Iterator<Item = &'a observer::TableEvent> {
    let site = (question.position.position_hash(), question.ply);
    run.record.table.iter().filter(move |event| {
        (event.site.hash, event.site.ply) == site
            && matches!(
                event.access,
                TableAccess::Write {
                    offer: TableOffer::Search { .. },
                    ..
                }
            )
    })
}

fn check_parent_result(run: &Run, question: &Question<'_>, memory: &Memory, id: &str) {
    check_parent_write_timing(run, question, id);
    let Ok(answer) = &run.answer else { return };
    let (alpha, beta) = question.window;
    let replies: Vec<_> = run
        .trace
        .returned
        .iter()
        .filter(|event| event.site == 0)
        .collect();
    let Some(best) = replies.iter().map(|reply| -reply.score).max() else {
        return;
    };
    if let Some(cutoff) = replies.iter().position(|reply| -reply.score >= beta) {
        assert_eq!(
            cutoff + 1,
            replies.len(),
            "{id}: played past the accepted cutoff"
        );
    }
    let depth = (question.ply, u8::try_from(question.remaining).unwrap());
    let probe = run
        .record
        .probe_calls
        .iter()
        .find(|call| call.reached == Reached::Root && call.depth == depth)
        .and_then(|call| call.answered);
    let (score, alpha) = match probe {
        Some((limit, TableBound::Upper)) => (best.min(limit), alpha),
        Some((limit, TableBound::Lower)) => (best.max(limit), alpha.max(limit)),
        _ => (best, alpha),
    };
    assert_eq!(
        answer.score, score,
        "{id}: parent result from the completed replies"
    );
    check_parent_line(run, &replies, best, beta, probe, id);
    if !question.below_null {
        let window = (alpha, beta);
        let offered = check_parent_offer(run, question, memory, (score, window), id);
        check_parent_hint(offered, &replies, best, window, &run.variation, id);
    }
}

fn check_parent_line(
    run: &Run,
    replies: &[&ReturnedMove],
    best: i32,
    beta: i32,
    probe: Option<(i32, TableBound)>,
    id: &str,
) {
    let probe_decides = match probe {
        Some((limit, TableBound::Upper)) => best >= limit,
        Some((limit, TableBound::Lower)) => best <= limit,
        _ => false,
    };
    if probe_decides {
        assert_eq!(
            run.origin,
            ScoreOrigin::Tablebase,
            "{id}: parent probe origin"
        );
        assert!(run.variation.is_empty(), "{id}: parent probe variation");
    } else if best >= beta {
        let cutoff = replies.last().unwrap();
        assert_eq!(run.origin, cutoff.origin, "{id}: parent cutoff origin");
    } else {
        let Some((movement, continuation)) = run.variation.split_first() else {
            unreachable!("{id}: the completed replies produced no parent variation");
        };
        assert!(
            replies.iter().any(|reply| -reply.score == best
                && reply.movement == *movement
                && reply.origin == run.origin
                && reply.variation == continuation),
            "{id}: parent variation and origin do not match a best reply"
        );
    }
}

fn check_parent_hint(
    offered: Option<MoveKey>,
    replies: &[&ReturnedMove],
    best: i32,
    (alpha, beta): (i32, i32),
    variation: &[Move],
    id: &str,
) {
    let selected = if best >= beta {
        offered == Some(MoveKey::from(&replies.last().unwrap().movement))
    } else if best <= alpha {
        offered.is_none()
    } else if let Some(movement) = variation.first() {
        offered == Some(MoveKey::from(movement))
    } else {
        // An upper probe can cap the score and clear the variation.
        replies
            .iter()
            .any(|reply| -reply.score == best && offered == Some(MoveKey::from(&reply.movement)))
    };
    assert!(
        selected,
        "{id}: ordinary table hint from the completed replies"
    );
}

fn check_parent_offer(
    run: &Run,
    question: &Question<'_>,
    memory: &Memory,
    (score, window): (i32, (i32, i32)),
    id: &str,
) -> Option<MoveKey> {
    let write = parent_search_writes(run, question)
        .next()
        .expect("completed replies must make an ordinary table offer");
    let TableAccess::Write {
        offer: TableOffer::Search { value, bounds, .. },
        offered,
        slots,
    } = &write.access
    else {
        unreachable!("only ordinary writes were selected");
    };
    assert_eq!(
        (*value, *bounds),
        (score, window),
        "{id}: parent ordinary table offer from the completed replies"
    );
    let stored = slots
        .iter()
        .flatten()
        .find(|slot| slot.hash == write.site.hash)
        .expect("the ordinary offer did not leave a table entry");
    if let Some(movement) = offered.movement {
        assert!(
            stored.entry.movement == Some(movement),
            "{id}: the offered table move did not stand"
        );
    }
    if let Some(movement) = stored.entry.movement {
        parent_table_move(&question.position, movement, id);
    }
    assert_eq!(
        memory.slot(&question.position).as_ref(),
        Some(stored),
        "{id}: the entry from the completed replies did not remain in the table"
    );
    let clock = question.position.halfmove_clock();
    if clock.saturating_add(u64::try_from(question.remaining).unwrap())
        >= crate::draws::FIFTY_MOVE_PLIES
    {
        return offered.movement;
    }
    let expected = stored_score_from_parent(score, window, question.ply);
    assert_eq!(
        (stored.entry.depth, stored.entry.score, stored.from_probe),
        (offered.depth, Some(expected), false),
        "{id}: stored ordinary score from the completed replies"
    );
    offered.movement
}

fn stored_score_from_parent(score: i32, window: (i32, i32), ply: u8) -> (i32, TableBound) {
    let normalized = if band(score) == "none" {
        score
    } else {
        score + score.signum() * i32::from(ply)
    };
    let bound = if score <= window.0 {
        TableBound::Upper
    } else if score >= window.1 {
        TableBound::Lower
    } else {
        TableBound::Exact
    };
    (normalized, bound)
}

fn check_effects(run: &Run, question: &Question<'_>, memory: &Memory, case: &StagedCase) {
    let id = case.field("id");
    let value = match &run.answer {
        Ok(value) => value,
        Err(error) => unreachable!("{id}: direct question failed: {error:?}"),
    };
    let position = &question.position;
    check_answer(value.score, question.window, case["answer"], id);
    assert_eq!(
        (run.nodes, value.plies_before_reset, origin_name(run.origin)),
        (
            number(case["nodes"]),
            number(case["length"]),
            case["origin"]
        ),
        "{id}: charged nodes, length and origin",
    );
    if case["variation"] != "not said" {
        assert_eq!(
            run.variation,
            previous(position, case["variation"]),
            "{id}: retained variation"
        );
    }

    let own = run
        .trace
        .returned
        .iter()
        .filter(|event| event.site == 0)
        .collect::<Vec<_>>();
    check_ending(run, question, !own.is_empty(), case);

    check_root_entry(memory, position, case);

    check_effect_credits(run, question, &memory.history, &own, case);
    check_killers(memory, question.ply, case["killer-moves-at-ply"], id);
    let replies: Vec<_> = own
        .iter()
        .map(|event| position.play(event.movement).unwrap())
        .collect();
    check_killers(
        memory,
        question.ply + 1,
        case["killer-moves-one-ply-below"],
        id,
    );
    check_parent_result(run, question, memory, id);
    check_reply_history(memory, position, case);
    let slots = memory.table.observed_image().entries;
    let remembered: Vec<_> = own
        .iter()
        .zip(replies.iter())
        .filter_map(|(event, after)| {
            let slot = slots
                .values()
                .find(|slot| slot.hash == after.position_hash())?;
            (slot.entry.score.is_some() && !slot.from_probe)
                .then(|| format!("{} {}", move_name(event.movement), slot.entry.depth))
        })
        .collect();
    assert_eq!(
        remembered,
        case["replies-remembered"]
            .split(", ")
            .filter(|&item| item != "none")
            .collect::<Vec<_>>(),
        "{id}: remembered replies"
    );
}

fn check_killers(memory: &Memory, ply: u8, wanted: &str, id: &str) {
    if wanted != "not said" {
        let actual = memory
            .killers
            .get(usize::from(ply))
            .unwrap()
            .observed_slots()
            .map(|slot| {
                slot.map(|key| {
                    let (from, to, promotion) = key.observed_parts();
                    coordinates(from, to, promotion)
                })
            });
        let mut names = wanted.split_ascii_whitespace();
        let expected = [names.next(), names.next()].map(|slot| slot.filter(|&name| name != "none"));
        assert!(
            names.next().is_none(),
            "{id}: too many staged killer moves at ply {ply}"
        );
        assert_eq!(
            actual.each_ref().map(Option::as_deref),
            expected,
            "{id}: physical killer slots at ply {ply}"
        );
    }
}

fn loaded_tables() -> Tablebase {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/syzygy");
    Tablebase::open(&[path.clone(), path.join("cursed-win")]).unwrap()
}

fn direct_questions(expect_reductions: bool) {
    let tables = loaded_tables();
    let moves: Vec<_> = cases(include_str!(
        "../../tests/staged/iteration_20_futility/moves.tsv"
    ))
    .collect();
    let effects: BTreeMap<_, _> = cases(include_str!(
        "../../tests/staged/iteration_20_futility/effects.tsv"
    ))
    .map(|case| (case.field("id"), case))
    .collect();
    let null_cases: Vec<_> = cases(corpus!("below-null")).collect();
    let mut selected = 0;
    for case in cases(corpus!("questions")) {
        let id = case.field("id");
        let effect = effects.get(id).unwrap();
        let moves: Vec<_> = moves.iter().filter(|entry| entry["id"] == id).collect();
        let reduces = moves
            .iter()
            .any(|entry| entry["attempts"].starts_with("shorter"))
            || effect["shorter-attempts-below"] != "0";
        if reduces != expect_reductions {
            continue;
        }
        selected += 1;
        let mut question =
            Question::new(&case, (case.field("tables") != "none").then_some(&tables));
        assert_eq!(
            evaluate(&question.position),
            number(case.field("evaluation")),
            "{id}: staged input evaluation"
        );
        let mut memory = arrange(&mut question, &case);
        let previous = previous(&question.position, case.field("previous-variation"));
        let run = ask(&question, &mut memory, &previous, u64::MAX);
        let own_moves: Vec<_> = run
            .trace
            .moves
            .iter()
            .filter(|event| event.site == 0)
            .collect();
        assert_eq!(own_moves.len(), moves.len(), "{id}: number of parent moves");
        for (seen, expected) in own_moves.into_iter().zip(moves) {
            check_move(&run, seen, expected);
        }
        check_below_null(&run, &null_cases, id);
        let below = run
            .trace
            .moves
            .iter()
            .filter(|event| event.site != 0)
            .filter(|event| has_shorter(&run, event))
            .count();
        assert_eq!(
            below,
            number(effect["shorter-attempts-below"]),
            "{id}: receiving reductions below the question"
        );
        check_effects(&run, &question, &memory, effect);
        check_question_trace(&question, &run, id);
    }
    assert_eq!(
        selected,
        [50, 156]
            .get(usize::from(expect_reductions))
            .copied()
            .unwrap(),
        "direct question selection"
    );
}

fn has_shorter(run: &Run, event: &OrderedMove) -> bool {
    let site = run.trace.sites.get(event.site).unwrap();
    if site.remaining < 3
        || run
            .record
            .plays
            .get(usize::try_from(event.charged).unwrap())
            .is_none()
    {
        return false;
    }
    let reply = Reply::at(run, event);
    !reply.searches.is_empty() && reply.receiving(0).remaining + 2 == site.remaining
}

#[test]
fn direct_controls_retain_their_attempts_and_effects() {
    direct_questions(false);
}

#[test]
fn direct_reductions_receive_the_staged_attempts_and_effects() {
    direct_questions(true);
}

fn origin_memory(question: &mut Question<'_>, case: &StagedCase) -> Memory {
    let mut memory = Memory::new();
    match case["memory"] {
        "cold" => (),
        "warm" => {
            question.remaining -= 1;
            let run = ask(question, &mut memory, &[], u64::MAX);
            assert!(run.answer.is_ok(), "{case:?}");
            check_parent_result(&run, question, &memory, case.field("id"));
            check_question_trace(question, &run, case.field("id"));
            question.remaining += 1;
        }
        "leaf-remembered" => {
            let leaf = Position::from_fen(case["table-position"]).unwrap();
            let probe = syzygy::Probe {
                value: number(case["wdl"]),
                bound: Bound::Exact,
            };
            // The staged entry has depth 7, as a probe stored with depth 1.
            memory
                .table
                .remember_probe(leaf.position_hash(), (0, 1), probe);
        }
        memory => unreachable!("unrecognized staged memory: {memory}"),
    }
    memory
}

fn root_ordered<'a>(run: &'a Run, position: &Position, name: &str) -> &'a OrderedMove {
    let movement = move_named(position, name);
    run.trace
        .moves
        .iter()
        .find(|event| event.site == 0 && event.movement == movement)
        .unwrap_or_else(|| unreachable!("the question never chose {name} at {}", position.to_fen()))
}

#[test]
fn real_table_origin_and_remembered_returns_have_distinct_retries() {
    let tables = loaded_tables();
    let traces: Vec<_> = cases(corpus!("origin-trace")).collect();
    for case in cases(corpus!("origin")) {
        let context = format!("{} {}", case.field("id"), case.field("memory"));
        let mut question = Question::new(&case, Some(&tables));
        let mut memory = origin_memory(&mut question, &case);
        let run = ask(&question, &mut memory, &[], u64::MAX);
        assert!(run.answer.is_ok(), "{context}");
        let ordered = root_ordered(&run, &question.position, case.field("move"));
        assert_eq!(
            (ordered.place, ordered.group),
            (number(case.field("place")), case.field("group")),
            "{context}: search place and group",
        );
        let reply = Reply::at(&run, ordered);
        let mut expected = vec![("shorter", number(case.field("shorter-remaining")))];
        if case.field("full-attempts") == "1" {
            expected.push(("full", question.remaining - 1));
        }
        reply.check_attempts(
            &expected,
            Some((-question.window.1, -question.window.0)),
            &context,
        );
        let shorter = reply.searches.first().unwrap().1;
        let score = -outcome_score(shorter);
        assert_eq!(
            (
                score,
                origin_name(shorter.origin.unwrap()),
                score < question.window.1,
                band(score) != "none"
            ),
            (
                number(case.field("shorter-score")),
                case.field("shorter-origin"),
                case.field("below-beta") == "yes",
                case.field("in-a-band") == "yes"
            ),
            "{context}: shorter mover score, origin, bound and band",
        );
        for index in 0..expected.len() {
            reply.tables(index, None, &context);
        }
        let returned = reply.parent_return(&context);
        reply.check_parent_return(returned, &context);
        check_parent_result(&run, &question, &memory, &context);
        check_origin_credit(&run, &question, &memory.history, returned, &context);
        check_origin_branch(&reply, &question, &traces, &case, &context);
        check_question_trace(&question, &run, &context);
    }
}

fn check_origin_credit(
    run: &Run,
    question: &Question<'_>,
    history: &History,
    returned: &ReturnedMove,
    context: &str,
) {
    for credit in parent_credits(run) {
        check_credit_timing(run, question, credit, context);
        check_retained_credit(
            history,
            credit.color,
            &move_name(credit.movement),
            credit.value,
            context,
        );
    }
    let credits = parent_credits(run)
        .filter(|credit| credit.movement == returned.movement)
        .count();
    // This staged quiet move is credited only when its accepted score cuts off.
    assert_eq!(
        credits,
        usize::from(-returned.score >= question.window.1),
        "{context}: actual history credits for the origin reply",
    );
}

struct QuestionMemory {
    entry: Option<TableSlot>,
    killers: [Option<MoveKey>; 2],
}

fn check_question_memory(
    question: &Question<'_>,
    memory: &Memory,
    before: &QuestionMemory,
    run: &Run,
    (entry, killers, context): (&str, &str, &str),
) {
    let after = memory.at_question(question);
    check_parent_entry(run, question, before.entry, after.entry, (entry, context));

    let credits: Vec<_> = parent_credits(run).collect();
    match killers {
        "as they were" => {
            assert!(
                before.killers == after.killers,
                "{context}: either parent killer slot changed"
            );
            assert!(
                credits.is_empty(),
                "{context}: unexpected parent history credit"
            );
        }
        "credited" => {
            assert!(
                before.killers != after.killers,
                "{context}: no parent killer slot changed"
            );
            let [credit] = credits.as_slice() else {
                unreachable!("{context}: expected one parent history credit");
            };
            check_credit_timing(run, question, credit, context);
            check_retained_credit(
                &memory.history,
                credit.color,
                &move_name(credit.movement),
                credit.value,
                context,
            );
            let movement = MoveKey::from(&credit.movement);
            assert!(
                after.killers == [Some(movement), *before.killers.first().unwrap()],
                "{context}: wrong move or previous killer in the parent slots",
            );
        }
        _ => unreachable!("{context}: unknown killer outcome {killers}"),
    }
    check_parent_result(run, question, memory, context);
}

fn check_parent_entry(
    run: &Run,
    question: &Question<'_>,
    before: Option<TableSlot>,
    after: Option<TableSlot>,
    (entry, context): (&str, &str),
) {
    let mut writes = run
        .record
        .root_writes
        .iter()
        .filter(|event| event.matches_root && event.ply == question.ply);
    match entry {
        "as it was" => {
            assert_eq!(before, after, "{context}: parent table entry changed");
            assert!(
                writes.next().is_none(),
                "{context}: unexpected parent table write"
            );
        }
        "written" => {
            let actual = after.expect("the written parent entry was lost");
            assert_ne!(
                after, before,
                "{context}: parent table entry was not updated"
            );
            let offered = writes
                .next()
                .unwrap_or_else(|| unreachable!("{context}: missing parent table write"));
            assert!(
                writes.next().is_none(),
                "{context}: repeated parent table write"
            );
            assert_eq!(
                (usize::from(offered.offered.depth), offered.slot_after),
                (question.remaining, Some(actual.entry)),
                "{context}: the parent write did not leave the observed entry",
            );
        }
        _ => unreachable!("{context}: unknown table entry outcome {entry}"),
    }
}

enum StagedStop {
    Finished,
    Refused(StagedCase),
}

fn staged_stops() -> Vec<(StagedCase, StagedStop)> {
    let rows = cases(include_str!(
        "../../tests/staged/iteration_20_futility/stops.tsv"
    ));
    let mut joined = Vec::new();
    let mut finished = 0;
    let retained: Vec<_> = cases(FUTILITY_REFUSALS)
        .filter(|entry| entry["file"] == "iteration-19/stops.tsv")
        .collect();
    let mut used = std::collections::BTreeSet::new();
    for case in rows {
        let id = case.field("id");
        let mut matches = retained.iter().enumerate().filter(|(_, stop)| {
            stop["row"].split_once(' ').unwrap().0 == id
                && stop["play"] == case.field("refused-play")
        });
        let (index, staged) = matches.next().expect("missing staged stop");
        assert!(
            matches.next().is_none() && used.insert(index),
            "{id}: unique staged stop"
        );
        assert_eq!(
            staged["charged"],
            case.field("charged"),
            "{id}: staged stop charge"
        );
        let stop = StagedStop::from_evidence(staged);
        finished += usize::from(matches!(stop, StagedStop::Finished));
        assert_eq!(
            matches!(stop, StagedStop::Finished),
            case.field("where") == "after the last play",
            "{id}: protected stop kind agrees with the active row"
        );
        joined.push((case, stop));
    }
    assert_eq!(
        (
            joined.len() - finished,
            finished,
            used.len(),
            retained.len()
        ),
        (55, 10, 65, 65),
        "55 actual refusals and 10 completed direct stops"
    );
    joined
}

fn assert_legal_refusal(staged: &StagedCase) {
    let from = Position::from_fen(staged["position"]).expect("actual refusal needs a position");
    let _ = move_named(&from, staged["move"]);
    let _: u8 = number(staged["ply"]);
}

impl StagedStop {
    fn from_evidence(staged: &StagedCase) -> Self {
        if staged["position"] == "nothing: the search finishes" {
            assert_eq!(
                [
                    staged["move"],
                    staged["ply"],
                    staged["remaining"],
                    staged["place"]
                ],
                ["-"; 4]
            );
            Self::Finished
        } else {
            assert_legal_refusal(staged);
            Self::Refused(staged.clone())
        }
    }

    fn check_kind(&self, run: &Run, id: &str) {
        match self {
            Self::Finished => assert!(
                run.answer.is_ok() && run.record.refusals == 0,
                "{id}: completed stop has no refusal"
            ),
            Self::Refused(_) => assert!(
                matches!(run.answer, Err(DepthError::Interrupted)) && run.record.refusals == 1,
                "{id}: actual stop has one refusal"
            ),
        }
    }
}

#[test]
fn completed_stops_and_delivery_refusals_have_distinct_identities() {
    let stops = staged_stops();
    let delivery: Vec<_> = cases(FUTILITY_REFUSALS)
        .filter(|entry| entry["file"] == "iteration-19/delivery.tsv")
        .collect();
    assert_eq!(delivery.len(), 20, "separate delivery refusals");
    assert_eq!(
        delivery
            .iter()
            .map(|stop| stop["row"])
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        delivery.len(),
        "unique delivery refusals"
    );
    for stop in delivery {
        assert_legal_refusal(&stop);
    }
    assert!(
        stops
            .iter()
            .any(|(_, stop)| matches!(stop, StagedStop::Finished))
    );
    assert!(
        stops
            .iter()
            .any(|(_, stop)| matches!(stop, StagedStop::Refused(_)))
    );
}

fn verify_stopped(
    question: &Question<'_>,
    memory: &Memory,
    before: &QuestionMemory,
    run: &Run,
    case: &StagedCase,
) {
    let id = case.field("id");
    check_question_memory(
        question,
        memory,
        before,
        run,
        (
            case.field("entry-of-the-question"),
            case.field("killer-moves-at-ply"),
            id,
        ),
    );
    let answered = run
        .trace
        .returned
        .iter()
        .filter(|event| event.site == 0)
        .count();
    assert_eq!(
        (run.nodes, answered),
        (number(case["charged"]), number(case["moves-answered"])),
        "{id}: charged nodes and completed parent moves"
    );
    if case["where"] == "after the last play" {
        check_answer(
            run.answer.as_ref().unwrap().score,
            question.window,
            case["answer"],
            id,
        );
        assert_eq!(
            run.trace.admissions.len(),
            usize::try_from(run.nodes).unwrap()
        );
        return;
    }
    assert!(
        matches!(run.answer, Err(DepthError::Interrupted)),
        "{id}: expected a true refusal"
    );
    check_retained_table(&memory.table, &run.trace);
    assert!(
        run.trace
            .returned
            .iter()
            .all(|event| event.site != 0 || event.credit.is_none()),
        "{id}: unfinished parent credited a move"
    );
    check_refusal_location(run, question, case);
}

#[test]
fn refusals_interrupt_the_named_attempt_and_restore_the_position() {
    let questions: BTreeMap<_, _> = cases(corpus!("questions"))
        .map(|case| (case.field("id"), case))
        .collect();
    let origin: BTreeMap<_, _> = cases(corpus!("origin"))
        .filter(|case| case["memory"] == "cold")
        .map(|case| (case.field("id"), case))
        .collect();
    let tables = loaded_tables();

    for (case, stop) in staged_stops() {
        let number = number::<u64>(case.field("refused-play"));
        let (question, memory, previous) = if let Some(setup) = questions.get(case.field("id")) {
            let mut question = Question::new(setup, (setup["tables"] != "none").then_some(&tables));
            let memory = arrange(&mut question, setup);
            let previous = previous(&question.position, setup["previous-variation"]);
            (question, memory, previous)
        } else {
            let setup = origin.get(case.field("id")).unwrap();
            let mut question = Question::new(setup, Some(&tables));
            let memory = origin_memory(&mut question, setup);
            (question, memory, Vec::new())
        };
        let mut memory = memory;
        let before = memory.at_question(&question);
        let run = ask(&question, &mut memory, &previous, number - 1);
        verify_stopped(&question, &memory, &before, &run, &case);
        let id = case.field("id");
        stop.check_kind(&run, id);
        if let StagedStop::Refused(staged) = stop {
            check_futility_refusal(run.trace.admissions.last().unwrap(), &staged, run.nodes, id);
        }
        check_question_trace(&question, &run, case.field("id"));
    }
}

struct TableDirectory(std::path::PathBuf);

impl TableDirectory {
    fn create(path: std::path::PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn temporary() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let index = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("fisher-iteration19-{}-{index}", std::process::id()));
            match Self::create(path) {
                Ok(directory) => return directory,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(error) => {
                    unreachable!("could not create the temporary table directory: {error}")
                }
            }
        }
    }
}

#[test]
fn a_colliding_table_directory_keeps_its_owner_and_contents() {
    let owner = TableDirectory::temporary();
    let sentinel = owner.0.join("sentinel");
    std::fs::write(&sentinel, b"owned by the first directory").unwrap();
    let Err(error) = TableDirectory::create(owner.0.clone()) else {
        unreachable!("exclusive creation accepted an existing directory");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(
        std::fs::read(sentinel).expect("collision lost the first directory's sentinel"),
        b"owned by the first directory"
    );
}

impl Drop for TableDirectory {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn tables_for(variant: &str) -> (Tablebase, Option<TableDirectory>) {
    use std::{fs, path::Path};
    let tables = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/syzygy");
    let cursed = tables.join("cursed-win");
    if variant == "none" {
        return (Tablebase::open(&[tables, cursed]).unwrap(), None);
    }
    if let Some(without) = variant.strip_prefix("missing ") {
        let folder = TableDirectory::temporary();
        for directory in [tables, cursed] {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap();
                if matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("rtbw" | "rtbz")
                ) && path.file_stem().unwrap() != without
                {
                    fs::copy(&path, folder.0.join(name)).unwrap();
                }
            }
        }
        // The search opens tables on demand, so retain the directory until after the probe.
        return (Tablebase::open(&[&folder.0]).unwrap(), Some(folder));
    }
    if variant == "prepared KRBvKR" {
        let folder = TableDirectory::temporary();
        let mut bytes = fs::read(cursed.join("KRBvKR.rtbw")).unwrap();
        *bytes.get_mut(0).unwrap() ^= 0xff;
        fs::write(folder.0.join("KRBvKR.rtbw"), bytes).unwrap();
        let catalog = Tablebase::open(&[folder.0.clone(), tables, cursed]).unwrap();
        return (catalog, Some(folder));
    }
    (
        Tablebase::open(&[tables.join(variant), tables, cursed]).unwrap(),
        None,
    )
}

fn verify_reader_error(error: &std::io::Error, case: &StagedCase, context: &str) {
    let (filename, problem) = case["reader-error"].split_once(": ").unwrap();
    let fisher_problem = if problem == "invalid file size" {
        "wrong size"
    } else {
        "magic"
    };
    let message = error.to_string();
    assert!(
        message.contains(filename) && message.contains(fisher_problem),
        "{context}: {message}"
    );
}

#[test]
fn the_real_reader_refuses_the_staged_damaged_files_at_the_staged_positions() {
    let whole = loaded_tables();
    for case in cases(include_str!(
        "../../tests/staged/iteration_20_futility/unreadable.tsv"
    ))
    .filter(|case| case["ends"] == "error")
    {
        let (damaged, _directory) = tables_for(case.field("tables"));
        let position = Position::from_fen(case.field("unreadable-position")).unwrap();
        let id = format!("{} {}", case.field("id"), case.field("tables"));
        verify_reader_error(&damaged.probe_wdl(&position).unwrap_err(), &case, &id);
        assert!(
            whole.probe_wdl(&position).unwrap().is_some(),
            "{id}: whole-table control"
        );
    }
}

#[test]
fn unreadable_table_errors_unwind_the_attempt_and_allow_a_healthy_repeat() {
    let whole = loaded_tables();
    let rows: Vec<_> = cases(include_str!(
        "../../tests/staged/iteration_20_futility/unreadable.tsv"
    ))
    .collect();
    assert_eq!(rows.len(), 34, "retained unreadable table questions");
    for case in rows {
        check_unreadable_question(&case, &whole);
    }
}

fn check_unreadable_question(case: &StagedCase, whole: &Tablebase) {
    let (tables, _directory) = tables_for(case.field("tables"));
    let mut question = Question::new(case, Some(&tables));
    let mut memory = Memory::new();
    let before = memory.at_question(&question);
    let run = ask(&question, &mut memory, &[], u64::MAX);
    let id = format!("{} {}", case.field("id"), case.field("tables"));
    check_question_memory(
        &question,
        &memory,
        &before,
        &run,
        (
            case.field("entry-of-the-question"),
            case.field("killer-moves-at-ply"),
            &id,
        ),
    );
    if case.field("ends") == "finishes" {
        check_answer(
            run.answer.as_ref().unwrap().score,
            question.window,
            case.field("answer"),
            &id,
        );
        assert_eq!(
            run.nodes,
            number(case.field("charged")),
            "{id}: healthy/missing table control"
        );
        check_question_trace(&question, &run, &id);
        return;
    }
    let Err(DepthError::Tablebase(ref error)) = run.answer else {
        unreachable!("{id}: expected a genuine table reader error")
    };
    verify_reader_error(error, case, &id);
    check_retained_table(&memory.table, &run.trace);
    assert_eq!(
        run.nodes,
        number(case.field("charged")),
        "{id}: charged before the error"
    );
    assert!(
        run.trace
            .returned
            .iter()
            .all(|event| event.site != 0 || event.credit.is_none()),
        "{id}: unfinished credit"
    );
    assert_eq!(run.trace.errors.len(), 1, "{id}: one failing probe");
    check_error_location(&run, &question, case, &id);
    question.tables = Some(whole);
    let healthy = ask(&question, &mut memory, &[], u64::MAX);
    check_parent_result(&healthy, &question, &memory, &id);
    check_answer(
        healthy.answer.as_ref().unwrap().score,
        question.window,
        case.field("again-with-whole-tables"),
        &id,
    );
    assert!(
        healthy.trace.errors.is_empty(),
        "{id}: healthy tables failed"
    );
    check_question_trace(&question, &run, &id);
    check_question_trace(&question, &healthy, &id);
}

fn root_search(
    position: &Position,
    selective: bool,
    max_depth: u8,
    variations: NonZeroU8,
    limit: u64,
) -> impl Iterator<Item = (Option<crate::FinishedResult>, Record, Trace)> + '_ {
    let mut memory = MoveOrderMemory::default().with_selective_search(selective);
    let mut table = TranspositionTable::default();
    table.next_go();
    let mut nodes = 0;
    let mut depths = 1..=max_depth;
    let mut stopped = false;
    std::iter::from_fn(move || {
        if stopped {
            return None;
        }
        let depth = depths.next()?;
        let before_depth = nodes;
        let (((result, record), trace), omissions) = futility_pruning::with_omissions(|| {
            receiving::observe(|| {
                observer::observe_root(position, || {
                    minimax_variations_with_tablebase(
                        position,
                        &[],
                        depth,
                        variations,
                        &mut memory,
                        (&mut table, None),
                        &mut observer::asking(|| {
                            if nodes == limit {
                                return true;
                            }
                            nodes += 1;
                            false
                        }),
                    )
                    .unwrap()
                    .0
                })
            })
        });
        futility_pruning::check_omissions(&trace, &omissions, &position.to_fen());
        stopped = result.is_none();
        for site in trace.sites.iter().filter(|site| site.parent.is_none()) {
            assert_eq!(site.ply, 1, "actual root reply ply");
            assert_eq!(
                site.remaining,
                usize::from(depth - 1),
                "actual root reduced a move"
            );
            assert_eq!(
                site.selective, selective,
                "actual root receiving search mode"
            );
        }
        if result.is_some() {
            check_actual_root_trace(
                position,
                &record,
                &trace,
                &format!("actual root {} depth {depth}", position.to_fen()),
            );
        }
        check_root_depth_exit(
            position,
            depth,
            (limit, before_depth, nodes),
            stopped,
            &record,
            &trace,
        );
        Some((result, record, trace))
    })
}

fn check_root_depth_exit(
    position: &Position,
    depth: u8,
    (limit, before_depth, nodes): (u64, u64, u64),
    stopped: bool,
    record: &Record,
    trace: &Trace,
) {
    let context = format!("actual root {} depth {depth}", position.to_fen());
    match (stopped, limit) {
        (false, 0) => unreachable!("{context}: zero limit reported a result"),
        (false, _) => {
            assert_eq!(
                record.refusals, 0,
                "{context}: completed after a callback refusal"
            );
        }
        (true, u64::MAX) => {
            check_actual_root_trace(position, record, trace, &context);
            unreachable!("{context}: unlimited depth interrupted");
        }
        (true, _) => {
            check_limited_root_refusal((limit, before_depth, nodes), record, trace, &context)
        }
    }
}

fn check_limited_root_refusal(
    (limit, before_depth, nodes): (u64, u64, u64),
    record: &Record,
    trace: &Trace,
    context: &str,
) {
    assert_eq!(
        record.refusals, 1,
        "{context}: interruption requires one callback refusal"
    );
    assert_eq!(nodes, limit, "{context}: interruption charged to the limit");
    let charged = nodes - before_depth;
    let accepted = usize::try_from(charged).unwrap();
    assert_eq!(
        (
            record.asks,
            record.plays.len(),
            trace.admissions.len(),
            trace.draws.len(),
        ),
        (accepted + 1, accepted, accepted + 1, accepted),
        "{context}: one request per accepted play and one refusal"
    );
    assert_eq!(
        (
            record.nodes_before_ask.last().copied().flatten(),
            trace.admissions.last().map(|admission| admission.charged),
        ),
        (Some(charged), Some(charged)),
        "{context}: charge at the refused request"
    );
}

fn deep_reductions(trace: &Trace) -> impl Iterator<Item = &receiving::Site> {
    trace.sites.iter().filter(|child| {
        child.parent.is_some_and(|index| {
            let parent = trace.sites.get(index).unwrap();
            parent.remaining >= 3
                && child.ply == parent.ply + 1
                && child.remaining + 2 == parent.remaining
        })
    })
}

#[test]
fn the_actual_root_never_reduces_and_the_exact_mode_never_reduces_below_it() {
    for case in cases(corpus!("actual-roots")) {
        let position = Position::from_fen(case.field("fen")).unwrap();
        let depth = number(case.field("go").strip_prefix("go depth ").unwrap());
        let root = case.field("root");
        let model_first = case.field("first-ply-that-reduces");
        for selective in [false, true] {
            let first = root_search(&position, selective, depth, NonZeroU8::MIN, u64::MAX)
                .filter_map(|(_, _, trace)| deep_reductions(&trace).map(|site| site.ply - 1).min())
                .min();
            assert!(
                first.is_none_or(|ply| selective && ply >= 2),
                "{root}: first actual reduction at mover ply {first:?} with SelectiveSearch {selective}; model first {model_first}",
            );
            // Exercise a refusal at the actual root on the same starting board.
            let requested = NonZeroU8::new(2).unwrap();
            let (_, record, trace) = root_search(&position, selective, 1, requested, 0)
                .next()
                .unwrap();
            check_actual_root_trace(&position, &record, &trace, root);
        }
    }
}

#[test]
fn selective_mate_sessions_reach_reductions() {
    for case in cases(corpus!("sessions")).filter(|case| case["reductions-by-the-model"] != "0") {
        let position = Position::from_fen(case.field("fen")).unwrap();
        let depth: u8 = number(case.field("go").split_ascii_whitespace().last().unwrap());
        let variations = number(case.field("multipv"));
        let mate_limit = case
            .field("go")
            .strip_prefix("go mate ")
            .map(|rest| number::<u8>(rest.split_once(' ').unwrap().0));
        let mut reached = false;
        for (result, _, trace) in root_search(&position, true, depth, variations, u64::MAX) {
            reached |= deep_reductions(&trace).next().is_some();
            if result.as_ref().is_some_and(|answer| {
                matches!(answer.variations.first(), Some((crate::Score::Mate { plies, .. }, _))
                    if mate_limit.is_some_and(|limit| plies.div_ceil(2) <= limit))
            }) {
                break;
            }
        }
        assert!(
            reached,
            "{}: staged session never reached a receiving reduction before its stop",
            case.field("name")
        );
    }
}

#[test]
fn the_node_limit_refuses_the_staged_play_in_an_actual_search() {
    let rows: Vec<_> = cases(include_str!(
        "../../tests/staged/iteration_20_futility/delivery.tsv"
    ))
    .collect();
    assert_eq!(rows.len(), 20, "retained delivery questions");
    for case in rows {
        check_limited_actual_root(&case);
    }
}

fn check_limited_actual_root(case: &StagedCase) {
    let id = case.field("name");
    let position = Position::from_fen(case.field("fen")).unwrap();
    let limit = number(case.field("nodes"));
    let depths = root_search(
        &position,
        true,
        number::<u8>(case.field("last-finished-depth")) + 1,
        NonZeroU8::MIN,
        limit,
    )
    .collect::<Vec<_>>();
    let (finished, record, trace) = depths.last().unwrap();
    assert!(finished.is_none(), "{id}: refused depth reported an answer");
    let completed: u64 = depths
        .iter()
        .filter_map(|(result, _, _)| result.as_ref().map(|done| done.nodes))
        .sum();
    assert_eq!(
        completed,
        number(case.field("last-reported-nodes")),
        "{id}: completed depth nodes"
    );
    assert_eq!(
        completed + u64::try_from(record.plays.len()).unwrap(),
        limit,
        "{id}: charged through refusal"
    );
    assert_eq!(
        completed + u64::try_from(trace.admissions.len()).unwrap(),
        number(case.field("refused-play")),
        "{id}: refused admission number"
    );
    let interrupted_attempt = check_root_refusal(trace, record, case);
    check_delivery_futility_refusal(trace, limit, id);
    if case.field("where").contains("last") {
        check_last_play(&position, case, record, interrupted_attempt.unwrap());
    }
    check_actual_root_trace(&position, record, trace, id);
    assert_eq!(
        depths.len(),
        number::<usize>(case.field("last-finished-depth")) + 1,
        "{id}: interrupted depth"
    );
}

fn check_delivery_futility_refusal(trace: &Trace, limit: u64, id: &str) {
    let mut rows = cases(FUTILITY_REFUSALS)
        .filter(|entry| entry["file"] == "iteration-19/delivery.tsv" && entry["row"] == id);
    let staged = rows.next().expect("missing staged delivery refusal");
    assert!(
        rows.next().is_none(),
        "{id}: duplicate staged delivery refusal"
    );
    check_futility_refusal(trace.admissions.last().unwrap(), &staged, limit, id);
}

fn check_futility_refusal(
    request: &receiving::Admission,
    expected: &StagedCase,
    charged: u64,
    id: &str,
) {
    let from = Position::from_fen(expected.field("position")).unwrap();
    check_play_position(
        &request.from,
        &from,
        format_args!("{id}: refused request position"),
    );
    assert_eq!(
        request.movement,
        move_named(&from, expected.field("move")),
        "{id}: refused move"
    );
    assert_eq!(
        request.ply,
        number(expected.field("ply")),
        "{id}: refused ply"
    );
    assert_eq!(
        charged,
        number(expected.field("charged")),
        "{id}: cumulative charge before refusal"
    );
}

fn check_accounting(record: &Record, trace: &Trace, nodes: u64, admitted: u64) {
    let played = record.plays.len();
    assert_eq!(
        (played, trace.admissions.len(), trace.draws.len()),
        (
            usize::try_from(nodes).unwrap(),
            usize::try_from(admitted).unwrap(),
            played
        ),
        "one charge and draw decision per play, one admission per callback",
    );
    for (index, (admission, draw)) in trace.admissions.iter().zip(&trace.draws).enumerate() {
        let charged = u64::try_from(index).unwrap();
        assert_eq!(
            (
                admission.charged,
                *record.nodes_before_ask.get(index).unwrap(),
                draw.charged,
                admission.ply,
                admission.from.play(admission.movement)
            ),
            (
                charged,
                Some(charged),
                charged + 1,
                draw.ply,
                Some(draw.position)
            ),
            "admission precedes one play and one charge at the same ply",
        );
        if let Some(restored) = &draw.restored {
            assert_eq!(restored, &draw.path, "path after the played move");
        }
    }
}

// A previously checked receiver or reached position can supply the parent of
// the next event. Merge entries and admissions in their observed order.
struct PlayTrace<'a> {
    start: &'a Position,
    ply: u8,
    below_null: bool,
    record: &'a Record,
    trace: &'a Trace,
    id: &'a str,
}

impl PlayTrace<'_> {
    fn check(&self) {
        let mut sites = self.trace.sites.iter().enumerate().peekable();
        let mut attempts = Vec::new();
        let mut asks = self.record.events.iter().filter_map(|event| match *event {
            observer::Event::Enter(attempt) => {
                attempts.push(attempt);
                None
            }
            observer::Event::Leave(attempt) => {
                assert_eq!(attempts.pop(), Some(attempt), "{}: attempt unwind", self.id);
                None
            }
            observer::Event::Ask { refused } => Some((refused, attempts.last().copied())),
            observer::Event::Play(_) => None,
        });
        let admissions = self.trace.admissions.iter().map(Some).chain([None]);
        for (index, admission) in admissions.enumerate() {
            while let Some((site_index, site)) =
                sites.next_if(|(_, site)| site.admissions_before_entry == index)
            {
                self.check_site(site_index, site);
            }
            if let Some(admission) = admission {
                let ask = asks.next().expect("an admission did not ask");
                self.check_admission(index, admission, ask);
            }
        }
        assert!(
            sites.next().is_none(),
            "{}: receiver outside the trace",
            self.id
        );
        assert!(asks.next().is_none(), "{}: ask without admission", self.id);
        assert!(
            attempts.is_empty(),
            "{}: open attempt after unwind",
            self.id
        );
        assert_eq!(
            self.trace.draws.len(),
            self.record.plays.len(),
            "{}: all accepted plays reached their positions",
            self.id,
        );
    }

    fn check_site(&self, index: usize, site: &receiving::Site) {
        let parent = site.parent.map(|parent| {
            assert!(
                parent < index,
                "{}: receiver parent must precede its child",
                self.id
            );
            self.trace.sites.get(parent).unwrap()
        });
        if let Some(parent) = parent
            && parent.admission == site.admission
        {
            let context = format_args!("{}: null receiver {index}", self.id);
            let expected = parent
                .position
                .after_null_move()
                .expect("legal null transition");
            check_play_position(&site.position, &expected, context);
            assert_eq!(
                (site.ply, site.below_null, site.attempt, parent.below_null),
                (parent.ply, true, parent.attempt, false),
                "{context}: null keeps the ply and enclosing attempt",
            );
            return;
        }
        if let Some(play) = site.admission {
            self.check_receipt(index, site, play, parent);
        } else {
            check_play_position(
                &site.position,
                self.start,
                format_args!("{}: initial receiver", self.id),
            );
            assert_eq!(
                (site.parent, site.ply, site.below_null, site.attempt),
                (None, self.ply, self.below_null, None),
                "{}: initial receiver ancestry",
                self.id,
            );
        }
    }

    fn check_receipt(
        &self,
        index: usize,
        site: &receiving::Site,
        play: usize,
        parent: Option<&receiving::Site>,
    ) {
        assert!(
            play < site.admissions_before_entry,
            "{}: receiver must follow its play",
            self.id
        );
        let played = self.trace.admissions.get(play).unwrap();
        let reached = self
            .trace
            .draws
            .get(play)
            .expect("receiver must follow an accepted play");
        let attempt = self
            .record
            .attempts
            .get(site.attempt.expect("legal receipt without an attempt"))
            .unwrap();
        let context = format_args!("{}: receiver {index} after admission {}", self.id, play + 1);
        check_play_position(&site.position, &reached.position, context);
        assert_eq!(
            (site.ply, site.parent, site.below_null),
            (
                reached.ply,
                played.site,
                parent.map_or(self.below_null, |parent| parent.below_null)
            ),
            "{context}: receiving ply and ancestry",
        );
        assert_eq!(
            (attempt.ply, attempt.parent, attempt.entry.asks),
            (reached.ply, played.attempt, site.admissions_before_entry),
            "{context}: receiving attempt entry",
        );
    }

    fn check_admission(
        &self,
        index: usize,
        admission: &receiving::Admission,
        (refused, attempt): (bool, Option<usize>),
    ) {
        let context = format_args!(
            "{}: admission {} at charge {}",
            self.id,
            index + 1,
            admission.charged
        );
        let (from, ply) = self.before_play(index, admission);
        check_play_position(&admission.from, from, context);
        assert_eq!(admission.ply, ply + 1, "{context}: next ply");
        assert_eq!(
            admission.attempt, attempt,
            "{context}: open attempt at the callback"
        );
        let reached = from.play(admission.movement).unwrap_or_else(|| {
            unreachable!(
                "{context}: illegal requested move {} at {}",
                move_name(admission.movement),
                from.to_fen()
            )
        });
        self.require_selection(admission, context);
        if let Some(choice) = admission.choice {
            let chosen = self.trace.moves.get(choice).unwrap();
            assert_eq!(
                (Some(chosen.site), chosen.movement, chosen.charged),
                (admission.site, admission.movement, admission.charged),
                "{context}: selected move and charge",
            );
        }
        if refused {
            assert_eq!(
                index,
                self.trace.draws.len(),
                "{context}: refused play did not advance"
            );
        } else {
            let draw = self
                .trace
                .draws
                .get(index)
                .expect("an accepted request must reach a position");
            let played = self.record.plays.get(index).unwrap();
            assert_eq!(
                (draw.ply, played.movement, played.attempt),
                (ply + 1, admission.movement, attempt),
                "{context}: accepted play and reached ply",
            );
            check_play_position(
                &draw.position,
                &reached,
                format_args!("{context}: reached position"),
            );
        }
    }

    fn require_selection(
        &self,
        admission: &receiving::Admission,
        context: std::fmt::Arguments<'_>,
    ) {
        let orders_this_request = admission.site.is_some_and(|site| {
            let receiver = self.trace.sites.get(site).unwrap();
            receiver.remaining > 0 && receiver.admission == admission.parent_play
        });
        assert!(
            !orders_this_request || admission.choice.is_some(),
            "{context}: missing selection before an ordered request"
        );
    }

    fn before_play(&self, index: usize, admission: &receiving::Admission) -> (&Position, u8) {
        if let Some(site) = admission.site {
            let receiver = self.trace.sites.get(site).unwrap();
            assert_eq!(
                admission.attempt, receiver.attempt,
                "{}: enclosing receiver attempt",
                self.id
            );
            if receiver.admission == admission.parent_play {
                return (&receiver.position, receiver.ply);
            }
        }
        if let Some(parent) = admission.parent_play {
            assert!(
                parent < index,
                "{}: enclosing play must precede its request",
                self.id
            );
            let reached = self
                .trace
                .draws
                .get(parent)
                .expect("enclosing play must be accepted");
            return (&reached.position, reached.ply);
        }
        (self.start, self.ply)
    }
}

fn check_play_position(actual: &Position, expected: &Position, context: std::fmt::Arguments<'_>) {
    if actual == expected {
        return;
    }
    let actual_fen = actual.to_fen();
    let expected_fen = expected.to_fen();
    // The staged convention disregards an en passant target without a legal capture.
    let inactive_target = actual.en_passant_square().is_none()
        && expected.en_passant_square().is_none()
        && actual_fen
            .split_ascii_whitespace()
            .zip(expected_fen.split_ascii_whitespace())
            .enumerate()
            .all(|(field, (actual, expected))| field == 3 || actual == expected);
    assert!(
        inactive_target,
        "{context}: enclosing position {expected_fen}, observed {actual_fen}",
    );
}

fn check_question_trace(question: &Question<'_>, run: &Run, id: &str) {
    check_question_receipts(question, &run.record, &run.trace, id);
}

fn check_question_receipts(question: &Question<'_>, record: &Record, trace: &Trace, id: &str) {
    PlayTrace {
        start: &question.position,
        ply: question.ply,
        below_null: question.below_null,
        record,
        trace,
        id,
    }
    .check();
}

fn check_actual_root_trace(position: &Position, record: &Record, trace: &Trace, id: &str) {
    PlayTrace {
        start: position,
        ply: 0,
        below_null: false,
        record,
        trace,
        id,
    }
    .check();
}

impl Reply<'_> {
    fn check_receipts(
        &self,
        expected: &[(&str, usize)],
        bounds: Option<(i32, i32)>,
        context: &str,
        parent: &receiving::Site,
        path: &[u64],
    ) {
        for (index, ((kind, remaining), (_, attempt))) in
            expected.iter().zip(&self.searches).enumerate()
        {
            let received = self.receiving(index);
            assert_eq!(
                (received.position, received.ply, received.remaining),
                (self.position, parent.ply + 1, *remaining),
                "{context}: {kind} receiving position, ply and depth",
            );
            assert_eq!(
                (
                    received.path.as_slice(),
                    received.below_null,
                    received.selective
                ),
                (path, parent.below_null, parent.selective),
                "{context}: {kind} holds the reply once in the same mode and null scope",
            );
            assert_eq!(
                (
                    attempt.ply,
                    attempt.remaining,
                    attempt.bounds,
                    received.bounds
                ),
                (
                    received.ply,
                    received.remaining,
                    received.bounds,
                    bounds.unwrap_or(received.bounds)
                ),
                "{context}: {kind} receiving bounds and caller agreement",
            );
            if index > 0 {
                let earlier = self.searches.get(index - 1).unwrap().1.exit.unwrap();
                assert_eq!(
                    earlier, attempt.entry,
                    "{context}: work between reply attempts"
                );
            }
        }
    }
}

impl Reply<'_> {
    fn check_writes(
        &self,
        index: usize,
        read: &observer::TableEvent,
        site: &receiving::Site,
        context: &str,
    ) {
        let attempt = self.searches.get(index).unwrap().0;
        let at_site = self
            .run
            .trace
            .sites
            .iter()
            .position(|candidate| std::ptr::eq(candidate, site))
            .unwrap();
        let played_legal_reply = self
            .run
            .trace
            .moves
            .iter()
            .any(|played| played.site == at_site);
        let mut written = 0;
        for write in self.run.record.table.iter().filter(|event| {
            event.attempt == Some(attempt)
                && event.site.hash == read.site.hash
                && event.site.ply == site.ply
                && matches!(event.access, TableAccess::Write { .. })
        }) {
            let TableAccess::Write { offer, offered, .. } = &write.access else {
                unreachable!("only looked at writes");
            };
            if let observer::TableOffer::Search { clock, .. } = offer {
                written += 1;
                assert_eq!(
                    *clock,
                    site.position.halfmove_clock(),
                    "{context}: write clock"
                );
                assert_eq!(
                    offered.depth, read.site.depth,
                    "{context}: offered ordinary depth"
                );
            }
            assert_eq!(
                write.site.depth, read.site.depth,
                "{context}: write at the receiving depth"
            );
            assert_eq!(
                write.plays,
                self.searches.get(index).unwrap().1.exit.unwrap().plays,
                "{context}: write after play"
            );
        }
        assert_eq!(
            written,
            usize::from(played_legal_reply),
            "{context}: ordinary writes from this attempt"
        );
    }
}

fn check_wide_window(
    reply: &Reply<'_>,
    expected: &[(&str, usize)],
    case: &StagedCase,
    context: &str,
) {
    let seen = reply.ordered;
    let parent = reply.run.trace.sites.get(seen.site).unwrap();
    if case["window"] == "-" && !expected.is_empty() {
        let first = reply.receiving(0).bounds;
        match expected.first().unwrap().0 {
            "only" if seen.place == 1 => {
                assert_eq!(
                    first,
                    (-parent.bounds.1, -parent.bounds.0),
                    "{context}: first move receives the parent window"
                );
            }
            "narrow" => {
                assert_eq!(first.1 - first.0, 1, "{context}: ordinary narrow search");
                if expected.len() == 2 {
                    assert_eq!(
                        reply.receiving(1).bounds,
                        (-parent.bounds.1, first.1),
                        "{context}: ordinary wide search, preserving the raised alpha"
                    );
                }
            }
            _ => (),
        }
    }
}

fn check_attempt_charges(reply: &Reply<'_>, charges: &[u64], case: &StagedCase, context: &str) {
    let lookups: Vec<_> = case["lookups"].split(" then ").collect();
    assert_eq!(
        lookups.len(),
        reply.searches.len(),
        "{context}: staged lookup count"
    );
    for (index, (_, attempt)) in reply.searches.iter().enumerate() {
        assert_eq!(
            attempt.exit.unwrap().nodes - attempt.entry.nodes + u64::from(index == 0),
            *charges.get(index).unwrap(),
            "{context}: attempt {} charge",
            index + 1
        );
        reply.tables(index, lookups.get(index).copied(), context);
    }
}

fn check_beta(
    first: &observer::Attempt,
    last: &observer::Attempt,
    beta: i32,
    case: &StagedCase,
    context: &str,
) {
    if case["first-to-beta"] != "-" {
        let score = outcome_score(first);
        let origin = if first.origin == Some(ScoreOrigin::Tablebase) {
            "tablebase"
        } else {
            "not tablebase"
        };
        assert_eq!(
            (relation(-score, beta), band(score), origin),
            (
                case["first-to-beta"],
                case["first-band"],
                case["first-origin"]
            ),
            "{context}: shorter mover score, band and origin",
        );
        let reasons = retry_reasons(-score, beta, first.origin);
        let staged: Vec<_> = case["retried-for"]
            .split('+')
            .filter(|&reason| reason != "-")
            .collect();
        assert_eq!(reasons, staged, "{context}: reason for full search");
        if case["second-to-beta"] != "-" {
            assert_eq!(
                relation(-outcome_score(last), beta),
                case["second-to-beta"],
                "{context}: full mover score"
            );
        }
    }
}

fn retry_reasons(score: i32, beta: i32, origin: Option<ScoreOrigin>) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if score >= beta {
        reasons.push("at-least-beta");
    }
    match band(score) {
        "mate" => reasons.push("mate-band"),
        "tablebase" => reasons.push("tablebase-band"),
        _ => (),
    }
    if origin == Some(ScoreOrigin::Tablebase) {
        reasons.push("tablebase-origin");
    }
    reasons
}

fn check_ending(run: &Run, question: &Question<'_>, played: bool, case: &StagedCase) {
    let id = case.field("id");
    let null_tried = run.trace.sites.iter().any(|site| {
        site.parent == Some(0)
            && site.ply == question.ply
            && site.below_null
            && !question.below_null
    });
    let null = if null_tried {
        if !played { "cuts off" } else { "fails" }
    } else {
        "not tried"
    };
    assert_eq!(
        null, case["null-move"],
        "{id}: null move around the legal replies"
    );
    let ended = if played {
        "its moves"
    } else if null_tried {
        "null move"
    } else {
        match run.origin {
            ScoreOrigin::Tablebase => "probe",
            ScoreOrigin::Terminal => "terminal",
            ScoreOrigin::Unresolved => "table",
            origin @ (ScoreOrigin::Evaluation
            | ScoreOrigin::DrawByRule
            | ScoreOrigin::SecondOccurrence) => {
                unreachable!("{id}: no moves ended a question of origin {origin:?}")
            }
        }
    };
    assert_eq!(ended, case["ended-by"], "{id}: where the question ended");
}

fn parent_table_move(position: &Position, key: MoveKey, id: &str) -> Move {
    position
        .legal_moves()
        .iter()
        .copied()
        .find(|movement| MoveKey::from(movement) == key)
        .unwrap_or_else(|| unreachable!("{id}: illegal physical parent table hint"))
}

fn check_root_entry(memory: &Memory, position: &Position, case: &StagedCase) {
    let id = case.field("id");
    let kept = memory.slot(position);
    let entry = kept.map_or_else(
        || "none".to_owned(),
        |slot| {
            let depth = slot.entry.depth;
            let movement = slot
                .entry
                .movement
                .map(|key| parent_table_move(position, key, id));
            let Some((_, bound)) = slot.entry.score else {
                return format!("remaining {depth}, no score");
            };
            let movement = movement.map_or_else(|| "no move".to_owned(), move_name);
            let bound = match bound {
                TableBound::Upper => "upper",
                TableBound::Lower => "lower",
                TableBound::Exact => "exact",
            };
            let length = slot.clock_and_plies.map_or(0, |(_, length)| length);
            format!("remaining {depth}, {movement}, {bound}, length {length}")
        },
    );
    assert_eq!(entry, case["entry"], "{id}: remembered question");
}

fn check_reply_history(memory: &Memory, position: &Position, case: &StagedCase) {
    let id = case.field("id");
    if case["history-of-the-other-side"] != "not said" {
        let side = other_color(position.side_to_move());
        let expected = history_fields(case["history-of-the-other-side"]);
        for (&name, &value) in &expected {
            assert_eq!(
                history_value(&memory.history, side, name),
                Some(value),
                "{id}: descendant history for {name}"
            );
        }
        let actual = Square::all()
            .map(|square| memory.history.destinations(side, square).len())
            .sum::<usize>();
        assert_eq!(actual, expected.len(), "{id}: descendant history entries");
    }
}

fn check_below_null(run: &Run, null_cases: &[StagedCase], id: &str) {
    for expected in null_cases.iter().filter(|entry| entry["id"] == id) {
        let seen = run
            .trace
            .moves
            .iter()
            .find(|event| {
                let site = run.trace.sites.get(event.site).unwrap();
                site.below_null
                    && site.ply == number(expected["ply"])
                    && site.remaining == number(expected["remaining"])
                    && (-site.bounds.1, -site.bounds.0) == window(expected["window"])
                    && matches_staged_position(&site.position, expected["fen"])
                    && event.place == number(expected["place"])
            })
            .unwrap_or_else(|| {
                unreachable!("{id}: missing move under the null move: {expected:?}")
            });
        let site = run.trace.sites.get(seen.site).unwrap();
        assert_eq!(
            seen.movement,
            move_named(&site.position, expected.field("move"))
        );
        Reply::at(run, seen).check_attempts(
            &attempts(expected["attempts"]),
            Some(window(expected["window"])),
            id,
        );
    }
}

fn check_origin_branch(
    reply: &Reply<'_>,
    question: &Question<'_>,
    traces: &[StagedCase],
    case: &StagedCase,
    context: &str,
) {
    let run = reply.run;
    let chosen = reply.searches.first().unwrap().0;
    let mut branch = Some(reply.receiving(0));
    for point in traces
        .iter()
        .filter(|point| point["id"] == case.field("id") && point["memory"] == case.field("memory"))
    {
        let (position, _) = replay_moves(&question.position.to_fen(), words(point["after"]));
        let parent = branch.take().unwrap();
        let found = if point["ply"] == "2" {
            parent
        } else {
            let parent_index = run
                .trace
                .sites
                .iter()
                .position(|site| std::ptr::eq(site, parent))
                .unwrap();
            run.trace
                .sites
                .iter()
                .find(|site| {
                    site.parent == Some(parent_index)
                        && site.position == position
                        && site.ply == number(point["ply"])
                })
                .unwrap_or_else(|| {
                    unreachable!("{context}: missing receiving table path {point:?}")
                })
        };
        branch = Some(found);
        assert!(
            matches_staged_position(&found.position, point["position"]),
            "{context}"
        );
        let seen = run.record.attempts.get(found.attempt.unwrap()).unwrap();
        assert_eq!(
            (
                found.remaining,
                found.bounds,
                outcome_score(seen),
                origin_name(seen.origin.unwrap())
            ),
            (
                number(point["remaining"]),
                window(point["window"]),
                number(point["score-for-the-side-to-move"]),
                point["origin"]
            ),
            "{context}: receiving table path {point:?}",
        );
    }
    let leaf = branch.unwrap();
    let real = case.field("memory") != "leaf-remembered";
    assert_eq!(
        run.record
            .probe_calls
            .iter()
            .any(|event| event.attempt == leaf.attempt && event.answered.is_some()),
        real,
        "{context}: real probe at the leaf"
    );
    assert_eq!(
        run.record.attempts.get(chosen).unwrap().origin == Some(ScoreOrigin::Tablebase),
        real,
        "{context}"
    );
}

fn check_refusal_location(run: &Run, question: &Question<'_>, case: &StagedCase) {
    let id = case.field("id");
    let admission = run.trace.admissions.last().unwrap();
    assert_eq!(
        (
            u64::try_from(run.trace.admissions.len()).unwrap(),
            admission.charged
        ),
        (number(case["refused-play"]), run.nodes),
        "{id}: refused admission and charge",
    );
    let (name, kind) = case["where"].split_once(", ").unwrap();
    if kind == "the move itself" {
        assert_eq!(
            admission.site,
            Some(0),
            "{id}: refusal must precede the reply search"
        );
        assert_eq!(
            admission.movement,
            move_named(&question.position, name),
            "{id}"
        );
        return;
    }
    let ordered = root_ordered(run, &question.position, name);
    let reply = Reply::at(run, ordered);
    let index = usize::from(kind == "full");
    let expected = if index == 0 {
        vec![("shorter", question.remaining - 2)]
    } else {
        vec![
            ("shorter", question.remaining - 2),
            ("full", question.remaining - 1),
        ]
    };
    reply.check_attempts(
        &expected,
        Some((-question.window.1, -question.window.0)),
        id,
    );
    let (_, stopped) = *reply.searches.get(index).unwrap();
    assert_eq!(
        stopped.outcome,
        Some(Outcome::Interrupted),
        "{id}: error must unwind this attempt"
    );
    assert_eq!(
        stopped.entry.nodes == run.nodes,
        case["first-of-its-attempt"] == "yes",
        "{id}: first play in attempt"
    );
    check_refused_attempt(
        &run.trace,
        &run.record,
        reply.searches.get(index).unwrap().0,
        Some(case["first-of-its-attempt"] == "yes"),
        id,
    );
}

fn check_refused_attempt(
    trace: &Trace,
    record: &Record,
    named: usize,
    first: Option<bool>,
    id: &str,
) {
    let refusal = trace.admissions.last().unwrap();
    assert!(
        std::iter::successors(refusal.attempt, |&attempt| record
            .attempts
            .get(attempt)
            .unwrap()
            .parent)
        .any(|attempt| attempt == named),
        "{id}: refusal outside the open named attempt",
    );
    if let Some(first) = first {
        let first_request =
            record.attempts.get(named).unwrap().entry.asks == trace.admissions.len() - 1;
        assert_eq!(
            first_request, first,
            "{id}: first request inside the named attempt",
        );
    }
}

fn check_error_location(run: &Run, question: &Question<'_>, case: &StagedCase, id: &str) {
    let (site, failed_at) = *run.trace.errors.first().unwrap();
    assert!(
        matches_staged_position(&failed_at, case.field("unreadable-position")),
        "{id}: failing position"
    );
    let ordered = root_ordered(run, &question.position, case.field("error-at-move"));
    let reply = Reply::at(run, ordered);
    let full = case.field("attempt") == "full";
    let mut expected = vec![("shorter", question.remaining - 2)];
    if full {
        expected.push(("full", question.remaining - 1));
    }
    reply.check_attempts(
        &expected,
        Some((-question.window.1, -question.window.0)),
        id,
    );
    assert_eq!(
        reply.searches.get(usize::from(full)).unwrap().1.outcome,
        Some(Outcome::Tablebase),
        "{id}"
    );
    let reached = reply.receiving(usize::from(full));
    let mut ancestor = site;
    assert!(
        std::iter::from_fn(|| {
            let site = ancestor.map(|index| run.trace.sites.get(index).unwrap())?;
            ancestor = site.parent;
            Some(site)
        })
        .any(|site| std::ptr::eq(site, reached)),
        "{id}: probe failed inside the named attempt"
    );
}

fn check_root_refusal(trace: &Trace, record: &Record, case: &StagedCase) -> Option<usize> {
    let id = case.field("name");
    let refusal = trace.admissions.last().unwrap();
    assert_eq!(
        (move_name(refusal.movement).as_str(), refusal.ply),
        (
            case.field("refused-move"),
            number(case.field("refused-ply"))
        ),
        "{id}: refused move and ply",
    );
    let (reducing, _) = replay_moves(case.field("fen"), words(case.field("reducing-line")));
    assert!(matches_staged_position(
        &reducing,
        case.field("reducing-position")
    ));
    let mut ancestor = refusal.site;
    let site = std::iter::from_fn(|| {
        let index = ancestor?;
        ancestor = trace.sites.get(index).unwrap().parent;
        Some(index)
    })
    .find(|&index| trace.sites.get(index).unwrap().position == reducing)
    .unwrap_or_else(|| unreachable!("{id}: refused outside the reducing position"));
    let parent = trace.sites.get(site).unwrap();
    assert_eq!(
        (parent.ply, parent.remaining),
        (
            number(case.field("reducing-ply")),
            number(case.field("reducing-remaining"))
        ),
        "{id}: reducing position ply and depth",
    );
    let move_to_reduce = move_named(&reducing, case.field("reduced-move"));
    if case.field("where") == "the reduced move itself" {
        assert_eq!(
            (refusal.movement, refusal.from),
            (move_to_reduce, reducing),
            "{id}"
        );
        return None;
    }
    let reduced = trace
        .moves
        .iter()
        .rev()
        .find(|event| event.site == site && event.movement == move_to_reduce)
        .unwrap();
    Some(check_root_attempts(
        trace,
        record,
        case,
        (site, reduced),
        &reducing,
    ))
}

fn check_root_attempts(
    trace: &Trace,
    record: &Record,
    case: &StagedCase,
    (site, reduced): (usize, &OrderedMove),
    reducing: &Position,
) -> usize {
    let id = case.field("name");
    let refusal = trace.admissions.last().unwrap();
    let reply = reducing.play(reduced.movement).unwrap();
    let receiving: Vec<_> = trace
        .sites
        .iter()
        .filter(|child| {
            child.parent == Some(site)
                && child.admission == Some(usize::try_from(reduced.charged).unwrap())
        })
        .collect();
    let attempt = usize::from(case.field("where").contains("full"));
    assert_eq!(receiving.len(), attempt + 1, "{id}");
    let mut stopped = None;
    for (index, child) in receiving.into_iter().enumerate() {
        let remaining = if index == 0 {
            "shorter-remaining"
        } else {
            "full-remaining"
        };
        assert_eq!(
            (child.position, child.ply, child.remaining),
            (
                reply,
                number(case.field("reply-ply")),
                number(case.field(remaining))
            ),
            "{id}: receiving position, ply and depth",
        );
        let attempt_index = child.attempt.unwrap();
        let recorded = record.attempts.get(attempt_index).unwrap();
        if index == attempt {
            stopped = Some(attempt_index);
            assert_eq!(
                recorded.outcome,
                Some(Outcome::Interrupted),
                "{id}: refused in this attempt"
            );
            assert!(
                !case.field("where").contains("first") || recorded.entry.nodes == refusal.charged,
                "{id}: the first play in the attempt was refused",
            );
        }
    }
    check_refused_attempt(
        trace,
        record,
        stopped.unwrap(),
        case.field("where").contains("first").then_some(true),
        id,
    );
    stopped.unwrap()
}

fn check_lookup(
    position: &Position,
    expected: &str,
    movement: Option<MoveKey>,
    cutoff: Option<i32>,
    context: &str,
) {
    match expected {
        "nothing" => assert!(
            movement.is_none() && cutoff.is_none(),
            "{context}: the lookup should miss"
        ),
        "score" => assert!(cutoff.is_some(), "{context}: expected a remembered return"),
        name => {
            let movement_wanted = move_named(position, name.strip_prefix("move ").unwrap());
            assert!(
                movement == Some(MoveKey::from(&movement_wanted)) && cutoff.is_none(),
                "{context}: expected {name}"
            );
        }
    }
}

#[test]
fn discovered_and_castling_checks_receive_the_ordinary_depth() {
    let selected: Vec<_> = cases(corpus!("questions"))
        .filter(|case| {
            case.field("id").starts_with("discovered-check")
                || case.field("id").starts_with("castling-that-checks")
        })
        .collect();
    assert_eq!(
        selected.len(),
        4,
        "E3 selection: discovered and castling checks"
    );
    for case in selected {
        let id = case.field("id");
        let mut question = Question::new(&case, None);
        let mut memory = arrange(&mut question, &case);
        let run = ask(&question, &mut memory, &[], u64::MAX);
        let expected = cases(include_str!(
            "../../tests/staged/iteration_20_futility/moves.tsv"
        ))
        .find(|entry| entry["id"] == id && entry["place"] == "4")
        .unwrap();
        assert_eq!(expected.field("refused-by"), "gives-check", "{id}");
        let ordered = root_ordered(&run, &question.position, expected.field("move"));
        let reply = Reply::at(&run, ordered);
        assert!(reply.position.is_in_check(), "{id}: checked reply");
        check_move(&run, ordered, &expected);
        check_parent_result(&run, &question, &memory, id);
        check_question_trace(&question, &run, id);
    }
}

fn check_last_play(position: &Position, case: &StagedCase, refused: &Record, attempt: usize) {
    let last_finished: u8 = number(case.field("last-finished-depth"));
    let limit: u64 = number(case.field("nodes"));
    let mut continued_trace = None;
    let mut continued_depths = 0;
    let (_, record, _) = root_search(position, true, last_finished + 1, NonZeroU8::MIN, limit + 1)
        .inspect(|_| continued_depths += 1)
        .last()
        .map(|(result, record, mut trace)| {
            if result.is_none() {
                continued_trace = Some(std::mem::take(&mut trace));
            }
            (result, record, trace)
        })
        .unwrap();
    let stopped = refused.attempts.get(attempt).unwrap();
    let resumed = record.attempts.get(attempt).unwrap();
    let id = case.field("name");
    assert_eq!(
        resumed.entry, stopped.entry,
        "{id}: entry before the last play"
    );
    assert_eq!(
        resumed.exit.unwrap().nodes,
        stopped.exit.unwrap().nodes + 1,
        "{id}: only one play remains in this attempt"
    );
    assert!(
        matches!(resumed.outcome, Some(Outcome::Score(_))),
        "{id}: the last play completes the attempt"
    );
    if let Some(trace) = &continued_trace {
        check_actual_root_trace(position, &record, trace, id);
    }
    assert_eq!(
        continued_depths,
        last_finished + 1,
        "{id}: continuation reached the interrupted depth"
    );
}

fn check_adjustment<'a>(reply: &Reply<'a>, length: u8, context: &str) -> &'a receiving::Adjustment {
    let adjustment = reply
        .run
        .trace
        .adjustments
        .get(&reply.play)
        .expect("a finished play did not apply its length");
    assert_eq!(
        (adjustment.position, adjustment.after),
        (reply.position, length),
        "{context}: length at the played position"
    );
    adjustment
}

impl Reply<'_> {
    fn parent_return(&self, context: &str) -> &ReturnedMove {
        self.run
            .trace
            .returned
            .iter()
            .find(|event| {
                event.site == self.ordered.site && event.movement == self.ordered.movement
            })
            .unwrap_or_else(|| unreachable!("{context}: the parent move returned no answer"))
    }

    fn check_parent_return(&self, returned: &ReturnedMove, context: &str) {
        let last = self.searches.last().unwrap().1;
        let adjustment = check_adjustment(self, returned.length, context);
        assert_eq!(
            (
                returned.score,
                Some(returned.origin),
                Some(&returned.variation)
            ),
            (
                outcome_score(last),
                last.origin,
                self.receiving(self.searches.len() - 1).variation.as_ref()
            ),
            "{context}: only the last score, origin and variation stand",
        );
        let longest = self
            .searches
            .iter()
            .map(|(_, attempt)| attempt.plies_before_reset.unwrap())
            .max()
            .unwrap();
        let length = if self.position.halfmove_clock() == 0 {
            0
        } else {
            longest + 1
        };
        assert_eq!(
            (usize::from(adjustment.before), usize::from(returned.length)),
            (longest, length),
            "{context}: max of attempts with the move applied once"
        );
    }
}

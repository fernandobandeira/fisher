#![cfg(test)]

mod syzygy;
pub(super) mod table_size;

use super::*;

const HANG_TIMEOUT: Duration = Duration::from_secs(30);

#[test]
fn interrupt_inside_the_depth_discards_it() -> std::io::Result<()> {
    use std::{io, sync::mpsc, thread};

    let (at_node, reached) = mpsc::channel();
    let (resume, may_resume) = mpsc::channel();
    let interrupt = Arc::new(AtomicBool::new(false));
    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position: puzzle().map_err(io::Error::other)?,
        limits: Limits {
            depth: Some(2),
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::clone(&interrupt),
        started: Instant::now(),
    };
    let expected = request.position.legal_moves().into_iter().next();
    assert_eq!(move_text(expected).as_deref(), Some("c5b4"));
    let worker = thread::spawn(move || {
        let mut reports = Vec::new();
        let mut interrupt_checks = 0;
        let entered = search_with_elapsed_time(
            &mut crate::Game::default(),
            &request,
            &mut |report| reports.push(report),
            &Instant::now,
            &mut || {
                interrupt_checks += 1;
                if interrupt_checks == 15 {
                    assert!(at_node.send(()).is_ok());
                    assert!(may_resume.recv_timeout(HANG_TIMEOUT).is_ok());
                }
            },
            2,
        );
        (interrupt_checks, entered, reports)
    });
    reached
        .recv_timeout(HANG_TIMEOUT)
        .map_err(io::Error::other)?;
    interrupt.store(true, Ordering::Relaxed);
    resume.send(()).map_err(io::Error::other)?;
    let (interrupt_checks, entered, reports) = worker
        .join()
        .map_err(|_| io::Error::other("search thread died"))?;
    assert_eq!(interrupt_checks, 15);
    assert_eq!(entered, 14);
    assert_eq!(reports, [SearchReport::BestMove(expected, None)]);
    Ok(())
}

fn puzzle() -> Result<Position, rules::FenError> {
    Position::from_fen("5r1k/pp4pp/5p2/1BbQp1r1/7K/7P/1PP3P1/3R3R b - - 3 26")
}

/// The evaluation a check's expected scores assume (fisher-b2e.3): the
/// material count fisher evaluates by today, or `PeSTO`'s piece-square
/// tables, which fisher-b2e.4 brings in (fisher-r6y D162 to D166). A check
/// whose scores depend on it runs with `MaterialCount`, and its successor,
/// ignored until fisher-b2e.4, runs the same body with `PieceSquareTables`.
/// fisher-b2e.4 removes the `ignore` of each successor and deletes the check
/// it replaces (expectations/piece-square-tables/README.md, "Activation").
#[derive(Clone, Copy)]
enum Evaluation {
    MaterialCount,
    PieceSquareTables,
}

/// A root whose scores the checks pin: its position, and the score of the
/// first variation at each depth from 1 that the checks reach.
#[derive(Clone, Copy)]
struct Root {
    position: Position,
    scores: &'static [Score],
}

/// The root with one legal move (fisher-b2e.3): Black's king on h8 can go
/// only to h7, and after it none of White's 18 moves gives a capture, a
/// promotion or a check, so nothing is tried past the horizon at depths 1
/// and 2. Depth 1 plays the one move and depth 2 plays it and the 18
/// replies, every one of them whatever the evaluation and the order of
/// moves: 1 and 20 since the `go`. White to move, with the board mirrored
/// and the colors swapped (`8/8/3r2p1/8/8/8/5k2/7K w`), gives the same
/// counts and the same scores.
///
/// The counts and scores come from expectations/searchmoves/reference.py
/// `--past-the-horizon`, run under each `--evaluation` on 2026-12-05: depth
/// 1 plays 1 move, depth 2 19, depth 3 64 and depth 4 1027, the same under
/// both. The scores at depths 1 to 4 are cp -600, -600, -600 and mate -2
/// (h8h7 d3d6 h7h8 d6h6) by the material count, and cp -651, -671, -684 and
/// the same mate under the tables.
///
/// It replaces the blocked pawns, `4k3/8/8/p7/P7/8/8/4K3`, whose depth 2
/// of 14 moves holds by the material count alone: every reply scores 0
/// there, so the first one cuts off. Under the tables the replies score
/// apart, and the total depends on the order of moves (19 or 23 since the
/// `go`, as fisher-b2e.3 found for expectations/uci/startpos-depth-2.uci).
fn one_reply(color: Color, evaluation: Evaluation) -> Root {
    let fen = match color {
        Color::White => "8/8/3r2p1/8/8/8/5k2/7K w - - 0 1",
        Color::Black => "7k/5K2/8/8/8/3R2P1/8/8 b - - 0 1",
    };
    const MATED_AT_PLY_FOUR: Score = Score::Mate {
        plies: 4,
        winning: false,
    };
    Root {
        position: Position::from_fen(fen).unwrap_or_else(|error| unreachable!("{fen}: {error}")),
        scores: match evaluation {
            Evaluation::MaterialCount => &[
                Score::Centipawns(-600),
                Score::Centipawns(-600),
                Score::Centipawns(-600),
                MATED_AT_PLY_FOUR,
            ],
            Evaluation::PieceSquareTables => &[
                Score::Centipawns(-651),
                Score::Centipawns(-671),
                Score::Centipawns(-684),
                MATED_AT_PLY_FOUR,
            ],
        },
    }
}

/// The root with one legal move's totals since the `go` at depths 1 and 2,
/// and the most moves plain minimax plays at depths 3 and 4.
const ONE_REPLY_TOTALS: [u64; 2] = [1, 20];
const ONE_REPLY_PLAIN_MINIMAX: [u64; 2] = [64, 1027];

/// The starting position at depth 1, where every root move is played and
/// nothing past the horizon: cp 0 by the material count, and cp 36 (g1f3
/// alone) under the tables (expectations/searchmoves/reference.py
/// `--past-the-horizon`, each `--evaluation`).
fn starting(evaluation: Evaluation) -> Root {
    Root {
        position: Position::starting(),
        scores: match evaluation {
            Evaluation::MaterialCount => &[Score::Centipawns(0)],
            Evaluation::PieceSquareTables => &[Score::Centipawns(36)],
        },
    }
}

/// A puzzle whose best move changes from depth 1 to depth 2 once the search
/// looks past the horizon, for the checks of `puzzle` that need it there
/// (fisher-qd7). Chosen by the check author against the reference past the
/// horizon in the tests of `search` (`print`, with and without cutoffs) and
/// reference.py `--past-the-horizon`. Black to move, and after any root
/// move White has no capture and is not in check, so depth 1 plays the 15
/// legal moves and nothing past the horizon either way: b5a4 alone best, cp
/// 300. Past the horizon, depth 2 answers b5a4 with Ng5f7+, which forks the
/// king and the rook, and d8d3 alone is best, cp 100; the reference without
/// cutoffs plays 647 moves there. Today's search, which stops at the
/// horizon, keeps b5a4 at depth 2.
///
/// Under `PeSTO`'s tables (fisher-b2e.3; reference.py `--past-the-horizon
/// --evaluation=tables`, 2026-12-05) the same moves are best and the counts
/// are the same: b5a4 alone at cp 337 to depth 1, d8d3 alone at cp 103 to
/// depth 2, with a4c5 the one reply that holds White to cp -103.
fn fork() -> Result<Position, rules::FenError> {
    Position::from_fen("3r3k/6p1/8/1p4N1/N7/3P4/8/7K b - - 0 1")
}

/// The fork's scores to depths 1 and 2, and the replies to d8d3 that score
/// best for White at depth 2, under `evaluation`.
fn fork_values(evaluation: Evaluation) -> ([i32; 2], &'static [&'static str]) {
    match evaluation {
        Evaluation::MaterialCount => ([300, 100], &["a4b2", "a4b6", "a4c5", "g5f7"]),
        Evaluation::PieceSquareTables => ([337, 103], &["a4c5"]),
    }
}

/// The fork's first finished depth, the same whether the search stops at
/// the horizon or looks past it.
fn assert_fork_depth_one(
    report: &SearchReport,
    evaluation: Evaluation,
) -> Result<(), Box<dyn std::error::Error>> {
    let SearchReport::FinishedDepth(report) = report else {
        return Err(format!("unexpected depth report: {report:?}").into());
    };
    assert_eq!(report.depth, 1);
    assert_eq!(report.nodes, 15);
    let [(score, moves)] = report.variations.as_slice() else {
        return Err("expected one variation".into());
    };
    let ([at_one, _], _) = fork_values(evaluation);
    assert_eq!(*score, Score::Centipawns(at_one));
    let variation: Vec<_> = moves.iter().copied().map(move_name).collect();
    assert_eq!(variation, ["b5a4"]);
    Ok(())
}

fn move_text(movement: Option<Move>) -> Option<String> {
    movement.map(move_name)
}

fn move_name(movement: Move) -> String {
    format!("{}{}", movement.from(), movement.to())
}

#[test]
fn reports_totals_from_the_start_of_go() -> std::io::Result<()> {
    totals_from_the_start_of_go(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn reports_totals_from_the_start_of_go_under_the_tables() -> std::io::Result<()> {
    totals_from_the_start_of_go(Evaluation::PieceSquareTables)
}

fn totals_from_the_start_of_go(evaluation: Evaluation) -> std::io::Result<()> {
    use std::cell::Cell;

    let root = one_reply(Color::White, evaluation);
    let started = Instant::now();
    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position: root.position,
        limits: Limits {
            infinite: true,
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started,
    };
    let elapsed = Cell::new(Duration::from_millis(2));
    let mut reports = Vec::new();
    let mut node_checks = 0;
    search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |report| {
            reports.push(report);
            elapsed.set(Duration::from_millis(5));
        },
        &|| started + elapsed.get(),
        &mut || node_checks += 1,
        2,
    );

    let [
        SearchReport::FinishedDepth(first),
        SearchReport::FinishedDepth(second),
        SearchReport::BestMove(best_move, ..),
    ] = reports.as_slice()
    else {
        return Err(std::io::Error::other(format!(
            "unexpected reports: {reports:?}"
        )));
    };
    // The frozen schedule in expectations/uci-deepen-until-stop/README.md,
    // on the root with one legal move, whose totals hold past the horizon
    // and under either evaluation.
    let [first_total, second_total] = ONE_REPLY_TOTALS;
    assert_eq!(node_checks, second_total);
    for ((report, depth, nodes, millis), score) in
        [(first, 1, first_total, 2), (second, 2, second_total, 5)]
            .into_iter()
            .zip(root.scores)
    {
        assert_eq!(report.depth, depth);
        assert_eq!(report.nodes, nodes);
        assert_eq!(report.elapsed, Duration::from_millis(millis));
        assert_eq!(
            report.variations.first().map(|&(score, _)| score),
            Some(*score)
        );
    }
    assert_eq!(principal_root_move(second), *best_move);
    Ok(())
}

/// With the same carried memory on both sides, the comparison would miss a
/// count carried within search, which currently starts a fresh count at each
/// depth.
#[test]
fn reports_the_selective_depth_of_each_finished_depth() -> Result<(), Box<dyn std::error::Error>> {
    // At perft position 2 the second search can reach fewer plies than
    // the first. Compare each report with search using the same setup.
    let (fen, _) = include_str!("../../../expectations/perft.epd")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(';'))
        .nth(1)
        .ok_or("missing perft position 2")?;
    let request = SearchRequest {
        position: Position::from_fen(fen.trim())?,
        earlier: Arc::default(),
        requested_variations: NonZeroU8::MIN,
        limits: Limits {
            depth: Some(2),
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    let mut reports = Vec::new();
    try_search(&mut Game::default(), &request, &mut |report, _| {
        reports.push(report);
    })?;

    let [
        SearchReport::FinishedDepth(first),
        SearchReport::FinishedDepth(second),
        SearchReport::BestMove(..),
    ] = reports.as_slice()
    else {
        return Err(format!("unexpected reports: {reports:?}").into());
    };
    let mut table = TranspositionTable::default();
    table.next_go();
    let mut memory = MoveOrderMemory::default();
    for (depth, report) in [(1, first), (2, second)] {
        let (result, _) = minimax_variations_with_tablebase(
            &request.position,
            &request.earlier,
            depth,
            request.requested_variations,
            &mut memory,
            (&mut table, None),
            &mut || false,
        )?;
        let result = result.ok_or("no finished depth")?;
        assert_eq!(report.depth, depth);
        assert_eq!(
            report.selective_depth, result.selective_depth,
            "depth {depth}"
        );
    }
    Ok(())
}

/// `puzzle_keeps_the_last_finished_depth` once the search looks past the
/// horizon, on the fork, whose best move changes from depth 1 to depth 2
/// there. Depth 1 finishes at node 15; the 20th node asked falls inside
/// depth 2, which plays at least its 15 root moves. Depth 2's total lies
/// between 15 + 15 and 15 + 647, the moves the reference without cutoffs
/// plays (D145); its variation starts with d8d3, and its second move, which
/// is the ponder move, is one of the four replies the reference scores
/// best after d8d3 (cp -100 for White): a4b2, a4b6, a4c5 and g5f7. Under
/// the tables the successor expects cp 337, cp 103 and a4c5 alone (`fork`).
#[test]
fn the_fork_keeps_the_last_finished_depth_past_the_horizon()
-> Result<(), Box<dyn std::error::Error>> {
    fork_keeps_the_last_finished_depth(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_fork_keeps_the_last_finished_depth_under_the_tables()
-> Result<(), Box<dyn std::error::Error>> {
    fork_keeps_the_last_finished_depth(Evaluation::PieceSquareTables)
}

fn fork_keeps_the_last_finished_depth(
    evaluation: Evaluation,
) -> Result<(), Box<dyn std::error::Error>> {
    let (reports, checks, entered) = fork_to_depth_two(Some(20))?;
    let Some((SearchReport::BestMove(best_move, ponder_move), [first])) = reports.split_last()
    else {
        return Err(format!("unexpected reports: {reports:?}").into());
    };
    assert_fork_depth_one(first, evaluation)?;
    assert_eq!((checks, entered), (20, 19));
    assert_eq!(move_text(*best_move).as_deref(), Some("b5a4"));
    assert_eq!(*ponder_move, None);

    let (reports, checks, entered) = fork_to_depth_two(None)?;
    let Some((
        SearchReport::BestMove(best_move, ponder_move),
        [first, SearchReport::FinishedDepth(second)],
    )) = reports.split_last()
    else {
        return Err(format!("unexpected reports: {reports:?}").into());
    };
    assert_fork_depth_one(first, evaluation)?;
    assert_eq!((checks, entered), (second.nodes, second.nodes));
    assert_fork_depth_two(second, (*best_move, ponder_move.as_deref()), evaluation)
}

/// The fork's depth 2 past the horizon, and the `bestmove` and ponder move
/// sent from it.
fn assert_fork_depth_two(
    second: &FinishedDepth,
    (best_move, ponder_move): (Option<Move>, Option<&Move>),
    evaluation: Evaluation,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(second.depth, 2);
    assert!((15 + 15..=15 + 647).contains(&second.nodes), "{second:?}");
    let [(score, moves)] = second.variations.as_slice() else {
        return Err("expected one variation".into());
    };
    let ([_, at_two], replies) = fork_values(evaluation);
    assert_eq!(*score, Score::Centipawns(at_two));
    assert_eq!(
        moves.first().copied().map(move_name).as_deref(),
        Some("d8d3")
    );
    assert_eq!(best_move, moves.first().copied());
    let reply = moves
        .get(1)
        .ok_or("depth 2's variation has no second move")?;
    assert!(
        replies.contains(&move_name(*reply).as_str()),
        "{}",
        move_name(*reply)
    );
    assert_eq!(ponder_move, Some(reply));
    Ok(())
}

/// A `go depth 2` at the fork, interrupted before node `interrupt_at` if
/// given: the reports, the node checks and the nodes entered.
fn fork_to_depth_two(
    interrupt_at: Option<u64>,
) -> Result<(Vec<SearchReport>, u64, u64), Box<dyn std::error::Error>> {
    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position: fork()?,
        limits: Limits {
            depth: Some(2),
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    let mut reports = Vec::new();
    let mut checks = 0;
    let entered = search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |report| reports.push(report),
        &|| request.started,
        &mut || {
            checks += 1;
            if interrupt_at == Some(checks) {
                request.interrupt.store(true, Ordering::Relaxed);
            }
        },
        3,
    );
    Ok((reports, checks, entered))
}

#[test]
fn infinite_search_reaches_the_production_depth_cap() -> Result<(), Box<dyn std::error::Error>> {
    let position = Position::from_fen("6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1")?;
    let legal_moves = position.legal_moves();
    assert_eq!(legal_moves.len(), 1);
    let best_move = legal_moves.into_iter().next();
    assert_eq!(move_text(best_move).as_deref(), Some("c3c2"));
    let after_move = best_move.ok_or("expected c3c2")?.play();
    assert_eq!(after_move.legal_moves(), Vec::<Move>::new());

    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position,
        limits: Limits {
            infinite: true,
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    let mut reports = Vec::new();
    search(&mut crate::Game::default(), request, &mut |report| {
        reports.push(report)
    });
    let Some((last, depths)) = reports.split_last() else {
        return Err("search reported nothing".into());
    };
    assert_eq!(depths.len(), 255);
    for (depth, report) in (1..=255).zip(depths) {
        let SearchReport::FinishedDepth(report) = report else {
            return Err(format!("unexpected depth report: {report:?}").into());
        };
        assert_eq!(report.depth, depth);
        assert_eq!(report.nodes, u64::from(depth));
    }
    assert_eq!(*last, SearchReport::BestMove(best_move, None));
    Ok(())
}

#[test]
fn node_limit_counts_entries_even_when_a_depth_is_interrupted() {
    node_limit_counts_entries(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn node_limit_counts_entries_under_the_tables() {
    node_limit_counts_entries(Evaluation::PieceSquareTables);
}

fn node_limit_counts_entries(evaluation: Evaluation) {
    // The boundaries of expectations/uci-depth-and-nodes/README.md, moved
    // from the starting position's 20 and 79 to the blocked pawns' 5 and
    // 19, as go-nodes.uci was (expectations/past-the-horizon/README.md),
    // then to the root with one legal move's 1 and 20 (fisher-b2e.3). Its
    // depth 1 has one node, so no limit falls inside it here; the puzzle's
    // limit of 14 below does.
    let root = one_reply(Color::White, evaluation);
    for (limit, totals) in [
        (0, &[][..]),
        (1, &[1][..]),
        (2, &[1][..]),
        (19, &[1][..]),
        (20, &[1, 20][..]),
    ] {
        let (entered, reports) = run_with_limits(
            root.position,
            Limits {
                nodes: Some(limit),
                ..Limits::default()
            },
            3,
        );
        assert_eq!(entered, limit);
        assert_reports(&reports, totals, root);
    }
}

#[test]
fn depth_is_clamped_before_narrowing() {
    depth_is_clamped(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn depth_is_clamped_under_the_tables() {
    depth_is_clamped(Evaluation::PieceSquareTables);
}

fn depth_is_clamped(evaluation: Evaluation) {
    for depth in [3, 256, u64::MAX] {
        let root = one_reply(Color::White, evaluation);
        let (entered, reports) = run_with_limits(
            root.position,
            Limits {
                depth: Some(depth),
                ..Limits::default()
            },
            2,
        );
        assert_eq!(entered, 20, "go depth {depth}");
        assert_reports(&reports, &ONE_REPLY_TOTALS, root);
    }
}

#[test]
fn the_first_limit_reached_ends_search() {
    first_limit_reached(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_first_limit_reached_ends_search_under_the_tables() {
    first_limit_reached(Evaluation::PieceSquareTables);
}

fn first_limit_reached(evaluation: Evaluation) {
    for (depth, nodes) in [(1, 20), (2, 1)] {
        let root = one_reply(Color::White, evaluation);
        let (entered, reports) = run_with_limits(
            root.position,
            Limits {
                depth: Some(depth),
                nodes: Some(nodes),
                ..Limits::default()
            },
            3,
        );
        assert_eq!(entered, 1);
        assert_reports(&reports, &[1], root);
    }
}

#[test]
fn node_limit_before_the_first_finished_depth_uses_the_first_legal_move()
-> Result<(), rules::FenError> {
    let position = puzzle()?;
    let (entered, reports) = run_with_limits(
        position,
        Limits {
            nodes: Some(14),
            ..Limits::default()
        },
        2,
    );
    assert_eq!(entered, 14);
    assert_reports(
        &reports,
        &[],
        Root {
            position,
            scores: &[],
        },
    );
    Ok(())
}

#[test]
fn zero_limits_enter_no_nodes() -> Result<(), rules::FenError> {
    let position = Position::from_fen("7k/8/5K1Q/8/8/8/8/8 b - - 0 1")?;
    for limits in [
        Limits {
            depth: Some(0),
            ..Limits::default()
        },
        Limits {
            nodes: Some(0),
            ..Limits::default()
        },
    ] {
        let (entered, reports) = run_with_limits(position, limits, 2);
        assert_eq!(entered, 0);
        assert_eq!(reports.len(), 1);
        let [SearchReport::BestMove(best_move, ..)] = reports.as_slice() else {
            unreachable!("expected one best move")
        };
        assert_eq!(move_text(*best_move).as_deref(), Some("h8g8"));
    }
    Ok(())
}

#[test]
fn zero_depth_reports_a_terminal_root() -> Result<(), rules::FenError> {
    let position = Position::from_fen("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1")?;
    let (entered, reports) = run_with_limits(
        position,
        Limits {
            depth: Some(0),
            ..Limits::default()
        },
        2,
    );
    assert_eq!(entered, 0);
    assert_eq!(
        reports,
        [
            SearchReport::FinishedDepth(FinishedDepth {
                depth: 0,
                selective_depth: 0,
                nodes: 0,
                elapsed: Duration::ZERO,
                terminal_score: Some(Score::Mate {
                    plies: 0,
                    winning: false,
                }),
                variations: Vec::new(),
            }),
            SearchReport::BestMove(None, None),
        ]
    );
    Ok(())
}

fn run_with_limits(position: Position, limits: Limits, depth_cap: u8) -> (u64, Vec<SearchReport>) {
    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position,
        limits,
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    let zero_limit = request.limits.nodes == Some(0) || request.limits.depth == Some(0);
    let mut reports = Vec::new();
    let entered = search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |report| reports.push(report),
        &|| request.started,
        &mut || assert!(!zero_limit, "zero limit asked for node entry"),
        depth_cap,
    );
    (entered, reports)
}

/// The finished depths have `totals` since the `go`, and the scores of
/// `root` at each; the best move is the principal variation's first move,
/// or the first legal move with no finished depth.
fn assert_reports(reports: &[SearchReport], totals: &[u64], root: Root) {
    let Some((SearchReport::BestMove(best_move, ..), depths)) = reports.split_last() else {
        unreachable!("expected depth reports and a best move")
    };
    assert_eq!(depths.len(), totals.len());
    let mut expected_move = root.position.legal_moves().into_iter().next();
    for ((depth, nodes), report) in (1..).zip(totals).zip(depths) {
        let SearchReport::FinishedDepth(report) = report else {
            unreachable!("expected a depth report")
        };
        assert_eq!(report.depth, depth);
        assert_eq!(report.nodes, *nodes);
        assert_eq!(
            report.variations.first().map(|&(score, _)| score),
            root.scores.get(usize::from(depth) - 1).copied(),
            "depth {depth}"
        );
        expected_move = principal_root_move(report);
    }
    assert_eq!(*best_move, expected_move);
}

fn principal_root_move(depth: &FinishedDepth) -> Option<Move> {
    depth
        .variations
        .first()
        .and_then(|(_, moves)| moves.first())
        .copied()
}

mod clocks;
mod movetime;

mod pondering;

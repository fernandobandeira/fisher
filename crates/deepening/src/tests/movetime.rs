#![cfg(test)]

use std::cell::{Cell, RefCell};

use super::*;

fn timed_request(position: Position, millis: u64, infinite: bool) -> SearchRequest {
    SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position,
        limits: Limits {
            movetime: Some(Duration::from_millis(millis)),
            infinite,
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    }
}

#[test]
fn expired_before_depth_one_returns_first_legal_move() -> Result<(), rules::FenError> {
    let replacement = Position::from_fen("7k/8/5K2/6Q1/8/8/8/8 b - - 0 1")?;
    for (position, millis, elapsed, infinite) in [
        (Position::starting(), 50, 40, false),
        (Position::starting(), 0, 0, false),
        (Position::starting(), 10, 0, false),
        (Position::starting(), 50, 40, true),
        (puzzle()?, 0, 0, false),
        (replacement, 0, 0, false),
    ] {
        let request = timed_request(position, millis, infinite);
        let mut reports = Vec::new();
        let mut checks = 0;
        search_with_elapsed_time(
            &mut crate::Game::default(),
            &request,
            &mut |event| reports.push(event),
            &|| request.started + Duration::from_millis(elapsed),
            &mut || checks += 1,
            3,
        );
        assert_eq!(checks, 0);
        assert_eq!(
            reports,
            [SearchReport::BestMove(
                position.legal_moves().into_iter().next(),
                None
            )]
        );
    }
    Ok(())
}

#[test]
fn eleven_milliseconds_allows_a_node_at_zero_elapsed() {
    let position = Position::starting();
    let request = timed_request(position, 11, false);
    let mut reports = Vec::new();
    let mut checks = 0;
    search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |event| reports.push(event),
        &|| request.started,
        &mut || {
            checks += 1;
            request.interrupt.store(checks == 2, Ordering::Relaxed);
        },
        3,
    );
    assert_eq!(checks, 2);
    assert_eq!(
        reports,
        [SearchReport::BestMove(
            position.legal_moves().into_iter().next(),
            None
        )]
    );
}

/// On the fork of `fork`, whose depth 1 plays its 15 legal moves whether the
/// search stops at the horizon or looks past it (fisher-qd7). The clock is
/// read every 20 nodes and at each finished depth; node 20 falls inside
/// depth 2.
#[test]
fn expiry_or_interrupt_inside_depth_two_keeps_the_puzzle_move()
-> Result<(), Box<dyn std::error::Error>> {
    expiry_or_interrupt_inside_depth_two(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn expiry_or_interrupt_inside_depth_two_keeps_the_puzzle_move_under_the_tables()
-> Result<(), Box<dyn std::error::Error>> {
    expiry_or_interrupt_inside_depth_two(Evaluation::PieceSquareTables)
}

fn expiry_or_interrupt_inside_depth_two(
    evaluation: Evaluation,
) -> Result<(), Box<dyn std::error::Error>> {
    for interrupt_first in [false, true] {
        let request = timed_request(fork()?, 50, false);
        let elapsed = Cell::new(39);
        let checks = Cell::new(0);
        let readings = RefCell::new(Vec::new());
        let mut reports = Vec::new();
        let entered = run_search::<20>(
            &mut crate::Game::default(),
            &request,
            &mut |event| reports.push(event),
            &|| {
                readings.borrow_mut().push(checks.get());
                request.started + Duration::from_millis(elapsed.get())
            },
            &mut || {
                checks.set(checks.get() + 1);
                if checks.get() == 20 {
                    if interrupt_first {
                        request.interrupt.store(true, Ordering::Relaxed);
                    } else {
                        elapsed.set(40);
                    }
                }
            },
            SearchLimits::new(&request, 3),
        );
        assert_eq!(checks.get(), 20);
        assert_eq!(entered, 19);
        let expected_readings = if interrupt_first {
            &[0, 15, 15][..]
        } else {
            &[0, 15, 15, 20][..]
        };
        assert_eq!(readings.into_inner(), expected_readings);
        let [
            depth @ SearchReport::FinishedDepth(first),
            SearchReport::BestMove(best_move, ..),
        ] = reports.as_slice()
        else {
            return Err(format!("unexpected reports: {reports:?}").into());
        };
        assert_fork_depth_one(depth, evaluation)?;
        assert_eq!(first.elapsed, Duration::from_millis(39));
        assert_eq!(move_text(*best_move).as_deref(), Some("b5a4"));
    }
    Ok(())
}

/// On the root with one legal move (`one_reply`), whose depth 2 ends at
/// node 20 whether the search stops at the horizon or looks past it, and
/// under either evaluation; node 22 is the second of depth 3, as node 21
/// was on the blocked pawns (fisher-qd7, fisher-b2e.3).
#[test]
fn expiry_inside_depth_three_keeps_the_second_variation() -> std::io::Result<()> {
    expiry_inside_depth_three(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn expiry_inside_depth_three_keeps_the_second_variation_under_the_tables() -> std::io::Result<()> {
    expiry_inside_depth_three(Evaluation::PieceSquareTables)
}

fn expiry_inside_depth_three(evaluation: Evaluation) -> std::io::Result<()> {
    let root = one_reply(Color::White, evaluation);
    let request = timed_request(root.position, 50, false);
    let elapsed = Cell::new(2);
    let mut reports = Vec::new();
    let mut checks = 0;
    let entered = run_search::<22>(
        &mut crate::Game::default(),
        &request,
        &mut |event| {
            reports.push(event);
            elapsed.set(5);
        },
        &|| request.started + Duration::from_millis(elapsed.get()),
        &mut || {
            checks += 1;
            if checks == 22 {
                elapsed.set(40);
            }
        },
        SearchLimits::new(&request, 3),
    );
    assert_eq!(checks, 22);
    assert_eq!(entered, 21);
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
    assert_depth(root, first, (1, 1, 2));
    assert_depth(root, second, (2, 20, 5));
    assert_eq!(principal_root_move(second), *best_move);
    Ok(())
}

#[test]
fn expiry_after_a_root_move_does_not_report_an_unfinished_depth() -> std::io::Result<()> {
    expiry_after_a_root_move(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn expiry_after_a_root_move_does_not_report_an_unfinished_depth_under_the_tables()
-> std::io::Result<()> {
    expiry_after_a_root_move(Evaluation::PieceSquareTables)
}

fn expiry_after_a_root_move(evaluation: Evaluation) -> std::io::Result<()> {
    let mut request = timed_request(Position::starting(), 50, false);
    request.requested_variations = NonZeroU8::new(3).ok_or(std::io::ErrorKind::InvalidInput)?;
    let elapsed = Cell::new(3);
    let mut reports = Vec::new();
    let mut checks = 0;

    // Published starting-position perft gives 20 moves. After the 20
    // depth-1 nodes, the first root move and its 20 replies use at least 21
    // more, and more once the search looks past the horizon (fisher-qd7).
    // Expire inside depth 2, with only part of it searched.
    let entered = run_search::<42>(
        &mut crate::Game::default(),
        &request,
        &mut |report| reports.push(report),
        &|| request.started + Duration::from_millis(elapsed.get()),
        &mut || {
            checks += 1;
            if checks == 42 {
                elapsed.set(40);
            }
        },
        SearchLimits::new(&request, 3),
    );

    assert_eq!(checks, 42);
    assert_eq!(entered, 41);
    let [
        SearchReport::FinishedDepth(first),
        SearchReport::BestMove(best_move, ..),
    ] = reports.as_slice()
    else {
        return Err(std::io::Error::other(format!(
            "unexpected reports: {reports:?}"
        )));
    };
    assert_starting_depth(evaluation, first, 20, 3);
    assert_eq!(first.variations.len(), 3);
    assert_eq!(principal_root_move(first), *best_move);
    Ok(())
}

#[test]
fn largest_movetime_survives_thirty_nine_milliseconds() -> std::io::Result<()> {
    largest_movetime(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn largest_movetime_survives_thirty_nine_milliseconds_under_the_tables() -> std::io::Result<()> {
    largest_movetime(Evaluation::PieceSquareTables)
}

fn largest_movetime(evaluation: Evaluation) -> std::io::Result<()> {
    let request = timed_request(Position::starting(), u64::MAX, false);
    let mut reports = Vec::new();
    let mut checks = 0;
    search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |event| {
            reports.push(event);
            request.interrupt.store(true, Ordering::Relaxed);
        },
        &|| request.started + Duration::from_millis(39),
        &mut || checks += 1,
        3,
    );
    assert_eq!(checks, 20);
    let [
        SearchReport::FinishedDepth(first),
        SearchReport::BestMove(best_move, ..),
    ] = reports.as_slice()
    else {
        return Err(std::io::Error::other(format!(
            "unexpected reports: {reports:?}"
        )));
    };
    assert_starting_depth(evaluation, first, 20, 39);
    assert_eq!(principal_root_move(first), *best_move);
    Ok(())
}

/// The starting position's depth 1.
fn assert_starting_depth(evaluation: Evaluation, report: &FinishedDepth, nodes: u64, millis: u64) {
    assert_depth(starting(evaluation), report, (1, nodes, millis));
}

/// A finished depth of `root` with its score there, and a variation of
/// `depth` legal moves: at the starting position at depth 1, and at the
/// root with one legal move at depths 1 and 2, nothing is played past the
/// horizon.
fn assert_depth(root: Root, report: &FinishedDepth, (depth, nodes, millis): (u8, u64, u64)) {
    assert_eq!(report.depth, depth);
    assert_eq!(report.nodes, nodes);
    assert_eq!(report.elapsed, Duration::from_millis(millis));
    let [(score, moves), ..] = report.variations.as_slice() else {
        unreachable!("a searched depth has a principal variation");
    };
    assert_eq!(Some(score), root.scores.get(usize::from(depth) - 1));
    assert_eq!(moves.len(), usize::from(depth));
    let mut position = root.position;
    for movement in moves {
        assert!(
            position
                .legal_moves()
                .into_iter()
                .any(|legal| legal == *movement)
        );
        position = movement.play();
    }
}

#[test]
fn reads_elapsed_time_at_depth_boundaries_and_every_1024_nodes() {
    // Only the totals are checked, which hold under either evaluation.
    let request = timed_request(
        one_reply(Color::White, Evaluation::MaterialCount).position,
        50,
        false,
    );
    let checks = Cell::new(0);
    let readings = RefCell::new(Vec::new());
    let mut finished_depths = Vec::new();
    let entered = search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |report| {
            if let SearchReport::FinishedDepth(depth) = report {
                finished_depths.push(depth.nodes);
            }
        },
        &|| {
            readings.borrow_mut().push(checks.get());
            let elapsed = if checks.get() < 2048 { 39 } else { 40 };
            request.started + Duration::from_millis(elapsed)
        },
        &mut || checks.set(checks.get() + 1),
        103,
    );
    assert_eq!(checks.get(), 2048);
    assert_eq!(entered, 2047);
    assert!(finished_depths.starts_with(&ONE_REPLY_TOTALS));
    let mut expected = vec![0, 1024, 2048];
    for nodes in finished_depths {
        expected.extend([nodes, nodes]);
    }
    expected.sort_unstable();
    assert_eq!(readings.into_inner(), expected);
}

#[test]
fn timed_search_can_finish_more_than_four_depths() -> Result<(), rules::FenError> {
    let position = Position::from_fen("6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1")?;
    let request = timed_request(position, u64::MAX, false);
    let interrupt = Arc::clone(&request.interrupt);
    let mut reports = Vec::new();
    search(&mut crate::Game::default(), request, &mut |event| {
        if matches!(
            &event,
            SearchReport::FinishedDepth(FinishedDepth { depth: 5, .. })
        ) {
            interrupt.store(true, Ordering::Relaxed);
        }
        reports.push(event);
    });
    assert_eq!(reports.len(), 6);
    assert!(matches!(
        reports.get(4),
        Some(SearchReport::FinishedDepth(FinishedDepth { depth: 5, .. }))
    ));
    Ok(())
}

#[test]
fn expired_movetime_reports_checkmate_before_reading_elapsed_time() -> Result<(), rules::FenError> {
    // fisher-r6y D41 and Stockfish 19: info depth 0 score mate 0.
    assert_expired_terminal_root(
        "7k/7Q/6K1/8/8/8/8/8 b - - 0 1",
        Score::Mate {
            plies: 0,
            winning: false,
        },
    )
}

#[test]
fn expired_movetime_reports_stalemate_before_reading_elapsed_time() -> Result<(), rules::FenError> {
    // fisher-r6y D41 and Stockfish 19: info depth 0 score cp 0.
    assert_expired_terminal_root("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", Score::Centipawns(0))
}

fn assert_expired_terminal_root(fen: &str, score: Score) -> Result<(), rules::FenError> {
    let position = Position::from_fen(fen)?;
    for millis in [0, 10] {
        let request = timed_request(position, millis, false);
        let mut reports = Vec::new();
        let mut node_checks = 0;
        let elapsed_readings = Cell::new(0);
        search_with_elapsed_time(
            &mut crate::Game::default(),
            &request,
            &mut |event| reports.push(event),
            &|| {
                elapsed_readings.set(elapsed_readings.get() + 1);
                request.started
            },
            &mut || node_checks += 1,
            3,
        );
        assert_eq!(
            reports,
            [
                SearchReport::FinishedDepth(FinishedDepth {
                    depth: 0,
                    selective_depth: 0,
                    nodes: 0,
                    elapsed: Duration::ZERO,
                    terminal_score: Some(score),
                    variations: Vec::new(),
                }),
                SearchReport::BestMove(None, None),
            ],
        );
        assert_eq!(elapsed_readings.get(), 0);
        assert_eq!(node_checks, 0);
    }
    Ok(())
}

/// The third case reads the clock at the second node of depth 3, on the
/// root with one legal move (`one_reply`), whose depth 2 ends at node 20
/// whether the search stops at the horizon or looks past it, and under
/// either evaluation; on the blocked pawns it read it at node 21
/// (fisher-qd7), and on the starting position at node 81. The clock is read
/// every 22 nodes; the first two cases end before node 22 either way.
#[test]
fn counts_entries_until_nodes_or_movetime_refuses_entry() {
    counts_entries_until_refused(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn counts_entries_until_nodes_or_movetime_refuses_entry_under_the_tables() {
    counts_entries_until_refused(Evaluation::PieceSquareTables);
}

fn counts_entries_until_refused(evaluation: Evaluation) {
    for (root, node_limit, initial_elapsed, expiry_check, expected_entries) in [
        (starting(evaluation), 19, 39, None, 19),
        (starting(evaluation), 19, 40, None, 0),
        (one_reply(Color::White, evaluation), 1308, 39, Some(22), 21),
    ] {
        let mut request = timed_request(root.position, 50, false);
        request.limits.nodes = Some(node_limit);
        let elapsed = Cell::new(initial_elapsed);
        let mut reports = Vec::new();
        let mut checks = 0;
        let entered = run_search::<22>(
            &mut crate::Game::default(),
            &request,
            &mut |event| reports.push(event),
            &|| request.started + Duration::from_millis(elapsed.get()),
            &mut || {
                checks += 1;
                if expiry_check == Some(checks) {
                    elapsed.set(40);
                }
            },
            SearchLimits::new(&request, 3),
        );
        assert_eq!(entered, expected_entries);
        let totals: &[u64] = if expiry_check.is_some() {
            &ONE_REPLY_TOTALS
        } else {
            &[]
        };
        assert_reports(&reports, totals, root);
    }
}

#[test]
fn explicit_depth_ends_search_before_movetime() {
    explicit_depth_before_movetime(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn explicit_depth_ends_search_before_movetime_under_the_tables() {
    explicit_depth_before_movetime(Evaluation::PieceSquareTables);
}

fn explicit_depth_before_movetime(evaluation: Evaluation) {
    // "Several limits" depth-1 case in expectations/uci-go-movetime/README.md.
    // Either UCI command order produces these same limits.
    let mut request = timed_request(Position::starting(), 50, false);
    request.limits.depth = Some(1);
    let mut reports = Vec::new();
    let mut checks = 0;
    let entered = search_with_elapsed_time(
        &mut crate::Game::default(),
        &request,
        &mut |report| reports.push(report),
        &|| request.started + Duration::from_millis(2),
        &mut || checks += 1,
        2,
    );
    assert_eq!(entered, 20);
    assert_eq!(checks, 20);
    let [
        SearchReport::FinishedDepth(first),
        SearchReport::BestMove(best_move, ..),
    ] = reports.as_slice()
    else {
        unreachable!("expected one finished depth and a best move");
    };
    assert_starting_depth(evaluation, first, 20, 2);
    assert_eq!(*best_move, principal_root_move(first));
}

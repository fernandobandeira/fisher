#![cfg(test)]

use std::cell::Cell;

use super::*;

fn request(position: Position, limits: Limits) -> SearchRequest {
    SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position,
        limits,
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    }
}

fn scheduled_search(
    request: &SearchRequest,
    start: Duration,
    schedule: &[(u64, Duration)],
    depth_cap: u8,
) -> (u64, Vec<SearchReport>) {
    let elapsed = Cell::new(start);
    let mut checks = 0;
    let mut readings = schedule.iter().peekable();
    // Observe the deadline at the boundaries specified by the controlled schedules.
    let mut reports = Vec::new();
    let entered = run_search::<1>(
        &mut crate::Game::default(),
        request,
        &mut |report| reports.push(report),
        &|| request.started + elapsed.get(),
        &mut || {
            checks += 1;
            if readings.peek().is_some_and(|(at, _)| *at == checks)
                && let Some((_, time)) = readings.next()
            {
                elapsed.set(*time);
            }
        },
        SearchLimits::new(request, depth_cap),
    );
    (entered, reports)
}

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn white_clock(millis: u64) -> Limits {
    Limits {
        wtime: Some(ms(millis)),
        ..Limits::default()
    }
}

struct ClockCase {
    color: Color,
    clocks: [Option<u64>; 2],
    increments: [Option<u64>; 2],
    moves_to_go: Option<u64>,
    time_for_move: u64,
    search_time: u64,
}

impl ClockCase {
    fn limits(&self) -> Limits {
        let [wtime, btime] = self.clocks.map(|clock| clock.map(ms));
        let [winc, binc] = self.increments.map(|increment| increment.map(ms));
        Limits {
            wtime,
            btime,
            winc,
            binc,
            movestogo: self.moves_to_go,
            ..Limits::default()
        }
    }
}

fn white(
    clock: u64,
    increment: Option<u64>,
    moves: Option<u64>,
    time: u64,
    search: u64,
) -> ClockCase {
    ClockCase {
        color: Color::White,
        clocks: [Some(clock), None],
        increments: [increment, None],
        moves_to_go: moves,
        time_for_move: time,
        search_time: search,
    }
}

fn black(
    clocks: [Option<u64>; 2],
    increments: [Option<u64>; 2],
    moves_to_go: Option<u64>,
    time_for_move: u64,
    search_time: u64,
) -> ClockCase {
    ClockCase {
        color: Color::Black,
        clocks,
        increments,
        moves_to_go,
        time_for_move,
        search_time,
    }
}

#[test]
fn time_for_the_move_uses_the_side_to_move_and_keeps_the_margin() -> Result<(), rules::FenError> {
    // D49–D51 and the time-for-the-move derivation in expectations/uci-go-clocks/README.md.
    // The three forecast clocks are derived in expectations/uci-forecast-9/README.md.
    // UCI represents a negative clock as zero before making the request.
    let cases = [
        white(60_000, None, None, 2000, 1990),
        white(10_100, Some(100), None, 436, 426),
        white(2000, Some(50), None, 116, 106),
        white(60_000, None, Some(40), 1500, 1490),
        white(60_000, None, Some(1), 60_000, 59_990),
        white(12, Some(100_000), Some(1), 12, 2),
        white(330, None, None, 11, 1),
        white(300, None, None, 10, 0),
        white(200, None, None, 6, 0),
        white(0, None, None, 0, 0),
        black(
            [Some(5), Some(30_000)],
            [None, Some(1000)],
            None,
            2000,
            1990,
        ),
        white(60_000, None, Some(0), 2000, 1990),
        white(1531, Some(26), None, 77, 67),
        black(
            [Some(17), Some(9007)],
            [Some(77), Some(28)],
            Some(7),
            1314,
            1304,
        ),
        black(
            [Some(80_000), Some(9007)],
            [Some(9000), Some(28)],
            Some(7),
            1314,
            1304,
        ),
        black([None, Some(510)], [None, None], Some(1), 510, 500),
        black([None, Some(0)], [None, None], None, 0, 0),
        black([Some(60_000), Some(0)], [None, None], None, 0, 0),
        ClockCase {
            clocks: [Some(0), Some(60_000)],
            ..white(0, None, None, 0, 0)
        },
        ClockCase {
            clocks: [Some(1500), Some(0)],
            ..white(1500, None, None, 50, 40)
        },
        black([Some(0), Some(1830)], [None, None], None, 61, 51),
        white(600, None, None, 20, 10),
        white(1500, None, None, 50, 40),
        black([None, Some(1500)], [None, None], None, 50, 40),
        white(3300, None, None, 110, 100),
        ClockCase {
            clocks: [Some(1531), Some(2579)],
            increments: [None, Some(47)],
            ..white(1531, None, None, 51, 41)
        },
        black([Some(1531), Some(2579)], [Some(23), None], None, 85, 75),
        ClockCase {
            clocks: [Some(1531), Some(2579)],
            increments: [Some(23), Some(47)],
            ..white(1531, Some(23), None, 74, 64)
        },
        black(
            [Some(1531), Some(2579)],
            [Some(23), Some(47)],
            None,
            132,
            122,
        ),
        white(1050, None, None, 35, 25),
        white(900, None, None, 30, 20),
    ];
    let black_to_move =
        Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1")?;
    for case in cases {
        let position = match case.color {
            Color::White => Position::starting(),
            Color::Black => black_to_move,
        };
        check_clock_case(position, &case);
    }
    Ok(())
}

fn check_clock_case(position: Position, case: &ClockCase) {
    let request = request(position, case.limits());
    assert_eq!(
        SearchLimits::time_for_move_from_clock(&request.limits, position.side_to_move()),
        Some(ms(case.time_for_move)),
        "{:?}",
        request.limits
    );
    let time = ms(case.search_time);
    assert_eq!(
        SearchLimits::new(&request, 1).search_time_from_clock,
        Some(time)
    );
    // No depth finishes, so no score is checked.
    let root = Root {
        position,
        scores: &[],
    };
    let (entered, reports) = scheduled_search(&request, time, &[], 1);
    assert_eq!(entered, 0);
    assert_reports(&reports, &[], root);
    if case.search_time > 0 {
        let (entered, reports) =
            scheduled_search(&request, ms(case.search_time - 1), &[(2, time)], 1);
        assert_eq!(entered, 1);
        assert_reports(&reports, &[], root);
    }
}

#[test]
fn missing_clock_keeps_the_default_or_explicit_depth() {
    missing_clock(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn missing_clock_keeps_the_default_or_explicit_depth_under_the_tables() {
    missing_clock(Evaluation::PieceSquareTables);
}

fn missing_clock(evaluation: Evaluation) {
    let root = one_reply(Color::White, evaluation);
    let other_clock = Limits {
        btime: Some(ms(60_000)),
        ..Limits::default()
    };
    for limits in [
        other_clock.clone(),
        Limits {
            winc: Some(ms(1000)),
            ..Limits::default()
        },
        Limits {
            binc: Some(ms(1000)),
            ..Limits::default()
        },
        Limits {
            movestogo: Some(40),
            ..Limits::default()
        },
    ] {
        let (entered, reports) = run_with_limits(root.position, limits, 5);
        assert_default_depths(entered, &reports, root);
    }
    let (entered, reports) = run_with_limits(
        root.position,
        Limits {
            depth: Some(1),
            ..other_clock
        },
        5,
    );
    assert_eq!(entered, 1);
    assert_reports(&reports, &[1], root);
}

#[test]
fn the_other_colors_clock_does_not_limit_white() {
    other_colors_clock_white(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_other_colors_clock_does_not_limit_white_under_the_tables() {
    other_colors_clock_white(Evaluation::PieceSquareTables);
}

fn other_colors_clock_white(evaluation: Evaluation) {
    let root = one_reply(Color::White, evaluation);
    let request = request(
        root.position,
        Limits {
            btime: Some(ms(60_000)),
            ..Limits::default()
        },
    );
    let (entered, reports) = scheduled_search(&request, Duration::ZERO, &[(1, ms(2000))], 5);
    assert_default_depths(entered, &reports, root);
}

// The default depth of 4 on the root with one legal move, whose totals hold
// whether the search stops at the horizon or looks past it, and under either
// evaluation (`one_reply`): exact at depths 1 and 2; at depths 3 and 4 at
// least one more node for its one root move and at most every move plain
// minimax plays. The starting position's bounds in
// expectations/uci-go-clocks/README.md assume a search that stops at the
// horizon (fisher-qd7), and the blocked pawns' depth 2 holds by the material
// count alone (fisher-b2e.3).
fn assert_default_depths(entered: u64, reports: &[SearchReport], root: Root) {
    let [
        SearchReport::FinishedDepth(_),
        SearchReport::FinishedDepth(_),
        SearchReport::FinishedDepth(third),
        SearchReport::FinishedDepth(fourth),
        SearchReport::BestMove(..),
    ] = reports
    else {
        unreachable!("expected four finished depths and a best move");
    };
    let [first, second] = ONE_REPLY_TOTALS;
    let [at_three, at_four] = ONE_REPLY_PLAIN_MINIMAX;
    assert!((second + first..=second + at_three).contains(&third.nodes));
    assert!((third.nodes + first..=third.nodes + at_four).contains(&fourth.nodes));
    assert_eq!(entered, fourth.nodes);
    assert_reports(reports, &[first, second, third.nodes, fourth.nodes], root);
}

/// Black to move with only White's clock. The position the check used
/// before, `7k/8/5K1Q/8/8/8/8/8 b`, scores Qg7 as checkmate already at
/// depth 2 once the search looks past the horizon (D141), and its totals
/// change; the blocked pawns' did not (fisher-qd7), and the root with one
/// legal move's do not under either evaluation (fisher-b2e.3).
#[test]
fn the_other_colors_clock_does_not_limit_black() {
    other_colors_clock_black(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_other_colors_clock_does_not_limit_black_under_the_tables() {
    other_colors_clock_black(Evaluation::PieceSquareTables);
}

fn other_colors_clock_black(evaluation: Evaluation) {
    let root = one_reply(Color::Black, evaluation);
    let request = request(root.position, white_clock(60_000));
    let (entered, reports) = scheduled_search(&request, Duration::ZERO, &[(1, ms(2000))], 5);
    assert_default_depths(entered, &reports, root);
}

#[test]
fn a_request_without_any_limits_finishes_the_default_depth() {
    request_without_limits(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_request_without_any_limits_finishes_the_default_depth_under_the_tables() {
    request_without_limits(Evaluation::PieceSquareTables);
}

fn request_without_limits(evaluation: Evaluation) {
    // Each of the five unreadable signed UCI values produces this request.
    let root = one_reply(Color::White, evaluation);
    let (entered, reports) = run_with_limits(root.position, Limits::default(), 5);
    assert_default_depths(entered, &reports, root);
}

#[test]
fn a_healthy_clock_can_search_beyond_the_default_depth() -> Result<(), rules::FenError> {
    // The forced move from the infinite depth-cap test ends the game at ply 1.
    let position = Position::from_fen("6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b - - 0 1")?;
    let (entered, reports) = run_with_limits(
        position,
        Limits {
            btime: Some(ms(510)),
            movestogo: Some(1),
            ..Limits::default()
        },
        5,
    );
    assert_eq!(entered, 5);
    assert_eq!(reports.len(), 6);
    assert!(matches!(
        reports.get(4),
        Some(SearchReport::FinishedDepth(FinishedDepth {
            depth: 5,
            selective_depth: 1,
            nodes: 5,
            ..
        }))
    ));
    assert_eq!(
        reports.last(),
        Some(&SearchReport::BestMove(
            position.legal_moves().into_iter().next(),
            None
        ))
    );
    Ok(())
}

fn check_starting_position(
    evaluation: Evaluation,
    (limits, start, schedule): (Limits, Duration, &[(u64, Duration)]),
    entered: u64,
    reports: &[(u64, Duration)],
) {
    check_schedule(
        starting(evaluation),
        (limits, start, schedule),
        (entered, reports),
    );
}

/// A schedule that reads the clock at the end of depth 2 or inside depth
/// 3, on the root with one legal move: the starting position's nodes 20,
/// 79, 80 and 81, which were the blocked pawns' 5, 19, 20 and 21
/// (fisher-qd7), are its 1, 20, 21 and 22 (`one_reply`; fisher-b2e.3).
fn check_one_reply(
    evaluation: Evaluation,
    (limits, schedule): (Limits, &[(u64, Duration)]),
    entered: u64,
    reports: &[(u64, Duration)],
) {
    check_schedule(
        one_reply(Color::White, evaluation),
        (limits, Duration::ZERO, schedule),
        (entered, reports),
    );
}

fn check_schedule(
    root: Root,
    (limits, start, schedule): (Limits, Duration, &[(u64, Duration)]),
    (entered, reports): (u64, &[(u64, Duration)]),
) {
    let (actual_entries, actual_reports) =
        scheduled_search(&request(root.position, limits), start, schedule, 3);
    assert_eq!(actual_entries, entered);
    let totals: Vec<_> = reports.iter().map(|(nodes, _)| *nodes).collect();
    assert_reports(&actual_reports, &totals, root);
    for (report, (_, expected_time)) in actual_reports.iter().zip(reports) {
        let SearchReport::FinishedDepth(depth) = report else {
            unreachable!("expected finished depth")
        };
        assert_eq!(depth.elapsed, *expected_time);
    }
}

#[test]
fn starts_next_depth_at_equality_but_stops_one_microsecond_later() {
    next_depth_at_equality(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn starts_next_depth_at_equality_but_stops_one_microsecond_later_under_the_tables() {
    next_depth_at_equality(Evaluation::PieceSquareTables);
}

fn next_depth_at_equality(evaluation: Evaluation) {
    let delay = Duration::from_micros(1);
    for (start, entries) in [(Duration::ZERO, 21), (delay, 20)] {
        let first_finished = ms(1) + start;
        check_starting_position(
            evaluation,
            (
                white_clock(600),
                start,
                &[(20, first_finished), (22, ms(10))],
            ),
            entries,
            &[(20, first_finished)],
        );
    }
}

#[test]
fn running_out_of_search_time_inside_depth_one_keeps_the_fallback() {
    // No depth finishes, so the evaluation does not matter.
    check_starting_position(
        Evaluation::MaterialCount,
        (
            white_clock(1500),
            Duration::ZERO,
            &[(2, ms(39)), (3, ms(40))],
        ),
        2,
        &[],
    );
}

/// On the fork of `fork`, whose depth 1 plays its 15 legal moves whether the
/// search stops at the horizon or looks past it: the puzzle this check used
/// before plays more past the horizon (fisher-qd7). Depth 1 ends at node 15,
/// at 1 ms, and node 20 falls inside depth 2.
#[test]
fn running_out_of_search_time_inside_depth_two_keeps_the_puzzle_move()
-> Result<(), Box<dyn std::error::Error>> {
    out_of_time_inside_depth_two(Evaluation::MaterialCount)
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn running_out_of_search_time_inside_depth_two_keeps_the_puzzle_move_under_the_tables()
-> Result<(), Box<dyn std::error::Error>> {
    out_of_time_inside_depth_two(Evaluation::PieceSquareTables)
}

fn out_of_time_inside_depth_two(evaluation: Evaluation) -> Result<(), Box<dyn std::error::Error>> {
    for infinite in [false, true] {
        let request = request(
            fork()?,
            Limits {
                btime: Some(ms(1500)),
                infinite,
                ..Limits::default()
            },
        );
        let (entered, reports) =
            scheduled_search(&request, Duration::ZERO, &[(15, ms(1)), (20, ms(40))], 3);
        assert_eq!(entered, 19);
        let [
            first @ SearchReport::FinishedDepth(depth),
            SearchReport::BestMove(best_move, ..),
        ] = reports.as_slice()
        else {
            return Err(format!("unexpected reports: {reports:?}").into());
        };
        assert_fork_depth_one(first, evaluation)?;
        assert_eq!(depth.elapsed, ms(1));
        assert_eq!(move_text(*best_move).as_deref(), Some("b5a4"));
    }
    Ok(())
}

#[test]
fn forecasts_with_the_duration_of_the_last_depth() {
    forecasts_with_the_last_duration(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn forecasts_with_the_duration_of_the_last_depth_under_the_tables() {
    forecasts_with_the_last_duration(Evaluation::PieceSquareTables);
}

fn forecasts_with_the_last_duration(evaluation: Evaluation) {
    check_one_reply(
        evaluation,
        (white_clock(3300), &[(1, ms(1)), (20, ms(4)), (22, ms(100))]),
        21,
        &[(1, ms(1)), (20, ms(4))],
    );
}

#[test]
fn longer_second_depth_refuses_depth_three() {
    longer_second_depth(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn longer_second_depth_refuses_depth_three_under_the_tables() {
    longer_second_depth(Evaluation::PieceSquareTables);
}

fn longer_second_depth(evaluation: Evaluation) {
    check_one_reply(
        evaluation,
        (white_clock(1050), &[(1, ms(2)), (20, ms(5)), (22, ms(25))]),
        20,
        &[(1, ms(2)), (20, ms(5))],
    );
}

#[test]
fn shorter_second_depth_admits_depth_three() {
    shorter_second_depth(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn shorter_second_depth_admits_depth_three_under_the_tables() {
    shorter_second_depth(Evaluation::PieceSquareTables);
}

fn shorter_second_depth(evaluation: Evaluation) {
    check_one_reply(
        evaluation,
        (white_clock(900), &[(1, ms(2)), (20, ms(3)), (22, ms(20))]),
        21,
        &[(1, ms(2)), (20, ms(3))],
    );
}

#[test]
fn clock_forecast_applies_beside_each_finite_limit() {
    forecast_beside_each_finite_limit(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn clock_forecast_applies_beside_each_finite_limit_under_the_tables() {
    forecast_beside_each_finite_limit(Evaluation::PieceSquareTables);
}

fn forecast_beside_each_finite_limit(evaluation: Evaluation) {
    for other in [
        Limits {
            movetime: Some(ms(80)),
            ..Limits::default()
        },
        Limits {
            depth: Some(2),
            ..Limits::default()
        },
        Limits {
            nodes: Some(79),
            ..Limits::default()
        },
    ] {
        check_starting_position(
            evaluation,
            (
                Limits {
                    wtime: Some(ms(1500)),
                    ..other
                },
                Duration::ZERO,
                &[(20, ms(5)), (22, ms(80))],
            ),
            20,
            &[(20, ms(5))],
        );
    }
}

#[test]
fn clock_and_depth_can_each_end_the_search() {
    clock_and_depth(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn clock_and_depth_can_each_end_the_search_under_the_tables() {
    clock_and_depth(Evaluation::PieceSquareTables);
}

fn clock_and_depth(evaluation: Evaluation) {
    let limits = Limits {
        depth: Some(1),
        ..white_clock(1500)
    };
    check_starting_position(
        evaluation,
        (limits.clone(), Duration::ZERO, &[(20, ms(1))]),
        20,
        &[(20, ms(1))],
    );
    check_starting_position(evaluation, (limits, Duration::ZERO, &[(2, ms(40))]), 1, &[]);
}

#[test]
fn clock_and_nodes_can_each_end_the_search() {
    // No depth finishes, so the evaluation does not matter.
    let limits = Limits {
        nodes: Some(19),
        ..white_clock(1500)
    };
    check_starting_position(
        Evaluation::MaterialCount,
        (limits.clone(), ms(1), &[]),
        19,
        &[],
    );
    check_starting_position(
        Evaluation::MaterialCount,
        (limits, Duration::ZERO, &[(2, ms(40))]),
        1,
        &[],
    );
}

#[test]
fn clock_and_movetime_can_each_end_the_search() {
    clock_and_movetime(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn clock_and_movetime_can_each_end_the_search_under_the_tables() {
    clock_and_movetime(Evaluation::PieceSquareTables);
}

fn clock_and_movetime(evaluation: Evaluation) {
    for (clock, end_first, deadline) in [(3300, 8, 40), (600, 1, 10)] {
        check_starting_position(
            evaluation,
            (
                Limits {
                    movetime: Some(ms(50)),
                    ..white_clock(clock)
                },
                Duration::ZERO,
                &[
                    (20, ms(end_first)),
                    (22, ms(deadline - 1)),
                    (23, ms(deadline)),
                ],
            ),
            22,
            &[(20, ms(end_first))],
        );
    }
}

#[test]
fn movetime_alone_does_not_forecast_the_next_depth() {
    movetime_alone(Evaluation::MaterialCount);
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn movetime_alone_does_not_forecast_the_next_depth_under_the_tables() {
    movetime_alone(Evaluation::PieceSquareTables);
}

fn movetime_alone(evaluation: Evaluation) {
    check_starting_position(
        evaluation,
        (
            Limits {
                movetime: Some(ms(50)),
                ..Limits::default()
            },
            Duration::ZERO,
            &[(20, ms(5)), (22, ms(39)), (23, ms(40))],
        ),
        22,
        &[(20, ms(5))],
    );
}

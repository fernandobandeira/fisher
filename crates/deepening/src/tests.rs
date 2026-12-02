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

/// The kings far apart and the pawns blocked: no capture, promotion or
/// check within five plies, so a search that looks past the horizon plays
/// nothing there and its totals are those of today's search (fisher-r6y
/// D145). Depth 1 plays the 5 king moves; depth 2 plays 14 more, whatever
/// the order of moves: the first root move and its 5 replies, then each
/// other root move and one reply, which scores 0 and cuts off. Plain
/// minimax plays 200 moves at depth 3 and 1356 at depth 4, with and without
/// looking past the horizon. Both colors to move give the same counts. It
/// replaces the starting position where a check needs the total of depth 2,
/// 79 since the `go`, which depends on the order of moves once a capture
/// two plies in is tried past the horizon (fisher-qd7;
/// expectations/past-the-horizon/README.md).
fn blocked_pawns(color: Color) -> Position {
    let fen = match color {
        Color::White => "4k3/8/8/p7/P7/8/8/4K3 w - - 0 1",
        Color::Black => "4k3/8/8/p7/P7/8/8/4K3 b - - 0 1",
    };
    Position::from_fen(fen).unwrap_or_else(|error| unreachable!("{fen}: {error}"))
}

/// The blocked pawns' totals since the `go` at depths 1 and 2, and the most
/// moves plain minimax plays at depths 3 and 4.
const BLOCKED_PAWNS_TOTALS: [u64; 2] = [5, 19];
const BLOCKED_PAWNS_PLAIN_MINIMAX: [u64; 2] = [200, 1356];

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
fn fork() -> Result<Position, rules::FenError> {
    Position::from_fen("3r3k/6p1/8/1p4N1/N7/3P4/8/7K b - - 0 1")
}

/// The fork's first finished depth, the same whether the search stops at
/// the horizon or looks past it.
fn assert_fork_depth_one(report: &SearchReport) -> Result<(), Box<dyn std::error::Error>> {
    let SearchReport::FinishedDepth(report) = report else {
        return Err(format!("unexpected depth report: {report:?}").into());
    };
    assert_eq!(report.depth, 1);
    assert_eq!(report.nodes, 15);
    let [(score, moves)] = report.variations.as_slice() else {
        return Err("expected one variation".into());
    };
    assert_eq!(*score, Score::Centipawns(300));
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
    use std::cell::Cell;

    let started = Instant::now();
    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: std::num::NonZeroU8::MIN,
        position: blocked_pawns(Color::White),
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
    // on the blocked pawns, whose totals hold past the horizon too.
    let [first_total, second_total] = BLOCKED_PAWNS_TOTALS;
    assert_eq!(node_checks, second_total);
    for (report, depth, nodes, millis) in [(first, 1, first_total, 2), (second, 2, second_total, 5)]
    {
        assert_eq!(report.depth, depth);
        assert_eq!(report.nodes, nodes);
        assert_eq!(report.elapsed, Duration::from_millis(millis));
        assert_eq!(
            report.variations.first().map(|&(score, _)| score),
            Some(Score::Centipawns(0))
        );
    }
    assert_eq!(principal_root_move(second), *best_move);
    Ok(())
}

#[test]
fn puzzle_keeps_the_last_finished_depth() -> Result<(), Box<dyn std::error::Error>> {
    for (interrupt_at, expected_move, expected_ponder) in
        [(Some(60), "g5g2", None), (None, "c5f2", Some("g2g3"))]
    {
        let request = SearchRequest {
            earlier: Arc::default(),
            requested_variations: std::num::NonZeroU8::MIN,
            position: puzzle()?,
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
        let Some((SearchReport::BestMove(best_move, ponder_move), depths)) = reports.split_last()
        else {
            return Err(format!("unexpected reports: {reports:?}").into());
        };
        assert_eq!(move_text(*best_move).as_deref(), Some(expected_move));
        assert_eq!(
            move_text(ponder_move.as_deref().copied()).as_deref(),
            expected_ponder
        );
        assert_puzzle_depths(depths, if interrupt_at.is_some() { 1 } else { 2 })?;
        if let Some(interrupt_at) = interrupt_at {
            assert_eq!(checks, interrupt_at);
            assert_eq!(entered, 59);
        } else {
            let Some(SearchReport::FinishedDepth(last)) = depths.last() else {
                return Err("missing depth 2".into());
            };
            assert_eq!(checks, last.nodes);
            assert_eq!(entered, last.nodes);
        }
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
/// best after d8d3 (cp -100 for White): a4b2, a4b6, a4c5 and g5f7.
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn the_fork_keeps_the_last_finished_depth_past_the_horizon()
-> Result<(), Box<dyn std::error::Error>> {
    let (reports, checks, entered) = fork_to_depth_two(Some(20))?;
    let Some((SearchReport::BestMove(best_move, ponder_move), [first])) = reports.split_last()
    else {
        return Err(format!("unexpected reports: {reports:?}").into());
    };
    assert_fork_depth_one(first)?;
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
    assert_fork_depth_one(first)?;
    assert_eq!((checks, entered), (second.nodes, second.nodes));
    assert_fork_depth_two(second, *best_move, ponder_move.as_deref())
}

/// The fork's depth 2 past the horizon, and the `bestmove` and ponder move
/// sent from it.
fn assert_fork_depth_two(
    second: &FinishedDepth,
    best_move: Option<Move>,
    ponder_move: Option<&Move>,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(second.depth, 2);
    assert!((15 + 15..=15 + 647).contains(&second.nodes), "{second:?}");
    let [(score, moves)] = second.variations.as_slice() else {
        return Err("expected one variation".into());
    };
    assert_eq!(*score, Score::Centipawns(100));
    assert_eq!(
        moves.first().copied().map(move_name).as_deref(),
        Some("d8d3")
    );
    assert_eq!(best_move, moves.first().copied());
    let reply = moves
        .get(1)
        .ok_or("depth 2's variation has no second move")?;
    assert!(
        ["a4b2", "a4b6", "a4c5", "g5f7"].contains(&move_name(*reply).as_str()),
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

fn assert_puzzle_depths(
    depths: &[SearchReport],
    count: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let expected = [
        (1, 30..=30, -600, &["g5g2"][..]),
        // The lower bound of 90 comes from fact 5 in expectations/uci-cutoff/README.md.
        (2, 90..=1308, -700, &["c5f2", "g2g3"][..]),
    ];
    assert_eq!(depths.len(), count);
    for (report, (depth, nodes, score, pv)) in depths.iter().zip(expected) {
        let SearchReport::FinishedDepth(report) = report else {
            return Err(format!("unexpected depth report: {report:?}").into());
        };
        assert_eq!(report.depth, depth);
        assert!(nodes.contains(&report.nodes), "depth {depth}: {report:?}");
        let [(actual_score, moves)] = report.variations.as_slice() else {
            return Err("expected one variation".into());
        };
        assert_eq!(*actual_score, Score::Centipawns(score));
        let variation: Vec<_> = moves.iter().copied().map(move_name).collect();
        assert_eq!(variation, pv);
    }
    Ok(())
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
    // The boundaries of expectations/uci-depth-and-nodes/README.md, moved
    // from the starting position's 20 and 79 to the blocked pawns' 5 and
    // 19, as go-nodes.uci was (expectations/past-the-horizon/README.md).
    let position = blocked_pawns(Color::White);
    for (limit, totals) in [
        (0, &[][..]),
        (4, &[][..]),
        (5, &[5][..]),
        (6, &[5][..]),
        (18, &[5][..]),
        (19, &[5, 19][..]),
    ] {
        let (entered, reports) = run_with_limits(
            position,
            Limits {
                nodes: Some(limit),
                ..Limits::default()
            },
            3,
        );
        assert_eq!(entered, limit);
        assert_reports(&reports, totals, position);
    }
}

#[test]
fn depth_is_clamped_before_narrowing() {
    for depth in [3, 256, u64::MAX] {
        let position = blocked_pawns(Color::White);
        let (entered, reports) = run_with_limits(
            position,
            Limits {
                depth: Some(depth),
                ..Limits::default()
            },
            2,
        );
        assert_eq!(entered, 19, "go depth {depth}");
        assert_reports(&reports, &BLOCKED_PAWNS_TOTALS, position);
    }
}

#[test]
fn the_first_limit_reached_ends_search() {
    for (depth, nodes) in [(1, 19), (2, 5)] {
        let position = blocked_pawns(Color::White);
        let (entered, reports) = run_with_limits(
            position,
            Limits {
                depth: Some(depth),
                nodes: Some(nodes),
                ..Limits::default()
            },
            3,
        );
        assert_eq!(entered, 5);
        assert_reports(&reports, &[5], position);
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
    assert_reports(&reports, &[], position);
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

fn assert_reports(reports: &[SearchReport], totals: &[u64], position: Position) {
    let Some((SearchReport::BestMove(best_move, ..), depths)) = reports.split_last() else {
        unreachable!("expected depth reports and a best move")
    };
    assert_eq!(depths.len(), totals.len());
    let mut expected_move = position.legal_moves().into_iter().next();
    for ((depth, nodes), report) in (1..).zip(totals).zip(depths) {
        let SearchReport::FinishedDepth(report) = report else {
            unreachable!("expected a depth report")
        };
        assert_eq!(report.depth, depth);
        assert_eq!(report.nodes, *nodes);
        assert_eq!(
            report.variations.first().map(|&(score, _)| score),
            Some(Score::Centipawns(0))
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

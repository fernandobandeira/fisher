#![cfg(test)]

use std::cell::Cell;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    BeforeNode(u64),
    AfterDepth(u8),
    BeforeNodeAfterDepth(u8, u64),
}

#[derive(Clone, Copy)]
struct Reading {
    at: At,
    millis: u64,
    hit: bool,
}

fn run_schedule(
    limits: Limits,
    readings: &[Reading],
    depths: &[(u8, u64, Option<u64>)],
    final_millis: u64,
    total_nodes: Option<u64>,
    attempted_next_node: bool,
) {
    run_schedule_reading_every::<1>(
        Position::starting(),
        limits,
        readings,
        depths,
        final_millis,
        total_nodes,
        attempted_next_node,
    );
}

/// As `run_schedule`, on the root with one legal move (`one_reply`), for
/// the schedules that read the clock at the end of depth 2 or inside depth
/// 3: the starting position's nodes 20, 79, 80 and 81, which were the
/// blocked pawns' 5, 19, 20 and 21 (fisher-qd7), are its 1, 20, 21 and 22,
/// whether the search stops at the horizon or looks past it, and under
/// either evaluation (fisher-b2e.3). These schedules check no score.
fn run_one_reply_schedule(
    limits: Limits,
    readings: &[Reading],
    depths: &[(u8, u64, Option<u64>)],
    final_millis: u64,
    total_nodes: Option<u64>,
    attempted_next_node: bool,
) {
    run_schedule_reading_every::<1>(
        one_reply(Color::White, Evaluation::PieceSquareTables).position,
        limits,
        readings,
        depths,
        final_millis,
        total_nodes,
        attempted_next_node,
    );
}

/// As `run_schedule`, with the clock read every `NODES_BETWEEN_READINGS`
/// nodes outside the first node after `ponderhit`.
fn run_schedule_reading_every<const NODES_BETWEEN_READINGS: u64>(
    position: Position,
    limits: Limits,
    readings: &[Reading],
    depths: &[(u8, u64, Option<u64>)],
    final_millis: u64,
    total_nodes: Option<u64>,
    attempted_next_node: bool,
) {
    let request = SearchRequest {
        position,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        requested_variations: NonZeroU8::MIN,
        limits,
        interrupt: Arc::new(AtomicBool::new(false)),
        pondering: Arc::new(AtomicBool::new(true)),
        started: Instant::now(),
    };
    let elapsed = Cell::new(Duration::ZERO);
    let mut next_node = 0;
    let finished = Cell::new((0, 0));
    let mut reports = Vec::new();
    let apply = |at| {
        for reading in readings {
            if at == reading.at {
                elapsed.set(Duration::from_millis(reading.millis));
                if reading.hit {
                    request.pondering.store(false, Ordering::Relaxed);
                }
            }
        }
    };
    let nodes = run_search::<NODES_BETWEEN_READINGS>(
        &mut Game::default(),
        &request,
        &mut |report| {
            let at = elapsed.get();
            if let SearchReport::FinishedDepth(depth) = &report {
                finished.set((depth.depth, depth.nodes));
                apply(At::AfterDepth(depth.depth));
            }
            reports.push((report, at));
        },
        &|| request.started + elapsed.get(),
        &mut || {
            next_node += 1;
            apply(At::BeforeNode(next_node));
            let (depth, nodes) = finished.get();
            apply(At::BeforeNodeAfterDepth(depth, next_node - nodes));
        },
        SearchLimits::new(&request, 4),
    );
    assert_eq!(reports.len(), depths.len() + 1, "{reports:?}");
    let mut moves: &[Move] = &[];
    for ((report, at), &expected) in reports.iter().zip(depths) {
        moves = check_depth(report, *at, expected);
    }
    let best_move = *moves.first().expect("a finished depth has a best move");
    assert_eq!(
        reports.last(),
        Some(&(
            SearchReport::BestMove(Some(best_move), moves.get(1).copied().map(Box::new)),
            Duration::from_millis(final_millis),
        ))
    );
    let total_nodes = total_nodes.unwrap_or(finished.get().1 + 1);
    assert_eq!(nodes, total_nodes);
    // The hook counts attempts independently of the search's node count.
    assert_eq!(next_node, total_nodes + u64::from(attempted_next_node));
}

fn check_depth(
    report: &SearchReport,
    at: Duration,
    (expected_depth, millis, expected_nodes): (u8, u64, Option<u64>),
) -> &[Move] {
    let SearchReport::FinishedDepth(depth) = report else {
        unreachable!("expected depth {expected_depth}, got {report:?}");
    };
    assert_eq!(depth.depth, expected_depth);
    assert_eq!(depth.elapsed, Duration::from_millis(millis));
    assert_eq!(depth.elapsed, at);
    if let Some(expected_nodes) = expected_nodes {
        assert_eq!(depth.nodes, expected_nodes);
    }
    &depth
        .variations
        .first()
        .expect("a searched depth has a variation")
        .1
}

const fn node(number: u64, millis: u64) -> Reading {
    Reading {
        at: At::BeforeNode(number),
        millis,
        hit: false,
    }
}

const fn hit_at_node(number: u64, millis: u64) -> Reading {
    Reading {
        at: At::BeforeNode(number),
        millis,
        hit: true,
    }
}

fn white_clock(millis: u64) -> Limits {
    Limits {
        wtime: Some(Duration::from_millis(millis)),
        ..Limits::default()
    }
}

// Schedules and expected values from expectations/pondering/schedules.md.
#[test]
fn ponderhit_keeps_the_clock_from_go_before_expiry() {
    run_schedule(
        white_clock(1500),
        &[node(20, 5), hit_at_node(22, 20), node(22, 39), node(23, 40)],
        &[(1, 5, Some(20))],
        40,
        Some(22),
        true,
    );
}

#[test]
fn ponderhit_keeps_the_clock_from_go_after_expiry() {
    run_one_reply_schedule(
        white_clock(1500),
        &[node(1, 5), node(20, 30), hit_at_node(22, 1000)],
        &[(1, 5, Some(1)), (2, 30, Some(20))],
        1000,
        Some(21),
        true,
    );
}

#[test]
fn ponderhit_between_depths_applies_the_depth_growth_factor() {
    run_schedule(
        white_clock(1500),
        &[
            node(20, 5),
            Reading {
                at: At::AfterDepth(1),
                millis: 5,
                hit: true,
            },
        ],
        &[(1, 5, Some(20))],
        5,
        Some(20),
        false,
    );
}

#[test]
fn depth_limit_ends_the_work_while_pondering() {
    run_one_reply_schedule(
        Limits {
            depth: Some(2),
            ..white_clock(1500)
        },
        &[node(1, 5), node(20, 10)],
        &[(1, 5, Some(1)), (2, 10, Some(20))],
        10,
        Some(20),
        false,
    );
}

#[test]
fn ponderhit_applies_movetime_beside_the_clock() {
    run_schedule(
        Limits {
            movetime: Some(Duration::from_millis(50)),
            ..white_clock(3300)
        },
        &[node(20, 8), hit_at_node(22, 20), node(22, 39), node(23, 40)],
        &[(1, 8, Some(20))],
        40,
        Some(22),
        true,
    );
}

#[test]
fn ponderhit_keeps_the_node_count_from_go() {
    run_schedule(
        Limits {
            nodes: Some(30),
            ..Limits::default()
        },
        &[hit_at_node(26, 0)],
        &[(1, 0, Some(20))],
        0,
        Some(30),
        true,
    );
}

#[test]
fn ponderhit_keeps_movetime_from_go_after_expiry() {
    run_one_reply_schedule(
        Limits {
            movetime: Some(Duration::from_millis(50)),
            ..Limits::default()
        },
        &[
            node(1, 5),
            node(20, 10),
            node(21, 300),
            Reading {
                at: At::BeforeNodeAfterDepth(3, 2),
                millis: 1000,
                hit: true,
            },
        ],
        &[(1, 5, Some(1)), (2, 10, Some(20)), (3, 300, None)],
        1000,
        None,
        true,
    );
}

// Added on 2026-11-29 by the stager of PR #198, after review (decision 4 on
// fisher-2ha.5). The schedules above read the clock at every node, so they
// cannot tell the reading due at the first node after `ponderhit` from the
// next reading of the interval. Here the clock is read every 4 nodes, at
// nodes 4, 8, ..., 20, 24. `go ponder movetime 50` gives T = 40 ms (D22).
// Depth 1 finishes at node 20 and 5 ms; depth 2 starts while pondering
// (D112). `ponderhit` is handled before node 22, at 1,000 ms, past T counted
// from the go. "Handle ponderhit at t" reads the pondering field at the
// first node boundary at or after t, and the first reading after it past T
// enters no further node (schedules.md, the second schedule; rule 11, at
// once when a limit was already reached): node 22 is refused, depth 2 is
// discarded (D11) and the depth-1 move returned at 1,000 ms, 21 nodes
// overall. A copy that waits for the interval's next reading enters nodes
// 22 and 23 and stops before node 24.
#[test]
fn ponderhit_reads_the_clock_at_the_next_node_between_readings() {
    run_schedule_reading_every::<4>(
        Position::starting(),
        Limits {
            movetime: Some(Duration::from_millis(50)),
            ..Limits::default()
        },
        &[node(20, 5), hit_at_node(22, 1000)],
        &[(1, 5, Some(20))],
        1000,
        Some(21),
        true,
    );
}

// Added on 2026-11-29 by the stager of PR #198, after review (decision 2 on
// fisher-2ha.5). `go ponder nodes 30` with no `ponderhit`: a limit of nodes
// reached while pondering ends the work (D112), at node 30 inside depth 2,
// which is discarded (D11), so the depth-1 move is returned with 30 nodes
// (the sixth schedule of schedules.md, without its `ponderhit`). A copy that
// checks the node limit only between depths while pondering finishes depth 2
// at 79 nodes, or past the horizon at more (fisher-qd7).
#[test]
fn node_limit_inside_a_depth_ends_the_work_while_pondering() {
    run_schedule(
        Limits {
            nodes: Some(30),
            ..Limits::default()
        },
        &[],
        &[(1, 0, Some(20))],
        0,
        Some(30),
        true,
    );
}

#![cfg(test)]

use std::{error::Error, panic::resume_unwind, sync::mpsc, thread};

use super::*;

type TestError = Box<dyn Error + Send + Sync>;
type TestResult = Result<(), TestError>;

fn with_probe_timeout(probe: impl FnOnce() -> TestResult + Send + 'static) -> TestResult {
    let (running, finished) = mpsc::channel::<()>();
    let current = thread::current();
    let name = current.name().unwrap_or("tablebase probe").to_owned();
    let worker = thread::Builder::new().name(name).spawn(move || {
        let result = probe();
        drop(running);
        result
    })?;

    // The channel closes on return or panic. A timed-out worker can stay
    // blocked in checkout until the test process exits.
    if finished.recv_timeout(HANG_TIMEOUT) == Err(mpsc::RecvTimeoutError::Timeout) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("timed out after {HANG_TIMEOUT:?} waiting for tablebase probes"),
        )
        .into());
    }

    match worker.join() {
        Ok(result) => result,
        Err(panic) => resume_unwind(panic),
    }
}

const DIRECTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy"
);
const COMMITTED_COUNTS: TablebaseCounts = TablebaseCounts {
    wdl_count: 35,
    dtz_count: 35,
    largest_piece_count: 4,
};

const EMPTY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy/empty"
);
const WON_CAPTURE: &str =
    include_str!("../../../../verification/expectations/syzygy/sessions/search/won-capture.uci");
const DRAWN_CAPTURE: &str =
    include_str!("../../../../verification/expectations/syzygy/sessions/search/drawn-capture.uci");
const SESSIONS: [&str; 6] = [
    WON_CAPTURE,
    include_str!(
        "../../../../verification/expectations/syzygy/sessions/search/won-capture-mate.uci"
    ),
    include_str!(
        "../../../../verification/expectations/syzygy/sessions/search/won-capture-castling.uci"
    ),
    DRAWN_CAPTURE,
    include_str!("../../../../verification/expectations/syzygy/sessions/search/lost-capture.uci"),
    include_str!(
        "../../../../verification/expectations/syzygy/sessions/search/castling-right-kept.uci"
    ),
];

fn request(fen: &str, depth: u64) -> Result<SearchRequest, rules::FenError> {
    Ok(SearchRequest {
        position: Position::from_fen(fen)?,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        limits: Limits {
            depth: Some(depth),
            ..Limits::default()
        },
        requested_variations: NonZeroU8::MIN,
        interrupt: Arc::default(),
        pondering: Arc::default(),
        started: Instant::now(),
    })
}

fn staged_request(staged: &str) -> Result<SearchRequest, TestError> {
    let fen = staged
        .lines()
        .find_map(|line| line.strip_prefix("> position fen "))
        .ok_or("no position in staged session")?;
    let depth = staged
        .lines()
        .find_map(|line| line.strip_prefix("> go depth "))
        .ok_or("no depth in staged session")?
        .parse()?;
    Ok(request(fen, depth)?)
}

/// Depth 1 of each reads `tbhits 0`: every position below the root is at the
/// horizon or past it, where nothing is probed (D128, D142).
#[test]
fn tablebase_search_reports_match_the_six_staged_sessions_past_the_horizon() -> TestResult {
    with_probe_timeout(|| check_sessions(SESSIONS))
}

fn check_sessions(sessions: [&str; 6]) -> TestResult {
    for staged in sessions {
        let mut game = Game::default();
        game.set_selective_search(false);
        assert_eq!(
            game.set_tablebase_directories(&[DIRECTORY])?,
            COMMITTED_COUNTS
        );
        let request = staged_request(staged)?;
        let mut actual = Vec::new();
        try_search(&mut game, &request, &mut |report, hits| {
            actual.push((report, hits))
        })?;
        let expected = staged.lines().filter_map(|line| {
            line.strip_prefix("< info depth ")
                .or_else(|| line.strip_prefix("< bestmove "))
        });
        let fen = request.position.to_fen();
        assert_eq!(actual.len(), expected.clone().count(), "{fen}");
        let mut prior_hits = 0;
        for ((report, hits), expected) in actual.into_iter().zip(expected) {
            assert!(hits >= prior_hits, "{fen}");
            check_report(report, hits, expected)?;
            prior_hits = hits;
        }
    }
    Ok(())
}

fn check_report(report: SearchReport, hits: u64, expected: &str) -> TestResult {
    match report {
        SearchReport::FinishedDepth(depth) => {
            let (score, moves) = depth.variations.first().ok_or("missing variation")?;
            let score = match score {
                Score::Centipawns(score) => format!("cp {score}"),
                Score::Mate {
                    plies,
                    winning: true,
                } => format!("mate {}", plies.div_ceil(2)),
                Score::Mate {
                    plies,
                    winning: false,
                } => format!("mate -{}", plies / 2),
            };
            assert!(
                expected.starts_with(&format!("{} multipv 1 score {score} nodes ", depth.depth)),
                "{expected}"
            );
            check_hits(hits, expected)?;
            let (_, variation) = expected.split_once(" pv ").ok_or("missing pv")?;
            if variation != "{pv}" {
                assert_eq!(
                    moves
                        .iter()
                        .copied()
                        .map(uci_move)
                        .collect::<Vec<_>>()
                        .join(" "),
                    variation
                );
            }
        }
        SearchReport::BestMove(movement, _) => {
            let movement = movement.ok_or("missing best move")?;
            assert!(
                expected == "{legal}" || uci_move(movement) == expected,
                "{expected}"
            );
        }
    }
    Ok(())
}

fn check_hits(hits: u64, expected: &str) -> TestResult {
    let (_, suffix) = expected.split_once(" tbhits ").ok_or("missing tbhits")?;
    let hit_count = suffix
        .split_whitespace()
        .next()
        .ok_or("missing tbhits count")?;
    if hit_count == "{tbhits}" {
        assert!(hits > 0, "{expected}");
    } else {
        assert_eq!(hits, hit_count.parse::<u64>()?, "{expected}");
    }
    Ok(())
}

fn uci_move(movement: Move) -> String {
    let promotion = match movement.promotion() {
        None => "",
        Some(rules::Promotion::Queen) => "q",
        Some(rules::Promotion::Rook) => "r",
        Some(rules::Promotion::Bishop) => "b",
        Some(rules::Promotion::Knight) => "n",
    };
    format!("{}{promotion}", move_name(movement))
}

#[test]
fn catalog_replacement_preserves_the_current_tables_on_error_and_clears_scores_on_success()
-> TestResult {
    with_probe_timeout(|| {
        let request = staged_request(WON_CAPTURE)?;
        let mut game = Game::default();
        assert_eq!(
            game.set_tablebase_directories(&[DIRECTORY])?,
            COMMITTED_COUNTS
        );
        assert!(game.set_tablebase_directories(&[EMPTY]).is_err());
        game.new_game();

        let mut with_tables = Vec::new();
        try_search(&mut game, &request, &mut |report, hits| {
            with_tables.push((report, hits))
        })?;
        assert!(with_tables.last().is_some_and(|(_, hits)| *hits > 0));

        let disabled: &[&str] = &[];
        assert_eq!(
            game.set_tablebase_directories(disabled)?,
            TablebaseCounts {
                wdl_count: 0,
                dtz_count: 0,
                largest_piece_count: 0,
            }
        );
        let without_tables = |game: &mut Game| -> io::Result<Vec<_>> {
            let mut result = Vec::new();
            try_search(game, &request, &mut |mut report, hits| {
                if let SearchReport::FinishedDepth(depth) = &mut report {
                    depth.elapsed = Duration::ZERO;
                }
                result.push((report, hits));
            })?;
            Ok(result)
        };
        assert_eq!(
            without_tables(&mut game)?,
            without_tables(&mut Game::default())?
        );
        Ok(())
    })
}

#[test]
fn an_empty_directory_leaves_the_bench_at_275187_nodes() -> TestResult {
    let mut total = 0;
    for line in include_str!("../../../../verification/expectations/perft/perft.epd").lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (fen, _) = line.split_once(';').ok_or("missing perft counts")?;
        let mut game = Game::default();
        game.set_selective_search(false);
        assert!(game.set_tablebase_directories(&[EMPTY]).is_err());
        let mut latest_nodes = 0;
        try_search(&mut game, &request(fen, 5)?, &mut |report, hits| {
            assert_eq!(hits, 0);
            if let SearchReport::FinishedDepth(depth) = report {
                assert!(depth.nodes > latest_nodes);
                latest_nodes = depth.nodes;
            }
        })?;
        total += latest_nodes;
    }
    assert_eq!(total, 275_187);
    Ok(())
}

#[test]
fn an_interrupted_depth_counts_its_successful_tablebase_probe() -> TestResult {
    with_probe_timeout(|| {
        // The staged depth-one variation of drawn-capture is d3e5 alone, cp 600,
        // with zero hits, whether the search stops at the horizon or looks past
        // it (fisher-esh.8). At depth two the remembered move is tried first and
        // probes WDL: the knights against the king, a draw. Allow only that
        // position after depth one before the node limit interrupts the depth.
        // Past the horizon depth one's total depends on cutoffs (D145), so it is
        // read from depth one searched alone.
        let mut first = Game::default();
        first.set_selective_search(false);
        first.set_tablebase_directories(&[DIRECTORY])?;
        let mut request = staged_request(DRAWN_CAPTURE)?;
        request.limits.depth = Some(1);
        let mut depth_one = None;
        try_search(&mut first, &request, &mut |report, hits| {
            if let SearchReport::FinishedDepth(depth) = report {
                depth_one = Some((depth, hits));
            }
        })?;
        let (depth_one, depth_one_hits) = depth_one.ok_or("depth one did not finish")?;
        let (_, variation) = depth_one.variations.first().ok_or("missing variation")?;
        assert_eq!(
            variation.first().copied().map(uci_move).as_deref(),
            Some("d3e5")
        );
        assert_eq!(depth_one_hits, 0);

        let mut game = Game::default();
        game.set_tablebase_directories(&[DIRECTORY])?;
        game.set_selective_search(false);
        request.limits.depth = Some(2);
        request.limits.nodes = Some(depth_one.nodes + 1);
        let mut reports = Vec::new();
        try_search(&mut game, &request, &mut |report, hits| {
            reports.push((report, hits));
        })?;
        let [
            (SearchReport::FinishedDepth(depth), first_hits),
            (SearchReport::BestMove(..), last_hits),
        ] = reports.as_slice()
        else {
            return Err("expected only a finished depth one and the best move".into());
        };
        assert_eq!(depth.depth, 1);
        assert_eq!(*first_hits, 0);
        assert_eq!(*last_hits, 1);
        Ok(())
    })
}

#[test]
fn a_failed_table_read_ends_the_legacy_report_stream_without_a_best_move() -> TestResult {
    with_probe_timeout(|| {
        let corrupt = std::path::Path::new(DIRECTORY).join("broken/wdl-bad-magic");
        let mut game = Game::default();
        game.set_tablebase_directories(&[corrupt])?;
        // Rxb3 enters KRvKN, whose staged WDL header is corrupted.
        let request = request("4k3/8/8/8/8/Rp6/1n6/4K3 w - - 0 1", 2)?;
        let mut reports = Vec::new();
        search(&mut game, request, &mut |report| reports.push(report));
        let [SearchReport::FinishedDepth(depth)] = reports.as_slice() else {
            return Err("a table read error must stop the stream before BestMove".into());
        };
        assert_eq!(depth.depth, 1);
        Ok(())
    })
}

#[test]
fn stopping_before_a_depth_finishes_keeps_the_ranked_move_and_hits() -> TestResult {
    with_probe_timeout(|| {
        // random-3:295 in root-ranks.tsv. Only f6g6 has the best DTZ rank.
        // The staged root has twenty legal moves in root-moves.tsv.
        let mut game = Game::default();
        game.set_tablebase_directories(&[DIRECTORY])?;
        for before_depth in [true, false] {
            let request = request("7k/4R3/5K2/8/8/8/8/8 w - - 0 1", 4)?;
            request.interrupt.store(before_depth, Ordering::Relaxed);
            let mut reports = Vec::new();
            let nodes = try_run_search::<{ SearchLimits::NODES_BETWEEN_READINGS }>(
                &mut game,
                &request,
                &mut |report, hits| reports.push((report, hits)),
                &Instant::now,
                &mut || request.interrupt.store(true, Ordering::Relaxed),
                SearchLimits::new(&request, 4),
            )?;
            let [(SearchReport::BestMove(Some(movement), None), hits)] = reports.as_slice() else {
                return Err("expected the fallback best move without a finished depth".into());
            };
            assert_eq!(nodes, 0);
            assert_eq!(uci_move(*movement), "f6g6");
            assert_eq!(*hits, 20, "interrupted before depth: {before_depth}");
        }
        Ok(())
    })
}

#[test]
fn ranked_root_hits_are_counted_once_across_finished_depths() -> TestResult {
    with_probe_timeout(|| {
        // random-3:295 ranks twenty moves by DTZ, so D137 disables probes below the root.
        let mut game = Game::default();
        game.set_tablebase_directories(&[DIRECTORY])?;
        let request = request("7k/4R3/5K2/8/8/8/8/8 w - - 0 1", 2)?;
        let mut hits_by_report = Vec::new();
        try_search(&mut game, &request, &mut |_, hits| {
            hits_by_report.push(hits)
        })?;
        assert_eq!(hits_by_report, [20, 20, 20]);
        Ok(())
    })
}

#[test]
fn tablebase_prepares_and_searches_only_eligible_root_moves() -> TestResult {
    with_probe_timeout(|| {
        // random-3:295 in root-ranks.tsv identifies f6g6 as the sole best rank.
        let mut game = Game::default();
        game.set_tablebase_directories(&[DIRECTORY])?;
        let mut request = request("7k/4R3/5K2/8/8/8/8/8 w - - 0 1", 1)?;
        let movement = request
            .position
            .legal_moves()
            .into_iter()
            .find(|&movement| uci_move(movement) != "f6g6")
            .ok_or("need a legal move outside the best rank")?;
        request.eligible_root_moves = vec![movement];

        let mut reports = Vec::new();
        request.interrupt.store(true, Ordering::Relaxed);
        try_search(&mut game, &request, &mut |report, hits| {
            reports.push((report, hits))
        })?;
        assert_eq!(reports, [(SearchReport::BestMove(Some(movement), None), 1)]);

        reports.clear();
        request.interrupt.store(false, Ordering::Relaxed);
        try_search(&mut game, &request, &mut |report, hits| {
            reports.push((report, hits))
        })?;
        let [
            (SearchReport::FinishedDepth(depth), 1),
            (SearchReport::BestMove(Some(best), None), 1),
        ] = reports.as_slice()
        else {
            return Err("expected a finished depth and one ranked root move".into());
        };
        let [(_, variation)] = depth.variations.as_slice() else {
            return Err("expected exactly one variation".into());
        };
        assert_eq!(*best, movement);
        assert_eq!(variation, &[movement]);
        Ok(())
    })
}

#[test]
fn a_failed_root_rank_reports_the_table_read_error_before_the_search() -> TestResult {
    with_probe_timeout(|| {
        let corrupt = std::path::Path::new(DIRECTORY).join("broken/wdl-bad-magic");
        let mut game = Game::default();
        game.set_tablebase_directories(&[corrupt.as_path(), std::path::Path::new(DIRECTORY)])?;
        let request = request("8/8/3R4/1n6/8/5K1k/8/8 w - - 0 1", 1)?;
        let mut reports = Vec::new();
        let error = try_search(&mut game, &request, &mut |report, _| reports.push(report))
            .expect_err("ranking depends on the corrupt KRvKN WDL file");
        assert!(error.to_string().contains("KRvKN.rtbw"), "{error}");
        assert_eq!(reports.as_slice(), &[]);
        Ok(())
    })
}

/// At limit 0 the depth-two score is cp 398, as staged in
/// `verification/expectations/syzygy/sessions/options/limit-0.uci` (`verification/expectations/syzygy/options/options.py
/// --evaluation=tables`); limit 7 gives a table win.
#[test]
fn a_probe_limit_change_discards_scores_under_the_tables() -> TestResult {
    with_probe_timeout(|| probe_limit_sequence([(7, 19_999), (0, 398), (7, 19_999)]))
}

fn probe_limit_sequence(limits: [(usize, i32); 3]) -> TestResult {
    let mut game = Game::default();
    game.set_selective_search(false);
    game.set_tablebase_directories(&[DIRECTORY])?;
    let request = staged_request(WON_CAPTURE)?;

    // Compare the same position after each limit change with a fresh search.
    // At limit 0 the table and its generation are reset. This gives the
    // same starting state as loading the catalog after setting the limit in
    // verification/expectations/syzygy/sessions/options/limit-0.uci:29–36. Its depth-two
    // score is cp 400 (cp 398 under the tables). The score at limit 7 comes
    // from won-capture.uci.
    for (probe_limit, expected) in limits {
        let options = TablebaseProbing {
            syzygy_probe_limit: probe_limit,
            ..TablebaseProbing::default()
        };
        let mut fresh = Game::default();
        fresh.set_tablebase_directories(&[DIRECTORY])?;
        fresh.set_selective_search(false);
        fresh.set_tablebase_probing(options);
        game.set_tablebase_probing(options);

        let search = |game: &mut Game| -> io::Result<Vec<_>> {
            let mut trace = Vec::new();
            try_search(game, &request, &mut |report, hits| {
                if let SearchReport::FinishedDepth(depth) = report {
                    let best = depth.variations.first().map(|(score, _)| *score);
                    trace.push((best, depth.nodes, hits));
                }
            })?;
            Ok(trace)
        };
        let actual = search(&mut game)?;
        assert_eq!(
            actual.get(1).and_then(|depth| depth.0),
            Some(Score::Centipawns(expected))
        );
        assert_eq!(actual, search(&mut fresh)?, "limit {probe_limit}");
    }
    Ok(())
}

#[test]
fn changing_syzygy_options_clears_the_table_only_when_the_settings_in_use_change() -> TestResult {
    let mut game = Game::default();
    game.set_tablebase_directories(&[DIRECTORY])?;
    let request = request(&Position::starting().to_fen(), 3)?;
    let nodes_at_depth_three = |game: &mut Game| -> io::Result<u64> {
        let mut nodes = 0;
        try_search(game, &request, &mut |report, _| {
            if let SearchReport::FinishedDepth(depth) = report {
                nodes = depth.nodes;
            }
        })?;
        Ok(nodes)
    };

    let fresh_nodes = |options| -> io::Result<u64> {
        let mut fresh = Game::default();
        fresh.set_tablebase_directories(&[DIRECTORY])?;
        fresh.set_tablebase_probing(options);
        nodes_at_depth_three(&mut fresh)
    };

    let mut options = TablebaseProbing::default();
    assert_eq!(nodes_at_depth_three(&mut game)?, fresh_nodes(options)?);
    options.syzygy_probe_depth = 2;
    game.set_tablebase_probing(options);
    assert!(nodes_at_depth_three(&mut game)? < fresh_nodes(options)?);

    // Lowering the limit to four activates the requested depth. From then
    // on, changing the depth or the fifty-move rule also clears the table.
    options.syzygy_probe_limit = 4;
    game.set_tablebase_probing(options);
    assert_eq!(nodes_at_depth_three(&mut game)?, fresh_nodes(options)?);

    options.syzygy_probe_depth = 3;
    game.set_tablebase_probing(options);
    assert_eq!(nodes_at_depth_three(&mut game)?, fresh_nodes(options)?);

    options.fifty_move_rule = false;
    game.set_tablebase_probing(options);
    assert_eq!(nodes_at_depth_three(&mut game)?, fresh_nodes(options)?);
    Ok(())
}

#![cfg(test)]

use std::cell::Cell;

use super::*;

// The first position in verification/expectations/go-mate/sessions/stops-mating.uci.
const MATE_IN_ONE: &str = "7k/8/5KQ1/8/8/8/8/8 w - - 0 1";

#[test]
fn go_infinite_mate_never_starts_depth_two() -> Result<(), rules::FenError> {
    let request = SearchRequest {
        position: Position::from_fen(MATE_IN_ONE)?,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        limits: Limits {
            infinite: true,
            mate: Some(1),
            ..Limits::default()
        },
        requested_variations: NonZeroU8::MIN,
        interrupt: Arc::default(),
        pondering: Arc::default(),
        started: Instant::now(),
    };
    let depth_one_reported = Cell::new(false);
    let mut reports = Vec::new();
    search_with_elapsed_time(
        &mut Game::default(),
        &request,
        &mut |report| {
            if matches!(report, SearchReport::FinishedDepth(_)) {
                depth_one_reported.set(true);
            }
            reports.push(report);
        },
        &|| request.started,
        &mut || {
            // No stop is sent. Starting another depth would enter a node
            // after the depth 1 report, before it could report depth 2.
            assert!(!depth_one_reported.get(), "depth 2 started before stop");
        },
        2,
    );
    assert_mate_in_one(&reports);
    Ok(())
}

#[test]
fn a_large_mate_limit_stops_at_depth_one() -> Result<(), rules::FenError> {
    let position = Position::from_fen(MATE_IN_ONE)?;
    for mate in [1 << 63, u64::MAX] {
        let (_, reports) = run_with_limits(
            position,
            Limits {
                depth: Some(2),
                mate: Some(mate),
                ..Limits::default()
            },
            u8::MAX,
        );
        assert_mate_in_one(&reports);
    }
    Ok(())
}

fn assert_mate_in_one(reports: &[SearchReport]) {
    let [
        SearchReport::FinishedDepth(depth),
        SearchReport::BestMove(best_move, None),
    ] = reports
    else {
        unreachable!("expected depth 1 and its best move, got {reports:?}");
    };
    assert_eq!(depth.depth, 1);
    assert_eq!(
        depth.variations.first().map(|(score, _)| *score),
        Some(Score::Mate {
            plies: 1,
            winning: true,
        })
    );
    assert_eq!(move_text(*best_move).as_deref(), Some("g6g7"));
}

#[test]
fn a_positive_mate_limit_lifts_the_default_depth() -> Result<(), rules::FenError> {
    // The second search in verification/expectations/go-mate/sessions/stops-mated.uci.
    let position = Position::from_fen("8/8/8/8/8/2K5/3R4/2k5 b - - 0 1")?;
    for (mate, expected_depth) in [(None, 4), (Some(0), 4), (Some(3), 6)] {
        let (_, reports) = run_with_limits(
            position,
            Limits {
                mate,
                ..Limits::default()
            },
            7,
        );
        let [
            ..,
            SearchReport::FinishedDepth(last_depth),
            SearchReport::BestMove(..),
        ] = reports.as_slice()
        else {
            unreachable!("expected finished depths and a best move");
        };
        assert_eq!(last_depth.depth, expected_depth, "mate {mate:?}");
    }
    Ok(())
}

#[test]
fn only_the_top_variation_can_meet_the_mate_limit() -> Result<(), Box<dyn std::error::Error>> {
    // Depths, scores and moves from python-chess 1.11.2 and the minimax.py
    // section of verification/expectations/go-mate/reference.txt at 3bae0507, run with
    // --evaluation=tables --past-the-horizon before implementation.
    let position = Position::from_fen("6k1/8/4K3/8/8/8/8/Q7 b - - 0 1")?;
    let legal = position.legal_moves();
    assert_eq!(legal.len(), 2);
    let f8 = legal
        .into_iter()
        .find(|&movement| move_name(movement) == "g8f8")
        .ok_or("g8f8 must be legal")?;
    let request = SearchRequest {
        position,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        limits: Limits {
            depth: Some(3),
            mate: Some(1),
            ..Limits::default()
        },
        requested_variations: NonZeroU8::MIN.saturating_add(1),
        interrupt: Arc::default(),
        pondering: Arc::default(),
        started: Instant::now(),
    };
    let run = |request: &SearchRequest| -> io::Result<Vec<SearchReport>> {
        let mut reports = Vec::new();
        try_search(&mut Game::default(), request, &mut |report, _| {
            reports.push(report)
        })?;
        Ok(reports)
    };
    let reports = run(&request)?;
    let [
        _,
        SearchReport::FinishedDepth(two),
        SearchReport::FinishedDepth(three),
        SearchReport::BestMove(best, _),
    ] = reports.as_slice()
    else {
        return Err(format!("expected to reach depth 3: {reports:?}").into());
    };
    assert_eq!((two.depth, three.depth), (2, 3));
    let mating_variation = assert_depth_two_variations(two)?;
    let Some((score, moves)) = three.variations.first() else {
        return Err("expected a top variation at depth 3".into());
    };
    assert_eq!(*score, Score::Centipawns(-1018));
    assert_eq!(*best, moves.first().copied());
    assert_eq!(move_text(*best).as_deref(), Some("g8h7"));

    let reports = run(&SearchRequest {
        eligible_root_moves: vec![f8],
        ..request
    })?;
    let [
        _,
        SearchReport::FinishedDepth(two),
        SearchReport::BestMove(best, _),
    ] = reports.as_slice()
    else {
        return Err(format!("expected to stop at depth 2: {reports:?}").into());
    };
    assert_eq!(two.depth, 2);
    assert_eq!(
        two.variations.as_slice(),
        std::slice::from_ref(mating_variation)
    );
    assert_eq!(*best, Some(f8));
    Ok(())
}

fn assert_depth_two_variations(depth: &FinishedDepth) -> io::Result<&(Score, Vec<Move>)> {
    let [(top, top_moves), second] = depth.variations.as_slice() else {
        return Err(io::Error::other("expected two variations at depth 2"));
    };
    assert_eq!(*top, Score::Centipawns(-1024));
    assert_eq!(
        move_text(top_moves.first().copied()).as_deref(),
        Some("g8h7")
    );
    let (score, moves) = second;
    assert_eq!(
        *score,
        Score::Mate {
            plies: 2,
            winning: false,
        }
    );
    assert_eq!(
        moves.iter().copied().map(move_name).collect::<Vec<_>>(),
        ["g8f8", "a1h8"]
    );
    Ok(second)
}

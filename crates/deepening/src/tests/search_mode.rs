#![cfg(test)]
use std::{io, num::NonZeroU8, sync::Arc, time::Instant};

use rules::Position;

use crate::{Game, Limits, SearchReport, SearchRequest, try_search};

const POSITIONS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/perft/perft.epd"
));
// The six counts and the sum are the retained signature in
// crates/bench/tests/signature.rs at e2c3631b.
const EXACT: [u64; 6] = [13_366, 110_730, 3_616, 26_488, 47_894, 73_093];

fn request(position: Position, limits: Limits) -> SearchRequest {
    SearchRequest {
        position,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        requested_variations: NonZeroU8::MIN,
        limits,
        started: Instant::now(),
        interrupt: Arc::default(),
        pondering: Arc::default(),
    }
}

#[test]
fn exact_depth_five_keeps_all_six_bench_counts() -> io::Result<()> {
    let fens = POSITIONS
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(';').map(|(fen, _)| fen.trim()));
    let mut counts = Vec::new();
    for fen in fens {
        let position = Position::from_fen(fen).map_err(io::Error::other)?;
        let mut game = Game::default();
        game.set_selective_search(false);
        let request = request(
            position,
            Limits {
                depth: Some(5),
                ..Limits::default()
            },
        );
        let mut count = None;
        try_search(&mut game, &request, &mut |report, _| {
            if let SearchReport::FinishedDepth(depth) = report
                && depth.depth == 5
            {
                assert!(count.replace(depth.nodes).is_none());
            }
        })?;
        counts.push(count.expect("a bench position must finish depth 5"));
    }
    assert_eq!(counts, EXACT);
    assert_eq!(counts.iter().sum::<u64>(), 275_187);
    Ok(())
}

#[test]
fn staged_node_limits_are_charged_exactly_in_both_modes() -> io::Result<()> {
    const MATES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/iteration-18/mates.tsv"
    ));
    const COMMANDS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/iteration-18/mate-commands.tsv"
    ));
    let roots: std::collections::BTreeMap<_, _> = MATES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .skip(1)
        .map(|line| {
            let mut fields = line.split('\t');
            match (fields.next(), fields.nth(1)) {
                (Some(id), Some(fen)) => Ok((id, fen)),
                _ => Err(io::Error::other(format!(
                    "missing mate case fields: {line}"
                ))),
            }
        })
        .collect::<io::Result<_>>()?;
    let mut applicable = 0;
    for line in COMMANDS
        .lines()
        .filter(|line| !line.starts_with('#'))
        .skip(1)
    {
        let mut fields = line.split('\t');
        let (Some(id), Some(command), Some(multipv)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(io::Error::other(format!(
                "missing mate command fields: {line}"
            )));
        };
        let Some(limit) = command.strip_prefix("go nodes ") else {
            continue;
        };
        let limit: u64 = limit.parse().map_err(io::Error::other)?;
        let multipv: NonZeroU8 = multipv.parse().map_err(io::Error::other)?;
        for selective in [false, true] {
            let position = Position::from_fen(
                roots
                    .get(id)
                    .ok_or_else(|| io::Error::other(format!("missing mate root {id}")))?,
            )
            .map_err(io::Error::other)?;
            let mut request = request(
                position,
                Limits {
                    nodes: Some(limit),
                    ..Limits::default()
                },
            );
            request.requested_variations = multipv;
            let mut game = Game::default();
            game.set_selective_search(selective);
            let mut reports = Vec::new();
            let entered = crate::search_with_elapsed_time(
                &mut game,
                &request,
                &mut |report| reports.push(report),
                &|| request.started,
                &mut || {},
                u8::MAX,
            );
            assert_eq!(entered, limit, "{id} selective={selective}");
            for report in reports {
                if let SearchReport::FinishedDepth(depth) = report {
                    assert!(depth.nodes <= limit, "{depth:?}");
                }
            }
            applicable += 1;
        }
    }
    assert!(applicable != 0);
    Ok(())
}

// The retained D91 witness distinguishes a warm table from an empty one.
const AFTER_NF3: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2";

#[test]
fn changing_away_and_back_without_search_keeps_the_warm_table() -> io::Result<()> {
    let position = Position::from_fen(AFTER_NF3).map_err(io::Error::other)?;
    let mut game = Game::default();
    let cold = depth_three_nodes(position, &mut game)?;
    assert_ne!(
        depth_three_nodes(position, &mut game)?,
        cold,
        "warm control"
    );
    game.set_selective_search(false);
    game.set_selective_search(true);
    assert_ne!(
        depth_three_nodes(position, &mut game)?,
        cold,
        "a mode round trip without a search must keep the warm table"
    );
    Ok(())
}

#[test]
fn changing_a_game_mode_reaches_the_table_used_by_deepening() -> io::Result<()> {
    let position = Position::from_fen(AFTER_NF3).map_err(io::Error::other)?;
    let mut game = Game::default();
    let selective = depth_three_nodes(position, &mut game)?;
    let mut exact_game = Game::default();
    exact_game.set_selective_search(false);
    let exact = depth_three_nodes(position, &mut exact_game)?;
    assert_ne!(
        depth_three_nodes(position, &mut game)?,
        selective,
        "selective reuse control"
    );
    game.set_selective_search(false);
    assert_eq!(
        depth_three_nodes(position, &mut game)?,
        exact,
        "selective to exact must clear"
    );
    assert_ne!(
        depth_three_nodes(position, &mut game)?,
        exact,
        "exact reuse control"
    );
    game.set_selective_search(true);
    assert_eq!(
        depth_three_nodes(position, &mut game)?,
        selective,
        "exact to selective must clear"
    );
    Ok(())
}

fn depth_three_nodes(position: Position, game: &mut Game) -> io::Result<u64> {
    let request = request(
        position,
        Limits {
            depth: Some(3),
            ..Limits::default()
        },
    );
    let mut nodes = None;
    try_search(game, &request, &mut |report, _| {
        if let SearchReport::FinishedDepth(report) = report
            && report.depth == 3
        {
            nodes = Some(report.nodes);
        }
    })?;
    nodes.ok_or_else(|| io::Error::other("game did not finish depth three"))
}

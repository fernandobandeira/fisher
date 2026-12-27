#![cfg(test)]
//! Charged nodes include the unfinished depth while reported nodes do not.

use std::{io, num::NonZeroU8, sync::Arc, time::Instant};

use rules::Position;

use crate::{Game, Limits, SearchReport, SearchRequest, search_with_elapsed_time};

const DELIVERY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-19/delivery.tsv"
));

#[test]
fn node_limits_return_the_total_and_deliver_only_the_last_finished_depth() -> io::Result<()> {
    let mut cases = DELIVERY.lines().filter(|line| !line.starts_with('#'));
    let header: Vec<_> = cases.next().unwrap().split('\t').collect();
    let mut count = 0;
    for line in cases {
        count += 1;
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), header.len());
        let field = |name: &str| {
            *fields
                .get(
                    header
                        .iter()
                        .position(|name_in_header| *name_in_header == name)
                        .unwrap(),
                )
                .unwrap()
        };
        check_delivery(field)?;
    }
    assert!(count > 0, "missing delivery cases");
    Ok(())
}

fn check_delivery(field: impl Fn(&str) -> &'static str) -> io::Result<()> {
    let id = field("name");
    let nodes: u64 = field("nodes").parse().map_err(io::Error::other)?;
    let reported: u64 = field("last-reported-nodes")
        .parse()
        .map_err(io::Error::other)?;
    let depth: u8 = field("last-finished-depth")
        .parse()
        .map_err(io::Error::other)?;
    let command: u64 = field("go")
        .strip_prefix("go nodes ")
        .unwrap()
        .parse()
        .map_err(io::Error::other)?;
    let position = Position::from_fen(field("fen")).map_err(io::Error::other)?;
    let (charged, asks, reports) = run(
        position,
        Limits {
            nodes: Some(command),
            ..Limits::default()
        },
    );
    assert_eq!(charged, nodes, "{id}: charged through interruption");
    assert_eq!(asks, nodes + 1, "{id}: one final refusal");
    let (best_move, finished) = reports.split_last().unwrap();
    let Some(SearchReport::FinishedDepth(last)) = finished.last() else {
        unreachable!("{id}: no finished depth");
    };
    assert_eq!(
        finished.len(),
        usize::from(depth),
        "{id}: number of completed depths"
    );
    assert_eq!(last.depth, depth, "{id}: last completed depth");
    assert_eq!(last.nodes, reported, "{id}: completed depth nodes");
    let variation = &last.variations.first().unwrap().1;
    assert_eq!(
        best_move,
        &SearchReport::BestMove(
            variation.first().copied(),
            variation.get(1).copied().map(Box::new)
        ),
        "{id}"
    );
    check_fresh_depth(position, depth, reported, &reports, id);
    Ok(())
}

fn run(position: Position, limits: Limits) -> (u64, u64, Vec<SearchReport>) {
    let started = Instant::now();
    let request = SearchRequest {
        position,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        requested_variations: NonZeroU8::MIN,
        limits,
        interrupt: Arc::default(),
        pondering: Arc::default(),
        started,
    };
    let mut game = Game::default();
    game.set_selective_search(true);
    let mut reports = Vec::new();
    let mut asks = 0;
    let charged = search_with_elapsed_time(
        &mut game,
        &request,
        &mut |report| reports.push(report),
        &|| started,
        &mut || asks += 1,
        u8::MAX,
    );
    (charged, asks, reports)
}

fn check_fresh_depth(
    position: Position,
    depth: u8,
    reported: u64,
    reports: &[SearchReport],
    id: &str,
) {
    let (control_charged, _, control) = run(
        position,
        Limits {
            depth: Some(u64::from(depth)),
            ..Limits::default()
        },
    );
    assert_eq!(
        control_charged, reported,
        "{id}: fresh completed-depth charge"
    );
    // Both runs use the same fixed clock, so SearchReport equality compares
    // their deterministic depths, scores, variations and final best move.
    assert_eq!(
        reports,
        control.as_slice(),
        "{id}: interrupted result differs from the fresh completed-depth search"
    );
}

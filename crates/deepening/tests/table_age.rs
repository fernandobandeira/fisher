use std::{error::Error, num::NonZeroU8, sync::Arc, time::Instant};

use deepening::{Game, Limits, SearchReport, SearchRequest, TablebaseProbing, try_search};
use rules::Position;
use search::{MoveOrderMemory, TranspositionTable, minimax_variations_with_tablebase};

const DEPTH: u8 = 8;
const GOS: usize = 2;
const TABLE_MIB: usize = 1;

type NodeTotals = Vec<Vec<(u8, u64)>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Advance {
    OncePerGo,
    OncePerDepth,
    Never,
}

fn deepening_nodes(position: Position) -> Result<NodeTotals, Box<dyn Error>> {
    let mut game = Game::default();
    game.set_selective_search(false);
    assert!(game.set_table_size(TABLE_MIB));
    (0..GOS)
        .map(|_| {
            let request = SearchRequest {
                position,
                earlier: Arc::default(),
                eligible_root_moves: Vec::new(),
                limits: Limits {
                    depth: Some(u64::from(DEPTH)),
                    ..Limits::default()
                },
                requested_variations: NonZeroU8::MIN,
                interrupt: Arc::default(),
                pondering: Arc::default(),
                started: Instant::now(),
            };
            let mut depths = Vec::new();
            try_search(&mut game, &request, &mut |report, _| {
                if let SearchReport::FinishedDepth(finished) = report {
                    depths.push((finished.depth, finished.nodes));
                }
            })?;
            Ok(depths)
        })
        .collect()
}

fn search_nodes(position: &Position, advance: Advance) -> Result<NodeTotals, Box<dyn Error>> {
    let mut table = TranspositionTable::of_mib(TABLE_MIB).ok_or("could not allocate table")?;
    (0..GOS)
        .map(|_| {
            if advance == Advance::OncePerGo {
                table.next_go();
            }
            let mut memory =
                MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &[]);
            let mut nodes = 0;
            (1..=DEPTH)
                .map(|depth| {
                    if advance == Advance::OncePerDepth {
                        table.next_go();
                    }
                    let (finished, _) = minimax_variations_with_tablebase(
                        position,
                        &[],
                        depth,
                        NonZeroU8::MIN,
                        &mut memory,
                        (&mut table, None),
                        &mut || false,
                    )?;
                    nodes += finished.ok_or("depth did not finish")?.nodes;
                    Ok((depth, nodes))
                })
                .collect()
        })
        .collect()
}

/// Stockfish 19 (edb0d9d, src/search.cpp:204) advances the table before
/// iterative deepening. D91 keeps move order memory for one go.
#[test]
fn advances_table_age_once_per_go() -> Result<(), Box<dyn Error>> {
    let (fen, _) = include_str!("../../../verification/expectations/perft/perft.epd")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(';'))
        .nth(2)
        .ok_or("missing perft position 3")?;
    let position = Position::from_fen(fen.trim())?;
    let expected = search_nodes(&position, Advance::OncePerGo)?;

    assert_eq!(
        deepening_nodes(position)?,
        expected,
        "cumulative nodes at each finished depth of each go"
    );

    // If a control starts agreeing, find a fixed-depth sequence that still
    // distinguishes both controls and verify it on both broken deepening copies.
    assert_ne!(
        expected,
        search_nodes(&position, Advance::OncePerDepth)?,
        "advancing once per depth gave the same cumulative nodes"
    );
    assert_ne!(
        expected,
        search_nodes(&position, Advance::Never)?,
        "never advancing gave the same cumulative nodes"
    );
    Ok(())
}

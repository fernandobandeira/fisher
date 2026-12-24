use std::{
    io,
    num::NonZeroU8,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use rules::{Color, Move, Position};
use search::{MoveOrderMemory, TranspositionTable, minimax_variations_with_tablebase};
use tablebase::Tablebase;

pub use search::{Score, TablebaseProbing};

/// The counts reported after setting the tablebase directories.
#[derive(Debug, PartialEq, Eq)]
pub struct TablebaseCounts {
    /// The number of WDL tables found.
    pub wdl_count: usize,
    /// The number of DTZ tables found.
    pub dtz_count: usize,
    /// The largest piece count of any table found.
    pub largest_piece_count: usize,
}

/// The transposition table, tablebase and search settings kept from one go to the next.
pub struct Game {
    table: TranspositionTable,
    tablebase: Option<Tablebase>,
    tablebase_probing: TablebaseProbing,
    selective_search: bool,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            table: TranspositionTable::default(),
            tablebase: None,
            tablebase_probing: TablebaseProbing::default(),
            selective_search: true,
        }
    }
}

#[cfg(not(test))]
const TABLE_OF: fn(usize) -> Option<TranspositionTable> = TranspositionTable::of_mib;
#[cfg(test)]
const TABLE_OF: fn(usize) -> Option<TranspositionTable> = tests::table_size::recording_table_of;

impl Game {
    /// Frees the current table before allocating an empty table of the given size in MiB.
    /// If allocation fails, returns false and leaves the game without a usable table.
    /// The caller must not search with the game after a false result.
    #[expect(
        clippy::expect_used,
        clippy::missing_panics_doc,
        reason = "a table of zero entries needs no allocation"
    )]
    #[must_use]
    pub fn set_table_size(&mut self, mib: usize) -> bool {
        self.table = TranspositionTable::of_mib(0).expect("a table of zero entries always fits");
        let Some(table) = TABLE_OF(mib) else {
            return false;
        };
        self.table = table;
        true
    }

    /// Replaces the tablebase catalog with tables from directories in order.
    /// Returns the WDL count, DTZ count and largest piece count.
    /// An empty slice disables the tablebase and returns zero in each field.
    /// A successful call clears the transposition table.
    ///
    /// # Errors
    ///
    /// Returns an I/O error and keeps the current catalog if a directory
    /// cannot be read or a nonempty list provides no WDL tables.
    pub fn set_tablebase_directories(
        &mut self,
        directories: &[impl AsRef<Path>],
    ) -> io::Result<TablebaseCounts> {
        let tablebase = if directories.is_empty() {
            None
        } else {
            Some(Tablebase::open(directories)?)
        };
        let found = if let Some(catalog) = &tablebase {
            TablebaseCounts {
                wdl_count: catalog.wdl_count(),
                dtz_count: catalog.dtz_count(),
                largest_piece_count: catalog.largest_piece_count(),
            }
        } else {
            TablebaseCounts {
                wdl_count: 0,
                dtz_count: 0,
                largest_piece_count: 0,
            }
        };
        self.tablebase = tablebase;
        self.table.clear();
        Ok(found)
    }

    /// Sets the Syzygy probing options for later searches.
    /// Clears remembered scores when the settings in use change.
    pub fn set_tablebase_probing(&mut self, options: TablebaseProbing) {
        if let Some(tables) = &self.tablebase
            && options.changes_probing(self.tablebase_probing, tables)
        {
            self.table.clear();
        }
        self.tablebase_probing = options;
    }

    /// Chooses selective or exact search for later searches.
    /// The transposition table is cleared when a search first uses the other mode.
    pub fn set_selective_search(&mut self, selective: bool) {
        self.selective_search = selective;
    }

    /// Starts a game with an empty transposition table.
    pub fn new_game(&mut self) {
        self.table.clear();
    }
}

/// Limits supplied together with an accepted go.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Limits {
    pub depth: Option<u64>,
    pub nodes: Option<u64>,
    /// Stop at a finished depth whose variation 1 has a mate within this
    /// many moves, for either side. Zero is treated as absent.
    pub mate: Option<u64>,
    pub movetime: Option<Duration>,
    pub infinite: bool,
    pub wtime: Option<Duration>,
    pub btime: Option<Duration>,
    pub winc: Option<Duration>,
    pub binc: Option<Duration>,
    pub movestogo: Option<u64>,
}

/// Everything needed to search the position of an accepted go.
#[derive(Debug)]
pub struct SearchRequest {
    pub position: Position,
    /// The earlier positions of the game, oldest first, excluding the root.
    pub earlier: Arc<[Position]>,
    /// The eligible root moves (see GLOSSARY.md). An empty vector means
    /// every legal root move. Search keeps only legal moves, once each,
    /// in legal order. If none of the supplied moves is legal, every root
    /// move is eligible.
    pub eligible_root_moves: Vec<Move>,
    pub limits: Limits,
    pub requested_variations: NonZeroU8,
    pub interrupt: Arc<AtomicBool>,
    /// Set for `go ponder` and cleared on `ponderhit`. While set, no time
    /// limit ends the search.
    pub pondering: Arc<AtomicBool>,
    pub started: Instant,
}

/// One finished depth, with nodes and elapsed time totaled since the go.
/// Depth 0 means the root has no legal move. Its info line carries no nodes,
/// time or principal variation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedDepth {
    pub depth: u8,
    /// The deepest ply reached at this depth. Zero for a root with no legal move.
    pub selective_depth: u8,
    pub nodes: u64,
    pub elapsed: Duration,
    /// The root score at depth 0. A searched depth has no terminal score.
    pub terminal_score: Option<Score>,
    /// Reported scores and their variations, best first by tablebase rank when
    /// available, then by search score. Empty only at depth 0.
    pub variations: Vec<(Score, Vec<Move>)>,
}

/// Reports from the work of a search, in the order the session consumes them.
///
/// A search sends zero or more `FinishedDepth` reports in increasing depth,
/// then exactly one `BestMove`, and nothing after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchReport {
    FinishedDepth(FinishedDepth),
    /// The move to send as `bestmove`: the best move of the last finished
    /// depth. If no depth finished, use the first move of the best tablebase rank
    /// when available, or the first legal move. `None` only at a terminal root.
    /// The second move is the ponder move from variation 1 of that depth,
    /// when it has one.
    /// The ponder move is boxed to keep the report smaller than two moves.
    BestMove(Option<Move>, Option<Box<Move>>),
}

/// Reports each finished depth, then `BestMove` with the best move and its
/// ponder move, when available.
/// If interrupted or limited before depth 1 finishes, report the fallback
/// described by `SearchReport::BestMove`. A zero depth, node or time limit
/// permits no searched depth.
/// A terminal root reports depth 0 then `BestMove(None, None)`, even if interrupted.
/// If a table read fails, reporting ends without a best move. Call
/// `try_search` to receive the I/O error and tablebase hit counts.
#[expect(
    clippy::needless_pass_by_value,
    reason = "The worker owns the request throughout the search"
)]
pub fn search(game: &mut Game, request: SearchRequest, report: &mut dyn FnMut(SearchReport)) {
    drop(try_search(game, &request, &mut |event, _| report(event)));
}

/// Searches the game and reports the cumulative tablebase hits alongside each
/// report. The first searched depth includes one hit per root move if the root
/// was ranked. An I/O error ends the search at the failing probe.
///
/// # Errors
///
/// Returns an I/O error if a table needed for the search cannot be read.
pub fn try_search(
    game: &mut Game,
    request: &SearchRequest,
    report: &mut dyn FnMut(SearchReport, u64),
) -> io::Result<()> {
    try_run_search::<{ SearchLimits::NODES_BETWEEN_READINGS }>(
        game,
        request,
        report,
        &Instant::now,
        &mut || {},
        SearchLimits::new(request, u8::MAX),
    )?;
    Ok(())
}

struct SearchLimits<'a> {
    interrupt: &'a AtomicBool,
    pondering: &'a AtomicBool,
    was_pondering: bool,
    depth_limit: u8,
    search_time: Option<Duration>,
    search_time_from_clock: Option<Duration>,
    node_limit: Option<u64>,
    mate_limit: Option<u64>,
    nodes: u64,
}

impl<'a> SearchLimits<'a> {
    const MARGIN: Duration = Duration::from_millis(10);
    const NODES_BETWEEN_READINGS: u64 = 1024;
    const DEPTH_GROWTH_FACTOR: u32 = 9;

    fn new(request: &'a SearchRequest, depth_cap: u8) -> Self {
        let limits = &request.limits;
        let time_for_move_from_clock =
            Self::time_for_move_from_clock(limits, request.position.side_to_move());
        let mate_limit = limits.mate.filter(|&moves| moves > 0);
        Self {
            interrupt: &request.interrupt,
            pondering: &request.pondering,
            was_pondering: request.pondering.load(Ordering::Relaxed),
            depth_limit: Self::depth_limit(
                limits,
                depth_cap,
                time_for_move_from_clock.is_some() || mate_limit.is_some(),
            ),
            search_time: limits
                .movetime
                .into_iter()
                .chain(time_for_move_from_clock)
                .min()
                .map(|time| time.saturating_sub(Self::MARGIN)),
            search_time_from_clock: time_for_move_from_clock
                .map(|time| time.saturating_sub(Self::MARGIN)),
            node_limit: limits.nodes,
            mate_limit,
            nodes: 0,
        }
    }

    fn time_for_move_from_clock(limits: &Limits, side_to_move: Color) -> Option<Duration> {
        const DEFAULT_MOVES_TO_GO: u64 = 30;
        let (clock, increment) = match side_to_move {
            Color::White => (limits.wtime, limits.winc),
            Color::Black => (limits.btime, limits.binc),
        };
        let moves_to_go = limits
            .movestogo
            .filter(|&moves| moves > 0)
            .unwrap_or(DEFAULT_MOVES_TO_GO);
        clock.map(|clock| {
            // Divide in whole milliseconds before adding the increment.
            let millis = clock.as_millis() / u128::from(moves_to_go);
            let whole_millis = Duration::new(
                u64::try_from(millis / 1000).unwrap_or(u64::MAX),
                u32::try_from(millis % 1000).unwrap_or_default() * 1_000_000,
            );
            whole_millis
                .saturating_add(increment.unwrap_or_default())
                .min(clock)
        })
    }

    fn depth_limit(limits: &Limits, depth_cap: u8, has_clock_or_mate: bool) -> u8 {
        const DEFAULT_DEPTH: u8 = 4;
        if let Some(depth) = limits.depth {
            // Clamping to a u8 cap leaves only the low byte populated.
            let [depth, ..] = depth.min(u64::from(depth_cap)).to_le_bytes();
            depth
        } else if has_clock_or_mate
            || limits.infinite
            || limits.movetime.is_some()
            || limits.nodes.is_some()
        {
            depth_cap
        } else {
            depth_cap.min(DEFAULT_DEPTH)
        }
    }

    fn mate_found(&self, score: Score) -> bool {
        // Round the plies up to moves so a large limit need not be doubled.
        matches!((score, self.mate_limit), (Score::Mate { plies, .. }, Some(moves))
            if u64::from(plies).div_ceil(2) <= moves)
    }

    fn interrupted(&self) -> bool {
        self.interrupt.load(Ordering::Relaxed)
    }

    fn start_depth(
        &self,
        elapsed: &dyn Fn() -> Duration,
        last_depth_duration: Option<Duration>,
    ) -> Option<Duration> {
        if self.interrupted() {
            return None;
        }
        let started = self.search_time.map_or(Duration::ZERO, |_| elapsed());
        if self.pondering.load(Ordering::Relaxed) {
            return (self.node_limit != Some(self.nodes)).then_some(started);
        }
        if self.search_time.is_some_and(|limit| started >= limit) {
            return None;
        }
        let forecast = last_depth_duration
            .unwrap_or_default()
            .saturating_mul(Self::DEPTH_GROWTH_FACTOR);
        if self
            .search_time_from_clock
            .is_some_and(|time| forecast > time.saturating_sub(started))
        {
            return None;
        }
        (self.node_limit != Some(self.nodes)).then_some(started)
    }

    fn stop_before_node<const NODES_BETWEEN_READINGS: u64>(
        &mut self,
        elapsed: &dyn Fn() -> Duration,
    ) -> bool {
        if self.interrupted()
            || self.node_limit == Some(self.nodes)
            || self.time_limit_reached::<NODES_BETWEEN_READINGS>(elapsed)
        {
            return true;
        }
        self.nodes = self.nodes.saturating_add(1);
        false
    }

    fn time_limit_reached<const NODES_BETWEEN_READINGS: u64>(
        &mut self,
        elapsed: &dyn Fn() -> Duration,
    ) -> bool {
        self.search_time.is_some_and(|limit| {
            let pondering = self.pondering.load(Ordering::Relaxed);
            let was_pondering = std::mem::replace(&mut self.was_pondering, pondering);
            // Read the time at the first node after ponderhit, then at the
            // same interval as a search that never pondered.
            !pondering
                && (was_pondering
                    || self.nodes % NODES_BETWEEN_READINGS == NODES_BETWEEN_READINGS - 1)
                && elapsed() >= limit
        })
    }
}

#[cfg(test)]
fn search_with_elapsed_time(
    game: &mut Game,
    request: &SearchRequest,
    report: &mut dyn FnMut(SearchReport),
    now: &dyn Fn() -> Instant,
    before_node: &mut dyn FnMut(),
    depth_cap: u8,
) -> u64 {
    run_search::<{ SearchLimits::NODES_BETWEEN_READINGS }>(
        game,
        request,
        report,
        now,
        before_node,
        SearchLimits::new(request, depth_cap),
    )
}

#[cfg(test)]
fn run_search<const NODES_BETWEEN_READINGS: u64>(
    game: &mut Game,
    request: &SearchRequest,
    report: &mut dyn FnMut(SearchReport),
    now: &dyn Fn() -> Instant,
    before_node: &mut dyn FnMut(),
    limits: SearchLimits<'_>,
) -> u64 {
    try_run_search::<NODES_BETWEEN_READINGS>(
        game,
        request,
        &mut |event, _| report(event),
        now,
        before_node,
        limits,
    )
    .unwrap()
}

fn try_run_search<const NODES_BETWEEN_READINGS: u64>(
    game: &mut Game,
    request: &SearchRequest,
    report: &mut dyn FnMut(SearchReport, u64),
    now: &dyn Fn() -> Instant,
    before_node: &mut dyn FnMut(),
    mut limits: SearchLimits<'_>,
) -> io::Result<u64> {
    game.table.next_go();
    let Some(fallback) = fallback_root_move(request) else {
        let result = search::minimax(&request.position, 1);
        report(
            SearchReport::FinishedDepth(FinishedDepth {
                depth: 0,
                selective_depth: 0,
                nodes: result.nodes,
                elapsed: Duration::ZERO,
                terminal_score: Some(result.score),
                variations: Vec::new(),
            }),
            0,
        );
        report(SearchReport::BestMove(None, None), 0);
        return Ok(0);
    };

    let elapsed = || now().duration_since(request.started);
    let mut memory = MoveOrderMemory::with_tablebase_probing(
        game.tablebase_probing,
        &request.eligible_root_moves,
    )
    .with_selective_search(game.selective_search);
    let ranked = if let Some(tables) = &game.tablebase {
        memory.prepare_tablebase(&request.position, &request.earlier, tables)?
    } else {
        None
    };
    let (mut best_move, mut tablebase_hits) = ranked.unwrap_or((fallback, 0));
    let mut ponder_move = None;
    let mut last_depth_duration = None;
    for depth in 1..=limits.depth_limit {
        let Some(started) = limits.start_depth(&elapsed, last_depth_duration) else {
            break;
        };
        let (result, hits) = minimax_variations_with_tablebase(
            &request.position,
            &request.earlier,
            depth,
            request.requested_variations,
            &mut memory,
            (&mut game.table, game.tablebase.as_ref()),
            &mut || {
                before_node();
                limits.stop_before_node::<NODES_BETWEEN_READINGS>(&elapsed)
            },
        )?;
        tablebase_hits += hits;
        let Some(result) = result else {
            break;
        };
        let Some((score, [root_move, replies @ ..])) = result
            .variations
            .first()
            .map(|(score, moves)| (score, moves.as_slice()))
        else {
            unreachable!("a finished search of a nonterminal root has a principal variation");
        };
        best_move = *root_move;
        ponder_move = replies.first().copied();
        let mate_found = limits.mate_found(*score);
        let finished = elapsed();
        last_depth_duration = Some(finished.saturating_sub(started));
        report(
            SearchReport::FinishedDepth(FinishedDepth {
                depth,
                selective_depth: result.selective_depth,
                nodes: limits.nodes,
                elapsed: finished,
                terminal_score: None,
                variations: result.variations,
            }),
            tablebase_hits,
        );
        if mate_found {
            break;
        }
    }
    report(
        SearchReport::BestMove(Some(best_move), ponder_move.map(Box::new)),
        tablebase_hits,
    );
    Ok(limits.nodes)
}

fn fallback_root_move(request: &SearchRequest) -> Option<Move> {
    let legal = request.position.legal_moves();
    let eligible_root_moves = &request.eligible_root_moves;
    legal
        .iter()
        .find(|movement| eligible_root_moves.is_empty() || eligible_root_moves.contains(movement))
        .or_else(|| legal.first())
        .copied()
}

#[cfg(test)]
mod tests;

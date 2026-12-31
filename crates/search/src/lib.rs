use std::{cmp::Reverse, io, num::NonZeroU8};

use rules::{Move, PieceKind, Position, Square};
use tablebase::Tablebase;

mod draws;
mod evaluation;
mod history;
mod move_order;
mod syzygy;
mod transposition_table;

use draws::{EarlierPositions, fifty_move_draw};
use evaluation::evaluate;
use history::History;
use move_order::{KillerMoves, MoveKey, MovePriority, capture_priority, ordered_moves};
pub use syzygy::TablebaseProbing;
use transposition_table::Bound;
pub use transposition_table::TranspositionTable;

#[cfg(test)]
use tests::null_move_trial::{Event as TrialEvent, record as record_trial};

// The excess-material rule permits at most eight promotions per color,
// each worth no more than a queen. The opening and endgame totals bound
// the absolute evaluation by 12,751, below the tablebase band (19,745)
// and the mate band.
const CHECKMATE: i32 = 100_000;
const MAX_EVALUATION: u32 = 12_751;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Score {
    Centipawns(i32),
    Mate {
        plies: u8,
        /// True when the root's side to move gives the checkmate.
        winning: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: Score,
    pub nodes: u64,
    pub principal_variation: Vec<Move>,
}

/// The result of one finished depth, with its requested ranked variations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinishedResult {
    /// The best score from the root's side to move, also present when the root has no legal move.
    pub score: Score,
    /// Total nodes reached while finding these variations, excluding the root.
    pub nodes: u64,
    /// The deepest ply reached across all moves played at this depth, or 0 if none were played.
    pub selective_depth: u8,
    /// Reported scores and their variations, best first by tablebase rank
    /// when available and by search score within a rank. Ties follow legal order,
    /// with the remembered root move first if it is still equal best.
    pub variations: Vec<(Score, Vec<Move>)>,
}

impl From<FinishedResult> for SearchResult {
    fn from(result: FinishedResult) -> Self {
        let principal_variation = result
            .variations
            .into_iter()
            .next()
            .map_or_else(Vec::new, |(_, moves)| moves);
        Self {
            best_move: principal_variation.first().copied(),
            score: result.score,
            nodes: result.nodes,
            principal_variation,
        }
    }
}

/// The eligible root moves, search settings, and search state shared across
/// depths of one go for the same root and tables.
#[derive(Default)]
pub struct MoveOrderMemory {
    eligible_root_moves: Vec<Move>,
    principal_variation: Vec<Move>,
    previous_depth: Option<PreviousDepth>,
    killers: Vec<KillerMoves>,
    history: History,
    root_tablebase: RootTablebase,
    tablebase_probing: TablebaseProbing,
    selective_search: bool,
    #[cfg(test)]
    raw_root_scores: Vec<(Move, i32)>,
}

#[derive(Default)]
enum RootTablebase {
    #[default]
    Unprobed,
    Unavailable,
    Ranked(syzygy::RankedMoves),
}

impl MoveOrderMemory {
    /// Starts a go with the given Syzygy settings and eligible root moves
    /// (see GLOSSARY.md). An empty slice means every legal root move.
    /// Search keeps only legal moves, once each, in legal order. If none
    /// of the supplied moves is legal, every root move is eligible.
    #[must_use]
    pub fn with_tablebase_probing(options: TablebaseProbing, eligible_root_moves: &[Move]) -> Self {
        Self {
            eligible_root_moves: eligible_root_moves.to_vec(),
            tablebase_probing: options,
            ..Self::default()
        }
    }

    /// Chooses selective or exact search.
    /// Changing the mode discards the previous depth's score, principal variation,
    /// killer moves and history, including move order learned during an interrupted
    /// depth. The eligible root moves, Syzygy settings and prepared root ranking
    /// still apply. The transposition table tracks its own searches separately.
    #[must_use]
    pub fn with_selective_search(mut self, selective: bool) -> Self {
        if self.selective_search != selective {
            self.selective_search = selective;
            self.previous_depth = None;
            self.principal_variation.clear();
            self.killers.clear();
            self.history = History::default();
            #[cfg(test)]
            self.raw_root_scores.clear();
        }
        self
    }

    /// Ranks the eligible root moves once for a go and returns a best-ranked fallback
    /// for use when the search cannot finish its first depth. The count is one
    /// hit per ranked move on the call that ranks them, and zero on later calls.
    /// Reuse this memory only for the same root, earlier positions and tables.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if a table needed for the ranking cannot be read.
    pub fn prepare_tablebase(
        &mut self,
        root: &Position,
        earlier: &[Position],
        tables: &Tablebase,
    ) -> io::Result<Option<(Move, u64)>> {
        let mut hits = 0;
        if matches!(self.root_tablebase, RootTablebase::Unprobed) {
            #[cfg(test)]
            let _ranking = tests::observer::ranking();
            let mut earlier = EarlierPositions::new(earlier, root);
            earlier.push(root);
            self.root_tablebase = if let Some(ranked) = syzygy::rank_moves(
                syzygy::Probing::new(tables, self.tablebase_probing),
                root,
                &self.eligible_root_moves,
                &earlier,
            )? {
                hits = u64::try_from(ranked.ranks.len()).unwrap_or(u64::MAX);
                RootTablebase::Ranked(ranked)
            } else {
                RootTablebase::Unavailable
            };
        }
        Ok(match &self.root_tablebase {
            RootTablebase::Ranked(ranked) => Some((ranked.best, hits)),
            RootTablebase::Unprobed | RootTablebase::Unavailable => None,
        })
    }
}

/// Searches to the given depth in plies with alpha-beta pruning.
/// At depth zero the result has no best move, even if legal moves exist.
/// The score is from the root's side to move, and nodes exclude the root.
#[expect(
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "minimax has no tablebase and its callback always permits the search"
)]
#[must_use]
pub fn minimax(position: &Position, depth: u8) -> SearchResult {
    search_root_moves(
        position,
        &[],
        depth,
        1,
        &[],
        &mut SearchProgress::new(
            &[],
            position,
            &mut vec![KillerMoves::default(); usize::from(depth)],
            &mut History::default(),
            &mut TranspositionTable::with_entries(0),
        ),
        &mut || Ok(()),
    )
    .expect("an uninterrupted search without a tablebase always finishes")
    .into()
}

/// Searches one depth, calling `interrupted` before playing the move that reaches each node.
/// Returns `None` if the callback returns true anywhere in the depth.
/// Disables the transposition table to match `minimax`.
#[cfg(test)]
#[must_use]
fn minimax_until_interrupted(
    position: &Position,
    depth: u8,
    interrupted: impl FnMut() -> bool,
) -> Option<SearchResult> {
    minimax_variations_until_interrupted(
        position,
        &[],
        depth,
        NonZeroU8::MIN,
        &mut MoveOrderMemory::default(),
        &mut TranspositionTable::with_entries(0),
        interrupted,
    )
    .map(SearchResult::from)
}

/// Searches one depth for up to `requested` variations.
/// At depth zero and at a root with no legal move, the result has no variations.
/// Calls `interrupted` before each node and returns `None` on the first refusal.
/// `earlier` holds the positions of the game, oldest first, excluding the root.
/// Only a finished depth replaces the principal variation in memory.
#[cfg(test)]
#[must_use]
fn minimax_variations_until_interrupted(
    position: &Position,
    earlier: &[Position],
    depth: u8,
    requested: NonZeroU8,
    memory: &mut MoveOrderMemory,
    table: &mut TranspositionTable,
    mut interrupted: impl FnMut() -> bool,
) -> Option<FinishedResult> {
    minimax_variations_with_tablebase(
        position,
        earlier,
        depth,
        requested,
        memory,
        (table, None),
        &mut interrupted,
    )
    .ok()
    .and_then(|(result, _)| result)
}

#[derive(Debug)]
enum DepthError {
    Interrupted,
    Tablebase(io::Error),
}

/// Searches one depth with an optional tablebase and returns its successful probe count.
/// If this call ranks the root, it includes one hit per ranked move.
/// An interrupted depth returns no result and still reports its successful probes.
/// Reuse `memory` for successive depths of the same go, including its tablebase decision.
/// Only a finished depth replaces its principal variation.
///
/// # Errors
///
/// Returns an I/O error if a table needed for the search cannot be read.
pub fn minimax_variations_with_tablebase(
    position: &Position,
    earlier: &[Position],
    depth: u8,
    requested: NonZeroU8,
    memory: &mut MoveOrderMemory,
    (table, tables): (&mut TranspositionTable, Option<&Tablebase>),
    interrupted: &mut dyn FnMut() -> bool,
) -> io::Result<(Option<FinishedResult>, u64)> {
    let selective = memory.selective_search;
    table.start_search(selective);
    #[cfg(test)]
    tests::search_mode::record(tests::search_mode::Event::Search(selective));
    let before_node = &mut || {
        (!interrupted())
            .then_some(())
            .ok_or(DepthError::Interrupted)
    };
    let root_hits = if let Some(tables) = tables
        && depth != 0
    {
        memory
            .prepare_tablebase(position, earlier, tables)?
            .map_or(0, |(_, hits)| hits)
    } else {
        0
    };
    let probing = tables.map(|tables| syzygy::Probing::new(tables, memory.tablebase_probing));
    let previous = &memory.principal_variation;
    memory
        .killers
        .resize(usize::from(depth), KillerMoves::default());
    let mut progress = SearchProgress::new(
        earlier,
        position,
        &mut memory.killers,
        &mut memory.history,
        table,
    );
    progress.selective_search = selective;
    if let RootTablebase::Ranked(ranked) = &memory.root_tablebase {
        progress.root_ranks = Some(&ranked.ranks);
        if ranked.probes_inside {
            progress.tablebase = probing;
        }
    } else {
        progress.tablebase = probing;
    }
    #[cfg(test)]
    progress.observe_probing();
    progress.tablebase_hits = root_hits;
    let root = RootSearch::new(
        position,
        &memory.eligible_root_moves,
        depth,
        usize::from(requested.get()),
    );
    let searched = search_root_depth(
        position,
        &root,
        (memory.previous_depth, previous),
        &mut progress,
        before_node,
    );
    let FinishedRoot {
        result,
        origin,
        checkmating_move,
    } = match searched {
        Ok(finished) => finished,
        Err(DepthError::Interrupted) => return Ok((None, progress.tablebase_hits)),
        Err(DepthError::Tablebase(error)) => return Err(error),
    };
    let hits = progress.tablebase_hits;
    #[cfg(test)]
    {
        memory.raw_root_scores = progress.raw_root_scores;
    }
    memory.previous_depth = Some(PreviousDepth {
        depth,
        score: result.score,
        origin,
    });
    memory.principal_variation.clear();
    if let Some((_, moves)) = result.variations.first() {
        memory.principal_variation.extend_from_slice(moves);
        // Keep the move omitted from the report for move order at the next depth.
        memory.principal_variation.extend(checkmating_move);
    }
    Ok((Some(result), hits))
}

#[cfg_attr(test, derive(Debug, Eq, PartialEq))]
#[derive(Clone, Copy)]
enum ScoreOrigin {
    Evaluation,
    DrawByRule,
    Tablebase,
    Terminal,
    SecondOccurrence,
    Unresolved,
}

#[derive(Clone, Copy)]
struct PreviousDepth {
    depth: u8,
    score: Score,
    origin: ScoreOrigin,
}

#[derive(Clone, Copy)]
enum FullBounds {
    DepthBelowFive,
    SeveralRequested,
    Ranked,
    NoPreviousDepth,
    NoPreviousVariation,
    PreviousMate,
    PreviousTableScore,
    UnresolvedOrigin,
    OtherOrigin,
}

#[derive(Clone, Copy)]
enum Window {
    Narrow(i32),
    Wider(i32),
    Full,
}

#[derive(Clone, Copy)]
enum WindowFailure {
    Low,
    High,
}

impl Window {
    fn bounds(self) -> (i32, i32) {
        // An ordinary score has magnitude at most 12,751.
        match self {
            Self::Narrow(centre) => (centre - 32, centre + 32),
            Self::Wider(centre) => (centre - 128, centre + 128),
            Self::Full => (-i32::MAX, i32::MAX),
        }
    }

    fn failure(self, score: i32) -> Option<WindowFailure> {
        let (alpha, beta) = self.bounds();
        if score <= alpha {
            Some(WindowFailure::Low)
        } else if score >= beta {
            Some(WindowFailure::High)
        } else {
            None
        }
    }

    fn retry(self, score: i32) -> Option<(Self, WindowFailure)> {
        let wider = match self {
            Self::Narrow(centre) => Self::Wider(centre),
            Self::Wider(_) => Self::Full,
            Self::Full => return None,
        };
        self.failure(score).map(|failure| (wider, failure))
    }
}

#[derive(Clone, Copy)]
struct RequestedVariations {
    requested: usize,
    clipped: usize,
}

fn aspiration_start(
    depth: u8,
    variations: RequestedVariations,
    ranked: bool,
    previous: Option<PreviousDepth>,
    has_variation: bool,
) -> Result<Window, FullBounds> {
    if depth < 5 {
        return Err(FullBounds::DepthBelowFive);
    }
    if variations.requested > 1 {
        return Err(FullBounds::SeveralRequested);
    }
    if ranked {
        return Err(FullBounds::Ranked);
    }
    let previous = previous
        .filter(|previous| previous.depth.checked_add(1) == Some(depth))
        .ok_or(FullBounds::NoPreviousDepth)?;
    let score = has_variation
        .then_some(previous.score)
        .ok_or(FullBounds::NoPreviousVariation)?;
    let Score::Centipawns(score) = score else {
        return Err(FullBounds::PreviousMate);
    };
    match previous.origin {
        ScoreOrigin::Evaluation | ScoreOrigin::DrawByRule => Ok(Window::Narrow(score)),
        ScoreOrigin::Tablebase => Err(FullBounds::PreviousTableScore),
        ScoreOrigin::Unresolved => Err(FullBounds::UnresolvedOrigin),
        ScoreOrigin::Terminal | ScoreOrigin::SecondOccurrence => Err(FullBounds::OtherOrigin),
    }
}

struct RootSearch {
    depth: u8,
    moves: Vec<Move>,
    restricted: bool,
    variations: RequestedVariations,
}

impl RootSearch {
    fn new(position: &Position, eligible: &[Move], depth: u8, requested: usize) -> Self {
        let (moves, restricted) = if depth == 0 {
            (Vec::new(), false)
        } else {
            root_moves(position, eligible)
        };
        Self {
            depth,
            variations: RequestedVariations {
                requested,
                clipped: requested.min(moves.len()),
            },
            moves,
            restricted,
        }
    }
}

struct FinishedRoot {
    result: FinishedResult,
    origin: ScoreOrigin,
    checkmating_move: Option<Move>,
}

enum RootSearchResult {
    Exact(FinishedRoot),
    Retry {
        next: (Window, WindowFailure),
        #[cfg(test)]
        score: i32,
    },
}

struct RootAttempt {
    score: i32,
    ranked: Vec<RootVariation>,
    plies_before_reset: u8,
}

fn search_root_depth(
    position: &Position,
    root: &RootSearch,
    (previous_depth, previous): (Option<PreviousDepth>, &[Move]),
    progress: &mut SearchProgress<'_>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<FinishedRoot, DepthError> {
    let start = aspiration_start(
        root.depth,
        root.variations,
        progress.root_ranks.is_some(),
        previous_depth,
        !previous.is_empty(),
    );
    let mut window = start.unwrap_or(Window::Full);
    let mut plies_before_reset = 0;
    #[cfg(test)]
    let mut reason = observed_start(start);
    #[cfg(test)]
    let remembered = (
        previous_depth.map(|previous| tests::root_score(previous.score)),
        previous,
    );
    loop {
        #[cfg(test)]
        let attempt = tests::observer::enter_root(
            position,
            root.depth,
            window.bounds(),
            progress,
            remembered,
            reason,
        );
        let searched = search_root_attempt(position, root, window, previous, progress, before_node);
        #[cfg(test)]
        let has_variation = searched
            .as_ref()
            .is_ok_and(|attempt| !attempt.ranked.is_empty());
        let searched = searched.map(|mut searched| {
            #[cfg(test)]
            tests::observer::returned_root_plies(attempt, searched.plies_before_reset);
            plies_before_reset = plies_before_reset.max(searched.plies_before_reset);
            if let Some(next) = window.retry(searched.score) {
                RootSearchResult::Retry {
                    next,
                    #[cfg(test)]
                    score: searched.score,
                }
            } else {
                searched.plies_before_reset = plies_before_reset;
                let finished = finish_root(position, root, searched, progress);
                #[cfg(test)]
                tests::observer::finished_root(attempt, plies_before_reset);
                RootSearchResult::Exact(finished)
            }
        });
        #[cfg(test)]
        {
            use tests::observer::Outcome;
            let outcome = match &searched {
                Ok(RootSearchResult::Exact(FinishedRoot { result, .. })) => {
                    Outcome::Score(tests::root_score(result.score))
                }
                Ok(RootSearchResult::Retry { score, .. }) => Outcome::Score(*score),
                Err(DepthError::Interrupted) => Outcome::Interrupted,
                Err(DepthError::Tablebase(_)) => Outcome::Tablebase,
            };
            tests::observer::leave_root(
                attempt,
                position,
                progress,
                remembered,
                outcome,
                has_variation,
            );
        }
        match searched? {
            RootSearchResult::Exact(finished) => return Ok(finished),
            RootSearchResult::Retry { next, .. } => {
                #[cfg(test)]
                {
                    let second = matches!(window, Window::Wider(_));
                    reason = match next.1 {
                        WindowFailure::Low => tests::observer::RootReason::AfterFailLow { second },
                        WindowFailure::High => {
                            tests::observer::RootReason::AfterFailHigh { second }
                        }
                    };
                }
                window = next.0;
            }
        }
    }
}

#[cfg(test)]
fn observed_start(start: Result<Window, FullBounds>) -> tests::observer::RootReason {
    use tests::observer::{Bypass, RootReason};

    match start {
        Ok(_) => RootReason::Narrow,
        Err(reason) => RootReason::Bypass(vec![match reason {
            FullBounds::DepthBelowFive => Bypass::DepthBelowFive,
            FullBounds::SeveralRequested => Bypass::SeveralRequested,
            FullBounds::Ranked => Bypass::Ranked,
            FullBounds::NoPreviousDepth => Bypass::NoPreviousDepth,
            FullBounds::NoPreviousVariation => Bypass::NoPreviousVariation,
            FullBounds::PreviousMate => Bypass::PreviousMate,
            FullBounds::PreviousTableScore => Bypass::PreviousTableScore,
            FullBounds::UnresolvedOrigin => Bypass::UnresolvedOrigin,
            FullBounds::OtherOrigin => Bypass::OtherOrigin,
        }]),
    }
}

struct RootVariation {
    score: i32,
    origin: ScoreOrigin,
    legal_index: usize,
    rank: syzygy::Rank,
    moves: Vec<Move>,
}

#[derive(Clone, Copy)]
struct SearchValue {
    score: i32,
    plies_before_reset: u8,
}

impl SearchValue {
    fn at_position(score: i32) -> Self {
        Self {
            score,
            plies_before_reset: 0,
        }
    }

    fn before_move(self, played: &Position) -> Self {
        // A non-resetting path ends at the fifty-move rule at the latest.
        // A reused score keeps that limit under its receiving clock.
        let plies_before_reset = if played.halfmove_clock() == 0 {
            0
        } else {
            self.plies_before_reset + 1
        };
        #[cfg(test)]
        tests::late_move_reduction_receiving::adjusted(
            played,
            self.plies_before_reset,
            plies_before_reset,
        );
        Self {
            plies_before_reset,
            ..self
        }
    }
}

struct SearchProgress<'a> {
    nodes: u64,
    selective_depth: u8,
    // Replies from the horizon, reused when no main-search ply buffer remains.
    horizon_variation: Vec<Move>,
    // Returned alongside the numeric score, using the same selection as the variation.
    score_origin: ScoreOrigin,
    killers: &'a mut [KillerMoves],
    history: &'a mut History,
    table: &'a mut TranspositionTable,
    earlier: EarlierPositions,
    tablebase: Option<syzygy::Probing<'a>>,
    root_ranks: Option<&'a [syzygy::Rank]>,
    tablebase_hits: u64,
    selective_search: bool,
    below_null_move: bool,
    #[cfg(test)]
    raw_root_scores: Vec<(Move, i32)>,
}

impl<'a> SearchProgress<'a> {
    fn new(
        earlier: &[Position],
        root: &Position,
        killers: &'a mut [KillerMoves],
        history: &'a mut History,
        table: &'a mut TranspositionTable,
    ) -> Self {
        let mut earlier = EarlierPositions::new(earlier, root);
        earlier.push(root);
        Self {
            nodes: 0,
            selective_depth: 0,
            horizon_variation: Vec::new(),
            score_origin: ScoreOrigin::Unresolved,
            killers,
            history,
            table,
            earlier,
            tablebase: None,
            root_ranks: None,
            tablebase_hits: 0,
            selective_search: false,
            below_null_move: false,
            #[cfg(test)]
            raw_root_scores: Vec::new(),
        }
    }

    fn probes_below_root(&self) -> bool {
        self.tablebase
            .is_some_and(syzygy::Probing::probes_below_root)
    }

    #[cfg(test)]
    fn observe_probing(&self) {
        tests::observer::probing_below_root(self.probes_below_root());
    }

    fn scored(&mut self, value: SearchValue, origin: ScoreOrigin) -> SearchValue {
        self.score_origin = origin;
        value
    }

    fn table_move_and_cutoff(
        &self,
        position: &Position,
        depth: (u8, u8),
        window: (i32, i32),
    ) -> (Option<MoveKey>, Option<SearchValue>) {
        let hash = position.position_hash();
        if self.below_null_move {
            return (
                self.table
                    .entry(hash)
                    .and_then(transposition_table::Entry::movement),
                None,
            );
        }
        self.table.probe_value_with_repetition(
            hash,
            depth,
            position.halfmove_clock(),
            window,
            self.probes_below_root(),
            (
                || {
                    self.tablebase
                        .is_some_and(|probing| probing.within_probe_limit(position))
                },
                || self.earlier.has_repeated_since_reset(position),
            ),
        )
    }

    fn remember_value(
        &mut self,
        hash: u64,
        movement: Option<MoveKey>,
        depth: (u8, u8),
        clock: u64,
        value: SearchValue,
        window: (i32, i32),
    ) {
        if !self.below_null_move {
            self.table.remember_value(
                hash,
                movement,
                depth,
                clock,
                (value, window),
                self.probes_below_root(),
            );
            #[cfg(test)]
            tests::late_move_reduction_receiving::table_write(hash, depth.0);
        }
    }

    fn remember_cutoff(
        &mut self,
        position: &Position,
        ply: usize,
        movement: Move,
        priority: MovePriority,
        depth: u8,
    ) {
        // A remembered variation is searched first with a full window, so
        // its remembered moves cannot cause a cutoff.
        if !self.below_null_move
            && priority.is_quiet()
            && let Some(killers) = self.killers.get_mut(ply)
        {
            #[cfg(test)]
            record_trial(|| TrialEvent::KillerWrite);
            killers.remember(movement);
            #[cfg(test)]
            record_trial(|| TrialEvent::HistoryWrite);
            self.history
                .remember(position.side_to_move(), movement, depth);
        }
    }

    fn probe_tablebase(
        &mut self,
        position: &Position,
        depth: (u8, u8),
    ) -> Result<Option<syzygy::Probe>, DepthError> {
        if self.below_null_move {
            return Ok(None);
        }
        let Some(probing) = self.tablebase else {
            return Ok(None);
        };
        #[cfg(test)]
        let probing = tests::late_move_reduction_receiving::ObservedProbe(probing, self.table);
        let probe = probing
            .probe(position, depth)
            .map_err(DepthError::Tablebase)?;
        #[cfg(test)]
        if let Some(probe) = probe {
            record_trial(|| TrialEvent::ProbeResult {
                hash: position.position_hash(),
                ply: depth.0,
                score: probe.value,
                accepted_as_ordinary: false,
            });
        }
        self.tablebase_hits += u64::from(probe.is_some());
        Ok(probe)
    }
}

#[cfg(test)]
fn iteration_18_set_state(progress: &mut SearchProgress<'_>, selective: bool, below: bool) {
    progress.selective_search = selective;
    progress.below_null_move = below;
}

impl RootVariation {
    fn rank_key(&self, previous_best: Option<usize>) -> impl Ord + use<> {
        (
            Reverse(self.rank.order),
            Reverse(self.score),
            root_tie_order(self.legal_index, previous_best),
        )
    }

    fn reported_score(&self, depth: u8, in_tablebase: bool) -> Score {
        let mate_depth = if in_tablebase { depth } else { u8::MAX };
        let score = mate_within_depth_or_centipawns(self.score, mate_depth);
        if in_tablebase && matches!(score, Score::Centipawns(_)) {
            Score::Centipawns(self.rank.score)
        } else {
            score
        }
    }

    fn report_first(
        &mut self,
        depth: u8,
        ranks: Option<&[syzygy::Rank]>,
    ) -> (Score, ScoreOrigin, Option<Move>) {
        let score = self.reported_score(depth, ranks.is_some());
        // A lower rank can be unsearched, so compare every eligible move's rank.
        if matches!(score, Score::Mate { winning: false, .. })
            && ranks.is_some_and(|ranks| ranks.iter().any(|rank| rank.order != self.rank.order))
        {
            return (
                Score::Centipawns(self.rank.score),
                ScoreOrigin::Tablebase,
                self.moves.pop(),
            );
        }
        let origin = if ranks.is_some() && matches!(score, Score::Centipawns(_)) {
            ScoreOrigin::Tablebase
        } else {
            self.origin
        };
        (score, origin, None)
    }
}

fn search_root_moves(
    position: &Position,
    eligible_root_moves: &[Move],
    depth: u8,
    requested: usize,
    previous: &[Move],
    progress: &mut SearchProgress<'_>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<FinishedResult, DepthError> {
    let root = RootSearch::new(position, eligible_root_moves, depth, requested);
    search_root_depth(position, &root, (None, previous), progress, before_node)
        .map(|finished| finished.result)
}

fn search_root_attempt(
    position: &Position,
    root: &RootSearch,
    window: Window,
    previous: &[Move],
    progress: &mut SearchProgress<'_>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<RootAttempt, DepthError> {
    let depth = root.depth;
    if depth == 0 {
        return Ok(RootAttempt {
            score: evaluate(position),
            ranked: Vec::new(),
            plies_before_reset: 0,
        });
    }

    let count = root.variations.clipped;
    let (floor, beta) = window.bounds();
    let mut ranked: Vec<RootVariation> = Vec::with_capacity(count);
    // Reuse one buffer per ply across sibling searches.
    let mut replies: Vec<_> = (1..depth).map(|_| Vec::new()).collect();
    let hash = position.position_hash();
    let mut previous_best = previous.first().map(MoveKey::from).and_then(|key| {
        root.moves
            .iter()
            .position(|movement| MoveKey::from(movement) == key)
    });
    // The previous depth's best move takes precedence over a table move.
    // At the first depth the table can still supply a move from an earlier go.
    let table_move = previous_best
        .is_none()
        .then(|| progress.table.entry(hash))
        .flatten()
        .and_then(transposition_table::Entry::movement);
    let ranks = progress.root_ranks;
    let mut ordered = ordered_moves(
        position,
        &root.moves,
        previous,
        KillerMoves::default(),
        table_move,
        move_order::MoveOrder::Root(Some(progress.history)),
    );
    let mut table_order = Vec::new();
    if ranks.is_some() {
        table_order.extend(ordered.by_ref());
        table_order.sort_by_key(|(index, ..)| Reverse(syzygy::rank_at(ranks, *index).order));
    }
    #[cfg(test)]
    progress.raw_root_scores.clear();
    let mut best_returned = -i32::MAX;
    let mut plies_before_reset = 0;
    for (legal_index, movement, _, previous_reply) in table_order.into_iter().chain(ordered) {
        let rank = syzygy::rank_at(ranks, legal_index);
        if ranked.len() == count
            && ranked
                .last()
                .is_some_and(|last| last.rank.order > rank.order)
        {
            break;
        }
        let alpha = root_alpha(&ranked, count, legal_index, previous_best).max(floor);
        let value = search_move(
            (position, movement),
            1,
            ((-beta, -alpha), false),
            progress,
            &mut replies,
            previous_reply.unwrap_or_default(),
            before_node,
        )?;
        let score = -value.score;
        plies_before_reset = plies_before_reset.max(value.plies_before_reset);
        #[cfg(test)]
        progress.raw_root_scores.push((movement, score));
        if score >= beta {
            return Ok(RootAttempt {
                score,
                ranked,
                plies_before_reset,
            });
        }
        best_returned = best_returned.max(score);
        if score <= alpha {
            // A cutoff in the reply search leaves only an upper bound here.
            continue;
        }
        let mut moves = vec![movement];
        moves.extend_from_slice(replies.first().unwrap_or(&progress.horizon_variation));
        if ranks.is_some() {
            moves.truncate(usize::from(depth));
        }
        rank_root_variation(
            &mut ranked,
            count,
            &mut previous_best,
            RootVariation {
                score,
                origin: progress.score_origin,
                legal_index,
                rank,
                moves,
            },
        );
    }

    let score = if root.moves.is_empty() {
        terminal_score(position, 0)
    } else {
        best_returned
    };
    Ok(RootAttempt {
        score,
        ranked,
        plies_before_reset,
    })
}

fn finish_root(
    position: &Position,
    root: &RootSearch,
    RootAttempt {
        score,
        ranked,
        plies_before_reset,
    }: RootAttempt,
    progress: &mut SearchProgress<'_>,
) -> FinishedRoot {
    let depth = root.depth;
    let in_tablebase = progress.root_ranks.is_some();
    // A score over only some root moves cannot establish the exact score
    // for this position when reached through another line.
    if !root.restricted
        && !in_tablebase
        && let Some(best) = ranked.first()
    {
        progress.table.remember_value(
            position.position_hash(),
            best.moves.first().map(MoveKey::from),
            (0, depth),
            position.halfmove_clock(),
            (
                SearchValue {
                    score: best.score,
                    plies_before_reset,
                },
                (-i32::MAX, i32::MAX),
            ),
            progress.probes_below_root(),
        );
    }
    let mut variations = ranked.into_iter();
    let (first, origin, checkmating_move) =
        variations
            .next()
            .map_or((None, ScoreOrigin::Terminal, None), |mut best| {
                let (score, origin, checkmating_move) =
                    best.report_first(depth, progress.root_ranks);
                (Some((score, best.moves)), origin, checkmating_move)
            });
    FinishedRoot {
        result: FinishedResult {
            score: first.as_ref().map_or_else(
                || mate_within_depth_or_centipawns(score, depth),
                |(score, _)| *score,
            ),
            nodes: progress.nodes,
            selective_depth: progress.selective_depth,
            variations: first
                .into_iter()
                .chain(
                    variations
                        .map(|entry| (entry.reported_score(depth, in_tablebase), entry.moves)),
                )
                .collect(),
        },
        origin,
        checkmating_move,
    }
}

/// Eligible root moves in legal order, and whether the list excludes any root moves.
fn root_moves(position: &Position, eligible_root_moves: &[Move]) -> (Vec<Move>, bool) {
    let legal = position.legal_moves();
    if eligible_root_moves.is_empty() {
        return (legal, false);
    }
    let eligible: Vec<_> = legal
        .iter()
        .copied()
        .filter(|movement| eligible_root_moves.contains(movement))
        .collect();
    if eligible.is_empty() || eligible.len() == legal.len() {
        (legal, false)
    } else {
        (eligible, true)
    }
}

fn root_tie_order(legal_index: usize, previous_best: Option<usize>) -> (bool, usize) {
    (previous_best != Some(legal_index), legal_index)
}

fn root_alpha(
    ranked: &[RootVariation],
    count: usize,
    legal_index: usize,
    previous_best: Option<usize>,
) -> i32 {
    ranked
        .last()
        .filter(|_| ranked.len() == count)
        .map_or(-i32::MAX, |last| {
            // A tie can win the last place if this move comes earlier in legal
            // order. Keep a score equal to last.score inside the search window.
            let wins_tie = previous_best != Some(last.legal_index)
                && legal_index.cmp(&last.legal_index).is_lt();
            last.score - i32::from(wins_tie)
        })
}

fn rank_root_variation(
    ranked: &mut Vec<RootVariation>,
    count: usize,
    previous_best: &mut Option<usize>,
    variation: RootVariation,
) {
    if ranked
        .first()
        .is_some_and(|best| variation.rank.order == best.rank.order && variation.score > best.score)
        && previous_best.take().is_some()
    {
        // The new best takes a place, so even if the remembered move displaced
        // a tie at the last place, that tie still cannot make the ranking.
        ranked.sort_unstable_by_key(|entry| entry.rank_key(None));
    }
    let key = variation.rank_key(*previous_best);
    let rank = ranked.partition_point(|entry| entry.rank_key(*previous_best).cmp(&key).is_lt());
    ranked.insert(rank, variation);
    ranked.truncate(count);
}

/// Converts a mate within the reporting limit, or returns centipawns.
fn mate_within_depth_or_centipawns(score: i32, depth: u8) -> Score {
    let mate_plies = CHECKMATE - score.abs();
    if let Ok(plies) = u8::try_from(mate_plies)
        && plies <= depth
    {
        Score::Mate {
            plies,
            winning: score > 0,
        }
    } else {
        Score::Centipawns(score)
    }
}

fn search_position(
    position: &Position,
    ply: u8,
    window @ (_, beta): (i32, i32),
    progress: &mut SearchProgress<'_>,
    variations: &mut [Vec<Move>],
    previous: &[Move],
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<SearchValue, DepthError> {
    #[cfg(test)]
    let _receiving = tests::late_move_reduction_receiving::enter(
        position,
        ply,
        window,
        variations.len(),
        progress,
    );
    #[cfg(test)]
    tests::null_move_window::record(progress.below_null_move, ply, window);
    #[cfg(test)]
    record_trial(|| TrialEvent::Interior {
        hash: position.position_hash(),
        ply,
        remaining: u8::try_from(variations.len()).unwrap_or(u8::MAX),
    });
    let Some((best_variation, replies)) = variations.split_first_mut() else {
        let mut variation = std::mem::take(&mut progress.horizon_variation);
        let score = search_horizon(position, ply, window, progress, &mut variation, before_node);
        progress.horizon_variation = variation;
        return score;
    };
    best_variation.clear();
    let hash = position.position_hash();
    let remaining_depth = u8::try_from(1 + replies.len()).unwrap_or(u8::MAX);
    let (table_move, cutoff) =
        progress.table_move_and_cutoff(position, (ply, remaining_depth), window);
    // A score inside the window can put this variation in the result. The
    // probe only supplies cutoffs, so those variations come from the move loop.
    if let Some(score) = cutoff {
        return Ok(progress.scored(score, ScoreOrigin::Unresolved));
    }
    let moves = position.legal_moves();
    if moves.is_empty() {
        let score = terminal_score(position, ply);
        return Ok(progress.scored(SearchValue::at_position(score), ScoreOrigin::Terminal));
    }

    let probe = progress.probe_tablebase(position, (ply, remaining_depth))?;
    if let Some(probe) = probe.filter(|probe| probe.ends_search(window)) {
        progress
            .table
            .remember_probe(hash, (ply, remaining_depth), probe);
        return Ok(progress.scored(
            SearchValue::at_position(probe.value),
            ScoreOrigin::Tablebase,
        ));
    }
    let trial_length = match try_null_move(
        position,
        (ply, remaining_depth),
        window,
        progress,
        replies,
        before_node,
    )? {
        NullMoveResult::Continue(length) => length,
        NullMoveResult::Cutoff(value) => {
            return Ok(progress.scored(value, ScoreOrigin::Unresolved));
        }
    };
    let lower = probe.filter(|probe| probe.bound == Bound::Lower);
    let upper = probe.filter(|probe| probe.bound == Bound::Upper);
    let alpha = lower.map_or(window.0, |probe| window.0.max(probe.value));

    let mut best = BestReply {
        score: lower.map_or(-i32::MAX, |probe| probe.value),
        prioritized_quiet: None,
        table_order: None,
    };
    let ply_index = usize::from(ply);
    let killer_index = (!progress.below_null_move).then_some(ply_index);
    let killers = killer_index
        .and_then(|index| progress.killers.get(index))
        .copied()
        .unwrap_or_default();
    let ordered = ordered_moves(
        position,
        &moves,
        previous,
        killers,
        table_move,
        move_order::MoveOrder::Inside(progress.history),
    );
    let mut improved_move = None;
    let mut origin = lower.map_or(ScoreOrigin::Unresolved, |_| ScoreOrigin::Tablebase);
    let mut plies_before_reset = 0;
    let use_principal_variation_search = ply_index + usize::from(remaining_depth) >= 3;
    let reduction_bounds =
        can_reduce_late_moves(position, (ply, remaining_depth), window, progress)
            .then_some((-beta, -window.0));
    let use_futility_pruning =
        can_prune_futile_moves(position, (ply, remaining_depth), window, progress);
    for (tried, (index, movement, priority, previous_reply)) in ordered.enumerate() {
        #[cfg(test)]
        tests::late_move_reduction_receiving::chosen(
            (tried + 1, index + 1),
            movement,
            priority,
            progress.nodes,
        );
        if use_futility_pruning
            && tried > 0
            && let Some(value) = unplayed_reply(position, movement, alpha)
        {
            let value = progress.scored(value, ScoreOrigin::Evaluation);
            #[cfg(test)]
            observe_unplayed_reply(position, movement, ply, value, progress);
            plies_before_reset = plies_before_reset.max(value.plies_before_reset);
            keep_unplayed(
                &mut best.score,
                -value.score,
                movement,
                best_variation,
                &mut origin,
            );
            continue;
        }
        let wins_tie = best.wins_tie(alpha, index, priority);
        let reply_alpha = alpha.max(best.score) - i32::from(wins_tie);
        let has_room_to_retry = (2..).contains(&beta.saturating_sub(reply_alpha));
        let narrow = use_principal_variation_search && tried > 0 && has_room_to_retry;
        #[cfg(test)]
        record_trial(|| TrialEvent::MoveOrder {
            ply,
            killer_index,
            remaining: remaining_depth,
            pvs_enabled: use_principal_variation_search,
            narrow,
        });
        #[cfg(test)]
        record_trial(|| TrialEvent::LegalSearch {
            position: hash,
            ply,
        });
        let reply_search = ReplySearch::Ordinary {
            bounds: (-beta, -reply_alpha),
            narrow,
        }
        .with_late_move_reduction(reduction_bounds, tried, movement, priority);
        let value = search_move_with(
            (position, movement),
            ply + 1,
            reply_search,
            progress,
            replies,
            previous_reply.unwrap_or_default(),
            before_node,
        )?;
        #[cfg(test)]
        tests::late_move_reduction_receiving::returned(
            movement,
            value,
            progress,
            replies.first().unwrap_or(&progress.horizon_variation),
        );
        let score = -value.score;
        plies_before_reset = plies_before_reset.max(value.plies_before_reset);
        if score >= beta {
            let cutoff_priority = if priority == MovePriority::Table {
                capture_priority(position, movement)
            } else {
                priority
            };
            progress.remember_cutoff(
                position,
                ply_index,
                movement,
                cutoff_priority,
                remaining_depth,
            );
            best.score = score;
            origin = progress.score_origin;
            improved_move = Some(MoveKey::from(&movement));
            break;
        }
        if score > best.score || (score == best.score && wins_tie) {
            best.score = score;
            origin = progress.score_origin;
            improved_move = (score > alpha).then(|| MoveKey::from(&movement));
            best.prioritized_quiet = (priority.is_killer()
                || matches!(priority, MovePriority::History(_)))
            .then_some(index);
            best.table_order = if priority == MovePriority::Table {
                let without_table = move_order::priority_without_table(
                    position,
                    movement,
                    previous_reply.is_some(),
                );
                Some(tie_order(index, without_table))
            } else {
                None
            };
            best_variation.clear();
            best_variation.push(movement);
            best_variation
                .extend_from_slice(replies.first().unwrap_or(&progress.horizon_variation));
        }
    }
    #[cfg(test)]
    record_trial_legal_result(probe, hash, ply, best.score, origin, plies_before_reset);
    if let Some(probe) = upper.filter(|probe| best.score >= probe.value) {
        best.score = probe.value;
        origin = ScoreOrigin::Tablebase;
        best_variation.clear();
    }
    let value = SearchValue {
        score: best.score,
        plies_before_reset: plies_before_reset.max(trial_length),
    };
    progress.remember_value(
        hash,
        improved_move,
        (ply, remaining_depth),
        position.halfmove_clock(),
        value,
        // A table win raised alpha. If no move beat it, remember an upper bound.
        (alpha, beta),
    );
    Ok(progress.scored(value, origin))
}

#[cfg(test)]
fn record_trial_legal_result(
    probe: Option<syzygy::Probe>,
    hash: u64,
    ply: u8,
    score: i32,
    origin: ScoreOrigin,
    length: u8,
) {
    if probe.is_none() {
        record_trial(|| TrialEvent::LegalResult {
            position: hash,
            ply,
            score,
            origin,
            length,
        });
    }
}

fn can_prune_futile_moves(
    position: &Position,
    (ply, remaining): (u8, u8),
    (alpha, beta): (i32, i32),
    progress: &SearchProgress<'_>,
) -> bool {
    progress.selective_search
        && ply > 0
        && remaining == 1
        && beta.unsigned_abs() <= MAX_EVALUATION
        && alpha == beta - 1
        && !position.is_in_check()
        && syzygy::pieces(position).take(8).count() == 8
        && Square::all()
            .filter_map(|square| position.piece_at(square))
            .any(|piece| {
                piece.color() == position.side_to_move()
                    && !matches!(piece.kind(), PieceKind::King | PieceKind::Pawn)
            })
}

fn unplayed_reply(position: &Position, movement: Move, alpha: i32) -> Option<SearchValue> {
    let pawn_move = position
        .piece_at(movement.from())
        .is_some_and(|piece| piece.kind() == PieceKind::Pawn);
    if movement.promotion().is_some()
        || move_order::piece_taken(position, movement).is_some()
        || (!pawn_move && position.halfmove_clock() >= 99)
    {
        return None;
    }
    #[cfg(test)]
    tests::late_move_reduction::futility_pruning::observe_predictor(evaluation::predict_quiet_move);
    let (evaluation, gives_check) = evaluation::predict_quiet_move(position, movement);
    (!gives_check && evaluation <= alpha).then_some(SearchValue {
        score: -evaluation,
        plies_before_reset: u8::from(!pawn_move),
    })
}

fn keep_unplayed(
    best_score: &mut i32,
    score: i32,
    movement: Move,
    variation: &mut Vec<Move>,
    origin: &mut ScoreOrigin,
) {
    // An unplayed move scores at or below alpha, so earlier ties stand.
    if score > *best_score {
        *best_score = score;
        *origin = ScoreOrigin::Evaluation;
        variation.clear();
        variation.push(movement);
    }
}

#[cfg(test)]
fn observe_unplayed_reply(
    position: &Position,
    movement: Move,
    ply: u8,
    value: SearchValue,
    progress: &SearchProgress<'_>,
) {
    use tests::late_move_reduction::futility_pruning::{Omission, observe_omission};

    observe_omission(Omission {
        position: *position,
        movement,
        ply,
        evaluation: -value.score,
        plies_before_reset: value.plies_before_reset,
        charged: progress.nodes,
    });
    tests::late_move_reduction_receiving::returned(movement, value, progress, &[]);
}

fn can_reduce_late_moves(
    position: &Position,
    (ply, remaining): (u8, u8),
    (alpha, beta): (i32, i32),
    progress: &SearchProgress<'_>,
) -> bool {
    progress.selective_search
        && !progress.below_null_move
        && ply > 0
        && remaining >= 3
        && beta.unsigned_abs() <= MAX_EVALUATION
        && alpha == beta - 1
        && !position.is_in_check()
        && syzygy::pieces(position).take(8).count() == 8
        && Square::all()
            .filter_map(|square| position.piece_at(square))
            .any(|piece| {
                piece.color() == position.side_to_move()
                    && !matches!(piece.kind(), PieceKind::King | PieceKind::Pawn)
            })
}

enum NullMoveResult {
    Continue(u8),
    Cutoff(SearchValue),
}

fn try_null_move(
    position: &Position,
    (ply, remaining): (u8, u8),
    (alpha, beta): (i32, i32),
    progress: &mut SearchProgress<'_>,
    replies: &mut [Vec<Move>],
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<NullMoveResult, DepthError> {
    if !progress.selective_search
        || progress.below_null_move
        || ply == 0
        || remaining < 3
        || beta.unsigned_abs() > MAX_EVALUATION
        || alpha != beta - 1
    {
        return Ok(NullMoveResult::Continue(0));
    }
    let evaluation = evaluate(position);
    if evaluation < beta
        || syzygy::pieces(position).take(8).count() < 8
        || !Square::all()
            .filter_map(|square| position.piece_at(square))
            .any(|piece| {
                piece.color() == position.side_to_move()
                    && !matches!(piece.kind(), PieceKind::King | PieceKind::Pawn)
            })
    {
        return Ok(NullMoveResult::Continue(0));
    }
    let Some(switched) = position.after_null_move() else {
        return Ok(NullMoveResult::Continue(0));
    };
    #[cfg(test)]
    record_trial(|| TrialEvent::Trial {
        position: *position,
        ply,
        remaining,
        window: (alpha, beta),
        evaluation,
        nodes: progress.nodes,
        parents: usize::from(progress.below_null_move),
        // Reached draws and ending tablebase probes return before this call.
        drawn: false,
        probe_ended: false,
        history: progress.earlier.hashes(),
    });
    let earlier = std::mem::take(&mut progress.earlier);
    // Legal replies can repeat the first position of the trial.
    progress.earlier.push(&switched);
    let parent_origin = progress.score_origin;
    let below = std::mem::replace(&mut progress.below_null_move, true);
    let reduced = replies
        .get_mut(..usize::from(remaining - 3))
        .unwrap_or_default();
    let previous: &[Move] = &[];
    #[cfg(test)]
    record_trial(|| TrialEvent::Enter {
        position: switched,
        ply,
        remaining: u8::try_from(reduced.len()).unwrap_or(u8::MAX),
        nodes: progress.nodes,
        has_previous: !previous.is_empty(),
    });
    let searched = search_position(
        &switched,
        ply,
        (-beta, -alpha),
        progress,
        reduced,
        previous,
        before_node,
    );
    let origin = progress.score_origin;
    progress.earlier = earlier;
    progress.below_null_move = below;
    progress.score_origin = parent_origin;
    let returned = searched.as_ref().ok().map(|value| SearchValue {
        score: -value.score,
        ..*value
    });
    let cutoff = returned
        .filter(|value| {
            value.score >= beta
                && value.score.unsigned_abs() <= MAX_EVALUATION
                && !matches!(origin, ScoreOrigin::Tablebase)
        })
        .map(|value| SearchValue {
            score: beta,
            ..value
        });
    #[cfg(test)]
    record_trial(|| TrialEvent::Leave {
        returned: returned.map(|value| (value.score, origin, value.plies_before_reset)),
        cutoff: cutoff.map(|value| (value.score, value.plies_before_reset)),
        below_after: progress.below_null_move,
        history: progress.earlier.hashes(),
    });
    let value = searched?;
    Ok(cutoff.map_or(
        NullMoveResult::Continue(value.plies_before_reset),
        NullMoveResult::Cutoff,
    ))
}

struct BestReply {
    score: i32,
    prioritized_quiet: Option<usize>,
    table_order: Option<(Reverse<MovePriority>, usize)>,
}

impl BestReply {
    fn wins_tie(&self, alpha: i32, index: usize, priority: MovePriority) -> bool {
        // A killer move or history can put a quiet move ahead of an earlier one.
        // Give the earlier move a chance to prove equality in the variation.
        self.score > alpha
            && (self
                .table_order
                .is_some_and(|order| tie_order(index, priority) < order)
                || (priority.is_quiet()
                    && self
                        .prioritized_quiet
                        .is_some_and(|prioritized| index < prioritized)))
    }
}

// History and killer moves change search order. Quiet moves tie in legal order.
fn tie_order(index: usize, priority: MovePriority) -> (Reverse<MovePriority>, usize) {
    (
        Reverse(if priority.is_quiet() {
            MovePriority::Quiet
        } else {
            priority
        }),
        index,
    )
}

fn search_move(
    position_and_move: (&Position, Move),
    ply: u8,
    (bounds, narrow): ((i32, i32), bool),
    progress: &mut SearchProgress<'_>,
    replies: &mut [Vec<Move>],
    previous: &[Move],
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<SearchValue, DepthError> {
    search_move_with(
        position_and_move,
        ply,
        ReplySearch::Ordinary { bounds, narrow },
        progress,
        replies,
        previous,
        before_node,
    )
}

#[derive(Clone, Copy)]
enum ReplySearch {
    Ordinary { bounds: (i32, i32), narrow: bool },
    Reduced((i32, i32)),
}

impl ReplySearch {
    fn with_late_move_reduction(
        self,
        bounds: Option<(i32, i32)>,
        tried: usize,
        movement: Move,
        priority: MovePriority,
    ) -> Self {
        bounds
            .filter(|_| {
                tried >= 3
                    && matches!(priority, MovePriority::Quiet | MovePriority::History(_))
                    && movement.promotion().is_none()
            })
            .map_or(self, Self::Reduced)
    }
}

fn search_move_with(
    position_and_move: (&Position, Move),
    ply: u8,
    reply_search: ReplySearch,
    progress: &mut SearchProgress<'_>,
    replies: &mut [Vec<Move>],
    previous: &[Move],
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<SearchValue, DepthError> {
    replies
        .first_mut()
        .unwrap_or(&mut progress.horizon_variation)
        .clear();
    #[cfg(test)]
    let mut retried_play = None;
    let value = search_played_move(
        position_and_move,
        ply,
        progress,
        before_node,
        |position, progress, before_node| {
            #[cfg(test)]
            let play = tests::observer::last_play();
            let ask =
                |bounds,
                 replies: &mut [Vec<Move>],
                 progress: &mut SearchProgress<'_>,
                 before_node: &mut dyn FnMut() -> Result<(), DepthError>| {
                    #[cfg(test)]
                    let attempt = tests::observer::enter(
                        position,
                        ply,
                        bounds,
                        replies.len(),
                        (progress.nodes, progress.tablebase_hits),
                    );
                    let value = search_position(
                        position,
                        ply,
                        bounds,
                        progress,
                        replies,
                        previous,
                        before_node,
                    );
                    #[cfg(test)]
                    tests::late_move_reduction_receiving::variation(
                        attempt,
                        &value,
                        replies.first().unwrap_or(&progress.horizon_variation),
                    );
                    #[cfg(test)]
                    tests::observer::leave_search(
                        attempt,
                        &value,
                        progress.score_origin,
                        (progress.nodes, progress.tablebase_hits),
                    );
                    value
                };
            let (bounds, first) = match reply_search {
                ReplySearch::Reduced(bounds) if !position.is_in_check() => {
                    let shorter_depth = replies.len() - 1;
                    let shorter = replies.get_mut(..shorter_depth).unwrap_or_default();
                    let first = ask(bounds, shorter, progress, before_node)?;
                    if !challenges_after_reduction(-first.score, -bounds.0, progress.score_origin) {
                        return Ok(first);
                    }
                    (bounds, first)
                }
                ReplySearch::Ordinary {
                    bounds: (low, high),
                    narrow: true,
                } => {
                    // These are the reply's bounds, with the mover's beta negated.
                    let first = ask((high - 1, high), replies, progress, before_node)?;
                    if first.score <= low || first.score >= high {
                        return Ok(first);
                    }
                    ((low, high), first)
                }
                ReplySearch::Ordinary {
                    bounds,
                    narrow: false,
                }
                | ReplySearch::Reduced(bounds) => {
                    return ask(bounds, replies, progress, before_node);
                }
            };
            let mut second = ask(bounds, replies, progress, before_node)?;
            second.plies_before_reset = first.plies_before_reset.max(second.plies_before_reset);
            #[cfg(test)]
            {
                retried_play = play;
            }
            Ok(second)
        },
    )?;
    #[cfg(test)]
    tests::observer::retried_move(retried_play, value.plies_before_reset);
    Ok(value)
}

fn challenges_after_reduction(score: i32, beta: i32, origin: ScoreOrigin) -> bool {
    let magnitude = score.abs();
    score >= beta
        || (CHECKMATE - i32::from(u8::MAX)..=CHECKMATE).contains(&magnitude)
        || (syzygy::TABLEBASE_WIN - i32::from(u8::MAX)..=syzygy::TABLEBASE_WIN).contains(&magnitude)
        || matches!(origin, ScoreOrigin::Tablebase)
}

fn search_played_move(
    (position, movement): (&Position, Move),
    ply: u8,
    progress: &mut SearchProgress<'_>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
    search: impl FnOnce(
        &Position,
        &mut SearchProgress<'_>,
        &mut dyn FnMut() -> Result<(), DepthError>,
    ) -> Result<SearchValue, DepthError>,
) -> Result<SearchValue, DepthError> {
    #[cfg(test)]
    tests::observer::before_ask(progress.nodes);
    #[cfg(test)]
    let _playing =
        tests::late_move_reduction_receiving::admission(position, movement, ply, progress.nodes);
    #[cfg(test)]
    let original_before_node = before_node;
    #[cfg(test)]
    let mut before_node = || {
        original_before_node()
            .inspect_err(|_| tests::late_move_reduction_receiving::failing_table(progress.table))
    };
    before_node()?;
    #[cfg(test)]
    let before_node = original_before_node;
    progress.nodes += 1;
    progress.selective_depth = progress.selective_depth.max(ply);
    let position = play_legal_move(position, movement);
    #[cfg(test)]
    tests::observer::counted(progress.nodes);
    #[cfg(test)]
    if progress.below_null_move {
        record_trial(|| TrialEvent::Reply {
            ply,
            nodes: progress.nodes,
            movement,
        });
    }
    search_reached(&position, ply, progress, |position, progress| {
        search(position, progress, before_node)
    })
    .map(|value| value.before_move(&position))
}

fn search_reached(
    position: &Position,
    ply: u8,
    progress: &mut SearchProgress<'_>,
    search: impl FnOnce(&Position, &mut SearchProgress<'_>) -> Result<SearchValue, DepthError>,
) -> Result<SearchValue, DepthError> {
    #[cfg(test)]
    record_trial(|| TrialEvent::Reached {
        hash: position.position_hash(),
        ply,
    });
    #[cfg(test)]
    let decision = tests::late_move_reduction_receiving::draw(position, ply, progress);
    let repetition = progress.earlier.repetition(position, usize::from(ply));
    if matches!(repetition, Some(draws::Repetition::Threefold))
        || fifty_move_draw(position)
        || position.is_insufficient_material()
    {
        Ok(progress.scored(SearchValue::at_position(0), ScoreOrigin::DrawByRule))
    } else if matches!(repetition, Some(draws::Repetition::SecondAfterRoot)) {
        Ok(progress.scored(SearchValue::at_position(0), ScoreOrigin::SecondOccurrence))
    } else {
        progress.earlier.push(position);
        let result = search(position, progress);
        progress.earlier.pop();
        #[cfg(test)]
        tests::late_move_reduction_receiving::restored(decision, progress);
        result
    }
}

#[cfg(test)]
fn iteration_18_reached(
    position: &Position,
    ply: u8,
    progress: &mut SearchProgress<'_>,
    search: impl FnOnce(&Position, &mut SearchProgress<'_>) -> Result<SearchValue, DepthError>,
) -> Result<SearchValue, DepthError> {
    search_reached(position, ply, progress, search)
}

/// For moves generated from this position.
fn play_legal_move(position: &Position, movement: Move) -> Position {
    let played = position
        .play(movement)
        .unwrap_or_else(|| unreachable!("generated move must be legal"));
    #[cfg(test)]
    tests::observer::played(position, movement, &played);
    played
}

fn search_horizon(
    position: &Position,
    ply: u8,
    (alpha, beta): (i32, i32),
    progress: &mut SearchProgress<'_>,
    variation: &mut Vec<Move>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<SearchValue, DepthError> {
    variation.clear();
    // Stockfish 19 (edb0d9db, search.cpp:1694–1695) stops at 246 and draws
    // in check, including checkmate. Otherwise use the evaluation, even when
    // there are no legal moves. Fisher stops at 255 because the exported
    // mate distance is a u8.
    if ply == u8::MAX {
        return Ok(if position.is_in_check() {
            progress.scored(SearchValue::at_position(0), ScoreOrigin::Unresolved)
        } else {
            progress.scored(
                SearchValue::at_position(evaluate(position)),
                ScoreOrigin::Evaluation,
            )
        });
    }
    let in_check = position.is_in_check();
    let evaluation = (!in_check).then(|| evaluate(position));
    if let Some(evaluation) = evaluation.filter(|&score| score >= beta) {
        let (score, origin) = if position.is_terminal() {
            (0, ScoreOrigin::Terminal)
        } else {
            (evaluation, ScoreOrigin::Evaluation)
        };
        return Ok(progress.scored(SearchValue::at_position(score), origin));
    }
    let moves = position.legal_moves();
    if moves.is_empty() {
        let score = terminal_score(position, ply);
        return Ok(progress.scored(SearchValue::at_position(score), ScoreOrigin::Terminal));
    }
    let mut best = evaluation.unwrap_or(-i32::MAX);
    let mut origin = ScoreOrigin::Evaluation;
    let ordered = ordered_moves(
        position,
        &moves,
        &[],
        KillerMoves::default(),
        None,
        move_order::MoveOrder::Quiescence,
    );
    let mut loses_exchange = move_order::loses_exchange(position);
    let mut reply = Vec::new();
    let mut plies_before_reset = 0;
    for (_, movement, priority, _) in ordered {
        if !in_check {
            if priority.is_quiet() {
                break;
            }
            if loses_exchange(movement) {
                continue;
            }
        }
        reply.clear();
        let value = search_played_move(
            (position, movement),
            ply + 1,
            progress,
            before_node,
            |position, progress, before_node| {
                search_horizon(
                    position,
                    ply + 1,
                    (-beta, -alpha.max(best)),
                    progress,
                    &mut reply,
                    before_node,
                )
            },
        )?;
        let score = -value.score;
        plies_before_reset = plies_before_reset.max(value.plies_before_reset);
        if score >= beta {
            return Ok(SearchValue {
                score,
                plies_before_reset,
            });
        }
        if score > best {
            best = score;
            origin = progress.score_origin;
            variation.clear();
            variation.push(movement);
            variation.extend_from_slice(&reply);
        }
    }
    Ok(progress.scored(
        SearchValue {
            score: best,
            plies_before_reset,
        },
        origin,
    ))
}

fn terminal_score(position: &Position, ply: u8) -> i32 {
    if position.is_in_check() {
        i32::from(ply) - CHECKMATE
    } else {
        0
    }
}

// The score-only test entry points still use the same search paths.
#[cfg(test)]
fn search(
    position: &Position,
    ply: u8,
    window: (i32, i32),
    progress: &mut SearchProgress<'_>,
    variations: &mut [Vec<Move>],
    previous: &[Move],
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<i32, DepthError> {
    search_position(
        position,
        ply,
        window,
        progress,
        variations,
        previous,
        before_node,
    )
    .map(|value| {
        tests::observer::returned_plies(tests::observer::last_attempt(), value.plies_before_reset);
        value.score
    })
}

#[cfg(test)]
fn quiescence(
    position: &Position,
    ply: u8,
    window: (i32, i32),
    progress: &mut SearchProgress<'_>,
    variation: &mut Vec<Move>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
) -> Result<i32, DepthError> {
    search_horizon(position, ply, window, progress, variation, before_node).map(|value| value.score)
}

#[cfg(test)]
fn play_move(
    position_and_move: (&Position, Move),
    ply: u8,
    progress: &mut SearchProgress<'_>,
    before_node: &mut dyn FnMut() -> Result<(), DepthError>,
    search: impl FnOnce(
        &Position,
        &mut SearchProgress<'_>,
        &mut dyn FnMut() -> Result<(), DepthError>,
    ) -> Result<i32, DepthError>,
) -> Result<i32, DepthError> {
    search_played_move(
        position_and_move,
        ply,
        progress,
        before_node,
        |position, progress, before_node| {
            search(position, progress, before_node).map(SearchValue::at_position)
        },
    )
    .map(|value| value.score)
}

#[cfg(test)]
mod tests;

#![cfg(test)]
//! One record, for tests only, of what a search actually does: every move
//! it plays, every ask of the interrupt callback, and every search of a
//! position below the root (fisher-2a6.1, shared with fisher-3zv7).
//!
//! The record exists only inside [`observe`]. Outside it each hook costs one
//! thread-local check and records nothing, so tests that do not observe are
//! unaffected. A guard clears the record when `observe` returns or unwinds.
//!
//! The hooks fill it in the order the search reaches them:
//!
//! - `play_legal_move` in `lib.rs` calls [`played`] after every move it
//!   plays, with the move in full and the positions before and after. It is
//!   the only place `search` turns a move into a position, so a move played
//!   outside `play_move` is recorded too.
//! - `play_move` samples the cumulative node count before the interrupt
//!   callback and just after a successful play, before any draw check or
//!   child search.
//! - `search_move` in `lib.rs` calls [`enter`] and [`leave`] around its call
//!   of `search`: one attempt for each search of the position a move leads
//!   to, with its ply, bounds, remaining depth and outcome.
//! - The test's interrupt callback calls [`asked`] (or is wrapped by
//!   [`asking`]) each time the search asks it, with its answer.
//!
//! Nothing is merged by position hash. A play is placed by the play that
//! led to the position it was played from, found by comparing whole
//! positions along the current variation from the observed root. Two plays
//! of the same move from the same place are two plays.

use std::{cell::RefCell, collections::BTreeMap};

use rules::{Move, Position};

use crate::{DepthError, move_order::MoveKey};

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

/// Where a position stands in the observed search.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Reached {
    /// The observed root itself.
    Root,
    /// The position the play with this index led to.
    By(usize),
    /// A position that is not on the current variation from the observed
    /// root: a move played from it, or a search of it, was not made by the
    /// search from where it stood.
    Elsewhere,
}

/// One move played, recorded where `play_legal_move` succeeded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Play {
    /// The move in full: origin, destination and promotion.
    pub(crate) movement: Move,
    /// Where the position it was played from stands.
    pub(crate) from: Reached,
    /// How many moves from the observed root the position it leads to lies,
    /// unless it was played from elsewhere.
    pub(crate) depth: Option<usize>,
    /// The hash of the position it leads to, for reading only: nothing in
    /// the record is matched by it.
    pub(crate) hash: u64,
    /// The innermost attempt open when it was played.
    pub(crate) attempt: Option<usize>,
}

/// How far the search had got at one moment: moves played, asks of the
/// callback and how many of them refused, nodes counted and tablebase
/// probes that found an answer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Marks {
    pub(crate) plays: usize,
    pub(crate) asks: usize,
    pub(crate) refusals: usize,
    pub(crate) nodes: u64,
    pub(crate) tablebase_hits: u64,
}

/// How a search of a position ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    /// It returned this score, from the position's side to move.
    Score(i32),
    /// The callback refused a move inside it.
    Interrupted,
    /// A tablebase could not be read.
    Tablebase,
}

/// One search of a position below the root: what `search_move` asked of
/// `search` and what it got back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Attempt {
    /// The attempt this one was made inside, if any.
    pub(crate) parent: Option<usize>,
    /// The position searched: the play that led to it.
    pub(crate) reached: Reached,
    /// The ply `search` was called with.
    pub(crate) ply: u8,
    /// The bounds, from the side to move in the position searched.
    pub(crate) bounds: (i32, i32),
    /// The remaining depth: 0 for a search that goes straight to
    /// quiescence search.
    pub(crate) remaining: usize,
    pub(crate) entry: Marks,
    /// Unset only while the attempt is open.
    pub(crate) exit: Option<Marks>,
    pub(crate) outcome: Option<Outcome>,
    pub(crate) origin: Option<crate::ScoreOrigin>,
    /// From the return value itself, before any caller combines attempts.
    pub(crate) plies_before_reset: Option<usize>,
}

/// A root entry read directly from its slot, or a write offered to the table.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct RootEntry {
    pub(crate) depth: u8,
    pub(crate) movement: Option<MoveKey>,
    pub(crate) score: Option<(i32, TableBound)>,
}

impl std::fmt::Debug for RootEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RootEntry")
            .field("depth", &self.depth)
            .field("has_move", &self.movement.is_some())
            .field("score", &self.score)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RootWrite {
    pub(crate) ply: u8,
    pub(crate) matches_root: bool,
    pub(crate) offered: RootEntry,
    pub(crate) slot_after: Option<RootEntry>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TableSlot {
    pub(crate) hash: u64,
    pub(crate) generation: u8,
    pub(crate) from_probe: bool,
    pub(crate) entry: RootEntry,
    /// From the ordinary score in this physical slot, if any.
    pub(crate) clock_and_plies: Option<(u64, usize)>,
    /// The state carried by the ordinary score in this slot.
    pub(crate) probes_below_root: Option<bool>,
}

#[derive(Clone)]
pub(crate) struct TableImage {
    pub(crate) entries: BTreeMap<usize, TableSlot>,
    pub(crate) capacity: usize,
    pub(crate) generation: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TableSite {
    pub(crate) hash: u64,
    pub(crate) ply: u8,
    pub(crate) depth: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableOffer {
    Search {
        value: i32,
        bounds: (i32, i32),
        clock: u64,
    },
    Probe {
        value: i32,
        bound: TableBound,
    },
}

#[derive(Clone, Eq, PartialEq)]
pub(crate) enum TableAccess {
    Read {
        clock: u64,
        bounds: (i32, i32),
        matched: Option<TableSlot>,
        movement: Option<MoveKey>,
        cutoff: Option<i32>,
    },
    Write {
        offer: TableOffer,
        offered: RootEntry,
        slots: Box<[Option<TableSlot>]>,
    },
}

impl std::fmt::Debug for TableAccess {
    fn fmt(&self, format: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read {
                clock,
                bounds,
                cutoff,
                ..
            } => format
                .debug_struct("Read")
                .field("clock", clock)
                .field("bounds", bounds)
                .field("cutoff", cutoff)
                .finish_non_exhaustive(),
            Self::Write {
                offer,
                offered,
                slots,
            } => format
                .debug_struct("Write")
                .field("offer", offer)
                .field("offered", offered)
                .field("slots", slots)
                .finish(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TableEvent {
    pub(crate) attempt: Option<usize>,
    pub(crate) site: TableSite,
    /// Actual ordinary score eligibility, before applying the bound to the
    /// window. Only a read of a matching ordinary score reports a decision.
    pub(crate) ordinary_eligible: Option<bool>,
    /// The real probing decision for a matched score, before the window.
    pub(crate) probing_fits: Option<bool>,
    pub(crate) access: TableAccess,
    pub(crate) plays: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableBound {
    Upper,
    Lower,
    Exact,
}

impl From<crate::transposition_table::Bound> for TableBound {
    fn from(bound: crate::transposition_table::Bound) -> Self {
        match bound {
            crate::transposition_table::Bound::Upper => Self::Upper,
            crate::transposition_table::Bound::Lower => Self::Lower,
            crate::transposition_table::Bound::Exact => Self::Exact,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RootState {
    pub(crate) remembered_score: Option<i32>,
    pub(crate) remembered_variation: Vec<Move>,
    pub(crate) slot: Option<RootEntry>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Bypass {
    DepthBelowFive,
    SeveralRequested,
    Ranked,
    /// This go has no completed depth immediately before the requested depth.
    NoPreviousDepth,
    /// The adjacent completed depth has no principal variation.
    NoPreviousVariation,
    /// The adjacent completed depth has no exact score.
    NoPreviousScore,
    PreviousMate,
    PreviousTableScore,
    UnresolvedOrigin,
    OtherOrigin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RootReason {
    /// Placeholder used by the retained search before the candidate has a start decision.
    Retained,
    Bypass(Vec<Bypass>),
    Narrow,
    AfterFailLow {
        second: bool,
    },
    AfterFailHigh {
        second: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RootAttempt {
    pub(crate) index: usize,
    pub(crate) reason: RootReason,
    pub(crate) before: RootState,
    pub(crate) after: Option<RootState>,
    pub(crate) ranked: bool,
    pub(crate) has_variation: bool,
    pub(crate) deepest_at_entry: u8,
    pub(crate) deepest_at_exit: u8,
    pub(crate) probes_at_entry: usize,
    pub(crate) probes_at_exit: usize,
    pub(crate) writes_at_entry: usize,
    pub(crate) writes_at_exit: usize,
    pub(crate) table_at_entry: usize,
    pub(crate) table_at_exit: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SuccessfulProbe {
    pub(crate) reached: Reached,
    pub(crate) ply: u8,
    pub(crate) value: i32,
    pub(crate) bound: TableBound,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ProbeCall {
    pub(crate) attempt: Option<usize>,
    pub(crate) reached: Reached,
    pub(crate) depth: (u8, u8),
    pub(crate) plays: usize,
    pub(crate) answered: Option<(i32, TableBound)>,
}

/// One entry of the record, in the order the search reached it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Event {
    /// An ask of the interrupt callback, and whether it refused.
    Ask { refused: bool },
    /// The play with this index.
    Play(usize),
    /// The start of the attempt with this index.
    Enter(usize),
    /// The end of the attempt with this index.
    Leave(usize),
}

/// What one observed search did.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Record {
    pub(crate) events: Vec<Event>,
    pub(crate) plays: Vec<Play>,
    /// The cumulative node count sampled just before each callback.
    pub(crate) nodes_before_ask: Vec<Option<u64>>,
    nodes_after_play: Vec<Option<u64>>,
    pub(crate) attempts: Vec<Attempt>,
    /// How many asks there were, and how many of them refused.
    pub(crate) asks: usize,
    pub(crate) refusals: usize,
    /// `leave` called for an attempt that was not the innermost open one.
    pub(crate) unbalanced: usize,
    pub(crate) roots: Vec<RootAttempt>,
    pub(crate) ranking_starts: usize,
    pub(crate) probes_below_root: Option<bool>,
    pub(crate) ranking_plays: Vec<Move>,
    pub(crate) probes: Vec<SuccessfulProbe>,
    pub(crate) probe_calls: Vec<ProbeCall>,
    pub(crate) root_writes: Vec<RootWrite>,
    pub(crate) table: Vec<TableEvent>,
    pub(crate) withheld: Vec<(usize, i32)>,
    /// Real `search_move` returns after both attempts at the same played move.
    /// Each pair is the unique play index and the plies from before that move.
    /// Records are appended on return. A nested retry can return before the
    /// retry containing it. The verifier matches the pairs by play index.
    pub(crate) retried_move_plies: Vec<(usize, usize)>,
    /// From the finished root's return value across all its attempts.
    pub(crate) finished_plies_before_reset: Option<usize>,
}

impl Record {
    /// The cumulative node count sampled just after this play.
    pub(crate) fn nodes_after_play(&self, index: usize) -> Option<u64> {
        self.nodes_after_play.get(index).copied().flatten()
    }

    /// Every move from the observed root to the position play `index`
    /// leads to, or `None` if a play on the way was made from elsewhere.
    pub(crate) fn variation(&self, index: usize) -> Option<Vec<Move>> {
        let mut moves = Vec::new();
        let mut at = Reached::By(index);
        loop {
            match at {
                Reached::Root => {
                    moves.reverse();
                    return Some(moves);
                }
                Reached::By(place) => {
                    let play = self.plays.get(place)?;
                    moves.push(play.movement);
                    at = play.from;
                }
                Reached::Elsewhere => return None,
            }
        }
    }

    /// The attempts made inside `parent`, in order (`None`: those made
    /// inside no attempt).
    pub(crate) fn children(&self, parent: Option<usize>) -> Vec<usize> {
        (0..self.attempts.len())
            .filter(|&place| self.attempts.get(place).map(|attempt| attempt.parent) == Some(parent))
            .collect()
    }

    /// The plays made one ply below the position of `attempt` while it was
    /// open: its own moves, not those of the searches inside it.
    pub(crate) fn moves_of(&self, attempt: usize) -> Vec<usize> {
        let Some(searched) = self.attempts.get(attempt) else {
            return Vec::new();
        };
        let end = searched.exit.map_or(self.plays.len(), |exit| exit.plays);
        (searched.entry.plays..end)
            .filter(|&place| {
                self.plays
                    .get(place)
                    .is_some_and(|play| play.from == searched.reached)
            })
            .collect()
    }

    /// The asks made while `attempt` was open, and how many of them refused.
    pub(crate) fn asks_in(&self, attempt: usize) -> (usize, usize) {
        self.attempts
            .get(attempt)
            .and_then(|searched| Some((searched.entry, searched.exit?)))
            .map_or((0, 0), |(entry, exit)| {
                (exit.asks - entry.asks, exit.refusals - entry.refusals)
            })
    }
}

struct Recorder {
    record: Record,
    nodes_before_ask: Option<u64>,
    /// The current variation from the observed root: each position on it,
    /// and the play that led to it.
    path: Vec<(Position, Reached)>,
    /// The attempts entered and not yet left.
    open: Vec<usize>,
    observe_root: bool,
    ranking: bool,
    withheld: Withhold,
}

impl Recorder {
    /// The place of `position` on the current variation, searching from its
    /// end; the variation is cut back to it.
    fn reach(&mut self, position: &Position) -> Option<usize> {
        let place = self.path.iter().rposition(|(on, _)| on == position)?;
        self.path.truncate(place + 1);
        Some(place)
    }

    fn marks(&self, nodes: u64, tablebase_hits: u64) -> Marks {
        Marks {
            plays: self.record.plays.len(),
            asks: self.record.asks,
            refusals: self.record.refusals,
            nodes,
            tablebase_hits,
        }
    }
}

/// Clears the record when [`observe`] returns or unwinds.
struct Scope;

impl Drop for Scope {
    fn drop(&mut self) {
        RECORDER.with(|recorder| recorder.borrow_mut().take());
    }
}

/// Runs `search` with `root` as the observed root and returns its result
/// and the record of what it did. Observations do not nest.
pub(crate) fn observe<T>(root: &Position, search: impl FnOnce() -> T) -> (T, Record) {
    observe_search(root, false, Withhold::None, search)
}

/// Also records attempts at the root, successful probes and root write calls.
pub(crate) fn observe_root<T>(root: &Position, search: impl FnOnce() -> T) -> (T, Record) {
    observe_search(root, true, Withhold::None, search)
}

/// A disposable score control never changes the remembered move or a slot.
pub(crate) enum Withhold {
    None,
    EveryScore,
    OnVariations(Vec<(Vec<Move>, i32)>),
}

pub(crate) fn observe_with_score_control<T>(
    root: &Position,
    mode: Withhold,
    search: impl FnOnce() -> T,
) -> (T, Record) {
    observe_search(root, true, mode, search)
}

pub(crate) fn withholds_score(score: i32) -> bool {
    let mut withhold = false;
    with_recorder(|recorder| {
        let Some(index) = recorder.open.last().copied() else {
            return;
        };
        let reached = recorder
            .record
            .attempts
            .get(index)
            .map(|attempt| attempt.reached);
        withhold = match &recorder.withheld {
            Withhold::None => false,
            Withhold::EveryScore => true,
            Withhold::OnVariations(paths) => {
                if let Some(Reached::By(play)) = reached {
                    recorder
                        .record
                        .variation(play)
                        .is_some_and(|path| paths.contains(&(path, score)))
                } else {
                    false
                }
            }
        };
        if withhold {
            recorder
                .record
                .withheld
                .push((recorder.record.table.len(), score));
        }
    });
    withhold
}

fn observe_search<T>(
    root: &Position,
    observe_root: bool,
    withheld: Withhold,
    search: impl FnOnce() -> T,
) -> (T, Record) {
    RECORDER.with(|recorder| {
        let mut recorder = recorder.borrow_mut();
        assert!(recorder.is_none(), "an observation is already open");
        *recorder = Some(Recorder {
            record: Record::default(),
            nodes_before_ask: None,
            path: vec![(*root, Reached::Root)],
            open: Vec::new(),
            observe_root,
            ranking: false,
            withheld,
        });
    });
    let scope = Scope;
    let found = search();
    let record = RECORDER.with(|recorder| {
        recorder
            .borrow_mut()
            .take()
            .map(|recorder| recorder.record)
            .unwrap_or_default()
    });
    drop(scope);
    (found, record)
}

fn with_recorder(record: impl FnOnce(&mut Recorder)) {
    RECORDER.with(|recorder| {
        if let Some(recorder) = recorder.borrow_mut().as_mut() {
            record(recorder);
        }
    });
}

/// Called by `play_legal_move` once `movement` has been played from `from`
/// to `to`.
pub(crate) fn played(from: &Position, movement: Move, to: &Position) {
    with_recorder(|recorder| {
        if recorder.ranking {
            recorder.record.ranking_plays.push(movement);
            return;
        }
        let index = recorder.record.plays.len();
        let (from, depth) = match recorder.reach(from) {
            Some(place) => {
                let reached = recorder
                    .path
                    .get(place)
                    .map_or(Reached::Elsewhere, |&(_, reached)| reached);
                recorder.path.push((*to, Reached::By(index)));
                (reached, Some(place + 1))
            }
            None => (Reached::Elsewhere, None),
        };
        recorder.record.plays.push(Play {
            movement,
            from,
            depth,
            hash: to.position_hash(),
            attempt: recorder.open.last().copied(),
        });
        recorder.record.nodes_after_play.push(None);
        recorder.record.events.push(Event::Play(index));
    });
}

/// Ranking probes inspect root moves before the first search callback.
pub(crate) struct Ranking;

impl Drop for Ranking {
    fn drop(&mut self) {
        with_recorder(|recorder| recorder.ranking = false);
    }
}

pub(crate) fn ranking() -> Ranking {
    with_recorder(|recorder| {
        recorder.ranking = recorder.observe_root;
        recorder.record.ranking_starts += usize::from(recorder.ranking);
    });
    Ranking
}

/// Pairs the immediately preceding play with its cumulative node count.
/// A play outside `play_move` still has its own event without a count.
pub(crate) fn counted(nodes: u64) {
    with_recorder(|recorder| {
        if let Some(&Event::Play(index)) = recorder.record.events.last()
            && let Some(sample) = recorder.record.nodes_after_play.get_mut(index)
        {
            *sample = Some(nodes);
        }
    });
}

/// Samples the actual search count before calling the interrupt callback.
pub(crate) fn before_ask(nodes: u64) {
    with_recorder(|recorder| recorder.nodes_before_ask = Some(nodes));
}

/// Called before a search of `position` at `ply` with `bounds` and
/// `remaining` plies, with the nodes and tablebase hits counted so far.
/// Returns the attempt to pass to [`leave`].
pub(crate) fn enter(
    position: &Position,
    ply: u8,
    bounds: (i32, i32),
    remaining: usize,
    (nodes, tablebase_hits): (u64, u64),
) -> Option<usize> {
    let mut entered = None;
    with_recorder(|recorder| {
        let index = recorder.record.attempts.len();
        let reached = recorder
            .reach(position)
            .and_then(|place| recorder.path.get(place))
            .map_or(Reached::Elsewhere, |&(_, reached)| reached);
        let entry = recorder.marks(nodes, tablebase_hits);
        recorder.record.attempts.push(Attempt {
            parent: recorder.open.last().copied(),
            reached,
            ply,
            bounds,
            remaining,
            entry,
            exit: None,
            outcome: None,
            origin: None,
            plies_before_reset: None,
        });
        recorder.open.push(index);
        recorder.record.events.push(Event::Enter(index));
        entered = Some(index);
    });
    entered
}

/// Called when the search of `attempt` returns `result`, with the nodes and
/// tablebase hits counted so far.
pub(crate) fn leave(
    attempt: Option<usize>,
    result: &Result<i32, DepthError>,
    (nodes, tablebase_hits): (u64, u64),
) {
    leave_with_outcome(
        attempt,
        search_outcome(result.as_ref().copied()),
        (nodes, tablebase_hits),
    );
}

pub(crate) fn leave_search(
    attempt: Option<usize>,
    result: &Result<crate::SearchValue, DepthError>,
    origin: crate::ScoreOrigin,
    marks: (u64, u64),
) {
    if let Ok(value) = result {
        returned_plies(attempt, value.plies_before_reset);
        with_recorder(|recorder| {
            if let Some(attempt) = attempt.and_then(|index| recorder.record.attempts.get_mut(index))
            {
                attempt.origin = Some(origin);
            }
        });
    }
    leave_with_outcome(
        attempt,
        search_outcome(result.as_ref().map(|value| value.score)),
        marks,
    );
}

fn search_outcome(result: Result<i32, &DepthError>) -> Outcome {
    match result {
        Ok(score) => Outcome::Score(score),
        Err(DepthError::Interrupted) => Outcome::Interrupted,
        Err(DepthError::Tablebase(_)) => Outcome::Tablebase,
    }
}

pub(crate) fn last_attempt() -> Option<usize> {
    let mut last = None;
    with_recorder(|recorder| last = recorder.open.last().copied());
    last
}

pub(crate) fn last_play() -> Option<usize> {
    let mut last = None;
    with_recorder(|recorder| {
        if let Some(&Event::Play(index)) = recorder.record.events.last() {
            last = Some(index);
        }
    });
    last
}

pub(crate) fn returned_plies(attempt: Option<usize>, plies: u8) {
    let Some(attempt) = attempt else { return };
    with_recorder(|recorder| {
        if let Some(attempt) = recorder.record.attempts.get_mut(attempt) {
            attempt.plies_before_reset = Some(usize::from(plies));
        }
    });
}

pub(crate) fn returned_root_plies(root: Option<usize>, plies: u8) {
    let Some(root) = root else { return };
    let mut attempt = None;
    with_recorder(|recorder| attempt = recorder.record.roots.get(root).map(|root| root.index));
    returned_plies(attempt, plies);
}

pub(crate) fn retried_move(play: Option<usize>, plies: u8) {
    let Some(play) = play else { return };
    with_recorder(|recorder| {
        recorder
            .record
            .retried_move_plies
            .push((play, usize::from(plies)));
    });
}

pub(crate) fn finished_root(root: Option<usize>, plies: u8) {
    if root.is_some() {
        with_recorder(|recorder| {
            recorder.record.finished_plies_before_reset = Some(usize::from(plies));
        });
    }
}

fn leave_with_outcome(attempt: Option<usize>, outcome: Outcome, (nodes, hits): (u64, u64)) {
    let Some(attempt) = attempt else {
        return;
    };
    with_recorder(|recorder| {
        if recorder.open.last() == Some(&attempt) {
            recorder.open.pop();
        } else {
            recorder.record.unbalanced += 1;
            recorder.open.retain(|&open| open != attempt);
        }
        let exit = recorder.marks(nodes, hits);
        if let Some(left) = recorder.record.attempts.get_mut(attempt) {
            left.exit = Some(exit);
            left.outcome = Some(outcome);
        }
        recorder.record.events.push(Event::Leave(attempt));
    });
}

/// Open this at each actual invocation of the root search.
pub(crate) fn enter_root(
    position: &Position,
    depth: u8,
    bounds: (i32, i32),
    progress: &crate::SearchProgress<'_>,
    remembered: (Option<i32>, &[Move]),
    reason: RootReason,
) -> Option<usize> {
    let enabled = RECORDER.with(|recorder| {
        recorder
            .borrow()
            .as_ref()
            .is_some_and(|recorder| recorder.observe_root)
    });
    if !enabled {
        return None;
    }
    let index = enter(
        position,
        0,
        bounds,
        usize::from(depth),
        (progress.nodes, progress.tablebase_hits),
    )?;
    let mut root = None;
    with_recorder(|recorder| {
        root = Some(recorder.record.roots.len());
        recorder.record.roots.push(RootAttempt {
            index,
            reason,
            before: root_state(position, progress, remembered),
            after: None,
            ranked: progress.root_ranks.is_some(),
            has_variation: false,
            deepest_at_entry: progress.selective_depth,
            deepest_at_exit: 0,
            probes_at_entry: recorder.record.probes.len(),
            probes_at_exit: 0,
            writes_at_entry: recorder.record.root_writes.len(),
            writes_at_exit: 0,
            table_at_entry: recorder.record.table.len(),
            table_at_exit: 0,
        });
    });
    root
}

/// Close with the actual return value and the state used by the next attempt.
pub(crate) fn leave_root(
    root: Option<usize>,
    position: &Position,
    progress: &crate::SearchProgress<'_>,
    remembered: (Option<i32>, &[Move]),
    outcome: Outcome,
    has_variation: bool,
) {
    let Some(root) = root else { return };
    let mut index = None;
    with_recorder(|recorder| {
        if let Some(attempt) = recorder.record.roots.get_mut(root) {
            index = Some(attempt.index);
            attempt.after = Some(root_state(position, progress, remembered));
            attempt.has_variation = has_variation;
            attempt.deepest_at_exit = progress.selective_depth;
            attempt.probes_at_exit = recorder.record.probes.len();
            attempt.writes_at_exit = recorder.record.root_writes.len();
            attempt.table_at_exit = recorder.record.table.len();
        }
    });
    leave_with_outcome(index, outcome, (progress.nodes, progress.tablebase_hits));
}

fn root_state(
    position: &Position,
    progress: &crate::SearchProgress<'_>,
    (remembered_score, remembered_variation): (Option<i32>, &[Move]),
) -> RootState {
    RootState {
        remembered_score,
        remembered_variation: remembered_variation.to_vec(),
        slot: progress
            .table
            .entry(position.position_hash())
            .map(crate::transposition_table::Entry::observed),
    }
}

pub(crate) fn probe_started(position: &Position, depth: (u8, u8)) {
    with_recorder(|recorder| {
        if recorder.observe_root {
            let reached = recorder
                .reach(position)
                .and_then(|place| recorder.path.get(place))
                .map_or(Reached::Elsewhere, |&(_, reached)| reached);
            recorder.record.probe_calls.push(ProbeCall {
                attempt: recorder.open.last().copied(),
                reached,
                depth,
                plays: recorder.record.plays.len(),
                answered: None,
            });
        }
    });
}

pub(crate) fn successful_probe(probe: crate::syzygy::Probe) {
    with_recorder(|recorder| {
        if recorder.observe_root
            && let Some(call) = recorder.record.probe_calls.last_mut()
        {
            let bound = probe.bound.into();
            call.answered = Some((probe.value, bound));
            recorder.record.probes.push(SuccessfulProbe {
                reached: call.reached,
                ply: call.depth.0,
                value: probe.value,
                bound,
            });
        }
    });
}

pub(crate) fn probing_below_root(active: bool) {
    with_recorder(|recorder| recorder.record.probes_below_root = Some(active));
}

pub(crate) fn table_access(
    site: TableSite,
    (ordinary_eligible, probing_fits): (Option<bool>, Option<bool>),
    access: impl FnOnce() -> TableAccess,
) {
    with_recorder(|recorder| {
        if recorder.observe_root {
            recorder.record.table.push(TableEvent {
                attempt: recorder.open.last().copied(),
                site,
                ordinary_eligible,
                probing_fits,
                access: access(),
                plays: recorder.record.plays.len(),
            });
        }
    });
}

pub(crate) fn root_write(
    hash: u64,
    ply: u8,
    write: impl FnOnce() -> (RootEntry, Option<RootEntry>),
) {
    with_recorder(|recorder| {
        if recorder.observe_root {
            let matches_root = recorder
                .path
                .first()
                .is_some_and(|(position, _)| position.position_hash() == hash);
            if ply == 0 || matches_root {
                let (offered, slot_after) = write();
                recorder.record.root_writes.push(RootWrite {
                    ply,
                    matches_root,
                    offered,
                    slot_after,
                });
            }
        }
    });
}

/// Called by the test's interrupt callback each time the search asks it.
pub(crate) fn asked(refused: bool) {
    with_recorder(|recorder| {
        recorder.record.events.push(Event::Ask { refused });
        recorder
            .record
            .nodes_before_ask
            .push(recorder.nodes_before_ask.take());
        recorder.record.asks += 1;
        recorder.record.refusals += usize::from(refused);
    });
}

/// `interrupted`, recording each ask and its answer.
pub(crate) fn asking(mut interrupted: impl FnMut() -> bool) -> impl FnMut() -> bool {
    move || {
        let refused = interrupted();
        asked(refused);
        refused
    }
}

/// The plays, asks and node counts of `record` agree, for a search that
/// counted `nodes` in all and asked `asks` times:
///
/// - every play comes right after an ask that did not refuse, and every
///   such ask right before a play: nothing is played without being asked
///   about, and nothing asked about and allowed goes unplayed;
/// - after a refusal nothing is played or asked, and every attempt still
///   open ends interrupted;
/// - inside every attempt the nodes counted equal the moves played;
/// - every play and attempt stands on the variation from the observed
///   root, and every attempt is left in the order it was entered;
/// - inside one attempt no move is played twice from the same place: a
///   move played again below a position is played in another search of
///   that position.
pub(crate) fn check_charges(record: &Record, nodes: u64, asks: u64) -> Result<(), String> {
    let mut refused_at = None;
    for (place, pair) in record.events.windows(2).enumerate() {
        if let [Event::Ask { refused: false }, next] = pair
            && !matches!(next, Event::Play(_))
        {
            return Err(format!(
                "event {place}: an allowed ask with no play after it"
            ));
        }
        if let [before, Event::Play(play)] = pair
            && *before != (Event::Ask { refused: false })
        {
            return Err(format!(
                "play {play}: played with no allowed ask right before it"
            ));
        }
    }
    if let Some(Event::Play(play)) = record.events.first() {
        return Err(format!(
            "play {play}: played with no allowed ask right before it"
        ));
    }
    if record.events.last() == Some(&Event::Ask { refused: false }) {
        return Err("the last ask was allowed and nothing was played".to_owned());
    }
    for (place, &event) in record.events.iter().enumerate() {
        if refused_at.is_some() && !matches!(event, Event::Leave(_)) {
            return Err(format!("event {place}: {event:?} after a refusal"));
        }
        if event == (Event::Ask { refused: true }) {
            refused_at = Some(place);
        }
        if let (Some(_), Event::Leave(attempt)) = (refused_at, event)
            && record.attempts.get(attempt).and_then(|left| left.outcome)
                != Some(Outcome::Interrupted)
        {
            return Err(format!(
                "attempt {attempt} left after a refusal with a result"
            ));
        }
    }
    for (number, attempt) in record.attempts.iter().enumerate() {
        let Some(exit) = attempt.exit else {
            return Err(format!("attempt {number} was never left"));
        };
        let played = exit.plays - attempt.entry.plays;
        let counted = exit.nodes - attempt.entry.nodes;
        let (asked, refused) = record.asks_in(number);
        if u64::try_from(played).ok() != Some(counted) || asked - refused != played {
            return Err(format!(
                "attempt {number}: {played} moves played, {counted} nodes counted, {asked} asks \
                 of which {refused} refused"
            ));
        }
        if attempt.reached == Reached::Elsewhere {
            return Err(format!(
                "attempt {number}: a position off the variation searched"
            ));
        }
    }
    if let Some(stray) = record
        .plays
        .iter()
        .position(|play| play.from == Reached::Elsewhere)
    {
        return Err(format!(
            "play {stray}: played from a position off the variation"
        ));
    }
    let mut places: BTreeMap<(Option<usize>, Option<usize>), Vec<Move>> = BTreeMap::new();
    for (index, play) in record.plays.iter().enumerate() {
        let from = match play.from {
            Reached::Root => None,
            Reached::By(place) => Some(place),
            Reached::Elsewhere => continue,
        };
        let moves = places.entry((from, play.attempt)).or_default();
        if moves.contains(&play.movement) {
            return Err(format!(
                "play {index}: played twice from one place in one search"
            ));
        }
        moves.push(play.movement);
    }
    if record.unbalanced > 0 {
        return Err(format!("{} attempts left out of order", record.unbalanced));
    }
    let plays = u64::try_from(record.plays.len()).unwrap_or(u64::MAX);
    let recorded = u64::try_from(record.asks).unwrap_or(u64::MAX);
    if plays != nodes || recorded != asks || record.plays.len() + record.refusals != record.asks {
        return Err(format!(
            "{plays} moves played, {nodes} nodes counted, {asks} asks, {recorded} recorded of \
             which {} refused",
            record.refusals
        ));
    }
    Ok(())
}

#[cfg(test)]
mod mechanism {
    //! The record itself, on hand-made calls of its hooks. The searches it
    //! records are checked in `principal_variation_search::charges`.

    use rules::{Move, Position};

    use super::{Reached, Record, asked, check_charges, observe};
    use crate::{DepthError, play_legal_move};

    fn first_move(position: &Position) -> Result<Move, String> {
        position
            .legal_moves()
            .into_iter()
            .next()
            .ok_or_else(|| "no legal move".to_owned())
    }

    #[test]
    fn nothing_is_recorded_outside_an_observation() -> Result<(), String> {
        let start = Position::starting();
        let after = play_legal_move(&start, first_move(&start)?);
        asked(false);
        let attempt = super::enter(&after, 1, (-1, 1), 0, (0, 0));
        super::leave(attempt, &Ok(0), (0, 0));
        assert_eq!(attempt, None);
        let ((), record) = observe(&start, || ());
        assert_eq!(record, Record::default());
        Ok(())
    }

    #[test]
    fn an_observation_ends_when_its_search_unwinds() -> Result<(), String> {
        let start = Position::starting();
        let movement = first_move(&start)?;
        let unwound = std::panic::catch_unwind(|| {
            observe(&start, || {
                asked(false);
                play_legal_move(&start, movement);
                std::panic::resume_unwind(Box::new("stopped"));
            })
        });
        assert!(unwound.is_err());
        // The guard cleared the record: a play now is not recorded, and a new
        // observation opens empty.
        play_legal_move(&start, movement);
        let ((), record) = observe(&start, || ());
        assert_eq!(record, Record::default());
        Ok(())
    }

    #[test]
    fn a_move_played_from_off_the_variation_is_recorded_as_played_from_elsewhere()
    -> Result<(), String> {
        let start = Position::starting();
        let movement = first_move(&start)?;
        let elsewhere = play_legal_move(&start, movement);
        let reply = first_move(&elsewhere)?;
        let (_, record) = observe(&start, || {
            asked(false);
            play_legal_move(&elsewhere, reply)
        });
        let [play] = record.plays.as_slice() else {
            return Err(format!("{} plays", record.plays.len()));
        };
        assert_eq!((play.from, play.depth), (Reached::Elsewhere, None));
        assert_eq!(record.variation(0), None);
        let error = check_charges(&record, 1, 1)
            .err()
            .ok_or("the stray play passed")?;
        assert!(
            error.contains("played from a position off the variation"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn a_move_played_with_no_ask_is_refused_by_the_charges() -> Result<(), String> {
        let start = Position::starting();
        let movement = first_move(&start)?;
        let (_, record) = observe(&start, || play_legal_move(&start, movement));
        assert_eq!(record.variation(0), Some(vec![movement]));
        let error = check_charges(&record, 1, 0)
            .err()
            .ok_or("the play passed")?;
        assert!(
            error.contains("played with no allowed ask right before it"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn a_move_played_twice_from_one_place_is_two_plays() -> Result<(), String> {
        let start = Position::starting();
        let movement = first_move(&start)?;
        let ((), record) = observe(&start, || {
            for _ in 0..2 {
                asked(false);
                play_legal_move(&start, movement);
            }
        });
        assert_eq!(record.plays.len(), 2);
        assert_eq!(record.variation(0), record.variation(1));
        let error = check_charges(&record, 2, 2)
            .err()
            .ok_or("the replay passed")?;
        assert!(
            error.contains("played twice from one place in one search"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn a_search_searched_and_interrupted_is_one_attempt_with_its_outcome() -> Result<(), String> {
        let start = Position::starting();
        let movement = first_move(&start)?;
        let ((), record) = observe(&start, || {
            asked(false);
            let after = play_legal_move(&start, movement);
            let attempt = super::enter(&after, 1, (-5, 7), 2, (1, 0));
            asked(true);
            super::leave(attempt, &Err(DepthError::Interrupted), (1, 0));
        });
        let [attempt] = record.attempts.as_slice() else {
            return Err(format!("{} attempts", record.attempts.len()));
        };
        assert_eq!(
            (
                attempt.reached,
                attempt.ply,
                attempt.bounds,
                attempt.remaining
            ),
            (Reached::By(0), 1, (-5, 7), 2)
        );
        assert_eq!(attempt.outcome, Some(super::Outcome::Interrupted));
        assert_eq!(record.asks_in(0), (1, 1));
        check_charges(&record, 1, 2)
    }
}

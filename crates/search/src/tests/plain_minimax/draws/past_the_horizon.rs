#![cfg(test)]
//! Plain minimax that looks past the horizon (fisher-esh.2, fisher-r6y D140
//! to D143), written by an agent that implements none of fisher-esh.5.
//!
//! It walks the same tree as the draws walk above: fisher's legal moves in
//! their order, the same evaluation, and shakmaty's position beside each of
//! fisher's to decide the draws by rule (D119), the second occurrence (D121)
//! and the Syzygy tables (D128). Inside the depth nothing changes. Only the
//! horizon does:
//!
//! - A position at the horizon with no legal move is a checkmate or a
//!   stalemate (D141).
//! - Otherwise, not in check, the side to move takes the best of standing
//!   pat on its evaluation, every capture with a nonnegative D196 value,
//!   and every promotion to a queen that takes nothing (D198). In check it takes the best of every legal move, and may not stand
//!   pat. The same holds at every position past the horizon, until the side
//!   to move stands pat, is checkmated or stalemated, or reaches a draw by
//!   rule (D142).
//! - Past the horizon no table is probed (D128 asks for a ply of depth) and
//!   no depth limit applies: captures and promotions run out.
//! - Nothing is cut off. Every move played counts as a node (D38).
//!
//! A tie keeps the first variation in legal order, and standing pat keeps a
//! tie with every move, as Stockfish's `qsearch` replaces its best value only
//! with a greater one. A checkmate found past the horizon is a mate score
//! whatever its distance (D143). The selective depth is the deepest ply any
//! move of the walk reached.
//!
//! Past the horizon the walk remembers each position it has scored, so that a
//! position reached again by captures in another order is not walked again.
//! What it remembers is everything the score below depends on: the position
//! with its counters, and every position of the game since the last capture
//! or pawn move, the only ones it can repeat, with whether each lies after
//! the root (D121). It adds the remembered node count and selective depth as
//! if it had walked the moves again, and a mate distance is remembered from
//! the position, so the result is the walk's without remembering, which
//! `remembering_changes_nothing` checks. Without it the capture trees of the
//! corpus take hours (perft position 2 at depth 1 did not finish its first
//! root move in six minutes).
//!
//! Like the earlier forms, `Horizon::Evaluation` uses the evaluation at the
//! horizon without asking for legal moves. The tests in
//! `past_the_horizon::witness` compare its scores, root moves and node counts
//! with the earlier forms.
//!
//! Two forms give the same score to every root move with fewer moves played,
//! and remember nothing. `Horizon::LookPastWithCutoffs` (D152) has cutoffs
//! past the horizon only, and searches each position at the horizon with no
//! bound. `Horizon::LookPastWithCutoffsInside` (D153) has cutoffs inside the
//! depth as well: each root move is searched with no bound, so its score is
//! exact, and below it every position is searched by alpha-beta with the
//! bounds its parent passes, past the horizon included. Inside the depth it
//! tries the moves of the Capture group first, most promising first, then the
//! quiet moves that caused a cutoff at the same ply, matched by their squares
//! and promotion in whatever position, then the rest in legal order. Order changes no score, only which variation is kept among equal
//! ones and how many moves are played. The witnesses pin both forms to
//! `Horizon::LookPast` where it finishes, and the third to the second.

use crate::play_legal_move;

use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::{Arc, Mutex, OnceLock},
    thread,
};

use rules::{Move, Position, Promotion, Square};
use shakmaty::{Chess, EnPassantMode, Position as _, Role, Setup, uci::UciMove};

use super::{
    super::{CHECKMATE, PlainMinimax, order},
    Decide, DrawPolicy, TableSearch, by_rule, chess_position, play,
};
use crate::{
    Score, evaluate,
    tests::{
        comparison::move_text,
        draw_policy::{drawn_by_rule_or_second_occurrence, occurred_at_or_after},
        draw_rules::drawn_by_rule,
        horizon_eligibility::eligible_outside_check,
        table_rules::{Probe, Settings, d128, probes_inside, tables, tables_with, wdl_tables},
    },
};

/// What the walk does at the horizon.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::tests) enum Horizon {
    /// Uses only the evaluation at the horizon, as fisher-2aj's rule 3 did.
    Evaluation,
    /// Looks past it by D141 and D142.
    LookPast,
    /// Looks past it by a broken rule, so that a test can see a check fail.
    Broken(Breakage),
    /// Looks past it by D141 and D142 with cutoffs past the horizon only,
    /// each position at the horizon searched with no bound: the same score,
    /// with fewer moves played. Proposed to the owner (D140) for positions
    /// where `LookPast` takes too long; see the README.
    LookPastWithCutoffs,
    /// Looks past it by D141 and D142 with cutoffs inside the depth as well
    /// as past the horizon (D153), each root move searched with no bound:
    /// the same score for every root move, with fewer moves played still.
    LookPastWithCutoffsInside,
    /// `LookPastWithCutoffsInside` with a broken cutoff, so that a test can
    /// see a check fail.
    BrokenCutoffs(CutoffBreakage),
}

/// A way to break the cutoffs of `Horizon::LookPastWithCutoffsInside`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::tests) enum CutoffBreakage {
    /// Each root move after the first is searched with the best root score
    /// so far as its lower bound, as a search that wants only the best root
    /// move would: a root move that cannot beat it gets a bound, not its
    /// score.
    RootMovesBounded,
    /// Past the horizon, when standing pat alone reaches the upper bound, the
    /// side to move neither stops there nor keeps it: it takes the best move
    /// of the Capture group, and stands pat only when it has none.
    StandingPatDroppedAtACutoff,
}

impl CutoffBreakage {
    /// Every breakage of the cutoffs.
    pub(in crate::tests) const ALL: [Self; 2] =
        [Self::RootMovesBounded, Self::StandingPatDroppedAtACutoff];
}

/// A way to break the rule past the horizon.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::tests) enum Breakage {
    /// Not in check, the side to move makes a move of the Capture group
    /// when it has one, instead of choosing between them and standing pat.
    NoStandingPat,
    /// In check, the side to move may stand pat as well.
    StandingPatInCheck,
    /// Not in check, the side to move stands pat and tries nothing.
    CapturesNotTried,
    /// A checkmate at the horizon or past it uses the evaluation.
    MateAsEvaluation,
}

impl Breakage {
    /// Every breakage.
    pub(in crate::tests) const ALL: [Self; 4] = [
        Self::NoStandingPat,
        Self::StandingPatInCheck,
        Self::CapturesNotTried,
        Self::MateAsEvaluation,
    ];
}

/// What plain minimax that looks past the horizon finds at the root for one
/// depth.
#[derive(Clone)]
pub(in crate::tests) struct PastTheHorizon {
    /// The score, every root move in legal order with its score, and every
    /// move played. A mate distance may exceed the depth.
    pub(in crate::tests) minimax: PlainMinimax,
    /// The variation of each root move, in the order of `root_moves`: the
    /// first in legal order that reaches its score. It may run past the
    /// depth, to a checkmate, a stalemate, a draw by rule, or the position
    /// whose evaluation is the score.
    pub(in crate::tests) variations: Vec<Vec<Move>>,
    /// The deepest ply any move reached, past the horizon included. A search
    /// with cutoffs over the same moves reaches no deeper.
    pub(in crate::tests) selective_depth: u8,
}

/// Which draws the walk scores 0, and which tables it probes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::tests) enum Rules {
    /// D119.
    ByRule,
    /// D119 and D121, with the root at this index of the game.
    SecondOccurrenceAfter(usize),
    /// D119 and D121 for a game whose first position lies below the root,
    /// as the search holds a position it enters at ply 1 or more: every
    /// position of the game, the first included, lies after the root
    /// (fisher-esh.11).
    SecondOccurrenceBelowTheRoot,
    /// D119 and D128 with the tables of these directories.
    Tables(&'static [&'static str]),
    /// `Tables` with D121 as well, the root at this index of the game: the
    /// rules of the search on main, which judge its Syzygy checks.
    TablesSecondOccurrenceAfter(&'static [&'static str], usize),
    /// D119, D121 and D128 with the WDL tables of these directories alone,
    /// as if their DTZ files were missing (fisher-esh.8), the root at this
    /// index of the game: D137 then keeps probing on below a won root.
    WdlTablesSecondOccurrenceAfter(&'static [&'static str], usize),
    /// `Tables` under the options of D155 (fisher-a2q.10 to fisher-a2q.12):
    /// D159 in `table_rules`.
    TablesWith(&'static [&'static str], Settings),
}

/// Plain minimax that looks past the horizon, with the draws by rule, given
/// the earlier positions of the game. With no earlier positions it is the
/// reference for a position given alone.
pub(in crate::tests) fn past_the_horizon_after(
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    answer(Rules::ByRule, Horizon::LookPast, earlier, position, depth)
}

/// `past_the_horizon_after` with the tables of `directories` under D128,
/// probed inside the depth only.
pub(in crate::tests) fn past_the_horizon_with_tables(
    directories: &'static [&'static str],
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    answer(
        Rules::Tables(directories),
        Horizon::LookPast,
        earlier,
        position,
        depth,
    )
}

/// Scores a played prefix under the rules of the original root, with
/// the mate and table distances measured from that root.
pub(in crate::tests) fn score_prefix(
    directories: &'static [&'static str],
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Option<i32> {
    let (root, after_root) = earlier.split_first()?;
    let tables = TableSearch {
        tables: tables(directories),
        rule: d128,
    };
    let mut walk = Walk::new(
        &drawn_by_rule_or_second_occurrence,
        0,
        Some(&tables),
        Horizon::LookPastWithCutoffsInside,
        &[],
        root,
    );
    walk.game
        .extend(after_root.iter().chain([position]).map(chess_position));
    if (walk.rule)(&walk.game, walk.root) {
        return Some(0);
    }
    let ply = u8::try_from(earlier.len()).ok()?;
    let (score, _) = walk.search_within(
        position,
        ply,
        depth.saturating_sub(ply),
        -CHECKMATE,
        CHECKMATE,
    );
    Some(if ply.is_multiple_of(2) { score } else { -score })
}

/// D119 and D121 for a game whose first position lies below the root, as
/// the search holds a position it enters at ply 1 or more: an earlier
/// occurrence anywhere in `game`, `game[0]` included, lies after the root.
/// The search's `is_repetition_draw` counts a match at a distance less than
/// the ply as after the root, and every position since the one it entered
/// is closer than that (fisher-esh.11). `_root` is unused: no position of
/// `game` is the root.
pub(in crate::tests) fn drawn_by_rule_or_second_occurrence_below_the_root(
    game: &[Chess],
    _root: usize,
) -> bool {
    drawn_by_rule(game) || occurred_at_or_after(game, 0)
}

/// The walk under `rules` with the horizon `horizon`, cached for the test
/// process.
pub(in crate::tests) fn answer(
    rules: Rules,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    static ANSWERS: OnceLock<Mutex<HashMap<Key, Arc<OnceLock<PastTheHorizon>>>>> = OnceLock::new();
    let fens = earlier.iter().chain([position]).map(Position::to_fen);
    let key = Key(rules, horizon, fens.collect(), depth);
    let answer = Arc::clone(
        ANSWERS
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(key)
            .or_default(),
    );
    answer
        .get_or_init(|| match rules {
            Rules::ByRule => walk_root(
                &by_rule,
                earlier.len(),
                None,
                horizon,
                earlier,
                position,
                depth,
            ),
            Rules::SecondOccurrenceAfter(root) => walk_root(
                &drawn_by_rule_or_second_occurrence,
                root,
                None,
                horizon,
                earlier,
                position,
                depth,
            ),
            Rules::SecondOccurrenceBelowTheRoot => walk_root(
                &drawn_by_rule_or_second_occurrence_below_the_root,
                0,
                None,
                horizon,
                earlier,
                position,
                depth,
            ),
            Rules::Tables(directories)
            | Rules::TablesSecondOccurrenceAfter(directories, _)
            | Rules::WdlTablesSecondOccurrenceAfter(directories, _)
            | Rules::TablesWith(directories, _) => {
                let search = TableSearch {
                    tables: match rules {
                        Rules::TablesWith(_, settings) => tables_with(directories, settings),
                        Rules::WdlTablesSecondOccurrenceAfter(..) => wdl_tables(directories),
                        Rules::ByRule
                        | Rules::SecondOccurrenceAfter(_)
                        | Rules::SecondOccurrenceBelowTheRoot
                        | Rules::Tables(_)
                        | Rules::TablesSecondOccurrenceAfter(..) => tables(directories),
                    },
                    rule: d128,
                };
                let (rule, root): (&Decide<'_>, usize) = match rules {
                    Rules::TablesSecondOccurrenceAfter(_, root)
                    | Rules::WdlTablesSecondOccurrenceAfter(_, root) => {
                        (&drawn_by_rule_or_second_occurrence, root)
                    }
                    Rules::ByRule
                    | Rules::SecondOccurrenceAfter(_)
                    | Rules::SecondOccurrenceBelowTheRoot
                    | Rules::Tables(_)
                    | Rules::TablesWith(..) => (&by_rule, earlier.len()),
                };
                walk_root(rule, root, Some(&search), horizon, earlier, position, depth)
            }
        })
        .clone()
}

/// The full root answer for a cutoff control, with a cheaper way to
/// identify quiet moves and the same stable order in quiescence.
pub(in crate::tests) fn cutoff_control_answer(
    rules: Rules,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    let available = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    cutoff_control_answer_with_workers(rules, horizon, earlier, position, depth, available)
}

fn cutoff_control_answer_with_workers(
    rules: Rules,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    available: usize,
) -> PastTheHorizon {
    let (rule, root): (DrawPolicy, usize) = match rules {
        Rules::ByRule => (by_rule, earlier.len()),
        Rules::SecondOccurrenceAfter(root) => (drawn_by_rule_or_second_occurrence, root),
        Rules::SecondOccurrenceBelowTheRoot => {
            (drawn_by_rule_or_second_occurrence_below_the_root, 0)
        }
        Rules::Tables(_)
        | Rules::TablesSecondOccurrenceAfter(..)
        | Rules::WdlTablesSecondOccurrenceAfter(..)
        | Rules::TablesWith(..) => {
            unreachable!("the broken-cutoff corpora have no tables")
        }
    };
    let new_walk = || {
        let mut walk = Walk::new(&rule, root, None, horizon, earlier, position);
        walk.precheck_quiescence_moves = true;
        walk
    };
    // At depth one these unbounded cutoff forms go straight to the horizon.
    // They never remember positions or use the quiet cutoffs inside the depth.
    if available > 1
        && depth == 1
        && matches!(
            horizon,
            Horizon::LookPastWithCutoffs
                | Horizon::BrokenCutoffs(CutoffBreakage::StandingPatDroppedAtACutoff)
        )
    {
        let legal = position.legal_moves();
        // Count this thread as one worker. A position cannot grow the pool.
        let workers = available.min(4).min(legal.len());
        if workers > 1 {
            return bounded_cutoff_control(position, legal, workers, new_walk);
        }
    }
    new_walk().root_moves(position, depth)
}

fn bounded_cutoff_control<'a>(
    position: &Position,
    legal: Vec<Move>,
    workers: usize,
    new_walk: impl Fn() -> Walk<'a> + Sync,
) -> PastTheHorizon {
    // Keep a slot per legal move in its original order. A worker holds the
    // lock only to take exclusive access to the next slot.
    let mut answers: Vec<_> = legal.into_iter().map(|movement| (movement, None)).collect();
    let next = Mutex::new(answers.iter_mut());
    let work = || {
        let mut walk = new_walk();
        loop {
            let slot = next
                .lock()
                .unwrap_or_else(|error| unreachable!("the root moves lock poisoned: {error}"))
                .next();
            let Some((movement, answer)) = slot else {
                break;
            };
            *answer = Some(walk.score_root_move(position, *movement, 0, -CHECKMATE));
        }
        (walk.nodes, walk.deepest)
    };
    let (nodes, deepest) = thread::scope(|scope| {
        let mut threads = Vec::new();
        for _ in 1..workers {
            // If a thread cannot start, the caller and any threads already
            // started still drain the same work. A panic must fail the test.
            match thread::Builder::new().spawn_scoped(scope, work) {
                Ok(thread) => threads.push(thread),
                Err(_) => break,
            }
        }
        let (mut nodes, mut deepest) = work();
        for thread in threads {
            let (played, reached) = thread
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            nodes += played;
            deepest = deepest.max(reached);
        }
        (nodes, deepest)
    });
    let mut root = RootMoves::default();
    for (movement, answer) in answers {
        root.push(
            movement,
            answer.unwrap_or_else(|| unreachable!("every root move must be scored")),
        );
    }
    let score = root
        .best()
        .unwrap_or_else(|| unreachable!("two or more root moves were scored"));
    root.finish(score, nodes, deepest)
}

/// The rules, the horizon, the FEN of every earlier position and of the
/// root, and the depth.
#[derive(Eq, Hash, PartialEq)]
struct Key(Rules, Horizon, Vec<String>, u8);

/// The walk with the draws by rule that remembers nothing past the horizon:
/// the witness that remembering changes no result.
pub(in crate::tests) fn past_the_horizon_remembering_nothing(
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    let mut walk = Walk::new(
        &by_rule,
        earlier.len(),
        None,
        Horizon::LookPast,
        earlier,
        position,
    );
    walk.remembered = None;
    walk.root_moves(position, depth)
}

/// The positions of the game up to the node in hand, as shakmaty holds them,
/// the index of the root among them, every move played, the deepest ply
/// reached, the rules, what the walk remembers past the horizon, and, for
/// the form with cutoffs inside the depth, the squares and promotion of the
/// quiet moves that caused a cutoff at each ply.
struct Walk<'a> {
    game: Vec<Chess>,
    root: usize,
    nodes: u64,
    deepest: u8,
    rule: &'a Decide<'a>,
    tables: Option<&'a TableSearch>,
    horizon: Horizon,
    remembered: Option<HashMap<Since, Scored>>,
    precheck_quiescence_moves: bool,
    cutoff_moves: Vec<[Option<Squares>; 2]>,
}

/// A move as the walk remembers it across positions: its squares and
/// promotion, without the position it reaches, so that a quiet move that
/// caused a cutoff after one reply is tried first after another.
type Squares = (Square, Square, Option<Promotion>);

/// The squares and promotion of `movement`.
fn squares(movement: Move) -> Squares {
    (movement.from(), movement.to(), movement.promotion())
}

/// A position past the horizon with everything its score depends on: its
/// FEN, counters included, and each position of the game since the last
/// capture or pawn move, oldest first, as `sameness` sees it, with whether it
/// lies after the root.
#[derive(Eq, Hash, PartialEq)]
struct Since(String, Vec<(Setup, bool)>);

/// What article 9.2.3 of the FIDE Laws of Chess compares: shakmaty's setup
/// of a position (the pieces on their squares, the side to move, the
/// castling rights) with an en passant square only where an en passant
/// capture is legal, and without the halfmove clock and fullmove number.
fn sameness(position: &Chess) -> Setup {
    let mut setup = position.to_setup(EnPassantMode::Legal);
    setup.halfmoves = 0;
    setup.fullmoves = NonZeroU32::MIN;
    setup
}

/// What the walk found below a position past the horizon: its score with a
/// mate distance counted from that position, its variation, the moves
/// played below it, and the deepest ply reached below it, counted from it.
struct Scored {
    score: i32,
    variation: Vec<Move>,
    nodes: u64,
    depth: u8,
}

/// The scores from the root's side and their variations, in legal order.
#[derive(Default)]
struct RootMoves {
    scores: Vec<(Move, Score)>,
    variations: Vec<Vec<Move>>,
}

impl RootMoves {
    fn push(&mut self, movement: Move, (score, replies): (i32, Vec<Move>)) {
        self.scores.push((movement, score_from_root(-score)));
        self.variations
            .push([movement].into_iter().chain(replies).collect());
    }

    fn best(&self) -> Option<Score> {
        self.scores
            .iter()
            .map(|&(_, score)| score)
            .max_by_key(|&score| order(score))
    }

    fn finish(self, score: Score, nodes: u64, selective_depth: u8) -> PastTheHorizon {
        PastTheHorizon {
            minimax: PlainMinimax {
                score,
                root_moves: self.scores,
                nodes,
            },
            variations: self.variations,
            selective_depth,
        }
    }
}

fn walk_root(
    rule: &Decide<'_>,
    root: usize,
    tables: Option<&TableSearch>,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    Walk::new(rule, root, tables, horizon, earlier, position).root_moves(position, depth)
}

/// A score from the root's color: a mate distance when a checkmate was
/// found, at any depth, and centipawns otherwise.
fn score_from_root(score: i32) -> Score {
    match u8::try_from(CHECKMATE - score.abs()) {
        Ok(plies) => Score::Mate {
            plies,
            winning: score > 0,
        },
        Err(_) => Score::Centipawns(score),
    }
}

/// The score of a position with no legal move, `ply` plies from the root.
fn no_legal_move(position: &Position, ply: u8) -> i32 {
    if position.is_in_check() {
        i32::from(ply) - CHECKMATE
    } else {
        0
    }
}

impl<'a> Walk<'a> {
    fn new(
        rule: &'a Decide<'a>,
        root: usize,
        tables: Option<&'a TableSearch>,
        horizon: Horizon,
        earlier: &[Position],
        position: &Position,
    ) -> Self {
        let game: Vec<_> = earlier
            .iter()
            .chain([position])
            .map(chess_position)
            .collect();
        // D137: with the root in the tables, nothing below it is probed unless
        // DTZ is missing and the root is won.
        let tables = tables.filter(|search| probes_inside(&search.tables, &game));
        Self {
            game,
            root,
            nodes: 0,
            deepest: 0,
            rule,
            tables,
            horizon,
            remembered: Some(HashMap::new()),
            precheck_quiescence_moves: false,
            cutoff_moves: Vec::new(),
        }
    }

    /// Whether this walk has cutoffs inside the depth (D153).
    const fn cuts_off_inside(&self) -> bool {
        matches!(
            self.horizon,
            Horizon::LookPastWithCutoffsInside | Horizon::BrokenCutoffs(_)
        )
    }

    /// Every root move of `position`, the newest of the game, to `depth`.
    fn root_moves(mut self, position: &Position, depth: u8) -> PastTheHorizon {
        let mut root = RootMoves::default();
        if let Some(remaining) = depth.checked_sub(1) {
            // Each root move is searched with no bound. Only the broken copy
            // raises the lower bound to the best root score so far.
            let mut lower = -CHECKMATE;
            for movement in position.legal_moves() {
                let answer = self.score_root_move(position, movement, remaining, lower);
                if self.horizon == Horizon::BrokenCutoffs(CutoffBreakage::RootMovesBounded) {
                    lower = lower.max(-answer.0);
                }
                root.push(movement, answer);
            }
        }
        // The root is never a draw. At depth zero the horizon rule scores it;
        // at a root with no legal move, the checkmate or stalemate does.
        let score = root.best().unwrap_or_else(|| {
            let at_root = if depth == 0 {
                self.horizon(position, 0).0
            } else {
                no_legal_move(position, 0)
            };
            score_from_root(at_root)
        });
        root.finish(score, self.nodes, self.deepest)
    }

    /// The root move's score as seen from the side that replies.
    fn score_root_move(
        &mut self,
        position: &Position,
        movement: Move,
        remaining: u8,
        lower: i32,
    ) -> (i32, Vec<Move>) {
        self.play(position, movement, 1, |walk, after| {
            if walk.cuts_off_inside() {
                walk.search_within(after, 1, remaining, -CHECKMATE, -lower)
            } else {
                walk.search(after, 1, remaining)
            }
        })
    }

    /// Plays `movement` from the newest position, a node at `ply`, and scores
    /// the position reached for its side to move: 0 at a draw by rule, which
    /// ends the variation, and `below` otherwise.
    fn play(
        &mut self,
        position: &Position,
        movement: Move,
        ply: u8,
        below: impl FnOnce(&mut Self, &Position) -> (i32, Vec<Move>),
    ) -> (i32, Vec<Move>) {
        self.nodes += 1;
        self.deepest = self.deepest.max(ply);
        let before = self
            .game
            .last()
            .unwrap_or_else(|| unreachable!("the game holds the root"));
        let after = play(before, movement);
        self.game.push(after);
        let scored = if (self.rule)(&self.game, self.root) {
            (0, Vec::new())
        } else {
            below(self, &play_legal_move(position, movement))
        };
        self.game.pop();
        scored
    }

    /// The newest position, never the root and never a draw by rule, `ply`
    /// plies from the root with `remaining` plies of depth.
    fn search(&mut self, position: &Position, ply: u8, remaining: u8) -> (i32, Vec<Move>) {
        if remaining == 0 {
            return self.horizon(position, ply);
        }
        let probe = self.tables.and_then(|tables| {
            let newest = self
                .game
                .last()
                .unwrap_or_else(|| unreachable!("the game holds the root"));
            (tables.rule)(&tables.tables, newest, ply, usize::from(remaining))
        });
        if let Some(Probe::Exact(score)) = probe {
            return (score, Vec::new());
        }
        let searched = self.best_of(position, ply, position.legal_moves(), |walk, after| {
            walk.search(after, ply + 1, remaining - 1)
        });
        match probe {
            // A bound that decides the score ends the variation at the table
            // position; only a score beyond it, a checkmate, keeps its moves.
            Some(Probe::Lower(bound)) if searched.0 <= bound => (bound, Vec::new()),
            Some(Probe::Upper(bound)) if searched.0 >= bound => (bound, Vec::new()),
            _ => searched,
        }
    }

    /// The newest position at the horizon or past it, `ply` plies from the
    /// root.
    fn horizon(&mut self, position: &Position, ply: u8) -> (i32, Vec<Move>) {
        match self.horizon {
            Horizon::Evaluation => (evaluate(position), Vec::new()),
            Horizon::LookPast | Horizon::Broken(_) => self.look_past(position, ply),
            Horizon::LookPastWithCutoffs
            | Horizon::LookPastWithCutoffsInside
            | Horizon::BrokenCutoffs(_) => {
                self.look_past_within(position, ply, -CHECKMATE, CHECKMATE)
            }
        }
    }

    /// The newest position, never the root and never a draw by rule, `ply`
    /// plies from the root with `remaining` plies of depth, by alpha-beta with
    /// the bounds `alpha` and `beta` (D153): the score when it lies strictly
    /// between them, and otherwise a score no better than `alpha` or no worse
    /// than `beta`. A table result is the bound or score of `search`, narrowed
    /// to the bounds.
    fn search_within(
        &mut self,
        position: &Position,
        ply: u8,
        remaining: u8,
        alpha: i32,
        beta: i32,
    ) -> (i32, Vec<Move>) {
        if remaining == 0 {
            return self.look_past_within(position, ply, alpha, beta);
        }
        let probe = self.tables.and_then(|tables| {
            let newest = self
                .game
                .last()
                .unwrap_or_else(|| unreachable!("the game holds the root"));
            (tables.rule)(&tables.tables, newest, ply, usize::from(remaining))
        });
        // `search` takes the greater of the searched score and a lower bound,
        // and the lesser of it and an upper bound.
        let (alpha, beta) = match probe {
            Some(Probe::Exact(score)) => return (score, Vec::new()),
            Some(Probe::Lower(bound)) if bound >= beta => return (bound, Vec::new()),
            Some(Probe::Upper(bound)) if bound <= alpha => return (bound, Vec::new()),
            Some(Probe::Lower(bound)) => (alpha.max(bound), beta),
            Some(Probe::Upper(bound)) => (alpha, beta.min(bound)),
            None => (alpha, beta),
        };
        let searched = self.best_within(position, ply, remaining, alpha, beta);
        match probe {
            Some(Probe::Lower(bound)) if searched.0 <= bound => (bound, Vec::new()),
            Some(Probe::Upper(bound)) if searched.0 >= bound => (bound, Vec::new()),
            _ => searched,
        }
    }

    /// The best legal move of the newest position inside the depth, by
    /// alpha-beta with the bounds `alpha` and `beta`, the moves tried in the
    /// order of `order_inside`. With no legal move, the checkmate or
    /// stalemate score.
    fn best_within(
        &mut self,
        position: &Position,
        ply: u8,
        remaining: u8,
        alpha: i32,
        beta: i32,
    ) -> (i32, Vec<Move>) {
        let moves = self.order_inside(position.legal_moves(), ply);
        let mut best: Option<(i32, Vec<Move>)> = None;
        for (movement, quiet) in moves {
            let lower = best.as_ref().map_or(alpha, |&(best, _)| best.max(alpha));
            if lower >= beta {
                break;
            }
            let (score, replies) = self.play(position, movement, ply + 1, |walk, after| {
                walk.search_within(after, ply + 1, remaining - 1, -beta, -lower)
            });
            let score = -score;
            if best.as_ref().is_none_or(|&(best, _)| score > best) {
                best = Some((score, [movement].into_iter().chain(replies).collect()));
            }
            if quiet && score >= beta {
                self.remember_cutoff(movement, ply);
            }
        }
        best.unwrap_or_else(|| (no_legal_move(position, ply), Vec::new()))
    }

    /// The legal moves of the newest position in the order `best_within`
    /// tries them, each with whether it is quiet: the Capture group first,
    /// most promising first, then the quiet moves that caused a cutoff at
    /// `ply`, then the rest in legal order.
    fn order_inside(&self, legal: Vec<Move>, ply: u8) -> Vec<(Move, bool)> {
        let newest = self
            .game
            .last()
            .unwrap_or_else(|| unreachable!("the game holds the root"));
        let cutoff_moves = self
            .cutoff_moves
            .get(usize::from(ply))
            .copied()
            .unwrap_or_default();
        let mut ordered: Vec<_> = legal
            .into_iter()
            .map(|movement| {
                let rank = if in_capture_group(newest, movement) {
                    let (taken, taker) = promise(newest, movement);
                    (0, -taken, -taker)
                } else if let Some(place) = cutoff_moves
                    .iter()
                    .position(|&remembered| remembered == Some(squares(movement)))
                {
                    (1, i32::try_from(place).unwrap_or(i32::MAX), 0)
                } else {
                    (2, 0, 0)
                };
                (rank, movement)
            })
            .collect();
        ordered.sort_by_key(|&(rank, _)| rank);
        ordered
            .into_iter()
            .map(|((group, _, _), movement)| (movement, group != 0))
            .collect()
    }

    /// Remembers a quiet move that caused a cutoff at `ply`, newest first.
    fn remember_cutoff(&mut self, movement: Move, ply: u8) {
        let index = usize::from(ply);
        if self.cutoff_moves.len() <= index {
            self.cutoff_moves.resize(index + 1, [None; 2]);
        }
        let remembered = Some(squares(movement));
        if let Some(slots) = self.cutoff_moves.get_mut(index)
            && slots[0] != remembered
        {
            *slots = [remembered, slots[0]];
        }
    }

    /// D141 and D142 at the newest position with the bounds `alpha` and
    /// `beta`: the score when it lies strictly between them, and otherwise a
    /// score no better than `alpha` or no worse than `beta`. With no bound,
    /// the score itself.
    fn look_past_within(
        &mut self,
        position: &Position,
        ply: u8,
        alpha: i32,
        beta: i32,
    ) -> (i32, Vec<Move>) {
        let legal = position.legal_moves();
        if legal.is_empty() {
            return (no_legal_move(position, ply), Vec::new());
        }
        let newest = self
            .game
            .last()
            .unwrap_or_else(|| unreachable!("the game holds the root"));
        let (mut best, mut moves) = if newest.is_check() {
            ((None, Vec::new()), legal)
        } else {
            let captures: Vec<_> = legal
                .into_iter()
                .filter(|&movement| {
                    !self.precheck_quiescence_moves || could_play_at_horizon(position, movement)
                })
                .filter(|&movement| eligible_outside_check(newest, chess_move(newest, movement)))
                .collect();
            let standing_pat = evaluate(position);
            let dropped = self.horizon
                == Horizon::BrokenCutoffs(CutoffBreakage::StandingPatDroppedAtACutoff)
                && standing_pat >= beta
                && !captures.is_empty();
            (((!dropped).then_some(standing_pat), Vec::new()), captures)
        };
        // The order changes no score, only how many moves are played.
        if self.precheck_quiescence_moves {
            moves.sort_by_cached_key(|&movement| std::cmp::Reverse(promise(newest, movement)));
        } else {
            moves.sort_by_key(|&movement| std::cmp::Reverse(promise(newest, movement)));
        }
        for movement in moves {
            let bound = best.0.map_or(alpha, |best| best.max(alpha));
            if best.0.is_some_and(|best| best >= beta) {
                break;
            }
            let (score, replies) = self.play(position, movement, ply + 1, |walk, after| {
                walk.look_past_within(after, ply + 1, -beta, -bound)
            });
            let score = -score;
            if best.0.is_none_or(|best| score > best) {
                best = (Some(score), [movement].into_iter().chain(replies).collect());
            }
        }
        let (score, variation) = best;
        (
            score.unwrap_or_else(|| unreachable!("in check with a legal move, one was played")),
            variation,
        )
    }

    /// The newest position at the horizon or past it, from what the walk
    /// remembers or walked now.
    fn look_past(&mut self, position: &Position, ply: u8) -> (i32, Vec<Move>) {
        let Some(since) = self.remembered.is_some().then(|| self.since(position)) else {
            return self.look_past_below(position, ply);
        };
        if let Some(scored) = self
            .remembered
            .as_ref()
            .and_then(|remembered| remembered.get(&since))
        {
            self.nodes += scored.nodes;
            self.deepest = self.deepest.max(ply.saturating_add(scored.depth));
            return (from_node(scored.score, ply), scored.variation.clone());
        }
        let (nodes, deepest) = (self.nodes, self.deepest);
        self.deepest = ply;
        let (score, variation) = self.look_past_below(position, ply);
        let scored = Scored {
            score: to_node(score, ply),
            variation: variation.clone(),
            nodes: self.nodes - nodes,
            depth: self.deepest - ply,
        };
        self.deepest = self.deepest.max(deepest);
        if let Some(remembered) = self.remembered.as_mut() {
            remembered.insert(since, scored);
        }
        (score, variation)
    }

    /// What the score of the newest position past the horizon depends on.
    fn since(&self, position: &Position) -> Since {
        let newest = self
            .game
            .last()
            .unwrap_or_else(|| unreachable!("the game holds the root"));
        let newest_index = self.game.len() - 1;
        let first =
            newest_index.saturating_sub(usize::try_from(newest.halfmoves()).unwrap_or(usize::MAX));
        let window = self
            .game
            .iter()
            .enumerate()
            .take(newest_index)
            .skip(first)
            .map(|(index, earlier)| (sameness(earlier), index > self.root))
            .collect();
        Since(position.to_fen(), window)
    }

    /// D141 and D142 at the newest position, or the broken rule.
    fn look_past_below(&mut self, position: &Position, ply: u8) -> (i32, Vec<Move>) {
        let legal = position.legal_moves();
        let newest = self
            .game
            .last()
            .unwrap_or_else(|| unreachable!("the game holds the root"));
        let in_check = newest.is_check();
        let standing_pat = evaluate(position);
        if legal.is_empty() {
            return if in_check && self.horizon == Horizon::Broken(Breakage::MateAsEvaluation) {
                (standing_pat, Vec::new())
            } else {
                (no_legal_move(position, ply), Vec::new())
            };
        }
        let below = |walk: &mut Self, after: &Position| walk.look_past(after, ply + 1);
        if in_check {
            let best = self.best_of(position, ply, legal, below);
            return if self.horizon == Horizon::Broken(Breakage::StandingPatInCheck)
                && standing_pat >= best.0
            {
                (standing_pat, Vec::new())
            } else {
                best
            };
        }
        if self.horizon == Horizon::Broken(Breakage::CapturesNotTried) {
            return (standing_pat, Vec::new());
        }
        let captures: Vec<_> = legal
            .into_iter()
            .filter(|&movement| eligible_outside_check(newest, chess_move(newest, movement)))
            .collect();
        if captures.is_empty() {
            return (standing_pat, Vec::new());
        }
        let best = self.best_of(position, ply, captures, below);
        if best.0 > standing_pat || self.horizon == Horizon::Broken(Breakage::NoStandingPat) {
            best
        } else {
            (standing_pat, Vec::new())
        }
    }

    /// The best of `moves` from the newest position for its side to move,
    /// the first in their order among equals, each reply scored by `below`.
    /// With no move at all, the checkmate or stalemate score: a caller that
    /// filters moves handles an empty list itself.
    fn best_of(
        &mut self,
        position: &Position,
        ply: u8,
        moves: Vec<Move>,
        mut below: impl FnMut(&mut Self, &Position) -> (i32, Vec<Move>),
    ) -> (i32, Vec<Move>) {
        if moves.is_empty() {
            return (no_legal_move(position, ply), Vec::new());
        }
        let mut best: Option<(i32, Vec<Move>)> = None;
        for movement in moves {
            let (score, replies) = self.play(position, movement, ply + 1, &mut below);
            let score = -score;
            if best.as_ref().is_none_or(|&(best, _)| score > best) {
                best = Some((score, [movement].into_iter().chain(replies).collect()));
            }
        }
        best.unwrap_or_else(|| unreachable!("at least one move was played"))
    }
}

/// Every legal capture has an occupied destination or is en passant.
/// This avoids translating quiet moves to shakmaty in the cutoff control.
fn could_play_at_horizon(position: &Position, movement: Move) -> bool {
    movement.promotion() == Some(Promotion::Queen)
        || position.piece_at(movement.to()).is_some()
        || position.en_passant_square() == Some(movement.to())
}

/// How promising a move looks for the order of `look_past_within`: the
/// value it takes, then the least valuable piece taking it.
fn promise(position: &Chess, movement: Move) -> (i32, i32) {
    let value = |role: Option<Role>| match role {
        Some(Role::Pawn) => 100,
        Some(Role::Knight | Role::Bishop) => 300,
        Some(Role::Rook) => 500,
        Some(Role::Queen) => 900,
        Some(Role::King) | None => 0,
    };
    let legal = chess_move(position, movement);
    let taken = if legal.is_en_passant() {
        100
    } else {
        value(legal.capture())
    };
    (taken + value(legal.promotion()), -value(Some(legal.role())))
}

/// A score from the side to move `ply` plies from the root, with a mate
/// distance counted from that position instead of from the root.
fn to_node(score: i32, ply: u8) -> i32 {
    if is_mate(score) {
        score + score.signum() * i32::from(ply)
    } else {
        score
    }
}

/// The inverse of `to_node`.
fn from_node(score: i32, ply: u8) -> i32 {
    if is_mate(score) {
        score - score.signum() * i32::from(ply)
    } else {
        score
    }
}

/// A score that a checkmate decides: within `u8::MAX` plies of `CHECKMATE`.
fn is_mate(score: i32) -> bool {
    CHECKMATE - score.abs() <= i32::from(u8::MAX)
}

/// Whether `movement`, legal in `position`, is in the Capture group as
/// shakmaty sees it: it takes a piece, en passant included, or promotes to a
/// queen.
fn in_capture_group(position: &Chess, movement: Move) -> bool {
    let legal = chess_move(position, movement);
    legal.is_capture() || legal.promotion() == Some(Role::Queen)
}

/// Fisher's legal move as shakmaty's.
fn chess_move(position: &Chess, movement: Move) -> shakmaty::Move {
    let uci = UciMove::from_ascii(move_text(movement).as_bytes())
        .unwrap_or_else(|error| unreachable!("fisher's move text is UCI: {error}"));
    uci.to_move(position)
        .unwrap_or_else(|error| unreachable!("shakmaty rejects fisher's legal move {uci}: {error}"))
}

/// What the walk remembers for a position past the horizon, after the moves
/// `moves` from `fen`, with the root `back` positions before the newest.
fn remembered(fen: &str, moves: &str, back: usize) -> Result<Since, Box<dyn std::error::Error>> {
    let (earlier, position) = crate::tests::draws::game_after(fen, moves)?;
    let root = earlier
        .len()
        .checked_sub(back)
        .ok_or("too few earlier positions")?;
    let walk = Walk::new(&by_rule, root, None, Horizon::LookPast, &earlier, &position);
    Ok(walk.since(&position))
}

/// The same position after other reversible moves could repeat other
/// positions, and with the root elsewhere a second occurrence after it
/// (D121) could be another: neither may share what the walk remembered.
/// A key without the game since the last capture or pawn move fails here.
#[test]
fn what_is_remembered_holds_the_reversible_moves_and_the_root()
-> Result<(), Box<dyn std::error::Error>> {
    const START: &str = "7k/8/8/8/8/8/8/K2R4 w - - 0 1";
    let by_a2 = remembered(START, "a1a2 h8h7 a2b2 h7g7", 0)?;
    let by_b1 = remembered(START, "a1b1 h8g8 b1b2 g8g7", 0)?;
    assert!(by_a2.0 == by_b1.0, "the same position, counters included");
    assert!(by_a2 != by_b1, "other reversible moves");
    let root_earlier = remembered(START, "a1a2 h8h7 a2b2 h7g7", 2)?;
    assert!(by_a2 != root_earlier, "the root elsewhere in the game");
    Ok(())
}

mod cutoff_controls {
    use std::error::Error;

    use super::{
        CutoffBreakage, Horizon, PastTheHorizon, Position, Rules, cutoff_control_answer,
        cutoff_control_answer_with_workers,
    };
    use crate::tests::{draws::game_after, perft::records};

    fn same_answer(serial: &PastTheHorizon, bounded: &PastTheHorizon) {
        assert_eq!(bounded.minimax.score, serial.minimax.score);
        assert_eq!(bounded.minimax.root_moves, serial.minimax.root_moves);
        assert_eq!(bounded.variations, serial.variations);
        assert_eq!(bounded.minimax.nodes, serial.minimax.nodes);
        assert_eq!(bounded.selective_depth, serial.selective_depth);
    }

    #[test]
    fn bounded_cutoff_controls_keep_the_serial_answers() -> Result<(), Box<dyn Error>> {
        let (earlier, position) = game_after(
            &Position::starting().to_fen(),
            "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1",
        )?;
        let rules = Rules::SecondOccurrenceBelowTheRoot;
        for horizon in [
            Horizon::LookPastWithCutoffs,
            Horizon::BrokenCutoffs(CutoffBreakage::StandingPatDroppedAtACutoff),
            Horizon::BrokenCutoffs(CutoffBreakage::RootMovesBounded),
        ] {
            for depth in 0..=2 {
                let serial = cutoff_control_answer_with_workers(
                    rules, horizon, &earlier, &position, depth, 1,
                );
                let bounded = cutoff_control_answer(rules, horizon, &earlier, &position, depth);
                same_answer(&serial, &bounded);
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "serial and bounded full walks of perft position 2 take minutes in release"]
    fn both_cutoff_control_walks_keep_every_costly_root_answer() -> Result<(), Box<dyn Error>> {
        let cases = records()?;
        let record = cases.get(1).ok_or("perft.epd has no second position")?;
        let position = Position::from_fen(record.fen)?;
        let rules = Rules::SecondOccurrenceAfter(0);
        for horizon in [
            Horizon::BrokenCutoffs(CutoffBreakage::StandingPatDroppedAtACutoff),
            Horizon::LookPastWithCutoffs,
        ] {
            let serial = cutoff_control_answer_with_workers(rules, horizon, &[], &position, 1, 1);
            let bounded = cutoff_control_answer(rules, horizon, &[], &position, 1);
            same_answer(&serial, &bounded);
        }
        Ok(())
    }
}

#![cfg(test)]
//! Staged by fisher-2a6.1 for fisher-2a6.2, by an author who implements
//! neither principal variation search nor aspiration windows. Every expected
//! value comes from `verification/expectations/principal-variation-search/`, which
//! python-chess's plain minimax wrote (fisher-r6y D35), and agrees with the
//! reference in these tests
//! (`the_staged_scores_agree_with_the_reference_of_these_tests`). The
//! verification/expectations' README.md says where each value comes from, which check
//! reads it, and what is still due on the candidate.
//!
//! The checks of the search run now and must still pass once it searches a
//! later move with bounds one point apart:
//!
//! - a node whose score is known returns at least that score with the bounds
//!   one point below it and at most that score with the bounds one point
//!   above it, from no table, an empty table and a table kept from a search
//!   to one more ply of the root before it;
//! - each staged node gives its staged score, and inside its bounds its
//!   staged best move with a variation that replays to that score;
//! - every move played asks the interrupt callback once and counts one node
//!   (D38), and an interrupt at any of them leaves no result, no entry for
//!   the node and, at the root, the last finished depth in place;
//! - a restricted or ranked root stores no score at depths 3 and 4;
//! - a refused move is neither counted nor, once the candidate records its
//!   plays, played (`plays.rs`);
//! - a move searched again gives the variation of its second search, where
//!   a table entry answers its first (`variation.rs`).
//!
//! `fresh_state.rs` checks the bounds one point apart from a state built
//! for each search. `plays.rs` and `shallow.rs` hold the checks of the
//! plays and of the bounds at root depths 1 to 3 that `observed.rs` applies
//! to what the candidate records.
//!
//! `check_searches` judges the searches a node makes of its moves against
//! the staged trace. The search on main records none of them, so the test
//! that reads what the candidate records is staged as
//! `verification/expectations/principal-variation-search/observed.rs`, for fisher-2a6.2
//! to activate. Here `check_searches` accepts each staged trace and rejects
//! each broken trace the README lists.

use std::{cell::Cell, error::Error, num::NonZeroU8};

use rules::{Move, Position};

use super::{
    MemoryWithTable,
    comparison::move_text,
    game::Game,
    node_budget::{TestBudget, measured_budget},
    observer::{self, Record},
    search_depth,
    table_positions::Reference,
    table_rules::COMMITTED,
};
use crate::{
    CHECKMATE, MoveOrderMemory, Score, SearchProgress, TablebaseProbing, TranspositionTable,
    minimax_variations_with_tablebase,
    move_order::{KillerMoves, MoveKey},
    play_legal_move,
};

mod charges;
mod first_replies;
mod found_in_review;
mod fresh_state;
mod observed;
mod plays;
mod shallow;
mod structure;
mod tablebase_bound;
mod traces;
mod variation;

type TestResult = Result<(), Box<dyn Error>>;

const NARROW_WINDOWS: &str = include_str!(
    "../../../../verification/expectations/principal-variation-search/narrow-windows.tsv"
);
const NODES: &str =
    include_str!("../../../../verification/expectations/principal-variation-search/nodes.tsv");
const BUDGETS: &str =
    include_str!("../../../../verification/expectations/principal-variation-search/budgets.tsv");

/// Every staged node is entered one ply below a root.
const PLY: u8 = 1;

/// Enough entries to keep every entry of these searches.
const ROOMY: usize = 1 << 12;

const FULL_WINDOW: (i32, i32) = (-i32::MAX, i32::MAX);

/// What `nodes.tsv` and `narrow-windows.tsv` hold, without their comments.
fn staged(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn fields<const N: usize>(line: &'static str) -> Result<[&'static str; N], String> {
    let parts: Vec<_> = line.split('\t').collect();
    <[&str; N]>::try_from(parts).map_err(|parts| format!("{} fields, not {N}: {line}", parts.len()))
}

/// The node budget `budgets.tsv` stages for `test`, measured on main for
/// the same calls (README, "budgets.tsv").
fn staged_budget(test: &str) -> Result<TestBudget, String> {
    for line in staged(BUDGETS) {
        let [name, total, largest_call, _] = fields(line)?;
        if name == test {
            let number = |text: &str| text.parse::<u64>().map_err(|error| error.to_string());
            return Ok(measured_budget(number(total)?, number(largest_call)?));
        }
    }
    Err(format!("budgets.tsv stages no budget for {test}"))
}

/// A node of `narrow-windows.tsv`: reached by `root_move` from `root`, with
/// `score` from its side to move at `remaining` plies.
struct NarrowNode {
    name: &'static str,
    root: Position,
    root_move: &'static str,
    node: Position,
    remaining: u8,
    score: i32,
}

fn narrow_nodes() -> Result<Vec<NarrowNode>, Box<dyn Error>> {
    let mut nodes = Vec::new();
    for line in staged(NARROW_WINDOWS) {
        let [name, root, root_move, node, remaining, score] = fields(line)?;
        nodes.push(NarrowNode {
            name,
            root: Position::from_fen(root)?,
            root_move,
            node: Position::from_fen(node)?,
            remaining: remaining.parse()?,
            score: score.parse()?,
        });
    }
    Ok(nodes)
}

/// A node of `nodes.tsv`, with each move's score and the searches the rule
/// recorded on fisher-2a6 makes of its moves.
struct StagedNode {
    name: &'static str,
    position: Position,
    remaining: u8,
    window: (i32, i32),
    table_move: Option<&'static str>,
    score: i32,
    best_move: &'static str,
    scores: Vec<(&'static str, i32)>,
    searches: Vec<StagedSearch>,
}

/// One search of a move, from the node's side to move: which move, why
/// (`first`, `narrow`, `again` or `bounds`), its bounds, and the remaining
/// depth of the position it enters.
#[derive(Clone)]
struct StagedSearch {
    text: &'static str,
    kind: &'static str,
    low: i32,
    high: i32,
    below: u8,
}

fn staged_nodes() -> Result<Vec<StagedNode>, Box<dyn Error>> {
    let mut nodes: Vec<StagedNode> = Vec::new();
    for line in staged(NODES) {
        match line.split('\t').next().unwrap_or_default() {
            "node" => nodes.push(staged_node(line)?),
            "score" => {
                let [_, name, text, score] = fields(line)?;
                last_named(&mut nodes, name)?
                    .scores
                    .push((text, score.parse()?));
            }
            "search" => {
                let [_, name, _, text, kind, low, high, below, _] = fields(line)?;
                let search = StagedSearch {
                    text,
                    kind,
                    low: low.parse()?,
                    high: high.parse()?,
                    below: below.parse()?,
                };
                last_named(&mut nodes, name)?.searches.push(search);
            }
            _ => return Err(format!("unknown line: {line}").into()),
        }
    }
    Ok(nodes)
}

fn staged_node(line: &'static str) -> Result<StagedNode, Box<dyn Error>> {
    let [
        _,
        name,
        fen,
        remaining,
        alpha,
        beta,
        table_move,
        score,
        best_move,
    ] = fields(line)?;
    Ok(StagedNode {
        name,
        position: Position::from_fen(fen)?,
        remaining: remaining.parse()?,
        window: (alpha.parse()?, beta.parse()?),
        table_move: (table_move != "-").then_some(table_move),
        score: score.parse()?,
        best_move,
        scores: Vec::new(),
        searches: Vec::new(),
    })
}

fn last_named<'a>(nodes: &'a mut [StagedNode], name: &str) -> Result<&'a mut StagedNode, String> {
    nodes
        .last_mut()
        .filter(|node| node.name == name)
        .ok_or_else(|| format!("{name} comes before its node line"))
}

fn legal_move(position: &Position, text: &str) -> Result<Move, String> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{text} is not legal in {}", position.to_fen()))
}

/// A score as the search holds it for a position `ply` plies below the
/// root: centipawns as they are, a mate counted in plies from the root.
fn held(score: Score, ply: u8) -> i32 {
    match score {
        Score::Centipawns(value) => value,
        Score::Mate { plies, winning } => {
            let from_the_root = i32::from(ply) + i32::from(plies);
            if winning {
                CHECKMATE - from_the_root
            } else {
                from_the_root - CHECKMATE
            }
        }
    }
}

/// The opposite of `held`.
fn seen_from_the_node(value: i32, ply: u8) -> Score {
    let from_the_root = CHECKMATE - value.abs();
    match u8::try_from(from_the_root - i32::from(ply)) {
        Ok(plies) if from_the_root < 1_000 => Score::Mate {
            plies,
            winning: value > 0,
        },
        _ => Score::Centipawns(value),
    }
}

/// What one search of a node returned: its score, unless the callback
/// refused a move; its variation; the nodes it counted; and how many times
/// it asked the callback.
struct NodeSearch {
    score: Option<i32>,
    variation: Vec<Move>,
    nodes: u64,
    asked: u64,
}

/// Searches `position` at `PLY` to `remaining` plies with `window` and
/// `memory`, as the search does below a root, refusing the move it asks to
/// play at `refuse_at` (counted from 1). Under [`observer::observe`] the
/// search of the node is the record's first attempt and every ask is
/// recorded; otherwise the hooks record nothing.
fn search_node_until(
    memory: &mut MemoryWithTable,
    position: &Position,
    (remaining, window): (u8, (i32, i32)),
    refuse_at: u64,
) -> NodeSearch {
    memory
        .order
        .killers
        .resize(usize::from(PLY + remaining), KillerMoves::default());
    let mut progress = SearchProgress::new(
        &[],
        position,
        &mut memory.order.killers,
        &mut memory.order.history,
        &mut memory.table,
    );
    let mut variations: Vec<Vec<Move>> = (0..remaining).map(|_| Vec::new()).collect();
    let asked = Cell::new(0);
    let attempt = observer::enter(position, PLY, window, usize::from(remaining), (0, 0));
    let result = crate::search(
        position,
        PLY,
        window,
        &mut progress,
        &mut variations,
        &[],
        &mut crate::tests::before_test_node(observer::asking(|| {
            asked.set(asked.get() + 1);
            asked.get() >= refuse_at
        })),
    );
    observer::leave(attempt, &result, (progress.nodes, progress.tablebase_hits));
    NodeSearch {
        score: result.ok(),
        variation: variations.into_iter().next().unwrap_or_default(),
        nodes: progress.nodes,
        asked: asked.get(),
    }
}

/// [`search_node_until`], observed: what it found and the record of what it
/// did, whose attempt 0 is the search of the node.
fn observe_node(
    memory: &mut MemoryWithTable,
    position: &Position,
    (remaining, window): (u8, (i32, i32)),
    refuse_at: u64,
) -> (NodeSearch, Record) {
    observer::observe(position, || {
        search_node_until(memory, position, (remaining, window), refuse_at)
    })
}

fn search_node(
    memory: &mut MemoryWithTable,
    position: &Position,
    remaining: u8,
    window: (i32, i32),
) -> NodeSearch {
    search_node_until(memory, position, (remaining, window), u64::MAX)
}

/// The tables each staged node is searched with: none and an empty one, or
/// for a node with a table move, a table that holds only that move for it.
fn tables_for(node: &StagedNode) -> Result<Vec<(&'static str, MemoryWithTable)>, String> {
    let Some(text) = node.table_move else {
        return Ok(vec![
            ("no table", MemoryWithTable::with_table_entries(0)),
            ("an empty table", MemoryWithTable::with_table_entries(ROOMY)),
        ]);
    };
    let movement = legal_move(&node.position, text)?;
    let mut memory = MemoryWithTable::with_table_entries(ROOMY);
    // An entry at another remaining depth hands its move first and ends
    // no search (the rule of fisher-cba.7).
    memory.table.remember(
        node.position.position_hash(),
        Some(MoveKey::from(&movement)),
        (PLY, node.remaining - 1),
        node.position.halfmove_clock(),
        (0, FULL_WINDOW),
    );
    Ok(vec![("a table that hands its move first", memory)])
}

/// The node's score and each move's score, as the reference gives them.
fn agreed_move_scores(node: &StagedNode) -> Result<usize, String> {
    let found = Reference::PastTheHorizonWithCutoffsInside
        .minimax_at(&node.position, (PLY, node.remaining));
    if held(found.score, PLY) != node.score {
        return Err(format!(
            "{}: the reference scores {:?}",
            node.name, found.score
        ));
    }
    let scores: Vec<_> = found
        .root_moves
        .iter()
        .map(|&(movement, score)| (move_text(movement), held(score, PLY)))
        .collect();
    let staged: Vec<_> = node
        .scores
        .iter()
        .map(|&(text, score)| (text.to_owned(), score))
        .collect();
    let mut sorted = scores.clone();
    sorted.sort();
    let mut expected = staged.clone();
    expected.sort();
    if sorted != expected {
        return Err(format!(
            "{}: staged {staged:?}, the reference {scores:?}",
            node.name
        ));
    }
    Ok(staged.len())
}

#[test]
fn the_staged_scores_agree_with_the_reference_of_these_tests() -> TestResult {
    let reference = Reference::PastTheHorizonWithCutoffsInside;
    let mut agreed = 0;
    for line in narrow_nodes()? {
        let found = held(
            reference
                .minimax_at(&line.node, (PLY, line.remaining))
                .score,
            PLY,
        );
        assert_eq!(found, line.score, "{} after {}", line.name, line.root_move);
        agreed += 1;
    }
    for node in staged_nodes()? {
        agreed += agreed_move_scores(&node)?;
    }
    assert_eq!(agreed, 170 + 157);
    Ok(())
}

/// With bounds one point below its score, a node returns at least the
/// score; with bounds one point above it, at most the score; with the full
/// window, the score itself.
fn check_narrow(
    memory: &mut MemoryWithTable,
    line: &NarrowNode,
    table: &str,
) -> Result<(), String> {
    let score = line.score;
    let case = format!(
        "{} after {} with {table}: score {score}",
        line.name, line.root_move
    );
    let below = search_node(memory, &line.node, line.remaining, (score - 1, score)).score;
    if below.is_none_or(|found| found < score) {
        return Err(format!(
            "{case}, between {} and {score} gave {below:?}",
            score - 1
        ));
    }
    let above = search_node(memory, &line.node, line.remaining, (score, score + 1)).score;
    if above.is_none_or(|found| found > score) {
        return Err(format!(
            "{case}, between {score} and {} gave {above:?}",
            score + 1
        ));
    }
    let full = search_node(memory, &line.node, line.remaining, FULL_WINDOW).score;
    if full != Some(score) {
        return Err(format!("{case}, with the full window gave {full:?}"));
    }
    Ok(())
}

#[test]
fn each_staged_score_lies_beside_bounds_one_point_apart() -> TestResult {
    let _budget = measured_budget(93_684, 1_848);
    let lines = narrow_nodes()?;
    for line in &lines {
        check_narrow(
            &mut MemoryWithTable::with_table_entries(0),
            line,
            "no table",
        )?;
        check_narrow(
            &mut MemoryWithTable::with_table_entries(ROOMY),
            line,
            "an empty table",
        )?;
    }
    let mut roots: Vec<(Position, u8)> = lines
        .iter()
        .map(|line| (line.root, line.remaining))
        .collect();
    roots.dedup();
    let mut kept = 0;
    for (root, remaining) in roots {
        let mut game = Game::with_table_entries(ROOMY);
        let finished = game.deepen(&root, remaining + 1, NonZeroU8::MIN, || false);
        assert_eq!(finished.len(), usize::from(remaining + 1));
        game.next_go();
        for line in lines.iter().filter(|line| line.root == root) {
            check_narrow(game.memory(), line, "a table kept from the root")?;
            kept += 1;
        }
    }
    assert_eq!(kept, lines.len());
    Ok(())
}

#[test]
fn each_staged_node_gives_its_score_and_inside_its_bounds_its_best_move() -> TestResult {
    let _budget = measured_budget(1_485, 420);
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let case = format!("{} with {table}", node.name);
            let found = search_node(&mut memory, &node.position, node.remaining, node.window);
            assert_eq!(found.score, Some(node.score), "{case}");
            let (alpha, beta) = node.window;
            if alpha < node.score && node.score < beta {
                check_variation(&node, &found.variation)
                    .map_err(|error| format!("{case}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// The variation of an exact score starts with the staged best move and
/// replays to the score.
fn check_variation(node: &StagedNode, variation: &[Move]) -> Result<(), String> {
    let first = variation.first().copied().map(move_text);
    if first.as_deref() != Some(node.best_move) {
        return Err(format!(
            "variation starts with {first:?}, not {}",
            node.best_move
        ));
    }
    Reference::PastTheHorizon.check_each_prefix_at(
        &node.position,
        (PLY, node.remaining),
        seen_from_the_node(node.score, PLY),
        variation,
    )
}

#[test]
fn every_move_played_asks_once_and_counts_one_node() -> TestResult {
    let _budget = measured_budget(12_518, 2_584);
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let found = search_node(&mut memory, &node.position, node.remaining, node.window);
            assert_eq!(found.asked, found.nodes, "{} with {table}", node.name);
            assert!(found.nodes > 0, "{} with {table}", node.name);
        }
    }
    let mut roots: Vec<Position> = staged_nodes()?.iter().map(|node| node.position).collect();
    roots.dedup();
    for root in roots {
        for entries in [0, ROOMY] {
            check_counted_depths(&root, entries)?;
        }
    }
    Ok(())
}

/// Every depth from 1 to 4 of `root`, with a table of `entries` kept from
/// one depth to the next, counts each move it asked to play.
fn check_counted_depths(root: &Position, entries: usize) -> Result<(), String> {
    let mut memory = MemoryWithTable::with_table_entries(entries);
    for depth in 1..=4 {
        let asked = Cell::new(0);
        let result = search_depth(root, depth, NonZeroU8::MIN, &mut memory, || {
            asked.set(asked.get() + 1);
            false
        })
        .ok_or("the depth did not finish")?;
        if result.nodes != asked.get() {
            return Err(format!(
                "{} at depth {depth} with {entries} entries: {} nodes, {} asked",
                root.to_fen(),
                result.nodes,
                asked.get()
            ));
        }
    }
    Ok(())
}

/// The staged nodes whose searches are each interrupted at every move.
const SWEPT: [&str; 3] = [
    "later-capture-mates",
    "tie-after-table-move",
    "quiet-moves-improve",
];

#[test]
fn an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node() -> TestResult {
    let _budget = measured_budget(16_970, 114);
    for node in staged_nodes()?
        .iter()
        .filter(|node| SWEPT.contains(&node.name))
    {
        let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
        let all = search_node(&mut memory, &node.position, node.remaining, node.window).nodes;
        for refuse_at in 1..=all {
            check_refused(node, refuse_at)?;
        }
    }
    Ok(())
}

fn check_refused(node: &StagedNode, refuse_at: u64) -> Result<(), String> {
    let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
    let before = memory
        .table_entry(node.position.position_hash())
        .map(|entry| entry.remaining_depth);
    let found = search_node_until(
        &mut memory,
        &node.position,
        (node.remaining, node.window),
        refuse_at,
    );
    let after = memory
        .table_entry(node.position.position_hash())
        .map(|entry| entry.remaining_depth);
    if found.score.is_some() || found.asked != refuse_at || after != before {
        return Err(format!(
            "{} refused at {refuse_at}: score {:?}, asked {}, entry at remaining depth {after:?}, \
             before {before:?}",
            node.name, found.score, found.asked
        ));
    }
    check_entries_below(node, &memory)
        .map_err(|error| format!("{} refused at {refuse_at}: {error}", node.name))
}

/// Whether `value`, returned by a search between `bounds` that fails soft,
/// is true of a position whose exact score is `exact`: at or below the
/// lower bound it is an upper bound, at or above the upper bound a lower
/// bound, and between them the score itself.
fn sound(value: i32, (low, high): (i32, i32), exact: i32) -> bool {
    if value <= low {
        exact <= value
    } else if value >= high {
        exact >= value
    } else {
        value == exact
    }
}

/// Every answer the table gives for a position one or two plies below
/// `node`, at the depth the node's search enters it, is true of its exact
/// score in `nodes.tsv` or `plays.tsv`. It probes with the full bounds and
/// with bounds one point either side of the exact score, which together
/// find any exact entry with another score, any lower bound above it and
/// any upper bound below it. An entry that is true, whichever search left
/// it, passes; so does no entry.
fn check_entries_below(node: &StagedNode, memory: &MemoryWithTable) -> Result<(), String> {
    let (plays, _) = plays::staged_plays().map_err(|error| error.to_string())?;
    let mut below = Vec::new();
    for &(text, score) in &node.scores {
        let after = play_legal_move(&node.position, legal_move(&node.position, text)?);
        below.push((text.to_owned(), after, PLY + 1, node.remaining - 1, -score));
        for play in plays::plays_of(&plays, node)
            .into_iter()
            .filter(|play| play.text == text)
        {
            for &(reply, exact) in &play.replies {
                let next = play_legal_move(&after, legal_move(&after, reply)?);
                below.push((
                    format!("{text} {reply}"),
                    next,
                    PLY + 2,
                    node.remaining - 2,
                    exact,
                ));
            }
        }
    }
    for (variation, position, ply, remaining, exact) in below {
        if remaining == 0 {
            continue;
        }
        for window in [FULL_WINDOW, (exact - 1, exact), (exact, exact + 1)] {
            let (_, answer) = memory.table.probe(
                position.position_hash(),
                (ply, remaining),
                position.halfmove_clock(),
                window,
            );
            if let Some(value) = answer
                && !sound(value, window, exact)
            {
                return Err(format!(
                    "after {variation} the table answers {window:?} with {value}; the exact \
                     score is {exact}"
                ));
            }
        }
    }
    Ok(())
}

/// An interrupt at the `refuse_at` ask counts no node for the move it
/// refuses: only the moves played before it.
fn check_refused_uncounted(node: &StagedNode, refuse_at: u64) -> Result<(), String> {
    let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
    let found = search_node_until(
        &mut memory,
        &node.position,
        (node.remaining, node.window),
        refuse_at,
    );
    if found.score.is_some() || found.asked != refuse_at || found.nodes + 1 != refuse_at {
        return Err(format!(
            "{} refused at {refuse_at}: score {:?}, asked {}, {} nodes counted",
            node.name, found.score, found.asked, found.nodes
        ));
    }
    Ok(())
}

#[test]
fn an_interrupt_at_any_move_counts_no_node_for_the_refused_move() -> TestResult {
    let _budget = staged_budget("refused_uncounted")?;
    for node in staged_nodes()?
        .iter()
        .filter(|node| SWEPT.contains(&node.name))
    {
        let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
        let all = search_node(&mut memory, &node.position, node.remaining, node.window).nodes;
        for refuse_at in 1..=all {
            check_refused_uncounted(node, refuse_at)?;
        }
    }
    Ok(())
}

#[test]
fn an_interrupt_at_any_move_of_depth_three_keeps_depth_two() -> TestResult {
    let _budget = measured_budget(59_629, 267);
    // quiet-moves-improve's position as a root: its depth 3 searches its
    // nodes at ply 1 with the window of the root loop.
    {
        let root = Position::from_fen("4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6 0 1")?;
        let mut memory = MemoryWithTable::default();
        let all = deepen_to_two(&root, &mut memory)?;
        let third = search_depth(&root, 3, NonZeroU8::MIN, &mut memory, || false)
            .ok_or("depth 3 did not finish")?;
        assert_ne!(memory.order.principal_variation, all, "{}", root.to_fen());
        assert_eq!(
            memory
                .table_entry(root.position_hash())
                .map(|entry| entry.remaining_depth),
            Some(3)
        );
        for refuse_at in 1..=third.nodes {
            check_refused_depth(&root, refuse_at)?;
        }
    }
    Ok(())
}

/// Finishes depths 1 and 2 and returns depth 2's principal variation.
fn deepen_to_two(root: &Position, memory: &mut MemoryWithTable) -> Result<Vec<Move>, String> {
    for depth in 1..=2 {
        search_depth(root, depth, NonZeroU8::MIN, memory, || false)
            .ok_or_else(|| format!("{} at depth {depth} did not finish", root.to_fen()))?;
    }
    Ok(memory.order.principal_variation.clone())
}

fn check_refused_depth(root: &Position, refuse_at: u64) -> Result<(), String> {
    let mut memory = MemoryWithTable::default();
    let second = deepen_to_two(root, &mut memory)?;
    let asked = Cell::new(0);
    let found = search_depth(root, 3, NonZeroU8::MIN, &mut memory, || {
        asked.set(asked.get() + 1);
        asked.get() >= refuse_at
    });
    let entry = memory
        .table_entry(root.position_hash())
        .map(|entry| entry.remaining_depth);
    if found.is_some()
        || asked.get() != refuse_at
        || memory.order.principal_variation != second
        || entry != Some(2)
    {
        return Err(format!(
            "{} at depth 3 refused at {refuse_at}: finished {}, asked {}, root entry at {entry:?}",
            root.to_fen(),
            found.is_some(),
            asked.get()
        ));
    }
    Ok(())
}

#[test]
fn a_restricted_root_stores_no_score_at_depths_three_and_four() -> TestResult {
    let root = Position::starting();
    let movement = legal_move(&root, "c2c3")?;
    let mut memory = MemoryWithTable {
        order: MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &[movement]),
        ..MemoryWithTable::default()
    };
    for depth in 1..=4 {
        search_depth(&root, depth, NonZeroU8::MIN, &mut memory, || false)
            .ok_or("the restricted depth did not finish")?;
        assert!(
            memory.table_entry(root.position_hash()).is_none(),
            "depth {depth}"
        );
    }
    Ok(())
}

#[test]
fn a_ranked_root_stores_no_score_at_depths_three_and_four() -> TestResult {
    crate::tests::with_probe_timeout(|| {
        let tables = tablebase::Tablebase::open(COMMITTED)?;
        let root = Position::from_fen("7k/4R3/5K2/8/8/8/8/8 w - - 0 1")?;
        let mut memory = MoveOrderMemory::default();
        let mut table = TranspositionTable::with_entries(ROOMY);
        for depth in 1..=4 {
            let (result, _) = minimax_variations_with_tablebase(
                &root,
                &[],
                depth,
                NonZeroU8::MIN,
                &mut memory,
                (&mut table, Some(&tables)),
                &mut super::node_budget::with_node_budget(|| false),
            )?;
            assert!(result.is_some(), "depth {depth} did not finish");
            assert!(table.entry(root.position_hash()).is_none(), "depth {depth}");
        }
        Ok(())
    })
}

/// One search of a move of a staged node, as `observed.rs` reads it from the
/// candidate: the move, the bounds and remaining depth the position it leads
/// to was entered with, from that position's side to move, and the nodes
/// counted when it was entered.
#[derive(Clone, Debug, PartialEq)]
struct Observed {
    text: String,
    window: (i32, i32),
    remaining: usize,
    nodes: u64,
}

/// The searches a node made of its moves, against the staged trace: the
/// same moves in the same order, each with its staged bounds and remaining
/// depth. A move that checkmates at once is entered again without being
/// played again, and the next move is played once (D38).
fn check_searches(node: &StagedNode, observed: &[Observed]) -> Result<(), String> {
    for (number, (staged, seen)) in (1..).zip(node.searches.iter().zip(observed)) {
        let expected = (-staged.high, -staged.low);
        if seen.text != staged.text
            || seen.window != expected
            || seen.remaining != usize::from(staged.below)
        {
            return Err(format!(
                "{}: search {number} entered {} with {:?} and {} plies left; the rule asks for \
                 {} {} with {expected:?} and {} plies left",
                node.name,
                seen.text,
                seen.window,
                seen.remaining,
                staged.kind,
                staged.text,
                staged.below
            ));
        }
    }
    if observed.len() != node.searches.len() {
        return Err(format!(
            "{}: {} searches of its moves, staged {}",
            node.name,
            observed.len(),
            node.searches.len()
        ));
    }
    check_played_once(node, observed)
}

fn check_played_once(node: &StagedNode, observed: &[Observed]) -> Result<(), String> {
    for (number, staged) in node.searches.iter().enumerate() {
        if staged.kind != "again" || !checkmates_at_once(node, staged.text) {
            continue;
        }
        let at = |place: usize| observed.get(place).map(|seen| seen.nodes);
        let first = number.checked_sub(1).and_then(at);
        let next = at(number + 1);
        if first != at(number) || next.is_some_and(|next| Some(next) != first.map(|n| n + 1)) {
            return Err(format!(
                "{}: {} was played again for its second search, or the next move not once",
                node.name, staged.text
            ));
        }
    }
    Ok(())
}

/// Whether `text` checkmates at once: the position it leads to has no
/// legal move, so its first search plays nothing.
fn checkmates_at_once(node: &StagedNode, text: &str) -> bool {
    node.scores
        .iter()
        .any(|&(scored, score)| scored == text && score == CHECKMATE - i32::from(PLY + 1))
}

/// The staged trace as a candidate that follows the rule would record it.
/// A position that is not checkmate plays three moves below it.
fn staged_trace(node: &StagedNode) -> Vec<Observed> {
    let mut nodes = 0;
    let mut below = 0;
    node.searches
        .iter()
        .map(|staged| {
            nodes += below + u64::from(staged.kind != "again");
            below = if checkmates_at_once(node, staged.text) {
                0
            } else {
                3
            };
            Observed {
                text: staged.text.to_owned(),
                window: (-staged.high, -staged.low),
                remaining: usize::from(staged.below),
                nodes,
            }
        })
        .collect()
}

#[test]
fn every_staged_trace_passes_its_check() -> TestResult {
    let nodes = staged_nodes()?;
    assert_eq!(nodes.len(), 7);
    for node in &nodes {
        check_searches(node, &staged_trace(node))?;
    }
    Ok(())
}

/// A broken trace: the node, what breaks it, and what the check must say.
type Broken = (&'static str, fn(&mut Vec<Observed>), &'static str);

const BROKEN: [Broken; 8] = [
    // 1. The search on main: a later move once, from the best so far up to beta.
    (
        "quiet-moves-improve",
        keep_the_bounds,
        "the rule asks for narrow g1f2",
    ),
    // 2. No second search of a move that leaves the bound open.
    (
        "later-capture-mates",
        drop_the_second_search,
        "the rule asks for again e1e8",
    ),
    // 3. A second search after a result at beta.
    (
        "cutoff-at-beta",
        search_again_at_beta,
        "3 searches of its moves, staged 2",
    ),
    // 4. A second search between the node's own bounds.
    (
        "later-capture-mates",
        |trace| search_again_from_alpha(trace),
        "the rule asks for again e1e8",
    ),
    // 5. A second search with a ply less.
    (
        "quiet-moves-improve",
        |trace| search_again_shallower(trace),
        "the rule asks for again g1f2",
    ),
    // 6. Bounds that leave out the allowance for a tie.
    (
        "tie-after-table-move",
        leave_out_the_tie,
        "the rule asks for narrow d1d8",
    ),
    // 7. The move played again for its second search.
    (
        "later-capture-mates",
        |trace| play_again(trace),
        "e1e8 was played again",
    ),
    // 8. A second search of a move that cannot improve.
    (
        "quiet-moves-improve",
        search_again_without_need,
        "the rule asks for narrow g1f1",
    ),
];

fn keep_the_bounds(trace: &mut Vec<Observed>) {
    let beta = trace.first().map_or(i32::MAX, |first| -first.window.0);
    let mut kept: Vec<Observed> = Vec::new();
    for seen in trace.drain(..) {
        if kept.last().is_some_and(|last| last.text == seen.text) {
            kept.pop();
            kept.push(seen);
        } else if kept.is_empty() {
            kept.push(seen);
        } else {
            kept.push(Observed {
                window: (-beta, seen.window.1),
                ..seen
            });
        }
    }
    *trace = kept;
}

fn drop_the_second_search(trace: &mut Vec<Observed>) {
    trace.remove(2);
}

fn search_again_at_beta(trace: &mut Vec<Observed>) {
    if let Some(last) = trace.last().cloned() {
        trace.push(Observed {
            window: (-99_998, last.window.1),
            ..last
        });
    }
}

fn search_again_from_alpha(trace: &mut [Observed]) {
    if let Some(again) = trace.get_mut(2) {
        again.window = FULL_WINDOW;
    }
}

fn search_again_shallower(trace: &mut [Observed]) {
    if let Some(again) = trace.get_mut(2) {
        again.remaining -= 1;
    }
}

fn leave_out_the_tie(trace: &mut Vec<Observed>) {
    trace.remove(2);
    if let Some(narrow) = trace.get_mut(1) {
        narrow.window = (-99_999, -99_998);
    }
}

fn play_again(trace: &mut [Observed]) {
    for seen in trace.iter_mut().skip(2) {
        seen.nodes += 1;
    }
}

fn search_again_without_need(trace: &mut Vec<Observed>) {
    if let Some(narrow) = trace.get(3).cloned() {
        trace.insert(
            4,
            Observed {
                window: (-i32::MAX, narrow.window.1),
                ..narrow
            },
        );
    }
}

#[test]
fn the_trace_check_rejects_each_broken_trace() -> TestResult {
    let nodes = staged_nodes()?;
    for (name, breaks, says) in BROKEN {
        let node = nodes.iter().find(|node| node.name == name).ok_or(name)?;
        let mut trace = staged_trace(node);
        breaks(&mut trace);
        let error = check_searches(node, &trace)
            .err()
            .ok_or_else(|| format!("{name}: the broken trace passed"))?;
        assert!(error.contains(says), "{name}: {error}");
    }
    Ok(())
}

#[test]
fn every_staged_node_is_searched_with_moves_from_its_position() -> TestResult {
    for node in staged_nodes()? {
        for staged in &node.searches {
            let movement = legal_move(&node.position, staged.text)?;
            let after = play_legal_move(&node.position, movement);
            assert!(!after.legal_moves().is_empty() || checkmates_at_once(&node, staged.text));
        }
    }
    Ok(())
}

/// A root and the moves it is restricted to, if any.
type Root = (Position, Vec<Move>);

/// The roots of `narrow-windows.tsv`, the starting position restricted to
/// c2c3 and the promotion position restricted to a7b8 of
/// `one-eligible-move.uci`.
fn shallow_roots() -> Result<Vec<Root>, Box<dyn Error>> {
    let mut roots: Vec<Root> = Vec::new();
    for line in narrow_nodes()? {
        if roots.iter().all(|(root, _)| *root != line.root) {
            roots.push((line.root, Vec::new()));
        }
    }
    for (fen, text) in [
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "c2c3",
        ),
        ("3N4/KP6/8/1p6/8/8/8/4k3 w - - 0 1", "a7b8"),
    ] {
        let root = Position::from_fen(fen)?;
        let movement = legal_move(&root, text)?;
        roots.push((root, vec![movement]));
    }
    Ok(roots)
}

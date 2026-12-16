#![cfg(test)]
//! A node whose lower bound a tablebase win raises before its first move
//! (`tablebase-bound.tsv`, README.md). The structure check cannot judge such
//! a node, since the record does not hold the probe's value; this staged
//! node holds it. Here the search on main is checked against the staged
//! values that do not depend on the technique: the probe, the moves, the
//! first search and the root's score. `observed.rs` checks the later moves.

use std::num::NonZeroU8;

use rules::Position;

use super::{
    COMMITTED, TestResult, fields, legal_move, move_text,
    observer::{self, Outcome, Reached, Record},
    staged, staged_budget,
};
use crate::{
    MoveOrderMemory, Score, TablebaseProbing, TranspositionTable, minimax_variations_with_tablebase,
};

const STAGED: &str = include_str!(
    "../../../../../verification/expectations/principal-variation-search/tablebase-bound.tsv"
);

/// What `tablebase-bound.tsv` stages.
pub(super) struct Witness {
    pub(super) root: Position,
    pub(super) root_move: &'static str,
    limit: usize,
    depth: u8,
    pub(super) node: Position,
    pub(super) bound: i32,
    /// The node's moves and their numbers of legal replies.
    pub(super) moves: Vec<(&'static str, usize)>,
    /// The bounds of the first search and of each later one, from the
    /// node's side to move, and the remaining depth below.
    pub(super) first: (i32, i32),
    pub(super) narrow: (i32, i32),
    pub(super) narrowed: usize,
    pub(super) again: usize,
    pub(super) below: usize,
    pub(super) score: i32,
}

pub(super) fn witness() -> Result<Witness, Box<dyn std::error::Error>> {
    let mut witness = Witness {
        root: Position::starting(),
        root_move: "",
        limit: 0,
        depth: 0,
        node: Position::starting(),
        bound: 0,
        moves: Vec::new(),
        first: (0, 0),
        narrow: (0, 0),
        narrowed: 0,
        again: usize::MAX,
        below: 0,
        score: 0,
    };
    let mut narrow_below = None;
    for line in staged(STAGED) {
        match line.split('\t').next().unwrap_or_default() {
            "root" => {
                let [_, fen, root_move, limit, depth] = fields(line)?;
                witness.root = Position::from_fen(fen)?;
                witness.root_move = root_move;
                witness.limit = limit.parse()?;
                witness.depth = depth.parse()?;
            }
            "probe" => {
                let [_, fen, _, _, _, bound, _] = fields(line)?;
                witness.node = Position::from_fen(fen)?;
                witness.bound = bound.parse()?;
            }
            "move" => {
                let [_, text, replies] = fields(line)?;
                witness.moves.push((text, replies.parse()?));
            }
            "search" => {
                let [_, kind, low, high, count, below] = fields(line)?;
                match kind {
                    "first" => {
                        witness.first = (low.parse()?, high.parse()?);
                        witness.below = below.parse()?;
                    }
                    "narrow" => {
                        witness.narrow = (low.parse()?, high.parse()?);
                        witness.narrowed = count.parse()?;
                        narrow_below = Some(below.parse::<usize>()?);
                    }
                    _ => witness.again = count.parse()?,
                }
            }
            "score" => {
                let [_, score] = fields(line)?;
                witness.score = score.parse()?;
            }
            _ => return Err(format!("unknown line: {line}").into()),
        }
    }
    assert_eq!(narrow_below, Some(witness.below), "depth below later moves");
    Ok(witness)
}

/// The staged `go`, observed: its root score and the record.
pub(super) fn observe_witness(
    witness: &Witness,
) -> Result<(Score, Record), Box<dyn std::error::Error>> {
    let tables = tablebase::Tablebase::open(COMMITTED)?;
    let movement = legal_move(&witness.root, witness.root_move)?;
    let mut memory = MoveOrderMemory::with_tablebase_probing(
        TablebaseProbing {
            syzygy_probe_limit: witness.limit,
            ..TablebaseProbing::default()
        },
        &[movement],
    );
    let mut table = TranspositionTable::with_entries(0);
    let (found, record) = observer::observe(&witness.root, || {
        minimax_variations_with_tablebase(
            &witness.root,
            &[],
            witness.depth,
            NonZeroU8::MIN,
            &mut memory,
            (&mut table, Some(&tables)),
            &mut super::super::node_budget::with_node_budget(observer::asking(|| false)),
        )
    });
    let (result, _) = found?;
    let result = result.ok_or("the depth did not finish")?;
    observer::check_charges(&record, result.nodes, u64::try_from(record.asks)?)?;
    let roots = record.children(None);
    let [node] = roots.as_slice() else {
        return Err("the root move was not searched once".into());
    };
    for child in record.children(Some(*node)) {
        let attempt = record.attempts.get(child).ok_or("no child search")?;
        assert_eq!(
            attempt.remaining, witness.below,
            "search {child} below the tablebase probe"
        );
    }
    Ok((result.score, record))
}

/// Each move of the node, with the bounds of each of its searches from the
/// node's side to move.
pub(super) type Searches = Vec<(String, Vec<(i32, i32)>)>;

/// The node's searches of its moves.
pub(super) fn searches_of_the_node(record: &Record) -> Result<Searches, String> {
    let roots = record.children(None);
    let [node] = roots.as_slice() else {
        return Err("the root move was not searched once".to_owned());
    };
    let attempt = record.attempts.get(*node).ok_or("no node")?;
    if attempt.reached != Reached::By(0) || attempt.outcome.is_none() {
        return Err(format!("the node's search: {attempt:?}"));
    }
    let children = record.children(Some(*node));
    record
        .moves_of(*node)
        .into_iter()
        .map(|play| {
            let text = record
                .plays
                .get(play)
                .map(|play| move_text(play.movement))
                .ok_or("no play")?;
            let bounds = children
                .iter()
                .filter_map(|&child| record.attempts.get(child))
                .filter(|child| child.reached == Reached::By(play))
                .map(|child| (-child.bounds.1, -child.bounds.0))
                .collect();
            Ok((text, bounds))
        })
        .collect()
}

/// The node's moves and their numbers of legal replies, by the rules crate.
fn moves_and_replies(witness: &Witness) -> Vec<(String, usize)> {
    let mut legal: Vec<(String, usize)> = witness
        .node
        .legal_moves()
        .into_iter()
        .map(|each| {
            let after = crate::play_legal_move(&witness.node, each);
            (move_text(each), after.legal_moves().len())
        })
        .collect();
    legal.sort();
    legal
}

#[test]
fn the_staged_tablebase_node_agrees_with_the_search_on_main() -> TestResult {
    crate::tests::with_probe_timeout(|| {
        let _budget = staged_budget("tablebase_bound")?;
        let witness = witness()?;
        let movement = legal_move(&witness.root, witness.root_move)?;
        assert_eq!(
            crate::play_legal_move(&witness.root, movement),
            witness.node
        );
        let mut moves: Vec<(String, usize)> = witness
            .moves
            .iter()
            .map(|&(text, replies)| (text.to_owned(), replies))
            .collect();
        moves.sort();
        assert_eq!(
            moves_and_replies(&witness),
            moves,
            "the node's moves and their replies"
        );
        let (score, record) = observe_witness(&witness)?;
        assert_eq!(score, Score::Centipawns(witness.score));
        check_the_node_on_main(&witness, &record)
    })
}

/// On main: the node scores the bound, one probe found its answer before
/// its first move, and every move is searched once from the raised bound,
/// the first with the staged bounds.
fn check_the_node_on_main(witness: &Witness, record: &Record) -> TestResult {
    let roots = record.children(None);
    let [node] = roots.as_slice() else {
        return Err("the root move was not searched once".into());
    };
    let attempt = record.attempts.get(*node).ok_or("no node")?;
    assert_eq!(attempt.outcome, Some(Outcome::Score(-witness.score)));
    let probed = record
        .children(Some(*node))
        .first()
        .and_then(|&child| record.attempts.get(child))
        .map(|child| child.entry.tablebase_hits - attempt.entry.tablebase_hits);
    assert_eq!(probed, Some(1));
    assert_eq!(attempt.exit.map(|exit| exit.tablebase_hits), Some(1));
    let searches = searches_of_the_node(record)?;
    assert_eq!(searches.len(), witness.moves.len());
    let (_, bounds) = searches.first().ok_or("no move searched")?;
    assert_eq!(bounds.as_slice(), [witness.first]);
    assert!(
        searches.iter().all(|(_, bounds)| {
            bounds.len() == 1 && bounds.iter().all(|&(low, _)| low == witness.bound)
        }),
        "every move is searched once from the raised bound on main: {searches:?}"
    );
    Ok(())
}

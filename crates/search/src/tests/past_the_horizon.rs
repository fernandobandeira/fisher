#![cfg(test)]
//! The reference that looks past the horizon (fisher-esh.2), its witnesses,
//! and the checks staged for fisher-esh.5. The reference is
//! `plain_minimax::past_the_horizon_*`; the rule, the expected values and
//! where they come from are in `expectations/past-the-horizon/README.md`.
//!
//! - `witness`: the reference against python-chess, against itself without
//!   remembering, and against the forms that stop at the horizon.
//! - `exchanges`: the staged exchanges, counted by hand.
//! - `mates`: the mates in two of `expectations/mate-in-two.tsv` at depth 3.
//! - `staged`: every finished depth of the exported search against the
//!   reference, on the corpus, with earlier positions and with the second
//!   occurrence.
//! - `replay`: the replay of D5 for a variation that runs past the depth.
//!
//! Every test that runs the exported search is ignored until fisher-esh.5
//! activates it: delete each `#[ignore = "fisher-esh.5 ..."]`, except that
//! `the_search_passes_the_comparison_on_the_corpus_with_cutoffs_past_the_horizon`
//! keeps an ignore that says to run it in release mode and gains a line in
//! `scripts/check-published-suite`. Nothing else changes. The tests that are
//! not ignored run each check with the reference standing in for the
//! search, once as it is, where the check passes, and once with each
//! `Breakage`, where the checks fail as the tests say.
//!
//! By D152, the reference without cutoffs judges the small corpus, and the
//! reference with cutoffs past the horizon only judges the whole corpus at
//! today's depths. The mutation job runs this crate's tests once per mutant,
//! so a test that takes more than a couple of seconds runs in release in the
//! weekly published suite instead, and `scripts/check` keeps a smaller
//! corpus for its claim.

mod exchanges;
mod mates;
mod replay;
mod staged;
mod witness;

use std::num::NonZeroU8;

use rules::{Move, Position};
use shakmaty::Chess;

use super::{
    comparison::{move_text, score_value, seen_from_root},
    draw_policy::drawn_by_rule_or_second_occurrence,
    draw_rules::drawn_by_rule,
    draws::uci_score,
    plain_minimax::{Horizon, PastTheHorizon, Rules, chess_position, past_the_horizon_answer},
    principal_variation,
};
use crate::{MoveOrderMemory, Score, SearchResult, TranspositionTable};

/// A search as the staged checks call it: the earlier positions, the root
/// and the depth.
type Search = dyn Fn(&[Position], &Position, u8) -> Option<SearchResult>;

/// One finished depth of the search that `search` exports, given the
/// earlier positions, with a table of no entries and fresh move order
/// memory.
fn exported(earlier: &[Position], position: &Position, depth: u8) -> Option<SearchResult> {
    crate::minimax_variations_until_interrupted(
        position,
        earlier,
        depth,
        NonZeroU8::MIN,
        &mut MoveOrderMemory::default(),
        &mut TranspositionTable::with_entries(0),
        || false,
    )
    .map(SearchResult::from)
}

/// The draws the reference scores 0 at every position but the root.
#[derive(Clone, Copy)]
enum Draws {
    /// D119.
    ByRule,
    /// D119 and D121.
    SecondOccurrence,
}

impl Draws {
    /// The reference's rules for a game whose root is `game[root]`.
    const fn rules(self, root: usize) -> Rules {
        match self {
            Self::ByRule => Rules::ByRule,
            Self::SecondOccurrence => Rules::SecondOccurrenceAfter(root),
        }
    }

    /// Whether the newest position of `game` scores 0.
    fn drawn(self, game: &[Chess], root: usize) -> bool {
        match self {
            Self::ByRule => drawn_by_rule(game),
            Self::SecondOccurrence => drawn_by_rule_or_second_occurrence(game, root),
        }
    }
}

/// The reference for a root given after `earlier`.
fn reference(
    draws: Draws,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PastTheHorizon {
    past_the_horizon_answer(
        draws.rules(earlier.len()),
        horizon,
        earlier,
        position,
        depth,
    )
}

/// The reference standing in for the search: its score, chosen root move,
/// principal variation and node count.
fn standing_in(
    draws: Draws,
    horizon: Horizon,
) -> impl Fn(&[Position], &Position, u8) -> Option<SearchResult> + Copy {
    move |earlier, position, depth| {
        let answer = reference(draws, horizon, earlier, position, depth);
        Some(SearchResult {
            best_move: answer.minimax.chosen_root_move(),
            score: answer.minimax.score,
            nodes: answer.minimax.nodes,
            principal_variation: answer.principal_variation().to_vec(),
        })
    }
}

/// Checks one finished depth of `search` against the reference under
/// `horizon`: the score, a chosen root move among the reference's best, no
/// chosen move at a root with no legal move, a node count of at least the
/// number of root moves, the replay of the principal variation past the
/// horizon, and the score of every prefix of it. Against the reference
/// without cutoffs, the node count is also at most the reference's count,
/// which plays every move.
fn compare(
    search: &Search,
    draws: Draws,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<(), String> {
    let case = format!(
        "{} after {} earlier positions at depth {depth}",
        position.to_fen(),
        earlier.len()
    );
    let expected = reference(draws, horizon, earlier, position, depth);
    let result =
        search(earlier, position, depth).ok_or_else(|| format!("{case}: no finished depth"))?;
    if result.score != expected.minimax.score {
        return Err(format!(
            "{case}: the search scores {}, the reference {}",
            uci_score(result.score),
            uci_score(expected.minimax.score)
        ));
    }
    check_chosen_move(&case, &result, &expected)?;
    // Every root move is played. Only the reference without cutoffs plays
    // every move below, so only its count bounds the search's from above.
    let root_moves = u64::try_from(expected.minimax.root_moves.len()).unwrap_or(u64::MAX);
    let most = if horizon == Horizon::LookPast {
        expected.minimax.nodes
    } else {
        u64::MAX
    };
    if !(root_moves..=most).contains(&result.nodes) {
        return Err(format!(
            "{case}: {} nodes is outside {root_moves} to {most}",
            result.nodes
        ));
    }
    let root = earlier.len();
    let game: Vec<Chess> = earlier.iter().map(chess_position).collect();
    principal_variation::verify_past_the_horizon_drawn_by(
        |game: &[Chess]| draws.drawn(game, root),
        |_, _| None,
        &game,
        &chess_position(position),
        depth,
        score_value(result.score),
        result.principal_variation.iter().copied().map(move_text),
    )?;
    check_each_prefix(
        draws,
        horizon,
        earlier,
        position,
        depth,
        result.score,
        &result.principal_variation,
    )
}

/// The chosen root move is one the reference scores best, or none at a root
/// with no legal move.
fn check_chosen_move(
    case: &str,
    result: &SearchResult,
    expected: &PastTheHorizon,
) -> Result<(), String> {
    let best: Vec<_> = expected
        .minimax
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == expected.minimax.score)
        .map(|&(movement, _)| movement)
        .collect();
    match result.best_move {
        None if best.is_empty() => Ok(()),
        Some(chosen) if best.contains(&chosen) => Ok(()),
        chosen => Err(format!(
            "{case}: the search chooses {}, not one of {}",
            chosen.map_or_else(|| "nothing".to_owned(), move_text),
            best.iter()
                .copied()
                .map(move_text)
                .collect::<Vec<_>>()
                .join(" ")
        )),
    }
}

/// Plays the variation one move at a time. After each move, the position
/// reached is scored as the reference scores it inside the tree: 0 at a draw,
/// and otherwise by the reference over what is left of the depth, none past
/// the horizon, given every position before it. Seen from the root, the
/// score must equal the reported one.
fn check_each_prefix(
    draws: Draws,
    horizon: Horizon,
    earlier: &[Position],
    root: &Position,
    depth: u8,
    score: Score,
    variation: &[Move],
) -> Result<(), String> {
    let root_index = earlier.len();
    let mut before = earlier.to_vec();
    let mut game: Vec<_> = earlier.iter().map(chess_position).collect();
    let mut position = *root;
    game.push(chess_position(root));
    for (ply, &movement) in (1_u8..).zip(variation) {
        let text = move_text(movement);
        if !position.legal_moves().contains(&movement) {
            return Err(format!(
                "{}: {text} is not legal after {} plies",
                root.to_fen(),
                ply - 1
            ));
        }
        before.push(position);
        position = movement.play();
        game.push(chess_position(&position));
        let reached = if draws.drawn(&game, root_index) {
            Score::Centipawns(0)
        } else {
            let remaining = depth.saturating_sub(ply);
            past_the_horizon_answer(
                draws.rules(root_index),
                horizon,
                &before,
                &position,
                remaining,
            )
            .minimax
            .score
        };
        let from_root = seen_from_root(reached, ply);
        if from_root != score {
            return Err(format!(
                "{} at depth {depth}: after {text}, {ply} plies into the variation, \
                 the reference scores {}, not {}",
                root.to_fen(),
                uci_score(from_root),
                uci_score(score)
            ));
        }
    }
    Ok(())
}

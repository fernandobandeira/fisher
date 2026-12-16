#![cfg(test)]
//! The reference that looks past the horizon (fisher-esh.2), its witnesses,
//! and the checks staged for fisher-esh.5. The reference is
//! `plain_minimax::past_the_horizon_*`; the rule, the expected values and
//! where they come from are in `verification/expectations/past-the-horizon/README.md`.
//!
//! - `witness`: the reference against python-chess, against itself without
//!   remembering, and against the forms that stop at the horizon.
//! - `exchanges`: the staged exchanges, counted by hand.
//! - `mates`: the mates in two of `verification/expectations/mate-in-two/mate-in-two.tsv` at depth 3.
//! - `staged`: every finished depth of the exported search against the
//!   reference, on the corpus, with earlier positions and with the second
//!   occurrence.
//! - `replay`: the replay of D5 for a variation that runs past the depth.
//!
//! The default tests exercise the search on the small corpus. Witness
//! tests also run deliberate faults against the independent reference.
//!
//! By D152, the reference without cutoffs judges the small corpus, and the
//! reference with cutoffs past the horizon only judges the whole corpus at
//! today's depths. The mutation job runs this crate's tests once per mutant,
//! so a test that takes more than a couple of seconds in debug is ignored:
//! `scripts/check` runs those under about a minute once in release, and the
//! weekly published suite the rest. By default a smaller corpus keeps each
//! claim.

mod cutoffs_inside;
mod exchanges;
mod mates;
mod moved;
mod node_check;
mod print;
mod replay;
pub(super) mod staged;
mod witness;

use crate::play_legal_move;

use std::num::NonZeroU8;

use rules::{Move, Position};
use shakmaty::Chess;

use super::{
    comparison::{move_text, score_value, seen_from_root},
    draw_policy::drawn_by_rule_or_second_occurrence,
    draw_rules::drawn_by_rule,
    draws::uci_score,
    observer,
    plain_minimax::{
        Horizon, PastTheHorizon, Rules, chess_position,
        drawn_by_rule_or_second_occurrence_below_the_root, past_the_horizon_answer,
    },
    principal_variation,
};
use crate::{FinishedResult, MoveOrderMemory, Score, SearchResult, TranspositionTable};

/// A search as the staged checks call it: the earlier positions, the root,
/// the depth and the number of variations requested.
type Search = dyn Fn(&[Position], &Position, u8, NonZeroU8) -> Option<FinishedResult>;
type CheckedSearch<'a> =
    dyn Fn(&[Position], &Position, u8, NonZeroU8) -> Result<Option<FinishedResult>, String> + 'a;

/// One finished depth of the search that `search` exports, given the
/// earlier positions, with a table of no entries and fresh move order
/// memory. Its variations are best first, each with its exact score.
pub(super) fn exported(
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: NonZeroU8,
) -> Option<FinishedResult> {
    crate::minimax_variations_until_interrupted(
        position,
        earlier,
        depth,
        requested,
        &mut MoveOrderMemory::default(),
        &mut TranspositionTable::with_entries(0),
        observer::asking(crate::tests::node_budget::with_node_budget(|| false)),
    )
}

/// One finished depth of `search` with one variation, as UCI asks for it by
/// default: the score, the chosen root move, the nodes and the principal
/// variation.
fn one_variation(
    search: &Search,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Option<SearchResult> {
    search(earlier, position, depth, NonZeroU8::MIN).map(SearchResult::from)
}

/// The draws the reference scores 0 at every position but the root.
#[derive(Clone, Copy)]
pub(super) enum Draws {
    /// D119.
    ByRule,
    /// D119 and D121.
    SecondOccurrence,
    /// D119 and D121 for a game that starts at a position below the root,
    /// entered at ply 1 or more: every position of it counts.
    SecondOccurrenceBelowTheRoot,
}

impl Draws {
    /// The reference's rules for a game whose root is `game[root]`.
    pub(super) const fn rules(self, root: usize) -> Rules {
        match self {
            Self::ByRule => Rules::ByRule,
            Self::SecondOccurrence => Rules::SecondOccurrenceAfter(root),
            Self::SecondOccurrenceBelowTheRoot => Rules::SecondOccurrenceBelowTheRoot,
        }
    }

    /// Whether the newest position of `game` scores 0.
    pub(super) fn drawn(self, game: &[Chess], root: usize) -> bool {
        match self {
            Self::ByRule => drawn_by_rule(game),
            Self::SecondOccurrence => drawn_by_rule_or_second_occurrence(game, root),
            Self::SecondOccurrenceBelowTheRoot => {
                drawn_by_rule_or_second_occurrence_below_the_root(game, root)
            }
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

/// The reference standing in for the search: its root moves' variations,
/// best first, the legal order kept among equals, at most `requested` of
/// them, and its node count.
fn standing_in(
    draws: Draws,
    horizon: Horizon,
) -> impl Fn(&[Position], &Position, u8, NonZeroU8) -> Option<FinishedResult> + Copy {
    move |earlier, position, depth, requested| {
        let answer = reference(draws, horizon, earlier, position, depth);
        let mut variations: Vec<(Score, Vec<Move>)> = answer
            .minimax
            .root_moves
            .iter()
            .map(|&(_, score)| score)
            .zip(answer.variations.iter().cloned())
            .collect();
        variations.sort_by_key(|&(score, _)| std::cmp::Reverse(score_value(score)));
        variations.truncate(usize::from(requested.get()));
        Some(FinishedResult {
            score: answer.minimax.score,
            nodes: answer.minimax.nodes,
            selective_depth: answer.selective_depth,
            variations,
        })
    }
}

/// Checks one finished depth of `search` against the reference under
/// `horizon`. With one variation: the score, a chosen root move among the
/// reference's best, no chosen move at a root with no legal move, a node
/// count of at least the number of root moves, the replay of the principal
/// variation past the horizon, and the score of every prefix of it. Against
/// the reference without cutoffs, every play of a real search is checked
/// by variation (D190). The reference standing in still has the upper
/// bound from D152. With a variation for every
/// root move: each root move's score is the reference's (D152), and each
/// variation replays past the horizon.
pub(super) fn compare(
    search: &Search,
    draws: Draws,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<(), String> {
    compare_with(search, draws, horizon, earlier, position, depth, false)
}

fn compare_standing_in(
    search: &Search,
    draws: Draws,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<(), String> {
    compare_with(search, draws, horizon, earlier, position, depth, true)
}

fn compare_with(
    search: &Search,
    draws: Draws,
    horizon: Horizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    reference_standing_in: bool,
) -> Result<(), String> {
    let case = format!(
        "{} after {} earlier positions at depth {depth}",
        position.to_fen(),
        earlier.len()
    );
    let expected = reference(draws, horizon, earlier, position, depth);
    let variations = if horizon == Horizon::LookPast && !reference_standing_in {
        let variations = node_check::variations(draws, earlier, position, depth);
        if u64::try_from(variations.len()) != Ok(expected.minimax.nodes) {
            return Err(format!(
                "{case}: the reference counts {} nodes, its variation walk has {}",
                expected.minimax.nodes,
                variations.len()
            ));
        }
        Some(variations)
    } else {
        None
    };
    let checked = |earlier: &[Position], position: &Position, depth, requested| match &variations {
        Some(variations) => {
            let game = node_check::Game {
                draws,
                earlier,
                root: position,
            };
            node_check::observe(search, game, depth, requested, variations)
                .map_err(|error| format!("{case}: {error}"))
        }
        None => Ok(search(earlier, position, depth, requested)),
    };
    let finished = checked(earlier, position, depth, NonZeroU8::MIN)?
        .ok_or_else(|| format!("{case}: no finished depth"))?;
    let result = SearchResult::from(finished.clone());
    if result.score != expected.minimax.score {
        return Err(format!(
            "{case}: the search scores {}, the reference {}",
            uci_score(result.score),
            uci_score(expected.minimax.score)
        ));
    }
    check_chosen_move(&case, &result, &expected)?;
    // Every root move is played. The upper count still judges the reference
    // standing in for the search.
    let root_moves = u64::try_from(expected.minimax.root_moves.len()).unwrap_or(u64::MAX);
    let most = if horizon == Horizon::LookPast && reference_standing_in {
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
    )?;
    if horizon == Horizon::LookPast {
        check_selective_depth(&finished, expected.selective_depth)
            .map_err(|error| format!("{case}: {error}"))?;
    }
    check_every_root_move(
        &checked, draws, horizon, &case, &expected, earlier, position, depth,
    )
}

/// The longest reported principal variation and the reference without
/// cutoffs bound the selective depth (D160). Equal bounds give an exact count.
fn check_selective_depth(result: &FinishedResult, most: u8) -> Result<(), String> {
    let least = result
        .variations
        .iter()
        .map(|(_, moves)| moves.len())
        .max()
        .unwrap_or(0);
    let reached = usize::from(result.selective_depth);
    if (least..=usize::from(most)).contains(&reached) {
        Ok(())
    } else {
        Err(format!(
            "selective depth {reached} is outside {least} to {most}"
        ))
    }
}

/// Asks `search` for a variation per root move, and checks that each root
/// move comes once, with the reference's score; that the variations are best
/// first and the result's score is the first variation's; and that each
/// variation replays past the horizon, with the reference's score after each
/// of its prefixes (the checks of `draws::staged` and
/// `draws::second_occurrence::staged`, with the root's earlier positions).
#[expect(
    clippy::too_many_arguments,
    reason = "the case, its reference and its history, as `compare` holds them"
)]
fn check_every_root_move(
    search: &CheckedSearch<'_>,
    draws: Draws,
    horizon: Horizon,
    case: &str,
    expected: &PastTheHorizon,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<(), String> {
    let count = expected.minimax.root_moves.len();
    let Some(requested) = NonZeroU8::new(u8::try_from(count).unwrap_or(u8::MAX)) else {
        return Ok(());
    };
    let all = search(earlier, position, depth, requested)?
        .ok_or_else(|| format!("{case}: no finished depth with {count} variations"))?;
    if all.variations.len() != count {
        return Err(format!(
            "{case}: {} variations, not one for each of the {count} root moves",
            all.variations.len()
        ));
    }
    let root = earlier.len();
    let game: Vec<Chess> = earlier.iter().map(chess_position).collect();
    let mut seen = Vec::with_capacity(count);
    for (score, moves) in &all.variations {
        let root_move = moves
            .first()
            .copied()
            .ok_or_else(|| format!("{case}: an empty variation"))?;
        if seen.contains(&root_move) {
            return Err(format!(
                "{case}: {} has two variations",
                move_text(root_move)
            ));
        }
        seen.push(root_move);
        let reference_score = expected
            .minimax
            .root_moves
            .iter()
            .find(|&&(movement, _)| movement == root_move)
            .map(|&(_, score)| score)
            .ok_or_else(|| format!("{case}: {} is no root move", move_text(root_move)))?;
        if *score != reference_score {
            return Err(format!(
                "{case}: the search scores {} {}, the reference {}",
                move_text(root_move),
                uci_score(*score),
                uci_score(reference_score)
            ));
        }
        principal_variation::verify_past_the_horizon_drawn_by(
            |game: &[Chess]| draws.drawn(game, root),
            |_, _| None,
            &game,
            &chess_position(position),
            depth,
            score_value(*score),
            moves.iter().copied().map(move_text),
        )?;
        check_each_prefix(draws, horizon, earlier, position, depth, *score, moves)?;
    }
    check_best_first(case, &all)
}

/// The variations are best first, ties in any order, and the result's score
/// is the first variation's. Matching each variation to its root move does
/// not see the order.
fn check_best_first(case: &str, result: &FinishedResult) -> Result<(), String> {
    let first_move = |moves: &[Move]| moves.first().copied().map(move_text).unwrap_or_default();
    for pair in result.variations.windows(2) {
        if let [(above, above_moves), (below, below_moves)] = pair
            && score_value(*above) < score_value(*below)
        {
            return Err(format!(
                "{case}: {} at {} comes before {} at {}",
                first_move(above_moves),
                uci_score(*above),
                first_move(below_moves),
                uci_score(*below)
            ));
        }
    }
    match result.variations.first() {
        Some(&(first, _)) if first != result.score => Err(format!(
            "{case}: the score is {}, but the first variation scores {}",
            uci_score(result.score),
            uci_score(first)
        )),
        _ => Ok(()),
    }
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
pub(super) fn check_each_prefix(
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
        position = play_legal_move(&position, movement);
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

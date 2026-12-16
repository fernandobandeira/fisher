#![cfg(test)]
//! The policy of fisher-r6y D121, the second occurrence after the root,
//! decided by shakmaty with the sameness of `draw_rules`. It uses no part of
//! fisher. The unit tests and the integration replay in `tests/search.rs`
//! share this policy.

use shakmaty::Chess;

use super::draw_rules::{drawn_by_rule, sameness};

/// The newest position of `game` occurred before at a position after the
/// root, `game[root]`: an occurrence at the root or before it does not
/// count (Stockfish's `Position::is_repetition`).
/// Both suites run `checks_the_staged_second_occurrence` on the replays and
/// verdicts in `verification/fixtures/second-occurrence-fortress.tsv` (D161).
pub(super) fn second_occurrence_after_root(game: &[Chess], root: usize) -> bool {
    occurred_at_or_after(game, root.saturating_add(1))
}

/// The newest position of `game` occurred before, at `game[first]` or later.
pub(super) fn occurred_at_or_after(game: &[Chess], first: usize) -> bool {
    game.split_last().is_some_and(|(newest, before)| {
        let newest = sameness(newest);
        before
            .iter()
            .skip(first)
            .any(|earlier| sameness(earlier) == newest)
    })
}

/// D119 and D121 at a position other than the root: whether the newest
/// position of `game` scores 0, where `game[root]` is the root.
pub(super) fn drawn_by_rule_or_second_occurrence(game: &[Chess], root: usize) -> bool {
    drawn_by_rule(game) || second_occurrence_after_root(game, root)
}

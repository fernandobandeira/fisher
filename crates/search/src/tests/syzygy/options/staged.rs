#![cfg(test)]
//! Staged on 2026-12-03 for fisher-a2q.11 (fisher-r6y D154, D157, D159),
//! after the second review of #239. Not compiled until the implementation
//! declares it: `#[path = "staged.rs"] mod staged;` in `ranks.rs`, with
//! `ranks::search_under` written as its comment says. The search's root
//! ranking must then give every rank and D154 score of
//! `verification/expectations/syzygy/options/root-moves.tsv` in all four cases: with the
//! `KRBvKR` pair and with its WDL file alone, each with `Syzygy50MoveRule` on
//! and off. A check of the score alone passes a ranking that gives a
//! rule-off win the full win rank;
//! `a_ranking_that_gives_a_rule_off_win_the_full_win_rank_fails` shows this
//! check failing on it.

use std::error::Error;

use super::{CASES, check_ranks, search_under};

#[test]
fn the_search_gives_every_staged_rank_in_the_four_cases() -> Result<(), Box<dyn Error>> {
    for case in CASES {
        // cursed-root and cursed-root@99, 27 root moves each, and blessed-root, 16.
        assert_eq!(check_ranks(case, &search_under)?, 70, "{case:?}");
    }
    Ok(())
}

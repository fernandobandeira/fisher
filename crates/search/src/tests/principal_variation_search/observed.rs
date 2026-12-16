#![cfg(test)]
//! Staged by fisher-2a6.1 on 2026-12-13, by an author who implements neither
//! principal variation search nor aspiration windows, for fisher-2a6.2 to
//! copy unchanged to
//! `crates/search/src/tests/principal_variation_search/observed.rs` and
//! declare with `mod observed;` in `principal_variation_search.rs`
//! (`verification/expectations/principal-variation-search/README.md`, "Activation").
//!
//! Every check here reads the observer's record (`crates/search/src/tests/observer.rs`),
//! which main keeps under `cfg(test)`. Each needs a search that asks about
//! a later move with bounds one point apart, so each fails on main, and the
//! file stays out of the build until the candidate activates it. The checks
//! that hold on main as well run there already (`charges.rs`).

use std::collections::BTreeSet;

use rules::{Move, Position};

use super::{
    NodeSearch, Observed, StagedNode, TestResult,
    charges::{STARTS, check_node_search, observed_depths},
    check_entries_below, check_searches, check_variation, measured_budget, move_text, observe_node,
    observer::{self, Reached, Record},
    plays::{check_each_search, check_plays, played_of, plays_of, staged_plays},
    shallow::{Searched, narrowed},
    shallow_roots, staged_budget, staged_nodes,
    structure::{Coverage, check_structure},
    tablebase_bound::{observe_witness, searches_of_the_node, witness},
    tables_for,
    variation::seeded,
};
use crate::{History, KillerMoves, SearchProgress, TranspositionTable, search_root_moves};

/// The searches of the node's moves, in order, as the record holds them:
/// the children of attempt 0, each named by the move that leads to it.
fn searches_of_its_moves(record: &Record) -> Result<Vec<Observed>, String> {
    record
        .children(Some(0))
        .into_iter()
        .map(|child| {
            let attempt = record.attempts.get(child).ok_or("no attempt")?;
            let Reached::By(play) = attempt.reached else {
                return Err(format!("attempt {child} searched {:?}", attempt.reached));
            };
            let play = record.plays.get(play).ok_or("no play")?;
            Ok(Observed {
                text: move_text(play.movement),
                window: attempt.bounds,
                remaining: attempt.remaining,
                nodes: attempt.entry.nodes,
            })
        })
        .collect()
}

#[test]
fn each_staged_node_searches_its_moves_as_the_rule_says() -> TestResult {
    let _budget = measured_budget(1_485, 420);
    for node in staged_nodes()? {
        for (table, mut memory) in tables_for(&node)? {
            let (found, record) = observe_node(
                &mut memory,
                &node.position,
                (node.remaining, node.window),
                u64::MAX,
            );
            check_searches(&node, &searches_of_its_moves(&record)?)
                .map_err(|error| format!("{table}: {error}"))?;
            check_node_search(&node, &found, &record)
                .map_err(|error| format!("{} with {table}: {error}", node.name))?;
            assert_eq!(found.asked, found.nodes, "{} with {table}", node.name);
        }
    }
    Ok(())
}

/// The first move played inside each second search that plays one, where
/// the next search of a move or the end of the node's search comes later.
fn inside_second_searches(found: &NodeSearch, observed: &[Observed]) -> Vec<u64> {
    let mut refusals = Vec::new();
    for (place, seen) in observed.iter().enumerate() {
        let again = place
            .checked_sub(1)
            .and_then(|before| observed.get(before))
            .is_some_and(|before| before.text == seen.text);
        let next = observed
            .get(place + 1)
            .map_or(found.nodes + 1, |next| next.nodes);
        if again && next > seen.nodes + 1 {
            refusals.push(seen.nodes + 1);
        }
    }
    refusals
}

/// The search of `node` stopped at the `refuse_at` ask, which falls inside
/// the second search of a move: no score, the refused number of asks, the
/// node's entry as it was, the charges, every finished search of a move
/// true of its exact score, and every entry the table can use for a
/// position below the node true of its exact score, whichever search left
/// it (the second search's own interrupted position included).
fn check_refused_again(node: &StagedNode, refuse_at: u64) -> Result<(), String> {
    let (_, mut memory) = tables_for(node)?.pop().ok_or("no table")?;
    let hash = node.position.position_hash();
    let before = memory.table_entry(hash).map(|entry| entry.remaining_depth);
    let (found, record) = observe_node(
        &mut memory,
        &node.position,
        (node.remaining, node.window),
        refuse_at,
    );
    let after = memory.table_entry(hash).map(|entry| entry.remaining_depth);
    if found.score.is_some() || found.asked != refuse_at || after != before {
        return Err(format!(
            "refused at {refuse_at}: score {:?}, asked {}, entry at remaining depth {after:?}, \
             before {before:?}",
            found.score, found.asked
        ));
    }
    check_node_search(node, &found, &record)?;
    let inside = record.children(Some(0)).into_iter().rev().find(|&child| {
        record
            .attempts
            .get(child)
            .is_some_and(|attempt| attempt.outcome == Some(observer::Outcome::Interrupted))
    });
    let second = inside.and_then(|child| {
        let reached = record.attempts.get(child)?.reached;
        let earlier = record
            .children(Some(0))
            .into_iter()
            .filter(|&other| other < child)
            .filter(|&other| {
                record
                    .attempts
                    .get(other)
                    .is_some_and(|attempt| attempt.reached == reached)
            })
            .count();
        Some(earlier == 1)
    });
    if second != Some(true) {
        return Err(format!(
            "refused at {refuse_at}: not inside a second search"
        ));
    }
    check_entries_below(node, &memory).map_err(|error| format!("refused at {refuse_at}: {error}"))
}

#[test]
fn an_interrupt_inside_a_second_search_leaves_no_score_and_every_entry_true() -> TestResult {
    // Every staged node is searched once, then again for each refusal: not
    // the sweep of three nodes `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node`
    // measures (budgets.tsv).
    let _budget = staged_budget("interrupt_inside_a_second_search")?;
    let mut refused = 0;
    for node in staged_nodes()? {
        let (_, mut memory) = tables_for(&node)?.pop().ok_or("no table")?;
        let (found, record) = observe_node(
            &mut memory,
            &node.position,
            (node.remaining, node.window),
            u64::MAX,
        );
        for refuse_at in inside_second_searches(&found, &searches_of_its_moves(&record)?) {
            check_refused_again(&node, refuse_at)
                .map_err(|error| format!("{}: {error}", node.name))?;
            refused += 1;
        }
    }
    assert!(refused >= 3, "{refused} interrupts inside a second search");
    Ok(())
}

#[test]
fn each_staged_node_plays_what_the_rule_says_in_each_search() -> TestResult {
    let _budget = staged_budget("plays_as_the_rule_says")?;
    let (plays, _) = staged_plays()?;
    for node in staged_nodes()? {
        let ours = plays_of(&plays, &node);
        for (table, mut memory) in tables_for(&node)? {
            let (_, record) = observe_node(
                &mut memory,
                &node.position,
                (node.remaining, node.window),
                u64::MAX,
            );
            check_plays(&node, &ours, &played_of(&record), None)
                .map_err(|error| format!("{table}: {error}"))?;
            check_each_search(&node, &ours, &record, None)
                .map_err(|error| format!("{table}: {error}"))?;
        }
    }
    Ok(())
}

#[test]
fn the_second_search_of_a_move_the_table_answers_first_supplies_its_variation() -> TestResult {
    let _budget = staged_budget("seeded_variation")?;
    let (plays, _) = staged_plays()?;
    let (node, seed, mut memory) = seeded()?;
    let (found, record) = observe_node(
        &mut memory,
        &node.position,
        (node.remaining, node.window),
        u64::MAX,
    );
    let searches = searches_of_its_moves(&record)?;
    check_searches(&node, &searches)?;
    let its: Vec<&Observed> = searches
        .iter()
        .filter(|seen| seen.text == seed.text)
        .collect();
    let [first, second] = its.as_slice() else {
        return Err(format!("{} searched {} times", seed.text, its.len()).into());
    };
    // Nothing was counted between the start of the first search and the
    // start of the second; `check_each_search` adds that nothing was played
    // or asked inside the first.
    assert_eq!(
        first.nodes, second.nodes,
        "the first search of {} counted",
        seed.text
    );
    check_node_search(&node, &found, &record)?;
    let ours = plays_of(&plays, &node);
    check_each_search(&node, &ours, &record, Some(seed.text))?;
    check_plays(&node, &ours, &played_of(&record), Some(seed.text))?;
    assert_eq!(found.score, Some(node.score));
    check_variation(&node, &found.variation)?;
    Ok(())
}

/// Every search below the root of `root` at `depth`, searched as one depth
/// of `go` is, with no table and nothing remembered, as `shallow.rs` reads
/// them.
fn searched_at(root: &Position, eligible: &[Move], depth: u8) -> Result<Vec<Searched>, String> {
    let mut killers = vec![KillerMoves::default(); usize::from(depth)];
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(0);
    let mut progress = SearchProgress::new(&[], root, &mut killers, &mut history, &mut table);
    let (found, record) = observer::observe(root, || {
        search_root_moves(
            root,
            eligible,
            depth,
            1,
            &[],
            &mut progress,
            &mut crate::tests::before_test_node(observer::asking(|| false)),
        )
    });
    found.map_err(|error| format!("{}: {error:?}", root.to_fen()))?;
    Ok(record
        .attempts
        .iter()
        .map(|attempt| {
            let hash = match attempt.reached {
                Reached::By(play) => record.plays.get(play).map_or(0, |play| play.hash),
                Reached::Root | Reached::Elsewhere => 0,
            };
            (
                attempt.ply,
                hash,
                attempt.bounds,
                attempt.remaining,
                attempt.entry.nodes,
            )
        })
        .collect())
}

#[test]
fn bounds_one_point_apart_from_root_depth_three() -> TestResult {
    let _budget = staged_budget("depth_three")?;
    let mut narrow = 0;
    for (root, eligible) in shallow_roots()? {
        narrow += narrowed(&searched_at(&root, &eligible, 3)?);
    }
    assert!(narrow > 0, "no bounds one point apart at depth 3");
    Ok(())
}

/// The structure check's coverage over `records`.
fn coverage_of(records: &[&Record]) -> Result<Coverage, String> {
    let mut all = Coverage::default();
    for record in records {
        let coverage = check_structure(record)?;
        all.later += coverage.later;
        all.narrowed_at.extend(coverage.narrowed_at);
        all.narrowed_last += coverage.narrowed_last;
        all.again += coverage.again;
        all.settled += coverage.settled;
        all.one_point_left += coverage.one_point_left;
        all.probed += coverage.probed;
    }
    Ok(all)
}

/// Every root of `shallow_roots` searched to depths 1 to 4 from each
/// start, each record checked by the structure check, by depth.
fn records_by_depth() -> Result<Vec<Vec<Record>>, Box<dyn std::error::Error>> {
    let mut by_depth: Vec<Vec<Record>> = vec![Vec::new(); 4];
    for (root, eligible) in shallow_roots()? {
        for start in STARTS {
            let records = observed_depths(&root, &eligible, 4, start)
                .map_err(|error| format!("{} from {start:?}: {error}", root.to_fen()))?;
            for (depth, (record, kept)) in (1..).zip(records.into_iter().zip(&mut by_depth)) {
                check_structure(&record).map_err(|error| {
                    format!("{} at depth {depth} from {start:?}: {error}", root.to_fen())
                })?;
                kept.push(record);
            }
        }
    }
    Ok(by_depth)
}

/// At depth 3 and 4, bounds one point apart at every ply from 1 to one
/// above the horizon, at a node with one ply left, a second search and a
/// narrow search that needed none; at depths 1 and 2, none of them.
fn check_coverage(depth: u8, records: &[Record]) -> Result<(), String> {
    let coverage = coverage_of(&records.iter().collect::<Vec<_>>())?;
    let expected: BTreeSet<u8> = (1..depth).filter(|_| depth >= 3).collect();
    let reached = if depth >= 3 {
        coverage.narrowed_last > 0 && coverage.again > 0 && coverage.settled > 0
    } else {
        coverage.again == 0
    };
    if coverage.narrowed_at != expected || coverage.probed != 0 || !reached {
        return Err(format!("depth {depth}: {coverage:?}"));
    }
    Ok(())
}

#[test]
fn every_node_below_the_root_follows_the_rule_at_depths_three_and_four() -> TestResult {
    let _budget = staged_budget("depths_three_and_four")?;
    for (depth, records) in (1..).zip(records_by_depth()?) {
        check_coverage(depth, &records)?;
    }
    Ok(())
}

#[test]
fn a_node_raised_by_a_tablebase_asks_from_its_raised_bound() -> TestResult {
    crate::tests::with_probe_timeout(|| {
        let _budget = staged_budget("tablebase_bound")?;
        let witness = witness()?;
        let (score, record) = observe_witness(&witness)?;
        assert_eq!(score, crate::Score::Centipawns(witness.score));
        let searches = searches_of_the_node(&record)?;
        let (first, later) = searches.split_first().ok_or("no move searched")?;
        assert_eq!(first.1, [witness.first], "the first move, {}", first.0);
        for (text, bounds) in later {
            assert_eq!(bounds.as_slice(), [witness.narrow], "{text}");
        }
        assert_eq!(later.len(), witness.narrowed);
        assert_eq!(witness.again, 0);
        Ok(())
    })
}

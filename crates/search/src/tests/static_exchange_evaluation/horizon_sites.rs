#![cfg(test)]
use std::{collections::BTreeMap, num::NonZeroU8};

use shakmaty::{Position as _, uci::UciMove};

use super::{FULL_BOUNDS, Site, TestResult, moves_at_site, play_here, tsv_fields};
use crate::{
    MoveOrderMemory, TablebaseProbing, TranspositionTable, minimax_variations_with_tablebase,
    tests::{
        comparison::move_text,
        draws::{game_after, uci_score},
        horizon_eligibility::{eligible_outside_check, exchange},
        observer::{self, Record},
        plain_minimax::chess_position,
    },
};

macro_rules! expectation {
    ($path:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/",
            $path
        ))
    };
}

const SITES: &str = expectation!("losing-captures/sites.tsv");
const KEPT: &str = expectation!("losing-captures/kept.tsv");
const OMITTED: &str = expectation!("losing-captures/left-out.tsv");
const RETAINED_ORDER: &str = include_str!(
    "../../../../../verification/expectations/past-the-horizon/iteration-17/active/retained-order.tsv"
);

struct Witness<'a> {
    site: Site<'a>,
    restricted: &'a str,
    phase: &'a str,
    reached_fen: &'a str,
    kept: usize,
    omitted: usize,
    staged_order: &'a str,
}

fn witnesses() -> TestResult<Vec<Witness<'static>>> {
    tsv_fields(SITES)
        .map(|fields| {
            let [
                name,
                fen,
                restricted,
                depth,
                path,
                phase,
                reached_fen,
                score,
                _,
                kept,
                omitted,
                staged_order,
            ] = fields?;
            Ok(Witness {
                site: Site {
                    name,
                    fen,
                    depth: depth.parse()?,
                    path,
                    score,
                },
                restricted,
                phase,
                reached_fen,
                kept: kept.parse()?,
                omitted: omitted.parse()?,
                staged_order,
            })
        })
        .collect()
}

fn observe(witness: &Witness<'_>) -> TestResult<(String, Vec<String>)> {
    let site = witness.site;
    let root = site.root()?;
    let restricted: Vec<_> = root
        .legal_moves()
        .into_iter()
        .filter(|&movement| move_text(movement) == witness.restricted)
        .collect();
    assert_eq!(restricted.len(), usize::from(witness.restricted != "-"));
    let mut memory =
        MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &restricted);
    let mut table = TranspositionTable::with_entries(0);
    let (finished, record) = observer::observe(&root, || {
        minimax_variations_with_tablebase(
            &root,
            &[],
            site.depth,
            NonZeroU8::MIN,
            &mut memory,
            (&mut table, None),
            &mut observer::asking(|| false),
        )
    });
    let (finished, hits) = finished?;
    assert_eq!(hits, 0);
    let finished = finished.ok_or("uninterrupted search did not finish")?;
    observer::check_charges(&record, finished.nodes, finished.nodes)?;
    let plays = if site.name == "two-plies-past-the-horizon" {
        below_forced_evasion(site, &record)?
    } else {
        moves_at_site(site, &record)?
            .into_iter()
            .map(move_text)
            .collect()
    };
    Ok((uci_score(finished.score), plays))
}

fn below_forced_evasion(site: Site<'_>, record: &Record) -> TestResult<Vec<String>> {
    let (root_move, evasion) = site.path.split_once(' ').ok_or("missing evasion path")?;
    let (_, in_check) = game_after(site.fen, root_move)?;
    assert!(in_check.is_in_check());
    assert!(
        in_check
            .legal_moves()
            .into_iter()
            .map(move_text)
            .eq([evasion])
    );
    assert!(
        moves_at_site(
            Site {
                path: root_move,
                ..site
            },
            record
        )?
        .into_iter()
        .map(move_text)
        .eq([evasion])
    );

    // The recorded parent attempt is full at remaining zero. In check no
    // standing pat raises alpha. Its sole first evasion passes (-beta, -alpha),
    // also full, to recursive quiescence, which has no separate attempt hook.
    let reached = play_here(record, site.path)?;
    assert!(
        !record
            .attempts
            .iter()
            .any(|attempt| attempt.reached == reached)
    );
    assert_eq!(FULL_BOUNDS, (-FULL_BOUNDS.1, -FULL_BOUNDS.0));
    Ok(record
        .plays
        .iter()
        .filter(|play| play.from == reached)
        .map(|play| move_text(play.movement))
        .collect())
}

#[test]
fn the_horizon_keeps_exactly_the_staged_plays_in_retained_order() -> TestResult {
    let sites = witnesses()?;
    let ordered = tsv_fields(RETAINED_ORDER)
        .map(|fields| fields.map(|[name, order]| (name, order)))
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    let kept = tsv_fields::<10>(KEPT).collect::<TestResult<Vec<_>>>()?;
    let omitted = tsv_fields::<9>(OMITTED).collect::<TestResult<Vec<_>>>()?;
    assert_eq!(
        (sites.len(), ordered.len(), kept.len(), omitted.len()),
        (22, 22, 129, 15)
    );

    for witness in &sites {
        let site = witness.site;
        let eligible: Vec<_> = kept
            .iter()
            .filter(|fields| fields[0] == site.name)
            .collect();
        let excluded: Vec<_> = omitted
            .iter()
            .filter(|fields| fields[0] == site.name)
            .collect();
        assert_eq!(
            (eligible.len(), excluded.len()),
            (witness.kept, witness.omitted),
            "{}",
            site.name
        );
        check_membership(witness, &eligible, &excluded)?;
        let previous = ordered.get(site.name).ok_or("missing retained trace")?;
        let expected = retained_order(witness, previous, &eligible, &excluded);
        let (score, played) = observe(witness)?;
        assert_eq!(played, expected, "{} at {}", site.name, site.path);
        assert_eq!(score, site.score, "{}", site.name);
    }
    Ok(())
}

fn retained_order<'a>(
    witness: &Witness<'_>,
    previous: &'a str,
    kept: &[&[&str; 10]],
    excluded: &[&[&str; 9]],
) -> Vec<&'a str> {
    let expected: Vec<_> = previous
        .split_whitespace()
        .filter(|movement| !excluded.iter().any(|fields| fields[6] == *movement))
        .collect();
    assert_eq!(expected.len(), witness.kept, "{}", witness.site.name);
    assert!(
        kept.iter().all(|fields| expected.contains(&fields[6])),
        "{}",
        witness.site.name
    );
    if witness.staged_order != "-" {
        assert!(
            expected
                .iter()
                .copied()
                .eq(witness.staged_order.split_whitespace())
        );
    }
    expected
}

fn check_membership(
    witness: &Witness<'_>,
    eligible: &[&[&str; 10]],
    excluded: &[&[&str; 9]],
) -> TestResult {
    let site = witness.site;
    let (earlier, reached) = game_after(site.fen, site.path)?;
    assert_eq!(reached.to_fen(), witness.reached_fen, "{}", site.name);
    let position = chess_position(&reached);
    let unfiltered = earlier.len() < usize::from(site.depth) || position.is_check();
    check_kept(witness, eligible, &position, unfiltered)?;
    check_excluded(witness, excluded, &position, unfiltered)?;
    if site.name == "only-losing-captures" {
        assert!(!position.is_check());
        assert_eq!(position.legal_moves().len(), excluded.len());
        assert_eq!(crate::evaluate(&reached), -1012);
    }
    if witness.phase.starts_with("quiescence") {
        assert_eq!(position.is_check(), witness.phase == "quiescence-in-check");
    }
    Ok(())
}

fn check_kept(
    witness: &Witness<'_>,
    entries: &[&[&str; 10]],
    position: &shakmaty::Chess,
    unfiltered: bool,
) -> TestResult {
    for fields @ [_, _, _, _, _, _, movement, class, value, _] in entries {
        check_metadata(witness, fields.as_slice());
        let (legal, found) = capture_value(position, movement)?;
        assert_eq!(found.map_or("-", super::capture_class), *class);
        assert_eq!(found, (*value != "-").then(|| value.parse()).transpose()?);
        assert!(
            unfiltered || eligible_outside_check(position, legal),
            "{} {movement}",
            witness.site.name
        );
    }
    Ok(())
}

fn check_excluded(
    witness: &Witness<'_>,
    entries: &[&[&str; 9]],
    position: &shakmaty::Chess,
    unfiltered: bool,
) -> TestResult {
    for fields @ [_, _, _, _, _, _, movement, value, _] in entries {
        check_metadata(witness, fields.as_slice());
        let (legal, found) = capture_value(position, movement)?;
        assert_eq!(found, Some(value.parse()?));
        assert!(
            !unfiltered && !eligible_outside_check(position, legal),
            "{} {movement}",
            witness.site.name
        );
    }
    Ok(())
}

fn check_metadata(witness: &Witness<'_>, fields: &[&str]) {
    let site = witness.site;
    let depth = site.depth.to_string();
    assert_eq!(
        fields.get(..6),
        Some(
            &[
                site.name,
                site.fen,
                witness.restricted,
                &depth,
                site.path,
                site.score
            ][..]
        )
    );
}

fn capture_value(
    position: &shakmaty::Chess,
    text: &str,
) -> TestResult<(shakmaty::Move, Option<i32>)> {
    let movement = text.parse::<UciMove>()?.to_move(position)?;
    Ok((
        movement,
        movement.is_capture().then(|| exchange(position, movement)),
    ))
}

#[test]
fn the_only_legal_move_can_lose_without_stalemate() -> TestResult {
    // Independently derived and confirmed on fisher-d4k.1.4.
    let witness = Witness {
        site: Site {
            name: "only-a8b7",
            fen: "B1k5/1p6/8/8/8/8/3q4/K7 b - - 0 1",
            depth: 1,
            path: "d2c2",
            score: "cp 813",
        },
        restricted: "d2c2",
        phase: "quiescence",
        reached_fen: "B1k5/1p6/8/8/8/8/2q5/K7 w - - 1 2",
        kept: 0,
        omitted: 1,
        staged_order: "-",
    };
    let (_, reached) = game_after(witness.site.fen, witness.site.path)?;
    assert_eq!(reached.to_fen(), witness.reached_fen);
    let position = chess_position(&reached);
    let legal = position.legal_moves();
    let [capture] = legal.as_slice() else {
        return Err("expected one legal move".into());
    };
    assert_eq!(UciMove::from_standard(*capture).to_string(), "a8b7");
    assert!(!position.is_check());
    assert_eq!(exchange(&position, *capture), -200);
    assert_eq!(crate::evaluate(&reached), -813);
    let (score, played) = observe(&witness)?;
    assert!(played.is_empty(), "{played:?}");
    assert_eq!(score, witness.site.score);
    Ok(())
}

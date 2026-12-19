use std::num::NonZeroU8;

use super::{FULL_BOUNDS, Site, TestResult, moves_at_site, play_here, tsv_fields};
use crate::{
    MoveOrderMemory, TablebaseProbing, TranspositionTable, minimax_variations_with_tablebase,
    tests::{
        comparison::move_text,
        draws::{game_after, uci_score},
        observer::{self, Record},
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

struct Witness<'a> {
    site: Site<'a>,
    restricted: &'a str,
}

fn witnesses() -> TestResult<Vec<Witness<'static>>> {
    tsv_fields(SITES)
        .map(|fields| {
            let [name, fen, restricted, depth, path, _, _, score, _, _, _, _] = fields?;
            Ok(Witness {
                site: Site {
                    name,
                    fen,
                    depth: depth.parse()?,
                    path,
                    score,
                },
                restricted,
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
fn record_retained_order() -> TestResult {
    for site in witnesses()? {
        let (score, plays) = observe(&site)?;
        println!("ORDER\t{}\t{score}\t{}", site.site.name, plays.join(" "));
    }
    Ok(())
}

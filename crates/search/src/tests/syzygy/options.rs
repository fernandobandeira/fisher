#![cfg(test)]
//! The reference under the options of fisher-r6y D155 (fisher-a2q.10 to
//! fisher-a2q.12), staged on 2026-12-03 by an author who implements none of
//! them: plain minimax with the draws and the tables, probing through
//! shakmaty-syzygy under `table_rules::Settings` (D159), gives every root
//! score that `expectations/syzygy/options/` staged from python-chess's
//! reference, stopping at the horizon and looking past it. Each rule of D159
//! is seen to fail the check once, broken.
//!
//! The exported search is checked against all staged scores, and against the
//! robust scores with a transposition table that remembers previous depths.

use std::error::Error;

use rules::{Move, Position};
use shakmaty::{Chess, Position as _};
use shakmaty_syzygy::Wdl;
use tablebase::Tablebase;

use super::{
    COMMITTED, Probe, Score, Tables, d128, data_lines, move_text, probe_score, search_all,
    uci_score,
};
use crate::{
    MoveOrderMemory, TablebaseProbing, TranspositionTable,
    tests::{
        plain_minimax::{
            Horizon, Rules, TableSearch, past_the_horizon_answer, scored_variations_with_tables,
        },
        table_rules::{Settings, TableRule, WITH_CURSED_WIN, tables_with},
    },
};

mod ranks;

type TestResult = Result<(), Box<dyn Error>>;

const ROOT_SCORES: &str =
    include_str!("../../../../../expectations/syzygy/options/root-scores.tsv");
const PAST_ROOT_SCORES: &str =
    include_str!("../../../../../expectations/syzygy/options/past-the-horizon/root-scores.tsv");
/// The root moves each file holds: `options.py sessions` writes 655.
const STAGED_ROWS: usize = 655;
/// The rows at depths 1 and 2.
const STAGED_ROWS_TO_DEPTH_TWO: usize = 434;

/// One finished depth of a session in `root-scores.tsv`.
struct StagedDepth<'a> {
    session: &'a str,
    fen: &'a str,
    directories: &'static [&'static str],
    settings: Settings,
    depth: u8,
    /// Root move, UCI score, principal variation or `{pv}`, and whether its score is robust.
    root_moves: Vec<(&'a str, &'a str, &'a str, bool)>,
}

fn staged_depths(text: &'static str) -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    let mut depths: Vec<StagedDepth<'static>> = Vec::new();
    for fields in data_lines(text) {
        let [
            session,
            fen,
            path,
            options,
            depth,
            root_move,
            score,
            variation,
            robust,
        ] = fields[..]
        else {
            return Err(format!("root-scores.tsv: expected 9 fields in {fields:?}").into());
        };
        let depth = depth.parse()?;
        let same = depths
            .last()
            .is_some_and(|last| last.session == session && last.depth == depth);
        if !same {
            depths.push(StagedDepth {
                session,
                fen,
                directories: directories(path)?,
                settings: settings(options)?,
                depth,
                root_moves: Vec::new(),
            });
        }
        if let Some(last) = depths.last_mut() {
            last.root_moves
                .push((root_move, score, variation, robust == "yes"));
        }
    }
    Ok(depths)
}

fn directories(path: &str) -> Result<&'static [&'static str], Box<dyn Error>> {
    match path {
        "test-data/syzygy" => Ok(COMMITTED),
        "test-data/syzygy:test-data/syzygy/cursed-win" => Ok(WITH_CURSED_WIN),
        _ => Err(format!("unknown SyzygyPath {path}").into()),
    }
}

/// `defaults`, or the options other than the defaults as `Name=value`.
fn settings(options: &str) -> Result<Settings, Box<dyn Error>> {
    let mut settings = Settings::DEFAULT;
    if options == "defaults" {
        return Ok(settings);
    }
    for option in options.split(' ') {
        match option.split_once('=') {
            Some(("SyzygyProbeDepth", value)) => settings.probe_depth = value.parse()?,
            Some(("Syzygy50MoveRule", value)) => settings.rule50 = value.parse()?,
            Some(("SyzygyProbeLimit", value)) => settings.limit = value.parse()?,
            _ => return Err(format!("unknown option {option}").into()),
        }
    }
    Ok(settings)
}

/// Every root move's score and variation at one staged depth.
type Reference<'r> = dyn Fn(&StagedDepth<'_>, &Position) -> Vec<(Score, Vec<Move>)> + 'r;

/// Checks a reference against every root move of `text`. Returns the number
/// of root moves checked, or the first disagreement.
fn check(text: &'static str, reference: &Reference<'_>) -> Result<usize, Box<dyn Error>> {
    check_to(text, reference, u8::MAX)
}

/// `check` on the finished depths up to `deepest`.
fn check_to(
    text: &'static str,
    reference: &Reference<'_>,
    deepest: u8,
) -> Result<usize, Box<dyn Error>> {
    let mut checked = 0;
    for staged in staged_depths(text)?
        .into_iter()
        .filter(|staged| staged.depth <= deepest)
    {
        let root = Position::from_fen(staged.fen)?;
        let variations = reference(&staged, &root);
        let case = format!("{} at depth {}", staged.session, staged.depth);
        if variations.len() != staged.root_moves.len() {
            return Err(format!(
                "{case}: {} root moves, not {}",
                variations.len(),
                staged.root_moves.len()
            )
            .into());
        }
        for &(root_move, score, variation, _) in &staged.root_moves {
            let (actual_score, moves) = variations
                .iter()
                .find(|(_, moves)| {
                    moves.first().map(|&first| move_text(first)).as_deref() == Some(root_move)
                })
                .ok_or_else(|| format!("{case}: no variation starts with {root_move}"))?;
            let actual_score = uci_score(*actual_score);
            if actual_score != score {
                return Err(
                    format!("{case}: {root_move} scores {actual_score}, not {score}").into(),
                );
            }
            let actual: Vec<_> = moves.iter().copied().map(move_text).collect();
            if variation != "{pv}" && actual.join(" ") != variation {
                return Err(format!(
                    "{case}: the variation of {root_move} is {}, not {variation}",
                    actual.join(" ")
                )
                .into());
            }
            checked += 1;
        }
    }
    Ok(checked)
}

/// The reference that stops at the horizon, with `rule` deciding the probes.
fn under_rule(rule: TableRule) -> impl Fn(&StagedDepth<'_>, &Position) -> Vec<(Score, Vec<Move>)> {
    move |staged, position| {
        let search = TableSearch {
            tables: tables_with(staged.directories, staged.settings),
            rule,
        };
        scored_variations_with_tables(&search, &[], position, staged.depth, usize::MAX)
    }
}

/// The reference that looks past the horizon (D141, D142, D151).
fn past_the_horizon(staged: &StagedDepth<'_>, position: &Position) -> Vec<(Score, Vec<Move>)> {
    let answer = past_the_horizon_answer(
        Rules::TablesWith(staged.directories, staged.settings),
        Horizon::LookPast,
        &[],
        position,
        staged.depth,
    );
    answer
        .minimax
        .root_moves
        .iter()
        .zip(answer.variations)
        .map(|(&(_, score), variation)| (score, variation))
        .collect()
}

fn first_disagreement(rule: TableRule) -> String {
    check(ROOT_SCORES, &under_rule(rule)).map_or_else(|error| error.to_string(), |_| String::new())
}

#[test]
fn the_reference_gives_every_staged_root_score_under_the_options() -> TestResult {
    assert_eq!(check(ROOT_SCORES, &under_rule(d128))?, STAGED_ROWS);
    Ok(())
}

/// Every row, past the horizon. About a second in release, most of it the
/// 6-piece roots at depth 3, so it runs once in `scripts/check`, not once per
/// mutant (D152). The test below keeps every session in the unit tests, to
/// depth 2.
///
/// It checks the test reference against the staged file, but the reference
/// is not wholly apart from fisher's code: like every form of it, it scores
/// a position at the horizon, and stands pat past it, with the crate's own
/// evaluator, `crate::material` (`plain_minimax/draws/past_the_horizon.rs`).
/// A mutant of `material` can change the scores this test computes. Running
/// it once and not per mutant rests on the tests that stay in the unit
/// tests catching every such mutant: the stopping form on all 655 rows and
/// this form to depth 2 here, both through `material`, and the crate's other
/// tests of it, such as the rook capture pinned to cp 500 in
/// `tests/search.rs`. The mutation verdict of the head that made this change
/// (#239) is the evidence that none survives.
#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn the_reference_past_the_horizon_gives_every_staged_root_score_under_the_options() -> TestResult {
    assert_eq!(check(PAST_ROOT_SCORES, &past_the_horizon)?, STAGED_ROWS);
    Ok(())
}

/// Every session past the horizon to depth 2, where each option already
/// changes a staged score: `SyzygyProbeDepth` 2 and `SyzygyProbeLimit` 3 keep
/// d4e5 unprobed, limit 0 and 7 in turn, the rule off scores g7g5 cp 19999
/// and f3f4 cp -19999.
#[test]
fn the_reference_past_the_horizon_gives_the_staged_root_scores_to_depth_two() -> TestResult {
    assert_eq!(
        check_to(PAST_ROOT_SCORES, &past_the_horizon, 2)?,
        STAGED_ROWS_TO_DEPTH_TWO
    );
    Ok(())
}

#[test]
fn the_staged_options_use_both_paths_and_every_option() -> TestResult {
    let depths = staged_depths(ROOT_SCORES)?;
    let used = |test: &dyn Fn(&StagedDepth<'_>) -> bool| depths.iter().any(test);
    assert!(used(&|d| d.directories == WITH_CURSED_WIN));
    assert!(used(&|d| d.settings.probe_depth != 1));
    assert!(used(&|d| !d.settings.rule50));
    assert!(used(&|d| d.settings.limit == 0));
    assert!(used(&|d| d.settings.limit == 3));
    Ok(())
}

/// The pair holds what D158 asks of it: the chosen roots read as a cursed
/// win and a blessed loss.
#[test]
fn the_committed_pair_holds_a_cursed_win_and_a_blessed_loss() -> TestResult {
    let witness = tables_with(WITH_CURSED_WIN, Settings::DEFAULT);
    assert_eq!(witness.largest(), 5);
    for (fen, wdl) in [
        ("8/3B4/8/1R6/5r2/8/3K4/5k2 w - - 0 1", Wdl::CursedWin),
        ("8/3B4/8/1R6/5r2/4K3/8/5k2 b - - 0 1", Wdl::BlessedLoss),
    ] {
        let position: Chess = fen
            .parse::<shakmaty::fen::Fen>()?
            .into_position(shakmaty::CastlingMode::Standard)?;
        assert_eq!(witness.wdl(&position), Some(wdl), "{fen}");
    }
    Ok(())
}

/// Broken: the limit is ignored, so every table loaded is probed; the
/// probe depth still applies at the limit in use.
fn ignores_the_limit(
    tables: &Tables,
    position: &Chess,
    ply: u8,
    remaining: usize,
) -> Option<Probe> {
    let at_the_limit = position.board().occupied().count() == tables.limit_in_use();
    (remaining >= 1
        && tables.may_probe(position)
        && (!at_the_limit || remaining >= tables.probe_depth_in_use()))
    .then(|| tables.wdl(position).map(|wdl| tables.probe(wdl, ply)))
    .flatten()
}

/// Broken: the probe depth is ignored, as if it were 1.
fn ignores_the_probe_depth(
    tables: &Tables,
    position: &Chess,
    ply: u8,
    remaining: usize,
) -> Option<Probe> {
    (remaining >= 1 && tables.allows(position, usize::MAX))
        .then(|| tables.wdl(position).map(|wdl| tables.probe(wdl, ply)))
        .flatten()
}

/// Broken: the probe depth applies to every piece count, not only to the
/// limit in use.
fn probe_depth_everywhere(
    tables: &Tables,
    position: &Chess,
    ply: u8,
    remaining: usize,
) -> Option<Probe> {
    (tables.allows(position, remaining) && remaining >= tables.probe_depth_in_use())
        .then(|| tables.wdl(position).map(|wdl| tables.probe(wdl, ply)))
        .flatten()
}

/// Broken: a cursed win and a blessed loss stay 1 and -1 without the rule.
fn ignores_the_rule(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    tables
        .allows(position, remaining)
        .then(|| tables.wdl(position).map(|wdl| probe_score(wdl, ply)))
        .flatten()
}

/// Broken: without the rule a cursed win becomes a draw, not a win.
fn rule_off_draws(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    d128(tables, position, ply, remaining).map(|probe| match probe {
        Probe::Lower(_) | Probe::Upper(_)
            if tables
                .wdl(position)
                .is_some_and(|wdl| matches!(wdl, Wdl::CursedWin | Wdl::BlessedLoss)) =>
        {
            Probe::Exact(0)
        }
        probe @ (Probe::Exact(_) | Probe::Lower(_) | Probe::Upper(_)) => probe,
    })
}

#[test]
fn a_reference_that_ignores_the_limit_fails() {
    assert_eq!(
        first_disagreement(ignores_the_limit),
        "limit-3 at depth 2: d4e5 scores cp 19999, not cp 100"
    );
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): the broken reference is still caught, and the staged score
/// it disagrees with is cp 117, from `expectations/piece-square-tables/syzygy/options/root-scores.tsv`.
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_reference_that_ignores_the_limit_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(ignores_the_limit),
        "limit-3 at depth 2: d4e5 scores cp 19999, not cp 117"
    );
}

#[test]
fn a_reference_that_ignores_the_probe_depth_fails() {
    assert_eq!(
        first_disagreement(ignores_the_probe_depth),
        "probe-depth-2 at depth 2: d4e5 scores cp 19999, not cp 100"
    );
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): the broken reference is still caught, and the staged score
/// it disagrees with is cp 117, from `expectations/piece-square-tables/syzygy/options/root-scores.tsv`.
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_reference_that_ignores_the_probe_depth_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(ignores_the_probe_depth),
        "probe-depth-2 at depth 2: d4e5 scores cp 19999, not cp 117"
    );
}

#[test]
fn a_reference_that_applies_the_probe_depth_below_the_limit_fails() {
    assert_eq!(
        first_disagreement(probe_depth_everywhere),
        "probe-depth-3-fewer-pieces at depth 2: h1h2 scores cp 500, not cp 19999"
    );
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): the broken reference is still caught, and the staged score
/// it disagrees with is still cp 19999, and the reference's own score is cp 466, from `expectations/piece-square-tables/syzygy/options/root-scores.tsv`.
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_reference_that_applies_the_probe_depth_below_the_limit_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(probe_depth_everywhere),
        "probe-depth-3-fewer-pieces at depth 2: h1h2 scores cp 466, not cp 19999"
    );
}

#[test]
fn a_reference_that_ignores_the_fifty_move_rule_option_fails() {
    assert_eq!(
        first_disagreement(ignores_the_rule),
        "cursed-capture-rule-off at depth 2: g7g5 scores cp 1, not cp 19999"
    );
}

#[test]
fn a_reference_that_draws_a_cursed_win_without_the_rule_fails() {
    assert_eq!(
        first_disagreement(rule_off_draws),
        "cursed-capture-rule-off at depth 2: g7g5 scores cp 0, not cp 19999"
    );
}

#[test]
fn the_search_gives_every_staged_score_under_the_options() -> TestResult {
    // Four times the measured total and largest call with an empty table.
    let _budget = crate::tests::node_budget::measured_budget(15_758, 1_635);
    check_search(0, STAGED_ROWS)
}

#[test]
fn the_search_gives_the_robust_scores_with_remembered_entries() -> TestResult {
    // Four times the measured total and largest call with remembered entries.
    let _budget = crate::tests::node_budget::measured_budget(14_845, 1_377);
    check_search(1 << 16, 648)
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): `expectations/piece-square-tables/syzygy/options/past-the-horizon/root-scores.tsv`
/// marks 647 root moves robust, one fewer than today, because f2d1 at depth 4
/// in probe-depth-2-limit-above scores cp 387 and a remembered score can change
/// it. fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_search_gives_the_robust_scores_with_remembered_entries_under_the_tables() -> TestResult {
    // Four times the measured total and largest call with remembered entries.
    let _budget = crate::tests::node_budget::measured_budget(14_845, 1_377);
    check_search(1 << 16, 647)
}

fn check_search(entries: usize, expected: usize) -> TestResult {
    let mut checked = 0;
    let mut table = TranspositionTable::with_entries(entries);
    let mut memory = MoveOrderMemory::default();
    for staged in staged_depths(PAST_ROOT_SCORES)? {
        if staged.depth == 1 {
            table.clear();
            memory = MoveOrderMemory::with_tablebase_probing(TablebaseProbing {
                syzygy_probe_depth: staged.settings.probe_depth,
                fifty_move_rule: staged.settings.rule50,
                syzygy_probe_limit: usize::from(staged.settings.limit),
            });
        }
        let tables = Tablebase::open(staged.directories)?;
        let root = Position::from_fen(staged.fen)?;
        let (result, _) = search_all(&root, staged.depth, &mut memory, &mut table, Some(&tables))?;
        assert_eq!(result.variations.len(), staged.root_moves.len());
        for &(root_move, score, _, robust) in &staged.root_moves {
            if entries != 0 && !robust {
                continue;
            }
            let (actual_score, _) = result
                .variations
                .iter()
                .find(|(_, moves)| {
                    moves
                        .first()
                        .is_some_and(|&movement| move_text(movement) == root_move)
                })
                .ok_or_else(|| {
                    format!("{}: no variation starts with {root_move}", staged.session)
                })?;
            assert_eq!(
                uci_score(*actual_score),
                score,
                "{} at depth {}: {root_move}",
                staged.session,
                staged.depth
            );
            checked += 1;
        }
    }
    assert_eq!(checked, expected);
    Ok(())
}

#[test]
fn changing_probing_compares_the_settings_in_use() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let defaults = TablebaseProbing::default();
    let limit_four = TablebaseProbing {
        syzygy_probe_limit: 4,
        ..defaults
    };
    let cases = [
        (defaults, defaults, false),
        (
            defaults,
            TablebaseProbing {
                syzygy_probe_depth: 2,
                ..defaults
            },
            false,
        ),
        (
            defaults,
            TablebaseProbing {
                syzygy_probe_limit: 5,
                ..defaults
            },
            false,
        ),
        (defaults, limit_four, true),
        (
            limit_four,
            TablebaseProbing {
                syzygy_probe_depth: 2,
                ..limit_four
            },
            true,
        ),
        (
            defaults,
            TablebaseProbing {
                fifty_move_rule: false,
                ..defaults
            },
            true,
        ),
    ];
    for (previous, requested, changes) in cases {
        assert_eq!(
            requested.changes_probing(previous, &tables),
            changes,
            "{previous:?} to {requested:?}"
        );
    }
    Ok(())
}

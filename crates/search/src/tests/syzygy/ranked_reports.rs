#![cfg(test)]
//! Dormant until the activation patch beside this file is applied.

use std::{cmp::Ordering, error::Error, fmt::Write as _, num::NonZeroU8};

use rules::{Move, Position};
use tablebase::Tablebase;

use super::WdlDirectory;
use crate::{
    FinishedResult, MoveOrderMemory, RootTablebase, Score, ScoreOrigin, TablebaseProbing,
    TranspositionTable, minimax_variations_with_tablebase,
    tests::{
        comparison::move_text,
        draws::{data_lines, game_after, uci_score},
        observer,
        table_rules::COMMITTED,
    },
};

type TestResult = Result<(), Box<dyn Error>>;

const ROOTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/fisher-fbtr/roots.tsv"
));
const MOVES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/fisher-fbtr/moves.tsv"
));
const SESSIONS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/fisher-fbtr/sessions.tsv"
));
const REPORTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/fisher-fbtr/reports.tsv"
));

struct Report {
    session: &'static str,
    depth: u8,
    place: usize,
    movement: &'static str,
    score: &'static str,
    rule: &'static str,
    kept_mate: Option<Score>,
    full: &'static str,
    shown: &'static str,
}

struct Session {
    name: &'static str,
    root: Position,
    earlier: Vec<Position>,
    eligible: Vec<Move>,
    tables: &'static str,
    options: TablebaseProbing,
    requested: NonZeroU8,
    last_depth: u8,
    ranks: Vec<MoveRank>,
}

struct MoveRank {
    movement: &'static str,
    ranked_by: &'static str,
    order: &'static str,
    score: &'static str,
}

fn reports() -> Result<Vec<Report>, Box<dyn Error>> {
    let reports: Vec<_> = data_lines(REPORTS)
        .skip(1)
        .map(|fields| {
            let [
                session,
                depth,
                place,
                movement,
                score,
                rule,
                plies,
                _,
                full,
                shown,
            ] = fields.as_slice()
            else {
                return Err(format!("invalid staged report {fields:?}").into());
            };
            let kept_mate = if *rule == "kept" {
                let signed: i16 = plies.parse()?;
                Some(Score::Mate {
                    plies: u8::try_from(signed.unsigned_abs())?,
                    winning: signed > 0,
                })
            } else {
                None
            };
            Ok(Report {
                session,
                depth: depth.parse()?,
                place: place.parse()?,
                movement,
                score,
                rule,
                kept_mate,
                full,
                shown,
            })
        })
        .collect::<Result<_, Box<dyn Error>>>()?;
    assert_eq!(reports.len(), 206);
    Ok(reports)
}

fn sessions() -> Result<Vec<Session>, Box<dyn Error>> {
    let sessions: Vec<_> = data_lines(SESSIONS)
        .skip(1)
        .map(|fields| Session::read(&fields))
        .collect::<Result<_, _>>()?;
    assert_eq!(sessions.len(), 42);
    Ok(sessions)
}

impl Session {
    fn read(fields: &[&'static str]) -> Result<Self, Box<dyn Error>> {
        let [
            name,
            root_name,
            tables,
            requested,
            position,
            go,
            last_depth,
            ..,
        ] = fields
        else {
            return Err(format!("invalid staged session {fields:?}").into());
        };
        let position = position.strip_prefix("fen ").ok_or("missing staged FEN")?;
        let (fen, played) = position.split_once(" moves ").unwrap_or((position, "-"));
        let (earlier, root) = game_after(fen, played)?;
        let staged_fen = data_lines(ROOTS)
            .find_map(|fields| match fields.as_slice() {
                [label, fen, _] if label == root_name => Some(*fen),
                _ => None,
            })
            .ok_or("unknown staged root")?;
        assert_eq!(root, Position::from_fen(staged_fen)?, "{name}");
        let eligible = listed_moves(&root, go)?;
        let ranks = move_ranks(root_name, tables, &eligible);
        Ok(Self {
            name,
            root,
            earlier,
            eligible,
            tables,
            options: TablebaseProbing {
                fifty_move_rule: *tables != "rule-off",
                syzygy_probe_limit: if *tables == "limit-3" { 3 } else { 7 },
                ..TablebaseProbing::default()
            },
            requested: requested.parse()?,
            last_depth: last_depth.parse()?,
            ranks,
        })
    }
}

fn listed_moves(root: &Position, go: &str) -> Result<Vec<Move>, Box<dyn Error>> {
    let Some((_, listed)) = go.split_once(" searchmoves ") else {
        return Ok(Vec::new());
    };
    let legal = root.legal_moves();
    listed
        .split_whitespace()
        .map(|word| {
            legal
                .iter()
                .copied()
                .find(|&movement| move_text(movement) == word)
                .ok_or_else(|| format!("illegal staged searchmove {word}").into())
        })
        .collect()
}

fn move_ranks(root: &str, tables: &str, eligible: &[Move]) -> Vec<MoveRank> {
    let eligible: Vec<_> = eligible.iter().copied().map(move_text).collect();
    data_lines(MOVES)
        .filter_map(|fields| {
            let [label, files, ranked_by, movement, _, _, _, order, score, _] = fields.as_slice()
            else {
                unreachable!("invalid staged move {fields:?}");
            };
            (*label == root
                && *files == tables
                && (eligible.is_empty() || eligible.iter().any(|word| word == movement)))
            .then_some(MoveRank {
                movement,
                ranked_by,
                order,
                score,
            })
        })
        .collect()
}

fn variation(moves: &[Move]) -> String {
    moves
        .iter()
        .copied()
        .map(move_text)
        .collect::<Vec<_>>()
        .join(" ")
}

fn accepts(alternatives: &str, actual: &str) -> bool {
    alternatives == "*"
        || alternatives
            .split(" | ")
            .any(|candidate| candidate == actual)
}

fn check_rank_state(
    session: &Session,
    memory: &MoveOrderMemory,
    observed: &observer::Record,
) -> TestResult {
    let name = session.name;
    let (eligible, _) = crate::root_moves(&session.root, &session.eligible);
    assert_eq!(
        session.ranks.len(),
        eligible.len(),
        "{name}: staged eligible moves"
    );
    let RootTablebase::Ranked(actual) = &memory.root_tablebase else {
        assert!(
            session.ranks.iter().all(|rank| rank.ranked_by == "none"),
            "{name}: missing rank"
        );
        return Ok(());
    };
    assert_eq!(actual.ranks.len(), eligible.len(), "{name}: eligible ranks");
    // The observer records each attempt to rank an eligible move. A second
    // pass over the moves identifies fallback after a required DTZ was missing.
    let ranked_by = match observed.ranking_plays.len().cmp(&eligible.len()) {
        Ordering::Less => return Err(format!("{name}: incomplete ranking attempts").into()),
        Ordering::Equal => "dtz",
        Ordering::Greater => "wdl",
    };
    let mut expected = Vec::new();
    for (movement, rank) in eligible.into_iter().zip(&actual.ranks) {
        let movement = move_text(movement);
        let staged = session
            .ranks
            .iter()
            .find(|rank| rank.movement == movement)
            .ok_or_else(|| format!("{name}: missing staged rank for {movement}"))?;
        assert_eq!(
            ranked_by, staged.ranked_by,
            "{name}: table ranking for {movement}"
        );
        assert_eq!(
            rank.score,
            staged.score.parse::<i32>()?,
            "{name}: table score for {movement}"
        );
        expected.push(staged.order.parse::<i32>()?);
    }
    check_rank_order(name, &actual.ranks, &expected);
    Ok(())
}

fn check_rank_order(name: &str, ranks: &[crate::syzygy::Rank], expected: &[i32]) {
    for (left, expected_left) in ranks.iter().zip(expected) {
        for (right, expected_right) in ranks.iter().zip(expected) {
            assert_eq!(
                left.order.cmp(&right.order),
                expected_left.cmp(expected_right),
                "{name}: relative tablebase ranks"
            );
        }
    }
}

fn check_report(
    result: &FinishedResult,
    memory: &MoveOrderMemory,
    expected: &[&Report],
    context: &str,
) -> TestResult {
    assert_eq!(result.variations.len(), expected.len(), "{context}: places");
    for ((score, line), report) in result.variations.iter().zip(expected) {
        let place = report.place;
        check_report_score(*score, report, context);
        let actual_line = variation(line);
        assert_eq!(
            actual_line.split_whitespace().next(),
            Some(report.movement),
            "{context} place {place}: move"
        );
        assert!(
            accepts(report.shown, &actual_line),
            "{context} place {place}: variation {actual_line:?}, expected {:?}",
            report.shown
        );
    }
    check_shown_prefix(result, memory, expected, context);
    check_first_score(result, memory, expected, context)
}

fn check_report_score(score: Score, report: &Report, context: &str) {
    let place = report.place;
    if let Some(mate) = report.kept_mate {
        assert_eq!(score, mate, "{context} place {place}: kept mate score");
    }
    let actual_score = uci_score(score);
    assert!(
        accepts(report.score, &actual_score),
        "{context} place {place}: score {actual_score}, expected {}",
        report.score
    );
}

fn check_shown_prefix(
    result: &FinishedResult,
    memory: &MoveOrderMemory,
    expected: &[&Report],
    context: &str,
) {
    if expected
        .first()
        .is_some_and(|report| report.rule == "shortened")
    {
        let full = variation(&memory.principal_variation);
        let shown = result.variations.first().map(|(_, moves)| variation(moves));
        assert_eq!(
            full.rsplit_once(' ').map(|(prefix, _)| prefix),
            shown.as_deref(),
            "{context}: shown variation must omit only the last ordering move"
        );
    }
}

fn check_first_score(
    result: &FinishedResult,
    memory: &MoveOrderMemory,
    expected: &[&Report],
    context: &str,
) -> TestResult {
    let (score, _) = result.variations.first().ok_or("no first variation")?;
    assert_eq!(
        result.score, *score,
        "{context}: result score and first variation"
    );
    let remembered = memory.previous_depth.ok_or("no remembered score")?;
    let first = expected.first().ok_or("no staged first place")?;
    assert_eq!(remembered.depth, first.depth, "{context}: remembered depth");
    assert_eq!(
        remembered.score, *score,
        "{context}: remembered report score"
    );
    check_score_origin(first, remembered, &memory.root_tablebase, context);
    Ok(())
}

fn check_score_origin(
    first: &Report,
    remembered: crate::PreviousDepth,
    root_tablebase: &RootTablebase,
    context: &str,
) {
    if first.kept_mate.is_some() {
        assert_ne!(
            remembered.origin,
            ScoreOrigin::Tablebase,
            "{context}: kept mate score origin"
        );
    } else if matches!(root_tablebase, RootTablebase::Ranked(_))
        && matches!(remembered.score, Score::Centipawns(_))
    {
        assert_eq!(
            remembered.origin,
            ScoreOrigin::Tablebase,
            "{context}: score origin"
        );
    }
}

fn check_ordering(
    previous: Option<&Report>,
    current: &Report,
    memory: &MoveOrderMemory,
    observed: &observer::Record,
    context: &str,
) -> TestResult {
    let attempt = observed.roots.first().ok_or("no observed root attempt")?;
    if let Some(previous) = previous.filter(|report| report.rule == "shortened") {
        let remembered = variation(&attempt.before.remembered_variation);
        assert!(
            accepts(previous.full, &remembered),
            "{context}: ordering used {remembered:?}, expected {:?}",
            previous.full
        );
    }
    if current.rule == "shortened" {
        let remembered = variation(&memory.principal_variation);
        assert!(
            accepts(current.full, &remembered),
            "{context}: ordering retained {remembered:?}, expected {:?}",
            current.full
        );
    }
    Ok(())
}

enum Check<'a> {
    Report,
    Ordering,
    Record(&'a mut String),
}

impl Check<'_> {
    fn depth(&mut self, depth: &Depth<'_>, previous: Option<&Report>) -> TestResult {
        let first = depth.expected.first().ok_or("no staged first place")?;
        match self {
            Self::Report => check_report(depth.result, depth.memory, depth.expected, depth.context),
            Self::Ordering => {
                if first.depth == 1 {
                    check_rank_state(depth.session, depth.memory, depth.observed)?;
                }
                check_ordering(previous, first, depth.memory, depth.observed, depth.context)
            }
            Self::Record(output) => {
                // Each play's source identifies the branch, even when it is
                // reached again or another branch has the same position.
                writeln!(output, "{} nodes={}", depth.context, depth.result.nodes)?;
                for play in &depth.observed.plays {
                    writeln!(output, "  {:?} {}", play.from, move_text(play.movement))?;
                }
                Ok(())
            }
        }
    }
}

struct Depth<'a> {
    session: &'a Session,
    expected: &'a [&'a Report],
    result: &'a FinishedResult,
    memory: &'a MoveOrderMemory,
    observed: &'a observer::Record,
    context: &'a str,
}

fn run_session(
    session: &Session,
    expected: &[Report],
    selective: bool,
    tables: Option<&Tablebase>,
    check: &mut Check<'_>,
) -> TestResult {
    let mut memory = MoveOrderMemory::with_tablebase_probing(session.options, &session.eligible)
        .with_selective_search(selective);
    let mut table = TranspositionTable::with_entries(1 << 12);
    let mut previous = None;
    for depth in 1..=session.last_depth {
        let reports: Vec<_> = expected
            .iter()
            .filter(|report| report.session == session.name && report.depth == depth)
            .collect();
        let context = format!("{} selective={selective} depth={depth}", session.name);
        let (result, observed) = observer::observe_root(&session.root, || {
            minimax_variations_with_tablebase(
                &session.root,
                &session.earlier,
                depth,
                session.requested,
                &mut memory,
                (&mut table, tables),
                &mut || false,
            )
        });
        let result = result?.0.ok_or("uninterrupted search did not finish")?;
        check.depth(
            &Depth {
                session,
                expected: &reports,
                result: &result,
                memory: &memory,
                observed: &observed,
                context: &context,
            },
            previous,
        )?;
        previous = reports.first().copied();
    }
    Ok(())
}

fn run(selective: bool, mut check: Check<'_>) -> TestResult {
    let directory = WdlDirectory::copy_committed()?;
    assert_eq!(std::fs::read_dir(&directory.0)?.count(), 35);
    let wdl = Tablebase::open(&[&directory.0])?;
    let full = Tablebase::open(COMMITTED)?;
    let reports = reports()?;
    let sessions = sessions()?;
    let mut visited = 0;
    for session in &sessions {
        let tables = match session.tables {
            "wdl" => Some(&wdl),
            "dtz" | "limit-3" | "rule-off" => Some(&full),
            "none" => None,
            _ => return Err(format!("unknown staged tables {}", session.tables).into()),
        };
        visited += reports
            .iter()
            .filter(|report| report.session == session.name && report.depth <= session.last_depth)
            .count();
        run_session(session, &reports, selective, tables, &mut check)?;
    }
    assert_eq!(visited, reports.len(), "staged reports visited");
    Ok(())
}

#[test]
fn exact_search_reports_every_staged_place() -> TestResult {
    run(false, Check::Report)
}

#[test]
fn selective_search_reports_every_staged_place() -> TestResult {
    run(true, Check::Report)
}

#[test]
fn exact_search_orders_with_the_full_variation() -> TestResult {
    run(false, Check::Ordering)
}

#[test]
fn selective_search_orders_with_the_full_variation() -> TestResult {
    run(true, Check::Ordering)
}

#[test]
#[ignore = "writes the ordering and node record for comparison with the production parent"]
fn record_ordering_against_the_parent() -> TestResult {
    let destination = std::env::var_os("FISHER_FBTR_ORDER").ok_or("set FISHER_FBTR_ORDER")?;
    let mut trace = String::new();
    for selective in [false, true] {
        run(selective, Check::Record(&mut trace))?;
    }
    std::fs::write(destination, trace)?;
    Ok(())
}

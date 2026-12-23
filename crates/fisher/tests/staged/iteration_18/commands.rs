#![expect(
    clippy::unwrap_used,
    reason = "the mate and endgame judges require fields from the pinned TSVs"
)]

use std::{collections::BTreeMap, io};

use super::{HANG_TIMEOUT, Session, TranscriptIo, bestmove_words, cases, search_info};
use super::{verify_bestmove, verify_info};

const COMMANDS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/mate-commands.tsv"
));
const SCORES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/mate-scores.tsv"
));
const ENDGAMES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/endgames.tsv"
));
const ENDGAME_SCORES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/endgame-scores.tsv"
));

#[derive(Debug, PartialEq, Eq)]
struct Report {
    depth: u8,
    place: u8,
    movement: String,
    score: String,
}

fn reports(fen: &str, multipv: &str, go: &str, exact: bool) -> io::Result<Vec<Report>> {
    let (engine, nodes) = super::structural_engine()?;
    let mut session = Session::new(engine, HANG_TIMEOUT);
    if exact {
        super::play_prefix(&mut session)?;
    }
    let commands = format!("setoption name MultiPV value {multipv}\nposition fen {fen}\n{go}\n");
    session.io.send(commands.as_bytes())?;
    session.track_input(commands.as_bytes());
    let end = session.io.now() + HANG_TIMEOUT;
    let mut reports = Vec::new();
    while let Some(line) = session.io.read_reply(end)? {
        if bestmove_words(&line).is_some() {
            let observed = nodes.as_ref().map(super::read_node_count).transpose()?;
            verify_bestmove(&mut session, &line, observed)?;
            session.io.send(b"quit\n")?;
            session.io.wait_for_success(HANG_TIMEOUT)?;
            if nodes.is_some_and(|trace| trace.into_iter().next().is_some()) {
                return Err(io::Error::other("extra node observation after bestmove"));
            }
            return Ok(reports);
        }
        let info =
            search_info(&line).ok_or_else(|| io::Error::other(format!("unexpected {line}")))?;
        verify_info(&mut session, &info)?;
        let full = info
            .full
            .ok_or_else(|| io::Error::other("missing variation"))?;
        reports.push(Report {
            depth: info.depth.parse().map_err(io::Error::other)?,
            place: full.multipv,
            movement: full.pv.split(' ').next().unwrap_or_default().to_owned(),
            score: info.score.to_owned(),
        });
    }
    Err(io::Error::other("search exited before bestmove"))
}

fn in_mate_limit(score: &str, limit: u16) -> bool {
    score
        .strip_prefix("mate ")
        .and_then(|mate| mate.parse::<i16>().ok())
        .is_some_and(|mate| mate.unsigned_abs() <= limit)
}

fn check_go_mate(case: &BTreeMap<&str, &str>, searched: &[Report]) {
    let last_depth = case["last-depth"].parse::<u8>().unwrap();
    let mate_limit = case["command"]
        .split_whitespace()
        .nth(2)
        .unwrap()
        .parse()
        .unwrap();
    let first: Vec<_> = searched.iter().filter(|report| report.place == 1).collect();
    assert_eq!(
        first.iter().map(|report| report.depth).collect::<Vec<_>>(),
        (1..=last_depth).collect::<Vec<_>>(),
        "{case:?}"
    );
    for report in &first[..first.len() - 1] {
        assert!(
            !in_mate_limit(&report.score, mate_limit),
            "late stop: {case:?} {report:?}"
        );
    }
    let score = &first.last().unwrap().score;
    if case["report"] == "-" {
        assert!(!in_mate_limit(score, mate_limit), "{case:?} {score}");
    } else {
        assert_eq!(score, case["report"], "{case:?}");
    }
    check_lower_mates(case, searched, last_depth);
}

fn check_lower_mates(case: &BTreeMap<&str, &str>, searched: &[Report], last_depth: u8) {
    if case["lower-mate"] == "-" {
        return;
    }
    let depth: u8 = case["any-place-would-stop-at"].parse().unwrap();
    assert!(depth < last_depth);
    for lower in case["lower-mate"].split(',') {
        let (movement, score) = lower.split_once(' ').unwrap();
        assert!(
            searched.iter().any(|report| report.depth == depth
                && report.place > 1
                && report.movement == movement
                && report.score == score),
            "missing lower mate {lower}: {case:?}"
        );
    }
}

#[test]
fn mate_commands_stop_at_the_first_qualifying_first_place() -> io::Result<()> {
    let roots: BTreeMap<_, _> = cases(super::MATES)
        .into_iter()
        .map(|case| (case["id"], case["fen"]))
        .collect();
    let mut node_limited_mate = [false; 2];
    for case in cases(COMMANDS) {
        for exact in [false, true] {
            if !exact && case["holds-for"] == "exact" {
                continue;
            }
            let searched = reports(roots[case["id"]], case["multipv"], case["command"], exact)
                .map_err(|error| io::Error::other(format!("{case:?} exact={exact}: {error}")))?;
            if case["command"].starts_with("go mate ") {
                check_go_mate(&case, &searched);
            } else {
                node_limited_mate[usize::from(exact)] |= searched
                    .iter()
                    .any(|report| report.score.starts_with("mate "));
            }
        }
    }
    assert_eq!(
        node_limited_mate, [true; 2],
        "a node-limited search must report a proved mate in each mode"
    );
    Ok(())
}

#[test]
fn mate_positions_keep_the_staged_move_scores() -> io::Result<()> {
    let scores = cases(SCORES);
    for root in cases(super::MATES) {
        for exact in [false, true] {
            let mut by_depth = BTreeMap::<u8, BTreeMap<_, _>>::new();
            for case in scores
                .iter()
                .filter(|case| case["id"] == root["id"] && (exact || case["holds-for"] == "both"))
            {
                let depth = case["depth"].parse().unwrap();
                assert!(
                    by_depth
                        .entry(depth)
                        .or_default()
                        .insert(case["move"], case["score"])
                        .is_none()
                );
            }
            let (&last, moves) = by_depth.last_key_value().expect("staged scores");
            let searched = reports(
                root["fen"],
                &moves.len().to_string(),
                &format!("go depth {last}"),
                exact,
            )?;
            for (depth, expected) in by_depth {
                let actual = searched
                    .iter()
                    .filter(|report| report.depth == depth)
                    .map(|report| (report.movement.as_str(), report.score.as_str()))
                    .collect::<BTreeMap<_, _>>();
                assert_eq!(
                    actual, expected,
                    "{} exact={exact} depth {depth}",
                    root["id"]
                );
            }
        }
    }
    Ok(())
}

#[test]
fn seven_piece_roots_keep_the_staged_scores_and_agree_at_every_finished_depth() -> io::Result<()> {
    let scores = cases(ENDGAME_SCORES);
    for root in cases(ENDGAMES) {
        let expected: Vec<_> = scores
            .iter()
            .filter(|case| case["id"] == root["id"])
            .collect();
        let depth = expected
            .iter()
            .map(|case| case["depth"].parse::<u8>().unwrap())
            .max()
            .unwrap();
        let go = format!("go depth {depth}");
        let exact = reports(root["fen"], "2", &go, true)?;
        let selective = reports(root["fen"], "2", &go, false)?;
        assert_eq!(exact, selective, "{}", root["id"]);
        for case in expected {
            let at_depth: Vec<_> = exact
                .iter()
                .filter(|report| report.depth.to_string() == case["depth"])
                .collect();
            assert_eq!(at_depth.len(), 2, "{case:?}");
            assert_eq!(at_depth[0].movement, case["best-move"], "{case:?}");
            assert_eq!(at_depth[0].score, endgame_score(case["score"]), "{case:?}");
            assert_eq!(
                at_depth[1].score,
                endgame_score(case["next-best-score"]),
                "{case:?}"
            );
        }
    }
    Ok(())
}

fn endgame_score(score: &str) -> String {
    if let Ok(cp) = score.parse::<i32>() {
        return format!("cp {cp}");
    }
    let (kind, distance) = score.split_once("-in-").unwrap();
    let plies: i32 = distance.strip_suffix("-plies").unwrap().parse().unwrap();
    let mate = if kind == "mated" {
        -plies / 2
    } else {
        (plies + 1) / 2
    };
    format!("mate {mate}")
}

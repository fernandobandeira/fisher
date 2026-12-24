use std::{collections::BTreeMap, io};

use super::{HANG_TIMEOUT, Session, TranscriptIo, bestmove_words, cases, search_info};
use super::{RequiredFields, verify_bestmove, verify_info};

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
    let last_depth = case.number::<u8>("last-depth");
    let mate = case
        .required("command")
        .split_whitespace()
        .nth(2)
        .unwrap_or_else(|| unreachable!("missing mate limit: {case:?}"));
    let mate_limit = mate
        .parse()
        .unwrap_or_else(|_| unreachable!("invalid mate limit: {case:?}"));
    let first: Vec<_> = searched.iter().filter(|report| report.place == 1).collect();
    assert_eq!(
        first.iter().map(|report| report.depth).collect::<Vec<_>>(),
        (1..=last_depth).collect::<Vec<_>>(),
        "{case:?}"
    );
    let (last, earlier) = first
        .split_last()
        .unwrap_or_else(|| unreachable!("no finished first-place report: {case:?}"));
    for report in earlier {
        assert!(
            !in_mate_limit(&report.score, mate_limit),
            "late stop: {case:?} {report:?}"
        );
    }
    let score = &last.score;
    if case.required("report") == "-" {
        assert!(!in_mate_limit(score, mate_limit), "{case:?} {score}");
    } else {
        assert_eq!(score, case.required("report"), "{case:?}");
    }
    check_lower_mates(case, searched, last_depth);
}

fn check_lower_mates(case: &BTreeMap<&str, &str>, searched: &[Report], last_depth: u8) {
    if case.required("lower-mate") == "-" {
        return;
    }
    let depth: u8 = case.number("any-place-would-stop-at");
    assert!(depth < last_depth);
    for lower in case.required("lower-mate").split(',') {
        let (movement, score) = lower
            .split_once(' ')
            .unwrap_or_else(|| unreachable!("invalid lower mate {lower:?}: {case:?}"));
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
        .map(|case| (case.required("id"), case.required("fen")))
        .collect();
    let mut node_limited_mate = [false; 2];
    for case in cases(COMMANDS) {
        for exact in [false, true] {
            if !exact && case.required("holds-for") == "exact" {
                continue;
            }
            let id = case.required("id");
            let fen = roots
                .get(id)
                .ok_or_else(|| io::Error::other(format!("unknown mate case {id}")))?;
            let searched = reports(
                fen,
                case.required("multipv"),
                case.required("command"),
                exact,
            )
            .map_err(|error| io::Error::other(format!("{case:?} exact={exact}: {error}")))?;
            if case.required("command").starts_with("go mate ") {
                check_go_mate(&case, &searched);
            } else {
                let found = node_limited_mate
                    .get_mut(usize::from(exact))
                    .expect("an observation exists for both modes");
                *found |= searched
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
            for case in scores.iter().filter(|case| {
                case.required("id") == root.required("id")
                    && (exact || case.required("holds-for") == "both")
            }) {
                let depth = case.number("depth");
                assert!(
                    by_depth
                        .entry(depth)
                        .or_default()
                        .insert(case.required("move"), case.required("score"))
                        .is_none()
                );
            }
            let (&last, moves) = by_depth.last_key_value().expect("staged scores");
            let searched = reports(
                root.required("fen"),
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
                    actual,
                    expected,
                    "{} exact={exact} depth {depth}",
                    root.required("id")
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
            .filter(|case| case.required("id") == root.required("id"))
            .collect();
        let depth = expected
            .iter()
            .map(|case| case.number::<u8>("depth"))
            .max()
            .unwrap_or_else(|| unreachable!("missing staged endgame scores: {root:?}"));
        let go = format!("go depth {depth}");
        let exact = reports(root.required("fen"), "2", &go, true)?;
        let selective = reports(root.required("fen"), "2", &go, false)?;
        assert_eq!(exact, selective, "{}", root.required("id"));
        for case in expected {
            let at_depth: Vec<_> = exact
                .iter()
                .filter(|report| report.depth.to_string() == case.required("depth"))
                .collect();
            let [first, second] = at_depth.as_slice() else {
                unreachable!("expected two variations at this depth: {case:?}");
            };
            assert_eq!(first.movement, case.required("best-move"), "{case:?}");
            assert_eq!(
                first.score,
                endgame_score(case.required("score")),
                "{case:?}"
            );
            assert_eq!(
                second.score,
                endgame_score(case.required("next-best-score")),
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
    let (kind, distance) = score
        .split_once("-in-")
        .unwrap_or_else(|| unreachable!("invalid staged score: {score:?}"));
    let plies: i32 = distance
        .strip_suffix("-plies")
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| unreachable!("invalid mate distance: {score:?}"));
    let mate = if kind == "mated" {
        -plies / 2
    } else {
        (plies + 1) / 2
    };
    format!("mate {mate}")
}

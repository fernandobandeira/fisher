#![cfg(test)]
//! Observe legal completed variations, mate reports, best moves and ponder in UCI.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    process::Command,
    time::Instant,
};

use shakmaty::{CastlingMode, Chess, Position as _, fen::Fen, uci::UciMove};

use crate::{
    Engine, HANG_TIMEOUT, TranscriptIo, bestmove_words, checked_score, principal_variation,
    reference_move, search_info,
};

macro_rules! corpus {
    ($file:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/iteration-19/",
            $file,
            ".tsv"
        ))
    };
}

type StagedCase = BTreeMap<&'static str, &'static str>;

trait StagedField {
    fn field(&self, name: &str) -> &'static str;
}

impl StagedField for StagedCase {
    fn field(&self, name: &str) -> &'static str {
        self.get(name)
            .copied()
            .unwrap_or_else(|| unreachable!("missing staged field"))
    }
}

fn cases(text: &'static str) -> Vec<StagedCase> {
    let mut lines = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let header: Vec<_> = lines
        .next()
        .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"))
        .split('\t')
        .collect();
    let cases: Vec<StagedCase> = lines
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), header.len(), "{line}");
            let case: StagedCase = header.iter().copied().zip(fields).collect();
            assert_eq!(case.len(), header.len(), "duplicate columns");
            case
        })
        .collect();
    assert!(!cases.is_empty(), "missing staged cases");
    cases
}

fn chess(fen: &str) -> io::Result<Chess> {
    fen.parse::<Fen>()
        .map_err(io::Error::other)?
        .into_position(CastlingMode::Standard)
        .map_err(io::Error::other)
}

fn send(engine: &mut Engine, command: &str) -> io::Result<()> {
    engine.send(format!("{command}\n").as_bytes())
}

fn reply(engine: &mut Engine) -> io::Result<String> {
    engine
        .read_reply(Instant::now() + HANG_TIMEOUT)?
        .ok_or_else(|| io::Error::other("fisher closed output"))
}

fn through(engine: &mut Engine, ending: &str) -> io::Result<()> {
    while reply(engine)? != ending {}
    Ok(())
}

struct Transcript {
    reports: Vec<String>,
    best_move: String,
}

fn start() -> io::Result<(Engine, Option<io::PipeReader>)> {
    if option_env!("FISHER_ITERATION_19_MODE_TRACE").is_none() {
        return Ok((Engine::start()?, None));
    }
    let (observations, writer) = io::pipe()?;
    let mut command = Command::new(env!("CARGO_BIN_EXE_fisher"));
    command.current_dir(crate::repository_root()).stderr(writer);
    Ok((Engine::spawn(&mut command)?, Some(observations)))
}

fn check_receiving_mode(
    observed: &[&str],
    (go, multipv, selective): (&str, u8, bool),
    reports: &[String],
) -> io::Result<()> {
    assert!(
        !observed.is_empty(),
        "{go}, MultiPV {multipv}: no receiving mode trace"
    );
    let last_depth = reports
        .last()
        .and_then(|line| search_info(line))
        .and_then(|info| info.depth.parse::<usize>().ok())
        .ok_or_else(|| io::Error::other("no completed depth to match the receiving trace"))?;
    // Each staged node limit refuses a play in the next depth.
    let interrupted = usize::from(go.starts_with("go nodes "));
    assert_eq!(
        observed.len(),
        last_depth + interrupted,
        "{go}, MultiPV {multipv}: trace does not cover each requested receiving depth",
    );
    for (index, &line) in observed.iter().enumerate() {
        assert_eq!(
            line,
            format!("iteration-19 receiver {} {selective}", index + 1),
            "{go}, MultiPV {multipv}: actual receiving SelectiveSearch at depth {}",
            index + 1,
        );
    }
    Ok(())
}

fn check_found_mates(observed: &[&str], reports: &[String], go: &str, multipv: u8) {
    let wire: Vec<_> = reports
        .iter()
        .filter_map(|line| {
            let info = search_info(line).unwrap_or_else(|| unreachable!("invalid report: {line}"));
            let score = mate(info.score)?;
            let full = info
                .full
                .unwrap_or_else(|| unreachable!("incomplete report: {line}"));
            let plies =
                i16::from(distance(score).unwrap_or_else(|| unreachable!("invalid mate: {line}")));
            let signed_plies = plies * score.signum();
            Some(format!(
                "iteration-19 mate {} {} {signed_plies}",
                info.depth, full.multipv
            ))
        })
        .collect();
    assert_eq!(
        observed, wire,
        "{go}, MultiPV {multipv}: mate reports differ from actual search results"
    );
}

fn play(fen: &str, go: &str, multipv: u8, selective: bool) -> io::Result<Transcript> {
    let (mut engine, observations) = start()?;
    let observations = observations.map(|mut pipe| {
        std::thread::spawn(move || {
            let mut observed = String::new();
            pipe.read_to_string(&mut observed)?;
            Ok::<_, io::Error>(observed)
        })
    });
    send(&mut engine, "uci")?;
    through(&mut engine, "uciok")?;
    send(
        &mut engine,
        &format!("setoption name SelectiveSearch value {selective}"),
    )?;
    send(
        &mut engine,
        &format!("setoption name MultiPV value {multipv}"),
    )?;
    send(&mut engine, "isready")?;
    through(&mut engine, "readyok")?;
    send(&mut engine, &format!("position fen {fen}"))?;
    send(&mut engine, go)?;
    let mut reports = Vec::new();
    let best_move = loop {
        let line = reply(&mut engine)?;
        if line.starts_with("bestmove ") {
            break line;
        }
        assert!(line.starts_with("info depth "), "unexpected reply: {line}");
        reports.push(line);
    };
    send(&mut engine, "quit")?;
    assert!(
        engine.read_reply(Instant::now() + HANG_TIMEOUT)?.is_none(),
        "output after bestmove"
    );
    engine.wait_for_success(HANG_TIMEOUT)?;
    if let Some(observations) = observations {
        let observed = observations
            .join()
            .map_err(|_| io::Error::other("search observation failed"))??;
        let (mates, receivers): (Vec<_>, Vec<_>) = observed
            .lines()
            .partition(|line| line.starts_with("iteration-19 mate "));
        check_receiving_mode(&receivers, (go, multipv, selective), &reports)?;
        check_found_mates(&mates, &reports, go, multipv);
    }
    Ok(Transcript { reports, best_move })
}

fn distance(mate: i16) -> Option<u8> {
    let plies = 2 * u32::from(mate.unsigned_abs()) - u32::from(mate > 0);
    u8::try_from(plies).ok().filter(|&plies| plies > 0)
}

fn mate(score: &str) -> Option<i16> {
    score.strip_prefix("mate ").map(|mate| {
        mate.parse()
            .unwrap_or_else(|_| unreachable!("valid iteration 19 transcript or staged case"))
    })
}

fn drawn_below_root(game: &[Chess]) -> bool {
    principal_variation::drawn_by_rule(game)
        || principal_variation::second_occurrence_after_root(game, 0)
}

fn bounded_mate(history: &mut Vec<Chess>, attacker_to_move: bool, remaining: u8) -> bool {
    let board = history
        .last()
        .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"));
    if board.is_checkmate() {
        return !attacker_to_move;
    }
    if remaining == 0 || drawn_below_root(history) {
        return false;
    }
    let children: Vec<_> = board
        .legal_moves()
        .into_iter()
        .map(|movement| {
            let mut next = board.clone();
            next.play_unchecked(movement);
            next
        })
        .collect();
    if children.is_empty() {
        return false;
    }
    for next in children {
        history.push(next);
        let wins = bounded_mate(history, !attacker_to_move, remaining - 1);
        history.pop();
        if wins == attacker_to_move {
            return wins;
        }
    }
    !attacker_to_move
}

fn judge(
    root: &Chess,
    answers: &[&StagedCase],
    place: u8,
    movement: &str,
    mate: i16,
) -> io::Result<bool> {
    let bound = distance(mate).ok_or_else(|| io::Error::other(format!("invalid mate {mate}")))?;
    let move_at_root = |name| {
        answers
            .iter()
            .copied()
            .find(|case| case["move"] == name)
            .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"))
    };
    let eligible: Vec<_> = if mate < 0 && place == 1 {
        answers.to_vec()
    } else {
        vec![move_at_root(movement)]
    };
    for case in eligible {
        if case["shortest-plies"] != "-" {
            let actual: i16 = case["shortest-plies"].parse().map_err(io::Error::other)?;
            if actual.signum() != mate.signum() || actual.unsigned_abs() > u16::from(bound) {
                return Ok(false);
            }
        } else if bound <= 6 {
            assert_eq!(case["report"], "none-6");
            return Ok(false);
        } else {
            if bound > 10 {
                return Err(io::Error::other(format!(
                    "indeterminate mate {mate} at {}",
                    case["root"]
                )));
            }
            let mut reply = root.clone();
            reply.play_unchecked(
                reference_move(root, case["move"]).unwrap_or_else(|| {
                    unreachable!("valid iteration 19 transcript or staged case")
                }),
            );
            if !bounded_mate(&mut vec![root.clone(), reply], mate < 0, bound - 1) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn root_moves(board: &Chess, cases: &[&StagedCase]) -> BTreeSet<String> {
    let legal: BTreeSet<_> = board
        .legal_moves()
        .iter()
        .map(|movement| UciMove::from_move(*movement, CastlingMode::Standard).to_string())
        .collect();
    assert_eq!(
        legal,
        cases.iter().map(|case| case["move"].to_owned()).collect(),
        "staged root moves and legal moves differ"
    );
    legal
}

#[test]
fn the_mate_judge_matches_staged_proofs_for_wins_losses_and_lower_places() -> io::Result<()> {
    let proofs = cases(corpus!("root-mates"));
    for claim in cases(corpus!("claims")) {
        let answers: Vec<_> = proofs
            .iter()
            .filter(|case| case["root"] == claim.field("root"))
            .collect();
        let board = chess(
            answers
                .first()
                .unwrap_or_else(|| unreachable!("staged moves"))
                .field("fen"),
        )?;
        drop(root_moves(&board, &answers));
        let number = mate(claim.field("report")).unwrap();
        assert_eq!(
            judge(
                &board,
                &answers,
                claim.field("place").parse().map_err(io::Error::other)?,
                claim.field("move"),
                number
            )?,
            claim.field("verdict") == "true",
            "{claim:?}",
        );
    }
    Ok(())
}

#[derive(Debug, Eq, PartialEq)]
struct Finished<'a> {
    depth: u8,
    nodes: u64,
    first: Vec<&'a str>,
    score: &'a str,
}

fn finished<'a>(
    position: &Chess,
    transcript: &'a Transcript,
    variations: u8,
    answers: &[&StagedCase],
    id: &str,
) -> io::Result<Finished<'a>> {
    let mut depths: BTreeMap<u8, Vec<_>> = BTreeMap::new();
    let mut earlier_depth = 1;
    let mut previous_nodes = 0;
    for line in &transcript.reports {
        let info = search_info(line)
            .filter(|info| info.valid(false))
            .unwrap_or_else(|| unreachable!("{id}: {line}"));
        checked_score(info.score).map_err(|error| io::Error::other(format!("{id}: {error}")))?;
        let depth = info.depth.parse().map_err(io::Error::other)?;
        let nodes = info.nodes.parse().map_err(io::Error::other)?;
        assert!(
            depth == earlier_depth || depth == earlier_depth + 1,
            "{id}: out-of-order depth {depth}"
        );
        assert!(nodes >= previous_nodes, "{id}: node count went backwards");
        (earlier_depth, previous_nodes) = (depth, nodes);
        let full = info
            .full
            .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"));
        let at_depth = depths.entry(depth).or_default();
        assert_eq!(
            usize::from(full.multipv),
            at_depth.len() + 1,
            "{id}: place sequence"
        );
        let moves: Vec<_> = full.pv.split_ascii_whitespace().collect();
        assert!(!moves.is_empty(), "{id}: empty variation");
        check_variation(
            position,
            answers,
            &moves,
            full.multipv,
            info.score,
            (id, line),
        )?;
        at_depth.push(Finished {
            depth,
            nodes,
            first: moves,
            score: info.score,
        });
    }

    check_places(
        &depths,
        usize::from(variations).min(position.legal_moves().len()),
        id,
    );
    let (_, places) = depths
        .pop_last()
        .unwrap_or_else(|| unreachable!("{id}: missing last depth"));
    let first = places
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"));
    let best = bestmove_words(&transcript.best_move)
        .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"));
    assert_eq!(
        best,
        (
            *first
                .first
                .first()
                .unwrap_or_else(|| unreachable!("recorded entry or move")),
            first.first.get(1).copied()
        ),
        "{id}: bestmove and ponder"
    );
    Ok(first)
}

fn check_mate_sessions(selective: bool) -> io::Result<()> {
    let proofs = cases(corpus!("root-mates"));
    for session in cases(corpus!("sessions")) {
        let id = session.field("name");
        let board = chess(session.field("fen"))?;
        let answers: Vec<_> = proofs
            .iter()
            .filter(|case| case["root"] == session.field("root"))
            .collect();
        drop(root_moves(&board, &answers));
        let variations = session.field("multipv").parse().map_err(io::Error::other)?;
        let transcript = play(
            session.field("fen"),
            session.field("go"),
            variations,
            selective,
        )?;
        let last = finished(&board, &transcript, variations, &answers, id)?;
        let cap: u8 = session
            .field("go")
            .split_ascii_whitespace()
            .last()
            .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"))
            .parse()
            .map_err(io::Error::other)?;
        let required: u8 = if session.field("must-finish") == "-" {
            0
        } else {
            session
                .field("must-finish")
                .parse()
                .map_err(io::Error::other)?
        };
        assert!(
            (required..=cap).contains(&last.depth),
            "{id}: wrong stopping depth"
        );
        check_first_proved_stop(&transcript, &session, last.depth, id);
        if last.depth < cap {
            assert_eq!(
                last.score,
                session.field("may-stop-on"),
                "{id}: premature mate stop"
            );
        }
        if !selective && session.field("exact-search-stops-by") != "-" {
            let by: u8 = session
                .field("exact-search-stops-by")
                .parse()
                .map_err(io::Error::other)?;
            assert!(
                last.depth <= by,
                "{id}: the proved exact mate did not stop the search"
            );
        }
    }
    Ok(())
}

#[test]
fn exact_transcripts_prove_mates_and_deliver_legal_variations() -> io::Result<()> {
    check_mate_sessions(false)
}

#[test]
fn selective_transcripts_prove_mates_and_deliver_legal_variations() -> io::Result<()> {
    check_mate_sessions(true)
}

#[test]
fn selective_node_limits_report_only_the_completed_depth_and_ponder() -> io::Result<()> {
    let proofs = cases(corpus!("root-mates"));
    let rows = cases(include_str!("../staged/iteration_20_futility/delivery.tsv"));
    assert_eq!(rows.len(), 20, "retained delivery questions");
    for case in rows {
        let answers: Vec<_> = proofs
            .iter()
            .filter(|proof| proof.field("root") == case.field("root"))
            .collect();
        let transcript = play(case.field("fen"), case.field("go"), 1, true)?;
        let id = case.field("name");
        let last = finished(&chess(case.field("fen"))?, &transcript, 1, &answers, id)?;
        assert_eq!(
            last.depth.to_string(),
            case.field("last-finished-depth"),
            "{id}: last completed depth"
        );
        assert_eq!(
            last.nodes.to_string(),
            case.field("last-reported-nodes"),
            "{id}: nodes at completed depth"
        );
        let control = play(
            case.field("fen"),
            &format!("go depth {}", last.depth),
            1,
            true,
        )?;
        let completed = finished(&chess(case.field("fen"))?, &control, 1, &answers, id)?;
        assert_eq!(
            last, completed,
            "{id}: interrupted result differs from the fresh completed-depth search"
        );
        assert_eq!(
            bestmove_words(&transcript.best_move),
            bestmove_words(&control.best_move),
            "{id}: interrupted bestmove or ponder differs from the fresh completed-depth search",
        );
    }
    Ok(())
}

fn check_variation(
    position: &Chess,
    answers: &[&StagedCase],
    moves: &[&str],
    place: u8,
    score: &str,
    (id, line): (&str, &str),
) -> io::Result<()> {
    let game = replay_variation(position, moves, id, line);
    let reached_mate = game
        .last()
        .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"))
        .is_checkmate();
    let reported_mate = mate(score);
    assert!(
        !reached_mate || reported_mate.is_some(),
        "{id}: checkmating variation requires a mate score: {line}"
    );
    if let Some(number) = reported_mate
        && !answers.is_empty()
    {
        assert_eq!(
            Some(moves.len()),
            distance(number).map(usize::from),
            "{id}: wrong mate length"
        );
        assert!(reached_mate, "{id}: mate variation did not reach checkmate");
        for prefix in 2..game.len() {
            assert!(
                !drawn_below_root(
                    game.get(..prefix)
                        .unwrap_or_else(|| unreachable!("recorded entry or move"))
                ),
                "{id}: mate variation drew"
            );
        }
        assert!(
            judge(
                position,
                answers,
                place,
                moves
                    .first()
                    .unwrap_or_else(|| unreachable!("recorded entry or move")),
                number
            )?,
            "{id}: unproved mate: {line}"
        );
    }
    Ok(())
}

fn replay_variation(position: &Chess, moves: &[&str], id: &str, line: &str) -> Vec<Chess> {
    let mut game = vec![position.clone()];
    for word in moves {
        let mut board = game
            .last()
            .unwrap_or_else(|| unreachable!("valid iteration 19 transcript or staged case"))
            .clone();
        let movement = reference_move(&board, word)
            .unwrap_or_else(|| unreachable!("{id}: illegal variation move {word}: {line}"));
        board.play_unchecked(movement);
        game.push(board);
    }
    game
}

fn check_places(depths: &BTreeMap<u8, Vec<Finished<'_>>>, expected: usize, id: &str) {
    for (index, (&depth, places)) in depths.iter().enumerate() {
        assert_eq!(
            usize::from(depth),
            index + 1,
            "{id}: missing completed depth"
        );
        assert_eq!(places.len(), expected, "{id}: missing or extra places");
        let roots: BTreeSet<_> = places
            .iter()
            .map(|report| {
                *report
                    .first
                    .first()
                    .unwrap_or_else(|| unreachable!("recorded entry or move"))
            })
            .collect();
        assert_eq!(roots.len(), expected, "{id}: repeated root move");
        assert!(
            places.iter().all(|report| report.nodes
                == places
                    .first()
                    .unwrap_or_else(|| unreachable!("recorded entry or move"))
                    .nodes),
            "{id}: one completed count per depth"
        );
    }
}

fn check_first_proved_stop(transcript: &Transcript, session: &StagedCase, last: u8, id: &str) {
    let Some((limit, _)) = session
        .field("go")
        .strip_prefix("go mate ")
        .and_then(|rest| rest.split_once(' '))
    else {
        return;
    };
    let limit = limit
        .parse::<u16>()
        .unwrap_or_else(|_| unreachable!("invalid staged mate limit"));
    let stopping = transcript
        .reports
        .iter()
        .filter_map(|line| search_info(line))
        .find(|info| {
            info.full.as_ref().is_some_and(|full| full.multipv == 1)
                && mate(info.score).is_some_and(|mate| mate.unsigned_abs() <= limit)
        });
    if let Some(stopping) = stopping {
        assert_eq!(
            stopping.depth,
            last.to_string(),
            "{id}: the first proved mate did not stop the search"
        );
    }
}

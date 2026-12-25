#![cfg(test)]

use std::{collections::BTreeMap, fmt::Write as _, io, time::Instant};

use super::{Engine, HANG_TIMEOUT, TranscriptIo, run_transcript_with_observer, search_info};

const CASES: &str =
    include_str!("../../../../verification/expectations/ranked-root-memory/sessions.tsv");

#[derive(Clone, Default)]
struct Session {
    transcript: String,
    moves: Vec<Option<&'static str>>,
}

fn sessions() -> io::Result<BTreeMap<&'static str, Session>> {
    let mut sessions: BTreeMap<&str, Session> = BTreeMap::new();
    let mut count = 0;
    for line in CASES.lines().filter(|line| !line.starts_with('#')).skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, _, step, record, text, _, movement] = fields.as_slice() else {
            return Err(io::Error::other(format!("invalid staged row: {line}")));
        };
        let session = sessions.entry(name).or_default();
        let index = step.parse::<usize>().map_err(io::Error::other)?;
        assert_eq!(
            session.transcript.lines().count() + 1,
            index,
            "{name}: step"
        );
        match *record {
            "send" => writeln!(&mut session.transcript, "> {text}"),
            "expect" => {
                session
                    .moves
                    .push(text.ends_with(" pv {pv}").then_some(*movement));
                writeln!(&mut session.transcript, "< {text}")
            }
            _ => return Err(io::Error::other(format!("invalid staged row: {line}"))),
        }
        .map_err(io::Error::other)?;
        count += 1;
    }
    assert_eq!(count, 418);
    assert_eq!(sessions.len(), 30);
    for session in sessions.values_mut() {
        session.transcript.push_str("> quit\n! exit\n");
    }
    Ok(sessions)
}

fn after_handshake() -> io::Result<Engine> {
    let mut engine = Engine::start_exact()?;
    engine.send(b"uci\n")?;
    let deadline = Instant::now() + HANG_TIMEOUT;
    while let Some(reply) = engine.read_reply(deadline)? {
        if reply == "uciok" {
            return Ok(engine);
        }
    }
    Err(io::Error::other("missing uciok"))
}

fn play(name: &str, session: &Session) -> io::Result<Vec<String>> {
    let mut replies = Vec::new();
    run_transcript_with_observer(
        name,
        &session.transcript,
        HANG_TIMEOUT,
        after_handshake,
        |reply| {
            replies.push(reply.to_owned());
        },
    )?;
    assert_eq!(replies.len(), session.moves.len(), "{name}: reply count");
    for (reply, expected) in replies.iter().zip(&session.moves) {
        if let Some(expected) = expected {
            let actual = search_info(reply)
                .and_then(|info| info.full)
                .and_then(|full| full.pv.split_whitespace().next());
            if actual != Some(*expected) {
                return Err(io::Error::other(format!(
                    "{name}: expected open PV to start with {expected}, got {reply}"
                )));
            }
        }
    }
    Ok(replies)
}

#[test]
fn the_ranked_root_memory_sessions_match_every_record_and_open_move() -> io::Result<()> {
    let mut failures = Vec::new();
    for (name, session) in sessions()? {
        if let Err(error) = play(name, &session) {
            failures.push(error.to_string());
        }
    }
    if !failures.is_empty() {
        return Err(io::Error::other(failures.join("\n")));
    }
    Ok(())
}

fn final_nodes(replies: &[String], depth: &str) -> io::Result<Vec<u64>> {
    let mut finished = Vec::new();
    let mut nodes = None;
    for reply in replies {
        if let Some(info) = search_info(reply)
            && info.depth == depth
            && info.full.is_some_and(|full| full.multipv == 1)
        {
            assert!(nodes.is_none(), "duplicate finished depth {depth}");
            nodes = Some(info.nodes.parse().map_err(io::Error::other)?);
        }
        if reply.starts_with("bestmove ") {
            finished.push(
                nodes
                    .take()
                    .ok_or_else(|| io::Error::other("missing finished depth"))?,
            );
        }
    }
    Ok(finished)
}

#[test]
fn a_go_keeps_compatible_scores_when_tables_are_disabled() -> io::Result<()> {
    let cases = sessions()?;
    let mut counts = Vec::new();
    for form in ["control-no-tables-retained", "control-no-tables-cleared"] {
        let session = cases
            .get(form)
            .ok_or_else(|| io::Error::other("missing no-tables control"))?;
        let replies = play(form, session)?;
        let finished = final_nodes(&replies, "2")?;
        let [_, receiving] = finished.as_slice() else {
            return Err(io::Error::other("missing second go"));
        };
        counts.push(*receiving);
    }
    let [retained, cleared] = counts.as_slice() else {
        return Err(io::Error::other("missing no-tables comparison"));
    };
    assert!(
        retained < cleared,
        "same-state no-tables retention: {retained} >= {cleared}"
    );
    Ok(())
}

struct TableSeed<'a> {
    setup: &'a str,
    first: &'a str,
    clear_reply: &'a str,
    depth: &'a str,
    setup_moves: &'a [Option<&'static str>],
    first_moves: &'a [Option<&'static str>],
}

impl<'a> TableSeed<'a> {
    fn from_session(seed: &'a Session) -> io::Result<Self> {
        let missing = || io::Error::other("missing merged table seed");
        let (setup, searches) = seed
            .transcript
            .split_once("> position fen ")
            .ok_or_else(missing)?;
        let (first, _) = searches.split_once("> position fen ").ok_or_else(missing)?;
        let (_, clear_reply) = setup.split_once("> ucinewgame\n").ok_or_else(missing)?;
        let depth = first
            .lines()
            .find_map(|line| line.strip_prefix("> go depth "))
            .and_then(|go| go.split_whitespace().next())
            .ok_or_else(missing)?;
        let setup_replies = setup.lines().filter(|line| line.starts_with("< ")).count();
        let first_replies = first.lines().filter(|line| line.starts_with("< ")).count();
        let setup_moves = seed.moves.get(..setup_replies).ok_or_else(missing)?;
        let first_moves = seed
            .moves
            .get(setup_replies..setup_replies + first_replies)
            .ok_or_else(missing)?;
        Ok(Self {
            setup,
            first,
            clear_reply,
            depth,
            setup_moves,
            first_moves,
        })
    }

    fn retained_and_cleared(&self, between: Option<&Self>) -> Session {
        let Self {
            setup,
            first,
            clear_reply,
            setup_moves,
            first_moves,
            ..
        } = self;
        let mut transcript = format!("{setup}> position fen {first}");
        let mut moves = setup_moves.to_vec();
        moves.extend_from_slice(first_moves);
        if let Some(seed) = between {
            assert_eq!(
                setup, &seed.setup,
                "the two seeds must use the same catalog and options"
            );
            transcript.push_str("> position fen ");
            transcript.push_str(seed.first);
            moves.extend_from_slice(seed.first_moves);
        }
        transcript.push_str("> position fen ");
        transcript.push_str(first);
        transcript.push_str("> ucinewgame\n");
        transcript.push_str(clear_reply);
        transcript.push_str("> position fen ");
        transcript.push_str(first);
        transcript.push_str("> quit\n! exit\n");
        let clear_replies = clear_reply
            .lines()
            .filter(|line| line.starts_with("< "))
            .count();
        moves.extend_from_slice(first_moves);
        moves.extend(std::iter::repeat_n(None, clear_replies));
        moves.extend_from_slice(first_moves);
        Session { transcript, moves }
    }
}

#[test]
fn a_go_keeps_compatible_scores_when_tables_are_loaded() -> io::Result<()> {
    let cases = sessions()?;
    for form in ["reverse-retained", "c2-retained"] {
        let seed = cases
            .get(form)
            .ok_or_else(|| io::Error::other("missing table seed"))?;
        let seed = TableSeed::from_session(seed)?;
        let replies = play(form, &seed.retained_and_cleared(None))?;
        let counts = final_nodes(&replies, seed.depth)?;
        let [first, retained, cleared] = counts.as_slice() else {
            return Err(io::Error::other(
                "missing first, retained and cleared searches",
            ));
        };
        assert_eq!(first, cleared, "{form}: cleared searches disagree");
        assert!(
            retained < cleared,
            "{form}: loaded-table retention: {retained} >= {cleared}"
        );
    }
    Ok(())
}

fn retains_scores_across_a_ranked_root_transition(first: &str, between: &str) -> io::Result<()> {
    let cases = sessions()?;
    let lookup = |form| {
        cases
            .get(form)
            .ok_or_else(|| io::Error::other("missing merged transition seed"))
            .and_then(TableSeed::from_session)
    };
    let (a, b) = (lookup(first)?, lookup(between)?);
    let replies = play(first, &a.retained_and_cleared(Some(&b)))?;
    let searches: Vec<_> = replies
        .split_inclusive(|line| line.starts_with("bestmove "))
        .collect();
    let [
        first_replies,
        between_replies,
        retained_replies,
        cleared_replies,
    ] = searches.as_slice()
    else {
        return Err(io::Error::other(
            "missing searches in the transition sequence",
        ));
    };
    let nodes = |replies, depth| -> io::Result<u64> {
        let counts = final_nodes(replies, depth)?;
        let [count] = counts.as_slice() else {
            return Err(io::Error::other("expected one finished search"));
        };
        Ok(*count)
    };
    let first_nodes = nodes(first_replies, a.depth)?;
    let _between = nodes(between_replies, b.depth)?;
    let retained = nodes(retained_replies, a.depth)?;
    let cleared = nodes(cleared_replies, a.depth)?;
    assert_eq!(
        first_nodes, cleared,
        "{first}: cleared searches across transition disagree"
    );
    assert!(
        retained < cleared,
        "{first}: ranked-root transition retention: {retained} >= {cleared}"
    );
    Ok(())
}

#[test]
fn retains_scores_after_an_unranked_ranked_unranked_sequence() -> io::Result<()> {
    retains_scores_across_a_ranked_root_transition("reverse-retained", "c2-retained")
}

#[test]
fn retains_scores_after_a_ranked_unranked_ranked_sequence() -> io::Result<()> {
    retains_scores_across_a_ranked_root_transition("c2-retained", "reverse-retained")
}

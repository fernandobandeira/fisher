use std::{
    collections::HashSet,
    io,
    iter::Peekable,
    sync::{Arc, mpsc},
};

use super::{A, B, Report, Script, Session, receive, wait_for_interrupt};

const REPLAYS: &str = include_str!("../../../../test-data/pondering-replays.tsv");
const SCHEDULE_COUNT: usize = 24;
const TERMINAL: &str = "position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1";

enum Search {
    FinitePonder { reported: bool },
    Other,
}

impl Search {
    fn from_go(go: &str) -> Self {
        let mut tokens = go.split_ascii_whitespace();
        if tokens.clone().any(|token| token == "ponder") && !tokens.any(|token| token == "infinite")
        {
            Self::FinitePonder { reported: false }
        } else {
            Self::Other
        }
    }
}

#[test]
fn model_schedules_meet_the_session_rules() -> io::Result<()> {
    let replays: Vec<_> = REPLAYS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(replays.len(), SCHEDULE_COUNT, "incorrect replay count");
    assert_eq!(
        replays.iter().collect::<HashSet<_>>().len(),
        SCHEDULE_COUNT,
        "duplicate replay schedules"
    );
    for schedule in replays {
        replay(schedule).map_err(|error| io::Error::other(format!("{schedule}: {error}")))?;
    }
    Ok(())
}

fn replay(schedule: &'static str) -> io::Result<()> {
    let (started, searches) = mpsc::channel();
    let (mut session, script) = Script::start_observed(move |request| {
        drop(started.send(Arc::clone(&request.interrupt)));
    });
    session.command(A)?;
    let mut steps = schedule.split('\t').peekable();
    let mut go_commands = 0;
    let mut search = None;
    let mut held_release = Ok(());
    while let Some(step) = steps.next() {
        match step {
            "@report" => {
                script.report(Report::BestMove)?;
                if let Some(Search::FinitePonder { reported }) = &mut search {
                    *reported = true;
                }
            }
            "@depth" => script.report(Report::Depth)?,
            "@position" => session.command(B)?,
            "@terminal" => session.command(TERMINAL)?,
            "@eof" => {
                let final_report = match steps.next() {
                    None => false,
                    Some("@report") if steps.next().is_none() => true,
                    _ => {
                        return Err(io::Error::other(
                            "EOF may be followed only by a final @report",
                        ));
                    }
                };
                if final_report && go_commands != 1 {
                    return Err(io::Error::other("EOF before a report needs exactly one go"));
                }
                session.eof();
                if final_report {
                    // EOF has no reader acknowledgement. Wait until it interrupts
                    // the one search in this schedule before sending the report.
                    let interrupt = receive(&searches)?;
                    wait_for_interrupt(&interrupt);
                    script.report(Report::BestMove)?;
                }
            }
            "isready" => {
                if ready(&session)? != 0 {
                    search = None;
                }
            }
            "ponderhit" => {
                session.command(step)?;
                held_release =
                    held_release.and(observe_ponderhit(&session, &mut search, &mut steps));
            }
            "stop" => {
                session.command(step)?;
                search = None;
            }
            "quit" => session.command(step)?,
            go if go == "go" || go.starts_with("go ") => {
                go_commands += 1;
                session.command(go)?;
                // An outstanding search keeps its original go when a busy go is rejected.
                search.get_or_insert_with(|| Search::from_go(go));
            }
            _ => return Err(io::Error::other(format!("unknown replay step {step:?}"))),
        }
    }
    // The staged checker judges the complete session before the added ordering assertion.
    session.finish()?;
    held_release
}

fn ready(session: &Session) -> io::Result<usize> {
    session.command("isready")?;
    let mut bestmoves = 0;
    loop {
        let reply = session.reply()?;
        if reply == "readyok\n" {
            return Ok(bestmoves);
        }
        bestmoves += usize::from(reply.starts_with("bestmove "));
    }
}

fn observe_ponderhit(
    session: &Session,
    search: &mut Option<Search>,
    steps: &mut Peekable<impl Iterator<Item = &'static str>>,
) -> io::Result<()> {
    let Some(Search::FinitePonder { reported }) = *search else {
        return Ok(());
    };
    *search = Some(Search::Other);
    if !reported {
        return Ok(());
    }
    // As in holds_the_move_when_a_limit_is_reached_while_pondering, a hit on
    // a reported finite move releases it before the next command's reply.
    let (boundary, observed) = if steps.next_if_eq(&"isready").is_some() {
        ("readyok", ready(session))
    } else {
        (
            "quit",
            session
                .reply()
                .map(|reply| usize::from(reply.starts_with("bestmove "))),
        )
    };
    match observed {
        Ok(1) => {
            *search = None;
            Ok(())
        }
        Ok(count) => Err(io::Error::other(format!(
            "expected one held bestmove after ponderhit before {boundary}, observed {count}"
        ))),
        Err(error) => Err(io::Error::other(format!(
            "did not observe held bestmove after ponderhit before {boundary} ({error})"
        ))),
    }
}

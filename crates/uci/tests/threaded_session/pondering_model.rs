use std::{
    collections::HashSet,
    io,
    sync::{Arc, mpsc},
};

use super::{A, B, Report, Script, receive, wait_for_interrupt};

const REPLAYS: &str = include_str!("../../../../test-data/pondering-replays.tsv");
const SCHEDULE_COUNT: usize = 24;
const TERMINAL: &str = "position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1";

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
    let mut steps = schedule.split('\t');
    let mut go_commands = 0;
    while let Some(step) = steps.next() {
        match step {
            "@report" => script.report(Report::BestMove)?,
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
                session.command(step)?;
                // A reply before readyok reaches the record before the next command.
                // Session::finish applies the independently staged session rules.
                while session.reply()? != "readyok\n" {}
            }
            "ponderhit" | "stop" | "quit" => session.command(step)?,
            go if go == "go" || go.starts_with("go ") => {
                go_commands += 1;
                session.command(go)?;
            }
            _ => return Err(io::Error::other(format!("unknown replay step {step:?}"))),
        }
    }
    session.finish().map(drop)
}

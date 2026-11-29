//! Staged by fisher-2ha.1 on 2026-11-29: the session checker run over the
//! real session with `go ponder` and `ponderhit` (fisher-8ie rules 2 as
//! amended, 11 and 12, and rules 1, 3, 8 and 9 applied to pondering; D107,
//! D108). Nothing declares this module yet. fisher-2ha.5 activates it with
//! `#[path = "staged/pondering.rs"] mod pondering;` in `threaded_session.rs`
//! and changes nothing else in it, apart from what the exports of D112
//! force (see expectations/pondering/README.md, Activation).
//!
//! Waits for: a session that holds the move after `go ponder` until
//! `ponderhit` or `stop` (fisher-2ha.5). The tests drive `uci::run_session`
//! through the scripted search of `threaded_session.rs`, which knows
//! nothing of pondering: it reports when the test tells it to, so a report
//! of `BestMove` stands for a limit reached while pondering. While pondering
//! no limit of time ends a search, and a bare `go ponder` searches to the
//! default depth of 4 (D28, D112), so a go whose scripted search may report
//! `BestMove` at any depth carries a node limit, which the checker reads
//! (`nodes 1`); the scripted search ignores it.
//!
//! The planted copy of D108, which releases the move when a limit is
//! reached while pondering, must fail
//! `holds_the_move_when_a_limit_is_reached_while_pondering` and the
//! sequences below. Today's session is that copy: it answers `go ponder` as
//! `go`. The other copies fisher-2ha.5 must show failing are listed in the
//! README.

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Instant,
};

use deepening::SearchReport;

use super::{A, B, Report, Script, Session, Step, expect_depths, receive};

const TERMINAL: &str = "position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1";

#[test]
fn holds_the_move_when_a_limit_is_reached_while_pondering() -> io::Result<()> {
    let (session, script) = Script::start();
    session.command(A)?;
    session.command("go ponder depth 2")?;
    script.report(Report::Depth)?;
    script.report(Report::Depth)?;
    script.report(Report::BestMove)?;
    expect_depths(&session, 2)?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("ponderhit")?;
    assert_eq!(session.reply()?, "bestmove h8g8\n");
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

#[test]
fn stop_during_pondering_releases_once_then_accepts_position_and_go() -> io::Result<()> {
    // The session a GUI sends after a wrong guess (rules 1, 3 and 8).
    let (session, script) = Script::start();
    for command in [A, "go ponder", "stop", B, "go", "quit"] {
        session.command(command)?;
    }
    script.report(Report::BestMove)?;
    script.report(Report::BestMove)?;
    assert_eq!(session.finish()?, ["bestmove h8g8\n", "bestmove h8h7\n"]);
    Ok(())
}

#[test]
fn a_position_with_no_legal_move_holds_0000_while_pondering() -> io::Result<()> {
    let (session, script) = Script::start();
    session.command(TERMINAL)?;
    session.command("go ponder")?;
    script.report(Report::BestMove)?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("ponderhit")?;
    assert_eq!(session.reply()?, "bestmove 0000\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

#[test]
fn ponderhit_leaves_go_ponder_infinite_held_until_stop() -> io::Result<()> {
    let (session, script) = Script::start();
    session.command(A)?;
    session.command("go nodes 1 ponder infinite")?;
    script.report(Report::BestMove)?;
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("stop")?;
    assert_eq!(session.reply()?, "bestmove h8g8\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

#[test]
fn ponderhit_during_go_infinite_changes_nothing() -> io::Result<()> {
    go_infinite_ignores_ponderhit(false)
}

#[test]
fn ponderhit_during_go_infinite_changes_nothing_with_ponder_true() -> io::Result<()> {
    go_infinite_ignores_ponderhit(true)
}

fn go_infinite_ignores_ponderhit(ponder: bool) -> io::Result<()> {
    let (session, script) = Script::start();
    if ponder {
        session.command("setoption name Ponder value true")?;
    }
    session.command(A)?;
    session.command("go infinite")?;
    script.report(Report::BestMove)?;
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("stop")?;
    assert_eq!(session.reply()?, "bestmove h8g8\n");
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

#[test]
fn ponderhit_during_a_finite_real_search_does_not_interrupt_it() -> io::Result<()> {
    let (started, hold) = mpsc::channel();
    let (resume, released) = mpsc::channel();
    let session = Session::start(move |game, request, report| {
        assert!(started.send(()).is_ok());
        assert!(receive(&released).is_ok());
        assert!(!request.interrupt.load(Ordering::Relaxed));
        deepening::search(game, request, report);
    });
    session.command(A)?;
    session.command("go depth 2")?;
    receive(&hold)?;
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    resume.send(()).map_err(io::Error::other)?;
    expect_depths(&session, 2)?;
    // The checker reads the ponder move of D106, if any, in finish().
    assert!(session.reply()?.starts_with("bestmove h8g8"));
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

// Rule 11: after ponderhit the search is the one its go would have been, so
// a ponder search held before its limit goes on to that limit. A session
// that sets the interrupt at ponderhit (`ponderhit` acting as `stop`)
// releases the depth-1 move instead. Every other staged ponderhit under go
// ponder arrives after a limit was reached, after the time passed, or under
// infinite, so only these tests see that copy in a real search. The time
// limits are generous: 60 s of `movetime`, and Black's clock of 600 s,
// which gives 600 / 30 = 20 s for the move (D50). No depth limit ends those
// two, so the test stops them once depth 2 shows the search went on.
#[test]
fn ponderhit_during_a_finite_ponder_search_does_not_cut_it_short() -> io::Result<()> {
    search_held_after_depth_one_continues_after_ponderhit("go ponder depth 3", Some(3))
}

// The same with a limit of time. The checker cannot tell a release after
// ponderhit from expiry when the go has a time limit, so a session that
// sets the interrupt at ponderhit only when a time limit is present passes
// the depth case and the checker, and fails these.
#[test]
fn ponderhit_during_a_ponder_search_with_movetime_does_not_cut_it_short() -> io::Result<()> {
    search_held_after_depth_one_continues_after_ponderhit("go ponder movetime 60000", None)
}

#[test]
fn ponderhit_during_a_ponder_search_on_the_clock_does_not_cut_it_short() -> io::Result<()> {
    // Position A has Black to move, so Black's clock sets the time (D51).
    search_held_after_depth_one_continues_after_ponderhit(
        "go ponder wtime 600000 btime 600000",
        None,
    )
}

/// Holds the real search after depth 1, sends `ponderhit` and `isready`,
/// reads `readyok`, requires the interrupt still clear, then resumes and
/// requires depth 2. A `go` with `last_depth` runs to it; any other `go` is
/// stopped after depth 2.
fn search_held_after_depth_one_continues_after_ponderhit(
    go: &'static str,
    last_depth: Option<u8>,
) -> io::Result<()> {
    let (session, interrupt, resume) = search_held_after_depth_one(go)?;
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    assert!(
        !interrupt.load(Ordering::Relaxed),
        "{go}: ponderhit set the interrupt"
    );
    resume.send(()).map_err(io::Error::other)?;
    for depth in 2..=last_depth.unwrap_or(2) {
        let reply = session.reply()?;
        assert!(
            reply.starts_with(&format!("info depth {depth} ")),
            "{go}: {reply}"
        );
    }
    let reply = if last_depth.is_some() {
        session.reply()?
    } else {
        stop_and_read_bestmove(&session)?
    };
    // The checker reads the ponder move of D106, if any, in finish().
    assert!(reply.starts_with("bestmove h8g8"), "{go}: {reply}");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

/// Starts `go` from position A on the real search and holds the search once
/// depth 1 is reported. Returns the session, the search's interrupt, and
/// the sender that lets the search go on.
fn search_held_after_depth_one(
    go: &'static str,
) -> io::Result<(Session, Arc<AtomicBool>, mpsc::Sender<()>)> {
    let (first_depth, hold) = mpsc::channel();
    let (resume, released) = mpsc::channel();
    let session = Session::start(move |game, request, report| {
        let interrupt = Arc::clone(&request.interrupt);
        deepening::search(game, request, &mut |event| {
            let depth_one =
                matches!(&event, SearchReport::FinishedDepth(depth) if depth.depth == 1);
            report(event);
            if depth_one {
                assert!(first_depth.send(Arc::clone(&interrupt)).is_ok());
                assert!(receive(&released).is_ok());
            }
        });
    });
    session.command(A)?;
    session.command(go)?;
    let interrupt = receive(&hold)?;
    assert!(session.reply()?.starts_with("info depth 1 "));
    Ok((session, interrupt, resume))
}

/// Sends `stop` and returns the first reply that is not a searched `info`.
fn stop_and_read_bestmove(session: &Session) -> io::Result<String> {
    session.command("stop")?;
    loop {
        let reply = session.reply()?;
        if !reply.starts_with("info depth ") {
            return Ok(reply);
        }
    }
}

#[test]
fn quit_and_end_of_input_during_pondering_release_the_move_then_exit() -> io::Result<()> {
    for quit in [true, false] {
        let (mut session, script) = Script::start();
        session.command(A)?;
        session.command("go nodes 1 ponder")?;
        script.report(Report::BestMove)?;
        session.command("isready")?;
        assert_eq!(session.reply()?, "readyok\n");
        if quit {
            session.command("quit")?;
        } else {
            session.eof();
        }
        assert_eq!(session.finish()?, ["bestmove h8g8\n"]);
    }
    Ok(())
}

#[test]
fn position_go_and_setoption_are_rejected_during_pondering() -> io::Result<()> {
    let (session, script) = Script::start();
    session.command(A)?;
    session.command("go nodes 1 ponder")?;
    script.report(Report::BestMove)?;
    for (command, rejection) in [
        (B, "position"),
        ("go", "go"),
        ("go ponder", "go"),
        ("setoption name MultiPV value 2", "setoption"),
        ("setoption name Ponder value true", "setoption"),
    ] {
        session.command(command)?;
        assert_eq!(
            session.reply()?,
            format!("info string {rejection} rejected: waiting for stop\n")
        );
    }
    session.command("ponderhit")?;
    assert_eq!(session.reply()?, "bestmove h8g8\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

const PONDER_ALPHABET: [Step; 11] = [
    Step::Command(B),
    Step::Command("go nodes 1"),
    Step::Command("go nodes 1 ponder"),
    Step::Command("go nodes 1 ponder infinite"),
    Step::Command("ponderhit"),
    Step::Command("stop"),
    Step::Command("isready"),
    Step::Command("quit"),
    Step::Eof,
    Step::Report(Report::Depth),
    Step::Report(Report::BestMove),
];

/// What keeps a scripted search's move from being sent when it reports
/// `BestMove`: nothing, pondering, infinite, or both (rules 2 and 11).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hold {
    Nothing,
    Ponder,
    Infinite,
    PonderInfinite,
}

impl Hold {
    fn ponderhit(self) -> Self {
        match self {
            Self::Ponder => Self::Nothing,
            Self::PonderInfinite => Self::Infinite,
            Self::Nothing | Self::Infinite => self,
        }
    }
}

// Tracks which scripted reports can run, as `ScriptSearch` does for the
// alphabet without pondering. A go queued behind a stop cannot receive a
// scripted report until the first search reports its best move.
enum PonderScript {
    Idle,
    Running(Hold),
    Held(Hold),
}

impl PonderScript {
    fn command(&mut self, command: &str) {
        *self = match (&*self, command) {
            (Self::Idle, "go nodes 1") | (Self::Running(_), "stop") => Self::Running(Hold::Nothing),
            (Self::Idle, "go nodes 1 ponder") => Self::Running(Hold::Ponder),
            (Self::Idle, "go nodes 1 ponder infinite") => Self::Running(Hold::PonderInfinite),
            (Self::Running(hold), "ponderhit") => Self::Running(hold.ponderhit()),
            (Self::Held(_), "stop") => Self::Idle,
            (Self::Held(hold), "ponderhit") => Self::reported(hold.ponderhit()),
            _ => return,
        };
    }

    fn report(&mut self, script: &Script, report: Report) -> io::Result<()> {
        let Self::Running(hold) = *self else {
            return Ok(());
        };
        script.report(report)?;
        if matches!(report, Report::BestMove) {
            *self = Self::reported(hold);
        }
        Ok(())
    }

    /// The state once the search has reported `BestMove`.
    const fn reported(hold: Hold) -> Self {
        match hold {
            Hold::Nothing => Self::Idle,
            Hold::Ponder | Hold::Infinite | Hold::PonderInfinite => Self::Held(hold),
        }
    }
}

fn play_short_pondering_session(steps: impl Iterator<Item = Step>) -> io::Result<()> {
    let (mut session, script) = Script::start();
    let mut search = PonderScript::Idle;
    let mut exiting = false;
    for step in steps.chain(std::iter::once(Step::Eof)) {
        match step {
            Step::Command(command) if !exiting => {
                session.command(command)?;
                exiting = command == "quit";
                search.command(command);
            }
            Step::Eof if !exiting => {
                session.eof();
                exiting = true;
            }
            Step::Report(Report::Depth) => {
                for _ in 0..3 {
                    search.report(&script, Report::Depth)?;
                }
            }
            Step::Report(Report::BestMove) => search.report(&script, Report::BestMove)?,
            Step::Command(_) | Step::Eof => {}
        }
    }
    drop(script);
    session.finish().map(drop)
}

// The deterministic regression that the deferred row for generated command
// sequences asks for first (D108): every sequence of up to four steps.
#[test]
fn checks_every_sequence_with_pondering_up_to_four_steps() -> io::Result<()> {
    let started = Instant::now();
    let mut session_count = 0;
    for length in 0..=4 {
        for sequence in 0..PONDER_ALPHABET.len().pow(length) {
            let mut index = sequence;
            let steps = (0..length).map(|_| {
                let step = PONDER_ALPHABET.get(index % PONDER_ALPHABET.len()).copied();
                index /= PONDER_ALPHABET.len();
                step
            });
            play_short_pondering_session(steps.flatten()).map_err(|error| {
                io::Error::other(format!("sequence {length}/{sequence}: {error}"))
            })?;
            session_count += 1;
        }
    }
    assert_eq!(session_count, 16_105);
    std::io::Write::write_fmt(
        &mut io::stderr().lock(),
        format_args!(
            "{session_count} pondering sessions in {:?}\n",
            started.elapsed()
        ),
    )
}

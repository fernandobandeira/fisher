//! Staged by fisher-2ha.1 on 2026-11-29: the session checker run over the
//! real session with `go ponder` and `ponderhit` (fisher-8ie rules 2 as
//! amended, 11 and 12, and rules 1, 3, 8 and 9 applied to pondering; D107,
//! D108). Nothing declares this module yet. fisher-2ha.5 activates it with
//! `#[path = "staged/pondering.rs"] mod pondering;` in `threaded_session.rs`
//! and changes nothing else in it, apart from what the exports of D112
//! force (see verification/expectations/pondering/README.md, Activation).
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
    thread,
    time::Instant,
};

use deepening::SearchReport;

use super::{
    A, B, HANG_TIMEOUT, Report, Script, Session, Step, expect_depths, receive, wait_for_interrupt,
};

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

// Added on 2026-11-29 by the stager of PR #198, after review (fisher-2ha.5,
// decision 1 of that day; D108's trigger, fisher-8sw). Rule 2 holds the move
// "whatever other limit the go carries". A zero depth or node limit ends the
// work at once, so the real worker delivers its fallback move, with no
// finished depth, before any `ponderhit` (D20, D112, deepening's "a zero
// depth, node or time limit permits no searched depth"). A zero time limit
// ends nothing while pondering (D112), so there the real worker finishes
// depth 1 first. The test waits for the worker's first report, which then
// reaches the session before `isready` does, and requires `readyok` before
// any `bestmove`. A copy that sends the search pondering only for some
// limits (Astra's copy: only for a nonzero depth) releases the fallback move
// at once. Position A has one legal move, h8g8 (Black to move), which is
// both the fallback and depth 1's move, and depth 1's variation has no
// second move, so every release reads `bestmove h8g8` (D106). Where the
// worker is held after depth 1, the test resumes it only once the release
// has reached the search's shared state: the interrupt set after `stop`,
// the pondering field cleared after `ponderhit` (D112). The input reader
// asks for the next line before the session has handled the last one, so
// a worker resumed at once may finish depth 2 first.
#[test]
fn a_zero_depth_or_node_limit_holds_the_fallback_move_while_pondering() -> io::Result<()> {
    for go in ["go ponder depth 0", "go ponder nodes 0"] {
        for release in ["ponderhit", "stop"] {
            zero_limit_holds_the_move(go, release, FirstReport::FallbackMove)?;
        }
    }
    Ok(())
}

#[test]
fn a_zero_time_limit_holds_the_move_while_pondering() -> io::Result<()> {
    // Black's clock is the side to move's on position A (D51).
    for go in ["go ponder movetime 0", "go ponder wtime 60000 btime 0"] {
        for release in ["ponderhit", "stop"] {
            zero_limit_holds_the_move(go, release, FirstReport::DepthOne)?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FirstReport {
    FallbackMove,
    DepthOne,
}

fn zero_limit_holds_the_move(
    go: &'static str,
    release: &'static str,
    expected: FirstReport,
) -> io::Result<()> {
    let (first_report, reported) = mpsc::channel();
    let (resume, released) = mpsc::channel::<()>();
    let session = Session::start(move |game, request, report| {
        let mut first = Some(first_report.clone());
        let shared = SharedState {
            interrupt: Arc::clone(&request.interrupt),
            pondering: Arc::clone(&request.pondering),
        };
        deepening::search(game, request, &mut |event| {
            let kind = match &event {
                SearchReport::BestMove(..) => FirstReport::FallbackMove,
                SearchReport::FinishedDepth(_) => FirstReport::DepthOne,
            };
            report(event);
            if let Some(first) = first.take() {
                assert!(first.send((kind, shared.clone())).is_ok());
                if kind == FirstReport::DepthOne {
                    assert!(receive(&released).is_ok());
                }
            }
        });
    });
    session.command(A)?;
    session.command(go)?;
    let (first, shared) = receive(&reported)?;
    if first == FirstReport::DepthOne {
        assert!(session.reply()?.starts_with("info depth 1 "), "{go}");
    }
    session.command("isready")?;
    assert_eq!(
        session.reply()?,
        "readyok\n",
        "{go}: a bestmove before {release}"
    );
    assert_eq!(first, expected, "{go}: the worker's first report");
    session.command(release)?;
    if first == FirstReport::DepthOne {
        shared.wait_for_release(go, release);
        resume.send(()).map_err(io::Error::other)?;
    }
    assert_eq!(session.reply()?, "bestmove h8g8\n", "{go}, {release}");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

/// The fields of a search's request that the session changes while the
/// search runs.
#[derive(Clone)]
struct SharedState {
    interrupt: Arc<AtomicBool>,
    pondering: Arc<AtomicBool>,
}

impl SharedState {
    /// Waits, at most the hang timeout, until the session has handled
    /// `release`: the interrupt set after `stop`, the pondering field
    /// cleared after `ponderhit`.
    fn wait_for_release(&self, go: &str, release: &str) {
        let (field, wanted, effect) = match release {
            "stop" => (&self.interrupt, true, "set the interrupt"),
            "ponderhit" => (&self.pondering, false, "cleared the pondering field"),
            _ => unreachable!("a release is stop or ponderhit, not {release}"),
        };
        let deadline = Instant::now() + HANG_TIMEOUT;
        while field.load(Ordering::Relaxed) != wanted {
            assert!(
                Instant::now() < deadline,
                "{go}, {release}: the session never {effect} within {HANG_TIMEOUT:?}"
            );
            thread::yield_now();
        }
    }
}

// Added on 2026-11-29 by the stager of PR #198, after review (decision 2).
// From the starting position depth 1 enters 20 nodes, nothing is tried past
// the horizon there (fisher-r6y D145), and depth 2 at least 21 more: the
// first root move and its 20 replies. That is 59 more when the search stops
// at the horizon (fisher-4yn), and more once it looks past it (D144). So
// `nodes 30` falls inside depth 2 either way (fisher-qd7). A node limit
// reached while pondering ends the work (D112), counted from the go (rule
// 11; schedules.md, the sixth schedule): depth 2 is discarded (D11) and the
// depth-1 move is held until `ponderhit` (rule 2), then sent at once with
// no ponder move, since depth 1's variation has one move (D106). A copy that
// checks the node limit only between depths while pondering finishes depth
// 2, at 79 nodes when the search stops at the horizon.
#[test]
fn a_node_limit_inside_a_depth_ends_the_search_while_pondering() -> io::Result<()> {
    let (reports, worker_reports) = mpsc::channel();
    let session = Session::start(move |game, request, report| {
        deepening::search(game, request, &mut |event| {
            let copy = event.clone();
            report(event);
            assert!(reports.send(copy).is_ok());
        });
    });
    session.command("position startpos")?;
    session.command("go ponder nodes 30")?;
    expect_depth_one_then_best_move(&worker_reports)?;
    let depth_one_move = depth_one_move(&session.reply()?);
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    session.command("ponderhit")?;
    assert_eq!(session.reply()?, format!("bestmove {depth_one_move}\n"));
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

/// Requires depth 1 at 20 nodes, then `BestMove`, from the worker.
fn expect_depth_one_then_best_move(reports: &mpsc::Receiver<SearchReport>) -> io::Result<()> {
    let first = receive(reports)?;
    assert!(
        matches!(&first, SearchReport::FinishedDepth(depth) if depth.depth == 1 && depth.nodes == 20),
        "{first:?}"
    );
    let second = receive(reports)?;
    assert!(
        matches!(second, SearchReport::BestMove(..)),
        "a report after node 30: {second:?}"
    );
    Ok(())
}

/// The move of a depth-1 `info` line at 20 nodes, whose variation is one move.
fn depth_one_move(info: &str) -> String {
    assert!(
        info.starts_with("info depth 1 ") && info.contains(" nodes 20 "),
        "{info}"
    );
    info.split(" pv ")
        .nth(1)
        .map(str::trim_end)
        .unwrap_or_default()
        .to_owned()
}

// Added on 2026-11-29 by the stager of PR #198, after review (decision 3).
// `ponderhit` ends pondering under `infinite` too: the search becomes the one
// its go would have been (rule 11), and the session clears the request's
// pondering field when it handles `ponderhit`, before it reads the next
// command (D112; schedules.md, What the test seam must offer). `infinite`
// alone keeps the move held. A copy that clears the field only for a finite
// search leaves it set, and its real search goes on past an expired
// `movetime`. The scripted worker reads the field after `readyok`, before
// `stop`.
#[test]
fn ponderhit_ends_pondering_under_infinite() -> io::Result<()> {
    let (started, searching) = mpsc::channel();
    let session = Session::start(move |_, request, report| {
        assert!(started.send(Arc::clone(&request.pondering)).is_ok());
        wait_for_interrupt(&request.interrupt);
        report(SearchReport::BestMove(
            request.position.legal_moves().into_iter().next(),
            None,
        ));
    });
    session.command(A)?;
    session.command("go ponder infinite movetime 1")?;
    let pondering = receive(&searching)?;
    let pondering_at_go = pondering.load(Ordering::Relaxed);
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    let pondering_after_ponderhit = pondering.load(Ordering::Relaxed);
    session.command("stop")?;
    assert_eq!(session.reply()?, "bestmove h8g8\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    assert!(pondering_at_go, "go ponder sent the search not pondering");
    assert!(
        !pondering_after_ponderhit,
        "ponderhit left the search pondering under infinite"
    );
    Ok(())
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

// `go ponder depth 0` and `go ponder nodes 0` were added on 2026-11-29 by the
// stager of PR #198 (decision 1 on fisher-2ha.5): their scripted search
// reports no finished depth, only the fallback move, which the session must
// hold until `ponderhit` or `stop` (rule 2; a finished depth would break
// rule 3).
const PONDER_ALPHABET: [Step; 13] = [
    Step::Command(B),
    Step::Command("go nodes 1"),
    Step::Command("go nodes 1 ponder"),
    Step::Command("go nodes 1 ponder infinite"),
    Step::Command("go ponder depth 0"),
    Step::Command("go ponder nodes 0"),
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
// scripted report until the first search reports its best move. A search
// under a zero depth or node limit reports no finished depth.
enum PonderScript {
    Idle,
    Running(Hold, Depths),
    Held(Hold),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Depths {
    Allowed,
    None,
}

impl PonderScript {
    fn command(&mut self, command: &str) {
        *self = match (&*self, command) {
            (Self::Idle, "go nodes 1") => Self::Running(Hold::Nothing, Depths::Allowed),
            (Self::Running(_, depths), "stop") => Self::Running(Hold::Nothing, *depths),
            (Self::Idle, "go nodes 1 ponder") => Self::Running(Hold::Ponder, Depths::Allowed),
            (Self::Idle, "go ponder depth 0" | "go ponder nodes 0") => {
                Self::Running(Hold::Ponder, Depths::None)
            }
            (Self::Idle, "go nodes 1 ponder infinite") => {
                Self::Running(Hold::PonderInfinite, Depths::Allowed)
            }
            (Self::Running(hold, depths), "ponderhit") => Self::Running(hold.ponderhit(), *depths),
            (Self::Held(_), "stop") => Self::Idle,
            (Self::Held(hold), "ponderhit") => Self::reported(hold.ponderhit()),
            _ => return,
        };
    }

    fn report(&mut self, script: &Script, report: Report) -> io::Result<()> {
        let Self::Running(hold, depths) = *self else {
            return Ok(());
        };
        if matches!(report, Report::Depth) && depths == Depths::None {
            return Ok(());
        }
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
    assert_eq!(session_count, 30_941);
    std::io::Write::write_fmt(
        &mut io::stderr().lock(),
        format_args!(
            "{session_count} pondering sessions in {:?}\n",
            started.elapsed()
        ),
    )
}

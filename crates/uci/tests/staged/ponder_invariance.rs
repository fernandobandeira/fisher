//! Staged on 2026-11-29 for fisher-2ha.4, from the reviews of PR #195:
//! `Ponder` changes nothing fisher does (fisher-r6y D110). The expected
//! value is D110 itself, not fisher's output: whatever a session does with
//! no `setoption name Ponder`, it does the same with `Ponder` true, false
//! and TRUE.
//!
//! Each case is a command sequence with `PONDER` where the setting goes.
//! Every case runs through `uci::run_session` once per setting, with a
//! scripted search that records each `SearchRequest` it receives and
//! reports a result that depends only on the position and the requested
//! variations. The recorded requests and the replies must equal those of
//! the run with no setting.
//!
//! What is compared of each request: `position`, `earlier`, `limits` and
//! `requested_variations` directly; `started` by what it holds, whether it
//! falls between sending the `go` and the search receiving the request (a
//! deadline moved later or earlier fails it); `interrupt` by its value when
//! the search receives the request. That value must be clear for every
//! `go`, held or not: only `stop`, `ponderhit` or the end of the session may
//! set it later, and `go infinite` and `go ponder` race their `stop` to it
//! after receipt, so no later value is compared. The request is
//! destructured whole, so a field added to `SearchRequest` stops this file
//! compiling until the comparison takes it in. The transposition table in
//! `Game` cannot be seen from here.
//!
//! The search replies at once to a finite `go`. It holds a `go infinite` or
//! `go ponder` until the session interrupts it, so every case ends those
//! with `stop`, and a reply never races a later command. A search whose
//! interrupt is already set when it receives the request, or is set before
//! a finite search reports, does as deepening does: it reports no finished
//! depth and the first legal move with no ponder move. So an early
//! interrupt changes the replies as well as the requests. Each run also
//! passes the session checker.

use std::{
    fmt, io,
    num::NonZeroU8,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Instant,
};

use deepening::{FinishedDepth, Limits, Score, SearchReport, SearchRequest};
use rules::{Move, Position};

use super::{HANG_TIMEOUT, Session, wait_for_interrupt};

/// Where a case puts `setoption name Ponder`.
const PONDER: &str = "<ponder>";

/// No setting, true, false, and true spelt as the specification allows.
const SETTINGS: [Option<&str>; 4] = [
    None,
    Some("setoption name Ponder value true"),
    Some("setoption name Ponder value false"),
    Some("setoption name Ponder value TRUE"),
];

const BLACK_TO_MOVE: &str = "position startpos moves e2e4";
const MIDDLEGAME: &str =
    "position fen r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4";
const MIDDLEGAME_BLACK: &str =
    "position fen r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4 moves e1g1";

/// One case per line. The clock and limit cases run with White and with
/// Black to move.
#[rustfmt::skip]
const CASES: &[&[&str]] = &[
    // The clock alone, with and without increments and movestogo.
    &[PONDER, "go wtime 60000 btime 60000"],
    &[PONDER, BLACK_TO_MOVE, "go wtime 60000 btime 60000"],
    &[PONDER, "go wtime 60000 btime 50000 winc 1000 binc 2000"],
    &[PONDER, BLACK_TO_MOVE, "go wtime 60000 btime 50000 winc 1000 binc 2000"],
    &[PONDER, "go wtime 60000 winc 1000"],
    &[PONDER, BLACK_TO_MOVE, "go btime 60000 binc 1000"],
    &[PONDER, "go btime 60000 binc 1000 wtime 40000"],
    &[PONDER, BLACK_TO_MOVE, "go wtime 60000 winc 1000 btime 40000"],
    &[PONDER, "go wtime 60000 btime 60000 movestogo 20"],
    &[PONDER, BLACK_TO_MOVE, "go wtime 60000 btime 60000 movestogo 20"],
    &[PONDER, "go wtime 60000 btime 60000 winc 500 binc 500 movestogo 1"],
    &[PONDER, BLACK_TO_MOVE, "go wtime 60000 btime 60000 winc 500 binc 500 movestogo 1"],
    &[PONDER, "go wtime 14400000 btime 1500"],
    &[PONDER, BLACK_TO_MOVE, "go wtime 1500 btime 14400000"],
    // The other limits.
    &[PONDER, "go movetime 1000"],
    &[PONDER, BLACK_TO_MOVE, "go movetime 1000"],
    &[PONDER, "go nodes 1000"],
    &[PONDER, BLACK_TO_MOVE, "go nodes 1000"],
    &[PONDER, "go depth 3"],
    &[PONDER, BLACK_TO_MOVE, "go depth 3"],
    &[PONDER, "go"],
    &[PONDER, "go infinite", "stop"],
    &[PONDER, BLACK_TO_MOVE, "go infinite", "stop"],
    &[PONDER, "go wtime 60000 btime 60000 movetime 1000 nodes 1000 depth 3"],
    &[PONDER, "go infinite", "ponderhit", "stop"],
    &[PONDER, "go depth 2", "ponderhit", "isready"],
    // go ponder, ended by stop and by ponderhit then stop.
    &[PONDER, "go ponder wtime 60000 btime 60000", "stop"],
    &[PONDER, BLACK_TO_MOVE, "go ponder wtime 60000 btime 60000 winc 1000 binc 1000", "ponderhit", "stop"],
    &[PONDER, "go ponder wtime 60000 btime 60000 movestogo 20", "ponderhit", "stop"],
    &[PONDER, "go ponder movetime 1000", "stop"],
    &[PONDER, "go ponder nodes 1000", "stop"],
    &[PONDER, "go ponder depth 3", "stop"],
    &[PONDER, "go ponder infinite", "ponderhit", "stop"],
    &[PONDER, "go ponder nodes 1", "ponderhit", "ponderhit", "stop"],
    // MultiPV before and after the setting, and changed between gos.
    &["setoption name MultiPV value 3", PONDER, "go wtime 60000 btime 60000"],
    &[PONDER, "setoption name MultiPV value 3", BLACK_TO_MOVE, "go depth 2"],
    &[PONDER, "go depth 2", "setoption name MultiPV value 4", "go depth 2", "setoption name MultiPV value 1", "go nodes 1000"],
    // ucinewgame between gos, and the setting after it.
    &[PONDER, "ucinewgame", "go wtime 60000 btime 60000", "ucinewgame", BLACK_TO_MOVE, "go wtime 60000 btime 60000 winc 1000 binc 1000"],
    &["ucinewgame", PONDER, "go wtime 60000 btime 60000 movestogo 20", "ucinewgame", "go nodes 1000", "ucinewgame", "go movetime 1000"],
    &[PONDER, "go depth 2", "ucinewgame", "go depth 2", "ucinewgame", "setoption name MultiPV value 3", "go depth 2"],
    &[PONDER, "ucinewgame", "go ponder wtime 60000 btime 60000", "ponderhit", "stop", "ucinewgame", "go infinite", "stop"],
    // Position changes between gos, and a whole game's worth of commands.
    &[PONDER, MIDDLEGAME, "go wtime 30000 btime 30000", MIDDLEGAME_BLACK, "go wtime 29000 btime 30000 winc 100 binc 100"],
    &["uci", "isready", PONDER, "isready", "ucinewgame", "position startpos", "go wtime 60000 btime 60000 winc 1000 binc 1000", BLACK_TO_MOVE, "go ponder wtime 59000 btime 60000 winc 1000 binc 1000", "ponderhit", "stop", "position startpos moves e2e4 e7e5", "go wtime 58000 btime 59000 winc 1000 binc 1000 movestogo 38", "setoption name MultiPV value 2", "position startpos moves e2e4 e7e5 g1f3", "go movetime 500", "ucinewgame", "position startpos", "go nodes 2000", "go depth 4", "go infinite", "stop"],
];

/// What a search was asked, with the interrupt by its value at receipt
/// (see the module).
#[derive(PartialEq, Eq)]
struct Received {
    position: Position,
    earlier: Arc<[Position]>,
    limits: Limits,
    requested_variations: NonZeroU8,
    started_at_go: bool,
    interrupted_at_receipt: bool,
    pondering_at_receipt: bool,
}

/// The position shows as its side to move and hash, to keep a failure short.
impl fmt::Debug for Received {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output
            .debug_struct("Received")
            .field("side_to_move", &self.position.side_to_move())
            .field("position_hash", &self.position.position_hash())
            .field("earlier", &self.earlier)
            .field("limits", &self.limits)
            .field("requested_variations", &self.requested_variations)
            .field("started_at_go", &self.started_at_go)
            .field("interrupted_at_receipt", &self.interrupted_at_receipt)
            .field("pondering_at_receipt", &self.pondering_at_receipt)
            .finish()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Run {
    requests: Vec<Received>,
    replies: Vec<String>,
}

#[derive(Default)]
struct Shared {
    requests: Vec<Received>,
    /// Taken just before each `go` is sent.
    go_sent: Option<Instant>,
    /// Whether the search must wait for an interrupt before reporting.
    hold: bool,
}

type SharedState = Arc<Mutex<Shared>>;

fn shared(state: &SharedState) -> MutexGuard<'_, Shared> {
    #[expect(
        clippy::unwrap_used,
        reason = "a poisoned test recorder is a test failure"
    )]
    state.lock().unwrap()
}

#[test]
fn ponder_changes_no_request_and_no_reply() -> io::Result<()> {
    for case in CASES {
        assert!(
            case.contains(&PONDER),
            "{case:?} has no place for the setting"
        );
        let without = run(case, None)?;
        assert!(!without.requests.is_empty(), "{case:?} searched nothing");
        // A search request starts at its go and arrives not interrupted,
        // whatever the setting.
        assert!(
            without
                .requests
                .iter()
                .all(|request| request.started_at_go && !request.interrupted_at_receipt),
            "{case:?}: {:?}",
            without.requests
        );
        for setting in &SETTINGS[1..] {
            let with = run(case, *setting)?;
            assert_eq!(with.requests, without.requests, "{setting:?} in {case:?}");
            assert_eq!(with.replies, without.replies, "{setting:?} in {case:?}");
        }
    }
    Ok(())
}

fn run(case: &[&'static str], setting: Option<&'static str>) -> io::Result<Run> {
    let state = SharedState::default();
    let session = Session::start(scripted_search(Arc::clone(&state)));
    let mut replies = Vec::new();
    for &command in case {
        let command = if command == PONDER {
            setting
        } else {
            Some(command)
        };
        if let Some(command) = command {
            send(&session, &state, command, &mut replies)?;
        }
    }
    session.command("quit")?;
    replies.extend(session.finish()?);
    let requests = std::mem::take(&mut shared(&state).requests);
    Ok(Run { requests, replies })
}

/// Records each request, holds it if the driver says so, then reports the
/// scripted result, or the interrupted result if the interrupt came first.
fn scripted_search(
    recorder: SharedState,
) -> impl FnMut(&mut deepening::Game, SearchRequest, &mut dyn FnMut(SearchReport)) + Send + 'static
{
    move |_, request, report| {
        let received = Instant::now();
        let interrupted_at_receipt = interrupted(&request.interrupt);
        let SearchRequest {
            position,
            earlier,
            eligible_root_moves: _,
            limits,
            requested_variations,
            pondering,
            interrupt,
            started,
        } = request;
        let hold = {
            let mut recorder = shared(&recorder);
            let started_at_go = recorder
                .go_sent
                .is_some_and(|sent| sent <= started && started <= received);
            recorder.requests.push(Received {
                position,
                earlier,
                limits,
                requested_variations,
                started_at_go,
                interrupted_at_receipt,
                pondering_at_receipt: pondering.load(Ordering::Relaxed),
            });
            recorder.hold
        };
        if interrupted_at_receipt {
            report_interrupted_result(position, report);
        } else if hold {
            // Depth 1 is taken to finish before the session interrupts.
            wait_for_interrupt(&interrupt);
            report_scripted_result(position, requested_variations, report);
        } else if interrupted(&interrupt) {
            report_interrupted_result(position, report);
        } else {
            report_scripted_result(position, requested_variations, report);
        }
    }
}

fn interrupted(interrupt: &AtomicBool) -> bool {
    interrupt.load(Ordering::Relaxed)
}

/// What deepening reports when interrupted before depth 1 finishes: no
/// finished depth, and the first legal move with no ponder move.
fn report_interrupted_result(position: Position, report: &mut dyn FnMut(SearchReport)) {
    let first_legal_move: Vec<Move> = position.legal_moves().into_iter().take(1).collect();
    report(best_move(&first_legal_move));
}

/// Sends one command and reads its replies up to the last one it is owed,
/// so no reply races a later command.
fn send(
    session: &Session,
    state: &SharedState,
    command: &'static str,
    replies: &mut Vec<String>,
) -> io::Result<()> {
    let mut words = command.split_whitespace();
    let first = words.next();
    let holds = words.any(|word| word == "infinite" || word == "ponder");
    let searches_before = (first == Some("go")).then(|| {
        let mut recorder = shared(state);
        recorder.go_sent = Some(Instant::now());
        recorder.hold = holds;
        recorder.requests.len()
    });
    session.command(command)?;
    if let Some(searches_before) = searches_before
        && holds
    {
        // The next command, often stop, must not reach the session before
        // the held search has its request.
        wait_for_request(state, searches_before);
    }
    let last_reply = match first {
        Some("go") if !holds => "bestmove",
        Some("stop") => "bestmove",
        Some("uci") => "uciok",
        Some("isready") => "readyok",
        _ => return Ok(()),
    };
    loop {
        let reply = session.reply()?;
        let done = reply.starts_with(last_reply);
        replies.push(reply);
        if done {
            return Ok(());
        }
    }
}

fn wait_for_request(state: &SharedState, searches_before: usize) {
    let deadline = Instant::now() + HANG_TIMEOUT;
    while shared(state).requests.len() == searches_before {
        assert!(
            Instant::now() < deadline,
            "the search did not receive the request"
        );
        thread::yield_now();
    }
}

/// Depth 1 with one variation per requested variation, as far as the legal
/// moves go: the first legal moves in generation order, scored 30, 20, 10
/// and so on, the first followed by the first legal reply.
fn report_scripted_result(
    position: Position,
    requested_variations: NonZeroU8,
    report: &mut dyn FnMut(SearchReport),
) {
    let variations: Vec<(Score, Vec<Move>)> = position
        .legal_moves()
        .into_iter()
        .take(usize::from(requested_variations.get()))
        .zip((1..=30).rev())
        .enumerate()
        .map(|(index, (movement, score))| {
            let mut variation = vec![movement];
            if index == 0 {
                variation.extend(
                    position
                        .play(movement)
                        .unwrap_or_else(|| unreachable!("generated move must be legal"))
                        .legal_moves()
                        .into_iter()
                        .next(),
                );
            }
            (Score::Centipawns(score * 10), variation)
        })
        .collect();
    let variation_1 = variations.first().map(|(_, moves)| moves.clone());
    if !variations.is_empty() {
        report(SearchReport::FinishedDepth(FinishedDepth {
            depth: 1,
            selective_depth: 1,
            nodes: 100,
            elapsed: std::time::Duration::from_millis(4),
            terminal_score: None,
            variations,
        }));
    }
    report(best_move(&variation_1.unwrap_or_default()));
}

/// The `BestMove` report for variation 1 of the last finished depth. When
/// PR #193 (fisher-2ha.3) gives `BestMove` the ponder move, this one line
/// becomes `SearchReport::BestMove(variation.first().copied(),
/// variation.get(1).copied().map(Box::new))`.
fn best_move(variation: &[Move]) -> SearchReport {
    SearchReport::BestMove(
        variation.first().copied(),
        variation.get(1).copied().map(Box::new),
    )
}

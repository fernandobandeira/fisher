//! Staged by fisher-cba.2: the checks of `ucinewgame` for fisher-cba.8
//! (D83, D91, D95). Nothing declares this module yet. fisher-cba.8 activates
//! it with `#[path = "staged/new_game.rs"] mod new_game;` in `transcripts.rs`
//! and shows it failing on two broken copies: one where `ucinewgame` does
//! nothing, and one that clears the table, and nothing else, at every `go`.
//! The second keeps the killer moves and the principal variation where they
//! are (D91), so a check that fails on it fails for want of the table, not
//! of the rest of the move order memory.
//!
//! Waits for: the transposition table that lasts a game, kept by the search
//! worker in `uci` and cleared at `ucinewgame` (fisher-cba.8). The checks
//! speak UCI to the wired binary only, so no export is named here.
//!
//! `verification/expectations/uci/sessions/new-game.uci` sends `ucinewgame` before its first
//! search and cannot tell a cleared table from a kept one. These checks
//! compare two searches instead, so they carry no node count: every
//! expected line comes from a fresh fisher process.

use std::{
    io,
    time::{Duration, Instant},
};

use super::{Engine, HANG_TIMEOUT, TranscriptIo, name_read_timeout, search_info};

/// A position with enough moves that a kept table changes the node total.
const POSITION: &str = "position startpos moves e2e4 e7e5 g1f3 b8c6\n";
/// The committed sessions say `ucinewgame` keeps the `MultiPV` setting.
const MULTIPV: &str = "setoption name MultiPV value 2\n";
const GO: &str = "go depth 4\n";

// Each of the three 36-variation reads gets 65 s. The strongest #256 replay
// measured 26.5 s for this search. Use the 120 s / 51.8 s margin from the
// depth-ten read in #256's 0.3-CPU replay.
const ALL_VARIATIONS_TIMEOUT: Duration = Duration::from_secs(65);

/// What a searched `info` line reports, apart from nps and time.
#[derive(Debug, Eq, PartialEq)]
struct Line {
    depth: String,
    multipv: u8,
    score: String,
    nodes: String,
    pv: String,
}

/// The lines of one search, and its `bestmove`.
#[derive(Debug, Eq, PartialEq)]
struct Search {
    lines: Vec<Line>,
    bestmove: String,
}

impl Search {
    fn nodes_at_last_depth(&self) -> io::Result<u64> {
        self.lines
            .last()
            .ok_or_else(|| io::Error::other("no searched line"))?
            .nodes
            .parse()
            .map_err(io::Error::other)
    }
}

fn start() -> io::Result<Engine> {
    let mut engine = Engine::start_exact()?;
    engine.send(POSITION.as_bytes())?;
    engine.send(MULTIPV.as_bytes())?;
    Ok(engine)
}

/// Sends `go` and reads to its `bestmove`.
fn search(engine: &mut impl TranscriptIo, go: &str) -> io::Result<Search> {
    search_with_timeout(engine, go, HANG_TIMEOUT)
}

fn search_with_timeout(
    engine: &mut impl TranscriptIo,
    go: &str,
    timeout: Duration,
) -> io::Result<Search> {
    engine.send(go.as_bytes())?;
    let deadline = engine.now() + timeout;
    let mut lines = Vec::new();
    while let Some(reply) = engine.read_reply(deadline)? {
        if let Some(bestmove) = reply.strip_prefix("bestmove ") {
            return Ok(Search {
                lines,
                bestmove: bestmove.to_owned(),
            });
        }
        if let Some(line) = line(&reply) {
            lines.push(line);
        }
    }
    Err(io::Error::other("fisher closed its output before bestmove"))
}

fn line(reply: &str) -> Option<Line> {
    let info = search_info(reply)?;
    let full = info.full?;
    Some(Line {
        depth: info.depth.to_owned(),
        multipv: full.multipv,
        score: info.score.to_owned(),
        nodes: info.nodes.to_owned(),
        pv: full.pv.to_owned(),
    })
}

fn quit(mut engine: impl TranscriptIo) -> io::Result<()> {
    engine.send(b"quit\n")?;
    engine.wait_for_success(HANG_TIMEOUT)
}

/// What a fresh process reports for the same position, setting and `go`.
fn fresh(go: &str) -> io::Result<Search> {
    let mut engine = start()?;
    let result = search(&mut engine, go)?;
    quit(engine)?;
    Ok(result)
}

/// After `ucinewgame`, a search reports what a fresh process reports, apart
/// from nps and time. The position and the `MultiPV` setting survive it
/// (D91). Fails on the copy where `ucinewgame` does nothing: the second
/// search starts from the first one's table and reports fewer nodes.
#[test]
fn after_ucinewgame_a_search_matches_a_fresh_process() -> io::Result<()> {
    let expected = fresh(GO)?;
    let mut engine = start()?;
    search(&mut engine, GO)?;
    engine.send(b"ucinewgame\n")?;
    let actual = search(&mut engine, GO)?;
    quit(engine)?;
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn repeating_the_position_command_after_ucinewgame_matches_a_fresh_process() -> io::Result<()> {
    let transcript =
        include_str!("../../../../verification/expectations/draws/sessions/opening-4-moves.uci");
    let position = transcript
        .lines()
        .filter_map(|line| line.strip_prefix("> "))
        .find(|command| command.starts_with("position "))
        .ok_or_else(|| io::Error::other("opening 4 has no position command"))?;
    let commands = format!("{position}\n{GO}");

    let (expected, first, second) = repeated_position_searches(&commands, Engine::start_exact)?;
    assert_eq!(first, expected);
    assert_eq!(second, expected);
    Ok(())
}

fn repeated_position_searches<I: TranscriptIo>(
    commands: &str,
    start_engine: impl FnMut() -> io::Result<I>,
) -> io::Result<(Search, Search, Search)> {
    repeated_position_searches_with_timeout(commands, start_engine, ALL_VARIATIONS_TIMEOUT)
}

fn repeated_position_searches_with_timeout<I: TranscriptIo>(
    commands: &str,
    mut start_engine: impl FnMut() -> io::Result<I>,
    timeout: Duration,
) -> io::Result<(Search, Search, Search)> {
    let mut fresh = start_engine()?;
    fresh.send(b"setoption name MultiPV value 36\n")?;
    let expected = search_with_timeout(&mut fresh, commands, timeout)
        .map_err(|error| name_read_timeout(error, "36-variation search in a fresh process"))?;
    quit(fresh)?;

    let mut engine = start_engine()?;
    engine.send(b"setoption name MultiPV value 36\n")?;
    let first = search_with_timeout(&mut engine, commands, timeout)
        .map_err(|error| name_read_timeout(error, "first 36-variation search"))?;
    engine.send(b"ucinewgame\n")?;
    let second = search_with_timeout(&mut engine, commands, timeout)
        .map_err(|error| name_read_timeout(error, "36-variation search after ucinewgame"))?;
    quit(engine)?;
    Ok((expected, first, second))
}

mod search_read_tests {
    use std::cell::RefCell;

    use super::super::{Ending, read_timeout};
    use super::{
        Duration, GO, Instant, TranscriptIo, io, repeated_position_searches,
        repeated_position_searches_with_timeout, search,
    };

    struct DeadlineProbe<'a> {
        started: Instant,
        reads: &'a RefCell<Vec<Duration>>,
        silent_at: Option<usize>,
    }

    impl TranscriptIo for DeadlineProbe<'_> {
        fn send(&mut self, _: &[u8]) -> io::Result<()> {
            Ok(())
        }

        fn close_input(&mut self) {}

        fn now(&self) -> Instant {
            self.started
        }

        fn read_reply(&mut self, deadline: Instant) -> io::Result<Option<String>> {
            let mut reads = self.reads.borrow_mut();
            reads.push(deadline.duration_since(self.started));
            if Some(reads.len()) == self.silent_at {
                Err(read_timeout())
            } else {
                Ok(Some("bestmove e1d1".to_owned()))
            }
        }

        fn wait_for_exit(&mut self, _: Duration) -> io::Result<Ending> {
            Ok(Ending::Code(0))
        }
    }

    #[test]
    fn only_the_three_36_variation_reads_get_the_longer_timeout() -> io::Result<()> {
        let reads = RefCell::new(Vec::new());
        let probe = || {
            Ok(DeadlineProbe {
                started: Instant::now(),
                reads: &reads,
                silent_at: None,
            })
        };
        search(&mut probe()?, GO)?;
        repeated_position_searches(GO, probe)?;
        assert_eq!(
            reads.into_inner(),
            [30, 65, 65, 65].map(Duration::from_secs)
        );
        Ok(())
    }

    #[test]
    fn a_timed_out_36_variation_read_names_its_phase() -> io::Result<()> {
        let timeout = Duration::from_secs(1);
        for (index, phase) in [
            "36-variation search in a fresh process",
            "first 36-variation search",
            "36-variation search after ucinewgame",
        ]
        .into_iter()
        .enumerate()
        {
            let reads = RefCell::new(Vec::new());
            let error = repeated_position_searches_with_timeout(
                GO,
                || {
                    Ok(DeadlineProbe {
                        started: Instant::now(),
                        reads: &reads,
                        silent_at: Some(index + 1),
                    })
                },
                timeout,
            )
            .err()
            .ok_or_else(|| io::Error::other("expected the scripted read to time out"))?;
            assert_eq!(error.kind(), io::ErrorKind::TimedOut);
            assert_eq!(
                error.to_string(),
                format!("{phase}: timed out reading fisher stdout")
            );
            assert_eq!(reads.into_inner(), vec![timeout; index + 1]);
        }
        Ok(())
    }
}

/// Without `ucinewgame`, the same `go` again reports the same score at every
/// depth and place, and fewer nodes at its last depth: the table was kept
/// (D83). Fails on the copy that clears the table, and nothing else, at
/// every `go`, and on fisher before fisher-cba.8, which keeps nothing between
/// searches. A copy that wrongly kept the killer moves or the principal
/// variation from one `go` to the next could lower the nodes without the
/// table; `after_ucinewgame_a_search_matches_a_fresh_process` fails on such
/// a copy unless `ucinewgame` also clears them.
#[test]
fn without_ucinewgame_the_table_is_kept() -> io::Result<()> {
    let mut engine = start()?;
    let first = search(&mut engine, GO)?;
    let second = search(&mut engine, GO)?;
    quit(engine)?;
    let scores = |search: &Search| {
        search
            .lines
            .iter()
            .map(|line| (line.depth.clone(), line.multipv, line.score.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(scores(&second), scores(&first));
    assert!(
        second.nodes_at_last_depth()? < first.nodes_at_last_depth()?,
        "the second search reported {} nodes, the first {}",
        second.nodes_at_last_depth()?,
        first.nodes_at_last_depth()?
    );
    Ok(())
}

/// `ucinewgame` sent while a `go` holds its move changes nothing that `go`
/// sends, and the next `go` starts from an empty table (D91). The held `go`
/// stops itself at a known depth, so what it searched and what it left in
/// the table do not depend on timing. A second process sends the same
/// commands without `ucinewgame`: what that `go` sends is what the held
/// `go` must send, and its next `go` must differ from a fresh process's, or
/// the check could not tell a cleared table from a kept one. Fails on the
/// copy where `ucinewgame` does nothing, at the next `go`.
#[test]
fn ucinewgame_while_a_move_is_held_waits_for_the_next_go() -> io::Result<()> {
    let expected = fresh(GO)?;
    let (held, after) = hold_then_search(true)?;
    let (warm_held, warm_after) = hold_then_search(false)?;
    assert_eq!(held, warm_held, "the go that held its move");
    assert_eq!(after, expected, "the next go after ucinewgame");
    assert_ne!(
        warm_after, expected,
        "without ucinewgame, the next go reports what a fresh process does"
    );
    Ok(())
}

/// Searches once, then runs `go depth 4 infinite`. After its last line it
/// sends `ucinewgame` if asked, then `isready`, and `stop` after `readyok`.
/// Returns that search and the next `go`.
fn hold_then_search(new_game: bool) -> io::Result<(Search, Search)> {
    let mut engine = start()?;
    search(&mut engine, GO)?;
    engine.send(b"go depth 4 infinite\n")?;
    let deadline = Instant::now() + HANG_TIMEOUT;
    let mut lines = Vec::new();
    let mut ready = false;
    while let Some(reply) = engine.read_reply(deadline)? {
        if let Some(bestmove) = reply.strip_prefix("bestmove ") {
            assert!(ready, "bestmove before stop");
            let held = Search {
                lines,
                bestmove: bestmove.to_owned(),
            };
            let after = search(&mut engine, GO)?;
            quit(engine)?;
            return Ok((held, after));
        }
        if reply == "readyok" {
            ready = true;
            engine.send(b"stop\n")?;
        } else if let Some(line) = line(&reply) {
            let last = line.depth == "4" && line.multipv == 2;
            lines.push(line);
            if last {
                if new_game {
                    engine.send(b"ucinewgame\n")?;
                }
                engine.send(b"isready\n")?;
            }
        }
    }
    Err(io::Error::other("fisher closed its output before bestmove"))
}

/// `ucinewgame` sent while a search runs changes nothing that search sends,
/// its `bestmove` included, and the next `go` starts from an empty table
/// (D91). `ucinewgame` is sent once the search has reported its first line,
/// so the search is running, and `stop` once `readyok` shows that fisher has
/// read it. How many depths finish before `stop` depends on timing, so the
/// expected lines come from a process that searches to the depth this one
/// reached, and no warm control is run here: the held `go` above carries it.
#[test]
fn ucinewgame_during_a_search_waits_for_the_next_go() -> io::Result<()> {
    let mut engine = start()?;
    search(&mut engine, GO)?;
    let during = search_meeting_ucinewgame(&mut engine)?;
    let last_depth = during
        .lines
        .last()
        .map(|line| line.depth.clone())
        .ok_or_else(|| io::Error::other("the infinite search reported no depth"))?;
    let after = search(&mut engine, GO)?;
    quit(engine)?;

    // The infinite search began from the table the first search left, so
    // its lines are those of a process that searched the position once.
    let mut reference = start()?;
    search(&mut reference, GO)?;
    let expected = search(&mut reference, &format!("go depth {last_depth}\n"))?;
    quit(reference)?;
    assert_eq!(during, expected, "the search ucinewgame met");
    assert_eq!(after, fresh(GO)?, "the next go");
    Ok(())
}

/// Runs `go infinite`, sends `ucinewgame` and `isready` after its first
/// line and `stop` after `readyok`, and returns every line and `bestmove`.
fn search_meeting_ucinewgame(engine: &mut Engine) -> io::Result<Search> {
    engine.send(b"go infinite\n")?;
    let deadline = Instant::now() + HANG_TIMEOUT;
    let mut lines = Vec::new();
    let mut ready = false;
    while let Some(reply) = engine.read_reply(deadline)? {
        if let Some(bestmove) = reply.strip_prefix("bestmove ") {
            assert!(ready, "bestmove before readyok");
            return Ok(Search {
                lines,
                bestmove: bestmove.to_owned(),
            });
        }
        if reply == "readyok" {
            ready = true;
            engine.send(b"stop\n")?;
        } else if let Some(line) = line(&reply) {
            if lines.is_empty() {
                engine.send(b"ucinewgame\nisready\n")?;
            }
            lines.push(line);
        }
    }
    Err(io::Error::other("fisher closed its output before bestmove"))
}

#![cfg(test)]

use std::{panic::resume_unwind, path::Path};

use super::*;

const DIRECTORY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy"
);
pub(super) const FOUND: &str =
    "info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).\n";
const SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };

#[test]
fn tablebase_counts_follow_each_accepted_path_and_game_reset() -> io::Result<()> {
    // D129 and the staged found-files, whitespace, no-value and empty sessions.
    let commands = format!(
        "setoption name syzygypath value {DIRECTORY}\nucinewgame\n\
         setoption name SyzygyPath value {DIRECTORY}{SEPARATOR}{DIRECTORY}/five \t pieces\n\
         setoption name SyzygyPath value <empty>\nucinewgame\n\
         setoption name SyzygyPath value {DIRECTORY}\n\
         setoption name SyzygyPath\nucinewgame\nisready\nquit\n"
    );
    let mut output = Vec::new();
    run_session(
        io::Cursor::new(commands),
        &mut output,
        "test",
        deepening::try_search,
    )?;
    assert_eq!(
        output,
        format!(
            "{FOUND}{FOUND}info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man).\n{FOUND}readyok\n"
        )
        .as_bytes()
    );
    Ok(())
}

#[test]
fn a_missing_directory_or_path_without_tables_reports_one_reason_and_ends_the_session() {
    // D130 and D136, with isready queued to expose a session that carries on.
    for (path, reason) in [
        (
            format!("{DIRECTORY}{SEPARATOR}{DIRECTORY}/missing"),
            format!("{DIRECTORY}/missing is not a directory"),
        ),
        (
            format!("{DIRECTORY}/empty"),
            format!("{DIRECTORY}/empty holds no table"),
        ),
    ] {
        let commands = format!("setoption name SyzygyPath value {path}\nisready\n");
        let mut output = Vec::new();
        let result = run_session(
            io::Cursor::new(commands),
            &mut output,
            "test",
            deepening::try_search,
        );
        assert!(result.is_err());
        assert_eq!(
            output,
            format!("info string setoption failed: SyzygyPath {reason}; exiting\n").as_bytes()
        );
    }
}

#[test]
fn ranked_root_hits_reach_the_gui() -> io::Result<()> {
    // The sole legal move h8g8 is in KQvK. Stockfish 19 counts one hit
    // per ranked move, even at depth 1 (D154 and search.cpp at edb0d9d).
    let commands = format!(
        "setoption name SyzygyPath value {DIRECTORY}\n\
         position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\ngo depth 1\n"
    );
    let (result, output) = run_until_reply(commands, b"bestmove ")?;
    result?;
    let output = String::from_utf8(output).map_err(io::Error::other)?;
    assert!(output.contains(" tbhits 1 time "), "{output}");
    assert!(output.ends_with("bestmove h8g8\n"), "{output}");
    Ok(())
}

/// With a limit of 3 the four pieces are not probed, and depth 2 scores cp 398
/// (verification/expectations/searchmoves/reference.py `--past-the-horizon --evaluation=tables`, f2d3
/// alone).
#[test]
fn the_probe_limit_changes_the_real_workers_search_under_the_tables() -> io::Result<()> {
    probe_limit_changes_the_real_workers_search(398)
}

fn probe_limit_changes_the_real_workers_search(depth_two: i32) -> io::Result<()> {
    // verification/expectations/syzygy/sessions/options/limit-3.uci:37 stages cp 400 with
    // no hits and the same catalog, limit and position on the first go.
    // The session defaults to MultiPV 1, which the transcript sets explicitly.
    let commands = format!(
        "setoption name SyzygyPath value {DIRECTORY}\n\
         setoption name SyzygyProbeLimit value 3\n\
         position fen 8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1\ngo depth 2\n"
    );
    let (input, mut output) = reply_io(commands, b"bestmove ");
    run_session(input, &mut output, "test", deepening::try_search)?;
    let output = String::from_utf8(output.bytes).map_err(io::Error::other)?;
    assert!(output.starts_with(FOUND), "{output}");
    assert!(
        output.lines().any(|line| {
            line.starts_with("info depth 2 seldepth ")
                && line.contains(&format!(" multipv 1 score cp {depth_two} "))
                && line.contains(" tbhits 0 ")
        }),
        "{output}"
    );
    Ok(())
}

struct WaitForReply {
    reply: Option<mpsc::Receiver<()>>,
    then_read: io::Cursor<&'static [u8]>,
}

impl Read for WaitForReply {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Some(reply) = self.reply.take() {
            reply.recv_timeout(HANG_TIMEOUT).map_err(io::Error::other)?;
        }
        self.then_read.read(buffer)
    }
}

struct ObserveReplies<F> {
    bytes: Vec<u8>,
    on_reply: F,
}

impl<F: FnMut(&[u8]) -> io::Result<()>> Write for ObserveReplies<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(line) = self.bytes.rsplit(|&byte| byte == b'\n').nth(1) {
            (self.on_reply)(line)?;
        }
        Ok(())
    }
}

fn run_until_reply(
    commands: String,
    prefix: &'static [u8],
) -> io::Result<(io::Result<()>, Vec<u8>)> {
    let (input, output) = reply_io(commands, prefix);
    let (result, output) = run_probe_session(input, output)?;
    Ok((result, output.bytes))
}

fn reply_io(
    commands: String,
    prefix: &'static [u8],
) -> (
    impl Read + Send,
    ObserveReplies<impl FnMut(&[u8]) -> io::Result<()> + Send>,
) {
    let (finished, reply) = mpsc::channel();
    let input = io::Cursor::new(commands).chain(WaitForReply {
        reply: Some(reply),
        then_read: io::Cursor::new(b""),
    });
    let output = ObserveReplies {
        bytes: Vec::new(),
        on_reply: move |line: &[u8]| {
            if line.starts_with(prefix) {
                finished.send(()).map_err(io::Error::other)?;
            }
            Ok(())
        },
    };
    (input, output)
}

fn run_probe_session<W: Write + Send + 'static>(
    input: impl Read + Send + 'static,
    mut output: W,
) -> io::Result<(io::Result<()>, W)> {
    let (running, finished) = mpsc::channel::<()>();
    let current = thread::current();
    let name = current.name().unwrap_or("tablebase session").to_owned();
    let worker = thread::Builder::new().name(name).spawn(move || {
        let result = run_session(input, &mut output, "test", deepening::try_search);
        drop(running);
        (result, output)
    })?;

    // An input timeout can end the command loop while the session still
    // waits to join a search blocked in checkout.
    if finished.recv_timeout(HANG_TIMEOUT) == Err(mpsc::RecvTimeoutError::Timeout) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("timed out after {HANG_TIMEOUT:?} waiting for the tablebase session"),
        ));
    }

    match worker.join() {
        Ok(result) => Ok(result),
        Err(panic) => resume_unwind(panic),
    }
}

#[test]
fn natural_bestmove_precedes_the_owed_found_report() -> io::Result<()> {
    // D91 and Stockfish 19 edb0d9d order the reset report after the search.
    // Keep the search running until isready is answered, then finish it
    // without a stop, and send another isready after the reset report.
    let commands = format!(
        "setoption name SyzygyPath value {DIRECTORY}\n\
         position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\ngo depth 1\n\
         ucinewgame\nisready\n"
    );
    let (ready, readyok) = mpsc::channel();
    let (reset, reported_reset) = mpsc::channel();
    let input = io::Cursor::new(commands).chain(WaitForReply {
        reply: Some(reported_reset),
        then_read: io::Cursor::new(b"isready\nquit\n"),
    });
    let mut first_ready = Some(ready);
    let mut output = ObserveReplies {
        bytes: Vec::new(),
        on_reply: |line: &[u8]| {
            if line == b"readyok"
                && let Some(ready) = first_ready.take()
            {
                ready.send(()).map_err(io::Error::other)?;
            }
            if line == FOUND.trim_end().as_bytes() && first_ready.is_none() {
                reset.send(()).map_err(io::Error::other)?;
            }
            Ok(())
        },
    };

    run_session(input, &mut output, "test", move |_, request, report| {
        readyok
            .recv_timeout(HANG_TIMEOUT)
            .map_err(io::Error::other)?;
        let movement = request.position.legal_moves().into_iter().next();
        report(SearchReport::BestMove(movement, None), 0);
        Ok(())
    })?;

    assert_eq!(
        output.bytes,
        format!("{FOUND}readyok\nbestmove h8g8\n{FOUND}readyok\n").as_bytes()
    );
    Ok(())
}

#[test]
fn syzygy_path_skips_empty_directory_pieces() -> io::Result<()> {
    // Stockfish 19 at edb0d9d skips empty pieces, as does the self-play judge.
    let commands = format!(
        "setoption name SyzygyPath value {DIRECTORY}{SEPARATOR}\n\
         setoption name SyzygyPath value {SEPARATOR}{DIRECTORY}{SEPARATOR}{SEPARATOR}{DIRECTORY}/five pieces\n\
         setoption name SyzygyPath value {SEPARATOR}{SEPARATOR}\nucinewgame\nisready\nquit\n"
    );
    let mut output = Vec::new();
    run_session(
        io::Cursor::new(commands),
        &mut output,
        "test",
        deepening::try_search,
    )?;
    assert_eq!(
        output,
        format!(
            "{FOUND}info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man).\nreadyok\n"
        )
        .as_bytes()
    );
    Ok(())
}

#[test]
fn new_game_reports_the_loaded_tables_after_a_held_move() -> io::Result<()> {
    // D91 keeps the command loop responsive during search. Stockfish 19
    // (edb0d9d, Engine::search_clear) reports after the search ends and resets.
    let commands = format!(
        "setoption name SyzygyPath value {DIRECTORY}\n\
         position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\ngo infinite nodes 0\n\
         ucinewgame\nucinewgame\nisready\nstop\nisready\nquit\n"
    );
    let (result, output) = run_probe_session(io::Cursor::new(commands), Vec::new())?;
    result?;
    assert_eq!(
        output,
        format!("{FOUND}readyok\nbestmove h8g8\n{FOUND}{FOUND}readyok\n").as_bytes()
    );
    Ok(())
}

#[test]
fn broken_tables_report_their_read_errors_with_input_still_open() -> io::Result<()> {
    // The four structural copies and the FEN come from broken.tsv. Keeping
    // input open ensures the command loop receives the error outside release.
    for (directory, suffix, reason) in [
        ("wdl-bad-magic", "rtbw", "has a bad magic number"),
        ("wdl-truncated", "rtbw", "has the wrong size"),
        ("dtz-bad-magic", "rtbz", "has a bad magic number"),
        ("dtz-truncated", "rtbz", "has the wrong size"),
    ] {
        let broken = Path::new(DIRECTORY).join("broken").join(directory);
        let commands = format!(
            "setoption name SyzygyPath value {}{SEPARATOR}{DIRECTORY}\n\
             position fen 8/8/3R4/1n6/8/5K1k/8/8 w - - 0 1\ngo infinite\n",
            broken.display()
        );
        let path = broken.join(format!("KRvKN.{suffix}"));

        let (result, output) = run_until_reply(commands, b"info string tablebase failed: ")?;

        assert_eq!(
            result.err().map(|error| error.kind()),
            Some(io::ErrorKind::InvalidData)
        );
        assert_eq!(
            output,
            format!(
                "{FOUND}info string tablebase failed: {} {reason}; exiting\n",
                path.display()
            )
            .as_bytes()
        );
    }
    Ok(())
}

// Queue stop before the worker's error so release, rather than the command
// loop, receives it. D130 requires the same diagnostic in either case.
#[test]
fn a_table_read_error_while_releasing_the_search_ends_the_session() -> io::Result<()> {
    let (input, events) = mpsc::channel();
    let (requests, _work) = mpsc::channel();
    for event in [
        Event::Line("go infinite".to_owned()),
        Event::Line("stop".to_owned()),
        Event::TablebaseError(io::Error::new(
            io::ErrorKind::InvalidData,
            "KRvKN.rtbw has a bad magic number",
        )),
    ] {
        input.send(event).map_err(io::Error::other)?;
    }
    drop(input);
    let mut output = Vec::new();

    let result = Session::new(events, requests).run(&mut output, "test");

    assert_eq!(
        result.err().map(|error| error.kind()),
        Some(io::ErrorKind::InvalidData)
    );
    assert_eq!(
        output,
        b"info string tablebase failed: KRvKN.rtbw has a bad magic number; exiting\n"
    );
    Ok(())
}

#[test]
fn accepted_syzygy_values_reach_the_worker() -> io::Result<()> {
    struct RecordingProbing(mpsc::Sender<TablebaseProbing>);

    impl WorkerTable for RecordingProbing {
        fn set_size(&mut self, _: usize) -> bool {
            unreachable!("no Hash command")
        }

        fn empty(&mut self) {
            unreachable!("no ucinewgame command")
        }

        fn set_directories(&mut self, _: &[String]) -> io::Result<TablebaseCounts> {
            unreachable!("no SyzygyPath command")
        }

        fn set_probing(&mut self, options: TablebaseProbing) {
            let _sent = self.0.send(options);
        }

        fn set_selective_search(&mut self, _: bool) {
            unreachable!("no SelectiveSearch command")
        }
    }

    // D155 and D110, including both endpoints for each spin option.
    let commands = b"setoption name SyzygyProbeDepth value 100\n\
        setoption name SyzygyProbeLimit value 0\n\
        setoption name Syzygy50MoveRule value FaLsE\n\
        setoption name SyzygyProbeDepth value 1\n\
        setoption name SyzygyProbeLimit value 7\n\
        setoption name Syzygy50MoveRule value TrUe\n\
        isready\nquit\n";
    let (sent, received) = mpsc::channel();
    let mut output = Vec::new();
    run_session_with_table(
        io::Cursor::new(commands),
        &mut output,
        "test",
        move || RecordingProbing(sent),
        |_, _, _| unreachable!("no go command"),
    )?;

    let actual: Vec<_> = received
        .try_iter()
        .map(|options| {
            (
                options.syzygy_probe_depth,
                options.syzygy_probe_limit,
                options.fifty_move_rule,
            )
        })
        .collect();
    assert_eq!(
        actual,
        [
            (100, 7, true),
            (100, 0, true),
            (100, 0, false),
            (1, 0, false),
            (1, 7, false),
            (1, 7, true),
        ]
    );
    assert_eq!(output, b"readyok\n");
    Ok(())
}

#[test]
fn invalid_syzygy_values_report_the_staged_reason_and_end_the_session() -> io::Result<()> {
    macro_rules! staged {
        ($($name:literal),+ $(,)?) => {
            [$(include_str!(concat!(
                "../../../../../verification/expectations/syzygy/sessions/options/", $name, ".uci"
            ))),+]
        };
    }

    for session in staged![
        "probe-depth-zero",
        "probe-depth-above-maximum",
        "probe-depth-not-a-number",
        "probe-depth-fraction",
        "probe-depth-no-value",
        "probe-depth-lowercase-name",
        "limit-negative",
        "limit-above-maximum",
        "limit-empty-value",
        "limit-two-values",
        "rule-not-a-word",
        "rule-number",
        "rule-no-value",
    ] {
        let command = session
            .lines()
            .filter_map(|line| line.strip_prefix("> "))
            .find(|command| command.starts_with("setoption "))
            .ok_or_else(|| io::Error::other("staged command missing"))?;
        let expected = session
            .lines()
            .filter_map(|line| line.strip_prefix("< "))
            .find(|reply| reply.starts_with("info string setoption failed: "))
            .ok_or_else(|| io::Error::other("staged diagnostic missing"))?;
        let mut output = Vec::new();
        let result = run_session(
            io::Cursor::new(format!("{command}\nisready\n")),
            &mut output,
            "test",
            deepening::try_search,
        );

        assert_eq!(
            result.err().map(|error| error.kind()),
            Some(io::ErrorKind::InvalidInput),
            "{command}"
        );
        assert_eq!(output, format!("{expected}\n").as_bytes(), "{command}");
    }
    Ok(())
}

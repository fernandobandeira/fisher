#![cfg(test)]

use std::path::Path;

use super::*;

const DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-data/syzygy");
const FOUND: &str = "info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).\n";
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
    let (result, output) = run_until_reply(commands, b"bestmove ");
    result?;
    let output = String::from_utf8(output).map_err(io::Error::other)?;
    assert!(output.contains(" tbhits 1 time "), "{output}");
    assert!(output.ends_with("bestmove h8g8\n"), "{output}");
    Ok(())
}

struct WaitForReply(mpsc::Receiver<()>);

impl Read for WaitForReply {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        self.0
            .recv_timeout(HANG_TIMEOUT)
            .map_err(io::Error::other)?;
        Ok(0)
    }
}

struct FinishAfterReply {
    prefix: &'static [u8],
    bytes: Vec<u8>,
    finished: mpsc::Sender<()>,
}

impl Write for FinishAfterReply {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        let last = self.bytes.rsplit(|&byte| byte == b'\n').nth(1);
        if last.is_some_and(|line| line.starts_with(self.prefix)) {
            self.finished.send(()).map_err(io::Error::other)?;
        }
        Ok(())
    }
}

fn run_until_reply(commands: String, prefix: &'static [u8]) -> (io::Result<()>, Vec<u8>) {
    let (finished, reply) = mpsc::channel();
    let input = io::Cursor::new(commands).chain(WaitForReply(reply));
    let mut output = FinishAfterReply {
        prefix,
        bytes: Vec::new(),
        finished,
    };
    let result = run_session(input, &mut output, "test", deepening::try_search);
    (result, output.bytes)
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
    let mut output = Vec::new();
    run_session(
        io::Cursor::new(commands),
        &mut output,
        "test",
        deepening::try_search,
    )?;
    assert_eq!(
        output,
        format!("{FOUND}readyok\nbestmove h8g8\n{FOUND}{FOUND}readyok\n").as_bytes()
    );
    Ok(())
}

#[test]
fn broken_tables_report_their_read_errors_with_input_still_open() {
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

        let (result, output) = run_until_reply(commands, b"info string tablebase failed: ");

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

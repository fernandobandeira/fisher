#![cfg(test)]

use super::*;

const DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-data/syzygy");
const FOUND: &str = "info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).\n";
const SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };

#[test]
fn catalog_counts_follow_each_accepted_path_and_game_reset() -> io::Result<()> {
    // D129 and the staged found-files, whitespace, no-value and empty sessions.
    let commands = format!(
        "setoption name syzygypath value {DIRECTORY}\nucinewgame\n\
         setoption name SyzygyPath value {DIRECTORY}{SEPARATOR}{DIRECTORY}/five \t pieces\n\
         setoption name SyzygyPath value <empty>\nucinewgame\n\
         setoption name SyzygyPath value {DIRECTORY}\n\
         setoption name SyzygyPath\nucinewgame\nisready\nquit\n"
    );
    let mut output = Vec::new();
    run_engine_session(io::Cursor::new(commands), &mut output, "test")?;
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
fn a_missing_directory_or_empty_catalog_reports_one_reason_and_ends_the_session() {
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
        let result = run_engine_session(io::Cursor::new(commands), &mut output, "test");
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
    let (finished, best_move) = mpsc::channel();
    let input = io::Cursor::new(commands).chain(WaitForBestMove(best_move));
    let mut output = FinishAfterBestMove {
        bytes: Vec::new(),
        finished,
    };
    run_engine_session(input, &mut output, "test")?;
    let output = String::from_utf8(output.bytes).map_err(io::Error::other)?;
    assert!(output.contains(" tbhits 1 time "), "{output}");
    assert!(output.ends_with("bestmove h8g8\n"), "{output}");
    Ok(())
}

struct WaitForBestMove(mpsc::Receiver<()>);

impl Read for WaitForBestMove {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        self.0
            .recv_timeout(HANG_TIMEOUT)
            .map_err(io::Error::other)?;
        Ok(0)
    }
}

struct FinishAfterBestMove {
    bytes: Vec<u8>,
    finished: mpsc::Sender<()>,
}

impl Write for FinishAfterBestMove {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        let last = self.bytes.rsplit(|&byte| byte == b'\n').nth(1);
        if last.is_some_and(|line| line.starts_with(b"bestmove ")) {
            self.finished.send(()).map_err(io::Error::other)?;
        }
        Ok(())
    }
}

#[test]
fn a_broken_table_reports_its_read_error_and_ends_the_session() {
    // Same broken table and position as expectations/syzygy/broken.tsv.
    let broken = format!("{DIRECTORY}/broken/wdl-bad-magic");
    let commands = format!(
        "setoption name SyzygyPath value {broken}{SEPARATOR}{DIRECTORY}\n\
         position fen 8/8/3R4/1n6/8/5K1k/8/8 w - - 0 1\ngo depth 1\nquit\n"
    );
    let mut output = Vec::new();

    let result = run_engine_session(io::Cursor::new(commands), &mut output, "test");

    assert_eq!(
        result.err().map(|error| error.kind()),
        Some(io::ErrorKind::InvalidData)
    );
    assert_eq!(
        output,
        format!("{FOUND}info string tablebase failed: {broken}/KRvKN.rtbw has a bad magic number; exiting\n")
            .as_bytes()
    );
}

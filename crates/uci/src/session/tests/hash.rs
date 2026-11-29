#![cfg(test)]
//! Staged by fisher-a2q.1.1: what the session does with a Hash change, seen
//! from the table's side, for fisher-a2q.1.2 (D101, D102, D105, D46).
//! Nothing declares this module yet. fisher-a2q.1.2 activates it with
//! `mod hash;` in `session/tests.rs` and writes the body of the one seam,
//! `run_with_table`.
//!
//! The binary cannot show these: a table change takes too little time to
//! race `isready` reliably, and memory that cannot be had cannot be asked
//! for without asking the operating system for it (D100: no check asks for
//! more than 64 MiB). So the checks script the worker's table: each change
//! takes a known time, and the script says whether the memory was had.
//! The expected values come from D101, D102 and D105, and the texts are
//! the ones fisher-a2q.1.1 proposes; the owner reads them before merge.

use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex, PoisonError, mpsc},
    time::Duration,
};

use deepening::{SearchReport, SearchRequest};

/// What fisher sends before it ends on a value it cannot honour (D102).
const BAD_VALUE: &str =
    "info string setoption failed: Hash requires an integer from 1 to 33554432; exiting";

/// What fisher sends before it ends when the memory cannot be had (D101),
/// for a value of 1024. Stockfish 19 writes `Failed to allocate 1024MB for
/// transposition table.` to standard error and exits with `EXIT_FAILURE`
/// (sf_19, edb0d9d, src/tt.cpp lines 193 to 197); fisher writes to standard
/// output, as D102 says.
const NO_MEMORY: &str = "info string setoption failed: could not allocate 1024 MiB for the transposition table; exiting";

const REJECTED: &str = "info string setoption rejected: waiting for stop";

/// Long enough that a reply sent without waiting for the change is written
/// before the change ends, on any machine the tests run on.
const CHANGE_TIME: Duration = Duration::from_millis(200);

const HANG_TIMEOUT: Duration = Duration::from_secs(30);

/// A change the worker made to its table, logged when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// An accepted Hash value: the table becomes this many MiB, and empty.
    Size(usize),
    /// `ucinewgame`: the table is emptied and keeps its size.
    Emptied,
}

/// The worker's table as these checks script it.
struct ScriptedTable {
    changes: Arc<Mutex<Vec<Change>>>,
    memory_had: bool,
}

impl ScriptedTable {
    /// Where the worker sets the size of its `deepening::Game` (D103). Takes
    /// `CHANGE_TIME`, logs the change, and says whether the memory was had.
    fn set_size(&mut self, mib: usize) -> bool {
        std::thread::sleep(CHANGE_TIME);
        if self.memory_had {
            log(&self.changes).push(Change::Size(mib));
        }
        self.memory_had
    }

    /// Where the worker empties its table at `ucinewgame`. Takes
    /// `CHANGE_TIME` and logs the change.
    fn empty(&mut self) {
        std::thread::sleep(CHANGE_TIME);
        log(&self.changes).push(Change::Emptied);
    }
}

/// The seam, written by fisher-a2q.1.2: runs the session of `run_session`
/// over `input` and `output`, with one difference. Its worker holds `table`
/// in place of the table of its `deepening::Game`: an accepted Hash value
/// calls `ScriptedTable::set_size` where the worker would set the size of
/// the game's table, and `ucinewgame` calls `ScriptedTable::empty` where the
/// worker would call `Game::new_game`. Nothing else calls them, the table
/// the worker starts with included. Each search goes to `search`. It may
/// change how it reaches the session's private parts, never what the
/// session does.
fn run_with_table(
    input: impl Read + Send + 'static,
    output: impl Write,
    table: ScriptedTable,
    search: impl FnMut(SearchRequest, &mut dyn FnMut(SearchReport)) + Send + 'static,
) -> io::Result<()> {
    // fisher-a2q.1.2 replaces this body.
    super::run_session_with_table(input, output, "test", table, search)
}

fn log<T>(changes: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    changes.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Each line fisher writes, with how many table changes had ended when it
/// was written.
#[derive(Clone)]
struct Recorder {
    lines: Arc<Mutex<Vec<(String, usize)>>>,
    changes: Arc<Mutex<Vec<Change>>>,
    pending: Vec<u8>,
}

impl Write for Recorder {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        while let Some(end) = self.pending.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let text = String::from_utf8_lossy(line.split_last().map_or(&[][..], |(_, l)| l));
            let ended = log(&self.changes).len();
            log(&self.lines).push((text.into_owned(), ended));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Input that stays open after its lines until the hang timeout, so a
/// session that ends before then ended by itself.
struct OpenInput {
    lines: Cursor<Vec<u8>>,
    _keep_open: mpsc::Sender<()>,
    open: mpsc::Receiver<()>,
}

impl OpenInput {
    fn new(lines: &str) -> Self {
        let (keep_open, open) = mpsc::channel();
        Self {
            lines: Cursor::new(lines.as_bytes().to_vec()),
            _keep_open: keep_open,
            open,
        }
    }
}

impl Read for OpenInput {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.lines.read(buffer)?;
        if read == 0 {
            // Nothing arrives on this channel: wait out the hang timeout.
            drop(self.open.recv_timeout(HANG_TIMEOUT));
        }
        Ok(read)
    }
}

/// What one session wrote and did to its table.
struct Run {
    result: io::Result<()>,
    lines: Vec<(String, usize)>,
    changes: Vec<Change>,
    searches: usize,
}

fn run(input: impl Read + Send + 'static, memory_had: bool) -> Run {
    let changes = Arc::new(Mutex::new(Vec::new()));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let searches = Arc::new(Mutex::new(0));
    let counted = Arc::clone(&searches);
    let recorder = Recorder {
        lines: Arc::clone(&lines),
        changes: Arc::clone(&changes),
        pending: Vec::new(),
    };
    let table = ScriptedTable {
        changes: Arc::clone(&changes),
        memory_had,
    };
    let result = run_with_table(input, recorder, table, move |request, report| {
        *log(&counted) += 1;
        // An infinite search runs until it is interrupted.
        let started = std::time::Instant::now();
        while request.limits.infinite
            && !request.interrupt.load(std::sync::atomic::Ordering::Relaxed)
            && started.elapsed() < HANG_TIMEOUT
        {
            std::thread::sleep(Duration::from_millis(1));
        }
        report(SearchReport::BestMove(
            request.position.legal_moves().into_iter().next(),
        ));
    });
    let lines = log(&lines).clone();
    let changes = log(&changes).clone();
    let searches = *log(&searches);
    Run {
        result,
        lines,
        changes,
        searches,
    }
}

fn texts(lines: &[(String, usize)]) -> Vec<&str> {
    lines.iter().map(|(text, _)| text.as_str()).collect()
}

/// D105: `readyok` comes after an accepted Hash change has taken effect,
/// so the time to make a table never comes out of the next `go`'s clock.
/// Fails on the copy that answers `isready` at once, as fisher does today.
#[test]
fn readyok_waits_for_an_accepted_hash_change() {
    let run = run(Cursor::new("setoption name Hash value 64\nisready\n"), true);
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(run.changes, [Change::Size(64)]);
    assert_eq!(run.lines, [("readyok".to_owned(), 1)]);
}

/// D105: `readyok` comes after the emptying at `ucinewgame` has taken
/// effect. Fails on the copy that answers `isready` at once, and on the
/// copy that waits for a Hash change but not for the emptying. `isready`
/// during a search is still answered at once: `new_game.rs` in `fisher`
/// sends `ucinewgame` and `isready` during a search and waits for
/// `readyok` before `stop`, so a session that waited there would hang.
#[test]
fn readyok_waits_for_the_emptying_at_ucinewgame() {
    let run = run(Cursor::new("ucinewgame\nisready\n"), true);
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(run.changes, [Change::Emptied]);
    assert_eq!(run.lines, [("readyok".to_owned(), 1)]);
}

/// D105: every accepted value reaches the table, the value already set
/// too, in the order sent, the name in any case, and with no response;
/// `readyok` follows all of them. Fails on the copy that skips a value
/// equal to the size in hand.
#[test]
fn every_accepted_value_reaches_the_table() {
    let run = run(
        Cursor::new(concat!(
            "setoption name Hash value 16\n",
            "setoption name hAsH value 16\n",
            "setoption name Hash value 1\n",
            "isready\n",
        )),
        true,
    );
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(
        run.changes,
        [Change::Size(16), Change::Size(16), Change::Size(1)]
    );
    assert_eq!(run.lines, [("readyok".to_owned(), 3)]);
}

/// D101, D102: when the memory for an accepted value cannot be had, fisher
/// sends one info string that says what it could not do and ends with an
/// error, which the binary turns into a non-zero exit status. It answers
/// nothing after it and starts no search, while its input is still open.
/// Fails on the copy that keeps the table it had and plays on (rejected in
/// D101), and on the copy that ends without a word.
#[test]
fn memory_that_cannot_be_had_ends_the_session() {
    let run = run(
        OpenInput::new("setoption name Hash value 1024\nisready\ngo depth 1\n"),
        false,
    );
    assert!(run.result.is_err(), "the session ended cleanly");
    assert_eq!(texts(&run.lines), [NO_MEMORY]);
    assert_eq!(run.searches, 0);
}

/// D102: a malformed or out-of-range value ends fisher before it reaches
/// the table. The sessions in `expectations/hash/` cover each kind of value
/// through the binary; this one shows the table untouched. Fails on the
/// copy that sets the table to 1 MiB before it ends.
#[test]
fn a_bad_value_ends_the_session_without_touching_the_table() {
    let run = run(
        OpenInput::new("setoption name Hash value 0\nisready\n"),
        true,
    );
    assert!(run.result.is_err(), "the session ended cleanly");
    assert_eq!(texts(&run.lines), [BAD_VALUE]);
    assert!(run.changes.is_empty(), "{:?}", run.changes);
}

/// D46: during a search a Hash change is rejected and never reaches the
/// table, nor does a value that would end fisher when idle. Fails on the
/// copy that applies a Hash change during a search, and on the copy that
/// checks the value before it checks for a search.
#[test]
fn a_hash_change_during_a_search_does_not_reach_the_table() {
    let run = run(
        Cursor::new(concat!(
            "go infinite\n",
            "setoption name Hash value 1\n",
            "setoption name Hash value 0\n",
            "isready\n",
            "stop\n",
        )),
        true,
    );
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert!(run.changes.is_empty(), "{:?}", run.changes);
    let lines = texts(&run.lines);
    assert_eq!(lines.get(..3), Some(&[REJECTED, REJECTED, "readyok"][..]));
    assert!(
        lines
            .get(3)
            .is_some_and(|line| line.starts_with("bestmove ")),
        "{lines:?}"
    );
}

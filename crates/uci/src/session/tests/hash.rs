#![cfg(test)]
//! What the session does with a Hash change, seen from the table's side
//! (D101, D102, D105, D46).
//!
//! The binary cannot show these: a table change takes too little time to
//! race `isready` reliably, and memory that cannot be had cannot be asked
//! for without asking the operating system for it (D100: no check asks for
//! more than 64 MiB). So the checks script the worker's table. A change
//! ends only when the check releases it, and the script says whether the
//! memory was had. The check sends input as it goes and keeps it open until
//! it has its verdict, so a session that ends must end by itself. The
//! expected values come from D101, D102 and D105, and the texts are the
//! ones fisher-a2q.1.1 proposes; the owner reads them before merge.

use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread,
    time::{Duration, Instant},
};

use deepening::{SearchReport, SearchRequest};

use super::HANG_TIMEOUT;

/// What fisher sends before it ends on a value it cannot honour (D102).
const BAD_VALUE: &str =
    "info string setoption failed: Hash requires an integer from 1 to 33554432; exiting";

/// What fisher sends before it ends when the memory cannot be had (D101),
/// for a value of 32. Stockfish 19 writes `Failed to allocate 32MB for
/// transposition table.` to standard error and exits with `EXIT_FAILURE`
/// (`sf_19`, edb0d9d, src/tt.cpp lines 193 to 197); fisher writes to
/// standard output, as D102 says.
const NO_MEMORY: &str =
    "info string setoption failed: could not allocate 32 MiB for the transposition table; exiting";

const REJECTED: &str = "info string setoption rejected: waiting for stop";

/// How long a `readyok` check holds a change back after the session has
/// taken `isready`, and requires no `readyok`. A session that answers
/// without waiting for the change answers within it, and one that answers
/// after a fixed delay does too unless every `isready` takes longer than
/// this.
const WITHHELD: Duration = Duration::from_secs(1);

/// A change the worker made to its table, logged when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// An accepted Hash value: the table becomes this many MiB, and empty.
    Size(usize),
    /// `ucinewgame`: the table is emptied and keeps its size.
    Emptied,
}

/// The worker's table as these checks script it. Each change says it has
/// begun, then waits until the check releases it, or until the check lets
/// every change through, and only then ends. A held change never ends by
/// itself: however long the check takes, it ends only on a release or when
/// the check drops its sender, which a check that fails also does as it
/// unwinds.
struct ScriptedTable {
    begun: mpsc::Sender<Change>,
    release: mpsc::Receiver<()>,
    ended: Arc<Mutex<Vec<Change>>>,
    memory_had: bool,
}

impl ScriptedTable {
    /// Where the worker sets the size of its `deepening::Game` (D103). Ends
    /// when released, logs the change if the memory was had, and says
    /// whether it was.
    fn set_size(&mut self, mib: usize) -> bool {
        self.wait_for_release(Change::Size(mib));
        if self.memory_had {
            log(&self.ended).push(Change::Size(mib));
        }
        self.memory_had
    }

    /// Where the worker empties its table at `ucinewgame`. Ends when
    /// released, and logs the change.
    fn empty(&mut self) {
        self.wait_for_release(Change::Emptied);
        log(&self.ended).push(Change::Emptied);
    }

    fn wait_for_release(&self, change: Change) {
        // A check that no longer listens has its verdict already.
        self.begun.send(change).unwrap_or_default();
        // A check that lets every change through, or that has unwound, has
        // dropped its sender.
        self.release.recv().unwrap_or_default();
    }
}

/// Runs the session of `run_session`
/// over `input` and `output`, with one difference. Its worker holds `table`
/// in place of the table of its `deepening::Game`: an accepted Hash value
/// calls `ScriptedTable::set_size` with the value sent, where the worker
/// would set the size of the game's table, and `ucinewgame` calls
/// `ScriptedTable::empty` where the worker would call `Game::new_game`.
/// Nothing else calls them, the table the worker starts with included. The
/// substitute is the table the worker holds, not the code that reaches it:
/// the worker passes the value to `ScriptedTable::set_size` by the same
/// code that, in every other build, passes it to the game's setter by a
/// direct call. Each search goes to `search`. It may change how it reaches
/// the session's private parts, never what the session does.
fn run_with_table(
    input: impl Read + Send + 'static,
    output: impl Write,
    table: ScriptedTable,
    search: impl FnMut(SearchRequest, &mut dyn FnMut(SearchReport)) + Send + 'static,
) -> io::Result<()> {
    struct Table(ScriptedTable);

    impl super::WorkerTable for Table {
        fn set_size(&mut self, mib: usize) -> bool {
            self.0.set_size(mib)
        }

        fn set_directories(
            &mut self,
            directories: &[String],
        ) -> io::Result<deepening::TablebaseCounts> {
            deepening::Game::default().set_tablebase_directories(directories)
        }

        fn set_probing(&mut self, _: deepening::TablebaseProbing) {}

        fn set_selective_search(&mut self, _: bool) {
            unreachable!("no SelectiveSearch command")
        }

        fn empty(&mut self) {
            self.0.empty();
        }
    }

    let mut search = search;
    super::run_session_with_table(
        input,
        output,
        "test",
        || Table(table),
        move |_, request, report| {
            search(request, &mut |event| report(event, 0));
            Ok(())
        },
    )
}

fn log<T>(changes: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    changes.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Each line fisher writes, with how many table changes had ended when it
/// was written. Each line also goes to the check as it is written.
struct Recorder {
    lines: Arc<Mutex<Vec<(String, usize)>>>,
    ended: Arc<Mutex<Vec<Change>>>,
    written: mpsc::Sender<String>,
    pending: Vec<u8>,
}

impl Write for Recorder {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        while let Some(end) = self.pending.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let text =
                String::from_utf8_lossy(line.split_last().map_or(&[][..], |(_, l)| l)).into_owned();
            let ended = log(&self.ended).len();
            log(&self.lines).push((text.clone(), ended));
            self.written.send(text).unwrap_or_default();
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The session's input: what the check sends, in order, and its end only
/// when the check closes it. Each time the session asks for more after it
/// has taken everything sent, `asked` hears of it.
struct Input {
    sent: mpsc::Receiver<Vec<u8>>,
    unread: Cursor<Vec<u8>>,
    asked: mpsc::Sender<()>,
}

impl Read for Input {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.unread.read(buffer)?;
        if read > 0 || buffer.is_empty() {
            return Ok(read);
        }
        self.asked.send(()).unwrap_or_default();
        match self.sent.recv() {
            Ok(bytes) => {
                self.unread = Cursor::new(bytes);
                self.unread.read(buffer)
            }
            Err(mpsc::RecvError) => Ok(0),
        }
    }
}

/// A session on its own thread, and what it has done so far.
struct Running {
    input: Option<mpsc::Sender<Vec<u8>>>,
    asked: mpsc::Receiver<()>,
    written: mpsc::Receiver<String>,
    begun: mpsc::Receiver<Change>,
    release: Option<mpsc::Sender<()>>,
    finished: mpsc::Receiver<io::Result<()>>,
    lines: Arc<Mutex<Vec<(String, usize)>>>,
    ended: Arc<Mutex<Vec<Change>>>,
    searches: Arc<Mutex<usize>>,
}

impl Running {
    /// Starts a session whose table changes end only when released, with
    /// the memory for every size had.
    fn with_held_changes() -> io::Result<Self> {
        Self::start(true)
    }

    /// Starts a session whose table changes end as soon as they begin.
    fn new(memory_had: bool) -> io::Result<Self> {
        let mut session = Self::start(memory_had)?;
        session.release = None;
        Ok(session)
    }

    fn start(memory_had: bool) -> io::Result<Self> {
        let (sent, input) = mpsc::channel();
        let (asked_sender, asked) = mpsc::channel();
        let (written_sender, written) = mpsc::channel();
        let (begun_sender, begun) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let (finished_sender, finished) = mpsc::channel();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let ended = Arc::new(Mutex::new(Vec::new()));
        let searches = Arc::new(Mutex::new(0));
        let recorder = Recorder {
            lines: Arc::clone(&lines),
            ended: Arc::clone(&ended),
            written: written_sender,
            pending: Vec::new(),
        };
        let table = ScriptedTable {
            begun: begun_sender,
            release: released,
            ended: Arc::clone(&ended),
            memory_had,
        };
        let input = Input {
            sent: input,
            unread: Cursor::new(Vec::new()),
            asked: asked_sender,
        };
        let counted = Arc::clone(&searches);
        thread::Builder::new().spawn(move || {
            let result = run_with_table(input, recorder, table, move |request, report| {
                *log(&counted) += 1;
                scripted_search(&request, report);
            });
            finished_sender.send(result).unwrap_or_default();
        })?;
        let session = Self {
            input: Some(sent),
            asked,
            written,
            begun,
            release: Some(release),
            finished,
            lines,
            ended,
            searches,
        };
        session.taken()?;
        Ok(session)
    }

    /// Sends `lines`, and returns once the session has taken all of them.
    fn send(&self, lines: &str) -> io::Result<()> {
        self.queue(lines)?;
        self.taken()
    }

    /// Queues `lines` for the session and returns at once, without waiting
    /// for it to read them or to ask for more. The input stays open.
    fn queue(&self, lines: &str) -> io::Result<()> {
        self.input
            .as_ref()
            .ok_or_else(|| io::Error::other("input already closed"))?
            .send(lines.as_bytes().to_vec())
            .map_err(io::Error::other)
    }

    fn taken(&self) -> io::Result<()> {
        self.asked
            .recv_timeout(HANG_TIMEOUT)
            .map_err(|_| io::Error::other("the session did not take its input"))
    }

    /// The next change that begins, if one begins within the hang timeout.
    fn begun(&self) -> Option<Change> {
        self.begun.recv_timeout(HANG_TIMEOUT).ok()
    }

    /// Every change that has begun and not yet been taken by `begun`, in
    /// the order they began.
    fn begun_so_far(&self) -> Vec<Change> {
        self.begun.try_iter().collect()
    }

    /// Lets one held change end.
    fn release(&self) -> io::Result<()> {
        self.release
            .as_ref()
            .ok_or_else(|| io::Error::other("every change is already let through"))?
            .send(())
            .map_err(io::Error::other)
    }

    /// The next line the session writes within `timeout`.
    fn next_line(&self, timeout: Duration) -> Option<String> {
        self.written.recv_timeout(timeout).ok()
    }

    /// How the session ended, if it ends within the hang timeout. Its input
    /// stays open unless the check closed it.
    fn outcome(&self) -> Option<io::Result<()>> {
        self.finished.recv_timeout(HANG_TIMEOUT).ok()
    }

    /// Ends the input, as a GUI that closes the pipe does.
    fn close(&mut self) {
        self.input = None;
    }

    /// Closes the input, lets every change through and waits for the end.
    fn finish(mut self) -> Run {
        self.close();
        self.release = None;
        let result = self
            .outcome()
            .unwrap_or_else(|| Err(io::Error::other("the session did not end")));
        self.into_run(result)
    }

    fn into_run(self, result: io::Result<()>) -> Run {
        Run {
            result,
            lines: log(&self.lines).clone(),
            changes: log(&self.ended).clone(),
            searches: *log(&self.searches),
        }
    }
}

/// Sends a `bestmove`, after an interrupt if the search is infinite.
fn scripted_search(request: &SearchRequest, report: &mut dyn FnMut(SearchReport)) {
    let started = Instant::now();
    while request.limits.infinite
        && !request.interrupt.load(std::sync::atomic::Ordering::Relaxed)
        && started.elapsed() < HANG_TIMEOUT
    {
        thread::sleep(Duration::from_millis(1));
    }
    report(SearchReport::BestMove(
        request.position.legal_moves().into_iter().next(),
        None,
    ));
}

/// What one session wrote and did to its table.
struct Run {
    result: io::Result<()>,
    lines: Vec<(String, usize)>,
    changes: Vec<Change>,
    searches: usize,
}

fn texts(lines: &[(String, usize)]) -> Vec<&str> {
    lines.iter().map(|(text, _)| text.as_str()).collect()
}

/// Sends `change`, which must begin and be held, then `isready`, and
/// requires no `readyok` while the change is held and `readyok` once it is
/// released.
fn readyok_after_the_held_change(change: &str, expected: Change) -> io::Result<()> {
    let session = Running::with_held_changes()?;
    session.send(change)?;
    assert_eq!(session.begun(), Some(expected), "the change did not begin");
    session.send("isready\n")?;
    assert_eq!(
        session.next_line(WITHHELD),
        None,
        "a line while the change was held"
    );
    session.release()?;
    assert_eq!(
        session.next_line(HANG_TIMEOUT).as_deref(),
        Some("readyok"),
        "no readyok after the change was released"
    );
    let run = session.finish();
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(run.changes, [expected]);
    assert_eq!(run.lines, [("readyok".to_owned(), 1)]);
    Ok(())
}

/// D105: `readyok` comes after an accepted Hash change has taken effect,
/// so the time to make a table never comes out of the next `go`'s clock.
/// Fails on the copy that answers `isready` at once, as fisher does today,
/// and on the copy that answers after a fixed delay.
#[test]
fn readyok_waits_for_an_accepted_hash_change() -> io::Result<()> {
    readyok_after_the_held_change("setoption name Hash value 64\n", Change::Size(64))
}

/// D105: `readyok` comes after the emptying at `ucinewgame` has taken
/// effect. Fails on the copy that answers `isready` at once, on the copy
/// that answers after a fixed delay, and on the copy that waits for a Hash
/// change but not for the emptying.
#[test]
fn readyok_waits_for_the_emptying_at_ucinewgame() -> io::Result<()> {
    readyok_after_the_held_change("ucinewgame\n", Change::Emptied)
}

/// `isready` during a search is answered at once, even with an emptying
/// queued behind that search: the emptying cannot begin before the search
/// ends, and `new_game.rs` in `fisher` waits for `readyok` before `stop`.
/// Fails on the copy that waits for every queued change before `readyok`.
#[test]
fn isready_during_a_search_is_answered_at_once() -> io::Result<()> {
    let session = Running::with_held_changes()?;
    session.send("go infinite\nucinewgame\nisready\n")?;
    assert_eq!(
        session.next_line(HANG_TIMEOUT).as_deref(),
        Some("readyok"),
        "no readyok during the search"
    );
    session.send("stop\n")?;
    assert!(
        session
            .next_line(HANG_TIMEOUT)
            .is_some_and(|line| line.starts_with("bestmove ")),
        "no bestmove after stop"
    );
    assert_eq!(session.begun(), Some(Change::Emptied));
    let run = session.finish();
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(run.changes, [Change::Emptied]);
    assert_eq!(run.lines.first(), Some(&("readyok".to_owned(), 0)));
    Ok(())
}

#[test]
fn a_game_reset_without_tables_leaves_the_command_loop_responsive() -> io::Result<()> {
    // D91 and D105: an unloaded reset has nothing to report. The command
    // loop can answer uci before the worker finishes, and isready waits.
    let session = Running::with_held_changes()?;
    session.send("ucinewgame\nuci\n")?;
    assert_eq!(session.begun(), Some(Change::Emptied));
    assert_eq!(
        session.next_line(HANG_TIMEOUT).as_deref(),
        Some("id name fisher test")
    );
    session.release()?;
    let run = session.finish();
    assert!(run.result.is_ok(), "{:?}", run.result);
    Ok(())
}

fn held_search_with_tablebase() -> io::Result<Running> {
    const TABLES: &str = concat!(
        "setoption name SyzygyPath value ",
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/fixtures/syzygy\n"
    );
    let found = super::syzygy::FOUND.trim_end();
    let session = Running::with_held_changes()?;
    session.send(TABLES)?;
    assert_eq!(session.next_line(HANG_TIMEOUT).as_deref(), Some(found));
    session
        .send("position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\ngo infinite\nucinewgame\nisready\n")?;
    assert_eq!(session.next_line(HANG_TIMEOUT).as_deref(), Some("readyok"));
    Ok(session)
}

#[test]
fn found_waits_for_the_held_game_reset() -> io::Result<()> {
    // D91 and Stockfish 19 edb0d9d, Engine::search_clear: report the
    // loaded tables after the search output and after the reset finishes.
    let found = super::syzygy::FOUND.trim_end();
    let session = held_search_with_tablebase()?;
    session.send("stop\n")?;
    assert_eq!(
        session.next_line(HANG_TIMEOUT).as_deref(),
        Some("bestmove h8g8")
    );
    assert_eq!(session.begun(), Some(Change::Emptied));
    assert_eq!(
        session.next_line(WITHHELD),
        None,
        "Found before reset acknowledgment"
    );
    session.release()?;
    assert_eq!(session.next_line(HANG_TIMEOUT).as_deref(), Some(found));
    let run = session.finish();
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(run.changes, [Change::Emptied]);
    assert_eq!(
        run.lines,
        [
            (found.to_owned(), 0),
            ("readyok".to_owned(), 0),
            ("bestmove h8g8".to_owned(), 0),
            (found.to_owned(), 1),
        ]
    );
    Ok(())
}

/// D100, D105: every accepted value reaches the table unchanged, the value
/// already set too, in the order sent, the name in any case, and with no
/// response; `readyok` follows all of them. 64 MiB is above the default
/// and the most any check asks for (D100). Fails on the copy that skips a
/// value equal to the size in hand, and on the copy that caps the size at
/// the default between the session and the worker's call to the table.
#[test]
fn every_accepted_value_reaches_the_table() -> io::Result<()> {
    let session = Running::new(true)?;
    session.send(concat!(
        "setoption name Hash value 16\n",
        "setoption name hAsH value 16\n",
        "setoption name Hash value 64\n",
        "setoption name Hash value 1\n",
        "isready\n",
    ))?;
    let run = session.finish();
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(
        run.changes,
        [
            Change::Size(16),
            Change::Size(16),
            Change::Size(64),
            Change::Size(1)
        ]
    );
    assert_eq!(run.lines, [("readyok".to_owned(), 4)]);
    Ok(())
}

/// Queues `lines` and requires `message` as the next line, then the end of
/// the session with an error. The check waits for the line and for the end
/// themselves, never for the session to read again, so a session that ends
/// passes however its reader is scheduled. The input stays open until the
/// verdict, so a session that needs any more input after `lines` does not
/// end, and fails. Returns the run and the changes that began.
fn ends_by_itself(session: Running, lines: &str, message: &str) -> io::Result<(Run, Vec<Change>)> {
    session.queue(lines)?;
    assert_eq!(
        session.next_line(HANG_TIMEOUT).as_deref(),
        Some(message),
        "the line before the end"
    );
    let Some(result) = session.outcome() else {
        return Err(io::Error::other(
            "the session did not end while its input was open",
        ));
    };
    assert!(result.is_err(), "the session ended cleanly");
    let begun = session.begun_so_far();
    Ok((session.into_run(result), begun))
}

/// D101, D102: when the memory for an accepted value cannot be had, fisher
/// sends one info string that says what it could not do and ends with an
/// error, which the binary turns into a non-zero exit status. The Hash
/// command is the last input: fisher ends by itself while its input is
/// still open, without another command. The value is 32: were the seam
/// wired to a real table, it would still ask for no more than 64 MiB. The
/// change to 32 MiB must have begun: the refusal comes from the table, and
/// `the_size_refused_is_accepted_when_its_memory_is_had` shows the same
/// request succeeds when the table has the memory. Fails on the copy that
/// keeps the table it had and plays on (rejected in D101), on the copy
/// that ends without a word, on the copy that ends only when its input
/// closes, on the copy that needs one more input after the refusal before
/// it ends, and on the copy whose worker says 32 MiB cannot be had without
/// asking the table.
#[test]
fn memory_that_cannot_be_had_ends_the_session() -> io::Result<()> {
    let (run, begun) = ends_by_itself(
        Running::new(false)?,
        "setoption name Hash value 32\n",
        NO_MEMORY,
    )?;
    assert_eq!(begun, [Change::Size(32)], "the changes that began");
    assert_eq!(texts(&run.lines), [NO_MEMORY]);
    assert!(run.changes.is_empty(), "{:?}", run.changes);
    Ok(())
}

/// D100, D101: the request that `memory_that_cannot_be_had_ends_the_session`
/// refuses is accepted when the table has the memory: 32 MiB reaches the
/// table and `readyok` follows. Fails on the copy whose worker says 32 MiB
/// cannot be had whatever the table says.
#[test]
fn the_size_refused_is_accepted_when_its_memory_is_had() -> io::Result<()> {
    let session = Running::new(true)?;
    session.send("setoption name Hash value 32\nisready\n")?;
    let run = session.finish();
    assert!(run.result.is_ok(), "{:?}", run.result);
    assert_eq!(run.changes, [Change::Size(32)]);
    assert_eq!(run.lines, [("readyok".to_owned(), 1)]);
    Ok(())
}

/// D101, D102: commands sent after a Hash value whose memory cannot be had
/// get no answer: fisher answers no `isready` and starts no search after
/// the refusal. All the commands are queued at once, as a GUI that does
/// not wait would send them.
#[test]
fn commands_after_memory_that_cannot_be_had_are_ignored() -> io::Result<()> {
    let (run, begun) = ends_by_itself(
        Running::new(false)?,
        "setoption name Hash value 32\nisready\ngo depth 1\n",
        NO_MEMORY,
    )?;
    assert_eq!(begun, [Change::Size(32)], "the changes that began");
    assert_eq!(texts(&run.lines), [NO_MEMORY]);
    assert_eq!(run.searches, 0);
    Ok(())
}

/// D102: a malformed or out-of-range value ends fisher before it reaches
/// the table, by itself while its input is still open. The sessions in
/// `verification/expectations/hash/` cover each kind of value through the binary; this
/// one shows the table untouched. Fails on the copy that sets the table to
/// 1 MiB before it ends, and on the copy that ends only when its input
/// closes.
#[test]
fn a_bad_value_ends_the_session_without_touching_the_table() -> io::Result<()> {
    let (run, begun) = ends_by_itself(
        Running::new(true)?,
        "setoption name Hash value 0\n",
        BAD_VALUE,
    )?;
    assert!(begun.is_empty(), "{begun:?}");
    assert_eq!(texts(&run.lines), [BAD_VALUE]);
    assert!(run.changes.is_empty(), "{:?}", run.changes);
    Ok(())
}

/// D46: during a search a Hash change is rejected and never reaches the
/// table, nor does a value that would end fisher when idle. Fails on the
/// copy that applies a Hash change during a search, and on the copy that
/// checks the value before it checks for a search.
#[test]
fn a_hash_change_during_a_search_does_not_reach_the_table() -> io::Result<()> {
    let session = Running::new(true)?;
    session.send(concat!(
        "go infinite\n",
        "setoption name Hash value 1\n",
        "setoption name Hash value 0\n",
        "isready\n",
        "stop\n",
    ))?;
    let run = session.finish();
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
    Ok(())
}

//! The checks of a Hash change that a GUI can see (D100, D105). The checks
//! speak UCI to the wired binary.
//!
//! Every check compares fisher with fisher: a search after a Hash change
//! against the same search in a fresh process, as the checks of
//! `ucinewgame` in `new_game.rs` do (D91). No node count is written down.
//! Each comparison that could pass for the wrong reason runs a control
//! first that shows the two sides can differ. No check asks for a table
//! above 64 MiB, and none sets the maximum (fisher-a2q.1.1).
//!
//! No check relies on a search that tells a size above the default from the
//! default. Above 16 MiB the table barely fills in a search a check can
//! afford, so whether 64 MiB searches otherwise than 16 depends on how the
//! search picks a cluster: with a stand-in at 1a6407f, depth 8 from the
//! starting position told 64 MiB from 16 by 18 nodes, by 122 with one
//! correct way of picking a cluster and by 1 with another, and told 64 from
//! 32 by nothing with either. `a_hash_of_sixty_four_mib_holds_its_memory`
//! sees the size instead in the memory fisher holds, which depends on no
//! search and no way of picking a cluster.

use std::{
    collections::BTreeMap,
    io,
    process::{Child, Command},
    sync::Mutex,
    time::{Duration, Instant},
};

use super::{Engine, HANG_TIMEOUT, TranscriptIo, search_info};

/// The position and setting of `new_game.rs`: a kept table changes the node
/// total of `GO` here.
const POSITION: &str = "position startpos moves e2e4 e7e5 g1f3 b8c6\n";
const MULTIPV: &str = "setoption name MultiPV value 2\n";
const GO: &str = "go depth 4\n";

/// A search that writes more positions than a table of 1 MiB holds, so its
/// results depend on the size of the table, whether the search stops at the
/// horizon or looks past it (fisher-esh.10). A table of 1 MiB holds 43,688
/// entries, one of 16 MiB 699,048 and one of 64 MiB 2,796,200
/// (`search`'s `table_size.rs`). Counted in copies of fisher whose table
/// records every write (at 3861dca, and with fisher-esh.5's quiescence
/// search), this search writes 45,409 distinct positions at the horizon and
/// 47,572 past it, so 1 MiB must give up at least 1,721 and 3,884 of them,
/// however the search picks a cluster (it gave up 13,948 and 17,164, and
/// reported 358,666 and 410,457 nodes against 356,371 and 404,677 at 16
/// MiB). 16 and 64 MiB report the same here; no check relies on them
/// differing. Kings and pawns alone make few positions past the horizon and
/// many with depth left, so each node writes more than from the starting
/// position. The search that stood here, the starting position at depth 6,
/// wrote 15,846 positions at the horizon and lost 230 of them to clusters
/// that happened to fill; past the horizon it wrote 5,222 and lost none,
/// and every size reported the same 34,641 nodes. Without the b-pawns, as
/// the review of pull request #238 found, the search costs about 40% less
/// than with them and still writes more than 1 MiB holds. The checks below
/// do not use these numbers: `the_size_reaches_the_search` fails if a later
/// change makes the sizes report the same here, and then this search must
/// write more again.
const SIZE_POSITION: &str = "position fen 4k3/p1pppppp/8/8/8/8/P1PPPPPP/4K3 w - - 0 1\n";
const SIZE_GO: &str = "go depth 10\n";

// Each depth-ten read gets 300 s, in fresh references and comparisons.
// The longest read took 126.0 s in contended Linux coverage at a 0.203-CPU
// quota. Round up from 126.0 × (120 / 51.8), using the margin from #256.
const SIZE_SEARCH_TIMEOUT: Duration = Duration::from_secs(300);

/// The first search of a process that searches `SIZE_GO` second. It only
/// leaves entries in the table, so it is shallow: each check that relies on
/// what it leaves has a control that shows the second search differs.
const FILL_GO: &str = "go depth 6\n";

/// What a searched `info` line reports, apart from nps and time.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Line {
    depth: String,
    multipv: u8,
    score: String,
    nodes: String,
    pv: String,
}

/// The lines of one search, and its `bestmove`.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Search {
    lines: Vec<Line>,
    bestmove: String,
}

fn hash(mib: u32) -> String {
    format!("setoption name Hash value {mib}\n")
}

/// Starts fisher and sends `commands`, then `isready`, and reads `readyok`:
/// whatever the commands changed has taken effect (D105).
fn start(commands: &[&str]) -> io::Result<Engine> {
    configure(Engine::start_exact()?, commands)
}

fn configure<I: TranscriptIo>(mut engine: I, commands: &[&str]) -> io::Result<I> {
    for command in commands {
        engine.send(command.as_bytes())?;
    }
    ready(&mut engine)?;
    Ok(engine)
}

/// Sends `isready` and requires `readyok` as the next line.
fn ready(engine: &mut impl TranscriptIo) -> io::Result<()> {
    engine.send(b"isready\n")?;
    let reply = engine.read_reply(engine.now() + HANG_TIMEOUT)?;
    if reply.as_deref() == Some("readyok") {
        Ok(())
    } else {
        Err(io::Error::other(format!("expected readyok, got {reply:?}")))
    }
}

/// Sends `go` and reads to its `bestmove`.
fn search(engine: &mut Engine, go: &str) -> io::Result<Search> {
    search_with_timeout(engine, go, HANG_TIMEOUT)
}

fn search_with_timeout(
    engine: &mut impl TranscriptIo,
    go: &str,
    timeout: Duration,
) -> io::Result<Search> {
    engine.send(go.as_bytes())?;
    read_search(engine, timeout)
}

fn size_search(engine: &mut impl TranscriptIo, mib: Option<u32>) -> io::Result<Search> {
    search_with_timeout(engine, SIZE_GO, SIZE_SEARCH_TIMEOUT)
        .map_err(|error| depth_ten_error(&error, mib))
}

fn depth_ten_error(error: &io::Error, mib: Option<u32>) -> io::Error {
    let size = mib.map_or_else(
        || "default Hash size (16 MiB)".to_owned(),
        |mib| format!("Hash {mib} MiB"),
    );
    io::Error::new(error.kind(), format!("depth-ten search at {size}: {error}"))
}

fn read_search(engine: &mut impl TranscriptIo, timeout: Duration) -> io::Result<Search> {
    let deadline = engine.now() + timeout;
    let mut lines = Vec::new();
    while let Some(reply) = engine.read_reply(deadline)? {
        if let Some(bestmove) = reply.strip_prefix("bestmove ") {
            return Ok(Search {
                lines,
                bestmove: bestmove.to_owned(),
            });
        }
        lines.push(line(&reply).ok_or_else(|| {
            io::Error::other(format!("expected a searched info line, got {reply:?}"))
        })?);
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

/// What a fresh process reports for `go` after `commands`.
fn fresh(commands: &[&str], go: &str) -> io::Result<Search> {
    let mut engine = start(commands)?;
    let result = search(&mut engine, go)?;
    quit(engine)?;
    Ok(result)
}

struct FreshSearches {
    by_size: BTreeMap<Option<u32>, Search>,
    failures_by_size: BTreeMap<Option<u32>, String>,
    first_timeout: Option<String>,
}

impl FreshSearches {
    const fn new() -> Self {
        Self {
            by_size: BTreeMap::new(),
            failures_by_size: BTreeMap::new(),
            first_timeout: None,
        }
    }
}

/// What a fresh process reports for `SIZE_GO` from `SIZE_POSITION` after
/// `Hash` is set to `mib`, or left at the default for `None`. A search is
/// the same in every fresh process. Keep the lock through the bounded search
/// so concurrent checks can reuse its result. A failed fresh search leaves
/// earlier results available. A timeout applies to all missing references.
/// Other failures apply to the requested size. A panic poisons the lock.
fn fresh_at_size(mib: Option<u32>) -> io::Result<Search> {
    static FRESH: Mutex<FreshSearches> = Mutex::new(FreshSearches::new());
    fresh_reference(&FRESH, mib, Engine::start_exact)
}

fn fresh_reference<I: TranscriptIo>(
    cache: &Mutex<FreshSearches>,
    mib: Option<u32>,
    start_engine: impl FnOnce() -> io::Result<I>,
) -> io::Result<Search> {
    fresh_at_size_with(cache, mib, SIZE_SEARCH_TIMEOUT, start_engine)
}

fn fresh_at_size_with<I: TranscriptIo>(
    cache: &Mutex<FreshSearches>,
    mib: Option<u32>,
    timeout: Duration,
    start_engine: impl FnOnce() -> io::Result<I>,
) -> io::Result<Search> {
    let mut fresh_results = cache
        .lock()
        .map_err(|_| io::Error::other("another check panicked while searching"))?;
    if let Some(found) = fresh_results.by_size.get(&mib) {
        return Ok(found.clone());
    }
    if let Some(failure) = fresh_results
        .first_timeout
        .as_ref()
        .or_else(|| fresh_results.failures_by_size.get(&mib))
    {
        return Err(io::Error::other(format!(
            "first fresh Hash search failed: {failure}"
        )));
    }
    match fresh_size_search(mib, timeout, start_engine)
        .map_err(|error| depth_ten_error(&error, mib))
    {
        Ok(result) => {
            fresh_results.by_size.insert(mib, result.clone());
            Ok(result)
        }
        Err(error) => {
            if error.kind() == io::ErrorKind::TimedOut {
                // Three silent fresh searches could spend 900 s waiting and
                // let the coverage job hit its limit before reporting the cause.
                fresh_results.first_timeout = Some(error.to_string());
            } else {
                fresh_results
                    .failures_by_size
                    .insert(mib, error.to_string());
            }
            Err(error)
        }
    }
}

fn fresh_size_search<I: TranscriptIo>(
    mib: Option<u32>,
    timeout: Duration,
    start_engine: impl FnOnce() -> io::Result<I>,
) -> io::Result<Search> {
    let set = mib.map(hash);
    let commands: Vec<&str> = set
        .iter()
        .map(String::as_str)
        .chain([SIZE_POSITION])
        .collect();
    let mut engine = configure(start_engine()?, &commands)?;
    let result = search_with_timeout(&mut engine, SIZE_GO, timeout)?;
    quit(engine)?;
    Ok(result)
}

mod fresh_search_tests {
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
        thread,
    };

    use super::{
        Command, Duration, Engine, FreshSearches, HANG_TIMEOUT, Mutex, Search, fresh_at_size_with,
        io,
    };

    const SHORT_TIMEOUT: Duration = Duration::from_secs(1);

    fn stand_in(mode: &str) -> io::Result<Engine> {
        Engine::spawn(Command::new("sh").args([
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/support/fresh_search_engine.sh"
            ),
            mode,
        ]))
    }

    #[test]
    fn a_silent_fresh_search_fails_its_waiters_after_one_attempt() -> io::Result<()> {
        let cache = Mutex::new(FreshSearches::new());
        let attempts = AtomicUsize::new(0);
        let start_engine = || {
            attempts.fetch_add(1, Ordering::Relaxed);
            stand_in("silent")
        };
        let cache = &cache;

        let first = thread::scope(|scope| -> io::Result<io::Error> {
            let (started, wait_for_start) = mpsc::sync_channel(0);
            let holder = scope.spawn(move || {
                fresh_at_size_with(cache, Some(1), SHORT_TIMEOUT, || {
                    let engine = start_engine();
                    started.send(()).map_err(io::Error::other)?;
                    engine
                })
            });
            wait_for_start
                .recv_timeout(HANG_TIMEOUT)
                .map_err(io::Error::other)?;
            let waiters = [Some(1), Some(16)].map(|mib| {
                scope.spawn(move || fresh_at_size_with(cache, mib, SHORT_TIMEOUT, start_engine))
            });
            let first = worker_failure(holder)?;
            assert_eq!(first.kind(), io::ErrorKind::TimedOut);
            assert_eq!(
                first.to_string(),
                "depth-ten search at Hash 1 MiB: timed out reading fisher stdout"
            );
            for waiter in waiters {
                let failure = worker_failure(waiter)?;
                assert_eq!(
                    failure.to_string(),
                    format!("first fresh Hash search failed: {first}")
                );
            }
            Ok(first)
        })?;
        let later = failed_search(fresh_at_size_with(
            cache,
            Some(64),
            SHORT_TIMEOUT,
            start_engine,
        ))?;
        assert_eq!(
            later.to_string(),
            format!("first fresh Hash search failed: {first}")
        );
        assert_eq!(attempts.load(Ordering::Relaxed), 1);
        Ok(())
    }

    fn worker_failure(
        worker: thread::ScopedJoinHandle<'_, io::Result<Search>>,
    ) -> io::Result<io::Error> {
        failed_search(
            worker
                .join()
                .map_err(|_| io::Error::other("search worker panicked"))?,
        )
    }

    fn failed_search(search: io::Result<Search>) -> io::Result<io::Error> {
        search
            .err()
            .ok_or_else(|| io::Error::other("expected the search to fail"))
    }

    #[test]
    fn a_malformed_reply_is_reused_only_for_its_hash_size() -> io::Result<()> {
        let cache = Mutex::new(FreshSearches::new());
        let attempts = AtomicUsize::new(0);
        let search_at = |mib| {
            fresh_at_size_with(&cache, Some(mib), SHORT_TIMEOUT, || {
                attempts.fetch_add(1, Ordering::Relaxed);
                stand_in("invalid-at-1")
            })
        };
        let first = failed_search(search_at(1))?;
        assert_eq!(first.kind(), io::ErrorKind::Other);
        assert_eq!(
            first.to_string(),
            "depth-ten search at Hash 1 MiB: expected a searched info line, got \"unexpected reply\""
        );
        let same_size = failed_search(search_at(1))?;
        assert_eq!(
            same_size.to_string(),
            format!("first fresh Hash search failed: {first}")
        );
        assert_eq!(attempts.load(Ordering::Relaxed), 1);

        let another_size = search_at(64)?;
        assert_eq!(another_size.bestmove, "e1d1");
        assert_eq!(attempts.load(Ordering::Relaxed), 2);
        Ok(())
    }

    #[test]
    fn a_cached_hash_size_survives_a_failure_at_another_size() -> io::Result<()> {
        for (mode, kind, cause) in [
            (
                "silent-at-64",
                io::ErrorKind::TimedOut,
                "timed out reading fisher stdout",
            ),
            (
                "invalid-at-64",
                io::ErrorKind::Other,
                "expected a searched info line, got \"unexpected reply\"",
            ),
        ] {
            let cache = Mutex::new(FreshSearches::new());
            let search_at =
                |mib| fresh_at_size_with(&cache, Some(mib), SHORT_TIMEOUT, || stand_in(mode));
            let one = search_at(1)?;
            let failure = failed_search(search_at(64))?;
            assert_eq!(failure.kind(), kind);
            assert_eq!(
                failure.to_string(),
                format!("depth-ten search at Hash 64 MiB: {cause}")
            );
            let reused = fresh_at_size_with::<Engine>(&cache, Some(1), SHORT_TIMEOUT, || {
                Err(io::Error::other("the cached size must not start a process"))
            })?;
            assert_eq!(reused, one);
        }
        Ok(())
    }
}

mod depth_ten_read_tests {
    use std::cell::Cell;

    use super::super::{Ending, read_timeout};
    use super::{
        Duration, FreshSearches, Instant, Mutex, Search, TranscriptIo, fresh_reference, io,
        size_search,
    };

    struct DeadlineProbe<'a> {
        now: Instant,
        deadline: &'a Cell<Option<Duration>>,
        ready: bool,
    }

    impl TranscriptIo for DeadlineProbe<'_> {
        fn send(&mut self, command: &[u8]) -> io::Result<()> {
            self.ready = command == b"isready\n";
            Ok(())
        }

        fn close_input(&mut self) {}

        fn now(&self) -> Instant {
            self.now
        }

        fn read_reply(&mut self, deadline: Instant) -> io::Result<Option<String>> {
            if self.ready {
                return Ok(Some("readyok".to_owned()));
            }
            self.deadline.set(Some(deadline.duration_since(self.now)));
            Err(read_timeout())
        }

        fn wait_for_exit(&mut self, _: Duration) -> io::Result<Ending> {
            Ok(Ending::Code(0))
        }
    }

    #[test]
    fn the_fresh_depth_ten_read_uses_300_seconds_and_names_the_default_size() -> io::Result<()> {
        let cache = Mutex::new(FreshSearches::new());
        let deadline = Cell::new(None);
        let result = fresh_reference(&cache, None, || {
            Ok(DeadlineProbe {
                now: Instant::now(),
                deadline: &deadline,
                ready: false,
            })
        });
        check_timeout(result, deadline.get(), "default Hash size (16 MiB)")
    }

    #[test]
    fn the_comparison_depth_ten_read_uses_300_seconds_and_names_its_size() -> io::Result<()> {
        let deadline = Cell::new(None);
        let mut engine = DeadlineProbe {
            now: Instant::now(),
            deadline: &deadline,
            ready: false,
        };
        let result = size_search(&mut engine, Some(64));
        check_timeout(result, deadline.get(), "Hash 64 MiB")
    }

    fn check_timeout(
        result: io::Result<Search>,
        deadline: Option<Duration>,
        size: &str,
    ) -> io::Result<()> {
        let timeout = result
            .err()
            .ok_or_else(|| io::Error::other("expected a read timeout"))?;
        assert_eq!(deadline, Some(Duration::from_secs(300)));
        assert_eq!(timeout.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            timeout.to_string(),
            format!("depth-ten search at {size}: timed out reading fisher stdout")
        );
        Ok(())
    }
}

/// The second of two identical searches of `GO` from `POSITION` with
/// `MULTIPV`, in one process, with `between` sent between them.
fn searched_twice(between: &[&str]) -> io::Result<Search> {
    second_of_two(&[POSITION, MULTIPV], [GO, GO], between, None)
}

/// The second of two searches, `first` then `second`, in one process
/// started with `commands`, with `between` sent between them and `readyok`
/// read before the second.
fn second_of_two(
    commands: &[&str],
    [first, second]: [&str; 2],
    between: &[&str],
    mib: Option<u32>,
) -> io::Result<Search> {
    let mut engine = start(commands)?;
    search(&mut engine, first)?;
    for command in between {
        engine.send(command.as_bytes())?;
    }
    ready(&mut engine)?;
    let result = if second == SIZE_GO {
        size_search(&mut engine, mib)?
    } else {
        search(&mut engine, second)?
    };
    quit(engine)?;
    Ok(result)
}

/// D105: an accepted Hash value empties the table, also the value already
/// set (16 MiB, the default of D100). After `setoption name Hash value 16`
/// a search reports what a fresh process reports. The control shows the
/// same second search without the change reports something else, as the
/// table is kept (D83). Fails on fisher before fisher-a2q.1.2, which ignores
/// the option, and on the copy that skips the change when the value is the
/// one already set.
#[test]
fn hash_of_the_size_already_set_empties_the_table() -> io::Result<()> {
    let expected = fresh(&[POSITION, MULTIPV], GO)?;
    assert_ne!(
        searched_twice(&[])?,
        expected,
        "control: without a Hash change the second search reports what a fresh process does"
    );
    assert_eq!(searched_twice(&[hash(16).as_str()])?, expected);
    Ok(())
}

/// D105: a value other than the one set empties the table too, and the
/// search then reports what a fresh process that set the same value first
/// reports. Fails on fisher before fisher-a2q.1.2, and on the copy that
/// keeps the table it has until the next `ucinewgame`.
#[test]
fn hash_of_another_size_empties_the_table() -> io::Result<()> {
    let expected = fresh(&[hash(1).as_str(), POSITION, MULTIPV], GO)?;
    assert_ne!(
        searched_twice(&[])?,
        expected,
        "control: without a Hash change the second search reports what a fresh process does"
    );
    assert_eq!(searched_twice(&[hash(1).as_str()])?, expected);
    Ok(())
}

/// D105: a Hash change keeps the position and the `MultiPV` setting. The
/// change comes after both, before any search, and the search reports what
/// a fresh process that set the size first reports: the position of
/// `POSITION`, two variations at each depth. Fails on the copy that sets
/// the starting position at a Hash change, and on the one that sets the
/// default `MultiPV`.
#[test]
fn a_hash_change_keeps_the_position_and_the_multipv_setting() -> io::Result<()> {
    let expected = fresh(&[hash(8).as_str(), POSITION, MULTIPV], GO)?;
    assert!(
        expected.lines.iter().any(|line| line.multipv == 2),
        "control: the fresh search reports two variations"
    );
    assert_eq!(fresh(&[POSITION, MULTIPV, hash(8).as_str()], GO)?, expected);
    Ok(())
}

/// D100: the default is 16 MiB, and an accepted value sizes the table the
/// search uses. `SIZE_GO` reports the same in a fresh process that set 16
/// and in one that set nothing, and something else in one that set 1.
/// Fails on fisher before fisher-a2q.1.2, which ignores the option, and on
/// the copy that holds the size in the session but builds every table at
/// 16 MiB.
#[test]
fn the_size_reaches_the_search() -> io::Result<()> {
    let default = fresh_at_size(None)?;
    assert_eq!(fresh_at_size(Some(16))?, default);
    assert_ne!(
        fresh_at_size(Some(1))?,
        default,
        "a table of 1 MiB reports what one of 16 MiB does here; make SIZE_GO deeper"
    );
    Ok(())
}

/// D105: an accepted value takes effect before `readyok`, whether it grows
/// the table or shrinks it, with no `ucinewgame`. A process searches
/// `FILL_GO`, sets another size, reads `readyok` and searches `SIZE_GO`; that
/// search must report what a fresh process at the new size reports.
/// The changes are from the default to 64 MiB, the sequence the fourth
/// review ran, from 1 to 64 and from 64 to 1. Two controls show the
/// comparisons can fail: a fresh process at 1 MiB reports something else
/// than one at 64, as a table of 1 MiB fills in `SIZE_GO`; and for each
/// change, the second search with no Hash change, on the table the first
/// one left, reports something else than the fresh process at the new
/// size. Fails on the copy that applies a smaller size at once but keeps a
/// larger one pending until `ucinewgame`, and on the copy that does the
/// reverse, whether or not either empties the table it keeps. From the
/// default to 64 MiB it can catch only a copy that keeps the table it has:
/// emptied, a table of 16 MiB reports here what one of 64 does.
#[test]
fn a_hash_change_sizes_the_next_search() -> io::Result<()> {
    let one = fresh_at_size(Some(1))?;
    let sixty_four = fresh_at_size(Some(64))?;
    assert_ne!(
        one, sixty_four,
        "control: a table of 1 MiB reports what one of 64 MiB does here; make SIZE_GO deeper"
    );
    for (from, to, expected) in [
        (None, 64, &sixty_four),
        (Some(1), 64, &sixty_four),
        (Some(64), 1, &one),
    ] {
        let set = from.map(hash);
        let commands: Vec<&str> = set
            .iter()
            .map(String::as_str)
            .chain([SIZE_POSITION])
            .collect();
        assert_ne!(
            &second_of_two(&commands, [FILL_GO, SIZE_GO], &[], from)?,
            expected,
            "control: from {from:?} MiB with no Hash change, the second search reports \
             what a fresh process at {to} MiB does"
        );
        assert_eq!(
            &second_of_two(
                &commands,
                [FILL_GO, SIZE_GO],
                &[hash(to).as_str()],
                Some(to)
            )?,
            expected,
            "Hash {to} after a search from {from:?} MiB"
        );
    }
    Ok(())
}

/// D105: `ucinewgame` keeps the size. A process sets 1 MiB, searches
/// `FILL_GO`, sends `ucinewgame` and searches `SIZE_GO`: that search reports
/// what a fresh process at 1 MiB reports (D91). `the_size_reaches_the_search` shows that
/// one at 16 MiB reports something else. Fails on the copy whose
/// `ucinewgame` builds a table of the default size.
#[test]
fn ucinewgame_keeps_the_size() -> io::Result<()> {
    let expected = fresh_at_size(Some(1))?;
    let mut engine = start(&[hash(1).as_str(), SIZE_POSITION])?;
    search(&mut engine, FILL_GO)?;
    engine.send(b"ucinewgame\n")?;
    ready(&mut engine)?;
    let after = size_search(&mut engine, Some(1))?;
    quit(engine)?;
    assert_eq!(after, expected);
    Ok(())
}

/// D46, D105: a Hash change sent while a `go` holds its move is rejected
/// with the diagnostic of D46 and changes nothing: the next `go` starts
/// from the table the held `go` left, at the size set before it. The held
/// `go` stops itself at a known depth, so what it left does not depend on
/// timing. A second process sends the same commands without the Hash
/// change; the next `go` must report what that one reports, and that must
/// differ from a fresh process, or the check could not tell an emptied
/// table from a kept one. The values are 16 (an accepted value would empty
/// the table), 1 (it would also resize it) and 0 (idle, it would end
/// fisher, D102). Fails on the copy that applies a Hash change during a
/// search, and on the copy that checks the value before it checks for a
/// search.
#[test]
fn a_hash_change_while_a_move_is_held_changes_nothing() -> io::Result<()> {
    let fresh_search = fresh(&[POSITION, MULTIPV], GO)?;
    let (warm_held, warm_after) = hold_then_search(None)?;
    assert_ne!(
        warm_after, fresh_search,
        "control: without a Hash change the next go reports what a fresh process does"
    );
    for mib in [16, 1, 0] {
        let (held, after) = hold_then_search(Some(mib))?;
        assert_eq!(held, warm_held, "the go that held its move, Hash {mib}");
        assert_eq!(after, warm_after, "the next go, Hash {mib}");
    }
    Ok(())
}

/// Searches once, then runs `go depth 4 infinite`. After its last line it
/// sends the Hash change if asked and requires the rejection of D46, then
/// `isready`, and `stop` after `readyok`. Returns that search and the next
/// `go`.
fn hold_then_search(mib: Option<u32>) -> io::Result<(Search, Search)> {
    let mut engine = start(&[POSITION, MULTIPV])?;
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
                if let Some(mib) = mib {
                    engine.send(hash(mib).as_bytes())?;
                    let rejection = engine.read_reply(deadline)?;
                    assert_eq!(
                        rejection.as_deref(),
                        Some("info string setoption rejected: waiting for stop"),
                        "Hash {mib} while the move is held"
                    );
                }
                engine.send(b"isready\n")?;
            }
        } else {
            return Err(io::Error::other(format!("unexpected reply {reply:?}")));
        }
    }
    Err(io::Error::other("fisher closed its output before bestmove"))
}

/// The least resident memory, in KiB, that a fisher set to 64 MiB holds
/// beyond a fisher set to 1 MiB: half way between what a table of 64 MiB
/// and one of 16 MiB hold beyond one of 1 MiB, worked out from the bytes of
/// whole clusters in `table_size.rs` of `search` (1 KiB = 1,024 bytes):
///
/// - 64 MiB: 67,108,800 bytes. 1 MiB: 1,048,512 bytes. 16 MiB:
///   16,777,152 bytes.
/// - 64 against 1: 67,108,800 - 1,048,512 = 66,060,288 bytes = 64,512 KiB.
/// - 16 against 1: 16,777,152 - 1,048,512 = 15,728,640 bytes = 15,360 KiB.
/// - Half way: (64,512 + 15,360) / 2 = 39,936 KiB, 24,576 KiB (24 MiB) from
///   each.
///
/// Measured by the check author on 2026-11-29 with a stand-in at 4507b24,
/// whose table writes every entry when it is made: on macOS, 67,744 KiB at
/// 64 MiB and 3,232 KiB at 1 MiB; on Linux (Debian bookworm, aarch64),
/// 67,672 and 3,160. Both are 64,512 KiB apart, as worked out. Three
/// faulty copies that keep a table of 16 MiB at 64 were 15,360 to
/// 15,392 KiB apart on both.
const SIXTY_FOUR_OVER_ONE_KIB: u64 = 39_936;

/// D100, D103: an accepted value of 64 MiB gives the search a table of
/// 64 MiB, seen through the binary as the memory fisher holds. A fresh
/// fisher sets the size, empties the table with `ucinewgame`, which writes
/// every entry, and answers `readyok`; then the operating system reports
/// the memory it holds resident, by `ps -o rss=`, which reads KiB on macOS
/// and on Linux. Comparing two sizes cancels the memory fisher holds for
/// everything else.
///
/// The check needs a `ps` on the path that takes `-o rss=` and `-p`, as
/// those of macOS and of procps on Linux do: the standard library cannot
/// read a process's resident memory. Without one it fails with the error
/// of the spawn, or of reading the report, and does not pass.
///
/// Fails on the copy whose setter builds the table of the size asked and
/// then keeps a default one above 16 MiB, on the copy whose constructor
/// outside a test build stops at 16 MiB, and on the copy whose worker
/// passes at most 16 to the setter of its `Game`: each holds about
/// 15,360 KiB more at 64 than at 1. As the check sends `ucinewgame`, a
/// build that keeps a size pending until `ucinewgame` passes it;
/// `a_hash_change_sizes_the_next_search` fails that build.
#[test]
fn a_hash_of_sixty_four_mib_holds_its_memory() -> io::Result<()> {
    let one = resident_kib(1)?;
    let sixty_four = resident_kib(64)?;
    assert!(
        sixty_four.saturating_sub(one) >= SIXTY_FOUR_OVER_ONE_KIB,
        "fisher held {sixty_four} KiB at 64 MiB and {one} KiB at 1 MiB, \
         less than {SIXTY_FOUR_OVER_ONE_KIB} KiB apart"
    );
    Ok(())
}

/// The resident memory, in KiB, of a fresh fisher set to `mib` MiB, its
/// table emptied, as `ps -o rss=` reports it after `readyok`. The table's
/// pages are resident because the emptying at `ucinewgame` writes every
/// entry. Before it sets its size, each process makes the default table
/// and then frees it. The allocator need not keep the same amount of that
/// table in both, since it can reuse the space differently for a request
/// of 1 MiB and one of 64 MiB; the margin covers it. Even if only the
/// process set to 1 MiB kept the whole default table, about 16,384 KiB
/// (16,777,152 bytes), a correct build would still be about
/// 64,512 - 16,384 = 48,128 KiB apart, above `SIXTY_FOUR_OVER_ONE_KIB`
/// (39,936 KiB).
///
/// `MallocLargeCache=0` stops the system allocator of macOS from keeping a
/// freed block of 64 MiB resident for reuse. It matters to a faulty build
/// that makes the table asked for and then frees it: without it, a
/// stand-in set to 64 MiB and then to 1 MiB still held 85,200 KiB, the
/// freed table of 64 MiB included, and the copy that frees the table of
/// 64 MiB and keeps a default one passed. Linux ignores the variable.
/// Whether glibc returns such a freed block to the system depends on its
/// mmap threshold, which its tunables can change; with the defaults it
/// did, and that copy failed in the Linux run of
/// `SIXTY_FOUR_OVER_ONE_KIB`.
fn resident_kib(mib: u32) -> io::Result<u64> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fisher"));
    command.env("MallocLargeCache", "0");
    let mut engine = Engine::spawn(&mut command)?;
    engine.send(hash(mib).as_bytes())?;
    engine.send(b"ucinewgame\n")?;
    ready(&mut engine)?;
    let id = engine
        .child
        .as_ref()
        .map(Child::id)
        .ok_or_else(|| io::Error::other("fisher is not running"))?;
    let report = Command::new("ps")
        .args(["-o", "rss=", "-p", &id.to_string()])
        .output()?;
    let kib = String::from_utf8_lossy(&report.stdout)
        .trim()
        .parse()
        .map_err(|error| io::Error::other(format!("ps did not report a size: {error}")))?;
    quit(engine)?;
    Ok(kib)
}

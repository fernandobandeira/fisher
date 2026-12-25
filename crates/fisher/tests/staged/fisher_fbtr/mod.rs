//! Dormant UCI playback of the reviewed fisher-fbtr.1 sessions.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use super::{RequiredFields, cases, playback, verify_info};
use crate::{
    Engine, HANG_TIMEOUT, LEGAL_BESTMOVE, SearchInfo, Session, TranscriptIo, bestmove_words,
    principal_variation::{self, Horizon},
    reference_move, reported_score, repository_root, search_info,
};
use shakmaty::Position as _;

const SESSIONS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/fisher-fbtr/sessions.tsv"
));
const REPORTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/fisher-fbtr/reports.tsv"
));

type Entry = BTreeMap<&'static str, &'static str>;

struct Corpus {
    sessions: Vec<Entry>,
    reports: Vec<Entry>,
    full: PathBuf,
    wdl: WdlDirectory,
}

impl Corpus {
    fn open() -> io::Result<Self> {
        let sessions = cases(SESSIONS);
        let reports = cases(REPORTS);
        assert_eq!(sessions.len(), 42, "staged sessions");
        assert_eq!(reports.len(), 206, "staged reports");
        let full = repository_root().join("verification/fixtures/syzygy");
        let wdl = WdlDirectory::copy(&full)?;
        Ok(Self {
            sessions,
            reports,
            full,
            wdl,
        })
    }

    fn record(
        &self,
        entry: &Entry,
        selective: bool,
        parent: Option<&Path>,
    ) -> io::Result<(Session<Engine>, Replies)> {
        let engine = match parent {
            None => Engine::start()?,
            Some(parent) => Engine::spawn(Command::new(parent).current_dir(repository_root()))?,
        };
        let mut session = Session::new(engine, HANG_TIMEOUT);
        send(&mut session, "uci")?;
        handshake(&mut session, "uciok")?;
        send(
            &mut session,
            &format!("setoption name SelectiveSearch value {selective}"),
        )?;
        send(
            &mut session,
            &format!("setoption name MultiPV value {}", entry.required("multipv")),
        )?;
        self.set_tables(&mut session, entry.required("tables"))?;
        send(&mut session, "isready")?;
        handshake(&mut session, "readyok")?;
        send(
            &mut session,
            &format!("position {}", entry.required("position")),
        )?;
        send(&mut session, &format!("go {}", entry.required("go")))?;
        let replies = Replies::read(&mut session)?;
        // Quit the process without marking the go as interrupted in the runner.
        session.io.send(b"quit\n")?;
        if let Some(extra) = session.io.read_reply(Instant::now() + HANG_TIMEOUT)? {
            return Err(io::Error::other(format!(
                "unexpected output after bestmove: {extra}"
            )));
        }
        session.io.wait_for_success(HANG_TIMEOUT)?;
        Ok((session, replies))
    }

    fn set_tables(&self, session: &mut Session<Engine>, tables: &str) -> io::Result<()> {
        let path = match tables {
            "none" => return Ok(()),
            "wdl" => &self.wdl.0,
            "dtz" | "limit-3" | "rule-off" => &self.full,
            _ => return Err(io::Error::other(format!("unknown staged tables {tables}"))),
        };
        send(
            session,
            &format!("setoption name SyzygyPath value {}", path.display()),
        )?;
        match tables {
            "limit-3" => send(session, "setoption name SyzygyProbeLimit value 3"),
            "rule-off" => send(session, "setoption name Syzygy50MoveRule value false"),
            _ => Ok(()),
        }
    }
}

struct WdlDirectory(PathBuf);

impl WdlDirectory {
    fn copy(full: &Path) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let instant = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        let directory = std::env::temp_dir().join(format!(
            "fisher-fbtr-wdl-{}-{}-{}",
            std::process::id(),
            instant.as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory)?;
        let copy = Self(directory);
        for entry in fs::read_dir(full)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "rtbw")
            {
                let name = path
                    .file_name()
                    .ok_or_else(|| io::Error::other("missing table name"))?;
                fs::copy(&path, copy.0.join(name))?;
            }
        }
        assert_eq!(fs::read_dir(&copy.0)?.count(), 35, "WDL-only fixture");
        Ok(copy)
    }
}

impl Drop for WdlDirectory {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn send(session: &mut Session<Engine>, command: &str) -> io::Result<()> {
    let line = format!("{command}\n");
    session.io.send(line.as_bytes())?;
    session.track_input(line.as_bytes());
    Ok(())
}

fn handshake(session: &mut Session<Engine>, marker: &str) -> io::Result<()> {
    let deadline = Instant::now() + HANG_TIMEOUT;
    while let Some(line) = session.io.read_reply(deadline)? {
        if line == marker {
            return Ok(());
        }
    }
    Err(io::Error::other(format!("stdout closed before {marker}")))
}

struct Replies {
    reports: Vec<String>,
    bestmove: String,
}

impl Replies {
    fn read(session: &mut Session<Engine>) -> io::Result<Self> {
        let deadline = Instant::now() + HANG_TIMEOUT;
        let mut reports = Vec::new();
        while let Some(line) = session.io.read_reply(deadline)? {
            if bestmove_words(&line).is_some() {
                return Ok(Self {
                    reports,
                    bestmove: line,
                });
            }
            if search_info(&line).is_none() {
                return Err(io::Error::other(format!(
                    "unexpected search reply {line:?}"
                )));
            }
            reports.push(line);
        }
        Err(io::Error::other("search stdout closed before bestmove"))
    }

    fn info(&self) -> impl Iterator<Item = SearchInfo<'_>> {
        self.reports.iter().map(|line| {
            search_info(line).unwrap_or_else(|| unreachable!("recorded non-report: {line}"))
        })
    }

    fn nodes(&self) -> io::Result<BTreeMap<u8, u64>> {
        let mut depths = BTreeMap::new();
        for info in self.info() {
            let full = info
                .full
                .ok_or_else(|| io::Error::other("missing searched variation"))?;
            let depth = info.depth.parse().map_err(io::Error::other)?;
            let nodes = info.nodes.parse().map_err(io::Error::other)?;
            if full.multipv == 1 && depths.insert(depth, nodes).is_some() {
                return Err(io::Error::other(format!(
                    "duplicate first place at depth {depth}"
                )));
            }
        }
        Ok(depths)
    }
}

fn check_end(entry: &Entry, replies: &Replies, context: &str) -> io::Result<()> {
    let final_depth = replies
        .info()
        .last()
        .ok_or_else(|| io::Error::other("no final report"))?
        .depth;
    let go = entry.required("go");
    let mate_limit = go
        .strip_prefix("mate ")
        .and_then(|rest| rest.split_whitespace().next())
        .map(str::parse::<u16>)
        .transpose()
        .map_err(io::Error::other)?;
    let qualifying = replies.info().find(|info| {
        info.full.as_ref().is_some_and(|full| full.multipv == 1)
            && mate_limit.is_some_and(|limit| {
                info.score
                    .strip_prefix("mate ")
                    .and_then(|score| score.parse::<i16>().ok())
                    .is_some_and(|mate| mate.unsigned_abs() <= limit)
            })
    });
    let reason = if qualifying.is_some() {
        "mate"
    } else {
        "depth"
    };
    assert_eq!(
        (final_depth, reason),
        (entry.required("last-depth"), entry.required("ends-by")),
        "{context}: last finished depth and stopping condition (qualifying mate: {:?})",
        qualifying.as_ref().map(|info| (info.depth, info.score))
    );
    if let Some(mate) = qualifying {
        assert_eq!(
            mate.depth, final_depth,
            "{context}: search continued after mate"
        );
    }
    Ok(())
}

fn check_replay(session: &mut Session<Engine>, info: &SearchInfo<'_>) -> io::Result<()> {
    let root = session.search_position("ranked report replay")?;
    let search = session
        .searches
        .front_mut()
        .ok_or_else(|| io::Error::other("missing go"))?;
    search.prepare_tables()?;
    let tables = search.tables.as_ref().map(|tables| {
        (
            tables,
            search.eligible_root_moves.as_deref().unwrap_or_default(),
        )
    });
    let depth = info.depth.parse().map_err(io::Error::other)?;
    let full = info
        .full
        .as_ref()
        .ok_or_else(|| io::Error::other("missing searched variation"))?;
    principal_variation::verify_under(
        Horizon::LookedPast,
        tables,
        &root.earlier,
        &root.chess,
        depth,
        reported_score(info.score, depth)?,
        full.pv.split_whitespace(),
    )
    .map_err(io::Error::other)?;
    // This runner also proves each reported mate over the eligible defences.
    verify_info(session, info)
}

fn accepts(alternatives: &str, actual: &str) -> bool {
    alternatives == "*"
        || alternatives
            .split(" | ")
            .any(|candidate| candidate == actual)
}

fn check_report(
    session: &mut Session<Engine>,
    entry: &Entry,
    info: &SearchInfo<'_>,
    context: &str,
) -> io::Result<()> {
    let full = info
        .full
        .as_ref()
        .ok_or_else(|| io::Error::other("missing searched variation"))?;
    let depth = entry.required("depth");
    let place: u8 = entry.number("place");
    let movement = entry.required("move");
    assert_eq!(
        (info.depth, full.multipv),
        (depth, place),
        "{context}: depth and place"
    );
    check_replay(session, info).map_err(|error| {
        io::Error::other(format!("{context} depth {depth} place {place}: {error}"))
    })?;
    assert_eq!(
        full.pv.split_whitespace().next(),
        Some(movement),
        "{context} depth {depth} place {place}: move"
    );
    assert!(
        accepts(entry.required("score"), info.score),
        "{context} depth {depth} place {place}: score {}, expected {}",
        info.score,
        entry.required("score")
    );
    assert!(
        accepts(entry.required("line"), full.pv),
        "{context} depth {depth} place {place}: variation {:?}, expected {:?}",
        full.pv,
        entry.required("line")
    );
    if entry.required("report") == "shortened" {
        check_mating_completion(session, entry, full.pv, context)?;
    }
    Ok(())
}

fn check_mating_completion(
    session: &Session<Engine>,
    entry: &Entry,
    variation: &str,
    context: &str,
) -> io::Result<()> {
    let mut position = session.search_position("shortened variation")?.chess;
    for word in variation.split_whitespace() {
        let movement = reference_move(&position, word)
            .ok_or_else(|| io::Error::other(format!("{context}: illegal move {word}")))?;
        position.play_unchecked(movement);
    }
    let complete = entry.required("full-line").split(" | ").any(|candidate| {
        candidate.rsplit_once(' ').is_some_and(|(prefix, last)| {
            prefix == variation
                && reference_move(&position, last).is_some_and(|movement| {
                    let mut finished = position.clone();
                    finished.play_unchecked(movement);
                    finished.is_checkmate()
                })
        })
    });
    assert!(
        complete,
        "{context}: {variation:?} cannot complete a staged mate in one ply"
    );
    Ok(())
}

fn check_bestmove(
    session: &mut Session<Engine>,
    entry: &Entry,
    replies: &Replies,
    context: &str,
) -> io::Result<()> {
    playback::verify_end(session, None)?;
    let (movement, ponder) =
        bestmove_words(&replies.bestmove).ok_or_else(|| io::Error::other("invalid bestmove"))?;
    assert_eq!(movement, entry.required("bestmove"), "{context}: bestmove");
    match entry.required("ponder") {
        "*" => {}
        "none" => assert_eq!(ponder, None, "{context}: stray ponder move"),
        expected => assert_eq!(ponder, Some(expected), "{context}: ponder move"),
    }
    // A staged tie still requires the actual reply on the shown variation.
    session.expect_bestmove(LEGAL_BESTMOVE, &replies.bestmove)
}

fn play_reports(selective: bool) -> io::Result<()> {
    let corpus = Corpus::open()?;
    let mut visited = 0;
    for entry in &corpus.sessions {
        let name = entry.required("session");
        let context = format!("{name} SelectiveSearch={selective}");
        let (mut session, replies) = corpus.record(entry, selective, None)?;
        let expected: Vec<_> = corpus
            .reports
            .iter()
            .filter(|report| report.required("session") == name)
            .collect();
        for (info, report) in replies.info().zip(&expected) {
            check_report(&mut session, report, &info, &context)?;
            visited += 1;
        }
        assert_eq!(
            replies.reports.len(),
            expected.len(),
            "{context}: report count"
        );
        check_bestmove(&mut session, entry, &replies, &context)?;
    }
    assert_eq!(visited, corpus.reports.len(), "staged reports played");
    Ok(())
}

fn play_endings(selective: bool) -> io::Result<()> {
    let corpus = Corpus::open()?;
    // Diagnose early release separately from the correctness of the mate score.
    for entry in &corpus.sessions {
        let name = entry.required("session");
        let (_, replies) = corpus.record(entry, selective, None)?;
        check_end(
            entry,
            &replies,
            &format!("{name} SelectiveSearch={selective}"),
        )?;
    }
    Ok(())
}

#[test]
fn exact_uci_replays_every_staged_report() -> io::Result<()> {
    play_reports(false)
}

#[test]
fn selective_uci_replays_every_staged_report() -> io::Result<()> {
    play_reports(true)
}

#[test]
fn exact_uci_reaches_every_staged_stopping_point() -> io::Result<()> {
    play_endings(false)
}

#[test]
fn selective_uci_reaches_every_staged_stopping_point() -> io::Result<()> {
    play_endings(true)
}

#[test]
#[ignore = "requires a fisher executable built from the actual production parent"]
fn common_depth_nodes_match_the_parent() -> io::Result<()> {
    let parent = std::env::var_os("FISHER_FBTR_PARENT")
        .ok_or_else(|| io::Error::other("set FISHER_FBTR_PARENT"))?;
    let parent = fs::canonicalize(parent)?;
    let corpus = Corpus::open()?;
    for entry in &corpus.sessions {
        for mode in [false, true] {
            let context = format!("{} SelectiveSearch={mode}", entry.required("session"));
            let (_, before) = corpus.record(entry, mode, Some(&parent))?;
            let (_, after) = corpus.record(entry, mode, None)?;
            compare_nodes(entry, &before.nodes()?, &after.nodes()?, &context);
        }
    }
    Ok(())
}

fn compare_nodes(
    entry: &Entry,
    before: &BTreeMap<u8, u64>,
    after: &BTreeMap<u8, u64>,
    context: &str,
) {
    let last_before = before.last_key_value().map(|(&depth, _)| depth);
    let last_after = after.last_key_value().map(|(&depth, _)| depth);
    let last = last_before
        .zip(last_after)
        .map_or(0, |(before, after)| before.min(after));
    assert!(last > 0, "{context}: no common finished depths");
    if entry.required("go").starts_with("depth ") {
        let fixed = Some(entry.number("last-depth"));
        assert_eq!(
            (last_before, last_after),
            (fixed, fixed),
            "{context}: fixed-depth completion"
        );
    }
    for depth in 1..=last {
        let (expected, actual) = (before.get(&depth), after.get(&depth));
        assert!(
            expected.is_some() && actual.is_some(),
            "{context}: missing finished depth {depth}"
        );
        assert_eq!(actual, expected, "{context}: nodes at common depth {depth}");
    }
}

mod commands;
mod mates;
pub(super) mod playback;

#[path = "../fisher_fbtr/mod.rs"]
mod ranked_reports;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use shakmaty::Position as _;

use super::{
    Delimiter, Engine, HANG_TIMEOUT, Record, Session, TranscriptIo, bestmove_words, checked_score,
    load_transcript, record_error, reference_move, reported_score, search_info, verify_node_rate,
};

const INVENTORY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/selective-search/sessions.tsv"
));
const PREFIX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/exact-search-prefix.txt"
));
const MATES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/mates.tsv"
));

pub(super) trait RequiredFields<'a> {
    fn required(&self, name: &str) -> &'a str;

    fn number<T: std::str::FromStr>(&self, name: &str) -> T {
        let value = self.required(name);
        value
            .parse()
            .unwrap_or_else(|_| unreachable!("invalid {name} in staged data: {value:?}"))
    }
}

impl<'a> RequiredFields<'a> for BTreeMap<&str, &'a str> {
    fn required(&self, name: &str) -> &'a str {
        self.get(name)
            .copied()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| unreachable!("missing {name} in {self:?}"))
    }
}

fn cases(text: &str) -> Vec<BTreeMap<&str, &str>> {
    let mut cases = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .peekable();
    let columns: Vec<_> = cases
        .next()
        .unwrap_or_else(|| unreachable!("missing table header"))
        .split('\t')
        .collect();
    assert!(
        cases.peek().is_some(),
        "no rows under staged header {columns:?}"
    );
    assert!(
        columns.iter().all(|name| !name.trim().is_empty()),
        "empty staged column: {columns:?}"
    );
    cases
        .map(|case| {
            let values: Vec<_> = case.split('\t').collect();
            assert_eq!(columns.len(), values.len(), "wrong field count: {case}");
            for (name, value) in columns.iter().zip(&values) {
                assert!(
                    !value.trim().is_empty(),
                    "missing {name} in staged row: {case}"
                );
            }
            let entry: BTreeMap<_, _> = columns.iter().copied().zip(values).collect();
            assert_eq!(
                entry.len(),
                columns.len(),
                "duplicate field in the staged header: {columns:?}"
            );
            entry
        })
        .collect()
}

pub(super) fn classes() -> BTreeMap<String, &'static str> {
    let mut classes = BTreeMap::new();
    for case in cases(INVENTORY) {
        let path = case
            .required("path")
            .strip_prefix("verification/expectations/")
            .unwrap_or_else(|| unreachable!("unexpected inventory path"));
        assert!(
            classes
                .insert(path.to_owned(), case.required("class"))
                .is_none(),
            "duplicate class: {path}"
        );
    }
    classes
}

fn staged_prefix_bytes() -> &'static str {
    let (_, records) = PREFIX
        .rsplit_once("\n\n")
        .unwrap_or_else(|| unreachable!("missing staged prefix after its comments"));
    records
}

pub(super) fn prefix() -> String {
    PREFIX
        .split_inclusive('\n')
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .collect()
}

pub(super) fn play_prefix(session: &mut Session<impl TranscriptIo>) -> io::Result<()> {
    let text = prefix();
    for line in text.lines() {
        if let Some(command) = line.strip_prefix("> ") {
            let command = format!("{command}\n");
            session.io.send(command.as_bytes())?;
            session.track_input(command.as_bytes());
        } else if let Some(reply) = line.strip_prefix("< ") {
            observe(
                session,
                Delimiter::Reply(reply),
                ReportRequirement::None,
                None,
            )?;
        } else {
            return Err(io::Error::other("invalid exact-search prefix"));
        }
    }
    Ok(())
}

pub(super) fn selected_document(
    root: &Path,
    path: &Path,
    option_active: bool,
) -> io::Result<String> {
    let original = fs::read_to_string(root.join(path))?;
    let name = path
        .to_str()
        .ok_or_else(|| io::Error::other("invalid document path"))?;
    match classes().get(name).copied() {
        Some("exact") => Ok(prefix() + &original),
        Some("option-list") if option_active => {
            let successor = fs::read_to_string(
                root.join("selective-search").join(
                    path.file_name()
                        .ok_or_else(|| io::Error::other("missing handshake filename"))?,
                ),
            )?;
            preserve_handshake(&original, &successor)?;
            Ok(successor)
        }
        _ => Ok(original),
    }
}

fn records(document: &str) -> &str {
    document
        .trim_start_matches('\n')
        .split_inclusive('\n')
        .find(|line| !line.starts_with('#') && !line.trim().is_empty())
        .and_then(|first| document.find(first))
        .map_or("", |first| {
            document.get(first..).unwrap_or_else(|| {
                unreachable!("the first protocol record starts at a character boundary")
            })
        })
}

fn preserve_handshake(original: &str, successor: &str) -> io::Result<()> {
    let line = "< option name SelectiveSearch type check default true\n";
    let played = records(successor);
    if played.matches(line).count() != 1 || played.replacen(line, "", 1) != records(original) {
        return Err(io::Error::other(
            "handshake successor must add exactly one option record",
        ));
    }
    Ok(())
}

pub(super) fn verify_classes(root: &Path, live: &BTreeSet<PathBuf>) -> io::Result<()> {
    let mut manifest = BTreeSet::new();
    for (name, class) in classes() {
        let path = PathBuf::from(&name);
        let original = fs::read_to_string(root.join(&path))?;
        if class == "historical" {
            assert!(!live.contains(&path), "{name} is historical");
            continue;
        }
        assert!(manifest.insert(path.clone()));
        verify_class(root, &path, &original, class)?;
    }
    assert_eq!(live, &manifest, "every live session must have one class");
    Ok(())
}

fn verify_class(root: &Path, path: &Path, original: &str, class: &str) -> io::Result<()> {
    let searched = original.lines().any(|line| {
        line.starts_with("<* ") || line.strip_prefix("< ").and_then(search_info).is_some()
    });
    assert_eq!(
        class == "exact",
        searched,
        "{}: searched info in wrong class",
        path.display()
    );
    match class {
        "exact" => {
            let exact = selected_document(root, path, true)?;
            assert_eq!(
                exact.strip_prefix(staged_prefix_bytes()),
                Some(original),
                "{}: prefix removal",
                path.display()
            );
        }
        "option-list" => {
            selected_document(root, path, true)?;
        }
        "default" => {}
        _ => return Err(io::Error::other(format!("invalid session class {class}"))),
    }
    Ok(())
}

pub(super) fn structural_sessions(root: &Path) -> io::Result<()> {
    let mut count = 0;
    for (name, class) in classes() {
        if class != "exact" {
            continue;
        }
        let original = fs::read_to_string(root.join(&name))?;
        if cfg!(windows)
            && original.lines().any(|line| {
                line.starts_with("> setoption name SyzygyPath value ") && line.contains(':')
            })
        {
            continue;
        }
        let (engine, nodes) = structural_engine()?;
        play(&name, &original, engine, nodes.as_ref())?;
        if let Some(nodes) = nodes
            && !matches!(
                nodes.recv_timeout(HANG_TIMEOUT),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
            )
        {
            return Err(io::Error::other(format!(
                "{name}: extra or unfinished node observation"
            )));
        }
        count += 1;
    }
    assert!(count != 0);
    Ok(())
}

type NodeObservations = std::sync::mpsc::Receiver<io::Result<String>>;

const INTERRUPTED_MATE: &str = "go-mate/sessions/interrupted-depth.uci";

#[derive(Clone, Copy, Default)]
enum ReportRequirement {
    #[default]
    None,
    Searched,
    InterruptedMate(u8),
}

fn structural_engine() -> io::Result<(Engine, Option<NodeObservations>)> {
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    if std::env::var_os("FISHER_ITERATION_18_NODES").is_none() {
        return Ok((Engine::start()?, None));
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_fisher"));
    command
        .current_dir(super::repository_root())
        .stderr(Stdio::piped());
    let mut engine = Engine::spawn(&mut command)?;
    let stderr = engine
        .child
        .as_mut()
        .and_then(|child| child.stderr.take())
        .ok_or_else(|| io::Error::other("missing node observation stream"))?;
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::Builder::new().spawn(move || {
        for line in BufReader::new(stderr).lines() {
            if send.send(line).is_err() {
                break;
            }
        }
    })?;
    Ok((engine, Some(receive)))
}

fn play(
    name: &str,
    document: &str,
    engine: impl TranscriptIo,
    nodes: Option<&NodeObservations>,
) -> io::Result<()> {
    let mut session = Session::new(engine, HANG_TIMEOUT);
    let display_name = name.strip_suffix(".uci").unwrap_or(name);
    let mut input = load_transcript(display_name, document)?
        .into_iter()
        .peekable();
    let mut report = ReportRequirement::None;
    while let Some((index, record)) = input.next() {
        let result = if searched_record(&record) {
            // Keep a report as a synchronization point before a command.
            // An awaited reply already delimits all reports before it.
            let mut last = record;
            while input
                .peek()
                .is_some_and(|(_, record)| searched_record(record))
            {
                last = input
                    .next()
                    .unwrap_or_else(|| unreachable!("peeked record"))
                    .1;
            }
            match input.peek() {
                Some((_, Record::Send(_) | Record::CloseInput)) => {
                    let Record::Observe(_, delimiter) = last else {
                        unreachable!()
                    };
                    observe(&mut session, delimiter, ReportRequirement::None, nodes)
                }
                Some((_, Record::Observe(..))) | None => {
                    report = required_report(name, &last)?;
                    Ok(())
                }
            }
        } else {
            match record {
                Record::Observe(_, delimiter) => {
                    observe(&mut session, delimiter, std::mem::take(&mut report), nodes)
                }
                command @ (Record::Send(_) | Record::CloseInput) => {
                    session.play_record(command, &mut |_| {})
                }
            }
        };
        result.map_err(|error| record_error(display_name, index, error))?;
    }
    Ok(())
}

fn searched_record(record: &Record<'_>) -> bool {
    matches!(record, Record::Observe(None, Delimiter::Reply(line)) if search_info(line).is_some())
}

fn required_report(name: &str, last: &Record<'_>) -> io::Result<ReportRequirement> {
    if name != INTERRUPTED_MATE {
        return Ok(ReportRequirement::Searched);
    }
    // This staged search reaches a mate in a depth that the node limit
    // cannot finish. The literal report marks its last completed depth.
    let Record::Observe(None, Delimiter::Reply(line)) = last else {
        unreachable!("expected the staged searched report");
    };
    let info = search_info(line).ok_or_else(|| io::Error::other("missing staged report"))?;
    let depth = info.depth.parse().map_err(io::Error::other)?;
    Ok(ReportRequirement::InterruptedMate(depth))
}

fn observe(
    session: &mut Session<impl TranscriptIo>,
    delimiter: Delimiter<'_>,
    report: ReportRequirement,
    nodes: Option<&NodeObservations>,
) -> io::Result<()> {
    let deadline = session.io.now() + session.timeout;
    let actual = loop {
        let actual = session.io.read_reply(deadline)?;
        if let Some(info) = actual.as_deref().and_then(search_info) {
            verify_info(session, &info)?;
            if let Delimiter::Reply(line) = delimiter
                && let Some(expected) = search_info(line)
                && let Ok(depth) = expected.depth.parse()
                && playback::checkpoint(session, &info, depth)
            {
                return Ok(());
            }
        } else {
            break actual;
        }
    };
    if matches!(report, ReportRequirement::Searched) && session.finished_depth.is_none() {
        return Err(io::Error::other(
            "missing searched report before the next reply",
        ));
    }
    match (delimiter, actual.as_deref()) {
        (Delimiter::Reply(expected), Some(actual))
            if bestmove_words(expected).is_some() || expected == super::LEGAL_BESTMOVE =>
        {
            let observed = nodes.map(read_node_count).transpose()?;
            verify_observed_bestmove(session, expected, actual, observed, report)
        }
        (Delimiter::Reply(expected), Some(actual)) => session.expect_reply(expected, actual),
        (Delimiter::Exit, None) => session.io.wait_for_success(session.timeout),
        (Delimiter::Fail, None) => super::exit_verdict(
            super::ExpectedExit::Failed,
            session.io.wait_for_exit(session.timeout)?,
        ),
        _ => Err(io::Error::other(format!(
            "unexpected session output {actual:?}"
        ))),
    }
}

fn verify_observed_bestmove(
    session: &mut Session<impl TranscriptIo>,
    expected: &str,
    actual: &str,
    observed: Option<u64>,
    report: ReportRequirement,
) -> io::Result<()> {
    if let ReportRequirement::InterruptedMate(depth) = report {
        playback::verify_interrupted_mate(session, depth, observed)?;
        playback::verify_end(session, observed)?;
        return session.expect_bestmove(expected, actual);
    }
    verify_bestmove(session, actual, observed)
}

fn read_node_count(trace: &NodeObservations) -> io::Result<u64> {
    let observed = trace
        .recv_timeout(HANG_TIMEOUT)
        .map_err(io::Error::other)??;
    observed
        .strip_prefix("iteration-18 nodes ")
        .ok_or_else(|| io::Error::other(format!("invalid node observation {observed}")))?
        .parse()
        .map_err(io::Error::other)
}

fn verify_bestmove(
    session: &mut Session<impl TranscriptIo>,
    actual: &str,
    observed_nodes: Option<u64>,
) -> io::Result<()> {
    playback::verify_end(session, observed_nodes)?;
    let (movement, _) =
        bestmove_words(actual).ok_or_else(|| io::Error::other("missing bestmove"))?;
    let root = session.search_position("bestmove")?;
    if movement == "0000" {
        if !root.chess.legal_moves().is_empty() {
            return Err(io::Error::other(
                "bestmove 0000 from a root with legal moves",
            ));
        }
        session.expect_bestmove("bestmove 0000", actual)
    } else {
        session.expect_bestmove(super::LEGAL_BESTMOVE, actual)
    }
}

fn verify_info(
    session: &mut Session<impl TranscriptIo>,
    info: &super::SearchInfo<'_>,
) -> io::Result<()> {
    if !info.valid(false) {
        return Err(io::Error::other("invalid searched info"));
    }
    verify_node_rate(info)?;
    let depth: u8 = info.depth.parse().map_err(io::Error::other)?;
    let nodes: u64 = info.nodes.parse().map_err(io::Error::other)?;
    let root = session.search_position("searched info")?;
    let full = info
        .full
        .as_ref()
        .ok_or_else(|| io::Error::other("missing variation in a searched report"))?;
    let search = session
        .searches
        .front()
        .ok_or_else(|| io::Error::other("info without a search"))?;
    playback::before_info(
        search,
        session.finished_depth.as_ref(),
        depth,
        full.multipv,
        nodes,
    )?;
    let score = if info.score.starts_with("mate ") {
        reported_score(info.score, depth)?
    } else {
        checked_score(info.score)?
    };
    let movement = full.pv.split(' ').next().unwrap_or_default();
    session.verify_eligible_root_move(movement)?;
    let selected = session
        .searches
        .front()
        .and_then(|search| search.eligible_root_moves.as_deref());
    verify_line(&root, full.pv, info.score)?;
    prove_report(&root, selected, full.multipv, movement, info.score)?;
    let search = session
        .searches
        .front_mut()
        .ok_or_else(|| io::Error::other("searched info without a search"))?;
    search.prepare_tables()?;
    let eligible = search.eligible_root_moves.as_deref().unwrap_or_default();
    let rank = match &search.tables {
        Some(tables) => tables.rank_of(&root.earlier, &root.chess, eligible, movement)?,
        None => None,
    };
    let score = playback::check_rank_order(search, full.multipv, rank, score)?;
    session.track_variation(depth, full, [info.nodes, full.time, full.nps], score)
}

fn prove_report(
    root: &super::Tracked,
    eligible: Option<&[String]>,
    place: u8,
    movement: &str,
    score: &str,
) -> io::Result<()> {
    if place == 1 && score.starts_with("mate -") {
        if let Some(eligible) = eligible {
            for alternative in eligible {
                mates::prove(&root.earlier, &root.chess, Some(alternative), score)?;
            }
            Ok(())
        } else {
            mates::prove(&root.earlier, &root.chess, None, score)
        }
    } else {
        mates::prove(&root.earlier, &root.chess, Some(movement), score)
    }
}

fn verify_line(root: &super::Tracked, pv: &str, score: &str) -> io::Result<()> {
    let mut position = root.chess.clone();
    for word in pv.split(' ') {
        let movement = reference_move(&position, word)
            .ok_or_else(|| io::Error::other(format!("illegal variation move {word} in {pv}")))?;
        position.play_unchecked(movement);
    }
    super::verify_mate_reached(score, pv)?;
    if score.starts_with("mate ") && !position.is_checkmate() {
        return Err(io::Error::other("mate variation does not reach checkmate"));
    }
    Ok(())
}

// A fault after successful playback leaves all records and protocol checks
// intact. Only the registered comparison can see the changed observation.
thread_local! {
    static COMPARISON_FAULT: std::cell::RefCell<Option<ComparisonFault>> = const { std::cell::RefCell::new(None) };
}

struct ComparisonFault {
    name: &'static str,
    count: usize,
}

pub(super) fn comparison_input(name: &str, responses: &mut [String]) {
    COMPARISON_FAULT.with_borrow_mut(|fault| {
        if let Some(fault) = fault
            && fault.name == name
        {
            if fault.count == 0 {
                if responses.is_empty() {
                    return;
                }
                let last = responses
                    .iter()
                    .rposition(|reply| reply.starts_with("bestmove "))
                    .unwrap_or_else(|| responses.len() - 1);
                responses
                    .get_mut(last)
                    .unwrap_or_else(|| unreachable!("fault response {last} must be present"))
                    .push_str(" (different)");
            } else {
                fault.count -= 1;
            }
        }
    });
}

pub(super) fn reject_comparison_fault(
    name: &'static str,
    count: usize,
    test: impl Fn() -> io::Result<()> + std::panic::RefUnwindSafe,
) -> io::Result<()> {
    test()?;
    COMPARISON_FAULT
        .with_borrow_mut(|fault| assert!(fault.replace(ComparisonFault { name, count }).is_none()));
    let outcome = std::panic::catch_unwind(&test);
    COMPARISON_FAULT.with_borrow_mut(|fault| {
        fault.take();
    });
    let Err(failure) = outcome else {
        return Err(io::Error::other(
            "comparison accepted different observations",
        ));
    };
    let message = failure
        .downcast_ref::<String>()
        .ok_or_else(|| io::Error::other("missing comparison failure message"))?;
    assert!(
        message.contains("(different)"),
        "comparison failed for another reason: {message}"
    );
    Ok(())
}

#[test]
fn the_structural_runner_rejects_a_false_mate_even_with_a_legal_variation() {
    let case = cases(MATES)
        .into_iter()
        .find(|case| case.required("id") == "mated-below-the-first-place")
        .unwrap_or_else(|| unreachable!("missing staged mate case"));
    let input = format!(
        "> position fen {}\n> go depth 2\n<* info depth {{depth}} multipv 1 score {{score}} nodes {{nodes}} nps {{nps}} time {{time}} pv {{pv}}\n< bestmove {{legal}}\n> quit\n! exit\n",
        case.required("fen")
    );
    // This is a legal line and a mate after h7h6, but the root can choose
    // another move. A first-place losing mate must survive that choice.
    let first =
        "info depth 1 seldepth 2 multipv 1 score mate -1 nodes 2 nps 2000 time 1 pv h7h6 f4h4";
    let second =
        "info depth 2 seldepth 2 multipv 1 score mate -1 nodes 4 nps 4000 time 1 pv h7h6 f4h4";
    let engine = super::FakeEngine {
        replies: [
            vec![],
            vec![first, second, "bestmove h7h6 ponder f4h4"],
            vec![],
        ]
        .into(),
        stdout: std::collections::VecDeque::new(),
        started: std::time::Instant::now(),
    };
    let error = play("false-first-place-mate", &input, engine, None).unwrap_err();
    assert!(error.to_string().contains("unproved mate -1"), "{error}");
}

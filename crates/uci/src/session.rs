use std::{
    collections::VecDeque,
    io::{self, BufRead, BufReader, Read, Write},
    num::NonZeroU8,
    panic::{self, AssertUnwindSafe},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use deepening::{
    FinishedDepth, Game, Limits, SearchReport, SearchRequest, TablebaseCounts, TablebaseProbing,
};
use rules::{Move, Position};

use crate::{
    DEFAULT_MULTIPV, DEFAULT_PONDER, Response, UciMove,
    command::{
        Command, GoParameters, Input, MAX_HASH_MIB, OptionValue, PositionCommand, PositionSource,
        PositionSyntaxError, ProbingOption, command_tokens, parse_command, parse_go,
    },
};

/// Runs a UCI session until quit, end of input, or an error.
///
/// The reader and search thread send events into one ordered stream. Only the
/// command handler writes output. Each search must send one `SearchReport::BestMove`
/// after its last finished depth on success. Each report includes the
/// cumulative tablebase hits. A failed table read returns the probe error.
///
/// # Errors
///
/// Returns an error if a thread cannot start, the search dies or returns
/// without a best move, the search reports after its best move, input cannot
/// be read, a finished depth is invalid, or output cannot be written or flushed.
/// An invalid Hash, Syzygy or `SelectiveSearch` setting or a tablebase probe
/// error ends the session after reporting its reason on UCI output.
pub fn run_session(
    input: impl Read + Send + 'static,
    output: impl Write,
    version: &str,
    mut search: impl FnMut(
        &mut Game,
        &SearchRequest,
        &mut dyn FnMut(SearchReport, u64),
    ) -> io::Result<()>
    + Send
    + 'static,
) -> io::Result<()> {
    run_session_with_table(
        input,
        output,
        version,
        Game::default,
        move |game, request, report| search(game, &request, report),
    )
}

fn run_session_with_table<T: WorkerTable>(
    input: impl Read + Send + 'static,
    mut output: impl Write,
    version: &str,
    make_table: impl FnOnce() -> T + Send + 'static,
    search: impl FnMut(&mut T, SearchRequest, &mut dyn FnMut(SearchReport, u64)) -> io::Result<()>
    + Send
    + 'static,
) -> io::Result<()> {
    let (sender, events) = mpsc::channel();
    let reader = sender.clone();
    thread::Builder::new().spawn(move || {
        let event = Event::EndOfInput(read_input(BufReader::new(input), &reader));
        drop(reader.send(event));
    })?;

    let (requests, work) = mpsc::channel();
    let worker = thread::Builder::new().spawn(move || {
        run_searches(work, &sender, make_table(), search).inspect_err(|error| {
            drop(sender.send(Event::Error(io::Error::other(error.to_string()))));
        })
    })?;
    let mut session = Session::new(events, requests);
    let result = session.run(&mut output, version);
    session.active.interrupt();
    drop(session);
    let joined = worker
        .join()
        .map_err(|_| io::Error::other("search thread died"));
    result.and(joined.flatten())
}

/// Runs `go depth N` on a position with the options of a fresh session.
///
/// Returns the cumulative nodes of the last finished depth, or zero if the
/// search reports no finished depth.
#[must_use]
pub fn search_nodes_at_depth(
    position: Position,
    depth: u64,
    search: impl FnOnce(&mut Game, SearchRequest, &mut dyn FnMut(SearchReport)),
) -> u64 {
    let parameters = parse_go(command_tokens(&format!("depth {depth}")));
    let request = search_request(position, Arc::default(), &parameters, DEFAULT_MULTIPV);
    let mut nodes = 0;
    search(&mut Game::default(), request, &mut |report| {
        if let SearchReport::FinishedDepth(finished) = report {
            nodes = finished.nodes;
        }
    });
    nodes
}

enum Event {
    Line(String),
    EndOfInput(io::Result<()>),
    Report(SearchReport, u64),
    TablebaseError(io::Error),
    Error(io::Error),
}

enum Work {
    Search(Box<SearchRequest>),
    NewGame(mpsc::Sender<()>),
    SetTableSize(usize, mpsc::Sender<bool>),
    SetTablebaseDirectories(Vec<String>, mpsc::Sender<io::Result<TablebaseCounts>>),
    SetTablebaseProbing(TablebaseProbing, mpsc::Sender<()>),
    SetSelectiveSearch(bool, mpsc::Sender<()>),
}

trait WorkerTable {
    fn set_size(&mut self, mib: usize) -> bool;
    fn empty(&mut self);
    fn set_directories(&mut self, directories: &[String]) -> io::Result<TablebaseCounts>;
    fn set_probing(&mut self, options: TablebaseProbing);
    fn set_selective_search(&mut self, selective: bool);
}

impl WorkerTable for Game {
    fn set_size(&mut self, mib: usize) -> bool {
        self.set_table_size(mib)
    }

    fn empty(&mut self) {
        self.new_game();
    }

    fn set_directories(&mut self, directories: &[String]) -> io::Result<TablebaseCounts> {
        self.set_tablebase_directories(directories)
    }

    fn set_probing(&mut self, options: TablebaseProbing) {
        self.set_tablebase_probing(options);
    }

    fn set_selective_search(&mut self, selective: bool) {
        Game::set_selective_search(self, selective);
    }
}

fn run_searches<T: WorkerTable>(
    work: mpsc::Receiver<Work>,
    events: &mpsc::Sender<Event>,
    mut table: T,
    mut search: impl FnMut(&mut T, SearchRequest, &mut dyn FnMut(SearchReport, u64)) -> io::Result<()>,
) -> io::Result<()> {
    for command in work {
        let request = match command {
            Work::Search(request) => *request,
            Work::NewGame(done) => {
                table.empty();
                let _sent = done.send(());
                continue;
            }
            Work::SetTableSize(mib, done) => {
                let _sent = done.send(table.set_size(mib));
                continue;
            }
            Work::SetTablebaseProbing(options, done) => {
                table.set_probing(options);
                let _sent = done.send(());
                continue;
            }
            Work::SetSelectiveSearch(selective, done) => {
                table.set_selective_search(selective);
                let _sent = done.send(());
                continue;
            }
            Work::SetTablebaseDirectories(directories, done) => {
                drop(done.send(table.set_directories(&directories)));
                continue;
            }
        };
        let mut progress = SearchProgress::Running;
        let searched = panic::catch_unwind(AssertUnwindSafe(|| {
            search(&mut table, request, &mut |report, hits| {
                progress.send(report, hits, events);
            })
        }))
        .map_err(|_| io::Error::other("search thread died"))?;
        match searched {
            Ok(()) => progress.finish()?,
            Err(error) => drop(events.send(Event::TablebaseError(error))),
        }
    }
    Ok(())
}

enum SearchProgress {
    Running,
    BestMoveReported,
    ReportedAfterBestMove,
}

impl SearchProgress {
    fn send(&mut self, report: SearchReport, hits: u64, events: &mpsc::Sender<Event>) {
        if !matches!(self, Self::Running) {
            *self = Self::ReportedAfterBestMove;
            return;
        }
        if matches!(report, SearchReport::BestMove(..)) {
            *self = Self::BestMoveReported;
        }
        drop(events.send(Event::Report(report, hits)));
    }

    fn finish(self) -> io::Result<()> {
        match self {
            Self::Running => Err(io::Error::other("search returned without a best move")),
            Self::BestMoveReported => Ok(()),
            Self::ReportedAfterBestMove => {
                Err(io::Error::other("search reported after its best move"))
            }
        }
    }
}

enum Active {
    Idle,
    Searching {
        interrupt: Arc<AtomicBool>,
        hold: Hold,
    },
    Held {
        best_move: UciMove,
        ponder_move: Option<UciMove>,
        hold: Hold,
    },
}

impl Active {
    fn interrupt(&self) {
        if let Self::Searching { interrupt, .. } = self {
            interrupt.store(true, Ordering::Relaxed);
        }
    }
}

struct Hold {
    pondering: Arc<AtomicBool>,
    infinite: bool,
}

impl Hold {
    fn holds_move(&self) -> bool {
        self.infinite || self.pondering.load(Ordering::Relaxed)
    }
}

struct Session {
    position: Position,
    earlier: Arc<[Position]>,
    requested_variations: NonZeroU8,
    ponder: bool,
    tablebase: Option<TablebaseCounts>,
    tablebase_probing: TablebaseProbing,
    active: Active,
    deferred: VecDeque<Event>,
    emptying: Option<mpsc::Receiver<()>>,
    pending_tablebase_reports: usize,
    events: mpsc::Receiver<Event>,
    requests: mpsc::Sender<Work>,
}

impl Session {
    fn new(events: mpsc::Receiver<Event>, requests: mpsc::Sender<Work>) -> Self {
        Self {
            position: Position::starting(),
            earlier: Arc::default(),
            requested_variations: DEFAULT_MULTIPV,
            ponder: DEFAULT_PONDER,
            tablebase: None,
            tablebase_probing: TablebaseProbing::default(),
            active: Active::Idle,
            deferred: VecDeque::new(),
            emptying: None,
            pending_tablebase_reports: 0,
            events,
            requests,
        }
    }

    fn run(&mut self, output: &mut dyn Write, version: &str) -> io::Result<()> {
        loop {
            match self.next_event()? {
                Event::Line(line) => match parse_command(&line) {
                    Input::Handled(Command::Quit) => return self.quit(output),
                    Input::Handled(command) => self.command(output, version, command)?,
                    Input::Ignored | Input::Unknown => {}
                },
                Event::EndOfInput(result) => return self.release(output).and(result),
                Event::Report(report, hits) => self.report(output, report, hits)?,
                Event::TablebaseError(error) => return tablebase_failure(output, error),
                Event::Error(error) => return Err(error),
            }
        }
    }

    fn receive(&self) -> io::Result<Event> {
        receive_message(&self.events)
    }

    fn next_event(&mut self) -> io::Result<Event> {
        self.deferred.pop_front().map_or_else(|| self.receive(), Ok)
    }

    fn command(
        &mut self,
        output: &mut dyn Write,
        version: &str,
        command: Command,
    ) -> io::Result<()> {
        match command {
            Command::Uci => {
                send(output, &Response::IdName(&format!("fisher {version}")))?;
                send(output, &Response::IdAuthor("Fernando Bandeira"))?;
                send(output, &Response::HashOption)?;
                send(output, &Response::PonderOption)?;
                send(output, &Response::MultiPvOption)?;
                send(output, &Response::SyzygyPathOption)?;
                send(output, &Response::SyzygyProbeDepthOption)?;
                send(output, &Response::SyzygyFiftyMoveRuleOption)?;
                send(output, &Response::SyzygyProbeLimitOption)?;
                send(output, &Response::SelectiveSearchOption)?;
                send(output, &Response::UciOk)
            }
            Command::IsReady => self.ready(output),
            Command::SetOption(option) => self.set_option(output, option),
            Command::Position(command) => self.position(output, command),
            Command::Go(parameters) => self.go(output, &parameters),
            Command::PonderHit => self.ponderhit(output),
            Command::Stop | Command::Quit => self.release(output),
            Command::UciNewGame => self.new_game(output),
        }
    }

    fn new_game(&mut self, output: &mut dyn Write) -> io::Result<()> {
        let (done, emptying) = mpsc::channel();
        self.requests
            .send(Work::NewGame(done))
            .map_err(io::Error::other)?;
        // The worker takes requests in order. The last emptying completes
        // after every earlier one.
        self.emptying = Some(emptying);
        self.pending_tablebase_reports += usize::from(self.tablebase.is_some());
        self.report_completed_resets(output)
    }

    fn wait_for_emptying(&mut self) -> io::Result<()> {
        if let Some(emptying) = self.emptying.take() {
            receive_message(&emptying)?;
        }
        Ok(())
    }

    fn report_completed_resets(&mut self, output: &mut dyn Write) -> io::Result<()> {
        if matches!(self.active, Active::Idle) && self.pending_tablebase_reports > 0 {
            // D91 lets the search release its output before the reset is reported.
            self.wait_for_emptying()?;
            for _ in 0..std::mem::take(&mut self.pending_tablebase_reports) {
                self.report_tablebase(output)?;
            }
        }
        Ok(())
    }

    fn ready(&mut self, output: &mut dyn Write) -> io::Result<()> {
        if matches!(self.active, Active::Idle) {
            self.wait_for_emptying()?;
        }
        send(output, &Response::ReadyOk)
    }

    fn set_table_size(&self, output: &mut dyn Write, mib: Option<usize>) -> io::Result<()> {
        let Some(mib) = mib else {
            send(
                output,
                &Response::InfoString(&format!(
                    "setoption failed: Hash requires an integer from 1 to {MAX_HASH_MIB}; exiting"
                )),
            )?;
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let (done, resized) = mpsc::channel();
        self.requests
            .send(Work::SetTableSize(mib, done))
            .map_err(io::Error::other)?;
        // Process the next command only after the worker has installed the
        // table or refused it. That includes isready and pipelined commands.
        if receive_message(&resized)? {
            return Ok(());
        }
        send(
            output,
            &Response::InfoString(&format!(
                "setoption failed: could not allocate {mib} MiB for the transposition table; exiting"
            )),
        )?;
        Err(io::ErrorKind::OutOfMemory.into())
    }

    fn set_option(&mut self, output: &mut dyn Write, option: OptionValue) -> io::Result<()> {
        if !matches!(self.active, Active::Idle) {
            return send(
                output,
                &Response::InfoString("setoption rejected: waiting for stop"),
            );
        }
        match option {
            OptionValue::TablebaseProbing(option) => return self.set_probing(output, option),
            OptionValue::SelectiveSearch(value) => return self.set_selective_search(output, value),
            OptionValue::Hash(mib) => return self.set_table_size(output, mib),
            OptionValue::SyzygyPath(path) => return self.set_tablebase(output, &path),
            OptionValue::MultiPv(Some(value)) => self.requested_variations = value,
            // D110 keeps the GUI's setting without changing the search.
            OptionValue::Ponder(Some(value)) => self.ponder = value,
            OptionValue::MultiPv(None) => {
                return send(
                    output,
                    &Response::InfoString(
                        "setoption rejected: MultiPV requires an integer from 1 to 255",
                    ),
                );
            }
            OptionValue::Ponder(None) => {
                return send(
                    output,
                    &Response::InfoString("setoption rejected: Ponder requires true or false"),
                );
            }
        }
        Ok(())
    }

    fn set_selective_search(&self, output: &mut dyn Write, value: Option<bool>) -> io::Result<()> {
        let Some(selective) = value else {
            send(
                output,
                &Response::InfoString(
                    "setoption failed: SelectiveSearch requires true or false; exiting",
                ),
            )?;
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let (done, updated) = mpsc::channel();
        self.requests
            .send(Work::SetSelectiveSearch(selective, done))
            .map_err(io::Error::other)?;
        receive_message(&updated)
    }

    fn set_probing(
        &mut self,
        output: &mut dyn Write,
        option: Result<ProbingOption, &'static str>,
    ) -> io::Result<()> {
        let option = match option {
            Ok(option) => option,
            Err(reason) => {
                send(
                    output,
                    &Response::InfoString(&format!("setoption failed: {reason}; exiting")),
                )?;
                return Err(io::ErrorKind::InvalidInput.into());
            }
        };
        match option {
            ProbingOption::ProbeDepth(value) => self.tablebase_probing.syzygy_probe_depth = value,
            ProbingOption::FiftyMoveRule(value) => self.tablebase_probing.fifty_move_rule = value,
            ProbingOption::ProbeLimit(value) => self.tablebase_probing.syzygy_probe_limit = value,
        }
        let (done, updated) = mpsc::channel();
        self.requests
            .send(Work::SetTablebaseProbing(self.tablebase_probing, done))
            .map_err(io::Error::other)?;
        receive_message(&updated)
    }

    fn set_tablebase(&mut self, output: &mut dyn Write, path: &str) -> io::Result<()> {
        let directories = tablebase_directories(path);
        let (done, loaded) = mpsc::channel();
        self.requests
            .send(Work::SetTablebaseDirectories(directories, done))
            .map_err(io::Error::other)?;
        match receive_message(&loaded)? {
            Ok(counts) => self.tablebase = (counts.wdl_count != 0).then_some(counts),
            Err(error) => {
                send(
                    output,
                    &Response::InfoString(&format!("setoption failed: {error}; exiting")),
                )?;
                return Err(error);
            }
        }
        self.report_tablebase(output)
    }

    fn report_tablebase(&self, output: &mut dyn Write) -> io::Result<()> {
        if let Some(found) = &self.tablebase {
            send(
                output,
                &Response::InfoString(&format!(
                    "Found {} WDL and {} DTZ tablebase files (up to {}-man).",
                    found.wdl_count, found.dtz_count, found.largest_piece_count,
                )),
            )?;
        }
        Ok(())
    }

    fn position(
        &mut self,
        output: &mut dyn Write,
        command: Result<PositionCommand, PositionSyntaxError>,
    ) -> io::Result<()> {
        if !matches!(self.active, Active::Idle) {
            return send(
                output,
                &Response::InfoString("position rejected: waiting for stop"),
            );
        }
        match command
            .map_err(|cause| cause.to_string())
            .and_then(setup_position)
        {
            Ok((position, earlier)) => {
                self.position = position;
                self.earlier = earlier;
                Ok(())
            }
            Err(cause) => send(
                output,
                &Response::InfoString(&format!("position rejected: {cause}")),
            ),
        }
    }

    fn go(&mut self, output: &mut dyn Write, parameters: &GoParameters) -> io::Result<()> {
        if !matches!(self.active, Active::Idle) {
            return send(
                output,
                &Response::InfoString("go rejected: waiting for stop"),
            );
        }
        let request = search_request(
            self.position,
            Arc::clone(&self.earlier),
            parameters,
            self.requested_variations,
        );
        self.active = Active::Searching {
            interrupt: Arc::clone(&request.interrupt),
            hold: Hold {
                pondering: Arc::clone(&request.pondering),
                infinite: parameters.infinite,
            },
        };
        self.requests
            .send(Work::Search(Box::new(request)))
            .map_err(io::Error::other)
    }

    fn report(
        &mut self,
        output: &mut dyn Write,
        report: SearchReport,
        hits: u64,
    ) -> io::Result<()> {
        match report {
            SearchReport::FinishedDepth(depth) => {
                send_search_info(output, &depth, self.tablebase.as_ref().map(|_| hits))
            }
            SearchReport::BestMove(best_move, ponder_move) => {
                let best_move = best_move.map_or(UciMove::Null, UciMove::from);
                let ponder_move = ponder_move.map(|movement| UciMove::from(*movement));
                let active = std::mem::replace(&mut self.active, Active::Idle);
                if let Active::Searching { hold, .. } = active
                    && hold.holds_move()
                {
                    self.active = Active::Held {
                        best_move,
                        ponder_move,
                        hold,
                    };
                    Ok(())
                } else {
                    send(output, &Response::BestMove(best_move, ponder_move))?;
                    self.report_completed_resets(output)
                }
            }
        }
    }

    fn ponderhit(&mut self, output: &mut dyn Write) -> io::Result<()> {
        match &self.active {
            Active::Idle => {}
            Active::Searching { hold, .. } | Active::Held { hold, .. } => {
                hold.pondering.store(false, Ordering::Relaxed);
            }
        }
        if matches!(&self.active, Active::Held { hold, .. } if !hold.holds_move()) {
            self.release_held_move(output)?;
        }
        Ok(())
    }

    fn quit(&mut self, output: &mut dyn Write) -> io::Result<()> {
        self.release(output)?;
        for event in self.deferred.drain(..) {
            if let Event::EndOfInput(result) = event {
                return result;
            }
        }
        Ok(())
    }

    fn release(&mut self, output: &mut dyn Write) -> io::Result<()> {
        self.active.interrupt();
        while matches!(self.active, Active::Searching { .. }) {
            match self.receive()? {
                Event::Report(report, hits) => self.report(output, report, hits)?,
                Event::TablebaseError(error) => return tablebase_failure(output, error),
                Event::Error(error) => return Err(error),
                event @ (Event::Line(_) | Event::EndOfInput(_)) => self.deferred.push_back(event),
            }
        }
        self.release_held_move(output)
    }

    fn release_held_move(&mut self, output: &mut dyn Write) -> io::Result<()> {
        if let Active::Held {
            best_move,
            ponder_move,
            ..
        } = std::mem::replace(&mut self.active, Active::Idle)
        {
            send(output, &Response::BestMove(best_move, ponder_move))?;
        }
        self.report_completed_resets(output)
    }
}

fn receive_message<T>(receiver: &mpsc::Receiver<T>) -> io::Result<T> {
    // A broken unit-test session can lose a worker report while the worker
    // still holds its sender. Bound the wait so the test surfaces the error.
    #[cfg(test)]
    let message = receiver.recv_timeout(tests::HANG_TIMEOUT);
    #[cfg(not(test))]
    let message = receiver.recv();
    message.map_err(io::Error::other)
}

fn tablebase_directories(path: &str) -> Vec<String> {
    if matches!(path, "" | "<empty>") {
        return Vec::new();
    }
    let separator = if cfg!(windows) { ';' } else { ':' };
    path.split(separator)
        .filter(|piece| !piece.is_empty())
        .map(str::to_owned)
        .collect()
}

fn tablebase_failure(output: &mut dyn Write, error: io::Error) -> io::Result<()> {
    send(
        output,
        &Response::InfoString(&format!("tablebase failed: {error}; exiting")),
    )?;
    Err(error)
}

fn search_request(
    position: Position,
    earlier: Arc<[Position]>,
    parameters: &GoParameters,
    requested_variations: NonZeroU8,
) -> SearchRequest {
    SearchRequest {
        eligible_root_moves: eligible_root_moves(&position, &parameters.searchmoves),
        position,
        earlier,
        requested_variations,
        limits: Limits {
            depth: parameters.depth,
            nodes: parameters.nodes,
            mate: parameters.mate,
            movetime: parameters.movetime.map(Duration::from_millis),
            infinite: parameters.infinite,
            wtime: parameters.wtime.map(Duration::from_millis),
            btime: parameters.btime.map(Duration::from_millis),
            winc: parameters.winc.map(Duration::from_millis),
            binc: parameters.binc.map(Duration::from_millis),
            movestogo: parameters.movestogo,
        },
        interrupt: Arc::new(AtomicBool::new(false)),
        pondering: Arc::new(AtomicBool::new(parameters.ponder)),
        started: Instant::now(),
    }
}

fn eligible_root_moves(position: &Position, listed: &[UciMove]) -> Vec<Move> {
    if listed.is_empty() {
        return Vec::new();
    }
    let mut moves = position.legal_moves();
    let legal_count = moves.len();
    moves.retain(|&movement| listed.contains(&UciMove::from(movement)));
    if moves.len() == legal_count {
        moves.clear();
    }
    moves
}

/// Terminal positions report `info depth 0 score mate 0` for checkmate
/// or `info depth 0 score cp 0` for stalemate.
fn send_search_info(
    output: &mut dyn Write,
    result: &FinishedDepth,
    tbhits: Option<u64>,
) -> io::Result<()> {
    if result.depth == 0 {
        let score = result
            .terminal_score
            .filter(|_| result.variations.is_empty())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid terminal depth report")
            })?;
        return send(
            output,
            &Response::SearchInfo {
                depth: 0,
                selective_depth: None,
                multipv: None,
                score: score.into(),
                nodes: None,
                time_ms: None,
                nps: None,
                tbhits: None,
                pv: &[],
            },
        );
    }

    if result.terminal_score.is_some()
        || result.variations.is_empty()
        || result.variations.iter().any(|(_, moves)| moves.is_empty())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid searched depth report",
        ));
    }
    let time_ms = u64::try_from(result.elapsed.as_millis().max(1)).unwrap_or(u64::MAX);
    let nps = nodes_per_second(result.nodes, time_ms);
    for (index, (score, moves)) in result.variations.iter().enumerate() {
        let pv: Vec<_> = moves.iter().copied().map(UciMove::from).collect();
        send(
            output,
            &Response::SearchInfo {
                depth: result.depth,
                selective_depth: Some(result.selective_depth),
                multipv: Some(index + 1),
                score: (*score).into(),
                nodes: Some(result.nodes),
                time_ms: Some(time_ms),
                nps: Some(nps),
                tbhits,
                pv: &pv,
            },
        )?;
    }
    Ok(())
}

fn nodes_per_second(nodes: u64, time_ms: u64) -> u64 {
    let rate = u128::from(nodes) * 1000 / u128::from(time_ms);
    u64::try_from(rate).unwrap_or(u64::MAX)
}

fn setup_position(command: PositionCommand) -> Result<(Position, Arc<[Position]>), String> {
    let mut position = match command.source {
        PositionSource::Startpos => Position::starting(),
        PositionSource::Fen(fen) => parse_uci_fen(&fen)?,
    };
    let mut earlier = Vec::with_capacity(command.moves.len());
    for position_move in command.moves {
        let UciMove::Normal {
            from,
            to,
            promotion,
        } = position_move.movement
        else {
            return Err("null move in position move list".to_owned());
        };
        earlier.push(position);
        position = position
            .legal_move(from, to, promotion)
            .and_then(|movement| position.play(movement))
            .ok_or_else(|| format!("illegal UCI move {}", position_move.token))?;
    }
    Ok((position, earlier.into()))
}

fn parse_uci_fen(fen: &str) -> Result<Position, String> {
    let mut fields = command_tokens(fen);
    let (Some(pieces), Some(color)) = (fields.next(), fields.next()) else {
        return Err("invalid FEN: expected piece placement and side to move".to_owned());
    };
    // Stockfish reads only these six fields from the tokens before `moves`.
    let castling = fields.next().unwrap_or("-");
    let en_passant = fields.next().unwrap_or("-");
    let halfmove = fields.next().unwrap_or("0");
    let fullmove = fields.next().unwrap_or("1");
    let fen = format!("{pieces} {color} {castling} {en_passant} {halfmove} {fullmove}");
    // UCI rejoins the fields with ASCII spaces. Keep any Unicode whitespace
    // inside its field by passing an invalid FEN character in its place.
    let fen = fen.replace(|ch: char| !ch.is_ascii() && ch.is_whitespace(), "\u{fffd}");
    let read =
        |text: &str| Position::from_fen(text).map_err(|cause| format!("invalid FEN: {cause}"));
    let mut fields = fen.splitn(4, ' ');
    if let (Some(pieces), Some(color), Some("KK" | "H"), Some(rest)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    {
        if let Ok(position) = read(&format!("{pieces} {color} K {rest}")) {
            return Ok(position);
        }
        // If the reader also rejects the FEN without castling rights, report
        // that error. A successful probe leaves the original castling error.
        read(&format!("{pieces} {color} - {rest}"))?;
    }
    read(&fen)
}

fn read_input(mut input: impl BufRead, sender: &mpsc::Sender<Event>) -> io::Result<()> {
    let mut line = Vec::new();
    let mut previous_cr = false;
    loop {
        let bytes = input.fill_buf()?;
        if bytes.is_empty() {
            break;
        }
        for &byte in bytes {
            // A CR already completes the line, even across buffer boundaries.
            if byte == b'\r' || (byte == b'\n' && !previous_cr) {
                if !send_line(sender, &line) {
                    return Ok(());
                }
                line.clear();
            } else if byte != b'\n' {
                line.push(byte);
            }
            previous_cr = byte == b'\r';
        }
        let consumed = bytes.len();
        input.consume(consumed);
    }
    if !line.is_empty() {
        let _sent = send_line(sender, &line);
    }
    Ok(())
}

fn send_line(sender: &mpsc::Sender<Event>, line: &[u8]) -> bool {
    sender
        .send(Event::Line(String::from_utf8_lossy(line).into_owned()))
        .is_ok()
}

fn send(output: &mut dyn Write, response: &Response<'_>) -> io::Result<()> {
    writeln!(output, "{response}")?;
    output.flush()
}

#[cfg(test)]
mod tests;

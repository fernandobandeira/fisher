//! Session rules 1–10 (fisher-8ie, D24 and D25), read 2026-11-24, and rules
//! 2 as amended, 11 and 12 for pondering (D107), added by fisher-2ha.1 on
//! 2026-11-29 with the `Ponder` option (D110) and the ponder move (D106).
//! Source: April 2006 UCI, <https://backscattering.de/chess/uci/>.
//! Record commands in input order, reports in report order, and responses
//! at the writer, including each newline. Finish recording when the session
//! returns successfully. Before stepping a scripted finished depth or `BestMove`,
//! wait until every earlier recorded command has reached the ordered command
//! channel. Use `scripted_input` to wait for the reader to ask for the next
//! line, after it has enqueued the one just sent. That acknowledgement holds
//! because the session's reader sends each complete line before it reads
//! again; the scripted-input test cannot observe it while the search runs on
//! the command thread, so fisher-2aj.5 must show it failing on a reader that
//! acknowledges before sending. Record a `Report` event before passing that
//! report to the session's callback, so its `info` line or `bestmove` cannot
//! be recorded ahead of it.
//! Commands recorded before `BestMove` are handled before it, subject to the
//! stop barrier. After a finite search reports `BestMove`, commands may be
//! handled on either side of `bestmove` in input order (fisher-8ie rules 6–8).
//! This checker reads fisher-2aj.5's "until that search has reported" and
//! the `SearchReport` seam as requiring `BestMove` before `bestmove`. Infinite work
//! also needs stop or exit (rule 2 and D25). Work under `go ponder` also
//! needs `ponderhit`, stop or exit; after `ponderhit`, infinite work still
//! needs stop or exit (rules 2 and 11). A `ponderhit` with no pondering
//! changes nothing (rule 12).
//! A `go`'s depth limit is the depth it asked for, capped at 255 plies
//! (D23), or the default depth of 4 when no other limit can end it (D28).
//! A zero depth or node limit permits no searched depth (deepening's
//! `search`), while pondering too. While pondering no limit of time ends
//! the search (D112): before `ponderhit`, stop or exit it ends only at its
//! depth limit, at a node limit, with a mate within a positive mate limit
//! at the last finished depth, or with no legal move (rule 11).
//! After `ponderhit` a `go` with no other limit that can end the search
//! sooner keeps its depth limit. Nodes, movetime and the clock of the
//! side to move (D51) can end the search before any depth finishes. A
//! positive mate limit can end it when variation 1 of the last finished
//! depth scores a nonzero mate distance of either sign within the limit
//! (D188). Its `bestmove` follows the depth limit unless another applicable
//! limit, stop or exit came first (rules 11 and 12).
//! The tokens of a `go` are read in order:
//! a parameter's value is the token after it, and an unknown word or
//! invalid value is ignored. See `go_parameters`.
//! A ponder move, when a `bestmove` names one, must be legal after the move
//! and be the second move of variation 1 of the last finished depth (D106).
//! Whether one must be named is staged: see `PONDER_MOVE_REQUIRED`.
//! The response to `uci` may carry the `Hash` line of fisher-a2q.1 (D100 of
//! the Hash decisions) in Stockfish 19's place, before `Ponder` and
//! `MultiPV`; the `Ponder` line and its `setoption` are staged: see
//! `PONDER_OPTION_DECLARED`. The three Syzygy options of D155 follow the
//! `SyzygyPath` line once declared, and are rejected during a search like
//! the others: see `SYZYGY_OPTIONS_DECLARED`.
//! Commands use ordinary UCI spelling. A report belongs to the one
//! accepted search in progress.

use std::{
    collections::VecDeque,
    io::{self, Cursor, Read},
    iter::Peekable,
    sync::mpsc,
    time::Duration,
};

use deepening::{FinishedDepth, Score, SearchReport};
use shakmaty::{
    Board, CastlingMode, Chess, Color, Move, Position as _, PositionError, fen::Fen, uci::UciMove,
};

pub(super) const HANG_TIMEOUT: Duration = Duration::from_secs(30);

/// Staged by fisher-2ha.1. fisher-2ha.3 sets it to `true` in the commit
/// that makes every `bestmove` name the ponder move (D106; decision 4 on
/// fisher-2ha): from then on a `bestmove` must name one whenever variation 1
/// of the last finished depth has a second move. Until then fisher names
/// none, and the checker accepts its absence.
pub(super) const PONDER_MOVE_REQUIRED: bool = true;

/// Staged by fisher-2ha.1. fisher-2ha.4 sets it to `true` in the commit
/// that declares the option (D110): from then on the response to `uci`
/// declares `Ponder` before `MultiPV`, and `setoption name Ponder` is
/// answered as D110 says. Until then fisher ignores the name, and the
/// checker expects today's response.
pub(super) const PONDER_OPTION_DECLARED: bool = true;

/// Staged on 2026-12-03 for fisher-a2q.10 to fisher-a2q.12. Their
/// implementation sets it to `true` in the commit that declares the options
/// (D155): from then on the response to `uci` declares `SyzygyProbeDepth`,
/// `Syzygy50MoveRule` and `SyzygyProbeLimit` after `SyzygyPath`, in that
/// order, and a `setoption` for any of them during a search is rejected
/// with the busy diagnostic (D46, D159). Until then fisher ignores the
/// names, and the checker expects today's response.
pub(super) const SYZYGY_OPTIONS_DECLARED: bool = true;

pub(super) struct ScriptedInput {
    lines: mpsc::Sender<String>,
    next_read: mpsc::Receiver<()>,
}

impl ScriptedInput {
    /// Send one complete line and wait until the reader asks for another.
    pub(super) fn send_line(&self, line: &str) -> io::Result<()> {
        assert!(!line.contains(['\r', '\n']), "send exactly one command");
        self.lines
            .send(format!("{line}\n"))
            .map_err(io::Error::other)?;

        self.next_read
            .recv_timeout(HANG_TIMEOUT)
            .map_err(io::Error::other)
    }
}

/// The reader signals when it asks for more input after reading a line.
pub(super) fn scripted_input() -> (impl Read + Send + 'static, ScriptedInput) {
    let (lines, input) = mpsc::channel();
    let (ready, next_read) = mpsc::channel();
    (
        ChannelReader {
            input,
            ready,
            pending: Cursor::new(String::new()),
        },
        ScriptedInput { lines, next_read },
    )
}

struct ChannelReader {
    input: mpsc::Receiver<String>,
    ready: mpsc::Sender<()>,
    pending: Cursor<String>,
}

impl Read for ChannelReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        let read = self.pending.read(buffer)?;
        if read != 0 {
            return Ok(read);
        }
        if !self.pending.get_ref().is_empty() && self.ready.send(()).is_err() {
            return Ok(0);
        }
        let Ok(line) = self.input.recv() else {
            return Ok(0);
        };
        self.pending = Cursor::new(line);
        self.pending.read(buffer)
    }
}

#[derive(Clone, Debug)]
pub(super) enum Event<'a> {
    Command(&'a str),
    EndOfInput,
    Report(SearchReport),
    Response(&'a str),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Violation {
    pub(super) rule: u8,
    event: usize,
    detail: &'static str,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "rule {} at event {}: {}",
            self.rule, self.event, self.detail
        )
    }
}

type Fault = (u8, &'static str);

const NOT_A_RESPONSE: Fault = (10, "expected one whole session response");

/// What `go ponder` and `ponderhit` did to a search (rules 2, 11 and 12).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pondering {
    /// The `go` had no `ponder`, and no `ponderhit` came.
    No,
    /// `go ponder`, and no `ponderhit` yet.
    Yes,
    /// A `ponderhit` ended pondering. A later one is ignored.
    Hit,
    /// A `ponderhit` came while the search was not pondering.
    IgnoredHit,
}

#[derive(Clone)]
struct Search {
    infinite: bool,
    pondering: Pondering,
    limits: Limits,
    /// The last depth reported finished.
    finished_depth: u8,
    /// The score of variation 1 of the last finished depth (D188).
    last_score: Option<Score>,
    stopped: bool,
    readiness_requested: bool,
    best_move: Option<String>,
    info: VecDeque<String>,
    last_move: Option<String>,
    /// The second move of variation 1 of the last finished depth (D106).
    ponder_move: Option<String>,
}

impl Search {
    fn report_depth(&mut self, depth: &FinishedDepth) -> Result<(), Fault> {
        if depth.depth == 0 {
            let Some(score) = depth.terminal_score.filter(|_| depth.variations.is_empty()) else {
                return Err((3, "invalid terminal depth report"));
            };
            self.info
                .push_back(format!("info depth 0 score {}", score_text(score)));
            self.last_move = None;
            self.ponder_move = None;
            self.finished_depth = 0;
            self.last_score = None;
            return Ok(());
        }

        if depth.terminal_score.is_some() || depth.variations.is_empty() {
            return Err((3, "invalid searched depth report"));
        }
        if self.limits.depth == 0 {
            return Err((3, "a zero depth or node limit permits no searched depth"));
        }
        for (index, (score, variation)) in depth.variations.iter().enumerate() {
            if variation.is_empty() {
                return Err((3, "invalid searched depth report"));
            }
            self.info
                .push_back(info(depth, index + 1, *score, variation));
        }
        let first = depth.variations.first();
        let moves = first.map(|(_, moves)| moves);
        self.last_move = moves.and_then(|moves| moves.first()).copied().map(movement);
        self.ponder_move = moves.and_then(|moves| moves.get(1)).copied().map(movement);
        self.finished_depth = depth.depth;
        self.last_score = first.map(|(score, _)| *score);
        Ok(())
    }

    /// Whether an end before the depth limit lacks another applicable limit.
    /// A node limit may end the search at any point and a time limit applies
    /// once pondering ends (D112). Otherwise a positive mate limit requires
    /// a qualifying score from the last finished depth (D188).
    fn short_of_its_depth(&self, pondering: bool) -> bool {
        self.finished_depth < self.limits.depth
            && !self.limits.nodes
            && (pondering || !self.limits.time)
            && !self.qualifying_mate()
    }

    fn qualifying_mate(&self) -> bool {
        // As in UCI, round plies up to moves. This counts either sign and
        // avoids doubling a limit that may be as large as u64::MAX.
        matches!((self.last_score, self.limits.mate), (Some(Score::Mate { plies, .. }), Some(moves))
            if plies != 0 && u64::from(plies).div_ceil(2) <= moves)
    }

    /// Rule 11 and D112: while pondering no limit of time ends the search.
    /// Before `ponderhit`, stop or exit, a search with a legal move reports
    /// `BestMove` at its depth limit, under a node limit, or with a
    /// qualifying mate at the last finished depth (D188).
    fn ended_while_pondering(
        &self,
        best_move: Option<&rules::Move>,
        exiting: bool,
    ) -> Result<(), Fault> {
        if self.pondering == Pondering::Yes
            && best_move.is_some()
            && !self.stopped
            && !exiting
            && self.short_of_its_depth(true)
        {
            return Err((
                11,
                "pondering ended short of its depth without another applicable limit, stop or exit",
            ));
        }
        Ok(())
    }

    /// Rules 11 and 12: a `ponderhit` does not end a finite search. The
    /// released move must follow the depth limit when the position has a
    /// legal move and no other limit, stop or exit explains an earlier end.
    fn ponderhit_ended_early(&self, text: &str, exiting: bool) -> Result<(), Fault> {
        if !self.short_of_its_depth(false) || text == "0000" || self.stopped || exiting {
            return Ok(());
        }
        match self.pondering {
            Pondering::Hit => Err((11, "ponderhit cut the search short of its go's depth")),
            Pondering::IgnoredHit => Err((12, "ponderhit cut a finite search short of its depth")),
            Pondering::No | Pondering::Yes => Ok(()),
        }
    }

    /// The ponder move a `bestmove` names, or its absence (D106).
    fn check_ponder_move(
        &self,
        position: &Chess,
        text: &str,
        ponder: Option<&str>,
    ) -> Result<(), Fault> {
        let Some(ponder) = ponder else {
            if PONDER_MOVE_REQUIRED && self.ponder_move.is_some() {
                return Err((
                    3,
                    "bestmove omitted the second move of the last finished depth's variation 1",
                ));
            }
            return Ok(());
        };
        if !legal_after(position, text, ponder) {
            return Err((5, "ponder move is illegal after the bestmove"));
        }
        if self.ponder_move.as_deref() != Some(ponder) {
            return Err((
                3,
                "ponder move is not the second move of the last finished depth's variation 1",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CommandResponse {
    Ready,
    PositionRejected,
    InvalidPosition,
    GoRejected,
    SetOptionRejected,
    InvalidMultiPv,
    InvalidPonder,
    IdName,
    IdAuthor,
    /// Optional: fisher-a2q.1 declares `Hash` before `Ponder` and `MultiPV`.
    HashOption,
    PonderOption,
    MultiPvOption,
    SyzygyPathOption,
    SyzygyProbeDepthOption,
    Syzygy50MoveRuleOption,
    SyzygyProbeLimitOption,
    SelectiveSearchOption,
    UciOk,
}

#[derive(Clone, Default)]
struct Session<'a> {
    position: Chess,
    rejected_position: Option<Chess>,
    search: Option<Search>,
    command_responses: VecDeque<CommandResponse>,
    deferred: VecDeque<&'a str>,
    idle_stop: bool,
    idle_ponderhit: bool,
    exiting: bool,
    last_bestmove: Option<String>,
}

pub(super) fn check(record: &[Event<'_>]) -> Result<(), Violation> {
    // Keep each possible handling order until a response rules it out.
    // Once one command waits for bestmove, later commands wait behind it.
    let mut sessions = vec![Session::default()];
    for (index, event) in record.iter().enumerate() {
        let mut next = Vec::new();
        let mut failure = None;
        for mut session in sessions {
            if let Some(command) = input(event)
                && session.can_wait_for_bestmove()
            {
                let mut waiting = session.clone();
                waiting.deferred.push_back(command);
                next.push(waiting);
            }
            match session.observe(event) {
                Ok(()) => next.push(session),
                Err(fault) => {
                    failure = Some(fault);
                }
            }
        }
        if next.is_empty()
            && let Some((rule, detail)) = failure
        {
            return Err(Violation {
                rule,
                event: index + 1,
                detail,
            });
        }
        sessions = next;
    }
    let mut result = Ok(());
    for session in sessions {
        match session.finish() {
            Ok(()) => return Ok(()),
            Err((rule, detail)) => {
                result = Err(Violation {
                    rule,
                    event: record.len() + 1,
                    detail,
                });
            }
        }
    }
    result
}

fn input<'a>(event: &Event<'a>) -> Option<&'a str> {
    match event {
        Event::Command(command) => Some(command),
        Event::EndOfInput => Some("quit"),
        Event::Report(_) | Event::Response(_) => None,
    }
}

impl<'a> Session<'a> {
    fn observe(&mut self, event: &Event<'a>) -> Result<(), Fault> {
        match event {
            Event::Command(command) => self.receive(command),
            Event::EndOfInput => self.receive("quit"),
            Event::Report(report) => self.report(report)?,
            Event::Response(line) => self.response(line)?,
        }
        Ok(())
    }

    fn can_wait_for_bestmove(&self) -> bool {
        !self.exiting
            && self.deferred.is_empty()
            && self.search.as_ref().is_some_and(|search| {
                !search.stopped
                    && !search.infinite
                    && search.pondering != Pondering::Yes
                    && search.best_move.is_some()
            })
    }

    fn receive(&mut self, command: &'a str) {
        if self.exiting {
            return;
        }
        if !self.deferred.is_empty() || self.search.as_ref().is_some_and(|search| search.stopped) {
            self.deferred.push_back(command);
        } else {
            self.command(command);
        }
    }

    fn command(&mut self, command: &str) {
        let mut words = command_tokens(command);
        match recognized_command(&mut words) {
            Some("go") if self.search.is_some() => {
                self.command_responses
                    .push_back(CommandResponse::GoRejected);
            }
            Some("go") => {
                self.idle_stop = false;
                self.idle_ponderhit = false;
                let go = go_parameters(words, side_to_move(&self.position));
                self.search = Some(Search {
                    infinite: go.infinite,
                    pondering: if go.ponder {
                        Pondering::Yes
                    } else {
                        Pondering::No
                    },
                    limits: go.limits,
                    finished_depth: 0,
                    last_score: None,
                    stopped: false,
                    readiness_requested: false,
                    best_move: None,
                    info: VecDeque::new(),
                    last_move: None,
                    ponder_move: None,
                });
            }
            Some("position") if self.search.is_some() => {
                self.rejected_position = position(words);
                self.command_responses
                    .push_back(CommandResponse::PositionRejected);
            }
            Some("position") => {
                if let Some(next) = position(words) {
                    self.position = next;
                    self.rejected_position = None;
                } else {
                    self.command_responses
                        .push_back(CommandResponse::InvalidPosition);
                }
            }
            Some("setoption") => {
                self.command_responses
                    .extend(option_response(words, self.search.is_some()));
            }
            Some("ponderhit") => self.ponderhit(),
            Some("stop") => {
                if let Some(search) = &mut self.search {
                    search.stopped = true;
                } else {
                    self.idle_stop = true;
                }
            }
            Some("quit") => {
                self.exiting = true;
                self.deferred.clear();
            }
            Some("isready") => {
                if let Some(search) = &mut self.search {
                    search.readiness_requested = true;
                }
                self.command_responses.push_back(CommandResponse::Ready);
            }
            Some("uci") => self.command_responses.extend(uci_responses()),
            _ => {}
        }
    }

    fn ponderhit(&mut self) {
        let Some(search) = &mut self.search else {
            self.idle_ponderhit = true;
            return;
        };
        search.pondering = match search.pondering {
            Pondering::Yes | Pondering::Hit => Pondering::Hit,
            Pondering::No | Pondering::IgnoredHit => Pondering::IgnoredHit,
        };
    }

    fn report(&mut self, report: &SearchReport) -> Result<(), Fault> {
        let Some(search) = &mut self.search else {
            return Err((8, "a search reported without an accepted go"));
        };
        if search.best_move.is_some() {
            return Err((3, "a search reported after BestMove"));
        }
        match report {
            SearchReport::FinishedDepth(depth) => search.report_depth(depth)?,
            // `..` keeps this arm if D112 adds the ponder move to the
            // report; the checker takes the ponder move from the depths.
            SearchReport::BestMove(best_move, ..) => {
                search.ended_while_pondering(best_move.as_ref(), self.exiting)?;
                search.best_move = Some(best_move.map_or_else(|| "0000".to_owned(), movement));
            }
        }
        Ok(())
    }

    fn response(&mut self, line: &str) -> Result<(), Fault> {
        if self.exiting && self.search.is_none() && self.command_responses.is_empty() {
            return Err((9, "output after the final response on exit"));
        }
        let body = line
            .strip_suffix('\n')
            .and_then(|body| (!body.contains(['\n', '\r'])).then_some(body))
            .ok_or((10, "expected one newline-terminated response"))?;
        match body.split_once(' ').unwrap_or((body, "")) {
            ("bestmove", text) if let Some((text, ponder)) = bestmove_words(text) => {
                self.bestmove(text, ponder)
            }
            ("info", text) if text.starts_with("depth ") => self.search_info(body),
            ("info", text) => self.info_string(text),
            _ => self.reply(body),
        }
    }

    /// Judges an `info` response other than search information: a
    /// rejection, or a diagnostic nothing asked for.
    fn info_string(&mut self, text: &str) -> Result<(), Fault> {
        let response = match text {
            "string position rejected: waiting for stop" => CommandResponse::PositionRejected,
            "string go rejected: waiting for stop" => CommandResponse::GoRejected,
            "string setoption rejected: waiting for stop" => CommandResponse::SetOptionRejected,
            "string setoption rejected: MultiPV requires an integer from 1 to 255" => {
                CommandResponse::InvalidMultiPv
            }
            // D110 leaves the wording after the option's name to fisher-2ha.4.
            _ if payload(text, "string setoption rejected: Ponder ") => {
                CommandResponse::InvalidPonder
            }
            _ if payload(text, "string position rejected: ") => CommandResponse::InvalidPosition,
            _ if payload(text, "string ") && self.idle_stop => {
                return Err((4, "idle stop wrote a response"));
            }
            _ if payload(text, "string ") && self.idle_ponderhit => {
                return Err((12, "idle ponderhit wrote a response"));
            }
            _ if payload(text, "string ") => return Err((10, "unexpected diagnostic")),
            _ => return Err(NOT_A_RESPONSE),
        };
        self.command_response(response)
    }

    /// Judges a reply to `isready` or `uci`.
    fn reply(&mut self, body: &str) -> Result<(), Fault> {
        let response = match (body, body.strip_prefix("id ")) {
            ("readyok", _) => CommandResponse::Ready,
            // D100 of fisher-a2q.1, as Stockfish 19 sends it.
            ("option name Hash type spin default 16 min 1 max 33554432", _) => {
                CommandResponse::HashOption
            }
            ("option name Ponder type check default false", _) => CommandResponse::PonderOption,
            ("option name MultiPV type spin default 1 min 1 max 255", _) => {
                CommandResponse::MultiPvOption
            }
            ("option name SyzygyPath type string default <empty>", _) => {
                CommandResponse::SyzygyPathOption
            }
            // D155: Stockfish 19's lines, verbatim.
            ("option name SyzygyProbeDepth type spin default 1 min 1 max 100", _) => {
                CommandResponse::SyzygyProbeDepthOption
            }
            ("option name Syzygy50MoveRule type check default true", _) => {
                CommandResponse::Syzygy50MoveRuleOption
            }
            ("option name SyzygyProbeLimit type spin default 7 min 0 max 7", _) => {
                CommandResponse::SyzygyProbeLimitOption
            }
            ("option name SelectiveSearch type check default true", _) => {
                CommandResponse::SelectiveSearchOption
            }
            ("uciok", _) => CommandResponse::UciOk,
            (_, Some(text)) if payload(text, "name ") => CommandResponse::IdName,
            (_, Some(text)) if payload(text, "author ") => CommandResponse::IdAuthor,
            _ => return Err(NOT_A_RESPONSE),
        };
        self.command_response(response)
    }

    fn command_response(&mut self, response: CommandResponse) -> Result<(), Fault> {
        if response != CommandResponse::HashOption
            && self.command_responses.front() == Some(&CommandResponse::HashOption)
        {
            self.command_responses.pop_front();
        }
        if self.command_responses.front() == Some(&response) {
            self.command_responses.pop_front();
            return Ok(());
        }
        if self.idle_stop && !self.command_responses.contains(&response) {
            return Err((4, "idle stop wrote a response"));
        }
        if self.idle_ponderhit && !self.command_responses.contains(&response) {
            return Err((12, "idle ponderhit wrote a response"));
        }
        if response == CommandResponse::Ready && !self.command_responses.is_empty() {
            return Err((7, "readyok preceded an earlier command response"));
        }
        if matches!(
            response,
            CommandResponse::PositionRejected
                | CommandResponse::InvalidPosition
                | CommandResponse::GoRejected
        ) {
            return Err((8, "wrong or extra rejection of position or go"));
        }
        Err((
            if response == CommandResponse::Ready {
                6
            } else {
                10
            },
            "unsolicited command response",
        ))
    }

    fn search_info(&mut self, body: &str) -> Result<(), Fault> {
        let Some(search) = &mut self.search else {
            return Err(if self.idle_stop {
                (4, "idle stop wrote search information")
            } else if self.idle_ponderhit {
                (12, "idle ponderhit wrote search information")
            } else {
                (3, "search information without an outstanding go")
            });
        };
        if search.info.pop_front().as_deref() != Some(body) {
            return Err((3, "info did not match the next finished depth"));
        }
        Ok(())
    }

    fn bestmove(&mut self, text: &str, ponder: Option<&str>) -> Result<(), Fault> {
        let search = self.search.as_ref().ok_or(if self.idle_ponderhit {
            (12, "idle ponderhit released a bestmove")
        } else {
            (1, "bestmove without an outstanding go")
        })?;
        // Once the next search reports `BestMove` with the same move, the
        // record cannot tell which search produced a matching bestmove.
        if search.best_move.is_none() && self.last_bestmove.as_deref() == Some(text) {
            return Err((
                1,
                "duplicate bestmove before the next search reported BestMove",
            ));
        }
        if search.pondering == Pondering::Yes && !search.stopped && !self.exiting {
            return Err((
                2,
                "go ponder released its move before ponderhit, stop or exit",
            ));
        }
        if search.infinite && !search.stopped && !self.exiting {
            return Err(if search.pondering == Pondering::Hit {
                (11, "ponderhit released go ponder infinite before stop")
            } else if search.pondering == Pondering::IgnoredHit {
                (12, "ponderhit released go infinite before stop")
            } else if search.readiness_requested {
                (6, "isready ended an infinite search")
            } else {
                (2, "go infinite released its move before stop or exit")
            });
        }
        if let Some(response) = self.command_responses.front() {
            let rule = match response {
                CommandResponse::Ready => 6,
                CommandResponse::PositionRejected
                | CommandResponse::InvalidPosition
                | CommandResponse::GoRejected => 8,
                CommandResponse::SetOptionRejected
                | CommandResponse::InvalidMultiPv
                | CommandResponse::InvalidPonder
                | CommandResponse::IdName
                | CommandResponse::IdAuthor
                | CommandResponse::HashOption
                | CommandResponse::PonderOption
                | CommandResponse::MultiPvOption
                | CommandResponse::SyzygyPathOption
                | CommandResponse::SyzygyProbeDepthOption
                | CommandResponse::Syzygy50MoveRuleOption
                | CommandResponse::SyzygyProbeLimitOption
                | CommandResponse::SelectiveSearchOption
                | CommandResponse::UciOk => 10,
            };
            return Err((rule, "bestmove preceded an outstanding command response"));
        }
        if !legal(&self.position, text) {
            if self
                .rejected_position
                .as_ref()
                .is_some_and(|position| legal(position, text))
            {
                return Err((8, "bestmove used the rejected position"));
            }
            return Err((5, "bestmove is illegal in the accepted position"));
        }
        if !search.info.is_empty() {
            return Err((3, "bestmove preceded info for a finished depth"));
        }
        if search.best_move.as_deref() != Some(text) {
            return Err((3, "bestmove did not match the search's BestMove report"));
        }
        search.check_ponder_move(&self.position, text, ponder)?;
        search.ponderhit_ended_early(text, self.exiting)?;
        if (search.stopped || self.exiting)
            && search
                .last_move
                .as_deref()
                .is_some_and(|movement| movement != text)
        {
            return Err((3, "bestmove did not use the last finished depth"));
        }
        self.last_bestmove = Some(text.to_owned());
        self.search = None;
        while !self.exiting && !self.search.as_ref().is_some_and(|search| search.stopped) {
            let Some(command) = self.deferred.pop_front() else {
                break;
            };
            self.command(command);
        }
        Ok(())
    }

    fn finish(&self) -> Result<(), Fault> {
        let mut deferred_before_exit = self
            .deferred
            .iter()
            .map(|command| recognized_command(&mut command_tokens(command)))
            .take_while(|command| *command != Some("quit"));
        if self.command_responses.contains(&CommandResponse::Ready)
            || deferred_before_exit.any(|command| command == Some("isready"))
        {
            return Err((6, "missing readyok"));
        }
        if let Some(search) = &self.search {
            if self.exiting {
                return Err((9, "quit or end of input did not release bestmove"));
            }
            if search.stopped && !self.deferred.is_empty() {
                return Err((8, "stop did not release bestmove before later commands"));
            }
            if search.stopped {
                return Err((3, "stop did not release bestmove"));
            }
            return Err((1, "accepted go has no bestmove"));
        }
        if !self.command_responses.is_empty() {
            return Err((8, "missing command response"));
        }
        if !self.exiting {
            return Err((9, "session record has no quit or end of input"));
        }
        Ok(())
    }
}

/// The response to `uci`, in Stockfish 19's order of the options (D110).
/// `HashOption` may be left out: fisher-a2q.1 declares it.
fn uci_responses() -> impl Iterator<Item = CommandResponse> {
    [
        CommandResponse::IdName,
        CommandResponse::IdAuthor,
        CommandResponse::HashOption,
    ]
    .into_iter()
    .chain(PONDER_OPTION_DECLARED.then_some(CommandResponse::PonderOption))
    .chain([
        CommandResponse::MultiPvOption,
        CommandResponse::SyzygyPathOption,
    ])
    .chain(
        SYZYGY_OPTIONS_DECLARED
            .then_some([
                CommandResponse::SyzygyProbeDepthOption,
                CommandResponse::Syzygy50MoveRuleOption,
                CommandResponse::SyzygyProbeLimitOption,
            ])
            .into_iter()
            .flatten(),
    )
    .chain([CommandResponse::SelectiveSearchOption])
    .chain([CommandResponse::UciOk])
}

fn payload(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix)
        .is_some_and(|value| !value.trim().is_empty())
}

pub(super) fn command_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| ch.is_ascii_whitespace() || ch == '\x0b')
        .filter(|token| !token.is_empty())
}

pub(super) fn recognized_command<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<&'a str> {
    // An ignored command also ends the search for a command on this line.
    words.find(|&word| {
        matches!(
            word,
            "uci"
                | "isready"
                | "ucinewgame"
                | "position"
                | "go"
                | "quit"
                | "stop"
                | "setoption"
                | "debug"
                | "ponderhit"
                | "register"
        )
    })
}

// The name is case insensitive and ends at the value marker. Only a declared
// name can cause a response, and the busy rejection takes precedence.
fn option_response<'a>(
    words: impl Iterator<Item = &'a str>,
    busy: bool,
) -> Option<CommandResponse> {
    // As in Stockfish, the token before the name can be any word.
    let mut words = words.skip(1);
    let name = words.next()?;
    // D159: any value for these during a search gets the busy diagnostic;
    // an idle bad value ends fisher (D156), which the checker does not
    // judge.
    if SYZYGY_OPTIONS_DECLARED
        && ["SyzygyProbeDepth", "Syzygy50MoveRule", "SyzygyProbeLimit"]
            .iter()
            .any(|option| name.eq_ignore_ascii_case(option))
    {
        return busy.then_some(CommandResponse::SetOptionRejected);
    }
    if name.eq_ignore_ascii_case("SelectiveSearch") {
        return busy.then_some(CommandResponse::SetOptionRejected);
    }
    let ponder = PONDER_OPTION_DECLARED && name.eq_ignore_ascii_case("Ponder");
    if !ponder && !name.eq_ignore_ascii_case("MultiPV") {
        return None;
    }
    let valid = match words.next() {
        Some("value") => {
            words.next().is_some_and(|value| {
                if ponder {
                    // The specification: "The name and value of the option
                    // in id should not be case sensitive." (D110)
                    value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false")
                } else {
                    value.parse::<std::num::NonZeroU8>().is_ok()
                }
            }) && words.next().is_none()
        }
        None => false,
        Some(_) => return None,
    };
    if busy {
        Some(CommandResponse::SetOptionRejected)
    } else if valid {
        None
    } else if ponder {
        Some(CommandResponse::InvalidPonder)
    } else {
        Some(CommandResponse::InvalidMultiPv)
    }
}

/// The depth a `go` searches to when nothing else limits it (fisher-r6y D28).
const DEFAULT_DEPTH: u8 = 4;

/// What the checker reads from a `go`.
#[derive(Default)]
struct GoParameters {
    infinite: bool,
    ponder: bool,
    limits: Limits,
}

/// The limits of a `go` that can end its search without stop or exit.
#[derive(Clone, Copy, Default)]
struct Limits {
    /// The depth at which the search ends if nothing else ends it first.
    /// A larger depth than 255 asks for the depth cap of 255 plies
    /// (fisher-r6y D23), the last a search can reach. Zero permits no
    /// searched depth.
    depth: u8,
    /// A valid `nodes`: it may end the search at any point, pondering or
    /// not (D112).
    nodes: bool,
    /// A positive `mate` in moves, which applies while pondering too (D188).
    mate: Option<u64>,
    /// A valid `movetime`, or the clock of the side to move: it ends the
    /// search only once it is not pondering (D112).
    time: bool,
}

/// Reads the tokens of a `go` in order, at a position with `side_to_move`.
/// A parameter's value is the token after it ("depth <x>", UCI, go), never
/// a later one. A token that is not a valid value is no value and is read
/// in its own right, as verification/expectations/uci/sessions/go-infinite.uci stages for
/// `go depth infinite` (fisher-5sg): `go depth ponder 256` ponders with no
/// depth, and its 256 is a stray word. An unknown word is ignored (UCI: "If
/// the engine or the GUI receives an unknown command or token it should just
/// ignore it"). Of two valid values for one parameter the later counts, as
/// Stockfish 19 reads them (probe 2026-11-29: `go depth 3 depth 1` finished
/// depth 1 alone).
///
/// The depth limit is the last valid `depth`, capped at 255 plies (D23).
/// With none, it is the default depth of 4 when nothing else can end the
/// search (D28: no valid `nodes` or `movetime`, no positive `mate`, no
/// clock of the side to move, no `infinite`), and the cap of 255 otherwise.
/// A zero depth or node limit permits no searched depth (deepening's
/// `search`), so either makes the depth limit 0.
///
/// The depth holds the search only when no other limit can end it sooner:
/// a valid `nodes` or `movetime`, a positive `mate`, or the clock of the
/// side to move (D7, D23, D51, fisher-6fu). An increment or `movestogo` alone
/// sets no time, and neither does the other side's clock (D50, D51).
/// `searchmoves` takes the moves after it
/// and ends at the first word that is not one; with no legal listed move
/// every legal move is searched, so it never ends a search early
/// (verification/expectations/searchmoves/README.md).
fn go_parameters<'a>(words: impl Iterator<Item = &'a str>, side_to_move: Color) -> GoParameters {
    let mut words = words.peekable();
    let mut go = GoParameters::default();
    let mut depth = None;
    let mut nodes = None;
    let mut mate = None;
    let own_clock = match side_to_move {
        Color::White => "wtime",
        Color::Black => "btime",
    };
    while let Some(word) = words.next() {
        match word {
            "ponder" => go.ponder = true,
            "infinite" => go.infinite = true,
            "searchmoves" => {
                while words
                    .next_if(|token| token.parse::<UciMove>().is_ok())
                    .is_some()
                {}
            }
            "depth" => depth = number(&mut words).or(depth),
            "nodes" => nodes = number(&mut words).or(nodes),
            "mate" => mate = number(&mut words).or(mate),
            "movetime" => go.limits.time |= number(&mut words).is_some(),
            "wtime" | "btime" => {
                // D51: a clock below zero is read as zero, which still
                // limits the search (no time for the move).
                let clock = words.next_if(|token| clock_value(token)).is_some();
                go.limits.time |= clock && word == own_clock;
            }
            "winc" | "binc" | "movestogo" => {
                let _value = number(&mut words);
            }
            _ => {}
        }
    }
    go.limits.nodes = nodes.is_some();
    go.limits.mate = mate.filter(|&moves| moves > 0);
    go.limits.depth = depth_limit(
        depth,
        nodes,
        go.limits.mate.is_some() || go.limits.time || go.infinite,
    );
    go
}

/// The next token as a parameter's value, when it is a whole number.
fn number<'a>(words: &mut Peekable<impl Iterator<Item = &'a str>>) -> Option<u64> {
    words
        .next_if(|token| token.parse::<u64>().is_ok())
        .and_then(|token| token.parse().ok())
}

/// The depth limit of a `go` with these `depth` and `nodes` values, and
/// whether `mate`, a time limit or `infinite` lifts the default depth.
fn depth_limit(depth: Option<u64>, nodes: Option<u64>, lifts_default: bool) -> u8 {
    match (depth, nodes) {
        (_, Some(0)) => 0,
        (Some(depth), _) => u8::try_from(depth).unwrap_or(u8::MAX),
        (None, Some(_)) => u8::MAX,
        (None, None) if lifts_default => u8::MAX,
        (None, None) => DEFAULT_DEPTH,
    }
}

/// The color whose pieces shakmaty's `us` names, which is the side to move.
fn side_to_move(position: &Chess) -> Color {
    Color::from_white(position.us() == position.board().by_color(Color::White))
}

/// A clock value: a whole number of milliseconds, or one with a minus sign,
/// which fisher reads as zero (D51).
fn clock_value(token: &str) -> bool {
    token.parse::<u64>().is_ok()
        || token.strip_prefix('-').is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// Splits `<move>` or `<move> ponder <move>` (UCI, bestmove).
fn bestmove_words(text: &str) -> Option<(&str, Option<&str>)> {
    let mut words = text.split(' ');
    let movement = words
        .next()
        .filter(|word| word.parse::<UciMove>().is_ok())?;
    match (words.next(), words.next(), words.next()) {
        (None, _, _) => Some((movement, None)),
        (Some("ponder"), Some(ponder), None) if ponder.parse::<UciMove>().is_ok() => {
            Some((movement, Some(ponder)))
        }
        _ => None,
    }
}

pub(super) fn position<'a>(words: impl Iterator<Item = &'a str>) -> Option<Chess> {
    let mut words = words.peekable();
    let mut position = match words.next()? {
        "startpos" => Chess::default(),
        "fen" => fen_position(&mut words)?,
        _ => return None,
    };
    match words.next() {
        Some("moves") => {
            for text in words {
                let movement = standard_move(&position, &text.to_ascii_lowercase())?;
                position.play_unchecked(movement);
            }
        }
        None => {}
        Some(_) => return None,
    }
    Some(position)
}

fn fen_position<'a>(
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
) -> Option<Chess> {
    let fields: Vec<_> = std::iter::from_fn(|| words.next_if(|&word| word != "moves")).collect();
    let [pieces, color, rest @ ..] = fields.as_slice() else {
        return None;
    };
    let castling = rest.first().copied().unwrap_or("-");
    let en_passant = rest.get(1).copied().unwrap_or("-");
    // Shakmaty accepts placement extensions and underscores as separators.
    if !is_standard_placement(pieces) || !matches!(*color, "w" | "b") || en_passant.contains('_') {
        return None;
    }
    if let Some(halfmove) = rest.get(2) {
        fen_decimal(halfmove)?;
    }
    if let Some(fullmove) = rest.get(3) {
        std::num::NonZeroU64::new(fen_decimal(fullmove)?)?;
    }
    // The counters can exceed Chess's range. Pass only the first four fields.
    // Standard castling mode checks the king and rook home squares.
    let castling = castling_field(castling)?;
    let fen = format!("{pieces} {color} {castling} {en_passant}")
        .parse::<Fen>()
        .ok()?;
    if has_excess_material(&fen.as_setup().board) {
        return None;
    }
    fen.into_position(CastlingMode::Standard)
        .or_else(PositionError::ignore_too_much_material)
        .or_else(PositionError::ignore_impossible_check)
        .ok()
}

fn is_standard_placement(placement: &str) -> bool {
    let mut ranks = placement.split('/');
    (0..8).all(|_| ranks.next().is_some_and(is_full_rank)) && ranks.next().is_none()
}

fn is_full_rank(rank: &str) -> bool {
    rank.bytes().try_fold(8_u8, |remaining, byte| {
        let squares = match byte {
            b'1'..=b'8' => byte - b'0',
            b'p' | b'n' | b'b' | b'r' | b'q' | b'k' | b'P' | b'N' | b'B' | b'R' | b'Q' | b'K' => 1,
            _ => return None,
        };
        remaining.checked_sub(squares)
    }) == Some(0)
}

// Stockfish 19 (edb0d9d) counts bishops together, regardless of their squares.
fn has_excess_material(board: &Board) -> bool {
    Color::ALL.into_iter().any(|color| {
        let material = board.material_side(color);
        if material.pawn > 8 {
            return true;
        }
        let extra = material.knight.saturating_sub(2)
            + material.bishop.saturating_sub(2)
            + material.rook.saturating_sub(2)
            + material.queen.saturating_sub(1);
        extra > 8 - material.pawn
    })
}

fn castling_field(field: &str) -> Option<&str> {
    match field {
        "KK" | "H" => Some("K"),
        "-" => Some(field),
        _ => {
            let mut seen = Vec::new();
            for letter in field.chars() {
                if !"KQkq".contains(letter) || seen.contains(&letter) {
                    return None;
                }
                seen.push(letter);
            }
            Some(field)
        }
    }
}

fn fen_decimal(text: &str) -> Option<u64> {
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

// A ponder move is a legal move in the position after the bestmove's move.
fn legal_after(position: &Chess, text: &str, ponder: &str) -> bool {
    let Some(movement) = standard_move(position, text) else {
        return false;
    };
    let mut after = position.clone();
    after.play_unchecked(movement);
    ponder != "0000" && legal(&after, ponder)
}

fn legal(position: &Chess, text: &str) -> bool {
    if text == "0000" {
        position.legal_moves().is_empty()
    } else {
        standard_move(position, text).is_some()
    }
}

fn standard_move(position: &Chess, text: &str) -> Option<Move> {
    let uci_move = text.parse::<UciMove>().ok()?;
    let movement = uci_move.to_move(position).ok()?;
    // Shakmaty also parses castling as the king moving onto its rook.
    (UciMove::from_standard(movement) == uci_move).then_some(movement)
}

fn movement(movement: rules::Move) -> String {
    let promotion = movement
        .promotion()
        .map_or("", |promotion| match promotion {
            rules::Promotion::Queen => "q",
            rules::Promotion::Rook => "r",
            rules::Promotion::Bishop => "b",
            rules::Promotion::Knight => "n",
        });
    format!("{}{}{promotion}", movement.from(), movement.to())
}

fn score_text(score: Score) -> String {
    match score {
        Score::Centipawns(value) => format!("cp {value}"),
        Score::Mate { plies, winning } => {
            let moves = i32::from(plies.div_ceil(2));
            let moves = if winning { moves } else { -moves };
            format!("mate {moves}")
        }
    }
}

// D41 and verification/expectations/README.md specify the fields and their spelling.
fn info(depth: &FinishedDepth, multipv: usize, score: Score, variation: &[rules::Move]) -> String {
    let score = score_text(score);
    let time = depth.elapsed.as_millis().clamp(1, u128::from(u64::MAX));
    let nps = (u128::from(depth.nodes) * 1000 / time).min(u128::from(u64::MAX));
    let pv = variation
        .iter()
        .copied()
        .map(movement)
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "info depth {} seldepth {} multipv {multipv} score {score} nodes {} nps {nps} time {time} pv {pv}",
        depth.depth, depth.selective_depth, depth.nodes
    )
}

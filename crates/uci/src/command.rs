use std::{fmt, iter::Peekable, num::NonZeroU8};

use crate::UciMove;

const UCI: &str = "uci";
const ISREADY: &str = "isready";
const UCINEWGAME: &str = "ucinewgame";
const POSITION: &str = "position";
const GO: &str = "go";
const STOP: &str = "stop";
const QUIT: &str = "quit";
const SETOPTION: &str = "setoption";
const DEBUG: &str = "debug";
const PONDERHIT: &str = "ponderhit";
const REGISTER: &str = "register";

pub(super) const HASH: &str = "Hash";
pub(super) const MAX_HASH_MIB: usize = 33_554_432;
pub(super) const MULTIPV: &str = "MultiPV";
pub(super) const PONDER_OPTION: &str = "Ponder";
pub(super) const SELECTIVE_SEARCH: &str = "SelectiveSearch";
pub(super) const SYZYGY_PROBE_DEPTH: &str = "SyzygyProbeDepth";
pub(super) const SYZYGY_FIFTY_MOVE_RULE: &str = "Syzygy50MoveRule";
pub(super) const SYZYGY_PROBE_LIMIT: &str = "SyzygyProbeLimit";
pub(super) const SYZYGY_PATH: &str = "SyzygyPath";

const STARTPOS: &str = "startpos";
const FEN: &str = "fen";
const MOVES: &str = "moves";

const SEARCHMOVES: &str = "searchmoves";
const PONDER: &str = "ponder";
const INFINITE: &str = "infinite";
const WTIME: &str = "wtime";
const BTIME: &str = "btime";
const WINC: &str = "winc";
const BINC: &str = "binc";
const MOVESTOGO: &str = "movestogo";
const DEPTH: &str = "depth";
const NODES: &str = "nodes";
const MATE: &str = "mate";
const MOVETIME: &str = "movetime";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Command {
    Uci,
    IsReady,
    UciNewGame,
    SetOption(OptionValue),
    Position(Result<PositionCommand, PositionSyntaxError>),
    Go(GoParameters),
    Stop,
    PonderHit,
    Quit,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum OptionValue {
    Hash(Option<usize>),
    MultiPv(Option<NonZeroU8>),
    Ponder(Option<bool>),
    SelectiveSearch(Option<bool>),
    SyzygyPath(String),
    TablebaseProbing(Result<ProbingOption, &'static str>),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ProbingOption {
    ProbeDepth(u8),
    FiftyMoveRule(bool),
    ProbeLimit(usize),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Input {
    Handled(Command),
    Ignored,
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PositionCommand {
    pub(super) source: PositionSource,
    pub(super) moves: Vec<PositionMove>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PositionMove {
    pub(super) movement: UciMove,
    pub(super) token: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PositionSource {
    Startpos,
    Fen(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PositionSyntaxError(PositionSyntaxCause);

#[derive(Debug, PartialEq, Eq)]
enum PositionSyntaxCause {
    ExpectedSource,
    MissingFen,
    ExpectedMoves,
    InvalidMove(String),
}

impl fmt::Display for PositionSyntaxError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            PositionSyntaxCause::ExpectedSource => output.write_str("expected startpos or fen"),
            PositionSyntaxCause::MissingFen => output.write_str("expected FEN after fen"),
            PositionSyntaxCause::ExpectedMoves => output.write_str("expected moves after startpos"),
            PositionSyntaxCause::InvalidMove(uci_move) => {
                write!(output, "malformed UCI move {uci_move:?}")
            }
        }
    }
}

impl std::error::Error for PositionSyntaxError {}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct GoParameters {
    pub(super) searchmoves: Vec<UciMove>,
    pub(super) ponder: bool,
    pub(super) wtime: Option<u64>,
    pub(super) btime: Option<u64>,
    pub(super) winc: Option<u64>,
    pub(super) binc: Option<u64>,
    pub(super) movestogo: Option<u64>,
    pub(super) depth: Option<u64>,
    pub(super) nodes: Option<u64>,
    pub(super) mate: Option<u64>,
    pub(super) movetime: Option<u64>,
    pub(super) infinite: bool,
}

/// Stockfish reads UCI tokens with the C locale, which includes vertical tab.
pub(super) fn command_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| ch.is_ascii_whitespace() || ch == '\x0b')
        .filter(|token| !token.is_empty())
}

/// Reads one line sent by the GUI. An unknown prefix does not hide a command.
#[must_use]
pub(super) fn parse_command(line: &str) -> Input {
    let mut tokens = command_tokens(line);
    while let Some(token) = tokens.next() {
        match token {
            UCI => return Input::Handled(Command::Uci),
            ISREADY => return Input::Handled(Command::IsReady),
            UCINEWGAME => return Input::Handled(Command::UciNewGame),
            POSITION => return Input::Handled(Command::Position(parse_position(tokens))),
            GO => return Input::Handled(Command::Go(parse_go(tokens))),
            PONDERHIT => return Input::Handled(Command::PonderHit),
            STOP => return Input::Handled(Command::Stop),
            QUIT => return Input::Handled(Command::Quit),
            SETOPTION => return parse_setoption(tokens),
            // TODO(fisher-a2q): Declare and accept Clear Hash, Threads, Move Overhead,
            // OwnBook, UCI_ShowWDL, and UCI_LimitStrength with UCI_Elo.
            // Fisher ignores `debug on` and `debug off` without a response by decision.
            // UCI defines `debug` as valid and debug mode as off by default.
            // Stockfish 19 responds with `Unknown command`.
            DEBUG | REGISTER => return Input::Ignored,
            _ => {}
        }
    }
    Input::Unknown
}

fn parse_setoption<'a>(tokens: impl Iterator<Item = &'a str>) -> Input {
    // Stockfish consumes whatever token occupies the name position.
    let mut tokens = tokens.skip(1);
    let Some(name) = tokens.next() else {
        return Input::Ignored;
    };
    if let Some(marker) = tokens.next()
        // The name runs up to the value marker. The supported options have one-word names.
        && marker != "value"
    {
        return Input::Ignored;
    }
    if name.eq_ignore_ascii_case(SYZYGY_PATH) {
        return Input::Handled(Command::SetOption(OptionValue::SyzygyPath(
            tokens.collect::<Vec<_>>().join(" "),
        )));
    }
    let value = tokens.next().filter(|_| tokens.next().is_none());
    let option = if name.eq_ignore_ascii_case(HASH) {
        let mib = value
            .and_then(|value| value.parse().ok())
            .filter(|mib| (1..=MAX_HASH_MIB).contains(mib));
        OptionValue::Hash(mib)
    } else if name.eq_ignore_ascii_case(MULTIPV) {
        OptionValue::MultiPv(value.and_then(|value| value.parse().ok()))
    } else if name.eq_ignore_ascii_case(PONDER_OPTION) {
        OptionValue::Ponder(value.and_then(parse_check_value))
    } else if name.eq_ignore_ascii_case(SELECTIVE_SEARCH) {
        OptionValue::SelectiveSearch(value.and_then(parse_check_value))
    } else if let Some(probing) = parse_probing_option(name, value) {
        OptionValue::TablebaseProbing(probing)
    } else {
        return Input::Ignored;
    };
    Input::Handled(Command::SetOption(option))
}

fn parse_probing_option(
    name: &str,
    value: Option<&str>,
) -> Option<Result<ProbingOption, &'static str>> {
    if name.eq_ignore_ascii_case(SYZYGY_PROBE_DEPTH) {
        Some(
            value
                .and_then(|value| value.parse().ok())
                .filter(|depth| (1..=100).contains(depth))
                .map(ProbingOption::ProbeDepth)
                .ok_or("SyzygyProbeDepth requires an integer from 1 to 100"),
        )
    } else if name.eq_ignore_ascii_case(SYZYGY_FIFTY_MOVE_RULE) {
        Some(
            value
                .and_then(parse_check_value)
                .map(ProbingOption::FiftyMoveRule)
                .ok_or("Syzygy50MoveRule requires true or false"),
        )
    } else if name.eq_ignore_ascii_case(SYZYGY_PROBE_LIMIT) {
        Some(
            value
                .and_then(|value| value.parse().ok())
                .filter(|&limit| limit <= 7)
                .map(ProbingOption::ProbeLimit)
                .ok_or("SyzygyProbeLimit requires an integer from 0 to 7"),
        )
    } else {
        None
    }
}

fn parse_check_value(value: &str) -> Option<bool> {
    match value {
        value if value.eq_ignore_ascii_case("true") => Some(true),
        value if value.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

fn parse_position<'a>(
    tokens: impl Iterator<Item = &'a str>,
) -> Result<PositionCommand, PositionSyntaxError> {
    let mut tokens = tokens.peekable();
    let source = match tokens.next() {
        Some(STARTPOS) => PositionSource::Startpos,
        Some(FEN) => PositionSource::Fen(read_fen_until_moves(&mut tokens)?),
        _ => return Err(PositionSyntaxError(PositionSyntaxCause::ExpectedSource)),
    };

    let moves = match tokens.next() {
        None => Vec::new(),
        Some(MOVES) => tokens
            .map(|token| {
                UciMove::parse(&token.to_ascii_lowercase())
                    .map(|movement| PositionMove {
                        movement,
                        token: token.to_owned(),
                    })
                    .ok_or_else(|| {
                        PositionSyntaxError(PositionSyntaxCause::InvalidMove(token.to_owned()))
                    })
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(PositionSyntaxError(PositionSyntaxCause::ExpectedMoves)),
    };
    Ok(PositionCommand { source, moves })
}

fn read_fen_until_moves<'a>(
    tokens: &mut Peekable<impl Iterator<Item = &'a str>>,
) -> Result<String, PositionSyntaxError> {
    let mut fields = Vec::new();
    while let Some(field) = tokens.next_if(|token| *token != MOVES) {
        fields.push(field);
    }
    if fields.is_empty() {
        return Err(PositionSyntaxError(PositionSyntaxCause::MissingFen));
    }
    Ok(fields.join(" "))
}

pub(super) fn parse_go<'a>(tokens: impl Iterator<Item = &'a str>) -> GoParameters {
    let mut tokens = tokens.peekable();
    let mut parameters = GoParameters::default();
    while let Some(token) = tokens.next() {
        let limit = match token {
            SEARCHMOVES => {
                while let Some(uci_move) = tokens
                    .peek()
                    .and_then(|token| UciMove::parse(&token.to_ascii_lowercase()))
                {
                    let _consumed = tokens.next();
                    parameters.searchmoves.push(uci_move);
                }
                continue;
            }
            PONDER => {
                parameters.ponder = true;
                continue;
            }
            INFINITE => {
                parameters.infinite = true;
                continue;
            }
            WTIME => &mut parameters.wtime,
            BTIME => &mut parameters.btime,
            WINC => &mut parameters.winc,
            BINC => &mut parameters.binc,
            MOVESTOGO => &mut parameters.movestogo,
            DEPTH => &mut parameters.depth,
            NODES => &mut parameters.nodes,
            MATE => &mut parameters.mate,
            MOVETIME => &mut parameters.movetime,
            _ => continue,
        };
        if let Some(number) = read_number(&mut tokens, matches!(token, WTIME | BTIME)) {
            *limit = Some(number);
        }
    }
    parameters
}

fn read_number<'a>(
    tokens: &mut Peekable<impl Iterator<Item = &'a str>>,
    is_clock: bool,
) -> Option<u64> {
    let token = tokens.peek()?;
    let negative_clock = is_clock
        && token.strip_prefix('-').is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        });
    let number = if negative_clock {
        0
    } else {
        token.parse().ok()?
    };
    tokens.next()?;
    Some(number)
}

#[cfg(test)]
mod tests {
    mod commands;

    use super::*;

    #[test]
    fn distinguishes_all_position_syntax_errors() {
        for (line, error) in [
            ("position", PositionSyntaxCause::ExpectedSource),
            ("position fen moves e2e4", PositionSyntaxCause::MissingFen),
            ("position startpos e2e4", PositionSyntaxCause::ExpectedMoves),
            (
                "position startpos moves e2e4 e9e5",
                PositionSyntaxCause::InvalidMove("e9e5".to_owned()),
            ),
        ] {
            assert_eq!(
                parse_command(line),
                Input::Handled(Command::Position(Err(PositionSyntaxError(error)))),
                "{line}"
            );
        }
    }
}

//! Hand-written session records from fisher-8ie and D11, D20, D24 and D25,
//! read 2026-11-24. The two forced moves come from go-parameters.uci.
//! The finished-depth reports are scripted and do not run a search.

#[path = "support/session_rules.rs"]
mod session_rules;

use std::{io, time::Duration};

use deepening::{FinishedDepth, Score, SearchReport};
use session_rules::{
    Event, Event::*, PONDER_MOVE_REQUIRED, PONDER_OPTION_DECLARED, SYZYGY_OPTIONS_DECLARED, check,
    scripted_input,
};
use shakmaty::{EnPassantMode, fen::Fen};

const A: &str = "7k/8/5K1Q/8/8/8/8/8 b - - 0 1";
const B: &str = "7k/8/5K2/6Q1/8/8/8/8 b - - 0 1";
const POSITION_A: Event<'_> = Command("position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1");
const POSITION_B: Event<'_> = Command("position fen 7k/8/5K2/6Q1/8/8/8/8 b - - 0 1");
const INVALID_POSITION: Event<'_> = Command("position fen 8/8/8/8/8/8/8/8 w - - 0 1");
const GO: Event<'_> = Command("go");
const INFINITE: Event<'_> = Command("go infinite");
const STOP: Event<'_> = Command("stop");
const QUIT: Event<'_> = Command("quit");
const READY: Event<'_> = Command("isready");
const READY_OK: Event<'_> = Response("readyok\n");
const MOVE_A: Event<'_> = Response("bestmove h8g8\n");
const MOVE_B: Event<'_> = Response("bestmove h8h7\n");
const INFO_A: Event<'_> =
    Response("info depth 1 seldepth 1 multipv 1 score cp -900 nodes 1 nps 1000 time 1 pv h8g8\n");
const REJECT_POSITION: Event<'_> = Response("info string position rejected: waiting for stop\n");
const REJECT_GO: Event<'_> = Response("info string go rejected: waiting for stop\n");
// fisher-2ha.1: pondering (rules 2, 11 and 12, D107) and the Ponder option (D110).
// While pondering no limit of time ends a search, and a bare `go ponder`
// searches to the default depth of 4 (D28, D112). A scripted `BestMove`
// before `ponderhit`, stop or exit, at any depth, stands for a limit
// reached while pondering, and only a node limit can be reached at any
// point: these go commands carry one.
const PONDER: Event<'_> = Command("go nodes 1 ponder");
const PONDER_INFINITE: Event<'_> = Command("go nodes 1 ponder infinite");
const PONDERHIT: Event<'_> = Command("ponderhit");
const PONDER_OPTION: Event<'_> = Response("option name Ponder type check default false\n");
const MULTIPV_OPTION: Event<'_> =
    Response("option name MultiPV type spin default 1 min 1 max 255\n");
// D100 of the Hash decisions (fisher-a2q.1), as Stockfish 19 sends it.
const HASH_OPTION: Event<'_> =
    Response("option name Hash type spin default 16 min 1 max 33554432\n");

/// The response to `uci`, after the command: today's, or from fisher-2ha.4
/// on (`PONDER_OPTION_DECLARED`) the one with `Ponder` before `MultiPV`
/// (D110).
fn uci_response(hash: bool) -> Vec<Event<'static>> {
    let mut response = vec![
        Response("id name fisher test\n"),
        Response("id author Fernando Bandeira\n"),
    ];
    response.extend(hash.then_some(HASH_OPTION));
    response.extend(PONDER_OPTION_DECLARED.then_some(PONDER_OPTION));
    response.extend([
        MULTIPV_OPTION,
        Response("option name SyzygyPath type string default <empty>\n"),
    ]);
    if SYZYGY_OPTIONS_DECLARED {
        response.extend(SYZYGY_OPTIONS);
    }
    response.push(Response(
        "option name SelectiveSearch type check default true\n",
    ));
    response.push(Response("uciok\n"));
    response
}

/// D155 (fisher-a2q.10 to fisher-a2q.12): Stockfish 19's three lines, after
/// `SyzygyPath`, in its order.
const SYZYGY_OPTIONS: [Event<'_>; 3] = [
    Response("option name SyzygyProbeDepth type spin default 1 min 1 max 100\n"),
    Response("option name Syzygy50MoveRule type check default true\n"),
    Response("option name SyzygyProbeLimit type spin default 7 min 0 max 7\n"),
];

#[expect(
    clippy::unwrap_used,
    reason = "the fixed FEN must have a sole legal move"
)]
fn forced_move(fen: &str) -> rules::Move {
    let moves = rules::Position::from_fen(fen).unwrap().legal_moves();
    assert_eq!(moves.len(), 1, "{fen}");
    moves.into_iter().next().unwrap()
}

/// The one place these records build a `BestMove` report, so that a change
/// to its fields (D112) changes one line here.
fn reported_best_move(movement: Option<rules::Move>) -> SearchReport {
    SearchReport::BestMove(movement, None)
}

fn best_move_report(fen: &str) -> Event<'static> {
    Report(reported_best_move(Some(forced_move(fen))))
}

fn finished_depth() -> Event<'static> {
    Report(SearchReport::FinishedDepth(FinishedDepth {
        depth: 1,
        selective_depth: 1,
        nodes: 1,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations: vec![(Score::Centipawns(-900), vec![forced_move(A)])],
    }))
}

fn accepts(record: &[Event<'_>]) {
    assert_eq!(check(record), Ok(()), "{record:?}");
}

fn rejects(rule: u8, name: &str, record: &[Event<'_>]) {
    let result = check(record);
    assert_eq!(
        result.as_ref().err().map(|violation| violation.rule),
        Some(rule),
        "{name} should breach rule {rule}. Got {result:?} in {record:?}"
    );
}

#[test]
#[ignore = "reads generated position commands from stdin for the FEN comparison"]
fn fen_comparison_checker() -> io::Result<()> {
    use std::io::{BufRead, Write};

    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = session_rules::command_tokens(&line);
        if session_rules::recognized_command(&mut words) == Some("position") {
            if let Some(position) = session_rules::position(words) {
                let fen = Fen::from_position(&position, EnPassantMode::Legal).to_string();
                let fields = fen.split(' ').take(4).collect::<Vec<_>>();
                writeln!(output, "@@ accept {}", fields.join(" "))?;
            } else {
                writeln!(output, "@@ reject")?;
            }
        } else {
            writeln!(output, "@@ ignored")?;
        }
    }
    output.flush()
}

#[test]
fn rule_1_one_bestmove_per_go() {
    accepts(&[POSITION_A, GO, best_move_report(A), MOVE_A, STOP, QUIT]);
    accepts(&[POSITION_A, GO, STOP, best_move_report(A), MOVE_A, QUIT]);
    rejects(
        1,
        "duplicate bestmove",
        &[
            POSITION_A,
            GO,
            best_move_report(A),
            MOVE_A,
            STOP,
            MOVE_A,
            QUIT,
        ],
    );
    rejects(
        1,
        "duplicate bestmove before the next search reports BestMove",
        &[
            POSITION_A,
            GO,
            best_move_report(A),
            STOP,
            GO,
            MOVE_A,
            MOVE_A,
            QUIT,
        ],
    );
    rejects(1, "bestmove without go", &[MOVE_A, QUIT]);
    rejects(
        1,
        "accepted go without bestmove",
        &[POSITION_A, GO, best_move_report(A)],
    );
}

#[test]
fn rule_2_infinite_holds_its_move() {
    accepts(&[
        POSITION_A,
        INFINITE,
        best_move_report(A),
        READY,
        READY_OK,
        STOP,
        MOVE_A,
        QUIT,
    ]);
    rejects(
        2,
        "early infinite bestmove",
        &[
            POSITION_A,
            INFINITE,
            best_move_report(A),
            MOVE_A,
            STOP,
            QUIT,
        ],
    );

    let terminal = Command("position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1");
    let null = Response("bestmove 0000\n");
    accepts(&[
        terminal.clone(),
        INFINITE,
        Report(reported_best_move(None)),
        STOP,
        null.clone(),
        QUIT,
    ]);
    rejects(
        2,
        "early infinite 0000",
        &[
            terminal,
            INFINITE,
            Report(reported_best_move(None)),
            null,
            STOP,
            QUIT,
        ],
    );
}

#[test]
fn rule_3_finished_depths_precede_bestmove() {
    accepts(&[
        POSITION_A,
        GO,
        STOP,
        finished_depth(),
        INFO_A,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    rejects(
        3,
        "stop released bestmove before BestMove",
        &[
            POSITION_A,
            INFINITE,
            finished_depth(),
            INFO_A,
            STOP,
            MOVE_A,
            best_move_report(A),
            QUIT,
        ],
    );
    rejects(
        3,
        "late search info",
        &[
            POSITION_A,
            GO,
            STOP,
            best_move_report(A),
            MOVE_A,
            INFO_A,
            QUIT,
        ],
    );
    rejects(
        3,
        "missing finished depth",
        &[
            POSITION_A,
            GO,
            finished_depth(),
            STOP,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
    rejects(
        3,
        "info for an unfinished depth",
        &[
            POSITION_A,
            GO,
            STOP,
            INFO_A,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );

    // Both e-pawn moves are legal. D11 still requires the one from the
    // last finished depth when stop interrupts the search.
    let starting = rules::Position::starting();
    let pawn_move = |target: &str| {
        starting.legal_moves().into_iter().find(|movement| {
            movement.from().to_string() == "e2" && movement.to().to_string() == target
        })
    };
    let depth = Report(SearchReport::FinishedDepth(FinishedDepth {
        depth: 1,
        selective_depth: 1,
        nodes: 20,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations: vec![(Score::Centipawns(0), pawn_move("e4").into_iter().collect())],
    }));
    let info = Response(
        "info depth 1 seldepth 1 multipv 1 score cp 0 nodes 20 nps 20000 time 1 pv e2e4\n",
    );
    rejects(
        3,
        "stop ignored the last finished depth",
        &[
            GO,
            depth,
            info,
            STOP,
            Report(reported_best_move(pawn_move("e3"))),
            Response("bestmove e2e3\n"),
            QUIT,
        ],
    );
}

#[test]
fn rule_4_idle_stop_is_silent() {
    accepts(&[STOP, READY, READY_OK, QUIT]);
    rejects(
        4,
        "idle stop added a readyok",
        &[STOP, READY, READY_OK, READY_OK, QUIT],
    );
    rejects(
        4,
        "idle stop wrote output",
        &[
            STOP,
            Response("info string no search\n"),
            READY,
            READY_OK,
            QUIT,
        ],
    );
}

#[test]
fn rule_5_bestmove_is_legal_in_the_accepted_position() {
    accepts(&[POSITION_B, GO, best_move_report(B), MOVE_B, QUIT]);
    rejects(
        5,
        "illegal bestmove",
        &[POSITION_A, GO, best_move_report(A), MOVE_B, QUIT],
    );
    rejects(
        5,
        "0000 with a legal move",
        &[
            POSITION_A,
            GO,
            best_move_report(A),
            Response("bestmove 0000\n"),
            QUIT,
        ],
    );
}

fn check_castling_bestmove(id: &str) -> Result<(), String> {
    let command = |id: &str| {
        FEN_PILOT_COMMANDS
            .lines()
            .find_map(|line| {
                let mut fields = line.split('\t');
                (fields.next()? == id).then(|| fields.nth(3)).flatten()
            })
            .and_then(|command| command.split_once(" moves "))
            .ok_or_else(|| format!("missing castling command for {id}"))
    };
    let (position, standard) = command(id)?;
    let (_, onto_rook) = command(&format!("{id}-onto-rook"))?;
    let fen = position
        .strip_prefix("position fen ")
        .ok_or("expected position fen")?;
    let root = rules::Position::from_fen(fen).map_err(|error| error.to_string())?;
    let movement = root
        .legal_moves()
        .into_iter()
        .find(|movement| format!("{}{}", movement.from(), movement.to()) == standard)
        .ok_or_else(|| format!("{id}: no legal move {standard}"))?;
    let report = Report(reported_best_move(Some(movement)));
    let valid = format!("bestmove {standard}\n");
    let invalid = format!("bestmove {onto_rook}\n");
    accepts(&[
        Command(position),
        GO,
        report.clone(),
        Response(&valid),
        QUIT,
    ]);
    rejects(
        5,
        id,
        &[Command(position), GO, report, Response(&invalid), QUIT],
    );
    Ok(())
}

#[test]
fn rule_5_white_kingside_bestmove_uses_the_king_destination() -> Result<(), String> {
    check_castling_bestmove("3mg-white-kingside")
}

#[test]
fn rule_5_white_queenside_bestmove_uses_the_king_destination() -> Result<(), String> {
    check_castling_bestmove("3mg-white-queenside")
}

#[test]
fn rule_5_black_kingside_bestmove_uses_the_king_destination() -> Result<(), String> {
    check_castling_bestmove("3mg-black-kingside")
}

#[test]
fn rule_5_black_queenside_bestmove_uses_the_king_destination() -> Result<(), String> {
    check_castling_bestmove("3mg-black-queenside")
}

#[test]
fn rule_6_isready_does_not_end_a_search() {
    accepts(&[
        POSITION_A,
        INFINITE,
        READY,
        READY_OK,
        STOP,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    rejects(
        6,
        "missing readyok during search",
        &[
            POSITION_A,
            INFINITE,
            READY,
            STOP,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
    rejects(
        6,
        "isready ended search before readyok",
        &[
            POSITION_A,
            INFINITE,
            READY,
            best_move_report(A),
            MOVE_A,
            READY_OK,
            QUIT,
        ],
    );
    rejects(
        6,
        "isready released infinite search after readyok",
        &[
            POSITION_A,
            INFINITE,
            READY,
            READY_OK,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
    rejects(6, "missing idle readyok", &[READY, QUIT]);
}

#[test]
fn rule_7_earlier_command_responses_precede_readyok() {
    accepts(&[
        POSITION_A,
        INFINITE,
        POSITION_B,
        READY,
        REJECT_POSITION,
        READY_OK,
        finished_depth(),
        INFO_A,
        STOP,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    accepts(&[
        POSITION_A,
        INFINITE,
        POSITION_B,
        REJECT_POSITION,
        finished_depth(),
        INFO_A,
        READY,
        READY_OK,
        STOP,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    rejects(
        7,
        "readyok overtook rejection",
        &[
            POSITION_A,
            INFINITE,
            POSITION_B,
            READY,
            READY_OK,
            REJECT_POSITION,
            STOP,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
}

#[test]
fn rule_8_reject_replacements_only_before_stop() {
    for (command, diagnostic) in [(POSITION_B, REJECT_POSITION), (GO, REJECT_GO)] {
        accepts(&[
            POSITION_A,
            INFINITE,
            command.clone(),
            diagnostic.clone(),
            best_move_report(A),
            STOP,
            MOVE_A,
            GO,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
        accepts(&[
            POSITION_A,
            INFINITE,
            best_move_report(A),
            command,
            diagnostic,
            STOP,
            MOVE_A,
            GO,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
    }
    accepts(&[
        POSITION_A,
        GO,
        POSITION_B,
        REJECT_POSITION,
        GO,
        REJECT_GO,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    accepts(&[
        POSITION_A,
        GO,
        best_move_report(A),
        POSITION_B,
        GO,
        MOVE_A,
        best_move_report(B),
        MOVE_B,
        QUIT,
    ]);
    accepts(&[
        POSITION_A,
        INFINITE,
        STOP,
        POSITION_B,
        GO,
        best_move_report(A),
        MOVE_A,
        best_move_report(B),
        MOVE_B,
        QUIT,
    ]);
    accepts(&[
        POSITION_A,
        INFINITE,
        best_move_report(A),
        STOP,
        POSITION_B,
        GO,
        MOVE_A,
        best_move_report(B),
        MOVE_B,
        QUIT,
    ]);

    rejects(
        8,
        "rejected position took effect in the next search",
        &[
            POSITION_A,
            INFINITE,
            POSITION_B,
            REJECT_POSITION,
            best_move_report(A),
            STOP,
            MOVE_A,
            GO,
            best_move_report(B),
            MOVE_B,
            QUIT,
        ],
    );
    rejects(
        8,
        "rejected go started another search",
        &[
            POSITION_A,
            INFINITE,
            GO,
            REJECT_GO,
            best_move_report(A),
            STOP,
            MOVE_A,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
    rejects(
        8,
        "position and go sent after stop were rejected",
        &[
            POSITION_A,
            INFINITE,
            STOP,
            POSITION_B,
            GO,
            REJECT_POSITION,
            REJECT_GO,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
    rejects(
        8,
        "go sent after stop was rejected",
        &[
            POSITION_A,
            INFINITE,
            STOP,
            POSITION_B,
            GO,
            best_move_report(A),
            MOVE_A,
            REJECT_GO,
            QUIT,
        ],
    );
}

#[test]
fn rule_9_quit_and_end_of_input_release_the_move_then_exit() {
    for exit in [QUIT, EndOfInput] {
        accepts(&[
            POSITION_A,
            INFINITE,
            best_move_report(A),
            exit.clone(),
            MOVE_A,
        ]);
        accepts(&[
            POSITION_A,
            INFINITE,
            exit.clone(),
            best_move_report(A),
            MOVE_A,
        ]);
        accepts(&[POSITION_A, GO, exit.clone(), best_move_report(A), MOVE_A]);
        accepts(&[POSITION_A, GO, best_move_report(A), exit.clone(), MOVE_A]);
        accepts(&[
            POSITION_A,
            GO,
            STOP,
            exit.clone(),
            best_move_report(A),
            MOVE_A,
        ]);
        accepts(std::slice::from_ref(&exit));
        rejects(
            9,
            "exit omitted bestmove",
            &[POSITION_A, GO, exit.clone(), best_move_report(A)],
        );
        rejects(
            9,
            "output after exit bestmove",
            &[
                POSITION_A,
                INFINITE,
                best_move_report(A),
                exit,
                MOVE_A,
                READY_OK,
            ],
        );
    }
}

#[test]
fn rule_10_responses_are_whole_lines() {
    let mut record = vec![Command("uci")];
    record.extend(uci_response(false));
    record.extend([READY, READY_OK, QUIT]);
    accepts(&record);
    rejects(10, "missing newline", &[READY, Response("readyok"), QUIT]);
    rejects(
        10,
        "two responses in one line",
        &[
            POSITION_A,
            GO,
            READY,
            best_move_report(A),
            Response("bestmove h8g8readyok\n"),
            QUIT,
        ],
    );
    rejects(
        10,
        "two responses in one event",
        &[READY, READY, Response("readyok\nreadyok\n"), QUIT],
    );
}

#[test]
fn commands_after_exit_are_ignored() {
    for exit in [QUIT, EndOfInput] {
        accepts(&[
            POSITION_A,
            GO,
            best_move_report(A),
            exit.clone(),
            READY,
            MOVE_A,
        ]);
        for go in [GO, INFINITE] {
            accepts(&[
                POSITION_A,
                go,
                STOP,
                exit.clone(),
                READY,
                best_move_report(A),
                MOVE_A,
            ]);
        }
        accepts(&[exit, READY, GO, POSITION_B]);
    }
}

#[test]
fn invalid_idle_position_is_reported() {
    for (command, diagnostic) in [
        (
            Command("position fen 8/8/8/8/8/8/8/8 w - - 0 1"),
            Response("info string position rejected: invalid FEN: no king\n"),
        ),
        (
            Command("position startpos moves e2e5"),
            Response("info string position rejected: illegal UCI move e2e5\n"),
        ),
    ] {
        accepts(&[command.clone(), diagnostic.clone(), READY, READY_OK, QUIT]);
        accepts(&[command.clone(), READY, diagnostic.clone(), READY_OK, QUIT]);
        accepts(&[
            STOP,
            command.clone(),
            READY,
            diagnostic.clone(),
            READY_OK,
            QUIT,
        ]);
        accepts(&[STOP, READY, command, READY_OK, diagnostic, QUIT]);
    }
}

#[test]
fn readiness_uses_stockfish_whitespace() {
    accepts(&[Command("isready\u{a0}x"), QUIT]);
    for command in [
        "isready\tx",
        "isready\tisready",
        "isready\x0bx",
        "isready\x0bisready",
    ] {
        accepts(&[Command(command), READY_OK, QUIT]);
    }
}

#[test]
fn deferred_readiness_uses_stockfish_whitespace() {
    rejects(
        6,
        "a deferred isready with a vertical tab requires readyok",
        &[GO, STOP, Command("isready\x0bx"), QUIT],
    );
    rejects(
        8,
        "a deferred quit with a vertical tab hides later readiness",
        &[GO, STOP, Command("quit\x0bx"), Command("isready\tx")],
    );
}

#[test]
fn readiness_after_an_unknown_prefix() {
    let ready = Command("stop\u{a0}x isready");
    rejects(
        6,
        "missing readyok after an unknown prefix",
        &[ready.clone(), QUIT],
    );
    accepts(&[ready, READY_OK, QUIT]);
    for ignored in ["setoption", "debug", "ponderhit", "register", "ucinewgame"] {
        let command = format!("stop\u{a0}x {ignored} isready");
        accepts(&[Command(&command), QUIT]);
    }
}

#[test]
fn deferred_readiness_after_an_unknown_prefix() {
    let ready = Command("stop\u{a0}x isready");
    rejects(
        6,
        "missing deferred readiness behind stop",
        &[POSITION_A, GO, STOP, ready.clone(), QUIT],
    );
    rejects(
        6,
        "missing deferred readyok after bestmove",
        &[
            POSITION_A,
            GO,
            STOP,
            ready.clone(),
            best_move_report(A),
            MOVE_A,
            QUIT,
        ],
    );
    accepts(&[
        POSITION_A,
        GO,
        STOP,
        ready,
        best_move_report(A),
        MOVE_A,
        READY_OK,
        QUIT,
    ]);
}

#[test]
fn deferred_quit_after_an_unknown_prefix() {
    let quit = Command("stop\u{a0}x quit");
    rejects(
        8,
        "missing bestmove when a deferred quit hides later readiness",
        &[POSITION_A, GO, STOP, quit.clone(), READY],
    );
    let mut record = vec![
        POSITION_A,
        GO,
        STOP,
        quit,
        READY,
        best_move_report(A),
        MOVE_A,
    ];
    accepts(&record);
    record.push(READY_OK);
    rejects(9, "unsolicited readyok after a deferred quit", &record);
}

#[test]
fn a_joined_en_passant_field_is_rejected_by_the_session_checker() {
    for command in [
        "position fen 4k3/8/8/8/8/8/8/4K2R w K -\u{a0}0 1",
        "position fen 4k3/8/8/8/8/8/8/4K2R w K -\u{a0}7 42",
    ] {
        accepts(&[
            POSITION_A,
            Command(command),
            Response("info string position rejected: invalid FEN: invalid en passant square\n"),
            GO,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
    }
}

#[test]
fn the_session_checker_rejects_promoted_piece_markers() {
    // Stockfish 19 rejects these boards (fisher-2ou).
    for fen in [
        "4k3/8/8/8/8/8/8/4K2R~ w K - 0 1",
        "4k3/8/8/8/8/8/8/R~3K3 w Q - 0 1",
    ] {
        check_fen_board_rejection(fen);
    }
}

#[test]
fn the_session_checker_rejects_more_than_eight_pawns_of_a_color() {
    // Stockfish 19 rejects these boards and accepts the control (fisher-2ou).
    for fen in [
        "4k3/8/8/8/8/P7/PPPPPPPP/4K2R w K - 0 1",
        "4k3/pppppppp/p7/8/8/8/8/4K3 b - - 0 1",
    ] {
        check_fen_board_rejection(fen);
    }
    accepts(&[
        Command("position fen 4k3/8/8/8/8/8/PPPPPPPP/4K2R w K - 0 1"),
        READY,
        READY_OK,
        QUIT,
    ]);
}

#[test]
fn the_session_checker_matches_staged_fen_verdicts() -> Result<(), String> {
    let verdicts = include_str!("../../../verification/expectations/fen-verdicts/verdicts.tsv");
    for line in verdicts.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        let [id, verdict, _rule, fen] = fields.as_slice() else {
            return Err(format!("malformed FEN verdict: {line}"));
        };
        match *verdict {
            "accept" => {
                let command = format!("position fen {fen}");
                let record = [Command(&command), READY, READY_OK, QUIT];
                assert_eq!(check(&record), Ok(()), "{id}: {fen}");
            }
            "reject" => check_fen_board_rejection(fen),
            _ => return Err(format!("unknown FEN verdict: {line}")),
        }
    }
    Ok(())
}

const FEN_PILOT_COMMANDS: &str =
    include_str!("../../../verification/expectations/fen-pilot/commands.tsv");

#[test]
fn the_session_checker_matches_staged_fen_pilot_commands() -> Result<(), String> {
    let mut mismatches = Vec::new();
    for line in FEN_PILOT_COMMANDS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, _ticket, verdict, _source, command, fen] = fields.as_slice() else {
            return Err(format!("malformed FEN pilot command: {line}"));
        };
        let command = command.replace("\\t", "\t");
        let result = match *verdict {
            "accept" => check(&[Command(&command), READY, READY_OK, QUIT]),
            "reject" => check(&[
                POSITION_A,
                Command(&command),
                READY,
                Response("info string position rejected: invalid position\n"),
                READY_OK,
                GO,
                best_move_report(A),
                MOVE_A,
                QUIT,
            ]),
            _ => return Err(format!("unknown FEN pilot verdict: {line}")),
        };
        let expected =
            (*verdict == "accept").then(|| fen.split(' ').take(4).collect::<Vec<_>>().join(" "));
        let mut words = session_rules::command_tokens(&command);
        assert_eq!(words.next(), Some("position"), "{id}");
        let actual = session_rules::position(words).map(|position| {
            let fen = Fen::from_position(&position, EnPassantMode::Legal).to_string();
            fen.split(' ').take(4).collect::<Vec<_>>().join(" ")
        });
        if result.is_err() || actual != expected {
            mismatches.push(format!(
                "{id}: expected {verdict} {expected:?}, got {result:?} and {actual:?}"
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    Ok(())
}

fn check_fen_board_rejection(fen: &str) {
    let command = format!("position fen {fen}");
    accepts(&[
        POSITION_A,
        Command(&command),
        READY,
        Response("info string position rejected: invalid FEN\n"),
        READY_OK,
        GO,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    rejects(
        7,
        "missing position rejection",
        &[POSITION_A, Command(&command), READY, READY_OK, QUIT],
    );
}

#[test]
fn kingside_castling_spellings_agree_with_the_session_checker() -> io::Result<()> {
    // Stockfish 19 printed these positions for all three fields in fisher-4h7.
    for field in ["K", "KK", "H"] {
        let bare = format!("position fen 4k3/8/8/8/8/8/8/4K2R w {field} - 0 1");
        for (command, expected_fen, from, to) in [
            (bare.clone(), "4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1", "g1"),
            (
                format!("{bare} moves e1g1"),
                "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
                "e8",
                "d8",
            ),
        ] {
            let expected = rules::Position::from_fen(expected_fen).map_err(io::Error::other)?;
            let movement = rules::Square::parse(from)
                .zip(rules::Square::parse(to))
                .and_then(|(from, to)| expected.legal_move(from, to, None))
                .ok_or_else(|| {
                    io::Error::other("expected a legal move in the reference position")
                })?;
            let input = format!("{command}\ngo\nquit\n");
            let mut output = Vec::new();
            let searched = command.clone();
            uci::run_session(
                io::Cursor::new(input),
                &mut output,
                "test",
                move |_, request, send| {
                    assert_eq!(request.position.to_fen(), expected_fen, "{searched}");
                    send(reported_best_move(Some(movement)), 0);
                    Ok(())
                },
            )?;
            let text = std::str::from_utf8(&output).map_err(io::Error::other)?;
            let mut record = [
                Command(&command),
                GO,
                QUIT,
                Report(reported_best_move(Some(movement))),
                Response(text),
            ];
            accepts(&record);
            record[4] = Response("bestmove 0000\n");
            rejects(5, "a null move with legal moves available", &record);
        }
    }
    Ok(())
}

#[test]
fn the_session_checker_requires_rejections_for_other_castling_fields() -> io::Result<()> {
    for fen in [
        "4k3/8/8/8/8/8/8/4K2R w KKK - 0 1",
        "4k3/8/8/8/8/8/8/4K2R w Kk - 0 1",
        "4k2r/8/8/8/8/8/8/4K2R w KKk - 0 1",
        "4k2r/8/8/8/8/8/8/4K2R w kk - 0 1",
        "4k2r/8/8/8/8/8/8/4K2R w h - 0 1",
        "4k3/8/8/8/8/8/8/R3K2R w A - 0 1",
        "r3k3/8/8/8/8/8/8/4K2R w a - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w KQkqq - 0 1",
    ] {
        check_rejected_castling_fen(fen, None)?;
    }
    for field in ["HH", "KH", "HK", "HQ", "KKQ"] {
        check_rejected_castling_fen(&format!("4k3/8/8/8/8/8/8/R3K2R w {field} - 0 1"), None)?;
    }
    Ok(())
}

#[test]
fn the_session_checker_accepts_distinct_standard_castling_letters() {
    accepts(&[
        Command("position fen 4k2r/8/8/8/8/8/8/4K2R w Kk - 0 1"),
        Command("position fen r3k2r/8/8/8/8/8/8/R3K2R w qkQK - 0 1"),
        READY,
        READY_OK,
        QUIT,
    ]);
}

#[test]
fn malformed_fens_with_castling_aliases_keep_the_previous_position() -> io::Result<()> {
    for (field, castling_error) in [
        ("KK", "castling rights must not contain duplicates"),
        ("H", "castling rights must use K, Q, k, q, or -"),
    ] {
        for (fen, diagnostic) in [
            (
                format!("4k3/8/8/8/8/8/8/4K2R w {field} z9 0 1"),
                "invalid en passant square",
            ),
            (
                format!("4k3/8/8/8/8/8/8/4K2R w {field} - x 1"),
                "halfmove clock must be an unsigned decimal integer",
            ),
            (
                format!("4k3/8/8/8/8/8/8/4K2R w {field} - 0 0"),
                "fullmove number must be a positive decimal integer",
            ),
            (
                format!("4k3/8/8/8/8/8/8/4K3 w {field} - 0 1"),
                castling_error,
            ),
            (
                format!("4k3/8/8/8/8/8/8/3K3R w {field} - 0 1"),
                castling_error,
            ),
        ] {
            check_rejected_castling_fen(&fen, Some(diagnostic))?;
        }
    }
    Ok(())
}

fn check_rejected_castling_fen(fen: &str, expected_diagnostic: Option<&str>) -> io::Result<()> {
    for moves in ["", " moves e1g1"] {
        let command = format!("position fen {fen}{moves}");
        let input = format!("position fen {A}\n{command}\nisready\ngo\nquit\n");
        let mut output = Vec::new();
        let movement = forced_move(A);
        uci::run_session(
            io::Cursor::new(input),
            &mut output,
            "test",
            move |_, request, send| {
                assert_eq!(request.position.to_fen(), A);
                send(reported_best_move(Some(movement)), 0);
                Ok(())
            },
        )?;
        let text = std::str::from_utf8(&output).map_err(io::Error::other)?;
        let lines: Vec<_> = text.split_inclusive('\n').collect();
        let [diagnostic, ready, bestmove] = lines[..] else {
            return Err(io::Error::other(format!(
                "{command}: expected three responses, got {text:?}"
            )));
        };
        let cause = diagnostic
            .strip_prefix("info string position rejected: invalid FEN: ")
            .and_then(|cause| cause.strip_suffix('\n'));
        assert!(cause.is_some(), "{command}: {diagnostic}");
        if let Some(expected) = expected_diagnostic {
            assert_eq!(cause, Some(expected), "{command}");
        }
        accepts(&[
            POSITION_A,
            Command(&command),
            READY,
            GO,
            QUIT,
            best_move_report(A),
            Response(diagnostic),
            Response(ready),
            Response(bestmove),
        ]);
        rejects(
            7,
            "missing position rejection",
            &[POSITION_A, Command(&command), READY, Response(ready), QUIT],
        );
    }
    Ok(())
}

#[test]
fn readiness_on_either_side_of_finite_bestmove() {
    accepts(&[
        POSITION_A,
        GO,
        best_move_report(A),
        READY,
        READY_OK,
        MOVE_A,
        QUIT,
    ]);
    accepts(&[
        POSITION_A,
        GO,
        best_move_report(A),
        READY,
        MOVE_A,
        READY_OK,
        QUIT,
    ]);
    rejects(
        6,
        "isready before finite BestMove must be answered before bestmove",
        &[
            POSITION_A,
            GO,
            READY,
            best_move_report(A),
            MOVE_A,
            READY_OK,
            QUIT,
        ],
    );
}

#[test]
fn replacements_on_either_side_of_finite_bestmove() {
    for (command, diagnostic) in [(POSITION_B, REJECT_POSITION), (GO, REJECT_GO)] {
        accepts(&[
            POSITION_A,
            GO,
            best_move_report(A),
            command,
            diagnostic,
            MOVE_A,
            QUIT,
        ]);
    }
    accepts(&[
        POSITION_A,
        GO,
        best_move_report(A),
        MOVE_A,
        POSITION_B,
        GO,
        best_move_report(B),
        MOVE_B,
        QUIT,
    ]);
}

#[test]
fn fen_fields_end_before_the_move_list() {
    for position in [
        "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - moves e2e4",
        "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 moves e2e4",
        "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 moves e2e4",
    ] {
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        let movement = rules::Position::from_fen(after_e4)
            .ok()
            .and_then(|position| {
                position.legal_moves().into_iter().find(|movement| {
                    movement.from().to_string() == "e7" && movement.to().to_string() == "e5"
                })
            });
        assert!(movement.is_some());
        accepts(&[
            Command(position),
            GO,
            Report(reported_best_move(movement)),
            Response("bestmove e7e5\n"),
            QUIT,
        ]);
    }
}

#[test]
fn fen_clocks_follow_the_engines_existing_decimal_rules() -> io::Result<()> {
    // Expected acceptance comes from the engine's existing behavior at dec2a5c.
    let fen = "7k/8/5K2/6Q1/8/8/8/8 w - -";
    for (clocks, accepted) in [
        ("", true),
        (" 0", true),
        (" 00017 0001", true),
        (" 4294967296 4294967296", true),
        (" 18446744073709551615 18446744073709551615", true),
        (" 3+3", false),
        (" 3+3 1", false),
        (" 0 3+3", false),
        (" banana", false),
        (" banana 1", false),
        (" 0 banana", false),
        (" ١ 1", false),
        (" 3_3 1", false),
        (" +3", false),
        (" +3 1", false),
        (" 0 +3", false),
        (" -1", false),
        (" -1 1", false),
        (" 0 -1", false),
        (" 18446744073709551616", false),
        (" 18446744073709551616 1", false),
        (" 0 18446744073709551616", false),
        (" 0 0", false),
        (" 0 1 extra", true), // aii-seven-fields-extra
    ] {
        let command = format!("position fen {fen}{clocks}");
        let input = format!("{command}\nisready\nquit\n").into_bytes();
        let mut output = Vec::new();
        uci::run_session(
            io::Cursor::new(input),
            &mut output,
            "test",
            |_, _, _| Ok(()),
        )?;
        let output = String::from_utf8(output).map_err(io::Error::other)?;
        assert_eq!(output == "readyok\n", accepted, "{command}: {output:?}");
        if accepted {
            accepts(&[Command(&command), READY, READY_OK, QUIT]);
        } else {
            assert!(
                output.starts_with("info string position rejected: invalid FEN: "),
                "{command}: {output:?}"
            );
            let diagnostic = output.lines().next().unwrap_or_default();
            let diagnostic = format!("{diagnostic}\n");
            accepts(&[
                Command(&command),
                Response(&diagnostic),
                READY,
                READY_OK,
                QUIT,
            ]);
        }
    }
    Ok(())
}

// D46 and fisher-8hc answer 4 specify the MultiPV command responses.
const SET_MULTIPV: Event<'_> = Command("setoption name mUlTiPv value 2");
const ZERO_MULTIPV: Event<'_> = Command("setoption name MultiPV value 0");
const UNKNOWN_OPTION: Event<'_> = Command("setoption name Path value stop");
const REJECT_SETOPTION: Event<'_> = Response("info string setoption rejected: waiting for stop\n");
const INVALID_MULTIPV: Event<'_> =
    Response("info string setoption rejected: MultiPV requires an integer from 1 to 255\n");

#[test]
fn multipv_setoption_uses_stockfish_whitespace() {
    for command in [
        "setoption name MultiPV value 2",
        "setoption name MultiPV value\t2",
        "setoption name MultiPV value\x0b2",
    ] {
        // While searching the checker must recognize the option and
        // require the busy diagnostic. While idle a good value is silent.
        accepts(&[
            POSITION_A,
            GO,
            Command(command),
            REJECT_SETOPTION,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
        accepts(&[Command(command), READY, READY_OK, QUIT]);
    }
    let malformed = Command("setoption name MultiPV value \u{a0}2");
    accepts(&[malformed.clone(), INVALID_MULTIPV, READY, READY_OK, QUIT]);
    rejects(
        7,
        "the joined value requires a diagnostic",
        &[malformed, READY, READY_OK, QUIT],
    );
}

#[test]
fn setoption_consumes_any_token_in_the_name_position() {
    // Use the accepted commands from verification/expectations/uci/sessions/setoption-name/.
    // The busy diagnostic distinguishes a declared option from one the
    // checker ignored. An idle valid command is silent in either case.
    for command in [
        "setoption foo MultiPV value 2",
        "setoption \u{a0}name MultiPV value 2",
        "setoption value MultiPV value 2",
    ] {
        accepts(&[
            POSITION_A,
            GO,
            Command(command),
            REJECT_SETOPTION,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
        rejects(
            7,
            command,
            &[
                POSITION_A,
                GO,
                Command(command),
                READY,
                READY_OK,
                best_move_report(A),
                MOVE_A,
                QUIT,
            ],
        );
    }
    // With no word before MultiPV, the declared name is absent even while busy.
    accepts(&[
        POSITION_A,
        GO,
        Command("setoption MultiPV value 2"),
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
}

#[test]
fn setoption_diagnostics_require_the_matching_command_and_state() {
    for (name, record) in [
        (
            "busy rejection while idle",
            [SET_MULTIPV, REJECT_SETOPTION, QUIT],
        ),
        (
            "bad-value diagnostic for a good value",
            [SET_MULTIPV, INVALID_MULTIPV, QUIT],
        ),
        (
            "diagnostic for an undeclared option",
            [UNKNOWN_OPTION, INVALID_MULTIPV, QUIT],
        ),
    ] {
        rejects(10, name, &record);
    }
}

#[test]
fn setoption_diagnostics_must_precede_readyok() {
    rejects(
        7,
        "missing diagnostic for value 0",
        &[ZERO_MULTIPV, READY, READY_OK, QUIT],
    );
    for (name, record) in [
        (
            "missing rejection while searching",
            vec![
                POSITION_A,
                INFINITE,
                SET_MULTIPV,
                READY,
                READY_OK,
                STOP,
                best_move_report(A),
                MOVE_A,
                QUIT,
            ],
        ),
        (
            "missing rejection while holding the move",
            vec![
                POSITION_A,
                INFINITE,
                best_move_report(A),
                SET_MULTIPV,
                READY,
                READY_OK,
                STOP,
                MOVE_A,
                QUIT,
            ],
        ),
    ] {
        rejects(7, name, &record);
    }
}

#[test]
fn multipv_session_record_requires_exactly_the_reported_variations() {
    let pawn_move = |target| {
        rules::Position::starting()
            .legal_moves()
            .into_iter()
            .find(|movement| movement.to().to_string() == target)
    };
    let best_move = pawn_move("e4");
    let report = Report(SearchReport::FinishedDepth(FinishedDepth {
        depth: 1,
        selective_depth: 1,
        nodes: 20,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations: vec![
            (Score::Centipawns(0), best_move.into_iter().collect()),
            (Score::Centipawns(0), pawn_move("d4").into_iter().collect()),
        ],
    }));
    let first = Response(
        "info depth 1 seldepth 1 multipv 1 score cp 0 nodes 20 nps 20000 time 1 pv e2e4\n",
    );
    let second = Response(
        "info depth 1 seldepth 1 multipv 2 score cp 0 nodes 20 nps 20000 time 1 pv d2d4\n",
    );
    let extra = Response(
        "info depth 1 seldepth 1 multipv 3 score cp 0 nodes 20 nps 20000 time 1 pv g1f3\n",
    );
    let best_move = Report(reported_best_move(best_move));
    let bestmove = Response("bestmove e2e4\n");

    let record = |variations: &[Event<'static>]| {
        let mut events = vec![
            SET_MULTIPV,
            ZERO_MULTIPV,
            INVALID_MULTIPV,
            INFINITE,
            report.clone(),
        ];
        events.extend_from_slice(variations);
        events.extend([
            best_move.clone(),
            UNKNOWN_OPTION,
            SET_MULTIPV,
            REJECT_SETOPTION,
            STOP,
            bestmove.clone(),
            QUIT,
        ]);
        events
    };
    accepts(&record(&[first.clone(), second.clone()]));
    rejects(
        3,
        "bestmove before variation 2",
        &record(std::slice::from_ref(&first)),
    );
    rejects(
        3,
        "unreported variation 3",
        &record(&[first, second, extra]),
    );
}

#[test]
fn session_record_rejects_a_searched_depth_without_a_variation() {
    for variations in [Vec::new(), vec![(Score::Centipawns(-900), Vec::new())]] {
        let depth = Report(SearchReport::FinishedDepth(FinishedDepth {
            depth: 1,
            selective_depth: 1,
            nodes: 1,
            elapsed: Duration::from_millis(1),
            terminal_score: None,
            variations,
        }));
        rejects(3, "invalid searched depth report", &[POSITION_A, GO, depth]);
    }
}

#[test]
fn command_responses_precede_bestmove() {
    for (rule, name, record) in [
        (
            8,
            "B1: late rejection for position recorded after BestMove",
            vec![
                POSITION_A,
                GO,
                best_move_report(A),
                POSITION_B,
                MOVE_A,
                REJECT_POSITION,
                QUIT,
            ],
        ),
        (
            8,
            "B2: rejection for position recorded after bestmove",
            vec![
                POSITION_A,
                GO,
                best_move_report(A),
                MOVE_A,
                POSITION_B,
                REJECT_POSITION,
                QUIT,
            ],
        ),
        (
            8,
            "B3: late rejection for position recorded before BestMove",
            vec![
                POSITION_A,
                GO,
                POSITION_B,
                best_move_report(A),
                MOVE_A,
                REJECT_POSITION,
                QUIT,
            ],
        ),
        (
            8,
            "B4: late rejection for position recorded before stop",
            vec![
                POSITION_A,
                INFINITE,
                POSITION_B,
                STOP,
                best_move_report(A),
                MOVE_A,
                REJECT_POSITION,
                QUIT,
            ],
        ),
        (
            6,
            "B5: late readyok for isready recorded before stop",
            vec![
                POSITION_A,
                INFINITE,
                READY,
                STOP,
                best_move_report(A),
                MOVE_A,
                READY_OK,
                QUIT,
            ],
        ),
        (
            8,
            "B6: late rejection for go recorded before stop",
            vec![
                POSITION_A,
                INFINITE,
                GO,
                STOP,
                best_move_report(A),
                MOVE_A,
                REJECT_GO,
                QUIT,
            ],
        ),
        (
            8,
            "B31: late waiting-for-stop rejection for invalid FEN",
            vec![
                POSITION_A,
                GO,
                best_move_report(A),
                INVALID_POSITION,
                MOVE_A,
                REJECT_POSITION,
                QUIT,
            ],
        ),
    ] {
        rejects(rule, name, &record);
    }
    for exit in [QUIT, EndOfInput] {
        rejects(
            6,
            "exit bestmove overtook readyok for an earlier isready",
            &[
                POSITION_A,
                INFINITE,
                READY,
                exit,
                best_move_report(A),
                MOVE_A,
                READY_OK,
            ],
        );
    }
}

// fisher-2ha.1 (D108): histories with go ponder and ponderhit, written
// from fisher-8ie rules 2 (as amended), 11 and 12, and from rules 1, 3, 8
// and 9 applied to pondering. The first rejection in
// rule_2_go_ponder_holds_its_move is the planted fault of D108.
#[test]
fn rule_2_go_ponder_holds_its_move() {
    for release in [PONDERHIT, STOP] {
        accepts(&[
            POSITION_A,
            PONDER,
            best_move_report(A),
            READY,
            READY_OK,
            release,
            MOVE_A,
            QUIT,
        ]);
    }
    for exit in [QUIT, EndOfInput] {
        accepts(&[POSITION_A, PONDER, best_move_report(A), exit, MOVE_A]);
    }
    accepts(&[
        POSITION_A,
        Command("go ponder depth 2 movetime 1"),
        PONDERHIT,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    let (depth_1, info_1) = depth_at_a(1);
    let (depth_2, info_2) = depth_at_a(2);
    rejects(
        2,
        "a limit reached while pondering released the move (D108)",
        &[
            POSITION_A,
            Command("go ponder depth 2"),
            depth_1,
            depth_2,
            best_move_report(A),
            Response(info_1.as_str()),
            Response(info_2.as_str()),
            MOVE_A,
            PONDERHIT,
            QUIT,
        ],
    );
    rejects(
        2,
        "isready answered after an early release while pondering",
        &[
            POSITION_A,
            PONDER,
            best_move_report(A),
            READY,
            MOVE_A,
            READY_OK,
            PONDERHIT,
            QUIT,
        ],
    );

    let terminal = Command("position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1");
    let null = Response("bestmove 0000\n");
    accepts(&[
        terminal.clone(),
        PONDER,
        Report(reported_best_move(None)),
        READY,
        READY_OK,
        PONDERHIT,
        null.clone(),
        QUIT,
    ]);
    rejects(
        2,
        "go ponder released 0000 at once",
        &[
            terminal,
            PONDER,
            Report(reported_best_move(None)),
            null,
            PONDERHIT,
            QUIT,
        ],
    );
}

#[test]
fn rule_11_ponderhit_makes_the_search_its_go() {
    // After ponderhit the held move of a finite go is released, and later
    // commands may be handled on either side of its bestmove.
    for order in [[READY_OK, MOVE_A], [MOVE_A, READY_OK]] {
        let mut record = vec![POSITION_A, PONDER, best_move_report(A), PONDERHIT, READY];
        record.extend(order);
        record.push(QUIT);
        accepts(&record);
    }
    // A ponderhit before the work ends leaves the search of a finite go.
    accepts(&[
        POSITION_A,
        PONDER,
        PONDERHIT,
        READY,
        READY_OK,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    rejects(
        6,
        "isready before finite BestMove must be answered before bestmove",
        &[
            POSITION_A,
            PONDER,
            PONDERHIT,
            READY,
            best_move_report(A),
            MOVE_A,
            READY_OK,
            QUIT,
        ],
    );
    // With infinite the move stays held until stop.
    accepts(&[
        POSITION_A,
        PONDER_INFINITE,
        best_move_report(A),
        PONDERHIT,
        READY,
        READY_OK,
        STOP,
        MOVE_A,
        QUIT,
    ]);
    rejects(
        11,
        "ponderhit released go ponder infinite",
        &[
            POSITION_A,
            PONDER_INFINITE,
            best_move_report(A),
            PONDERHIT,
            MOVE_A,
            STOP,
            QUIT,
        ],
    );
    rejects(
        11,
        "a second ponderhit released go ponder infinite",
        &[
            POSITION_A,
            PONDER_INFINITE,
            PONDERHIT,
            best_move_report(A),
            PONDERHIT,
            MOVE_A,
            STOP,
            QUIT,
        ],
    );
}

#[test]
fn rule_12_ponderhit_without_pondering_changes_nothing() {
    accepts(&[PONDERHIT, READY, READY_OK, QUIT]);
    accepts(&[Command("ponderhit isready"), QUIT]);
    rejects(
        12,
        "idle ponderhit wrote a diagnostic",
        &[
            PONDERHIT,
            Response("info string ponderhit ignored\n"),
            READY,
            READY_OK,
            QUIT,
        ],
    );
    rejects(
        12,
        "idle ponderhit repeated the last bestmove",
        &[
            POSITION_A,
            GO,
            best_move_report(A),
            MOVE_A,
            PONDERHIT,
            MOVE_A,
            QUIT,
        ],
    );
    accepts(&[
        POSITION_A,
        INFINITE,
        best_move_report(A),
        PONDERHIT,
        READY,
        READY_OK,
        STOP,
        MOVE_A,
        QUIT,
    ]);
    rejects(
        12,
        "ponderhit released go infinite",
        &[
            POSITION_A,
            INFINITE,
            best_move_report(A),
            PONDERHIT,
            MOVE_A,
            STOP,
            QUIT,
        ],
    );
    accepts(&[
        POSITION_A,
        Command("go nodes 1"),
        PONDERHIT,
        READY,
        READY_OK,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
    // Two ponderhits: the second finds no pondering.
    accepts(&[
        POSITION_A,
        PONDER,
        best_move_report(A),
        PONDERHIT,
        PONDERHIT,
        MOVE_A,
        READY,
        READY_OK,
        QUIT,
    ]);
    rejects(
        12,
        "the second ponderhit found no pondering and released the move again",
        &[
            POSITION_A,
            PONDER,
            best_move_report(A),
            PONDERHIT,
            MOVE_A,
            PONDERHIT,
            MOVE_A,
            QUIT,
        ],
    );
}

/// A finished depth at A whose variation 1 is the forced move alone, and
/// the `info` line the session writes for it.
fn depth_at_a(depth: u8) -> (Event<'static>, String) {
    let report = Report(SearchReport::FinishedDepth(FinishedDepth {
        depth,
        selective_depth: 1,
        nodes: 1,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations: vec![(Score::Centipawns(-900), vec![forced_move(A)])],
    }));
    let info = format!(
        "info depth {depth} seldepth 1 multipv 1 score cp -900 nodes 1 nps 1000 time 1 pv h8g8\n"
    );
    (report, info)
}

/// A search under `go` at `position` in which depth 1 finishes, then the
/// `middle` commands, then the rest of the `finished` depths, `BestMove`
/// at the position's forced move, the `info` lines and `bestmove h8g8`.
fn ponderhit_record<'a>(
    depths: &'a [(Event<'static>, String)],
    (position, fen): (Event<'static>, &str),
    go: &'static str,
    finished: usize,
    middle: &[Event<'static>],
) -> Vec<Event<'a>> {
    let mut record = vec![position, Command(go)];
    let mut reports = depths
        .iter()
        .take(finished)
        .map(|(report, _)| report.clone());
    record.extend(reports.next());
    record.extend_from_slice(middle);
    record.extend(reports);
    record.push(best_move_report(fen));
    let infos = depths.iter().take(finished);
    record.extend(infos.map(|(_, info)| Response(info.as_str())));
    record.extend([MOVE_A, QUIT]);
    record
}

// Rule 11 (D107): after ponderhit the search is the one its go would have
// been, so `go ponder depth 4` still searches to depth 4. A session that
// treats ponderhit as stop releases the move of the depth it had finished.
// Rule 12: a ponderhit with no pondering does not end a finite search.
// The checker sees this only when the go has a depth that no other limit
// can end sooner (the next test).
// A depth above 255 asks for the depth cap of 255 plies (fisher-r6y D23):
// the reported depth is a u8, so no search can finish depth 256.
#[test]
fn ponderhit_does_not_cut_a_finite_search_short() {
    let depths: Vec<_> = (1..=u8::MAX).map(depth_at_a).collect();
    let record = |go, finished, middle: &[Event<'static>]| {
        ponderhit_record(&depths, (POSITION_A, A), go, finished, middle)
    };
    accepts(&record("go ponder depth 4", 4, &[PONDERHIT]));
    accepts(&record("go ponder depth 256", 255, &[PONDERHIT]));
    accepts(&record("go depth 256", 255, &[PONDERHIT]));
    // A parameter's value is the next token (UCI, go): here `depth` has
    // none, `ponder` is read as itself and the stray 256 is ignored, so the
    // go has no depth to hold the search to.
    accepts(&record("go depth ponder 256", 4, &[PONDERHIT]));
    rejects(
        11,
        "ponderhit acted as stop on go depth 256 ponder",
        &record("go depth 256 ponder", 1, &[PONDERHIT]),
    );
    rejects(
        11,
        "ponderhit acted as stop on go ponder depth 256",
        &record("go ponder depth 256", 254, &[PONDERHIT]),
    );
    accepts(&record("go ponder depth 4", 1, &[PONDERHIT, STOP]));
    accepts(&record("go depth 4", 4, &[PONDERHIT]));
    rejects(
        11,
        "ponderhit acted as stop on go ponder depth 4",
        &record("go ponder depth 4", 1, &[PONDERHIT]),
    );
    rejects(
        12,
        "ponderhit acted as stop on go depth 4",
        &record("go depth 4", 1, &[PONDERHIT]),
    );
}

// White to move, with the same forced move as A: the White king on h8 is in
// check from the queen on h6, and g8 is its one free square.
const W: &str = "7K/8/5k1q/8/8/8/8/8 w - - 0 1";
const POSITION_W: Event<'_> = Command("position fen 7K/8/5k1q/8/8/8/8/8 w - - 0 1");

// Which limits beside a depth can end the search before that depth, so that
// a ponderhit followed by the move of an earlier depth is not proof of a
// fault. An unknown word or an invalid value is ignored (UCI: "If the
// engine or the GUI receives an unknown command or token it should just
// ignore it"); searchmoves takes the moves after it (fisher-7vo), and with no
// legal listed move every legal move is searched; of the clocks only the
// side to move's counts (D51), and an increment alone sets no time (D50);
// mate may end a search early when positive (verification/expectations/pondering/
// README.md, Activation). Of two values for one parameter the later valid
// one counts, as Stockfish 19 reads them.
#[test]
fn ponderhit_is_judged_by_the_limits_that_can_end_a_search() {
    let depths: Vec<_> = (1..=5).map(depth_at_a).collect();
    let record = |go, finished, middle: &[Event<'static>]| {
        ponderhit_record(&depths, (POSITION_A, A), go, finished, middle)
    };
    // Nothing on these lines can end the search before depth 5.
    for (rule, go) in [
        (11, "go depth 5 stray ponder"),
        (11, "go depth 5 nodes bogus ponder"),
        (12, "go depth 5 stray"),
        (11, "go depth 5 depth -1 ponder"),
        (11, "go depth 5 searchmoves e2e4 ponder"),
        (11, "go searchmoves h8g8 ponder depth 5"),
        (11, "go depth 5 winc 10 ponder"),
        (11, "go depth 5 binc 10 movestogo 5 ponder"),
        (11, "go depth 5 wtime 1 ponder"),
        (11, "go depth 5 mate 0 ponder"),
        (11, "go depth 5 mate 2 mate 0 ponder"),
        (11, "go depth 1 depth 5 ponder"),
    ] {
        rejects(rule, go, &record(go, 1, &[PONDERHIT]));
        accepts(&record(go, 5, &[PONDERHIT]));
    }
    // White's clock limits a search with White to move, not Black's.
    let white = |go| ponderhit_record(&depths, (POSITION_W, W), go, 1, &[PONDERHIT]);
    accepts(&white("go depth 5 wtime 1 ponder"));
    accepts(&white("go depth 5 wtime -1 btime 1 binc 10 ponder"));
    rejects(
        11,
        "go depth 5 btime 1 ponder",
        &white("go depth 5 btime 1 ponder"),
    );
    // Each of these can end the search at depth 1, before the ponderhit.
    // `go depth 5 mate 2 ponder` can too, with a qualifying mate (D188):
    // a_centipawn_score_does_not_explain_an_early_end_under_mate.
    for go in [
        "go depth 5 nodes 30 ponder",
        "go depth 5 nodes bogus nodes 30 ponder",
        "go depth 5 movetime 100 ponder",
        "go depth 5 btime 1 ponder",
        "go depth 5 btime 1 btime bogus ponder",
        "go depth 5 depth 1 ponder",
        "go searchmoves h8g8 depth 5 movetime 100 ponder",
    ] {
        accepts(&record(go, 1, &[PONDERHIT]));
    }
    // A limit reached while pondering: the search reports its move, the
    // session holds it, and ponderhit releases it (rules 2 and 11, D112).
    let (depth_1, info_1) = depth_at_a(1);
    let held = |go| {
        vec![
            POSITION_A,
            Command(go),
            depth_1.clone(),
            best_move_report(A),
            PONDERHIT,
            Response(info_1.as_str()),
            MOVE_A,
            QUIT,
        ]
    };
    accepts(&held("go depth 5 nodes 30 ponder"));
    rejects(
        11,
        "go depth 5 nodes bogus ponder",
        &held("go depth 5 nodes bogus ponder"),
    );
    // A clock at zero or below gives no time: the first legal move, no
    // info. While pondering it ends nothing (D112), so the search ends
    // once ponderhit comes, and not before (the next test).
    accepts(&[
        POSITION_A,
        Command("go depth 5 btime -1 ponder"),
        PONDERHIT,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
}

/// `go` at `position`, the `before` events, `BestMove` at the position's
/// forced move, the `after` events, `bestmove h8g8` and quit.
fn ended_record<'a>(
    (position, fen): (Event<'static>, &str),
    go: &'static str,
    before: &[Event<'a>],
    after: &[Event<'a>],
) -> Vec<Event<'a>> {
    let mut record = vec![position, Command(go)];
    record.extend_from_slice(before);
    record.push(best_move_report(fen));
    record.extend_from_slice(after);
    record.extend([MOVE_A, QUIT]);
    record
}

#[test]
fn a_mate_limit_requires_a_finished_depth_before_ponderhit() {
    let go = "go depth 5 mate 2 ponder";
    rejects(
        11,
        go,
        &ended_record((POSITION_A, A), go, &[], &[PONDERHIT]),
    );
}

#[test]
fn a_mate_limit_requires_a_finished_depth_after_ponderhit() {
    let go = "go depth 5 mate 2 ponder";
    rejects(
        11,
        go,
        &ended_record((POSITION_A, A), go, &[PONDERHIT], &[]),
    );
}

#[test]
fn a_mate_limit_requires_a_finished_depth_after_an_ignored_ponderhit() {
    let go = "go depth 5 mate 2";
    rejects(
        12,
        go,
        &ended_record((POSITION_A, A), go, &[PONDERHIT], &[]),
    );
}

// fisher-zqae, staged on 2026-12-13 at 9e7dad8a, before the checker change,
// by a stager who does not implement it. The owner decided the rule in D188
// (fisher-r6y): where a positive `mate N` is the only thing in the record
// that can explain an end before the depth limit, variation 1 of the last
// finished depth must have a mate, for fisher or against it, at most 2N
// plies away, as Stockfish 19 stops (edb0d9d, src/search.cpp lines 549 to
// 552: `VALUE_MATE - std::abs(rootMoves[0].score) <= 2 * limits.mate`).
// Otherwise the end breaks rule 11, or rule 12 after an ignored ponderhit.
// Every other end is judged as before, whatever its score. The scores of
// these records are written into scripted reports and are not chess
// results, except in the last test: Black cannot give mate at A, and the
// checker never compares a score with the position.

/// Staged by fisher-zqae. The implementer sets it to `true` in the commit
/// that makes the checker judge the mate score of an early end under a
/// positive `mate` (D188). Until then each staged record expects the verdict
/// of the checker at 9e7dad8a, which lets a positive `mate` excuse an end
/// at any finished depth.
const MATE_SCORE_JUDGED: bool = true;

/// What a staged record of fisher-zqae expects from the checker.
#[derive(Clone, Copy, Debug)]
enum Verdict {
    Accept,
    Reject(u8),
}

use Verdict::{Accept, Reject};

/// Judges `record` by its staged verdict once `MATE_SCORE_JUDGED` is set,
/// and by the verdict of the checker at 9e7dad8a until then.
fn judged(name: &str, record: &[Event<'_>], today: Verdict, staged: Verdict) {
    let verdict = if MATE_SCORE_JUDGED { staged } else { today };
    match verdict {
        Accept => accepts(record),
        Reject(rule) => rejects(rule, name, record),
    }
}

// The scores of variation 1 in the staged records, each with its UCI
// spelling (glossary, mate distance: `mate 2` is three plies and `mate -1`
// two). A mate the side to move gives ends on an odd ply and one it
// receives on an even ply; no record uses another.
const CENTIPAWNS: (Score, &str) = (Score::Centipawns(-900), "cp -900");
const MATE_1: (Score, &str) = (
    Score::Mate {
        plies: 1,
        winning: true,
    },
    "mate 1",
);
const MATED_1: (Score, &str) = (
    Score::Mate {
        plies: 2,
        winning: false,
    },
    "mate -1",
);
const MATE_2: (Score, &str) = (
    Score::Mate {
        plies: 3,
        winning: true,
    },
    "mate 2",
);
const MATED_2: (Score, &str) = (
    Score::Mate {
        plies: 4,
        winning: false,
    },
    "mate -2",
);
const MATE_3: (Score, &str) = (
    Score::Mate {
        plies: 5,
        winning: true,
    },
    "mate 3",
);
const MATED_3: (Score, &str) = (
    Score::Mate {
        plies: 6,
        winning: false,
    },
    "mate -3",
);

/// The three places the checker judges an early end (rules 11 and 12).
#[derive(Clone, Copy)]
enum Path {
    /// Under `go ... ponder` the search reports `BestMove` before
    /// `ponderhit`, and the move is held.
    Held,
    /// Under `go ... ponder`, `ponderhit` after depth 1, then `BestMove`.
    Hit,
    /// Under `go` without `ponder`, `ponderhit` after depth 1, then `BestMove`.
    IgnoredHit,
}

impl Path {
    /// The rule an unexplained end breaks on this path.
    const fn rule(self) -> u8 {
        match self {
            Self::Held | Self::Hit => 11,
            Self::IgnoredHit => 12,
        }
    }
}

/// The three paths, `ponder` being the `go` with `ponder` and `plain` the
/// same `go` without it.
const fn paths(ponder: &'static str, plain: &'static str) -> [(&'static str, Path); 3] {
    [
        (ponder, Path::Held),
        (ponder, Path::Hit),
        (plain, Path::IgnoredHit),
    ]
}

/// Finished depths 1, 2 and so on at A, each with one variation, h8g8,
/// scored by the next of `scores`, and the `info` line the session writes
/// for each.
fn scored_depths_at_a(scores: &[(Score, &str)]) -> Vec<(Event<'static>, String)> {
    (1_u8..)
        .zip(scores)
        .map(|(depth, &(score, uci))| {
            let report = Report(SearchReport::FinishedDepth(FinishedDepth {
                depth,
                selective_depth: 1,
                nodes: 1,
                elapsed: Duration::from_millis(1),
                terminal_score: None,
                variations: vec![(score, vec![forced_move(A)])],
            }));
            let info = format!(
                "info depth {depth} seldepth 1 multipv 1 score {uci} nodes 1 nps 1000 time 1 pv h8g8\n"
            );
            (report, info)
        })
        .collect()
}

/// Finished depth 1 at A with `score` for its one variation, h8g8, and the
/// `info` line the session writes for it.
fn scored_depth_1_at_a(score: (Score, &str)) -> (Event<'static>, String) {
    let mut depths = scored_depths_at_a(&[score]);
    let depth = depths.pop();
    depth.unwrap_or_else(|| unreachable!("one score gives one depth"))
}

/// A search at A under `go` in which `depths` finish and which ends along
/// `path`, releasing h8g8.
fn ended_at_a<'a>(
    go: &'static str,
    path: Path,
    depths: &'a [(Event<'static>, String)],
) -> Vec<Event<'a>> {
    let mut reports = depths.iter().map(|(report, _)| report.clone());
    let infos = depths.iter().map(|(_, info)| Response(info.as_str()));
    let mut before = Vec::new();
    let mut after = Vec::new();
    match path {
        Path::Held => {
            before.extend(reports);
            after.push(PONDERHIT);
            after.extend(infos);
        }
        Path::Hit | Path::IgnoredHit => {
            before.extend(reports.next());
            before.push(PONDERHIT);
            before.extend(reports);
            after.extend(infos);
        }
    }
    ended_record((POSITION_A, A), go, &before, &after)
}

// D188: a centipawn score does not explain an early end under `mate`, on
// any of the three paths. The records that the checker at 9e7dad8a accepted
// for `go depth 5 mate 2 ponder` after a `cp -900` depth are the first two
// rejections here; with a qualifying mate they stay accepted.
#[test]
fn a_centipawn_score_does_not_explain_an_early_end_under_mate() {
    let centipawns = scored_depths_at_a(&[CENTIPAWNS]);
    let mated = scored_depths_at_a(&[MATED_1]);
    for (go, path) in paths("go depth 5 mate 2 ponder", "go depth 5 mate 2") {
        judged(
            go,
            &ended_at_a(go, path, &centipawns),
            Accept,
            Reject(path.rule()),
        );
        judged(go, &ended_at_a(go, path, &mated), Accept, Accept);
    }
    // Under `go ponder infinite` the deepening may end before ponderhit,
    // and the move is held until stop.
    let go = "go mate 2 ponder infinite";
    for (score, staged) in [(CENTIPAWNS, Reject(11)), (MATED_1, Accept)] {
        let (report, info) = &scored_depth_1_at_a(score);
        let record = ended_record(
            (POSITION_A, A),
            go,
            std::slice::from_ref(report),
            &[PONDERHIT, STOP, Response(info.as_str())],
        );
        judged(go, &record, Accept, staged);
    }
}

// D188 and Stockfish 19: a mate of either sign at most 2N plies away
// qualifies, so `mate M` with M from 1 to N or from -1 to -N: `mate N` is
// 2N - 1 plies and `mate -N` is 2N. `mate N+1` and `mate -(N+1)` do not.
#[test]
fn a_mate_within_2n_plies_of_either_sign_explains_an_early_end() {
    let cases: [(_, &[_], &[_]); 2] = [
        (
            paths("go depth 5 mate 1 ponder", "go depth 5 mate 1"),
            &[MATE_1, MATED_1],
            &[MATE_2, MATED_2],
        ),
        (
            paths("go depth 5 mate 2 ponder", "go depth 5 mate 2"),
            &[MATE_1, MATED_1, MATE_2, MATED_2],
            &[MATE_3, MATED_3],
        ),
    ];
    for (paths, qualifying, beyond) in cases {
        for (go, path) in paths {
            for &score in qualifying {
                let depths = scored_depths_at_a(&[score]);
                judged(go, &ended_at_a(go, path, &depths), Accept, Accept);
            }
            for &score in beyond {
                let depths = scored_depths_at_a(&[score]);
                judged(
                    go,
                    &ended_at_a(go, path, &depths),
                    Accept,
                    Reject(path.rule()),
                );
            }
        }
    }
}

// D188: only variation 1 of the last finished depth counts, as Stockfish 19
// reads `rootMoves[0]` after the depth. A correct search would stop at a
// qualifying mate at depth 1; the record with a centipawn score after it
// shows that an earlier depth's mate does not excuse a later end.
#[test]
fn only_variation_1_of_the_last_finished_depth_explains_an_early_end() {
    let shorter = scored_depths_at_a(&[MATE_3, MATE_2]);
    let lost = scored_depths_at_a(&[MATE_2, CENTIPAWNS]);
    for (go, path) in paths("go depth 5 mate 2 ponder", "go depth 5 mate 2") {
        judged(go, &ended_at_a(go, path, &shorter), Accept, Accept);
        judged(
            go,
            &ended_at_a(go, path, &lost),
            Accept,
            Reject(path.rule()),
        );
    }
    // MultiPV 2 from the starting position: a mate in variation 2 alone
    // does not explain the end; one in variation 1 does.
    for (first, second, staged) in [
        (CENTIPAWNS, MATE_1, Reject(11)),
        (MATE_1, CENTIPAWNS, Accept),
    ] {
        let (report, infos) = two_scored_variations_at_start(first, second);
        let best_move = variation(STARTING, &["e2e4"]).first().copied();
        let record = [
            SET_MULTIPV,
            Command("position startpos"),
            Command("go depth 5 mate 2 ponder"),
            report,
            PONDERHIT,
            Report(reported_best_move(best_move)),
            Response(infos[0].as_str()),
            Response(infos[1].as_str()),
            Response("bestmove e2e4\n"),
            QUIT,
        ];
        judged("MultiPV 2 under mate 2", &record, Accept, staged);
    }
}

const STARTING: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// A finished depth 1 from the starting position with two variations, e2e4
/// scored `first` and d2d4 scored `second`, and its two `info` lines.
fn two_scored_variations_at_start(
    (first, first_uci): (Score, &str),
    (second, second_uci): (Score, &str),
) -> (Event<'static>, [String; 2]) {
    let report = Report(SearchReport::FinishedDepth(FinishedDepth {
        depth: 1,
        selective_depth: 1,
        nodes: 20,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations: vec![
            (first, variation(STARTING, &["e2e4"])),
            (second, variation(STARTING, &["d2d4"])),
        ],
    }));
    let infos = [
        format!(
            "info depth 1 seldepth 1 multipv 1 score {first_uci} nodes 20 nps 20000 time 1 pv e2e4\n"
        ),
        format!(
            "info depth 1 seldepth 1 multipv 2 score {second_uci} nodes 20 nps 20000 time 1 pv d2d4\n"
        ),
    ];
    (report, infos)
}

// D188, as today: the last valid `mate` value counts, an invalid value is
// no value, and 0 is no mate limit. So `mate 2 mate 0` has none and the
// default depth or the given one holds, whatever the score; `mate 0 mate 2`
// and `mate 2 mate bogus` have N = 2, and `mate 2 mate 1` has N = 1. A
// positive `mate` lifts the default depth of 4 to the depth cap (fisher-6fu,
// D23), so under `go mate 2 ponder` depth 4 is still an early end.
#[test]
fn the_last_valid_mate_value_is_the_one_judged() {
    let cases: [(_, &[_], _, _); 13] = [
        (
            "go depth 5 mate 2 mate 0 ponder",
            &[MATED_1],
            Reject(11),
            Reject(11),
        ),
        (
            "go depth 5 mate 2 mate 0 ponder",
            &[MATE_1],
            Reject(11),
            Reject(11),
        ),
        (
            "go depth 5 mate 0 mate 2 ponder",
            &[MATED_2],
            Accept,
            Accept,
        ),
        (
            "go depth 5 mate 0 mate 2 ponder",
            &[MATED_3],
            Accept,
            Reject(11),
        ),
        (
            "go depth 5 mate 0 mate 2 ponder",
            &[CENTIPAWNS],
            Accept,
            Reject(11),
        ),
        (
            "go depth 5 mate 2 mate bogus ponder",
            &[MATED_2],
            Accept,
            Accept,
        ),
        (
            "go depth 5 mate 2 mate bogus ponder",
            &[MATED_3],
            Accept,
            Reject(11),
        ),
        (
            "go depth 5 mate 2 mate 1 ponder",
            &[MATED_2],
            Accept,
            Reject(11),
        ),
        (
            "go depth 5 mate 1 mate 2 ponder",
            &[MATED_2],
            Accept,
            Accept,
        ),
        ("go mate 0 ponder", &[MATED_1], Reject(11), Reject(11)),
        ("go mate 0 ponder", &[CENTIPAWNS; 4], Accept, Accept),
        ("go mate 2 ponder", &[CENTIPAWNS; 4], Accept, Reject(11)),
        ("go mate 2 ponder", &[MATED_1], Accept, Accept),
    ];
    for (go, scores, today, staged) in cases {
        let depths = scored_depths_at_a(scores);
        judged(go, &ended_at_a(go, Path::Hit, &depths), today, staged);
    }
}

// D188: the comparison gives "plies at most 2N" for every N the checker
// reads, up to 18446744073709551615. With N = 9223372036854775808 a 2N that
// wraps is 0, and every mate would fail.
#[test]
fn a_mate_limit_of_any_size_is_compared_without_overflow() {
    for (ponder, plain) in [
        (
            "go depth 5 mate 9223372036854775808 ponder",
            "go depth 5 mate 9223372036854775808",
        ),
        (
            "go depth 5 mate 18446744073709551615 ponder",
            "go depth 5 mate 18446744073709551615",
        ),
    ] {
        for (go, path) in paths(ponder, plain) {
            for score in [MATE_1, MATED_1, MATE_3, MATED_3] {
                let depths = scored_depths_at_a(&[score]);
                judged(go, &ended_at_a(go, path, &depths), Accept, Accept);
            }
            let depths = scored_depths_at_a(&[CENTIPAWNS]);
            judged(
                go,
                &ended_at_a(go, path, &depths),
                Accept,
                Reject(path.rule()),
            );
        }
    }
}

// D188: every other valid end is judged as at 9e7dad8a, whatever the score:
// the depth limit, a valid nodes (D112), a limit of time once it applies,
// that is after ponderhit or without ponder (D51, D112), stop and exit.
// Before ponderhit no limit of time applies, so there only the mate is left
// to explain the end; nor does the other side's clock (D51).
#[test]
fn other_ends_under_mate_are_judged_as_before() {
    let centipawns = scored_depths_at_a(&[CENTIPAWNS]);
    let mated = scored_depths_at_a(&[MATED_1]);
    let cases = [
        (
            "go depth 5 nodes 30 mate 2 ponder",
            Path::Held,
            &centipawns,
            Accept,
        ),
        (
            "go depth 5 nodes 30 mate 2 ponder",
            Path::Hit,
            &centipawns,
            Accept,
        ),
        (
            "go depth 5 nodes 30 mate 2",
            Path::IgnoredHit,
            &centipawns,
            Accept,
        ),
        (
            "go depth 5 movetime 100 mate 2 ponder",
            Path::Hit,
            &centipawns,
            Accept,
        ),
        (
            "go depth 5 movetime 100 mate 2",
            Path::IgnoredHit,
            &centipawns,
            Accept,
        ),
        (
            "go depth 5 btime 1 mate 2 ponder",
            Path::Hit,
            &centipawns,
            Accept,
        ),
        ("go depth 1 mate 2 ponder", Path::Held, &centipawns, Accept),
        ("go depth 1 mate 2 ponder", Path::Hit, &centipawns, Accept),
        (
            "go depth 5 depth 1 mate 2 ponder",
            Path::Hit,
            &centipawns,
            Accept,
        ),
        ("go depth 1 mate 2", Path::IgnoredHit, &centipawns, Accept),
        (
            "go depth 5 movetime 100 mate 2 ponder",
            Path::Held,
            &centipawns,
            Reject(11),
        ),
        (
            "go depth 5 movetime 100 mate 2 ponder",
            Path::Held,
            &mated,
            Accept,
        ),
        (
            "go depth 5 btime 1 mate 2 ponder",
            Path::Held,
            &centipawns,
            Reject(11),
        ),
        (
            "go depth 5 wtime 1 mate 2 ponder",
            Path::Hit,
            &centipawns,
            Reject(11),
        ),
        (
            "go depth 5 wtime 1 mate 2 ponder",
            Path::Hit,
            &mated,
            Accept,
        ),
    ];
    for (go, path, depths, staged) in cases {
        judged(go, &ended_at_a(go, path, depths), Accept, staged);
    }
    // Stop and exit end the search on every path.
    let (depth_1, info_1) = &scored_depth_1_at_a(CENTIPAWNS);
    let info: &[Event<'_>] = &[Response(info_1.as_str())];
    for (go, middle) in [
        ("go depth 5 mate 2 ponder", &[PONDERHIT, STOP][..]),
        ("go depth 5 mate 2 ponder", &[STOP][..]),
        ("go depth 5 mate 2", &[PONDERHIT, STOP][..]),
    ] {
        let mut before = vec![depth_1.clone()];
        before.extend_from_slice(middle);
        judged(
            go,
            &ended_record((POSITION_A, A), go, &before, info),
            Accept,
            Accept,
        );
    }
    for go in ["go depth 5 mate 2 ponder", "go depth 5 mate 2"] {
        for exit in [QUIT, EndOfInput] {
            let mut record = ended_record((POSITION_A, A), go, &[depth_1.clone(), exit], info);
            record.pop();
            judged(go, &record, Accept, Accept);
        }
    }
}

// D188 leaves alone: a position with no legal move, whose depth-0 report is
// not a finished depth and whose 0000 is held until ponderhit (rule 2,
// D107); a zero depth or node limit, which permits no searched depth (rule
// 3); and a search that never pondered and received no ponderhit, which the
// checker holds to no depth (the recorder's reading of D188 on fisher-zqae).
// The three cases with no finished depth are the a_mate_limit_requires_*
// tests above.
#[test]
fn terminal_zero_limit_and_unpondered_ends_under_mate_are_judged_as_before() {
    let terminal = Command("position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1");
    let go = Command("go depth 5 mate 2 ponder");
    let held = Report(reported_best_move(None));
    let null = Response("bestmove 0000\n");
    judged(
        "0000 under mate",
        &[
            terminal.clone(),
            go.clone(),
            held.clone(),
            PONDERHIT,
            null.clone(),
            QUIT,
        ],
        Accept,
        Accept,
    );
    let checkmate = Report(SearchReport::FinishedDepth(FinishedDepth {
        depth: 0,
        selective_depth: 0,
        nodes: 0,
        elapsed: Duration::from_millis(1),
        terminal_score: Some(Score::Mate {
            plies: 0,
            winning: false,
        }),
        variations: Vec::new(),
    }));
    judged(
        "0000 after a depth-0 report under mate",
        &[
            terminal,
            go,
            checkmate,
            held,
            PONDERHIT,
            Response("info depth 0 score mate 0\n"),
            null,
            QUIT,
        ],
        Accept,
        Accept,
    );
    let (depth_1, info_1) = &scored_depth_1_at_a(MATED_1);
    for go in ["go depth 0 mate 2 ponder", "go nodes 0 mate 2 ponder"] {
        judged(
            go,
            &ended_record((POSITION_A, A), go, &[], &[PONDERHIT]),
            Accept,
            Accept,
        );
        judged(
            go,
            &ended_record(
                (POSITION_A, A),
                go,
                std::slice::from_ref(depth_1),
                &[PONDERHIT, Response(info_1.as_str())],
            ),
            Reject(3),
            Reject(3),
        );
    }
    let (depth_1, info_1) = &scored_depth_1_at_a(CENTIPAWNS);
    let go = "go depth 5 mate 2";
    judged(
        "an unpondered end under mate",
        &ended_record(
            (POSITION_A, A),
            go,
            std::slice::from_ref(depth_1),
            &[Response(info_1.as_str())],
        ),
        Accept,
        Accept,
    );
}

// The one chess result among these records: the first search of
// verification/expectations/go-mate/sessions/stops-mated.uci, from the plain minimax of
// fisher-ycgn (verification/expectations/go-mate/README.md, "Forced, mated in one"). At A
// under `go mate 1`, depth 1 scores cp -1022 with h8g8 and depth 2 mate -1
// with h8g8 h6g7: two plies, within 2N = 2, so the search ends there. Here
// it ponders, holds the move until ponderhit and names the ponder move h6g7
// (D106). Ended at depth 1, no mate explains it.
#[test]
fn the_mated_in_one_search_of_stops_mated_ends_at_depth_2() {
    let go = "go mate 1 ponder";
    let depth = |depth, selective_depth, score, moves: &[&str]| {
        Report(SearchReport::FinishedDepth(FinishedDepth {
            depth,
            selective_depth,
            nodes: u64::from(depth),
            elapsed: Duration::from_millis(1),
            terminal_score: None,
            variations: vec![(score, variation(A, moves))],
        }))
    };
    let depth_1 = depth(1, 1, Score::Centipawns(-1022), &["h8g8"]);
    let depth_2 = depth(2, 2, MATED_1.0, &["h8g8", "h6g7"]);
    let info_1 = Response(
        "info depth 1 seldepth 1 multipv 1 score cp -1022 nodes 1 nps 1000 time 1 pv h8g8\n",
    );
    let info_2 = Response(
        "info depth 2 seldepth 2 multipv 1 score mate -1 nodes 2 nps 2000 time 1 pv h8g8 h6g7\n",
    );
    judged(
        "stops-mated.uci at depth 2",
        &[
            POSITION_A,
            Command(go),
            depth_1.clone(),
            depth_2,
            best_move_report(A),
            PONDERHIT,
            info_1.clone(),
            info_2,
            Response("bestmove h8g8 ponder h6g7\n"),
            QUIT,
        ],
        Accept,
        Accept,
    );
    judged(
        "stops-mated.uci ended at depth 1",
        &[
            POSITION_A,
            Command(go),
            depth_1,
            best_move_report(A),
            PONDERHIT,
            info_1,
            MOVE_A,
            QUIT,
        ],
        Accept,
        Reject(11),
    );
}

// Rule 11 and D112: while pondering no limit of time ends the search. With
// a legal move, no stop or exit, no node limit and its depth not reached,
// the search cannot have ended before ponderhit; it ends after it, at once
// when the time from the go has passed. A depth or node limit reached while
// pondering ends the work, and the move is held. Shown failing on the
// checker of 72fb50a, which accepted the rejections below.
#[test]
fn pondering_ends_only_at_a_depth_or_node_limit() {
    let a = (POSITION_A, A);
    for go in [
        "go depth 5 btime 0 ponder",
        "go depth 5 btime -1 ponder",
        "go depth 5 movetime 0 ponder",
        "go btime 0 ponder",
        "go movetime 0 ponder infinite",
    ] {
        // With infinite the move stays held after ponderhit until stop.
        let release: &[Event<'_>] = if go.contains("infinite") {
            &[PONDERHIT, STOP]
        } else {
            &[PONDERHIT]
        };
        rejects(11, go, &ended_record(a.clone(), go, &[], release));
        accepts(&ended_record(a.clone(), go, release, &[]));
        // Stop or exit may end it while pondering.
        accepts(&ended_record(a.clone(), go, &[STOP], &[]));
        let mut exit = ended_record(a.clone(), go, &[QUIT], &[]);
        exit.pop();
        accepts(&exit);
    }
    // A depth finished does not help while the go's depth is not reached.
    let (depth_1, info_1) = depth_at_a(1);
    rejects(
        11,
        "go depth 5 movetime 100 ponder ended at depth 1 before ponderhit",
        &ended_record(
            a.clone(),
            "go depth 5 movetime 100 ponder",
            std::slice::from_ref(&depth_1),
            &[PONDERHIT, Response(info_1.as_str())],
        ),
    );
    // A depth or node limit reached while pondering: the move is held.
    for go in [
        "go depth 0 ponder",
        "go nodes 0 ponder",
        "go depth 5 nodes 0 ponder",
        "go depth 0 btime 0 ponder",
        "go nodes 30 btime 0 ponder",
    ] {
        accepts(&ended_record(a.clone(), go, &[], &[PONDERHIT]));
    }
    accepts(&ended_record(
        a.clone(),
        "go depth 1 movetime 0 ponder",
        std::slice::from_ref(&depth_1),
        &[PONDERHIT, Response(info_1.as_str())],
    ));
    // A position with no legal move ends at once and holds 0000.
    let terminal = Command("position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1");
    accepts(&[
        terminal,
        Command("go depth 5 btime 0 ponder"),
        Report(reported_best_move(None)),
        PONDERHIT,
        Response("bestmove 0000\n"),
        QUIT,
    ]);
}

// D28: with no valid depth and nothing else that can end the search (no
// valid nodes or movetime, no clock of the side to move, no infinite) a go
// searches to the default depth of 4. With such a limit and no depth, the
// depth cap of 255 plies (D23). Shown failing on the checker of 72fb50a,
// which had no depth for these go commands.
#[test]
fn a_go_with_no_depth_searches_to_the_default_depth_of_four() {
    let depths: Vec<_> = (1..=5).map(depth_at_a).collect();
    let record = |go, finished, middle: &[Event<'static>]| {
        ponderhit_record(&depths, (POSITION_A, A), go, finished, middle)
    };
    for (rule, go) in [
        (11, "go ponder"),
        (11, "go depth ponder 256"),
        (11, "go depth -1 ponder"),
        (11, "go nodes bogus ponder"),
        (11, "go wtime 1 winc 10 ponder"),
        (12, "go"),
    ] {
        rejects(rule, go, &record(go, 1, &[PONDERHIT]));
        rejects(rule, go, &record(go, 3, &[PONDERHIT]));
        accepts(&record(go, 4, &[PONDERHIT]));
    }
    // White to move: Black's clock sets no limit, White's does (D51).
    let white =
        |go, finished| ponderhit_record(&depths, (POSITION_W, W), go, finished, &[PONDERHIT]);
    rejects(11, "go btime 1 ponder", &white("go btime 1 ponder", 1));
    accepts(&white("go btime 1 ponder", 4));
    accepts(&white("go wtime 1 ponder", 1));

    // The default depth reached while pondering holds the move.
    // With infinite the move stays held after ponderhit until stop.
    let held = |go: &'static str, finished: usize| {
        let mut record = vec![POSITION_A, Command(go)];
        record.extend(
            depths
                .iter()
                .take(finished)
                .map(|(report, _)| report.clone()),
        );
        record.extend([best_move_report(A), PONDERHIT]);
        if go.contains("infinite") {
            record.push(STOP);
        }
        record.extend(
            depths
                .iter()
                .take(finished)
                .map(|(_, info)| Response(info.as_str())),
        );
        record.extend([MOVE_A, QUIT]);
        record
    };
    accepts(&held("go ponder", 4));
    rejects(11, "go ponder held at depth 3", &held("go ponder", 3));
    // With infinite, or a limit of time, the cap of 255 applies instead:
    // depth 4 does not end the search while pondering.
    for go in ["go ponder infinite", "go movetime 100 ponder"] {
        rejects(11, go, &held(go, 4));
    }
    accepts(&held("go nodes 30 ponder", 1));
    accepts(&held("go nodes 30 ponder infinite", 1));
}

// A zero depth or node limit permits no searched depth (deepening's
// `search`), and that holds while pondering. Shown failing on the checker
// of 72fb50a, which accepted a finished depth 1 under each.
#[test]
fn a_zero_depth_or_node_limit_permits_no_searched_depth() {
    let (depth_1, info_1) = depth_at_a(1);
    for go in [
        "go depth 0 ponder",
        "go nodes 0 ponder",
        "go depth 0",
        "go nodes 0",
        "go depth 5 nodes 0 ponder",
        "go depth 1 depth 0 ponder",
        "go nodes 30 nodes 0 ponder",
    ] {
        let ponderhit: &[Event<'_>] = if go.contains("ponder") {
            &[PONDERHIT]
        } else {
            &[]
        };
        let mut record = vec![
            POSITION_A,
            Command(go),
            depth_1.clone(),
            best_move_report(A),
        ];
        record.extend_from_slice(ponderhit);
        record.extend([Response(info_1.as_str()), MOVE_A, QUIT]);
        rejects(3, go, &record);
        let mut record = vec![POSITION_A, Command(go), best_move_report(A)];
        record.extend_from_slice(ponderhit);
        record.extend([MOVE_A, QUIT]);
        accepts(&record);
    }
    // The later valid value counts.
    accepts(&[
        POSITION_A,
        Command("go depth 0 depth 1 ponder"),
        depth_1,
        best_move_report(A),
        PONDERHIT,
        Response(info_1.as_str()),
        MOVE_A,
        QUIT,
    ]);
}

#[test]
fn rules_1_3_8_and_9_apply_to_pondering() {
    // Rule 8: position and go are rejected and change nothing.
    accepts(&[
        POSITION_A,
        PONDER,
        best_move_report(A),
        POSITION_B,
        REJECT_POSITION,
        PONDER,
        REJECT_GO,
        READY,
        READY_OK,
        PONDERHIT,
        MOVE_A,
        QUIT,
    ]);
    rejects(
        8,
        "bestmove used a position rejected during pondering",
        &[
            POSITION_A,
            PONDER,
            POSITION_B,
            REJECT_POSITION,
            PONDERHIT,
            Report(reported_best_move(Some(forced_move(B)))),
            MOVE_B,
            QUIT,
        ],
    );
    // Rules 1, 3 and 8: the session a GUI sends after a wrong guess.
    accepts(&[
        POSITION_A,
        PONDER,
        READY,
        READY_OK,
        STOP,
        POSITION_B,
        GO,
        best_move_report(A),
        MOVE_A,
        best_move_report(B),
        MOVE_B,
        QUIT,
    ]);
    rejects(
        1,
        "stop during pondering released two moves",
        &[
            POSITION_A,
            PONDER,
            best_move_report(A),
            STOP,
            MOVE_A,
            MOVE_A,
            QUIT,
        ],
    );
    // Rule 9: quit and the end of input send the bestmove, then exit.
    rejects(
        9,
        "quit during pondering dropped the move",
        &[POSITION_A, PONDER, best_move_report(A), QUIT],
    );
    rejects(
        9,
        "end of input during pondering dropped the move",
        &[POSITION_A, PONDER, best_move_report(A), EndOfInput],
    );
}

/// The legal moves of a variation from `fen`, each written as UCI writes it.
fn variation(fen: &str, moves: &[&str]) -> Vec<rules::Move> {
    let mut position = rules::Position::from_fen(fen).ok();
    let variation: Vec<_> = moves
        .iter()
        .map_while(|text| {
            let movement = position
                .as_ref()?
                .legal_moves()
                .into_iter()
                .find(|movement| format!("{}{}", movement.from(), movement.to()) == *text)?;
            position = Some(position.as_ref()?.play(movement)?);
            Some(movement)
        })
        .collect();
    assert_eq!(variation.len(), moves.len(), "{fen} {moves:?}");
    variation
}

fn two_variations(fen: &str, first: &[&str], second: &[&str]) -> Event<'static> {
    let mut variations = vec![(Score::Centipawns(0), variation(fen, first))];
    if !second.is_empty() {
        variations.push((Score::Centipawns(0), variation(fen, second)));
    }
    Report(SearchReport::FinishedDepth(FinishedDepth {
        depth: 2,
        selective_depth: 2,
        nodes: 1,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations,
    }))
}

#[test]
fn rule_5_ponder_castling_uses_the_king_destination() {
    // The position before either king castles in 3mg-startpos-both-kingside.
    let fen = "rnbqk2r/pppp1ppp/5n2/2b1p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4";
    let command = format!("position fen {fen}");
    let moves = ["e1g1", "e8g8"];
    let depth = two_variations(fen, &moves, &[]);
    let movement = variation(fen, &moves).into_iter().next();
    let info = Response(
        "info depth 2 seldepth 2 multipv 1 score cp 0 nodes 1 nps 1000 time 1 pv e1g1 e8g8\n",
    );
    let record = |line| {
        [
            Command(&command),
            GO,
            depth.clone(),
            Report(reported_best_move(movement)),
            info.clone(),
            Response(line),
            QUIT,
        ]
    };
    accepts(&record("bestmove e1g1 ponder e8g8\n"));
    rejects(
        5,
        "ponder castling onto the rook",
        &record("bestmove e1g1 ponder e8h8\n"),
    );
}

// D106: a ponder move is the second move of variation 1 of the last
// finished depth, legal after the move. Whether one must be sent is the
// transcript runner's check (verification/expectations/pondering/bestmove-record.md).
#[test]
fn a_ponder_move_is_the_second_move_of_variation_one() {
    let depth = two_variations(A, &["h8g8", "h6g7"], &[]);
    let info = Response(
        "info depth 2 seldepth 2 multipv 1 score cp 0 nodes 1 nps 1000 time 1 pv h8g8 h6g7\n",
    );
    let record = |line| {
        vec![
            POSITION_A,
            GO,
            depth.clone(),
            best_move_report(A),
            info.clone(),
            Response(line),
            QUIT,
        ]
    };
    accepts(&record("bestmove h8g8 ponder h6g7\n"));
    // The staged successor verdict: fisher-2ha.3 turns on
    // PONDER_MOVE_REQUIRED (decision 4 on fisher-2ha), and from then on a
    // bestmove that leaves out the ponder move is rejected.
    if PONDER_MOVE_REQUIRED {
        rejects(
            3,
            "a bestmove without the second move of variation 1",
            &record("bestmove h8g8\n"),
        );
    } else {
        accepts(&record("bestmove h8g8\n"));
    }
    rejects(
        3,
        "a ponder move that is not the variation's second move",
        &record("bestmove h8g8 ponder h6h7\n"),
    );
    rejects(
        5,
        "a ponder move that is not legal after the move",
        &record("bestmove h8g8 ponder h8g8\n"),
    );
    rejects(
        5,
        "a null ponder move",
        &record("bestmove h8g8 ponder 0000\n"),
    );
    for malformed in ["bestmove h8g8 ponder\n", "bestmove h8g8 ponder h6g7 h6g7\n"] {
        rejects(10, "a malformed ponder move", &record(malformed));
    }
    rejects(
        3,
        "a ponder move after a variation of one move",
        &[
            POSITION_A,
            GO,
            finished_depth(),
            best_move_report(A),
            INFO_A,
            Response("bestmove h8g8 ponder h6g7\n"),
            QUIT,
        ],
    );
    rejects(
        3,
        "a ponder move without a finished depth",
        &[
            POSITION_A,
            GO,
            best_move_report(A),
            Response("bestmove h8g8 ponder h6g7\n"),
            QUIT,
        ],
    );
    rejects(
        5,
        "a ponder move with 0000",
        &[
            Command("position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1"),
            GO,
            Report(reported_best_move(None)),
            Response("bestmove 0000 ponder h8g8\n"),
            QUIT,
        ],
    );

    // MultiPV: the ponder move comes from variation 1 (D13, D106).
    let starting = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let multipv = |line| {
        let e2e4 = variation(starting, &["e2e4"]);
        vec![
            SET_MULTIPV,
            GO,
            two_variations(starting, &["e2e4", "e7e5"], &["d2d4", "d7d5"]),
            Report(reported_best_move(e2e4.first().copied())),
            Response(
                "info depth 2 seldepth 2 multipv 1 score cp 0 nodes 1 nps 1000 time 1 pv e2e4 e7e5\n",
            ),
            Response(
                "info depth 2 seldepth 2 multipv 2 score cp 0 nodes 1 nps 1000 time 1 pv d2d4 d7d5\n",
            ),
            Response(line),
            QUIT,
        ]
    };
    accepts(&multipv("bestmove e2e4 ponder e7e5\n"));
    rejects(
        3,
        "a ponder move from variation 2",
        &multipv("bestmove e2e4 ponder d7d5\n"),
    );
}

// D110: from fisher-2ha.4 on, the response to uci declares Ponder before
// MultiPV, as Stockfish 19 orders them, and a value that is neither true
// nor false gets a diagnostic. Until then fisher ignores the name (D12: an
// option is declared with the feature that makes it real), and the staged
// verdicts wait behind PONDER_OPTION_DECLARED.
#[test]
fn the_ponder_option_is_declared_and_its_values_read() {
    if PONDER_OPTION_DECLARED {
        staged_ponder_option_verdicts();
    } else {
        todays_ponder_option_verdicts();
    }
}

const PONDER_VALUES: [&str; 8] = [
    "setoption name Ponder value true",
    "setoption name Ponder value false",
    "setoption name ponder value TRUE",
    "setoption name PONDER value False",
    "setoption name Ponder value maybe",
    "setoption name Ponder value",
    "setoption name Ponder",
    "setoption name Ponder value true extra",
];

fn todays_ponder_option_verdicts() {
    let mut record = vec![Command("uci")];
    record.extend(uci_response(false));
    record.insert(3, PONDER_OPTION);
    record.push(QUIT);
    rejects(10, "Ponder declared before fisher-2ha.4", &record);
    let diagnostic = Response("info string setoption rejected: Ponder requires true or false\n");
    for value in PONDER_VALUES {
        accepts(&[Command(value), READY, READY_OK, QUIT]);
        rejects(
            10,
            "a diagnostic for an option fisher does not declare",
            &[Command(value), diagnostic.clone(), READY, READY_OK, QUIT],
        );
    }
    accepts(&[
        POSITION_A,
        INFINITE,
        Command("setoption name Ponder value true"),
        STOP,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
}

fn staged_ponder_option_verdicts() {
    rejects(
        10,
        "MultiPV declared before Ponder",
        &[
            Command("uci"),
            Response("id name fisher test\n"),
            Response("id author Fernando Bandeira\n"),
            MULTIPV_OPTION,
            PONDER_OPTION,
            Response("uciok\n"),
            QUIT,
        ],
    );
    rejects(
        10,
        "Ponder declared with the wrong default",
        &[
            Command("uci"),
            Response("id name fisher test\n"),
            Response("id author Fernando Bandeira\n"),
            Response("option name Ponder type check default true\n"),
            MULTIPV_OPTION,
            Response("uciok\n"),
            QUIT,
        ],
    );
    for value in [
        "setoption name Ponder value true",
        "setoption name Ponder value false",
        "setoption name ponder value TRUE",
        "setoption name PONDER value False",
    ] {
        accepts(&[Command(value), READY, READY_OK, QUIT]);
        rejects(
            10,
            "a diagnostic for a valid value",
            &[
                Command(value),
                Response("info string setoption rejected: Ponder requires true or false\n"),
                QUIT,
            ],
        );
    }
    let diagnostic = Response("info string setoption rejected: Ponder requires true or false\n");
    for value in [
        "setoption name Ponder value maybe",
        "setoption name Ponder value",
        "setoption name Ponder",
        "setoption name Ponder value true extra",
    ] {
        accepts(&[Command(value), diagnostic.clone(), READY, READY_OK, QUIT]);
        rejects(
            7,
            "readyok before the diagnostic for a bad value",
            &[Command(value), READY, READY_OK, diagnostic.clone(), QUIT],
        );
    }
    accepts(&[
        POSITION_A,
        INFINITE,
        Command("setoption name Ponder value true"),
        REJECT_SETOPTION,
        STOP,
        best_move_report(A),
        MOVE_A,
        QUIT,
    ]);
}

// fisher-a2q.1 declares Hash (D100 of its decisions), which Stockfish 19
// sends before Ponder and MultiPV. The checker takes the response to uci
// with or without it, so it is ready whichever of fisher-a2q.1.2 and
// fisher-2ha.4 lands first.
#[test]
fn the_hash_option_may_come_first() {
    for hash in [false, true] {
        let mut record = vec![Command("uci")];
        record.extend(uci_response(hash));
        record.push(QUIT);
        accepts(&record);
    }
    let mut record = vec![Command("uci")];
    record.extend(uci_response(false));
    record.insert(record.len() - 1, HASH_OPTION);
    record.push(QUIT);
    rejects(10, "Hash after MultiPV", &record);
    let mut record = vec![Command("uci")];
    record.extend(uci_response(true));
    record.insert(3, HASH_OPTION);
    record.push(QUIT);
    rejects(10, "Hash twice", &record);
}

// The checker judges the reply fisher sends today, not only hand-written
// ones: the session's own response to uci and to setoption name Ponder,
// idle. fisher-2ha.4 changes that reply and turns on the staged verdicts
// (PONDER_OPTION_DECLARED) in the same commit; fisher-a2q.1.2 adds the
// Hash line, which the checker already allows.
#[test]
fn the_real_reply_to_uci_agrees_with_the_session_checker() -> io::Result<()> {
    let commands = [
        "uci",
        "setoption name Ponder value true",
        "setoption name Ponder value maybe",
        "isready",
        "quit",
    ];
    let mut output = Vec::new();
    uci::run_session(
        io::Cursor::new(commands.map(|command| format!("{command}\n")).concat()),
        &mut output,
        "test",
        |_, _, _| Ok(()),
    )?;
    let text = std::str::from_utf8(&output).map_err(io::Error::other)?;
    let mut record: Vec<_> = commands.into_iter().map(Command).collect();
    record.extend(text.split_inclusive('\n').map(Response));
    accepts(&record);
    Ok(())
}

// Shows the scripted input driving the public session entry. While the search
// runs on the command thread it cannot detect an early acknowledgement; see the
// recording contract in `support/session_rules.rs`.
#[test]
fn scripted_input_drives_the_session_entry() -> io::Result<()> {
    let (input, commands) = scripted_input();
    let Command(position) = POSITION_A else {
        unreachable!()
    };
    let depth = FinishedDepth {
        depth: 1,
        selective_depth: 1,
        nodes: 1,
        elapsed: Duration::from_millis(1),
        terminal_score: None,
        variations: vec![(Score::Centipawns(-900), vec![forced_move(A)])],
    };
    let best_move = depth
        .variations
        .first()
        .and_then(|(_, moves)| moves.first())
        .copied();
    let mut output = Vec::new();
    std::thread::scope(|scope| -> io::Result<()> {
        let (controller, commands_for_search) = std::sync::mpsc::channel();
        let feeder = scope.spawn(move || -> io::Result<()> {
            commands.send_line(position)?;
            commands.send_line("go infinite")?;
            controller
                .send(commands)
                .map_err(|_| io::Error::other("search did not start"))
        });
        uci::run_session(input, &mut output, "test", move |_, request, report| {
            assert!(request.limits.infinite);
            let commands = commands_for_search
                .recv_timeout(session_rules::HANG_TIMEOUT)
                .unwrap();
            commands.send_line("isready").unwrap();
            report(SearchReport::FinishedDepth(depth.clone()), 0);
            commands.send_line("stop").unwrap();
            report(reported_best_move(best_move), 0);
            commands.send_line("quit").unwrap();
            Ok(())
        })?;
        feeder.join().unwrap()
    })?;

    let text = std::str::from_utf8(&output).map_err(io::Error::other)?;
    let mut record = vec![
        POSITION_A,
        INFINITE,
        READY,
        finished_depth(),
        STOP,
        best_move_report(A),
        QUIT,
    ];
    record.extend(text.split_inclusive('\n').map(Response));
    accepts(&record);
    Ok(())
}

// The fix-check review model uses a single handler, a reader, and a worker.
// Enumerate their schedules independently of the checker. A script is bounded
// by input and report actions. Delivery and handling do not spend that budget.
mod model {
    use std::collections::{HashSet, VecDeque};

    use super::*;

    const MAX_ACTIONS: usize = 4;
    const STOP_ACTIONS: usize = 5;
    const INPUTS: [Action; 8] = [
        Action::Position,
        Action::Invalid,
        Action::Go,
        Action::Infinite,
        Action::Stop,
        Action::Ready,
        Action::Quit,
        Action::Eof,
    ];
    // fisher-2ha.1: pondering (rules 2, 11 and 12) beside the searches it
    // must not change. Invalid and Eof add nothing pondering does not
    // already meet in the alphabet above.
    const PONDER_INPUTS: [Action; 9] = [
        Action::Position,
        Action::Go,
        Action::Infinite,
        Action::GoPonder,
        Action::GoPonderInfinite,
        Action::Ponderhit,
        Action::Stop,
        Action::Ready,
        Action::Quit,
    ];

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    enum Action {
        Position,
        Invalid,
        Go,
        Infinite,
        GoPonder,
        GoPonderInfinite,
        Ponderhit,
        Stop,
        Ready,
        Quit,
        Eof,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
    enum Root {
        #[default]
        A,
        B,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    enum ReportKind {
        Depth,
        BestMove,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    enum Message {
        Input(Action),
        Report(ReportKind, Root),
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    enum Line {
        Info(Root),
        Bestmove(Root),
        Ready,
        PositionRejected,
        InvalidPosition,
        GoRejected,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    enum Observation {
        Message(Message),
        Line(Line),
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Engine {
        Correct,
        LateRejection,
        LateReady,
        IdleStopRepeats,
        QuitDropsMove,
        ReadyReleasesMove,
        NoStopBarrier,
        ReadyAfterQuit,
        // The planted copy of D108: a limit reached while pondering
        // releases the move.
        PonderLimitReleases,
        // Rule 12: ponderhit releases a move held under go infinite.
        PonderhitReleasesInfinite,
        // Rule 11: ponderhit releases a move held under go ponder infinite.
        PonderhitReleasesPonderInfinite,
        // Rule 12: ponderhit with no search sends the last bestmove again.
        IdlePonderhitRepeats,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    enum Phase {
        Working,
        Held,
        Stopping,
        Exiting,
    }

    /// The kind of `go`: whether it holds its move for stop, ponderhit or both.
    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    struct Go {
        infinite: bool,
        ponder: bool,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    struct Work {
        root: Root,
        go: Go,
        phase: Phase,
        depth_reported: bool,
        best_move_reported: bool,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
    enum InputState {
        #[default]
        Open,
        QuitRecorded,
        Closed,
    }

    #[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
    struct Schedule {
        actions: usize,
        record: Vec<Observation>,
        input: InputState,
        stop_during_search: bool,
        worker: VecDeque<Message>,
        channel: VecDeque<Message>,
        deferred: VecDeque<Action>,
        late: Vec<Line>,
        root: Root,
        previous_move: Option<Root>,
        work: Option<Work>,
        exited: bool,
    }

    impl Schedule {
        fn record(&mut self, message: Message) {
            self.actions += 1;
            self.record.push(Observation::Message(message));
        }

        fn write(&mut self, line: Line) {
            self.record.push(Observation::Line(line));
        }

        fn answer(&mut self, engine: Engine, line: Line) {
            let delay = match line {
                Line::Ready => engine == Engine::LateReady,
                Line::PositionRejected | Line::GoRejected => engine == Engine::LateRejection,
                Line::Info(_) | Line::Bestmove(_) | Line::InvalidPosition => false,
            };
            if delay && self.work.is_some() {
                self.late.push(line);
            } else {
                self.write(line);
            }
        }

        fn release(&mut self, engine: Engine, work: Work) {
            self.write(Line::Bestmove(work.root));
            self.previous_move = Some(work.root);
            self.work = None;
            self.record
                .extend(self.late.drain(..).map(Observation::Line));
            self.exited = work.phase == Phase::Exiting;
            while !self.exited
                && !self
                    .work
                    .is_some_and(|work| matches!(work.phase, Phase::Stopping | Phase::Exiting))
            {
                let Some(command) = self.deferred.pop_front() else {
                    break;
                };
                self.handle(engine, Message::Input(command));
            }
        }

        fn handle(&mut self, engine: Engine, message: Message) {
            match message {
                Message::Input(command) => self.command(engine, command),
                Message::Report(ReportKind::Depth, root) => self.write(Line::Info(root)),
                Message::Report(ReportKind::BestMove, _) => {
                    let Some(mut work) = self.work else {
                        unreachable!()
                    };
                    let holds = work.go.infinite
                        || (work.go.ponder && engine != Engine::PonderLimitReleases);
                    if holds && work.phase == Phase::Working {
                        work.phase = Phase::Held;
                        self.work = Some(work);
                    } else {
                        self.release(engine, work);
                    }
                }
            }
        }

        fn command(&mut self, engine: Engine, command: Action) {
            if self.exited {
                if engine == Engine::ReadyAfterQuit && command == Action::Ready {
                    self.write(Line::Ready);
                }
                return;
            }
            match self.work {
                Some(work) => self.command_while_searching(engine, command, work),
                None => self.command_while_idle(engine, command),
            }
        }

        fn command_while_searching(&mut self, engine: Engine, command: Action, work: Work) {
            if work.phase == Phase::Exiting
                || (work.phase == Phase::Stopping && engine != Engine::NoStopBarrier)
            {
                self.deferred.push_back(command);
                return;
            }
            match command {
                Action::Position | Action::Invalid => self.answer(engine, Line::PositionRejected),
                Action::Go | Action::Infinite | Action::GoPonder | Action::GoPonderInfinite => {
                    self.answer(engine, Line::GoRejected);
                }
                Action::Ponderhit => self.ponderhit(engine, work),
                Action::Ready => {
                    self.answer(engine, Line::Ready);
                    if engine == Engine::ReadyReleasesMove && work.phase == Phase::Held {
                        self.release(engine, work);
                    }
                }
                Action::Quit | Action::Eof if engine == Engine::QuitDropsMove => {
                    self.exited = true;
                }
                Action::Stop | Action::Quit | Action::Eof => self.end_search(engine, command, work),
            }
        }

        fn ponderhit(&mut self, engine: Engine, mut work: Work) {
            let held = work.phase == Phase::Held;
            if work.go.ponder {
                work.go.ponder = false;
                if held && (!work.go.infinite || engine == Engine::PonderhitReleasesPonderInfinite)
                {
                    self.release(engine, work);
                } else {
                    self.work = Some(work);
                }
            } else if held && engine == Engine::PonderhitReleasesInfinite {
                self.release(engine, work);
            }
        }

        fn end_search(&mut self, engine: Engine, command: Action, mut work: Work) {
            let held = work.phase == Phase::Held;
            work.phase = if command == Action::Stop {
                Phase::Stopping
            } else {
                Phase::Exiting
            };
            if held {
                self.release(engine, work);
            } else {
                self.work = Some(work);
            }
        }

        fn command_while_idle(&mut self, engine: Engine, command: Action) {
            match command {
                Action::Position => self.root = Root::B,
                Action::Invalid => self.write(Line::InvalidPosition),
                Action::Go | Action::Infinite | Action::GoPonder | Action::GoPonderInfinite => {
                    self.work = Some(Work {
                        root: self.root,
                        go: Go {
                            infinite: matches!(
                                command,
                                Action::Infinite | Action::GoPonderInfinite
                            ),
                            ponder: matches!(command, Action::GoPonder | Action::GoPonderInfinite),
                        },
                        phase: Phase::Working,
                        depth_reported: false,
                        best_move_reported: false,
                    });
                }
                Action::Ready => self.write(Line::Ready),
                Action::Quit | Action::Eof => self.exited = true,
                Action::Stop if engine == Engine::IdleStopRepeats => {
                    if let Some(root) = self.previous_move {
                        self.write(Line::Bestmove(root));
                    }
                }
                Action::Ponderhit if engine == Engine::IdlePonderhitRepeats => {
                    if let Some(root) = self.previous_move {
                        self.write(Line::Bestmove(root));
                    }
                }
                Action::Stop | Action::Ponderhit => {}
            }
        }

        fn record_input(&mut self, command: Action) {
            self.record(Message::Input(command));
            match command {
                Action::Quit => self.input = InputState::QuitRecorded,
                Action::Eof => self.input = InputState::Closed,
                Action::Position
                | Action::Invalid
                | Action::Go
                | Action::Infinite
                | Action::GoPonder
                | Action::GoPonderInfinite
                | Action::Ponderhit
                | Action::Stop
                | Action::Ready => {}
            }
            self.stop_during_search |=
                command == Action::Stop && self.work.is_some_and(|work| !work.best_move_reported);
            self.channel.push_back(Message::Input(command));
        }

        fn record_report(&mut self, kind: ReportKind, mut work: Work) {
            let message = Message::Report(kind, work.root);
            self.record(message);
            self.worker.push_back(message);
            match kind {
                ReportKind::Depth => work.depth_reported = true,
                ReportKind::BestMove => work.best_move_reported = true,
            }
            self.work = Some(work);
        }
    }

    type SessionRecords = HashSet<Vec<Observation>>;

    fn explore(
        engine: Engine,
        inputs: &[Action],
        schedule: Schedule,
        seen: &mut HashSet<Schedule>,
        records: &mut SessionRecords,
    ) {
        if !seen.insert(schedule.clone()) {
            return;
        }

        // D24 needs one more action to observe a command after stop
        // before the worker ends, followed by exit.
        let limit = if schedule.stop_during_search {
            STOP_ACTIONS
        } else {
            MAX_ACTIONS
        };
        if schedule.actions < limit {
            explore_inputs(engine, inputs, &schedule, limit, seen, records);
            explore_reports(engine, inputs, &schedule, limit, seen, records);
        }
        explore_deliveries(engine, inputs, &schedule, seen, records);
        if schedule.exited && schedule.worker.is_empty() && schedule.channel.is_empty() {
            records.insert(schedule.record);
        }
    }

    fn explore_inputs(
        engine: Engine,
        inputs: &[Action],
        schedule: &Schedule,
        limit: usize,
        seen: &mut HashSet<Schedule>,
        records: &mut SessionRecords,
    ) {
        if schedule.input == InputState::Closed {
            return;
        }
        for &command in inputs {
            if schedule.actions + 1 < limit
                || schedule.input != InputState::Open
                || matches!(command, Action::Quit | Action::Eof)
            {
                let mut next = schedule.clone();
                next.record_input(command);
                explore(engine, inputs, next, seen, records);
            }
        }
    }

    fn explore_reports(
        engine: Engine,
        inputs: &[Action],
        schedule: &Schedule,
        limit: usize,
        seen: &mut HashSet<Schedule>,
        records: &mut SessionRecords,
    ) {
        if !schedule.exited
            && (schedule.actions + 1 < limit || schedule.input != InputState::Open)
            && let Some(work) = schedule.work.filter(|work| !work.best_move_reported)
        {
            for kind in [ReportKind::Depth, ReportKind::BestMove] {
                if kind == ReportKind::BestMove || !work.depth_reported {
                    let mut next = schedule.clone();
                    next.record_report(kind, work);
                    explore(engine, inputs, next, seen, records);
                }
            }
        }
    }

    fn explore_deliveries(
        engine: Engine,
        inputs: &[Action],
        schedule: &Schedule,
        seen: &mut HashSet<Schedule>,
        records: &mut SessionRecords,
    ) {
        // Delivery is unobservable. Delivering BestMove just before or just
        // after recording a command enumerates both channel orders. Commands
        // already recorded when the worker reports are already enqueued.
        if !schedule.worker.is_empty() {
            let mut next = schedule.clone();
            if let Some(message) = next.worker.pop_front() {
                next.channel.push_back(message);
            }
            explore(engine, inputs, next, seen, records);
        }
        if !schedule.channel.is_empty() {
            let mut next = schedule.clone();
            if let Some(message) = next.channel.pop_front()
                && (!next.exited || matches!(message, Message::Input(_)))
            {
                next.handle(engine, message);
            }
            explore(engine, inputs, next, seen, records);
        }
    }

    fn generate(engine: Engine, inputs: &[Action]) -> SessionRecords {
        let mut records = HashSet::new();
        explore(
            engine,
            inputs,
            Schedule::default(),
            &mut HashSet::new(),
            &mut records,
        );
        records
    }

    fn event(observation: Observation, moves: &[rules::Move; 2]) -> Event<'static> {
        match observation {
            Observation::Message(Message::Input(command)) => match command {
                Action::Position => POSITION_B,
                Action::Invalid => INVALID_POSITION,
                // The model's worker may report BestMove at any point, which
                // a node limit permits; a bare go searches to the default
                // depth of 4 (D28), which a ponderhit must not cut short.
                Action::Go => Command("go nodes 1"),
                Action::Infinite => INFINITE,
                Action::GoPonder => PONDER,
                Action::GoPonderInfinite => PONDER_INFINITE,
                Action::Ponderhit => PONDERHIT,
                Action::Stop => STOP,
                Action::Ready => READY,
                Action::Quit => QUIT,
                Action::Eof => EndOfInput,
            },
            Observation::Message(Message::Report(kind, root)) => {
                let movement = match root {
                    Root::A => moves[0],
                    Root::B => moves[1],
                };
                match kind {
                    ReportKind::Depth => Report(SearchReport::FinishedDepth(FinishedDepth {
                        depth: 1,
                        selective_depth: 1,
                        nodes: 1,
                        elapsed: Duration::from_millis(1),
                        terminal_score: None,
                        variations: vec![(Score::Centipawns(-900), vec![movement])],
                    })),
                    ReportKind::BestMove => Report(reported_best_move(Some(movement))),
                }
            }
            Observation::Line(line) => match line {
                Line::Info(Root::A) => INFO_A,
                Line::Info(Root::B) => Response(
                    "info depth 1 seldepth 1 multipv 1 score cp -900 nodes 1 nps 1000 time 1 pv h8h7\n",
                ),
                Line::Bestmove(Root::A) => MOVE_A,
                Line::Bestmove(Root::B) => MOVE_B,
                Line::Ready => READY_OK,
                Line::PositionRejected => REJECT_POSITION,
                Line::InvalidPosition => {
                    Response("info string position rejected: invalid FEN: no king\n")
                }
                Line::GoRejected => REJECT_GO,
            },
        }
    }

    #[test]
    fn model_records_obey_session_rules() {
        check_model(
            &INPUTS,
            &[
                Engine::LateRejection,
                Engine::LateReady,
                Engine::IdleStopRepeats,
                Engine::QuitDropsMove,
                Engine::ReadyReleasesMove,
                Engine::NoStopBarrier,
                Engine::ReadyAfterQuit,
            ],
        );
    }

    // fisher-2ha.1: the histories with go ponder and ponderhit (D108).
    #[test]
    fn model_records_with_pondering_obey_session_rules() {
        check_model(
            &PONDER_INPUTS,
            &[
                Engine::PonderLimitReleases,
                Engine::PonderhitReleasesInfinite,
                Engine::PonderhitReleasesPonderInfinite,
                Engine::IdlePonderhitRepeats,
                Engine::ReadyReleasesMove,
                Engine::NoStopBarrier,
            ],
        );
    }

    #[expect(
        clippy::print_stderr,
        reason = "report the size of the bounded model run"
    )]
    fn check_model(inputs: &[Action], faults: &[Engine]) {
        let moves = [forced_move(A), forced_move(B)];
        let events = |record: &[Observation]| {
            std::iter::once(POSITION_A)
                .chain(record.iter().map(|&observation| event(observation, &moves)))
                .collect::<Vec<_>>()
        };
        let correct = generate(Engine::Correct, inputs);
        assert!(!correct.is_empty());
        eprintln!("Correct engine: {} records", correct.len());
        for record in &correct {
            accepts(&events(record));
        }
        for &engine in faults {
            let generated = generate(engine, inputs);
            // Some schedules never exercise the fault or are observationally
            // identical to a permitted handling order after finite BestMove.
            let violations = generated.difference(&correct);
            assert!(
                violations.clone().next().is_some(),
                "{engine:?} emitted no bad record"
            );
            eprintln!("{engine:?}: {} bad records", violations.clone().count());
            for record in violations {
                assert!(
                    check(&events(record)).is_err(),
                    "{engine:?} accepted: {record:?}"
                );
            }
        }
    }
}

// D155 and D159 (fisher-a2q.10 to fisher-a2q.12, staged on 2026-12-03): once
// declared, the three Syzygy options follow SyzygyPath in Stockfish 19's
// order, and a setoption for any of them during a search gets the busy
// diagnostic. Until then fisher ignores the names, and the staged verdicts
// wait behind SYZYGY_OPTIONS_DECLARED. A bad value idle ends fisher (D156),
// which the transcripts of verification/expectations/syzygy/options/ judge, not this
// checker.
#[test]
fn the_syzygy_options_follow_syzygy_path() {
    if SYZYGY_OPTIONS_DECLARED {
        staged_syzygy_option_verdicts();
    } else {
        todays_syzygy_option_verdicts();
    }
}

const SYZYGY_SETOPTIONS: [&str; 4] = [
    "setoption name SyzygyProbeDepth value 2",
    "setoption name Syzygy50MoveRule value false",
    "setoption name syzygyprobelimit value 3",
    "setoption name SyzygyProbeDepth value 0",
];

fn todays_syzygy_option_verdicts() {
    // Today's response with the three lines after SyzygyPath.
    let mut record = vec![Command("uci")];
    record.extend(uci_response(true));
    let end = record.len() - 1;
    record.splice(end..end, SYZYGY_OPTIONS);
    record.push(QUIT);
    rejects(
        10,
        "the Syzygy options declared before fisher-a2q.10",
        &record,
    );
    for value in SYZYGY_SETOPTIONS {
        accepts(&[Command(value), READY, READY_OK, QUIT]);
        accepts(&[
            POSITION_A,
            INFINITE,
            Command(value),
            STOP,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
        rejects(
            10,
            "a diagnostic for an option fisher does not declare",
            &[
                POSITION_A,
                INFINITE,
                Command(value),
                REJECT_SETOPTION,
                STOP,
                best_move_report(A),
                MOVE_A,
                QUIT,
            ],
        );
    }
}

fn staged_syzygy_option_verdicts() {
    let mut record = vec![Command("uci")];
    record.extend(uci_response(true));
    record.push(QUIT);
    accepts(&record);
    let mut left_out = vec![Command("uci")];
    left_out.extend(uci_response(true));
    let Some(last_syzygy) = left_out.iter().position(|event| {
        matches!(event, Response(line) if line.starts_with("option name SyzygyProbeLimit "))
    }) else {
        unreachable!("the UCI response declares SyzygyProbeLimit");
    };
    let end = last_syzygy + 1;
    left_out.drain(end - 3..end);
    left_out.push(QUIT);
    rejects(10, "the Syzygy options left out", &left_out);
    let mut reversed = SYZYGY_OPTIONS;
    reversed.reverse();
    let mut out_of_order = vec![Command("uci")];
    out_of_order.extend(uci_response(true));
    out_of_order.splice(end - 3..end, reversed);
    out_of_order.push(QUIT);
    rejects(10, "the Syzygy options out of order", &out_of_order);
    let mut wrong_default = vec![Command("uci")];
    wrong_default.extend(uci_response(true));
    if let Some(line) = wrong_default.get_mut(end - 3) {
        *line = Response("option name SyzygyProbeDepth type spin default 0 min 0 max 100\n");
    }
    wrong_default.push(QUIT);
    rejects(10, "SyzygyProbeDepth with the wrong bounds", &wrong_default);
    for value in SYZYGY_SETOPTIONS {
        accepts(&[
            POSITION_A,
            INFINITE,
            Command(value),
            REJECT_SETOPTION,
            STOP,
            best_move_report(A),
            MOVE_A,
            QUIT,
        ]);
        rejects(
            10,
            "a Syzygy option accepted during a search",
            &[
                POSITION_A,
                INFINITE,
                Command(value),
                STOP,
                best_move_report(A),
                MOVE_A,
                QUIT,
            ],
        );
    }
    for value in &SYZYGY_SETOPTIONS[..3] {
        accepts(&[Command(value), READY, READY_OK, QUIT]);
    }
}

// Found in review of fisher-zqae, 2026-12-13 (D187). D188 requires a
// distance of at least one move. At A, h8g8 is legal (python-chess
// 1.11.2), so this scripted score cannot describe a terminal position.
#[test]
fn mate_zero_cannot_explain_an_early_end_with_a_legal_move() {
    let depths = scored_depths_at_a(&[(
        Score::Mate {
            plies: 0,
            winning: false,
        },
        "mate 0",
    )]);
    for (go, path) in paths("go depth 5 mate 2 ponder", "go depth 5 mate 2") {
        rejects(path.rule(), go, &ended_at_a(go, path, &depths));
    }
}

// Found in review of fisher-zqae, 2026-12-13 (D187), recorded in
// fisher-vkoo. The Held record above is judged twice under rule 11: when
// the search reports its move before ponderhit, and again when ponderhit
// releases it. Released by stop, it is judged only the first time, because
// the second check gives no verdict once stop has come. D188: `mate 0` is
// not a mate from 1 to N or from -1 to -N, and at A h8g8 is legal
// (python-chess 1.11.2), so the early end breaks rule 11 before stop comes.
#[test]
fn mate_zero_cannot_explain_a_pondering_end_released_by_stop() {
    let go = "go depth 5 mate 2 ponder";
    let zero = (
        Score::Mate {
            plies: 0,
            winning: false,
        },
        "mate 0",
    );
    let (report, info) = &scored_depth_1_at_a(zero);
    let after = [STOP, Response(info.as_str())];
    let record = ended_record((POSITION_A, A), go, std::slice::from_ref(report), &after);
    rejects(11, go, &record);
}

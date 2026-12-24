use std::{
    io::{self, BufRead, BufReader, Write},
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::Duration,
};

use deepening::{FinishedDepth, Limits, Score, SearchReport};
use rules::{Move, Position, Square};

#[test]
fn session_reports_the_scripted_search() -> io::Result<()> {
    let mut output = Vec::new();
    // The April 2006 UCI specification says to ignore unknown tokens and
    // continue parsing the rest of the command. See https://backscattering.de/chess/uci/.
    uci::run_session(
        &b"position startpos moves e2e4\ngo depth 2 unknown nodes 440 mate 3 movetime 50 wtime 1000 btime 2000 winc 30 binc 40 movestogo 5 infinite\nstop\n\
           position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\ngo nodes 0\nquit\n"[..],
        &mut output,
        "test",
        |_, request, report| {
            if request.limits.nodes == Some(0) {
                assert_eq!(
                    request.limits,
                    Limits {
                        nodes: Some(0),
                        ..Limits::default()
                    }
                );
                // D20. This root has exactly one legal move, as in go-infinite.uci.
                report(SearchReport::BestMove(request.position.legal_moves().into_iter().next(), None), 0);
                return Ok(());
            }

            assert_eq!(
                request.limits,
                Limits {
                    depth: Some(2),
                    nodes: Some(440),
                    mate: Some(3),
                    movetime: Some(Duration::from_millis(50)),
                    infinite: true,
                    wtime: Some(Duration::from_millis(1000)),
                    btime: Some(Duration::from_millis(2000)),
                    winc: Some(Duration::from_millis(30)),
                    binc: Some(Duration::from_millis(40)),
                    movestogo: Some(5),
                }
            );
            let best_move = legal_move(&request.position, "e7", "e5").unwrap();
            let reply = legal_move(&request.position.play(best_move).unwrap(), "g1", "f3").unwrap();
            report(SearchReport::FinishedDepth(FinishedDepth {
                depth: 1,
                selective_depth: 1,
                nodes: 23,
                elapsed: Duration::from_millis(2),
                terminal_score: None,
                variations: vec![(Score::Centipawns(17), vec![best_move])],
            }), 0);
            report(SearchReport::FinishedDepth(FinishedDepth {
                depth: 2,
                selective_depth: 2,
                nodes: 440,
                elapsed: Duration::from_millis(4),
                terminal_score: None,
                variations: vec![(Score::Centipawns(-6), vec![best_move, reply])],
            }), 0);
            report(SearchReport::BestMove(Some(best_move), None), 0);
            Ok(())
        },
    )?;

    assert_eq!(
        String::from_utf8(output).map_err(io::Error::other)?,
        concat!(
            "info depth 1 seldepth 1 multipv 1 score cp 17 nodes 23 nps 11500 time 2 pv e7e5\n",
            "info depth 2 seldepth 2 multipv 1 score cp -6 nodes 440 nps 110000 time 4 pv e7e5 g1f3\n",
            "bestmove e7e5\n",
            "bestmove h8g8\n",
        )
    );
    Ok(())
}

fn legal_move(position: &Position, from: &str, to: &str) -> Option<Move> {
    position.legal_move(Square::parse(from)?, Square::parse(to)?, None)
}

fn session_output(
    input: impl AsRef<[u8]> + Send + 'static,
    search: impl FnMut(
        &mut deepening::Game,
        &deepening::SearchRequest,
        &mut dyn FnMut(SearchReport, u64),
    ) -> io::Result<()>
    + Send
    + 'static,
) -> io::Result<String> {
    let mut output = Vec::new();
    uci::run_session(io::Cursor::new(input), &mut output, "test", search)?;
    String::from_utf8(output).map_err(io::Error::other)
}

/// The search of `fisher`'s `staged/hash.rs` (`SIZE_POSITION`, `SIZE_GO`):
/// it writes more positions than a table of 1 MiB holds, whether the search
/// stops at the horizon or looks past it, so 1 MiB must give some up. The
/// starting position at depth 6 stopped telling the sizes apart past the
/// horizon (fisher-esh.10, `verification/expectations/past-the-horizon/README.md`).
const SIZE_SEARCH: &[u8] = b"position fen 4k3/p1pppppp/8/8/8/8/P1PPPPPP/4K3 w - - 0 1\n\
                             isready\ngo depth 10\n";

#[test]
fn a_hash_change_sizes_the_real_workers_table() -> io::Result<()> {
    let default = nodes_at_the_last_depth(SIZE_SEARCH)?;
    let resized = nodes_at_the_last_depth(
        &[b"setoption name Hash value 1\n".as_slice(), SIZE_SEARCH].concat(),
    )?;
    assert_ne!(resized, default);
    Ok(())
}

/// The node total of the last finished depth of the one `go` in `commands`.
fn nodes_at_the_last_depth(commands: &[u8]) -> io::Result<u64> {
    let (input, mut gui) = io::pipe()?;
    let (replies, output) = io::pipe()?;
    let session =
        thread::spawn(move || uci::run_session(input, output, "test", deepening::try_search));

    // Keep input open until bestmove so EOF cannot interrupt the search.
    gui.write_all(commands)?;
    let mut replies = BufReader::new(replies).lines();
    assert_eq!(replies.next().transpose()?.as_deref(), Some("readyok"));
    let mut nodes = None;
    for reply in replies {
        let reply = reply?;
        if reply.starts_with("info depth ") {
            nodes = reply
                .split_whitespace()
                .skip_while(|&word| word != "nodes")
                .nth(1)
                .and_then(|count| count.parse().ok());
        }
        if reply.starts_with("bestmove ") {
            break;
        }
    }
    drop(gui);
    session
        .join()
        .map_err(|_| io::Error::other("session thread died"))??;
    nodes.ok_or_else(|| io::Error::other("search did not report nodes"))
}

#[test]
fn rejects_inconsistent_finished_depth_reports() {
    let movement = Position::starting()
        .legal_moves()
        .into_iter()
        .take(1)
        .collect();
    let valid_variation = vec![(Score::Centipawns(0), movement)];
    let terminal = Some(Score::Centipawns(0));
    for (depth, terminal_score, variations) in [
        (1, None, Vec::new()),
        (1, None, vec![(Score::Centipawns(0), Vec::new())]),
        (1, terminal, valid_variation.clone()),
        (0, None, Vec::new()),
        (0, terminal, valid_variation),
    ] {
        let result = session_output(b"go depth 1\nquit\n", move |_, request, report| {
            report(
                SearchReport::FinishedDepth(FinishedDepth {
                    depth,
                    selective_depth: depth,
                    nodes: 20,
                    elapsed: Duration::from_millis(1),
                    terminal_score,
                    variations: variations.clone(),
                }),
                0,
            );
            report(
                SearchReport::BestMove(request.position.legal_moves().into_iter().next(), None),
                0,
            );
            Ok(())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}

#[test]
fn answers_the_handshake_and_quits_before_a_later_command() -> io::Result<()> {
    // multipv/handshake.uci specifies the responses. unknown-input.uci accepts CRLF
    // and a lone CR (the `>CR isready` record).
    assert_eq!(
        session_output(
            b"ucinewgame\nunknown\nuci\r\nisready\rquit\nisready\n",
            |_, _, _| Ok(())
        )?,
        concat!(
            "id name fisher test\nid author Fernando Bandeira\n",
            "option name Hash type spin default 16 min 1 max 33554432\n",
            "option name Ponder type check default false\n",
            "option name MultiPV type spin default 1 min 1 max 255\n",
            "option name SyzygyPath type string default <empty>\n",
            "option name SyzygyProbeDepth type spin default 1 min 1 max 100\n",
            "option name Syzygy50MoveRule type check default true\n",
            "option name SyzygyProbeLimit type spin default 7 min 0 max 7\n",
            "option name SelectiveSearch type check default true\n",
            "uciok\nreadyok\n",
        )
    );
    Ok(())
}

#[test]
fn waits_for_stop_before_accepting_another_go_or_position() -> io::Result<()> {
    // Held move and rejected commands from go-infinite.uci.
    let mut searched = false;
    let output = session_output(
        b"position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\ngo infinite\ngo\n          position startpos\nisready\nstop\nstop\n",
        move |_, request, report| {
            assert!(!searched);
            searched = true;
            report(SearchReport::BestMove(legal_move(&request.position, "h8", "g8"), None), 0);
            Ok(())
        },
    )?;
    let responses: Vec<_> = output.lines().collect();
    let [first, second, "readyok", "bestmove h8g8"] = responses.as_slice() else {
        return Err(io::Error::other(format!(
            "unexpected responses: {output:?}"
        )));
    };
    for response in [first, second] {
        assert!(
            response.starts_with("info string ") && response.contains("waiting for stop"),
            "{response}"
        );
    }
    Ok(())
}

#[test]
fn rejected_positions_leave_the_last_accepted_position_in_place() -> io::Result<()> {
    // Diagnostics and retained sole legal move from rejected-position.uci.
    let output = session_output(
        b"position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n          position fen 7k/8/5K1Q/8/8/8/8/7 b - - 0 1\n          position startpos moves e2e4 e7e5 e4e6\n          position startpos moves e2e4 e7e9\n          position fen\nposition\nposition startpos e2e4\n          position startpos moves e2e4 0000\ngo\n",
        |_, request, report| {
            assert_eq!(request.position.to_fen(), "7k/8/5K1Q/8/8/8/8/8 b - - 0 1");
            report(SearchReport::BestMove(legal_move(&request.position, "h8", "g8"), None), 0);
            Ok(())
        },
    )?;
    let mut responses = output.lines();
    for expected in [
        "eight files",
        "illegal UCI move e4e6",
        "malformed UCI move",
        "expected FEN",
        "expected startpos or fen",
        "expected moves",
        "null move",
    ] {
        let response = responses.next().unwrap();
        assert!(
            response.starts_with("info string ") && response.contains(expected),
            "{response}"
        );
    }
    assert_eq!(responses.next(), Some("bestmove h8g8"));
    assert_eq!(responses.next(), None);
    Ok(())
}

#[test]
fn no_break_space_in_fen_keeps_the_full_position() -> io::Result<()> {
    const PREVIOUS: &str = "7k/8/5K1Q/8/8/8/8/8 b - - 13 29";
    // The rules position tests fix the fragments. The en passant cases
    // are the two rejected FENs in no-break-space-in-fen.uci.
    for (fen, diagnostic) in [
        ("4k3/8/8/8/8/8/8/4K\u{a0}2R w K - 0 1", "piece letter"),
        ("4k3/8/8/8/8/8/8/4K2R w\u{a0}K K - 0 1", "side to move"),
        ("4k3/8/8/8/8/8/8/4K2R w K\u{a0}q - 0 1", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K2R w K -\u{a0}0 1", "invalid en passant"),
        ("4k3/8/8/8/8/8/8/4K2R w K -\u{a0}7 42", "invalid en passant"),
        ("4k3/8/8/8/8/8/8/4K2R w K - 0\u{a0}1 1", "halfmove clock"),
        ("4k3/8/8/8/8/8/8/4K2R w K - 0 1\u{a0}2", "fullmove number"),
    ] {
        let input = format!("position fen {PREVIOUS}\nposition fen {fen}\ngo\n");
        let output = session_output(input, |_, request, report| {
            assert_eq!(
                request.position.to_fen(),
                PREVIOUS,
                "search must receive the full previous position"
            );
            report(
                SearchReport::BestMove(legal_move(&request.position, "h8", "g8"), None),
                0,
            );
            Ok(())
        })?;
        let mut responses = output.lines();
        assert!(
            responses.next().is_some_and(|line| {
                line.starts_with("info string ") && line.contains(diagnostic)
            }),
            "{fen:?}: expected {diagnostic:?} in the diagnostic, got {output:?}"
        );
        assert_eq!(responses.next(), Some("bestmove h8g8"));
        assert_eq!(responses.next(), None);
    }
    Ok(())
}

#[test]
fn terminal_search_reports_omit_search_statistics_and_a_move() -> io::Result<()> {
    // The owner-approved responses in terminal-positions.uci.
    for (position, expected) in [
        (
            &b"position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1\ngo\n"[..],
            "info depth 0 score mate 0\nbestmove 0000\n",
        ),
        (
            &b"position fen 7k/5K2/6Q1/8/8/8/8/8 b - - 0 1\ngo\n"[..],
            "info depth 0 score cp 0\nbestmove 0000\n",
        ),
    ] {
        assert_eq!(session_output(position, finished_search)?, expected);
    }
    Ok(())
}

// These tests examine output from finished work, including reports after
// stop is queued. Use the finite search as a fixture and leave the session
// responsible for holding the move from an infinite go.
fn finished_search(
    game: &mut deepening::Game,
    request: &deepening::SearchRequest,
    report: &mut dyn FnMut(SearchReport, u64),
) -> io::Result<()> {
    let request = deepening::SearchRequest {
        position: request.position,
        earlier: Arc::clone(&request.earlier),
        eligible_root_moves: request.eligible_root_moves.clone(),
        limits: Limits {
            infinite: false,
            ..request.limits.clone()
        },
        requested_variations: request.requested_variations,
        interrupt: Arc::new(AtomicBool::new(false)),
        pondering: Arc::clone(&request.pondering),
        started: request.started,
    };
    deepening::try_search(game, &request, report)
}

#[test]
fn reports_the_read_error_from_the_gui() {
    struct BrokenInput;
    impl io::Read for BrokenInput {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let input = io::Read::chain(&b"go infinite\n"[..], BrokenInput);
    let mut output = Vec::new();
    let error = uci::run_session(input, &mut output, "test", |_, _, report| {
        report(SearchReport::BestMove(None, None), 0);
        Ok(())
    })
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(output, b"bestmove 0000\n");
}

#[test]
fn reports_a_flush_failure_on_each_protocol_response() -> io::Result<()> {
    struct FailOnFlush(Option<usize>);
    impl io::Write for FailOnFlush {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            // Taking the countdown clears it even when this flush fails.
            if let Some(remaining) = self.0.take() {
                self.0 = Some(remaining.checked_sub(1).ok_or(io::ErrorKind::BrokenPipe)?);
            }
            Ok(())
        }
    }

    // Handshake and readiness, a rejected position, the held-move guards,
    // and the searched and terminal responses are specified in verification/expectations/uci/sessions.
    const COMMANDS: &[u8] = b"uci\nisready\nposition\n        position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n        go infinite\nposition startpos\ngo\nstop\ngo depth\nquit\n";
    let successful = session_output(COMMANDS, finished_search)?;
    // Two ID responses, eight option declarations, uciok, readyok, the
    // position diagnostic, four info lines, two rejected commands, the
    // released move, then four info lines and the finite bestmove.
    const RESPONSES: usize = 25;
    assert_eq!(successful.lines().count(), RESPONSES);

    for response in 0..RESPONSES {
        let error = uci::run_session(
            COMMANDS,
            FailOnFlush(Some(response)),
            "test",
            finished_search,
        )
        .unwrap_err();
        assert_eq!(
            error.kind(),
            io::ErrorKind::BrokenPipe,
            "response {response}"
        );
    }
    Ok(())
}

#[test]
fn returns_the_writer_error() {
    struct ClosedOutput;
    impl io::Write for ClosedOutput {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    // terminal-positions.uci specifies a response for this position.
    // run_session's I/O contract requires it to return the injected error.
    let error = uci::run_session(
        &b"position fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1\ngo\n"[..],
        ClosedOutput,
        "test",
        deepening::try_search,
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
}

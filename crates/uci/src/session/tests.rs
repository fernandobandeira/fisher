#![cfg(test)]

mod hash;
mod syzygy;

use std::io::BufReader;

use deepening::Score;

use super::*;

pub(super) const HANG_TIMEOUT: Duration = Duration::from_secs(5);

#[test]
fn search_request_keeps_distinct_eligible_root_moves_in_legal_order() -> io::Result<()> {
    // The promotion position and eligible moves come from eligible-root-moves.uci.
    let position = parse_uci_fen("3N4/KP6/8/1p6/8/8/8/4k3 w - - 0 1").map_err(io::Error::other)?;
    let expected: Vec<_> = position
        .legal_moves()
        .into_iter()
        .filter(|&movement| {
            matches!(
                UciMove::from(movement).to_string().as_str(),
                "b7b8r" | "b7b8b"
            )
        })
        .collect();
    assert_eq!(expected.len(), 2);
    for command in [
        "searchmoves b7b8 B7B8R b7b8r b7b8b",
        "searchmoves b7b8b b7b8r",
    ] {
        let parameters = parse_go(command_tokens(command));
        let request = search_request(position, Arc::default(), &parameters, NonZeroU8::MIN);
        assert_eq!(request.eligible_root_moves, expected);
    }
    Ok(())
}

#[test]
fn search_request_uses_all_root_moves_when_the_list_excludes_nothing() {
    let position = Position::starting();
    let every_move = position
        .legal_moves()
        .into_iter()
        .map(UciMove::from)
        .collect();
    for searchmoves in [
        Vec::new(),
        UciMove::parse("e2e5").into_iter().collect(),
        every_move,
    ] {
        let parameters = GoParameters {
            searchmoves,
            ..GoParameters::default()
        };
        let request = search_request(position, Arc::default(), &parameters, NonZeroU8::MIN);
        assert_eq!(request.eligible_root_moves.as_slice(), []);
    }
}

#[test]
fn keeps_the_ponder_setting_after_rejected_changes() -> io::Result<()> {
    let (_, events) = mpsc::channel();
    let (requests, _) = mpsc::channel();
    let mut session = Session::new(events, requests);
    let set_ponder = |session: &mut Session, command: &str| {
        let Input::Handled(command) = parse_command(command) else {
            return Err(io::Error::other("Ponder was not read"));
        };
        session.command(&mut io::sink(), "test", command)
    };
    assert!(!session.ponder);

    // D110 and option-values.uci: accept TRUE, but keep it on a bad value.
    set_ponder(&mut session, "setoption name Ponder value TRUE")?;
    assert!(session.ponder);
    set_ponder(&mut session, "setoption name Ponder value maybe")?;
    assert!(session.ponder);

    // D46 and during-search.uci: a held move still waits for stop.
    session.active = Active::Held {
        best_move: UciMove::Null,
        ponder_move: None,
        hold: Hold {
            pondering: Arc::new(AtomicBool::new(false)),
            infinite: true,
        },
    };
    set_ponder(&mut session, "setoption name Ponder value false")?;
    assert!(session.ponder);
    session.release(&mut io::sink())?;
    set_ponder(&mut session, "setoption name Ponder value False")?;
    assert!(!session.ponder);
    Ok(())
}

#[test]
fn search_nodes_at_depth_and_session_send_the_same_depth_five_request()
-> Result<(), Box<dyn std::error::Error>> {
    const FEN: &str = "7k/8/5K2/6Q1/8/8/8/8 w - - 0 1";
    let position = Position::from_fen(FEN)?;
    let input = io::Cursor::new(format!("position fen {FEN}\ngo depth 5\nisready\n"));
    let (captured, wait_for_capture) = mpsc::channel();

    let before_go = Instant::now();
    let result = run_session(
        input,
        CloseOutputAfterCapture(wait_for_capture),
        "test",
        move |_, request, report| {
            assert_depth_request(request, position, 5, before_go);
            assert!(captured.send(()).is_ok());
            report(
                SearchReport::BestMove(position.legal_moves().into_iter().next(), None),
                0,
            );
            Ok(())
        },
    );
    assert_eq!(
        result.err().map(|error| error.kind()),
        Some(io::ErrorKind::BrokenPipe),
    );

    let before_go = Instant::now();
    let nodes = search_nodes_at_depth(position, 5, |_, request, report| {
        assert_depth_request(&request, position, 5, before_go);
        let best_move = position.legal_moves().into_iter().next();
        for (depth, nodes) in [(1, 20), (5, 100)] {
            report(SearchReport::FinishedDepth(FinishedDepth {
                depth,
                selective_depth: 1,
                nodes,
                elapsed: Duration::ZERO,
                terminal_score: None,
                variations: vec![(Score::Centipawns(0), best_move.into_iter().collect())],
            }));
        }
        report(SearchReport::BestMove(best_move, None));
    });
    assert_eq!(nodes, 100);

    let before_go = Instant::now();
    let _nodes = search_nodes_at_depth(position, 3, |_, request, report| {
        assert_depth_request(&request, position, 3, before_go);
        report(SearchReport::BestMove(
            position.legal_moves().into_iter().next(),
            None,
        ));
    });
    Ok(())
}

fn assert_depth_request(
    request: &SearchRequest,
    position: Position,
    depth: u64,
    before_go: Instant,
) {
    let expected = SearchRequest {
        position,
        earlier: Arc::default(),
        eligible_root_moves: Vec::new(),
        limits: Limits {
            depth: Some(depth),
            nodes: None,
            movetime: None,
            infinite: false,
            wtime: None,
            btime: None,
            winc: None,
            binc: None,
            movestogo: None,
        },
        requested_variations: NonZeroU8::MIN,
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: before_go,
    };
    let SearchRequest {
        position,
        earlier,
        eligible_root_moves: _,
        limits,
        requested_variations,
        interrupt,
        pondering,
        started,
    } = request;
    assert_eq!(*position, expected.position);
    assert_eq!(*earlier, expected.earlier);
    assert_eq!(*limits, expected.limits);
    assert_eq!(*requested_variations, expected.requested_variations);
    assert_eq!(
        interrupt.load(Ordering::Relaxed),
        expected.interrupt.load(Ordering::Relaxed),
    );
    assert!(!pondering.load(Ordering::Relaxed));
    assert!((expected.started..=Instant::now()).contains(started));
}

// The isready response reaches this writer before EOF can interrupt the search.
// Close it after capture even if bestmove never reaches the writer.
struct CloseOutputAfterCapture(mpsc::Receiver<()>);

impl Write for CloseOutputAfterCapture {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        self.0
            .recv_timeout(HANG_TIMEOUT)
            .map_err(io::Error::other)?;
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn setup_position_keeps_earlier_positions_in_move_order() -> Result<(), String> {
    let command = "position startpos moves g1f3 g8f6";
    let Input::Handled(Command::Position(Ok(command))) = parse_command(command) else {
        return Err(format!("could not parse {command}"));
    };
    let (_, earlier) = setup_position(command)?;
    let fens: Vec<_> = earlier.iter().map(Position::to_fen).collect();
    assert_eq!(
        fens,
        [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq - 1 1",
        ]
    );
    Ok(())
}

#[test]
fn position_fen_uses_stockfish_clock_defaults() -> Result<(), String> {
    // Stockfish 19's FENs after g5g7, recorded in
    // expectations/uci-short-fen/README.md.
    for (command, expected) in [
        (
            "position fen 7k/8/5K2/6Q1/8/8/8/8 w - - moves g5g7",
            "7k/6Q1/5K2/8/8/8/8/8 b - - 1 1",
        ),
        (
            "position fen 7k/8/5K2/6Q1/8/8/8/8 w - - 17 moves g5g7",
            "7k/6Q1/5K2/8/8/8/8/8 b - - 18 1",
        ),
    ] {
        let Input::Handled(Command::Position(Ok(command))) = parse_command(command) else {
            return Err(format!("could not parse {command}"));
        };
        let (position, _) = setup_position(command)?;
        assert_eq!(position.to_fen(), expected);
    }
    Ok(())
}

#[test]
fn position_matches_staged_fen_pilot_commands() -> Result<(), String> {
    let commands = include_str!("../../../../expectations/fen-pilot/commands.tsv");
    // aii-three-fields-castling in expectations/fen-pilot/commands.tsv.
    let previous_fen = "4k2r/8/8/8/8/8/8/4K2R w K - 0 1";
    let mut mismatches = Vec::new();
    for line in commands
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, _ticket, verdict, _source, command, fen] = fields.as_slice() else {
            return Err(format!("malformed FEN pilot command: {line}"));
        };
        let command = command.replace("\\t", "\t");
        let Input::Handled(Command::Position(command)) = parse_command(&command) else {
            return Err(format!("{id}: not read as a position command"));
        };
        let (_, events) = mpsc::channel();
        let (requests, _) = mpsc::channel();
        let mut session = Session::new(events, requests);
        let mut output = Vec::new();
        if *verdict == "reject" {
            let setup = format!("position fen {previous_fen}");
            let Input::Handled(Command::Position(setup)) = parse_command(&setup) else {
                return Err("earlier position command was not read".to_owned());
            };
            session
                .position(&mut output, setup)
                .map_err(|error| error.to_string())?;
            assert!(
                output.is_empty(),
                "{id}: earlier position rejected: {output:?}"
            );
            assert_eq!(
                session.position.to_fen(),
                previous_fen,
                "{id}: earlier position"
            );
        }
        session
            .position(&mut output, command)
            .map_err(|error| error.to_string())?;
        let output = String::from_utf8(output).map_err(|error| error.to_string())?;
        // The former three- and seven-field rejections are now acceptances:
        // aii-three-fields-test-board and aii-seven-fields-extra.
        let matches = match *verdict {
            "accept" => output.is_empty() && fen_with_legal_en_passant(&session.position)? == *fen,
            "reject" => {
                output.starts_with("info string position rejected: ")
                    && output.lines().count() == 1
                    && session.position.to_fen() == previous_fen
            }
            _ => return Err(format!("unknown FEN pilot verdict: {line}")),
        };
        if !matches {
            let expected = if *verdict == "reject" {
                previous_fen
            } else {
                fen
            };
            mismatches.push(format!(
                "{id}: expected {verdict} with position {expected}, got {output:?} and {}",
                session.position.to_fen()
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    Ok(())
}

fn fen_with_legal_en_passant(position: &Position) -> Result<String, String> {
    let fen = position.to_fen();
    let mut fields: Vec<_> = fen.split(' ').collect();
    let [_, _, _, en_passant, _, _] = fields.as_mut_slice() else {
        return Err(format!("expected six FEN fields: {fen}"));
    };
    if let Some(square) = rules::Square::parse(en_passant) {
        // Only an en passant capture can move a pawn diagonally to this empty square.
        if !position.legal_moves().into_iter().any(|movement| {
            movement.to() == square
                && movement.from().to_string().as_bytes().first() != en_passant.as_bytes().first()
                && position
                    .piece_at(movement.from())
                    .is_some_and(|piece| piece.kind() == rules::PieceKind::Pawn)
        }) {
            *en_passant = "-";
        }
    }
    Ok(fields.join(" "))
}

#[test]
fn position_fen_keeps_other_castling_fields_strict() {
    // Only the complete fields KK and H on an orthodox position are aliases.
    for (placement_and_color, field, diagnostic) in [
        ("4k2r/8/8/8/8/8/8/4K3 b", "kk", "duplicates"),
        ("4k2r/8/8/8/8/8/8/4K3 b", "h", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/R3K3 w", "A", "K, Q, k, q"),
        ("r3k3/8/8/8/8/8/8/4K3 b", "a", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K3 w", "H", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K3 w", "KK", "duplicates"),
        ("4k3/8/8/8/8/8/8/4K2R w", "HH", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K2R w", "KKK", "duplicates"),
        ("4k3/8/8/8/8/8/8/4K2R w", "KH", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/R3K2R w", "HQ", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/R3K2R w", "KKQ", "duplicates"),
        ("4k3/8/8/8/8/8/8/R3K2R w", "QQ", "duplicates"),
        ("4k3/8/8/8/8/8/8/3K3R w", "H", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/3K3R w", "KK", "duplicates"),
        ("4k3/8/8/8/8/8/8/4K1R1 w", "G", "K, Q, k, q"),
        ("4k3/8/8/8/8/8/8/4K1R1 w", "H", "K, Q, k, q"),
    ] {
        let fen = format!("{placement_and_color} {field} - 0 1");
        let result = parse_uci_fen(&fen);
        assert!(
            matches!(&result, Err(error) if error.contains(diagnostic)),
            "{fen}: expected {diagnostic:?}, got {result:?}"
        );
    }
}

#[test]
fn node_rate_uses_reported_milliseconds() {
    assert_eq!(nodes_per_second(10, 2), 5000);
    assert_eq!(nodes_per_second(10, 3), 3333);
    assert_eq!(nodes_per_second(u64::MAX, 1000), u64::MAX);
    assert_eq!(nodes_per_second(u64::MAX, 1), u64::MAX);
}

#[test]
fn search_info_uses_reported_elapsed_time() -> io::Result<()> {
    // fisher-r6y D41 rounds elapsed milliseconds down.
    assert_search_info_time(3750, 3, 68_867_666)
}

#[test]
fn search_info_reports_one_millisecond_for_submillisecond_search() -> io::Result<()> {
    assert_search_info_time(250, 1, 206_603_000)
}

fn assert_search_info_time(micros: u64, time: u64, nps: u64) -> io::Result<()> {
    let mut output = Vec::new();
    send_search_info(
        &mut output,
        &FinishedDepth {
            depth: 4,
            selective_depth: 4,
            nodes: 206_603,
            elapsed: Duration::from_micros(micros),
            terminal_score: None,
            variations: vec![(
                Score::Centipawns(0),
                Position::starting()
                    .legal_moves()
                    .into_iter()
                    .take(1)
                    .collect(),
            )],
        },
        None,
    )?;
    let text = String::from_utf8(output).map_err(io::Error::other)?;
    assert!(
        text.starts_with(&format!(
            "info depth 4 seldepth 4 multipv 1 score cp 0 nodes 206603 nps {nps} time {time} pv "
        )),
        "{text}"
    );
    Ok(())
}

#[test]
fn reader_stops_when_the_session_drops_its_receiver() -> io::Result<()> {
    let (sender, events) = mpsc::channel();
    drop(events);
    // The second read would fail if the reader does not stop on a closed receiver.
    let input = BufReader::new((&b"isready\n"[..]).chain(BrokenRead));
    read_input(input, &sender)
}

struct BrokenRead;

impl Read for BrokenRead {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn crlf_split_across_reads_sends_one_line() -> io::Result<()> {
    let input = BufReader::with_capacity(1, &b"uci\r\nisready"[..]);
    let (sender, lines) = mpsc::channel();

    read_input(input, &sender)?;
    drop(sender);

    assert_eq!(
        lines
            .into_iter()
            .map(|event| match event {
                Event::Line(line) => Ok(line),
                Event::EndOfInput(_)
                | Event::Report(..)
                | Event::TablebaseError(_)
                | Event::Error(_) => Err(io::Error::other("expected a line")),
            })
            .collect::<io::Result<Vec<_>>>()?,
        ["uci", "isready"]
    );
    Ok(())
}

#[test]
fn reader_error_during_stop_releases_the_move() -> io::Result<()> {
    reader_error_during_release("stop")
}

#[test]
fn reader_error_during_quit_releases_the_move() -> io::Result<()> {
    reader_error_during_release("quit")
}

fn reader_error_during_release(command: &str) -> io::Result<()> {
    let (sender, events) = mpsc::channel();
    let (requests, work) = mpsc::channel();
    let mut session = Session::new(events, requests);
    for event in [
        Event::Line("go".to_owned()),
        Event::Line(command.to_owned()),
        Event::EndOfInput(Err(io::ErrorKind::BrokenPipe.into())),
        Event::Report(SearchReport::BestMove(None, None), 0),
    ] {
        sender.send(event).map_err(io::Error::other)?;
    }
    drop(sender);
    let mut output = Vec::new();
    assert_read_error(session.run(&mut output, "test"), &output);
    let request = work.try_recv().map_err(io::Error::other)?;
    let Work::Search(request) = request else {
        return Err(io::Error::other("expected search work"));
    };
    assert!(request.interrupt.load(Ordering::Relaxed));
    Ok(())
}

#[test]
fn reader_error_releases_a_held_move() -> io::Result<()> {
    let (sender, events) = mpsc::channel();
    let (requests, _work) = mpsc::channel();
    let mut session = Session::new(events, requests);
    session.active = Active::Held {
        best_move: UciMove::Null,
        ponder_move: None,
        hold: Hold {
            pondering: Arc::new(AtomicBool::new(false)),
            infinite: true,
        },
    };
    let input = read_input(BufReader::new(BrokenRead), &sender);
    sender
        .send(Event::EndOfInput(input))
        .map_err(io::Error::other)?;
    drop(sender);
    let mut output = Vec::new();
    assert_read_error(session.run(&mut output, "test"), &output);
    Ok(())
}

fn assert_read_error(result: io::Result<()>, output: &[u8]) {
    assert_eq!(
        result.err().map(|error| error.kind()),
        Some(io::ErrorKind::BrokenPipe)
    );
    assert_eq!(output, b"bestmove 0000\n");
}

#[test]
fn reports_failures_when_channels_disconnect() {
    let (sender, events) = mpsc::channel();
    let (requests, work) = mpsc::channel();
    let mut session = Session::new(events, requests);
    drop(sender);
    drop(work);
    let mut output = io::sink();
    assert!(session.run(&mut output, "test").is_err());
    assert!(session.go(&mut output, &GoParameters::default()).is_err());
    assert!(session.release(&mut output).is_err());
}

#[test]
fn a_report_write_error_ends_the_command_loop() -> io::Result<()> {
    let (sender, events) = mpsc::channel();
    let (requests, _work) = mpsc::channel();
    let mut session = Session::new(events, requests);
    sender
        .send(Event::Line("go".to_owned()))
        .map_err(io::Error::other)?;
    sender
        .send(Event::Report(SearchReport::BestMove(None, None), 0))
        .map_err(io::Error::other)?;
    drop(sender);
    struct ClosedOutput;
    impl Write for ClosedOutput {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let result = session.run(&mut ClosedOutput, "test");
    assert_eq!(
        result.err().map(|error| error.kind()),
        Some(io::ErrorKind::BrokenPipe)
    );
    Ok(())
}

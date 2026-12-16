#![cfg(test)]

use std::io;

use super::super::*;
use rules::Square;

#[test]
fn ignored_commands_consume_the_rest_of_the_line() {
    for line in [
        "setoption name Path value quit",
        "debug on quit",
        "register name quit",
    ] {
        assert_eq!(parse_command(line), Input::Ignored, "{line}");
    }
}

#[test]
fn ponderhit_consumes_the_rest_of_the_line() {
    assert_eq!(
        parse_command("ponderhit quit"),
        Input::Handled(Command::PonderHit)
    );
}

#[test]
fn multipv_requires_one_value_in_the_declared_range() {
    for (line, value) in [
        ("setoption name mUlTiPv value 1", NonZeroU8::new(1)),
        ("setoption name MultiPV value 255", NonZeroU8::new(255)),
        ("setoption name MultiPV value 0", None),
        ("setoption name MultiPV value 256", None),
        ("setoption name MultiPV", None),
        ("setoption name MultiPV value", None),
        ("setoption name MultiPV value banana", None),
        ("setoption name MultiPV value 2 go", None),
    ] {
        assert_eq!(
            parse_command(line),
            Input::Handled(Command::SetOption(OptionValue::MultiPv(value))),
            "{line}"
        );
    }
    for line in ["setoption value 3", "setoption name MultiPV Extra value 3"] {
        assert_eq!(parse_command(line), Input::Ignored, "{line}");
    }
}

#[test]
fn multipv_with_non_name_word_accepts_value() {
    // verification/expectations/uci/sessions/setoption-name/any-word.uci sets MultiPV to 2 with foo.
    assert_eq!(
        parse_command("setoption foo MultiPV value 2"),
        Input::Handled(Command::SetOption(OptionValue::MultiPv(NonZeroU8::new(2))))
    );
}

#[test]
fn multipv_with_value_in_name_position_accepts_value() {
    // verification/expectations/uci/sessions/setoption-name/value-in-name-position.uci expects two variations.
    assert_eq!(
        parse_command("setoption value MultiPV value 2"),
        Input::Handled(Command::SetOption(OptionValue::MultiPv(NonZeroU8::new(2))))
    );
}

#[test]
fn multipv_with_non_name_word_reports_refused_value() -> io::Result<()> {
    // Use foo from verification/expectations/uci/sessions/setoption-name/any-word.uci and the
    // refused value 0 from verification/expectations/multipv/sessions/option-values.uci.
    let command = "setoption foo MultiPV value 0";
    assert_eq!(
        parse_command(command),
        Input::Handled(Command::SetOption(OptionValue::MultiPv(None)))
    );

    let mut output = Vec::new();
    crate::run_session(command.as_bytes(), &mut output, "test", |_, _, _| Ok(()))?;
    assert_eq!(
        output,
        b"info string setoption rejected: MultiPV requires an integer from 1 to 255\n"
    );
    Ok(())
}

// The fields and searchmoves example come from the April 2006 UCI specification.
#[test]
fn parses_go_limits_and_ordered_searchmoves() -> Result<(), &'static str> {
    assert_eq!(
        parse_command(
            "go wtime 1000 btime 2000 winc 30 binc 40 movestogo 50 nodes 600 mate 7 \
             movetime 800 searchmoves E2E4 d2d4 a7a8p c2c3 depth 9"
        ),
        Input::Handled(Command::Go(GoParameters {
            wtime: Some(1000),
            btime: Some(2000),
            winc: Some(30),
            binc: Some(40),
            movestogo: Some(50),
            nodes: Some(600),
            mate: Some(7),
            movetime: Some(800),
            searchmoves: vec![uci_move("e2", "e4")?, uci_move("d2", "d4")?],
            depth: Some(9),
            ponder: false,
            infinite: false,
        })),
    );
    Ok(())
}

#[test]
fn parses_go_modes_independently() {
    assert_eq!(
        parse_command("go ponder"),
        Input::Handled(Command::Go(GoParameters {
            ponder: true,
            ..GoParameters::default()
        })),
    );
    assert_eq!(
        parse_command("go infinite"),
        Input::Handled(Command::Go(GoParameters {
            infinite: true,
            ..GoParameters::default()
        })),
    );
}

#[test]
fn missing_go_depth_preserves_infinite() {
    assert_eq!(
        parse_command("go depth infinite"),
        Input::Handled(Command::Go(GoParameters {
            infinite: true,
            ..GoParameters::default()
        })),
    );
}

#[test]
fn parses_position_sources_and_ordered_moves() -> Result<(), &'static str> {
    assert_eq!(
        parse_command("position startpos moves e2e4 e7e5"),
        Input::Handled(Command::Position(Ok(PositionCommand {
            source: PositionSource::Startpos,
            moves: vec![
                PositionMove {
                    movement: uci_move("e2", "e4")?,
                    token: "e2e4".to_owned()
                },
                PositionMove {
                    movement: uci_move("e7", "e5")?,
                    token: "e7e5".to_owned()
                },
            ],
        }))),
    );
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    assert_eq!(
        parse_command(&format!("position fen {fen} moves d2d4")),
        Input::Handled(Command::Position(Ok(PositionCommand {
            source: PositionSource::Fen(fen.to_owned()),
            moves: vec![PositionMove {
                movement: uci_move("d2", "d4")?,
                token: "d2d4".to_owned()
            }],
        }))),
    );
    Ok(())
}

fn uci_move(from: &str, to: &str) -> Result<UciMove, &'static str> {
    Ok(UciMove::Normal {
        from: Square::parse(from).ok_or("invalid expected origin square")?,
        to: Square::parse(to).ok_or("invalid expected destination square")?,
        promotion: None,
    })
}

#[test]
fn new_game_consumes_the_rest_of_the_line() {
    assert_eq!(
        parse_command("ucinewgame isready"),
        Input::Handled(Command::UciNewGame)
    );
}

#[test]
fn reads_the_largest_depth() {
    let Input::Handled(Command::Go(parameters)) = parse_command("go depth 18446744073709551615")
    else {
        unreachable!("expected go")
    };
    assert_eq!(parameters.depth, Some(u64::MAX));
}

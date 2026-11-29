//! Staged by fisher-2ha.1 on 2026-11-29 for fisher-2ha.4: `Ponder` true adds
//! no time for the move (fisher-r6y D110). Stockfish adds a quarter to its
//! time for the move when the option is true; fisher does not. Nothing
//! declares this module yet. fisher-2ha.4 activates it with
//! `#[path = "staged/ponder_option.rs"] mod ponder_option;` in
//! `threaded_session.rs` and changes nothing else in it (see
//! expectations/pondering/README.md, Activation).
//!
//! The case and its arithmetic are in expectations/pondering/schedules.md,
//! "The Ponder option and the clock", worked out from D49 to D52: White's
//! `wtime 1500` gives a time for the move of 1500 / 30 = 50 ms and, after
//! the margin of 10 ms, a deadline T of 40 ms. A quarter added before the
//! margin gives 50 + 12 = 62 ms and a deadline of 52 ms.
//!
//! Today's session passes both tests: it ignores `setoption name Ponder`.

use std::{io, sync::mpsc, time::Duration};

use deepening::Limits;

use super::{Session, receive};

/// T for `wtime 1500`: 1500 / 30 = 50 ms less the margin of 10 ms (D50, D22).
const DEADLINE: Duration = Duration::from_millis(40);

/// No setting, true, false, and true spelt as the specification allows.
const SETTINGS: [Option<&str>; 4] = [
    None,
    Some("setoption name Ponder value true"),
    Some("setoption name Ponder value false"),
    Some("setoption name Ponder value TRUE"),
];

fn go_wtime_1500(session: &Session, setting: Option<&'static str>) -> io::Result<String> {
    if let Some(setting) = setting {
        session.command(setting)?;
    }
    session.command("go wtime 1500")?;
    loop {
        let reply = session.reply()?;
        if !reply.starts_with("info depth ") {
            return Ok(reply);
        }
    }
}

// The search receives the clock as sent whatever the option says. A copy
// that adds the quarter in uci hands the search 1875 ms or another limit.
#[test]
fn ponder_true_hands_the_search_the_clock_as_sent() -> io::Result<()> {
    for setting in SETTINGS {
        let (accepted, limits) = mpsc::channel();
        let session = Session::start(move |game, request, report| {
            assert!(accepted.send(request.limits.clone()).is_ok());
            deepening::search(game, request, report);
        });
        let reply = go_wtime_1500(&session, setting)?;
        assert!(reply.starts_with("bestmove "), "{setting:?}: {reply}");
        assert_eq!(
            receive(&limits)?,
            Limits {
                wtime: Some(Duration::from_millis(1500)),
                ..Limits::default()
            },
            "{setting:?}"
        );
        session.command("quit")?;
        assert_eq!(session.finish()?, Vec::<String>::new());
    }
    Ok(())
}

// The clock is read first at T or later: no depth starts, and the first
// legal move comes at once with no info line (D49, D20). A copy that adds
// the quarter anywhere, in uci or in deepening, has 12 ms left and finishes
// depth 1 of the starting position (20 nodes) before it next reads the
// clock, so it sends an info line first.
#[test]
fn ponder_true_adds_no_time_at_the_deadline() -> io::Result<()> {
    for setting in SETTINGS {
        let session = Session::start(|game, mut request, report| {
            let earlier = request.started.checked_sub(DEADLINE);
            assert!(earlier.is_some(), "the clock cannot start 40 ms back");
            request.started = earlier.unwrap_or(request.started);
            deepening::search(game, request, report);
        });
        session.command("position startpos")?;
        if let Some(setting) = setting {
            session.command(setting)?;
        }
        session.command("go wtime 1500")?;
        let reply = session.reply()?;
        assert!(reply.starts_with("bestmove "), "{setting:?}: {reply}");
        session.command("quit")?;
        assert_eq!(session.finish()?, Vec::<String>::new());
    }
    Ok(())
}

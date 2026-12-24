#![cfg(test)]

use std::{io, sync::mpsc, thread};

use deepening::{SearchReport, TablebaseCounts, TablebaseProbing};

use super::HANG_TIMEOUT;
use crate::session::{Event, Session, Work, WorkerTable, run_session_with_table};

struct ObservedSettings(Vec<bool>);

impl WorkerTable for ObservedSettings {
    fn set_size(&mut self, _: usize) -> bool {
        unreachable!("no Hash command")
    }

    fn empty(&mut self) {
        unreachable!("no ucinewgame command")
    }

    fn set_directories(&mut self, _: &[String]) -> io::Result<TablebaseCounts> {
        unreachable!("no SyzygyPath command")
    }

    fn set_probing(&mut self, _: TablebaseProbing) {
        unreachable!("no Syzygy probing command")
    }

    fn set_selective_search(&mut self, selective: bool) {
        self.0.push(selective);
    }
}

#[test]
fn idle_values_reach_the_worker_and_busy_values_do_not() -> io::Result<()> {
    // Staged accepted-values.uci and during-search.uci. The single legal move
    // in the latter lets the worker report a best move as soon as it starts.
    // An infinite search stays busy even if that move has already been held.
    let input = &b"setoption name selectivesearch value fAlSe\n\
        isready\n\
        position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n\
        go infinite\n\
        setoption name SelectiveSearch value true\n\
        isready\n\
        setoption name SelectiveSearch value maybe\n\
        isready\n\
        setoption name SelectiveSearch\n\
        isready\n\
        stop\n\
        go infinite\n\
        stop\n\
        setoption name SelectiveSearch value tRuE\n\
        isready\n\
        go infinite\n\
        stop\n\
        quit\n"[..];
    let mut output = Vec::new();
    let (observed, searches) = mpsc::channel();
    run_session_with_table(
        input,
        &mut output,
        "test",
        || ObservedSettings(Vec::new()),
        move |settings, request, report| {
            observed
                .send(settings.0.clone())
                .map_err(io::Error::other)?;
            let best_move = request.position.legal_moves().into_iter().next();
            report(SearchReport::BestMove(best_move, None), 0);
            Ok(())
        },
    )?;

    assert_eq!(
        output,
        b"readyok\n\
        info string setoption rejected: waiting for stop\n\
        readyok\n\
        info string setoption rejected: waiting for stop\n\
        readyok\n\
        info string setoption rejected: waiting for stop\n\
        readyok\n\
        bestmove h8g8\n\
        bestmove h8g8\n\
        readyok\n\
        bestmove h8g8\n"
    );
    assert_eq!(
        searches.try_iter().collect::<Vec<_>>(),
        [vec![false], vec![false], vec![false, true]]
    );
    Ok(())
}

#[test]
fn a_disconnected_worker_ends_the_session_on_a_valid_setting() -> io::Result<()> {
    for receives_setting in [false, true] {
        let (send_event, events) = mpsc::channel();
        for command in [
            "setoption name SelectiveSearch value false",
            "isready",
            "quit",
        ] {
            send_event
                .send(Event::Line(command.into()))
                .map_err(io::Error::other)?;
        }
        let (requests, work) = mpsc::channel();
        let mut session = Session::new(events, requests);
        let mut output = Vec::new();
        let error = thread::scope(|scope| {
            if receives_setting {
                // The worker takes the valid setting and disconnects before
                // acknowledging it. Dropping the request drops its reply sender.
                scope.spawn(move || {
                    assert!(matches!(
                        work.recv_timeout(HANG_TIMEOUT),
                        Ok(Work::SetSelectiveSearch(false, _))
                    ));
                });
            } else {
                drop(work);
            }
            session.run(&mut output, "test").unwrap_err()
        });
        assert_eq!(error.kind(), io::ErrorKind::Other);
        let cause = error.get_ref().unwrap();
        if receives_setting {
            assert_eq!(
                cause.downcast_ref::<mpsc::RecvTimeoutError>(),
                Some(&mpsc::RecvTimeoutError::Disconnected)
            );
        } else {
            assert!(cause.is::<mpsc::SendError<Work>>());
        }
        assert!(
            output.is_empty(),
            "isready ran after the worker disconnected"
        );
    }
    Ok(())
}

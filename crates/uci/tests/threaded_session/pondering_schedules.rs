use std::{
    io,
    sync::{Arc, atomic::Ordering, mpsc},
    time::Duration,
};

use deepening::{FinishedDepth, Limits, Score, SearchReport};

use super::{Session, expect_depths, receive, scripted_variation};

struct Schedule {
    go: &'static str,
    limits: Limits,
    depth: u8,
    held: bool,
}

impl Schedule {
    fn report_depths(
        last_depth: u8,
        position: rules::Position,
        report: &mut dyn FnMut(SearchReport),
    ) -> SearchReport {
        let pv = scripted_variation(position, &["e2e4", "e7e5", "g1f3"]);
        for (depth, nodes) in (1..=last_depth).zip([20, 79, 600]) {
            report(SearchReport::FinishedDepth(FinishedDepth {
                depth,
                selective_depth: depth,
                nodes,
                elapsed: Duration::from_millis(u64::from(depth) * 5),
                terminal_score: None,
                variations: vec![(
                    Score::Centipawns(0),
                    pv.iter().take(usize::from(depth)).copied().collect(),
                )],
            }));
        }
        SearchReport::BestMove(
            pv.first().copied(),
            pv.get(1).filter(|_| last_depth > 1).copied().map(Box::new),
        )
    }

    fn play(self) -> io::Result<()> {
        let Self {
            go,
            limits,
            depth,
            held,
        } = self;
        let (ready, search_ready) = mpsc::channel();
        let (resume, released) = mpsc::channel();
        let session = Session::start(move |_, request, report| {
            assert_eq!(request.limits, limits);
            assert!(request.pondering.load(Ordering::Relaxed));
            let best = Self::report_depths(depth, request.position, report);
            if held {
                report(best.clone());
            }
            assert!(ready.send(Arc::clone(&request.pondering)).is_ok());
            if !held {
                assert!(receive(&released).is_ok());
                report(best);
            }
        });
        session.command(go)?;
        let pondering = receive(&search_ready)?;
        expect_depths(&session, depth)?;
        confirm_ponder_move(&session, &pondering, held, &resume)?;
        let best_move = if depth == 1 {
            "bestmove e2e4\n"
        } else {
            "bestmove e2e4 ponder e7e5\n"
        };
        assert_eq!(session.reply()?, best_move);
        assert!(!pondering.load(Ordering::Relaxed));
        session.command("quit")?;
        assert_eq!(session.finish()?, Vec::<String>::new());
        Ok(())
    }
}

fn confirm_ponder_move(
    session: &Session,
    pondering: &std::sync::atomic::AtomicBool,
    held: bool,
    resume: &mpsc::Sender<()>,
) -> io::Result<()> {
    if !held {
        session.command("ponderhit")?;
    }
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    if held {
        session.command("ponderhit")?;
    } else {
        assert!(!pondering.load(Ordering::Relaxed));
        resume.send(()).map_err(io::Error::other)?;
    }
    Ok(())
}

// UCI observations from verification/expectations/pondering/schedules.md.
#[test]
fn ponderhit_releases_the_last_finished_depth() -> io::Result<()> {
    let ms = |value| Some(Duration::from_millis(value));
    let clock = Limits {
        wtime: ms(1500),
        ..Limits::default()
    };
    for (go, limits, depth, held) in [
        ("go ponder wtime 1500", clock.clone(), 1, false),
        ("go ponder wtime 1500", clock.clone(), 2, false),
        (
            "go ponder wtime 1500 depth 2",
            Limits {
                depth: Some(2),
                ..clock
            },
            2,
            true,
        ),
        (
            "go ponder wtime 3300 movetime 50",
            Limits {
                wtime: ms(3300),
                movetime: ms(50),
                ..Limits::default()
            },
            1,
            false,
        ),
        (
            "go ponder nodes 30",
            Limits {
                nodes: Some(30),
                ..Limits::default()
            },
            1,
            false,
        ),
        (
            "go ponder movetime 50",
            Limits {
                movetime: ms(50),
                ..Limits::default()
            },
            3,
            false,
        ),
    ] {
        Schedule {
            go,
            limits,
            depth,
            held,
        }
        .play()?;
    }
    Ok(())
}

#[test]
fn ponderhit_with_ponder_true_leaves_a_running_infinite_search_uninterrupted() -> io::Result<()> {
    let (started, searching) = mpsc::channel();
    let (resume, released) = mpsc::channel();
    let session = Session::start(move |_, request, report| {
        assert!(!request.pondering.load(Ordering::Relaxed));
        assert!(started.send(Arc::clone(&request.interrupt)).is_ok());
        assert!(receive(&released).is_ok());
        super::wait_for_interrupt(&request.interrupt);
        report(SearchReport::BestMove(
            request.position.legal_moves().into_iter().next(),
            None,
        ));
    });
    session.command("setoption name Ponder value true")?;
    session.command(super::A)?;
    session.command("go infinite")?;
    let interrupt = receive(&searching)?;
    session.command("ponderhit")?;
    session.command("isready")?;
    assert_eq!(session.reply()?, "readyok\n");
    let interrupted = interrupt.load(Ordering::Relaxed);
    session.command("stop")?;
    resume.send(()).map_err(io::Error::other)?;
    assert_eq!(session.reply()?, "bestmove h8g8\n");
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    assert!(!interrupted, "ponderhit set the interrupt");
    Ok(())
}

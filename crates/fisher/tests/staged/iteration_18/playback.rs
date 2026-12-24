use std::io;
use std::num::NonZeroU8;

use super::super::{FinishedDepth, Search, SearchInfo, Session, TranscriptIo};

#[derive(Default)]
pub(in super::super) struct Limits {
    depth: Option<u64>,
    nodes: Option<u64>,
    mate: Option<u64>,
    movetime: Option<u64>,
    wtime: Option<u64>,
    btime: Option<u64>,
}

impl Limits {
    pub(in super::super) fn read<'a>(tokens: impl Iterator<Item = &'a str>) -> Self {
        let mut limits = Self::default();
        let mut tokens = tokens.peekable();
        while let Some(name) = tokens.next() {
            let (slot, clock) = match name {
                "depth" => (&mut limits.depth, false),
                "nodes" => (&mut limits.nodes, false),
                "mate" => (&mut limits.mate, false),
                "movetime" => (&mut limits.movetime, false),
                "wtime" => (&mut limits.wtime, true),
                "btime" => (&mut limits.btime, true),
                _ => continue,
            };
            if let Some(value) = tokens.next_if(|word| number(word, clock).is_some()) {
                *slot = number(value, clock);
            }
        }
        limits
    }

    fn depth_bound(&self, unbounded: bool, timed: bool) -> u8 {
        let implicit = if unbounded
            || timed
            || self.nodes.is_some()
            || self.mate.is_some_and(|mate| mate != 0)
        {
            u64::from(u8::MAX)
        } else {
            4
        };
        u8::try_from(self.depth.unwrap_or(implicit)).unwrap_or(u8::MAX)
    }
}

fn time_limited(search: &Search) -> bool {
    use shakmaty::Color;
    let Limits {
        movetime,
        wtime,
        btime,
        ..
    } = search.limits;
    movetime.is_some()
        || match search
            .position
            .as_ref()
            .map(|position| super::mates::side_to_move(&position.chess))
        {
            Some(Color::White) => wtime.is_some(),
            Some(Color::Black) => btime.is_some(),
            None => wtime.is_some() || btime.is_some(),
        }
}

fn number(word: &str, clock: bool) -> Option<u64> {
    if clock
        && word.strip_prefix('-').is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        Some(0)
    } else {
        word.parse().ok()
    }
}

pub(in super::super) fn changed_multipv(name: &str, values: &[&str]) -> Option<NonZeroU8> {
    let ["value", count] = values else {
        return None;
    };
    name.eq_ignore_ascii_case("MultiPV")
        .then(|| count.parse().ok())
        .flatten()
}

fn count_variations(search: &Search) -> usize {
    let eligible = search.eligible_root_moves.as_ref().map_or_else(
        || {
            search.position.as_ref().map_or(0, |root| {
                use shakmaty::Position as _;
                root.chess.legal_moves().len()
            })
        },
        Vec::len,
    );
    usize::from(search.requested_variations.get()).min(eligible)
}

fn complete(search: &Search, finished: &FinishedDepth) -> io::Result<()> {
    let count = count_variations(search);
    if finished.root_moves.len() == count {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "depth {} has {} variations, expected {count}",
            finished.depth,
            finished.root_moves.len(),
        )))
    }
}

pub(super) fn before_info(
    search: &Search,
    finished: Option<&FinishedDepth>,
    depth: u8,
    place: u8,
    nodes: u64,
) -> io::Result<()> {
    if search.limits.nodes.is_some_and(|limit| nodes > limit) {
        return Err(io::Error::other(format!(
            "reported {nodes} nodes beyond the node limit"
        )));
    }
    if usize::from(place) > count_variations(search) {
        return Err(io::Error::other(format!(
            "unexpected multipv {place} at depth {depth}"
        )));
    }
    if place == 1 {
        first_at_depth(search, finished, depth)?;
    }
    Ok(())
}

fn first_at_depth(search: &Search, finished: Option<&FinishedDepth>, depth: u8) -> io::Result<()> {
    if let Some(finished) = finished {
        complete(search, finished)?;
        if qualifying_first_place_mate(search) {
            return Err(io::Error::other(format!(
                "reported depth {depth} after a qualifying first-place mate at depth {}",
                finished.depth
            )));
        }
    }
    let expected = finished.map_or(1, |last| u16::from(last.depth) + 1);
    if u16::from(depth) != expected {
        return Err(io::Error::other(format!(
            "expected finished depth {expected}, got {depth}"
        )));
    }
    if depth
        > search
            .limits
            .depth_bound(search.infinite, time_limited(search))
    {
        return Err(io::Error::other(format!(
            "reported depth {depth} beyond the depth limit"
        )));
    }
    Ok(())
}

pub(super) fn check_rank_order(
    search: &mut Search,
    place: u8,
    rank: Option<i32>,
    score: i32,
) -> io::Result<i32> {
    if let Some(rank) = rank
        && i32::from(place) <= -rank
    {
        return Err(io::Error::other("ranked root move skips a better rank"));
    }
    if place == 1 {
        search.first_score = Some(score);
    } else if let Some((prior_rank, prior_score)) = search.ranked_score
        && rank == Some(prior_rank)
        && score > prior_score
    {
        return Err(io::Error::other(
            "variations are out of score order within tablebase rank",
        ));
    }
    search.ranked_score = rank.map(|rank| (rank, score));
    Ok(rank.unwrap_or(score))
}

pub(super) fn checkpoint(
    session: &Session<impl TranscriptIo>,
    info: &SearchInfo<'_>,
    wanted: u8,
) -> bool {
    session
        .searches
        .front()
        .zip(session.finished_depth.as_ref())
        .is_some_and(|(search, finished)| {
            info.full.is_some()
                && finished.depth >= wanted
                && finished.root_moves.len() == count_variations(search)
        })
}

fn may_end_early(search: &Search, closing: bool) -> bool {
    closing || search.stopped || time_limited(search) || qualifying_first_place_mate(search)
}

fn qualifying_first_place_mate(search: &Search) -> bool {
    search
        .limits
        .mate
        .zip(search.first_score)
        .is_some_and(|(mate, score)| {
            mate != 0
                && super::super::principal_variation::is_mate(score)
                && u64::from(
                    (super::super::principal_variation::MATE_SCORE - score.abs()).unsigned_abs(),
                )
                .div_ceil(2)
                    <= mate
        })
}

pub(super) fn verify_interrupted_mate(
    session: &Session<impl TranscriptIo>,
    expected_depth: u8,
    observed_nodes: Option<u64>,
) -> io::Result<()> {
    let limit = session
        .searches
        .front()
        .and_then(|search| search.limits.nodes)
        .ok_or_else(|| io::Error::other("missing node limit for the interrupted mate search"))?;
    if let Some(nodes) = observed_nodes
        && nodes < limit
    {
        return Err(node_limit_not_exhausted(limit, nodes));
    }
    let depth = session
        .finished_depth
        .as_ref()
        .map_or(0, |finished| finished.depth);
    if depth != expected_depth {
        return Err(io::Error::other(format!(
            "interrupted mate search reported depth {depth}, expected only {expected_depth}"
        )));
    }
    Ok(())
}

pub(super) fn verify_end(
    session: &Session<impl TranscriptIo>,
    observed_nodes: Option<u64>,
) -> io::Result<()> {
    let search = session
        .searches
        .front()
        .ok_or_else(|| io::Error::other("bestmove without a search"))?;
    if let Some(finished) = &session.finished_depth {
        complete(search, finished)?;
    }
    let closing = session.quit || session.input_closed.is_some();
    if search.holds_move() && !search.stopped && !closing {
        return Err(io::Error::other(
            "bestmove released before stop or ponderhit",
        ));
    }
    let expected = search
        .limits
        .depth_bound(search.infinite, time_limited(search));
    let depth = session
        .finished_depth
        .as_ref()
        .map_or(0, |finished| finished.depth);
    verify_stopping_point(search, depth, expected, closing, observed_nodes)
}

fn verify_stopping_point(
    search: &Search,
    depth: u8,
    expected: u8,
    closing: bool,
    observed_nodes: Option<u64>,
) -> io::Result<()> {
    if let Some((actual, limit)) = observed_nodes.zip(search.limits.nodes)
        && actual > limit
    {
        return Err(io::Error::other(format!(
            "entered {actual} nodes with limit {limit}"
        )));
    }
    if count_variations(search) == 0 || may_end_early(search, closing) || depth == expected {
        return Ok(());
    }
    if let Some(limit) = search.limits.nodes {
        // UCI reports only finished depths. The disposable counter also
        // observes the part of a depth discarded at the limit.
        if let Some(actual) = observed_nodes
            && actual < limit
        {
            return Err(node_limit_not_exhausted(limit, actual));
        }
        return Ok(());
    }
    Err(io::Error::other(format!(
        "search ended at depth {depth}, expected {expected}"
    )))
}

fn node_limit_not_exhausted(limit: u64, actual: u64) -> io::Error {
    io::Error::other(format!(
        "node-limited search ended early before {limit} nodes (observed {actual})"
    ))
}

#[cfg(test)]
mod controls {
    use std::{io, time::Instant};

    use super::super::super::FakeEngine;
    use super::super::{INTERRUPTED_MATE, NodeObservations, play};

    const SESSION: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/multipv/sessions/finished-depths.uci"
    ));

    // The staged session names these three moves in its records and comments.
    // The other two lines need only be legal and ordered for this control.
    const FIRST: [&str; 3] = [
        "info depth 1 seldepth 1 multipv 1 score mate 1 nodes 3 nps 3000 time 1 pv g6g7",
        "info depth 1 seldepth 1 multipv 2 score cp 1070 nodes 3 nps 3000 time 1 pv g6g5",
        "info depth 1 seldepth 1 multipv 3 score cp 1059 nodes 3 nps 3000 time 1 pv g6f5",
    ];
    const SECOND: [&str; 3] = [
        "info depth 2 seldepth 2 multipv 1 score mate 1 nodes 6 nps 6000 time 1 pv g6g7",
        "info depth 2 seldepth 2 multipv 2 score cp 1049 nodes 6 nps 6000 time 1 pv g6g5",
        "info depth 2 seldepth 2 multipv 3 score cp 1041 nodes 6 nps 6000 time 1 pv g6f5",
    ];
    const EXTRA: &str =
        "info depth 2 seldepth 2 multipv 4 score cp 0 nodes 6 nps 6000 time 1 pv f6e5";
    const BEST: &str = "bestmove g6g7";
    const INTERRUPTED: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/go-mate/sessions/interrupted-depth.uci"
    ));
    const HELD_MATE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/go-mate/sessions/go-infinite-mate.uci"
    ));

    fn fake(replies: impl IntoIterator<Item = Vec<&'static str>>) -> FakeEngine<'static> {
        FakeEngine {
            replies: replies.into_iter().collect(),
            stdout: std::collections::VecDeque::new(),
            started: Instant::now(),
        }
    }

    #[test]
    fn an_interrupted_mate_cannot_replace_the_last_finished_depth() -> io::Result<()> {
        const FIRST_REPORT: &str = "info depth 1 seldepth 2 multipv 1 score cp 1306 nodes 40 nps 40000 time 1 pv c6b7 a8a7";
        const PARTIAL_AT_LIMIT: &str = "info depth 2 seldepth 3 multipv 1 score mate 2 nodes 48 nps 48000 time 1 pv h7c7 a8a7 c7b7";
        const PARTIAL_EARLY: &str = "info depth 2 seldepth 3 multipv 1 score mate 2 nodes 47 nps 47000 time 1 pv h7c7 a8a7 c7b7";
        const FINISHED_MOVE: &str = "bestmove c6b7 ponder a8a7";
        const PARTIAL_MOVE: &str = "bestmove h7c7 ponder a8a7";
        let replay = |observed, replies| {
            let (send, receive): (_, NodeObservations) = std::sync::mpsc::channel();
            send.send(Ok(format!("iteration-18 nodes {observed}")))
                .map_err(io::Error::other)?;
            play(
                INTERRUPTED_MATE,
                INTERRUPTED,
                fake([vec![], replies, vec![]]),
                Some(&receive),
            )
        };
        replay(48, vec![FIRST_REPORT, FINISHED_MOVE])?;
        for (observed, replies, diagnostic) in [
            (
                48,
                vec![FIRST_REPORT, PARTIAL_AT_LIMIT, PARTIAL_MOVE],
                "reported depth 2, expected only 1",
            ),
            (
                47,
                vec![FIRST_REPORT, PARTIAL_EARLY, PARTIAL_MOVE],
                "ended early before 48 nodes (observed 47)",
            ),
            (
                47,
                vec![FIRST_REPORT, FINISHED_MOVE],
                "ended early before 48 nodes (observed 47)",
            ),
            (
                48,
                vec![FIRST_REPORT, PARTIAL_MOVE],
                "principal variation starts with c6b7",
            ),
        ] {
            let error = replay(observed, replies).expect_err("fault escaped the structural check");
            let message = error.to_string();
            assert!(
                message.starts_with("go-mate/sessions/interrupted-depth.uci:"),
                "{error}"
            );
            assert!(message.contains(diagnostic), "{error}");
        }
        Ok(())
    }

    #[test]
    fn a_held_mate_finishes_its_group_but_refuses_a_later_depth() -> io::Result<()> {
        let [first, second, third] = FIRST;
        let [late, ..] = SECOND;
        let replay = |document, reports, before_release| {
            play(
                "go-infinite-mate",
                document,
                fake([
                    vec![],
                    reports,
                    before_release,
                    vec![BEST],
                    vec!["readyok"],
                    vec![],
                ]),
                None,
            )
        };
        replay(HELD_MATE, vec![first], vec!["readyok"])?;
        let error = replay(HELD_MATE, vec![first], vec![late, "readyok"])
            .expect_err("late depth escaped the structural check");
        assert!(
            error
                .to_string()
                .contains("after a qualifying first-place mate at depth 1"),
            "{error}"
        );

        let multipv = HELD_MATE.replace(
            "> go infinite mate 1",
            "> setoption name MultiPV value 3\n> go infinite mate 1",
        );
        play(
            "go-infinite-mate-with-variations",
            &multipv,
            fake([
                vec![],
                vec![],
                vec![first, second, third],
                vec!["readyok"],
                vec![BEST],
                vec!["readyok"],
                vec![],
            ]),
            None,
        )
    }

    #[test]
    fn only_the_side_to_moves_clock_changes_the_default_depth() -> io::Result<()> {
        const PARAMETERS: &str = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/uci/sessions/go-parameters.uci"
        ));
        let other_clock = PARAMETERS
            .lines()
            .find(|line| *line == "> go btime 60000")
            .unwrap();
        let own_clock = PARAMETERS
            .lines()
            .find(|line| *line == "> go wtime 60000")
            .unwrap();
        let reports = [
            "info depth 1 seldepth 1 multipv 1 score cp 36 nodes 20 nps 20000 time 1 pv g1f3",
            "info depth 2 seldepth 2 multipv 1 score cp 0 nodes 40 nps 40000 time 1 pv g1f3",
            "info depth 3 seldepth 3 multipv 1 score cp 35 nodes 60 nps 60000 time 1 pv g1f3",
            "info depth 4 seldepth 4 multipv 1 score cp 0 nodes 80 nps 80000 time 1 pv g1f3",
            "info depth 5 seldepth 5 multipv 1 score cp 33 nodes 100 nps 100000 time 1 pv g1f3",
        ];
        let replay = |go, reports: &[&'static str]| {
            let document =
                format!("> position startpos\n{go}\n< bestmove {{legal}}\n> quit\n! exit\n");
            let mut replies = reports.to_vec();
            replies.push("bestmove g1f3");
            play(
                "go-parameters",
                &document,
                fake([vec![], replies, vec![]]),
                None,
            )
        };
        replay(other_clock, &reports[..4])?;
        replay(own_clock, &reports[..1])?;
        replay(own_clock, &reports)?;
        for (reports, diagnostic) in [
            (&reports[..1], "search ended at depth 1, expected 4"),
            (&reports[..], "reported depth 5 beyond the depth limit"),
        ] {
            let error =
                replay(other_clock, reports).expect_err("the other clock changed the search");
            assert!(error.to_string().contains(diagnostic), "{error}");
        }
        Ok(())
    }

    fn staged_replay(first: &[&'static str], second: &[&'static str]) -> io::Result<()> {
        let mut output = [first, second].concat();
        output.push(BEST);
        play(
            "staged-multipv",
            SESSION,
            fake([vec![], vec![], output, vec![]]),
            None,
        )
    }

    #[test]
    fn staged_multipv_rejects_incomplete_extra_and_skipped_reports() -> io::Result<()> {
        staged_replay(&FIRST, &SECOND)?;
        let (first, _) = FIRST.split_at(1);
        let (second, _) = SECOND.split_at(1);
        let mut extra = SECOND.to_vec();
        extra.push(EXTRA);
        for (first, second, diagnostic) in [
            (first, &SECOND[..], "depth 1 has 1 variations, expected 3"),
            (&FIRST[..], second, "depth 2 has 1 variations, expected 3"),
            (
                &FIRST[..],
                extra.as_slice(),
                "unexpected multipv 4 at depth 2",
            ),
            (&[][..], &SECOND[..], "expected finished depth 1, got 2"),
            (&FIRST[..], &[][..], "search ended at depth 1, expected 2"),
        ] {
            let failure =
                staged_replay(first, second).expect_err("fault escaped the structural check");
            assert!(failure.to_string().contains(diagnostic), "{failure}");
        }
        Ok(())
    }

    #[test]
    fn changing_multipv_recounts_eligible_searchmoves_for_each_go() -> io::Result<()> {
        let position = SESSION
            .lines()
            .find(|line| line.starts_with("> position "))
            .ok_or_else(|| io::Error::other("missing staged position"))?;
        let session = format!(
            "{position}\n> go depth 1\n< bestmove {{legal}}\n\
             > setoption name MultiPV value 3\n> go depth 1 searchmoves g6g7 g6g5 g6g5\n\
             < bestmove {{legal}}\n> quit\n! exit\n"
        );
        let [winning, following, extra] = FIRST;
        let run = |second| {
            play(
                "changed-multipv",
                &session,
                fake([vec![], vec![winning, BEST], vec![], second, vec![]]),
                None,
            )
        };
        run(vec![winning, following, BEST])?;
        let missing = run(vec![winning, BEST]).expect_err("fault escaped the structural check");
        assert!(missing.to_string().contains("expected 2"), "{missing}");
        let extra = run(vec![winning, following, extra, BEST])
            .expect_err("fault escaped the structural check");
        assert!(
            extra.to_string().contains("unexpected multipv 3"),
            "{extra}"
        );
        Ok(())
    }

    fn node_replay(go: &str, observed: &str, info: &[&'static str]) -> io::Result<()> {
        let position = SESSION
            .lines()
            .find(|line| line.starts_with("> position "))
            .ok_or_else(|| io::Error::other("missing staged position"))?;
        let (send, receive): (_, NodeObservations) = std::sync::mpsc::channel();
        send.send(Ok(format!("iteration-18 nodes {observed}")))
            .map_err(io::Error::other)?;
        let mut output = info.to_vec();
        output.push(BEST);
        let transcript = format!("{position}\n> {go}\n< bestmove {{legal}}\n> quit\n! exit\n");
        play(
            "observed-node-limit",
            &transcript,
            fake([vec![], output, vec![]]),
            Some(&receive),
        )
    }

    #[test]
    fn a_node_limit_can_end_before_depth_only_when_it_is_exhausted() -> io::Result<()> {
        let (first, _) = FIRST.split_at(1);
        node_replay("go nodes 6", "6", &[])?;
        node_replay("go nodes 6 depth 2", "6", first)?;
        node_replay("go nodes 6 depth 1", "3", first)?;
        node_replay("go nodes 6 movetime 1", "3", first)?;
        for go in ["go nodes 6", "go nodes 6 depth 2"] {
            let failure =
                node_replay(go, "3", first).expect_err("fault escaped the structural check");
            assert!(
                failure.to_string().contains("ended early before 6 nodes"),
                "{failure}"
            );
        }
        Ok(())
    }

    #[test]
    fn tablebase_rank_precedes_score_and_a_tied_rank_still_orders_scores() -> io::Result<()> {
        use super::super::super::{HANG_TIMEOUT, Session};
        let mut session = Session::new(fake([]), HANG_TIMEOUT);
        session.track_input(b"go depth 1\n");
        let search = session
            .searches
            .front_mut()
            .ok_or_else(|| io::Error::other("missing test search"))?;

        // Use the two ordinary score records from the staged session, in
        // reversed score order. Only a better tablebase rank can put the
        // lower score ahead of the higher score.
        super::check_rank_order(search, 1, Some(0), 1059)?;
        let failure = super::check_rank_order(search, 2, Some(0), 1070)
            .expect_err("fault escaped the structural check");
        assert!(
            failure.to_string().contains("within tablebase rank"),
            "{failure}"
        );
        super::check_rank_order(search, 2, Some(-1), 1070)?;
        Ok(())
    }
}

#[test]
fn a_candidate_move_does_not_change_the_common_dtz_repetition_flag() -> io::Result<()> {
    use shakmaty::Position as _;

    use super::super::{principal_variation::Tables, reference_position, repository_root};

    // Coordinator control, checked with python-chess 1.11.2 and the committed
    // KRPvK tables. Both child probes give WDL -2 and DTZ -2, with no distance
    // tie breaker and no third occurrence. Only e2e1 repeats a position.
    let game = reference_position(
        "fen 7k/8/8/8/8/8/1P6/R3K3 b - - 0 1 moves h8g8 e1e2 g8h8".split_ascii_whitespace(),
    )
    .map_err(io::Error::other)?;
    let directory = repository_root().join("verification/fixtures/syzygy");
    let tables = Tables::open([directory.as_path()])?;
    let eligible = ["e2e1".to_owned(), "e2e3".to_owned()];
    assert_eq!(game.chess.halfmoves(), 3);
    for movement in &eligible {
        assert_eq!(
            tables.rank_of(&game.earlier, &game.chess, &eligible, movement)?,
            Some(0),
            "{movement}: the two eligible moves belong to the same rank"
        );
    }
    Ok(())
}

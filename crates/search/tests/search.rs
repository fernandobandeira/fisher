#[path = "../src/tests/support/node_budget.rs"]
mod node_budget;

#[path = "../src/tests/support/draw_policy.rs"]
mod draw_policy;
#[path = "../src/tests/support/draw_rules.rs"]
mod draw_rules;
#[path = "../src/tests/support/mate_in_two.rs"]
mod mate_in_two;
#[path = "../src/tests/support/perft.rs"]
mod perft;
#[path = "../src/tests/support/principal_variation.rs"]
mod principal_variation;

use std::{error::Error, num::NonZeroU8};

use perft::check_perft;
use rules::Position;
use search::{
    FinishedResult, MoveOrderMemory, Score, SearchResult, TranspositionTable, minimax,
    minimax_variations_with_tablebase,
};
use shakmaty::{CastlingMode, Chess, fen::Fen};

type TestResult = Result<(), Box<dyn Error>>;

/// The kings far apart and the pawns blocked: no capture, promotion or
/// check within five plies, so nothing is tried past the horizon there and
/// its node totals are the same whether the search stops at the horizon or
/// looks past it (fisher-r6y D145; expectations/past-the-horizon/README.md,
/// "What replaces the 59 of D38").
///
/// The halfmove clock of 98 makes the totals hold under any evaluation too
/// (fisher-b2e.3): every move is a king move, so each reply at ply 2 reaches
/// a halfmove clock of 100 and scores 0 by D119, whatever the evaluation.
/// With the clock at 0 the replies scored 0 by the material count alone;
/// under `PeSTO`'s tables they score apart and the total depends on the
/// order of moves (expectations/piece-square-tables/README.md).
const BLOCKED_PAWNS: &str = "4k3/8/8/p7/P7/8/8/4K3 w - - 98 50";

/// The blocked pawns one ply nearer the fifty-move rule: every root move
/// reaches a halfmove clock of 100 and scores 0, so all five tie under any
/// evaluation (fisher-b2e.3; expectations/searchmoves/
/// reference.py `--past-the-horizon`, under each `--evaluation`).
const BLOCKED_PAWNS_AT_THE_RULE: &str = "4k3/8/8/p7/P7/8/8/4K3 w - - 99 50";

/// The same once the search looks past the horizon (fisher-esh.5): each
/// published position at depth 1 scores every legal move, one variation
/// each, and plays at least that many nodes. A total there also counts the
/// moves played past the horizon (D144), so the published count stays exact
/// only where nothing is tried there, as at the starting position
/// (`equal_scores_keep_the_first_legal_move`).
#[test]
fn depth_one_searches_each_legal_move_past_the_horizon() -> TestResult {
    let _budget = node_budget::measured_budget(50_814, 33_620);
    check_perft(1, |fen, depth| {
        let position = Position::from_fen(fen)?;
        let every = search_variations(&position, depth, NonZeroU8::MAX, || false)
            .ok_or("expected a finished result")?;
        let root_moves = u64::try_from(every.variations.len())?;
        let nodes = checked_minimax(&position, depth)?.nodes;
        assert!(nodes >= root_moves, "{fen}: {nodes} nodes");
        Ok(root_moves)
    })
}

#[test]
fn depth_two_counts_only_moves_played() -> TestResult {
    // The first root move costs 1 + 5 nodes. Each of the other 4 costs
    // 1 + 1: its first reply already scores 0, a draw by the fifty-move
    // rule, and cuts off. Whatever the order of moves and the evaluation, 14
    // (expectations/past-the-horizon/README.md; fisher-b2e.3).
    assert_eq!(
        checked_minimax(&Position::from_fen(BLOCKED_PAWNS)?, 2)?.nodes,
        14
    );
    Ok(())
}

fn reference_position(fen: &str) -> Result<Chess, Box<dyn Error>> {
    Ok(fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?)
}

/// Searches `fen` and checks the principal variation under D5.
fn search_and_replay(fen: &str, depth: u8) -> Result<SearchResult, Box<dyn Error>> {
    let result = checked_minimax(&Position::from_fen(fen)?, depth)?;
    assert_eq!(
        result.principal_variation.first().copied(),
        result.best_move,
        "{fen}"
    );
    principal_variation::verify(
        &reference_position(fen)?,
        depth,
        score_value(result.score),
        result.principal_variation.iter().copied().map(move_text),
    )?;
    Ok(result)
}

/// `search_and_replay` for the search of fisher-esh.5, whose variation may
/// run past the depth (fisher-r6y D141 to D143).
fn search_and_replay_past_the_horizon(
    fen: &str,
    depth: u8,
) -> Result<SearchResult, Box<dyn Error>> {
    let result = checked_minimax(&Position::from_fen(fen)?, depth)?;
    assert_eq!(
        result.principal_variation.first().copied(),
        result.best_move,
        "{fen}"
    );
    replay_past_the_horizon(
        &reference_position(fen)?,
        depth,
        score_value(result.score),
        result.principal_variation.iter().copied().map(move_text),
    )?;
    Ok(result)
}

/// The replay of D5 for a variation of fisher-esh.5's search from a root
/// given alone, under the draws the search on main scores: D119, and the
/// second occurrence of a position after the root (D121, fisher-esh.11).
fn replay_past_the_horizon(
    start: &Chess,
    depth: u8,
    score: i32,
    variation: impl IntoIterator<Item: AsRef<str>>,
) -> Result<(), String> {
    principal_variation::verify_past_the_horizon_drawn_by(
        |game: &[Chess]| draw_policy::drawn_by_rule_or_second_occurrence(game, 0),
        |_, _| None,
        &[],
        start,
        depth,
        score,
        variation,
    )
}

fn score_value(score: Score) -> i32 {
    match score {
        Score::Centipawns(value) => value,
        Score::Mate { plies, winning } => {
            let value = principal_variation::MATE_SCORE - i32::from(plies);
            if winning { value } else { -value }
        }
    }
}

#[test]
fn replay_rejects_a_variation_that_does_not_support_the_score() -> TestResult {
    replay_rejects_an_unsupported_variation(500)
}

/// The check above once the replay evaluates by `PeSTO`'s tables
/// (fisher-b2e.3): after Rxa7, `7k/R7/8/8/8/8/8/7K b` evaluates to -521
/// for Black (expectations/piece-square-tables/pesto.py), so cp 521 for
/// White.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn replay_rejects_a_variation_that_does_not_support_the_score_under_the_tables() -> TestResult {
    replay_rejects_an_unsupported_variation(521)
}

fn replay_rejects_an_unsupported_variation(after_the_capture: i32) -> TestResult {
    let start = reference_position("7k/q7/8/8/8/8/8/R6K w - - 0 1")?;
    // After Rxa7 White is a rook ahead. A variation that keeps the queen on
    // the board, or stops short of the depth, does not support that score.
    principal_variation::verify(&start, 1, after_the_capture, ["a1a7"])?;
    assert!(principal_variation::verify(&start, 1, after_the_capture, ["a1a2"]).is_err());
    assert!(principal_variation::verify(&start, 1, -400, ["a1a7"]).is_err());
    assert!(principal_variation::verify(&start, 2, after_the_capture, ["a1a7"]).is_err());
    assert!(principal_variation::verify(&start, 1, after_the_capture, ["a1a8"]).is_err());
    Ok(())
}

fn check_mate_in_two(records: impl IntoIterator<Item = mate_in_two::Record>) -> TestResult {
    for record in records {
        let result = search_and_replay(record.fen, 4)?;
        assert_eq!(
            result.score,
            Score::Mate {
                plies: 3,
                winning: true
            },
            "{}",
            record.id
        );
        assert_eq!(
            result.best_move.map(move_text).as_deref(),
            Some(record.published_move),
            "{}",
            record.id
        );
    }
    Ok(())
}

#[test]
fn first_ten_published_mates_in_two() -> TestResult {
    let _budget = node_budget::measured_budget(112_102, 31_955);
    // The first record is Lichess puzzle 000Zo. Its README says exactly one
    // legal move forces the checkmate, so the chosen move is the published one.
    check_mate_in_two(mate_in_two::records()?.into_iter().take(10))
}

#[test]
#[ignore = "run in release mode for every published mate-in-two position"]
fn all_published_mates_in_two() -> TestResult {
    let _budget = node_budget::release_budget(1_000_000);
    let records = mate_in_two::records()?;
    // The published table is documented as containing 100 positions.
    assert_eq!(records.len(), 100);
    check_mate_in_two(records)
}

#[test]
fn mate_in_one_scores_as_a_win() -> TestResult {
    // Qb7 gives check and covers a7 and b8. The white king protects b7.
    let result = search_and_replay("k7/8/1QK5/8/8/8/8/8 w - - 0 1", 2)?;
    assert_eq!(
        result.score,
        Score::Mate {
            plies: 1,
            winning: true
        }
    );
    assert_eq!(result.best_move.map(move_text).as_deref(), Some("b6b7"));
    Ok(())
}

/// The same position once the search looks past the horizon (fisher-r6y
/// D141, D151; the seventh exchange of expectations/past-the-horizon/).
/// Qxb6 stalemates, which scores 0 also at the horizon. Qa6+ forces Kb8,
/// and Qxb6+ takes the pawn past the horizon: cp 900, the only best move at
/// depths 1 and 2 (the reference in the tests of `search`, `print`, without
/// cutoffs: 53 and 209 nodes).
#[test]
fn stalemate_on_the_horizon_scores_0_past_it() -> TestResult {
    stalemate_on_the_horizon(900)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): b5a6 alone is
/// best at depths 1 and 2, cp 935 (expectations/searchmoves/reference.py
/// `--past-the-horizon --evaluation=tables`, 53 and 209 nodes).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn stalemate_on_the_horizon_scores_0_past_it_under_the_tables() -> TestResult {
    stalemate_on_the_horizon(935)
}

fn stalemate_on_the_horizon(score: i32) -> TestResult {
    let fen = "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1";
    for depth in [1, 2] {
        let result = search_and_replay_past_the_horizon(fen, depth)?;
        assert_eq!(result.score, Score::Centipawns(score), "depth {depth}");
        assert_eq!(
            result.best_move.map(move_text).as_deref(),
            Some("b5a6"),
            "depth {depth}"
        );
    }
    Ok(())
}

#[test]
fn free_capture_scores_the_material_left() -> TestResult {
    free_capture(500)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): a1a7 alone, cp
/// 521 (reference.py `--past-the-horizon --evaluation=tables`).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn free_capture_scores_the_material_left_under_the_tables() -> TestResult {
    free_capture(521)
}

fn free_capture(score: i32) -> TestResult {
    // Rxa7 wins the queen, leaving White a rook ahead.
    let result = search_and_replay("7k/q7/8/8/8/8/8/R6K w - - 0 1", 1)?;
    assert_eq!(result.score, Score::Centipawns(score));
    Ok(())
}

/// The same score past the horizon (the reference in the tests of
/// `search`, `print`, without cutoffs: cp 1500 at depth 2), where the
/// variation may run past the depth: several moves reach it, some through
/// Rxa7 after the depth.
#[test]
fn free_knight_capture_keeps_the_remaining_material_past_the_horizon() -> TestResult {
    free_knight_capture(1_500)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): cp 1577 at depth
/// 2, d1d4 alone (reference.py `--past-the-horizon --evaluation=tables`,
/// 2854 nodes).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn free_knight_capture_keeps_the_remaining_material_under_the_tables() -> TestResult {
    free_knight_capture(1_577)
}

fn free_knight_capture(score: i32) -> TestResult {
    let result = search_and_replay_past_the_horizon("7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1", 2)?;
    assert_eq!(result.score, Score::Centipawns(score));
    Ok(())
}

/// The same position once the search looks past the horizon (the first
/// exchange of expectations/past-the-horizon/). At depth 1 Qxd5 cxd5 is
/// seen, -100, and a quiet move keeps 700. At depth 2 Qc2 or Qc1 wins the
/// pawn on c6 past the horizon whatever Black plays, for 800 (the reference
/// in the tests of `search`, `print`, without cutoffs: d1c2 d5d4 c2c6).
#[test]
fn quiet_move_beats_a_capture_taken_back_past_the_horizon() -> TestResult {
    quiet_move_beats_a_capture_taken_back([700, 800])
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): at depth 1 d1g4
/// alone, cp 809; at depth 2 d1c2 or d1c1, cp 840, which still win the
/// pawn on c6 past the horizon (reference.py `--past-the-horizon
/// --evaluation=tables`: d1c2 h8g7 c2c6, d1c1 h8g7 c1c6).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn quiet_move_beats_a_capture_taken_back_under_the_tables() -> TestResult {
    quiet_move_beats_a_capture_taken_back([809, 840])
}

fn quiet_move_beats_a_capture_taken_back([at_one, at_two]: [i32; 2]) -> TestResult {
    let fen = "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1";
    let first = search_and_replay_past_the_horizon(fen, 1)?;
    assert_eq!(first.score, Score::Centipawns(at_one));
    assert_ne!(first.best_move.map(move_text).as_deref(), Some("d1d5"));
    let second = search_and_replay_past_the_horizon(fen, 2)?;
    assert_eq!(second.score, Score::Centipawns(at_two));
    assert!(
        matches!(
            second.best_move.map(move_text).as_deref(),
            Some("d1c2" | "d1c1")
        ),
        "{:?}",
        second.best_move.map(move_text)
    );
    Ok(())
}

#[test]
fn checkmated_root_has_no_move_variation_or_nodes() -> TestResult {
    // Qb7 and Qg7 give check, protected by the white king, and cover every
    // square the black king could go to.
    for fen in [
        "k7/1Q6/2K5/8/8/8/8/8 b - - 0 1",
        "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1",
    ] {
        for depth in [1, 4] {
            let result = search_and_replay(fen, depth)?;
            assert_eq!(result.best_move, None, "{fen}");
            assert_eq!(
                result.score,
                Score::Mate {
                    plies: 0,
                    winning: false
                },
                "{fen}"
            );
            assert_eq!(result.nodes, 0, "{fen}");
            assert_eq!(result.principal_variation, [], "{fen}");
        }
    }
    Ok(())
}

#[test]
fn stalemated_root_has_no_move_variation_or_nodes() -> TestResult {
    // The black king on h8 is not in check, and the queen on f7 and the king
    // on g6 cover g8, g7 and h7.
    let result = search_and_replay("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 4)?;
    assert_eq!(result.best_move, None);
    assert_eq!(result.score, Score::Centipawns(0));
    assert_eq!(result.nodes, 0);
    assert_eq!(result.principal_variation, []);
    Ok(())
}

#[test]
fn depth_zero_has_no_move_or_variation() -> TestResult {
    let result = search_and_replay(&Position::starting().to_fen(), 0)?;
    assert_eq!(result.best_move, None);
    assert_eq!(result.score, Score::Centipawns(0));
    assert_eq!(result.nodes, 0);
    assert_eq!(result.principal_variation, []);
    Ok(())
}

#[test]
fn equal_scores_keep_the_first_legal_move() -> TestResult {
    let position = Position::starting();
    // None of the starting position's 20 legal moves changes the material.
    let first = position.legal_moves().into_iter().next();
    let result = checked_minimax(&position, 1)?;
    assert_eq!(result.best_move, first);
    assert_eq!(result.score, Score::Centipawns(0));
    assert_eq!(result.nodes, 20);
    Ok(())
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3), where the
/// starting position's moves no longer tie: g1f3 alone is best, cp 36, and
/// depth 1 still plays the 20 published moves and nothing past the horizon.
/// The tie comes from `8/8/4p3/8/8/3B4/5K2/2k5 b`, found by a seeded search
/// with the reference: to depth 1 c1b2, the first legal move, and c1d2 tie
/// at cp -203, in 4 nodes (reference.py `--past-the-horizon
/// --evaluation=tables`; the same position witnesses the tie of
/// deepening/tests/game.rs). By the material count g1f3 ties at cp 0 and is
/// not the first legal move, so this fails on today's search.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn equal_scores_keep_the_first_legal_move_under_the_tables() -> TestResult {
    let starting = checked_minimax(&Position::starting(), 1)?;
    assert_eq!(starting.best_move.map(move_text).as_deref(), Some("g1f3"));
    assert_eq!(starting.score, Score::Centipawns(36));
    assert_eq!(starting.nodes, 20);

    let position = Position::from_fen("8/8/4p3/8/8/3B4/5K2/2k5 b - - 0 1")?;
    let first = position.legal_moves().into_iter().next();
    assert_eq!(first.map(move_text).as_deref(), Some("c1b2"));
    let result = checked_minimax(&position, 1)?;
    assert_eq!(result.best_move, first);
    assert_eq!(result.score, Score::Centipawns(-203));
    assert_eq!(result.nodes, 4);
    Ok(())
}

fn move_text(movement: rules::Move) -> String {
    let promotion = match movement.promotion() {
        Some(rules::Promotion::Knight) => "n",
        Some(rules::Promotion::Bishop) => "b",
        Some(rules::Promotion::Rook) => "r",
        Some(rules::Promotion::Queen) => "q",
        None => "",
    };
    format!("{}{}{promotion}", movement.from(), movement.to())
}

#[test]
fn checks_for_an_interrupt_before_each_node() -> TestResult {
    let position = Position::from_fen(BLOCKED_PAWNS)?;
    // The count for a single depth of 2 (`depth_two_counts_only_moves_played`).
    // The first root move and its 5 replies are nodes 1 to 6, so node 7 is
    // the second root move.
    let nodes = 14;
    for interrupt_at in [1, 2, 7, nodes] {
        let mut interrupt_checks = 0;
        let result = search_variations(&position, 2, NonZeroU8::MIN, || {
            interrupt_checks += 1;
            interrupt_checks >= interrupt_at
        });
        assert!(result.is_none(), "interrupt at node {interrupt_at}");
        assert_eq!(interrupt_checks, interrupt_at);
    }
    let mut interrupt_checks = 0;
    let result = search_variations(&position, 2, NonZeroU8::MIN, || {
        interrupt_checks += 1;
        false
    });
    assert_eq!(interrupt_checks, nodes);
    assert_eq!(
        result.map(SearchResult::from),
        Some(checked_minimax(&position, 2)?)
    );
    Ok(())
}

#[test]
#[should_panic(expected = "search exceeded its test node budget")]
fn exhausting_the_default_budget_fails_even_when_the_caller_will_interrupt() {
    let mut interrupt_checks = 0;
    let result = search_variations(&Position::starting(), 5, NonZeroU8::MAX, || {
        interrupt_checks += 1;
        interrupt_checks == 5_002
    });
    // A search that stops at the 5,001st callback must fail before this
    // assertion can mistake budget exhaustion for the caller's stop.
    assert!(result.is_none());
}

#[test]
fn does_not_check_for_an_interrupt_at_the_root() {
    let position = Position::starting();
    assert_eq!(
        search_variations(&position, 0, NonZeroU8::MIN, || true).map(SearchResult::from),
        Some(minimax(&position, 0))
    );
}

#[test]
fn interruptible_search_scores_a_mate_before_the_horizon() -> TestResult {
    // Qb7 is protected by the white king and covers a7 and b8.
    let root = Position::from_fen("k7/8/1QK5/8/8/8/8/8 w - - 0 1")?;
    let result = search_variations(&root, 2, NonZeroU8::MIN, || false)
        .ok_or("expected a finished result")?;

    assert_eq!(
        result.score,
        Score::Mate {
            plies: 1,
            winning: true,
        }
    );
    Ok(())
}

/// Preflights the public search with an empty table and a node limit.
/// A runaway mutant fails the test before reaching the entry point with
/// no stop callback.
fn checked_minimax(position: &Position, depth: u8) -> Result<SearchResult, Box<dyn Error>> {
    let mut table = TranspositionTable::of_mib(0).ok_or("could not create empty table")?;
    let (finished, _) = minimax_variations_with_tablebase(
        position,
        &[],
        depth,
        NonZeroU8::MIN,
        &mut MoveOrderMemory::default(),
        (&mut table, None),
        &mut node_budget::with_node_budget(|| false),
    )?;
    finished.ok_or("search did not finish")?;
    Ok(minimax(position, depth))
}

fn search_variations(
    root: &Position,
    depth: u8,
    requested: NonZeroU8,
    interrupted: impl FnMut() -> bool,
) -> Option<FinishedResult> {
    // Exercise all outcomes of one search instantiation for LLVM region coverage.
    let interrupted: &mut dyn FnMut() -> bool = &mut node_budget::with_node_budget(interrupted);
    minimax_variations_with_tablebase(
        root,
        &[],
        depth,
        requested,
        &mut MoveOrderMemory::default(),
        (&mut TranspositionTable::default(), None),
        interrupted,
    )
    .ok()
    .and_then(|(result, _)| result)
}

#[test]
fn several_variations_keep_legal_move_order_on_ties() -> TestResult {
    // Whatever the evaluation, every root move ties at 0 (fisher-b2e.3): at
    // depth 1 from the blocked pawns at a halfmove clock of 99, where each
    // root move reaches a clock of 100 and is a draw by D119; at depth 2 from
    // the blocked pawns at 98, where each reply is that draw, so every root
    // move is searched through its replies and scores 0 (reference.py
    // `--past-the-horizon` under each `--evaluation`: 30 moves). At the
    // starting position, which this check used before, the moves tied by the
    // material count alone.
    for (fen, depth) in [(BLOCKED_PAWNS_AT_THE_RULE, 1), (BLOCKED_PAWNS, 2)] {
        let root = Position::from_fen(fen)?;
        let legal_moves = root.legal_moves();
        assert_eq!(legal_moves.len(), 5);
        for requested in [2, 3, 255] {
            let requested = NonZeroU8::new(requested).ok_or("expected a positive setting")?;
            // D48 keeps legal move order on these ties.
            let expected: Vec<_> = legal_moves
                .iter()
                .take(usize::from(requested.get()))
                .map(Some)
                .collect();
            let result = search_variations(&root, depth, requested, || false)
                .ok_or("expected a finished result")?;
            let actual: Vec<_> = result
                .variations
                .iter()
                .map(|(_, moves)| moves.first())
                .collect();
            assert_eq!(actual, expected, "{fen} at depth {depth}");
        }
    }
    Ok(())
}

#[test]
fn tied_root_moves_keep_legal_order_across_the_last_requested_place() -> TestResult {
    let root = Position::from_fen("k7/8/1QK5/8/8/8/8/8 w - - 99 50")?;
    // At depth one, Qb7 is checkmate, mate 1. Every other move reaches a
    // halfmove clock of 100 without checkmate and scores 0 by D119, so 22
    // moves tie at 0 whatever the evaluation (fisher-b2e.3; expectations/
    // searchmoves/reference.py `--past-the-horizon` under each
    // `--evaluation`, 23 nodes). `7k/n7/8/8/8/8/8/R6K w`, which this check
    // used before, tied its quiet moves at 200 by the material count alone.
    let (mates, others): (Vec<_>, Vec<_>) = root
        .legal_moves()
        .into_iter()
        .partition(|&movement| move_text(movement) == "b6b7");
    assert_eq!(mates.len(), 1);
    assert!(others.len() > 2, "the tie must extend past rank three");
    let expected: Vec<_> = mates
        .into_iter()
        .map(|movement| {
            (
                Score::Mate {
                    plies: 1,
                    winning: true,
                },
                vec![movement],
            )
        })
        .chain(
            others
                .into_iter()
                .take(2)
                .map(|movement| (Score::Centipawns(0), vec![movement])),
        )
        .collect();
    let requested = NonZeroU8::new(3).ok_or("expected a positive setting")?;
    let result =
        search_variations(&root, 1, requested, || false).ok_or("expected a finished result")?;
    assert_eq!(result.variations, expected);
    Ok(())
}

#[test]
fn one_requested_variation_matches_the_single_search() -> TestResult {
    let root = Position::starting();
    let result = search_variations(&root, 2, NonZeroU8::MIN, || false)
        .ok_or("expected a finished result")?;
    assert_eq!(result.variations.len(), 1);
    assert_eq!(SearchResult::from(result), checked_minimax(&root, 2)?);
    Ok(())
}

#[test]
fn refuses_a_partial_set_of_variations() -> TestResult {
    let root = Position::starting();
    for requested in [1, 2, 3, 255] {
        let requested = NonZeroU8::new(requested).ok_or("expected a positive setting")?;
        let mut checks = 0;
        let finished = search_variations(&root, 2, requested, || {
            checks += 1;
            false
        })
        .ok_or("expected a finished result")?;
        assert_eq!(finished.nodes, checks);
        for interrupt_at in [1, finished.nodes] {
            let mut checks = 0;
            let result = search_variations(&root, 2, requested, || {
                checks += 1;
                checks >= interrupt_at
            });
            assert!(result.is_none(), "setting {requested}, node {interrupt_at}");
            assert_eq!(checks, interrupt_at);
        }
    }
    Ok(())
}

#[test]
fn a_finished_root_can_have_no_variations() -> TestResult {
    let starting = Position::starting();
    let checkmate = Position::from_fen("k7/1Q6/2K5/8/8/8/8/8 b - - 0 1")?;
    let stalemate = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1")?;
    for (root, depth) in [(starting, 0), (checkmate, 1), (stalemate, 1)] {
        for requested in [1, 2, 3, 255] {
            let requested = NonZeroU8::new(requested).ok_or("expected a positive setting")?;
            let result = search_variations(&root, depth, requested, || true)
                .ok_or("expected a finished result")?;
            assert_eq!(result.variations, []);
            assert_eq!(SearchResult::from(result), minimax(&root, depth));
        }
    }
    Ok(())
}

/// fisher-esh.11, from the review of pull request #236: the replay of the
/// three search tests above takes the second occurrence after the root
/// (D121). At the fortress of `draws/second_occurrence.rs` (White to move,
/// every pawn blocked, Black's king forced between a8 and b8), at depth 5,
/// `h1g1 a8b8 g1h1 b8a8 h1g1` repeats the position after h1g1 at ply 5: a
/// draw, cp 0, worked out by hand there. The replay with D119 alone
/// rejected it.
#[test]
fn the_replay_past_the_horizon_ends_a_variation_at_a_second_occurrence() -> TestResult {
    replay_ends_a_variation_at_a_second_occurrence("k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1", -200)
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05), at the fortress that holds under them,
/// `k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1` (`FORTRESS_UNDER_THE_TABLES`
/// of the tests inside the crate): the same line draws at ply 5, and back at
/// the root after four plies the tables score it cp -78 for White
/// (`expectations/piece-square-tables/pesto.py`). fisher-b2e.4 removes the
/// `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_replay_past_the_horizon_ends_a_variation_at_a_second_occurrence_under_the_tables()
-> TestResult {
    replay_ends_a_variation_at_a_second_occurrence(
        "k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1",
        -78,
    )
}

fn replay_ends_a_variation_at_a_second_occurrence(fen: &str, at_the_root: i32) -> TestResult {
    let fortress = reference_position(fen)?;
    let back_to_the_root = ["h1g1", "a8b8", "g1h1", "b8a8"];
    let draw = ["h1g1", "a8b8", "g1h1", "b8a8", "h1g1"];
    replay_past_the_horizon(&fortress, 5, 0, draw)?;
    assert!(principal_variation::verify_past_the_horizon(&[], &fortress, 5, 0, draw).is_err());
    // A draw scores 0, and ends the variation.
    assert!(replay_past_the_horizon(&fortress, 5, -200, draw).is_err());
    let mut on = draw.to_vec();
    on.push("a8b8");
    assert!(replay_past_the_horizon(&fortress, 6, 0, on).is_err());
    // The root's own second occurrence, at ply 4, is no draw: the evaluation
    // at the end of the depth decides, and a variation that stops there short
    // of depth 5 supports nothing.
    replay_past_the_horizon(&fortress, 4, at_the_root, back_to_the_root)?;
    assert!(replay_past_the_horizon(&fortress, 4, 0, back_to_the_root).is_err());
    assert!(replay_past_the_horizon(&fortress, 5, 0, back_to_the_root).is_err());
    Ok(())
}

#[test]
fn the_replay_past_the_horizon_accepts_a_capture_taken_back() -> TestResult {
    replay_accepts_a_capture_taken_back(-100)
}

/// The check above once the replay evaluates by `PeSTO`'s tables
/// (fisher-b2e.3): after Qxd5 cxd5, `7k/8/8/3p4/8/8/8/7K w` evaluates to
/// -87 for White (expectations/piece-square-tables/pesto.py).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_replay_past_the_horizon_accepts_a_capture_taken_back_under_the_tables() -> TestResult {
    replay_accepts_a_capture_taken_back(-87)
}

fn replay_accepts_a_capture_taken_back(score: i32) -> TestResult {
    // fisher-esh.2: Qxd5 cxd5 leaves no queen and one black pawn. The tests
    // inside the crate hold the other cases.
    let start: Chess = "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1"
        .parse::<Fen>()?
        .into_position(CastlingMode::Standard)?;
    principal_variation::verify_past_the_horizon(&[], &start, 1, score, ["d1d5", "c6d5"])?;
    assert!(principal_variation::verify_after(&[], &start, 1, score, ["d1d5", "c6d5"]).is_err());
    Ok(())
}

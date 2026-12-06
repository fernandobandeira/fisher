#![cfg(test)]
//! The D13 and D48 checks for fisher-8hc.9. The tests here supply
//! hand-written variations before search can return several of them.

use std::{cmp::Reverse, error::Error, fmt::Display};

use rules::{Move, Position};
use shakmaty::{CastlingMode, Chess, fen::Fen};

use super::{
    comparison::{check_each_prefix, move_text, score_value, visit_comparison_corpus},
    draws::staged,
    plain_minimax::{
        PlainMinimax, plain_minimax, plain_minimax_after, scored_variations,
        scored_variations_after,
    },
    principal_variation,
};
use crate::Score;

type TestResult = Result<(), Box<dyn Error>>;
pub(super) type ScoredVariation<'a> = (Score, &'a [Move]);

/// The plain minimax the variations are held to. The D5 replay
/// (`principal_variation::verify`) scores a draw by rule 0 either way.
#[derive(Clone, Copy)]
enum Judge {
    /// `plain_minimax`, which knows no draw by rule.
    Plain,
    /// `plain_minimax_after` with no earlier positions: the draws by rule of
    /// D119, at every position but the root, as the replay applies them.
    WithTheDraws,
}

impl Judge {
    fn minimax(self, root: &Position, depth: u8) -> PlainMinimax {
        match self {
            Self::Plain => plain_minimax(root, depth),
            Self::WithTheDraws => plain_minimax_after(&[], root, depth),
        }
    }

    fn check_each_prefix(
        self,
        root: &Position,
        depth: u8,
        score: Score,
        moves: &[Move],
    ) -> Result<(), String> {
        match self {
            Self::Plain => check_each_prefix(root, depth, score, moves),
            Self::WithTheDraws => staged::check_each_prefix(&[], root, depth, score, moves),
        }
    }
}

/// Checks the same positions and depths as the every-commit comparison.
/// The closure searches without interruption. At a terminal root it must
/// return `Some(vec![])`, a finished result with no variations.
/// The existing setting-1 search's empty principal variation maps to
/// no first variation. A closure returning `None` failed to finish.
fn check_comparison_corpus(
    first_variation: impl Fn(&Position, u8) -> Option<(Score, Vec<Move>)>,
    search: impl FnMut(&Position, u8, u8) -> Option<Vec<(Score, Vec<Move>)>>,
) -> TestResult {
    check_corpus(
        Judge::Plain,
        |visit| visit_comparison_corpus(visit),
        first_variation,
        search,
    )
}

/// `check_comparison_corpus` over the roots and depths `visit` gives, with
/// the variations held to `judge`.
fn check_corpus(
    judge: Judge,
    visit: impl FnOnce(&mut dyn FnMut(&Position, u8) -> TestResult) -> TestResult,
    first_variation: impl Fn(&Position, u8) -> Option<(Score, Vec<Move>)>,
    mut search: impl FnMut(&Position, u8, u8) -> Option<Vec<(Score, Vec<Move>)>>,
) -> TestResult {
    visit(&mut |root, depth| {
        let single = first_variation(root, depth);
        let first = single
            .as_ref()
            .map(|(score, moves)| (*score, moves.as_slice()));
        for requested in [2, 3, 255] {
            let case = || format!("{} at depth {depth}, setting {requested}", root.to_fen());
            let result = search(root, depth, requested)
                .ok_or_else(|| format!("{}: expected a finished result", case()))?;
            let variations: Vec<_> = result
                .iter()
                .map(|(score, moves)| (*score, moves.as_slice()))
                .collect();
            check_variations_judged(judge, root, depth, requested, &variations)
                .and_then(|()| check_first_variation(&variations, first))
                .map_err(|error| format!("{}: {error}", case()))?;
        }
        Ok(())
    })
}

/// Checks the count, distinct root moves, exact scores, rank, D5 replay and
/// the actual moves and scores of every prefix.
/// Plain minimax scores each root move with its own ply included in the mate
/// distance. Only scores are ranked here, so any permutation of tied moves
/// passes if each variation earns its score.
pub(super) fn check_variations(
    root: &Position,
    depth: u8,
    requested: u8,
    variations: &[ScoredVariation<'_>],
) -> Result<(), String> {
    check_variations_judged(Judge::Plain, root, depth, requested, variations)
}

/// `check_variations` against `judge`'s plain minimax.
fn check_variations_judged(
    judge: Judge,
    root: &Position,
    depth: u8,
    requested: u8,
    variations: &[ScoredVariation<'_>],
) -> Result<(), String> {
    let expected = judge.minimax(root, depth);
    let count = usize::from(requested).min(expected.root_moves.len());
    let actual = variations.len();
    if actual != count {
        return Err(format!("expected {count} variations, got {actual}"));
    }
    if variations.is_empty() {
        return Ok(());
    }
    let mut ranked_scores: Vec<_> = expected
        .root_moves
        .iter()
        .map(|&(_, score)| score)
        .collect();
    ranked_scores.sort_unstable_by_key(|&score| Reverse(score_value(score)));
    let chess = root
        .to_fen()
        .parse::<Fen>()
        .map_err(|error| error.to_string())?
        .into_position::<Chess>(CastlingMode::Standard)
        .map_err(|error| error.to_string())?;
    let mut seen = Vec::with_capacity(count);
    for (index, (&(score, moves), ranked_score)) in variations.iter().zip(ranked_scores).enumerate()
    {
        let number = index + 1;
        let root_move = moves
            .first()
            .ok_or_else(|| format!("variation {number} has no root move"))?;
        check_root_move(root_move, score, &expected.root_moves, &mut seen)
            .map_err(|error| format!("variation {number}: {error}"))?;
        if score != ranked_score {
            return Err(format!(
                "variation {number}: expected score {ranked_score:?} at this rank, got {score:?}"
            ));
        }
        check_variation(judge, root, &chess, depth, score, moves)
            .map_err(|error| format!("variation {number}: {error}"))?;
    }
    Ok(())
}

fn check_variation(
    judge: Judge,
    root: &Position,
    chess: &Chess,
    depth: u8,
    score: Score,
    moves: &[Move],
) -> Result<(), String> {
    principal_variation::verify(
        chess,
        depth,
        score_value(score),
        moves.iter().copied().map(move_text),
    )?;
    judge.check_each_prefix(root, depth, score, moves)
}

fn check_root_move(
    root_move: &Move,
    score: Score,
    root_moves: &[(Move, Score)],
    seen: &mut Vec<Move>,
) -> Result<(), String> {
    let text = move_text(*root_move);
    let (_, exact) = root_moves
        .iter()
        .find(|(movement, _)| movement == root_move)
        .ok_or_else(|| format!("{text} is not a root move"))?;
    if seen.contains(root_move) {
        return Err(format!("repeated root move {text}"));
    }
    if score != *exact {
        return Err(format!(
            "plain minimax scores {text} as {exact:?}, got {score:?}"
        ));
    }
    seen.push(*root_move);
    Ok(())
}

/// Compares the first variation with the setting-1 score and all its moves.
/// A root with no legal move has no variation at either setting.
pub(super) fn check_first_variation(
    variations: &[ScoredVariation<'_>],
    single: Option<ScoredVariation<'_>>,
) -> Result<(), String> {
    if variations.first().copied() == single {
        Ok(())
    } else {
        Err("first variation differs from the result at setting 1".to_owned())
    }
}

const MATE_IN_ONE: &str = "7k/8/5KQ1/8/8/8/8/8 w - - 0 1";
const EVEN: Score = Score::Centipawns(0);
const WIN_IN_ONE: Score = Score::Mate {
    plies: 1,
    winning: true,
};

fn play<const N: usize>(root: &Position, texts: [&str; N]) -> Result<[Move; N], String> {
    let mut position = *root;
    let moves: Vec<_> = texts
        .into_iter()
        .map(|text| {
            let movement = position
                .legal_moves()
                .into_iter()
                .find(|&movement| move_text(movement) == text)
                .ok_or_else(|| format!("{text} is not legal in {}", position.to_fen()))?;
            position = movement.play();
            Ok(movement)
        })
        .collect::<Result<_, String>>()?;
    moves.try_into().map_err(|_| format!("expected {N} moves"))
}

fn assert_rejected(result: Result<(), impl Display>, reason: &str) -> TestResult {
    let error = result
        .err()
        .ok_or_else(|| format!("accepted: {reason}"))?
        .to_string();
    assert!(error.contains(reason), "expected {reason:?}, got {error}");
    Ok(())
}

/// Three checkmates in one tie whatever the evaluation (fisher-b2e.3):
/// Qa8, Rb8 and Rd8 each mate the king boxed in by its own pawns, the best
/// three of 36 root moves under either `--evaluation` of
/// expectations/searchmoves/reference.py at depth 2, where plain minimax
/// sees a checkmate one ply before the horizon (as for `MATE_IN_ONE`). The starting
/// position's e4, d4 and c4, which this check used before, tied by the
/// material count alone: under `PeSTO`'s tables no three of its moves tie.
#[test]
fn accepts_three_tied_root_moves_in_either_order() -> TestResult {
    let root = Position::from_fen("6k1/5ppp/8/8/8/8/8/QR1R2K1 w - - 0 1")?;
    let a8 = play(&root, ["a1a8"])?;
    let b8 = play(&root, ["b1b8"])?;
    let d8 = play(&root, ["d1d8"])?;
    let mut variations: [ScoredVariation<'_>; _] =
        [(WIN_IN_ONE, &a8), (WIN_IN_ONE, &b8), (WIN_IN_ONE, &d8)];
    check_variations(&root, 2, 3, &variations)?;
    variations.reverse();
    check_variations(&root, 2, 3, &variations)?;
    Ok(())
}

#[test]
fn accepts_mate_before_centipawns_and_rejects_the_reversed_order() -> TestResult {
    mate_before_centipawns(["g6h5", "h8g8"], 900)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): to depth 2 the
/// best move after the mate is g6g5 alone, cp 1049, by g6g5 h8h7
/// (expectations/searchmoves/reference.py `--evaluation=tables`, at the
/// horizon as `plain_minimax`).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn accepts_mate_before_centipawns_and_rejects_the_reversed_order_under_the_tables() -> TestResult {
    mate_before_centipawns(["g6g5", "h8h7"], 1049)
}

fn mate_before_centipawns(second: [&str; 2], centipawns: i32) -> TestResult {
    let root = Position::from_fen(MATE_IN_ONE)?;
    let mate = play(&root, ["g6g7"])?;
    let material = play(&root, second)?;
    let mate = (WIN_IN_ONE, mate.as_slice());
    let material = (Score::Centipawns(centipawns), material.as_slice());
    check_variations(&root, 2, 2, &[mate, material])?;
    assert_rejected(
        check_variations(&root, 2, 2, &[material, mate]),
        "expected score Mate { plies: 1, winning: true } at this rank",
    )?;
    assert_rejected(
        check_variations(&root, 2, 1, &[material]),
        "expected score Mate { plies: 1, winning: true } at this rank",
    )
}

#[test]
fn rejects_a_slower_win_before_a_faster_win() -> TestResult {
    let root = Position::from_fen(MATE_IN_ONE)?;
    let immediate = play(&root, ["g6g7"])?;
    let delayed = play(&root, ["g6g5", "h8h7", "g5g7"])?;
    let immediate = (WIN_IN_ONE, immediate.as_slice());
    let delayed = (
        Score::Mate {
            plies: 3,
            winning: true,
        },
        delayed.as_slice(),
    );
    check_variations(&root, 4, 2, &[immediate, delayed])?;
    assert_rejected(
        check_variations(&root, 4, 2, &[delayed, immediate]),
        "expected score Mate { plies: 1, winning: true } at this rank, got Mate { plies: 3, winning: true }",
    )
}

#[test]
fn rejects_a_faster_loss_before_a_slower_loss() -> TestResult {
    let root = Position::from_fen("1k6/8/K7/4Q3/8/8/8/8 b - - 0 1")?;
    let immediate = play(&root, ["b8a8", "e5h8"])?;
    let delayed = play(&root, ["b8c8", "e5e7", "c8b8", "e7d8"])?;
    let immediate = (
        Score::Mate {
            plies: 2,
            winning: false,
        },
        immediate.as_slice(),
    );
    let delayed = (
        Score::Mate {
            plies: 4,
            winning: false,
        },
        delayed.as_slice(),
    );
    check_variations(&root, 5, 2, &[delayed, immediate])?;
    assert_rejected(
        check_variations(&root, 5, 2, &[immediate, delayed]),
        "expected score Mate { plies: 4, winning: false } at this rank, got Mate { plies: 2, winning: false }",
    )
}

#[test]
fn rejects_the_wrong_count_for_the_setting_or_root() -> TestResult {
    wrong_count(-900)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): h8g8 scores cp
/// -1022 at depth 1 (reference.py `--evaluation=tables`; the staged
/// successor of go-infinite.uci gives the same).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_the_wrong_count_for_the_setting_or_root_under_the_tables() -> TestResult {
    wrong_count(-1022)
}

fn wrong_count(escape_score: i32) -> TestResult {
    let root = Position::starting();
    let e4 = play(&root, ["e2e4"])?;
    let d4 = play(&root, ["d2d4"])?;
    let variations: [ScoredVariation<'_>; _] = [(EVEN, &e4), (EVEN, &d4)];
    assert_rejected(
        check_variations(&root, 1, 3, &variations),
        "expected 3 variations, got 2",
    )?;
    assert_rejected(
        check_variations(&root, 1, 1, &variations),
        "expected 1 variations, got 2",
    )?;

    // The only legal move, and its depth-1 score, are pinned by go-infinite.uci.
    let forced = Position::from_fen("7k/8/5K1Q/8/8/8/8/8 b - - 0 1")?;
    let escape = play(&forced, ["h8g8"])?;
    check_variations(
        &forced,
        1,
        255,
        &[(Score::Centipawns(escape_score), &escape)],
    )?;
    assert_rejected(
        check_variations(&forced, 1, 255, &[]),
        "expected 1 variations, got 0",
    )
}

#[test]
fn rejects_a_repeated_missing_or_illegal_root_move() -> TestResult {
    repeated_missing_or_illegal_root_move(["e2e4", "e7e5"], EVEN)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): the repeated
/// move must hold the first place for the check to reach the second
/// variation, so it is g1f3, best alone at cp 36 to depth 1 (reference.py
/// `--evaluation=tables`; e2e4 scores cp 32 there).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_a_repeated_missing_or_illegal_root_move_under_the_tables() -> TestResult {
    repeated_missing_or_illegal_root_move(["g1f3", "g8f6"], Score::Centipawns(36))
}

fn repeated_missing_or_illegal_root_move(texts: [&str; 2], best: Score) -> TestResult {
    let root = Position::starting();
    let [first, reply] = play(&root, texts)?;
    let [first_text, reply_text] = texts;
    assert_rejected(
        check_variations(&root, 1, 2, &[(best, &[first]), (best, &[first])]),
        &format!("repeated root move {first_text}"),
    )?;
    assert_rejected(
        check_variations(&root, 1, 1, &[(best, &[])]),
        "has no root move",
    )?;
    assert_rejected(
        check_variations(&root, 1, 1, &[(best, &[reply])]),
        &format!("{reply_text} is not a root move"),
    )
}

#[test]
fn rejects_wrong_centipawns_mate_distance_and_mate_winner() -> TestResult {
    wrong_centipawns_mate_distance_and_mate_winner(0)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): e2e4 scores cp 32
/// to depth 1 (reference.py `--evaluation=tables`).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_wrong_centipawns_mate_distance_and_mate_winner_under_the_tables() -> TestResult {
    wrong_centipawns_mate_distance_and_mate_winner(32)
}

fn wrong_centipawns_mate_distance_and_mate_winner(e4_score: i32) -> TestResult {
    let root = Position::starting();
    let e4 = play(&root, ["e2e4"])?;
    assert_rejected(
        check_variations(&root, 1, 1, &[(Score::Centipawns(100), &e4)]),
        &format!("plain minimax scores e2e4 as Centipawns({e4_score}), got Centipawns(100)"),
    )?;

    let root = Position::from_fen(MATE_IN_ONE)?;
    let mate = play(&root, ["g6g7"])?;
    for score in [
        Score::Mate {
            plies: 2,
            winning: true,
        },
        Score::Mate {
            plies: 1,
            winning: false,
        },
    ] {
        assert_rejected(
            check_variations(&root, 2, 1, &[(score, &mate)]),
            &format!("plain minimax scores g6g7 as {WIN_IN_ONE:?}, got {score:?}"),
        )?;
    }
    Ok(())
}

#[test]
fn rejects_illegal_and_wrong_length_variations() -> TestResult {
    illegal_and_wrong_length(["e2e4", "e7e5"], [EVEN, EVEN])
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): the root move
/// must hold the first place for the check to reach its moves, so it is
/// g1f3, best alone at cp 36 to depth 1 and cp 0 to depth 2 (reference.py
/// `--evaluation=tables`, by g1f3 g8f6).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_illegal_and_wrong_length_variations_under_the_tables() -> TestResult {
    illegal_and_wrong_length(
        ["g1f3", "g8f6"],
        [Score::Centipawns(36), Score::Centipawns(0)],
    )
}

fn illegal_and_wrong_length(texts: [&str; 2], [at_one, at_two]: [Score; 2]) -> TestResult {
    let root = Position::starting();
    let [first, reply] = play(&root, texts)?;
    let [first_text, _] = texts;
    assert_rejected(
        check_variations(&root, 2, 1, &[(at_two, &[first, first])]),
        &format!("illegal principal variation move {first_text} after 1 plies"),
    )?;
    assert_rejected(
        check_variations(&root, 2, 1, &[(at_two, &[first])]),
        "principal variation expected 2 plies, got 1",
    )?;
    assert_rejected(
        check_variations(&root, 1, 1, &[(at_one, &[first, reply])]),
        "principal variation exceeds depth 1",
    )
}

#[test]
fn rejects_an_exact_root_score_that_the_moves_do_not_support() -> TestResult {
    // After Rxa7, ...Nxa7 leaves Black a knight against a pawn. ...Kg8
    // leaves White a rook and a pawn against that knight instead, so it
    // cannot explain cp -200. The pawn keeps the recapture out of the draws
    // by rule: a king and knight against a king is insufficient material
    // (fisher-01c.3).
    unsupported_exact_root_score(-200, "ends with material 300, not the score -200")
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): a1a7 b5a7 is
/// best alone at cp -156 to depth 2 (reference.py `--evaluation=tables`),
/// and the replay's evaluation after a1a7 h8g8, `6k1/R7/8/1n6/8/8/7P/7K
/// w`, is 303 (expectations/piece-square-tables/pesto.py).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_an_exact_root_score_that_the_moves_do_not_support_under_the_tables() -> TestResult {
    unsupported_exact_root_score(-156, "ends with evaluation 303, not the score -156")
}

fn unsupported_exact_root_score(score: i32, reason: &str) -> TestResult {
    let root = Position::from_fen("7k/q7/8/1n6/8/8/7P/R6K w - - 0 1")?;
    let recapture = play(&root, ["a1a7", "b5a7"])?;
    let king_move = play(&root, ["a1a7", "h8g8"])?;
    let score = Score::Centipawns(score);
    check_variations(&root, 2, 1, &[(score, &recapture)])?;
    assert_rejected(
        check_variations(&root, 2, 1, &[(score, &king_move)]),
        reason,
    )
}

#[test]
fn rejects_a_reply_copied_from_a_different_variation() -> TestResult {
    reply_copied_from_a_different_variation((["d2d4", "e7e5"], EVEN), ("e2e4", EVEN))
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): both variations
/// must hold their places for the check to reach the copied reply, so they
/// are g1f3 g8f6, best alone at cp 0 to depth 2, and d2d4, second alone at
/// cp -1 (reference.py `--evaluation=tables`).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_a_reply_copied_from_a_different_variation_under_the_tables() -> TestResult {
    reply_copied_from_a_different_variation(
        (["g1f3", "g8f6"], Score::Centipawns(0)),
        ("d2d4", Score::Centipawns(-1)),
    )
}

fn reply_copied_from_a_different_variation(
    (first, first_score): ([&str; 2], Score),
    (second, second_score): (&str, Score),
) -> TestResult {
    let root = Position::starting();
    let first_variation = play(&root, first)?;
    let [_, reply] = first_variation;
    let [second_move] = play(&root, [second])?;
    let [_, reply_text] = first;
    assert_rejected(
        check_variations(
            &root,
            2,
            2,
            &[
                (first_score, &first_variation),
                (second_score, &[second_move, reply]),
            ],
        ),
        &format!("{reply_text} is not legal after 1 plies"),
    )
}

/// Variation 1 comes from plain minimax, the reference `check_variations`
/// judges by, so the check reaches variation 2 whatever horizon fisher's
/// search has: fed fisher's own first variation, it stopped at variation 1
/// once the search looked past the horizon (fisher-esh.10).
#[test]
fn rejects_a_later_variation_with_a_worse_reply() -> TestResult {
    later_variation_with_a_worse_reply(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        (["d5d6", "h3g2", "e2a6"], 200),
        concat!(
            "after h3g2, 2 plies into the principal variation, ",
            "plain minimax scores Centipawns(800), not Centipawns(200)"
        ),
    )
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3). At perft position
/// 2, d5d6 is still second to depth 3 (cp 343, e2a6 first at cp 415), but
/// none of its three-ply variations through a reply that is not best ends
/// at cp 343, so the replay would reject it before the prefixes. The root
/// is `8/5n2/8/5K2/8/7r/4B3/2k5 w`, found by a seeded search with
/// expectations/searchmoves/reference.py `--evaluation=tables` at the
/// horizon: e2c4 is best alone at cp -436 and f5f6 second alone at cp -438
/// to depth 3. f5f6 f7g5 f6g6 ends at -438 for White (pesto.py), but after
/// f7g5 White takes the knight with f6g5, cp -162 to depth 1.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn rejects_a_later_variation_with_a_worse_reply_under_the_tables() -> TestResult {
    later_variation_with_a_worse_reply(
        "8/5n2/8/5K2/8/7r/4B3/2k5 w - - 0 1",
        (["f5f6", "f7g5", "f6g6"], -438),
        concat!(
            "after f7g5, 2 plies into the principal variation, ",
            "plain minimax scores Centipawns(-162), not Centipawns(-438)"
        ),
    )
}

fn later_variation_with_a_worse_reply(
    fen: &str,
    (worse, score_of_worse): ([&str; 3], i32),
    reason: &str,
) -> TestResult {
    let root = Position::from_fen(fen)?;
    let (score, best) = plain_first_variation(&root, 3).ok_or("no first variation")?;
    let worse_reply = play(&root, worse)?;
    check_variations(&root, 3, 1, &[(score, &best)])?;
    assert_rejected(
        check_variations(
            &root,
            3,
            2,
            &[
                (score, &best),
                (Score::Centipawns(score_of_worse), &worse_reply),
            ],
        ),
        reason,
    )
}

#[test]
fn accepts_no_variation_at_a_terminal_root() -> TestResult {
    for fen in [
        "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1",
        "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
    ] {
        let root = Position::from_fen(fen)?;
        check_variations(&root, 2, 255, &[])?;
        check_first_variation(&[], None)?;
        assert_rejected(
            check_variations(&root, 2, 255, &[(EVEN, &[])]),
            "expected 0 variations, got 1",
        )?;
    }
    Ok(())
}

#[test]
fn first_variation_must_match_the_single_score_and_all_moves() -> TestResult {
    let root = Position::starting();
    let single = play(&root, ["e2e4", "e7e5"])?;
    let other_root_move = play(&root, ["d2d4", "d7d5"])?;
    let other_reply = play(&root, ["e2e4", "c7c5"])?;
    let single = (EVEN, single.as_slice());
    check_first_variation(&[single], Some(single))?;
    for changed in [
        (EVEN, other_root_move.as_slice()),
        (EVEN, other_reply.as_slice()),
        (Score::Centipawns(100), single.1),
    ] {
        assert_rejected(
            check_first_variation(&[changed], Some(single)),
            "first variation differs from the result at setting 1",
        )?;
    }
    Ok(())
}

fn plain_first_variation(root: &Position, depth: u8) -> Option<(Score, Vec<Move>)> {
    scored_variations(root, depth, 1).pop()
}

#[test]
#[ignore = "run once in release mode by scripts/check"]
fn plain_minimax_passes_the_comparison_corpus() -> TestResult {
    check_comparison_corpus(plain_first_variation, |root, depth, requested| {
        Some(scored_variations(root, depth, requested))
    })
}

/// The check above with the draws by rule of D119 on both sides (fisher-b2e.3,
/// the owner's decisions of 2026-12-06): plain minimax with the draws, given
/// no earlier positions, produces and judges the variations, so the
/// reference and the D5 replay apply the same draws. Under `PeSTO`'s tables the
/// check above fails at `k7/8/1QK5/8/8/8/8/8 w - - 0 1`, depth 2: after b6a7
/// a8a7 the replay scores king against king 0 and plain minimax by the tables
/// (`the_draws_change_the_staged_scores_under_the_tables` in `draws.rs`). By
/// the material count the two plain minimaxes agree on the whole corpus, so
/// this passes today too. fisher-b2e.4 moves this body into the check above,
/// which `scripts/check` runs by name, and deletes this one.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn plain_minimax_passes_the_comparison_corpus_under_the_tables() -> TestResult {
    check_corpus(
        Judge::WithTheDraws,
        |visit| visit_comparison_corpus(visit),
        |root, depth| scored_variations_after(&[], root, depth, 1).pop(),
        |root, depth, requested| {
            Some(scored_variations_after(
                &[],
                root,
                depth,
                usize::from(requested),
            ))
        },
    )
}

#[test]
fn corpus_rejects_a_duplicate_at_setting_three() -> TestResult {
    let result = check_comparison_corpus(plain_first_variation, |root, depth, requested| {
        let mut variations = scored_variations(root, depth, requested);
        if requested == 3
            && let [first, second, ..] = variations.as_mut_slice()
        {
            *second = first.clone();
        }
        Some(variations)
    });
    assert_rejected(
        result,
        "at depth 1, setting 3: variation 2: repeated root move",
    )
}

/// The runner visits `TIED_AT_DEPTH_ONE` first, then the corpus (fisher-b2e.3).
/// There c1b2, the first legal move, and c1d2 tie to depth 1 under either
/// evaluation: at cp -200 with every move by the material count, at cp -203
/// alone under `PeSTO`'s tables (expectations/searchmoves/reference.py at the
/// horizon, as `plain_minimax`, under each `--evaluation`). Swapping the two
/// keeps every variation's rank, so only the comparison with setting 1
/// catches it. The starting position, which the corpus visits first, tied
/// its best moves by the material count alone; under the tables the rank
/// would catch the swap there first.
#[test]
fn corpus_rejects_a_different_first_variation_at_setting_255() -> TestResult {
    let tied = Position::from_fen(TIED_AT_DEPTH_ONE)?;
    let result = check_corpus(
        Judge::Plain,
        |visit| {
            visit(&tied, 1)?;
            visit_comparison_corpus(visit)
        },
        plain_first_variation,
        |root, depth, requested| {
            let mut variations = scored_variations(root, depth, requested);
            if requested == 255
                && let [first, second, ..] = variations.as_mut_slice()
            {
                std::mem::swap(first, second);
            }
            Some(variations)
        },
    );
    assert_rejected(
        result,
        &format!(
            "{TIED_AT_DEPTH_ONE} at depth 1, setting 255: \
             first variation differs from the result at setting 1"
        ),
    )
}

/// The tie of deepening/tests/game.rs under the tables: c1b2 and c1d2 tie to
/// depth 1 whatever the evaluation.
const TIED_AT_DEPTH_ONE: &str = "8/8/4p3/8/8/3B4/5K2/2k5 b - - 0 1";

#[test]
fn corpus_requires_a_finished_result_at_a_terminal_root() -> TestResult {
    let result = check_comparison_corpus(plain_first_variation, |root, depth, requested| {
        (!root.legal_moves().is_empty()).then(|| scored_variations(root, depth, requested))
    });
    assert_rejected(
        result,
        "k7/1Q6/2K5/8/8/8/8/8 b - - 0 1 at depth 1, setting 2: expected a finished result",
    )
}

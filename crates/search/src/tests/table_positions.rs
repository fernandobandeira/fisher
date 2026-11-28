#![cfg(test)]
//! Positions for the checks of the transposition table (fisher-cba.4 and
//! fisher-cba.7), chosen by fisher-cba.2 before the table exists. The tests
//! here run today and say that each position has the property its check
//! needs. Plain minimax and shakmaty supply every expected value.
//!
//! The checks that need the table are staged in `table_positions/with_table.rs`,
//! which this file does not declare. fisher-cba.4 activates them by adding
//! `mod with_table;` here.

use std::{cmp::Reverse, error::Error};

use rules::{Move, PieceKind, Position};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, zobrist::Zobrist64};

use super::{
    comparison::{move_text, score_value},
    plain_minimax::{plain_minimax, scored_variations},
};
use crate::Score;

type TestResult = Result<(), Box<dyn Error>>;

/// Reasoned by hand. White's rook on d1 and knight on h3 can each take a
/// pawn, for +700 at depth 1 against +600 for any other move. The rook's
/// capture comes first in legal order, and the search tries the capture by
/// the lesser piece first, so it lowers alpha by one at the root for the
/// rook's capture to prove the tie. At depth 3 Nxg5 alone scores +800, and
/// the second place ties at +700 among seven moves.
const TWO_CAPTURES: &str = "4k3/8/8/3p2p1/8/7N/8/3RK3 w - - 0 1";

/// Positions where the search as it stands lowers alpha by one so that an
/// earlier move can prove a tie (D93), as (setting, depth, FEN).
pub(super) const WINDOW_AT_THE_ROOT: [(u8, u8, &str); 2] =
    [(1, 1, TWO_CAPTURES), (2, 3, TWO_CAPTURES)];

/// Below the root, an earlier quiet move ties with a killer move on a
/// reported variation. The second is the free-queen example of the corpus.
pub(super) const WINDOW_BELOW_THE_ROOT: [(u8, u8, &str); 2] = [
    (2, 3, TWO_CAPTURES),
    (2, 3, "7k/q7/8/8/8/8/8/R6K w - - 0 1"),
];

/// A forced mate reached at two plies of one search (D93).
pub(super) struct MateAtTwoPlies {
    pub(super) root: &'static str,
    /// Reaches the mating position in two plies.
    pub(super) fast: [&'static str; 2],
    /// Reaches the same position, by the position hash of D86, in four.
    pub(super) slow: [&'static str; 4],
    /// The score of the mating position, from its side to move.
    pub(super) mate: Score,
    /// The depth at which the root first reaches the mating position at
    /// ply 2 with the remaining depth that sees the mate. Two more plies
    /// reach it at ply 4 with the same remaining depth.
    pub(super) first_depth: u8,
}

/// The side to move mates. Black's king on h8 cannot move and Black has only
/// the a-pawn. From a1 the rook mates on the eighth rank next move from the
/// c-, d- or e-file; the b-file is closed by White's pawn and the a-file by
/// Black's. So Rc1 mates at ply 3, and Rb1 only at ply 5, through Rc1. Rb1
/// comes before Rc1 in legal order, so a slow root move given the fast
/// path's mate distance would win the tie.
pub(super) const MATES: MateAtTwoPlies = MateAtTwoPlies {
    root: "7k/p4K2/6PP/8/8/8/1P6/R7 w - - 0 1",
    fast: ["a1c1", "a7a5"],
    slow: ["a1b1", "a7a6", "b1c1", "a6a5"],
    mate: Score::Mate {
        plies: 1,
        winning: true,
    },
    first_depth: 4,
};

/// The side to move is mated, and its best defence reaches the position at
/// the later ply. Black's king on h8 cannot move. The rook mates from the a-
/// or b-file, and the pawn on d6 guards c5 and e5. After ...a5 the rook
/// reaches b5 at once and mates at ply 4. After ...a6 the pawn guards b5, so
/// the rook waits on the fifth rank until ...a5 and mates at ply 6.
pub(super) const IS_MATED: MateAtTwoPlies = MateAtTwoPlies {
    root: "7k/p4K2/3p2PP/6R1/8/8/8/8 b - - 0 1",
    fast: ["a7a5", "g5b5"],
    slow: ["a7a6", "g5f5", "a6a5", "f5b5"],
    mate: Score::Mate {
        plies: 2,
        winning: false,
    },
    first_depth: 5,
};

/// Two positions that differ in one piece and so in hash (D88). In the
/// first, the rook takes the queen on a7. In the second a knight on a3 blocks
/// the rook, so the first position's best move is not legal there.
pub(super) const SHARED_SLOT: [&str; 2] = [
    "7k/q7/8/8/8/8/8/R6K w - - 0 1",
    "7k/q7/8/8/8/N7/8/R6K w - - 0 1",
];
pub(super) const SHARED_MOVE: &str = "a1a7";

pub(super) fn play(position: &Position, text: &str) -> Result<Move, String> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{text} is not legal in {}", position.to_fen()))
}

fn play_all(root: &Position, moves: &[&str]) -> Result<Position, String> {
    moves.iter().try_fold(*root, |position, text| {
        play(&position, text).map(Move::play)
    })
}

fn reference(position: &Position) -> Result<Chess, Box<dyn Error>> {
    Ok(position
        .to_fen()
        .parse::<Fen>()?
        .into_position::<Chess>(CastlingMode::Standard)?)
}

/// The hash of D86, as shakmaty computes it.
fn reference_hash(position: &Position) -> Result<u64, Box<dyn Error>> {
    Ok(reference(position)?
        .zobrist_hash::<Zobrist64>(EnPassantMode::Legal)
        .0)
}

/// Plain minimax's root scores, best first, ties in legal order.
fn ranked_scores(root: &Position, depth: u8) -> Vec<Score> {
    let mut scores: Vec<_> = plain_minimax(root, depth)
        .root_moves
        .into_iter()
        .map(|(_, score)| score)
        .collect();
    scores.sort_by_key(|&score| Reverse(score_value(score)));
    scores
}

#[test]
fn the_root_positions_tie_across_the_last_requested_place() -> TestResult {
    for (setting, depth, fen) in WINDOW_AT_THE_ROOT {
        let scores = ranked_scores(&Position::from_fen(fen)?, depth);
        let last = usize::from(setting);
        assert!(
            scores.get(last - 1).is_some() && scores.get(last - 1) == scores.get(last),
            "{fen} at depth {depth}: places {last} and {} do not tie: {scores:?}",
            last + 1
        );
    }
    Ok(())
}

#[test]
fn the_two_captures_tie_at_depth_one_with_the_rook_first() -> TestResult {
    let root = Position::from_fen(TWO_CAPTURES)?;
    let best: Vec<_> = {
        let plain = plain_minimax(&root, 1);
        plain
            .root_moves
            .iter()
            .filter(|&&(_, score)| score == plain.score)
            .map(|&(movement, _)| move_text(movement))
            .collect()
    };
    assert_eq!(best, ["d1d5", "h3g5"]);
    Ok(())
}

#[test]
fn a_reported_variation_passes_through_two_tied_quiet_moves() -> TestResult {
    for (setting, depth, fen) in WINDOW_BELOW_THE_ROOT {
        let root = Position::from_fen(fen)?;
        let found = scored_variations(&root, depth, setting)
            .iter()
            .any(|(_, moves)| has_tied_quiet_moves_below_the_root(&root, depth, moves));
        assert!(
            found,
            "{fen} at depth {depth}, setting {setting}: no tie of quiet moves below the root"
        );
    }
    Ok(())
}

/// Whether some position on the variation, after its first move, has two or
/// more quiet moves that plain minimax scores as its best.
fn has_tied_quiet_moves_below_the_root(root: &Position, depth: u8, moves: &[Move]) -> bool {
    let mut position = *root;
    for (ply, movement) in (0_u8..).zip(moves) {
        if ply > 0 {
            let plain = plain_minimax(&position, depth - ply);
            let tied_quiet = plain
                .root_moves
                .iter()
                .filter(|&&(candidate, score)| {
                    score == plain.score && is_quiet(&position, candidate)
                })
                .count();
            if tied_quiet >= 2 {
                return true;
            }
        }
        position = movement.play();
    }
    false
}

fn is_quiet(position: &Position, movement: Move) -> bool {
    let pawn = position
        .piece_at(movement.from())
        .is_some_and(|piece| piece.kind() == PieceKind::Pawn);
    let diagonal = movement.from().to_string().get(..1) != movement.to().to_string().get(..1);
    position.piece_at(movement.to()).is_none()
        && !(pawn && diagonal)
        && movement.promotion().is_none()
}

#[test]
fn each_mate_is_reached_at_two_plies() -> TestResult {
    for case in [MATES, IS_MATED] {
        let root = Position::from_fen(case.root)?;
        let fast = play_all(&root, &case.fast)?;
        let slow = play_all(&root, &case.slow)?;
        // The two differ for fisher's `==`, in the move counters and the en
        // passant square, but not in anything the hash of D86 covers.
        assert_ne!(fast, slow, "{}", case.root);
        assert_eq!(
            reference_hash(&fast)?,
            reference_hash(&slow)?,
            "{}",
            case.root
        );
        let remaining = case.first_depth - 2;
        assert_eq!(
            plain_minimax(&fast, remaining).score,
            case.mate,
            "{} after {:?}",
            case.root,
            case.fast
        );
    }
    Ok(())
}

#[test]
fn the_slow_path_is_the_slower_mate_and_comes_first_in_legal_order() -> TestResult {
    let root = Position::from_fen(MATES.root)?;
    let plain = plain_minimax(&root, MATES.first_depth + 2);
    let score_of = |text: &str| {
        plain
            .root_moves
            .iter()
            .position(|&(movement, _)| move_text(movement) == text)
            .and_then(|index| {
                plain
                    .root_moves
                    .get(index)
                    .map(|&(_, score)| (index, score))
            })
            .ok_or_else(|| format!("{text} is not a root move"))
    };
    let (slow_index, slow) = score_of(MATES.slow[0])?;
    let (fast_index, fast) = score_of(MATES.fast[0])?;
    let mate_in = |plies| Score::Mate {
        plies,
        winning: true,
    };
    assert_eq!((fast, slow), (mate_in(3), mate_in(5)));
    assert_eq!(plain.score, mate_in(3));
    assert!(slow_index < fast_index, "{} first", MATES.slow[0]);
    Ok(())
}

#[test]
fn the_mated_side_s_best_defence_takes_the_slow_path() -> TestResult {
    let root = Position::from_fen(IS_MATED.root)?;
    let mated_in = |plies| Score::Mate {
        plies,
        winning: false,
    };
    let deep = plain_minimax(&root, IS_MATED.first_depth + 2);
    assert_eq!(deep.score, mated_in(6));
    assert_eq!(
        deep.chosen_root_move().map(move_text).as_deref(),
        Some(IS_MATED.slow[0])
    );
    let fast_root_move = play(&root, IS_MATED.fast[0])?;
    assert!(
        deep.root_moves.contains(&(fast_root_move, mated_in(4))),
        "{} is mated at ply 4",
        IS_MATED.fast[0]
    );
    Ok(())
}

#[test]
fn the_shared_slot_positions_differ_in_hash_move_and_score() -> TestResult {
    let [first, second] = SHARED_SLOT.map(Position::from_fen);
    let (first, second) = (first?, second?);
    assert_ne!(reference_hash(&first)?, reference_hash(&second)?);
    assert!(play(&second, SHARED_MOVE).is_err());
    assert!(
        reference(&second)?
            .legal_moves()
            .iter()
            .all(|movement| { movement.to_uci(CastlingMode::Standard).to_string() != SHARED_MOVE })
    );
    for depth in 1..=3 {
        let plain = plain_minimax(&first, depth);
        let best: Vec<_> = plain
            .root_moves
            .iter()
            .filter(|&&(_, score)| score == plain.score)
            .map(|&(movement, _)| move_text(movement))
            .collect();
        assert_eq!(best, [SHARED_MOVE], "depth {depth}");
        assert_ne!(
            plain.score,
            plain_minimax(&second, depth).score,
            "depth {depth}"
        );
    }
    Ok(())
}

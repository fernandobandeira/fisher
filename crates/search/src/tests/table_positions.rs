#![cfg(test)]
//! Positions for the checks of the transposition table (fisher-cba.4 and
//! fisher-cba.7), chosen by fisher-cba.2 before the table exists. The tests
//! here run today and say that each position has the property its check
//! needs. Plain minimax and shakmaty supply every expected value.
//!
//! The checks that need the table are staged in `table_positions/with_table.rs`
//! and `table_positions/with_scores.rs`, which this file does not declare.
//! fisher-cba.4 activates the first by adding `mod with_table;` here, and
//! fisher-cba.7 the second by adding `mod with_scores;`.
//!
//! One check here needs no seam of the table:
//! `the_first_variation_with_the_table_is_the_result_at_setting_one` searches
//! with the move order memory each `go` builds, which holds the table from
//! fisher-cba.4 on, so it runs with the table and without it.
//! So does
//! `the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie`
//! (fisher-9qg).

mod table_entries;
mod table_move_cutoff;
mod with_scores;
mod with_table;

use std::{cmp::Reverse, convert::Infallible, error::Error, num::NonZeroU8};

use rules::{Move, PieceKind, Position};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, zobrist::Zobrist64};

use super::{
    comparison::{move_text, score_value},
    plain_minimax::{plain_minimax, scored_variations},
};
use crate::{
    FinishedResult, MoveOrderMemory, Score, SearchProgress, minimax_variations_until_interrupted,
    move_order::KillerMoves,
};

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

/// Below the root, two quiet moves tie on a reported variation, where the
/// search can move alpha down by one for an earlier quiet move against a
/// killer move. The second is the free-queen example of the corpus. The
/// test below checks only the tie on plain minimax's variations; it does
/// not show the search's killer move or a stored bound there. The staged
/// check of that bound, `a_bound_at_alpha_does_not_answer_alpha_minus_one`
/// in `with_scores.rs`, probes `BOUND_AT_ALPHA` directly instead.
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
/// comes before Rc1 in legal order. That alone does not make a slow root
/// move given the fast path's mate distance win the tie: by the deeper
/// depths Rc1 is the previous best move and keeps its place (D73). So the
/// staged check of the mate distance probes the mating position directly.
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

/// A position whose score at a greater remaining depth differs from its
/// score at a lesser one (D93).
pub(super) struct DeeperEntry {
    pub(super) fen: &'static str,
    pub(super) deeper: u8,
    pub(super) shallower: u8,
}

/// Reasoned by hand. White's rook can take the pawn on d5, which the pawn on
/// c6 takes back. To one ply the capture scores +400. To two the reply is
/// seen, and a quiet move's +300 is best. So a window with alpha at +300
/// holds the shallower score inside it and leaves the deeper one at its edge.
pub(super) const DEEPER_ENTRY: DeeperEntry = DeeperEntry {
    fen: "4k3/8/2p5/3p4/8/8/8/3RK3 w - - 0 1",
    deeper: 2,
    shallower: 1,
};

/// A position searched below the root to a remaining depth.
pub(super) struct BelowTheRoot {
    pub(super) fen: &'static str,
    pub(super) remaining: u8,
}

/// For a bound stored at the edge of a window (D93): the two captures, whose
/// best variation is three plies long, so a variation cut short by an entry
/// shows.
pub(super) const BOUND_AT_ALPHA: BelowTheRoot = BelowTheRoot {
    fen: TWO_CAPTURES,
    remaining: 3,
};

/// Reasoned by hand. White's king guards the pawn on b2 from c1, and
/// Black's rook on b8 can take it. To three plies White keeps the pawn with
/// Kb1 or Kc2, for −400; the other king moves and the pawn moves lose it,
/// for −500. After Kb1 or Kc2, Rxb2+ is Black's only capture and loses the
/// rook to Kxb2: 0 for White, 400 above Black's best reply. A search that
/// tries captures first and stops at the first reply that reaches its beta
/// returns, with alpha far above −400, a bound above it, and with beta at
/// −500, a bound below it; and stopped partway through Black's replies, it
/// had found less than Black's score. So the entries a search leaves for it
/// can hold a bound that is not its score, which a table that stored a bound
/// as a score would use wrongly (D93).
pub(super) const LOSING_CAPTURE: BelowTheRoot = BelowTheRoot {
    fen: "1r5k/8/8/8/8/8/1P6/2K5 w - - 0 1",
    remaining: 3,
};

/// Moves after which Black's only capture in `LOSING_CAPTURE` loses the
/// rook.
pub(super) const LOSING_CAPTURE_AFTER: [&str; 2] = ["c1b1", "c1c2"];

/// `LOSING_CAPTURE` with the colors swapped and the board upside down, so
/// Black keeps the pawn and White's rook can take it. Plain minimax scores
/// it as `LOSING_CAPTURE` to each depth up to four, with the same moves upside
/// down (`the_losing_capture_with_colors_swapped_scores_the_same`).
/// The sequences of searches in `with_scores` use both, so that a search
/// returns bounds away from the score for each color.
pub(super) const LOSING_CAPTURE_COLORS_SWAPPED: &str = "2k5/1p6/8/8/8/8/8/1R5K b - - 0 1";

/// `LOSING_CAPTURE_AFTER` upside down.
pub(super) const LOSING_CAPTURE_COLORS_SWAPPED_AFTER: [&str; 2] = ["c8b8", "c8c7"];

/// A bishop and a pawn against a knight and a pawn, chosen from a handful
/// of small positions written by hand for the sequences of searches in
/// `with_scores`: to four plies, the search as it stands, which tries
/// captures first, returns upper and lower bounds away from plain minimax's
/// score there (`the_sequence_positions_return_bounds_away_from_their_scores`),
/// so a table that stores a bound wrongly can be seen to.
pub(super) const MINOR_PIECES: &str = "4k3/3p4/8/1n6/8/2B5/3P4/4K3 w - - 0 1";

/// A search interrupted before it finishes its first position (D93).
pub(super) struct Interrupted {
    pub(super) fen: &'static str,
    pub(super) remaining: u8,
    /// The search is refused the move it asks to play at this count, which
    /// comes before the position's search finishes, from an empty table and
    /// with any window. The position has more legal moves than this, and
    /// every one of them leaves the other side at least this many legal
    /// replies less one. With beta out of reach the position plays every
    /// move, and with alpha out of reach the reply to its first move plays
    /// every reply; either way the count is reached first.
    pub(super) interrupt_at: u32,
}

/// The second perft position of `expectations/perft.epd`, with 48 legal
/// moves.
pub(super) const INTERRUPTED: Interrupted = Interrupted {
    fen: "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    remaining: 2,
    interrupt_at: 20,
};

/// Two positions with one position hash that differ in their move counters
/// (D86), searched below the root to a remaining depth.
pub(super) struct SameHash {
    pub(super) fens: [&'static str; 2],
    pub(super) remaining: u8,
}

/// The free-queen example, and the same board at another halfmove clock and
/// fullmove number. Rxa7 is best in both. Played from the first, it reaches
/// fullmove 1; from the second, fullmove 30.
pub(super) const SAME_HASH: SameHash = SameHash {
    fens: [
        "7k/q7/8/8/8/8/8/R6K w - - 0 1",
        "7k/q7/8/8/8/8/8/R6K w - - 7 30",
    ],
    remaining: 2,
};

/// Two positions that differ in one piece and so in hash (D88). In the
/// first, the rook takes the queen on a7. In the second a knight on a3 blocks
/// the rook, so the first position's best move is not legal there.
pub(super) const SHARED_SLOT: [&str; 2] = [
    "7k/q7/8/8/8/8/8/R6K w - - 0 1",
    "7k/q7/8/8/8/N7/8/R6K w - - 0 1",
];
pub(super) const SHARED_MOVE: &str = "a1a7";

/// A root whose search meets, before its depth, one position by two orders
/// of the same moves that differ in their counters.
pub(super) struct Transposed {
    pub(super) fen: &'static str,
    pub(super) depth: u8,
    /// The order the search tries first.
    pub(super) earlier: [&'static str; 3],
    /// The order on the search's variation at `depth`, which reaches the
    /// same position by the hash of D86 with another halfmove clock.
    pub(super) later: [&'static str; 3],
}

/// Line 110 of `strength/ordering-sample.tsv`. Searched to depth 4 from an
/// empty table at 9ad1cba (fisher-cba.4), it reaches the position after
/// ...c5 Kc2 Kd8, with a halfmove clock of 2, and leaves its best move
/// there; its variation at depth 4 then runs ...Kd8 Kc2 c5, the same
/// position with a clock of 0, and goes on with that position's best move.
/// A table that plays the remembered `Move` as stored (D68) puts the first
/// position's move, with its counters, on the variation. Found by running
/// the sample on that copy: the only position of the 300 that showed it at
/// depth 4 with 4,096 entries. The search chose the position; plain minimax
/// supplies the expected values. If a change to the move order sends the
/// variation another way, the position may stop showing the copy: run the
/// sample on it again and say so in the report.
pub(super) const TRANSPOSED: Transposed = Transposed {
    fen: "rnb3nr/3k1ppp/2p5/p2p4/P7/2P5/3B1PPP/3KRBNR b - - 0 18",
    depth: 4,
    earlier: ["c6c5", "d1c2", "d7d8"],
    later: ["d7d8", "d1c2", "c6c5"],
};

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
fn the_two_orders_reach_one_hash_with_other_counters() -> TestResult {
    let root = Position::from_fen(TRANSPOSED.fen)?;
    let earlier = play_all(&root, &TRANSPOSED.earlier)?;
    let later = play_all(&root, &TRANSPOSED.later)?;
    assert_ne!(earlier, later);
    assert_eq!(reference_hash(&earlier)?, reference_hash(&later)?);
    assert_eq!(
        [earlier, later].map(|position| position.to_fen().split(' ').nth(4).map(str::to_owned)),
        [Some("2".to_owned()), Some("0".to_owned())]
    );
    assert!(usize::from(TRANSPOSED.depth) > TRANSPOSED.later.len());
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

#[test]
fn a_deeper_entry_scores_its_position_differently() -> TestResult {
    let root = Position::from_fen(DEEPER_ENTRY.fen)?;
    assert_eq!(
        plain_minimax(&root, DEEPER_ENTRY.deeper).score,
        Score::Centipawns(300)
    );
    assert_eq!(
        plain_minimax(&root, DEEPER_ENTRY.shallower).score,
        Score::Centipawns(400)
    );
    Ok(())
}

#[test]
fn the_bound_position_has_a_full_length_variation() -> TestResult {
    let root = Position::from_fen(BOUND_AT_ALPHA.fen)?;
    let remaining = BOUND_AT_ALPHA.remaining;
    let variations = scored_variations(&root, remaining, 1);
    let (score, moves) = variations.first().ok_or("no variation")?;
    assert!(matches!(score, Score::Centipawns(_)), "{score:?}");
    assert_eq!(moves.len(), usize::from(remaining));
    Ok(())
}

#[test]
fn black_s_only_capture_loses_the_rook_after_the_moves_that_keep_the_pawn() -> TestResult {
    let root = Position::from_fen(LOSING_CAPTURE.fen)?;
    let remaining = LOSING_CAPTURE.remaining;
    let plain = plain_minimax(&root, remaining);
    assert_eq!(plain.score, Score::Centipawns(-400));
    let keeping: Vec<_> = plain
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == plain.score)
        .map(|&(movement, _)| move_text(movement))
        .collect();
    assert_eq!(keeping, LOSING_CAPTURE_AFTER);
    for text in LOSING_CAPTURE_AFTER {
        let after = play(&root, text)?.play();
        let replies = plain_minimax(&after, remaining - 1);
        let captures: Vec<_> = replies
            .root_moves
            .iter()
            .filter(|&&(movement, _)| after.piece_at(movement.to()).is_some())
            .map(|&(movement, score)| (move_text(movement), score))
            .collect();
        assert_eq!(
            captures,
            [("b8b2".to_owned(), Score::Centipawns(0))],
            "after {text}"
        );
        assert_eq!(replies.score, Score::Centipawns(400), "after {text}");
    }
    Ok(())
}

#[test]
fn the_losing_capture_with_colors_swapped_scores_the_same() -> TestResult {
    let losing = Position::from_fen(LOSING_CAPTURE.fen)?;
    let swapped = Position::from_fen(LOSING_CAPTURE_COLORS_SWAPPED)?;
    let upside_down = |text: String| -> String {
        text.chars()
            .map(|character| match character.to_digit(10) {
                Some(rank @ 1..=8) => char::from_digit(9 - rank, 10).unwrap_or(character),
                _ => character,
            })
            .collect()
    };
    for depth in 1..=LOSING_CAPTURE.remaining + 1 {
        let expected = plain_minimax(&losing, depth);
        let actual = plain_minimax(&swapped, depth);
        assert_eq!(actual.score, expected.score, "depth {depth}");
        let mut expected: Vec<_> = expected
            .root_moves
            .into_iter()
            .map(|(movement, score)| (upside_down(move_text(movement)), score))
            .collect();
        let mut actual: Vec<_> = actual
            .root_moves
            .into_iter()
            .map(|(movement, score)| (move_text(movement), score))
            .collect();
        expected.sort_by(|first, second| first.0.cmp(&second.0));
        actual.sort_by(|first, second| first.0.cmp(&second.0));
        assert_eq!(actual, expected, "depth {depth}");
    }
    for (text, swapped_text) in LOSING_CAPTURE_AFTER
        .into_iter()
        .zip(LOSING_CAPTURE_COLORS_SWAPPED_AFTER)
    {
        assert_eq!(upside_down(text.to_owned()), swapped_text);
    }
    Ok(())
}

/// The search as it stands, without a table, of `position` one ply below a
/// root to `remaining` plies with `window`. Once the search takes a table,
/// the ticket that adds it hands this search an empty one, as it does in
/// `killer_moves.rs`.
fn search_without_a_table(position: &Position, remaining: u8, window: (i32, i32)) -> i32 {
    let mut killers = vec![KillerMoves::default(); usize::from(remaining) + 1];
    let mut progress = SearchProgress {
        nodes: 0,
        killers: &mut killers,
        table: &mut crate::TranspositionTable::default(),
    };
    let mut variations: Vec<Vec<Move>> = (0..remaining).map(|_| Vec::new()).collect();
    let Ok(score) = crate::search(
        position,
        1,
        window,
        &mut progress,
        &mut variations,
        &[],
        &mut || Ok::<(), Infallible>(()),
    );
    score
}

/// The positions the sequences of searches in `with_scores` lean on to
/// store bounds that are not scores. For each, a window one centipawn wide
/// above plain minimax's score makes the search as it stands return an upper
/// bound above that score, and one below it a lower bound below it. If a
/// change to the move order ends this, the sequences catch less: say so in
/// the report of the ticket that made it.
#[test]
fn the_sequence_positions_return_bounds_away_from_their_scores() -> TestResult {
    for (fen, remaining) in [
        (MINOR_PIECES, 4),
        (LOSING_CAPTURE.fen, LOSING_CAPTURE.remaining),
        (LOSING_CAPTURE_COLORS_SWAPPED, LOSING_CAPTURE.remaining),
    ] {
        let position = Position::from_fen(fen)?;
        let score = score_value(plain_minimax(&position, remaining).score);
        let gaps = [1, 3, 100, 300, 600];
        let upper_above = gaps.iter().any(|gap| {
            let alpha = score + gap;
            (score + 1..=alpha).contains(&search_without_a_table(
                &position,
                remaining,
                (alpha, alpha + 1),
            ))
        });
        let lower_below = gaps.iter().any(|gap| {
            let beta = score - gap;
            (beta..score).contains(&search_without_a_table(
                &position,
                remaining,
                (beta - 1, beta),
            ))
        });
        assert!(
            upper_above && lower_below,
            "{fen} to {remaining} plies: an upper bound above the score {upper_above}, a lower bound below it {lower_below}"
        );
    }
    Ok(())
}

#[test]
fn the_interrupted_position_has_more_moves_than_the_refusal() -> TestResult {
    let root = Position::from_fen(INTERRUPTED.fen)?;
    // Plain minimax plays every root move, as the search does with the full
    // window from an empty table.
    let moves = u32::try_from(plain_minimax(&root, INTERRUPTED.remaining).root_moves.len())?;
    assert!(moves > INTERRUPTED.interrupt_at, "{moves} legal moves");
    for movement in root.legal_moves() {
        let replies = u32::try_from(movement.play().legal_moves().len())?;
        assert!(
            replies + 1 >= INTERRUPTED.interrupt_at,
            "{} leaves {replies} replies",
            move_text(movement)
        );
    }
    Ok(())
}

#[test]
fn the_same_hash_positions_differ_only_in_their_counters() -> TestResult {
    let [first, second] = SAME_HASH.fens.map(Position::from_fen);
    let (first, second) = (first?, second?);
    assert_ne!(first, second);
    assert_eq!(reference_hash(&first)?, reference_hash(&second)?);
    let [first_fen, second_fen] = SAME_HASH.fens;
    assert_eq!(board_fields(first_fen), board_fields(second_fen));

    let first_best = only_best_move(&first, SAME_HASH.remaining)?;
    let second_best = only_best_move(&second, SAME_HASH.remaining)?;
    assert_eq!(
        [move_text(first_best), move_text(second_best)],
        [SHARED_MOVE; 2]
    );
    // The same origin and destination, but not the same move: each carries
    // the position it reaches, with its own counters.
    assert!(!second.legal_moves().contains(&first_best));
    assert_eq!(
        [fullmove(first_best.play()), fullmove(second_best.play())],
        ["1", "30"]
    );
    Ok(())
}

/// The fields of a FEN that the position hash of D86 reads.
fn board_fields(fen: &str) -> Vec<&str> {
    fen.split(' ').take(4).collect()
}

fn only_best_move(position: &Position, depth: u8) -> Result<Move, String> {
    let plain = plain_minimax(position, depth);
    let best: Vec<_> = plain
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == plain.score)
        .map(|&(movement, _)| movement)
        .collect();
    match best.as_slice() {
        [only] => Ok(*only),
        _ => Err(format!(
            "{} has {} best moves",
            position.to_fen(),
            best.len()
        )),
    }
}

fn fullmove(position: Position) -> String {
    position
        .to_fen()
        .rsplit(' ')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The positions of `strength/ordering-sample.tsv` (drawn 2026-11-27) on
/// which, deepening to depth 4 with the move order memory of one `go`, the
/// first variation at a setting of 2, 3 or 255 differed from the result at a
/// setting of 1 at some depth: every such position among the 300, at 9ad1cba
/// (fisher-cba.4, the table's move tried first), with the table of 4,096
/// entries that `MoveOrderMemory::default()` builds for these tests. The
/// search chose only which positions; the expected value is the rule of D48
/// and D73, the result at a setting of 1. At 0ea2f52 (fisher-cba.3, no table)
/// every setting gives the same first variation on each. The first is the one
/// both reviews of fisher-cba.4 reported. If the table's size in the tests or
/// the move order changes, these may stop showing a difference: run the
/// check over the whole sample again and say so in the report.
pub(super) const FIRST_VARIATION_SAMPLE: [&str; 12] = [
    // Sample line 139: e7e6 a1b1 f8a3 b2a3 at setting 1, e7e6 a3b1 a6a5 b1a3
    // at setting 3.
    "r1bqkbnr/1ppppp1p/p1n3p1/8/5P2/N5PN/PPPPP2P/R1BQKB1R b KQkq - 1 4",
    // Sample lines 52, 189, 199, 240, 245, 253, 276, 280, 286, 291 and 310.
    "r1b1kbnr/1p2ppp1/p1n3qp/3B4/5P2/PQN1P3/RBPP2PP/4K1NR w Kkq - 7 14",
    "2r5/4kNpp/8/4N3/2P5/4P3/PK1P1PPP/4R3 b - - 8 28",
    "rnb1kbnr/ppq1pppp/8/8/P1p2P2/4P3/NPQP2PP/R1B1KBNR w KQkq - 0 9",
    "r1bqkbnr/pppp1pp1/4p2p/n7/8/3P2PB/PPPNPP1P/R1BQK1NR w Kkq - 10 9",
    "rnQ2bnr/1R1ppk1p/8/8/q7/N1P1PNP1/1B1P1KPP/3R4 w - - 18 26",
    "rnbqkb1r/pp2pppp/2pp4/8/4P1n1/1P6/PBPPQPPP/RN2KBNR w KQkq - 2 5",
    "r1bqkbnr/pp2pppp/2np4/8/P1p5/R1N2NP1/1PPPPPBP/2B1QK1R w kq - 12 11",
    "rnbqkb1r/2pppp1p/p5p1/8/1P4n1/P1N2N2/1BPPPPPP/R2QKB1R w KQkq - 2 8",
    "rnb1k1nr/pp2bppp/1qp5/8/3p4/6P1/PP1PPPBP/RNBQK1NR b KQkq - 3 8",
    "rnb1k1nr/6pp/1p6/2p2p2/p1Pp4/P2P2P1/P1KBBP1P/1R4NR b kq - 1 21",
    "rnb1k2r/3p1p2/1p3n2/2p5/2R4p/p1P1P3/P1KBBPPP/6NR b kq - 1 18",
];

/// Every depth from 1 to `depth` at `setting`, with one move order memory,
/// as one `go` deepens.
fn one_go(root: &Position, depth: u8, setting: u8) -> Result<Vec<FinishedResult>, String> {
    let setting = NonZeroU8::new(setting).ok_or("setting 0")?;
    let mut memory = MoveOrderMemory::default();
    (1..=depth)
        .map(|each| {
            minimax_variations_until_interrupted(root, each, setting, &mut memory, || false)
                .ok_or_else(|| format!("{} at depth {each} did not finish", root.to_fen()))
        })
        .collect()
}

/// The root move, the score and every move of the first variation.
fn first_variation(result: &FinishedResult) -> Option<(Score, Vec<String>)> {
    result.variations.first().map(|(score, moves)| {
        (
            *score,
            moves.iter().map(|&movement| move_text(movement)).collect(),
        )
    })
}

/// At each setting above 1, every finished depth's first variation equals
/// the principal variation at a setting of 1 from the same position and
/// depth: its root move, its score and every move (D48, D73). Each search
/// starts from a memory of its own, as each `go` does, so the table is in
/// play. fisher-cba.4 at 9ad1cba fails it: the table's move can be searched
/// before a move that comes earlier in the order without a table, and that
/// earlier move then cannot prove a tie.
#[test]
fn the_first_variation_with_the_table_is_the_result_at_setting_one() -> TestResult {
    const DEPTH: u8 = 4;
    let mut differences = Vec::new();
    for fen in FIRST_VARIATION_SAMPLE {
        let root = Position::from_fen(fen)?;
        let single = one_go(&root, DEPTH, 1)?;
        for setting in [2, 3, 255] {
            let several = one_go(&root, DEPTH, setting)?;
            for (depth, (single, several)) in (1_u8..).zip(single.iter().zip(&several)) {
                let (expected, actual) = (first_variation(single), first_variation(several));
                if actual != expected {
                    differences.push(format!(
                        "{fen} at depth {depth}, setting {setting}: {actual:?}, at setting 1 {expected:?}"
                    ));
                }
            }
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    Ok(())
}

/// Sample line 76 of `strength/ordering-sample.tsv` (fisher-9qg). Deepening
/// to depth 4, depth 3 reports a first variation that begins c2c3 b4c6, so at
/// depth 4 the move that follows the previous variation after c2c3 is b4c6,
/// and the table holds it for that position too. Plain minimax scores b4a6
/// and b4c6 equal best there, and b4a6 comes first in legal order
/// (`after_c2c3_an_earlier_quiet_move_ties_the_previous_variation_s_move`).
/// A copy of fisher-cba.4 that ranks the table's move in a tie as the quiet
/// move it is, even when it follows the previous variation, lets b4a6 take
/// its place: at depth 4 it reports c2c3 b4a6 at every setting. Of the 300
/// sample positions, deepening to depth 4 at a setting of 1, that copy changes
/// the first variation on 18, all at depth 4. If the move order changes, run
/// that scan again and replace this position if it no longer shows the
/// difference.
const TIE_AFTER_THE_PREVIOUS_VARIATION: &str =
    "rnb1kb1r/ppqppppp/8/2p5/1nB4P/N3PN2/PPPP1PP1/R1BQK2R w Kkq - 8 8";

/// The previous variation's first two moves, which the check below needs at
/// depth 3 and which the decisions keep at depth 4.
const KEPT_PREFIX: [&str; 2] = ["c2c3", "b4c6"];

/// The tie the check below needs, from plain minimax: after c2c3, with three
/// plies left as at depth 4, Black's quiet moves b4a6 and b4c6 both score
/// best, and b4a6 comes first in legal order.
#[test]
fn after_c2c3_an_earlier_quiet_move_ties_the_previous_variation_s_move() -> TestResult {
    let root = Position::from_fen(TIE_AFTER_THE_PREVIOUS_VARIATION)?;
    let after = play_all(&root, &KEPT_PREFIX[..1])?;
    let found = plain_minimax(&after, 3);
    let index = |text: &str| -> Result<usize, String> {
        let movement = play(&after, text)?;
        assert!(is_quiet(&after, movement), "{text} is not a quiet move");
        found
            .root_moves
            .iter()
            .position(|&(each, score)| each == movement && score == found.score)
            .ok_or_else(|| format!("{text} does not score best, {:?}", found.score))
    };
    assert!(index("b4a6")? < index(KEPT_PREFIX[1])?, "b4c6 comes first");
    Ok(())
}

/// With the table, at a setting of 1 and of 255, depth 4's first variation
/// begins c2c3 b4c6, the first two moves of depth 3's. D73 keeps c2c3, the
/// root move of the last finished depth, while it is equal best. After
/// c2c3, b4c6 follows the previous variation and is also the table's move;
/// b4a6 ties it and comes earlier in legal order. Without a table the search
/// tries b4c6 first as the previous variation's move and keeps it in the
/// tie, and D93 says a move from the table only changes which move is tried
/// first, so the table must keep b4c6 too. Only this prefix is checked: no
/// decision chooses among the equally exact continuations after it.
#[test]
fn the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie() -> TestResult {
    const DEPTH: u8 = 4;
    let root = Position::from_fen(TIE_AFTER_THE_PREVIOUS_VARIATION)?;
    let prefix = |result: &FinishedResult| -> Vec<String> {
        first_variation(result)
            .map(|(_, moves)| moves.into_iter().take(KEPT_PREFIX.len()).collect())
            .unwrap_or_default()
    };
    for setting in [1, 255] {
        let results = one_go(&root, DEPTH, setting)?;
        let [.., previous, last] = results.as_slice() else {
            return Err("fewer than two finished depths".into());
        };
        assert_eq!(
            prefix(previous),
            KEPT_PREFIX,
            "setting {setting}: depth 3 no longer begins with the previous variation this \
             check needs; choose the position again"
        );
        assert_eq!(prefix(last), KEPT_PREFIX, "depth 4, setting {setting}");
    }
    Ok(())
}

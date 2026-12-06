#![cfg(test)]
//! The transposition-table checks and the independently chosen positions
//! they use. The references look past the horizon and score the second
//! occurrence after the root (D121). The uninterrupted and interrupted
//! searches check which bounds, moves and scores a table may keep.
//! `expectations/past-the-horizon/README.md` records the fixtures.

mod table_entries;
mod table_move_cutoff;
mod with_scores;
mod with_table;

use std::{cmp::Reverse, error::Error, num::NonZeroU8};

use rules::{Move, PieceKind, Position};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, zobrist::Zobrist64};

use super::{
    comparison::{self, move_text, score_value},
    past_the_horizon::{self, Draws, staged::small_corpus},
    plain_minimax::{Horizon, PlainMinimax, Rules, chess_position, past_the_horizon_answer},
    principal_variation,
    several_variations::ScoredVariation,
};
use crate::tests::{MemoryWithTable, search_depth};
use crate::{FinishedResult, Score, SearchProgress, move_order::KillerMoves};

type TestResult = Result<(), Box<dyn Error>>;

/// The draws the search on main scores at a root given alone, D119 and the
/// second occurrence after the root (D121), which the references past the
/// horizon apply: at depth 5 the fortress of `draws::second_occurrence` in
/// the small corpus repeats the position after the root move at ply 5.
const SEARCH_DRAWS: Draws = Draws::SecondOccurrence;

/// `SEARCH_DRAWS` as the reference's rules, the root first in the game.
const SEARCH_RULES: Rules = Rules::SecondOccurrenceAfter(0);

/// The draws the search scores below a position it enters `ply` plies below
/// the root: at the root, `SEARCH_DRAWS`; at ply 1 or more, the position it
/// was handed counts as well, since it lies after the root
/// (fisher-esh.11).
const fn search_draws_at(ply: u8) -> Draws {
    if ply == 0 {
        SEARCH_DRAWS
    } else {
        Draws::SecondOccurrenceBelowTheRoot
    }
}

/// What judges a check of the table, and which positions it uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Reference {
    /// Plain minimax that looks past the horizon (fisher-esh.2), with the
    /// draws by rule and the second occurrence after the root (D121), as the
    /// search on main scores them, and no cutoffs: the search of
    /// fisher-esh.5.
    PastTheHorizon,
    /// The third form (fisher-esh.7, D153): cutoffs inside the depth and
    /// past the horizon, each root move searched with a full window, so
    /// every root move's score is exact. It judges the whole corpus at
    /// today's depths and the full boards, where the form without cutoffs
    /// does not finish. It uses the positions of `PastTheHorizon`.
    PastTheHorizonWithCutoffsInside,
}

impl Reference {
    /// The score of `position` to `depth`, every root move's score in legal
    /// order, and every move played, with `position` the root.
    pub(super) fn minimax(self, position: &Position, depth: u8) -> PlainMinimax {
        self.minimax_at(position, (0, depth))
    }

    /// `minimax` for `position` reached from the root through `earlier`, the
    /// root first: the second occurrence counts every
    /// position after the root, as the search that reached it there counts
    /// it (D121).
    pub(super) fn minimax_after(
        self,
        earlier: &[Position],
        position: &Position,
        remaining: u8,
    ) -> PlainMinimax {
        past_the_horizon_answer(SEARCH_RULES, self.horizon(), earlier, position, remaining).minimax
    }

    /// `minimax` for `position` entered `ply` plies below the root with
    /// `remaining` plies of depth, as `with_table::search_node` searches it:
    /// from ply 1 on, a second occurrence of `position` itself is a draw
    /// (D121), as it is for the search.
    pub(super) fn minimax_at(
        self,
        position: &Position,
        (ply, remaining): (u8, u8),
    ) -> PlainMinimax {
        let rules = search_draws_at(ply).rules(0);
        past_the_horizon_answer(rules, self.horizon(), &[], position, remaining).minimax
    }

    /// Which form of the reference walks past the horizon.
    const fn horizon(self) -> Horizon {
        match self {
            Self::PastTheHorizon => Horizon::LookPast,
            Self::PastTheHorizonWithCutoffsInside => Horizon::LookPastWithCutoffsInside,
        }
    }

    /// The first `setting` root moves' variations, best first, ties in legal
    /// order.
    pub(super) fn variations(
        self,
        position: &Position,
        depth: u8,
        setting: u8,
    ) -> Vec<(Score, Vec<Move>)> {
        let horizon = self.horizon();
        let answer = past_the_horizon_answer(SEARCH_RULES, horizon, &[], position, depth);
        let mut variations: Vec<_> = answer
            .minimax
            .root_moves
            .iter()
            .map(|&(_, score)| score)
            .zip(answer.variations)
            .collect();
        variations.sort_by_key(|&(score, _)| Reverse(score_value(score)));
        variations.truncate(usize::from(setting));
        variations
    }

    /// A variation of `position` searched to `depth` that reports `score`:
    /// the reference's score after each prefix of it, and past the horizon
    /// its replay too (D5, D141 to D143), which decides where it may end.
    pub(super) fn check_each_prefix(
        self,
        position: &Position,
        depth: u8,
        score: Score,
        moves: &[Move],
    ) -> Result<(), String> {
        self.check_each_prefix_at(position, (0, depth), score, moves)
    }

    /// `check_each_prefix` for `position` entered `ply` plies below the root
    /// with `depth` plies of depth, under the draws the search scores there
    /// (`minimax_at`).
    pub(super) fn check_each_prefix_at(
        self,
        position: &Position,
        (ply, depth): (u8, u8),
        score: Score,
        moves: &[Move],
    ) -> Result<(), String> {
        let draws = search_draws_at(ply);
        let horizon = self.horizon();
        principal_variation::verify_past_the_horizon_drawn_by(
            |game: &[Chess]| draws.drawn(game, 0),
            |_, _| None,
            &[],
            &chess_position(position),
            depth,
            score_value(score),
            moves.iter().copied().map(move_text),
        )?;
        past_the_horizon::check_each_prefix(draws, horizon, &[], position, depth, score, moves)
    }

    /// The variations of one finished depth at `setting`: the count,
    /// distinct root moves, each with the reference's score at its rank, and
    /// each variation's replay and prefixes (`several_variations.rs`).
    pub(super) fn check_variations(
        self,
        root: &Position,
        depth: u8,
        setting: u8,
        variations: &[ScoredVariation<'_>],
    ) -> Result<(), String> {
        let expected = self.minimax(root, depth);
        let count = usize::from(setting).min(expected.root_moves.len());
        if variations.len() != count {
            return Err(format!(
                "expected {count} variations, got {}",
                variations.len()
            ));
        }
        let mut ranked: Vec<_> = expected
            .root_moves
            .iter()
            .map(|&(_, score)| score)
            .collect();
        ranked.sort_by_key(|&score| Reverse(score_value(score)));
        let mut seen = Vec::with_capacity(count);
        for (number, (&(score, moves), ranked)) in (1..).zip(variations.iter().zip(ranked)) {
            let root_move = *moves
                .first()
                .ok_or_else(|| format!("variation {number} has no root move"))?;
            let text = move_text(root_move);
            if seen.contains(&root_move) {
                return Err(format!("variation {number}: repeated root move {text}"));
            }
            seen.push(root_move);
            if !expected.root_moves.contains(&(root_move, score)) {
                return Err(format!(
                    "variation {number}: the reference does not score {text} {score:?}"
                ));
            }
            if score != ranked {
                return Err(format!(
                    "variation {number}: expected score {ranked:?} at this rank, got {score:?}"
                ));
            }
            self.check_each_prefix(root, depth, score, moves)
                .map_err(|error| format!("variation {number}: {error}"))?;
        }
        Ok(())
    }

    /// Visits the roots and depths the corpus checks of the table use: the
    /// corpus of fisher-4yn at today's depths with cutoffs inside the depth
    /// (D153); with the reference without cutoffs, the
    /// roots given alone of the small corpus of fisher-esh.2 (D152), since it
    /// does not finish the larger positions of the whole corpus.
    pub(super) fn visit_corpus(
        self,
        mut visit: impl FnMut(&Position, u8) -> TestResult,
    ) -> TestResult {
        match self {
            Self::PastTheHorizonWithCutoffsInside => comparison::visit_comparison_corpus(visit),
            Self::PastTheHorizon => {
                for case in small_corpus()? {
                    if case.earlier.is_empty() {
                        visit(&case.position, case.depth)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// The position whose score differs between two remaining depths.
    pub(super) const fn deeper_entry() -> DeeperEntry {
        DEEPER_ENTRY_PAST_THE_HORIZON
    }

    /// The side to move mates, reached at two plies.
    pub(super) const fn mates() -> MateAtTwoPlies {
        MATES_PAST_THE_HORIZON
    }

    /// The side to move is mated, reached at two plies.
    pub(super) const fn is_mated() -> MateAtTwoPlies {
        IS_MATED_PAST_THE_HORIZON
    }

    /// The position whose search is interrupted before it finishes.
    pub(super) const fn interrupted() -> Interrupted {
        INTERRUPTED_PAST_THE_HORIZON
    }
}

/// White's rook on a6 and knight on b6 can each take the pawn on a4, and
/// the two captures alone score best at depth 1. The rook's capture comes
/// first in legal order, and the search tries the capture by the lesser
/// piece first, so it lowers alpha by one at the root for the rook's capture
/// to prove the tie. At depth 3 e6e7 alone is best, and the two captures tie
/// for the second place. This holds under either evaluation
/// (expectations/searchmoves/reference.py `--past-the-horizon`, each
/// `--evaluation`): cp 800 for both captures at depth 1 and cp 1500, then
/// 800, at depth 3 by the material count; cp 834, then cp 1542 and 858,
/// under `PeSTO`'s tables. The first variation to three plies is three
/// plies long either way. Chosen by fisher-b2e.3 with a seeded search over
/// that reference under the tables: the position used before,
/// `4k3/8/8/3p2p1/8/7N/8/3RK3 w`, tied its captures and its quiet moves by
/// the material count alone.
const TWO_CAPTURES: &str = "8/8/RN2P3/8/p3p1K1/8/8/5k2 w - - 0 1";

/// The two captures that tie at depth 1, in legal order.
const TWO_CAPTURES_TIE: [&str; 2] = ["a6a4", "b6a4"];

/// Positions where the search as it stands lowers alpha by one so that an
/// earlier move can prove a tie (D93), as (setting, depth, FEN).
pub(super) const WINDOW_AT_THE_ROOT: [(u8, u8, &str); 2] =
    [(1, 1, TWO_CAPTURES), (2, 3, TWO_CAPTURES)];

/// Below the root, two quiet moves tie on a reported variation, where the
/// search can move alpha down by one for an earlier quiet move against a
/// killer move. The test below checks only the tie on plain minimax's
/// variations; it does not show the search's killer move or a stored bound
/// there. The staged check of that bound,
/// `a_bound_at_alpha_does_not_answer_alpha_minus_one` in `with_scores.rs`,
/// probes `BOUND_AT_ALPHA` directly instead.
///
/// Chosen by fisher-b2e.3 with a seeded search over
/// expectations/searchmoves/reference.py `--past-the-horizon
/// --evaluation=tables`, and holding by the material count too: in the
/// first, after g6g7, one of the best two root moves to depth 3, Black's
/// quiet e3e4 and e3d3 tie with two plies left; in the second, after b4c3,
/// Black's quiet g7g2 and g7g1 tie. The two captures and the free-queen
/// example of the corpus, used before, tied their quiet moves by the
/// material count alone.
pub(super) const WINDOW_BELOW_THE_ROOT: [(u8, u8, &str); 2] = [
    (2, 3, "8/8/1P4P1/8/3P4/4k3/8/K7 w - - 0 1"),
    (2, 3, "8/6r1/8/K7/1B2k3/8/1P6/8 w - - 0 1"),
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
pub(super) const MATES_PAST_THE_HORIZON: MateAtTwoPlies = MateAtTwoPlies {
    root: "7k/p4K2/6PP/8/8/8/1P6/R7 w - - 0 1",
    fast: ["a1c1", "a7a5"],
    slow: ["a1b1", "a7a6", "b1c1", "a6a5"],
    mate: Score::Mate {
        plies: 1,
        winning: true,
    },
    first_depth: 3,
};

/// The side to move is mated, and its best defence reaches the position at
/// the later ply. Black's king on h8 cannot move. The rook mates from the a-
/// or b-file, and the pawn on d6 guards c5 and e5. After ...a5 the rook
/// reaches b5 at once and mates at ply 4. After ...a6 the pawn guards b5, so
/// the rook waits on the fifth rank until ...a5 and mates at ply 6.
pub(super) const IS_MATED_PAST_THE_HORIZON: MateAtTwoPlies = MateAtTwoPlies {
    root: "7k/p4K2/3p2PP/6R1/8/8/8/8 b - - 0 1",
    fast: ["a7a5", "g5b5"],
    slow: ["a7a6", "g5f5", "a6a5", "f5b5"],
    mate: Score::Mate {
        plies: 2,
        winning: false,
    },
    first_depth: 4,
};

/// A position whose score at a greater remaining depth differs from its
/// score at a lesser one (D93).
pub(super) struct DeeperEntry {
    pub(super) fen: &'static str,
    pub(super) deeper: u8,
    pub(super) shallower: u8,
    /// The position's score to the deeper depth, which every best move
    /// there reaches with a quiet move.
    pub(super) deeper_score: Score,
    /// Its score to the shallower depth, which one capture alone reaches.
    pub(super) shallower_score: Score,
    /// The score of each of the deeper depth's best moves to the shallower
    /// depth.
    pub(super) quiet_at_shallower: Score,
    /// The capture's score to the deeper depth.
    pub(super) capture_at_deeper: Score,
}

/// Chosen by the check author of fisher-qd7 against the reference past the horizon
/// (`print`, and reference.py `--past-the-horizon`). White's rook can take
/// the pawn on d4, which nothing takes back: +200 to one ply, where every
/// other move but Rd3 (which the knight takes) keeps +100. To two plies
/// Black answers Rxd4 with Ne2+, a check that forks the king and the rook,
/// so the rook is lost after the king moves and only kings and a knight are
/// left, a draw by rule: 0. A quiet check is not tried past the horizon
/// (D142), so one ply does not see it. The best moves to two plies are the
/// quiet rook and king moves that keep +100 (Rc1 is forked by Ne2+ too),
/// and after each Black has no capture and is not in check.
pub(super) const DEEPER_ENTRY_PAST_THE_HORIZON: DeeperEntry = DeeperEntry {
    fen: "7k/8/8/8/3p1n2/8/8/3R2K1 w - - 0 1",
    deeper: 2,
    shallower: 1,
    deeper_score: Score::Centipawns(100),
    shallower_score: Score::Centipawns(200),
    quiet_at_shallower: Score::Centipawns(100),
    capture_at_deeper: Score::Centipawns(0),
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

// The witnesses under `PeSTO`'s tables (fisher-b2e.3). By the material
// count the witnesses `DEEPER_ENTRY_PAST_THE_HORIZON`, `LOSING_CAPTURE` and
// `TIE_AFTER_THE_PREVIOUS_VARIATION` hold with the values above; under the
// tables their scores change or their ties go. Each successor is chosen
// with expectations/searchmoves/reference.py `--past-the-horizon
// --evaluation=tables` and checked with the references of these tests under
// the tables (expectations/piece-square-tables/table-witnesses.md).
// fisher-b2e.4 replaces each constant by its successor, named with
// `_UNDER_THE_TABLES` in place of `_PAST_THE_HORIZON` or added, and deletes
// the successors of the checks that read them (`..._under_the_tables`).

/// `DEEPER_ENTRY_PAST_THE_HORIZON` under the tables, the same position: to
/// two plies d1f1 alone is best, cp 104, quiet, and leaves Black no capture
/// and no check; to one ply Rxd4 alone is best, cp 222, and d1f1 scores
/// 109; Rxd4 scores 0 to two plies (Ne2+ and Nxd4, a knight against a king).
pub(super) const DEEPER_ENTRY_UNDER_THE_TABLES: DeeperEntry = DeeperEntry {
    fen: "7k/8/8/8/3p1n2/8/8/3R2K1 w - - 0 1",
    deeper: 2,
    shallower: 1,
    deeper_score: Score::Centipawns(104),
    shallower_score: Score::Centipawns(222),
    quiet_at_shallower: Score::Centipawns(109),
    capture_at_deeper: Score::Centipawns(0),
};

/// `LOSING_CAPTURE`'s best moves to its remaining depth, with their score,
/// and each move of `LOSING_CAPTURE_AFTER` with Black's best reply after it:
/// both keep the pawn at cp -400 by the material count.
const LOSING_CAPTURE_BEST: LosingCaptureScores = LosingCaptureScores {
    best: &LOSING_CAPTURE_AFTER,
    score: -400,
    replies: [400, 400],
};

/// Under the tables Kc2 alone is best, cp -397, and Kb1 scores -402; after
/// either, Rxb2+ is still Black's only capture and loses the rook (cp 0),
/// and Black's best reply is cp 397 or 402. `LOSING_CAPTURE_AFTER` keeps
/// both moves, which the sequences of `with_scores` read.
const LOSING_CAPTURE_BEST_UNDER_THE_TABLES: LosingCaptureScores = LosingCaptureScores {
    best: &["c1c2"],
    score: -397,
    replies: [402, 397],
};

/// What `check_the_losing_capture` expects of `LOSING_CAPTURE`.
struct LosingCaptureScores {
    best: &'static [&'static str],
    score: i32,
    /// Black's best reply after each move of `LOSING_CAPTURE_AFTER`.
    replies: [i32; 2],
}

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

/// The reference without
/// cutoffs does not finish perft position 2's first root move in six
/// minutes (expectations/past-the-horizon/README.md), and the checks need
/// its score. Found by the check author of fisher-qd7 with a seeded search
/// over positions of two kings, two queens, two rooks and two bishops for
/// the property above, with no root move that gives check: 39 legal moves,
/// each leaving at least 19 replies. The reference past the horizon scores
/// it cp 0 to two plies with 13,039 nodes.
pub(super) const INTERRUPTED_PAST_THE_HORIZON: Interrupted = Interrupted {
    fen: "2K2k2/4q3/1b6/5B2/8/2R5/3r4/Q7 w - - 0 1",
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
    /// The order whose search leaves the position's entry, with its best
    /// move, at the finished depth before `depth`.
    pub(super) earlier: [&'static str; 3],
    /// The order on the search's variation at `depth`, which reaches the
    /// same position by the hash of D86 with another halfmove clock.
    pub(super) later: [&'static str; 3],
}

/// fisher-esh.13: a witness for the D68 copy, a table that plays the
/// remembered `Move` as stored, through deepening with the search looking
/// past the horizon. The copy shows where a variation passes a position by
/// one order of moves and plays the move the table stored for it when an
/// earlier search reached it by another order, with another halfmove clock.
/// Here that happens across finished depths. Depth 3 reaches the position
/// after ...d3 Ka2 Kb5 (ply 3) at the horizon and stores no move there.
/// Depth 4 is the first depth that searches it with a ply left, and stores
/// its best move a2b1 with clock 2. Depth 5 meets the same position as
/// ...Kb5 Ka2 d3, clock 0, with two plies left. The entry's remaining depth
/// is one, so the stored score does not end the search there; the table's
/// move is tried first and stays on the variation. The copy puts there the
/// move stored at clock 2, which carries that clock; the legal moves of the
/// position in hand do not contain it.
///
/// That is the mechanism for this position, not a least depth for the copy
/// in general: within one depth, another order can reach a stored position
/// with plies left, and a stored score of the same remaining depth ends the
/// search only when its bound settles the window. The scans in
/// `expectations/past-the-horizon/README.md` found the copy at depth 5 and
/// none at depth 4, which is evidence about those scans only.
///
/// Found by deepening 700 seeded endgames (kings and pawns, some with one
/// knight, bishop or rook) on that copy with 4,096 entries: of the 6 that
/// showed it by depth 5, the one with the fewest pieces. The copy chose the
/// position (D162); plain minimax past the horizon supplies every expected
/// value, and the two orders and their counters are checked on shakmaty's
/// position hash. Which position shows the copy depends on the move order,
/// so `MORE_TRANSPOSED_ON_EACH_COMMIT` and `MORE_TRANSPOSED_WEEKLY` keep six
/// more from the same scans as checks.
///
/// The position before, line 110 of `strength/ordering-sample.tsv` at depth
/// 4, showed the copy only while the search stopped at the horizon; the
/// scan of 4,300 positions that then found none past the horizon stopped at
/// depth 4.
pub(super) const TRANSPOSED: Transposed = Transposed {
    fen: "8/8/k7/8/3pP3/8/8/1K6 b - - 0 30",
    depth: 5,
    earlier: ["d4d3", "b1a2", "a6b5"],
    later: ["a6b5", "b1a2", "d4d3"],
};

/// fisher-esh.13, D162: six more roots, with their depths, that showed the
/// D68 copy in the scans that found `TRANSPOSED`. Each is deepened from an
/// empty table and judged by a reference, as `TRANSPOSED` is. A change to
/// the move order can send any of them another way: rerun
/// `expectations/past-the-horizon/d68-copy` and replace any root the copy
/// no longer fails. These four are checked on every commit.
pub(super) const MORE_TRANSPOSED_ON_EACH_COMMIT: [(&str, u8); 4] = [
    ("8/8/1P4p1/6kp/P7/7P/8/5K2 b - - 0 30", 5),
    ("8/4p3/N6P/1k6/8/5K2/8/8 b - - 0 30", 5),
    ("8/3p4/7P/4K2P/4p3/8/8/4k3 w - - 0 30", 6),
    ("8/8/1K1PP2p/8/2p5/8/7k/8 w - - 0 30", 6),
];

/// The two of the six whose deepening searches the most nodes, 10,407 and
/// 11,963 against 12,021 for the four above together, so they run in the
/// weekly suite only.
pub(super) const MORE_TRANSPOSED_WEEKLY: [(&str, u8); 2] = [
    ("3k4/7R/8/8/8/p1P5/5r2/1K6 w - - 0 30", 6),
    ("8/3k3B/8/3P3p/1P6/5Kp1/8/8 w - - 0 30", 6),
];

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

/// The positions `moves` pass through from `root`, the root first, without
/// the one they reach.
fn path_before(root: &Position, moves: &[&str]) -> Result<Vec<Position>, String> {
    let mut path = Vec::with_capacity(moves.len());
    let mut position = *root;
    for text in moves {
        path.push(position);
        position = play(&position, text)?.play();
    }
    Ok(path)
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

/// The reference's root scores, best first, ties in legal order.
fn ranked_scores(reference: Reference, root: &Position, depth: u8) -> Vec<Score> {
    let mut scores: Vec<_> = reference
        .minimax(root, depth)
        .root_moves
        .into_iter()
        .map(|(_, score)| score)
        .collect();
    scores.sort_by_key(|&score| Reverse(score_value(score)));
    scores
}

#[test]
fn the_root_positions_tie_across_the_last_requested_place() -> TestResult {
    root_positions_tie(WINDOW_AT_THE_ROOT)
}

fn root_positions_tie(windows: [(u8, u8, &str); 2]) -> TestResult {
    let reference = Reference::PastTheHorizon;
    for (setting, depth, fen) in windows {
        let scores = ranked_scores(reference, &Position::from_fen(fen)?, depth);
        let last = usize::from(setting);
        assert!(
            scores.get(last - 1).is_some() && scores.get(last - 1) == scores.get(last),
            "{reference:?}: {fen} at depth {depth}: places {last} and {} do not tie: \
             {scores:?}",
            last + 1
        );
    }
    Ok(())
}

#[test]
fn the_two_captures_tie_at_depth_one_with_the_rook_first() -> TestResult {
    two_captures_tie(TWO_CAPTURES, TWO_CAPTURES_TIE)
}

fn two_captures_tie(fen: &str, tie: [&str; 2]) -> TestResult {
    let root = Position::from_fen(fen)?;
    let reference = Reference::PastTheHorizon;
    let found = reference.minimax(&root, 1);
    let best: Vec<_> = found
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == found.score)
        .map(|&(movement, _)| move_text(movement))
        .collect();
    assert_eq!(best, tie, "{reference:?}");
    Ok(())
}

#[test]
fn a_reported_variation_passes_through_two_tied_quiet_moves() -> TestResult {
    tied_quiet_moves_on_a_reported_variation(WINDOW_BELOW_THE_ROOT)
}

fn tied_quiet_moves_on_a_reported_variation(windows: [(u8, u8, &str); 2]) -> TestResult {
    let reference = Reference::PastTheHorizon;
    for (setting, depth, fen) in windows {
        let root = Position::from_fen(fen)?;
        let found = reference
            .variations(&root, depth, setting)
            .iter()
            .any(|(_, moves)| has_tied_quiet_moves_below_the_root(reference, &root, depth, moves));
        assert!(
            found,
            "{reference:?}: {fen} at depth {depth}, setting {setting}: no tie of quiet \
             moves below the root"
        );
    }
    Ok(())
}

/// Whether some position on the variation, after its first move and inside
/// the depth, has two or more quiet moves that the reference scores as its
/// best.
fn has_tied_quiet_moves_below_the_root(
    reference: Reference,
    root: &Position,
    depth: u8,
    moves: &[Move],
) -> bool {
    let mut position = *root;
    let mut earlier = Vec::new();
    for (ply, movement) in (0_u8..depth).zip(moves) {
        if ply > 0 {
            let plain = reference.minimax_after(&earlier, &position, depth - ply);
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
        earlier.push(position);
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
    let reference = Reference::PastTheHorizon;
    for case in [Reference::mates(), Reference::is_mated()] {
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
        // The search reaches `fast` two plies below the root, through them.
        let through = path_before(&root, &case.fast)?;
        assert_eq!(
            reference.minimax_after(&through, &fast, remaining).score,
            case.mate,
            "{reference:?}: {} after {:?}",
            case.root,
            case.fast
        );
        // The first depth: one less does not see the mate.
        assert_ne!(
            reference
                .minimax_after(&through, &fast, remaining - 1)
                .score,
            case.mate,
            "{reference:?}: {} after {:?}",
            case.root,
            case.fast
        );
    }
    Ok(())
}

#[test]
fn the_slow_path_is_the_slower_mate_and_comes_first_in_legal_order() -> TestResult {
    let reference = Reference::PastTheHorizon;
    check_the_slow_path(reference, &Reference::mates())?;
    Ok(())
}

fn check_the_slow_path(reference: Reference, mates: &MateAtTwoPlies) -> TestResult {
    let root = Position::from_fen(mates.root)?;
    let plain = reference.minimax(&root, mates.first_depth + 2);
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
    let (slow_index, slow) = score_of(mates.slow[0])?;
    let (fast_index, fast) = score_of(mates.fast[0])?;
    let mate_in = |plies| Score::Mate {
        plies,
        winning: true,
    };
    assert_eq!((fast, slow), (mate_in(3), mate_in(5)), "{reference:?}");
    assert_eq!(plain.score, mate_in(3), "{reference:?}");
    assert!(slow_index < fast_index, "{} first", mates.slow[0]);
    Ok(())
}

#[test]
fn the_mated_side_s_best_defence_takes_the_slow_path() -> TestResult {
    let reference = Reference::PastTheHorizon;
    let is_mated = Reference::is_mated();
    let root = Position::from_fen(is_mated.root)?;
    let mated_in = |plies| Score::Mate {
        plies,
        winning: false,
    };
    let deep = reference.minimax(&root, is_mated.first_depth + 2);
    assert_eq!(deep.score, mated_in(6), "{reference:?}");
    assert_eq!(
        deep.chosen_root_move().map(move_text).as_deref(),
        Some(is_mated.slow[0]),
        "{reference:?}"
    );
    let fast_root_move = play(&root, is_mated.fast[0])?;
    assert!(
        deep.root_moves.contains(&(fast_root_move, mated_in(4))),
        "{reference:?}: {} is mated at ply 4",
        is_mated.fast[0]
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
    let reference = Reference::PastTheHorizon;
    for depth in 1..=3 {
        let plain = reference.minimax(&first, depth);
        let best: Vec<_> = plain
            .root_moves
            .iter()
            .filter(|&&(_, score)| score == plain.score)
            .map(|&(movement, _)| move_text(movement))
            .collect();
        assert_eq!(best, [SHARED_MOVE], "{reference:?}, depth {depth}");
        assert_ne!(
            plain.score,
            reference.minimax(&second, depth).score,
            "{reference:?}, depth {depth}"
        );
    }
    Ok(())
}

#[test]
fn a_deeper_entry_scores_its_position_differently() -> TestResult {
    deeper_entry_scores_differently(&Reference::deeper_entry())
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_deeper_entry_scores_its_position_differently_under_the_tables() -> TestResult {
    deeper_entry_scores_differently(&DEEPER_ENTRY_UNDER_THE_TABLES)
}

fn deeper_entry_scores_differently(entry: &DeeperEntry) -> TestResult {
    let reference = Reference::PastTheHorizon;
    let root = Position::from_fen(entry.fen)?;
    let deeper = reference.minimax(&root, entry.deeper);
    let shallower = reference.minimax(&root, entry.shallower);
    assert_eq!(deeper.score, entry.deeper_score, "{reference:?}");
    assert_eq!(shallower.score, entry.shallower_score, "{reference:?}");
    // The checks with a window at the deeper score need the shallower
    // score above it.
    assert!(
        score_value(entry.shallower_score) > score_value(entry.deeper_score),
        "{reference:?}"
    );
    check_the_deeper_entry_s_moves(reference, entry, &root, &deeper, &shallower)?;
    Ok(())
}

/// What the checks of the table move need of `entry` (`with_table.rs`,
/// `table_move_cutoff.rs`, `table_entries.rs`): every best move to the
/// deeper depth is quiet, scores `quiet_at_shallower` to the shallower
/// depth, and leaves the other side no capture and no check, so a search to
/// one ply that plays it first plays nothing past the horizon; to the
/// shallower depth one capture alone scores best, and it scores
/// `capture_at_deeper` to the deeper depth.
fn check_the_deeper_entry_s_moves(
    reference: Reference,
    entry: &DeeperEntry,
    root: &Position,
    deeper: &PlainMinimax,
    shallower: &PlainMinimax,
) -> TestResult {
    let mut best_deeper = 0;
    for &(movement, score) in &deeper.root_moves {
        if score == deeper.score {
            best_deeper += 1;
            check_a_quiet_best_move(reference, entry, root, shallower, movement);
        }
    }
    assert_ne!(
        best_deeper, 0,
        "{reference:?}: no best move to the deeper depth"
    );
    let best_shallower: Vec<_> = shallower
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == shallower.score)
        .map(|&(movement, _)| movement)
        .collect();
    let [capture] = best_shallower[..] else {
        return Err(format!(
            "{reference:?}: {} best moves to one ply",
            best_shallower.len()
        )
        .into());
    };
    assert!(!is_quiet(root, capture), "{reference:?}");
    assert_eq!(
        score_of(deeper, capture),
        Some(entry.capture_at_deeper),
        "{reference:?}: {}",
        move_text(capture)
    );
    Ok(())
}

/// A best move to the deeper depth: quiet, `quiet_at_shallower` to the
/// shallower depth, and no capture or check for the other side after it.
fn check_a_quiet_best_move(
    reference: Reference,
    entry: &DeeperEntry,
    root: &Position,
    shallower: &PlainMinimax,
    movement: Move,
) {
    let text = move_text(movement);
    assert!(is_quiet(root, movement), "{reference:?}: {text}");
    assert_eq!(
        score_of(shallower, movement),
        Some(entry.quiet_at_shallower),
        "{reference:?}: {text}"
    );
    let after = movement.play();
    assert!(!after.is_in_check(), "{reference:?}: {text} gives check");
    assert!(
        after
            .legal_moves()
            .iter()
            .all(|&reply| is_quiet(&after, reply)),
        "{reference:?}: {text} leaves a capture"
    );
}

/// The score `found` gives `movement` at the root.
fn score_of(found: &PlainMinimax, movement: Move) -> Option<Score> {
    found
        .root_moves
        .iter()
        .find(|&&(candidate, _)| candidate == movement)
        .map(|&(_, score)| score)
}

#[test]
fn the_bound_position_has_a_full_length_variation() -> TestResult {
    bound_position_has_a_full_length_variation(&BOUND_AT_ALPHA)
}

fn bound_position_has_a_full_length_variation(bound: &BelowTheRoot) -> TestResult {
    let root = Position::from_fen(bound.fen)?;
    let remaining = bound.remaining;
    let reference = Reference::PastTheHorizon;
    let variations = reference.variations(&root, remaining, 1);
    let (score, moves) = variations.first().ok_or("no variation")?;
    assert!(
        matches!(score, Score::Centipawns(_)),
        "{reference:?}: {score:?}"
    );
    assert_eq!(moves.len(), usize::from(remaining), "{reference:?}");
    Ok(())
}

#[test]
fn black_s_only_capture_loses_the_rook_after_the_moves_that_keep_the_pawn() -> TestResult {
    let reference = Reference::PastTheHorizon;
    check_the_losing_capture(reference, &LOSING_CAPTURE_BEST)?;
    Ok(())
}

#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn black_s_only_capture_loses_the_rook_after_the_moves_that_keep_the_pawn_under_the_tables()
-> TestResult {
    check_the_losing_capture(
        Reference::PastTheHorizon,
        &LOSING_CAPTURE_BEST_UNDER_THE_TABLES,
    )
}

/// The losing capture's best moves and score are `expected`'s, and after
/// each move of `LOSING_CAPTURE_AFTER` Black's only capture loses the rook
/// and its best reply scores as `expected` says.
fn check_the_losing_capture(reference: Reference, expected: &LosingCaptureScores) -> TestResult {
    let root = Position::from_fen(LOSING_CAPTURE.fen)?;
    let remaining = LOSING_CAPTURE.remaining;
    let plain = reference.minimax(&root, remaining);
    assert_eq!(plain.score, Score::Centipawns(expected.score));
    let keeping: Vec<_> = plain
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == plain.score)
        .map(|&(movement, _)| move_text(movement))
        .collect();
    assert_eq!(keeping, expected.best);
    for (text, reply) in LOSING_CAPTURE_AFTER.into_iter().zip(expected.replies) {
        let after = play(&root, text)?.play();
        let replies = reference.minimax_after(std::slice::from_ref(&root), &after, remaining - 1);
        let captures: Vec<_> = replies
            .root_moves
            .iter()
            .filter(|&&(movement, _)| after.piece_at(movement.to()).is_some())
            .map(|&(movement, score)| (move_text(movement), score))
            .collect();
        assert_eq!(
            captures,
            [("b8b2".to_owned(), Score::Centipawns(0))],
            "{reference:?}: after {text}"
        );
        assert_eq!(
            replies.score,
            Score::Centipawns(reply),
            "{reference:?}: after {text}"
        );
    }
    Ok(())
}

#[test]
fn the_losing_capture_with_colors_swapped_scores_the_same() -> TestResult {
    let losing = Position::from_fen(LOSING_CAPTURE.fen)?;
    let swapped = Position::from_fen(LOSING_CAPTURE_COLORS_SWAPPED)?;
    let reference = Reference::PastTheHorizon;
    for depth in 1..=LOSING_CAPTURE.remaining + 1 {
        let expected = reference.minimax(&losing, depth);
        let actual = reference.minimax(&swapped, depth);
        assert_eq!(actual.score, expected.score, "{reference:?}, depth {depth}");
        let mut expected: Vec<_> = expected
            .root_moves
            .into_iter()
            .map(|(movement, score)| (upside_down(&move_text(movement)), score))
            .collect();
        let mut actual: Vec<_> = actual
            .root_moves
            .into_iter()
            .map(|(movement, score)| (move_text(movement), score))
            .collect();
        expected.sort_by(|first, second| first.0.cmp(&second.0));
        actual.sort_by(|first, second| first.0.cmp(&second.0));
        assert_eq!(actual, expected, "{reference:?}, depth {depth}");
    }
    for (text, swapped_text) in LOSING_CAPTURE_AFTER
        .into_iter()
        .zip(LOSING_CAPTURE_COLORS_SWAPPED_AFTER)
    {
        assert_eq!(upside_down(text), swapped_text);
    }
    Ok(())
}

/// A move's text with the board upside down: each rank mirrored.
fn upside_down(text: &str) -> String {
    text.chars()
        .map(|character| match character.to_digit(10) {
            Some(rank @ 1..=8) => char::from_digit(9 - rank, 10).unwrap_or(character),
            _ => character,
        })
        .collect()
}

/// The search as it stands, without a table, of `position` one ply below a
/// root to `remaining` plies with `window`. Once the search takes a table,
/// the ticket that adds it hands this search an empty one, as it does in
/// `killer_moves.rs`.
fn search_without_a_table(position: &Position, remaining: u8, window: (i32, i32)) -> i32 {
    let mut killers = vec![KillerMoves::default(); usize::from(remaining) + 1];
    let mut table = crate::TranspositionTable::with_entries(0);
    let mut progress = SearchProgress::new(&[], position, &mut killers, &mut table);
    let mut variations: Vec<Vec<Move>> = (0..remaining).map(|_| Vec::new()).collect();
    crate::search(
        position,
        1,
        window,
        &mut progress,
        &mut variations,
        &[],
        &mut crate::tests::before_test_node(|| false),
    )
    .unwrap()
}

/// The same for the search of fisher-esh.5, against the reference past the
/// horizon. Whether a search returns bounds away from the score depends on
/// its move order, so nothing can show this before that search exists.
#[test]
fn the_sequence_positions_return_bounds_away_from_their_scores_past_the_horizon() -> TestResult {
    check_bounds_away_from_the_scores(Reference::PastTheHorizon)
}

fn check_bounds_away_from_the_scores(reference: Reference) -> TestResult {
    for (fen, remaining) in [
        (MINOR_PIECES, 4),
        (LOSING_CAPTURE.fen, LOSING_CAPTURE.remaining),
        (LOSING_CAPTURE_COLORS_SWAPPED, LOSING_CAPTURE.remaining),
    ] {
        let position = Position::from_fen(fen)?;
        let score = score_value(reference.minimax_at(&position, (1, remaining)).score);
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
            "{reference:?}: {fen} to {remaining} plies: an upper bound above the score \
             {upper_above}, a lower bound below it {lower_below}"
        );
    }
    Ok(())
}

#[test]
fn the_interrupted_position_has_more_moves_than_the_refusal() -> TestResult {
    let reference = Reference::PastTheHorizon;
    let interrupted = Reference::interrupted();
    let root = Position::from_fen(interrupted.fen)?;
    // Plain minimax plays every root move, as the search does with the
    // full window from an empty table: one for each legal move.
    let moves = u32::try_from(root.legal_moves().len())?;
    assert!(
        moves > interrupted.interrupt_at,
        "{reference:?}: {moves} legal moves"
    );
    for movement in root.legal_moves() {
        let after = movement.play();
        let replies = u32::try_from(after.legal_moves().len())?;
        assert!(
            replies + 1 >= interrupted.interrupt_at,
            "{reference:?}: {} leaves {replies} replies",
            move_text(movement)
        );
    }
    // The checks compare a finished search with the reference's score.
    let found = reference.minimax(&root, interrupted.remaining);
    assert_eq!(found.root_moves.len(), root.legal_moves().len());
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

    let reference = Reference::PastTheHorizon;
    let first_best = only_best_move(reference, &first, SAME_HASH.remaining)?;
    let second_best = only_best_move(reference, &second, SAME_HASH.remaining)?;
    assert_eq!(
        [move_text(first_best), move_text(second_best)],
        [SHARED_MOVE; 2],
        "{reference:?}"
    );
    // The same origin and destination, but not the same move: each
    // carries the position it reaches, with its own counters.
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

fn only_best_move(reference: Reference, position: &Position, depth: u8) -> Result<Move, String> {
    let plain = reference.minimax(position, depth);
    let best: Vec<_> = plain
        .root_moves
        .iter()
        .filter(|&&(_, score)| score == plain.score)
        .map(|&(movement, _)| movement)
        .collect();
    match best.as_slice() {
        [only] => Ok(*only),
        _ => Err(format!(
            "{reference:?}: {} has {} best moves",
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
/// entries that `MemoryWithTable::default()` builds for these tests. The
/// search chose only which positions; the expected value is the rule of D48
/// and D73, the result at a setting of 1. At 0ea2f52 (fisher-cba.3, no table)
/// every setting gives the same first variation on each. The first is the one
/// both reviews of fisher-cba.4 reported. If the table's size in the tests or
/// the move order changes, these may stop showing a difference: run the
/// check over the whole sample again and say so in the report.
///
/// Past the horizon they do not (fisher-esh.10): with fisher-esh.5's search
/// and the same fault (the table's move without its order in a tie, the
/// copy of 9ad1cba), none of the 300 shows a difference. Of 4,300 positions
/// (the sample and 4,000 of seeded walks from the starting position, seed
/// 20261203, 6 to 35 plies) the copy shows one at 74 today and at 10 past
/// the horizon, none of them both. The last four below are four of those
/// 10, the ones where it shows at most settings; the first twelve show it
/// today. So the sample catches the copy either way.
pub(super) const FIRST_VARIATION_SAMPLE: [&str; 16] = [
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
    // Past the horizon (fisher-esh.10): differences at settings 2, 3 and 255.
    "rn4nr/2kpb2p/2b3pP/pp2pp2/6q1/3P2NR/2PKPPP1/2RQ1BN1 w - a6 0 18",
    "rnbqk2r/pp1p1pQ1/2p1p2p/6B1/1n1b2P1/8/P1P1PP1P/RN2KBNR b kq - 1 10",
    "2bq1b2/2pkpQ2/p2p1n1p/2B2pp1/p3PnPP/2P5/1P1K1P2/RN3BNR w - - 1 18",
    "rnb1kbnr/2p5/3q1pp1/pp1pp2p/1P6/2NP1PP1/PBP1P2P/R2QKBNR w kq - 2 13",
];

/// Every depth from 1 to `depth` at `setting`, with one move order memory,
/// as one `go` deepens.
fn one_go(root: &Position, depth: u8, setting: u8) -> Result<Vec<FinishedResult>, String> {
    let setting = NonZeroU8::new(setting).ok_or("setting 0")?;
    let mut memory = MemoryWithTable::default();
    (1..=depth)
        .map(|each| {
            search_depth(root, each, setting, &mut memory, || false)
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
    let _budget = crate::tests::node_budget::measured_budget(2_646_994, 217_937);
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

/// A position where the move that follows the previous variation ties an
/// earlier quiet move (fisher-9qg), chosen by fisher-esh.10 with the
/// references alone, so that it holds whether the search stops at the
/// horizon or looks past it. With plain minimax and with the reference past
/// the horizon:
///
/// - D73 keeps d1h5 as the root move at depths 3 and 4 (the previous best
///   while it is equal best, otherwise the first best in legal order);
/// - after d1h5, which gives check, e8d8 is the only best reply with two
///   plies left, so depth 3's first variation begins d1h5 e8d8 in any search
///   that reports a best variation;
/// - with three plies left, as at depth 4, the quiet moves g7f7 and e8d8
///   both score best, and g7f7 comes first in legal order.
///
/// So at depth 4 the move that follows the previous variation after d1h5 is
/// e8d8, and the table holds it for that position too. A copy of
/// fisher-cba.4 that ranks the table's move in a tie as the quiet move it
/// is, even when it follows the previous variation, lets g7f7 take its
/// place: at depth 4 it reports d1h5 g7f7, at the horizon and past it (seen
/// on fisher-esh.5's search). Found among 4,000 positions of seeded random
/// walks from the starting position (seed 20261203, 6 to 35 plies), the
/// only one with all three properties under both references. It replaces
/// sample line 76 (`rnb1kb1r/ppqppppp/8/2p5/1nB4P/N3PN2/PPPP1PP1/R1BQK2R w`),
/// whose first variation past the horizon begins a1b1 b4a6. If a check
/// below fails on its first assertion, the references have changed: scan
/// again.
const TIE_AFTER_THE_PREVIOUS_VARIATION: &str =
    "r3kbn1/ppqbp1r1/2pp3p/1B3Pp1/P2K4/2PP2PP/RP1B1P2/1N1Q2NR w - - 3 18";

/// The previous variation's first two moves, which the check below needs at
/// depth 3 and which the decisions keep at depth 4.
const KEPT_PREFIX: [&str; 2] = ["d1h5", "e8d8"];

/// The quiet reply that ties `KEPT_PREFIX[1]` with three plies left, and
/// comes earlier in legal order.
const EARLIER_TIED_REPLY: &str = "g7f7";

/// `TIE_AFTER_THE_PREVIOUS_VARIATION` under `PeSTO`'s tables (fisher-b2e.3),
/// where by the material count every quiet king move ties there. Found by a
/// seeded search over small endgames with expectations/searchmoves/
/// reference.py `--past-the-horizon --evaluation=tables`:
///
/// - D73 keeps h1f2 at depths 3 and 4: h1f2 and h1g3 tie at depth 1 (cp
///   158) with h1f2 first in legal order, h1g3 alone is best at depth 2
///   (cp 150), h1f2 alone at depth 3 (cp 184), and both tie at depth 4 (cp
///   181);
/// - after h1f2, e7e6 is the only best reply with two plies left (cp 184
///   for White);
/// - with three plies left the quiet king moves e7d6 and e7e6 both score
///   best (cp 181), and e7d6 comes first in legal order.
const TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES: &str = "8/3pk3/8/8/6K1/8/8/7N w - - 0 1";
const KEPT_PREFIX_UNDER_THE_TABLES: [&str; 2] = ["h1f2", "e7e6"];
const EARLIER_TIED_REPLY_UNDER_THE_TABLES: &str = "e7d6";

/// The same past the horizon, with the third form (D153), whose every root
/// move's score is exact; too long in debug for every mutant.
#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn after_the_root_move_an_earlier_quiet_reply_ties_the_previous_variation_s_reply_past_the_horizon()
-> TestResult {
    check_the_tie_after_the_root_move(
        Reference::PastTheHorizonWithCutoffsInside,
        (
            TIE_AFTER_THE_PREVIOUS_VARIATION,
            KEPT_PREFIX,
            EARLIER_TIED_REPLY,
        ),
    )
}

/// The check above at `TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES`,
/// with the reference without cutoffs, which finishes that small endgame in
/// every build.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn after_the_root_move_an_earlier_quiet_reply_ties_the_previous_variation_s_reply_under_the_tables()
-> TestResult {
    check_the_tie_after_the_root_move(
        Reference::PastTheHorizon,
        (
            TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES,
            KEPT_PREFIX_UNDER_THE_TABLES,
            EARLIER_TIED_REPLY_UNDER_THE_TABLES,
        ),
    )
}

fn check_the_tie_after_the_root_move(
    reference: Reference,
    (fen, kept, earlier): (&str, [&str; 2], &str),
) -> TestResult {
    let root = Position::from_fen(fen)?;
    let best = |found: &PlainMinimax| -> Vec<String> {
        found
            .root_moves
            .iter()
            .filter(|&&(_, score)| score == found.score)
            .map(|&(movement, _)| move_text(movement))
            .collect()
    };
    // D73 at the root, depth by depth.
    let mut chosen: Option<String> = None;
    for depth in 1..=4 {
        let tied = best(&reference.minimax(&root, depth));
        chosen = match chosen {
            Some(previous) if tied.contains(&previous) => Some(previous),
            _ => tied.first().cloned(),
        };
        if depth >= 3 {
            assert_eq!(
                chosen.as_deref(),
                Some(kept[0]),
                "the root move at depth {depth}"
            );
        }
    }
    let after = play_all(&root, &kept[..1])?;
    assert_eq!(
        best(&reference.minimax_after(&[root], &after, 2)),
        [kept[1]],
        "the only best reply with two plies left"
    );
    let found = reference.minimax_after(&[root], &after, 3);
    let index = |text: &str| -> Result<usize, String> {
        let movement = play(&after, text)?;
        assert!(is_quiet(&after, movement), "{text} is not a quiet move");
        found
            .root_moves
            .iter()
            .position(|&(each, score)| each == movement && score == found.score)
            .ok_or_else(|| format!("{text} does not score best, {:?}", found.score))
    };
    assert!(index(earlier)? < index(kept[1])?, "{} comes first", kept[1]);
    Ok(())
}

/// With the table, at a setting of 1 and of 255, depth 4's first variation
/// begins d1h5 e8d8, the first two moves of depth 3's. D73 keeps d1h5, the
/// root move of the last finished depth, while it is equal best. After
/// d1h5, e8d8 follows the previous variation and is also the table's move;
/// g7f7 ties it and comes earlier in legal order. Without a table the search
/// tries e8d8 first as the previous variation's move and keeps it in the
/// tie, and D93 says a move from the table only changes which move is tried
/// first, so the table must keep e8d8 too. Only this prefix is checked: no
/// decision chooses among the equally exact continuations after it.
#[test]
fn the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(202_537, 166_974);
    table_move_keeps_its_place(TIE_AFTER_THE_PREVIOUS_VARIATION, KEPT_PREFIX)
}

/// The check above at `TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES`.
/// The reference without cutoffs plays 10, 97, 950 and 7,086 moves at
/// depths 1 to 4 there, so one `go` plays at most 8,143 whatever its order
/// of moves, and the check makes two.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie_under_the_tables()
-> TestResult {
    let _budget = crate::tests::node_budget::release_budget(8_143);
    table_move_keeps_its_place(
        TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES,
        KEPT_PREFIX_UNDER_THE_TABLES,
    )
}

fn table_move_keeps_its_place(fen: &str, kept: [&str; 2]) -> TestResult {
    const DEPTH: u8 = 4;
    let root = Position::from_fen(fen)?;
    let prefix = |result: &FinishedResult| -> Vec<String> {
        first_variation(result)
            .map(|(_, moves)| moves.into_iter().take(kept.len()).collect())
            .unwrap_or_default()
    };
    for setting in [1, 255] {
        let results = one_go(&root, DEPTH, setting)?;
        let [.., previous, last] = results.as_slice() else {
            return Err("fewer than two finished depths".into());
        };
        assert_eq!(
            prefix(previous),
            kept,
            "setting {setting}: depth 3 no longer begins with the previous variation this \
             check needs; choose the position again"
        );
        assert_eq!(prefix(last), kept, "depth 4, setting {setting}");
    }
    Ok(())
}

mod for_a_game;

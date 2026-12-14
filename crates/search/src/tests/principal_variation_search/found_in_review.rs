#![cfg(test)]
//! Staged for fisher-2a6.2 under D187, by an agent that implements no part
//! of it, for the two roots with several variations first found in the
//! review of its draft (fisher-2a6.2, comment 8365d2f9) and the four
//! inherited roots of fisher-6om1. With the transposition table in use a
//! place below the first can differ from plain minimax there, where a
//! remembered score is reused after another variation (D117). These checks
//! hold what must not differ. With a table of no entries: every place of
//! every finished depth, and variation 1 against the result at a setting of
//! 1 (D73). For each position the two new roots turn on: its two variations
//! from the root score it differently, and only through the second
//! occurrence after the root (D121).
//!
//! Every expected value comes from python-chess 1.11.2 and the staged
//! references, never from fisher: plain minimax past the horizon with
//! `PeSTO`'s evaluation and D119 (`expectations/searchmoves/reference.py`),
//! the second occurrence after the root of
//! `expectations/past-the-horizon/second-occurrence.py`, and, for tied
//! places, legal order as `rules` generates it, checked against every
//! position of `expectations/legal-move-order/moves.tsv`. fisher-2a6.2's
//! comments record the script, its revision, its output and the failures
//! on broken copies.

use std::num::NonZeroU8;

use rules::{Move, Position};

use super::TestResult;
use crate::{
    FinishedResult, MoveOrderMemory, Score, SearchProgress, TranspositionTable,
    history::History,
    minimax_variations_until_interrupted,
    move_order::KillerMoves,
    tests::{
        before_test_node,
        comparison::move_text,
        game::Game,
        node_budget::{TestBudget, measured_budget, with_node_budget},
    },
};

/// A root, how many variations a `go` there asks for, and plain minimax's
/// places at each depth from 1: root move and score, best first. Among
/// equal best, the root move of the depth before stays first; other ties
/// keep legal order (D73).
struct Places {
    fen: &'static str,
    setting: u8,
    depths: &'static [&'static [(&'static str, i32)]],
}

/// `7K/8/4k3/8/8/8/4P3/8 w - - 0 1` at depth 6, setting 2 (comment
/// 8365d2f9, case 1): with the table, h8g8 97 in place 2 on the draft.
const REVIEW_CASE_1: Places = Places {
    fen: "7K/8/4k3/8/8/8/4P3/8 w - - 0 1",
    setting: 2,
    depths: &[
        &[("h8g7", 107), ("h8h7", 95)],
        &[("h8g7", 103), ("h8h7", 91)],
        &[("h8g7", 122), ("h8g8", 106)],
        &[("h8g7", 112), ("h8g8", 95)],
        &[("h8g7", 115), ("h8g8", 107)],
        &[("h8g7", 106), ("h8g8", 101)],
    ],
};

/// `8/8/1K6/7p/7P/k7/8/8 w - - 0 1` at depth 6, setting 2 (case 2): at
/// depth 6 b6a5 and b6c5 tie at 4 and b6a5 comes first in legal order;
/// with the table, b6c5 4 in place 2 on the draft.
const REVIEW_CASE_2: Places = Places {
    fen: "8/8/1K6/7p/7P/k7/8/8 w - - 0 1",
    setting: 2,
    depths: &[
        &[("b6c5", 14), ("b6c6", 13)],
        &[("b6c5", 7), ("b6b5", 5)],
        &[("b6c5", 10), ("b6b5", 7)],
        &[("b6c5", 4), ("b6c6", 4)],
        &[("b6c5", 5), ("b6b5", 4)],
        &[("b6b5", 5), ("b6a5", 4)],
    ],
};

/// fisher-6om1's four cases, which differ with the table on the parent too.
const INHERITED: [Places; 4] = [
    // B: g2g3 -163 in place 3 with the table.
    Places {
        fen: "8/8/7k/8/3K4/2n5/6P1/8 w - - 0 1",
        setting: 3,
        depths: &[
            &[("d4c3", 116), ("d4e5", -164), ("d4c5", -165)],
            &[("d4c3", 98), ("g2g4", -146), ("g2g3", -149)],
            &[("d4c3", 111), ("g2g4", -146), ("g2g3", -149)],
            &[("d4c3", 87), ("g2g4", -163), ("d4e5", -163)],
            &[("d4c3", 90), ("g2g4", -144), ("g2g3", -152)],
        ],
    },
    // C: c4c5 -196 in place 2 with the table.
    Places {
        fen: "8/8/8/3n4/2K1k3/6P1/8/8 w - - 0 1",
        setting: 3,
        depths: &[
            &[("g3g4", -215), ("c4c5", -215), ("c4b5", -217)],
            &[("c4c5", -215), ("g3g4", -216), ("c4b5", -237)],
            &[("g3g4", -202), ("c4c5", -212), ("c4b5", -234)],
            &[("g3g4", -212), ("c4b5", -218), ("c4c5", -218)],
            &[("g3g4", -196), ("c4c5", -198), ("c4b5", -212)],
        ],
    },
    // D: h1g1 38 in place 2 at depth 5 with the table.
    Places {
        fen: "8/8/8/8/8/5k2/2P5/7K w - - 0 1",
        setting: 2,
        depths: &[
            &[("h1h2", 40), ("h1g1", 33)],
            &[("h1h2", 47), ("h1g1", 34)],
            &[("h1h2", 55), ("h1g1", 44)],
            &[("h1h2", 48), ("h1g1", 43)],
            &[("h1h2", 46), ("h1g1", 40)],
            &[("h1h2", 53), ("h1g1", 39)],
        ],
    },
    // E: e7f6 123 in place 2 with the table. At depth 6 e7f8, e7e6, e7e8
    // and e7f7 tie at 124, and a king's diagonal comes first in legal order.
    Places {
        fen: "2k5/4K3/8/8/1P6/8/8/8 w - - 0 1",
        setting: 2,
        depths: &[
            &[("e7f6", 169), ("e7f7", 162)],
            &[("e7f6", 135), ("b4b5", 131)],
            &[("b4b5", 159), ("e7f6", 150)],
            &[("b4b5", 142), ("e7f6", 142)],
            &[("e7d6", 138), ("e7f6", 137)],
            &[("e7d6", 129), ("e7f8", 124)],
        ],
    },
];

#[test]
#[ignore = "staged under D187 pending the recorded failure on a broken copy"]
fn review_case_1_places_match_plain_minimax_without_table_entries() -> TestResult {
    let _budget = places_budget();
    check_places(&REVIEW_CASE_1)
}

#[test]
#[ignore = "staged under D187 pending the recorded failure on a broken copy"]
fn review_case_2_places_match_plain_minimax_without_table_entries() -> TestResult {
    let _budget = places_budget();
    check_places(&REVIEW_CASE_2)
}

#[test]
#[ignore = "staged under D187 pending the recorded failure on a broken copy"]
fn inherited_places_match_plain_minimax_without_table_entries() -> TestResult {
    let _budget = places_budget();
    INHERITED.iter().try_for_each(check_places)
}

/// Searches every depth with a table of no entries, at the case's setting
/// and at a setting of 1, as a `go depth` does.
fn check_places(case: &Places) -> TestResult {
    let root = Position::from_fen(case.fen)?;
    let depth = u8::try_from(case.depths.len())?;
    let setting = NonZeroU8::new(case.setting).ok_or("a setting of 0")?;
    let several = Game::with_table_entries(0).deepen(&root, depth, setting, || false);
    let single = Game::with_table_entries(0).deepen(&root, depth, NonZeroU8::MIN, || false);
    assert_eq!(
        several.len(),
        case.depths.len(),
        "{}: finished depths",
        case.fen
    );
    assert_eq!(
        single.len(),
        case.depths.len(),
        "{}: finished depths at setting 1",
        case.fen
    );
    for (number, ((result, alone), expected)) in
        (1..).zip(several.iter().zip(&single).zip(case.depths))
    {
        let wanted: Vec<_> = expected
            .iter()
            .map(|&(text, centipawns)| (Some(text.to_owned()), Score::Centipawns(centipawns)))
            .collect();
        assert_eq!(places(result), wanted, "{} at depth {number}", case.fen);
        assert_eq!(
            alone.variations.as_slice(),
            result.variations.get(..1).unwrap_or_default(),
            "{} at depth {number}: variation 1 against the result at setting 1",
            case.fen
        );
    }
    Ok(())
}

fn places(result: &FinishedResult) -> Vec<(Option<String>, Score)> {
    result
        .variations
        .iter()
        .map(|(score, moves)| (moves.first().copied().map(move_text), *score))
        .collect()
}

/// Four times the most nodes any of the three tests counted on the draft
/// e8f05f83 or its parent 5aa966e4: 23,661 in all, the inherited cases at
/// both settings on the draft, and 3,439 in one depth, case 1's depth 6 at
/// setting 2 on the draft. It stops a runaway search and is not an expected
/// value.
fn places_budget() -> TestBudget {
    measured_budget(23_661, 3_439)
}

/// A position two variations from the root reach. Plain minimax scores it
/// differently after each, with every position from the root counted
/// (D121); with those positions before the root, where only D119 draws,
/// both score alike.
struct Transposition {
    root: &'static str,
    remaining: u8,
    /// Each variation, and the position's score after it, for its side to
    /// move.
    variations: [(&'static str, i32); 2],
    /// The score after either variation once its positions lie before the
    /// root.
    before_the_root: i32,
    /// After the first variation, moves from the position that reach the
    /// position at this ply of it, which occurs there once: a second
    /// occurrence after the root, not a third.
    second_occurrence: (&'static str, usize),
}

const TRANSPOSITIONS: [Transposition; 3] = [
    // Case 1, 5K2/8/4k3/8/8/8/4P3/8 w - - 4 3 at ply 4: after the first
    // variation f8g7 returns to the position after h8g7 and scores 0. After
    // the second f8g8 returns to the position after h8g8, below f8g7's 103.
    Transposition {
        root: "7K/8/4k3/8/8/8/4P3/8 w - - 0 1",
        remaining: 2,
        variations: [("h8g7 e6e5 g7f8 e5e6", 84), ("h8g8 e6f6 g8f8 f6e6", 103)],
        before_the_root: 103,
        second_occurrence: ("f8g7", 1),
    },
    // Case 2, 8/8/8/1K5p/7P/2k5/8/8 w - - 4 3 at ply 4.
    Transposition {
        root: "8/8/1K6/7p/7P/k7/8/8 w - - 0 1",
        remaining: 2,
        variations: [("b6c5 a3b3 c5b5 b3c3", 0), ("b6a5 a3b3 a5b5 b3c3", 7)],
        before_the_root: 7,
        second_occurrence: ("b5c5 c3b3", 2),
    },
    // Case 2, 8/8/8/2K4p/7P/2k5/8/8 b - - 5 3 at ply 5.
    Transposition {
        root: "8/8/1K6/7p/7P/k7/8/8 w - - 0 1",
        remaining: 1,
        variations: [
            ("b6c5 a3b3 c5d5 b3c3 d5c5", 0),
            ("b6a5 a3b3 a5b5 b3c3 b5c5", -7),
        ],
        before_the_root: -7,
        second_occurrence: ("c3b3", 2),
    },
];

#[test]
#[ignore = "staged under D187 pending the recorded failure on a broken copy"]
fn review_positions_score_by_the_positions_after_the_root() -> TestResult {
    TRANSPOSITIONS.iter().try_for_each(check_transposition)
}

fn check_transposition(case: &Transposition) -> TestResult {
    let root = Position::from_fen(case.root)?;
    let mut reached = Vec::new();
    for &(moves, after_the_root) in &case.variations {
        let game = played(&root, moves)?;
        let (position, earlier) = game.split_last().ok_or("an empty variation")?;
        let label = format!("{} after {moves}", case.root);
        assert_eq!(
            search_below_the_root(earlier, position, case.remaining)?,
            after_the_root,
            "{label}, below the root"
        );
        assert_eq!(
            search_as_the_root(earlier, position, case.remaining)?,
            Score::Centipawns(case.before_the_root),
            "{label}, with its positions before the root"
        );
        reached.push(game);
    }
    let [first, second] = reached.as_slice() else {
        return Err("two variations".into());
    };
    let (moves, ply) = case.second_occurrence;
    let position = first.last().ok_or("an empty variation")?;
    assert_eq!(
        position.to_fen(),
        second.last().ok_or("an empty variation")?.to_fen(),
        "{}: both variations reach one position",
        case.root
    );
    let repeated = first.get(ply).ok_or("no position at that ply")?;
    let again = played(position, moves)?;
    assert_eq!(
        again.last().map(Position::position_hash),
        Some(repeated.position_hash()),
        "{}: {moves} reaches the position at ply {ply} again",
        case.root
    );
    let occurrences = first
        .iter()
        .filter(|earlier| earlier.position_hash() == repeated.position_hash())
        .count();
    assert_eq!(occurrences, 1, "{}: occurrences before {moves}", case.root);
    Ok(())
}

/// The root and the position after each move of `moves`.
fn played(root: &Position, moves: &str) -> Result<Vec<Position>, String> {
    let mut game = vec![*root];
    for text in moves.split_whitespace() {
        let position = game.last().copied().unwrap_or(*root);
        let movement = legal_move(&position, text)?;
        game.push(crate::play_legal_move(&position, movement));
    }
    Ok(game)
}

fn legal_move(position: &Position, text: &str) -> Result<Move, String> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{text} is not legal in {}", position.to_fen()))
}

/// The search of `position` entered below a root at the ply after
/// `earlier`, which starts with that root, with the full window and a table
/// of no entries: every earlier position lies after the root.
fn search_below_the_root(
    earlier: &[Position],
    position: &Position,
    remaining: u8,
) -> Result<i32, Box<dyn std::error::Error>> {
    let ply = u8::try_from(earlier.len())?;
    let mut killers = vec![KillerMoves::default(); usize::from(ply + remaining)];
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(0);
    let mut progress =
        SearchProgress::new(earlier, position, &mut killers, &mut history, &mut table);
    let mut variations: Vec<Vec<Move>> = (0..remaining).map(|_| Vec::new()).collect();
    crate::search(
        position,
        ply,
        (-i32::MAX, i32::MAX),
        &mut progress,
        &mut variations,
        &[],
        &mut before_test_node(|| false),
    )
    .map_err(|error| format!("{error:?}").into())
}

/// The root search of `position` with `earlier` as the earlier positions
/// and a table of no entries.
fn search_as_the_root(
    earlier: &[Position],
    position: &Position,
    remaining: u8,
) -> Result<Score, String> {
    minimax_variations_until_interrupted(
        position,
        earlier,
        remaining,
        NonZeroU8::MIN,
        &mut MoveOrderMemory::default(),
        &mut TranspositionTable::with_entries(0),
        with_node_budget(|| false),
    )
    .map(|result| result.score)
    .ok_or_else(|| "the depth did not finish".to_owned())
}

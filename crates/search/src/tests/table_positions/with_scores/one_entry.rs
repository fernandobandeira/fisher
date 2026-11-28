#![cfg(test)]
//! Staged by fisher-cba.2 (D97): every way of storing one entry and reading
//! it back, over a small grid, through the probe seam `stored_then_asked`.
//! `with_scores.rs` declares this module, so fisher-cba.7 activates it with
//! `mod with_scores;`.
//!
//! The seam takes the score a search returned and the window it was given,
//! not the kind of bound, so the step that classifies a score against its
//! window is checked here with the step that stores it and the probe that
//! reads it. Every answer is checked against `proven`, a model of D93
//! written here, not taken from the search.

use super::{
    super::with_table::{FULL_WINDOW, at_ply},
    stored_then_asked,
};
use crate::{CHECKMATE, Score};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Scores of the position the grid stores: centipawns of both signs and
/// none, the side to move mating in one and three plies, and mated in two
/// plies and at once (a terminal position).
const SCORES: [Score; 7] = [
    Score::Centipawns(-250),
    Score::Centipawns(0),
    Score::Centipawns(300),
    Score::Mate {
        plies: 1,
        winning: true,
    },
    Score::Mate {
        plies: 3,
        winning: true,
    },
    Score::Mate {
        plies: 0,
        winning: false,
    },
    Score::Mate {
        plies: 2,
        winning: false,
    },
];

/// The plies below the root at which the grid stores and asks.
const PLIES: [u8; 3] = [1, 2, 5];
/// The remaining depths at which the grid stores.
const STORED_REMAINING: [u8; 2] = [1, 3];
/// The remaining depths at which the grid asks.
const ASKED_REMAINING: [u8; 3] = [1, 2, 3];

/// The windows around `score`: each pair of edges, alpha below beta, drawn
/// from the full window's edges and `score` itself, 1 and 100 centipawns
/// from it on each side. So `score` lies below the window, at alpha, strictly
/// inside, at beta and above it, in windows one centipawn wide and wider.
fn windows_around(score: i32) -> Vec<(i32, i32)> {
    let (low, high) = FULL_WINDOW;
    let edges = [
        low,
        score - 100,
        score - 1,
        score,
        score + 1,
        score + 100,
        high,
    ];
    let mut windows = Vec::new();
    for (index, &alpha) in edges.iter().enumerate() {
        for &beta in edges.iter().skip(index + 1) {
            windows.push((alpha, beta));
        }
    }
    windows
}

/// The model of D93. A search that returned `returned` with the window
/// `(alpha, beta)` proves of its position's score: at or above beta, that it
/// is at least `returned`; at or below alpha, that it is at most `returned`;
/// strictly inside, that it is `returned`. A mate distance counts from the
/// position, so a mate stored `stored_ply` plies below the root is moved to
/// `ply`. The least and the greatest the score can be, as the search holds
/// it at `ply`.
fn proven((returned, (alpha, beta)): (i32, (i32, i32)), stored_ply: u8, ply: u8) -> (i32, i32) {
    let plies_closer = i32::from(stored_ply) - i32::from(ply);
    let restored = match CHECKMATE - returned.abs() {
        0..1_000 if returned > 0 => returned + plies_closer,
        0..1_000 => returned - plies_closer,
        _ => returned,
    };
    let least = if returned > alpha {
        restored
    } else {
        -i32::MAX
    };
    let greatest = if returned < beta { restored } else { i32::MAX };
    (least, greatest)
}

/// What the probe may answer with `window` in hand (D93): nothing at another
/// remaining depth; at the same one, a score at or above beta that the
/// stored result proves the score reaches, or one at or below alpha that it
/// proves the score does not pass. Never a score strictly inside the window,
/// which only the search may report with its variation.
fn may_answer(answer: i32, (least, greatest): (i32, i32), (alpha, beta): (i32, i32)) -> bool {
    (beta..=least).contains(&answer) || (greatest..=alpha).contains(&answer)
}

/// What a search hands the table in the grid: the score it returned, as the
/// search holds it at its ply, and the window it was given; and the ply and
/// remaining depth of the position it searched.
type Store = ((i32, (i32, i32)), (u8, u8));

/// Every way the grid stores one entry, with the position's score: each
/// score of `SCORES`, at each ply of `PLIES` and remaining depth of
/// `STORED_REMAINING`, returned by a search given each window around it.
fn stores() -> Vec<(Score, Store)> {
    let mut stores = Vec::new();
    for (score, ply) in SCORES
        .into_iter()
        .flat_map(|score| PLIES.map(|ply| (score, ply)))
    {
        let returned = at_ply(score, ply);
        for (given, remaining) in windows_around(returned)
            .into_iter()
            .flat_map(|given| STORED_REMAINING.map(|remaining| (given, remaining)))
        {
            stores.push((score, ((returned, given), (ply, remaining))));
        }
    }
    stores
}

/// Every way the grid asks for an entry of a position whose score is
/// `score`: at each ply of `PLIES` and remaining depth of `ASKED_REMAINING`,
/// with each window around the score restored for that ply.
fn asks(score: Score) -> Vec<((u8, u8), (i32, i32))> {
    PLIES
        .into_iter()
        .flat_map(|ply| ASKED_REMAINING.map(|remaining| (ply, remaining)))
        .flat_map(|(ply, remaining)| {
            windows_around(at_ply(score, ply))
                .into_iter()
                .map(move |window| ((ply, remaining), window))
        })
        .collect()
}

/// The answer of the probe seam to `asked` after `stored`, if `may_answer`
/// does not allow it, described.
fn wrong_answer(
    (returned, (stored_ply, stored_remaining)): Store,
    ((ply, remaining), window): ((u8, u8), (i32, i32)),
) -> Option<String> {
    let answer = stored_then_asked(
        returned,
        (stored_ply, stored_remaining),
        (ply, remaining),
        window,
    )?;
    let proof = proven(returned, stored_ply, ply);
    if remaining == stored_remaining && may_answer(answer, proof, window) {
        return None;
    }
    let (score, given) = returned;
    Some(format!(
        "{score} returned with {given:?} at ply {stored_ply}, remaining depth \
         {stored_remaining}; asked at ply {ply}, remaining depth {remaining}, with \
         {window:?}: answered {answer}, where the result proves {proof:?}"
    ))
}

/// Every way of storing one entry in `stores`, asked every way in `asks`:
/// 7 × 3 × 21 × 2 = 882 entries, each asked 3 × 3 × 21 = 189 ways, 166,698
/// questions in all. Each answer is `None` or one `may_answer` allows.
///
/// fisher-cba.7: the copies of clauses 2 to 5 in the list at the top of
/// `with_scores.rs`; one that uses another remaining depth; and the copy
/// that stores every result from a window wider than one centipawn as a
/// score.
#[test]
fn one_entry_says_only_what_its_search_proved() -> TestResult {
    let mut wrong = Vec::new();
    for (score, store) in stores() {
        wrong.extend(
            asks(score)
                .into_iter()
                .filter_map(|ask| wrong_answer(store, ask)),
        );
    }
    match wrong.first() {
        None => Ok(()),
        Some(first) => Err(format!("{} wrong answers; the first: {first}", wrong.len()).into()),
    }
}

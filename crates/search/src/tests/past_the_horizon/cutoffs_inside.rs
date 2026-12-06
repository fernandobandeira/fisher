#![cfg(test)]
//! The reference with cutoffs inside the depth (fisher-esh.7, fisher-r6y
//! D153), `Horizon::LookPastWithCutoffsInside`, pinned to the two slower
//! forms wherever they finish. It judges the deep comparisons of `moved.rs`.
//!
//! - Against the form with no cutoffs (`Horizon::LookPast`): every case of
//!   the small corpus of `staged.rs`, given after its earlier positions and
//!   with its draws, and every line of
//!   `expectations/past-the-horizon/root-scores.tsv` (in `witness.rs`).
//! - Against the form with cutoffs past the horizon only
//!   (`Horizon::LookPastWithCutoffs`, D152): the same small corpus, and every
//!   case of the comparison corpus of `comparison.rs` where that form
//!   finishes within a few minutes in release, which is all of it but perft
//!   position 2 at depth 3 (1052 s; `expectations/past-the-horizon/README.md`
//!   holds the timings).
//!
//! Every pin applies the draws of the search on main, D119 and the second
//! occurrence after the root (D121), which the deep comparisons judge with;
//! the small corpus holds the fortress of `draws::second_occurrence` at
//! depths 5 and 6, where D121 changes the score.
//!
//! At each case the root's score and every root move's score are the slower
//! form's, the root moves come in the same legal order, and there is one
//! variation per root move, which starts with it and replays past the horizon
//! to its score. Against the form with no
//! cutoffs, which plays every move, the node count is also at most its count.
//!
//! Each pin is shown failing on two broken copies (`CutoffBreakage`): a root
//! move searched with a bound, and a cutoff past the horizon that drops
//! standing pat.
//!
//! The small corpus takes seconds in release and runs once in `scripts/check`;
//! the comparison corpus takes minutes and runs in the weekly published
//! suite. By default a smaller corpus keeps each claim, and the committed
//! Syzygy tables pin the third form's probes inside the depth (D128) to the
//! form with no cutoffs on the roots of `witness.rs`.

use std::error::Error;

use rules::Position;
use shakmaty::Chess;

use super::{Draws, reference, staged::small_corpus};
use crate::tests::plain_minimax::PastTheHorizon;
use crate::tests::{
    comparison::{move_text, score_value, visit_comparison_corpus},
    draws::uci_score,
    perft::records,
    plain_minimax::{CutoffBreakage, Horizon, Rules, chess_position, past_the_horizon_answer},
    principal_variation,
    table_rules::COMMITTED,
};

type TestResult = Result<(), Box<dyn Error>>;

/// The third form, or a broken copy of it, against `slower` at one root
/// given after `earlier` under `draws`: the root's score, every root move in
/// legal order with its score, each variation's replay past the horizon, and,
/// against the form with no cutoffs, the node bound. The first difference, or
/// `Ok`.
pub(super) fn pin(
    slower: Horizon,
    third: Horizon,
    draws: Draws,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<(), String> {
    let case = format!(
        "{} after {} earlier positions at depth {depth}",
        position.to_fen(),
        earlier.len()
    );
    let fast = reference(draws, third, earlier, position, depth);
    let slow = reference(draws, slower, earlier, position, depth);
    pin_answers(&case, slower, &fast, &slow, draws, earlier, position, depth)
}

/// `pin` on the two answers for the case `case`.
#[expect(
    clippy::too_many_arguments,
    reason = "the case, both answers and the root with its history, as `pin` holds them"
)]
fn pin_answers(
    case: &str,
    slower: Horizon,
    fast: &PastTheHorizon,
    slow: &PastTheHorizon,
    draws: Draws,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Result<(), String> {
    if fast.minimax.root_moves.len() != slow.minimax.root_moves.len() {
        return Err(format!(
            "{case}: {} root moves, {slower:?} has {}",
            fast.minimax.root_moves.len(),
            slow.minimax.root_moves.len()
        ));
    }
    for (&(movement, score), &(expected_move, expected)) in
        fast.minimax.root_moves.iter().zip(&slow.minimax.root_moves)
    {
        if movement != expected_move {
            return Err(format!(
                "{case}: root move {} where {slower:?} has {}",
                move_text(movement),
                move_text(expected_move)
            ));
        }
        if score != expected {
            return Err(format!(
                "{case}: {} scores {}, {slower:?} {}",
                move_text(movement),
                uci_score(score),
                uci_score(expected)
            ));
        }
    }
    if fast.minimax.score != slow.minimax.score {
        return Err(format!(
            "{case}: the root scores {}, {slower:?} {}",
            uci_score(fast.minimax.score),
            uci_score(slow.minimax.score)
        ));
    }
    if slower == Horizon::LookPast && fast.minimax.nodes > slow.minimax.nodes {
        return Err(format!(
            "{case}: {} nodes, more than the {} of {slower:?}",
            fast.minimax.nodes, slow.minimax.nodes
        ));
    }
    if fast.variations.len() != fast.minimax.root_moves.len() {
        return Err(format!(
            "{case}: {} variations for {} root moves",
            fast.variations.len(),
            fast.minimax.root_moves.len()
        ));
    }
    let root = earlier.len();
    let game: Vec<Chess> = earlier.iter().map(chess_position).collect();
    for (&(movement, score), variation) in fast.minimax.root_moves.iter().zip(&fast.variations) {
        if variation.first() != Some(&movement) {
            return Err(format!(
                "{case}: the variation of {} starts with {}",
                move_text(movement),
                variation
                    .first()
                    .copied()
                    .map_or_else(|| "nothing".to_owned(), move_text)
            ));
        }
        principal_variation::verify_past_the_horizon_drawn_by(
            |game: &[Chess]| draws.drawn(game, root),
            |_, _| None,
            &game,
            &chess_position(position),
            depth,
            score_value(score),
            variation.iter().copied().map(move_text),
        )
        .map_err(|error| format!("{case}: {error}"))?;
    }
    Ok(())
}

/// `third` against `slower` on the small corpus: the first difference, or
/// `None`.
fn first_difference_on_the_small_corpus(
    slower: Horizon,
    third: Horizon,
) -> Result<Option<String>, Box<dyn Error>> {
    for case in small_corpus()? {
        if let Err(error) = pin(
            slower,
            third,
            case.draws,
            &case.earlier,
            &case.position,
            case.depth,
        ) {
            return Ok(Some(error));
        }
    }
    Ok(None)
}

/// Perft position 2 of `expectations/perft.epd`.
fn perft_position_two() -> Result<Position, Box<dyn Error>> {
    let records = records()?;
    let record = records.get(1).ok_or("perft.epd has no second position")?;
    Ok(Position::from_fen(record.fen)?)
}

/// `third` against the form with cutoffs past the horizon on the comparison
/// corpus, without perft position 2 at depth 3: the first difference, or
/// `None`.
fn first_difference_on_the_corpus(third: Horizon) -> Result<Option<String>, Box<dyn Error>> {
    let too_slow = (perft_position_two()?, 3);
    let mut first = None;
    visit_comparison_corpus(|position, depth| {
        if first.is_some() || (*position, depth) == too_slow {
            return Ok(());
        }
        first = pin(
            Horizon::LookPastWithCutoffs,
            third,
            Draws::SecondOccurrence,
            &[],
            position,
            depth,
        )
        .err();
        Ok(())
    })?;
    Ok(first)
}

#[test]
fn with_cutoffs_inside_the_reference_scores_small_roots_the_same() -> TestResult {
    // The roots of root-scores.tsv to depth 1, the examples to depth 2, and
    // the starting position to depth 2.
    let mut roots = super::witness::staged_roots_to(1)?;
    for fen in crate::tests::comparison::EXAMPLES {
        roots.push((Position::from_fen(fen)?, 2));
    }
    roots.push((Position::starting(), 2));
    for (position, depth) in roots {
        for slower in [Horizon::LookPast, Horizon::LookPastWithCutoffs] {
            pin(
                slower,
                Horizon::LookPastWithCutoffsInside,
                Draws::SecondOccurrence,
                &[],
                &position,
                depth,
            )?;
        }
    }
    Ok(())
}

/// With the committed tables of D128, probed inside the depth only, the
/// third form gives every root move the score of the form with no cutoffs, on
/// the roots whose root moves enter the tables.
#[test]
fn with_cutoffs_inside_and_the_tables_every_root_move_scores_the_same() -> TestResult {
    for fen in super::witness::TABLE_ROOTS {
        let position = Position::from_fen(fen)?;
        for depth in 1..=3 {
            let answer = |horizon| {
                past_the_horizon_answer(
                    Rules::TablesSecondOccurrenceAfter(COMMITTED, 0),
                    horizon,
                    &[],
                    &position,
                    depth,
                )
            };
            let fast = answer(Horizon::LookPastWithCutoffsInside);
            let slow = answer(Horizon::LookPast);
            assert!(
                fast.minimax.root_moves == slow.minimax.root_moves,
                "{fen} at depth {depth}"
            );
            assert!(
                fast.minimax.score == slow.minimax.score,
                "{fen} at depth {depth}"
            );
        }
    }
    Ok(())
}

/// The review of pull request #228: each variation must start with its own
/// root move and none may be missing. Two variations swapped between tied
/// root moves replay to the same scores, and a dropped last variation leaves
/// nothing to replay, so without those checks both passed.
#[test]
fn swapped_or_missing_variations_fail_the_pin() -> TestResult {
    // A free capture: at depth 1 the king moves tie at cp 0 behind the
    // capture.
    let position = Position::from_fen("7k/q7/8/8/8/8/8/R6K w - - 0 1")?;
    let slow = reference(Draws::ByRule, Horizon::LookPast, &[], &position, 1);
    let fast = reference(
        Draws::ByRule,
        Horizon::LookPastWithCutoffsInside,
        &[],
        &position,
        1,
    );
    let check = |fast: &PastTheHorizon| {
        pin_answers(
            "case",
            Horizon::LookPast,
            fast,
            &slow,
            Draws::ByRule,
            &[],
            &position,
            1,
        )
    };
    assert_eq!(check(&fast), Ok(()));
    let scores: Vec<_> = fast
        .minimax
        .root_moves
        .iter()
        .map(|&(_, score)| score)
        .collect();
    let tied = (1..scores.len())
        .find(|&index| scores.get(index) == scores.get(index - 1))
        .ok_or("no two tied root moves in a row")?;
    let mut swapped = fast.clone();
    swapped.variations.swap(tied - 1, tied);
    let error = check(&swapped).err().ok_or("swapped variations passed")?;
    assert!(error.contains("starts with"), "{error}");
    let mut missing = fast;
    missing.variations.pop();
    assert_eq!(
        check(&missing),
        Err(format!(
            "case: {} variations for {} root moves",
            missing.variations.len(),
            missing.minimax.root_moves.len()
        ))
    );
    Ok(())
}

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn with_cutoffs_inside_the_reference_scores_the_small_corpus_the_same() -> TestResult {
    for slower in [Horizon::LookPast, Horizon::LookPastWithCutoffs] {
        assert_eq!(
            first_difference_on_the_small_corpus(slower, Horizon::LookPastWithCutoffsInside)?,
            None,
            "{slower:?}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "run in release mode by the weekly published suite (D153): minutes"]
fn with_cutoffs_inside_the_reference_scores_the_corpus_as_with_cutoffs_past_the_horizon()
-> TestResult {
    assert_eq!(
        first_difference_on_the_corpus(Horizon::LookPastWithCutoffsInside)?,
        None
    );
    Ok(())
}

#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn every_broken_cutoff_fails_against_each_slower_form() -> TestResult {
    broken_cutoffs_against_each_slower_form(&BROKEN)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3), with
/// `BROKEN_UNDER_THE_TABLES`; in release, as the check above runs.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn every_broken_cutoff_fails_against_each_slower_form_under_the_tables() -> TestResult {
    broken_cutoffs_against_each_slower_form(&BROKEN_UNDER_THE_TABLES)
}

fn broken_cutoffs_against_each_slower_form(expected: &[&str; 4]) -> TestResult {
    let mut failures = Vec::new();
    for breakage in CutoffBreakage::ALL {
        let broken = Horizon::BrokenCutoffs(breakage);
        failures.push(first_difference_on_the_small_corpus(
            Horizon::LookPast,
            broken,
        )?);
        failures.push(first_difference_on_the_corpus(broken)?);
    }
    let failures: Vec<_> = failures.iter().map(Option::as_deref).collect();
    assert_eq!(failures, expected.map(Some));
    Ok(())
}

/// For each broken copy of `CutoffBreakage::ALL`, the first case it fails
/// against the form with no cutoffs on the small corpus, then against the
/// form with cutoffs past the horizon on the comparison corpus.
const BROKEN: [&str; 4] = [
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 after 0 earlier positions at depth 1: \
     g2g3 scores cp 0, LookPast cp -100",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1 after 0 earlier \
     positions at depth 1: e1d1 scores cp -200, LookPastWithCutoffs cp -300",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: b1c3 scores cp -200, LookPast cp 0",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: b1c3 scores cp -200, LookPastWithCutoffs cp 0",
];

/// `BROKEN` under `PeSTO`'s tables (fisher-b2e.3), from
/// expectations/piece-square-tables/broken-small-corpus.py, which builds this
/// form, its two broken copies and `pin` in Python and prints `BROKEN` as
/// committed when run by the material count. Both copies now first fail at
/// the starting position at depth 2, against either slower form.
const BROKEN_UNDER_THE_TABLES: [&str; 4] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: g1h3 scores cp -6, LookPast cp -33",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: g1h3 scores cp -6, LookPastWithCutoffs cp -33",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: d2d3 scores cp -278, LookPast cp -23",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 after 0 earlier positions at \
     depth 2: d2d3 scores cp -278, LookPastWithCutoffs cp -23",
];

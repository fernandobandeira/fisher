#![cfg(test)]
//! Prints the reference for one root, for `verification/expectations/past-the-horizon/sessions.py
//! --rust` (fisher-esh.3): the sessions whose positions have too many pieces
//! for python-chess's reference without cutoffs take their values from here.
//! It checks nothing, and runs only when asked.

use std::{
    cmp::Reverse,
    env,
    error::Error,
    io::{self, Write},
};

use super::{Draws, reference};
use crate::tests::{
    comparison::{move_text, score_value},
    draws::{game_after, uci_score},
    plain_minimax::Horizon,
};

/// `PRINT_FEN`, `PRINT_MOVES` (the moves after it, or `-`) and `PRINT_DEPTHS`
/// (depths separated by spaces) name the root and the depths. With
/// `PRINT_MATERIAL` set the reference stops at the horizon and uses the evaluation, with
/// `PRINT_WITHOUT_CUTOFFS` the reference plays every move past it, and with
/// `PRINT_CUTOFFS_INSIDE` it has cutoffs inside the depth too (D153);
/// otherwise it has cutoffs past the horizon only (D152). It scores the
/// draws of the search on main, D119 and the second occurrence after the root
/// (D121); with `PRINT_BY_RULE_ONLY` set, D119 alone, as python-chess's
/// reference does. For each depth it prints the
/// score, the node count and the deepest ply, then every root move best
/// first, ties in legal order, with its score and variation, each line
/// starting with PRINT.
#[test]
#[ignore = "prints the reference for sessions.py; it checks nothing"]
fn the_reference_for_a_root() -> Result<(), Box<dyn Error>> {
    let fen = env::var("PRINT_FEN")?;
    let moves = env::var("PRINT_MOVES").unwrap_or_else(|_| "-".to_owned());
    let horizon = if env::var_os("PRINT_MATERIAL").is_some() {
        Horizon::Evaluation
    } else if env::var_os("PRINT_WITHOUT_CUTOFFS").is_some() {
        Horizon::LookPast
    } else if env::var_os("PRINT_CUTOFFS_INSIDE").is_some() {
        Horizon::LookPastWithCutoffsInside
    } else {
        Horizon::LookPastWithCutoffs
    };
    // Keep the original PRINT_MATERIAL output even though the variant was renamed.
    let horizon_name = if horizon == Horizon::Evaluation {
        "Material".to_owned()
    } else {
        format!("{horizon:?}")
    };
    let draws = if env::var_os("PRINT_BY_RULE_ONLY").is_some() {
        Draws::ByRule
    } else {
        Draws::SecondOccurrence
    };
    let (earlier, position) = game_after(&fen, &moves)?;
    let mut out = io::stdout().lock();
    for depth in env::var("PRINT_DEPTHS")?.split(' ') {
        let depth = depth.parse()?;
        let answer = reference(draws, horizon, &earlier, &position, depth);
        writeln!(
            out,
            "PRINT depth {depth} {horizon_name} score {} nodes {} seldepth {}",
            uci_score(answer.minimax.score),
            answer.minimax.nodes,
            answer.selective_depth
        )?;
        let mut rows: Vec<_> = answer
            .minimax
            .root_moves
            .iter()
            .zip(&answer.variations)
            .collect();
        rows.sort_by_key(|((_, score), _)| Reverse(score_value(*score)));
        for ((movement, score), variation) in rows {
            let variation: Vec<_> = variation.iter().copied().map(move_text).collect();
            writeln!(
                out,
                "PRINT   {} {} pv {}",
                move_text(*movement),
                uci_score(*score),
                variation.join(" ")
            )?;
        }
    }
    Ok(())
}

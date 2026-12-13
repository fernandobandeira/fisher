#![cfg(test)]
//! D190 on the fresh corpus: the variations of unpruned plain minimax,
//! and the plays and attempts observed by the shared test record.

mod attempts;
mod cases;
mod traces;

use std::{collections::BTreeMap, num::NonZeroU8};

use rules::Position;
use shakmaty::{CastlingMode, Chess, Position as _, Role, uci::UciMove};

use super::{
    Draws, FinishedResult, Search, chess_position,
    observer::{self, Record},
};
use crate::tests::draw_rules::{fifty_move_rule, insufficient_material, third_occurrence};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Below {
    Moves,
    OnlyQuietMoves,
    Checkmate,
    Stalemate,
    ThirdOccurrence,
    HalfmoveClock,
    InsufficientMaterial,
    SecondOccurrence,
}

impl Below {
    const fn drawn(self) -> bool {
        matches!(
            self,
            Self::ThirdOccurrence
                | Self::HalfmoveClock
                | Self::InsufficientMaterial
                | Self::SecondOccurrence
        )
    }
}

pub(super) type Variations = BTreeMap<String, Below>;

#[derive(Clone, Copy)]
pub(super) struct Game<'a> {
    pub(super) draws: Draws,
    pub(super) earlier: &'a [Position],
    pub(super) root: &'a Position,
}

/// The move walk of unpruned plain minimax, with shakmaty's legal moves
/// and the reference's draw rules. The key is the whole variation in UCI
/// notation, including promotions. A draw is included and has no children.
pub(super) fn variations(
    draws: Draws,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Variations {
    let mut game: Vec<_> = earlier.iter().map(chess_position).collect();
    game.push(chess_position(position));
    let mut found = Variations::new();
    if depth > 0 {
        walk(draws, earlier.len(), &mut game, depth, "", &mut found);
    }
    found
}

fn walk(
    draws: Draws,
    root: usize,
    game: &mut Vec<Chess>,
    remaining: u8,
    prefix: &str,
    found: &mut Variations,
) -> Below {
    let position = game
        .last()
        .cloned()
        .unwrap_or_else(|| unreachable!("the game holds the root"));
    if game.len() > root + 1 && draws.drawn(game, root) {
        return if third_occurrence(game) {
            Below::ThirdOccurrence
        } else if fifty_move_rule(&position) {
            Below::HalfmoveClock
        } else if insufficient_material(&position) {
            Below::InsufficientMaterial
        } else {
            Below::SecondOccurrence
        };
    }
    let legal = position.legal_moves();
    if legal.is_empty() {
        return if position.is_check() {
            Below::Checkmate
        } else {
            Below::Stalemate
        };
    }
    let in_depth_or_check = remaining > 0 || position.is_check();
    let mut below = Below::OnlyQuietMoves;
    for movement in legal.into_iter().filter(|movement| {
        in_depth_or_check || movement.is_capture() || movement.promotion() == Some(Role::Queen)
    }) {
        below = Below::Moves;
        let text = UciMove::from_move(movement, CastlingMode::Standard);
        let variation = if prefix.is_empty() {
            text.to_string()
        } else {
            format!("{prefix} {text}")
        };
        let mut after = position.clone();
        after.play_unchecked(movement);
        game.push(after);
        let stop = walk(
            draws,
            root,
            game,
            remaining.saturating_sub(1),
            &variation,
            found,
        );
        game.pop();
        found.insert(variation, stop);
    }
    below
}

pub(super) fn observe(
    search: &Search,
    game: Game<'_>,
    depth: u8,
    requested: NonZeroU8,
    variations: &Variations,
) -> Result<Option<FinishedResult>, String> {
    let (finished, record) = observer::observe(game.root, || {
        search(game.earlier, game.root, depth, requested)
    });
    if let Some(result) = &finished {
        check(&record, result.nodes, game, depth, requested, variations)?;
        if record.refusals != 0 {
            return Err("a refused move supplied a finished depth".to_owned());
        }
    }
    Ok(finished)
}

fn check(
    record: &Record,
    nodes: u64,
    game: Game<'_>,
    depth: u8,
    requested: NonZeroU8,
    variations: &Variations,
) -> Result<(), String> {
    observer::check_charges(
        record,
        nodes,
        u64::try_from(record.asks).unwrap_or(u64::MAX),
    )?;
    attempts::check(
        record,
        game,
        depth,
        requested,
        variations,
        attempts::SEARCH_RULE,
    )
}

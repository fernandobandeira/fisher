#![cfg(test)]
//! D190 on the fresh corpus: the variations of unpruned plain minimax,
//! and the plays and attempts observed by the shared test record.

mod attempts;
mod cases;
mod excluded;
mod traces;

use std::{collections::BTreeMap, num::NonZeroU8};

use rules::Position;
use shakmaty::{CastlingMode, Chess, Position as _, uci::UciMove};

use super::{
    Draws, FinishedResult, Search, chess_position,
    observer::{self, Record},
};
use crate::tests::{
    draw_rules::{fifty_move_rule, insufficient_material, third_occurrence},
    horizon_eligibility::eligible_outside_check,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Below {
    Moves,
    OnlyQuietMoves,
    EveryCaptureLoses,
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
    let mut below = quiet_stop(in_depth_or_check, &legal);
    for movement in legal
        .into_iter()
        .filter(|movement| in_depth_or_check || eligible_outside_check(&position, *movement))
    {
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

fn quiet_stop(in_depth_or_check: bool, legal: &[shakmaty::Move]) -> Below {
    if !in_depth_or_check && legal.iter().any(|movement| movement.is_capture()) {
        Below::EveryCaptureLoses
    } else {
        Below::OnlyQuietMoves
    }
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

#[test]
fn a_forbidden_capture_with_an_allowed_ask_and_charge_is_still_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::tests::comparison::move_text;
    // The staged eligible-quiescence-search observation has a legal queen
    // promotion after the losing f1b5. Replace that one recorded play.
    let root = Position::from_fen("5b2/2P5/8/1p6/b7/1B6/n7/4KQ1k b - - 0 1")?;
    let game = Game {
        draws: Draws::SecondOccurrence,
        earlier: &[],
        root: &root,
    };
    let requested = NonZeroU8::MIN;
    let all = variations(game.draws, game.earlier, &root, 1);
    let (finished, mut record) =
        observer::observe(&root, || super::exported(&[], &root, 1, requested));
    let nodes = finished.ok_or("search interrupted")?.nodes;
    check(&record, nodes, game, 1, requested, &all)?;
    let index = (0..record.plays.len())
        .find(|&index| {
            record
                .variation(index)
                .is_some_and(|path| path.into_iter().map(move_text).eq(["h1h2", "c7c8q"]))
        })
        .ok_or("retained promotion was never played")?;
    let (_, position) = crate::tests::draws::game_after(&root.to_fen(), "h1h2")?;
    let negative = position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == "f1b5")
        .ok_or("missing legal f1b5")?;
    let play = record
        .plays
        .get_mut(index)
        .ok_or("missing recorded promotion")?;
    play.movement = negative;
    play.hash = crate::play_legal_move(&position, negative).position_hash();
    observer::check_charges(&record, nodes, nodes)?;
    assert_eq!(
        check(&record, nodes, game, 1, requested, &all),
        Err(format!("play {index}: h1h2 f1b5 outside plain minimax"))
    );
    Ok(())
}

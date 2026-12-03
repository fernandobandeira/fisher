#![cfg(test)]
//! Staged by fisher-cba.2 (D97): sequences of searches drawn from a fixed
//! seed, each on one table that is never emptied. `with_scores.rs` declares
//! this module, so fisher-cba.7 activates it with `mod with_scores;`.
//!
//! The named fills of `with_scores.rs` each search once from an empty table
//! and then ask. Here later searches meet what earlier ones stored, at other
//! plies, remaining depths and windows, and replace it, in tables of 1, 4
//! and `ROOMY` entries, with searches interrupted along the way. After every
//! search that finishes, its result is compared with plain minimax as
//! `check_on_its_side` and the existing root checks compare it.
//!
//! Every expected value comes from plain minimax with the draws by rule
//! and no earlier positions (`plain_minimax_after`, fisher-r6y D119 and
//! D120), from D38 or from D48 and D73. A variation may end at a draw by
//! rule, with a score of 0 there (`check_variation`). The sequences draw every choice from `SEED`. The one value taken
//! from a search is a bound it returned, which `next_in_visit` may put at
//! the edge of the next window, so a table gets the same searches on every
//! run, and a failure names the seed, the table size and the visit or `go`
//! that replay it.
//!
//! Seams: `memory`, `search_node` and `at_ply` of `with_table.rs`,
//! `search_depth`, and `next_go` here.
//!
//! Each sequence has a successor for fisher-esh.5 (fisher-qd7), judged by
//! the reference past the horizon (`Reference`), with the same seed and the
//! positions that reference names; there a variation is checked by
//! `Reference::check_each_prefix`, which knows the draws by rule too.

use std::{cmp::Reverse, collections::HashMap, num::NonZeroU8};

use rules::{Move, Position};
use shakmaty::{Chess, Position as _, uci::UciMove};

use super::super::{
    super::{
        comparison::{move_text, score_value},
        draw_rules::drawn_by_rule,
        plain_minimax::{PlainMinimax, chess_position, plain_minimax_after},
    },
    BOUND_AT_ALPHA, LOSING_CAPTURE, LOSING_CAPTURE_AFTER, LOSING_CAPTURE_COLORS_SWAPPED,
    LOSING_CAPTURE_COLORS_SWAPPED_AFTER, MINOR_PIECES, MateAtTwoPlies, Reference, play,
    with_table::{FULL_WINDOW, ROOMY, at_ply, memory, search_node, seen_from_the_node},
};
use crate::tests::{MemoryWithTable, search_depth};
use crate::{FinishedResult, Score};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The seed every choice of both sequences is drawn from.
const SEED: u64 = 97;

/// The table sizes each sequence runs at, in entries: one slot, so every
/// entry replaces another; four, so entries of other positions at the same
/// and at other remaining depths replace each other; and `ROOMY`.
const TABLE_SIZES: [usize; 3] = [1, 4, ROOMY];

/// How many visits (`visit`) the first sequence makes at each table size.
const VISITS: usize = 400;

/// How many times a visit searches its position before it asks.
const VISIT_SEARCHES: usize = 4;

/// How many `go`s the second sequence makes at each table size.
const GOS: usize = 200;

/// The one place the root sequence starts the next `go` on the same table:
/// it empties what the move order memory remembers for one `go`, the
/// principal variation and the killer moves, and keeps the table, as a
/// table kept for a game is kept from one `go` to the next (D83). If
/// fisher-cba.8 moves the table out of the move order memory, or the memory
/// holds more for one `go`, change only this function and `memory`.
fn next_go(memory: &mut MemoryWithTable) {
    memory.next_go();
}

/// Numbers drawn from `SEED` with a linear congruential step.
struct Draws(u64);

impl Draws {
    /// A number from 0 up to `bound`, not including it.
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap_or_default() % bound.max(1)
    }

    /// A number from `low` to `high`, both included.
    fn between(&mut self, low: i32, high: i32) -> i32 {
        let span = usize::try_from(high - low + 1).unwrap_or(1);
        low + i32::try_from(self.below(span)).unwrap_or_default()
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        items.get(self.below(items.len())).copied()
    }

    /// How far a window's edge lies from the score it is drawn around: none,
    /// one centipawn, a few (2 to 5) or hundreds (100 to 599).
    fn gap(&mut self) -> i32 {
        match self.below(4) {
            0 => 0,
            1 => 1,
            2 => self.between(2, 5),
            _ => self.between(100, 599),
        }
    }

    /// How wide a window is: one centipawn, a few, hundreds, or up to the
    /// full window's edge.
    fn width(&mut self) -> i32 {
        match self.below(4) {
            0 => 1,
            1 => self.between(2, 5),
            2 => self.between(100, 599),
            _ => i32::MAX,
        }
    }

    /// A window drawn around `score`, plain minimax's score of a position:
    /// above it, with alpha at it or `gap` past it; below it, the same way
    /// with beta; around it, so that it lies strictly inside; the full
    /// window; or with an edge at one of `others`, the scores of the
    /// position's moves. Each is `width` wide.
    fn window(&mut self, score: i32, others: &[i32]) -> (i32, i32) {
        let (gap, width) = (self.gap(), self.width());
        let window = match self.below(5) {
            0 => (
                score.saturating_add(gap),
                score.saturating_add(gap).saturating_add(width),
            ),
            1 => (
                score.saturating_sub(gap).saturating_sub(width),
                score.saturating_sub(gap),
            ),
            2 => (score - gap.max(1), score.saturating_add(width)),
            3 => FULL_WINDOW,
            _ => {
                let edge = self.pick(others).unwrap_or(score);
                return self.at_edge(edge);
            }
        };
        (window.0.max(FULL_WINDOW.0), window.1.min(FULL_WINDOW.1))
    }

    /// A window with `bound` at one edge, alpha or beta, `width` wide.
    fn at_edge(&mut self, bound: i32) -> (i32, i32) {
        let width = self.width();
        if self.below(2) == 0 {
            (bound, bound.saturating_add(width))
        } else {
            (bound.saturating_sub(width).max(FULL_WINDOW.0), bound)
        }
    }

    /// One of the two windows one centipawn wide that hold `score` at an
    /// edge (`with_scores::beside`).
    fn beside(&mut self, score: i32) -> (i32, i32) {
        if self.below(2) == 0 {
            (score - 1, score)
        } else {
            (score, score + 1)
        }
    }
}

/// A position the sequences search, and the greatest remaining depth they
/// search it to.
#[derive(Clone, Copy)]
struct Place {
    position: Position,
    deepest: u8,
}

/// Positions that transpose into each other or are revisited at several
/// plies, in groups, with the greatest remaining depth each is searched to.
/// Each mate of `MATES` and `IS_MATED` with the positions along its two
/// paths, which reach the mating position at plies 2 and 4. The deeper
/// entry and the two captures, alone. `LOSING_CAPTURE` and
/// `LOSING_CAPTURE_COLORS_SWAPPED` with the moves after which the only capture
/// loses the rook, and `MINOR_PIECES`, where a search returns bounds away
/// from the score (`the_sequence_positions_return_bounds_away_from_their_scores`).
/// The two mates, the losing captures and the minor pieces are each in the
/// list three times, so each is drawn three times as often as the deeper
/// entry or the two captures.
fn groups(reference: Reference) -> Result<Vec<Vec<Place>>, String> {
    let mut groups = Vec::new();
    for MateAtTwoPlies {
        root,
        fast,
        slow,
        first_depth,
        ..
    } in [reference.mates(), reference.is_mated()]
    {
        let root = Position::from_fen(root).map_err(|error| error.to_string())?;
        let mut group = vec![Place {
            position: root,
            deepest: first_depth,
        }];
        for path in [&fast[..], &slow[..]] {
            let mut position = root;
            for text in path {
                position = play(&position, text)?.play();
                group.push(Place {
                    position,
                    deepest: first_depth - 2,
                });
            }
        }
        groups.extend([group.clone(), group.clone(), group]);
    }
    for fen in [reference.deeper_entry().fen, BOUND_AT_ALPHA.fen] {
        let position = Position::from_fen(fen).map_err(|error| error.to_string())?;
        groups.push(vec![Place {
            position,
            deepest: 3,
        }]);
    }
    let mut group = Vec::new();
    for (fen, after) in [
        (LOSING_CAPTURE.fen, LOSING_CAPTURE_AFTER),
        (
            LOSING_CAPTURE_COLORS_SWAPPED,
            LOSING_CAPTURE_COLORS_SWAPPED_AFTER,
        ),
    ] {
        let losing = Position::from_fen(fen).map_err(|error| error.to_string())?;
        group.push(Place {
            position: losing,
            deepest: LOSING_CAPTURE.remaining + 1,
        });
        for text in after {
            group.push(Place {
                position: play(&losing, text)?.play(),
                deepest: LOSING_CAPTURE.remaining,
            });
        }
    }
    groups.extend([group.clone(), group.clone(), group]);
    let group = vec![Place {
        position: Position::from_fen(MINOR_PIECES).map_err(|error| error.to_string())?,
        deepest: 4,
    }];
    groups.extend([group.clone(), group.clone(), group]);
    Ok(groups)
}

fn draw_place(draws: &mut Draws, groups: &[Vec<Place>]) -> Result<Place, String> {
    let group = groups.get(draws.below(groups.len())).ok_or("no groups")?;
    draws.pick(group).ok_or_else(|| "an empty group".to_owned())
}

/// Plain minimax with the draws by rule and no earlier positions, each
/// position and depth searched once: at the horizon `plain_minimax_after`,
/// and past it the reference of `Reference::PastTheHorizon`, which also
/// scores the second occurrence after the root (D121), as the search on main
/// does. A search here is given no earlier positions either, and no sequence
/// searches deep enough for a third occurrence within it: that needs at
/// least eight plies, and the deepest search is five. Past the horizon only
/// captures and promotions are played, and a capture or a pawn move ends
/// any repetition.
struct Plain(Reference, HashMap<(String, bool, u8), PlainMinimax>);

impl Default for Plain {
    fn default() -> Self {
        Self(Reference::AtTheHorizon, HashMap::new())
    }
}

impl Plain {
    fn new(reference: Reference) -> Self {
        Self(reference, HashMap::new())
    }

    /// `position` searched to `remaining` plies, entered `ply` plies below
    /// the root. Past the horizon, below the root a second occurrence of
    /// `position` itself is a draw (D121), as it is for the search
    /// (`Reference::minimax_at`), so the root and the positions below it are
    /// remembered apart.
    fn at(&mut self, position: &Position, (ply, remaining): (u8, u8)) -> &PlainMinimax {
        let reference = self.0;
        self.1
            .entry((position.to_fen(), ply > 0, remaining))
            .or_insert_with(|| match reference {
                Reference::AtTheHorizon => plain_minimax_after(&[], position, remaining),
                Reference::PastTheHorizon | Reference::PastTheHorizonWithCutoffsInside => {
                    reference.minimax_at(position, (ply, remaining))
                }
            })
    }

    /// Plain minimax's score of each legal move of `position` searched to
    /// `remaining` plies, from `position`'s side to move, as the search holds
    /// it `ply` plies below the root.
    fn moves_held(&mut self, position: &Position, (ply, remaining): (u8, u8)) -> Vec<i32> {
        self.at(position, (ply, remaining))
            .root_moves
            .iter()
            .map(|&(_, score)| at_ply(score, ply))
            .collect()
    }

    /// Plain minimax's score of `position` searched to `remaining` plies, as
    /// the search holds it `ply` plies below the root (see `at_ply`).
    fn held(&mut self, position: &Position, (ply, remaining): (u8, u8)) -> i32 {
        at_ply(self.at(position, (ply, remaining)).score, ply)
    }
}

/// The variation of a score `held` exactly, as the search holds it at
/// `ply` for `position` searched to `remaining` plies, comes from the
/// search: each move is legal in the position it is played from, plain
/// minimax scores each position it reaches as the score passed back to it,
/// and it is as long as the remaining depth or ends where no legal move is
/// left (D93).
///
/// A position the variation reaches that shakmaty's draw rules call drawn
/// (`drawn_by_rule`, D119) scores 0 instead, and the variation may end
/// there, before the remaining depth. shakmaty plays the variation again
/// from `position`, so it counts the halfmove clock and the occurrences
/// itself, with no earlier positions. Whether a short variation may end is
/// read from the last position it reaches, not from a draw it passed
/// through on the way.
fn check_variation(
    plain: &mut Plain,
    position: &Position,
    (ply, remaining): (u8, u8),
    held: i32,
    variation: &[Move],
) -> Result<(), String> {
    if plain.0 != Reference::AtTheHorizon {
        return plain.0.check_each_prefix_at(
            position,
            (ply, remaining),
            seen_from_the_node(held, ply),
            variation,
        );
    }
    let mut reached = *position;
    let mut game = vec![chess_position(position)];
    let mut ends_at_a_draw = false;
    for (played, &movement) in (1_u8..).zip(variation) {
        // TODO(fisher-1ei): reject a move played after a draw by rule. Until
        // then it is checked as any other move: legal, within the remaining
        // depth, and scored at the position it reaches.
        let left = remaining
            .checked_sub(played)
            .ok_or_else(|| format!("a variation longer than {remaining} plies"))?;
        if !reached.legal_moves().contains(&movement) {
            return Err(format!(
                "{} is not legal after {} plies of the variation",
                move_text(movement),
                played - 1
            ));
        }
        game.push(play_in(&game, movement)?);
        reached = movement.play();
        let passed_back = if played % 2 == 0 { held } else { -held };
        ends_at_a_draw = drawn_by_rule(&game);
        if ends_at_a_draw {
            if passed_back != 0 {
                return Err(format!(
                    "after {played} plies the variation reaches a draw by rule, which scores \
                     0, not {passed_back}"
                ));
            }
            continue;
        }
        let actual = plain.held(&reached, (ply + played, left));
        if actual != passed_back {
            return Err(format!(
                "after {played} plies of the variation plain minimax holds {actual}, not \
                 {passed_back}"
            ));
        }
    }
    if !ends_at_a_draw
        && variation.len() < usize::from(remaining)
        && !reached.legal_moves().is_empty()
    {
        return Err(format!(
            "a variation of {} plies, not {remaining}",
            variation.len()
        ));
    }
    Ok(())
}

/// Plays fisher's `movement` in shakmaty's newest position of `game`.
fn play_in(game: &[Chess], movement: Move) -> Result<Chess, String> {
    let text = move_text(movement);
    let newest = game.last().ok_or("a game with no position")?;
    let legal = text
        .parse::<UciMove>()
        .map_err(|error| error.to_string())
        .and_then(|uci| uci.to_move(newest).map_err(|error| error.to_string()))
        .map_err(|error| format!("shakmaty does not play {text}: {error}"))?;
    let mut after = newest.clone();
    after.play_unchecked(legal);
    Ok(after)
}

/// `with_scores::check_on_its_side` with plain minimax searched once per
/// position: strictly inside the window, plain minimax's score with a
/// variation from the search; at or above beta, a score from beta to plain
/// minimax's; at or below alpha, a score from plain minimax's to alpha.
fn check_on_its_side(
    plain: &mut Plain,
    position: &Position,
    at: (u8, u8),
    window: (i32, i32),
    (score, variation): (i32, &[Move]),
) -> Result<(), String> {
    let expected = plain.held(position, at);
    let (alpha, beta) = window;
    let allowed = if expected >= beta {
        beta..=expected
    } else if expected <= alpha {
        expected..=alpha
    } else if score == expected {
        return check_variation(plain, position, at, score, variation);
    } else {
        expected..=expected
    };
    if allowed.contains(&score) {
        Ok(())
    } else {
        Err(format!(
            "gave {score}, and plain minimax {expected}, so not within {allowed:?}"
        ))
    }
}

/// A ply below the root from 1 to 4, so that a mate is stored at one ply
/// and asked at another.
fn draw_ply(draws: &mut Draws) -> u8 {
    1 + u8::try_from(draws.below(4)).unwrap_or_default()
}

/// A remaining depth from 1 to `deepest`.
fn draw_remaining(draws: &mut Draws, deepest: u8) -> u8 {
    1 + u8::try_from(draws.below(usize::from(deepest))).unwrap_or_default()
}

/// Searches `position` at `at` with `window` below the root, with `memory`,
/// refused the move it asks to play at `refused_at`, and checks the result
/// if it finishes (`check_on_its_side`). The score it returned, if any.
fn search_and_check(
    (memory, plain): (&mut MemoryWithTable, &mut Plain),
    (position, at): (&Position, (u8, u8)),
    window: (i32, i32),
    refused_at: Option<u32>,
) -> Result<Option<i32>, String> {
    let mut asked = 0;
    let result = search_node(memory, position, at, window, || {
        asked += 1;
        refused_at.is_some_and(|refused| asked >= refused)
    });
    let Some(result) = result else {
        return Ok(None);
    };
    check_on_its_side(
        plain,
        position,
        at,
        window,
        (result.score, &result.variation),
    )
    .map_err(|error| format!("{} at {at:?} with {window:?} {error}", position.to_fen()))?;
    Ok(Some(result.score))
}

/// One search of a visit (`visit`).
struct VisitSearch {
    at: (u8, u8),
    window: (i32, i32),
    /// The search is refused the move it asks to play at this count.
    refused_at: Option<u32>,
}

/// The next search of a visit to `place` at `remaining`, after the search
/// before it, which returned `last` at its place if it finished. It is at
/// the ply of the search before it half the time and at one drawn from 1 to
/// 4 otherwise; at `remaining` three times in four and at one drawn again
/// otherwise; with a window drawn around plain minimax's score there
/// (`Draws::window`), or, half the time that the search before returned a
/// bound other than that score at the same place, with that bound at an edge
/// (`Draws::at_edge`), where a search often returns it again; and one time
/// in six interrupted at a move count drawn from 1 to 40.
fn next_in_visit(
    draws: &mut Draws,
    plain: &mut Plain,
    (place, remaining): (Place, u8),
    last: Option<((u8, u8), i32)>,
) -> VisitSearch {
    let ply = match last {
        Some(((ply, _), _)) if draws.below(2) == 0 => ply,
        _ => draw_ply(draws),
    };
    let at = if draws.below(4) == 0 {
        (ply, draw_remaining(draws, place.deepest))
    } else {
        (ply, remaining)
    };
    let score = plain.held(&place.position, at);
    let window = match last {
        Some((there, returned)) if there == at && returned != score && draws.below(2) == 0 => {
            draws.at_edge(returned)
        }
        _ => draws.window(score, &plain.moves_held(&place.position, at)),
    };
    let refused_at =
        (draws.below(6) == 0).then(|| u32::try_from(draws.between(1, 40)).unwrap_or(1));
    VisitSearch {
        at,
        window,
        refused_at,
    }
}

/// One visit of the first sequence. A position is drawn from `groups`, with
/// a remaining depth up to its deepest, and searched `VISIT_SEARCHES` times
/// in a row (`next_in_visit`). So each search can replace the entry the one
/// before left, at the same or another remaining depth, with a result of
/// another kind. Then two asks, each with a window one centipawn wide at
/// plain minimax's score: the position, at a ply drawn again and the visit's
/// remaining depth; and a position one legal move after it, at the next ply,
/// to the same remaining depth or one less.
fn visit(
    draws: &mut Draws,
    groups: &[Vec<Place>],
    (memory, plain): (&mut MemoryWithTable, &mut Plain),
) -> Result<(), String> {
    let place = draw_place(draws, groups)?;
    let remaining = draw_remaining(draws, place.deepest);
    let mut last = None;
    for search in 0..VISIT_SEARCHES {
        let VisitSearch {
            at,
            window,
            refused_at,
        } = next_in_visit(draws, plain, (place, remaining), last);
        let returned = search_and_check((memory, plain), (&place.position, at), window, refused_at)
            .map_err(|error| format!("search {search}: {error}"))?;
        last = returned.map(|returned| (at, returned));
    }
    let ply = draw_ply(draws);
    let mut asks = vec![(place.position, (ply, remaining))];
    if let Some(movement) = draws.pick(&place.position.legal_moves()) {
        let fewer = u8::try_from(draws.below(2)).unwrap_or_default();
        asks.push((
            movement.play(),
            (ply + 1, remaining.saturating_sub(fewer).max(1)),
        ));
    }
    for (position, at) in asks {
        let window = draws.beside(plain.held(&position, at));
        search_and_check((memory, plain), (&position, at), window, None)
            .map_err(|error| format!("an ask: {error}"))?;
    }
    Ok(())
}

/// A sequence of `VISITS` visits (`visit`) to positions below the root,
/// drawn from `SEED`, on one table at each of `TABLE_SIZES` that is never
/// emptied. Every search that finishes says only what plain minimax's score
/// there allows (`check_on_its_side`).
///
/// fisher-cba.7: the two copies that passed the fourth review, a
/// replacement that keeps the old entry's kind of bound and every result
/// from a window wider than one centipawn stored as a score; and one copy
/// per clause of D93, listed at the top of `with_scores.rs`.
#[test]
fn a_seeded_sequence_of_searches_below_the_root() -> TestResult {
    check_the_sequence_below_the_root(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn a_seeded_sequence_of_searches_below_the_root_past_the_horizon() -> TestResult {
    check_the_sequence_below_the_root(Reference::PastTheHorizon)
}

fn check_the_sequence_below_the_root(reference: Reference) -> TestResult {
    let groups = groups(reference)?;
    let mut plain = Plain::new(reference);
    for entries in TABLE_SIZES {
        let mut draws = Draws(SEED);
        let mut memory = memory(entries);
        for number in 0..VISITS {
            visit(&mut draws, &groups, (&mut memory, &mut plain)).map_err(|error| {
                format!("seed {SEED}, {entries} entries, visit {number}, {error}")
            })?;
        }
    }
    Ok(())
}

/// The root moves and scores at each place, as plain minimax ranks them:
/// best first, and among equal scores the root move of the last finished
/// depth first if it is still equal best, then legal order (D48, D73). A
/// move from the table only changes which move is tried first, so it does
/// not appear here.
fn ranking(found: &PlainMinimax, previous_best: Option<Move>, setting: u8) -> Vec<(Move, Score)> {
    let mut ranked = found.root_moves.clone();
    ranked.sort_by_key(|&(movement, score)| {
        (
            Reverse(score_value(score)),
            score != found.score || Some(movement) != previous_best,
        )
    });
    ranked.truncate(usize::from(setting));
    ranked
}

fn text(moves: &[(Move, Score)]) -> Vec<(String, Score)> {
    moves
        .iter()
        .map(|&(movement, score)| (move_text(movement), score))
        .collect()
}

/// A finished depth of the root sequence: plain minimax's score; a node for
/// every move the search asked to play (D38); the root moves and scores at
/// each place as `ranking` gives them; and each variation from the search,
/// leading to its score.
fn check_root(
    plain: &mut Plain,
    root: &Position,
    (depth, setting): (u8, u8),
    previous_best: Option<Move>,
    (result, asked): (&FinishedResult, u64),
) -> Result<(), String> {
    let found = plain.at(root, (0, depth));
    if result.score != found.score {
        return Err(format!(
            "score {:?}, plain minimax {:?}",
            result.score, found.score
        ));
    }
    if result.nodes != asked {
        return Err(format!(
            "{} nodes, but the search asked to play {asked} moves",
            result.nodes
        ));
    }
    let expected = ranking(found, previous_best, setting);
    let actual: Vec<_> = result
        .variations
        .iter()
        .filter_map(|(score, moves)| moves.first().map(|&root_move| (root_move, *score)))
        .collect();
    if actual.len() != result.variations.len() || actual != expected {
        return Err(format!(
            "places {:?}, plain minimax ranks {:?}",
            text(&actual),
            text(&expected)
        ));
    }
    for (place, (score, moves)) in (1_usize..).zip(&result.variations) {
        check_variation(plain, root, (0, depth), at_ply(*score, 0), moves)
            .map_err(|error| format!("variation {place}: {error}"))?;
    }
    Ok(())
}

/// The root of the next `go` of the root sequence: half the time a position
/// one or two legal moves after `previous`, the last `go`'s root, which that
/// `go` searched below its root, and otherwise one drawn from `groups`.
fn draw_root(
    draws: &mut Draws,
    groups: &[Vec<Place>],
    previous: Option<Place>,
) -> Result<Place, String> {
    if let Some(Place { position, deepest }) = previous
        && draws.below(2) == 0
    {
        let mut reached = position;
        for _ in 0..=draws.below(2) {
            if let Some(movement) = draws.pick(&reached.legal_moves()) {
                reached = movement.play();
            }
        }
        if !reached.legal_moves().is_empty() {
            return Ok(Place {
                position: reached,
                deepest,
            });
        }
    }
    draw_place(draws, groups)
}

/// A sequence of `GOS` `go`s drawn from `SEED`, at each of `TABLE_SIZES` on
/// one table that is never emptied, through
/// `search_depth` as `deepening` calls it. Each
/// `go` starts with `next_go`, draws a root with `draw_root`, a `MultiPV` setting
/// of 2, 3 or 255, and a last depth up to the root's deepest, and deepens to
/// it; one time in four it is interrupted at a depth and move count drawn
/// too (1 to 60), which ends the `go`. Every finished depth passes
/// `check_root`.
///
/// fisher-cba.7: the same copies as the sequence below the root, and the
/// copies of D93's clauses on the root: a move from the table that wins a
/// tie among equal-best root moves, a reported variation ended by a
/// remembered score, and a search ended in the table that is not counted
/// as a node.
#[test]
fn a_seeded_sequence_of_gos_at_the_root() -> TestResult {
    check_the_sequence_of_gos(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn a_seeded_sequence_of_gos_at_the_root_past_the_horizon() -> TestResult {
    check_the_sequence_of_gos(Reference::PastTheHorizon)
}

fn check_the_sequence_of_gos(reference: Reference) -> TestResult {
    let groups = groups(reference)?;
    let mut plain = Plain::new(reference);
    for entries in TABLE_SIZES {
        let mut draws = Draws(SEED);
        let mut memory = memory(entries);
        let mut previous_root = None;
        for go in 0..GOS {
            next_go(&mut memory);
            let Place { position, deepest } = draw_root(&mut draws, &groups, previous_root)?;
            previous_root = Some(Place { position, deepest });
            let setting = draws.pick(&[2, 3, 255]).unwrap_or(2);
            let last_depth = 1 + u8::try_from(draws.below(usize::from(deepest))).unwrap_or(0);
            let refusal = (draws.below(4) == 0).then(|| {
                let depth = 1 + u8::try_from(draws.below(usize::from(last_depth))).unwrap_or(0);
                (depth, u64::try_from(draws.between(1, 60)).unwrap_or(1))
            });
            let requested = NonZeroU8::new(setting).ok_or("setting 0")?;
            let mut previous_best = None;
            for depth in 1..=last_depth {
                let mut asked = 0;
                let result = search_depth(&position, depth, requested, &mut memory, || {
                    asked += 1;
                    refusal.is_some_and(|(at, count)| at == depth && asked >= count)
                });
                let Some(result) = result else {
                    break;
                };
                check_root(
                    &mut plain,
                    &position,
                    (depth, setting),
                    previous_best,
                    (&result, asked),
                )
                .map_err(|error| {
                    format!(
                        "seed {SEED}, {entries} entries, go {go}: {} at depth {depth}, setting {setting}: {error}",
                        position.to_fen()
                    )
                })?;
                previous_best = result
                    .variations
                    .first()
                    .and_then(|(_, moves)| moves.first())
                    .copied();
            }
        }
    }
    Ok(())
}

/// White's bishop takes the knight that gives check, and leaves a bishop
/// against a king: insufficient material.
const TAKES_THE_KNIGHT: &str = "4k3/8/8/8/8/5n2/8/4K2B w - - 0 1";

/// Any move but a capture or pawn move brings the halfmove clock to 100.
const CLOCK_AT_99: &str = "4k3/8/8/8/8/8/8/R3K3 w - - 99 80";

/// `check_variation` of `moves` from `fen` at `at`, with the score `held`.
fn check_moves(fen: &str, at: (u8, u8), held: i32, moves: &[&str]) -> Result<(), String> {
    let position = Position::from_fen(fen).map_err(|error| error.to_string())?;
    let mut reached = position;
    let mut variation = Vec::new();
    for text in moves {
        let movement = play(&reached, text)?;
        reached = movement.play();
        variation.push(movement);
    }
    check_variation(&mut Plain::default(), &position, at, held, &variation)
}

/// The score passed back after `text` from `fen`, `ply` plies below the
/// root with `remaining` plies left before it, as plain minimax holds it.
fn held_after(fen: &str, text: &str, (ply, remaining): (u8, u8)) -> Result<i32, String> {
    let position = Position::from_fen(fen).map_err(|error| error.to_string())?;
    let after = play(&position, text)?.play();
    Ok(-Plain::default().held(&after, (ply + 1, remaining - 1)))
}

#[test]
fn a_variation_may_end_at_a_draw_by_rule_with_a_score_of_0() -> TestResult {
    check_moves(TAKES_THE_KNIGHT, (1, 2), 0, &["h1f3"])?;
    check_moves(TAKES_THE_KNIGHT, (1, 1), 0, &["h1f3"])?;
    check_moves(CLOCK_AT_99, (1, 3), 0, &["a1a2"])?;
    Ok(())
}

#[test]
fn a_variation_that_reaches_a_draw_by_rule_scores_0_there() -> TestResult {
    let material = held_after(TAKES_THE_KNIGHT, "h1f3", (1, 1))?;
    assert_ne!(material, 0);
    assert_eq!(
        check_moves(TAKES_THE_KNIGHT, (1, 1), material, &["h1f3"]),
        Err(format!(
            "after 1 plies the variation reaches a draw by rule, which scores 0, not {}",
            -material
        ))
    );
    Ok(())
}

/// Today a variation may go on past a draw by rule: the search does not
/// know the draws before fisher-01c.4, and at seed 97, go 142 it plays on
/// past a king against a king with a score of 0. Its moves are still
/// checked for legality and length, and every position it reaches after
/// the draw is still drawn, so each scores 0.
#[test]
fn a_variation_past_a_draw_by_rule_is_legal_and_within_the_depth() {
    // TODO(fisher-1ei): a move played after a draw by rule is rejected.
    assert_eq!(
        check_moves(TAKES_THE_KNIGHT, (1, 2), 0, &["h1f3", "e8d7"]),
        Ok(())
    );
    assert_eq!(
        check_moves(TAKES_THE_KNIGHT, (1, 1), 0, &["h1f3", "e8d7"]),
        Err("a variation longer than 1 plies".to_owned())
    );
}

/// White's rook move brings the halfmove clock to 100, and Black's pawn
/// move `b7b6` sets it back to 0: a rook against a pawn, not drawn.
const CLOCK_SET_BACK: &str = "4k3/1p6/8/8/8/8/8/R3K3 w - - 99 80";

/// As `CLOCK_SET_BACK` with a rook and a pawn on each side, so material is
/// level and White has no capture once the clock is set back.
const CLOCK_SET_BACK_LEVEL: &str = "4k1r1/1p6/8/8/8/8/7P/R3K3 w - - 99 80";

/// After `a1a2 b7b6` the clock is 0 again, so plain minimax scores the
/// position, and a variation may not stop there because it passed through
/// a draw by rule: with level material it is too short.
#[test]
fn a_variation_that_passes_through_a_draw_by_rule_is_checked_after_it() {
    assert_eq!(
        check_moves(CLOCK_SET_BACK, (0, 3), 0, &["a1a2", "b7b6"]),
        Err("after 2 plies of the variation plain minimax holds 400, not 0".to_owned())
    );
    assert_eq!(
        check_moves(CLOCK_SET_BACK_LEVEL, (0, 3), 0, &["a1a2", "b7b6"]),
        Err("a variation of 2 plies, not 3".to_owned())
    );
}

#[test]
fn a_variation_that_ends_early_anywhere_else_is_too_short() -> TestResult {
    let held = held_after(TAKES_THE_KNIGHT, "e1f2", (1, 2))?;
    assert_eq!(
        check_moves(TAKES_THE_KNIGHT, (1, 2), held, &["e1f2"]),
        Err("a variation of 1 plies, not 2".to_owned())
    );
    Ok(())
}

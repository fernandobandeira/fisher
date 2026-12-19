#![cfg(test)]
//! Plain minimax with the draws by rule (fisher-01c.3, fisher-r6y D119 and
//! D120), given the earlier positions of the game: the positions before the
//! root, oldest first, the root excluded.
//!
//! It walks the tree of the copy above: fisher's legal moves in their order,
//! and the same evaluation. Beside each position it keeps shakmaty's, which
//! plays every move again and counts the halfmove clock from the root.
//! `draw_rules` decides the draws on shakmaty's positions, so the reference
//! shares no code with fisher's draws: not the position hash, and not the
//! halfmove clock or insufficient material of `rules`. The earlier positions
//! and the root enter shakmaty through their FEN.
//!
//! At every position but the root, before anything else:
//!
//! - a third occurrence, counting the earlier positions, the root and the
//!   variation, scores 0;
//! - a halfmove clock of 100 or more scores 0, unless the side to move is
//!   checkmated;
//! - insufficient material scores 0.
//!
//! All three apply at the horizon too, and a variation ends at a draw. The
//! root is never scored as a draw; its root moves are. A checkmated position
//! at a halfmove clock of 100 or more is scored as the copy scores it: by
//! the evaluation at the horizon, as a checkmate before it. Stockfish 19's
//! `Position::is_draw` does the same (revision `edb0d9d`, as
//! `verification/expectations/draws/README.md` records).
//!
//! `plain_minimax_second_occurrence` is the form with D121 as well
//! (fisher-01c.6): a position at its second occurrence also scores 0 when its
//! earlier occurrence lies after the root. An earlier occurrence at the root
//! or before it still needs the third. That is Stockfish's rule, read at
//! `sf_19` (revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`):
//! `Position::do_move` sets `StateInfo::repetition` to the distance in plies
//! to the previous occurrence, negated when that one was itself a repetition,
//! and `Position::is_draw(ply)` calls `is_repetition(ply)`, which is
//! `st->repetition && st->repetition < ply`, with the root at ply 0. A
//! previous occurrence exactly `ply` plies back is the root, so it does not
//! count; `has_repeated` only asks whether any repetition occurred since the
//! last capture or pawn move.
//!
//! `plain_minimax_with_tables` is the form with the Syzygy tables of D128 as
//! well (fisher-wkh.4), probed through shakmaty-syzygy by `table_rules`. The
//! walk is the same: at a position that is not a draw by rule and has at
//! least one ply of remaining depth, it asks the table rule first. With no table
//! loaded the rule never answers, so every score, variation and node count
//! is `plain_minimax_after`'s. When the root itself is in the tables,
//! `probes_inside` decides whether the rule is asked at all (D137).

use crate::play_legal_move;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

use rules::{Move, Position, Promotion};
use shakmaty::{
    CastlingMode, Chess, Position as _, PositionError, Role, Square as ChessSquare, fen::Fen,
    uci::UciMove,
};

mod past_the_horizon;

pub(in crate::tests) use past_the_horizon::{
    Breakage, CutoffBreakage, Horizon, PastTheHorizon, Rules, answer as past_the_horizon_answer,
    cutoff_control_answer, drawn_by_rule_or_second_occurrence_below_the_root,
    past_the_horizon_after, past_the_horizon_remembering_nothing, past_the_horizon_with_tables,
    score_prefix,
};

use super::{CHECKMATE, PlainMinimax, mate_within_depth_or_centipawns, minimax, order};
use crate::{
    Score, evaluate,
    tests::{
        draw_policy::drawn_by_rule_or_second_occurrence,
        draw_rules::drawn_by_rule,
        table_rules::{Probe, TableRule, Tables, d128, probes_inside, tables},
    },
};

/// Plain minimax with the draws by rule, given the earlier positions of the
/// game. With no earlier positions it is the reference for a position given
/// alone.
pub(in crate::tests) fn plain_minimax_after(
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PlainMinimax {
    answer(Form::ByRule, earlier, position, depth)
}

/// `plain_minimax_after` that also scores 0 a position at its second
/// occurrence when its earlier occurrence lies after the root (D121).
pub(in crate::tests) fn plain_minimax_second_occurrence(
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PlainMinimax {
    plain_minimax_second_occurrence_inside(earlier, earlier.len(), position, depth)
}

/// `plain_minimax_second_occurrence` for a position inside the search of an
/// earlier root: `earlier[root]` is that root, so only a second occurrence
/// whose earlier occurrence lies after it scores 0. The position itself is
/// still never scored as a draw. With `root` equal to `earlier.len()`, the
/// position is the root.
pub(in crate::tests) fn plain_minimax_second_occurrence_inside(
    earlier: &[Position],
    root: usize,
    position: &Position,
    depth: u8,
) -> PlainMinimax {
    answer(Form::SecondOccurrenceAfter(root), earlier, position, depth)
}

/// Plain minimax with the draws by rule and the tables of `directories`
/// under D128, given the earlier positions of the game. With a directory
/// that holds no table it is `plain_minimax_after`.
pub(in crate::tests) fn plain_minimax_with_tables(
    directories: &'static [&'static str],
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PlainMinimax {
    answer(Form::Tables(directories), earlier, position, depth)
}

/// Which draws a cached answer scores 0, and which tables it probes.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum Form {
    /// D119.
    ByRule,
    /// D119 and D121, with the root at this index of the game.
    SecondOccurrenceAfter(usize),
    /// D119 and D128 with the tables of these directories.
    Tables(&'static [&'static str]),
}

/// The tables a walk probes, and the rule that turns a position into a
/// probe. The reference's rule is `d128`; a test may pass a broken one to
/// see a check fail.
pub(in crate::tests) struct TableSearch {
    pub(in crate::tests) tables: Arc<Tables>,
    pub(in crate::tests) rule: TableRule,
}

fn answer(form: Form, earlier: &[Position], position: &Position, depth: u8) -> PlainMinimax {
    // A comparison asks again for the positions along a principal variation.
    static ANSWERS: OnceLock<Mutex<HashMap<GameAtDepth, Arc<OnceLock<PlainMinimax>>>>> =
        OnceLock::new();
    let answer = Arc::clone(
        ANSWERS
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(GameAtDepth::new(form, earlier, position, depth))
            .or_default(),
    );
    answer
        .get_or_init(|| match form {
            Form::ByRule => {
                score_root_moves(&by_rule, earlier.len(), None, earlier, position, depth)
            }
            Form::SecondOccurrenceAfter(root) => score_root_moves(
                &drawn_by_rule_or_second_occurrence,
                root,
                None,
                earlier,
                position,
                depth,
            ),
            Form::Tables(directories) => {
                let tables = TableSearch {
                    tables: tables(directories),
                    rule: d128,
                };
                score_root_moves(
                    &by_rule,
                    earlier.len(),
                    Some(&tables),
                    earlier,
                    position,
                    depth,
                )
            }
        })
        .clone()
}

/// The draws decided, the FEN of every earlier position and of the root, and
/// the depth. A FEN holds every field of a position, counters included.
#[derive(Eq, Hash, PartialEq)]
struct GameAtDepth(Form, Vec<String>, u8);

impl GameAtDepth {
    fn new(form: Form, earlier: &[Position], position: &Position, depth: u8) -> Self {
        let fens = earlier.iter().chain([position]).map(Position::to_fen);
        Self(form, fens.collect(), depth)
    }
}

/// D119, which does not ask where the root is.
fn by_rule(game: &[Chess], _root: usize) -> bool {
    drawn_by_rule(game)
}

fn score_root_moves(
    rule: &Decide<'_>,
    root: usize,
    tables: Option<&TableSearch>,
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> PlainMinimax {
    let mut root_moves = Vec::new();
    let nodes = visit_root_moves(
        rule,
        root,
        tables,
        earlier,
        position,
        depth,
        |movement, score, _| {
            root_moves.push((movement, score));
        },
    );
    let best = root_moves
        .iter()
        .map(|&(_, score)| score)
        .max_by_key(|&score| order(score));
    PlainMinimax {
        // The root is never a draw: at depth zero or a terminal root, the
        // copy scores it.
        score: best.unwrap_or_else(|| minimax(position, depth).score),
        root_moves,
        nodes,
    }
}

/// Every root move's score and the first variation in legal order that
/// reaches it, best first, keeping the legal order among ties. At most
/// `requested` of them.
pub(in crate::tests) fn scored_variations_after(
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: usize,
) -> Vec<(Score, Vec<Move>)> {
    scored_variations_under(drawn_by_rule, earlier, position, depth, requested)
}

/// Decides whether the newest position of a game, never the root, scores 0.
/// The reference's rule is `drawn_by_rule`; a test may pass a broken one to
/// see a check fail.
pub(in crate::tests) type DrawRule = fn(&[Chess]) -> bool;

/// `scored_variations_after` with the draws decided by `rule`.
pub(in crate::tests) fn scored_variations_under(
    rule: DrawRule,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: usize,
) -> Vec<(Score, Vec<Move>)> {
    let rule = |game: &[Chess], _: usize| rule(game);
    scored_variations(&rule, None, earlier, position, depth, requested)
}

/// Every root move's score under D119 and D128 with `tables`, and the first
/// variation in legal order that reaches it, best first, keeping the legal
/// order among ties. At most `requested` of them.
pub(in crate::tests) fn scored_variations_with_tables(
    tables: &TableSearch,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: usize,
) -> Vec<(Score, Vec<Move>)> {
    scored_variations(&by_rule, Some(tables), earlier, position, depth, requested)
}

/// Decides whether the newest position of a game, never the root, scores 0,
/// given the index of the root in the game. The reference's policy is
/// `drawn_by_rule_or_second_occurrence`; a test may pass a broken one to see
/// a check fail.
pub(in crate::tests) type DrawPolicy = fn(&[Chess], usize) -> bool;

/// `scored_variations_after` with the draws decided by `policy`, which also
/// learns where the root lies in the game.
pub(in crate::tests) fn scored_variations_under_policy(
    policy: DrawPolicy,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: usize,
) -> Vec<(Score, Vec<Move>)> {
    scored_variations(&policy, None, earlier, position, depth, requested)
}

/// How the walk decides a draw: the game so far and the index of the root.
type Decide<'a> = dyn Fn(&[Chess], usize) -> bool + 'a;

fn scored_variations(
    rule: &Decide<'_>,
    tables: Option<&TableSearch>,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    requested: usize,
) -> Vec<(Score, Vec<Move>)> {
    let mut variations = Vec::new();
    visit_root_moves(
        rule,
        earlier.len(),
        tables,
        earlier,
        position,
        depth,
        |movement, score, replies| {
            let mut moves = Vec::with_capacity(replies.len() + 1);
            moves.push(movement);
            moves.extend_from_slice(replies);
            variations.push((score, moves));
        },
    );
    variations.sort_by_key(|&(score, _)| std::cmp::Reverse(order(score)));
    variations.truncate(requested);
    variations
}

/// The position as shakmaty holds it, read from fisher's FEN. The runner of
/// the transcripts accepts the same positions.
pub(in crate::tests) fn chess_position(position: &Position) -> Chess {
    let fen = position.to_fen();
    fen.parse::<Fen>()
        .map_err(|error| error.to_string())
        .and_then(|fen| {
            fen.into_position(CastlingMode::Standard)
                .or_else(PositionError::ignore_too_much_material)
                .or_else(PositionError::ignore_impossible_check)
                .map_err(|error| error.to_string())
        })
        .unwrap_or_else(|error| unreachable!("shakmaty rejects fisher's FEN {fen}: {error}"))
}

/// Plays fisher's move in shakmaty's position.
fn play(position: &Chess, movement: Move) -> Chess {
    let square = |square: rules::Square| {
        ChessSquare::from_ascii(square.to_string().as_bytes())
            .unwrap_or_else(|error| unreachable!("square {square}: {error}"))
    };
    let promotion = movement.promotion().map(|promotion| match promotion {
        Promotion::Knight => Role::Knight,
        Promotion::Bishop => Role::Bishop,
        Promotion::Rook => Role::Rook,
        Promotion::Queen => Role::Queen,
    });
    let uci = UciMove::Normal {
        from: square(movement.from()),
        to: square(movement.to()),
        promotion,
    };
    let legal = uci.to_move(position).unwrap_or_else(|error| {
        unreachable!("shakmaty rejects fisher's legal move {uci}: {error}")
    });
    let mut after = position.clone();
    after.play_unchecked(legal);
    after
}

/// The positions of the game up to the node in hand, as `draw_rules` sees
/// them, the index of the root among them, every move played, counted by
/// rule 7 of fisher-2aj, the rule that decides a draw, and the tables, if
/// any.
struct Walk<'a> {
    game: Vec<Chess>,
    root: usize,
    nodes: u64,
    rule: &'a Decide<'a>,
    tables: Option<&'a TableSearch>,
}

/// Plays every root move of `position`. `root` is the index in the game
/// (`earlier`, then `position`) of the root that the draw rule sees.
fn visit_root_moves(
    rule: &Decide<'_>,
    root: usize,
    tables: Option<&TableSearch>,
    earlier: &[Position],
    position: &Position,
    depth: u8,
    mut visit: impl FnMut(Move, Score, &[Move]),
) -> u64 {
    let Some(reply_depth) = depth.checked_sub(1) else {
        return 0;
    };
    let game: Vec<_> = earlier
        .iter()
        .chain([position])
        .map(chess_position)
        .collect();
    // D137: with the root in the tables, nothing below it is probed unless
    // DTZ is missing and the root is won.
    let tables = tables.filter(|search| probes_inside(&search.tables, &game));
    let mut walk = Walk {
        game,
        root,
        nodes: 0,
        rule,
        tables,
    };
    let mut variations: Vec<_> = (0..reply_depth).map(|_| Vec::new()).collect();
    for movement in position.legal_moves() {
        walk.nodes += 1;
        let score = search_with_draws(position, movement, 1, &mut walk, &mut variations);
        let replies = variations.first().map_or(&[][..], Vec::as_slice);
        visit(
            movement,
            mate_within_depth_or_centipawns(-score, depth),
            replies,
        );
    }
    walk.nodes
}

/// The copy's `search` for the position `movement` reaches, which is never
/// the root, with the draws by rule checked first. The newest position of
/// the walk's game is the one `movement` is played from.
fn search_with_draws(
    position: &Position,
    movement: Move,
    ply: u8,
    walk: &mut Walk<'_>,
    variations: &mut [Vec<Move>],
) -> i32 {
    let before = walk
        .game
        .last()
        .unwrap_or_else(|| unreachable!("the game holds the root"));
    let after = play_legal_move(position, movement);
    walk.game.push(play(before, movement));
    let score = if (walk.rule)(&walk.game, walk.root) {
        // A variation ends at a draw.
        if let Some(best_variation) = variations.first_mut() {
            best_variation.clear();
        }
        0
    } else {
        search_moves(&after, ply, walk, variations)
    };
    walk.game.pop();
    score
}

fn search_moves(
    position: &Position,
    ply: u8,
    walk: &mut Walk<'_>,
    variations: &mut [Vec<Move>],
) -> i32 {
    let probe = walk.tables.and_then(|tables| {
        let newest = walk
            .game
            .last()
            .unwrap_or_else(|| unreachable!("the game holds the root"));
        (tables.rule)(&tables.tables, newest, ply, variations.len())
    });
    if let Some(Probe::Exact(score)) = probe {
        // A variation ends at a draw, a cursed win or a blessed loss.
        if let Some(best_variation) = variations.first_mut() {
            best_variation.clear();
        }
        return score;
    }
    let searched = search_moves_below(position, ply, walk, variations);
    match probe {
        // A bound that decides the score ends the variation at the table
        // position; only a score beyond it, a checkmate, keeps its moves.
        Some(Probe::Lower(bound)) if searched <= bound => {
            if let Some(best_variation) = variations.first_mut() {
                best_variation.clear();
            }
            bound
        }
        Some(Probe::Upper(bound)) if searched >= bound => {
            if let Some(best_variation) = variations.first_mut() {
                best_variation.clear();
            }
            bound
        }
        _ => searched,
    }
}

/// The copy's `search` below a position that is no draw by rule and no
/// exact table result.
fn search_moves_below(
    position: &Position,
    ply: u8,
    walk: &mut Walk<'_>,
    variations: &mut [Vec<Move>],
) -> i32 {
    let Some((best_variation, replies)) = variations.split_first_mut() else {
        return evaluate(position);
    };
    best_variation.clear();
    let mut best_score = i32::MIN;
    for movement in position.legal_moves() {
        walk.nodes += 1;
        let score = -search_with_draws(position, movement, ply + 1, walk, replies);
        if score > best_score {
            best_score = score;
            best_variation.clear();
            best_variation.push(movement);
            if let Some(reply) = replies.first() {
                best_variation.extend_from_slice(reply);
            }
        }
    }
    if best_variation.is_empty() {
        if position.is_in_check() {
            i32::from(ply) - CHECKMATE
        } else {
            0
        }
    } else {
        best_score
    }
}

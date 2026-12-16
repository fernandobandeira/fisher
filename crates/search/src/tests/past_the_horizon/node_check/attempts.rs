#![cfg(test)]
use std::{cmp::Reverse, iter::Peekable, num::NonZeroU8, slice};

use rules::{Move, Position, Promotion};

mod retry_tests;

use super::{
    Below, Game, Variations,
    observer::{Event, Marks, Outcome, Reached, Record},
};
use crate::{
    history::History,
    move_order::{KillerMoves, MoveOrder, ordered_moves, piece_taken},
    tests::{
        comparison::{move_text, score_value, seen_from_root},
        plain_minimax::{Horizon, past_the_horizon_answer},
    },
};

const WIDEST: i32 = i32::MAX;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    Search {
        principal_variation_search: bool,
    },
    /// The staged traces specify their own order and return values.
    StagedTrace {
        allow_retries: bool,
    },
}

/// fisher-2a6.2 enables `principal_variation_search` here before changing
/// the search. The retained search must never retry.
pub(super) const SEARCH_RULE: Rule = Rule::Search {
    principal_variation_search: true,
};

pub(super) fn check(
    record: &Record,
    game: Game<'_>,
    depth: u8,
    requested: NonZeroU8,
    variations: &Variations,
    rule: Rule,
) -> Result<(), String> {
    let mut replay = Replay::new(record, game, depth, variations, rule);
    replay.root(game.root, usize::from(requested.get()))?;
    if replay.events.next().is_some()
        || replay.marks.plays != record.plays.len()
        || replay.marks.asks != record.asks
        || replay.marks.refusals != record.refusals
        || replay.entered != record.attempts.len()
    {
        return Err("the observed events, plays and attempts do not agree".to_owned());
    }
    Ok(())
}

struct Replay<'a> {
    record: &'a Record,
    events: Peekable<slice::Iter<'a, Event>>,
    marks: Marks,
    entered: usize,
    game: Game<'a>,
    variations: &'a Variations,
    depth: u8,
    rule: Rule,
    history: History,
    killers: Vec<KillerMoves>,
}

#[derive(Clone, Copy)]
struct Frame {
    attempt: Option<usize>,
    reached: Reached,
    ply: u8,
    bounds: (i32, i32),
}

#[derive(Clone, Copy)]
struct Best {
    score: i32,
    legal_index: usize,
    quiet: bool,
}

impl<'a> Replay<'a> {
    fn new(
        record: &'a Record,
        game: Game<'a>,
        depth: u8,
        variations: &'a Variations,
        rule: Rule,
    ) -> Self {
        Self {
            record,
            events: record.events.iter().peekable(),
            marks: Marks::default(),
            entered: 0,
            game,
            variations,
            depth,
            rule,
            history: History::default(),
            killers: vec![KillerMoves::default(); usize::from(depth)],
        }
    }

    fn root(&mut self, root: &Position, requested: usize) -> Result<(), String> {
        if self.depth == 0 {
            return Ok(());
        }
        // Fresh memory, every move eligible, no table and no tablebase.
        let legal = root.legal_moves();
        let mut ordered = ordered_moves(
            root,
            &legal,
            &[],
            KillerMoves::default(),
            None,
            MoveOrder::Root(None),
        );
        let mut ranked = Vec::new();
        while let Some(play) = self.next_play()? {
            let (from, movement, below) = self.play(play, None)?;
            let Some(index) = legal.iter().position(|&legal_move| legal_move == movement) else {
                return Err(format!("root play {play}: illegal move"));
            };
            if from != Reached::Root || ordered.next().map(|(_, next, ..)| next) != Some(movement) {
                return Err(format!(
                    "root play {play}: {movement:?} outside the root move order"
                ));
            };
            let alpha = if ranked.len() == requested {
                ranked.last().map_or(-WIDEST, |&(Reverse(score), last)| {
                    score - i32::from(index < last)
                })
            } else {
                -WIDEST
            };
            let result =
                self.search_play((play, movement, below), root, None, 1, (-WIDEST, -alpha))?;
            if matches!(self.events.peek(), Some(Event::Enter(_))) {
                return Err(format!("root play {play}: searched again"));
            }
            let Some(score) = result else { break };
            if score > alpha {
                ranked.push((Reverse(score), index));
                ranked.sort_unstable();
                ranked.truncate(requested);
            }
        }
        if ordered.next().is_some() && self.marks.refusals == 0 {
            return Err("the observed root move order ended early".to_owned());
        }
        Ok(())
    }

    /// An ask either delivers its one play or refuses and stops. A leave
    /// (or the end of the root) is consumed by its own caller.
    fn next_play(&mut self) -> Result<Option<usize>, String> {
        match self.events.peek().copied() {
            Some(Event::Ask { refused }) => {
                if matches!(self.rule, Rule::Search { .. }) {
                    let ask = self.marks.asks;
                    let expected = self.marks.nodes;
                    match self.record.nodes_before_ask.get(ask).copied().flatten() {
                        Some(nodes) if nodes == expected => {}
                        Some(nodes) => {
                            return Err(format!(
                                "ask {ask}: {nodes} nodes before the callback, expected {expected}"
                            ));
                        }
                        None => {
                            return Err(format!("ask {ask}: no node count before the callback"));
                        }
                    }
                }
                self.events.next();
                self.marks.asks += 1;
                self.marks.refusals += usize::from(*refused);
                if *refused {
                    return Ok(None);
                }
                match self.events.next() {
                    Some(Event::Play(play)) if *play == self.marks.plays => Ok(Some(*play)),
                    other => Err(format!("allowed ask followed by {other:?}")),
                }
            }
            Some(Event::Leave(_)) | None => Ok(None),
            other => Err(format!("expected a node callback, found {other:?}")),
        }
    }

    fn play(
        &mut self,
        number: usize,
        parent: Option<usize>,
    ) -> Result<(Reached, Move, Below), String> {
        let play = self
            .record
            .plays
            .get(number)
            .ok_or_else(|| format!("missing play {number}"))?;
        let depth = match play.from {
            Reached::Root => Some(1),
            Reached::By(from) if from < number => self
                .record
                .plays
                .get(from)
                .and_then(|parent| parent.depth)
                .map(|ply| ply + 1),
            Reached::By(_) | Reached::Elsewhere => None,
        };
        if depth.is_none() || depth != play.depth || play.attempt != parent {
            return Err(format!(
                "play {number}: parent is not on the current variation"
            ));
        }
        let variation = self
            .record
            .variation(number)
            .ok_or_else(|| format!("play {number}: missing variation"))?
            .into_iter()
            .map(move_text)
            .collect::<Vec<_>>()
            .join(" ");
        let below = self
            .variations
            .get(&variation)
            .copied()
            .ok_or_else(|| format!("play {number}: {variation} outside plain minimax"))?;
        self.marks.plays += 1;
        self.marks.nodes += 1;
        match self.record.nodes_after_play(number) {
            Some(nodes) if nodes == self.marks.nodes => {}
            Some(nodes) => {
                return Err(format!(
                    "play {number}: {variation}: {nodes} nodes just after the play, expected {}",
                    self.marks.nodes
                ));
            }
            None => {
                return Err(format!(
                    "play {number}: {variation}: no node count after the play"
                ));
            }
        }
        Ok((play.from, play.movement, below))
    }

    /// A draw is charged as a play and needs no recursive attempt.
    fn search_play(
        &mut self,
        (play, movement, below): (usize, Move, Below),
        position: &Position,
        parent: Option<usize>,
        ply: u8,
        bounds: (i32, i32),
    ) -> Result<Option<i32>, String> {
        if below.drawn() {
            return Ok(Some(0));
        }
        let after = position
            .play(movement)
            .ok_or_else(|| format!("play {play}: illegal move in the observed position"))?;
        self.attempt(&after, parent, play, ply, bounds)
            .map(|result| result.map(|score| -score))
    }

    fn attempt(
        &mut self,
        position: &Position,
        parent: Option<usize>,
        play: usize,
        ply: u8,
        bounds: (i32, i32),
    ) -> Result<Option<i32>, String> {
        let reached = Reached::By(play);
        let Some(&Event::Enter(number)) = self.events.next() else {
            return Err(format!("play {play}: missing attempt after the move"));
        };
        let observed = self
            .record
            .attempts
            .get(number)
            .copied()
            .ok_or_else(|| format!("missing attempt {number}"))?;
        let remaining = self.depth.checked_sub(ply).map(usize::from);
        if number != self.entered || observed.parent != parent || observed.reached != reached {
            return Err(format!(
                "attempt {number}: expected the current play {play} and parent {parent:?}"
            ));
        }
        if observed.ply != ply || Some(observed.remaining) != remaining {
            return Err(format!(
                "attempt {number}: wrong ply or remaining depth for play {play}"
            ));
        }
        if observed.bounds != bounds {
            return Err(format!(
                "attempt {number} for play {play} at ply {ply}: bounds {:?}, expected {bounds:?}",
                observed.bounds
            ));
        }
        if observed.entry != self.marks {
            return Err(format!(
                "attempt {number}: entry does not agree with the events"
            ));
        }
        self.entered += 1;
        let frame = Frame {
            attempt: Some(number),
            reached,
            ply,
            bounds,
        };
        let refused = self.marks.refusals;
        if observed.remaining == 0 {
            self.quiescence(frame)?;
        } else {
            self.replies(position, frame)?;
        }
        if self.events.next() != Some(&Event::Leave(number)) || observed.exit != Some(self.marks) {
            return Err(format!(
                "attempt {number}: exit does not agree with the events"
            ));
        }
        match observed.outcome {
            Some(Outcome::Score(score)) if refused == self.marks.refusals && score != i32::MIN => {
                Ok(Some(score))
            }
            Some(Outcome::Interrupted) if refused < self.marks.refusals => Ok(None),
            _ => Err(format!(
                "attempt {number}: outcome does not agree with the events"
            )),
        }
    }

    fn quiescence(&mut self, frame: Frame) -> Result<(), String> {
        let mut current = vec![frame.reached];
        while let Some(play) = self.next_play()? {
            let (from, _, _) = self.play(play, frame.attempt)?;
            let parent = current
                .iter()
                .rposition(|&at| at == from)
                .ok_or_else(|| format!("play {play}: parent is not on the current variation"))?;
            current.truncate(parent + 1);
            current.push(Reached::By(play));
        }
        Ok(())
    }

    fn replies(&mut self, position: &Position, frame: Frame) -> Result<(), String> {
        let (alpha, beta) = frame.bounds;
        let ply = usize::from(frame.ply);
        let legal = position.legal_moves();
        let killers = self.killers.get(ply).copied().unwrap_or_default();
        let ordered: Vec<_> = ordered_moves(
            position,
            &legal,
            &[],
            killers,
            None,
            MoveOrder::Inside(&self.history),
        )
        .collect();
        let mut best: Option<Best> = None;
        let mut tried = 0;
        while let Some(play) = self.next_play()? {
            let (from, movement, below) = self.play(play, frame.attempt)?;
            if from != frame.reached {
                return Err(format!(
                    "play {play}: parent is not on the current variation"
                ));
            }
            if matches!(self.rule, Rule::Search { .. })
                && ordered.get(tried).map(|&(_, next, ..)| next) != Some(movement)
            {
                return Err(format!(
                    "play {play}: {movement:?} outside the parent move order"
                ));
            }
            // Judge ties by the legal list, independently of the index and
            // priority returned by ordered_moves. If two quiet moves are
            // tried out of legal order, the earlier one can win a tie.
            let index = legal
                .iter()
                .position(|&legal_move| legal_move == movement)
                .ok_or_else(|| format!("play {play}: illegal reply"))?;
            let quiet = movement.promotion() != Some(Promotion::Queen)
                && piece_taken(position, movement).is_none();
            let wins_tie = matches!(self.rule, Rule::Search { .. })
                && quiet
                && best.is_some_and(|best| {
                    best.score > alpha && best.quiet && index < best.legal_index
                });
            let low = best.map_or(alpha, |only| alpha.max(only.score)) - i32::from(wins_tie);
            let narrow = self.rule
                != (Rule::Search {
                    principal_variation_search: false,
                })
                && self.depth >= 3
                && tried > 0
                && i64::from(low) + 1 < i64::from(beta);
            tried += 1;
            let Some(score) = self.reply(position, frame, (play, movement, below), low, narrow)?
            else {
                return Ok(());
            };
            if score >= beta {
                if quiet && let Some(killers) = self.killers.get_mut(ply) {
                    killers.remember(movement);
                    self.history.remember(
                        position.side_to_move(),
                        movement,
                        self.depth - frame.ply,
                    );
                }
                return Ok(());
            }
            if best.is_none_or(|best| score > best.score || (score == best.score && wins_tie)) {
                best = Some(Best {
                    score,
                    legal_index: index,
                    quiet,
                });
            }
        }
        if tried != legal.len() && self.marks.refusals == 0 {
            return Err(format!(
                "attempt {:?}: parent move order ended early",
                frame.attempt
            ));
        }
        Ok(())
    }

    fn reply(
        &mut self,
        position: &Position,
        frame: Frame,
        (play, movement, below): (usize, Move, Below),
        low: i32,
        narrow: bool,
    ) -> Result<Option<i32>, String> {
        let (_, beta) = frame.bounds;
        let high = if narrow { low + 1 } else { beta };
        let ply = frame.ply + 1;
        let first = self.search_play(
            (play, movement, below),
            position,
            frame.attempt,
            ply,
            (-high, -low),
        )?;
        let score = if let Some(first) = first.filter(|&score| {
            self.rule
                != (Rule::StagedTrace {
                    allow_retries: false,
                })
                && !below.drawn()
                && narrow
                && low < score
                && score < beta
        }) {
            let wider = self.search_play(
                (play, movement, below),
                position,
                frame.attempt,
                ply,
                (-beta, -low),
            )?;
            if matches!(self.rule, Rule::Search { .. }) {
                self.check_retry(play, ply, (low, beta), first, wider)?;
            }
            wider
        } else {
            first
        };
        if matches!(self.events.peek(), Some(Event::Enter(_))) {
            return Err(format!(
                "play {play}: unexpected additional attempt with parent bounds {:?}, lower {low} and first return {first:?}",
                frame.bounds
            ));
        }
        Ok(score)
    }

    /// Both returns and the effective bounds are from the parent's side.
    fn check_retry(
        &self,
        play: usize,
        ply: u8,
        (low, beta): (i32, i32),
        first: i32,
        wider: Option<i32>,
    ) -> Result<(), String> {
        let variation = self
            .record
            .variation(play)
            .ok_or_else(|| format!("play {play}: missing retry variation"))?;
        let exact = exact_reply(self.game, self.depth, ply, &variation)?;
        let path = || {
            variation
                .iter()
                .copied()
                .map(move_text)
                .collect::<Vec<_>>()
                .join(" ")
        };
        // The first return was above L in a window only one point wide.
        // It is a lower bound. This does not give it the exact score.
        if first > exact {
            return Err(format!(
                "play {play}: {}: first retry bound {first} exceeds the exact score {exact} (L {low}, beta {beta})",
                path(),
            ));
        }
        // The first return already established a score above L, so even a
        // valid upper bound cannot be the answer to the wider search.
        if let Some(score) = wider
            && (score <= low
                || if score < beta {
                    score != exact
                } else {
                    score > exact
                })
        {
            return Err(format!(
                "play {play}: {}: wider retry return {score} is inconsistent with the exact score {exact} (L {low}, beta {beta})",
                path(),
            ));
        }
        Ok(())
    }
}

/// The unpruned reference with the original root's draw rules and all
/// history up to the retry. Its mate distance starts at the reached node.
fn exact_reply(game: Game<'_>, depth: u8, ply: u8, variation: &[Move]) -> Result<i32, String> {
    let mut earlier = game.earlier.to_vec();
    let mut position = *game.root;
    for &movement in variation {
        earlier.push(position);
        position = position
            .play(movement)
            .ok_or_else(|| format!("illegal move in retry: {movement:?}"))?;
    }
    let reached = past_the_horizon_answer(
        game.draws.rules(game.earlier.len()),
        Horizon::LookPast,
        &earlier,
        &position,
        depth - ply,
    )
    .minimax
    .score;
    let root_score = score_value(seen_from_root(reached, ply));
    Ok(if ply.is_multiple_of(2) {
        -root_score
    } else {
        root_score
    })
}

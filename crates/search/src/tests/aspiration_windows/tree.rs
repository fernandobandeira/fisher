#![cfg(test)]
//! Replay the effective bounds and move order of each observed root attempt.

use std::cmp::Reverse;

use rules::{Move, Position};

use super::{
    Go, ObservedDepth, TestResult, audit::Audit, data::ResultKind, move_text, score_prefix,
    score_value,
};
use crate::{
    CHECKMATE,
    history::History,
    move_order::{
        KillerMoves, MoveKey, MoveOrder, MovePriority, capture_priority, ordered_moves,
        priority_without_table,
    },
    tests::observer::{Attempt, Outcome, Reached, Record, TableBound, TableOffer},
};

pub(super) fn check(
    go: &Go<'_>,
    observed: &ObservedDepth,
    audit: &Audit,
    depth: u8,
    drawn: &[bool],
) -> TestResult {
    let record = &observed.record;
    let mut replies = vec![Vec::new(); record.plays.len()];
    let mut moves = vec![Vec::new(); record.attempts.len()];
    for (index, attempt) in record.attempts.iter().enumerate() {
        if let Reached::By(play) = attempt.reached {
            replies
                .get_mut(play)
                .ok_or("reply without an observed play")?
                .push(index);
        }
    }
    for (index, play) in record.plays.iter().enumerate() {
        let parent = play.attempt.ok_or("play outside an attempt")?;
        let attempt = record.attempts.get(parent).ok_or("play without a parent")?;
        if play.from == attempt.reached {
            moves
                .get_mut(parent)
                .ok_or("no parent for play")?
                .push(index);
        } else {
            assert_eq!(
                attempt.remaining, 0,
                "play outside its main search position"
            );
        }
    }
    let mut tree = Tree {
        root: &go.run.root.position,
        directories: go.run.root.directories,
        depth,
        exact_scores: vec![None; record.plays.len()],
        record,
        audit,
        moves: &moves,
        replies: &replies,
        verified: vec![false; record.attempts.len()],
        drawn,
        killers: observed.killers_before.clone(),
        history: observed.history_before.clone(),
    };
    tree.killers
        .resize(usize::from(depth), KillerMoves::default());
    let previous = go
        .last
        .as_ref()
        .and_then(|(_, result)| result.variations.first())
        .map_or(&[][..], |(_, variation)| variation);
    for root in &record.roots {
        tree.root_attempt(go, root, previous)?;
    }
    assert!(
        tree.verified.into_iter().all(|verified| verified),
        "a search did not correspond to its expected play and window"
    );
    Ok(())
}

struct Tree<'a> {
    root: &'a Position,
    directories: &'static [&'static str],
    depth: u8,
    exact_scores: Vec<Option<i32>>,
    record: &'a Record,
    audit: &'a Audit,
    moves: &'a [Vec<usize>],
    replies: &'a [Vec<usize>],
    verified: Vec<bool>,
    drawn: &'a [bool],
    killers: Vec<KillerMoves>,
    history: History,
}

#[derive(Clone, Copy)]
struct Place {
    order: i32,
    score: i32,
    legal: usize,
}

#[derive(Clone, Copy)]
struct PlayedMove<'a> {
    parent: usize,
    play: usize,
    full: (i32, i32),
    narrow: bool,
    previous: &'a [Move],
}

impl Tree<'_> {
    fn entered(&mut self, index: usize) -> TestResult<Attempt> {
        let verified = self
            .verified
            .get_mut(index)
            .ok_or("missing search attempt")?;
        assert!(!*verified, "attempt replayed twice");
        *verified = true;
        self.record
            .attempts
            .get(index)
            .copied()
            .ok_or("missing search attempt".into())
    }

    fn root_attempt(
        &mut self,
        go: &Go<'_>,
        root: &crate::tests::observer::RootAttempt,
        previous: &[Move],
    ) -> TestResult {
        let index = root.index;
        let attempt = self.entered(index)?;
        let count = usize::from(go.run.requested.get()).min(go.eligible.len());
        let preferred = previous
            .first()
            .and_then(|first| go.eligible.iter().position(|movement| movement == first));
        let hint = preferred
            .is_none()
            .then_some(root.before.slot)
            .flatten()
            .and_then(|slot| slot.movement);
        let ranking = self.root_moves(
            go,
            index,
            previous,
            hint,
            RootRanking {
                places: Vec::new(),
                count,
                preferred,
                cutoff: None,
                best_returned: None,
                interrupted: false,
            },
        )?;
        Self::root_outcome(go, root, &attempt, &ranking)?;
        self.root_write(go, index, ranking.places.first())
    }

    fn root_moves(
        &mut self,
        go: &Go<'_>,
        index: usize,
        previous: &[Move],
        hint: Option<MoveKey>,
        mut ranking: RootRanking,
    ) -> TestResult<RootRanking> {
        let attempt = self
            .record
            .attempts
            .get(index)
            .ok_or("missing root attempt")?;
        let played = self.moves.get(index).ok_or("missing root plays")?;
        let ordered = self.root_order(go, hint, previous)?;
        let (floor, beta) = attempt.bounds;
        let mut cursor = 0;
        for (order, legal, movement, prior) in ordered {
            let last = ranking.last_place();
            if last.is_some_and(|place| place.order > order) {
                break;
            }
            let Some(&play) = played.get(cursor) else {
                assert_eq!(
                    attempt.outcome,
                    Some(Outcome::Interrupted),
                    "root omitted an eligible move {}",
                    move_text(movement)
                );
                ranking.interrupted = true;
                break;
            };
            self.expect_play(index, play, movement)?;
            cursor += 1;
            let alpha = ranking.alpha(legal, floor);
            let score = self.reply(PlayedMove {
                parent: index,
                play,
                full: (-beta, -alpha),
                narrow: false,
                previous: prior,
            })?;
            check_root_reply(go, attempt.remaining, movement, (alpha, beta), score)?;
            if ranking.consider(order, legal, score, (alpha, beta)) {
                break;
            }
        }
        assert_eq!(
            cursor,
            played.len(),
            "duplicate, ineligible, or post-cutoff root play"
        );
        Ok(ranking)
    }

    fn root_order<'a>(
        &self,
        go: &'a Go<'_>,
        hint: Option<MoveKey>,
        previous: &'a [Move],
    ) -> TestResult<Vec<OrderedRootMove<'a>>> {
        let order_of = |movement: Move| -> TestResult<i32> {
            if let Some(ranking) = &go.ranks {
                ranking
                    .moves
                    .get(move_text(movement).as_str())
                    .map(|&(order, _)| order)
                    .ok_or("eligible move missing from committed root ranks".into())
            } else {
                Ok(0)
            }
        };
        let mut ordered = ordered_moves(
            self.root,
            &go.eligible,
            previous,
            KillerMoves::default(),
            hint,
            MoveOrder::Root(Some(&self.history)),
        )
        .map(|(legal, movement, _, prior)| {
            Ok((
                order_of(movement)?,
                legal,
                movement,
                prior.unwrap_or_default(),
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
        ordered.sort_by_key(|&(order, ..)| Reverse(order));

        Ok(ordered)
    }

    fn root_outcome(
        go: &Go<'_>,
        root: &crate::tests::observer::RootAttempt,
        attempt: &Attempt,
        ranking: &RootRanking,
    ) -> TestResult {
        let returned = attempt.outcome.ok_or("root attempt without outcome")?;
        match returned {
            Outcome::Interrupted => {
                assert!(
                    ranking.interrupted,
                    "root interruption without a refused move"
                )
            }
            Outcome::Score(value) => {
                assert!(
                    !ranking.interrupted,
                    "root returned a score after a refusal"
                );
                match ResultKind::from_score(value, attempt.bounds) {
                    ResultKind::FailHigh => {
                        assert_eq!(
                            ranking.cutoff,
                            Some(value),
                            "no genuine root cutoff for fail-high"
                        );
                    }
                    ResultKind::FailLow => {
                        assert!(
                            ranking.cutoff.is_none() && ranking.places.is_empty(),
                            "fail-low returned above its floor"
                        );
                        assert_eq!(
                            ranking.best_returned,
                            Some(value),
                            "fail-low did not return its best observed bound"
                        );
                    }
                    ResultKind::Exact => {
                        Self::exact_root_score(go, attempt, ranking, value, root.has_variation)?
                    }
                }
            }
            Outcome::Tablebase => return Err("tablebase error in a staged root search".into()),
        }

        Ok(())
    }

    fn exact_root_score(
        go: &Go<'_>,
        attempt: &Attempt,
        ranking: &RootRanking,
        value: i32,
        has_variation: bool,
    ) -> TestResult {
        assert!(
            ranking.cutoff.is_none(),
            "exact root attempt continued after cutoff"
        );
        let first = ranking
            .places
            .first()
            .ok_or("exact root result without a searched variation")?;
        let movement = *go
            .eligible
            .get(first.legal)
            .ok_or("root ranking outside the eligible set")?;
        let expected = if go.ranks.is_some() {
            let (ranked, _) = go
                .rank_report(u8::try_from(attempt.remaining)?, movement)?
                .ok_or("missing rank report")?;
            score_value(ranked)
        } else {
            first.score
        };
        assert_eq!(
            value, expected,
            "wrong returned root score for searched moves"
        );
        assert!(has_variation, "exact attempt dropped the ranked variation");
        Ok(())
    }

    fn root_write(&self, go: &Go<'_>, index: usize, first: Option<&Place>) -> TestResult {
        if let Some((offer, entry)) = self
            .audit
            .attempts
            .get(index)
            .ok_or("missing root audit")?
            .write
        {
            let first = first.ok_or("root write without a searched variation")?;
            let movement = go
                .eligible
                .get(first.legal)
                .ok_or("root write without a legal move")?;
            let TableOffer::Search { value, bounds, .. } = offer else {
                return Err("root offered a tablebase write".into());
            };
            assert_eq!(
                value, first.score,
                "root write did not offer the selected score"
            );
            assert!(
                bounds.0 < value && value < bounds.1,
                "root write was not exact"
            );
            assert!(
                entry.movement == Some(MoveKey::from(movement)),
                "root write did not offer the selected move"
            );
        }
        Ok(())
    }

    fn expect_play(&self, parent: usize, play: usize, movement: Move) -> TestResult {
        let played = self.record.plays.get(play).ok_or("missing play")?;
        assert_eq!(played.attempt, Some(parent));
        assert_eq!(
            played.movement, movement,
            "play {play}: wrong eligible move or order"
        );
        Ok(())
    }

    fn reply(&mut self, played: PlayedMove<'_>) -> TestResult<Option<i32>> {
        let indices = self
            .replies
            .get(played.play)
            .ok_or("missing replies to a play")?;
        let draw = *self
            .drawn
            .get(played.play)
            .ok_or("no draw check for play")?;
        assert_eq!(
            indices.is_empty(),
            draw,
            "move drawn by rule must return immediately, and other moves must be searched"
        );
        let [first, rest @ ..] = indices.as_slice() else {
            return Ok(Some(0));
        };
        let extra = rest.len();
        let retry = rest.first().copied();
        let first_bounds = if played.narrow {
            (played.full.1 - 1, played.full.1)
        } else {
            played.full
        };
        let first = self.child(*first, &played, first_bounds, played.narrow)?;
        let needs_retry = played.narrow
            && first.is_some_and(|score| played.full.0 < score && score < played.full.1);
        assert_eq!(
            extra,
            usize::from(needs_retry),
            "wrong number of principal variation search retries at play {}",
            played.play
        );
        let score = if let Some(retry) = retry {
            let wider = self.child(retry, &played, played.full, true)?;
            // D190: the first sound bound established a score above the
            // parent's effective floor. A wider fail-low contradicts it.
            assert!(
                wider.is_none_or(|score| score < played.full.1),
                "play {}: wider retry contradicted the first return {first:?}: {wider:?}",
                played.play,
            );
            wider
        } else {
            first
        };
        Ok(score.map(|score| -score))
    }

    fn child(
        &mut self,
        index: usize,
        played: &PlayedMove<'_>,
        bounds: (i32, i32),
        check_bound: bool,
    ) -> TestResult<Option<i32>> {
        let attempt = self.entered(index)?;
        let parent = self
            .record
            .attempts
            .get(played.parent)
            .ok_or("missing parent attempt")?;
        assert_eq!(
            (
                attempt.parent,
                attempt.reached,
                attempt.ply,
                attempt.remaining,
                attempt.bounds
            ),
            (
                Some(played.parent),
                Reached::By(played.play),
                parent.ply + 1,
                parent.remaining - 1,
                bounds
            ),
            "play {} attempt {index}: child searched at wrong depth or effective window",
            played.play,
        );
        let played_at = self.audit.position(self.root, attempt.reached)?;
        let position = *played_at;
        if attempt.remaining > 0 {
            self.main_search(index, &attempt, &position, played.previous)?;
        }
        match attempt.outcome {
            Some(Outcome::Score(score)) => {
                if check_bound || attempt.remaining == 0 {
                    self.check_reply_score(played.play, &attempt, score)?;
                }
                Ok(Some(score))
            }
            Some(Outcome::Interrupted) => Ok(None),
            _ => Err("reply did not return a score or interruption".into()),
        }
    }

    fn check_reply_score(&mut self, play: usize, attempt: &Attempt, score: i32) -> TestResult {
        let exact = self.exact_reply(play, attempt.ply)?;
        let sound = match ResultKind::from_score(score, attempt.bounds) {
            ResultKind::Exact => score == exact,
            ResultKind::FailLow => score >= exact,
            ResultKind::FailHigh => score <= exact,
        };
        if sound {
            return Ok(());
        }
        let path = self
            .record
            .variation(play)
            .ok_or("missing reply variation")?;
        Err(format!(
            "D190 play {play}, ply {}: {} returned {score} at {:?}, independent score {exact}",
            attempt.ply,
            path.into_iter()
                .map(move_text)
                .collect::<Vec<_>>()
                .join(" "),
            attempt.bounds,
        )
        .into())
    }

    fn exact_reply(&mut self, play: usize, ply: u8) -> TestResult<i32> {
        if let Some(exact) = *self.exact_scores.get(play).ok_or("missing reply score")? {
            return Ok(exact);
        }
        let position = self.audit.position(self.root, Reached::By(play))?;
        let earlier = self.earlier_positions(play)?;
        // D128 cannot probe at the horizon. Reuse the prefix reference
        // without repeating its D137 root decision for every horizon call.
        let directories = if ply < self.depth {
            self.directories
        } else {
            super::table_rules::EMPTY
        };
        let root_score = score_prefix(directories, &earlier, position, self.depth)
            .ok_or("missing independent prefix score")?;
        let exact = if ply.is_multiple_of(2) {
            root_score
        } else {
            -root_score
        };
        *self
            .exact_scores
            .get_mut(play)
            .ok_or("missing reply score")? = Some(exact);
        Ok(exact)
    }

    fn earlier_positions(&self, play: usize) -> TestResult<Vec<Position>> {
        let mut path = Vec::new();
        let mut next = Reached::By(play);
        while let Reached::By(index) = next {
            next = self
                .record
                .plays
                .get(index)
                .ok_or("no ancestor for reply")?
                .from;
            path.push(*self.audit.position(self.root, next)?);
        }
        path.reverse();
        Ok(path)
    }

    fn main_search(
        &mut self,
        index: usize,
        attempt: &Attempt,
        position: &Position,
        previous: &[Move],
    ) -> TestResult {
        let evidence = self
            .audit
            .attempts
            .get(index)
            .ok_or("missing attempt evidence")?;
        let (hint, table_cutoff) = evidence.read.ok_or("missing table read")?;
        let played = self.moves.get(index).ok_or("missing subtree plays")?;
        let moves = position.legal_moves();
        if let Some(score) = table_cutoff {
            assert_eq!(
                attempt.outcome,
                Some(Outcome::Score(score)),
                "ignored transposition cutoff"
            );
            assert!(
                played.is_empty() && evidence.write.is_none(),
                "work after transposition cutoff"
            );
            return Ok(());
        }
        if moves.is_empty() {
            let score = if position.is_in_check() {
                i32::from(attempt.ply) - CHECKMATE
            } else {
                0
            };
            assert_eq!(
                attempt.outcome,
                Some(Outcome::Score(score)),
                "wrong terminal score"
            );
            assert!(
                played.is_empty() && evidence.write.is_none(),
                "work at a terminal position"
            );
            return Ok(());
        }
        let mut window = MainWindow::new(attempt.bounds, evidence.probe);
        if let Some((value, bound)) = window.cutoff {
            return check_tablebase_cutoff(attempt, played, evidence.write, value, bound);
        }
        self.main_moves(index, position, &moves, previous, hint, &mut window)?;
        window.check_return(attempt, evidence.write)
    }

    fn main_moves(
        &mut self,
        index: usize,
        position: &Position,
        moves: &[Move],
        previous: &[Move],
        hint: Option<MoveKey>,
        window: &mut MainWindow,
    ) -> TestResult {
        let attempt = self
            .record
            .attempts
            .get(index)
            .ok_or("missing subtree attempt")?;
        let played = self.moves.get(index).ok_or("missing subtree plays")?;
        let ply = usize::from(attempt.ply);
        let killers = self.killers.get(ply).copied().unwrap_or_default();
        let ordered = ordered_moves(
            position,
            moves,
            previous,
            killers,
            hint,
            MoveOrder::Inside(&self.history),
        );
        let mut cursor = 0;
        for (legal, movement, priority, prior) in ordered {
            let Some(&play) = played.get(cursor) else {
                window.interrupted = true;
                break;
            };
            self.expect_play(index, play, movement)?;
            let may_tie = window.best.may_tie(window.alpha, legal, priority);
            let reply_alpha = window.alpha.max(window.best.score) - i32::from(may_tie);
            let narrow = ply + attempt.remaining >= 3
                && cursor > 0
                && i64::from(window.beta) - i64::from(reply_alpha) >= 2;
            cursor += 1;
            let score = self.reply(PlayedMove {
                parent: index,
                play,
                full: (-window.beta, -reply_alpha),
                narrow,
                previous: prior.unwrap_or_default(),
            })?;
            let Some(score) = score else {
                window.interrupted = true;
                break;
            };
            if score >= window.beta {
                self.remember_cutoff(position, attempt, movement, priority)?;
                window.best.score = score;
                window.improved = Some(MoveKey::from(&movement));
                break;
            }
            let before_table = if priority == MovePriority::Table {
                priority_without_table(position, movement, prior.is_some())
            } else {
                priority
            };
            window.consider((legal, movement, priority, before_table), score, may_tie);
        }
        assert_eq!(
            cursor,
            played.len(),
            "duplicate, illegal or post-cutoff main search play"
        );
        Ok(())
    }

    fn remember_cutoff(
        &mut self,
        position: &Position,
        attempt: &Attempt,
        movement: Move,
        priority: MovePriority,
    ) -> TestResult {
        let priority = if priority == MovePriority::Table {
            capture_priority(position, movement)
        } else {
            priority
        };
        if priority.is_quiet()
            && let Some(killers) = self.killers.get_mut(usize::from(attempt.ply))
        {
            killers.remember(movement);
            self.history.remember(
                position.side_to_move(),
                movement,
                u8::try_from(attempt.remaining)?,
            );
        }
        Ok(())
    }
}

fn check_root_reply(
    go: &Go<'_>,
    depth: usize,
    movement: Move,
    bounds: (i32, i32),
    found: Option<i32>,
) -> TestResult {
    let Some(found) = found else {
        return Ok(());
    };
    let depth = u8::try_from(depth)?;
    let text = move_text(movement);
    let expected = if go.ranks.is_some() {
        score_value(go.ranked_move_score(depth, movement)?)
    } else {
        go.run
            .root
            .scores
            .get(&depth)
            .and_then(|scores| scores.get(text.as_str()))
            .ok_or("missing D35 score for eligible root move")?
            .score
    };
    let sound = match ResultKind::from_score(found, bounds) {
        ResultKind::Exact => found == expected,
        ResultKind::FailLow => found >= expected,
        ResultKind::FailHigh => found <= expected,
    };
    assert!(
        sound,
        "{} depth {depth}: root move {text} returned {found} for staged score {expected} with bounds {bounds:?}",
        go.run.name
    );
    Ok(())
}

type OrderedRootMove<'a> = (i32, usize, Move, &'a [Move]);

struct RootRanking {
    places: Vec<Place>,
    count: usize,
    preferred: Option<usize>,
    cutoff: Option<i32>,
    best_returned: Option<i32>,
    interrupted: bool,
}

impl RootRanking {
    fn last_place(&self) -> Option<&Place> {
        self.places
            .last()
            .filter(|_| self.places.len() == self.count)
    }

    fn alpha(&self, legal: usize, floor: i32) -> i32 {
        self.last_place().map_or(floor, |place| {
            let may_tie = self.preferred != Some(place.legal) && legal < place.legal;
            floor.max(place.score - i32::from(may_tie))
        })
    }

    fn consider(
        &mut self,
        order: i32,
        legal: usize,
        score: Option<i32>,
        (alpha, beta): (i32, i32),
    ) -> bool {
        let Some(score) = score else {
            self.interrupted = true;
            return true;
        };
        self.best_returned = Some(self.best_returned.map_or(score, |best| best.max(score)));
        if score >= beta {
            self.cutoff = Some(score);
            return true;
        }
        if score > alpha {
            if self
                .places
                .first()
                .is_some_and(|place| order == place.order && score > place.score)
            {
                self.preferred = None;
            }
            self.places.push(Place {
                order,
                score,
                legal,
            });
            self.places.sort_by_key(|place| {
                (
                    Reverse(place.order),
                    Reverse(place.score),
                    self.preferred != Some(place.legal),
                    place.legal,
                )
            });
            self.places.truncate(self.count);
        }
        false
    }
}

struct Incumbent {
    score: i32,
    quiet: Option<usize>,
    table: Option<(Reverse<MovePriority>, usize)>,
}

impl Incumbent {
    fn may_tie(&self, alpha: i32, legal: usize, priority: MovePriority) -> bool {
        if self.score <= alpha {
            return false;
        }
        self.quiet
            .is_some_and(|prior| priority.is_quiet() && legal < prior)
            || self
                .table
                .is_some_and(|prior| rank_for_tie(legal, priority) < prior)
    }
}

fn rank_for_tie(legal: usize, priority: MovePriority) -> (Reverse<MovePriority>, usize) {
    (
        Reverse(if priority.is_quiet() {
            MovePriority::Quiet
        } else {
            priority
        }),
        legal,
    )
}

struct MainWindow {
    alpha: i32,
    beta: i32,
    upper: Option<i32>,
    cutoff: Option<(i32, TableBound)>,
    best: Incumbent,
    improved: Option<MoveKey>,
    interrupted: bool,
}

impl MainWindow {
    fn new((alpha, beta): (i32, i32), probe: Option<(i32, TableBound)>) -> Self {
        let mut window = Self {
            alpha,
            beta,
            upper: None,
            cutoff: None,
            improved: None,
            interrupted: false,
            best: Incumbent {
                score: -i32::MAX,
                quiet: None,
                table: None,
            },
        };
        if let Some((value, bound)) = probe {
            match bound {
                TableBound::Exact => window.cutoff = probe,
                TableBound::Upper if value <= alpha => window.cutoff = probe,
                TableBound::Lower if value >= beta => window.cutoff = probe,
                TableBound::Upper => window.upper = Some(value),
                TableBound::Lower => {
                    window.alpha = alpha.max(value);
                    window.best.score = value;
                }
            }
        }
        window
    }

    fn consider(
        &mut self,
        (legal, movement, priority, before_table): (usize, Move, MovePriority, MovePriority),
        score: i32,
        may_tie: bool,
    ) {
        if score > self.best.score || (score == self.best.score && may_tie) {
            self.best = Incumbent {
                score,
                quiet: (priority > MovePriority::Quiet && priority.is_quiet()).then_some(legal),
                table: (priority == MovePriority::Table).then(|| rank_for_tie(legal, before_table)),
            };
            self.improved = (score > self.alpha).then(|| MoveKey::from(&movement));
        }
    }

    fn check_return(
        &self,
        attempt: &Attempt,
        write: Option<(TableOffer, crate::tests::observer::RootEntry)>,
    ) -> TestResult {
        if self.interrupted {
            assert_eq!(
                attempt.outcome,
                Some(Outcome::Interrupted),
                "missing legal play before a finished search"
            );
            assert!(write.is_none(), "interrupted search offered a table write");
            return Ok(());
        }
        let score = self
            .upper
            .map_or(self.best.score, |upper| self.best.score.min(upper));
        assert_eq!(
            attempt.outcome,
            Some(Outcome::Score(score)),
            "wrong main search score"
        );
        let Some((TableOffer::Search { value, bounds, .. }, offered)) = write else {
            return Err("finished subtree did not offer a search write".into());
        };
        assert_eq!(
            (value, bounds),
            (score, (self.alpha, self.beta)),
            "wrong score or effective window offered for subtree"
        );
        assert!(
            offered.movement == self.improved,
            "wrong subtree move offered to the table"
        );
        Ok(())
    }
}

fn check_tablebase_cutoff(
    attempt: &Attempt,
    played: &[usize],
    write: Option<(TableOffer, crate::tests::observer::RootEntry)>,
    value: i32,
    bound: TableBound,
) -> TestResult {
    assert!(played.is_empty(), "played moves after a tablebase cutoff");
    assert_eq!(
        attempt.outcome,
        Some(Outcome::Score(value)),
        "wrong score at a tablebase cutoff"
    );
    let Some((offer, _)) = write else {
        return Err("missing write for a tablebase cutoff".into());
    };
    assert_eq!(
        offer,
        TableOffer::Probe { value, bound },
        "wrong tablebase score or bound offered"
    );
    Ok(())
}

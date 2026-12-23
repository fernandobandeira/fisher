#![cfg(test)]
//! Records written by hand, as the observer would record a search that
//! follows the rule, so that each check of a record can be shown to accept
//! them and to reject each broken one before any candidate exists. Nothing
//! here searches: every bound and result is written out.

use rules::{Move, Position};

use super::observer::{Attempt, Event, Marks, Outcome, Play, Reached, Record};

/// A record being written, with the nodes counted so far.
pub(super) struct Trace {
    pub(super) record: Record,
    pub(super) nodes: u64,
}

impl Trace {
    pub(super) fn new() -> Self {
        Self {
            record: Record::default(),
            nodes: 0,
        }
    }

    fn marks(&self) -> Marks {
        Marks {
            plays: self.record.plays.len(),
            asks: self.record.asks,
            refusals: self.record.refusals,
            nodes: self.nodes,
            tablebase_hits: 0,
        }
    }

    fn open(&self) -> Option<usize> {
        self.record
            .attempts
            .iter()
            .rposition(|attempt| attempt.exit.is_none())
    }

    pub(super) fn ask(&mut self, refused: bool) {
        self.record.events.push(Event::Ask { refused });
        self.record.asks += 1;
        self.record.refusals += usize::from(refused);
    }

    /// Records a play of `movement` from `from` with no ask and no count.
    pub(super) fn play_alone(&mut self, from: Reached, movement: Move, hash: u64) -> usize {
        let index = self.record.plays.len();
        let depth = match from {
            Reached::Root => Some(1),
            Reached::By(place) => self
                .record
                .plays
                .get(place)
                .and_then(|play| play.depth)
                .map(|depth| depth + 1),
            Reached::Elsewhere => None,
        };
        self.record.plays.push(Play {
            movement,
            from,
            depth,
            hash,
            attempt: self.open(),
        });
        self.record.events.push(Event::Play(index));
        index
    }

    /// Asks, counts and plays `movement` from `from`, as `play_move` does.
    pub(super) fn play(&mut self, from: Reached, movement: Move, hash: u64) -> usize {
        self.ask(false);
        self.nodes += 1;
        self.play_alone(from, movement, hash)
    }

    pub(super) fn enter(
        &mut self,
        reached: Reached,
        ply: u8,
        bounds: (i32, i32),
        remaining: usize,
    ) -> usize {
        let index = self.record.attempts.len();
        let entry = self.marks();
        self.record.attempts.push(Attempt {
            parent: self.open(),
            reached,
            ply,
            bounds,
            remaining,
            entry,
            exit: None,
            outcome: None,
            origin: None,
            plies_before_reset: None,
        });
        self.record.events.push(Event::Enter(index));
        index
    }

    pub(super) fn leave(&mut self, attempt: usize, outcome: Outcome) {
        let exit = self.marks();
        if let Some(left) = self.record.attempts.get_mut(attempt) {
            left.exit = Some(exit);
            left.outcome = Some(outcome);
        }
        self.record.events.push(Event::Leave(attempt));
    }

    /// Plays `movement` from `from` and searches the position it leads to
    /// once for each `(bounds, outcome)`, playing nothing inside: a search
    /// whose replies the trace does not need.
    pub(super) fn searched(
        &mut self,
        from: Reached,
        movement: Move,
        (ply, remaining): (u8, usize),
        searches: &[((i32, i32), i32)],
    ) -> Vec<usize> {
        let play = self.play(from, movement, 0);
        searches
            .iter()
            .map(|&(bounds, value)| {
                let attempt = self.enter(Reached::By(play), ply, bounds, remaining);
                self.leave(attempt, Outcome::Score(value));
                attempt
            })
            .collect()
    }
}

/// The `number`th legal move of the starting position, for traces whose
/// checks never read which move it is.
pub(super) fn some_move(number: usize) -> Move {
    Position::starting()
        .legal_moves()
        .into_iter()
        .nth(number)
        .unwrap_or_else(|| unreachable!("the starting position has 20 moves"))
}

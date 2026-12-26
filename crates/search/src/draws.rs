use rules::Position;

pub(super) const FIFTY_MOVE_PLIES: u64 = 100;

pub(super) fn fifty_move_draw(position: &Position) -> bool {
    position.halfmove_clock() >= FIFTY_MOVE_PLIES
        && (!position.is_in_check() || !position.legal_moves().is_empty())
}

#[derive(Default)]
pub(super) struct EarlierPositions(Vec<u64>);

pub(super) enum Repetition {
    SecondAfterRoot,
    Threefold,
}

impl EarlierPositions {
    pub(super) fn new(earlier: &[Position], position: &Position) -> Self {
        let since_capture_or_pawn_move = clock_in_plies(position);
        let start = earlier.len().saturating_sub(since_capture_or_pawn_move);
        let hashes = earlier.iter().skip(start).map(Position::position_hash);
        Self(hashes.collect())
    }

    pub(super) fn is_repetition_draw(&self, position: &Position, ply: usize) -> bool {
        self.repetition(position, ply).is_some()
    }

    pub(super) fn repetition(&self, position: &Position, ply: usize) -> Option<Repetition> {
        let hash = position.position_hash();
        let mut distances = self
            .0
            .iter()
            .rev()
            .take(clock_in_plies(position))
            .zip(1..)
            .filter_map(|(&earlier, distance)| (earlier == hash).then_some(distance));

        // A match closer than ply lies strictly after the root. At the
        // root or earlier, a second match is needed for threefold repetition.
        let distance = distances.next()?;
        if distances.next().is_some() {
            Some(Repetition::Threefold)
        } else if distance < ply {
            Some(Repetition::SecondAfterRoot)
        } else {
            None
        }
    }

    pub(super) fn has_repeated(&self) -> bool {
        has_repeated(self.0.iter())
    }

    pub(super) fn has_repeated_since_reset(&self, current: &Position) -> bool {
        // The current position is already in the list, so the clock counts
        // the positions before it, including the position after the reset.
        let span = clock_in_plies(current).saturating_add(1);
        has_repeated(self.0.iter().rev().take(span))
    }

    pub(super) fn push(&mut self, position: &Position) {
        self.0.push(position.position_hash());
    }

    pub(super) fn pop(&mut self) {
        let _hash = self.0.pop();
    }

    #[cfg(test)]
    pub(super) fn hashes(&self) -> Vec<u64> {
        self.0.clone()
    }
}

fn has_repeated<'a>(mut positions: impl ExactSizeIterator<Item = &'a u64>) -> bool {
    let mut seen = std::collections::HashSet::with_capacity(positions.len());
    positions.any(|hash| !seen.insert(hash))
}

fn clock_in_plies(position: &Position) -> usize {
    usize::try_from(position.halfmove_clock()).unwrap_or(usize::MAX)
}

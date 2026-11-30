use rules::Position;

pub(super) const FIFTY_MOVE_PLIES: u64 = 100;

pub(super) fn fifty_move_draw(position: &Position) -> bool {
    position.halfmove_clock() >= FIFTY_MOVE_PLIES
        && (!position.is_in_check() || !position.legal_moves().is_empty())
}

pub(super) struct EarlierPositions(Vec<u64>);

impl EarlierPositions {
    pub(super) fn new(earlier: &[Position], position: &Position) -> Self {
        let since_capture_or_pawn_move = clock_in_plies(position);
        let start = earlier.len().saturating_sub(since_capture_or_pawn_move);
        let hashes = earlier.iter().skip(start).map(Position::position_hash);
        Self(hashes.collect())
    }

    pub(super) fn is_third_occurrence(&self, position: &Position) -> bool {
        let hash = position.position_hash();
        self.0
            .iter()
            .rev()
            .take(clock_in_plies(position))
            .filter(|&&earlier| earlier == hash)
            .nth(1)
            .is_some()
    }

    pub(super) fn push(&mut self, position: &Position) {
        self.0.push(position.position_hash());
    }

    pub(super) fn pop(&mut self) {
        let _hash = self.0.pop();
    }
}

fn clock_in_plies(position: &Position) -> usize {
    usize::try_from(position.halfmove_clock()).unwrap_or(usize::MAX)
}

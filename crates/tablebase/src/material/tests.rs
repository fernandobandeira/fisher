#![cfg(test)]

use rules::Position;

use super::{BLACK_PAWN, Board, WHITE_PAWN};

#[test]
fn occupied_squares_end_after_the_last_set_bit() -> Result<(), Box<dyn std::error::Error>> {
    let position = Position::from_fen("4k3/7p/8/8/8/8/P3P3/4K3 w - - 0 1")?;
    let board = Board::new(&position);
    // Bound the test as well, so a non-terminating producer fails the assertion.
    assert_eq!(
        board
            .squares(WHITE_PAWN, false, 0)
            .take(65)
            .collect::<Vec<_>>(),
        [8, 12]
    );
    assert_eq!(
        board
            .squares(BLACK_PAWN, true, 56)
            .take(65)
            .collect::<Vec<_>>(),
        [48, 52]
    );
    Ok(())
}

#![cfg(test)]

use shakmaty::{CastlingMode, Chess, Position as _, fen::Fen};

use crate::Position;

#[test]
fn halfmove_clock_reads_nonzero_fen_value() {
    let fen = "4k3/8/8/8/8/8/8/4K3 w - - 99 101";
    let reference = fen
        .parse::<Fen>()
        .unwrap()
        .into_position::<Chess>(CastlingMode::Standard)
        .unwrap();
    let position = Position::from_fen(fen).unwrap();

    assert_eq!(position.halfmove_clock(), u64::from(reference.halfmoves()));
}

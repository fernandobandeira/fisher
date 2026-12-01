#![cfg(test)]

use super::{Position, Tablebase, Wdl, is_capture, resolve_wdl};

const TABLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-data/syzygy");

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn recapture_result_is_from_the_capturing_side() -> TestResult {
    let tables = Tablebase::open(&[TABLES])?;
    // random-5:452 is a win with DTZ 1. Kxe5 is its only zeroing move.
    let position = Position::from_fen("8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1")?;
    let captures: Vec<_> = position
        .legal_moves()
        .into_iter()
        .filter(|&movement| is_capture(&position, movement))
        .collect();
    let [capture] = captures.as_slice() else {
        return Err("expected only Kxe5".into());
    };
    // White can recapture the knight, but the position is still lost.
    assert_eq!(tables.capture_wdl(&capture.play(), -2, 3)?, Some(-2));
    Ok(())
}

#[test]
fn en_passant_does_not_supersede_an_equal_capture() -> TestResult {
    let tables = Tablebase::open(&[TABLES])?;
    // random-5:1171 is a draw. Both exf6 en passant and Kxf5 preserve it.
    let position = Position::from_fen("8/7k/8/3pPp2/5K2/8/8/8 w - f6 0 1")?;
    let moves = position.legal_moves();
    let mut captures = Vec::new();
    let mut en_passant = Vec::new();
    for &movement in &moves {
        if is_capture(&position, movement) {
            let child = movement.play();
            let result = tables.probe_wdl(&child)?;
            if Some(movement.to()) == position.en_passant_square() {
                en_passant.push(result);
            } else {
                captures.push(result);
            }
        }
    }
    assert_eq!(captures, [Some(Wdl::Draw)]);
    assert_eq!(en_passant, [Some(Wdl::Draw)]);
    // Fathom's WDL probe gives priority to en passant only if it beats the
    // ordinary capture. A tie here leaves the zeroing flag clear.
    let result = resolve_wdl(0, 0, -2, &position, &moves);
    assert_eq!(result.value, 0);
    assert!(!result.zeroing);
    Ok(())
}

#[test]
fn optional_losing_en_passant_does_not_displace_a_draw() -> TestResult {
    // random-4:1160 is a draw with legal moves besides en passant. Supply
    // a losing en passant score to exercise the forced-capture condition.
    let position = Position::from_fen("8/8/6k1/8/2pP4/8/8/5K2 b - d3 0 1")?;
    let moves = position.legal_moves();
    let result = resolve_wdl(-3, -2, 0, &position, &moves);
    assert_eq!(result.value, 0);
    assert!(!result.zeroing);
    Ok(())
}

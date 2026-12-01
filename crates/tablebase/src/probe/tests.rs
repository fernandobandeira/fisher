#![cfg(test)]

use super::{Position, Tablebase, Wdl, is_capture, resolve_wdl};
use crate::tests::TempDirectory;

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
    let result = resolve_wdl(0, Some(0), -2, false);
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
    assert!(
        moves
            .iter()
            .any(|&movement| !is_capture(&position, movement))
    );
    let result = resolve_wdl(-3, Some(-2), 0, false);
    assert_eq!(result.value, 0);
    assert!(!result.zeroing);
    Ok(())
}

#[test]
fn en_passant_resolution_distinguishes_stalemate_improvement_and_ties() {
    // Fathom's probe gives the best capture priority only when it improves
    // the result, except after a stalemate without the en passant right.
    for (captures, ep, table, only_ep, expected) in [
        (-3, Some(-2), 0, true, (-2, true)),
        (-3, Some(-2), -1, true, (-1, false)),
        (-3, Some(-1), -2, false, (-1, true)),
        (-3, Some(0), 0, false, (0, false)),
        (-3, None, 0, true, (0, false)),
        (1, None, 1, false, (1, true)),
        (-1, None, -2, false, (-1, false)),
        (1, None, 2, false, (2, false)),
        (0, None, -1, false, (0, false)),
    ] {
        let result = resolve_wdl(captures, ep, table, only_ep);
        assert_eq!(
            (result.value, result.zeroing),
            expected,
            "{captures}, {ep:?}, {table}"
        );
    }
}

fn with_tables(name: &str, check: impl FnOnce(&std::path::Path) -> TestResult) -> TestResult {
    let folder = TempDirectory::new(name)?;
    check(folder.path())
}

fn write_constant_wdl(
    folder: &std::path::Path,
    name: &str,
    pieces: &[u8],
    values: [u8; 2],
) -> std::io::Result<()> {
    let flags = u8::try_from(pieces.len()).map_err(std::io::Error::other)? << 4 | 1;
    let mut bytes = vec![0x71, 0xe8, 0x23, 0x5d, flags, 0];
    bytes.extend(pieces.iter().map(|piece| piece | (piece << 4)));
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    bytes.extend([0x80, values[0], 0x80, values[1]]);
    bytes.resize(80, 0);
    std::fs::write(folder.join(format!("{name}.rtbw")), bytes)
}

#[test]
fn ordinary_drawing_capture_stays_distinct_from_en_passant() -> TestResult {
    with_tables("drawing-capture", |folder| {
        write_constant_wdl(folder, "KQvKBN", &[6, 14, 5, 10, 11], [0, 4])?;
        write_constant_wdl(folder, "KQvKB", &[6, 14, 5, 11], [0, 2])?;
        write_constant_wdl(folder, "KQvKN", &[6, 14, 5, 10], [0, 2])?;
        let tables = Tablebase::open(&[folder, std::path::Path::new(TABLES)])?;
        let position = Position::from_fen("8/8/4k3/3n4/2bQ4/8/8/K7 w - - 0 1")?;
        let result = tables
            .wdl(&position, &super::Board::new(&position))?
            .ok_or("missing WDL")?;
        assert_eq!(result.value, 0);
        assert!(!result.zeroing);
        Ok(())
    })
}

#[test]
fn capture_windows_cut_off_without_reading_unneeded_tables() -> TestResult {
    with_tables("capture-window", |folder| {
        let position = Position::from_fen("8/8/4k3/3n4/2bQ4/8/8/K7 w - - 0 1")?;
        write_constant_wdl(folder, "KQvKBN", &[6, 14, 5, 10, 11], [2, 2])?;
        write_constant_wdl(folder, "KQvKN", &[6, 14, 5, 10], [3, 1])?;
        // Qxc4 wins under the fixture's WDL. After Qxd5, ...Kxd5
        // draws (KBvK), so Black already exceeds the updated beta of -1.
        std::fs::write(folder.join("KQvKB.rtbw"), [0; 80])?;
        let tables = Tablebase::open(&[folder, std::path::Path::new(TABLES)])?;
        let moves = position.legal_moves();
        let capture = |target| {
            moves
                .iter()
                .copied()
                .find(|&movement| {
                    is_capture(&position, movement) && movement.to().to_string() == target
                })
                .ok_or("expected queen capture")
        };
        let ordered = [capture("c4")?, capture("d5")?];
        let result = tables
            .wdl_with_moves(&position, &super::Board::new(&position), || {
                ordered.to_vec()
            })?
            .ok_or("missing WDL")?;
        assert_eq!(result.value, 1);
        assert_eq!(
            tables.capture_wdl_with_moves(&position, -2, 1, || ordered.to_vec())?,
            Some(1)
        );
        assert_eq!(
            tables.capture_wdl_with_moves(&position, -2, 2, || ordered.to_vec())?,
            Some(1)
        );
        Ok(())
    })
}

#[test]
fn recapture_window_negates_and_exchanges_both_bounds() -> TestResult {
    let position = Position::from_fen("8/8/4k3/3n4/3Q4/8/8/K7 w - - 0 1")?;
    // Qxd5+ Kxd5 leaves bare kings, so the draw must not exceed a child
    // beta of 2 or inherit a positive child alpha.
    with_tables("recapture-window", |folder| {
        write_constant_wdl(folder, "KQvKN", &[6, 14, 5, 10], [0, 4])?;
        write_constant_wdl(folder, "KQvK", &[6, 14, 5], [4, 0])?;
        let tables = Tablebase::open(&[folder])?;
        assert_eq!(tables.capture_wdl(&position, -2, 2)?, Some(0));

        std::fs::write(folder.join("KQvK.rtbw"), [0; 80])?;
        let tables = Tablebase::open(&[folder, std::path::Path::new(TABLES)])?;
        let error = tables
            .capture_wdl(&position, -2, 2)
            .err()
            .ok_or("incorrect recapture cutoff")?;
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(
            error
                .to_string()
                .ends_with("KQvK.rtbw has a bad magic number")
        );
        Ok(())
    })
}

#[test]
fn dtz_base_and_wdl_cover_all_five_outcomes() -> TestResult {
    // Fathom's WdlToDtz order, including the 100-ply offset for cursed results.
    for (value, outcome, distance) in [
        (-2, Wdl::Loss, -1),
        (-1, Wdl::BlessedLoss, -101),
        (0, Wdl::Draw, 0),
        (1, Wdl::CursedWin, 101),
        (2, Wdl::Win, 1),
    ] {
        assert_eq!(Wdl::from_value(value)?, outcome);
        assert_eq!(super::base_dtz(value), distance);
    }
    Ok(())
}

#[test]
fn other_side_dtz_gives_one_only_to_checkmate() -> TestResult {
    let position = Position::from_fen("7k/4Q3/5K2/8/8/8/8/8 w - - 0 1")?;
    // Fathom c9c6fef0dddc05d2e242c183acf5833149ab676d, src/tbprobe.c probe_dtz.
    // Black's DTZ is -1 minus the mapped plies. For each move in isolation,
    // the loop negates that DTZ and adds one, except that Qg7's checkmate
    // keeps the value 1 when the child DTZ is -1. Qf7 stalemates and Qe8 checks.
    for (plies, expected) in [(0, [1, 2, 2]), (1, [3, 3, 3])] {
        with_tables("mate", |folder| {
            write_constant_wdl(folder, "KQvK", &[6, 14, 5], [4, 0])?;
            let mut bytes = vec![0xd7, 0x66, 0x0c, 0xa5, 0x31, 0, 6, 14, 5, 0];
            bytes.extend([0x8b, 0, 1, 0, 1, plies, 1, 0, 1, 0]);
            bytes.resize(80, 0);
            std::fs::write(folder.join("KQvK.rtbz"), bytes)?;
            let tables = Tablebase::open(&[folder])?;
            let board = super::Board::new(&position);
            let entry = tables.dtz.get(&board.material.key()).ok_or("missing DTZ")?;
            for (target, expected) in ["g7", "f7", "e8"].into_iter().zip(expected) {
                let movement = position
                    .legal_moves()
                    .into_iter()
                    .find(|movement| movement.to().to_string() == target)
                    .ok_or("expected queen move")?;
                assert_eq!(
                    tables.dtz_other_side(&position, &[movement], entry, 1)?,
                    Some(expected),
                    "{target}, mapped plies {plies}"
                );
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn losing_en_passant_overrides_the_draw_only_if_it_is_the_only_move() -> TestResult {
    with_tables("forced-ep", |folder| {
        // Fathom lays out four leading pawn files, each with two sides to
        // move. Both materials have a second pawn group, ordered second.
        for (name, pieces, values) in [
            ("KPvKBPP", &[1u8, 9, 9, 6, 14, 11][..], [2, 2]),
            ("KPvKBP", &[1u8, 9, 6, 14, 11][..], [0, 4]),
        ] {
            let flags = u8::try_from(pieces.len())? << 4 | 3;
            let mut bytes = vec![0x71, 0xe8, 0x23, 0x5d, flags];
            for _ in 0..4 {
                bytes.extend([0, 0x11]);
                bytes.extend(pieces.iter().map(|piece| piece | (piece << 4)));
            }
            bytes.resize(bytes.len().next_multiple_of(2), 0);
            for _ in 0..4 {
                bytes.extend([0x80, values[0], 0x80, values[1]]);
            }
            bytes.resize(80, 0);
            std::fs::write(folder.join(format!("{name}.rtbw")), bytes)?;
        }
        let tables = Tablebase::open(&[folder])?;
        // ...d5 gives White an en passant move. Bb3 also covers a2,
        // leaving no king move. From b5 it leaves a2 available.
        for (fen, expected) in [
            ("8/8/4p3/3pP3/8/1b6/2k5/K7 w - d6 0 1", Wdl::Loss),
            ("8/8/4p3/1b1pP3/8/8/2k5/K7 w - d6 0 1", Wdl::Draw),
        ] {
            let position = Position::from_fen(fen)?;
            assert_eq!(tables.probe_wdl(&position)?, Some(expected), "{fen}");
        }
        Ok(())
    })
}

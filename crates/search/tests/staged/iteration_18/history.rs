#![cfg(test)]
#![expect(
    clippy::indexing_slicing,
    reason = "a missing field in the frozen cutoff TSV fails the test"
)]

use std::collections::BTreeMap;

use rules::{Move, Position};

use super::predicate::{CUTOFF, cases};

pub(super) fn move_named(position: &Position, word: &str) -> Move {
    use rules::{Promotion, Square};
    let (from, rest) = word.split_at_checked(2).unwrap();
    let (to, promotion) = rest.split_at_checked(2).unwrap();
    let promotion = match promotion {
        "" => None,
        "q" => Some(Promotion::Queen),
        "r" => Some(Promotion::Rook),
        "b" => Some(Promotion::Bishop),
        "n" => Some(Promotion::Knight),
        _ => unreachable!("invalid promotion in {word}"),
    };
    position
        .legal_move(
            Square::parse(from).unwrap(),
            Square::parse(to).unwrap(),
            promotion,
        )
        .unwrap_or_else(|| unreachable!("missing legal move {word} at {}", position.to_fen()))
}

pub(super) fn history(case: &BTreeMap<&str, &str>, position: &Position) -> Vec<Position> {
    let Some(start) = case.get("start").filter(|&&fen| fen != "-") else {
        return Vec::new();
    };
    let mut before = Position::from_fen(start).unwrap();
    let mut earlier = Vec::new();
    for word in case["earlier-moves"].split_ascii_whitespace() {
        let next = before.play(move_named(&before, word)).unwrap();
        earlier.push(before);
        before = next;
    }
    assert!(
        matches_staged_position(&before, &position.to_fen()),
        "{case:?}: {}",
        before.to_fen()
    );
    earlier
}

// Replay retains the position returned by play, including its raw target. The
// staged FENs use a target only when an en passant capture is legal.
pub(super) fn matches_staged_position(played: &Position, staged: &str) -> bool {
    let actual = played.to_fen();
    if played.en_passant_square().is_some() {
        return actual == staged;
    }
    actual
        .split(' ')
        .enumerate()
        .map(|(index, word)| if index == 3 { "-" } else { word })
        .eq(staged.split(' '))
}

#[test]
fn replays_all_staged_predecessor_histories() {
    let mut count = 0;
    for case in cases(CUTOFF).filter(|case| case["start"] != "-") {
        let reached = Position::from_fen(case["fen"]).unwrap();
        let earlier = history(&case, &reached);
        assert_eq!(
            earlier.len(),
            case["earlier-moves"].split_ascii_whitespace().count()
        );
        let last = earlier.last().unwrap();
        let movement = move_named(
            last,
            case["earlier-moves"]
                .split_ascii_whitespace()
                .last()
                .unwrap(),
        );
        let played = last.play(movement).unwrap();
        let differs = played.to_fen() != case["fen"];
        assert_eq!(
            differs,
            case["id"].starts_with("pawn-root-reached"),
            "{case:?}"
        );
        let wrong_clock = format!(
            "{} {}",
            case["fen"].rsplit_once(' ').unwrap().0,
            reached
                .to_fen()
                .rsplit_once(' ')
                .unwrap()
                .1
                .parse::<u32>()
                .unwrap()
                + 1
        );
        assert!(!matches_staged_position(&played, &wrong_clock));
        count += 1;
    }
    assert_eq!(count, 10);
}

#[test]
fn replay_preserves_a_capturable_en_passant_target() {
    let entry = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/null-move/positions.tsv"
    ))
    .lines()
    .find(|entry| entry.starts_with("ep-legal	"))
    .unwrap();
    let fen = entry.split('\t').nth(2).unwrap();
    let position = Position::from_fen(fen).unwrap();
    let target = position.en_passant_square().unwrap().to_string();
    assert!(matches_staged_position(&position, fen));
    assert!(!matches_staged_position(
        &position,
        &fen.replace(&format!(" {target} "), " - ")
    ));
}

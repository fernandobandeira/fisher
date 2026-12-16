#![cfg(test)]

use rules::Promotion;

use super::{TestResult, check_moves, eligible, move_text, observed_moves};
use crate::tests::draws::game_after;

#[test]
fn quiescence_plays_losing_captures_at_the_end_of_the_capture_group() -> TestResult {
    let cases = eligible()?;
    for (name, in_check) in [
        ("quiescence-search", false),
        ("quiescence-search-in-check", true),
    ] {
        let case = cases
            .get(name)
            .ok_or_else(|| format!("missing {name} case"))?;
        let (_, position) = game_after(case.site.fen, case.site.path)?;
        assert_eq!(position.is_in_check(), in_check, "{name}");
        let played = observed_moves(case.site)?;
        check_moves(case, &played);
        let mut groups = Vec::new();
        for movement in played {
            let text = move_text(movement);
            let expected = case
                .moves
                .iter()
                .find(|expected| expected.movement == text)
                .ok_or_else(|| format!("{name}: unexpected move {text}"))?;
            // A promotion on an empty square is eligible without an exchange value.
            let group = match expected.value {
                Some(value) => u8::from(value < 0),
                None if movement.promotion() == Some(Promotion::Queen) => 0,
                None if in_check => 2,
                None => return Err(format!("{name}: played the quiet move {text}").into()),
            };
            groups.push(group);
        }
        assert!(
            groups.is_sorted(),
            "{name}: expected captures and queen promotions, then losing captures, then quiet evasions; got {groups:?}"
        );
    }
    Ok(())
}

#![cfg(test)]

use rules::Promotion;

use super::{Eligible, TestResult, check_moves, eligible, move_text, observed_moves};
use crate::tests::draws::game_after;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Group {
    NonLosing,
    Losing,
    QuietEvasion,
}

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
        let _groups = check_order(case, in_check)?;
    }
    Ok(())
}

#[test]
fn quiescence_orders_both_captures_before_a_quiet_evasion() -> TestResult {
    let cases = eligible()?;
    let case = cases
        .get("two-captures-in-check")
        .ok_or("missing two-captures-in-check case")?;
    assert!(
        case.moves
            .iter()
            .any(|movement| movement.value.is_some_and(|value| value > 0)),
        "the staged evasions must include a winning capture"
    );
    assert_eq!(
        check_order(case, true)?,
        [Group::NonLosing, Group::Losing, Group::QuietEvasion],
        "expected a winning capture, a losing capture and a quiet evasion"
    );
    Ok(())
}

fn check_order(case: &Eligible<'_>, in_check: bool) -> TestResult<Vec<Group>> {
    let name = case.site.name;
    let (earlier, position) = game_after(case.site.fen, case.site.path)?;
    assert_eq!(position.is_in_check(), in_check, "{name}");
    assert_eq!(
        earlier.len(),
        usize::from(case.site.depth),
        "{name}: the staged position is at the horizon"
    );
    let played = observed_moves(case.site)?;
    check_moves(case, &played);
    let groups = played
        .iter()
        .map(|movement| {
            let text = move_text(*movement);
            let expected = case
                .moves
                .iter()
                .find(|expected| expected.movement == text)
                .ok_or_else(|| format!("{name}: unexpected move {text}"))?;
            // A promotion on an empty square is eligible without an exchange value.
            match expected.value {
                Some(value) if value < 0 => Ok(Group::Losing),
                Some(_) => Ok(Group::NonLosing),
                None if movement.promotion() == Some(Promotion::Queen) => Ok(Group::NonLosing),
                None if in_check => Ok(Group::QuietEvasion),
                None => Err(format!("{name}: played the quiet move {text}").into()),
            }
        })
        .collect::<TestResult<Vec<_>>>()?;
    assert!(
        groups.is_sorted(),
        "{name}: expected non-losing captures and queen promotions, then losing captures, then quiet evasions; played {:?} as {groups:?}",
        played.into_iter().map(move_text).collect::<Vec<_>>()
    );
    Ok(groups)
}

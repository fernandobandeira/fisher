#![cfg(test)]

use rules::{Move, Position};

use super::{StagedMove, TestResult, alone, capture_class, eligible, move_text, tsv_fields};
use crate::tests::draws::game_after;

const CHOSEN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/static-exchange-evaluation/chosen.tsv"
));
const PUBLISHED: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/static-exchange-evaluation/published.tsv"
));

fn compare(
    position: &Position,
    case: &str,
    capture: &str,
    expected: i32,
    mismatches: &mut Vec<String>,
) -> TestResult {
    let movement: Move = position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == capture)
        .ok_or_else(|| format!("{case}: {capture} is not legal in {}", position.to_fen()))?;
    let actual = super::exchange_value(position, movement);
    if expected != actual {
        mismatches.push(format!(
            "{case} {capture}: expected {expected}, search gives {actual}"
        ));
    }
    Ok(())
}

fn compare_at_site(
    fen: &str,
    path: &str,
    name: &str,
    moves: &[StagedMove<'_>],
    mismatches: &mut Vec<String>,
) -> TestResult {
    let (_, position) = game_after(fen, path)?;
    for &StagedMove {
        movement, value, ..
    } in moves
    {
        if let Some(value) = value {
            compare(&position, name, movement, value, mismatches)?;
        }
    }
    Ok(())
}

#[test]
fn the_exchange_value_agrees_with_each_staged_capture() -> TestResult {
    let mut mismatches = Vec::new();
    for (file, data) in [("chosen.tsv", CHOSEN), ("published.tsv", PUBLISHED)] {
        for fields in tsv_fields(data) {
            let [name, fen, capture, value, class, _exchanges] = fields?;
            let case = format!("{file} {name}");
            let value = value.parse()?;
            assert_eq!(capture_class(value), class, "{case} {capture}");
            compare(
                &Position::from_fen(fen)?,
                &case,
                capture,
                value,
                &mut mismatches,
            )?;
        }
    }
    for (site, capture) in alone()? {
        compare_at_site(site.fen, site.path, site.name, &[capture], &mut mismatches)?;
    }
    for case in eligible()?.values() {
        let site = case.site;
        compare_at_site(site.fen, site.path, site.name, &case.moves, &mut mismatches)?;
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    Ok(())
}

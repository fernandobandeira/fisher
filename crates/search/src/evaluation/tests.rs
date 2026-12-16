#![cfg(test)]

use super::pesto::{BISHOP, KING, KNIGHT, MAX_GAME_PHASE, PAWN, QUEEN, ROOK};

/// Some entries are rarely used. Compare all the built-in data with the
/// published values staged in pesto.tsv, independently of which positions
/// the evaluation tests reach.
#[test]
fn built_in_values_match_the_published_tables() {
    let mut actual = vec![format!("maximum\t{MAX_GAME_PHASE}")];
    for (kind, values) in [
        ("pawn", &PAWN),
        ("knight", &KNIGHT),
        ("bishop", &BISHOP),
        ("rook", &ROOK),
        ("queen", &QUEEN),
        ("king", &KING),
    ] {
        actual.push(format!("weight\t{kind}\t{}", values.game_phase_weight));
        for (phase, value, table) in [
            ("opening", values.opening_value, &values.opening_table),
            ("endgame", values.endgame_value, &values.endgame_table),
        ] {
            actual.push(format!("value\t{phase}\t{kind}\t{value}"));
            for (ranks_above, rank_values) in table.as_chunks::<8>().0.iter().enumerate() {
                let rank = 8 - ranks_above;
                let entries = rank_values.map(|entry| entry.to_string()).join("\t");
                actual.push(format!("table\t{phase}\t{kind}\t{rank}\t{entries}"));
            }
        }
    }
    let mut expected: Vec<_> =
        include_str!("../../../../verification/expectations/piece-square-tables/pesto.tsv")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual, expected);
    }
}

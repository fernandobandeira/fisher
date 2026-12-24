#![cfg(test)]

use crate::Position;

const POSITIONS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/null-move/positions.tsv"
));

#[test]
fn after_a_null_move_keeps_the_staged_position_and_fresh_hash() {
    for entry in POSITIONS
        .lines()
        .filter(|line| !line.starts_with('#'))
        .skip(1)
    {
        let [id, _, before, after] = entry.split('\t').collect::<Vec<_>>()[..] else {
            unreachable!("invalid null-move entry: {entry}");
        };
        let before = Position::from_fen(before).unwrap();
        let original = before.to_fen();
        let hash = before.position_hash();
        let actual = before.after_null_move();
        assert_eq!(before.to_fen(), original, "{id}");
        assert_eq!(before.position_hash(), hash, "{id}");
        if after == "rejected" {
            assert!(actual.is_none(), "{id}");
        } else {
            let actual = actual.expect("staged position permits a null move");
            assert_eq!(actual.to_fen(), after, "{id}");
            let rebuilt = Position::from_fen(after).unwrap();
            assert_eq!(actual.position_hash(), rebuilt.position_hash(), "{id}");
        }
    }
}

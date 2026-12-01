#![cfg(test)]

use super::{Material, king_index, pawn_index};

#[test]
fn pawn_group_ranks_three_pawns() -> std::io::Result<()> {
    // A2 leads the file. The B2 and C2 twist values are 35 and 23
    // in Fathom. Their combination rank is C(35, 2) + C(23, 1).
    let index = pawn_index(&mut [10, 9, 8], 2, 0, 3)?;
    assert_eq!(index, 618);
    Ok(())
}

#[test]
fn leading_pawn_color_uses_the_smaller_nonempty_group() -> Result<(), &'static str> {
    for (name, expected) in [
        ("KPPPvKPP", (2, 3)),
        ("KPPvKPPP", (2, 3)),
        ("KPPPvK", (3, 0)),
        ("KvKPPP", (3, 0)),
        ("KPvKP", (1, 1)),
    ] {
        assert_eq!(
            Material::from_name(name)
                .ok_or("invalid table name")?
                .pawn_counts(),
            expected
        );
    }
    Ok(())
}

#[test]
fn adjacent_kings_have_no_index() {
    assert!(king_index(0, 1).is_err());
}

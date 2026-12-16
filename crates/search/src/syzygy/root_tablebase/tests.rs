#![cfg(test)]

use super::*;
use crate::tests::with_probe_timeout;

const COMMITTED: &[&str] = &[concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy"
)];

#[test]
fn zeroing_moves_and_wdl_ranks_reverse_the_childs_result() {
    // Fathom and Pyrrhic give these WDL ranks and DTZ offsets. D128
    // fixes the scores at a draw, a cursed win and a blessed loss.
    for (child, dtz, rank, score) in [
        (Wdl::Win, -1, -262_144, -20_000),
        (Wdl::CursedWin, -101, -262_043, -1),
        (Wdl::Draw, 0, 0, 0),
        (Wdl::BlessedLoss, 101, 262_043, 1),
        (Wdl::Loss, 1, 262_144, 20_000),
    ] {
        assert_eq!(dtz_from_wdl(child), dtz);
        let actual = rank_wdl(child, true);
        assert_eq!((actual.order, actual.score), (rank, score));
    }
}

#[test]
fn near_the_fifty_move_limit_the_score_uses_dtz_and_the_clock() {
    // random-4:918@98, d5d6 and f2g3, are both losses.
    // Stockfish 19 reports cp -20000 even for f2g3, which lands on 100.
    for (dtz, clock, rank, score) in [
        (-1, 98, -131_072 + 99, -20_000),
        (-2, 98, -131_072 + 100, -20_000),
        // random-5:659@97 e7f8 lands on 100 on the winning side.
        (3, 97, 130_972, 20_000),
        // The DTZ ranks for these two moves from random-5:1221 are staged
        // in root-moves.tsv. D128 gives a cursed win one centipawn.
        (122, 0, 130_950, 1),
        // random-5:1229 g4h4 is a blessed loss.
        (-123, 0, -130_949, -1),
    ] {
        let actual = DtzRanking {
            clock,
            repeated: false,
            distance_breaks_ties: false,
            fifty_move_rule: true,
        }
        .rank(dtz);
        assert_eq!((actual.order, actual.score), (rank, score));
    }
}

#[test]
fn a_quiet_checkmate_has_dtz_one() -> Result<(), Box<dyn std::error::Error>> {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        // python-chess gives -1 for the checkmated side after Qg7.
        let checkmate = Position::from_fen("7k/6Q1/5K2/8/8/8/8/8 b - - 1 1")?;
        assert_eq!(dtz_from_root(&tables, &checkmate)?, Some(1));
        Ok(())
    })
}

#[test]
fn a_quiet_non_mate_counts_the_extra_ply_in_dtz() -> Result<(), Box<dyn std::error::Error>> {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        // After a7b8 in random-4:138, root-moves.tsv gives child DTZ -1 and root DTZ 2.
        let child = Position::from_fen("1K6/1Pp5/8/8/7k/8/8/8 b - - 1 1")?;
        assert_eq!(dtz_from_root(&tables, &child)?, Some(2));
        Ok(())
    })
}

#[test]
fn a_stalemating_move_at_a_tablebase_root_is_a_draw() -> Result<(), Box<dyn std::error::Error>> {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        let root = Position::from_fen("7k/4Q3/6K1/8/8/8/8/8 w - - 0 1")?;
        let (index, movement) = root
            .legal_moves()
            .into_iter()
            .enumerate()
            .find(|(_, movement)| {
                movement.from().to_string() == "e7" && movement.to().to_string() == "f7"
            })
            .ok_or("missing Qf7")?;

        let earlier = EarlierPositions::new(&[], &root);
        let probing = Probing::new(&tables, crate::TablebaseProbing::default());
        let ranked = rank_moves(probing, &root, &[], &earlier)?.ok_or("unranked root")?;
        // Qf7 covers g8. The white king covers g7 and h7. Black has
        // no legal move and is not in check, so D151 scores a draw.
        assert_eq!(ranked.ranks.get(index).ok_or("Qf7 has no rank")?.score, 0);
        let child = root.play(movement).ok_or("expected legal Qf7")?;
        assert!(!is_checkmate(&child), "Qf7 is stalemate");
        Ok(())
    })
}

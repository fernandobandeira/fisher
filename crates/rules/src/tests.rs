#![cfg(test)]

use shakmaty::{CastlingMode, Chess, Position as _, fen::Fen};

use crate::{Position, Promotion, Square};

#[test]
fn halfmove_clock_reads_nonzero_fen_value() {
    let fen = "4k3/8/8/8/8/8/8/4K3 w - - 99 101";
    let reference = fen
        .parse::<Fen>()
        .unwrap()
        .into_position::<Chess>(CastlingMode::Standard)
        .unwrap();
    let position = Position::from_fen(fen).unwrap();

    assert_eq!(position.halfmove_clock(), u64::from(reference.halfmoves()));
}

thread_local! {
    pub(super) static POSITIONS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn only_playing_a_move_builds_a_position() {
    let mut positions = 0;
    let mut plays = 0;
    for (name, position) in staged_positions() {
        positions += 1;
        plays += assert_builds_only_on_play(&position, name);
    }
    assert_eq!((positions, plays), (380, 9_883));
}

#[test]
fn every_move_lookup_agrees_with_the_list() {
    let promotions = [
        None,
        Some(Promotion::Queen),
        Some(Promotion::Rook),
        Some(Promotion::Bishop),
        Some(Promotion::Knight),
    ];
    for (name, position) in staged_positions() {
        let listed = position.legal_moves();
        for from in Square::all() {
            for to in Square::all() {
                for promotion in promotions {
                    let expected = listed.iter().copied().find(|movement| {
                        (movement.from(), movement.to(), movement.promotion())
                            == (from, to, promotion)
                    });
                    assert_eq!(
                        position.legal_move(from, to, promotion),
                        expected,
                        "{name}: {from}{to} {promotion:?}"
                    );
                }
            }
        }
    }
}

fn staged_positions() -> impl Iterator<Item = (&'static str, Position)> {
    include_str!("../../../verification/expectations/legal-move-order/moves.tsv")
        .lines()
        .filter_map(|line| {
            let mut fields = line.strip_prefix("position\t")?.split('\t');
            let name = fields.next().unwrap();
            let position = Position::from_fen(fields.next().unwrap()).unwrap();
            Some((name, position))
        })
}

#[test]
fn refusing_a_move_that_exposes_the_king_builds_no_position() {
    let staged = include_str!("../../../verification/expectations/legal-move-order/refused.tsv");
    let staged_move = staged
        .lines()
        .find(|line| line.starts_with("pinned-same-squares\t"))
        .unwrap();
    let mut fields = staged_move.split('\t').skip(1);
    let position = Position::from_fen(fields.next().unwrap()).unwrap();
    let uci = fields.next().unwrap();
    let donor = Position::from_fen(fields.next().unwrap()).unwrap();
    let (from, to) = uci.split_at(2);
    let movement = donor
        .legal_move(
            Square::parse(from).unwrap(),
            Square::parse(to).unwrap(),
            None,
        )
        .unwrap();

    POSITIONS_BUILT.set(0);
    assert!(position.play(movement).is_none());
    assert_eq!(POSITIONS_BUILT.get(), 0);
}

fn assert_builds_only_on_play(position: &Position, name: &str) -> usize {
    POSITIONS_BUILT.set(0);
    let moves = position.legal_moves();
    assert_eq!(POSITIONS_BUILT.get(), 0, "{name}: listing legal moves");
    for &movement in &moves {
        assert_eq!(
            position.legal_move(movement.from(), movement.to(), movement.promotion()),
            Some(movement),
            "{name}"
        );
        assert_eq!(POSITIONS_BUILT.get(), 0, "{name}: finding a legal move");
        assert!(position.play(movement).is_some(), "{name}");
        assert_eq!(POSITIONS_BUILT.replace(0), 1, "{name}: playing a move");
    }
    moves.len()
}

mod null_move;

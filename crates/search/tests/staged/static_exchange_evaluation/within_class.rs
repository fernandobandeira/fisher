#![cfg(test)]

use rules::{Move, Position};

use super::comparison::move_text;
use crate::{
    history::History,
    move_order::{KillerMoves, MoveOrder, ordered_moves},
};

const MIXED_CAPTURES: &str = "5rk1/5pp1/2r4p/5b2/2R5/6Q1/R1P1qPP1/5NK1 b - - 0 1";
const KNIGHT_CAPTURES: &str = "8/8/1k6/8/8/2N1N3/4p1K1/3n4 w - - 0 1";

fn check_order(fen: &str, input: [&str; 2], expected: [&str; 2]) {
    let position = Position::from_fen(fen).unwrap();
    let mut legal = position.legal_moves();
    let index = |moves: &[Move], movement: &str, list: &str| {
        let found = moves
            .iter()
            .position(|&candidate| move_text(candidate) == movement);
        assert!(found.is_some(), "{movement} missing from {list} in {fen}");
        found.unwrap()
    };
    let [first, second] = input.map(|movement| index(&legal, movement, "legal moves"));
    if first > second {
        legal.swap(first, second);
    }

    let history = History::default();
    for (phase, order) in [
        ("inside the depth", MoveOrder::Inside(&history)),
        ("at the root", MoveOrder::Root(None)),
    ] {
        let ordered: Vec<_> =
            ordered_moves(&position, &legal, &[], KillerMoves::default(), None, order)
                .map(|(_, movement, _, _)| movement)
                .collect();
        let [earlier, later] = expected.map(|movement| index(&ordered, movement, phase));
        let [before, after] = expected;
        assert!(
            earlier < later,
            "{phase}: expected {before} before {after}, got {after} before {before} in {fen}"
        );
    }
}

fn precedes(fen: &str, before: &str, after: &str) {
    // Supply the lower-priority move first so legal index cannot settle the pair.
    check_order(fen, [after, before], [before, after]);
}

#[test]
fn a_queen_promotion_that_takes_nothing_follows_equal_captures_and_precedes_quiet_moves() {
    let fen = "5b2/2P5/8/1p6/b7/1B6/n6k/4KQ2 w - - 1 2";
    precedes(fen, "b3a4", "c7c8q");
    precedes(fen, "c7c8q", "b3g8");
}

#[test]
fn equal_captures_favor_the_piece_taken_first() {
    let fen = "7k/8/1p2p3/p2b4/1P2B3/8/8/7K w - - 0 1";
    precedes(fen, "e4d5", "b4a5");
}

#[test]
fn equal_captures_favor_the_cheaper_attacker_when_the_victim_is_the_same() {
    let fen = "r1bqkb1r/2pp1ppp/p1n5/1p2p3/3Pn3/1B3N2/PPP2PPP/RNBQ1RK1 b kq - 0 1";
    precedes(fen, "e5d4", "c6d4");
}

#[test]
fn losing_captures_favor_the_piece_taken_first() {
    precedes(MIXED_CAPTURES, "e2f1", "e2c2");
}

#[test]
fn losing_captures_favor_the_cheaper_attacker_when_the_victim_is_the_same() {
    precedes(MIXED_CAPTURES, "f5c2", "e2c2");
}

#[test]
fn winning_captures_favor_the_cheaper_attacker_when_the_victim_is_the_same() {
    precedes(MIXED_CAPTURES, "c6c4", "e2c4");
}

#[test]
fn winning_captures_favor_the_piece_taken_first() {
    precedes(KNIGHT_CAPTURES, "c3d1", "c3e2");
}

#[test]
fn tied_captures_keep_their_legal_order() {
    for pair in [["c3d1", "e3d1"], ["e3d1", "c3d1"]] {
        check_order(KNIGHT_CAPTURES, pair, pair);
    }
}

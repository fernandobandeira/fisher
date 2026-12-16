#![cfg(test)]

use rules::{Color, Move, Position, Square};
use shakmaty::{Bitboard, CastlingMode, Chess, Position as _, fen::Fen};

use super::{BoardSquare, Exchange, ExchangePosition};

const CAPTURES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/static-exchange-evaluation/chosen.tsv"
));
const PERFT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/perft/perft.epd"
));

#[test]
fn first_captures_leave_the_same_occupied_squares_as_rules() {
    for (name, position, movement) in first_captures().chain(perft_captures()) {
        let played = position.play(movement).unwrap();
        let expected = Square::all()
            .enumerate()
            .filter(|&(_, square)| played.piece_at(square).is_some())
            .fold(0, |occupied, (index, _)| occupied | (1 << index));
        let target = BoardSquare::named(movement.to());
        assert_eq!(
            ExchangePosition::new(&position).occupied_after_capture(movement, target),
            expected,
            "{name} {movement:?}"
        );
    }
}

#[test]
fn attacks_after_first_captures_match_shakmaty() {
    for (name, position, movement) in first_captures() {
        let played = position.play(movement).unwrap();
        let independent = played
            .to_fen()
            .parse::<Fen>()
            .unwrap()
            .into_position::<Chess>(CastlingMode::Standard)
            .unwrap();
        let target = BoardSquare::named(movement.to());
        let exchange = ExchangePosition::new(&position);
        let occupied = exchange.occupied_after_capture(movement, target);
        for (square, named) in Square::all().zip(shakmaty::Square::ALL) {
            for (color, other_color) in [
                (Color::White, shakmaty::Color::White),
                (Color::Black, shakmaty::Color::Black),
            ] {
                let expected = independent
                    .board()
                    .attacks_to(named, other_color, independent.board().occupied())
                    .0
                    & !(1 << target.number());
                assert_eq!(
                    Bitboard(exchange.attackers(
                        BoardSquare::named(square),
                        color,
                        occupied,
                        target
                    )),
                    Bitboard(expected),
                    "{name} {color:?} attacks on {named}"
                );
            }
        }
    }
}

#[test]
fn a_legal_recapture_is_found_after_a_pinned_attacker_of_equal_value() {
    // Both black knights attack d5. The knight on f6 is pinned to its king
    // and comes before the knight on c7 in the exchange's square order.
    let position = Position::from_fen("5k2/2n5/5n2/3p4/8/2N5/8/5RK1 w - - 0 1").unwrap();
    let from = Square::parse("c3").unwrap();
    let to = Square::parse("d5").unwrap();
    let movement = position
        .legal_moves()
        .into_iter()
        .find(|movement| movement.from() == from && movement.to() == to)
        .unwrap();
    let played = position.play(movement).unwrap();
    let color = played.side_to_move();
    let mut replies = played
        .legal_moves()
        .into_iter()
        .filter(|reply| reply.to() == to);
    let expected = replies.next().unwrap().from();
    assert!(replies.next().is_none());

    let position = ExchangePosition::new(&position);
    let target = BoardSquare::named(to);
    let occupied = position.occupied_after_capture(movement, target);
    let candidates = position.attackers(target, color, occupied, target);
    let exchange = Exchange {
        position: &position,
        target,
    };
    let (origin, _) = exchange
        .least_valuable(candidates, color, occupied)
        .unwrap();
    assert_eq!(origin, 1 << BoardSquare::named(expected).number());
}

fn perft_captures() -> impl Iterator<Item = (&'static str, Position, Move)> {
    PERFT
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .flat_map(|line| {
            let (fen, _) = line.split_once(';').unwrap();
            let position = Position::from_fen(fen.trim()).unwrap();
            position
                .legal_moves()
                .into_iter()
                .filter_map(move |movement| {
                    position
                        .piece_at(movement.to())
                        .map(|_| (fen, position, movement))
                })
        })
}

fn first_captures() -> impl Iterator<Item = (&'static str, Position, Move)> {
    CAPTURES
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().unwrap();
            let position = Position::from_fen(fields.next().unwrap()).unwrap();
            let capture = fields.next().unwrap();
            let from = capture.get(..2).and_then(Square::parse).unwrap();
            let to = capture.get(2..4).and_then(Square::parse).unwrap();
            // All four promotion choices leave the same squares occupied.
            let movement = position
                .legal_moves()
                .into_iter()
                .find(|movement| movement.from() == from && movement.to() == to)
                .unwrap();
            (name, position, movement)
        })
}

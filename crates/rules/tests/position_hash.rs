//! The expected values for the position hash of fisher-cba.3 (D86, D94),
//! committed before the hash exists, and the properties of the chosen
//! positions they depend on. shakmaty 0.30.3 is the witness here.
//!
//! The checks that need the hash are staged in `position_hash/hash.rs`,
//! which this file does not declare. fisher-cba.3 activates them by adding
//! `#[path = "position_hash/hash.rs"] mod hash;` below and shows each failing
//! on the broken copies named there.

#[path = "position_hash/hash.rs"]
mod hash;

use std::error::Error;

use rules::{PieceKind, Position, Promotion, Square};
use shakmaty::{
    CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, uci::UciMove, zobrist::Zobrist64,
};

type TestResult = Result<(), Box<dyn Error>>;

const POLYGLOT_KEYS: &str =
    include_str!("../../../verification/expectations/position-hash/polyglot-keys.tsv");
const HASH_PAIRS: &str =
    include_str!("../../../verification/expectations/position-hash/position-hash-pairs.tsv");
const PERFT: &str = include_str!("../../../verification/expectations/perft/perft.epd");

/// One published key of the Polyglot book format.
struct PublishedKey {
    key: u64,
    moves: Vec<&'static str>,
    fen: &'static str,
}

fn published_keys() -> Result<Vec<PublishedKey>, Box<dyn Error>> {
    let keys = data_lines(POLYGLOT_KEYS)
        .map(|line| {
            let [key, moves, fen] = fields(line)?;
            Ok(PublishedKey {
                key: u64::from_str_radix(key, 16)?,
                moves: if moves == "-" {
                    Vec::new()
                } else {
                    moves.split(' ').collect()
                },
                fen,
            })
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    // The page lists nine test keys.
    assert_eq!(keys.len(), 9, "published keys");
    Ok(keys)
}

/// One pair of `verification/expectations/position-hash/position-hash-pairs.tsv`.
struct HashPair {
    differs_in: &'static str,
    same: bool,
    first: &'static str,
    second: &'static str,
    captures: Vec<&'static str>,
}

fn hash_pairs() -> Result<Vec<HashPair>, Box<dyn Error>> {
    data_lines(HASH_PAIRS)
        .map(|line| {
            let [differs_in, relation, first, second, captures] = fields(line)?;
            let same = match relation {
                "same" => true,
                "different" => false,
                _ => return Err(format!("unknown relation {relation:?} in {line}").into()),
            };
            Ok(HashPair {
                differs_in,
                same,
                first,
                second,
                captures: if captures == "-" {
                    Vec::new()
                } else {
                    captures.split(',').collect()
                },
            })
        })
        .collect()
}

fn data_lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn fields<const N: usize>(line: &'static str) -> Result<[&'static str; N], String> {
    line.split('\t')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| format!("expected {N} tab-separated fields in {line:?}"))
}

fn reference(fen: &str) -> Result<Chess, Box<dyn Error>> {
    Ok(fen
        .parse::<Fen>()?
        .into_position::<Chess>(CastlingMode::Standard)?)
}

/// The 64-bit hash shakmaty computes. `Legal` counts an en passant square
/// only for a legal capture, as D86 does; `PseudoLegal` counts it whenever a
/// pawn of the side to move stands beside the pawn that moved, as the
/// Polyglot page does.
fn reference_hash(position: &Chess, mode: EnPassantMode) -> u64 {
    position.zobrist_hash::<Zobrist64>(mode).0
}

fn fen_fields(fen: &str) -> Vec<&str> {
    fen.split(' ').collect()
}

fn move_text(movement: rules::Move) -> String {
    let promotion = match movement.promotion() {
        Some(Promotion::Knight) => "n",
        Some(Promotion::Bishop) => "b",
        Some(Promotion::Rook) => "r",
        Some(Promotion::Queen) => "q",
        None => "",
    };
    format!("{}{}{promotion}", movement.from(), movement.to())
}

fn play(position: &Position, text: &str) -> Result<Position, String> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .and_then(|movement| position.play(movement))
        .ok_or_else(|| format!("{text} is not legal in {}", position.to_fen()))
}

/// The en passant captures fisher lists as legal: a pawn moving onto the
/// en passant square of the FEN.
fn fisher_en_passant_captures(fen: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let position = Position::from_fen(fen)?;
    let Some(target) = fen_fields(fen)
        .get(3)
        .and_then(|field| Square::parse(field))
    else {
        return Ok(Vec::new());
    };
    Ok(position
        .legal_moves()
        .into_iter()
        .filter(|movement| {
            movement.to() == target
                && position
                    .piece_at(movement.from())
                    .is_some_and(|piece| piece.kind() == PieceKind::Pawn)
        })
        .map(move_text)
        .collect())
}

fn reference_en_passant_captures(position: &Chess) -> Vec<String> {
    position
        .legal_moves()
        .into_iter()
        .filter(|movement| movement.is_en_passant())
        .map(|movement| UciMove::from_standard(movement).to_string())
        .collect()
}

/// Positions nobody chose: walks of up to 128 plies from each published
/// perft position, each move picked by a seeded generator from fisher's
/// legal moves. `visit` sees the start and every position of every walk.
fn seeded_walks(mut visit: impl FnMut(&Position, &Position) -> TestResult) -> TestResult {
    let starts = data_lines(PERFT).filter_map(|line| line.split_once(';').map(|(fen, _)| fen));
    for fen in starts {
        let start = Position::from_fen(fen.trim())?;
        for mut seed in 1..=WALK_SEEDS {
            let mut position = start;
            visit(&start, &position)?;
            for _ in 0..128 {
                let moves = position.legal_moves();
                if moves.is_empty() {
                    break;
                }
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let index = usize::try_from((seed >> 32) % u64::try_from(moves.len())?)?;
                let movement = *moves.get(index).ok_or("missing legal move")?;
                position = position.play(movement).ok_or("expected legal move")?;
                visit(&start, &position)?;
            }
        }
    }
    Ok(())
}

/// Few seeds, because `scripts/check` runs these walks on every commit.
const WALK_SEEDS: u64 = 4;

#[test]
fn the_published_keys_are_shakmaty_s_legal_hashes() -> TestResult {
    for published in published_keys()? {
        let position = reference(published.fen)?;
        let fen = published.fen;
        assert_eq!(
            reference_hash(&position, EnPassantMode::Legal),
            published.key,
            "{fen}"
        );
        // The Polyglot rule and D86 agree here, so no key counts a capture
        // that is not legal.
        assert_eq!(
            reference_hash(&position, EnPassantMode::PseudoLegal),
            published.key,
            "{fen}"
        );
    }
    Ok(())
}

#[test]
fn the_published_moves_reach_the_published_positions() -> TestResult {
    for published in published_keys()? {
        let mut position = Position::starting();
        let mut chess = Chess::default();
        for text in &published.moves {
            position = play(&position, text)?;
            let movement = text.parse::<UciMove>()?.to_move(&chess)?;
            chess = chess.play(movement)?;
        }
        let fen = published.fen;
        // Fisher writes the en passant square after every two-square pawn
        // move, as the page does, so the first four fields agree.
        assert_eq!(
            fen_fields(&position.to_fen()).get(..4),
            fen_fields(fen).get(..4),
            "{fen}"
        );
        assert!(Position::from_fen(fen).is_ok(), "fisher rejects {fen}");
        assert_eq!(
            reference_hash(&chess, EnPassantMode::Legal),
            published.key,
            "{fen} reached by its moves"
        );
    }
    Ok(())
}

#[test]
fn each_en_passant_pair_has_the_captures_it_lists() -> TestResult {
    let pairs: Vec<_> = hash_pairs()?
        .into_iter()
        .filter(|pair| pair.differs_in == "en-passant")
        .collect();
    assert_eq!(pairs.len(), 8, "en passant pairs");
    pairs.iter().try_for_each(check_en_passant_pair)
}

fn check_en_passant_pair(pair: &HashPair) -> TestResult {
    let (first, second) = (pair.first, pair.second);
    let mut twin = fen_fields(first);
    assert_ne!(twin.get(3), Some(&"-"), "{first}");
    if let Some(field) = twin.get_mut(3) {
        *field = "-";
    }
    assert_eq!(twin.join(" "), second, "the twin of {first}");

    let expected: Vec<_> = pair.captures.iter().map(ToString::to_string).collect();
    assert_eq!(
        reference_en_passant_captures(&reference(first)?),
        expected,
        "shakmaty at {first}"
    );
    assert_eq!(
        fisher_en_passant_captures(first)?,
        expected,
        "fisher at {first}"
    );
    assert_eq!(
        pair.same,
        expected.is_empty(),
        "{first}: same exactly when no capture is legal"
    );
    assert_eq!(
        reference_hash(&reference(first)?, EnPassantMode::Legal)
            == reference_hash(&reference(second)?, EnPassantMode::Legal),
        pair.same,
        "shakmaty's legal hashes of {first} and its twin"
    );
    Ok(())
}

#[test]
fn the_polyglot_rule_would_count_four_squares_d86_does_not() -> TestResult {
    let mut counted_by_polyglot = Vec::new();
    for pair in hash_pairs()?
        .into_iter()
        .filter(|pair| pair.differs_in == "en-passant" && pair.same)
    {
        let first = reference(pair.first)?;
        if reference_hash(&first, EnPassantMode::PseudoLegal)
            != reference_hash(&first, EnPassantMode::Legal)
        {
            counted_by_polyglot.push(pair.first);
        }
    }
    assert_eq!(
        counted_by_polyglot,
        [
            "7k/8/8/8/3pP3/8/8/B3K3 b - e3 0 1",
            "8/8/8/8/k2pP2R/8/8/4K3 b - e3 0 1",
            "4k2b/8/8/3pP3/8/8/8/K7 w - d6 0 1",
            "2b1k3/8/8/3pP3/8/7K/8/8 w - d6 0 1",
        ]
    );
    Ok(())
}

#[test]
fn the_other_pairs_differ_only_in_the_field_they_name() -> TestResult {
    let mut kinds = Vec::new();
    for pair in hash_pairs()?
        .into_iter()
        .filter(|pair| pair.differs_in != "en-passant")
    {
        check_other_pair(&pair)?;
        kinds.push(pair.differs_in);
    }
    kinds.dedup();
    assert_eq!(
        kinds,
        ["halfmove", "fullmove", "side", "piece", "castling"],
        "the pairs of D86"
    );
    Ok(())
}

fn check_other_pair(pair: &HashPair) -> TestResult {
    let (first, second) = (pair.first, pair.second);
    let index = differing_field(pair)?;
    assert!(pair.captures.is_empty(), "{first}");
    // Fisher tells every pair apart, also the two the hash leaves alike.
    assert_ne!(Position::from_fen(first)?, Position::from_fen(second)?);
    assert_eq!(
        reference_hash(&reference(first)?, EnPassantMode::Legal)
            == reference_hash(&reference(second)?, EnPassantMode::Legal),
        pair.same,
        "shakmaty's legal hashes of {first} and {second}"
    );
    assert_eq!(pair.same, index >= 4, "{first} and {second}");
    Ok(())
}

/// The index of the one FEN field in which the pair differs, checked
/// against the field the pair names. Two boards differ in one square.
fn differing_field(pair: &HashPair) -> Result<usize, Box<dyn Error>> {
    let (first, second) = (pair.first, pair.second);
    let index = match pair.differs_in {
        "piece" => 0,
        "side" => 1,
        "castling" => 2,
        "halfmove" => 4,
        "fullmove" => 5,
        other => return Err(format!("unknown field {other:?}").into()),
    };
    let (left, right) = (fen_fields(first), fen_fields(second));
    for (field, (a, b)) in left.iter().zip(&right).enumerate() {
        assert_eq!(
            field == index,
            a != b,
            "field {field} of {first} and {second}"
        );
    }
    if index == 0 {
        assert_eq!(
            squares_that_differ(first, second)?,
            1,
            "{first} and {second}"
        );
    }
    Ok(index)
}

fn squares_that_differ(first: &str, second: &str) -> Result<usize, Box<dyn Error>> {
    let (first, second) = (Position::from_fen(first)?, Position::from_fen(second)?);
    Ok(Square::all()
        .filter(|&square| first.piece_at(square) != second.piece_at(square))
        .count())
}

/// The walks reach what the staged checks have to see: a legal en passant
/// capture, an en passant square no pawn can use, and a castling right lost
/// during a walk. A legal en passant capture exists only just after a pawn
/// moved two squares, so the walks also reach the update on a move that has
/// to add the en passant file.
#[test]
fn the_seeded_walks_reach_every_part_of_the_hash() -> TestResult {
    let mut legal_capture = false;
    let mut unusable_square = false;
    let mut lost_castling_right = false;
    seeded_walks(|start, position| {
        let fen = position.to_fen();
        let fields = fen_fields(&fen);
        if fields.get(3) != Some(&"-") {
            let usable = reference(&fen)?.ep_square(EnPassantMode::Legal).is_some();
            legal_capture |= usable;
            unusable_square |= !usable;
        }
        lost_castling_right |= fields.get(2) != fen_fields(&start.to_fen()).get(2);
        Ok(())
    })?;
    assert!(legal_capture, "no walk reaches a legal en passant capture");
    assert!(
        unusable_square,
        "no walk reaches an unusable en passant square"
    );
    assert!(lost_castling_right, "no walk loses a castling right");
    Ok(())
}

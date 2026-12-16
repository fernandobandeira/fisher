//! Staged by fisher-cba.2: the checks the position hash of fisher-cba.3 has
//! to pass (D86, D94). Nothing declares this module yet. fisher-cba.3
//! activates it with `#[path = "position_hash/hash.rs"] mod hash;` in
//! `position_hash.rs`.
//!
//! Waits for: the read-only method on `Position` that returns the position
//! hash as a `u64` (D86), proposed in fisher-cba.3 as
//! `Position::position_hash(&self) -> u64`. The name follows the glossary,
//! and an inherent method named `hash` would shadow `Hash::hash` in a method
//! call if `Position` ever derived `Hash`. It is called in one place,
//! `position_hash` below. If the export differs, change only that call; the
//! owner reads the export when fisher-cba.3 merges.
//!
//! fisher-cba.3 shows each test here failing on the broken copies of the
//! hash it names, and says in its pull request which test caught which copy:
//! - a hash that is always zero;
//! - a hash that leaves out the castling rights;
//! - a hash that counts an en passant square whenever a pawn of the side to
//!   move stands beside the pawn that moved two squares;
//! - a hash whose update on a move leaves out the en passant file after a
//!   pawn moves two squares and a legal en passant capture exists, while the
//!   hash computed from a FEN is right. It is the copy of
//!   `moves_and_fens_give_the_same_hash`.
//!
//! Each test says which copies it catches. The first three hash a position
//! the same however it was reached, so `moves_and_fens_give_the_same_hash`
//! cannot catch them, as docs/verification/evidence.md warns; the fourth is the one it
//! exists for.

use rules::Position;
use shakmaty::EnPassantMode;

use super::{
    TestResult, hash_pairs, play, published_keys, reference, reference_hash, seeded_walks,
};

/// The one call to the export of fisher-cba.3.
fn position_hash(position: &Position) -> u64 {
    position.position_hash()
}

/// The Polyglot keys of `verification/expectations/position-hash/polyglot-keys.tsv`, for the position
/// read from the published FEN and for the one reached by the published
/// moves. Catches the always-zero copy and the copy without castling rights.
/// The copy that counts any pawn beside passes here, because the format and
/// D86 count the same squares at these positions; the pairs catch it.
#[test]
fn the_published_keys() -> TestResult {
    for published in published_keys()? {
        let fen = published.fen;
        assert_eq!(
            position_hash(&Position::from_fen(fen)?),
            published.key,
            "{fen} read from its FEN"
        );
        let mut position = Position::starting();
        for text in &published.moves {
            position = play(&position, text)?;
        }
        assert_eq!(
            position_hash(&position),
            published.key,
            "{fen} reached by its moves"
        );
    }
    Ok(())
}

/// On every position of the seeded walks, the hash equals the one shakmaty
/// computes with a legal en passant capture (D94). The walks reach a legal
/// capture, an unusable en passant square and a lost castling right
/// (`the_seeded_walks_reach_every_part_of_the_hash`). Catches all three
/// copies. A stand-in that counted any pawn beside failed at
/// `8/2p5/3p4/KP5r/1R2Pp1k/8/6P1/8 b - e3 0 1`, where fxe3 would uncover the
/// rook on b4 against the king on h4.
#[test]
fn equals_shakmaty_on_the_seeded_walks() -> TestResult {
    seeded_walks(|_, position| {
        let fen = position.to_fen();
        assert_eq!(
            position_hash(position),
            reference_hash(&reference(&fen)?, EnPassantMode::Legal),
            "{fen}"
        );
        Ok(())
    })
}

/// The invariant of docs/verification/evidence.md: the hash a position carries after the
/// moves of a walk equals the hash of the same position read from its FEN.
/// Catches the copy whose update on a move leaves out the en passant file:
/// the walks reach a legal en passant capture
/// (`the_seeded_walks_reach_every_part_of_the_hash`). A hash that is always
/// zero passes this test, so it is never the only check of a broken copy.
#[test]
fn moves_and_fens_give_the_same_hash() -> TestResult {
    seeded_walks(|_, position| {
        let fen = position.to_fen();
        assert_eq!(
            position_hash(position),
            position_hash(&Position::from_fen(&fen)?),
            "{fen}"
        );
        Ok(())
    })
}

/// The pairs of `verification/expectations/position-hash/position-hash-pairs.tsv`. The copy that counts
/// any pawn beside fails the pinned pawns, the capture along the rank and
/// the capture out of check. The copy without castling rights fails the four
/// castling pairs, and the always-zero copy every pair marked different.
#[test]
fn the_pairs_hash_alike_exactly_when_d86_says() -> TestResult {
    for pair in hash_pairs()? {
        let (first, second) = (pair.first, pair.second);
        assert_eq!(
            position_hash(&Position::from_fen(first)?)
                == position_hash(&Position::from_fen(second)?),
            pair.same,
            "{}: {first} and {second}",
            pair.differs_in
        );
    }
    Ok(())
}

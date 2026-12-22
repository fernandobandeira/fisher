#![cfg(test)]
//! What the search leaves in its transposition table: the remaining depth of
//! an entry (fisher-cba.4), and on a fail low an upper bound and no new move
//! (D92, D93, fisher-cba.7), and the root's score, exact (D93). Written by the check author; every expected
//! value comes from the glossary, D92, D93 or plain minimax, never from a
//! search with a table. No node count is pinned. Each check judged by plain
//! minimax has a successor judged past the horizon for fisher-esh.5
//! (fisher-qd7, `Reference`).

/// Runs a check against the reference past the horizon.
macro_rules! past_the_horizon {
    ($(#[$attribute:meta])* fn $past:ident => $check:ident;) => {
        $(#[$attribute])*
        #[test]
        fn $past() -> TestResult {
            $check(Reference::PastTheHorizon)
        }
    };
}

use std::num::NonZeroU8;

use rules::Position;

use super::{
    DEEPER_ENTRY_PAST_THE_HORIZON, DeeperEntry, MateAtTwoPlies, Reference, TWO_CAPTURES, play_all,
    with_table::{FULL_WINDOW, PLY, ROOMY, at_ply, memory, search_to_the_end},
};
use crate::tests::{MemoryWithTable, halfmove_clock::at_clock, search_depth};
use crate::{
    MoveOrderMemory, Score, TablebaseProbing, move_order::MoveKey, tests::comparison::move_text,
    transposition_table::Entry,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn entry(memory: &MemoryWithTable, position: &Position) -> Option<Entry> {
    memory.table_entry(position.position_hash())
}

#[test]
fn eligible_root_moves_do_not_leave_a_restricted_score_in_the_table() -> TestResult {
    let position = Position::starting();
    let movement = position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == "c2c3")
        .ok_or("c2c3 must be legal from the starting position")?;
    let mut memory = memory(ROOMY);
    memory.order =
        MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &[movement]);
    let restricted = search_depth(&position, 1, NonZeroU8::MIN, &mut memory, || false)
        .ok_or("the restricted depth did not finish")?;
    assert_eq!(
        restricted.variations,
        [(Score::Centipawns(16), vec![movement])]
    );
    assert!(entry(&memory, &position).is_none());

    memory.next_go();
    let unrestricted = search_depth(&position, 1, NonZeroU8::MIN, &mut memory, || false)
        .ok_or("the unrestricted depth did not finish")?;
    // one-eligible-move.uci pins c2c3. eligible-root-moves.uci pins the
    // unrestricted answer, and both use the reference minimax under the tables.
    assert_eq!(unrestricted.score, Score::Centipawns(36));
    assert_eq!(
        unrestricted
            .variations
            .first()
            .and_then(|(_, moves)| moves.first())
            .copied()
            .map(move_text)
            .as_deref(),
        Some("g1f3"),
    );
    Ok(())
}

/// The glossary's remaining depth: the plies left between a position and the
/// horizon, which at the root is the depth in hand. After a finished search
/// of a position with `remaining` plies left, and of a root to a depth, the
/// position's entry records that number.
#[test]
fn an_entry_records_the_remaining_depth_of_its_search() -> TestResult {
    let position = Position::from_fen(DEEPER_ENTRY_PAST_THE_HORIZON.fen)?;
    for remaining in 1..=3 {
        let mut memory = memory(ROOMY);
        search_to_the_end(&mut memory, &position, (PLY, remaining), FULL_WINDOW)?;
        assert_eq!(
            entry(&memory, &position).map(|entry| entry.remaining_depth),
            Some(remaining),
            "{remaining} plies below ply {PLY}"
        );
    }
    for depth in 1..=3 {
        let mut memory = memory(ROOMY);
        search_depth(&position, depth, NonZeroU8::MIN, &mut memory, || false)
            .ok_or("the depth did not finish")?;
        assert_eq!(
            entry(&memory, &position).map(|entry| entry.remaining_depth),
            Some(depth),
            "the root at depth {depth}"
        );
    }
    Ok(())
}

/// What the entry for `position` answers when the search of that position,
/// at `(ply, remaining)` with `window` in hand, asks the table's probe for
/// a score: the probe the search itself calls. `None` means the entry may
/// not end that search.
fn entry_answers(
    memory: &MemoryWithTable,
    position: &Position,
    at: (u8, u8),
    window: (i32, i32),
) -> Option<i32> {
    memory
        .table
        .probe(
            position.position_hash(),
            at,
            position.halfmove_clock(),
            window,
        )
        .1
}

/// Searches `position` as a root to `depth` with `setting` variations and
/// reads its entry back through the probe at the root's remaining depth,
/// as the search at each ply in `plies` would ask it. D93: the root is
/// searched with the whole window, so its score lies strictly inside it,
/// and its entry holds that score, exact, with a mate distance counted from
/// the position. So at each ply the entry answers plain minimax's score of
/// the root to `depth`, as the search holds it at that ply, both with alpha
/// at it, which an upper bound also answers, and with beta at it, which a
/// lower bound also answers; only an exact score answers both. The score is
/// the root's, the first ranked variation's, whatever the setting.
fn check_root_entry(
    reference: Reference,
    position: &Position,
    depth: u8,
    setting: u8,
    plies: &[u8],
) -> TestResult {
    let case = format!(
        "{} to depth {depth} at setting {setting}",
        position.to_fen()
    );
    let mut memory = memory(ROOMY);
    search_depth(
        position,
        depth,
        NonZeroU8::new(setting).ok_or("setting 0")?,
        &mut memory,
        || false,
    )
    .ok_or(format!("{case}: the depth did not finish"))?;
    let plain = reference.minimax(position, depth).score;
    for &ply in plies {
        let score = at_ply(plain, ply);
        let at = (ply, depth);
        assert_eq!(
            entry_answers(&memory, position, at, (score, score + 1)),
            Some(score),
            "{case}, read at ply {ply}: the root's entry does not answer alpha at {plain:?}"
        );
        assert_eq!(
            entry_answers(&memory, position, at, (score - 1, score)),
            Some(score),
            "{case}, read at ply {ply}: the root's entry does not answer beta at {plain:?}"
        );
    }
    Ok(())
}

/// D93: a finished root stores its score, exact (`check_root_entry`). The
/// search of this ticket never asks for the root's score at the root's
/// remaining depth, so only the entry shows it. fisher-cba.7: the copy that
/// stores the root's score against a window whose alpha is `i32::MAX`, as
/// an upper bound.
fn check_a_finished_root(reference: Reference) -> TestResult {
    let position = Position::from_fen(Reference::deeper_entry().fen)?;
    for depth in 1..=3 {
        check_root_entry(reference, &position, depth, 1, &[0])?;
    }
    Ok(())
}

past_the_horizon! {
    fn a_finished_root_stores_its_score_as_exact_past_the_horizon
        => check_a_finished_root;
}

/// D93: a root whose score is a mate stores the mate distance counted from
/// the root, its own position, so read back at ply 0 and at plies below it
/// the entry answers the mate distance plain minimax gives for that ply.
/// Two roots, one of each sign: the positions `MATES` and `IS_MATED` reach
/// along their fast paths, where the side to move mates in one ply and is
/// mated in two. fisher-cba.7: the copy that stores the root as if it were
/// one ply below itself, which puts every root mate one ply off.
fn check_a_root_mate(reference: Reference) -> TestResult {
    for MateAtTwoPlies {
        root, fast, mate, ..
    } in [Reference::mates(), Reference::is_mated()]
    {
        let position = play_all(&Position::from_fen(root)?, &fast)?;
        let Score::Mate { plies, .. } = mate else {
            return Err(format!("{root}: not a mate").into());
        };
        // At the horizon a position is scored as it stands, so a mate in
        // `plies` plies is seen from one ply deeper; past it, from `plies`.
        let first = plies;
        for depth in first..=first + 1 {
            assert_eq!(reference.minimax(&position, depth).score, mate);
            check_root_entry(reference, &position, depth, 1, &[0, 1, 2, 3])?;
        }
    }
    Ok(())
}

#[test]
fn root_mate_distances_at_a_positive_clock_and_a_refused_clock() -> TestResult {
    let reference = Reference::PastTheHorizon;
    for MateAtTwoPlies {
        root, fast, mate, ..
    } in [Reference::mates(), Reference::is_mated()]
    {
        let position = play_all(&Position::from_fen(root)?, &fast)?;
        let Score::Mate { plies, .. } = mate else {
            return Err("expected a staged mate".into());
        };
        let position = at_clock(&position, 1)?;
        let depth = plies + 1;
        check_root_entry(reference, &position, depth, 1, &[0, 1, 2, 3])?;
        let mut memory = memory(ROOMY);
        search_depth(&position, depth, NonZeroU8::MIN, &mut memory, || false)
            .ok_or("the mate depth did not finish")?;
        let compatible = at_clock(&position, 2)?;
        let too_late = at_clock(&position, 100 - u64::from(depth))?;
        for ply in 0..=3 {
            let score = at_ply(mate, ply);
            assert_eq!(
                entry_answers(&memory, &compatible, (ply, depth), (score, score + 1)),
                Some(score),
                "different safe mate clock did not answer alpha"
            );
            assert_eq!(
                entry_answers(&memory, &compatible, (ply, depth), (score - 1, score)),
                Some(score),
                "different safe mate clock did not answer beta"
            );
            assert_eq!(
                entry_answers(&memory, &too_late, (ply, depth), (score, score + 1)),
                None
            );
            assert_eq!(
                entry_answers(&memory, &too_late, (ply, depth), (score - 1, score)),
                None
            );
        }
    }
    Ok(())
}

past_the_horizon! {
    fn a_finished_root_stores_a_mate_from_itself_past_the_horizon
        => check_a_root_mate;
}

/// D93 at a setting of two variations: the root's entry holds the root's
/// score, which is the first ranked variation's, not the last's. Plain
/// minimax ranks the two variations with different scores in each case:
/// `DEEPER_ENTRY` to one ply, the capture's +400 before a quiet move's
/// +300, and `TWO_CAPTURES` to three, e6e7's +1500 before +800 (+1542 before
/// +858 under `PeSTO`'s tables).
/// fisher-cba.7: the copy that stores the last ranked variation's score.
fn check_the_best_score_at_two_variations(reference: Reference) -> TestResult {
    for (fen, depth) in [(Reference::deeper_entry().fen, 1), (TWO_CAPTURES, 3)] {
        let position = Position::from_fen(fen)?;
        let ranked: Vec<Score> = reference
            .variations(&position, depth, 2)
            .into_iter()
            .map(|(score, _)| score)
            .collect();
        let [first, last] = ranked.as_slice() else {
            return Err(format!("{fen}: {} variations", ranked.len()).into());
        };
        assert_ne!(first, last, "{fen} to depth {depth}");
        check_root_entry(reference, &position, depth, 2, &[0])?;
    }
    Ok(())
}

past_the_horizon! {
    fn a_finished_root_stores_its_best_score_at_two_variations_past_the_horizon
        => check_the_best_score_at_two_variations;
}

/// D93: a search that fails low stores an upper bound, classified against
/// the window it was given. D92, after Stockfish: a fail low finds no best
/// move, so from an empty table its entry holds none. With alpha at the
/// plain minimax score and beta above it, no move scores above alpha. The
/// score returned is at most alpha and, being an upper bound, at least the
/// plain minimax score, so it is alpha, and so is the stored bound. Read
/// through the probe at the same remaining depth: with alpha at that score
/// the entry answers with it, and with beta at it, which an exact score
/// would reach, it does not, so it is an upper bound. fisher-cba.7: the
/// copies that store nothing on a fail low, classify a score at alpha as a
/// score, or store a move that only reached alpha.
fn check_a_fail_low_from_an_empty_table(reference: Reference) -> TestResult {
    let position = Position::from_fen(Reference::deeper_entry().fen)?;
    for remaining in 1..=3 {
        let alpha = at_ply(reference.minimax_at(&position, (PLY, remaining)).score, PLY);
        let at = (PLY, remaining);
        let mut memory = memory(ROOMY);
        let result = search_to_the_end(&mut memory, &position, at, (alpha, alpha + 100))?;
        assert_eq!(result.score, alpha, "{remaining} plies: the returned score");
        let stored = entry(&memory, &position).ok_or(format!("{remaining} plies: no entry"))?;
        assert_eq!(stored.remaining_depth, remaining, "{remaining} plies");
        assert!(
            stored.movement().is_none(),
            "{remaining} plies: a fail low stored a move"
        );
        assert_eq!(
            entry_answers(&memory, &position, at, (alpha, alpha + 1)),
            Some(alpha),
            "{remaining} plies: the entry does not answer alpha at its bound"
        );
        assert_eq!(
            entry_answers(&memory, &position, at, (alpha - 1, alpha)),
            None,
            "{remaining} plies: the entry answers a beta at its bound"
        );
    }
    Ok(())
}

past_the_horizon! {
    fn a_fail_low_from_an_empty_table_stores_an_upper_bound_and_no_move_past_the_horizon
        => check_a_fail_low_from_an_empty_table;
}

/// D92, after Stockfish: a fail low keeps the move of the entry the table
/// already held for the position, here from a search of another remaining
/// depth. Plain minimax says every best move to two plies is quiet and
/// scores +300 to one ply, below the +400 of the capture: so the remembered
/// move is not one that reaches alpha, and a search that stored the move
/// reaching alpha would change it. Only the move is checked: fisher-cba.7
/// stores a bound on a fail low. Past the horizon the same with
/// `DEEPER_ENTRY_PAST_THE_HORIZON`, +100 below +200.
fn check_a_fail_low_keeps_the_move(reference: Reference) -> TestResult {
    check_a_fail_low_keeps_the_move_of(reference, &Reference::deeper_entry())
}

fn check_a_fail_low_keeps_the_move_of(reference: Reference, entry: &DeeperEntry) -> TestResult {
    let position = Position::from_fen(entry.fen)?;
    let deeper = reference.minimax_at(&position, (PLY, entry.deeper));
    let shallower = reference.minimax_at(&position, (PLY, entry.shallower));
    assert_eq!(shallower.score, entry.shallower_score);
    for &(movement, score) in &deeper.root_moves {
        if score == deeper.score {
            assert!(
                shallower
                    .root_moves
                    .contains(&(movement, entry.quiet_at_shallower)),
                "{} does not score {:?} to one ply",
                move_text(movement),
                entry.quiet_at_shallower
            );
        }
    }

    let mut memory = memory(ROOMY);
    search_to_the_end(&mut memory, &position, (PLY, entry.deeper), FULL_WINDOW)?;
    let remembered = self::entry(&memory, &position)
        .and_then(Entry::movement)
        .ok_or("no remembered move after the deeper search")?;
    let alpha = at_ply(shallower.score, PLY);
    let result = search_to_the_end(
        &mut memory,
        &position,
        (PLY, entry.shallower),
        (alpha, alpha + 100),
    )?;
    assert!(result.score <= alpha, "not a fail low");
    let kept: Option<MoveKey> = self::entry(&memory, &position).and_then(Entry::movement);
    assert!(
        kept == Some(remembered),
        "the fail low changed the entry's move"
    );
    Ok(())
}

past_the_horizon! {
    fn a_fail_low_keeps_the_move_of_an_existing_entry_past_the_horizon
        => check_a_fail_low_keeps_the_move;
}

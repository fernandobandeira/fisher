#![cfg(test)]
//! Staged by the check author of fisher-cba.8: what a table kept for a game
//! must say when an earlier `go` comes back. Nothing declares this module
//! yet. fisher-cba.8 activates it with `mod for_a_game;` in
//! `table_positions.rs`, and `mod game;` in `tests.rs` for its seam.
//!
//! Waits for: the transposition table that lasts a game (D83, D86), and
//! the start of a `go` that the table learns of (`Game::next_go`). The
//! seams are `Game` in `tests/game.rs` and `search_node` in
//! `with_table.rs`; fisher-cba.8 may change their bodies and names, as
//! their own comments say, and nothing else here: not the positions, the
//! depths, the settings, the plies, the windows or the expected scores.
//!
//! Within one `go` nothing reads the root's entry at the root's remaining
//! depth: the root never asks the table for a score, and every position
//! below it has less remaining depth. So two broken root stores passed
//! every check of fisher-cba.7 until it added checks that read the root's
//! entry directly: a root stored as if it were one ply below itself, which
//! puts every root mate distance one ply off, and a root that stores the
//! score of the last ranked variation at a `MultiPV` setting above 1. Once
//! the table lasts a game, a later `go` can reach an earlier `go`'s root
//! at that root's remaining depth and end its search there. The checks here
//! make that happen and compare what the later search says with plain
//! minimax, the only source of every expected value.
//!
//! fisher-cba.8 shows `an_earlier_root_answers_a_later_search_with_its_score`
//! failing on both broken copies. The check author showed it on a throwaway
//! copy of fisher-cba.7 at 8ad2ee5 with a stand-in `next_go`: storing the
//! root at ply 1 gave 99999 for the mate in one ply that
//! `7k/5K2/6PP/p7/8/8/1P6/2R5 w - a6 0 2` holds as 99998 at ply 1 with the
//! window (99997, 99998); storing the last variation's score gave 300 for
//! `DEEPER_ENTRY`'s 400 to depth 1 at setting 2, with the window (399, 400).
//! `a_game_that_comes_back_to_earlier_roots`
//! is the same question asked of whole `go`s; whether a later `go` reaches
//! the earlier root's entry before one of its own shallower depths replaces
//! it depends on the order the search tries moves, so it is not the check
//! of those copies; on that throwaway copy it passed on both.
//!
//! Each check has a successor judged by the reference past the horizon for
//! fisher-esh.5 (fisher-qd7, `Reference`), with that reference's positions.

use std::num::NonZeroU8;

use rules::Position;

use super::{
    super::game::Game,
    MateAtTwoPlies, Reference, TWO_CAPTURES, play, play_all,
    with_table::{ROOMY, at_ply, search_node},
};
use crate::Score;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A root an earlier `go` searched: to `depth`, at `setting` variations.
struct EarlierRoot {
    position: Position,
    depth: u8,
    setting: NonZeroU8,
}

/// The earlier roots, each with the property its broken copy needs, which
/// is checked here before the root is used.
///
/// - At settings of 2 and 255, `DEEPER_ENTRY` to one ply and
///   `TWO_CAPTURES` to three plies, where plain minimax ranks the first
///   variation above the last: the capture's +400 above the quiet moves at
///   one ply, and Nxg5's +800 above the rest at three. For the copy that
///   stores the last ranked variation's score.
/// - At settings of 1 and 2, the positions `MATES` and `IS_MATED` reach
///   along their fast paths, where the side to move mates in one ply and is
///   mated in two, each to the two depths that see the mate. For the copy
///   that stores the root as if it were one ply below itself.
fn earlier_roots(reference: Reference) -> Result<Vec<EarlierRoot>, String> {
    let mut roots = Vec::new();
    for (fen, depth) in [(reference.deeper_entry().fen, 1), (TWO_CAPTURES, 3)] {
        let position = Position::from_fen(fen).map_err(|error| error.to_string())?;
        for setting in [2, 255] {
            let ranked: Vec<Score> = reference
                .variations(&position, depth, setting)
                .into_iter()
                .map(|(score, _)| score)
                .collect();
            let (Some(first), Some(last)) = (ranked.first(), ranked.last()) else {
                return Err(format!("{fen}: no variation"));
            };
            if ranked.len() < 2 || first == last {
                return Err(format!(
                    "{fen} to depth {depth} at setting {setting}: the reference ranks \
                     {first:?} first and {last:?} last"
                ));
            }
            roots.push(EarlierRoot {
                position,
                depth,
                setting: NonZeroU8::new(setting).ok_or("setting 0")?,
            });
        }
    }
    for MateAtTwoPlies {
        root, fast, mate, ..
    } in [reference.mates(), reference.is_mated()]
    {
        let root = Position::from_fen(root).map_err(|error| error.to_string())?;
        let position = play_all(&root, &fast)?;
        let Score::Mate { plies, .. } = mate else {
            return Err(format!("{}: not a mate", root.to_fen()));
        };
        // At the horizon a position is scored as it stands, so a mate in
        // `plies` plies is seen from one ply deeper; past it, from `plies`.
        let first = reference.plies_to_see_a_mate(plies);
        for depth in first..=first + 1 {
            let found = reference.minimax(&position, depth).score;
            if found != mate {
                return Err(format!(
                    "{} to depth {depth}: the reference scores {found:?}, not {mate:?}",
                    position.to_fen()
                ));
            }
            for setting in [1, 2] {
                roots.push(EarlierRoot {
                    position,
                    depth,
                    setting: NonZeroU8::new(setting).ok_or("setting 0")?,
                });
            }
        }
    }
    Ok(roots)
}

/// D83, D93: a `go` searches a root to its depth; the next `go` of the same
/// game reaches that root again, at a ply from 1 to 4 below its own root and
/// with the earlier root's remaining depth, and searches it with a window
/// one centipawn wide on either side of plain minimax's score there. The
/// earlier `go` left the root's entry at that remaining depth, so the later
/// search may end there; whatever it does, plain minimax's score is at an
/// edge of the window, so the search must return that score exactly. Each
/// ply and window has a game of its own, so the later search meets the
/// earlier root's entry, not one it stored itself.
///
/// fisher-cba.8: the copy that stores a root as if it were one ply below
/// itself, which returns a mate distance one ply off, and the copy that
/// stores the last ranked variation's score at a setting above 1, which
/// returns that score.
///
/// The later search refuses every move it asks to play, so it finishes
/// only when the earlier root's entry ends it (D93: an entry is reused at
/// equal remaining depth, whatever `go` stored it). Added by the check
/// author after review of PR #182: it rejects a copy that never reuses an
/// earlier `go`'s score, which searched on and passed before.
#[test]
fn an_earlier_root_answers_a_later_search_with_its_score() -> TestResult {
    check_an_earlier_root(Reference::AtTheHorizon)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn an_earlier_root_answers_a_later_search_with_its_score_past_the_horizon() -> TestResult {
    check_an_earlier_root(Reference::PastTheHorizon)
}

fn check_an_earlier_root(reference: Reference) -> TestResult {
    for EarlierRoot {
        position,
        depth,
        setting,
    } in earlier_roots(reference)?
    {
        let plain = reference.minimax(&position, depth).score;
        for ply in 1..=4 {
            let held = at_ply(plain, ply);
            for window in [(held - 1, held), (held, held + 1)] {
                let case = format!(
                    "{} searched to depth {depth} at setting {setting}, then reached at ply \
                     {ply} with {window:?}",
                    position.to_fen()
                );
                let mut game = Game::with_table_entries(ROOMY);
                let finished = game.deepen(&position, depth, setting, || false);
                if finished.len() != usize::from(depth) {
                    return Err(format!("{case}: the earlier go did not finish").into());
                }
                game.next_go();
                // Every move is refused, so only the earlier root's entry
                // can answer: a search that plays a move does not finish.
                let result = search_node(game.memory(), &position, (ply, depth), window, || true)
                    .ok_or_else(|| {
                    format!("{case}: the earlier root's entry did not answer the later search")
                })?;
                assert_eq!(
                    result.score, held,
                    "{case}: the reference holds {plain:?} there"
                );
            }
        }
    }
    Ok(())
}

/// One `go` of a game: its root, reached from the game's first position by
/// `moves`, and the depth it searches to.
struct Go {
    moves: Vec<&'static str>,
    depth: u8,
}

/// Games that come back to their earlier roots, each as its first position
/// and its `go`s. In each, the last `go` reaches every earlier root at the
/// remaining depth that root's `go` searched it to.
///
/// - From `MATES`'s and `IS_MATED`'s roots: a `go` at each position along
///   the slow path and then the fast path, deepest first, each to the
///   remaining depth the group's root reaches it with at the root's last
///   depth; then a `go` at the group's root to the depth that first sees
///   the mate at the later ply, and one more.
/// - From the starting position, the knights out and back (Nf3 Nf6 Ng1
///   Ng8): `go`s after one, two and three plies to depths 3, 2 and 1, then
///   after four to depth 4. That root has the first position's hash, so
///   it reaches each earlier root again at the ply it was played at.
fn games(reference: Reference) -> Vec<(&'static str, Vec<Go>)> {
    let mut games = mate_games(reference);
    games.push(knights_game());
    games
}

/// The games from `MATES`'s and `IS_MATED`'s roots of `reference`.
fn mate_games(reference: Reference) -> Vec<(&'static str, Vec<Go>)> {
    let mut games = Vec::new();
    for MateAtTwoPlies {
        root,
        fast,
        slow,
        first_depth,
        ..
    } in [reference.mates(), reference.is_mated()]
    {
        let last = first_depth + 1;
        let mut gos = Vec::new();
        for path in [&slow[..], &fast[..]] {
            for played in (1..=path.len()).rev() {
                let plies = u8::try_from(played).unwrap_or(u8::MAX);
                gos.push(Go {
                    moves: path.iter().take(played).copied().collect(),
                    depth: last.saturating_sub(plies).max(1),
                });
            }
        }
        for depth in [first_depth, last] {
            gos.push(Go {
                moves: Vec::new(),
                depth,
            });
        }
        games.push((root, gos));
    }
    games
}

/// The game from the starting position, the knights out and back.
fn knights_game() -> (&'static str, Vec<Go>) {
    let knights = ["g1f3", "g8f6", "f3g1", "f6g8"];
    let gos = [(1, 3), (2, 2), (3, 1), (4, 4)]
        .into_iter()
        .map(|(played, depth)| Go {
            moves: knights.iter().take(played).copied().collect(),
            depth,
        })
        .collect();
    (STARTING, gos)
}

const STARTING: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// D16, D48, D83, D93: each game of `games`, at settings 1 and 255, on one
/// roomy table and on one of four entries. Every finished depth of every
/// `go` agrees with plain minimax: the number of variations, each root
/// move's exact score at its place, and every variation replays and leads
/// to its score (`check_variations`).
#[test]
fn a_game_that_comes_back_to_earlier_roots() -> TestResult {
    check_games(Reference::AtTheHorizon, games(Reference::AtTheHorizon))
}

/// The games from the mates' roots past the horizon. The game of knights
/// out and back deepens the starting position to depth 4, where the
/// reference past the horizon without cutoffs does not finish in a test's
/// time; it is judged below with the reference with cutoffs past the
/// horizon only (D152).
#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn a_game_that_comes_back_to_earlier_roots_past_the_horizon() -> TestResult {
    check_games(
        Reference::PastTheHorizon,
        mate_games(Reference::PastTheHorizon),
    )
}

/// The game of knights out and back past the horizon, judged by the third
/// form (D153): the starting position to depth 4 at every setting, with
/// every variation's prefixes scored, is too much for the reference without
/// cutoffs.
#[test]
#[ignore = "fisher-esh.5 activates it, and adds it to the weekly published suite: \
            run in release mode"]
fn the_knights_game_comes_back_to_earlier_roots_past_the_horizon() -> TestResult {
    check_games(
        Reference::PastTheHorizonWithCutoffsInside,
        vec![knights_game()],
    )
}

fn check_games(reference: Reference, games: Vec<(&'static str, Vec<Go>)>) -> TestResult {
    for (first, gos) in games {
        let start = Position::from_fen(first)?;
        for setting in [1, 255] {
            for entries in [ROOMY, 4] {
                let mut game = Game::with_table_entries(entries);
                for (number, Go { moves, depth }) in gos.iter().enumerate() {
                    let root = play_all(&start, moves)?;
                    game.next_go();
                    let requested = NonZeroU8::new(setting).ok_or("setting 0")?;
                    let finished = game.deepen(&root, *depth, requested, || false);
                    if finished.len() != usize::from(*depth) {
                        return Err(format!("go {number}: a depth did not finish").into());
                    }
                    for (each, result) in (1..).zip(&finished) {
                        let variations: Vec<_> = result
                            .variations
                            .iter()
                            .map(|(score, moves)| (*score, moves.as_slice()))
                            .collect();
                        let found = reference.minimax(&root, each).score;
                        let case = format!(
                            "{} entries, setting {setting}, go {number}: {} at depth {each}",
                            entries,
                            root.to_fen()
                        );
                        if result.score != found {
                            return Err(format!(
                                "{case}: score {:?}, the reference {found:?}",
                                result.score
                            )
                            .into());
                        }
                        reference
                            .check_variations(&root, each, setting, &variations)
                            .map_err(|error| format!("{case}: {error}"))?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// The game of knights out and back reaches its first root again by the
/// position hash, though the move counters differ, so a later `go` there
/// can meet an earlier `go`'s entries.
#[test]
fn the_knights_come_back_to_the_first_root() -> TestResult {
    let start = Position::from_fen(STARTING)?;
    let mut back = start;
    for text in ["g1f3", "g8f6", "f3g1", "f6g8"] {
        back = play(&back, text)?.play();
    }
    assert_eq!(back.position_hash(), start.position_hash());
    assert_ne!(back, start);
    Ok(())
}

/// D93: an entry is stored only for a position whose search finished, also
/// when a later `go` comes back to it. A `go depth 2` at
/// `INTERRUPTED_GO` is stopped at the 21st move it asks to play, after
/// depth 1 finished and before depth 2 does; the next `go` of the game reaches the same position at plies 1 to 4
/// with 2 plies to search and a window one centipawn wide on either side of
/// plain minimax's score there, and must return that score exactly. Added by
/// the check author after review of PR #182: it rejects a copy whose root
/// stores its best so far when interrupted, which returns -400 where plain
/// minimax gives -100 (at ply 1 with the window (-101, -100), the first case).
#[test]
fn an_interrupted_go_leaves_no_score_for_a_later_go() -> TestResult {
    check_an_interrupted_go(Reference::AtTheHorizon, INTERRUPTED_GO)
}

#[test]
#[ignore = "fisher-esh.5 activates it: the search looks past the horizon"]
fn an_interrupted_go_leaves_no_score_for_a_later_go_past_the_horizon() -> TestResult {
    check_an_interrupted_go(Reference::PastTheHorizon, INTERRUPTED_GO_PAST_THE_HORIZON)
}

/// What `INTERRUPTED_GO_PAST_THE_HORIZON` needs, now: the reference past
/// the horizon plays at most 20 moves to depth 1, which bounds the moves any
/// search plays there, so depth 1 finishes before the 21st; and the best
/// move to depth 1 is not the best move to depth 2, so a root that stored
/// its best so far after trying the previous best first would store a score
/// the reference does not give.
#[test]
fn the_interrupted_go_past_the_horizon_finishes_depth_one_first() -> TestResult {
    let position = Position::from_fen(INTERRUPTED_GO_PAST_THE_HORIZON)?;
    let reference = Reference::PastTheHorizon;
    let first = reference.minimax(&position, 1);
    assert!(first.nodes <= 20, "{} moves to depth 1", first.nodes);
    let second = reference.minimax(&position, 2);
    let best = |found: &crate::tests::plain_minimax::PlainMinimax| -> Vec<_> {
        found
            .root_moves
            .iter()
            .filter(|&&(_, score)| score == found.score)
            .map(|&(movement, _)| movement)
            .collect()
    };
    let (best_first, best_second) = (best(&first), best(&second));
    assert!(
        best_first
            .iter()
            .all(|movement| !best_second.contains(movement)),
        "a best move to depth 1 is also best to depth 2"
    );
    Ok(())
}

fn check_an_interrupted_go(reference: Reference, fen: &str) -> TestResult {
    let position = Position::from_fen(fen)?;
    for ply in 1..=4 {
        // The later search enters the position at `ply`, where it lies
        // after the root (D121).
        let plain = reference.minimax_at(&position, (ply, 2)).score;
        let held = at_ply(plain, ply);
        for window in [(held - 1, held), (held, held + 1), (held - 1, held + 1)] {
            let case = format!("reached at ply {ply} with {window:?}");
            let mut game = Game::with_table_entries(ROOMY);
            game.next_go();
            let mut asked = 0;
            let finished = game.deepen(&position, 2, NonZeroU8::MIN, || {
                asked += 1;
                asked > 20
            });
            if finished.len() != 1 {
                return Err(format!(
                    "{case}: the earlier go finished {} depths, not depth 1 alone",
                    finished.len()
                )
                .into());
            }
            game.next_go();
            let result = search_node(game.memory(), &position, (ply, 2), window, || false)
                .ok_or_else(|| format!("{case}: the later search did not finish"))?;
            assert_eq!(
                result.score, held,
                "{case}: the reference holds {plain:?} there"
            );
        }
    }
    Ok(())
}

/// Black to move, where the root's best move to depth 2 is not among the
/// first it tries, so a root that stored its best so far when interrupted
/// would store a score plain minimax does not give.
const INTERRUPTED_GO: &str = "8/2p5/3p4/KP5r/1R3p1k/4P3/6P1/8 b - - 0 1";

/// `INTERRUPTED_GO` past the horizon, where its depth 1 plays up to 270
/// moves (the reference without cutoffs), so the 21st move asked can fall
/// inside depth 1. Chosen by the check author of fisher-qd7 against the
/// reference past the horizon: Black to move, no capture and no check for
/// White after any root move, so depth 1 plays its 15 root moves and
/// nothing past the horizon; b5a4 is the only best move to depth 1 (cp 300)
/// and d8d3 the only best move to depth 2 (cp 100), since Ng5f7+ forks the
/// king and the rook after b5a4. The same position stands in for the
/// puzzle of `deepening`'s tests past the horizon.
const INTERRUPTED_GO_PAST_THE_HORIZON: &str = "3r3k/6p1/8/1p4N1/N7/3P4/8/7K b - - 0 1";

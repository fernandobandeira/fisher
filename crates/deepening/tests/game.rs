//! A game's `go`s through the interface uci uses: one `Game` handed to
//! each search, and `new_game` for `ucinewgame`. Added by the check author
//! of fisher-cba.8 after review of PR #182. Expected values come from D91
//! and D73, and from the rules crate's legal moves, never from what a
//! search with a kept table returned.

use std::{
    error::Error,
    num::NonZeroU8,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use deepening::{Game, Limits, Score, SearchReport, SearchRequest, search};
use rules::{Move, Position};

/// Black to move after 1. e4 e5 2. Nf3. No black move captures anything.
const AFTER_NF3: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2";

/// Black to move, a king and a pawn against a king, a knight and a bishop.
/// No black move captures or gives check, and after none can White take
/// anything, so to depth 1 every move leaves the material as it is, -500,
/// whether the search stops at the horizon or looks past it. To depth 3
/// e3e2 alone is best, +300, since the pawn promotes, with both
/// references (fisher-qd7: the reference in the tests of `search`, `print`,
/// and reference.py with and without `--past-the-horizon`). It replaces
/// `AFTER_NF3` in the check of ties below: past the horizon Nxe5 is seen
/// at depth 1 there, so a7a6 is no longer equal best, and d7d6 is equal best
/// at depths 1 to 3, so the earlier `go` could send the first move itself.
const PROMOTION: &str = "8/8/8/3K4/4N3/k3p3/6B1/8 b - - 0 1";

/// `PROMOTION`'s successor under `PeSTO`'s tables (fisher-b2e.3), where a
/// finer evaluation leaves `PROMOTION`'s moves apart at depth 1 (e3e2 alone
/// best). Black to move, a king and a pawn against a king and a bishop; no
/// black move captures. To depth 1 c1b2, the first legal move, and c1d2
/// tie at cp -203; to depth 3 c1d2 alone is best, cp -200
/// (expectations/searchmoves/reference.py `--past-the-horizon
/// --evaluation=tables`, 2026-12-05). Found by a seeded search over kings,
/// pawns and one minor piece with that reference, not with fisher. By the
/// material count every move ties at cp -200 to depth 3, so the earlier
/// `go` sends c1b2 itself, and the successor fails on today's search.
const TABLES_TIE: &str = "8/8/4p3/8/8/3B4/5K2/2k5 b - - 0 1";

/// What a finished depth says, without its elapsed time, with its moves as
/// text.
type Depth = (u8, u64, Vec<(Score, Vec<String>)>);

/// One `go depth` of `game` at `fen`: every finished depth, and the move
/// sent as `bestmove`.
fn go(
    game: &mut Game,
    fen: &str,
    depth: u64,
) -> Result<(Vec<Depth>, Option<Move>), Box<dyn Error>> {
    let request = SearchRequest {
        earlier: Arc::default(),
        requested_variations: NonZeroU8::MIN,
        position: Position::from_fen(fen)?,
        limits: Limits {
            depth: Some(depth),
            ..Limits::default()
        },
        pondering: Arc::new(AtomicBool::new(false)),
        interrupt: Arc::new(AtomicBool::new(false)),
        started: Instant::now(),
    };
    let mut depths = Vec::new();
    let mut best_move = None;
    search(game, request, &mut |report| match report {
        SearchReport::FinishedDepth(finished) => {
            let variations = finished
                .variations
                .into_iter()
                .map(|(score, moves)| (score, moves.into_iter().map(move_name).collect()))
                .collect();
            depths.push((finished.depth, finished.nodes, variations));
        }
        SearchReport::BestMove(movement, ..) => best_move = movement,
    });
    Ok((depths, best_move))
}

fn move_name(movement: Move) -> String {
    format!("{}{}", movement.from(), movement.to())
}

fn move_text(movement: Option<Move>) -> Option<String> {
    movement.map(move_name)
}

/// D91: after `ucinewgame` a search equals one in a fresh process. A game
/// that has searched `AFTER_NF3` to depth 3 searches it to depth 3 again
/// with `new_game` between, and reports every depth, node total and
/// variation, and the best move, of a fresh `Game`. Without `new_game` the
/// node totals differ, because the table is kept (D83); that is checked
/// first, so a `new_game` that does nothing fails here.
#[test]
fn a_new_game_searches_as_a_fresh_game() -> Result<(), Box<dyn Error>> {
    let fresh = go(&mut Game::default(), AFTER_NF3, 3)?;

    let mut kept = Game::default();
    go(&mut kept, AFTER_NF3, 3)?;
    let without_new_game = go(&mut kept, AFTER_NF3, 3)?;
    let totals = |(depths, _): &(Vec<Depth>, _)| -> Vec<u64> {
        depths.iter().map(|(_, nodes, _)| *nodes).collect()
    };
    assert_ne!(
        totals(&without_new_game),
        totals(&fresh),
        "the kept table changed no node total, so this check cannot see new_game"
    );

    let mut game = Game::default();
    go(&mut game, AFTER_NF3, 3)?;
    game.new_game();
    assert_eq!(go(&mut game, AFTER_NF3, 3)?, fresh);
    Ok(())
}

/// D91: the principal variation of the last finished depth stays with one
/// `go`. D73: among equal-best root moves at the first depth of a `go`,
/// which has no depth before it, legal order decides. At `PROMOTION` every
/// move scores -500 to depth 1, and the best move is the first legal move,
/// a3b2. After a `go depth 3` of the same game, which sends e3e2, `go depth
/// 1` still sends a3b2. Rejects a copy that keeps the move order memory for
/// the game, which sends the earlier `go`'s best move instead (d8f6 at
/// `AFTER_NF3` on PR #182).
#[test]
fn the_variation_of_an_earlier_go_does_not_break_ties() -> Result<(), Box<dyn Error>> {
    earlier_go_does_not_break_ties(PROMOTION, ["a3b2", "e3e2"], -500)
}

/// The check above at `TABLES_TIE`, ignored until fisher-b2e.4 activates
/// it and deletes the check above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_variation_of_an_earlier_go_does_not_break_ties_under_the_tables()
-> Result<(), Box<dyn Error>> {
    earlier_go_does_not_break_ties(TABLES_TIE, ["c1b2", "c1d2"], -203)
}

/// At `fen`, `go depth 3` sends `earlier`, which ties `first`, the first
/// legal move, to depth 1; a later `go depth 1` of the same game sends
/// `first` at cp `score`. `earlier` is e3e2 at `PROMOTION` and c1d2 at
/// `TABLES_TIE`, each best alone to depth 3 (the references above).
fn earlier_go_does_not_break_ties(
    fen: &str,
    [first, earlier_move]: [&str; 2],
    score: i32,
) -> Result<(), Box<dyn Error>> {
    let position = Position::from_fen(fen)?;
    let legal = position.legal_moves();
    assert!(
        legal
            .iter()
            .all(|movement| position.piece_at(movement.to()).is_none()),
        "a black move captures at {fen}"
    );
    assert_eq!(move_text(legal.first().copied()).as_deref(), Some(first));

    let mut game = Game::default();
    let (_, earlier) = go(&mut game, fen, 3)?;
    assert_eq!(
        move_text(earlier).as_deref(),
        Some(earlier_move),
        "the earlier go's best move"
    );
    let (depths, best_move) = go(&mut game, fen, 1)?;
    assert_eq!(move_text(best_move).as_deref(), Some(first));
    let [(1, _, variations)] = depths.as_slice() else {
        return Err(format!("expected depth 1 alone: {depths:?}").into());
    };
    assert_eq!(
        variations.first().map(|(score, _)| *score),
        Some(Score::Centipawns(score))
    );
    Ok(())
}

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a missing fixture field or expected test observation fails the check"
)]
use std::io;

use super::Session;

// Same position, depth and MultiPV as the retained checks in fisher's
// staged/new_game.rs, which distinguish a kept table from an empty table.
const POSITION: &str = "position startpos moves e2e4 e7e5 g1f3 b8c6";
const SELECTIVE: &str = "setoption name SelectiveSearch value true";
const EXACT: &str = "setoption name SelectiveSearch value false";

fn session(mode: Option<&'static str>) -> io::Result<Session> {
    let session = Session::start(deepening::search);
    if let Some(mode) = mode {
        session.command(mode)?;
    }
    session.command(POSITION)?;
    session.command("setoption name MultiPV value 2")?;
    Ok(session)
}

fn depth_four(session: &Session, go: &'static str) -> io::Result<u64> {
    session.command(go)?;
    let mut last = None;
    for depth in 1..=4 {
        for place in 1..=2 {
            let reply = session.reply()?;
            assert!(
                reply.starts_with(&format!("info depth {depth} ")),
                "{reply}"
            );
            assert!(reply.contains(&format!(" multipv {place} ")), "{reply}");
            let (_, nodes) = reply.split_once(" nodes ").expect("searched nodes");
            last = Some(
                nodes
                    .split_ascii_whitespace()
                    .next()
                    .unwrap()
                    .parse()
                    .map_err(io::Error::other)?,
            );
        }
    }
    Ok(last.unwrap())
}

fn finish_search(session: &Session) -> io::Result<()> {
    let reply = session.reply()?;
    assert!(reply.starts_with("bestmove "), "{reply}");
    Ok(())
}

fn go(session: &Session) -> io::Result<u64> {
    let nodes = depth_four(session, "go depth 4")?;
    finish_search(session)?;
    Ok(nodes)
}

fn finish(session: Session) -> io::Result<()> {
    session.command("quit")?;
    assert_eq!(session.finish()?, Vec::<String>::new());
    Ok(())
}

fn fresh(mode: &'static str) -> io::Result<u64> {
    let session = session(Some(mode))?;
    let nodes = go(&session)?;
    finish(session)?;
    Ok(nodes)
}

#[test]
fn option_changes_clear_the_real_workers_table_and_same_mode_keeps_it() -> io::Result<()> {
    let exact = fresh(EXACT)?;
    let selective = fresh(SELECTIVE)?;
    let session = session(None)?;
    assert_eq!(
        go(&session)?,
        selective,
        "fresh session must use selective search"
    );
    session.command(EXACT)?;
    assert_eq!(go(&session)?, exact, "changing from default to exact");
    session.command(EXACT)?;
    let kept = go(&session)?;
    assert!(
        kept < exact,
        "repeating exact mode should keep the table: {kept}, {exact}"
    );

    rejected_value_keeps_exact(&session, exact)?;

    session.command("setoption name Hash value 1")?;
    let after_hash = go(&session)?;
    assert!(
        go(&session)? < after_hash,
        "Hash installs a new table which may fill on the next go"
    );
    session.command(SELECTIVE)?;
    let fresh_small_selective = {
        let fresh = self::session(Some(SELECTIVE))?;
        fresh.command("setoption name Hash value 1")?;
        let nodes = go(&fresh)?;
        finish(fresh)?;
        nodes
    };
    assert_eq!(
        go(&session)?,
        fresh_small_selective,
        "the actual change after Hash clears the warm table"
    );
    finish(session)
}

fn rejected_value_keeps_exact(session: &Session, exact: u64) -> io::Result<()> {
    session.command("ucinewgame")?;
    assert_eq!(go(session)?, exact, "new game uses an empty table");
    let held = depth_four(session, "go infinite depth 4")?;
    assert!(held < exact, "warm exact control");
    session.command(SELECTIVE)?;
    assert_eq!(
        session.reply()?,
        "info string setoption rejected: waiting for stop\n"
    );
    session.command("stop")?;
    finish_search(session)?;
    assert!(
        go(session)? < exact,
        "the rejected value must not trigger a clear"
    );

    Ok(())
}

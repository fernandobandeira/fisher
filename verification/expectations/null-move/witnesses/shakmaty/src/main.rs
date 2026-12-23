//! Prints what shakmaty's `Position::swap_turn` answers for each FEN on
//! standard input. Its documentation calls that "playing a null move".
//! Written for fisher-d4k.2.2 on 2026-12-23. See ../../../README.md.
//!
//! One line per FEN: the FEN, a tab, and the FEN after, `refused` when
//! shakmaty refuses to swap, or `unread` when it cannot read the FEN.

use std::io::{self, BufRead};

use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position};

fn answer(fen: &str) -> String {
    let Ok(read) = fen.parse::<Fen>() else {
        return "unread".to_owned();
    };
    let Ok(position) = read.into_position::<Chess>(CastlingMode::Standard) else {
        return "unread".to_owned();
    };
    match position.swap_turn() {
        Ok(after) => Fen::from_position(&after, EnPassantMode::Always).to_string(),
        Err(_) => "refused".to_owned(),
    }
}

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let line = line?;
        println!("{line}\t{}", answer(&line));
    }
    Ok(())
}

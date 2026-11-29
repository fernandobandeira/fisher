//! Reads one six-field FEN per line on standard input and prints, for each,
//! the FEN, a tab and shakmaty's `is_insufficient_material` (`true` or
//! `false`). Written by fisher-01c.1 on 2026-11-29.

use std::io::{self, BufRead, Write};

use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Position};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fen = line.trim();
        if fen.is_empty() {
            continue;
        }
        let position: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
        writeln!(out, "{fen}\t{}", position.is_insufficient_material())?;
    }
    Ok(())
}

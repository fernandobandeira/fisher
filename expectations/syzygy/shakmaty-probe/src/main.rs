//! Probes the Syzygy tables with shakmaty-syzygy, one witness of fisher-r6y
//! D131. Written by fisher-wkh.1 on 2026-11-30.
//!
//! Usage: shakmaty-probe DIRECTORY...
//!
//! Adds every directory named on the command line, then reads one FEN per
//! line on standard input and prints the FEN, a tab, the WDL, a tab and the
//! DTZ. The WDL is `probe_wdl_after_zeroing` (the halfmove clock is taken as
//! 0, as python-chess's `probe_wdl` takes it), from -2 (loss) to 2 (win). The
//! DTZ is `probe_dtz` with its rounding ignored, as shakmaty-syzygy's own
//! tests/chess.csv compares it. A probe that fails prints `error` and the
//! error in place of the value.

use std::env;
use std::io::{self, BufRead, Write};

use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess};
use shakmaty_syzygy::Tablebase;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut tables = Tablebase::<Chess>::new();
    for directory in env::args().skip(1) {
        tables.add_directory(&directory)?;
    }
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fen = line.trim();
        if fen.is_empty() {
            continue;
        }
        let position: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
        let wdl = match tables.probe_wdl_after_zeroing(&position) {
            Ok(wdl) => i8::from(wdl).to_string(),
            Err(error) => format!("error {error}"),
        };
        let dtz = match tables.probe_dtz(&position) {
            Ok(dtz) => i32::from(dtz.ignore_rounding()).to_string(),
            Err(error) => format!("error {error}"),
        };
        writeln!(out, "{fen}\t{wdl}\t{dtz}")?;
    }
    Ok(())
}

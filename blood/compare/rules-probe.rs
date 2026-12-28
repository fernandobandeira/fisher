// Copied into an archived checkout as a fisher example.
use std::{
    env,
    io::{self, Write},
};

use rules::{Move, Position, Promotion};

fn perft(position: &Position, depth: u32) -> io::Result<u64> {
    if depth == 0 {
        return Ok(1);
    }
    let mut total = 0;
    for movement in position.legal_moves() {
        let next = position
            .play(movement)
            .ok_or_else(|| io::Error::other("play rejected a legal move"))?;
        total += perft(&next, depth - 1)?;
    }
    Ok(total)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let mode = args.next().ok_or("missing mode")?;
    let fen = args.next().ok_or("missing FEN")?;
    let position = Position::from_fen(&fen)?;
    let mut output = io::stdout().lock();
    if mode == "moves" {
        writeln!(
            output,
            "{}\t{}",
            position.to_fen(),
            position.position_hash()
        )?;
        for movement in position.legal_moves() {
            let after = position
                .play(movement)
                .ok_or("play rejected a legal move")?;
            writeln!(
                output,
                "{}\t{}\t{}",
                uci_move(movement),
                after.to_fen(),
                after.position_hash()
            )?;
        }
    } else {
        writeln!(output, "{}", perft(&position, mode.parse()?)?)?;
    }
    Ok(())
}

fn uci_move(movement: Move) -> String {
    let promotion = match movement.promotion() {
        Some(Promotion::Knight) => "n",
        Some(Promotion::Bishop) => "b",
        Some(Promotion::Rook) => "r",
        Some(Promotion::Queen) => "q",
        None => "",
    };
    format!("{}{}{promotion}", movement.from(), movement.to())
}

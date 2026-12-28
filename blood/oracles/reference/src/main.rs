use std::{
    error::Error,
    fs,
    io::{self, BufWriter, Write},
};

use shakmaty::{
    CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, uci::UciMove, zobrist::Zobrist64,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
struct Coverage {
    games: usize,
    positions: usize,
    successors: usize,
    terminal: usize,
    check: usize,
    castling: usize,
    en_passant: usize,
    promotions: usize,
}

fn fen(position: &Chess) -> Fen {
    Fen::from_position(position, EnPassantMode::Always)
}

fn hash(position: &Chess) -> u64 {
    position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

fn game(
    out: &mut impl Write,
    start: &Chess,
    start_number: usize,
    seed: u64,
    coverage: &mut Coverage,
) -> Result<()> {
    writeln!(out, "game\t{start_number}/{seed}")?;
    coverage.games += 1;
    let mut position = start.clone();
    let mut random = seed;
    // Use the same enumeration, draw of a move and limit as positions.rs.
    for ply in 0..=128 {
        let moves = position.legal_moves();
        let chosen = if ply == 128 || moves.is_empty() {
            None
        } else {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            Some(moves[((random >> 32) % moves.len() as u64) as usize])
        };
        let next = chosen.map_or_else(|| "-".to_owned(), |m| UciMove::from_standard(m).to_string());
        let in_check = position.is_check();
        writeln!(
            out,
            "position\t{ply}\t{}\t{}\t{}\t{}\t{next}",
            fen(&position),
            hash(&position),
            if in_check { "check" } else { "-" },
            moves.len(),
        )?;
        coverage.positions += 1;
        coverage.terminal += usize::from(moves.is_empty());
        coverage.check += usize::from(in_check);

        for movement in moves {
            let uci = UciMove::from_standard(movement);
            let successor = position.clone().play(movement)?;
            writeln!(
                out,
                "move\t{uci}\t{}\t{}",
                fen(&successor),
                hash(&successor)
            )?;
            coverage.successors += 1;
        }
        let Some(chosen) = chosen else {
            break;
        };
        coverage.castling += usize::from(chosen.is_castle());
        coverage.en_passant += usize::from(chosen.is_en_passant());
        coverage.promotions += usize::from(chosen.is_promotion());
        position.play_unchecked(chosen);
    }
    Ok(())
}

fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected the path to perft.epd")?;
    let source = fs::read_to_string(path)?;
    let starts: Vec<_> = source
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .map(|line| {
            line.split_once(';')
                .expect("perft position and counts")
                .0
                .trim()
        })
        .collect();
    assert_eq!(starts.len(), 6, "published starts");

    let mut out = BufWriter::new(io::stdout().lock());
    let mut coverage = Coverage::default();
    for (index, start) in starts.into_iter().enumerate() {
        let start = start
            .parse::<Fen>()?
            .into_position(CastlingMode::Standard)?;
        let seeds = if index == 0 { 1..=21 } else { 1..=4 };
        for seed in seeds {
            game(&mut out, &start, index + 1, seed, &mut coverage)?;
        }
    }
    assert!(coverage.terminal > 0 && coverage.check > 0);
    assert!(coverage.castling > 0 && coverage.en_passant > 0 && coverage.promotions > 0);
    let Coverage {
        games,
        positions,
        successors,
        terminal,
        check,
        castling,
        en_passant,
        promotions,
    } = coverage;
    writeln!(out, "total\t{games}\t{positions}\t{successors}")?;
    out.flush()?;
    eprintln!(
        "shakmaty: {games} games, {positions} positions, {successors} successors, {terminal} terminal, {check} in check; played {castling} castles, {en_passant} en passant captures, {promotions} promotions"
    );
    Ok(())
}

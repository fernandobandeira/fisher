//! Derives the records of `verification/expectations/legal-move-order/moves.tsv` from
//! fisher at one revision, and checks them and `refused.tsv` with shakmaty
//! 0.30.3 first. `derive`, beside this file, copies it into
//! `crates/rules/tests/` of a throwaway worktree of that revision and runs
//! it there. For revisions with `Move::play`, the script adapts the call
//! that plays each listed move.

use std::{env, error::Error, fmt::Write as _, fs};

use rules::{Move, Position, Promotion, Square};
use shakmaty::{
    CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, uci::UciMove, zobrist::Zobrist64,
};

type Outcome<T> = Result<T, Box<dyn Error>>;

#[test]
#[ignore = "run by verification/expectations/legal-move-order/derive"]
fn derive_the_legal_move_order() -> Outcome<()> {
    let positions = fs::read_to_string(env::var("FISHER_DERIVE_POSITIONS")?)?;
    let refused = fs::read_to_string(env::var("FISHER_DERIVE_REFUSED")?)?;
    let mut records = String::new();
    let mut seen = Vec::new();
    for line in data_lines(&positions) {
        let [id, fen] = fields(line)?;
        let position = Position::from_fen(fen).map_err(|error| format!("{id}: {error}"))?;
        let canonical = position.to_fen();
        if seen.contains(&canonical) {
            return Err(format!("{id}: the position {canonical} is listed twice").into());
        }
        seen.push(canonical);
        records.push_str(&position_records(id, fen, &position)?);
    }
    for line in data_lines(&refused) {
        check_refused(line)?;
    }
    fs::write(env::var("FISHER_DERIVE_OUTPUT")?, records)?;
    Ok(())
}

fn data_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn fields<const N: usize>(line: &str) -> Outcome<[&str; N]> {
    let fields: Vec<_> = line.split('\t').collect();
    fields
        .try_into()
        .map_err(|_| format!("expected {N} tab-separated fields in {line:?}").into())
}

fn reference(fen: &str) -> Outcome<Chess> {
    Ok(fen
        .parse::<Fen>()?
        .into_position::<Chess>(CastlingMode::Standard)?)
}

fn reference_hash(position: &Chess) -> u64 {
    position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// The position line and one move line per legal move, in fisher's order,
/// once shakmaty agrees on the position's own FEN and hash, the set of
/// moves, and each successor FEN and hash. The FEN fisher writes must also
/// be the one the position was read from, so that `moves.tsv` stages each
/// position under the FEN of its source.
fn position_records(id: &str, fen: &str, position: &Position) -> Outcome<String> {
    let witness = reference(fen)?;
    let witness_fen = Fen::from_position(&witness, EnPassantMode::Always).to_string();
    if position.to_fen() != witness_fen || position.to_fen() != fen {
        return Err(format!(
            "{id}: read from {fen}, fisher writes {} and shakmaty {witness_fen}",
            position.to_fen()
        )
        .into());
    }
    if position.position_hash() != reference_hash(&witness) {
        return Err(format!("{id}: fisher and shakmaty give different hashes for {fen}").into());
    }
    let moves = position.legal_moves();
    let mut listed: Vec<_> = moves.iter().map(|movement| uci_move(*movement)).collect();
    let mut expected: Vec<_> = witness
        .legal_moves()
        .into_iter()
        .map(|movement| UciMove::from_standard(movement).to_string())
        .collect();
    listed.sort_unstable();
    expected.sort_unstable();
    if listed != expected {
        return Err(format!(
            "{id}: legal moves differ\nfisher: {listed:?}\nshakmaty: {expected:?}"
        )
        .into());
    }

    let mut records = String::new();
    writeln!(
        records,
        "position\t{id}\t{}\t{:016x}\t{}",
        position.to_fen(),
        position.position_hash(),
        moves.len()
    )?;
    for movement in moves {
        let uci = uci_move(movement);
        let after = position.play(movement);
        let after = after.ok_or_else(|| format!("{id}: fisher refused listed move {uci}"))?;
        let witness_after = witness
            .clone()
            .play(uci.parse::<UciMove>()?.to_move(&witness)?)?;
        let witness_fen = Fen::from_position(&witness_after, EnPassantMode::Always).to_string();
        if after.to_fen() != witness_fen || after.position_hash() != reference_hash(&witness_after)
        {
            return Err(format!(
                "{id}: {uci} leads to {} for fisher, {witness_fen} for shakmaty",
                after.to_fen()
            )
            .into());
        }
        writeln!(
            records,
            "move\t{uci}\t{}\t{:016x}",
            after.to_fen(),
            after.position_hash()
        )?;
    }
    Ok(records)
}

/// The move must be legal in the second position and not in the first, for
/// shakmaty and for fisher's `legal_move`.
fn check_refused(line: &str) -> Outcome<()> {
    let [id, refused, uci, legal, _why] = fields(line)?;
    let parsed = uci.parse::<UciMove>()?;
    for (fen, legal_here) in [(refused, false), (legal, true)] {
        let reference_legal = parsed.to_move(&reference(fen)?).is_ok();
        let fisher_legal = fisher_legal_move(&Position::from_fen(fen)?, uci)?.is_some();
        if reference_legal != legal_here || fisher_legal != legal_here {
            return Err(format!(
                "{id}: {uci} at {fen}: staged legal {legal_here}, shakmaty {reference_legal}, fisher {fisher_legal}"
            )
            .into());
        }
    }
    Ok(())
}

fn fisher_legal_move(position: &Position, uci: &str) -> Outcome<Option<Move>> {
    let from = uci.get(0..2).and_then(Square::parse);
    let to = uci.get(2..4).and_then(Square::parse);
    let promotion = match uci.get(4..) {
        Some("") => None,
        Some("n") => Some(Promotion::Knight),
        Some("b") => Some(Promotion::Bishop),
        Some("r") => Some(Promotion::Rook),
        Some("q") => Some(Promotion::Queen),
        _ => return Err(format!("unreadable move {uci}").into()),
    };
    let (Some(from), Some(to)) = (from, to) else {
        return Err(format!("unreadable move {uci}").into());
    };
    Ok(position.legal_move(from, to, promotion))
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

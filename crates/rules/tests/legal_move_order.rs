//! The order in which `Position::legal_moves` lists the legal moves, and the
//! position each leads to, as fisher-8mk.1 staged them in
//! `expectations/legal-move-order/` from fisher at the revision `moves.tsv`
//! names, with shakmaty 0.30.3 agreeing on every set of moves, FEN and hash.
//! D179 keeps that order through iteration 13.
//!
//! One line plays a move: the call to `Move::play` in `played`.
//! fisher-8mk.2 changes that line to play the move on the position, and
//! nothing else in `played`. It also adds to
//! `each_refused_move_is_legal_only_in_its_second_position` the check that
//! playing a move is refused where it is not legal (see that test).

use std::{error::Error, fmt};

use rules::{Move, Position, Promotion, Square};

type TestResult = Result<(), Box<dyn Error>>;

const MOVES: &str = include_str!("../../../expectations/legal-move-order/moves.tsv");
const REFUSED: &str = include_str!("../../../expectations/legal-move-order/refused.tsv");
const PERFT: &str = include_str!("../../../expectations/perft.epd");
const CHOSEN: &str = include_str!("../../../expectations/legal-move-order/chosen.tsv");

/// A legal move and the position it leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Listed {
    uci: String,
    fen: String,
    hash: u64,
}

impl fmt::Display for Listed {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{} to {} ({:016x})", self.uci, self.fen, self.hash)
    }
}

/// One position of `moves.tsv` with its legal moves in the staged order.
#[derive(Clone)]
struct Staged {
    name: &'static str,
    fen: &'static str,
    hash: u64,
    moves: Vec<Listed>,
}

/// The legal moves of `position` in the order fisher lists them, each with
/// the position it leads to.
fn played(position: &Position) -> Vec<(Move, Position)> {
    position
        .legal_moves()
        .into_iter()
        .map(|movement| {
            // fisher-8mk.2 changes this one call, to play `movement` on
            // `position`, and nothing else in this function.
            let after = position.play(movement).unwrap_or_else(|| unreachable!());
            (movement, after)
        })
        .collect()
}

/// The legal moves of `position` in the order fisher lists them, each with
/// the FEN and position hash of the position it leads to.
fn listed_moves(position: &Position) -> Vec<Listed> {
    played(position)
        .into_iter()
        .map(|(movement, after)| Listed {
            uci: uci_move(movement),
            fen: after.to_fen(),
            hash: after.position_hash(),
        })
        .collect()
}

#[test]
fn legal_moves_keep_the_staged_order_and_positions() -> TestResult {
    let staged = staged_positions()?;
    let mut differences = Vec::new();
    for expected in &staged {
        let position = Position::from_fen(expected.fen)
            .map_err(|error| format!("{}: {error} in {}", expected.name, expected.fen))?;
        if let Some(difference) =
            first_difference(expected, position.position_hash(), &listed_moves(&position))
        {
            differences.push(format!(
                "{} ({}): {difference}",
                expected.name, expected.fen
            ));
        }
    }
    if differences.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} of {} staged positions differ:\n{}",
            differences.len(),
            staged.len(),
            differences.join("\n")
        )
        .into())
    }
}

/// A position reached by playing a move lists the same legal moves, in the
/// same order and leading to the same FENs and position hashes, as the
/// same position read from its FEN, and has the same position hash. The
/// staged values pin only the first move from each staged position; this
/// compares the second, so a played position that keeps the wrong state
/// beside its FEN (such as an en passant target hashed but not remembered
/// as hashed) fails here. It needs no expected value of its own: reading a
/// FEN is the reference, and the staged values pin that.
#[test]
fn played_positions_list_the_moves_of_their_fen() -> TestResult {
    let staged = staged_positions()?;
    let mut differences = Vec::new();
    let mut successors = 0;
    for expected in &staged {
        let position = Position::from_fen(expected.fen)
            .map_err(|error| format!("{}: {error} in {}", expected.name, expected.fen))?;
        for (movement, after) in played(&position) {
            let fen = after.to_fen();
            let read = Position::from_fen(&fen)
                .map_err(|error| format!("{}: {error} in {fen}", expected.name))?;
            let reference = Staged {
                name: expected.name,
                fen: expected.fen,
                hash: read.position_hash(),
                moves: listed_moves(&read),
            };
            if let Some(difference) =
                first_difference(&reference, after.position_hash(), &listed_moves(&after))
            {
                differences.push(format!(
                    "{} ({}) after {}, played to {fen}: {difference}",
                    expected.name,
                    expected.fen,
                    uci_move(movement)
                ));
            }
            successors += 1;
        }
    }
    assert_eq!(successors, 9_883, "successors of the staged positions");
    if differences.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} of {successors} played positions differ from their FEN:\n{}",
            differences.len(),
            differences.join("\n")
        )
        .into())
    }
}

/// `moves.tsv` stages, in this order and under these names, the 300
/// positions of `strength/ordering-sample.tsv`, then every position of
/// `expectations/perft.epd` and of `chosen.tsv` with the FEN its source
/// gives, and nothing else. `scripts/check-source-paths` keeps this test
/// from reading `strength/`, so `strength/test-ordering.py` checks the FENs
/// of the sample positions against the sample, in the same order.
#[test]
fn the_staged_positions_are_all_there() -> TestResult {
    let staged: Vec<_> = staged_positions()?
        .iter()
        .map(|position| (position.name.to_owned(), position.fen))
        .collect();
    let [sample, perft, chosen] = sources()?;
    assert_eq!(perft.len(), 6, "positions of expectations/perft.epd");
    assert_eq!(chosen.len(), 74, "positions of chosen.tsv");
    let expected = [sample, perft, chosen].concat();
    if let Some((place, (actual, wanted))) =
        staged
            .iter()
            .zip(&expected)
            .enumerate()
            .find(|(_, ((name, fen), (wanted, source)))| {
                name != wanted || source.is_some_and(|source| source != *fen)
            })
    {
        return Err(format!(
            "staged position {} is {actual:?}, its source gives {wanted:?}",
            place + 1
        )
        .into());
    }
    assert_eq!(staged.len(), expected.len(), "positions of the sources");
    assert_eq!(staged.len(), 380, "positions staged in moves.tsv");
    let mut names: Vec<_> = staged.iter().map(|(name, _)| name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), staged.len(), "a name is staged twice");
    Ok(())
}

/// A position's name in `moves.tsv`, and the FEN its source gives when
/// this test may read the source.
type Source = (String, Option<&'static str>);

/// The name of each position `moves.tsv` stages, from its three sources as
/// `derive` reads them, with the FEN its source gives except for the
/// sample, whose FENs `strength/test-ordering.py` checks.
fn sources() -> Result<[Vec<Source>; 3], Box<dyn Error>> {
    let sample = (1..=300)
        .map(|number| (format!("sample-{number:03}"), None))
        .collect();
    let perft = data_lines(PERFT)
        .enumerate()
        .map(|(index, line)| {
            let fen = line.split(';').next().map(str::trim_end);
            (format!("perft-{}", index + 1), fen)
        })
        .collect();
    let chosen = data_lines(CHOSEN)
        .map(|line| {
            let [name, fen, _case] = fields(line)?;
            Ok((name.to_owned(), Some(fen)))
        })
        .collect::<Result<_, String>>()?;
    Ok([sample, perft, chosen])
}

/// The first way `listed` differs from what is staged for the position, if
/// any: the position's own hash, the number of moves, a move in its place,
/// or the FEN or hash of the position a move leads to.
fn first_difference(expected: &Staged, hash: u64, listed: &[Listed]) -> Option<String> {
    if hash != expected.hash {
        return Some(format!(
            "position hash {hash:016x}, staged {:016x}",
            expected.hash
        ));
    }
    let place = listed
        .iter()
        .zip(&expected.moves)
        .position(|(actual, staged)| actual != staged);
    if let Some(place) = place
        && let (Some(actual), Some(staged)) = (listed.get(place), expected.moves.get(place))
    {
        return Some(format!(
            "move {} of {} is {actual}, staged {staged}",
            place + 1,
            listed.len()
        ));
    }
    (listed.len() != expected.moves.len()).then(|| {
        format!(
            "{} legal moves, staged {}",
            listed.len(),
            expected.moves.len()
        )
    })
}

/// A staged position on which every kind of difference is planted in turn.
#[test]
fn every_kind_of_difference_is_reported() -> TestResult {
    let staged = staged_positions()?;
    let expected = staged
        .iter()
        .find(|position| position.moves.len() > 2)
        .ok_or("no staged position has three legal moves")?;
    let moves = &expected.moves;
    assert_eq!(first_difference(expected, expected.hash, moves), None);

    let mut swapped = moves.clone();
    swapped.swap(1, 2);
    let mut other_fen = moves.clone();
    let mut other_hash = moves.clone();
    if let (Some(fen), Some(hash)) = (other_fen.get_mut(1), other_hash.get_mut(1)) {
        fen.fen.push_str(" x");
        hash.hash ^= 1;
    }
    let mut extra = moves.clone();
    extra.extend(moves.first().cloned());
    for (case, hash, listed, reported) in [
        (
            "the position's hash",
            expected.hash ^ 1,
            moves.as_slice(),
            "position hash ",
        ),
        ("two moves swapped", expected.hash, &swapped, "move 2 of "),
        ("another FEN", expected.hash, &other_fen, "move 2 of "),
        ("another hash", expected.hash, &other_hash, "move 2 of "),
        (
            "a move missing",
            expected.hash,
            moves.get(1..).unwrap_or_default(),
            "move 1 of ",
        ),
        (
            "the last move missing",
            expected.hash,
            moves.split_last().map_or(&[][..], |(_, rest)| rest),
            "legal moves, staged ",
        ),
        (
            "a move too many",
            expected.hash,
            &extra,
            "legal moves, staged ",
        ),
    ] {
        let difference = first_difference(expected, hash, listed)
            .ok_or_else(|| format!("{case}: no difference reported"))?;
        assert!(difference.contains(reported), "{case}: {difference}");
    }
    Ok(())
}

/// Each move of `refused.tsv` is legal in its second position and not in
/// its first.
///
/// fisher-8mk.2 adds here, for each line: take the `Move` that
/// `legal_move` gives in the second position, play it on the first
/// position, and assert that the play is refused and that the first
/// position is unchanged (its FEN and position hash). Checking only that
/// `legal_move` finds no move in the first position, as this test does
/// today, would still pass if playing a move skipped the check.
#[test]
fn each_refused_move_is_legal_only_in_its_second_position() -> TestResult {
    let mut cases = 0;
    for line in data_lines(REFUSED) {
        let [name, refused, uci, legal, _why] = fields(line)?;
        let (from, to, promotion) = squares(uci)?;
        let movement = Position::from_fen(legal)?
            .legal_move(from, to, promotion)
            .ok_or_else(|| format!("{name}: expected {uci} to be legal at {legal}"))?;
        let position = Position::from_fen(refused)?;
        let fen = position.to_fen();
        let hash = position.position_hash();
        assert!(
            position.play(movement).is_none(),
            "{name}: {uci} at {refused}"
        );
        assert_eq!(position.to_fen(), fen, "{name}: FEN after refusing {uci}");
        assert_eq!(
            position.position_hash(),
            hash,
            "{name}: hash after refusing {uci}"
        );
        cases += 1;
    }
    assert_eq!(cases, 26, "staged refused moves");
    Ok(())
}

fn staged_positions() -> Result<Vec<Staged>, Box<dyn Error>> {
    let mut staged: Vec<Staged> = Vec::new();
    let mut counts = Vec::new();
    for line in data_lines(MOVES) {
        match line.split_once('\t') {
            Some(("position", _)) => {
                let [_, name, fen, hash, count] = fields(line)?;
                staged.push(Staged {
                    name,
                    fen,
                    hash: u64::from_str_radix(hash, 16)?,
                    moves: Vec::new(),
                });
                counts.push(count.parse::<usize>()?);
            }
            Some(("move", _)) => {
                let [_, uci, fen, hash] = fields(line)?;
                staged
                    .last_mut()
                    .ok_or("a move line before any position line")?
                    .moves
                    .push(Listed {
                        uci: uci.to_owned(),
                        fen: fen.to_owned(),
                        hash: u64::from_str_radix(hash, 16)?,
                    });
            }
            _ => return Err(format!("unknown line in moves.tsv: {line:?}").into()),
        }
    }
    for (position, count) in staged.iter().zip(counts) {
        if position.moves.len() != count {
            return Err(format!(
                "{} lists {} moves under a count of {count}",
                position.name,
                position.moves.len()
            )
            .into());
        }
    }
    Ok(staged)
}

fn data_lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn fields<const N: usize>(line: &'static str) -> Result<[&'static str; N], String> {
    line.split('\t')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| format!("expected {N} tab-separated fields in {line:?}"))
}

fn squares(uci: &str) -> Result<(Square, Square, Option<Promotion>), String> {
    let square = |range| uci.get(range).and_then(Square::parse);
    let promotion = match uci.get(4..) {
        Some("") => None,
        Some("n") => Some(Promotion::Knight),
        Some("b") => Some(Promotion::Bishop),
        Some("r") => Some(Promotion::Rook),
        Some("q") => Some(Promotion::Queen),
        _ => return Err(format!("unreadable move {uci}")),
    };
    match (square(0..2), square(2..4)) {
        (Some(from), Some(to)) => Ok((from, to, promotion)),
        _ => Err(format!("unreadable move {uci}")),
    }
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

#![cfg(test)]
//! The staged exchanges of `expectations/past-the-horizon/exchanges.tsv`:
//! positions where the search chooses today a capture or promotion that is
//! taken back past the horizon. The score of each was counted by hand, and
//! python-chess's reference confirms it (`reference.txt` beside the file).
//! fisher-esh.5 must choose one of the listed root moves, never the move of
//! today, with exactly that score.

use std::error::Error;

use rules::Position;

use super::{Draws, Search, compare, exported, one_variation, standing_in};
use crate::tests::{
    comparison::move_text,
    draws::{data_lines, uci_score},
    plain_minimax::{Breakage, Horizon},
};

type TestResult = Result<(), Box<dyn Error>>;

const EXCHANGES: &str = include_str!("../../../../../expectations/past-the-horizon/exchanges.tsv");

/// The successor of `EXCHANGES` under `PeSTO`'s tables (fisher-b2e.3), staged
/// for fisher-b2e.4 to move over it: the same positions and moves of today,
/// with the scores and best moves of reference.py `--past-the-horizon
/// --evaluation=tables`.
const EXCHANGES_UNDER_THE_TABLES: &str =
    include_str!("../../../../../expectations/piece-square-tables/past-the-horizon/exchanges.tsv");

/// One staged exchange.
struct Exchange<'a> {
    name: &'a str,
    fen: &'a str,
    depth: u8,
    /// The root move the search chooses today, taken back past the horizon.
    today: &'a str,
    /// The score counted by hand, in UCI form.
    score: &'a str,
    /// Every root move that reaches it.
    best: Vec<&'a str>,
}

fn exchanges() -> Result<Vec<Exchange<'static>>, Box<dyn Error>> {
    exchanges_of(EXCHANGES)
}

fn exchanges_of(staged: &'static str) -> Result<Vec<Exchange<'static>>, Box<dyn Error>> {
    data_lines(staged)
        .map(|fields| match fields.as_slice() {
            [name, fen, depth, today, score, best] => Ok(Exchange {
                name,
                fen,
                depth: depth.parse()?,
                today,
                score,
                best: best.split(' ').collect(),
            }),
            _ => Err(format!("exchanges.tsv: a line with {} fields", fields.len()).into()),
        })
        .collect()
}

/// The search does not choose today's move, scores the hand count, and
/// chooses one of the listed root moves.
fn check_exchange(search: &Search, exchange: &Exchange<'_>) -> Result<(), String> {
    let position = Position::from_fen(exchange.fen).map_err(|error| error.to_string())?;
    let name = exchange.name;
    let result = one_variation(search, &[], &position, exchange.depth)
        .ok_or_else(|| format!("{name}: no finished depth"))?;
    let chosen = result.best_move.map(move_text).unwrap_or_default();
    if chosen == exchange.today {
        return Err(format!(
            "{name}: the search chooses {chosen}, which is taken back past the horizon"
        ));
    }
    if uci_score(result.score) != exchange.score {
        return Err(format!(
            "{name}: the search scores {}, not the hand count {}",
            uci_score(result.score),
            exchange.score
        ));
    }
    if !exchange.best.contains(&chosen.as_str()) {
        return Err(format!(
            "{name}: the search chooses {chosen}, not one of {}",
            exchange.best.join(" ")
        ));
    }
    Ok(())
}

/// Every exchange's check and the comparison with the reference, the first
/// error of each, or "" where both pass.
fn errors(search: &Search) -> Result<Vec<String>, Box<dyn Error>> {
    errors_of(search, EXCHANGES)
}

fn errors_of(search: &Search, staged: &'static str) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(exchanges_of(staged)?
        .iter()
        .map(|exchange| {
            check_exchange(search, exchange)
                .and_then(|()| {
                    let position =
                        Position::from_fen(exchange.fen).map_err(|error| error.to_string())?;
                    compare(
                        search,
                        Draws::SecondOccurrence,
                        Horizon::LookPast,
                        &[],
                        &position,
                        exchange.depth,
                    )
                })
                .err()
                .unwrap_or_default()
        })
        .collect())
}

#[test]
fn exchanges_tsv_holds_seven_exchanges_none_choosing_the_move_of_today() -> TestResult {
    let exchanges = exchanges()?;
    assert_eq!(exchanges.len(), 7);
    for exchange in &exchanges {
        assert!(
            !exchange.best.contains(&exchange.today),
            "{}",
            exchange.name
        );
    }
    Ok(())
}

#[test]
fn the_reference_meets_every_exchange() -> TestResult {
    let errors = errors(&standing_in(Draws::SecondOccurrence, Horizon::LookPast))?;
    assert_eq!(errors, [""; 7]);
    Ok(())
}

/// The staged successor holds the same seven exchanges, none choosing the
/// move of today, and a search that stops at the horizon still chooses
/// each move of today there.
#[test]
fn the_staged_exchanges_under_the_tables_keep_the_moves_of_today() -> TestResult {
    let today = exchanges()?;
    let staged = exchanges_of(EXCHANGES_UNDER_THE_TABLES)?;
    assert_eq!(staged.len(), 7);
    for (before, after) in today.iter().zip(&staged) {
        assert_eq!(
            (before.name, before.fen, before.depth, before.today),
            (after.name, after.fen, after.depth, after.today)
        );
        assert!(!after.best.contains(&after.today), "{}", after.name);
    }
    Ok(())
}

/// `the_reference_meets_every_exchange` on the staged successor.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_reference_meets_every_exchange_under_the_tables() -> TestResult {
    let errors = errors_of(
        &standing_in(Draws::SecondOccurrence, Horizon::LookPast),
        EXCHANGES_UNDER_THE_TABLES,
    )?;
    assert_eq!(errors, [""; 7]);
    Ok(())
}

#[test]
fn stopping_at_the_horizon_chooses_the_move_of_today_in_every_exchange() -> TestResult {
    let errors = errors(&standing_in(Draws::SecondOccurrence, Horizon::Material))?;
    for (error, exchange) in errors.iter().zip(exchanges()?) {
        assert!(
            error.starts_with(&format!(
                "{}: the search chooses {}, which is taken back",
                exchange.name, exchange.today
            )),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn every_broken_reference_fails_an_exchange() -> TestResult {
    broken_references_at_the_exchanges(EXCHANGES, &BROKEN)
}

/// The check above on the staged successor of the exchanges, under
/// `PeSTO`'s tables (fisher-b2e.3). Every message of `BROKEN_UNDER_THE_TABLES`
/// comes from expectations/piece-square-tables/broken-exchanges.py, which
/// builds each broken reference and the checks of `errors` in Python, and
/// prints `BROKEN` as committed when run by the material count.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn every_broken_reference_fails_an_exchange_under_the_tables() -> TestResult {
    broken_references_at_the_exchanges(EXCHANGES_UNDER_THE_TABLES, &BROKEN_UNDER_THE_TABLES)
}

fn broken_references_at_the_exchanges(
    staged: &'static str,
    expected: &[[&str; 7]; 4],
) -> TestResult {
    let errors = Breakage::ALL
        .into_iter()
        .map(|breakage| {
            errors_of(
                &standing_in(Draws::SecondOccurrence, Horizon::Broken(breakage)),
                staged,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(errors, expected);
    Ok(())
}

/// What each broken reference of `Breakage::ALL` gives for the seven
/// exchanges. No exchange ends in checkmate, so scoring one by material
/// changes nothing here; the mates in two see it.
const BROKEN: [[&str; 7]; 4] = [
    // Without standing pat, the side past the horizon must take whatever it
    // can: unchosen root moves change score, and Black must take back on e5
    // and on d5 with the rooks.
    [
        "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1 after 0 earlier positions at depth 1: \
         the search scores d1h5 cp -100, the reference cp 700",
        "en passant opens a file: the search scores cp 300, not the hand count cp -100",
        "",
        "",
        "7r/1P6/8/2p5/8/3N4/6K1/k7 w - - 0 1 after 0 earlier positions at depth 1: \
         the search scores d3b2 cp -600, the reference cp -500",
        "a capture at the second ply taken back: the search scores cp 600, not the hand count cp 700",
        "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1 after 0 earlier positions at depth 1: \
         the search scores b5c6 cp 0, the reference cp 800",
    ],
    // Standing pat in check, Black need not answer Qxd5+, which forks king
    // and rook, nor Qa6+, after which Qxb6+ wins the pawn; and variations
    // end in check.
    [
        "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1: principal variation ends in check after 1 plies, \
         where the side to move may not stand pat",
        "",
        "",
        "a capture that gives check, so that every reply is searched: the search scores cp 0, not the hand count cp 500",
        "",
        "1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w - - 0 1: principal variation ends in check after 3 plies, \
         where the side to move may not stand pat",
        "a capture that stalemates past the horizon (D151): the search scores cp 800, not the hand count cp 900",
    ],
    // Without captures past the horizon, every exchange looks as it does
    // today.
    [
        "a queen takes a defended pawn: the search chooses d1d5, which is taken back past the horizon",
        "en passant opens a file: the search chooses e5d6, which is taken back past the horizon",
        "an exchange that comes out even: the search chooses e4f6, which is taken back past the horizon",
        "a capture that gives check, so that every reply is searched: the search chooses h1h4, which is taken back past the horizon",
        "a promotion to a queen taken at once: the search chooses b7b8q, which is taken back past the horizon",
        "a capture at the second ply taken back: the search chooses c1h6, which is taken back past the horizon",
        "a capture that stalemates past the horizon (D151): the search scores cp 800, not the hand count cp 900",
    ],
    [""; 7],
];

/// `BROKEN` under `PeSTO`'s tables, on the staged successor of the
/// exchanges: `python3 -I broken-exchanges.py --evaluation=tables
/// past-the-horizon/exchanges.tsv` in expectations/piece-square-tables/.
/// Standing pat in check changes nothing at the first exchange under the
/// tables, where d1g4, the best move, gives no check; each of the first
/// three breakages still fails at least one exchange, and no exchange ends
/// in checkmate, so scoring one by the evaluation changes nothing.
const BROKEN_UNDER_THE_TABLES: [[&str; 7]; 4] = [
    [
        "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1 after 0 earlier positions at depth 1: the search scores d1d4 cp -113, the reference cp 793",
        "en passant opens a file: the search scores cp 331, not the hand count cp -83",
        "",
        "",
        "7r/1P6/8/2p5/8/3N4/6K1/k7 w - - 0 1 after 0 earlier positions at depth 1: the search scores d3b4 cp -556, the reference cp -272",
        "a capture at the second ply taken back: the search scores cp 613, not the hand count cp 718",
        "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1 after 0 earlier positions at depth 1: the search scores b5c6 cp 0, the reference cp 851",
    ],
    [
        "",
        "",
        "",
        "a capture that gives check, so that every reply is searched: the search scores cp 109, not the hand count cp 541",
        "",
        "1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w - - 0 1 after 0 earlier positions at depth 2: the search scores d3c3 cp 389, the reference cp 29",
        "a capture that stalemates past the horizon (D151): the search scores cp 914, not the hand count cp 935",
    ],
    [
        "a queen takes a defended pawn: the search chooses d1d5, which is taken back past the horizon",
        "en passant opens a file: the search chooses e5d6, which is taken back past the horizon",
        "an exchange that comes out even: the search chooses e4f6, which is taken back past the horizon",
        "a capture that gives check, so that every reply is searched: the search chooses h1h4, which is taken back past the horizon",
        "a promotion to a queen taken at once: the search chooses b7b8q, which is taken back past the horizon",
        "a capture at the second ply taken back: the search chooses c1h6, which is taken back past the horizon",
        "a capture that stalemates past the horizon (D151): the search scores cp 914, not the hand count cp 935",
    ],
    [""; 7],
];

#[test]
fn the_search_meets_every_exchange() -> TestResult {
    let errors = errors(&exported)?;
    assert_eq!(errors, [""; 7]);
    Ok(())
}

/// `the_search_meets_every_exchange` on the staged successor.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_search_meets_every_exchange_under_the_tables() -> TestResult {
    let errors = errors_of(&exported, EXCHANGES_UNDER_THE_TABLES)?;
    assert_eq!(errors, [""; 7]);
    Ok(())
}

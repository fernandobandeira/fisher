#![cfg(test)]
//! The root ranking under `Syzygy50MoveRule` (fisher-a2q.11, fisher-r6y
//! D154 and D159), against `verification/expectations/syzygy/options/root-moves.tsv`:
//! each root move's rank and D154 score in four cases, with the `KRBvKR` pair
//! and with its WDL file alone, each with the rule on and off. Staged on
//! 2026-12-03 after the second review of #239, by an author who implements
//! none of fisher-a2q.10 to fisher-a2q.12.
//!
//! `check_ranks` compares a ranking with one case. Three rankings are run:
//!
//! - the reference below, Stockfish 19's `rank_root_moves` written again on
//!   shakmaty-syzygy, gives all four cases;
//! - the search's ranking, checked in all four cases by staged.rs;
//! - the reference with a rule-off win promoted to the full win rank,
//!   which fails even though the D154 scores match.

use std::error::Error;

use rules::Position;
use shakmaty::{CastlingMode, Chess, Position as _};

use super::super::{chess_position, data_lines, move_text};
use crate::tests::{
    draw_rules::{fifty_move_rule, third_occurrence},
    table_rules::{Settings, Tables, WITH_CURSED_WIN, WITH_CURSED_WIN_WDL, tables_with},
    with_probe_timeout,
};

#[path = "staged.rs"]
mod staged;

type TestResult = Result<(), Box<dyn Error>>;

const ROOT_MOVES: &str =
    include_str!("../../../../../../verification/expectations/syzygy/options/root-moves.tsv");

/// Stockfish's `MAX_DTZ` (`src/syzygy/tbprobe.h`).
const MAX_DTZ: i32 = 1 << 18;

/// One of the four cases of `root-moves.tsv`: the tables, with DTZ or with
/// the WDL file of the pair alone, and the rule.
#[derive(Clone, Copy, Debug)]
pub(super) struct Case {
    pub(super) directories: &'static [&'static str],
    pub(super) rule50: bool,
    slot: usize,
}

pub(super) const CASES: [Case; 4] = [
    Case {
        directories: WITH_CURSED_WIN,
        rule50: true,
        slot: 0,
    },
    Case {
        directories: WITH_CURSED_WIN,
        rule50: false,
        slot: 1,
    },
    Case {
        directories: WITH_CURSED_WIN_WDL,
        rule50: true,
        slot: 2,
    },
    Case {
        directories: WITH_CURSED_WIN_WDL,
        rule50: false,
        slot: 3,
    },
];

/// Each root move's rank (`order`) and D154 score, by its UCI text, or
/// `None` when the tables do not rank the root.
pub(super) type Ranking = Option<Vec<(String, i128, i32)>>;

/// A ranking of a root under one case.
pub(super) type Ranker = dyn Fn(Case, &Position) -> Result<Ranking, Box<dyn Error>>;

/// The root moves of one root in `root-moves.tsv`: move, then the rank and
/// score of each case.
struct StagedRoot {
    id: String,
    fen: String,
    moves: Vec<(String, [(i32, i32); 4])>,
}

fn staged_roots() -> Result<Vec<StagedRoot>, Box<dyn Error>> {
    let fens: Vec<(String, String)> = data_lines(include_str!(
        "../../../../../../verification/expectations/syzygy/options/positions.tsv"
    ))
    .skip(1)
    .filter_map(|fields| Some(((*fields.first()?).to_owned(), (*fields.get(1)?).to_owned())))
    .collect();
    let mut roots: Vec<StagedRoot> = Vec::new();
    for fields in data_lines(ROOT_MOVES).skip(1) {
        let [id, movement, _, _, cases @ ..] = fields.as_slice() else {
            return Err(format!("root-moves.tsv: too few fields in {fields:?}").into());
        };
        if cases.iter().all(|case| *case == "-") {
            continue;
        }
        let mut parsed = [(0, 0); 4];
        for (slot, case) in parsed.iter_mut().zip(cases) {
            let [_, order, score] = case.split(' ').collect::<Vec<_>>()[..] else {
                return Err(format!("root-moves.tsv: bad case {case:?}").into());
            };
            *slot = (order.parse()?, score.parse()?);
        }
        if roots.last().is_none_or(|root| root.id != *id) {
            let fen = fens
                .iter()
                .find(|(staged, _)| staged == id)
                .ok_or_else(|| format!("{id} is not in positions.tsv"))?;
            roots.push(StagedRoot {
                id: (*id).to_owned(),
                fen: fen.1.clone(),
                moves: Vec::new(),
            });
        }
        if let Some(root) = roots.last_mut() {
            root.moves.push(((*movement).to_owned(), parsed));
        }
    }
    Ok(roots)
}

/// Compares `rank` with one case of every root of `root-moves.tsv`. Returns
/// the number of root moves checked, or the first disagreement.
pub(super) fn check_ranks(case: Case, rank: &Ranker) -> Result<usize, Box<dyn Error>> {
    let mut checked = 0;
    for root in staged_roots()? {
        let position = Position::from_fen(&root.fen)?;
        let ranked = rank(case, &position)?
            .ok_or_else(|| format!("{}: not ranked (rule {})", root.id, case.rule50))?;
        if ranked.len() != root.moves.len() {
            return Err(format!("{}: {} root moves ranked", root.id, ranked.len()).into());
        }
        for (movement, cases) in &root.moves {
            let (order, score) = cases
                .get(case.slot)
                .copied()
                .ok_or("root-moves.tsv: no such case")?;
            let (_, actual_order, actual_score) = ranked
                .iter()
                .find(|(text, _, _)| text == movement)
                .ok_or_else(|| format!("{}: {movement} not ranked", root.id))?;
            if (*actual_order, *actual_score) != (i128::from(order), score) {
                return Err(format!(
                    "{} {movement}, rule {}, {} DTZ: rank {actual_order} and score \
                     {actual_score}, not {order} and {score}",
                    root.id,
                    case.rule50,
                    if case.directories == WITH_CURSED_WIN {
                        "with"
                    } else {
                        "without"
                    },
                )
                .into());
            }
            checked += 1;
        }
    }
    Ok(checked)
}

/// Stockfish 19's `rank_root_moves` at `sf_19` (`src/syzygy/tbprobe.cpp`
/// lines 1790 to 1960) on shakmaty-syzygy, for a root given alone: by
/// `root_probe` when every probe succeeds, by `root_probe_wdl` otherwise.
/// `rankDTZ` stays false: no root here is a king and one piece, or two
/// minor pieces, against a king.
pub(super) fn reference(case: Case, position: &Position) -> Ranking {
    let tables = tables_with(
        case.directories,
        Settings {
            rule50: case.rule50,
            ..Settings::DEFAULT
        },
    );
    let root = chess_position(position);
    if root.board().occupied().count() > tables.limit_in_use()
        || !root.castles().castling_rights().is_empty()
    {
        return None;
    }
    root_probe(&tables, &root).or_else(|| root_probe_wdl(&tables, &root))
}

fn children(root: &Chess) -> Vec<(String, Chess)> {
    root.legal_moves()
        .into_iter()
        .map(|movement| {
            let mut child = root.clone();
            child.play_unchecked(movement);
            (movement.to_uci(CastlingMode::Standard).to_string(), child)
        })
        .collect()
}

/// `root_probe` (lines 1790 to 1863).
fn root_probe(tables: &Tables, root: &Chess) -> Ranking {
    let clock = i32::try_from(root.halfmoves()).unwrap_or(i32::MAX);
    let bound = if tables.rule50() {
        MAX_DTZ / 2 - 100
    } else {
        1
    };
    let mut ranked = Vec::new();
    for (text, child) in children(root) {
        let order = dtz_order(root_move_dtz(tables, root, &child)?, clock);
        ranked.push((text, i128::from(order), dtz_score(order, bound)));
    }
    Some(ranked)
}

/// The DTZ of a root move from the root (lines 1811 to 1835), or `None` when
/// its probe fails: `dtz_before_zeroing` after a capture or pawn move, 0
/// after a draw (by the fifty-move rule only with the rule, line 1819), and
/// otherwise the DTZ after it, negated and moved one ply further from 0.
fn root_move_dtz(tables: &Tables, root: &Chess, child: &Chess) -> Option<i32> {
    let line = [root.clone(), child.clone()];
    let dtz = if child.halfmoves() == 0 {
        match i8::from(-tables.wdl(child)?) {
            2 => 1,
            1 => 101,
            -1 => -101,
            -2 => -1,
            _ => 0,
        }
    } else if (tables.rule50() && fifty_move_rule(child)) || third_occurrence(&line) {
        0
    } else {
        let after = -tables.dtz(child)?;
        after + after.signum()
    };
    // A checkmating move is given a DTZ of 1 (line 1834).
    Some(if child.is_checkmate() && dtz == 2 {
        1
    } else {
        dtz
    })
}

/// The rank of a root move's DTZ at the root's halfmove clock (lines 1844 to
/// 1848), with `rankDTZ` false.
fn dtz_order(dtz: i32, clock: i32) -> i32 {
    use std::cmp::Ordering::{Equal, Greater, Less};
    match dtz.cmp(&0) {
        Greater if dtz + clock <= 99 => MAX_DTZ,
        Greater => MAX_DTZ / 2 - (dtz + clock),
        Less if -dtz * 2 + clock < 100 => -MAX_DTZ,
        Less => -MAX_DTZ / 2 + (-dtz + clock),
        Equal => 0,
    }
}

/// The D154 score of a rank (lines 1854 to 1859): a win or loss beyond the
/// bound, a cursed win or blessed loss inside it, in fisher's units.
fn dtz_score(order: i32, bound: i32) -> i32 {
    if order >= bound {
        20_000
    } else if order > -bound {
        order.signum()
    } else {
        -20_000
    }
}

/// `root_probe_wdl` (lines 1870 to 1902): a root move to a halfmove clock of
/// 100 is a draw whatever the rule (`is_draw(1)`, line 1884).
fn root_probe_wdl(tables: &Tables, root: &Chess) -> Ranking {
    let mut ranked = Vec::new();
    for (text, child) in children(root) {
        let line = [root.clone(), child.clone()];
        let wdl = if fifty_move_rule(&child) || third_occurrence(&line) {
            0
        } else {
            i8::from(-tables.wdl(&child)?)
        };
        let order = match wdl {
            2 => MAX_DTZ,
            1 => MAX_DTZ - 101,
            -1 => -MAX_DTZ + 101,
            -2 => -MAX_DTZ,
            _ => 0,
        };
        let shown = if tables.rule50() {
            wdl
        } else {
            wdl.signum() * 2
        };
        let score = match shown {
            2 => 20_000,
            1 => 1,
            -1 => -1,
            -2 => -20_000,
            _ => 0,
        };
        ranked.push((text, i128::from(order), score));
    }
    Some(ranked)
}

/// The search's ranking under the case's Syzygy settings.
pub(super) fn search_under(case: Case, position: &Position) -> Result<Ranking, Box<dyn Error>> {
    let tables = tablebase::Tablebase::open(case.directories)?;
    let position = *position;
    with_probe_timeout(move || {
        let mut earlier = crate::draws::EarlierPositions::new(&[], &position);
        earlier.push(&position);
        let probing = crate::syzygy::Probing::new(
            &tables,
            crate::TablebaseProbing {
                fifty_move_rule: case.rule50,
                ..crate::TablebaseProbing::default()
            },
        );
        Ok(ranking(
            &position,
            crate::syzygy::rank_moves(probing, &position, &[], &earlier)?,
        ))
    })
}

/// The search's ranks and scores by the UCI text of each legal move.
fn ranking(position: &Position, ranked: Option<crate::syzygy::RankedMoves>) -> Ranking {
    let ranked = ranked?;
    Some(
        position
            .legal_moves()
            .into_iter()
            .zip(ranked.ranks)
            .map(|(movement, rank)| (move_text(movement), rank.order, rank.score))
            .collect(),
    )
}

#[test]
fn the_reference_gives_every_staged_rank_in_the_four_cases() -> TestResult {
    for case in CASES {
        // cursed-root and cursed-root@99, 27 root moves each, and blessed-root, 16.
        assert_eq!(
            check_ranks(case, &|case, position| Ok(reference(case, position)))?,
            70,
            "{case:?}"
        );
    }
    Ok(())
}

#[test]
fn the_search_gives_every_staged_rank_with_the_rule() -> TestResult {
    for case in CASES.into_iter().filter(|case| case.rule50) {
        assert_eq!(check_ranks(case, &search_under)?, 70, "{case:?}");
    }
    Ok(())
}

/// Broken: a move that the rule's absence shows as a win takes the rank of a
/// win that converts in time, `MAX_DTZ`, whatever its distance. Every score
/// stays right, so the sessions and the replay, which read scores, pass.
fn full_win_rank(case: Case, position: &Position) -> Ranking {
    reference(case, position).map(|ranked| {
        ranked
            .into_iter()
            .map(|(text, order, score)| {
                let promoted = !case.rule50 && score == 20_000;
                (
                    text,
                    if promoted { i128::from(MAX_DTZ) } else { order },
                    score,
                )
            })
            .collect()
    })
}

#[test]
fn a_ranking_that_gives_a_rule_off_win_the_full_win_rank_fails() {
    let first = |case| {
        check_ranks(case, &|case, position| Ok(full_win_rank(case, position)))
            .map_or_else(|error| error.to_string(), |_| String::new())
    };
    assert_eq!(first(CASES[0]), "");
    assert_eq!(
        first(CASES[1]),
        "cursed-root d2e3, rule false, with DTZ: rank 262144 and score 20000, not 130956 and 20000"
    );
    assert_eq!(first(CASES[2]), "");
    assert_eq!(
        first(CASES[3]),
        "cursed-root d2e3, rule false, without DTZ: rank 262144 and score 20000, not 262043 and 20000"
    );
}

#[test]
fn rule_off_dtz_uses_the_real_halfmove_clock_above_100() -> TestResult {
    let root = Position::from_fen("8/3B4/8/1R6/5r2/8/3K4/5k2 w - - 101 1")?;
    let case = CASES[1];
    let mut expected = reference(case, &root).ok_or("reference did not rank the root")?;
    // Review of #240: d2e3 has DTZ 116, so its rank is 131072 - (116 + 101).
    assert!(expected.iter().any(|(movement, rank, score)| {
        movement == "d2e3" && *rank == 130_855 && *score == 20_000
    }));
    let mut actual = search_under(case, &root)?.ok_or("search did not rank the root")?;
    expected.sort_unstable();
    actual.sort_unstable();
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn rule_off_dtz_preserves_rank_order_at_large_halfmove_clocks() -> TestResult {
    for clock in [3_000_000_000_u64, u64::MAX] {
        let root = Position::from_fen(&format!("8/3B4/8/1R6/5r2/4K3/8/5k2 b - - {clock} 1"))?;
        let ranked = search_under(CASES[1], &root)?.ok_or("search did not rank the root")?;
        let order = |text: &str| {
            ranked
                .iter()
                .find(|(movement, _, _)| movement == text)
                .map(|(_, order, _)| *order)
                .ok_or_else(|| format!("missing rank for {text}"))
        };
        // Astra's review of #240 gave the root DTZ magnitudes 115 and 2.
        assert_eq!(order("f4c4")? - order("f1g2")?, 113, "clock {clock}");
    }
    Ok(())
}

#![cfg(test)]
//! The reference's own witness for the Syzygy tables (fisher-wkh.4): plain
//! minimax with the draws and the tables of fisher-r6y D128, probing through
//! shakmaty-syzygy, gives every root score that `expectations/syzygy/search/`
//! staged from python-chess's reference. Each rule of D128 is seen to fail
//! the check once, broken. Nothing here runs the search that `search`
//! exports; fisher-wkh.5 compares it with this reference.

use std::error::Error;

use rules::{Move, Position};
use shakmaty::{Bitboard, CastlingMode, Chess, EnPassantMode, FromSetup as _, Position as _};

use super::{
    comparison::{move_text, score_value, visit_comparison_corpus},
    draws::{data_lines, uci_score},
    plain_minimax::{
        TableSearch, chess_position, plain_minimax_after, plain_minimax_with_tables,
        scored_variations_after, scored_variations_with_tables,
    },
    principal_variation,
    table_rules::{
        COMMITTED, EMPTY, Probe, TABLE_WIN, TableRule, Tables, d128, probe_score, tables,
    },
};
use crate::Score;

type TestResult = Result<(), Box<dyn Error>>;

const ROOT_SCORES: &str = include_str!("../../../../expectations/syzygy/search/root-scores.tsv");

/// One finished depth of a session in `root-scores.tsv`.
struct StagedDepth<'a> {
    session: &'a str,
    fen: &'a str,
    with_tables: bool,
    depth: u8,
    /// Root move, score as UCI writes it, and the principal variation or `{pv}`.
    root_moves: Vec<(&'a str, &'a str, &'a str)>,
}

fn staged_depths() -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    let mut depths: Vec<StagedDepth<'static>> = Vec::new();
    for fields in data_lines(ROOT_SCORES) {
        let [
            session,
            fen,
            tables,
            depth,
            root_move,
            score,
            variation,
            _robust,
        ] = fields[..]
        else {
            return Err(format!("root-scores.tsv: expected 8 fields in {fields:?}").into());
        };
        let depth = depth.parse()?;
        let same = depths
            .last()
            .is_some_and(|last| last.session == session && last.depth == depth);
        if !same {
            depths.push(StagedDepth {
                session,
                fen,
                with_tables: tables != "-",
                depth,
                root_moves: Vec::new(),
            });
        }
        if let Some(last) = depths.last_mut() {
            last.root_moves.push((root_move, score, variation));
        }
    }
    Ok(depths)
}

/// Scores every root move of a root, with the committed tables or none.
type Reference = dyn Fn(bool, &Position, u8) -> Vec<(Score, Vec<Move>)>;

/// Checks a reference against every root move of `root-scores.tsv`. Returns
/// the number of root moves checked, or the first disagreement.
fn check_root_scores(reference: &Reference) -> Result<usize, Box<dyn Error>> {
    let mut checked = 0;
    for staged in staged_depths()? {
        let root = Position::from_fen(staged.fen)?;
        let variations = reference(staged.with_tables, &root, staged.depth);
        let case = format!("{} at depth {}", staged.session, staged.depth);
        if variations.len() != staged.root_moves.len() {
            return Err(format!(
                "{case}: {} root moves, not {}",
                variations.len(),
                staged.root_moves.len()
            )
            .into());
        }
        for &(root_move, score, variation) in &staged.root_moves {
            let (actual_score, moves) = variations
                .iter()
                .find(|(_, moves)| {
                    moves.first().map(|&first| move_text(first)).as_deref() == Some(root_move)
                })
                .ok_or_else(|| format!("{case}: no variation starts with {root_move}"))?;
            let actual_score = uci_score(*actual_score);
            if actual_score != score {
                return Err(
                    format!("{case}: {root_move} scores {actual_score}, not {score}").into(),
                );
            }
            let actual: Vec<_> = moves.iter().copied().map(move_text).collect();
            if variation != "{pv}" && actual.join(" ") != variation {
                return Err(format!(
                    "{case}: the variation of {root_move} is {}, not {variation}",
                    actual.join(" ")
                )
                .into());
            }
            checked += 1;
        }
    }
    Ok(checked)
}

/// The reference with `rule` deciding the probes of the committed tables.
fn under_rule(rule: TableRule) -> impl Fn(bool, &Position, u8) -> Vec<(Score, Vec<Move>)> {
    move |with_tables, position, depth| {
        if with_tables {
            let search = TableSearch {
                tables: tables(COMMITTED),
                rule,
            };
            scored_variations_with_tables(&search, &[], position, depth, usize::MAX)
        } else {
            scored_variations_after(&[], position, depth, usize::MAX)
        }
    }
}

/// What a broken reference gives on `root-scores.tsv`.
fn first_disagreement(rule: TableRule) -> String {
    check_root_scores(&under_rule(rule)).map_or_else(|error| error.to_string(), |_| String::new())
}

#[test]
fn the_committed_tables_go_up_to_four_pieces_and_the_empty_directory_holds_none() {
    assert_eq!(tables(COMMITTED).largest(), 4, "largest committed table");
    assert_eq!(
        tables(EMPTY).largest(),
        0,
        "largest table of the empty directory"
    );
}

#[test]
fn the_reference_gives_every_staged_root_score() -> TestResult {
    let checked = check_root_scores(&under_rule(d128))?;
    assert_eq!(checked, 674, "root moves in root-scores.tsv");
    Ok(())
}

/// With a directory that holds no table, the reference is the reference of
/// the revision before: every score, every root move's score and every node
/// count of `plain_minimax_after`, over fisher-4yn's corpus at its depths.
#[test]
fn with_no_table_the_reference_gives_what_it_gave_before() -> TestResult {
    visit_comparison_corpus(|position, depth| {
        let with_tables = plain_minimax_with_tables(EMPTY, &[], position, depth);
        let before = plain_minimax_after(&[], position, depth);
        let case = format!("{} at depth {depth}", position.to_fen());
        assert_eq!(with_tables.score, before.score, "score of {case}");
        assert_eq!(
            with_tables.root_moves, before.root_moves,
            "root moves of {case}"
        );
        assert_eq!(with_tables.nodes, before.nodes, "nodes of {case}");
        Ok(())
    })
}

/// The same on the staged roots, where the committed tables do change
/// scores: with no table, every root move scores as without a path.
#[test]
fn with_no_table_the_staged_roots_score_as_without_a_path() -> TestResult {
    for staged in staged_depths()?.iter().filter(|staged| !staged.with_tables) {
        let root = Position::from_fen(staged.fen)?;
        let empty = TableSearch {
            tables: tables(EMPTY),
            rule: d128,
        };
        assert_eq!(
            scored_variations_with_tables(&empty, &[], &root, staged.depth, usize::MAX),
            scored_variations_after(&[], &root, staged.depth, usize::MAX),
            "{} at depth {}",
            staged.session,
            staged.depth
        );
    }
    Ok(())
}

/// Every literal variation of `root-scores.tsv` replays under D5, a
/// variation that ends at a table position included.
#[test]
fn every_staged_variation_replays() -> TestResult {
    let committed = tables(COMMITTED);
    let empty = tables(EMPTY);
    let mut replayed = 0;
    for staged in staged_depths()? {
        let root = chess_position(&Position::from_fen(staged.fen)?);
        let used: &Tables = if staged.with_tables {
            &committed
        } else {
            &empty
        };
        for &(root_move, score, variation) in &staged.root_moves {
            if variation == "{pv}" {
                continue;
            }
            let value = staged_value(score)?;
            principal_variation::verify_with_tables(
                |position, ply| used.score_at(position, ply),
                &[],
                &root,
                staged.depth,
                value,
                variation.split(' '),
            )
            .map_err(|error| format!("{} {root_move}: {error}", staged.session))?;
            replayed += 1;
        }
    }
    assert!(replayed > 0, "no literal variation in root-scores.tsv");
    Ok(())
}

/// A score as UCI writes it, in the replay's units.
fn staged_value(score: &str) -> Result<i32, Box<dyn Error>> {
    match score.split_once(' ') {
        Some(("cp", value)) => Ok(value.parse()?),
        Some(("mate", moves)) => {
            let moves: i32 = moves.parse()?;
            let plies = if moves > 0 { 2 * moves - 1 } else { -2 * moves };
            let value = principal_variation::MATE_SCORE - plies;
            Ok(if moves > 0 { value } else { -value })
        }
        _ => Err(format!("not a UCI score: {score}").into()),
    }
}

/// The replay seen failing: a variation that ends at a table position with
/// a score other than the table's, and the same variation without tables,
/// where it ends before the depth.
#[test]
fn the_replay_rejects_a_table_position_with_another_score() -> TestResult {
    let root = chess_position(&Position::from_fen("8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1")?);
    let committed = tables(COMMITTED);
    let score_at = |position: &Chess, ply| committed.score_at(position, ply);
    principal_variation::verify_with_tables(score_at, &[], &root, 2, 19_999, ["d4e5"])?;
    let wrong = principal_variation::verify_with_tables(score_at, &[], &root, 2, 400, ["d4e5"])
        .map_or_else(|error| error, |()| String::new());
    assert_eq!(
        wrong,
        "8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1: principal variation ends at a table position \
         after 1 plies, so the score is 19999, not 400"
    );
    let without = principal_variation::verify_after(&[], &root, 2, 19_999, ["d4e5"])
        .map_or_else(|error| error, |()| String::new());
    assert_eq!(
        without,
        "8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1: principal variation expected 2 plies, got 1"
    );
    Ok(())
}

// Each rule of D128, broken once, fails the check of the staged scores.

/// Probes at the horizon too.
fn at_the_horizon(tables: &Tables, position: &Chess, ply: u8, _: usize) -> Option<Probe> {
    d128(tables, position, ply, 1)
}

#[test]
fn a_reference_that_probes_at_the_horizon_fails() {
    assert_eq!(
        first_disagreement(at_the_horizon),
        "won-capture at depth 1: d4e5 scores cp 19999, not cp 400"
    );
}

/// Gives a win the same score at every ply.
fn not_falling_with_the_ply(
    tables: &Tables,
    position: &Chess,
    ply: u8,
    remaining: usize,
) -> Option<Probe> {
    d128(tables, position, ply, remaining).map(|probe| match probe {
        Probe::Lower(_) => Probe::Lower(TABLE_WIN),
        Probe::Upper(_) => Probe::Upper(-TABLE_WIN),
        exact @ Probe::Exact(_) => exact,
    })
}

#[test]
fn a_reference_whose_win_does_not_fall_with_the_ply_fails() {
    assert_eq!(
        first_disagreement(not_falling_with_the_ply),
        "won-capture at depth 2: d4e5 scores cp 20000, not cp 19999"
    );
}

/// Probes whatever the halfmove clock.
fn at_any_clock(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    let pieces = position.board().occupied().count();
    let castling = position.castles().castling_rights().is_empty();
    (remaining > 0 && pieces <= tables.largest() && castling)
        .then(|| tables.wdl(position).map(|wdl| probe_score(wdl, ply)))
        .flatten()
}

#[test]
fn a_reference_that_probes_at_any_halfmove_clock_fails() {
    assert_eq!(
        first_disagreement(at_any_clock),
        "won-capture-castling at depth 2: e1f2 scores cp 19999, not cp 400"
    );
}

/// Probes whatever the castling rights, reading the position as if it had
/// none: no table holds a castling right.
fn despite_castling(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    let pieces = position.board().occupied().count();
    if remaining == 0 || pieces > tables.largest() || position.halfmoves() != 0 {
        return None;
    }
    let mut setup = position.to_setup(EnPassantMode::Legal);
    setup.castling_rights = Bitboard::EMPTY;
    let without = Chess::from_setup(setup, CastlingMode::Standard)
        .unwrap_or_else(|error| unreachable!("{position:?} without castling: {error}"));
    tables.wdl(&without).map(|wdl| probe_score(wdl, ply))
}

#[test]
fn a_reference_that_probes_despite_a_castling_right_fails() {
    assert_eq!(
        first_disagreement(despite_castling),
        "castling-right-kept at depth 2: b3a2 scores cp -19999, not cp -400"
    );
}

/// Returns a win or a loss at once, as if every bound cut.
fn every_bound_cuts(tables: &Tables, position: &Chess, ply: u8, remaining: usize) -> Option<Probe> {
    d128(tables, position, ply, remaining).map(|probe| match probe {
        Probe::Lower(score) | Probe::Upper(score) | Probe::Exact(score) => Probe::Exact(score),
    })
}

#[test]
fn a_reference_that_returns_every_bound_at_once_fails() {
    assert_eq!(
        first_disagreement(every_bound_cuts),
        "won-capture-mate at depth 4: h5h7 scores cp 19999, not mate 2"
    );
}

/// Searches a drawn table position as if no table held it.
fn draws_as_material(
    tables: &Tables,
    position: &Chess,
    ply: u8,
    remaining: usize,
) -> Option<Probe> {
    d128(tables, position, ply, remaining).filter(|&probe| probe != Probe::Exact(0))
}

#[test]
fn a_reference_that_ignores_a_drawn_table_fails() {
    assert_eq!(
        first_disagreement(draws_as_material),
        "won-capture at depth 3: d4d5 scores cp 100, not cp 0"
    );
}

/// The probe's score is the one D128 gives, at ply 3.
#[test]
fn a_probe_scores_as_d128_says() {
    use shakmaty_syzygy::Wdl;
    assert_eq!(probe_score(Wdl::Win, 3), Probe::Lower(19_997));
    assert_eq!(probe_score(Wdl::CursedWin, 3), Probe::Exact(1));
    assert_eq!(probe_score(Wdl::Draw, 3), Probe::Exact(0));
    assert_eq!(probe_score(Wdl::BlessedLoss, 3), Probe::Exact(-1));
    assert_eq!(probe_score(Wdl::Loss, 3), Probe::Upper(-19_997));
}

#[test]
fn the_staged_scores_read_back() -> TestResult {
    assert_eq!(staged_value("cp 19999")?, 19_999);
    assert_eq!(staged_value("mate 2")?, principal_variation::MATE_SCORE - 3);
    assert_eq!(
        staged_value("mate -1")?,
        2 - principal_variation::MATE_SCORE
    );
    assert_eq!(score_value(Score::Centipawns(-19_999)), -19_999);
    Ok(())
}

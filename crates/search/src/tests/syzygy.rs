#![cfg(test)]
//! The reference's own witness for the Syzygy tables (fisher-wkh.4): plain
//! minimax with the draws and the tables of fisher-r6y D128, probing through
//! shakmaty-syzygy, gives every root score that `verification/expectations/syzygy/search/`
//! staged from python-chess's reference. Each rule of D128 is seen to fail
//! the check once, broken. The exported search is checked against the same
//! staged values and its variations are replayed through the witness.
//!
//! `past_the_horizon` holds the exported-search comparisons and the
//! guards against probing at or past the horizon.

mod options;
mod past_the_horizon;

mod ranked_reports;

use crate::{play_legal_move, tests::with_probe_timeout};

use std::{collections::BTreeMap, error::Error, num::NonZeroU8, path::Path};

use rules::{Move, Position};
use shakmaty::{Bitboard, CastlingMode, Chess, EnPassantMode, FromSetup as _, Position as _};

use super::{
    comparison::{move_text, score_value, visit_comparison_corpus},
    draw_policy::drawn_by_rule_or_second_occurrence,
    draw_rules::drawn_by_rule,
    draws::{data_lines, uci_score},
    plain_minimax::{
        Horizon, Rules, TableSearch, chess_position, past_the_horizon_answer, plain_minimax_after,
        plain_minimax_with_tables, scored_variations_after, scored_variations_with_tables,
    },
    principal_variation,
    table_rules::{
        COMMITTED, EMPTY, Probe, TABLE_WIN, TableRule, Tables, d128, probe_score, probes_inside,
        replay_scores, tables, wdl_tables,
    },
};
use crate::{
    FinishedResult, MoveOrderMemory, Score, TranspositionTable, minimax_variations_with_tablebase,
};
use tablebase::Tablebase;

type TestResult = Result<(), Box<dyn Error>>;

const ROOT_SCORES: &str =
    include_str!("../../../../verification/expectations/syzygy/search/root-scores.tsv");
const ROOT_MOVES: &str =
    include_str!("../../../../verification/expectations/syzygy/search/root-moves.tsv");
const ROOT_RANKS: &str =
    include_str!("../../../../verification/expectations/syzygy/search/root-ranks.tsv");

/// One finished depth of a session in `root-scores.tsv`.
struct StagedDepth<'a> {
    session: &'a str,
    fen: &'a str,
    with_tables: bool,
    depth: u8,
    /// Root move, UCI score, principal variation or `{pv}`, and whether its score is robust.
    root_moves: Vec<(&'a str, &'a str, &'a str, bool)>,
}

fn staged_depths() -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    staged_depths_in(ROOT_SCORES)
}

/// The finished depths of a file in the form of `root-scores.tsv`.
fn staged_depths_in(text: &'static str) -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    let mut depths: Vec<StagedDepth<'static>> = Vec::new();
    for fields in data_lines(text) {
        let [
            session,
            fen,
            tables,
            depth,
            root_move,
            score,
            variation,
            robust,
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
            last.root_moves
                .push((root_move, score, variation, robust == "yes"));
        }
    }
    Ok(depths)
}

/// Scores every root move of a root, with the committed tables or none.
type Reference = dyn Fn(bool, &Position, u8) -> Vec<(Score, Vec<Move>)>;

/// Checks a reference against every root move of `root-scores.tsv`. Returns
/// the number of root moves checked, or the first disagreement.
fn check_root_scores(reference: &Reference) -> Result<usize, Box<dyn Error>> {
    check_root_scores_in(ROOT_SCORES, reference)
}

/// `check_root_scores` on a file in the form of `root-scores.tsv`.
fn check_root_scores_in(
    text: &'static str,
    reference: &Reference,
) -> Result<usize, Box<dyn Error>> {
    let mut checked = 0;
    for staged in staged_depths_in(text)? {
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
        for &(root_move, score, variation, _) in &staged.root_moves {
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
    assert_eq!(checked, 688, "root moves in root-scores.tsv");
    Ok(())
}

/// With a directory that holds no table, the reference is the reference of
/// the revision before: every score, every root move's score and every node
/// count of `plain_minimax_after`, over fisher-4yn's corpus at its depths.
#[test]
#[ignore = "run once in release mode by scripts/check"]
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
/// variation that ends at a table position included, where D137 lets the
/// search probe below the root.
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
        let table_score = replay_scores(used, std::slice::from_ref(&root));
        for &(root_move, score, variation, _) in &staged.root_moves {
            if variation == "{pv}" {
                continue;
            }
            let value = staged_value(score)?;
            principal_variation::verify_with_tables(
                &table_score,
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

/// With DTZ, c6c5 is followed by e1e2 alone and scores cp 65, from
/// `verification/expectations/searchmoves/reference.py --past-the-horizon --evaluation=tables` at depth 2
/// (`verification/expectations/syzygy/search/search.py`'s D137 check expects the same).
#[test]
fn the_replay_follows_d137_below_a_root_in_the_tables_under_the_tables() -> TestResult {
    replay_follows_d137(65, "e1e2")
}

fn replay_follows_d137(unprobed: i32, reply: &str) -> TestResult {
    const ROOT: &str = "8/8/2p5/8/8/8/k7/4K3 b - - 0 1";
    let root = chess_position(&Position::from_fen(ROOT)?);
    let game = [root.clone()];
    let committed = tables(COMMITTED);
    let with_dtz = replay_scores(&committed, &game);
    principal_variation::verify_with_tables(&with_dtz, &[], &root, 2, unprobed, ["c6c5", reply])?;
    let one_ply =
        principal_variation::verify_with_tables(&with_dtz, &[], &root, 2, 19_999, ["c6c5"])
            .map_or_else(|error| error, |()| String::new());
    assert_eq!(
        one_ply,
        format!("{ROOT}: principal variation expected 2 plies, got 1")
    );
    let wdl_only = wdl_tables(COMMITTED);
    let without_dtz = replay_scores(&wdl_only, &game);
    principal_variation::verify_with_tables(&without_dtz, &[], &root, 2, 19_999, ["c6c5"])?;
    let ignoring_d137 = |position: &Chess, ply| committed.score_at(position, ply);
    principal_variation::verify_with_tables(ignoring_d137, &[], &root, 2, 19_999, ["c6c5"])?;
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

/// Fisher-wkh.4's review: `k7/1p6/1QK5/8/8/8/8/4N3 w`, where b6b7 checkmates
/// and leaves 4 pieces after a capture. The table says the mated side
/// loses, but the variation ends in checkmate: only mate 1 is its score.
#[test]
fn the_replay_rejects_a_table_score_for_a_variation_that_ends_in_checkmate() -> TestResult {
    const ROOT: &str = "k7/1p6/1QK5/8/8/8/8/4N3 w - - 0 1";
    let root = chess_position(&Position::from_fen(ROOT)?);
    let committed = tables(COMMITTED);
    let score_at = |position: &Chess, ply| committed.score_at(position, ply);
    let mate_in_one = principal_variation::MATE_SCORE - 1;
    principal_variation::verify_with_tables(score_at, &[], &root, 2, mate_in_one, ["b6b7"])?;
    for score in [19_999, -19_999, 0, 1, -1] {
        let wrong =
            principal_variation::verify_with_tables(score_at, &[], &root, 2, score, ["b6b7"])
                .map_or_else(|error| error, |()| String::new());
        assert_eq!(
            wrong,
            format!("{ROOT}: principal variation expected 2 plies, got 1")
        );
    }
    Ok(())
}

/// A table score with the sign of the other color: a win for the root's side
/// to move after Kxe5, a loss after Kxc6.
#[test]
fn the_replay_rejects_a_table_score_of_the_other_sign() -> TestResult {
    let committed = tables(COMMITTED);
    let score_at = |position: &Chess, ply| committed.score_at(position, ply);
    for (fen, movement, score) in [
        ("8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1", "d4e5", 19_999),
        ("8/8/P1R5/2k4P/7K/8/8/8 b - - 0 1", "c5c6", -19_999),
    ] {
        let root = chess_position(&Position::from_fen(fen)?);
        principal_variation::verify_with_tables(score_at, &[], &root, 2, score, [movement])?;
        let reversed =
            principal_variation::verify_with_tables(score_at, &[], &root, 2, -score, [movement])
                .map_or_else(|error| error, |()| String::new());
        assert_eq!(
            reversed,
            format!(
                "{fen}: principal variation ends at a table position after 1 plies, \
                 so the score is {score}, not {}",
                -score
            )
        );
    }
    Ok(())
}

/// One root and its best-ranked moves from `root-ranks.tsv`.
struct RankedRoot<'a> {
    id: &'a str,
    pieces: usize,
    kind: &'a str,
    fen: &'a str,
    best_dtz: &'a str,
    best_wdl: &'a str,
}

fn ranked_roots() -> Result<Vec<RankedRoot<'static>>, Box<dyn Error>> {
    let mut lines = data_lines(ROOT_RANKS);
    if lines
        .next()
        .as_deref()
        .and_then(|fields| fields.first().copied())
        != Some("id")
    {
        return Err("root-ranks.tsv: no header".into());
    }
    lines
        .map(|fields| match fields[..] {
            [id, pieces, kind, fen, _, _, _, best_dtz, best_wdl] => Ok(RankedRoot {
                id,
                pieces: pieces.parse()?,
                kind,
                fen,
                best_dtz,
                best_wdl,
            }),
            _ => Err(format!("root-ranks.tsv: too few fields in {fields:?}").into()),
        })
        .collect()
}

#[test]
fn root_ranks_holds_103_roots() -> TestResult {
    let roots = ranked_roots()?;
    assert_eq!(roots.len(), 103, "roots in root-ranks.tsv");
    let committed = roots.iter().filter(|root| root.pieces <= 4).count();
    assert_eq!(committed, 57, "roots of 3 and 4 pieces in root-ranks.tsv");
    Ok(())
}

/// The download of `scripts/maintenance/fetch-syzygy`, from `FISHER_SYZYGY_DOWNLOAD` or
/// the runner's temporary directory.
fn syzygy_download() -> Result<std::path::PathBuf, Box<dyn Error>> {
    Ok(std::env::var_os("FISHER_SYZYGY_DOWNLOAD")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("RUNNER_TEMP")
                .map(|path| std::path::PathBuf::from(path).join("syzygy-download"))
        })
        .ok_or(
            "set FISHER_SYZYGY_DOWNLOAD to the directory from scripts/maintenance/fetch-syzygy",
        )?)
}

fn check_staged_ranks(
    directories: &[impl AsRef<Path>],
    wdl_directory: &Path,
    pieces: std::ops::RangeInclusive<usize>,
) -> TestResult {
    let dtz = Tablebase::open(directories)?;
    let wdl = Tablebase::open(&[wdl_directory])?;
    let mut wdl_witness = shakmaty_syzygy::Tablebase::<Chess>::new();
    wdl_witness.add_directory(wdl_directory)?;
    let move_ranks = staged_move_ranks()?;
    for root in ranked_roots()?
        .iter()
        .filter(|root| pieces.contains(&root.pieces))
    {
        assert_only_best_rank(root, &dtz, root.best_dtz)?;
        let position = Position::from_fen(root.fen)?;
        assert_staged_move_ranks(&dtz, root, &position, &move_ranks, true)?;
        let chess = chess_position(&position);
        // Under D139 a draw or a position a zeroing move settles can
        // supply DTZ even when every DTZ file has been removed.
        let dtz_from_wdl = chess.legal_moves().into_iter().all(|movement| {
            let mut child = chess.clone();
            child.play_unchecked(movement);
            child.halfmoves() == 0
                || (child.halfmoves() >= 100 && !child.is_checkmate())
                || wdl_witness.probe_dtz(&child).is_ok()
        });
        let best = if dtz_from_wdl {
            root.best_dtz
        } else {
            root.best_wdl
        };
        assert_only_best_rank(root, &wdl, best)?;
        assert_staged_move_ranks(&wdl, root, &position, &move_ranks, dtz_from_wdl)?;
        assert_staged_table_scores(&dtz, root, &position, &move_ranks, true)?;
        assert_staged_table_scores(&wdl, root, &position, &move_ranks, dtz_from_wdl)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct StagedMoveRank {
    child_wdl: i32,
    dtz: i32,
    dtz_order: i32,
    wdl_order: i32,
}

impl StagedMoveRank {
    fn order(self, by_dtz: bool) -> i32 {
        if by_dtz {
            self.dtz_order
        } else {
            self.wdl_order
        }
    }

    fn table_score(self, clock: i32, by_dtz: bool) -> Score {
        // D154 applies the score scale to the independently staged results.
        let score = if by_dtz {
            let decisive = self.dtz.abs() + clock <= 100;
            self.dtz.signum() * if decisive { 20_000 } else { 1 }
        } else if self.wdl_order == 0 {
            0
        } else {
            match -self.child_wdl {
                2 => 20_000,
                -2 => -20_000,
                value => value,
            }
        };
        Score::Centipawns(score)
    }
}

type StagedMoveRanks<'a> = BTreeMap<(&'a str, &'a str), StagedMoveRank>;

fn staged_move_ranks() -> Result<StagedMoveRanks<'static>, Box<dyn Error>> {
    let mut ranks = BTreeMap::new();
    for fields in data_lines(ROOT_MOVES).skip(1) {
        let [root, movement, _, child_wdl, _, dtz, dtz_order, wdl_order] = fields.as_slice() else {
            return Err(format!("invalid root move record {fields:?}").into());
        };
        ranks.insert(
            (*root, *movement),
            StagedMoveRank {
                child_wdl: child_wdl.parse()?,
                dtz: dtz.parse()?,
                dtz_order: dtz_order.parse()?,
                wdl_order: wdl_order.parse()?,
            },
        );
    }
    Ok(ranks)
}

pub(super) struct CommittedRanks {
    pub(super) best: &'static str,
    pub(super) moves: BTreeMap<&'static str, (i32, Score)>,
}

/// The DTZ ranks and D154 scores already staged for this root.
pub(super) fn committed_ranks(position: &Position) -> Result<CommittedRanks, Box<dyn Error>> {
    let fen = position.to_fen();
    let root = ranked_roots()?
        .into_iter()
        .find(|root| root.fen == fen)
        .ok_or("root missing from the committed Syzygy ranks")?;
    let clock = i32::try_from(position.halfmove_clock())?;
    let moves = staged_move_ranks()?
        .into_iter()
        .filter_map(|((id, movement), rank)| {
            (id == root.id).then_some((movement, (rank.order(true), rank.table_score(clock, true))))
        })
        .collect();
    Ok(CommittedRanks {
        best: root.best_dtz,
        moves,
    })
}

fn assert_staged_move_ranks(
    tables: &Tablebase,
    root: &RankedRoot<'_>,
    position: &Position,
    staged: &StagedMoveRanks<'_>,
    dtz: bool,
) -> TestResult {
    let mut earlier = crate::draws::EarlierPositions::new(&[], position);
    earlier.push(position);
    let ranked = crate::syzygy::rank_moves(
        crate::syzygy::Probing::new(tables, crate::TablebaseProbing::default()),
        position,
        &[],
        &earlier,
    )?
    .ok_or("root did not rank")?;
    // The WDL-only witness selects the fallback column. In particular,
    // random-5:1218 needs DTZ for f5g6 and has a cursed win by WDL.
    assert_eq!(
        ranked.probes_inside,
        !dtz && matches!(root.kind, "won" | "cursed"),
        "{}: in-tree probing",
        root.id
    );
    let moves = position.legal_moves();
    assert_eq!(ranked.ranks.len(), moves.len(), "{}", root.id);
    for (movement, rank) in moves.into_iter().zip(&ranked.ranks) {
        let movement = move_text(movement);
        let expected = staged
            .get(&(root.id, movement.as_str()))
            .ok_or("missing staged rank")?;
        assert_eq!(
            rank.order,
            i128::from(expected.order(dtz)),
            "{} {movement}",
            root.id
        );
    }
    Ok(())
}

fn assert_staged_table_scores(
    tables: &Tablebase,
    root: &RankedRoot<'_>,
    position: &Position,
    staged: &StagedMoveRanks<'_>,
    by_dtz: bool,
) -> TestResult {
    let (result, hits) = search_once_with_tables(position, 1, tables)?;
    let chess = chess_position(position);
    let clock = i32::try_from(chess.halfmoves().min(100))?;
    let mut ranks = Vec::new();
    for (score, moves) in &result.variations {
        let [movement] = moves.as_slice() else {
            return Err(format!("{}: a depth-one variation needs one move", root.id).into());
        };
        let movement = move_text(*movement);
        let expected = staged
            .get(&(root.id, movement.as_str()))
            .ok_or("missing staged rank")?;
        ranks.push(expected.order(by_dtz));
        let mut child = chess.clone();
        let chess_move = movement
            .parse::<shakmaty::uci::UciMove>()?
            .to_move(&child)?;
        child.play_unchecked(chess_move);
        let expected_score = if child.is_checkmate() {
            Score::Mate {
                plies: 1,
                winning: true,
            }
        } else {
            expected.table_score(clock, by_dtz)
        };
        assert_eq!(
            *score, expected_score,
            "{} {movement} (DTZ: {by_dtz})",
            root.id
        );
    }
    assert!(ranks.is_sorted_by(|a, b| a >= b), "{}", root.id);
    assert_eq!(
        result.variations.len(),
        position.legal_moves().len(),
        "{}",
        root.id
    );
    assert_eq!(hits, u64::try_from(result.variations.len())?, "{}", root.id);
    Ok(())
}

/// The root moves the last finished depth searched, each once, are exactly
/// `expected` (fisher-esh.8, from the review of pull request #232): past the
/// horizon a node count alone cannot tell a root move left out from a move
/// played below another one.
fn assert_searched_root_moves<'a>(
    memory: &MoveOrderMemory,
    expected: impl IntoIterator<Item = &'a str>,
    case: &str,
) {
    let mut searched: Vec<_> = memory
        .raw_root_scores
        .iter()
        .map(|&(movement, _)| move_text(movement))
        .collect();
    searched.sort_unstable();
    let mut expected: Vec<_> = expected.into_iter().map(str::to_owned).collect();
    expected.sort_unstable();
    assert_eq!(searched, expected, "{case}: root moves searched");
}

/// The most nodes a search that looks past the horizon plays at depth 1 when
/// it searches only the root moves `searched` of `root`: each of them, and
/// every move the reference past the horizon plays below it, with nothing
/// cut off (D144). A search with cutoffs over the same moves plays a subset
/// of them. Where a root move reaches a draw by rule the search plays nothing
/// below it, so the bound is loose there, never too tight.
fn nodes_within<'a>(
    root: &Position,
    searched: impl IntoIterator<Item = &'a str>,
) -> Result<u64, Box<dyn Error>> {
    let mut nodes = 0;
    for text in searched {
        let movement = root
            .legal_moves()
            .into_iter()
            .find(|&movement| move_text(movement) == text)
            .ok_or_else(|| format!("{text} is not legal in {}", root.to_fen()))?;
        // The search on main scores the second occurrence after the root
        // (D121) as well, so a position below that repeats one after the
        // root ends its walk there.
        let below = past_the_horizon_answer(
            Rules::SecondOccurrenceAfter(0),
            Horizon::LookPast,
            std::slice::from_ref(root),
            &play_legal_move(root, movement),
            0,
        );
        nodes += 1 + below.minimax.nodes;
    }
    Ok(nodes)
}

fn assert_only_best_rank(root: &RankedRoot<'_>, tables: &Tablebase, best: &str) -> TestResult {
    let position = Position::from_fen(root.fen)?;
    let mut memory = MoveOrderMemory::default();
    let (result, _) = minimax_variations_with_tablebase(
        &position,
        &[],
        1,
        NonZeroU8::MIN,
        &mut memory,
        (&mut TranspositionTable::with_entries(0), Some(tables)),
        &mut crate::tests::node_budget::with_node_budget(|| false),
    )?;
    let result = result.ok_or("depth one did not finish")?;
    let best_move = *result
        .variations
        .first()
        .and_then(|(_, moves)| moves.first())
        .ok_or("missing best move")?;
    let best = best.split_ascii_whitespace();
    assert_searched_root_moves(&memory, best.clone(), root.id);
    let searched_moves = u64::try_from(best.clone().count())?;
    let bound = nodes_within(&position, best.clone())?;
    assert!(
        (searched_moves..=bound).contains(&result.nodes),
        "{}: {} nodes, not within {searched_moves}..={bound}",
        root.id,
        result.nodes
    );
    assert!(
        best.clone()
            .any(|movement| move_text(best_move) == movement),
        "{}",
        root.id
    );
    Ok(())
}

/// D137 with DTZ: every root of `root-ranks.tsv` that the committed tables
/// hold scores as with no table, at depths 1 to 3: nothing below the root is
/// probed. On random-3:320, c6c5 would score cp 19999 at depth 2 if the
/// position after it were probed.
#[test]
fn with_dtz_a_root_in_the_tables_probes_nothing_below_it() -> TestResult {
    let committed = TableSearch {
        tables: tables(COMMITTED),
        rule: d128,
    };
    let mut checked = 0;
    for root in ranked_roots()?.iter().filter(|root| root.pieces <= 4) {
        let position = Position::from_fen(root.fen)?;
        assert!(
            !probes_inside(&committed.tables, &[chess_position(&position)]),
            "{}",
            root.id
        );
        for depth in 1..=3 {
            assert_eq!(
                scored_variations_with_tables(&committed, &[], &position, depth, usize::MAX),
                scored_variations_after(&[], &position, depth, usize::MAX),
                "{} at depth {depth}",
                root.id
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 57, "roots of 3 and 4 pieces");
    Ok(())
}

/// With DTZ nothing is probed below random-3:320, so c6c5 scores by the evaluation at depth 2,
/// cp 65 (`verification/expectations/searchmoves/reference.py --past-the-horizon --evaluation=tables`).
#[test]
fn with_dtz_random_3_320_scores_c6c5_by_the_tables() -> TestResult {
    let committed = TableSearch {
        tables: tables(COMMITTED),
        rule: d128,
    };
    let random_3_320 = Position::from_fen("8/8/2p5/8/8/8/k7/4K3 b - - 0 1")?;
    assert_eq!(
        root_move_score(&committed, &random_3_320, 2, "c6c5"),
        Some("cp 65".to_owned())
    );
    Ok(())
}

/// D137 without DTZ: probing stays on below a won root, and is off below a
/// drawn or lost one.
#[test]
fn without_dtz_only_a_won_root_probes_below_it() -> TestResult {
    let wdl_only = TableSearch {
        tables: wdl_tables(COMMITTED),
        rule: d128,
    };
    let random_3_320 = Position::from_fen("8/8/2p5/8/8/8/k7/4K3 b - - 0 1")?;
    assert_eq!(
        root_move_score(&wdl_only, &random_3_320, 2, "c6c5"),
        Some("cp 19999".to_owned())
    );
    let mut off = 0;
    for root in ranked_roots()?.iter().filter(|root| root.pieces <= 4) {
        let position = Position::from_fen(root.fen)?;
        let probing = probes_inside(&wdl_only.tables, &[chess_position(&position)]);
        if root.kind == "won" {
            continue;
        }
        assert!(!probing, "{} ({})", root.id, root.kind);
        assert_eq!(
            scored_variations_with_tables(&wdl_only, &[], &position, 2, usize::MAX),
            scored_variations_after(&[], &position, 2, usize::MAX),
            "{} at depth 2",
            root.id
        );
        off += 1;
    }
    assert!(off > 0, "no drawn or lost root");
    Ok(())
}

/// The score of one root move, as UCI writes it.
fn root_move_score(
    search: &TableSearch,
    position: &Position,
    depth: u8,
    root_move: &str,
) -> Option<String> {
    scored_variations_with_tables(search, &[], position, depth, usize::MAX)
        .into_iter()
        .find(|(_, moves)| {
            moves.first().map(|&first| move_text(first)).as_deref() == Some(root_move)
        })
        .map(|(score, _)| uci_score(score))
}

// Each rule of D128, broken once, fails the check of the staged scores.

/// Probes at the horizon too.
fn at_the_horizon(tables: &Tables, position: &Chess, ply: u8, _: usize) -> Option<Probe> {
    d128(tables, position, ply, 1)
}

/// The broken reference disagrees with the staged score of cp 373, from
/// `verification/expectations/syzygy/search/root-scores.tsv`.
#[test]
fn a_reference_that_probes_at_the_horizon_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(at_the_horizon),
        "won-capture at depth 1: d4e5 scores cp 19999, not cp 373"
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

/// The broken reference disagrees with the staged score of e1e2's cp 225 (the first root move
/// it disagrees on is e1e2, not e1f2), from
/// `verification/expectations/syzygy/search/root-scores.tsv`.
#[test]
fn a_reference_that_probes_at_any_halfmove_clock_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(at_any_clock),
        "won-capture-castling at depth 2: e1e2 scores cp 19999, not cp 225"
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

/// The broken reference disagrees with the staged score of cp -258, from
/// `verification/expectations/syzygy/search/root-scores.tsv`.
#[test]
fn a_reference_that_probes_despite_a_castling_right_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(despite_castling),
        "castling-right-kept at depth 2: b3a2 scores cp -19999, not cp -258"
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
fn ignores_exact_draw(
    tables: &Tables,
    position: &Chess,
    ply: u8,
    remaining: usize,
) -> Option<Probe> {
    d128(tables, position, ply, remaining).filter(|&probe| probe != Probe::Exact(0))
}

/// The broken reference disagrees with the staged score of cp 0, and the reference's own score
/// is cp 117, from `verification/expectations/syzygy/search/root-scores.tsv`.
#[test]
fn a_reference_that_ignores_a_drawn_table_fails_under_the_tables() {
    assert_eq!(
        first_disagreement(ignores_exact_draw),
        "won-capture at depth 3: d4d5 scores cp 117, not cp 0"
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

fn search_all(
    position: &Position,
    depth: u8,
    memory: &mut MoveOrderMemory,
    table: &mut TranspositionTable,
    tables: Option<&Tablebase>,
) -> Result<(FinishedResult, u64), Box<dyn Error>> {
    let (result, hits) = minimax_variations_with_tablebase(
        position,
        &[],
        depth,
        NonZeroU8::MAX,
        memory,
        (table, tables),
        &mut crate::tests::node_budget::with_node_budget(|| false),
    )?;
    Ok((result.ok_or("search was interrupted")?, hits))
}

/// The exported search with the committed tables against every row with
/// tables of `text`, in the form of `root-scores.tsv`: with `entries` of
/// zero every row, and otherwise the robust ones.
fn check_staged_search(text: &'static str, entries: usize, expected: usize) -> TestResult {
    let actual_tables = Tablebase::open(COMMITTED)?;
    let witness = tables(COMMITTED);
    let mut checked = 0;
    let mut memory = MoveOrderMemory::default();
    let mut table = TranspositionTable::with_entries(entries);
    for staged in staged_depths_in(text)?
        .into_iter()
        .filter(|depth| depth.with_tables)
    {
        if staged.depth == 1 {
            memory = MoveOrderMemory::default();
            table.clear();
        }
        let root = Position::from_fen(staged.fen)?;
        let (result, _) = search_all(
            &root,
            staged.depth,
            &mut memory,
            &mut table,
            Some(&actual_tables),
        )?;
        assert_eq!(result.variations.len(), staged.root_moves.len());
        checked += check_staged_variations(&staged, &root, &witness, &result, entries != 0)?;
    }
    assert_eq!(checked, expected);
    Ok(())
}

fn check_staged_variations(
    staged: &StagedDepth<'_>,
    root: &Position,
    witness: &Tables,
    result: &FinishedResult,
    robust_only: bool,
) -> Result<usize, Box<dyn Error>> {
    let chess = chess_position(root);
    let score_at = replay_scores(witness, std::slice::from_ref(&chess));
    let mut checked = 0;
    for &(root_move, score, variation, robust) in &staged.root_moves {
        if robust_only && !robust {
            continue;
        }
        let case = format!("{} {root_move} at depth {}", staged.session, staged.depth);
        let (actual, moves) = result
            .variations
            .iter()
            .find(|(_, moves)| {
                moves
                    .first()
                    .is_some_and(|&movement| move_text(movement) == root_move)
            })
            .ok_or_else(|| format!("{case}: no variation"))?;
        assert_eq!(uci_score(*actual), score, "{case}");
        let moves: Vec<_> = moves.iter().copied().map(move_text).collect();
        if variation != "{pv}" {
            assert_eq!(moves.join(" "), variation, "{case}");
        }
        let replayed = principal_variation::verify_past_the_horizon_drawn_by(
            |game: &[Chess]| drawn_by_rule_or_second_occurrence(game, 0),
            &score_at,
            &[],
            &chess,
            staged.depth,
            score_value(*actual),
            &moves,
        );
        replayed.map_err(|error| format!("{case}: {error}"))?;
        checked += 1;
    }
    Ok(checked)
}

fn check_below_the_staged_table_roots() -> TestResult {
    let actual_tables = Tablebase::open(COMMITTED)?;
    for root in ranked_roots()?.iter().filter(|root| root.pieces <= 4) {
        let position = Position::from_fen(root.fen)?;
        let mut memory = MoveOrderMemory::default();
        let best = root.best_dtz;
        let root_hits = u64::try_from(position.legal_moves().len())?;
        for depth in 1..=3 {
            let hits =
                search_best_tablebase_rank(&position, depth, &mut memory, &actual_tables, best)?;
            let reference = past_the_horizon_answer(
                Rules::TablesSecondOccurrenceAfter(COMMITTED, 0),
                Horizon::LookPast,
                &[],
                &position,
                depth,
            )
            .minimax
            .root_moves;
            assert_raw_root_scores(&memory, reference, best, root.id);
            assert_eq!(
                hits,
                if depth == 1 { root_hits } else { 0 },
                "{} at depth {depth}",
                root.id
            );
        }
    }
    Ok(())
}

fn search_best_tablebase_rank(
    position: &Position,
    depth: u8,
    memory: &mut MoveOrderMemory,
    tables: &Tablebase,
    best: &str,
) -> Result<u64, Box<dyn Error>> {
    // Leave space for every root move of the best rank, so their scores are
    // exact. The next rank is outside the search.
    let requested = NonZeroU8::new(u8::try_from(best.split_ascii_whitespace().count())?)
        .ok_or("missing best rank")?;
    let (result, hits) = minimax_variations_with_tablebase(
        position,
        &[],
        depth,
        requested,
        memory,
        (&mut TranspositionTable::with_entries(0), Some(tables)),
        &mut crate::tests::node_budget::with_node_budget(|| false),
    )?;
    result.ok_or("search was interrupted")?;
    Ok(hits)
}

fn assert_raw_root_scores(
    memory: &MoveOrderMemory,
    reference: impl IntoIterator<Item = (Move, Score)>,
    best: &str,
    case: &str,
) {
    let expected: BTreeMap<_, _> = reference
        .into_iter()
        .map(|(movement, score)| (move_text(movement), score_value(score)))
        .filter(|(movement, _)| best.split_ascii_whitespace().any(|best| best == movement))
        .collect();
    assert_eq!(
        expected.len(),
        best.split_ascii_whitespace().count(),
        "{case}"
    );
    let actual: BTreeMap<_, _> = memory
        .raw_root_scores
        .iter()
        .map(|&(movement, score)| (move_text(movement), score))
        .collect();
    assert_eq!(actual, expected, "{case}");
}

fn assert_same_root_scores(
    actual: &[(Score, Vec<Move>)],
    expected: &[(Score, Vec<Move>)],
    case: &str,
    depth: u8,
) {
    fn by_root_move(variations: &[(Score, Vec<Move>)]) -> Vec<(String, Score)> {
        let mut scores: Vec<_> = variations
            .iter()
            .filter_map(|(score, moves)| Some((move_text(*moves.first()?), *score)))
            .collect();
        scores.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        scores
    }
    assert_eq!(
        by_root_move(actual),
        by_root_move(expected),
        "{case} at depth {depth}"
    );
}

const DIRECT_LOSS_WINDOW: (i32, i32) = (-19_996, 0);

fn remember_direct_loss(table: &mut TranspositionTable) {
    table.remember_probe(
        1,
        (3, 250),
        crate::syzygy::Probe::from_wdl(tablebase::Wdl::Loss, 3, true),
    );
}

#[test]
fn tablebase_bounds_are_recalled_at_the_new_ply_and_keep_their_kind() {
    use crate::syzygy::Probe as TablebaseProbe;
    use tablebase::Wdl;

    let mut table = TranspositionTable::with_entries(4);
    // The same table win or loss is one ply farther from the new root.
    // Stockfish 19 search.cpp stores depth plus six with no new move.
    table.remember_probe(1, (3, 2), TablebaseProbe::from_wdl(Wdl::Win, 3, true));
    assert_eq!(table.entry(1).map(|entry| entry.remaining_depth), Some(8));
    assert!(
        table
            .entry(1)
            .and_then(crate::transposition_table::Entry::movement)
            .is_none()
    );
    for (depth, clock, beta, expected) in [
        (8, 0, 19_996, Some(19_996)),
        (8, 0, 19_997, None),
        (9, 0, 19_996, None),
        (8, 1, 19_996, None),
    ] {
        assert_eq!(
            table
                .probe_with_probing(1, (4, depth), clock, (0, beta), true)
                .1,
            expected
        );
    }

    remember_direct_loss(&mut table);
    assert_eq!(table.entry(1).map(|entry| entry.remaining_depth), Some(254));
    assert_eq!(
        table
            .probe_with_probing(1, (4, 8), 0, DIRECT_LOSS_WINDOW, true)
            .1,
        Some(-19_996)
    );
    assert_eq!(
        table.probe_with_probing(1, (4, 8), 0, (-19_997, 0), true).1,
        None
    );
}

#[test]
fn a_tablebase_bound_ends_the_search_at_its_window_edge() {
    use crate::syzygy::Probe as TablebaseProbe;
    use tablebase::Wdl;

    // D128's bounds at ply three are +/- 19997. A win cuts at beta and
    // a loss cuts at alpha. Moving that edge one centipawn out keeps it.
    for (wdl, window, ends_search) in [
        (Wdl::Win, (0, 19_997), true),
        (Wdl::Win, (0, 19_998), false),
        (Wdl::Loss, (-19_997, 0), true),
        (Wdl::Loss, (-19_998, 0), false),
    ] {
        assert_eq!(
            TablebaseProbe::from_wdl(wdl, 3, true).ends_search(window),
            ends_search
        );
    }
}

#[test]
fn exact_tablebase_scores_keep_their_value_across_plies() {
    use crate::syzygy::Probe as TablebaseProbe;
    use tablebase::Wdl;

    let mut table = TranspositionTable::with_entries(4);
    for (wdl, score) in [(Wdl::CursedWin, 1), (Wdl::Draw, 0), (Wdl::BlessedLoss, -1)] {
        let probe = TablebaseProbe::from_wdl(wdl, 3, true);
        assert!(probe.ends_search((-2, 2)));
        table.remember_probe(1, (3, 2), probe);
        assert_eq!(
            table.probe_with_probing(1, (4, 1), 0, (score, 2), true).1,
            Some(score)
        );
        assert_eq!(
            table.probe_with_probing(1, (4, 1), 0, (-2, score), true).1,
            Some(score)
        );
    }
}

#[test]
fn records_probe_write_offers_and_slots_at_the_observed_root() {
    use super::observer::{RootEntry, RootWrite, TableAccess, TableBound, observe_root};
    use crate::syzygy::Probe as TablebaseProbe;
    use tablebase::Wdl;

    let root = Position::starting();
    let root_hash = root.position_hash();
    let other_hash = root_hash ^ 1;
    let mut table = TranspositionTable::with_entries(4);
    let mut no_slots = TranspositionTable::with_entries(0);
    let draw = TablebaseProbe::from_wdl(Wdl::Draw, 0, true);

    let ((), observed) = observe_root(&root, || {
        // The same D128 inputs as the storage tests above: a win at ply 3
        // is stored at the position as +20000, and a probe adds six to depth.
        table.remember_probe(
            root_hash,
            (3, 2),
            TablebaseProbe::from_wdl(Wdl::Win, 3, true),
        );
        table.remember_probe(
            other_hash,
            (3, 250),
            TablebaseProbe::from_wdl(Wdl::Loss, 3, true),
        );
        assert_eq!(
            table
                .probe_with_probing(other_hash, (4, 254), 0, (-19_996, 0), true)
                .1,
            Some(-19_996),
            "the unrelated descendant still writes its slot"
        );

        // A write at ply zero belongs in the record even with a wrong key.
        table.remember_probe(other_hash, (0, 2), draw);
        no_slots.remember_probe(root_hash, (0, 2), draw);
    });
    let capped_loss = RootEntry {
        depth: 254,
        movement: None,
        score: Some((-TABLE_WIN, TableBound::Upper)),
    };
    assert!(
        observed.table.iter().any(|event| {
            event.site.hash == other_hash
                && event.site.depth == 250
                && matches!(&event.access, TableAccess::Write { offered, slots, .. }
                if *offered == capped_loss && slots.iter().flatten().any(|slot|
                    slot.hash == other_hash && slot.from_probe && slot.entry == capped_loss))
        }),
        "the probe observer reports the capped depth in both the offer and the slot"
    );
    let win = RootEntry {
        depth: 8,
        movement: None,
        score: Some((TABLE_WIN, TableBound::Lower)),
    };
    let draw = RootEntry {
        depth: 8,
        movement: None,
        score: Some((0, TableBound::Exact)),
    };
    assert_eq!(
        observed.root_writes,
        [
            RootWrite {
                ply: 3,
                matches_root: true,
                offered: win,
                slot_after: Some(win)
            },
            RootWrite {
                ply: 0,
                matches_root: false,
                offered: draw,
                slot_after: Some(draw)
            },
            RootWrite {
                ply: 0,
                matches_root: true,
                offered: draw,
                slot_after: None
            },
        ]
    );
}

/// Past the horizon the perft roots are judged by the third form of the
/// reference (D153): the form without cutoffs does not finish perft position
/// 2 at depth 1 (D152).
fn check_published_perft_roots() -> TestResult {
    use super::perft::records;

    let actual_tables = Tablebase::open(COMMITTED)?;
    for record in records()? {
        let position = Position::from_fen(record.fen)?;
        for depth in 1..=3 {
            let (result, _) = search_all(
                &position,
                depth,
                &mut MoveOrderMemory::default(),
                &mut TranspositionTable::with_entries(0),
                Some(&actual_tables),
            )?;
            let expected: Vec<_> = past_the_horizon_answer(
                Rules::TablesSecondOccurrenceAfter(COMMITTED, 0),
                Horizon::LookPastWithCutoffsInside,
                &[],
                &position,
                depth,
            )
            .minimax
            .root_moves
            .into_iter()
            .map(|(movement, score)| (score, vec![movement]))
            .collect();
            assert_same_root_scores(&result.variations, &expected, record.fen, depth);
        }
    }
    Ok(())
}

#[test]
fn a_lazily_opened_corrupt_wdl_ends_the_depth_with_its_error() -> TestResult {
    with_probe_timeout(|| {
        // Rxb3 enters KRvKN by capturing Black's pawn at a halfmove clock of zero.
        const BAD_WDL: &[&str] = &[concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/fixtures/syzygy/broken/wdl-bad-magic"
        )];
        let tables = Tablebase::open(BAD_WDL)?;
        let position = Position::from_fen("4k3/8/8/8/8/Rp6/1n6/4K3 w - - 0 1")?;
        let result = minimax_variations_with_tablebase(
            &position,
            &[],
            2,
            NonZeroU8::MAX,
            &mut MoveOrderMemory::default(),
            (&mut TranspositionTable::with_entries(0), Some(&tables)),
            &mut crate::tests::node_budget::with_node_budget(|| false),
        );
        let error = result.expect_err("a corrupt WDL must be reported");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("KRvKN.rtbw"));
        Ok(())
    })
}

fn check_wdl_only_probing() -> TestResult {
    let directory = WdlDirectory::copy_committed()?;
    let actual_tables = Tablebase::open(&[&directory.0])?;
    with_probe_timeout(move || {
        let reference = TableSearch {
            tables: wdl_tables(COMMITTED),
            rule: d128,
        };
        // The best sets come from the staged roots where available and a
        // python-chess 1.11.2 WDL-only probe for the other three.
        for (fen, should_probe, best) in [
            // random-3:320 needs DTZ on winning quiet moves.
            (
                "8/8/2p5/8/8/8/k7/4K3 b - - 0 1",
                true,
                "a2b3 a2a3 a2b2 a2b1 a2a1 c6c5",
            ),
            (
                "8/7k/8/4P3/8/8/8/2K5 w - - 0 1",
                false,
                "c1d2 c1c2 c1b2 c1d1 c1b1 e5e6",
            ),
            ("5k2/8/4K3/4p3/8/8/8/8 w - - 0 1", false, "e6f5 e6e5 e6d5"),
            // After a2b1 the reply needs DTZ even with the WDL-only shortcuts.
            ("8/8/8/8/1kp5/8/K7/8 w - - 0 1", false, "a2b2"),
            // random-4:136 wins by a capture. Quiet moves draw and need no DTZ file.
            ("8/8/8/6K1/1Nk5/4p3/8/8 b - - 0 1", false, "c4b4"),
            // Each quiet reply draws or has an immediate capture.
            ("4k3/7Q/8/8/8/8/8/1K5r w - - 0 1", false, "h7h1"),
            ("1K6/8/8/5p2/4P3/6k1/8/8 w - - 0 1", false, "e4f5"),
        ] {
            let position = Position::from_fen(fen)?;
            let mut earlier = crate::draws::EarlierPositions::new(&[], &position);
            earlier.push(&position);
            assert_eq!(
                crate::syzygy::rank_moves(
                    crate::syzygy::Probing::new(&actual_tables, crate::TablebaseProbing::default()),
                    &position,
                    &[],
                    &earlier
                )?
                .ok_or("expected a WDL root rank")?
                .probes_inside,
                should_probe,
                "{fen}"
            );
            assert_eq!(
                probes_inside(&reference.tables, &[chess_position(&position)]),
                should_probe,
                "{fen}"
            );
            let mut memory = MoveOrderMemory::default();
            let hits = search_best_tablebase_rank(&position, 2, &mut memory, &actual_tables, best)?;
            let expected: Vec<_> = past_the_horizon_answer(
                Rules::WdlTablesSecondOccurrenceAfter(COMMITTED, 0),
                Horizon::LookPast,
                &[],
                &position,
                2,
            )
            .minimax
            .root_moves;
            assert_raw_root_scores(&memory, expected, best, fen);
            let root_hits = u64::try_from(position.legal_moves().len())?;
            assert_eq!(hits > root_hits, should_probe, "{fen}");
        }
        Ok(())
    })
}

/// A new directory under the temporary directory, named for this process,
/// the time and a counter, so that tests running at once in one process never
/// share one (two copies made in the same microsecond collided before).
fn new_temp_directory(label: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let created = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let path = std::env::temp_dir().join(format!(
        "fisher-search-{label}-{}-{}-{}",
        std::process::id(),
        created.as_nanos(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir(&path)?;
    Ok(path)
}

mod probing_below_root;

struct WdlDirectory(std::path::PathBuf);

impl WdlDirectory {
    fn copy_committed() -> Result<Self, Box<dyn Error>> {
        Self::copy(COMMITTED)
    }

    fn copy(directories: &[impl AsRef<Path>]) -> Result<Self, Box<dyn Error>> {
        let directory = Self(new_temp_directory("wdl")?);
        for source in directories {
            for entry in std::fs::read_dir(source)? {
                let entry = entry?;
                let input = entry.path();
                // A table name has one letter per piece and the separator v.
                if input
                    .extension()
                    .is_some_and(|extension| extension == "rtbw")
                    && input.file_stem().is_some_and(|stem| stem.len() <= 6)
                {
                    std::fs::copy(input, directory.0.join(entry.file_name()))?;
                }
            }
        }
        Ok(directory)
    }
}

impl Drop for WdlDirectory {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

const CORRUPT_WDL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy/broken/wdl-bad-magic"
);
const CORRUPT_DTZ: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/fixtures/syzygy/broken/dtz-bad-magic"
);
// With Rd5 this reaches the KRvKN position of verification/expectations/syzygy/broken.tsv.
const BEFORE_BROKEN_POSITION: &str = "8/8/3R4/1n6/8/5K1k/8/8 w - - 0 1";

#[test]
fn a_corrupt_table_during_root_ranking_reaches_the_caller() -> TestResult {
    with_probe_timeout(|| {
        let [committed] = COMMITTED else {
            return Err("expected one committed table directory".into());
        };
        let position = Position::from_fen(BEFORE_BROKEN_POSITION)?;
        for (directory, file) in [(CORRUPT_WDL, "KRvKN.rtbw"), (CORRUPT_DTZ, "KRvKN.rtbz")] {
            let tables = Tablebase::open(&[directory, committed])?;
            let error = search_once_with_tables(&position, 1, &tables)
                .expect_err("a corrupt table needed for root ranking must be reported");
            assert!(error.to_string().contains(file), "{error}");
        }
        Ok(())
    })
}

#[test]
fn a_draw_by_rule_needs_no_table_to_check_root_availability() -> TestResult {
    let tables = Tablebase::open(&[CORRUPT_WDL])?;
    // Every root move is quiet and reaches halfmove clock 100 without mate.
    let position = Position::from_fen("4k3/8/7n/8/8/R7/8/4K3 w - - 99 1")?;
    let (result, hits) = search_once_with_tables(&position, 2, &tables)?;
    assert!(
        result
            .variations
            .iter()
            .all(|(score, _)| *score == Score::Centipawns(0))
    );
    assert_eq!(hits, u64::try_from(position.legal_moves().len())?);
    Ok(())
}

#[test]
fn an_uncataloged_root_keeps_in_tree_probes_enabled() -> TestResult {
    let tables = Tablebase::open(&[CORRUPT_WDL])?;
    let position = Position::from_fen("8/8/2p5/8/8/8/k7/4K3 b - - 0 1")?;
    let mut earlier = crate::draws::EarlierPositions::new(&[], &position);
    earlier.push(&position);
    assert!(
        crate::syzygy::rank_moves(
            crate::syzygy::Probing::new(&tables, crate::TablebaseProbing::default()),
            &position,
            &[],
            &earlier
        )?
        .is_none()
    );
    Ok(())
}

fn search_once_with_tables(
    position: &Position,
    depth: u8,
    tables: &Tablebase,
) -> Result<(FinishedResult, u64), Box<dyn Error>> {
    search_all(
        position,
        depth,
        &mut MoveOrderMemory::default(),
        &mut TranspositionTable::with_entries(0),
        Some(tables),
    )
}

#[test]
fn an_unbeaten_non_cutting_table_win_is_remembered_as_an_upper_bound() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        // The review's queen-against-rook position is a WDL win. It can take the
        // rook, but no move mates in one. D128 scores the win at ply one as 19999.
        let position = Position::from_fen("4k3/7Q/8/8/8/8/8/1K5r w - - 0 1")?;
        let mut table = TranspositionTable::with_entries(4);
        let mut killers = [crate::KillerMoves::default(); 2];
        let mut history = crate::History::default();
        let mut progress =
            crate::SearchProgress::new(&[], &position, &mut killers, &mut history, &mut table);
        progress.tablebase = Some(crate::syzygy::Probing::new(
            &tables,
            crate::TablebaseProbing::default(),
        ));
        let mut variation = [Vec::new()];
        progress.observe_probing();
        let value = crate::search(
            &position,
            1,
            (-i32::MAX, i32::MAX),
            &mut progress,
            &mut variation,
            &[],
            &mut crate::tests::before_test_node(|| false),
        )
        .map_err(|error| format!("uninterrupted table position: {error:?}"))?;
        assert_eq!(value, 19_999);
        assert_eq!(variation, [Vec::<Move>::new()]);
        // Stockfish 19 search.cpp step 24 writes an upper bound when bestMove is unset.
        let hash = position.position_hash();
        assert_eq!(
            table
                .probe_with_probing(hash, (1, 1), 0, (0, value), true)
                .1,
            None
        );
        assert_eq!(
            table
                .probe_with_probing(hash, (1, 1), 0, (value, i32::MAX), true)
                .1,
            Some(value)
        );
        Ok(())
    })
}

#[test]
fn a_root_above_the_piece_limit_still_probes_after_a_forced_capture() -> TestResult {
    with_probe_timeout(|| {
        let actual_tables = Tablebase::open(COMMITTED)?;
        let root = Position::from_fen("R6k/6Q1/8/5K2/p7/8/8/8 b - - 0 1")?;
        // The WDL-only witness gives White a win after Black's only move, Kxg7.
        // The five-piece root is outside the catalog even though its reply is in it.
        let reference = TableSearch {
            tables: tables(COMMITTED),
            rule: d128,
        };
        let (result, hits) = search_once_with_tables(&root, 2, &actual_tables)?;
        let expected = scored_variations_with_tables(&reference, &[], &root, 2, usize::MAX);
        assert_same_root_scores(&result.variations, &expected, "five-piece root", 2);
        assert_eq!(result.score, Score::Centipawns(-19_999));
        assert_eq!(hits, 1);
        Ok(())
    })
}

fn check_multipv_rank_order() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    // random-3:295: one move of rank 262141 and eight of rank 262139.
    let root = Position::from_fen("7k/4R3/5K2/8/8/8/8/8 w - - 0 1")?;
    let mut memory = MoveOrderMemory::default();
    let (result, hits) = minimax_variations_with_tablebase(
        &root,
        &[],
        1,
        NonZeroU8::new(2).ok_or("two variations")?,
        &mut memory,
        (&mut TranspositionTable::with_entries(0), Some(&tables)),
        &mut crate::tests::node_budget::with_node_budget(|| false),
    )?;
    let result = result.ok_or("search did not finish")?;
    let [(first_score, first), (second_score, second)] = result.variations.as_slice() else {
        return Err("expected two variations".into());
    };
    let ([first], [second]) = (first.as_slice(), second.as_slice()) else {
        return Err("expected one move in each variation at depth one".into());
    };
    assert_eq!(move_text(*first), "f6g6");
    let second = move_text(*second);
    assert!(data_lines(ROOT_MOVES).any(|fields| {
        matches!(fields.as_slice(), ["random-3:295", movement, _, _, _, _, "262139", _] if *movement == second)
    }));
    // Stockfish 19 reports cp 20000 for both win ranks.
    assert_eq!(result.score, Score::Centipawns(20_000));
    assert_eq!(*first_score, Score::Centipawns(20_000));
    assert_eq!(*second_score, Score::Centipawns(20_000));
    check_multipv_searched(&memory, &root, result.nodes)?;
    assert_eq!(hits, 20);
    Ok(())
}

/// The nine root moves of random-3:295's two best ranks are searched, each
/// once, and the nodes are theirs: nothing below them at the horizon, and
/// past it the moves tried there (D144), within `nodes_within`.
fn check_multipv_searched(memory: &MoveOrderMemory, root: &Position, nodes: u64) -> TestResult {
    let best_ranks: Vec<_> = data_lines(ROOT_MOVES)
        .filter_map(|fields| match fields.as_slice() {
            ["random-3:295", movement, _, _, _, _, "262141" | "262139", _] => Some(*movement),
            _ => None,
        })
        .collect();
    assert_eq!(best_ranks.len(), 9, "moves of the two best ranks");
    assert_searched_root_moves(memory, best_ranks.iter().copied(), "random-3:295");
    let bound = nodes_within(root, best_ranks.iter().copied())?;
    assert!(
        (9..=bound).contains(&nodes),
        "{nodes} nodes, not within 9..={bound}"
    );
    Ok(())
}

#[test]
fn a_checkmate_at_the_fifty_move_limit_keeps_its_mate_score() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        // Stockfish 19 and python-chess agree that Qg7 is checkmate and
        // that no other move wins under the fifty-move rule.
        let root = Position::from_fen("7k/8/5KQ1/8/8/8/8/8 w - - 99 1")?;
        let (result, _) = search_once_with_tables(&root, 1, &tables)?;
        let Some((score, [movement])) = result
            .variations
            .first()
            .map(|(score, moves)| (score, moves.as_slice()))
        else {
            return Err("expected a mate in one".into());
        };
        assert_eq!(move_text(*movement), "g6g7");
        assert_eq!(
            *score,
            Score::Mate {
                plies: 1,
                winning: true
            }
        );
        assert_eq!(result.score, *score);
        assert!(
            result
                .variations
                .iter()
                .skip(1)
                .all(|(score, _)| *score == Score::Centipawns(0))
        );
        Ok(())
    })
}

#[test]
fn a_repeated_won_root_prefers_the_pawn_move_that_resets_the_clock() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        let mut root = Position::from_fen("8/8/2p5/8/8/8/k7/4K3 b - - 0 1")?;
        let mut earlier = Vec::new();
        // Stockfish 19 ranks c6c5 first after this cycle. Without the cycle
        // random-3:320 has six equal best moves.
        for text in ["a2a1", "e1d1", "a1a2", "d1e1"] {
            earlier.push(root);
            let movement = root
                .legal_moves()
                .into_iter()
                .find(|&movement| move_text(movement) == text)
                .ok_or("illegal cycle")?;
            root = play_legal_move(&root, movement);
        }
        let (result, _) = minimax_variations_with_tablebase(
            &root,
            &earlier,
            1,
            NonZeroU8::MIN,
            &mut MoveOrderMemory::default(),
            (&mut TranspositionTable::with_entries(0), Some(&tables)),
            &mut crate::tests::node_budget::with_node_budget(|| false),
        )?;
        let result = result.ok_or("depth one did not finish")?;
        assert_eq!(result.nodes, 1);
        let best = crate::SearchResult::from(result)
            .best_move
            .ok_or("missing best move")?;
        assert_eq!(move_text(best), "c6c5");
        Ok(())
    })
}

#[test]
fn a_root_move_creating_the_third_occurrence_ranks_as_a_draw() -> TestResult {
    let mut root = Position::from_fen("8/8/2p5/8/8/8/k7/4K3 b - - 0 1")?;
    let mut prior = Vec::new();
    for text in ["a2a1", "e1d1", "a1a2", "d1e1", "a2a1", "e1d1", "a1a2"] {
        prior.push(root);
        let movement = root
            .legal_moves()
            .into_iter()
            .find(|&movement| move_text(movement) == text)
            .ok_or("illegal repetition cycle")?;
        root = play_legal_move(&root, movement);
    }
    let repeating_move = root
        .legal_moves()
        .iter()
        .position(|&movement| move_text(movement) == "d1e1")
        .ok_or("missing d1e1")?;
    // python-chess 1.11.2 confirms that d1e1 creates the third occurrence.
    // The child is otherwise a table win for Black, and d1d2 needs DTZ.
    let wdl_only = WdlDirectory::copy_committed()?;
    let catalogs = [
        Tablebase::open(COMMITTED)?,
        Tablebase::open(&[&wdl_only.0])?,
    ];
    with_probe_timeout(move || {
        let mut earlier = crate::draws::EarlierPositions::new(&prior, &root);
        earlier.push(&root);
        let mut ranks = Vec::new();
        for tables in catalogs {
            let ranked = crate::syzygy::rank_moves(
                crate::syzygy::Probing::new(&tables, crate::TablebaseProbing::default()),
                &root,
                &[],
                &earlier,
            )?
            .ok_or("expected the root to rank")?;
            let rank = ranked
                .ranks
                .get(repeating_move)
                .ok_or("missing rank for d1e1")?;
            ranks.push((rank.order, rank.score));
        }
        assert_eq!(ranks, [(0, 0), (0, 0)]);
        Ok(())
    })
}

#[test]
fn a_terminal_table_root_has_no_ranked_move() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let root = Position::from_fen("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1")?;
    let mut memory = MoveOrderMemory::default();
    assert!(memory.prepare_tablebase(&root, &[], &tables)?.is_none());
    let (result, hits) = search_all(
        &root,
        1,
        &mut memory,
        &mut TranspositionTable::with_entries(0),
        Some(&tables),
    )?;
    assert_eq!(result.variations.as_slice(), &[]);
    assert_eq!(
        result.score,
        Score::Mate {
            plies: 0,
            winning: false
        }
    );
    assert_eq!(hits, 0);
    Ok(())
}

#[test]
fn a_ranked_root_does_not_store_an_exact_transposition_score() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        let root = Position::from_fen("7k/4R3/5K2/8/8/8/8/8 w - - 0 1")?;
        let mut table = TranspositionTable::with_entries(1);
        search_all(
            &root,
            1,
            &mut MoveOrderMemory::default(),
            &mut table,
            Some(&tables),
        )?;
        assert!(table.entry(root.position_hash()).is_none());
        Ok(())
    })
}

#[test]
fn a_small_root_with_a_castling_right_cannot_be_ranked() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let root = Position::from_fen("4k3/8/8/8/8/8/8/R3K3 w Q - 0 1")?;
    let mut memory = MoveOrderMemory::default();
    assert!(memory.prepare_tablebase(&root, &[], &tables)?.is_none());
    Ok(())
}

#[test]
fn two_kings_are_ranked_as_a_draw() -> TestResult {
    let tables = Tablebase::open(COMMITTED)?;
    let root = Position::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1")?;
    let (result, hits) = search_once_with_tables(&root, 1, &tables)?;
    assert_eq!(result.score, Score::Centipawns(0));
    assert_eq!(hits, u64::try_from(root.legal_moves().len())?);
    Ok(())
}

#[test]
fn a_lower_rank_with_more_material_keeps_the_remembered_best_move() -> TestResult {
    with_probe_timeout(|| {
        let tables = Tablebase::open(COMMITTED)?;
        // python-chess 1.11.2 finds 16 wins with DTZ below 100, including
        // Qg5. Qxd8 gains material at depth one but draws after Kxd8. Qg5 has the
        // best score of any root move under either evaluation, tied with Qe5,
        // which comes first in legal order (`kept_lower_rank_with_more_material`);
        // Qh5, which this check remembered before, is best by the material count
        // alone (fisher-b2e.3).
        let root = Position::from_fen("2kr4/8/8/3Q4/8/8/6K1/8 w - - 0 1")?;
        let remembered = root
            .legal_moves()
            .into_iter()
            .find(|&movement| move_text(movement) == "d5g5")
            .ok_or("missing Qg5")?;
        let mut memory = MoveOrderMemory {
            principal_variation: vec![remembered],
            ..MoveOrderMemory::default()
        };
        let (result, _) = search_all(
            &root,
            1,
            &mut memory,
            &mut TranspositionTable::with_entries(0),
            Some(&tables),
        )?;
        assert_eq!(
            crate::SearchResult::from(result).best_move,
            Some(remembered)
        );
        Ok(())
    })
}

#[test]
fn a_corrupt_wdl_needed_after_dtz_fallback_reaches_the_caller() -> TestResult {
    let directory = WdlDirectory::copy_committed()?;
    std::fs::copy(
        Path::new(CORRUPT_WDL).join("KRvKN.rtbw"),
        directory.0.join("KQvK.rtbw"),
    )?;
    let tables = Tablebase::open(&[&directory.0])?;
    with_probe_timeout(move || {
        // The quiet king moves require the missing KQvKR DTZ file. Qxd8
        // later reaches KQvK, where even a WDL probe needs the corrupt file.
        let root = Position::from_fen("2kr4/8/8/Q7/8/8/6K1/8 w - - 0 1")?;
        let error = search_once_with_tables(&root, 1, &tables)
            .expect_err("the WDL fallback must report the corrupt file");
        assert!(error.to_string().contains("KQvK.rtbw"), "{error}");
        Ok(())
    })
}

/// The position evaluates to 234 for White (verification/expectations/piece-square-tables/pesto.py).
#[test]
fn depth_zero_neither_ranks_nor_reads_the_tables_under_the_tables() -> TestResult {
    depth_zero_neither_ranks_nor_reads(234)
}

fn depth_zero_neither_ranks_nor_reads(evaluation: i32) -> TestResult {
    let [committed] = COMMITTED else {
        return Err("expected one committed table directory".into());
    };
    let tables = Tablebase::open(&[CORRUPT_WDL, committed])?;
    let position = Position::from_fen(BEFORE_BROKEN_POSITION)?;
    let (result, hits) = search_once_with_tables(&position, 0, &tables)?;
    assert_eq!(result.score, Score::Centipawns(evaluation));
    assert_eq!(result.variations.as_slice(), &[]);
    assert_eq!(result.nodes, 0);
    assert_eq!(hits, 0);
    Ok(())
}

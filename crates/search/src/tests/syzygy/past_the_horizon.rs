#![cfg(test)]
//! Staged by fisher-esh.8 for fisher-esh.5, by an author who implements none
//! of fisher-esh.5: the Syzygy checks of the exported search, judged by the
//! reference that looks past the horizon with the tables (D128, D137, D141
//! to D143, D151), where no table is probed (D142).
//!
//! These checks replace the exported-search checks that used the reference
//! that stops at the horizon or counted every node as a root move.
//! `expectations/past-the-horizon/README.md` ("The Syzygy values") lists
//! each, with its old and new values. The rest hold either way; the `kept_`
//! tests check the values they assert against the reference past the
//! horizon.
//!
//! The staged root scores past the horizon,
//! `expectations/past-the-horizon/syzygy/root-scores.tsv`, come from
//! python-chess's `reference.py --past-the-horizon`; the reference in the
//! tests of `search` gives every one
//! (`the_reference_past_the_horizon_gives_every_staged_root_score`).
//!
//! `no_position_at_the_horizon_or_past_it_is_probed` runs now: at depth 1
//! the search gives what it gives with no table loaded, with the committed
//! tables and no successful probe, and with every table file corrupt and no
//! table read, on roots whose lines reach table positions at plies 1, 2 and
//! 4, with every root move asked for and with one variation.

use super::*;

const PAST_ROOT_SCORES: &str =
    include_str!("../../../../../expectations/past-the-horizon/syzygy/root-scores.tsv");

/// The rules of the search on main for a root given alone, with the
/// committed tables or none: D119 and the second occurrence after the root
/// (D121), which the checks of the search judge with.
const fn search_rules(with_tables: bool) -> Rules {
    if with_tables {
        Rules::TablesSecondOccurrenceAfter(COMMITTED, 0)
    } else {
        Rules::SecondOccurrenceAfter(0)
    }
}

/// The rules of python-chess's reference, which wrote the staged rows: D119
/// alone.
const fn by_rule_only(with_tables: bool) -> Rules {
    if with_tables {
        Rules::Tables(COMMITTED)
    } else {
        Rules::ByRule
    }
}

/// The reference that looks past the horizon, without cutoffs, under the
/// rules of the search, with the committed tables or none, every root move
/// in legal order with its variation.
fn past_the_horizon(with_tables: bool, position: &Position, depth: u8) -> Vec<(Score, Vec<Move>)> {
    past_the_horizon_under(
        Horizon::LookPast,
        search_rules(with_tables),
        position,
        depth,
    )
}

/// The reference with the walk `horizon` under `rules`.
fn past_the_horizon_under(
    horizon: Horizon,
    rules: Rules,
    position: &Position,
    depth: u8,
) -> Vec<(Score, Vec<Move>)> {
    let answer = past_the_horizon_answer(rules, horizon, &[], position, depth);
    answer
        .minimax
        .root_moves
        .iter()
        .map(|&(_, score)| score)
        .zip(answer.variations)
        .collect()
}

/// python-chess's reference, without cutoffs, wrote every row; the third
/// form (D153) gives each, literal variations included. It takes 0.3 s in
/// debug, where the form without cutoffs takes 2.2 s.
#[test]
fn the_reference_past_the_horizon_gives_every_staged_root_score() -> TestResult {
    let third_form = |with_tables, position: &Position, depth| {
        past_the_horizon_under(
            Horizon::LookPastWithCutoffsInside,
            by_rule_only(with_tables),
            position,
            depth,
        )
    };
    let checked = check_root_scores_in(PAST_ROOT_SCORES, &third_form)?;
    assert_eq!(
        checked, 688,
        "root moves in the root scores past the horizon"
    );
    Ok(())
}

/// The successors judge the search on main, which scores the second
/// occurrence after the root (D121) as well, against the staged rows: under
/// its rules the third form gives every row too. No staged depth exceeds 3,
/// and no position past the horizon repeats one after the root.
#[test]
fn the_staged_root_scores_hold_with_the_second_occurrence() -> TestResult {
    let third_form = |with_tables, position: &Position, depth| {
        past_the_horizon_under(
            Horizon::LookPastWithCutoffsInside,
            search_rules(with_tables),
            position,
            depth,
        )
    };
    let checked = check_root_scores_in(PAST_ROOT_SCORES, &third_form)?;
    assert_eq!(
        checked, 688,
        "root moves in the root scores past the horizon"
    );
    Ok(())
}

/// Every literal variation of the root scores past the horizon replays
/// under D5 as a search that looks past the horizon gives it, where D137 lets
/// the search probe below the root.
#[test]
fn every_staged_variation_replays_past_the_horizon() -> TestResult {
    let committed = tables(COMMITTED);
    let empty = tables(EMPTY);
    let mut replayed = 0;
    let mut past_the_depth = 0;
    for staged in staged_depths_in(PAST_ROOT_SCORES)? {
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
            principal_variation::verify_past_the_horizon_drawn_by(
                drawn_by_rule,
                &table_score,
                &[],
                &root,
                staged.depth,
                staged_value(score)?,
                variation.split(' '),
            )
            .map_err(|error| format!("{} {root_move}: {error}", staged.session))?;
            replayed += 1;
            past_the_depth += usize::from(variation.split(' ').count() > usize::from(staged.depth));
        }
    }
    assert!(replayed > 0, "no literal variation");
    assert!(
        past_the_depth > 0,
        "no literal variation runs past the depth"
    );
    Ok(())
}

/// D128 probes a position only with a ply of depth below it, and D142 never
/// past the horizon. Below a root outside the tables where no position
/// inside the depth meets D128's conditions, every position the tables could
/// hold is at the horizon or past it, so the tables may change nothing.
/// Two observations, each against the search with no table loaded:
///
/// - with the committed tables the result is the same and no probe succeeds;
/// - with a copy of the committed set in which every file is corrupt the
///   result is the same and the depth finishes. A probe that reads any table
///   of at most four pieces, whether its result is used, counted or dropped,
///   ends the depth with the reader's error, as
///   `a_lazily_opened_corrupt_wdl_ends_the_depth_with_its_error` shows.
///
/// A probe the reader refuses before reading a file (more pieces than the
/// largest table, a castling right, or, in `syzygy::probe`, a halfmove clock
/// other than 0) is not seen; it cannot change the result or the count
/// either.
///
/// Each root has a line to a position the committed tables hold, and is
/// searched at every depth from 1 to its deepest (`PROBE_ROOTS`), each
/// depth alone and twice: with every root move asked for, so each root move
/// is searched with no bound, and with one variation, as UCI asks by
/// default, so every root move after the first is searched with the best
/// score so far as its bound. A position at the horizon is then entered with
/// each kind of bound (from the reviews of pull request #232):
///
/// | Depth, variations | Lower bound | Upper bound |
/// |---|---|---|
/// | 1, every root move | none | none |
/// | 1, one | none | none, then finite |
/// | 2, every root move | none | none, then finite |
/// | 2, one | none or finite | none or finite, both finite after the first root move and the first reply |
#[test]
fn no_position_at_the_horizon_or_past_it_is_probed() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(24_975, 2_765);
    let actual_tables = Tablebase::open(COMMITTED)?;
    let corrupt = CorruptTables::of_committed()?;
    let corrupt_tables = Tablebase::open(&[&corrupt.0])?;
    let mut searched = 0;
    for (fen, line, deepest) in PROBE_ROOTS {
        check_probe_root(fen, line, deepest)?;
        let root = Position::from_fen(fen)?;
        for depth in 1..=deepest {
            for requested in [NonZeroU8::MAX, NonZeroU8::MIN] {
                let case = format!("{fen} at depth {depth}, {requested} variations asked");
                let search = |tables| search_once(&root, depth, requested, tables);
                let (without, _) = search(None)?;
                let (with_tables, hits) = search(Some(&actual_tables))?;
                assert_eq!(hits, 0, "{case}: successful probes");
                assert_eq!(with_tables, without, "{case}");
                let (with_corrupt, _) = search(Some(&corrupt_tables))
                    .map_err(|error| format!("{case}: a table was read: {error}"))?;
                assert_eq!(with_corrupt, without, "{case}, corrupt tables");
                searched += 1;
            }
        }
    }
    // Twelve roots: five searched at depth 2 too, one of them at depth 3
    // too; each depth twice.
    assert_eq!(searched, 36, "searches made");
    Ok(())
}

/// The companion of `no_position_at_the_horizon_or_past_it_is_probed` that
/// does not depend on the order in which the search tries moves (from the
/// fourth review of pull request #232). Each position on the line of each
/// root of `PROBE_ROOTS`, the last of which the committed tables hold, is
/// given to `search` as a position at the horizon, with no ply of depth left
/// below it, at its ply on the line, under each window of `windows`: no
/// bound, a lower bound alone, an upper bound alone, both bounds wide apart,
/// the null window (-1, 0), and the null windows just below and just above
/// the position's own score. As in the root-based check, against the search
/// with no table loaded: with the committed tables the value is the same and
/// no probe succeeds, and with every table file corrupt the value is the same
/// and no table is read.
#[test]
fn no_window_at_the_horizon_probes_the_tables() -> TestResult {
    let actual_tables = Tablebase::open(COMMITTED)?;
    let corrupt = CorruptTables::of_committed()?;
    let corrupt_tables = Tablebase::open(&[&corrupt.0])?;
    let mut searched = 0;
    for (fen, line, _) in PROBE_ROOTS {
        let mut position = Position::from_fen(fen)?;
        for (ply, text) in (1..).zip(line.split(' ')) {
            position = position
                .legal_moves()
                .into_iter()
                .find(|&movement| move_text(movement) == text)
                .ok_or_else(|| format!("{fen}: {text} is not legal on {line}"))?
                .play();
            let (score, _) = at_the_horizon(&position, ply, (-i32::MAX, i32::MAX), None)?;
            for window in windows(score) {
                let case = format!("{} at ply {ply}, window {window:?}", position.to_fen());
                let (without, _) = at_the_horizon(&position, ply, window, None)?;
                let (with_tables, hits) =
                    at_the_horizon(&position, ply, window, Some(&actual_tables))?;
                assert_eq!(hits, 0, "{case}: successful probes");
                assert_eq!(with_tables, without, "{case}");
                let (with_corrupt, _) =
                    at_the_horizon(&position, ply, window, Some(&corrupt_tables))
                        .map_err(|error| format!("{case}: a table was read: {error}"))?;
                assert_eq!(with_corrupt, without, "{case}, corrupt tables");
                searched += 1;
            }
        }
    }
    // Nineteen positions on the twelve lines, seven windows each.
    assert_eq!(searched, 133, "searches made");
    Ok(())
}

/// The windows of `no_window_at_the_horizon_probes_the_tables` for a
/// position whose value with no bound is `score`.
fn windows(score: i32) -> [(i32, i32); 7] {
    [
        (-i32::MAX, i32::MAX),
        (score - 100, i32::MAX),
        (-i32::MAX, score + 100),
        (score - 100, score + 100),
        (-1, 0),
        (score - 1, score),
        (score, score + 1),
    ]
}

/// `search` on `position` as a position at the horizon, `ply` plies from a
/// root, under `window`: its value and the successful probes it counted.
fn at_the_horizon(
    position: &Position,
    ply: u8,
    window: (i32, i32),
    tables: Option<&Tablebase>,
) -> Result<(i32, u64), Box<dyn Error>> {
    let mut killers = [crate::KillerMoves::default(); 2];
    let mut table = TranspositionTable::with_entries(0);
    let mut progress = crate::SearchProgress::new(&[], position, &mut killers, &mut table);
    progress.tablebase = tables
        .map(|tables| crate::syzygy::Probing::new(tables, crate::TablebaseProbing::default()));
    let value = crate::search(
        position,
        ply,
        window,
        &mut progress,
        &mut [],
        &[],
        &mut crate::tests::before_test_node(|| false),
    )
    .map_err(|error| format!("{error:?}"))?;
    Ok((value, progress.tablebase_hits))
}

/// The roots of `no_position_at_the_horizon_or_past_it_is_probed`, each with
/// a line from it to a position the committed tables hold, and the deepest
/// depth at which no position inside the depth meets D128's conditions.
///
/// - The five roots of `expectations/syzygy/search/`: a root move that
///   reaches it at the horizon, ply 1. At depth 2 that position has a ply of
///   depth and is probed as D128 says, so depth 1 only.
/// - A six-piece root: one capture past the horizon, ply 2, a child of the
///   position the root move reaches.
/// - A six-piece root found by a seeded search over random positions (from
///   the review of pull request #232): f6g7 checks and leaves White one
///   move, Qxg7+, which checks and leaves Black one move, Ke8. Each of those
///   positions is searched with no bound when every root move is asked for,
///   so every capture after Ke8 is tried, and Qxd4 reaches king and queen
///   against king and pawn at ply 4. Every earlier position has five pieces
///   or more, and no position within two plies has four, so it is searched
///   at depth 3 as well: the only root where depth 3 probes nothing inside
///   the depth.
/// - A five-piece root from the second review of pull request #232: both rook
///   captures reach king and rook against king and pawn at the horizon. With
///   one variation the capture searched second reaches it with a finite
///   upper bound, whichever it is.
/// - A six-piece root from the third review of pull request #232: Kxb7 and
///   cxb1=Q reach king and queen against king and pawn at ply 2. At depth 2
///   with one variation that position is entered with a finite lower bound.
/// - A six-piece root found by a seeded search over 3,000 random six-piece
///   roots with three two-capture lines to four pieces (fisher-esh.8, for
///   the same review): its three lines reach four pieces at ply 2, and at
///   depth 2 with one variation the search enters one of them with both
///   bounds finite, which only this root of the eleven before the next shows;
///   `no_window_at_the_horizon_probes_the_tables` does not depend on it.
/// - A six-piece root from the fourth review of pull request #232: at depth
///   2 with one variation the search enters ply 2 with the null window
///   (499, 500), and Rxe4 Qxe4 reaches king and queen against king and
///   queen there.
const PROBE_ROOTS: [(&str, &str, u8); 12] = [
    ("8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1", "d4e5", 1),
    ("8/k6p/5R2/7R/2K5/8/8/8 w - - 0 1", "h5h7", 1),
    ("4k3/8/8/8/8/8/7p/4K2R w K - 0 1", "h1h2", 1),
    ("8/8/7k/n3P3/8/3n4/4K3/8 b - - 0 1", "d3e5", 1),
    ("8/8/P1R5/2k4P/7K/8/8/8 b - - 0 1", "c5c6", 1),
    ("4r1k1/8/8/4p3/3P4/8/8/3R2K1 w - - 0 1", "d4e5 e8e5", 2),
    (
        "5k2/7K/5q2/2p3Q1/3r4/8/8/8 b - - 0 1",
        "f6g7 g5g7 f8e8 g7d4",
        3,
    ),
    ("7k/8/3p4/8/3R1p2/8/8/K7 w - - 0 1", "d4d6", 1),
    ("7k/8/3p4/8/3R1p2/8/8/K7 w - - 0 1", "d4f4", 1),
    ("8/Kr6/6k1/8/8/6P1/2p5/1R6 w - - 0 1", "a7b7 c2b1q", 2),
    ("8/4Pk2/5bR1/8/6p1/8/8/6K1 b - - 0 1", "f7e7 g6g4", 2),
    ("8/K7/Q3q3/8/4r3/1k6/8/4R3 w - - 0 1", "e1e4 e6e4", 2),
];

/// The root is outside the tables, no position fewer than `deepest` plies
/// from it meets D128's conditions, every position on the line before its
/// last has more than four pieces, every position but the last two of a line
/// of four has one legal move, and the committed tables hold the last.
fn check_probe_root(fen: &str, line: &str, deepest: u8) -> TestResult {
    let witness = tables(COMMITTED);
    let root = chess_position(&Position::from_fen(fen)?);
    assert!(
        probes_inside(&witness, std::slice::from_ref(&root)),
        "{fen} is in the tables"
    );
    assert!(
        !probed_inside(&witness, &root, deepest - 1),
        "{fen}: a position inside depth {deepest} meets D128's conditions"
    );
    let moves: Vec<&str> = line.split(' ').collect();
    let mut reached = root;
    for (index, text) in moves.iter().enumerate() {
        let movement = text.parse::<shakmaty::uci::UciMove>()?.to_move(&reached)?;
        reached.play_unchecked(movement);
        let last = index + 1 == moves.len();
        assert!(
            last || reached.board().occupied().count() > 4,
            "{fen}: {text} reaches four pieces before the end of {line}"
        );
        if moves.len() == 4 && index < 2 {
            assert_eq!(
                reached.legal_moves().len(),
                1,
                "{fen}: replies after {text}"
            );
        }
    }
    assert!(
        witness.may_probe(&reached) && witness.wdl(&reached).is_some(),
        "{fen}: the committed tables do not hold the position after {line}"
    );
    Ok(())
}

/// Whether a position within `plies` plies of `position`, not counting it,
/// meets D128's conditions.
fn probed_inside(witness: &Tables, position: &Chess, plies: u8) -> bool {
    plies > 0
        && position.legal_moves().into_iter().any(|movement| {
            let mut child = position.clone();
            child.play_unchecked(movement);
            witness.may_probe(&child) || probed_inside(witness, &child, plies - 1)
        })
}

/// One depth alone with `requested` variations, a table of no entries and
/// fresh memory.
fn search_once(
    root: &Position,
    depth: u8,
    requested: NonZeroU8,
    tables: Option<&Tablebase>,
) -> Result<(FinishedResult, u64), Box<dyn Error>> {
    let (result, hits) = minimax_variations_with_tablebase(
        root,
        &[],
        depth,
        requested,
        &mut MoveOrderMemory::default(),
        (&mut TranspositionTable::with_entries(0), tables),
        &mut crate::tests::node_budget::with_node_budget(|| false),
    )?;
    Ok((result.ok_or("search was interrupted")?, hits))
}

/// The names of the committed set, every file replaced by a copy of
/// `test-data/syzygy/broken/`'s file with a bad magic number of the same kind.
struct CorruptTables(std::path::PathBuf);

impl CorruptTables {
    fn of_committed() -> Result<Self, Box<dyn Error>> {
        let [committed] = COMMITTED else {
            return Err("expected one committed table directory".into());
        };
        let broken = Path::new(committed).join("broken");
        let wdl = std::fs::read(broken.join("wdl-bad-magic/KRvKN.rtbw"))?;
        let dtz = std::fs::read(broken.join("dtz-bad-magic/KRvKN.rtbz"))?;
        let directory = Self(new_temp_directory("corrupt")?);
        let mut written = 0;
        for entry in std::fs::read_dir(committed)? {
            let name = entry?.file_name();
            let text = name.to_string_lossy();
            let bytes = if text.ends_with(".rtbw") {
                &wdl
            } else if text.ends_with(".rtbz") {
                &dtz
            } else {
                continue;
            };
            std::fs::write(directory.0.join(&name), bytes)?;
            written += 1;
        }
        assert_eq!(written, 70, "files of the committed set");
        Ok(directory)
    }
}

impl Drop for CorruptTables {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

// The `kept_` tests: the values that checks of `super` running the exported
// search assert, where they hold either way, given by the reference past the
// horizon. Each names the check it covers.

/// `a_checkmate_at_the_fifty_move_limit_keeps_its_mate_score`: Qg7 mates,
/// and every other root move reaches a draw by the fifty-move rule.
#[test]
fn kept_checkmate_at_the_fifty_move_limit() -> TestResult {
    let fifty = Position::from_fen("7k/8/5KQ1/8/8/8/8/8 w - - 99 1")?;
    for (score, moves) in past_the_horizon(true, &fifty, 1) {
        let movement = moves.first().map(|&first| move_text(first));
        let expected = if movement.as_deref() == Some("g6g7") {
            Score::Mate {
                plies: 1,
                winning: true,
            }
        } else {
            Score::Centipawns(0)
        };
        assert_eq!(score, expected, "{movement:?}");
    }
    Ok(())
}

/// `a_repeated_won_root_prefers_the_pawn_move_that_resets_the_clock`: after
/// c6c5 White has no capture and is not in check, so the search plays no
/// move past the horizon and depth 1 has one node.
#[test]
fn kept_repeated_won_root() -> TestResult {
    let after_c6c5 = Position::from_fen("8/8/8/2p5/8/8/k7/4K3 w - - 0 1")?;
    let answer =
        past_the_horizon_answer(search_rules(false), Horizon::LookPast, &[], &after_c6c5, 0);
    assert_eq!(answer.minimax.nodes, 0);
    Ok(())
}

/// `a_lower_rank_with_more_material_keeps_the_remembered_best_move`: Qg5 has
/// the best score of any root move, so of any of its rank too, and the
/// remembered move keeps its place. It holds under either evaluation
/// (fisher-b2e.3; expectations/searchmoves/reference.py `--past-the-horizon`
/// at depth 1): by the material count the 16 winning moves tie at cp 400; under
/// `PeSTO`'s tables Qe5 and Qg5 tie at cp 505, Qe5 first in legal order, so the
/// remembered Qg5 keeps its place only by being remembered. Qh5, which this
/// check named before, scores cp 490 there.
#[test]
fn kept_lower_rank_with_more_material() -> TestResult {
    let queen = Position::from_fen("2kr4/8/8/3Q4/8/8/6K1/8 w - - 0 1")?;
    let scores = past_the_horizon(true, &queen, 1);
    let best = scores.iter().map(|&(score, _)| score_value(score)).max();
    let qg5 = scores
        .iter()
        .find(|(_, moves)| moves.first().map(|&first| move_text(first)).as_deref() == Some("d5g5"))
        .map(|&(score, _)| score_value(score));
    assert_eq!(qg5, best, "Qg5 at depth 1");
    Ok(())
}

/// `an_unbeaten_non_cutting_table_win_is_remembered_as_an_upper_bound`: no
/// move searched below the won table position reaches 19999, so the bound
/// decides the score and ends the variation.
#[test]
fn kept_unbeaten_table_win() -> TestResult {
    unbeaten_table_win(900)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): h7h1 is best at
/// cp 908 (expectations/searchmoves/reference.py `--past-the-horizon
/// --evaluation=tables`), still below 19999.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn kept_unbeaten_table_win_under_the_tables() -> TestResult {
    unbeaten_table_win(908)
}

fn unbeaten_table_win(best_searched: i32) -> TestResult {
    let won = Position::from_fen("4k3/7Q/8/8/8/8/8/1K5r w - - 0 1")?;
    let searched = past_the_horizon(false, &won, 1)
        .iter()
        .map(|&(score, _)| score_value(score))
        .max();
    assert_eq!(
        searched,
        Some(best_searched),
        "best searched score below the table win"
    );
    Ok(())
}

/// `a_root_above_the_piece_limit_still_probes_after_a_forced_capture`: both
/// references give Kxg7 the table loss at ply 1.
#[test]
fn kept_root_above_the_piece_limit() -> TestResult {
    let five = Position::from_fen("R6k/6Q1/8/5K2/p7/8/8/8 b - - 0 1")?;
    let past: Vec<_> = past_the_horizon(true, &five, 2)
        .into_iter()
        .map(|(score, moves)| (score, moves.into_iter().take(1).collect()))
        .collect();
    let reference = TableSearch {
        tables: tables(COMMITTED),
        rule: d128,
    };
    let at = scored_variations_with_tables(&reference, &[], &five, 2, usize::MAX);
    assert_same_root_scores(&past, &at, "five-piece root", 2);
    assert_eq!(
        past.first().map(|&(score, _)| score),
        Some(Score::Centipawns(-19_999))
    );
    Ok(())
}

/// `depth_zero_neither_ranks_nor_reads_the_tables`: White has no capture and
/// is not in check, so standing pat gives the material, cp 200, and no move
/// is played.
#[test]
fn kept_depth_zero() -> TestResult {
    depth_zero_stands_pat(200)
}

/// The check above under `PeSTO`'s tables (fisher-b2e.3): standing pat gives
/// the evaluation, 234 (expectations/piece-square-tables/pesto.py).
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn kept_depth_zero_under_the_tables() -> TestResult {
    depth_zero_stands_pat(234)
}

fn depth_zero_stands_pat(evaluation: i32) -> TestResult {
    let zero = Position::from_fen(BEFORE_BROKEN_POSITION)?;
    let at_zero = past_the_horizon_answer(search_rules(true), Horizon::LookPast, &[], &zero, 0);
    assert_eq!(at_zero.minimax.score, Score::Centipawns(evaluation));
    assert_eq!(at_zero.minimax.nodes, 0);
    Ok(())
}

#[test]
fn the_search_uses_the_staged_ranks_with_and_without_dtz_past_the_horizon() -> TestResult {
    check_staged_ranks(COMMITTED, 3..=4)
}

#[test]
#[ignore = "requires the full Syzygy set downloaded by scripts/fetch-syzygy"]
fn the_search_ranks_the_staged_five_piece_roots_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    let download = syzygy_download()?;
    let [committed] = COMMITTED else {
        return Err("expected one committed table directory".into());
    };
    check_staged_ranks(&[Path::new(committed), download.as_path()], 5..=5)
}

#[test]
fn the_search_gives_all_344_staged_scores_without_remembered_entries_past_the_horizon() -> TestResult
{
    let _budget = crate::tests::node_budget::measured_budget(18_443, 4_922);
    check_staged_search(PAST_ROOT_SCORES, 0, 344)
}

#[test]
fn the_search_gives_the_318_robust_scores_with_remembered_entries_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(16_726, 3_821);
    check_staged_search(PAST_ROOT_SCORES, 1 << 16, 318)
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): `expectations/piece-square-tables/past-the-horizon/syzygy/root-scores.tsv`
/// checks 317 robust root moves, one fewer than today, because f2d1 at depth 4
/// in won-capture scores cp 387 and a remembered score can change it.
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_search_gives_the_317_robust_scores_with_remembered_entries_past_the_horizon_under_the_tables()
-> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(16_726, 3_821);
    check_staged_search(PAST_ROOT_SCORES, 1 << 16, 317)
}

#[test]
fn below_the_staged_table_roots_the_search_follows_d137_past_the_horizon() -> TestResult {
    let _budget = crate::tests::node_budget::measured_budget(16_748, 1_857);
    check_below_the_staged_table_roots()
}

#[test]
fn wdl_only_keeps_probing_for_a_win_when_dtz_is_needed_past_the_horizon() -> TestResult {
    check_wdl_only_probing()
}

#[test]
#[ignore = "run once in release mode by scripts/check"]
fn the_search_compares_with_the_table_reference_on_published_perft_roots_past_the_horizon()
-> TestResult {
    let _budget = crate::tests::node_budget::release_budget(1_000_000);
    check_published_perft_roots()
}

#[test]
fn multipv_fills_the_requested_lines_in_tablebase_rank_order_past_the_horizon() -> TestResult {
    check_multipv_rank_order()
}

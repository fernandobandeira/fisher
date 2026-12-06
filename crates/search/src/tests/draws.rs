#![cfg(test)]
//! The reference's own witness for the draws by rule (fisher-01c.3): plain
//! minimax with the draws, given the earlier positions, agrees with what
//! fisher-01c.1 staged in `expectations/draws/` from python-chess and
//! shakmaty. Nothing here runs the search that `search` exports; the
//! comparison of that search is staged in `comparison::draws`.

use std::error::Error;

use rules::{Move, Position};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, uci::UciMove};

use super::{
    comparison::{move_text, visit_comparison_corpus},
    draw_rules::{drawn_by_rule, fifty_move_rule, insufficient_material, third_occurrence},
    plain_minimax::{
        Horizon, Rules, chess_position, past_the_horizon_answer, plain_minimax,
        plain_minimax_after, scored_variations_after,
    },
    principal_variation,
};
use crate::Score;

type TestResult = Result<(), Box<dyn Error>>;

const ROOT_SCORES: &str = include_str!("../../../../expectations/draws/root-scores.tsv");
/// `ROOT_SCORES` past the horizon (fisher-qd7), in the same fields.
pub(super) const ROOT_SCORES_PAST_THE_HORIZON: &str =
    include_str!("../../../../expectations/past-the-horizon/draws-root-scores.tsv");
const GAMES: &str = include_str!("../../../../expectations/draws/games.tsv");
const VERDICTS: &str = include_str!("../../../../expectations/draws/verdicts.tsv");
const INSUFFICIENT_MATERIAL: &str =
    include_str!("../../../../expectations/draws/insufficient-material.tsv");
/// The roots and depths of the corpus where the draws by rule change a score
/// under `PeSTO`'s tables (fisher-b2e.3).
const DRAWS_IN_THE_CORPUS: &str =
    include_str!("../../../../expectations/piece-square-tables/draws-in-the-corpus.tsv");

/// The data lines of a staged file, split at tabs.
pub(super) fn data_lines(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
}

/// The earlier positions and the root after playing `moves` from `fen`, as
/// fisher's `position` command reaches them. `-` stands for no moves.
pub(super) fn game_after(
    fen: &str,
    moves: &str,
) -> Result<(Vec<Position>, Position), Box<dyn Error>> {
    let mut position = Position::from_fen(fen)?;
    let mut earlier = Vec::new();
    for text in moves.split(' ').filter(|&text| text != "-") {
        let movement = position
            .legal_moves()
            .into_iter()
            .find(|&movement| move_text(movement) == text)
            .ok_or_else(|| format!("{text} is not legal in {}", position.to_fen()))?;
        earlier.push(position);
        position = movement.play();
    }
    Ok((earlier, position))
}

/// A score as UCI writes it: centipawns, or a mate distance in moves.
pub(super) fn uci_score(score: Score) -> String {
    match score {
        Score::Centipawns(value) => format!("cp {value}"),
        Score::Mate {
            plies,
            winning: true,
        } => format!("mate {}", plies.div_ceil(2)),
        Score::Mate {
            plies,
            winning: false,
        } => format!("mate -{}", plies / 2),
    }
}

/// One finished depth of a session in `root-scores.tsv`: every root move's
/// score, and its principal variation where exactly one reaches the score.
pub(super) struct StagedDepth<'a> {
    pub(super) session: &'a str,
    pub(super) fen: &'a str,
    pub(super) moves: &'a str,
    pub(super) depth: u8,
    /// Root move, score as UCI writes it, and the principal variation or `{pv}`.
    pub(super) root_moves: Vec<(&'a str, &'a str, &'a str)>,
}

/// Every finished depth of `root-scores.tsv`, in its order.
pub(super) fn staged_depths() -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    staged_depths_of(ROOT_SCORES)
}

/// Every finished depth of a file in the fields of `root-scores.tsv`.
pub(super) fn staged_depths_of(
    text: &'static str,
) -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    let mut depths: Vec<StagedDepth<'static>> = Vec::new();
    for fields in data_lines(text) {
        let [session, fen, moves, depth, root_move, score, variation] = fields[..] else {
            return Err(format!("root-scores.tsv: expected 7 fields in {fields:?}").into());
        };
        let depth = depth.parse()?;
        let same = depths
            .last()
            .is_some_and(|last: &StagedDepth<'_>| last.session == session && last.depth == depth);
        if !same {
            depths.push(StagedDepth {
                session,
                fen,
                moves,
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

type Reference = dyn Fn(&[Position], &Position, u8) -> Vec<(Score, Vec<Move>)>;

/// Checks a reference against every root move of `root-scores.tsv`. Returns
/// the number of root moves checked, or the first disagreement.
fn check_root_scores(reference: &Reference) -> Result<usize, Box<dyn Error>> {
    check_staged_root_scores(reference, staged_depths()?)
}

/// `check_root_scores` for the finished depths `staged`.
fn check_staged_root_scores(
    reference: &Reference,
    staged: Vec<StagedDepth<'static>>,
) -> Result<usize, Box<dyn Error>> {
    let mut checked = 0;
    for staged in staged {
        let (earlier, root) = game_after(staged.fen, staged.moves)?;
        let variations = reference(&earlier, &root, staged.depth);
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

fn every_variation(
    earlier: &[Position],
    position: &Position,
    depth: u8,
) -> Vec<(Score, Vec<Move>)> {
    scored_variations_after(earlier, position, depth, usize::MAX)
}

#[test]
fn the_reference_gives_every_staged_root_score() -> TestResult {
    let checked = check_root_scores(&every_variation)?;
    assert_eq!(checked, 374, "root moves in root-scores.tsv");
    Ok(())
}

/// The reference past the horizon with the draws by rule, given the earlier
/// positions, under `horizon`: every root move's variation, best first.
/// python-chess's reference, which wrote `draws-root-scores.tsv`, scores
/// these draws alone.
fn past_the_horizon_variations(
    horizon: Horizon,
) -> impl Fn(&[Position], &Position, u8) -> Vec<(Score, Vec<Move>)> {
    past_the_horizon_variations_under(horizon, |_| Rules::ByRule)
}

/// The same with the second occurrence after the root as well (D121), as the
/// search on main scores it.
fn past_the_horizon_variations_with_the_second_occurrence(
    horizon: Horizon,
) -> impl Fn(&[Position], &Position, u8) -> Vec<(Score, Vec<Move>)> {
    past_the_horizon_variations_under(horizon, Rules::SecondOccurrenceAfter)
}

/// The reference past the horizon under the rules `rules` gives for the
/// root's index in the game.
fn past_the_horizon_variations_under(
    horizon: Horizon,
    rules: fn(usize) -> Rules,
) -> impl Fn(&[Position], &Position, u8) -> Vec<(Score, Vec<Move>)> {
    move |earlier, position, depth| {
        let answer =
            past_the_horizon_answer(rules(earlier.len()), horizon, earlier, position, depth);
        answer
            .minimax
            .root_moves
            .iter()
            .map(|&(_, score)| score)
            .zip(answer.variations)
            .collect()
    }
}

/// The finished depths of `draws-root-scores.tsv` whose root has at most
/// eight pieces, which the reference without cutoffs scores, or the others,
/// the two openings, for which it uses cutoffs past the horizon only (D152).
pub(super) fn staged_depths_past_the_horizon(
    openings: bool,
) -> Result<Vec<StagedDepth<'static>>, Box<dyn Error>> {
    Ok(staged_depths_of(ROOT_SCORES_PAST_THE_HORIZON)?
        .into_iter()
        .filter(|staged| staged.session.starts_with("opening-") == openings)
        .collect())
}

/// fisher-qd7: the reference past the horizon gives every root move's score
/// and literal variation of `draws-root-scores.tsv` whose root is small,
/// which reference.py `--past-the-horizon` wrote. The rows are those of
/// `root-scores.tsv`, past the horizon.
#[test]
fn the_reference_past_the_horizon_gives_the_staged_root_scores_of_small_roots() -> TestResult {
    let checked = check_staged_root_scores(
        &past_the_horizon_variations(Horizon::LookPast),
        staged_depths_past_the_horizon(false)?,
    )?;
    assert_eq!(checked, 86, "root moves of the small roots");
    Ok(())
}

/// The same for the two openings, with the third form (D153). The form with
/// cutoffs past the horizon only wrote them and gives every row too (about
/// 20 s in release); the third form takes 0.25 s in release, and too long
/// in debug for every mutant.
#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn the_reference_past_the_horizon_gives_the_staged_root_scores_of_the_openings() -> TestResult {
    let checked = check_staged_root_scores(
        &past_the_horizon_variations(Horizon::LookPastWithCutoffsInside),
        staged_depths_past_the_horizon(true)?,
    )?;
    assert_eq!(checked, 288, "root moves of the openings");
    Ok(())
}

/// The staged successors of `draws::staged` judge the search on main, which
/// scores the second occurrence after the root (D121) as well, against these
/// rows: with it the reference gives every row too, the small roots without
/// cutoffs and the openings with the third form (D153). No root here searches
/// five plies, and no position past the horizon repeats one after the root.
#[test]
#[ignore = "run once in release mode by scripts/check, not once per mutant (D152)"]
fn the_staged_root_scores_hold_with_the_second_occurrence() -> TestResult {
    let small = check_staged_root_scores(
        &past_the_horizon_variations_with_the_second_occurrence(Horizon::LookPast),
        staged_depths_past_the_horizon(false)?,
    )?;
    let openings = check_staged_root_scores(
        &past_the_horizon_variations_with_the_second_occurrence(Horizon::LookPastWithCutoffsInside),
        staged_depths_past_the_horizon(true)?,
    )?;
    assert_eq!(
        (small, openings),
        (86, 288),
        "root moves of draws-root-scores.tsv"
    );
    Ok(())
}

/// The check above, seen failing once: a reference that drops the earlier
/// positions misses the third occurrence after a2b1 in opening 4.
#[test]
fn a_reference_that_ignores_earlier_positions_fails_the_opening_4_value() {
    ignoring_earlier_positions_fails_with(
        "opening-4-moves at depth 1: a2b1 scores cp 1400, not cp 0",
    );
}

/// The successor of the test above under `PeSTO`'s tables (fisher-b2e.3,
/// 2026-12-05): the staged score of a2b1 in
/// `expectations/piece-square-tables/draws/root-scores.tsv` is still cp 0, and
/// the reference that drops the earlier positions scores it cp 1433.
/// fisher-b2e.4 removes the `ignore` and deletes the test above.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn a_reference_that_ignores_earlier_positions_fails_the_opening_4_value_under_the_tables() {
    ignoring_earlier_positions_fails_with(
        "opening-4-moves at depth 1: a2b1 scores cp 1433, not cp 0",
    );
}

fn ignoring_earlier_positions_fails_with(expected: &str) {
    let ignoring: &Reference = &|_, position, depth| every_variation(&[], position, depth);
    let error =
        check_root_scores(ignoring).map_or_else(|error| error.to_string(), |_| String::new());
    assert_eq!(error, expected, "the check of the staged root scores");
}

/// From its FEN alone, the root before 26...Qb1 of opening 4 reaches no draw
/// by rule within four plies: the reference with the draws gives every root
/// move the score plain minimax gives, the reference of the revision before.
#[test]
fn opening_4_from_its_fen_alone_keeps_the_scores_of_the_revision_before() -> TestResult {
    let root = Position::from_fen("1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/q2PPKPP/5BR1 b k - 9 26")?;
    for depth in 1..=4 {
        let with_draws = plain_minimax_after(&[], &root, depth);
        let before = plain_minimax(&root, depth);
        assert_eq!(with_draws.score, before.score, "score at depth {depth}");
        assert_eq!(
            with_draws.root_moves, before.root_moves,
            "root moves at depth {depth}"
        );
    }
    Ok(())
}

/// The draws by rule change no score in fisher-4yn's corpus, given no
/// earlier positions: every root move keeps the score plain minimax gives it.
/// Some trees reach a draw, such as king against king after the queen is
/// taken in `k7/8/1QK5/8/8/8/8/8 w`, where the material is 0 anyway. So the
/// comparisons with `plain_minimax` keep their expected scores once the
/// search knows the draws.
#[test]
fn the_draws_change_no_score_in_the_corpus() -> TestResult {
    visit_comparison_corpus(|position, depth| {
        let with_draws = plain_minimax_after(&[], position, depth);
        let before = plain_minimax(position, depth);
        let case = format!("{} at depth {depth}", position.to_fen());
        assert_eq!(with_draws.score, before.score, "score of {case}");
        assert_eq!(
            with_draws.root_moves, before.root_moves,
            "root moves of {case}"
        );
        Ok(())
    })
}

/// Where the draws by rule change a score in fisher-4yn's corpus under
/// `PeSTO`'s tables, given no earlier positions (fisher-b2e.3, the owner's
/// decision of 2026-12-06). The check above holds only while a draw by rule
/// and the evaluation it replaces are both 0. This one asserts the exact
/// roots and depths where they differ, which
/// `expectations/piece-square-tables/draws-in-the-corpus.py` finds with
/// python-chess and `pesto.py`: king against king after the queen is taken
/// in `k7/8/1QK5/8/8/8/8/8 w`, at depths 2 and 3. A change to either rule,
/// or to the corpus, still shows here.
#[test]
#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]
fn the_draws_change_the_staged_scores_under_the_tables() -> TestResult {
    let mut changed = Vec::new();
    visit_comparison_corpus(|position, depth| {
        let with_draws = plain_minimax_after(&[], position, depth);
        let before = plain_minimax(position, depth);
        if with_draws.score != before.score || with_draws.root_moves != before.root_moves {
            changed.push(format!("{}\t{depth}", position.to_fen()));
        }
        Ok(())
    })?;
    let staged: Vec<_> = data_lines(DRAWS_IN_THE_CORPUS)
        .map(|fields| fields.join("\t"))
        .collect();
    assert!(!staged.is_empty(), "draws-in-the-corpus.tsv lists no root");
    assert_eq!(changed, staged, "the roots and depths whose scores change");
    Ok(())
}

/// The positions of a game replayed by shakmaty from its start, as the
/// reference plays the moves of a variation.
fn replayed_by_shakmaty(fen: &str, moves: &[&str]) -> Result<Vec<Chess>, Box<dyn Error>> {
    let mut position: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
    let mut game = vec![position.clone()];
    for text in moves {
        let movement = UciMove::from_ascii(text.as_bytes())?.to_move(&position)?;
        position.play_unchecked(movement);
        game.push(position.clone());
    }
    Ok(game)
}

/// The positions of a game replayed by fisher and read by shakmaty from
/// fisher's FEN, as the reference reads the earlier positions and the root.
fn replayed_by_fisher(fen: &str, moves: &[&str]) -> Result<Vec<Chess>, Box<dyn Error>> {
    let (mut positions, last) = game_after(fen, &moves.join(" "))?;
    positions.push(last);
    Ok(positions.iter().map(chess_position).collect())
}

fn yes(field: &str) -> Result<bool, String> {
    match field {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("expected yes or no, got {field:?}")),
    }
}

/// python-chess's verdicts for one position of a game: its FEN, then the
/// answers to third occurrence, fifty-move rule, checkmate and insufficient
/// material, in that order.
struct Verdict<'a> {
    fen: &'a str,
    answers: [bool; 4],
}

fn verdicts_of(game: &str) -> Result<Vec<Verdict<'static>>, Box<dyn Error>> {
    let mut verdicts = Vec::new();
    for fields in data_lines(VERDICTS).filter(|fields| fields.first() == Some(&game)) {
        let [_, _, _, fen, third, fifty, checkmate, insufficient] = fields[..] else {
            return Err(format!("verdicts.tsv: expected 8 fields in {fields:?}").into());
        };
        verdicts.push(Verdict {
            fen,
            answers: [
                yes(third)?,
                yes(fifty)?,
                yes(checkmate)?,
                yes(insufficient)?,
            ],
        });
    }
    Ok(verdicts)
}

/// The reference's answers, in the order of `Verdict::answers`, for the
/// newest position of `game`.
fn reference_answers(game: &[Chess], position: &Chess) -> [bool; 4] {
    // python-chess's is_fifty_moves asks for a legal move left.
    let fifty_moves = fifty_move_rule(position) && !position.legal_moves().is_empty();
    [
        third_occurrence(game),
        fifty_moves,
        position.is_checkmate(),
        insufficient_material(position),
    ]
}

/// Checks the reference's draw rules at every position of one replayed game
/// against python-chess's verdicts.
fn check_verdicts(id: &str, game: &[Chess], verdicts: &[Verdict<'_>]) -> TestResult {
    assert_eq!(game.len(), verdicts.len(), "positions of {id}");
    for (ply, verdict) in verdicts.iter().enumerate() {
        let so_far = game.get(..=ply).ok_or("missing position")?;
        let position = so_far.last().ok_or("missing position")?;
        let case = format!("{id} at ply {ply}");
        let fen = Fen::from_position(position, EnPassantMode::Always).to_string();
        assert_eq!(fen, verdict.fen, "FEN of {case}");
        assert_eq!(
            reference_answers(so_far, position),
            verdict.answers,
            "third occurrence, fifty-move rule, checkmate and insufficient material at {case}"
        );
        let [third, _, checkmate, insufficient] = verdict.answers;
        let clock_100 = position.halfmoves() >= 100;
        assert_eq!(
            drawn_by_rule(so_far),
            third || (clock_100 && !checkmate) || insufficient,
            "draw by rule at {case}"
        );
    }
    Ok(())
}

#[test]
fn the_draw_rules_give_python_chess_s_verdicts_over_every_staged_game() -> TestResult {
    let mut positions = 0;
    for fields in data_lines(GAMES) {
        let [id, fen, moves, ..] = fields[..] else {
            return Err(format!("games.tsv: too few fields in {fields:?}").into());
        };
        let moves: Vec<_> = moves.split(' ').collect();
        let verdicts = verdicts_of(id)?;
        check_verdicts(id, &replayed_by_shakmaty(fen, &moves)?, &verdicts)?;
        check_verdicts(id, &replayed_by_fisher(fen, &moves)?, &verdicts)?;
        positions += verdicts.len();
    }
    assert_eq!(positions, 309, "positions in verdicts.tsv");
    Ok(())
}

#[test]
fn insufficient_material_is_shakmaty_s_answer_on_the_chosen_positions() -> TestResult {
    let mut rows = 0;
    for fields in data_lines(INSUFFICIENT_MATERIAL) {
        let [id, _, fen, python_chess, shakmaty, _] = fields[..] else {
            return Err(
                format!("insufficient-material.tsv: expected 6 fields in {fields:?}").into(),
            );
        };
        let answer = insufficient_material(&chess_position(&Position::from_fen(fen)?));
        assert_eq!(answer.to_string(), shakmaty, "shakmaty's answer for {id}");
        assert_eq!(
            answer.to_string(),
            python_chess,
            "python-chess's answer for {id}"
        );
        rows += 1;
    }
    assert_eq!(rows, 17, "rows of insufficient-material.tsv");
    Ok(())
}

pub(in crate::tests) mod second_occurrence;
pub(in crate::tests) mod staged;

/// The replay of D5 in the tests of `search` sees the third occurrence after
/// a2b1 only with the earlier positions.
#[test]
fn the_replay_accepts_a2b1_at_cp_0_only_with_the_earlier_positions() -> TestResult {
    let staged = staged_depths()?;
    let opening_4 = staged
        .iter()
        .find(|staged| staged.session == "opening-4-moves")
        .ok_or("no opening-4-moves in root-scores.tsv")?;
    let (earlier, root) = game_after(opening_4.fen, opening_4.moves)?;
    let earlier: Vec<_> = earlier.iter().map(chess_position).collect();
    let root = chess_position(&root);
    for depth in 1..=4 {
        principal_variation::verify_after(&earlier, &root, depth, 0, ["a2b1"])?;
        let error = principal_variation::verify_after(&earlier, &root, depth, 1400, ["a2b1"])
            .map_or_else(|error| error, |()| String::new());
        assert!(
            error.ends_with("ends at a draw by rule after 1 plies, so the score is 0, not 1400"),
            "depth {depth}: {error}"
        );
        if depth > 1 {
            let error = principal_variation::verify(&root, depth, 0, ["a2b1"])
                .map_or_else(|error| error, |()| String::new());
            assert!(
                error.ends_with(&format!("expected {depth} plies, got 1")),
                "depth {depth} without the earlier positions: {error}"
            );
        }
    }
    Ok(())
}

#[test]
fn search_draw_rules_match_the_staged_game_verdicts() -> TestResult {
    let mut checked = 0;
    for fields in data_lines(GAMES) {
        let [id, fen, moves, ..] = fields[..] else {
            return Err(format!("games.tsv: too few fields in {fields:?}").into());
        };
        let (mut earlier, last) = game_after(fen, moves)?;
        earlier.push(last);
        let verdicts = verdicts_of(id)?;
        assert_eq!(earlier.len(), verdicts.len(), "positions of {id}");
        for (ply, verdict) in verdicts.iter().enumerate() {
            let (before, position) = earlier.split_at(ply);
            let position = position.first().ok_or("missing position")?;
            let case = format!("{id} at ply {ply}");
            assert_eq!(position.to_fen(), verdict.fen, "FEN of {case}");
            assert_eq!(search_answers(before, position), verdict.answers, "{case}");
            checked += 1;
        }
    }
    assert_eq!(checked, 309, "positions in verdicts.tsv");
    Ok(())
}

fn search_answers(earlier: &[Position], position: &Position) -> [bool; 4] {
    use crate::draws::{EarlierPositions, fifty_move_draw};

    let prior = EarlierPositions::new(earlier, position);
    let legal_move = !position.legal_moves().is_empty();
    [
        prior.is_repetition_draw(position, 1),
        fifty_move_draw(position),
        !legal_move && position.is_in_check(),
        position.is_insufficient_material(),
    ]
}

#[test]
fn rules_insufficient_material_matches_the_staged_shakmaty_verdicts() -> TestResult {
    let mut checked = 0;
    for fields in data_lines(INSUFFICIENT_MATERIAL) {
        let [id, _, fen, _, shakmaty, _] = fields[..] else {
            return Err(
                format!("insufficient-material.tsv: expected 6 fields in {fields:?}").into(),
            );
        };
        let position = Position::from_fen(fen)?;
        assert_eq!(
            position.is_insufficient_material().to_string(),
            shakmaty,
            "shakmaty's answer for {id}"
        );
        checked += 1;
    }
    assert_eq!(checked, 17, "rows in insufficient-material.tsv");
    Ok(())
}

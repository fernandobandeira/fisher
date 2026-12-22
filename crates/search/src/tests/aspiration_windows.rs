#![cfg(test)]
//! Checks for the independently staged root searches of fisher-2a6.3.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

use rules::{Move, Position};
use shakmaty::{Chess, Position as _, uci::UciMove};
use tablebase::Tablebase;

use crate::{
    FinishedResult, MoveOrderMemory, RootTablebase, Score, SearchResult, TablebaseProbing,
    TranspositionTable, minimax_variations_with_tablebase, move_order::MoveKey,
};

use super::{
    comparison::{move_text, score_value},
    draw_policy::drawn_by_rule_or_second_occurrence,
    draws::data_lines,
    horizon_eligibility::eligible_outside_check,
    node_budget::{measured_budget, with_node_budget},
    observer::{self, Outcome, Reached, Record, RootEntry, TableBound},
    plain_minimax::{Horizon, Rules, chess_position, past_the_horizon_answer, score_prefix},
    principal_variation::verify_past_the_horizon_drawn_by,
    several_variations::check_first_variation,
    syzygy::{CommittedRanks, committed_ranks},
    table_rules,
};

mod audit;
mod data;
mod decision;
mod supplemental;
mod tree;
mod variations;

use data::{Depth, Finish, ResultKind, Run};

type TestError = Box<dyn Error>;
type TestResult<T = ()> = Result<T, TestError>;

const TIE_PATHS: &str = include_str!(
    "../../../../verification/expectations/past-the-horizon/iteration-17/tie-paths.tsv"
);

const FULL_BOUNDS: (i32, i32) = (-i32::MAX, i32::MAX);

struct Go<'a> {
    run: &'a Run,
    order: MoveOrderMemory,
    table: TranspositionTable,
    tables: Option<Tablebase>,
    prepared_tablebase: bool,
    eligible: Vec<Move>,
    ranks: Option<CommittedRanks>,
    last: Option<(u8, FinishedResult)>,
    last_offer: Option<(i32, u8)>,
    next_branch: Option<(u8, &'a [data::ExpectedAttempt])>,
    callbacks: u64,
}

struct ObservedDepth {
    result: Option<FinishedResult>,
    hits: u64,
    first_preparation: bool,
    record: Record,
    slot_before: Option<RootEntry>,
    slot_after: Option<RootEntry>,
    callbacks_before: u64,
    table_before: observer::TableImage,
    killers_before: Vec<crate::move_order::KillerMoves>,
    history_before: crate::history::History,
}

impl<'a> Go<'a> {
    fn new(run: &'a Run, mut table: TranspositionTable) -> TestResult<Self> {
        table.next_go();
        let eligible: Vec<_> = run
            .root
            .position
            .legal_moves()
            .into_iter()
            .filter(|&movement| {
                run.eligible.is_empty() || run.eligible.contains(&move_text(movement).as_str())
            })
            .collect();
        assert!(
            run.eligible.is_empty() || eligible.len() == run.eligible.len(),
            "{}: staged searchmoves must be legal and distinct",
            run.name
        );
        let tables = (run.root.directories != table_rules::EMPTY)
            .then(|| Tablebase::open(run.root.directories))
            .transpose()?;
        let ranks = run
            .depths
            .values()
            .any(|depth| {
                depth
                    .finish
                    .as_ref()
                    .is_some_and(|finish| finish.score.is_none())
            })
            .then(|| committed_ranks(&run.root.position))
            .transpose()?;
        Ok(Self {
            run,
            order: MoveOrderMemory::with_tablebase_probing(TablebaseProbing::default(), &eligible),
            table,
            tables,
            prepared_tablebase: false,
            eligible,
            ranks,
            last: None,
            last_offer: None,
            next_branch: None,
            callbacks: 0,
        })
    }

    fn slot(&self) -> Option<RootEntry> {
        self.table
            .entry(self.run.root.position.position_hash())
            .map(crate::transposition_table::Entry::observed)
    }

    fn search(&mut self, depth: u8, refuse_at: Option<u64>) -> TestResult<ObservedDepth> {
        let slot_before = self.slot();
        let callbacks_before = self.callbacks;
        let first_preparation = depth > 0 && self.tables.is_some() && !self.prepared_tablebase;
        self.prepared_tablebase |= first_preparation;
        let table_before = self.table.observed_image();
        let killers_before = self.order.killers.clone();
        let history_before = self.order.history.clone();
        let position = &self.run.root.position;
        let (result, record) = observer::observe_root(position, || {
            let mut stop = observer::asking(with_node_budget(|| {
                self.callbacks += 1;
                refuse_at == Some(self.callbacks)
            }));
            minimax_variations_with_tablebase(
                position,
                &[],
                depth,
                self.run.requested,
                &mut self.order,
                (&mut self.table, self.tables.as_ref()),
                &mut stop,
            )
        });
        let (result, hits) = result?;
        Ok(ObservedDepth {
            result,
            hits,
            first_preparation,
            record,
            slot_before,
            slot_after: self.slot(),
            callbacks_before,
            table_before,
            killers_before,
            history_before,
        })
    }

    fn check_finished(
        &mut self,
        depth: u8,
        expected: &Depth,
        observed: ObservedDepth,
    ) -> TestResult {
        let result = observed.result.as_ref().ok_or("depth was interrupted")?;
        let finish = expected.finish.as_ref().ok_or("depth has no finish line")?;
        self.check_ranking(depth, finish, result)?;
        self.check_staged_places(depth, &expected.ranks, result)?;
        let single = SearchResult::from(result.clone());
        assert_eq!(
            single.best_move,
            first_move(result),
            "variation 1 and MultiPV place 1"
        );
        assert_eq!(
            result.variations.first().map(|(score, _)| *score),
            Some(result.score),
            "score of MultiPV place 1"
        );
        self.replay(depth, result)?;
        self.check_record(depth, &observed)?;
        self.next_branch = self.selected_branch(depth, &observed)?;

        self.last_offer = self.check_storage(depth, finish, &observed, first_move(result));
        assert_eq!(
            self.order.principal_variation, single.principal_variation,
            "{} depth {depth}: memory after completion",
            self.run.name
        );
        if adapter::HAS_REMEMBERED_SCORE {
            assert_eq!(
                adapter::remembered_score(&self.order),
                Some(score_value(result.score)),
                "{} depth {depth}: score in memory at the finished return",
                self.run.name
            );
        }
        self.last = observed.result.map(|result| (depth, result));
        Ok(())
    }

    fn selected_branch(
        &self,
        depth: u8,
        observed: &ObservedDepth,
    ) -> TestResult<Option<(u8, &'a [data::ExpectedAttempt])>> {
        let cases = &self.run.selected_variations;
        if !cases.variations.contains_key(&depth) {
            return Ok(None);
        }
        let source = self.verified_selected_draw_origin(depth, observed)?;
        let result = observed
            .result
            .as_ref()
            .ok_or("no finished depth to select a branch")?;
        let chosen = &result.variations.first().ok_or("no selected variation")?.1;
        let variation = cases.selected(depth, chosen, source)?;
        let next = variations::next_depth(depth)?;
        Ok(Some((next, cases.attempts(next, variation)?)))
    }

    fn start(&self, depth: u8) -> TestResult<decision::Start> {
        let previous = self
            .last
            .as_ref()
            .map(|(previous_depth, result)| {
                let variation = result
                    .variations
                    .first()
                    .map_or(&[][..], |(_, moves)| moves.as_slice());
                let score = match result.score {
                    Score::Centipawns(_) if self.ranks.is_some() => None,
                    score @ (Score::Centipawns(_) | Score::Mate { .. }) => Some(score_value(score)),
                };
                let origin = if self.ranks.is_some() && score.is_none() {
                    "tb-bound"
                } else {
                    self.replayed_origin(*previous_depth, variation)?
                };
                Ok::<_, TestError>(decision::Previous {
                    depth: *previous_depth,
                    score,
                    origin,
                    variation: !variation.is_empty(),
                })
            })
            .transpose()?;
        Ok(decision::Start {
            depth,
            previous,
            requested: self.run.requested.get(),
            clipped: self
                .run
                .requested
                .get()
                .min(u8::try_from(self.eligible.len())?),
            ranked: self.ranks.is_some(),
        })
    }

    fn expected_attempts<'b>(
        &'b self,
        depth: u8,
        expected: &'b Depth,
    ) -> TestResult<&'b [data::ExpectedAttempt]> {
        if self.run.selected_variations.requires_branch(depth) {
            return self
                .next_branch
                .filter(|(next, _)| *next == depth)
                .map(|(_, branch)| branch)
                .ok_or_else(|| {
                    format!(
                        "{} depth {depth}: real search did not select the required branch",
                        self.run.name
                    )
                    .into()
                });
        }
        Ok(&expected.attempts)
    }

    fn check_staged_places(
        &self,
        depth: u8,
        ranked: &[data::Rank],
        result: &FinishedResult,
    ) -> TestResult {
        if matches!(self.order.root_tablebase, RootTablebase::Ranked(_)) {
            assert!(
                ranked.is_empty(),
                "D137 ranks are staged in the Syzygy cases"
            );
            return Ok(());
        }
        assert_eq!(
            ranked.len(),
            result.variations.len(),
            "{} depth {depth}: number of staged places",
            self.run.name
        );
        for (place, (rank, (score, variation))) in ranked.iter().zip(&result.variations).enumerate()
        {
            let first = variation.first().copied().map(move_text);
            assert_eq!(
                (first.as_deref(), *score),
                (Some(rank.movement), typed_score(rank.score)),
                "{} depth {depth} place {}: independent D73 ranking",
                self.run.name,
                place + 1
            );
            let origin = self.replayed_origin(depth, variation)?;
            assert!(
                rank.origin.split('+').any(|staged| staged == origin),
                "{} depth {depth} place {}: replayed origin {origin}, staged {}",
                self.run.name,
                place + 1,
                rank.origin
            );
        }
        Ok(())
    }

    fn replayed_origin(&self, depth: u8, variation: &[Move]) -> TestResult<&'static str> {
        let root = chess_position(&self.run.root.position);
        let tables = table_rules::tables(self.run.root.directories);
        let table_score = table_rules::replay_scores(&tables, std::slice::from_ref(&root));
        let mut game = vec![root];
        for movement in variation.iter().copied().map(move_text) {
            let position = game.last().ok_or("missing position in variation")?;
            game.push(position.clone().play(shakmaty_move(position, &movement)?)?);
        }
        let position = game.last().ok_or("missing replay endpoint")?;
        let ply = u8::try_from(variation.len())?;
        Ok(if super::draw_rules::drawn_by_rule(&game) {
            "rule"
        } else if super::draw_policy::second_occurrence_after_root(&game, 0) {
            "second-occurrence"
        } else if position.is_checkmate() {
            "mate"
        } else if position.is_stalemate() {
            "stalemate"
        } else if let Some(score) = (ply < depth).then(|| table_score(position, ply)).flatten() {
            if score.abs() <= 1 {
                "tb-exact"
            } else {
                "tb-bound"
            }
        } else {
            "eval"
        })
    }

    fn check_ranking(&self, depth: u8, expected: &Finish, result: &FinishedResult) -> TestResult {
        let previous = self
            .last
            .as_ref()
            .and_then(|(_, result)| first_move(result));
        let first = first_move(result);
        assert_eq!(
            result.variations.len(),
            usize::from(self.run.requested.get()).min(self.eligible.len()),
            "{} depth {depth}: number of reported places",
            self.run.name
        );
        if let Some(expected_score) = expected.score {
            assert_eq!(
                result.score,
                typed_score(expected_score),
                "{} depth {depth}: plain minimax score (D35, D191)",
                self.run.name
            );
            let scores = self
                .run
                .root
                .scores
                .get(&depth)
                .ok_or("no staged root scores")?;
            let mut legal_order: Vec<_> = self
                .eligible
                .iter()
                .map(|&movement| {
                    let text = move_text(movement);
                    let scored = scores
                        .get(text.as_str())
                        .ok_or_else(|| format!("{text} missing from root scores"))?;
                    Ok((movement, scored.score))
                })
                .collect::<TestResult<_>>()?;
            let best_score = legal_order.iter().map(|&(_, score)| score).max();
            legal_order.sort_by_key(|&(movement, score)| {
                (
                    Reverse(score),
                    !(Some(movement) == previous && Some(score) == best_score),
                )
            });
            for (place, ((expected_move, expected_score), (score, variation))) in
                legal_order.iter().zip(&result.variations).enumerate()
            {
                assert_eq!(
                    (variation.first().copied(), *score),
                    (Some(*expected_move), typed_score(*expected_score)),
                    "{} depth {depth}, place {}: ranking by score and D73 ties",
                    self.run.name,
                    place + 1,
                );
            }
            assert!(
                first.is_some_and(|movement| expected
                    .best_moves
                    .contains(&move_text(movement).as_str())),
                "{} depth {depth}: top move is outside the staged best moves",
                self.run.name
            );
        } else {
            self.check_ranked(depth, result)?;
        }
        Ok(())
    }

    fn check_storage(
        &self,
        depth: u8,
        expected: &Finish,
        observed: &ObservedDepth,
        first: Option<Move>,
    ) -> Option<(i32, u8)> {
        let offered_at_root: Vec<_> = observed
            .record
            .root_writes
            .iter()
            .filter(|write| write.ply == 0)
            .collect();
        assert!(
            offered_at_root.iter().all(|write| write.matches_root),
            "write at ply 0 used another position's key"
        );
        let mut exact = offered_at_root
            .iter()
            .map(|write| write.offered)
            .filter(|entry| {
                entry
                    .score
                    .is_some_and(|(_, bound)| bound == TableBound::Exact)
            });
        let offered = expected.offer.map(|(score, depth)| RootEntry {
            depth,
            movement: first.as_ref().map(MoveKey::from),
            score: Some((score, TableBound::Exact)),
        });
        let actual = exact.next();
        assert!(
            actual == offered && exact.next().is_none(),
            "{} depth {depth}: wrong exact write offered at ply 0",
            self.run.name
        );
        assert!(
            offered.is_some() || offered_at_root.is_empty(),
            "restricted or ranked root offered a write"
        );
        // check_record already replayed replacement through the actual return.
        actual.and_then(|entry| entry.score.map(|(score, _)| (score, entry.depth)))
    }

    fn check_ranked(&self, depth: u8, result: &FinishedResult) -> TestResult {
        assert!(
            matches!(self.order.root_tablebase, RootTablebase::Ranked(_)),
            "{} depth {depth}: the root was not ranked",
            self.run.name
        );
        let ranks = self.ranks.as_ref().ok_or("no independent D137 ranks")?;
        assert_eq!(
            first_move(result).map(move_text).as_deref(),
            Some(ranks.best),
            "best move of the ranked root"
        );
        Ok(())
    }

    fn rank_report(&self, depth: u8, movement: Move) -> TestResult<Option<(Score, bool)>> {
        let Some(ranks) = &self.ranks else {
            return Ok(None);
        };
        let (_, rank_score) = ranks
            .moves
            .get(move_text(movement).as_str())
            .ok_or("move has no staged D137 rank")?;
        let searched = self.ranked_move_score(depth, movement)?;
        Ok(Some(match searched {
            Score::Mate { plies, .. } if plies <= depth => (searched, false),
            Score::Mate { .. } | Score::Centipawns(_) => (*rank_score, true),
        }))
    }

    fn ranked_move_score(&self, depth: u8, movement: Move) -> TestResult<Score> {
        let reference = past_the_horizon_answer(
            Rules::TablesSecondOccurrenceAfter(self.run.root.directories, 0),
            Horizon::LookPastWithCutoffsInside,
            &[],
            &self.run.root.position,
            depth,
        );
        reference
            .minimax
            .root_moves
            .into_iter()
            .find_map(|(played, score)| (played == movement).then_some(score))
            .ok_or("ranked move has no D35 score".into())
    }

    fn replay(&self, depth: u8, result: &FinishedResult) -> TestResult {
        let root = chess_position(&self.run.root.position);
        let tables = table_rules::tables(self.run.root.directories);
        let table_score = table_rules::replay_scores(&tables, std::slice::from_ref(&root));
        for (place, (score, variation)) in result.variations.iter().enumerate() {
            let first = variation
                .first()
                .copied()
                .ok_or("reported variation is empty")?;
            if let Some((expected, rank_line)) = self.rank_report(depth, first)? {
                assert_eq!(
                    *score,
                    expected,
                    "{} depth {depth} place {}: D137 reported score",
                    self.run.name,
                    place + 1
                );
                if rank_line {
                    Self::replay_ranked_win(depth, &root, &tables, variation)?;
                    continue;
                }
            }
            verify_past_the_horizon_drawn_by(
                |game| drawn_by_rule_or_second_occurrence(game, 0),
                &table_score,
                &[],
                &root,
                depth,
                score_value(*score),
                variation.iter().copied().map(move_text),
            )
            .map_err(|error| {
                format!(
                    "{} depth {depth} place {}: {error}",
                    self.run.name,
                    place + 1
                )
            })?;
            self.check_prefix_scores(depth, score_value(*score), variation)?;
        }
        Ok(())
    }

    fn replay_ranked_win(
        depth: u8,
        root: &Chess,
        tables: &table_rules::Tables,
        variation: &[Move],
    ) -> TestResult {
        assert_eq!(
            variation.len(),
            usize::from(depth),
            "length of D137 rank line"
        );
        let mut position = root.clone();
        for (index, movement) in variation.iter().copied().map(move_text).enumerate() {
            let movement = shakmaty_move(&position, &movement)?;
            position = position.play(movement)?;
            let expected = if index.is_multiple_of(2) {
                shakmaty_syzygy::Wdl::Loss
            } else {
                shakmaty_syzygy::Wdl::Win
            };
            assert_eq!(
                tables.wdl(&position),
                Some(expected),
                "D137 rank line loses the table win after ply {}",
                index + 1
            );
        }
        Ok(())
    }

    fn check_prefix_scores(&self, depth: u8, score: i32, variation: &[Move]) -> TestResult {
        let mut position = self.run.root.position;
        let mut earlier = Vec::new();
        for &movement in variation {
            earlier.push(position);
            position = position.play(movement).ok_or("illegal move in prefix")?;
            let value = score_prefix(self.run.root.directories, &earlier, &position, depth);
            assert_eq!(
                value,
                Some(score),
                "{} depth {depth}: plain minimax after prefix ending in {}",
                self.run.name,
                move_text(movement)
            );
        }
        Ok(())
    }

    fn check_record(&self, depth: u8, observed: &ObservedDepth) -> TestResult {
        let record = &observed.record;
        assert!(
            !record.roots.is_empty(),
            "{} depth {depth}: no observed root search",
            self.run.name
        );
        let rank_hits = self.check_ranking_plays(depth, observed)?;
        let drawn = check_plays(&self.run.root, depth, record)?;
        let audit = audit::check(self, observed, depth)?;
        tree::check(self, observed, &audit, depth, &drawn)?;
        assert_eq!(
            observed.hits,
            rank_hits + u64::try_from(record.probes.len())?,
            "{} depth {depth}: successful probes and root ranks",
            self.run.name
        );
        let (nodes, deepest) = self.check_root_accounting(depth, observed, rank_hits)?;
        observer::check_charges(record, nodes, self.callbacks - observed.callbacks_before)?;
        if let Some(result) = &observed.result {
            assert_eq!(
                (result.nodes, usize::from(result.selective_depth)),
                (nodes, deepest),
                "{} depth {depth}: node total or selective depth",
                self.run.name
            );
        }
        self.check_origin_case(depth, observed)
    }

    fn check_root_accounting(
        &self,
        depth: u8,
        observed: &ObservedDepth,
        rank_hits: u64,
    ) -> TestResult<(u64, usize)> {
        let record = &observed.record;
        let mut nodes = 0;
        let mut probes = rank_hits;
        let mut deepest = 0;
        let mut previous_end = 0;
        let mut previous_asks = 0;
        let mut previous_probes = 0;
        for root in &record.roots {
            let attempt = record
                .attempts
                .get(root.index)
                .ok_or("missing root attempt")?;
            let exit = attempt.exit.ok_or("root attempt did not leave")?;
            self.check_attempt_header(depth, root, attempt);
            assert_eq!(
                (
                    attempt.entry.plays,
                    attempt.entry.asks,
                    root.probes_at_entry
                ),
                (previous_end, previous_asks, previous_probes),
                "work between root attempts"
            );
            let (attempt_nodes, attempt_probes, attempt_depth) =
                check_attempt_accounting(record, root, attempt.entry, exit)?;
            nodes += attempt_nodes;
            probes += attempt_probes;
            deepest = deepest.max(attempt_depth);
            previous_end = exit.plays;
            previous_asks = exit.asks;
            previous_probes = root.probes_at_exit;
        }
        assert_eq!(
            (previous_end, previous_asks, previous_probes),
            (record.plays.len(), record.asks, record.probes.len()),
            "work after the last root attempt"
        );
        assert_eq!(probes, observed.hits, "total successful probes");
        Ok((nodes, deepest))
    }

    fn check_attempt_header(
        &self,
        depth: u8,
        root: &observer::RootAttempt,
        attempt: &observer::Attempt,
    ) {
        assert_eq!(
            root.ranked,
            self.ranks.is_some(),
            "wrong ranked-root precondition"
        );
        let last_finished = self.last.as_ref().map(|(_, result)| result);
        let remembered = last_finished
            .and_then(|result| result.variations.first())
            .map_or(&[][..], |(_, moves)| moves.as_slice());
        assert_eq!(
            (
                attempt.parent,
                attempt.reached,
                attempt.ply,
                attempt.remaining
            ),
            (None, Reached::Root, 0, usize::from(depth)),
            "the attempt did not search the same root and depth"
        );
        assert_eq!(
            root.before.remembered_variation, remembered,
            "root attempt lost or replaced the finished variation"
        );
        if adapter::HAS_REMEMBERED_SCORE {
            assert_eq!(
                root.before.remembered_score,
                last_finished.map(|result| score_value(result.score)),
                "root attempt lost or replaced the finished score"
            );
        }
    }

    fn check_origin_case(&self, depth: u8, observed: &ObservedDepth) -> TestResult {
        if self.run.name == "selected-origin-tie" && matches!(depth, 4 | 5) {
            return self.check_tied_origin(depth, observed);
        }
        let origin = match (self.run.name, depth) {
            ("unrelated-probes", 4) => "eval",
            ("ambiguous-draw", 4) => "tb-exact",
            _ => return Ok(()),
        };
        let result = observed
            .result
            .as_ref()
            .ok_or("the preceding depth did not finish")?;
        let chosen = result
            .variations
            .first()
            .ok_or("no selected variation")?
            .1
            .as_slice();
        let movement = chosen
            .first()
            .copied()
            .map(move_text)
            .ok_or("no selected root move")?;
        let score = self
            .run
            .root
            .scores
            .get(&depth)
            .and_then(|scores| scores.get(movement.as_str()))
            .ok_or("first move has no staged origin")?;
        assert_eq!(
            score.origin, origin,
            "{} depth {depth}: origin of the selected move",
            self.run.name
        );
        let record = &observed.record;
        let on_path = |probe: &observer::SuccessfulProbe| match probe.reached {
            Reached::By(play) => record.variation(play),
            Reached::Root | Reached::Elsewhere => None,
        };
        if origin == "eval" {
            assert!(self.table.entries.is_empty());
            assert!(
                record
                    .probes
                    .iter()
                    .filter_map(on_path)
                    .any(|path| !chosen.starts_with(&path)),
                "unrelated-probes depth 4 made no successful probe off the selected line"
            );
        } else {
            assert!(
                record.probes.iter().any(|probe| {
                    probe.bound == TableBound::Exact
                        && probe.value == 0
                        && on_path(probe).is_some_and(|path| path == chosen)
                }),
                "the selected draw had no successful table probe"
            );
        }
        Ok(())
    }

    fn verified_selected_draw_origin(
        &self,
        depth: u8,
        observed: &ObservedDepth,
    ) -> TestResult<&'static str> {
        assert!(
            self.table.entries.is_empty(),
            "the selected-line probe witness uses zero slots"
        );
        let result = observed
            .result
            .as_ref()
            .ok_or("the chosen depth did not finish")?;
        let chosen = &result
            .variations
            .first()
            .ok_or("missing chosen variation")?
            .1;
        assert_eq!(
            result.score,
            crate::Score::Centipawns(0),
            "selected draw did not score 0"
        );
        let record = &observed.record;
        let path_is_chosen = |play| record.variation(play).is_some_and(|path| path == *chosen);
        match self.replayed_origin(depth, chosen)? {
            "rule" if (0..record.plays.len()).any(path_is_chosen) => Ok("rule"),
            "tb-exact"
                if record.probes.iter().any(|probe| {
                    let Reached::By(play) = probe.reached else {
                        return false;
                    };
                    probe.ply < depth
                        && probe.bound == TableBound::Exact
                        && probe.value == 0
                        && path_is_chosen(play)
                }) =>
            {
                Ok("tb-exact")
            }
            origin => {
                Err(format!("unverified source of selected draw at depth {depth}: {origin}").into())
            }
        }
    }

    fn check_tied_origin(&self, depth: u8, observed: &ObservedDepth) -> TestResult {
        let source = self.verified_selected_draw_origin(depth, observed)?;
        let finished = observed.result.as_ref().ok_or("missing finished tie")?;
        let (_, chosen) = finished.variations.first().ok_or("missing selected tie")?;
        let depth_text = depth.to_string();
        assert!(
            data_lines(TIE_PATHS).any(|fields| {
                matches!(fields.as_slice(), [staged_depth, "b2b1", staged_source, path]
                    if *staged_depth == depth_text && *staged_source == source
                    && chosen.iter().copied().map(move_text).eq(path.split_whitespace()))
            }),
            "selected-origin-tie depth {depth}: no staged {source} path for {chosen:?}"
        );
        self.check_stored_tie_origin(depth, source)?;
        if depth == 4 {
            assert_eq!(source, "rule");
            self.check_tied_table_alternative(depth, observed)?;
        }
        Ok(())
    }

    fn check_stored_tie_origin(&self, depth: u8, source: &str) -> TestResult {
        use crate::ScoreOrigin;

        let stored = self.order.previous_depth.ok_or_else(|| {
            format!("selected-origin-tie depth {depth}: no stored depth for replayed {source}")
        })?;
        let actual = match stored.origin {
            ScoreOrigin::DrawByRule => "rule",
            ScoreOrigin::Tablebase => "tablebase",
            ScoreOrigin::Evaluation => "eval",
            ScoreOrigin::SecondOccurrence => "second-occurrence",
            ScoreOrigin::Terminal => "terminal",
            ScoreOrigin::Unresolved => "unresolved",
        };
        let expected = if source == "tb-exact" {
            "tablebase"
        } else {
            source
        };
        if (stored.depth, actual) == (depth, expected) {
            Ok(())
        } else {
            Err(format!(
                "selected-origin-tie depth {depth}: stored depth {} origin {actual}, replayed {source}",
                stored.depth
            ).into())
        }
    }

    fn check_tied_table_alternative(&self, depth: u8, observed: &ObservedDepth) -> TestResult {
        assert!(
            self.table.entries.is_empty(),
            "selected-origin witness uses zero slots"
        );
        let scores = self
            .run
            .root
            .scores
            .get(&depth)
            .ok_or("missing tie depth")?;
        let alternative = scores
            .get("c1b1")
            .ok_or("missing staged alternative c1b1")?;
        assert_eq!(alternative.origin, "tb-exact");
        let record = &observed.record;
        assert!(
            record.probes.iter().any(|probe| {
                let Reached::By(play) = probe.reached else {
                    return false;
                };
                probe.ply == 2
                    && probe.bound == TableBound::Exact
                    && probe.value == 0
                    && record
                        .variation(play)
                        .is_some_and(|moves| moves.into_iter().map(move_text).eq(["c1b1", "a3b2"]))
            }),
            "selected-origin-tie depth 4 had no exact table draw on c1b1 a3b2"
        );
        Ok(())
    }

    fn check_ranking_plays(&self, depth: u8, observed: &ObservedDepth) -> TestResult<u64> {
        let plays = &observed.record.ranking_plays;
        let starts = observed.record.ranking_starts;
        if !observed.first_preparation {
            assert!(
                starts == 0 && plays.is_empty(),
                "{} depth {depth}: ranked root moves again after preparation ({starts} starts, {} plays)",
                self.run.name,
                plays.len()
            );
            return Ok(0);
        }
        assert!(starts <= 1, "repeated ranking within the first preparation");
        if self.ranks.is_none() {
            return Ok(0);
        }
        assert_eq!(starts, 1, "missing root ranking preparation");
        let mut ranking: Vec<_> = plays.iter().copied().map(move_text).collect();
        let mut eligible: Vec<_> = self.eligible.iter().copied().map(move_text).collect();
        ranking.sort_unstable();
        eligible.sort_unstable();
        assert_eq!(
            ranking, eligible,
            "root ranks did not probe the eligible moves"
        );
        Ok(u64::try_from(self.eligible.len())?)
    }
}

fn typed_score(value: i32) -> Score {
    match u8::try_from(super::principal_variation::MATE_SCORE - value.abs()) {
        Ok(plies) => Score::Mate {
            plies,
            winning: value.is_positive(),
        },
        Err(_) => Score::Centipawns(value),
    }
}

fn first_move(result: &FinishedResult) -> Option<Move> {
    result
        .variations
        .first()
        .and_then(|(_, moves)| moves.first())
        .copied()
}

fn check_attempt_accounting(
    record: &Record,
    root: &observer::RootAttempt,
    entry: observer::Marks,
    exit: observer::Marks,
) -> TestResult<(u64, u64, usize)> {
    let played = record
        .plays
        .get(entry.plays..exit.plays)
        .ok_or("wrong play range")?;
    let asked = record
        .nodes_before_ask
        .get(entry.asks..exit.asks)
        .ok_or("wrong callback range")?;
    let nodes = u64::try_from(played.len())?;
    let probes = u64::try_from(root.probes_at_exit - root.probes_at_entry)?;
    assert_eq!(
        exit.nodes.checked_sub(entry.nodes),
        Some(nodes),
        "wrong node charge at attempt exit"
    );
    assert_eq!(
        exit.tablebase_hits.checked_sub(entry.tablebase_hits),
        Some(probes),
        "wrong probe count at attempt exit"
    );
    for offset in 0..played.len() {
        assert_eq!(
            record.nodes_after_play(entry.plays + offset),
            Some(entry.nodes + u64::try_from(offset + 1)?),
            "play {}: wrong node charge",
            entry.plays + offset,
        );
    }
    for (offset, sampled) in asked.iter().enumerate() {
        assert_eq!(
            *sampled,
            Some(entry.nodes + u64::try_from(offset)?),
            "ask {}: wrong node charge",
            entry.asks + offset
        );
    }
    let deepest = played
        .iter()
        .filter_map(|play| play.depth)
        .max()
        .unwrap_or(0);
    assert_eq!(
        usize::from(root.deepest_at_exit),
        usize::from(root.deepest_at_entry).max(deepest),
        "attempt selective depth did not match its deepest play"
    );
    Ok((nodes, probes, deepest))
}

fn shakmaty_move(position: &Chess, movement: &str) -> TestResult<shakmaty::Move> {
    Ok(movement.parse::<UciMove>()?.to_move(position)?)
}

/// Every counted path is one unpruned plain minimax could play (D190).
/// Replay the actual paths independently without enumerating the unused branches.
fn check_plays(root: &data::Root, depth: u8, record: &Record) -> TestResult<Vec<bool>> {
    let position = chess_position(&root.position);
    let tables = table_rules::tables(root.directories);
    let probing = root.directories != table_rules::EMPTY
        && table_rules::probes_inside(&tables, std::slice::from_ref(&position));
    record
        .plays
        .iter()
        .enumerate()
        .map(|(index, play)| {
            let path = record
                .variation(index)
                .ok_or("a play is off the root variation")?;
            assert_eq!(play.depth, Some(path.len()), "play {index}: wrong ply");
            check_path(
                &position,
                probing.then_some(tables.as_ref()),
                depth,
                index,
                path,
            )
        })
        .collect()
}

fn check_path(
    root: &Chess,
    tables: Option<&table_rules::Tables>,
    depth: u8,
    index: usize,
    path: Vec<Move>,
) -> TestResult<bool> {
    let mut game = vec![root.clone()];
    for (ply, movement) in path.into_iter().enumerate() {
        let position = game.last().ok_or("no root for replay")?;
        let movement = shakmaty_move(position, &move_text(movement))?;
        if ply >= usize::from(depth)
            && !position.is_check()
            && !eligible_outside_check(position, movement)
        {
            return Err(format!(
                "play {index}: ineligible {} past the horizon",
                UciMove::from_standard(movement)
            )
            .into());
        }
        assert!(
            ply == 0 || !drawn_by_rule_or_second_occurrence(&game, 0),
            "play {index}: continued after a draw"
        );
        if let Some(tables) = tables
            && ply > 0
            && ply < usize::from(depth)
        {
            let ply = u8::try_from(ply)?;
            assert!(
                !matches!(
                    table_rules::d128(tables, position, ply, usize::from(depth - ply)),
                    Some(table_rules::Probe::Exact(_))
                ),
                "play {index}: D190 continued after a D128 exact answer before the horizon"
            );
        }
        game.push(position.clone().play(movement)?);
    }
    Ok(drawn_by_rule_or_second_occurrence(&game, 0))
}

fn table_for(
    run: &Run,
    tables: &mut BTreeMap<&str, TranspositionTable>,
) -> TestResult<TranspositionTable> {
    match run.table {
        "none" => Ok(TranspositionTable::with_entries(0)),
        "empty" => Ok(TranspositionTable::with_entries(1 << 16)),
        after => {
            let source = after
                .strip_prefix("after ")
                .ok_or("unknown transposition table")?;
            let table = tables
                .get(source)
                .cloned()
                .ok_or_else(|| format!("{}: missing retained table from {source}", run.name))?;
            assert!(
                table.entry(run.root.position.position_hash()).is_some(),
                "{}: the retained table lacks its root entry",
                run.name
            );
            Ok(table)
        }
    }
}

fn check_terminal(go: &mut Go<'_>) -> TestResult {
    assert!(go.eligible.is_empty() && go.run.root.position.legal_moves().is_empty());
    assert!(
        !go.run.root.position.is_in_check(),
        "the staged terminal root is a stalemate"
    );
    // An isolated call verifies the search boundary. Deepening does not call it here.
    let observed = go.search(1, None)?;
    assert_eq!(
        observed.result,
        Some(FinishedResult {
            score: crate::Score::Centipawns(0),
            nodes: 0,
            selective_depth: 0,
            variations: Vec::new()
        })
    );
    assert!(observed.record.plays.is_empty() && observed.record.root_writes.is_empty());
    assert!(observed.record.probe_calls.is_empty() && observed.record.probes.is_empty());
    assert_eq!(observed.hits, 0, "terminal stalemate does not count a hit");
    assert_eq!(go.check_ranking_plays(1, &observed)?, 0);
    audit::check(go, &observed, 1)?;
    Ok(())
}

fn check_matrix(
    mut check: impl FnMut(&Go<'_>, u8, &Depth, &[data::ExpectedAttempt], &ObservedDepth) -> TestResult,
) -> TestResult {
    let runs = data::runs()?;
    let mut tables = BTreeMap::new();
    let mut variations = Vec::new();
    for run in &runs {
        let table = table_for(run, &mut tables)?;
        let mut go = Go::new(run, table)?;
        let mut first_by_depth = BTreeMap::new();
        for (&depth, expected) in &run.depths {
            if expected.terminal {
                check_terminal(&mut go)?;
            } else {
                let observed = go.search(depth, None)?;
                check(
                    &go,
                    depth,
                    expected,
                    go.expected_attempts(depth, expected)?,
                    &observed,
                )?;
                go.check_finished(depth, expected, observed)?;
                let finished = go.last.as_ref().ok_or("no finished depth")?;
                first_by_depth.insert(depth, finished.1.variations.first().cloned());
            }
        }
        tables.insert(run.name, go.table);
        variations.push((run, first_by_depth));
    }
    check_multipv_agreement(&variations)
}

type FirstVariations = BTreeMap<u8, Option<(crate::Score, Vec<Move>)>>;

fn check_multipv_agreement(variations: &[(&Run, FirstVariations)]) -> TestResult {
    for &(run, ref several) in variations.iter().filter(|(run, _)| run.requested.get() > 1) {
        let (_, single) = variations
            .iter()
            .find(|(peer, first)| {
                peer.requested.get() == 1
                    && peer.root.position == run.root.position
                    && peer.eligible == run.eligible
                    && peer.table == run.table
                    && first.keys().eq(several.keys())
            })
            .ok_or_else(|| format!("{}: no comparable setting of MultiPV 1", run.name))?;
        for (depth, (one, first)) in single.keys().zip(single.values().zip(several.values())) {
            let first = first
                .as_ref()
                .map(|(score, moves)| (*score, moves.as_slice()));
            let one = one
                .as_ref()
                .map(|(score, moves)| (*score, moves.as_slice()));
            check_first_variation(first.as_slice(), one)
                .map_err(|error| format!("{} depth {depth}: {error}", run.name))?;
        }
    }
    Ok(())
}

#[test]
fn every_finished_depth_matches_plain_minimax_and_replays_every_place() -> TestResult {
    crate::tests::with_probe_timeout(|| {
        let _budget = measured_budget(129_737, 23_324);
        check_matrix(|_, _, _, _, _| Ok(()))
    })
}

#[test]
fn rust_plain_minimax_reproduces_every_staged_root_move_score() -> TestResult {
    use super::plain_minimax::{Horizon, Rules, past_the_horizon_answer};

    let mut seen = BTreeSet::new();
    let mut scored_depths = 0;
    for run in data::runs()? {
        let position = &run.root.position;
        for (&depth, expected) in &run.root.scores {
            if !seen.insert((position.to_fen(), run.root.directories, depth)) {
                continue;
            }
            let answer = past_the_horizon_answer(
                Rules::TablesSecondOccurrenceAfter(run.root.directories, 0),
                Horizon::LookPastWithCutoffsInside,
                &[],
                position,
                depth,
            );
            assert_eq!(
                answer.minimax.root_moves.len(),
                expected.len(),
                "{} depth {depth}",
                run.name
            );
            scored_depths += usize::from(!expected.is_empty());
            check_reference_scores(run.name, depth, answer.minimax, expected)?;
        }
    }
    assert!(scored_depths > 0, "no scored root depths");
    Ok(())
}

fn check_reference_scores(
    run: &str,
    depth: u8,
    minimax: super::plain_minimax::PlainMinimax,
    expected: &BTreeMap<&str, data::RootMove>,
) -> TestResult {
    if expected.is_empty() {
        assert_eq!(
            minimax.score,
            crate::Score::Centipawns(0),
            "{run}: terminal reference root must be stalemate"
        );
    }
    for (movement, answer) in minimax.root_moves {
        let text = move_text(movement);
        let score = expected
            .get(text.as_str())
            .ok_or("no staged score for the root move")?;
        assert_eq!(
            score_value(answer),
            score.score,
            "{run} depth {depth}, move {text}: Rust D35"
        );
    }
    Ok(())
}

mod candidate;

mod candidate_registration;

#[test]
fn an_interruption_on_the_retained_search_keeps_only_the_finished_depth() -> TestResult {
    let _budget = measured_budget(1_986, 567);
    let runs = data::runs()?;
    for (name, entries) in [("fail-high", 0), ("fail-high-empty", 1 << 16)] {
        let run = runs
            .iter()
            .find(|run| run.name == name)
            .ok_or("no staged retained interruption run")?;
        let stop = run
            .interruptions
            .iter()
            .find(|stop| stop.depth == 5)
            .ok_or("no staged depth-5 interruption")?;
        let table = TranspositionTable::with_entries(entries);
        let mut go = Go::new(run, table.clone())?;
        for (&depth, expected) in run.depths.range(..stop.depth) {
            let observed = go.search(depth, None)?;
            go.check_finished(depth, expected, observed)?;
        }
        let complete = go.search(stop.depth, None)?;
        candidate::interruption(run, table, stop, &complete, None)?;
    }
    Ok(())
}

mod adapter;
mod worked;

/// D181's existing UCI session only has force if h7c7 has already scored
/// mate when the latter part of depth 2 is refused.
#[test]
fn the_d181_refusal_follows_the_mating_root_move() -> TestResult {
    let _budget = measured_budget(49, 37);
    const SESSION: &str = include_str!(
        "../../../../verification/expectations/go-mate/sessions/interrupted-depth.uci"
    );
    let fen = SESSION
        .lines()
        .find_map(|line| line.strip_prefix("> position fen "))
        .ok_or("D181 session has no root")?;
    let (mate, nodes) = SESSION
        .lines()
        .find_map(|line| line.strip_prefix("> go mate "))
        .and_then(|limits| limits.split_once(" nodes "))
        .ok_or("D181 session has no mate and node limits")?;
    let mate = mate.parse::<u8>()?;
    let limit = nodes.parse::<u64>()?;
    let expected = SESSION
        .lines()
        .find_map(|line| line.strip_prefix("< bestmove "))
        .ok_or("D181 session has no finished move")?;
    let position = Position::from_fen(fen)?;
    let mut memory = MoveOrderMemory::default();
    let mut table = TranspositionTable::default();
    let mut asks = 0;
    let mut search = |depth| {
        observer::observe_root(&position, || {
            minimax_variations_with_tablebase(
                &position,
                &[],
                depth,
                std::num::NonZeroU8::MIN,
                &mut memory,
                (&mut table, None),
                &mut observer::asking(with_node_budget(|| {
                    asks += 1;
                    asks > limit
                })),
            )
        })
    };
    let (first, _) = search(1);
    let (Some(first), _) = first? else {
        return Err("D181 depth 1 did not finish".into());
    };
    assert_eq!(first_move(&first).map(move_text).as_deref(), Some(expected));
    let (interrupted, record) = search(2);
    assert!(interrupted?.0.is_none(), "D181 depth 2 must be interrupted");
    assert_eq!(asks, limit + 1, "D181 refused at a different callback");
    assert_eq!(record.refusals, 1, "D181 did not refuse exactly once");
    let mating = record.attempts.iter().any(|attempt| {
        let (Reached::By(play), Some(Outcome::Score(score))) = (attempt.reached, attempt.outcome)
        else {
            return false;
        };
        attempt.ply == 1
            && score < 0
            && (0..=i32::from(mate) * 2).contains(&(100_000 + score))
            && record
                .plays
                .get(play)
                .is_some_and(|play| move_text(play.movement) == "h7c7")
    });
    assert!(mating, "D181 did not score h7c7 as mate before refusing");
    Ok(())
}

#[test]
fn replayed_plays_apply_the_horizon_rule_after_the_root() -> TestResult {
    let (earlier, reached) =
        super::draws::game_after("3q4/8/3p4/4p3/8/2Pk4/1K6/3QR3 b - - 0 1", "d3c4 e1e5")?;
    let line = replay_line(&earlier, &reached)?;
    let root = chess_position(earlier.first().ok_or("missing root")?);
    let error = check_path(&root, None, 1, 0, line.clone())
        .expect_err("admitted the score-correct cp -494 path");
    assert_eq!(
        error.to_string(),
        "play 0: ineligible e1e5 past the horizon"
    );
    assert!(!check_path(&root, None, 2, 0, line)?);

    // The two last-pawn paths of the independently staged D190 corpus
    // differ in check status two plies past the horizon.
    let fen = "7k/8/8/8/8/8/1p6/K1B5 w - - 0 1";
    for (path, allowed) in [
        ("a1a2 h8g7 a2b3 b2b1q c1b2 b1b2", true),
        ("a1a2 h8g8 a2b3 b2b1q c1b2 b1b2", false),
    ] {
        let (earlier, reached) = super::draws::game_after(fen, path)?;
        let root = chess_position(earlier.first().ok_or("missing root")?);
        let line = replay_line(&earlier, &reached)?;
        assert_eq!(
            check_path(&root, None, 3, 1, line.clone()).is_ok(),
            allowed,
            "{path}"
        );
        assert!(check_path(&root, None, 6, 1, line).is_ok(), "{path}");
    }
    Ok(())
}

fn replay_line(earlier: &[Position], last: &Position) -> TestResult<Vec<Move>> {
    earlier
        .iter()
        .zip(earlier.iter().skip(1).chain([last]))
        .map(|(from, to)| {
            from.legal_moves()
                .into_iter()
                .find(|&movement| crate::play_legal_move(from, movement).to_fen() == to.to_fen())
                .ok_or_else(|| "missing legal replay move".into())
        })
        .collect()
}

mod halfmove_clock;

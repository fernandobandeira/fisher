#![cfg(test)]
//! The receiving search, its path and the operations that precede or follow it.

use std::{cell::RefCell, collections::BTreeMap};

use rules::{Color, Move, Position};

use crate::tests::observer;
use crate::{
    DepthError, KillerMoves, MovePriority, ScoreOrigin, SearchProgress, SearchValue,
    TranspositionTable,
};

#[derive(Default)]
pub(crate) struct Trace {
    pub(crate) sites: Vec<Site>,
    pub(crate) admissions: Vec<Admission>,
    pub(crate) draws: Vec<Draw>,
    pub(crate) moves: Vec<OrderedMove>,
    pub(crate) returned: Vec<ReturnedMove>,
    pub(crate) credits: Vec<Credit>,
    pub(crate) adjustments: BTreeMap<usize, Adjustment>,
    pub(crate) errors: Vec<(Option<usize>, Position)>,
    pub(crate) table_at_failure: Option<observer::TableImage>,
    pub(crate) early_killers: Vec<(Move, Move)>,
    pub(crate) question_writes: Vec<Option<Move>>,
    question_killers: Option<*const KillerMoves>,
    question_move: Option<Move>,
    first_receivers: Vec<Option<usize>>,
    open: Vec<usize>,
    playing: Vec<usize>,
    pending_choices: Vec<Option<usize>>,
}

pub(crate) struct Site {
    pub(crate) admissions_before_entry: usize,
    pub(crate) parent: Option<usize>,
    pub(crate) attempt: Option<usize>,
    pub(crate) admission: Option<usize>,
    pub(crate) position: Position,
    pub(crate) ply: u8,
    pub(crate) bounds: (i32, i32),
    pub(crate) remaining: usize,
    pub(crate) below_null: bool,
    pub(crate) selective: bool,
    pub(crate) path: Vec<u64>,
    pub(crate) variation: Option<Vec<Move>>,
}

pub(crate) struct Admission {
    pub(crate) parent_play: Option<usize>,
    pub(crate) attempt: Option<usize>,
    pub(crate) choice: Option<usize>,
    pub(crate) site: Option<usize>,
    pub(crate) from: Position,
    pub(crate) movement: Move,
    pub(crate) ply: u8,
    pub(crate) charged: u64,
}

pub(crate) struct Draw {
    pub(crate) position: Position,
    pub(crate) ply: u8,
    pub(crate) charged: u64,
    pub(crate) path: Vec<u64>,
    pub(crate) restored: Option<Vec<u64>>,
}

pub(crate) struct OrderedMove {
    pub(crate) site: usize,
    pub(crate) movement: Move,
    pub(crate) place: usize,
    pub(crate) legal_place: usize,
    pub(crate) group: &'static str,
    pub(crate) charged: u64,
}

pub(crate) struct ReturnedMove {
    pub(crate) site: usize,
    pub(crate) movement: Move,
    pub(crate) score: i32,
    pub(crate) length: u8,
    pub(crate) origin: ScoreOrigin,
    pub(crate) variation: Vec<Move>,
    pub(crate) charged: u64,
    pub(crate) credit: Option<i32>,
}

pub(crate) struct Credit {
    pub(crate) site: usize,
    pub(crate) color: Color,
    pub(crate) movement: Move,
    pub(crate) value: i32,
    pub(crate) after_return: Option<usize>,
}

thread_local! {
    static TRACE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

fn record(action: impl FnOnce(&mut Trace)) {
    TRACE.with_borrow_mut(|active| {
        if let Some(trace) = active {
            action(trace);
        }
    });
}

pub(crate) fn observe<T>(run: impl FnOnce() -> T) -> (T, Trace) {
    struct Recording;
    impl Drop for Recording {
        fn drop(&mut self) {
            TRACE.with_borrow_mut(|active| {
                active.take();
            });
        }
    }
    TRACE.with_borrow_mut(|active| {
        assert!(active.replace(Trace::default()).is_none());
    });
    let _recording = Recording;
    let result = run();
    let trace = TRACE.with_borrow_mut(|active| active.take().unwrap());
    assert!(trace.open.is_empty(), "an entered search did not unwind");
    assert!(trace.playing.is_empty(), "an admitted play did not unwind");
    (result, trace)
}

pub(crate) struct Receiving(Option<usize>);

impl Drop for Receiving {
    fn drop(&mut self) {
        if let Some(site) = self.0 {
            record(|trace| assert_eq!(trace.open.pop(), Some(site)));
        }
    }
}

pub(crate) fn enter(
    position: &Position,
    ply: u8,
    bounds: (i32, i32),
    remaining: usize,
    progress: &SearchProgress<'_>,
) -> Receiving {
    let mut entered = None;
    record(|trace| {
        let index = trace.sites.len();
        if index == 0 {
            trace.question_killers = progress
                .killers
                .get(usize::from(ply))
                .map(std::ptr::from_ref);
        }
        let attempt = observer::last_attempt();
        if let Some(attempt) = attempt {
            if trace.first_receivers.len() <= attempt {
                trace.first_receivers.resize(attempt + 1, None);
            }
            // Null receivers may share the enclosing legal reply's attempt.
            trace
                .first_receivers
                .get_mut(attempt)
                .unwrap()
                .get_or_insert(index);
        }
        trace.sites.push(Site {
            admissions_before_entry: trace.admissions.len(),
            parent: trace.open.last().copied(),
            attempt,
            admission: trace.playing.last().copied(),
            position: *position,
            ply,
            bounds,
            remaining,
            below_null: progress.below_null_move,
            selective: progress.selective_search,
            path: progress.earlier.hashes(),
            variation: None,
        });
        trace.pending_choices.push(None);
        trace.open.push(index);
        entered = Some(index);
    });
    Receiving(entered)
}

pub(crate) fn variation(
    attempt: Option<usize>,
    returned: &Result<SearchValue, DepthError>,
    variation: &[Move],
) {
    record(|trace| {
        if returned.is_ok()
            && let Some(attempt) = attempt
            && let Some(Some(index)) = trace.first_receivers.get(attempt)
        {
            trace.sites.get_mut(*index).unwrap().variation = Some(variation.to_vec());
        }
    });
}

pub(crate) struct Playing(Option<usize>);

impl Drop for Playing {
    fn drop(&mut self) {
        if let Some(admission) = self.0 {
            record(|trace| assert_eq!(trace.playing.pop(), Some(admission)));
        }
    }
}

pub(crate) fn admission(position: &Position, movement: Move, ply: u8, charged: u64) -> Playing {
    let mut entered = None;
    record(|trace| {
        let index = trace.admissions.len();
        let parent_play = trace.playing.last().copied();
        let choice = trace.open.last().copied().and_then(|site| {
            if trace.sites.get(site).unwrap().admission == parent_play {
                trace.pending_choices.get_mut(site).unwrap().take()
            } else {
                None
            }
        });
        trace.playing.push(index);
        entered = Some(index);
        trace.admissions.push(Admission {
            parent_play,
            attempt: observer::last_attempt(),
            choice,
            site: trace.open.last().copied(),
            from: *position,
            movement,
            ply,
            charged,
        });
    });
    Playing(entered)
}

pub(crate) fn draw(position: &Position, ply: u8, progress: &SearchProgress<'_>) -> Option<usize> {
    let mut index = None;
    record(|trace| {
        index = Some(trace.draws.len());
        trace.draws.push(Draw {
            position: *position,
            ply,
            charged: progress.nodes,
            path: progress.earlier.hashes(),
            restored: None,
        });
    });
    index
}

pub(crate) fn restored(draw: Option<usize>, progress: &SearchProgress<'_>) {
    if let Some(index) = draw {
        record(|trace| {
            trace.draws.get_mut(index).unwrap().restored = Some(progress.earlier.hashes())
        });
    }
}

pub(crate) fn chosen(
    (place, legal_place): (usize, usize),
    movement: Move,
    priority: MovePriority,
    charged: u64,
) {
    record(|trace| {
        let Some(&site) = trace.open.last() else {
            return;
        };
        if site == 0 {
            trace.question_move = Some(movement);
        }
        *trace.pending_choices.get_mut(site).unwrap() = Some(trace.moves.len());
        trace.moves.push(OrderedMove {
            site,
            movement,
            place,
            legal_place,
            group: match priority {
                MovePriority::LosingCapture { .. } => "losing-capture",
                MovePriority::Quiet => "quiet",
                MovePriority::History(_) => "history",
                MovePriority::OlderKiller => "older-killer",
                MovePriority::LatestKiller => "killer",
                MovePriority::QueenPromotion => "queening",
                MovePriority::EqualCapture { .. } => "equal-capture",
                MovePriority::Capture { .. } => "winning-capture",
                MovePriority::Remembered => "previous",
                MovePriority::Table => "table",
            },
            charged,
        });
    });
}

pub(crate) fn returned(
    movement: Move,
    value: SearchValue,
    progress: &SearchProgress<'_>,
    variation: &[Move],
) {
    record(|trace| {
        let Some(&site) = trace.open.last() else {
            return;
        };
        if site == 0 {
            assert_eq!(trace.question_move.take(), Some(movement));
        }
        trace.returned.push(ReturnedMove {
            site,
            movement,
            score: value.score,
            length: value.plies_before_reset,
            origin: progress.score_origin,
            variation: variation.to_vec(),
            charged: progress.nodes,
            credit: None,
        });
    });
}

pub(crate) fn credit(color: Color, movement: Move, history: &crate::History) {
    record(|trace| {
        let Some(&site) = trace.open.last() else {
            return;
        };
        let value = history
            .destinations(color, movement.from())
            .iter()
            .find_map(|&(to, value)| (to == movement.to()).then_some(value))
            .expect("history did not retain the credited move");
        let mut after_return = None;
        let returned = trace.returned.len();
        if let Some(last) = trace.returned.last_mut()
            && last.site == site
            && last.movement == movement
        {
            last.credit = Some(value);
            after_return = Some(returned - 1);
        }
        trace.credits.push(Credit {
            site,
            color,
            movement,
            value,
            after_return,
        });
    });
}

pub(crate) fn table_error(position: &Position) {
    record(|trace| trace.errors.push((trace.open.last().copied(), *position)));
}

pub(crate) struct ObservedProbe<'tables, 'memory>(
    pub(crate) crate::syzygy::Probing<'tables>,
    pub(crate) &'memory TranspositionTable,
);

impl ObservedProbe<'_, '_> {
    pub(crate) fn probe(
        self,
        position: &Position,
        depth: (u8, u8),
    ) -> std::io::Result<Option<crate::syzygy::Probe>> {
        self.0.probe(position, depth).inspect_err(|_| {
            table_error(position);
            failing_table(self.1);
        })
    }
}

pub(crate) fn failing_table(table: &TranspositionTable) {
    record(|trace| {
        assert!(
            trace
                .table_at_failure
                .replace(table.observed_image())
                .is_none()
        )
    });
}

pub(crate) fn killer_write(killers: &KillerMoves, movement: Move) {
    record(|trace| {
        if trace.question_killers == Some(std::ptr::from_ref(killers))
            && let Some(pending) = trace.question_move
        {
            trace.early_killers.push((pending, movement));
        }
    });
}

pub(crate) fn table_write(hash: u64, ply: u8) {
    record(|trace| {
        if trace
            .sites
            .first()
            .is_some_and(|site| (site.position.position_hash(), site.ply) == (hash, ply))
        {
            trace.question_writes.push(trace.question_move);
        }
    });
}

pub(crate) struct Adjustment {
    pub(crate) position: Position,
    pub(crate) before: u8,
    pub(crate) after: u8,
}

pub(crate) fn adjusted(position: &Position, before: u8, after: u8) {
    record(|trace| {
        let play = trace
            .playing
            .last()
            .copied()
            .expect("length adjustment outside an admitted move");
        let prior = trace.adjustments.insert(
            play,
            Adjustment {
                position: *position,
                before,
                after,
            },
        );
        assert!(prior.is_none(), "the same play adjusted the length twice");
    });
}

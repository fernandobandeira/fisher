#![cfg(test)]
//! The reported repetition differences, with the two D117 controls.

use std::{cmp::Reverse, collections::BTreeMap, num::NonZeroU8};

use rules::{Move, Position};

use crate::{
    MoveOrderMemory, TranspositionTable, minimax_variations_with_tablebase,
    tests::{
        comparison::score_value,
        observer::{
            Reached, Record, TableAccess, TableBound, TableOffer, Withhold,
            observe_with_score_control,
        },
        plain_minimax::{Horizon, Rules, past_the_horizon_answer},
    },
};

use super::{TestResult, legal_move};

type Standing = Vec<(Move, i32)>;

struct Case {
    name: &'static str,
    fen: &'static str,
    depth: u8,
    requested: u8,
    // Receiving variations from a58296d1 (fisher-2a6.2), e5acb069,
    // ceb59539 and ee2d9975 (fisher-6om1).
    paths: &'static [(&'static str, i32)],
}

const ROOTS: &[Case] = &[
    Case {
        name: "review case 1",
        fen: "7K/8/4k3/8/8/8/4P3/8 w - - 0 1",
        depth: 6,
        requested: 2,
        paths: &[("h8g8 e6f6 g8f8 f6e6", 95)],
    },
    Case {
        name: "review case 2",
        fen: "8/8/1K6/7p/7P/k7/8/8 w - - 0 1",
        depth: 6,
        requested: 2,
        paths: &[("b6a5 a3b3 a5b5 b3c3", 0), ("b6a5 a3b3 a5b5 b3c3 b5c5", 0)],
    },
    Case {
        name: "B",
        fen: "8/8/7k/8/3K4/2n5/6P1/8 w - - 0 1",
        depth: 5,
        requested: 3,
        paths: &[("g2g3 c3b5 d4c5 b5c3", -165)],
    },
    Case {
        name: "C",
        fen: "8/8/8/3n4/2K1k3/6P1/8/8 w - - 0 1",
        depth: 5,
        requested: 3,
        paths: &[("c4c5 d5e3 g3g4 e3d5", 0), ("c4c5 e4e5 g3g4 e5e4", 0)],
    },
    Case {
        name: "D",
        fen: "8/8/8/8/8/5k2/2P5/7K w - - 0 1",
        depth: 5,
        requested: 2,
        paths: &[("h1g1 f3g3 g1h1 g3f3", 33)],
    },
    Case {
        name: "E",
        fen: "2k5/4K3/8/8/1P6/8/8/8 w - - 0 1",
        depth: 6,
        requested: 2,
        paths: &[
            ("e7f8 c8c7 f8g7 c7c6", 123),
            ("e7f8 c8c7 f8g7 c7c6 g7f6", 0),
            ("e7f8 c8b7 f8g7", -123),
        ],
    },
    Case {
        name: "G",
        fen: "8/8/8/2k5/8/2K5/2P5/8 w - - 0 1",
        depth: 5,
        requested: 1,
        paths: &[("c3b3 c5b5 b3c3 b5c5", 94)],
    },
    Case {
        name: "R1",
        fen: "8/8/8/6K1/8/4R3/2k3r1/8 w - - 0 1",
        depth: 5,
        requested: 1,
        paths: &[("g5f5 g2f2 f5g6", -6), ("g5f5 g2f2 f5g6 f2g2", 6)],
    },
    Case {
        name: "R2",
        fen: "8/r5K1/8/8/4R3/k7/8/8 w - - 0 1",
        depth: 5,
        requested: 1,
        paths: &[("g7f6 a7a6 f6f7", -41), ("g7f6 a7a6 f6f7 a6a7", 41)],
    },
    Case {
        name: "R3",
        fen: "8/6K1/8/8/2k3r1/8/7R/8 w - - 0 1",
        depth: 5,
        requested: 1,
        paths: &[("g7f7 g4f4 f7g6", 0), ("g7f7 g4f4 f7g6 f4g4", 0)],
    },
];

fn legal_path(root: Position, text: &str) -> TestResult<Vec<Move>> {
    let mut at = root;
    let mut path = Vec::new();
    for word in text.split_whitespace() {
        let movement = legal_move(&at, word)?;
        path.push(movement);
        at = at.play(movement).ok_or("illegal replay move")?;
    }
    Ok(path)
}

fn game(root: Position, path: &[Move]) -> TestResult<Vec<Position>> {
    let mut at = root;
    let mut positions = vec![root];
    for &movement in path {
        at = at.play(movement).ok_or("observer path is illegal")?;
        positions.push(at);
    }
    Ok(positions)
}

fn reference(rule: Rules, positions: &[Position], depth: u8) -> TestResult<i32> {
    let (at, earlier) = positions.split_last().ok_or("missing position in path")?;
    Ok(score_value(
        past_the_horizon_answer(rule, Horizon::LookPastWithCutoffsInside, earlier, at, depth)
            .minimax
            .score,
    ))
}

fn standing(root: &Position, depth: u8, count: u8, previous: Option<Move>) -> Standing {
    let exact = past_the_horizon_answer(
        Rules::SecondOccurrenceAfter(0),
        Horizon::LookPastWithCutoffsInside,
        &[],
        root,
        depth,
    )
    .minimax;
    let mut moves = exact.root_moves;
    moves.sort_by_key(|&(movement, score)| {
        (
            Reverse(score_value(score)),
            score != exact.score || Some(movement) != previous,
        )
    });
    moves
        .into_iter()
        .take(usize::from(count))
        .map(|(movement, score)| (movement, score_value(score)))
        .collect()
}

fn played_path(record: &Record, attempt: Option<usize>) -> TestResult<Vec<Move>> {
    let index = attempt.ok_or("table action outside an attempt")?;
    let attempt = record.attempts.get(index).ok_or("unknown attempt")?;
    match attempt.reached {
        Reached::Root => Ok(Vec::new()),
        Reached::By(play) => record.variation(play).ok_or("unknown path".into()),
        Reached::Elsewhere => Err("table action outside the recorded paths".into()),
    }
}

#[derive(Clone)]
struct Stored {
    game: Vec<Position>,
    bound: (i32, TableBound),
    remaining: u8,
}

fn proves_repetition(stored: &Stored, destination: &[Position], remaining: u8) -> TestResult<bool> {
    let (original, bound) = stored.bound;
    let fits = |value| match bound {
        TableBound::Exact => value == original,
        TableBound::Lower => value >= original,
        TableBound::Upper => value <= original,
    };
    assert_eq!(stored.remaining, remaining);
    assert_eq!(
        stored.game.last().map(Position::position_hash),
        destination.last().map(Position::position_hash),
        "store and read reached different positions"
    );
    let stored_value = reference(Rules::SecondOccurrenceAfter(0), &stored.game, remaining)?;
    let received_value = reference(Rules::SecondOccurrenceAfter(0), destination, remaining)?;
    let rules_without_second = reference(Rules::ByRule, &stored.game, remaining)?;
    let receive_without_second = reference(Rules::ByRule, destination, remaining)?;
    Ok(fits(stored_value)
        && !fits(received_value)
        && rules_without_second == receive_without_second)
}

struct Search {
    table: TranspositionTable,
    stores: BTreeMap<u64, Stored>,
}

impl Search {
    fn new(table: TranspositionTable) -> Self {
        Self {
            table,
            stores: BTreeMap::new(),
        }
    }

    fn go(
        &mut self,
        case: &Case,
        setting: u8,
        target: u8,
        mode: impl Fn(u8) -> Withhold,
    ) -> TestResult<(Standing, usize)> {
        let root = Position::from_fen(case.fen)?;
        let count = NonZeroU8::new(setting).ok_or("MultiPV 0")?;
        let mut order = MoveOrderMemory::default();
        self.table.next_go();
        let mut last = Vec::new();
        let mut proved = 0;
        for depth in 1..=case.depth {
            let withhold = mode(depth);
            let named = matches!(withhold, Withhold::OnVariations(_));
            let (result, record) = observe_with_score_control(&root, withhold, || {
                minimax_variations_with_tablebase(
                    &root,
                    &[],
                    depth,
                    count,
                    &mut order,
                    (&mut self.table, None),
                    &mut || false,
                )
            });
            let (finished, _) = result?;
            let standing = finished
                .ok_or("repetition control was interrupted")?
                .variations
                .into_iter()
                .map(|(score, moves)| {
                    let first = moves.first().copied().ok_or("empty principal variation")?;
                    game(root, &moves)?;
                    Ok((first, score_value(score)))
                })
                .collect::<TestResult<_>>()?;
            if depth == target {
                last = standing;
            }
            proved += self.reads_and_writes(root, &record, named)?;
        }
        Ok((last, proved))
    }

    fn reads_and_writes(
        &mut self,
        root: Position,
        record: &Record,
        named: bool,
    ) -> TestResult<usize> {
        let mut proved = 0;
        for (number, event) in record.table.iter().enumerate() {
            match &event.access {
                TableAccess::Write {
                    offer: TableOffer::Search { .. },
                    slots,
                    ..
                } => {
                    if let Some(slot) = slots
                        .iter()
                        .flatten()
                        .find(|slot| slot.hash == event.site.hash)
                        && let Some(bound) = slot.entry.score
                    {
                        let path = played_path(record, event.attempt)?;
                        self.stores.insert(
                            event.site.hash,
                            Stored {
                                game: game(root, &path)?,
                                bound,
                                remaining: slot.entry.depth,
                            },
                        );
                    }
                }
                TableAccess::Read { cutoff: None, .. }
                    if named && record.withheld.iter().any(|&(at, _)| at == number) =>
                {
                    let source = self
                        .stores
                        .get(&event.site.hash)
                        .ok_or("withheld return has no observed store")?;
                    let path = played_path(record, event.attempt)?;
                    assert!(
                        record.withheld.contains(&(number, source.bound.0)),
                        "the actual answer did not match its stored value"
                    );
                    assert!(
                        proves_repetition(source, &game(root, &path)?, event.site.depth)?,
                        "withheld an unproved return from {}",
                        root.to_fen()
                    );
                    proved += 1;
                }
                TableAccess::Read { .. } | TableAccess::Write { .. } => {}
            }
        }
        Ok(proved)
    }
}

#[test]
fn a_reported_repetition_difference_needs_its_own_remembered_score() -> TestResult {
    for case in ROOTS {
        check(case, case.requested)?;
        if case.requested == 1 {
            check(case, 2)?;
            check(case, 3)?;
        }
    }
    Ok(())
}

fn check(case: &Case, setting: u8) -> TestResult {
    let root = Position::from_fen(case.fen)?;
    let mut previous = None;
    let mut wanted = Vec::new();
    for depth in 1..=case.depth {
        wanted = standing(&root, depth, setting, previous);
        previous = wanted.first().map(|&(movement, _)| movement);
    }
    let empty = Search::new(TranspositionTable::with_entries(0))
        .go(case, setting, case.depth, |_| Withhold::None)?
        .0;
    assert_eq!(empty, wanted, "{}: no entries", case.name);
    let without_scores = Search::new(TranspositionTable::default())
        .go(case, setting, case.depth, |_| Withhold::EveryScore)?
        .0;
    assert_eq!(
        without_scores, wanted,
        "{}: remembered moves only",
        case.name
    );

    let retained = Search::new(TranspositionTable::default())
        .go(case, setting, case.depth, |_| Withhold::None)?
        .0;
    if retained != wanted {
        let paths = case
            .paths
            .iter()
            .map(|&(text, score)| Ok((legal_path(root, text)?, score)))
            .collect::<TestResult<Vec<_>>>()?;
        let (recovered, proved) =
            Search::new(TranspositionTable::default()).go(case, setting, case.depth, |depth| {
                if depth == case.depth {
                    Withhold::OnVariations(paths.clone())
                } else {
                    Withhold::None
                }
            })?;
        assert_eq!(
            recovered, wanted,
            "{}: difference after withholding the named returns",
            case.name
        );
        assert!(
            proved > 0,
            "{}: no true store was untrue on return only with D121",
            case.name
        );
    }
    Ok(())
}

// The same process and prefix for H and I as a26cdca7 on fisher-6om1.
// Only their named reads may be withheld, and only on the listed go.
const PREFIX: &[(u8, u8, &str)] = &[
    (6, 2, "7K/8/4k3/8/8/8/4P3/8 w - - 0 1"),
    (6, 2, "8/8/1K6/7p/7P/k7/8/8 w - - 0 1"),
    (5, 3, "8/8/7k/8/3K4/2n5/6P1/8 w - - 0 1"),
    (5, 3, "8/8/8/3n4/2K1k3/6P1/8/8 w - - 0 1"),
    (6, 2, "8/8/8/8/8/5k2/2P5/7K w - - 0 1"),
    (6, 2, "2k5/4K3/8/8/1P6/8/8/8 w - - 0 1"),
    (6, 3, "8/8/8/4k3/8/8/3PK3/8 w - - 0 1"),
    (6, 3, "8/8/8/4k3/8/8/3PK3/8 b - - 0 1"),
    (6, 3, "8/5k2/8/8/2K5/8/1P6/8 w - - 0 1"),
    (6, 3, "8/8/3k4/8/3P4/3K4/8/8 w - - 0 1"),
];

fn kept_go(
    number: usize,
    target: u8,
    table: TranspositionTable,
    mode: impl Fn(usize, u8) -> Withhold,
) -> TestResult<(Standing, usize)> {
    let mut search = Search::new(table);
    let mut found = None;
    for (index, &(depth, setting, fen)) in PREFIX.iter().enumerate().take(number + 1) {
        let case = Case {
            name: "kept go",
            fen,
            depth,
            requested: setting,
            paths: &[],
        };
        search.go(&case, 1, depth, |depth| mode(2 * index + 1, depth))?;
        let result = search.go(&case, setting, target, |depth| mode(2 * index + 2, depth))?;
        found = Some(result);
    }
    found.ok_or_else(|| "prefix had no search".into())
}

#[test]
fn a_repetition_across_two_gos_needs_its_own_remembered_score() -> TestResult {
    for (number, target, path, value) in [(7, 5, "e5f5 e2f3", -86), (9, 4, "d3e2 d6e6 e2e3", 0)] {
        let &(_, setting, fen) = PREFIX
            .get(number)
            .ok_or("missing retained repetition position")?;
        let root = Position::from_fen(fen)?;
        let (expected, _) = kept_go(
            number,
            target,
            TranspositionTable::with_entries(0),
            |_, _| Withhold::None,
        )?;
        let mut first = None;
        let mut reference = Vec::new();
        for depth in 1..=target {
            reference = standing(&root, depth, setting, first);
            first = reference.first().map(|&(movement, _)| movement);
        }
        assert_eq!(expected, reference, "go {}: no entries", (number + 1) * 2);
        let (actual, _) = kept_go(number, target, TranspositionTable::default(), |_, _| {
            Withhold::None
        })?;
        let (moves_only, _) = kept_go(number, target, TranspositionTable::default(), |_, _| {
            Withhold::EveryScore
        })?;
        assert_eq!(moves_only, expected, "go {}: moves only", (number + 1) * 2);
        if actual != expected {
            let path = legal_path(root, path)?;
            let (withheld, proved) = kept_go(
                number,
                target,
                TranspositionTable::default(),
                |go, depth| {
                    if go == 2 * (number + 1) && depth == target {
                        Withhold::OnVariations(vec![(path.clone(), value)])
                    } else {
                        Withhold::None
                    }
                },
            )?;
            assert_eq!(
                withheld,
                expected,
                "go {}: the named return was withheld",
                (number + 1) * 2
            );
            assert!(
                proved > 0,
                "go {}: no D121 proof for the withheld return",
                (number + 1) * 2
            );
        }
    }
    Ok(())
}

#![cfg(test)]
use std::{collections::BTreeMap, error::Error, str::FromStr};

use rules::{Position, Square};
use tablebase::Tablebase;

use crate::{
    DepthError, SearchProgress, SearchValue, TablebaseProbing, TranspositionTable,
    history::History,
    move_order::{KillerMoves, MoveKey, MoveOrder, MovePriority, ordered_moves},
    search_position, search_reached,
    syzygy::{Probe, Probing},
    tests::{
        comparison::move_text,
        observer::{self, TableAccess, TableSite, TableSlot},
        table_rules::COMMITTED,
    },
    transposition_table::Bound,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
struct Case(BTreeMap<&'static str, &'static str>);

impl Case {
    fn field(&self, name: &str) -> &'static str {
        self.0
            .get(name)
            .copied()
            .unwrap_or_else(|| unreachable!("missing staged field {name}"))
    }
}
type ReadAnswer = (Option<MoveKey>, Option<SearchValue>);

macro_rules! evidence {
    ($file:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/fisher-wrmg/",
            $file
        ))
    };
}

const EARLIER: &str = evidence!("histories.tsv");
const READS: &str = evidence!("reads.tsv");
const SEQUENCES: &str = evidence!("sequences.tsv");

fn cases(data: &'static str) -> impl Iterator<Item = Case> {
    let mut lines = data.lines().filter(|line| !line.starts_with('#'));
    let fields: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
    lines.map(move |line| {
        let values: Vec<_> = line.split('\t').collect();
        assert_eq!(values.len(), fields.len(), "{line}");
        Case(fields.iter().copied().zip(values).collect())
    })
}

fn number<T: FromStr>(case: &Case, field: &str) -> TestResult<T> {
    case.field(field)
        .parse()
        .map_err(|_| format!("invalid {field}: {}", case.field(field)).into())
}

fn bounds(case: &Case, alpha: &str, beta: &str) -> TestResult<(i32, i32)> {
    Ok((number(case, alpha)?, number(case, beta)?))
}

struct Replay {
    earlier: Vec<Position>,
    root: Position,
    path: Vec<Position>,
    ply: u8,
}

impl Replay {
    fn current(&self) -> &Position {
        self.path.last().unwrap_or(&self.root)
    }

    fn at(
        &self,
        table: &mut TranspositionTable,
        selective: bool,
        probing: Option<Probing<'_>>,
        visit: impl FnOnce(&Position, &mut SearchProgress<'_>) -> Result<SearchValue, DepthError>,
    ) -> Result<SearchValue, DepthError> {
        let mut killers = [];
        let mut quiet = History::default();
        let mut progress =
            SearchProgress::new(&self.earlier, &self.root, &mut killers, &mut quiet, table);
        progress.selective_search = selective;
        progress.tablebase = probing;
        visit_path(&self.path, 1, &mut progress, visit)
    }
}

fn visit_path(
    path: &[Position],
    ply: u8,
    progress: &mut SearchProgress<'_>,
    visit: impl FnOnce(&Position, &mut SearchProgress<'_>) -> Result<SearchValue, DepthError>,
) -> Result<SearchValue, DepthError> {
    let [position, rest @ ..] = path else {
        unreachable!("every staged path has a move");
    };
    search_reached(position, ply, progress, |position, progress| {
        if rest.is_empty() {
            visit(position, progress)
        } else {
            visit_path(rest, ply + 1, progress, visit)
        }
    })
}

fn replays() -> TestResult<BTreeMap<&'static str, Replay>> {
    cases(EARLIER)
        .map(|case| {
            let id = case.field("name");
            Ok((id, replay(&case)?))
        })
        .collect()
}

fn replay(case: &Case) -> TestResult<Replay> {
    let id = case.field("name");
    let game = case
        .field("game")
        .split_whitespace()
        .filter(|word| *word != "-");
    let root_index = game.clone().count();
    let mut position = Position::from_fen(case.field("fen"))?;
    let mut earlier = vec![position];
    for word in game.chain(case.field("path").split_whitespace()) {
        let movement = position
            .legal_moves()
            .into_iter()
            .find(|&movement| move_text(movement) == word)
            .ok_or_else(|| format!("{id}: illegal staged move {word}"))?;
        position = position.play(movement).ok_or("generated move rejected")?;
        earlier.push(position);
    }
    let ply = number(case, "ply")?;
    assert_eq!(earlier.len(), root_index + usize::from(ply) + 1, "{id}");
    check_earlier_positions(case, &earlier, &position)?;
    let path = earlier.split_off(root_index + 1);
    let root = earlier.pop().ok_or("missing replay root")?;
    Ok(Replay {
        earlier,
        root,
        path,
        ply,
    })
}

fn check_earlier_positions(case: &Case, positions: &[Position], current: &Position) -> TestResult {
    let id = case.field("name");
    let actual = current.to_fen();
    let expected = case.field("current");
    let without_ep = |fen: &str| {
        fen.split_whitespace()
            .enumerate()
            .filter_map(|(index, field)| (index != 3).then_some(field.to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(without_ep(&actual), without_ep(expected), "{id}");
    assert_eq!(
        current.en_passant_square(),
        expected.split_whitespace().nth(3).and_then(Square::parse),
        "{id}"
    );
    let clock = number(case, "clock")?;
    assert_eq!(current.halfmove_clock(), clock, "{id}");

    let first = (positions.len() - 1).saturating_sub(number(case, "clock")?);
    assert_eq!(first, number(case, "since_reset")?, "{id}");
    let repeated = repeated_indices(positions, first);
    assert_eq!(repeated, case.field("repeats").trim_matches('-'), "{id}");
    assert_eq!(
        !repeated.is_empty(),
        case.field("repeated") == "yes",
        "{id}"
    );
    Ok(())
}

fn repeated_indices(positions: &[Position], first: usize) -> String {
    // Put groups in order of first occurrence, as the staged indices are.
    let mut groups: Vec<(u64, Vec<usize>)> = Vec::new();
    for (index, position) in positions.iter().enumerate().skip(first) {
        let hash = position.position_hash();
        if let Some((_, indices)) = groups.iter_mut().find(|(seen, _)| *seen == hash) {
            indices.push(index);
        } else {
            groups.push((hash, vec![index]));
        }
    }
    groups
        .into_iter()
        .filter(|(_, indices)| indices.len() > 1)
        .map(|(_, indices)| {
            indices
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join("=")
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn bound(text: &str) -> TestResult<Bound> {
    match text {
        "lower" => Ok(Bound::Lower),
        "upper" => Ok(Bound::Upper),
        "exact" => Ok(Bound::Exact),
        _ => Err(format!("invalid bound {text}").into()),
    }
}

fn hint(position: &Position, word: &str) -> TestResult<Option<MoveKey>> {
    if word == "-" {
        return Ok(None);
    }
    if let Some(movement) = position
        .legal_moves()
        .into_iter()
        .find(|&m| move_text(m) == word)
    {
        return Ok(Some(MoveKey::from(&movement)));
    }
    // The arithmetic cases also store a1b1 in positions where it is illegal.
    // Obtain its key from a position where it can be played.
    if word != "a1b1" {
        return Err(format!("cannot make the staged move key {word}").into());
    }
    let board = Position::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 0 1")?;
    board
        .legal_move(
            Square::parse("a1").ok_or("invalid a1")?,
            Square::parse("b1").ok_or("invalid b1")?,
            None,
        )
        .map(|movement| Some(MoveKey::from(&movement)))
        .ok_or_else(|| "could not construct a1b1".into())
}

fn slot(table: &TranspositionTable, expected: TableSlot) -> TestResult<TableSlot> {
    let image = table.observed_image();
    let mut slots = image.entries.into_values();
    let found = slots.next().ok_or("write left no physical slot")?;
    assert!(slots.next().is_none(), "unexpected extra table entry");
    assert_eq!(found, expected, "physical slot");
    Ok(found)
}

fn stored(case: &Case, position: &Position, binding: &str) -> TestResult<TableSlot> {
    let probe = case.0.get("kind") == Some(&"probe");
    Ok(TableSlot {
        hash: position.position_hash(),
        generation: 0,
        from_probe: probe,
        entry: observer::RootEntry {
            depth: number(case, "stored_depth")?,
            movement: hint(position, case.field("stored_move"))?,
            score: Some((
                number(case, "stored_score")?,
                bound(case.field(binding))?.into(),
            )),
        },
        clock_and_plies: if probe {
            None
        } else {
            Some((number(case, "stored_clock")?, number(case, "stored_plies")?))
        },
        probes_below_root: (!probe).then(|| case.0.get("stored_probing") == Some(&"on")),
    })
}

fn read(
    replay: &Replay,
    table: &mut TranspositionTable,
    expected_slot: TableSlot,
    query: &Query<'_>,
    failures: &mut Vec<String>,
) -> TestResult {
    let current = replay.current();
    let before = slot(table, expected_slot)?;
    let mut actual: Option<ReadAnswer> = None;
    let (result, trace) = observer::observe_root(&replay.root, || {
        replay.at(
            table,
            query.selective,
            query.probing,
            |position, progress| {
                actual = Some(progress.table_move_and_cutoff(
                    position,
                    (replay.ply, query.depth),
                    query.window,
                ));
                Ok(SearchValue::at_position(0))
            },
        )
    });
    result.map_err(|_| "the receiving path did not finish")?;
    let (movement, value) = actual.ok_or("the receiving position never read the table")?;
    let [event] = trace.table.as_slice() else {
        return Err(format!(
            "expected one observed table access, saw {}",
            trace.table.len()
        )
        .into());
    };
    assert_eq!(
        event.site,
        TableSite {
            hash: before.hash,
            ply: replay.ply,
            depth: query.depth
        }
    );
    let TableAccess::Read {
        clock,
        bounds,
        matched,
        movement: offered,
        cutoff,
    } = event.access
    else {
        return Err("the table observer did not record a read".into());
    };
    assert_eq!(
        (clock, bounds, matched),
        (current.halfmove_clock(), query.window, Some(before))
    );
    let actual_score = value.map(|value| value.score);
    // The table observer may see a candidate before SearchProgress decides
    // whether to use it. A returned score must have come from this read.
    assert!(
        actual_score.is_none() || actual_score == cutoff,
        "unobserved score"
    );
    let expected_move = hint(current, query.movement)?;
    if movement != expected_move || offered != expected_move {
        failures.push(format!(
            "{}: expected remembered move {}",
            query.name, query.movement
        ));
    }
    let expected_score = if query.score == "-" {
        None
    } else {
        Some(query.score.parse::<i32>()?)
    };
    if actual_score != expected_score {
        failures.push(format!(
            "{}: cutoff {actual_score:?}, expected {expected_score:?}",
            query.name
        ));
    }
    if let Some(value) = value {
        assert_eq!(
            usize::from(value.plies_before_reset),
            expected_slot.clock_and_plies.map_or(0, |(_, plies)| plies),
            "{}: returned plies before reset",
            query.name
        );
    }
    check_ordering(current, movement, expected_move, query, failures);
    slot(table, expected_slot)?;
    if query.probing.is_none()
        && query.depth == 1
        && query.score == "-"
        && actual_score.is_none()
        && current
            .legal_moves()
            .iter()
            .any(|movement| Some(MoveKey::from(movement)) == expected_move)
    {
        check_first_reply(replay, table, expected_move, query, failures);
    }
    Ok(())
}

fn check_ordering(
    current: &Position,
    movement: Option<MoveKey>,
    expected_move: Option<MoveKey>,
    query: &Query<'_>,
    failures: &mut Vec<String>,
) {
    let legal = current.legal_moves();
    if legal
        .iter()
        .any(|movement| Some(MoveKey::from(movement)) == expected_move)
    {
        let mut ordered = ordered_moves(
            current,
            &legal,
            &[],
            KillerMoves::default(),
            movement,
            MoveOrder::Inside(&History::default()),
        );
        if !ordered.next().is_some_and(|(_, first, priority, _)| {
            Some(MoveKey::from(&first)) == expected_move && priority == MovePriority::Table
        }) {
            failures.push(format!(
                "{}: legal remembered move lost its priority",
                query.name
            ));
        }
    }
}

fn check_first_reply(
    replay: &Replay,
    table: &TranspositionTable,
    expected_move: Option<MoveKey>,
    query: &Query<'_>,
    failures: &mut Vec<String>,
) {
    // The sequence's actual table is untouched. Search one reply from a copy
    // to observe the move the search tries after refusing its score.
    let mut copy = table.clone();
    let (result, trace) = observer::observe_root(replay.current(), || {
        replay.at(&mut copy, query.selective, None, |position, progress| {
            let mut allowed = [Ok(())].into_iter();
            search_position(
                position,
                replay.ply,
                query.window,
                progress,
                &mut [Vec::new()],
                &[],
                &mut || allowed.next().unwrap_or(Err(DepthError::Interrupted)),
            )
        })
    });
    if !matches!(result, Ok(_) | Err(DepthError::Interrupted))
        || trace
            .plays
            .first()
            .map(|play| MoveKey::from(&play.movement))
            != expected_move
    {
        failures.push(format!(
            "{}: the search did not try the remembered move first",
            query.name
        ));
    }
}

struct Query<'a> {
    name: &'a str,
    selective: bool,
    probing: Option<Probing<'a>>,
    depth: u8,
    window: (i32, i32),
    score: &'a str,
    movement: &'a str,
}

fn probing(tables: &Tablebase, active: bool, limit: usize) -> Option<Probing<'_>> {
    active.then(|| {
        Probing::new(
            tables,
            TablebaseProbing {
                syzygy_probe_limit: limit,
                ..TablebaseProbing::default()
            },
        )
    })
}

fn direct(
    case: &Case,
    current: &Position,
    table: &mut TranspositionTable,
    expected: TableSlot,
) -> TestResult {
    let depth = (number(case, "write_ply")?, number(case, "write_depth")?);
    let score = number(case, "write_value")?;
    match case.field("writer") {
        "remember_value" => table.remember_value(
            current.position_hash(),
            expected.entry.movement,
            depth,
            number(case, "stored_clock")?,
            (
                SearchValue {
                    score,
                    plies_before_reset: number(case, "stored_plies")?,
                },
                bounds(case, "write_alpha", "write_beta")?,
            ),
            case.field("stored_probing") == "on",
        ),
        "remember_probe" => table.remember_probe(
            current.position_hash(),
            depth,
            Probe {
                value: score,
                bound: bound(case.field("bound"))?,
            },
        ),
        writer => return Err(format!("unknown writer {writer}").into()),
    }
    Ok(())
}

#[test]
fn replaying_earlier_positions_reaches_only_the_staged_reads() -> TestResult {
    let replays = replays()?;
    for selective in [false, true] {
        for case in cases(EARLIER) {
            let id = case.field("name");
            let replay = replays.get(id).ok_or("missing staged replay")?;
            let mut table = TranspositionTable::with_entries(4);
            let mut reached = false;
            let value = replay
                .at(&mut table, selective, None, |_, _| {
                    reached = true;
                    Ok(SearchValue::at_position(0))
                })
                .map_err(|_| "could not replay earlier positions")?;
            assert_eq!(
                reached,
                case.field("reach") == "read",
                "{id}, selective={selective}"
            );
            if case.field("reach") == "drawn" {
                assert_eq!(value.score, 0, "{id}, selective={selective}");
            }
        }
    }
    Ok(())
}

#[test]
fn remembered_scores_and_moves_follow_the_staged_reads() -> TestResult {
    let replays = replays()?;
    let tables = Tablebase::open(COMMITTED)?;
    let mut failures = Vec::new();
    for selective in [false, true] {
        for case in cases(READS) {
            let replay = replays
                .get(case.field("history"))
                .ok_or("missing receiving replay")?;
            let current = replay.current();
            let name = format!(
                "{} {}, selective={selective}",
                case.field("id"),
                case.field("history")
            );
            let expected = stored(&case, current, "bound")?;
            let mut table = TranspositionTable::with_entries(4);
            table.start_search(selective);
            direct(&case, current, &mut table, expected)?;
            let limit = if case.field("within_probe_limit") == "yes" {
                4
            } else {
                3
            };
            let probing = probing(&tables, case.field("read_probing") == "on", limit);
            assert_eq!(
                probing.is_some_and(|probing| probing.within_probe_limit(current)),
                case.field("within_probe_limit") == "yes",
                "{name}"
            );
            read(
                replay,
                &mut table,
                expected,
                &Query {
                    name: &name,
                    selective,
                    probing,
                    depth: number(&case, "read_depth")?,
                    window: bounds(&case, "alpha", "beta")?,
                    score: case.field("score"),
                    movement: case.field("move"),
                },
                &mut failures,
            )
            .map_err(|error| format!("{name}: {error}"))?;
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
    Ok(())
}

#[test]
fn one_write_survives_all_three_reads_of_the_same_slot() -> TestResult {
    let replays = replays()?;
    let sequences: Vec<_> = cases(SEQUENCES).collect();
    let mut failures = Vec::new();
    for selective in [false, true] {
        for sequence in sequences.chunks(4) {
            let [write, reads @ ..] = sequence else {
                return Err("empty sequence".into());
            };
            let name = format!("{}, selective={selective}", write.field("sequence"));
            assert_eq!(
                (write.field("step"), write.field("action"), reads.len()),
                ("1", "write", 3),
                "{name}"
            );
            let writer = replays
                .get(write.field("history"))
                .ok_or("missing writer replay")?;
            let expected = stored(write, writer.current(), "stored_bound")?;
            let mut table = TranspositionTable::with_entries(4);
            table.start_search(selective);
            let mut wrote = false;
            let depth = sequence_depth(write, writer)?;
            let value = SearchValue {
                score: number(write, "value")?,
                plies_before_reset: number(write, "stored_plies")?,
            };
            let window = bounds(write, "alpha", "beta")?;
            writer
                .at(&mut table, selective, None, |position, progress| {
                    wrote = true;
                    progress.remember_value(
                        position.position_hash(),
                        expected.entry.movement,
                        depth,
                        position.halfmove_clock(),
                        value,
                        window,
                    );
                    Ok(value)
                })
                .map_err(|_| format!("{name}: could not reach writer"))?;
            assert!(wrote, "{name}: the writer was drawn out");
            slot(&table, expected).map_err(|error| format!("{name}: {error}"))?;

            for (index, case) in reads.iter().enumerate() {
                assert_eq!(
                    (
                        case.field("sequence"),
                        number(case, "step")?,
                        case.field("action")
                    ),
                    (write.field("sequence"), index + 2, "read")
                );
                let replay = replays
                    .get(case.field("history"))
                    .ok_or("missing receiving replay")?;
                let name = format!(
                    "{name} step {} {}",
                    case.field("step"),
                    case.field("history")
                );
                assert_eq!(
                    stored(case, replay.current(), "stored_bound")?,
                    expected,
                    "{name}"
                );
                let (_, depth) = sequence_depth(case, replay)?;
                read(
                    replay,
                    &mut table,
                    expected,
                    &Query {
                        name: &name,
                        selective,
                        probing: None,
                        depth,
                        window: bounds(case, "alpha", "beta")?,
                        score: case.field("score"),
                        movement: case.field("move"),
                    },
                    &mut failures,
                )
                .map_err(|error| format!("{name}: {error}"))?;
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
    Ok(())
}

fn sequence_depth(case: &Case, replay: &Replay) -> TestResult<(u8, u8)> {
    assert_eq!(replay.current().halfmove_clock(), number(case, "clock")?);
    assert_eq!(replay.ply, number(case, "ply")?);
    Ok((replay.ply, number(case, "depth")?))
}

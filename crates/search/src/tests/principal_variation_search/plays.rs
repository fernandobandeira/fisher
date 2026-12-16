#![cfg(test)]
//! The moves a staged node's search plays, against `plays.tsv`, which
//! python-chess's plain minimax wrote before any candidate (README,
//! "plays.tsv"). The search on main records no play, so the observation of
//! the candidate's plays is staged in `observed.rs`. Here the check of a
//! play trace accepts the staged traces and rejects each broken trace the
//! README lists, and the staged reply scores agree with the reference of
//! these tests.

use std::error::Error;

use rules::Position;

use super::{
    NodeSearch, PLY, Reference, StagedNode, TestResult, fields, held, legal_move, move_text,
    observer::{Outcome, Reached, Record, check_charges},
    staged, staged_nodes,
    traces::Trace,
};
use crate::{
    move_order::{MovePriority, capture_priority},
    play_legal_move,
};

const PLAYS: &str =
    include_str!("../../../../../verification/expectations/principal-variation-search/plays.tsv");

/// One move of a staged node, with what each of its searches must play one
/// ply below it: `every` reply once, the first reply alone (`cutoff`), or
/// from one reply to all of them (`open`).
pub(super) struct StagedPlay {
    pub(super) name: &'static str,
    pub(super) text: &'static str,
    pub(super) kinds: Vec<&'static str>,
    pub(super) replies: Vec<(&'static str, i32)>,
    pub(super) first: Option<&'static str>,
}

/// The entry that answers the first search of a node's later move and not
/// its second: an upper bound for the position the move leads to.
pub(super) struct Seed {
    pub(super) name: &'static str,
    pub(super) text: &'static str,
    pub(super) position: Position,
    pub(super) remaining: u8,
    pub(super) score: i32,
}

pub(super) fn staged_plays() -> Result<(Vec<StagedPlay>, Vec<Seed>), Box<dyn Error>> {
    let mut plays: Vec<StagedPlay> = Vec::new();
    let mut seeds = Vec::new();
    for line in staged(PLAYS) {
        match line.split('\t').next().unwrap_or_default() {
            "play" => {
                let [_, name, text, searches, kinds, replies, first] = fields(line)?;
                let kinds: Vec<_> = kinds.split(',').collect();
                if kinds.len() != searches.parse::<usize>()? {
                    return Err(format!("{line}: {searches} searches, kinds {kinds:?}").into());
                }
                plays.push(StagedPlay {
                    name,
                    text,
                    kinds,
                    replies: Vec::with_capacity(replies.parse()?),
                    first: (first != "-").then_some(first),
                });
            }
            "reply" => {
                let [_, name, text, reply, score] = fields(line)?;
                let play = plays
                    .last_mut()
                    .filter(|play| play.name == name && play.text == text)
                    .ok_or_else(|| format!("{line} comes before its play line"))?;
                play.replies.push((reply, score.parse()?));
            }
            "seed" => {
                let [_, name, text, fen, remaining, score, bound] = fields(line)?;
                if bound != "upper" {
                    return Err(format!("{line}: only an upper bound is staged").into());
                }
                seeds.push(Seed {
                    name,
                    text,
                    position: Position::from_fen(fen)?,
                    remaining: remaining.parse()?,
                    score: score.parse()?,
                });
            }
            _ => return Err(format!("unknown line: {line}").into()),
        }
    }
    Ok((plays, seeds))
}

/// The staged plays of `node`, in the order its search tries the moves.
pub(super) fn plays_of<'a>(plays: &'a [StagedPlay], node: &StagedNode) -> Vec<&'a StagedPlay> {
    plays.iter().filter(|play| play.name == node.name).collect()
}

/// One move played, as the candidate records it right after playing it: the
/// ply of the position it leads to, and that position's hash.
pub(super) type Played = (u8, u64);

/// The positions a move and each of its replies lead to.
struct Hashes {
    after: u64,
    replies: Vec<u64>,
    first: Option<u64>,
}

fn hashes(node: &StagedNode, play: &StagedPlay) -> Result<Hashes, String> {
    let after = play_legal_move(&node.position, legal_move(&node.position, play.text)?);
    let reply_hash = |text: &str| -> Result<u64, String> {
        Ok(play_legal_move(&after, legal_move(&after, text)?).position_hash())
    };
    Ok(Hashes {
        after: after.position_hash(),
        replies: play
            .replies
            .iter()
            .map(|&(text, _)| reply_hash(text))
            .collect::<Result<_, _>>()?,
        first: play.first.map(reply_hash).transpose()?,
    })
}

/// The plays one ply below each move of the node, by the move whose play
/// came last before them, and the moves the node played, in order.
fn plays_below(played: &[Played]) -> Result<Vec<(u64, Vec<u64>)>, String> {
    let mut moves: Vec<(u64, Vec<u64>)> = Vec::new();
    for &(ply, hash) in played {
        if ply == PLY + 1 {
            moves.push((hash, Vec::new()));
        } else if ply == PLY + 2 {
            moves
                .last_mut()
                .ok_or("a reply was played before any move of the node")?
                .1
                .push(hash);
        } else if ply <= PLY {
            return Err(format!(
                "a move was played to ply {ply}, above the node's moves"
            ));
        }
    }
    Ok(moves)
}

/// The moves a node's search played, against `plays.tsv`: each of the
/// node's moves once, in the staged order (D38), however many times it is
/// searched; and below each, what each of its searches must play. When
/// `answered` names a move, the table answers its first search, which then
/// plays nothing below it (`seed` in `plays.tsv`).
pub(super) fn check_plays(
    node: &StagedNode,
    staged: &[&StagedPlay],
    played: &[Played],
    answered: Option<&str>,
) -> Result<(), String> {
    let moves = plays_below(played)?;
    if moves.len() != staged.len() {
        return Err(format!(
            "{}: {} moves played, staged {}",
            node.name,
            moves.len(),
            staged.len()
        ));
    }
    for (play, (after, below)) in staged.iter().zip(&moves) {
        let hashes = hashes(node, play)?;
        if *after != hashes.after {
            return Err(format!(
                "{}: a move other than {} played in its place",
                node.name, play.text
            ));
        }
        let kinds: Vec<&str> = play
            .kinds
            .iter()
            .enumerate()
            .map(|(number, &kind)| {
                if number == 0 && answered == Some(play.text) {
                    "table"
                } else {
                    kind
                }
            })
            .collect();
        check_below(node.name, play, &hashes, &kinds, below)?;
    }
    Ok(())
}

fn check_below(
    name: &str,
    play: &StagedPlay,
    hashes: &Hashes,
    kinds: &[&str],
    below: &[u64],
) -> Result<(), String> {
    let all = hashes.replies.len();
    let (least, most) = kinds
        .iter()
        .fold((0, 0), |(least, most), &kind| match kind {
            "every" => (least + all, most + all),
            "cutoff" => (least + 1, most + 1),
            "open" => (least + 1, most + all),
            _ => (least, most),
        });
    let case = format!("{name}: below {} ({})", play.text, kinds.join(","));
    if below.len() < least || below.len() > most {
        return Err(format!(
            "{case}, {} replies played, staged from {least} to {most}",
            below.len()
        ));
    }
    if let Some(stray) = below.iter().find(|hash| !hashes.replies.contains(hash)) {
        return Err(format!("{case}, {stray:#x} is not a reply staged for it"));
    }
    let searched = kinds.iter().filter(|&&kind| kind == "every").count();
    if kinds.iter().all(|&kind| kind == "every" || kind == "table") {
        for (&(text, _), hash) in play.replies.iter().zip(&hashes.replies) {
            let times = below.iter().filter(|&played| played == hash).count();
            if times != searched {
                return Err(format!(
                    "{case}, {text} played {times} times, staged {searched}"
                ));
            }
        }
    }
    if kinds.iter().all(|&kind| kind == "cutoff")
        && let Some(first) = hashes.first
        && below.iter().any(|&hash| hash != first)
    {
        return Err(format!(
            "{case}, a reply other than {:?} played first",
            play.first
        ));
    }
    Ok(())
}

/// Every move played was asked about once and counted once, and an
/// interrupt at the `refused` ask leaves that move unplayed and uncounted:
/// the plays, recorded apart from the count and the callback, against both.
pub(super) fn check_charged(
    found: &NodeSearch,
    played: &[Played],
    refused: Option<u64>,
) -> Result<(), String> {
    let plays = u64::try_from(played.len()).map_err(|error| error.to_string())?;
    let asked = refused.map_or(plays, |_| plays + 1);
    if found.nodes != plays || found.asked != asked || refused.is_some_and(|at| at != asked) {
        return Err(format!(
            "{plays} moves played, {} nodes counted, {} asks, refused at {refused:?}",
            found.nodes, found.asked
        ));
    }
    Ok(())
}

/// The plays of a staged node as a candidate that follows the rule would
/// record them, with nothing past the horizon.
fn staged_trace(
    node: &StagedNode,
    plays: &[&StagedPlay],
    answered: Option<&str>,
) -> Result<Vec<Played>, String> {
    let mut trace = Vec::new();
    for play in plays {
        let hashes = hashes(node, play)?;
        trace.push((PLY + 1, hashes.after));
        for (number, &kind) in play.kinds.iter().enumerate() {
            match kind {
                _ if number == 0 && answered == Some(play.text) => {}
                "every" => trace.extend(hashes.replies.iter().map(|&hash| (PLY + 2, hash))),
                _ => trace.extend(
                    hashes
                        .first
                        .or_else(|| hashes.replies.first().copied())
                        .map(|hash| (PLY + 2, hash)),
                ),
            }
        }
    }
    Ok(trace)
}

fn counted(trace: &[Played]) -> NodeSearch {
    let nodes = u64::try_from(trace.len()).unwrap_or(u64::MAX);
    NodeSearch {
        score: None,
        variation: Vec::new(),
        nodes,
        asked: nodes,
    }
}

#[test]
fn the_staged_replies_agree_with_the_reference_of_these_tests() -> TestResult {
    let (plays, _) = staged_plays()?;
    let mut agreed = 0;
    for node in staged_nodes()? {
        let ours = plays_of(&plays, &node);
        let distinct: Vec<_> =
            node.searches
                .iter()
                .map(|search| search.text)
                .fold(Vec::new(), |mut moves, text| {
                    if moves.last() != Some(&text) {
                        moves.push(text);
                    }
                    moves
                });
        let staged: Vec<_> = ours.iter().map(|play| play.text).collect();
        assert_eq!(
            staged, distinct,
            "{}: plays.tsv against nodes.tsv",
            node.name
        );
        for play in ours {
            let after = play_legal_move(&node.position, legal_move(&node.position, play.text)?);
            let found = Reference::PastTheHorizonWithCutoffsInside
                .minimax_at(&after, (PLY + 1, node.remaining - 1));
            let mut expected: Vec<_> = found
                .root_moves
                .iter()
                .map(|&(reply, score)| (move_text(reply), -held(score, PLY + 1)))
                .collect();
            let mut replies: Vec<_> = play
                .replies
                .iter()
                .map(|&(text, score)| (text.to_owned(), score))
                .collect();
            expected.sort();
            replies.sort();
            assert_eq!(replies, expected, "{} after {}", node.name, play.text);
            agreed += replies.len();
        }
    }
    assert_eq!(agreed, 1_857);
    Ok(())
}

#[test]
fn every_staged_play_trace_passes_its_checks() -> TestResult {
    let (plays, seeds) = staged_plays()?;
    for node in staged_nodes()? {
        let ours = plays_of(&plays, &node);
        let trace = staged_trace(&node, &ours, None)?;
        check_plays(&node, &ours, &trace, None)?;
        check_charged(&counted(&trace), &trace, None)?;
        for seed in seeds.iter().filter(|seed| seed.name == node.name) {
            let trace = staged_trace(&node, &ours, Some(seed.text))?;
            check_plays(&node, &ours, &trace, Some(seed.text))?;
        }
    }
    Ok(())
}

/// A broken play trace: the node, what breaks it, and what a check must say.
type BrokenPlays = (&'static str, fn(&mut Broken), &'static str);

/// A trace with what was counted and asked for it, and the move whose first
/// search the table answers, if any.
struct Broken {
    trace: Vec<Played>,
    found: NodeSearch,
    refused: Option<u64>,
    answered: Option<&'static str>,
    /// The places in `trace` of the plays below `g1f2`, then of `e1d1`.
    below: Vec<usize>,
}

const BROKEN_PLAYS: [BrokenPlays; 9] = [
    // 1. The replies after Kf2 played with neither an ask nor a count.
    (
        "quiet-moves-improve",
        |broken| {
            let skipped = u64::try_from(broken.below.len()).unwrap_or(0);
            broken.found.nodes -= skipped;
            broken.found.asked -= skipped;
        },
        "111 moves played, 85 nodes counted",
    ),
    // 2. The refused move counted.
    (
        "quiet-moves-improve",
        |broken| {
            broken.trace.truncate(9);
            broken.found.nodes = 10;
            broken.found.asked = 10;
            broken.refused = Some(10);
        },
        "9 moves played, 10 nodes counted, 10 asks",
    ),
    // 3. The refused move played.
    (
        "quiet-moves-improve",
        |broken| {
            broken.trace.truncate(10);
            broken.found.nodes = 9;
            broken.found.asked = 10;
            broken.refused = Some(10);
        },
        "10 moves played, 9 nodes counted, 10 asks",
    ),
    // 4. One more ask and count for Kf2's second search, with no play.
    (
        "quiet-moves-improve",
        |broken| {
            broken.found.nodes += 1;
            broken.found.asked += 1;
        },
        "111 moves played, 112 nodes counted",
    ),
    // 5. Kf2 played again for its second search.
    (
        "quiet-moves-improve",
        |broken| {
            if let (Some(&first), Some(&after)) = (broken.below.get(13), broken.below.first())
                && let Some(&kf2) = after
                    .checked_sub(1)
                    .and_then(|place| broken.trace.get(place))
            {
                broken.trace.insert(first, kf2);
            }
            broken.charge_each_play();
        },
        "13 moves played, staged 12",
    ),
    // 6. Kf2 searched once: its replies played once.
    (
        "quiet-moves-improve",
        |broken| {
            for place in broken.below.iter().skip(13).rev() {
                broken.trace.remove(*place);
            }
            broken.charge_each_play();
        },
        "below g1f2 (every,every), 13 replies played, staged from 26 to 26",
    ),
    // 7. A reply that cannot be cut off left out of Kf2's second search, and
    // one played twice in its place.
    (
        "quiet-moves-improve",
        |broken| {
            if let (Some(&last), Some(&first)) = (broken.below.get(25), broken.below.first())
                && let Some(&reply) = broken.trace.get(first)
                && let Some(slot) = broken.trace.get_mut(last)
            {
                *slot = reply;
            }
        },
        "played 3 times, staged 2",
    ),
    // 8. A second reply after a reply that cuts the search off.
    (
        "later-capture-mates",
        |broken| {
            if let Some(&place) = broken.below.last()
                && let Some(&reply) = broken.trace.get(place)
            {
                broken.trace.insert(place, reply);
            }
            broken.charge_each_play();
        },
        "below e1d1 (cutoff), 2 replies played, staged from 1 to 1",
    ),
    // 9. The move the table answers first played its replies in that search.
    (
        "quiet-moves-improve",
        |broken| broken.answered = Some("e2d4"),
        "below e2d4 (table,every), 24 replies played, staged from 12 to 12",
    ),
];

impl Broken {
    /// Counts and asks for every play of the trace, as for a candidate that
    /// charges what it plays.
    fn charge_each_play(&mut self) {
        self.found = counted(&self.trace);
    }
}

fn broken_trace(node: &StagedNode, ours: &[&StagedPlay]) -> Result<Broken, String> {
    let trace = staged_trace(node, ours, None)?;
    let mut below = Vec::new();
    for text in ["g1f2", "e1d1"] {
        if let Some(play) = ours.iter().find(|play| play.text == text) {
            let after = hashes(node, play)?.after;
            let start = trace
                .iter()
                .position(|&played| played == (PLY + 1, after))
                .ok_or("the move is not in its trace")?;
            below.extend(
                (start + 1..trace.len())
                    .take_while(|&place| trace.get(place).is_some_and(|&(ply, _)| ply == PLY + 2)),
            );
        }
    }
    Ok(Broken {
        found: counted(&trace),
        trace,
        refused: None,
        answered: None,
        below,
    })
}

#[test]
fn the_play_checks_reject_each_broken_trace() -> TestResult {
    let (plays, _) = staged_plays()?;
    let nodes = staged_nodes()?;
    for (number, (name, breaks, says)) in (1..).zip(BROKEN_PLAYS) {
        let node = nodes.iter().find(|node| node.name == name).ok_or(name)?;
        let ours = plays_of(&plays, node);
        let mut broken = broken_trace(node, &ours)?;
        breaks(&mut broken);
        let error = check_charged(&broken.found, &broken.trace, broken.refused)
            .and_then(|()| check_plays(node, &ours, &broken.trace, broken.answered))
            .err()
            .ok_or_else(|| format!("broken play trace {number} passed"))?;
        assert!(error.contains(says), "broken play trace {number}: {error}");
    }
    Ok(())
}

/// What a search between `low` and its high bound must play below a move
/// whose replies score `replies` from the node's side to move.
fn kind_of(low: i32, replies: &[(&str, i32)]) -> &'static str {
    let cut = replies.iter().filter(|&&(_, score)| score <= low).count();
    if cut == 0 {
        "every"
    } else if cut == replies.len() {
        "cutoff"
    } else {
        "open"
    }
}

/// The staged first reply, if any, is a reply with a staged score that
/// comes alone first in the capture order of `move_order.rs` at the base,
/// which principal variation search does not change; and where none is
/// staged for a cutoff, no capture comes alone first.
fn check_first(node: &StagedNode, play: &StagedPlay) -> Result<(), String> {
    let after = play_legal_move(&node.position, legal_move(&node.position, play.text)?);
    let mut captures: Vec<_> = after
        .legal_moves()
        .into_iter()
        .map(|reply| (capture_priority(&after, reply), move_text(reply)))
        .filter(|(priority, _)| matches!(priority, MovePriority::Capture { .. }))
        .collect();
    captures.sort_by_key(|(priority, _)| std::cmp::Reverse(*priority));
    let alone = match captures.as_slice() {
        [(_, text)] => Some(text.as_str()),
        [(first, text), (second, _), ..] if first > second => Some(text.as_str()),
        _ => None,
    };
    let applies = play.kinds.contains(&"cutoff");
    let expected = alone.filter(|_| applies);
    let scored = play
        .first
        .is_none_or(|first| play.replies.iter().any(|&(text, _)| text == first));
    if play.first == expected && scored {
        Ok(())
    } else {
        Err(format!(
            "{} after {}: first reply staged {:?}, the capture order gives {expected:?}",
            node.name, play.text, play.first
        ))
    }
}

#[test]
fn each_staged_kind_follows_from_the_staged_bounds_and_reply_scores() -> TestResult {
    // A reply cuts a search of its move off exactly when its exact score,
    // from the node's side, is at or below the search's lower bound. So a
    // search plays `every` reply when none is, only the first (`cutoff`)
    // when all are, and otherwise from one to all (`open`).
    let (plays, _) = staged_plays()?;
    let mut judged = 0;
    for node in staged_nodes()? {
        for play in plays_of(&plays, &node) {
            let kinds: Vec<_> = node
                .searches
                .iter()
                .filter(|search| search.text == play.text)
                .map(|search| kind_of(search.low, &play.replies))
                .collect();
            assert_eq!(kinds, play.kinds, "{} {}", node.name, play.text);
            judged += kinds.len();
            check_first(&node, play)?;
        }
    }
    assert_eq!(judged, 97);
    Ok(())
}

/// The plays of `record`, as `check_plays` reads them: the ply of the
/// position each leads to, counted from a node at `PLY`, and its hash.
pub(super) fn played_of(record: &Record) -> Vec<Played> {
    record
        .plays
        .iter()
        .map(|play| {
            let depth = play.depth.and_then(|depth| u8::try_from(depth).ok());
            (depth.map_or(0, |depth| PLY + depth), play.hash)
        })
        .collect()
}

/// Each search of each move of the node, judged alone from the record,
/// whose attempt 0 is the node: the node's moves played once each in the
/// staged order; each move searched as many times as `plays.tsv` stages,
/// with nothing played between its searches; and inside each search, the
/// replies that search must play: every reply once (`every`), one reply,
/// the staged first where there is one (`cutoff`), from one to all with
/// none twice (`open`), or nothing at all, with no ask and no node, for
/// the search the table answers (`answered`).
pub(super) fn check_each_search(
    node: &StagedNode,
    staged: &[&StagedPlay],
    record: &Record,
    answered: Option<&str>,
) -> Result<(), String> {
    let moves = record.moves_of(0);
    let texts: Vec<String> = moves
        .iter()
        .filter_map(|&place| record.plays.get(place))
        .map(|play| move_text(play.movement))
        .collect();
    let expected: Vec<&str> = staged.iter().map(|play| play.text).collect();
    if texts != expected {
        return Err(format!(
            "{}: moves played {texts:?}, staged {expected:?}",
            node.name
        ));
    }
    let children = record.children(Some(0));
    for (play, &place) in staged.iter().zip(&moves) {
        let searches: Vec<usize> = children
            .iter()
            .copied()
            .filter(|&child| {
                record
                    .attempts
                    .get(child)
                    .is_some_and(|attempt| attempt.reached == Reached::By(place))
            })
            .collect();
        if searches.len() != play.kinds.len() {
            return Err(format!(
                "{}: {} searched {} times, staged {}",
                node.name,
                play.text,
                searches.len(),
                play.kinds.len()
            ));
        }
        for pair in searches.windows(2) {
            let ends = pair
                .first()
                .and_then(|&first| record.attempts.get(first))
                .and_then(|first| first.exit);
            let starts = pair
                .get(1)
                .and_then(|&second| record.attempts.get(second))
                .map(|second| second.entry);
            if ends.map(|exit| (exit.plays, exit.asks))
                != starts.map(|entry| (entry.plays, entry.asks))
            {
                return Err(format!(
                    "{}: something was played or asked between two searches of {}",
                    node.name, play.text
                ));
            }
        }
        for (number, (&attempt, &kind)) in searches.iter().zip(&play.kinds).enumerate() {
            let kind = if number == 0 && answered == Some(play.text) {
                "table"
            } else {
                kind
            };
            check_one_search(record, attempt, play, kind).map_err(|error| {
                format!(
                    "{}: search {} of {}: {error}",
                    node.name,
                    number + 1,
                    play.text
                )
            })?;
        }
    }
    Ok(())
}

fn check_one_search(
    record: &Record,
    attempt: usize,
    play: &StagedPlay,
    kind: &str,
) -> Result<(), String> {
    let replies: Vec<String> = record
        .moves_of(attempt)
        .iter()
        .filter_map(|&place| record.plays.get(place))
        .map(|reply| move_text(reply.movement))
        .collect();
    let staged: Vec<&str> = play.replies.iter().map(|&(text, _)| text).collect();
    if let Some(stray) = replies
        .iter()
        .find(|reply| !staged.contains(&reply.as_str()))
    {
        return Err(format!("{stray} is not a reply staged for it"));
    }
    let twice = staged
        .iter()
        .find(|&&text| replies.iter().filter(|reply| *reply == text).count() > 1);
    let every = staged
        .iter()
        .all(|&text| replies.iter().any(|reply| reply == text));
    let searched = record.attempts.get(attempt).ok_or("no such search")?;
    let exit = searched.exit.ok_or("never left")?;
    let (asked, _) = record.asks_in(attempt);
    let counted = exit.nodes - searched.entry.nodes;
    let fits = match kind {
        "every" => every && twice.is_none(),
        "cutoff" => {
            replies.len() == 1
                && play
                    .first
                    .is_none_or(|first| replies.iter().all(|reply| reply == first))
        }
        "open" => !replies.is_empty() && twice.is_none(),
        "table" => {
            replies.is_empty() && asked == 0 && counted == 0 && exit.plays == searched.entry.plays
        }
        _ => false,
    };
    if fits {
        Ok(())
    } else {
        Err(format!(
            "({kind}) played {replies:?}, {asked} asks, {counted} nodes; staged replies {staged:?}"
        ))
    }
}

/// A fault written into a staged record while it is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecordFault {
    None,
    /// Kf2's first search plays e8a8 in place of e8f8, and its second e8f8
    /// in place of e8a8: each is still played twice in all.
    SwapReplies,
    /// With the seed, an ask with no play inside the first search of Nd4,
    /// which the table answers.
    AskInTheAnsweredSearch,
    /// Kf2 played again, asked about and counted, before its second search.
    PlayedAgain,
    /// A second reply played inside a search of e1d1 that its first reply
    /// cuts off.
    ReplyAfterCutoff,
    /// Inside Kf2's second search, the ask before its first reply refuses,
    /// and the reply is played anyway, uncounted.
    PlayedAfterRefusal,
}

/// The record a search of `node` that follows the rule makes, written out
/// from `nodes.tsv` and `plays.tsv`, with `fault` made in it: the node is
/// attempt 0; each search of a move plays every reply (`every`), or the
/// staged first reply, or the first staged reply (`cutoff`, `open`), and
/// nothing past the horizon; the search the table answers plays nothing.
fn staged_record(
    node: &StagedNode,
    plays: &[&StagedPlay],
    answered: Option<&str>,
    fault: RecordFault,
) -> Result<Trace, String> {
    let mut trace = Trace::new();
    let root = trace.enter(Reached::Root, PLY, node.window, usize::from(node.remaining));
    for play in plays {
        if !record_move(&mut trace, node, play, (answered, fault))? {
            trace.leave(root, Outcome::Interrupted);
            return Ok(trace);
        }
    }
    trace.leave(root, Outcome::Score(node.score));
    Ok(trace)
}

/// Writes the play of one move of `node` and each of its searches into
/// `trace`. Returns whether the node's search goes on.
fn record_move(
    trace: &mut Trace,
    node: &StagedNode,
    play: &StagedPlay,
    (answered, fault): (Option<&str>, RecordFault),
) -> Result<bool, String> {
    let movement = legal_move(&node.position, play.text)?;
    let after = play_legal_move(&node.position, movement);
    let mut index = trace.play(Reached::Root, movement, after.position_hash());
    let searches = node
        .searches
        .iter()
        .filter(|search| search.text == play.text);
    for (number, (search, &kind)) in searches.zip(&play.kinds).enumerate() {
        if number == 1 && play.text == "g1f2" && fault == RecordFault::PlayedAgain {
            index = trace.play(Reached::Root, movement, after.position_hash());
        }
        let attempt = trace.enter(
            Reached::By(index),
            PLY + 1,
            (-search.high, -search.low),
            usize::from(search.below),
        );
        let answers = number == 0 && answered == Some(play.text);
        if answers && fault == RecordFault::AskInTheAnsweredSearch {
            trace.ask(false);
        }
        let replies = if answers {
            Vec::new()
        } else {
            replies_of(play, (number, kind), fault)
        };
        let refuses =
            play.text == "g1f2" && number == 1 && fault == RecordFault::PlayedAfterRefusal;
        for reply in replies {
            let movement = legal_move(&after, reply)?;
            let next = play_legal_move(&after, movement);
            if refuses {
                trace.ask(true);
                trace.play_alone(Reached::By(index), movement, next.position_hash());
                trace.leave(attempt, Outcome::Interrupted);
                return Ok(false);
            }
            trace.play(Reached::By(index), movement, next.position_hash());
        }
        trace.leave(attempt, Outcome::Score(0));
    }
    Ok(true)
}

/// The replies the `number`th search of `play`, of `kind`, plays in a
/// staged record with `fault`.
fn replies_of(
    play: &StagedPlay,
    (number, kind): (usize, &str),
    fault: RecordFault,
) -> Vec<&'static str> {
    let mut replies: Vec<&str> = if kind == "every" {
        play.replies.iter().map(|&(text, _)| text).collect()
    } else {
        play.first
            .or_else(|| play.replies.first().map(|&(text, _)| text))
            .into_iter()
            .collect()
    };
    if play.text == "g1f2" && fault == RecordFault::SwapReplies {
        let (from, to) = if number == 0 {
            ("e8f8", "e8a8")
        } else {
            ("e8a8", "e8f8")
        };
        for reply in &mut replies {
            if *reply == from {
                *reply = to;
            }
        }
    }
    if play.text == "e1d1" && kind == "cutoff" && fault == RecordFault::ReplyAfterCutoff {
        let first = replies.first().copied();
        replies.extend(
            play.replies
                .iter()
                .map(|&(text, _)| text)
                .find(|&text| Some(text) != first),
        );
    }
    replies
}

/// The three checks of a record of a staged node: each search alone, the
/// charges, and the plays one ply below each move in all.
fn check_record(
    node: &StagedNode,
    ours: &[&StagedPlay],
    trace: &Trace,
    answered: Option<&str>,
) -> [Result<(), String>; 3] {
    let record = &trace.record;
    [
        check_each_search(node, ours, record, answered),
        check_charges(
            record,
            trace.nodes,
            u64::try_from(record.asks).unwrap_or(u64::MAX),
        ),
        check_plays(node, ours, &played_of(record), answered),
    ]
}

#[test]
fn every_staged_record_passes_its_checks() -> TestResult {
    let (plays, seeds) = staged_plays()?;
    for node in staged_nodes()? {
        let ours = plays_of(&plays, &node);
        let answers = std::iter::once(None).chain(
            seeds
                .iter()
                .filter(|seed| seed.name == node.name)
                .map(|seed| Some(seed.text)),
        );
        for answered in answers {
            let trace = staged_record(&node, &ours, answered, RecordFault::None)?;
            for result in check_record(&node, &ours, &trace, answered) {
                result?;
            }
        }
    }
    Ok(())
}

/// A broken record: the node, the seed's move when the seed answers, the
/// fault, and for each check of `check_record` what it says, or `None`
/// where the check passes the broken record.
type BrokenRecord = (
    &'static str,
    Option<&'static str>,
    RecordFault,
    [Option<&'static str>; 3],
);

const BROKEN_RECORDS: [BrokenRecord; 5] = [
    (
        "quiet-moves-improve",
        None,
        RecordFault::SwapReplies,
        [
            Some("search 1 of g1f2: (every) played"),
            Some("played twice from one place in one search"),
            None,
        ],
    ),
    (
        "quiet-moves-improve",
        Some("e2d4"),
        RecordFault::AskInTheAnsweredSearch,
        [
            Some("search 1 of e2d4: (table) played [], 1 asks, 0 nodes"),
            Some("an allowed ask with no play after it"),
            None,
        ],
    ),
    (
        "quiet-moves-improve",
        None,
        RecordFault::PlayedAgain,
        [
            Some("moves played"),
            Some("played twice from one place in one search"),
            Some("13 moves played, staged 12"),
        ],
    ),
    (
        "later-capture-mates",
        None,
        RecordFault::ReplyAfterCutoff,
        [
            Some("of e1d1: (cutoff) played"),
            None,
            Some("below e1d1 (cutoff), 2 replies played, staged from 1 to 1"),
        ],
    ),
    (
        "quiet-moves-improve",
        None,
        RecordFault::PlayedAfterRefusal,
        [
            Some("moves played [\"e5d6\", \"g1f2\"]"),
            Some("played with no allowed ask right before it"),
            Some("2 moves played, staged 12"),
        ],
    ),
];

#[test]
fn the_record_checks_reject_each_broken_record() -> TestResult {
    let (plays, _) = staged_plays()?;
    let nodes = staged_nodes()?;
    for (name, answered, fault, says) in BROKEN_RECORDS {
        let node = nodes.iter().find(|node| node.name == name).ok_or(name)?;
        let ours = plays_of(&plays, node);
        let trace = staged_record(node, &ours, answered, fault)?;
        for (check, (result, says)) in check_record(node, &ours, &trace, answered)
            .into_iter()
            .zip(says)
            .enumerate()
        {
            match (result, says) {
                (Ok(()), None) => {}
                (Err(error), Some(says)) => {
                    assert!(error.contains(says), "{fault:?}, check {check}: {error}");
                }
                (result, says) => {
                    return Err(
                        format!("{fault:?}, check {check}: {result:?}, expected {says:?}").into(),
                    );
                }
            }
        }
    }
    Ok(())
}

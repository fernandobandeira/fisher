use std::{cmp::Reverse, io};

use rules::{Move, PieceKind, Position};
use tablebase::{Tablebase, Wdl};

use crate::{
    draws::{EarlierPositions, fifty_move_draw},
    syzygy::{Probing, TABLEBASE_WIN, pieces},
};

const WIN_RANK: i32 = 1 << 18;
const FIFTY_MOVE_LIMIT: i32 = 100;

#[derive(Clone, Copy, Default)]
pub(crate) struct Rank {
    pub(crate) order: i32,
    pub(crate) score: i32,
}

pub(crate) fn rank_at(ranks: Option<&[Rank]>, index: usize) -> Rank {
    ranks
        .and_then(|ranks| ranks.get(index))
        .copied()
        .unwrap_or_default()
}

pub(crate) struct RankedMoves {
    pub(crate) ranks: Vec<Rank>,
    pub(crate) best: Move,
    pub(crate) probes_inside: bool,
}

pub(crate) fn rank_moves(
    probing: Probing<'_>,
    root: &Position,
    earlier: &EarlierPositions,
) -> io::Result<Option<RankedMoves>> {
    let piece_count = pieces(root).count();
    if piece_count > probing.settings.probe_limit || root.castling_rights().next().is_some() {
        return Ok(None);
    }
    let distance_breaks_ties = matches!(piece_count, 3 | 4)
        && pieces(root).all(|piece| {
            piece != PieceKind::Pawn
                && (piece_count == 3 || !matches!(piece, PieceKind::Rook | PieceKind::Queen))
        });
    let dtz_ranking = DtzRanking {
        clock: root.halfmove_clock(),
        repeated: earlier.has_repeated(),
        distance_breaks_ties,
        fifty_move_rule: probing.settings.fifty_move_rule,
    };
    let moves = root.legal_moves();
    let (ranks, by_wdl) =
        match probe_moves(&moves, earlier, dtz_ranking.fifty_move_rule, |child| {
            Ok(dtz_from_root(probing.tables, child)?.map(|dtz| dtz_ranking.rank(dtz)))
        })? {
            Some(ranks) => (ranks, false),
            None => {
                // WDL-only ranking treats the fifty-move draw as a draw either way.
                let Some(ranks) = probe_moves(&moves, earlier, true, |child| {
                    Ok(probing
                        .tables
                        .probe_wdl(child)?
                        .map(|wdl| rank_wdl(wdl, probing.settings.fifty_move_rule)))
                })?
                else {
                    return Ok(None);
                };
                (ranks, true)
            }
        };
    // min_by_key keeps the first move in legal order on a tie.
    let Some((best, rank)) = moves
        .into_iter()
        .zip(ranks.iter().copied())
        .min_by_key(|(_, rank)| Reverse(rank.order))
    else {
        return Ok(None);
    };
    Ok(Some(RankedMoves {
        best,
        // D137 keeps the in-tree probe only for a win or cursed win by WDL.
        probes_inside: by_wdl && rank.score > 0,
        ranks,
    }))
}

fn probe_moves(
    moves: &[Move],
    earlier: &EarlierPositions,
    clock_100_is_draw: bool,
    mut probe: impl FnMut(&Position) -> io::Result<Option<Rank>>,
) -> io::Result<Option<Vec<Rank>>> {
    let mut ranks = Vec::with_capacity(moves.len());
    for movement in moves {
        let child = movement.play();
        let rank = if earlier.is_repetition_draw(&child, 1)
            || (clock_100_is_draw && fifty_move_draw(&child))
        {
            Rank::default()
        } else {
            let Some(rank) = probe(&child)? else {
                return Ok(None);
            };
            rank
        };
        ranks.push(rank);
    }
    Ok(Some(ranks))
}

// Fathom and Pyrrhic count from the root, reversing the child's result.
fn dtz_from_root(tables: &Tablebase, child: &Position) -> io::Result<Option<i32>> {
    if child.halfmove_clock() == 0 {
        return tables.probe_wdl(child).map(|wdl| wdl.map(dtz_from_wdl));
    }
    tables.probe_dtz(child).map(|dtz| {
        dtz.map(|dtz| {
            if dtz == -1 && is_checkmate(child) {
                1
            } else {
                -dtz - dtz.signum()
            }
        })
    })
}

fn dtz_from_wdl(child: Wdl) -> i32 {
    match child {
        Wdl::Loss => 1,
        Wdl::BlessedLoss => 101,
        Wdl::Draw => 0,
        Wdl::CursedWin => -101,
        Wdl::Win => -1,
    }
}

struct DtzRanking {
    clock: u64,
    repeated: bool,
    distance_breaks_ties: bool,
    fifty_move_rule: bool,
}

impl DtzRanking {
    // The two DTZ bands and the distance tie-break are pinned by root-moves.tsv.
    fn rank(&self, dtz: i32) -> Rank {
        use std::cmp::Ordering::{Equal, Greater, Less};

        // The FEN halfmove clock is a u64. Do the rank arithmetic before
        // narrowing, so a large clock cannot overflow the sum or change its sign.
        let win_rank = i128::from(WIN_RANK);
        let fifty_move_limit = i128::from(FIFTY_MOVE_LIMIT);
        let clock = i128::from(self.clock);
        let distance = i128::from(dtz).abs();
        let to_zero = distance + clock;
        let distance_tie = if self.distance_breaks_ties {
            distance
        } else {
            0
        };
        let order = match dtz.cmp(&0) {
            Greater if to_zero < fifty_move_limit && !self.repeated => win_rank - distance_tie,
            Greater => win_rank / 2 - to_zero,
            Less if distance * 2 + clock < fifty_move_limit => -win_rank + distance_tie,
            Less => -win_rank / 2 + to_zero,
            Equal => 0,
        };
        let order = i32::try_from(order).unwrap_or_else(|_| {
            if order.is_negative() {
                i32::MIN
            } else {
                i32::MAX
            }
        });
        let score = if !self.fifty_move_rule {
            order.signum() * TABLEBASE_WIN
        } else if to_zero <= fifty_move_limit {
            dtz.signum() * TABLEBASE_WIN
        } else {
            dtz.signum()
        };
        Rank { order, score }
    }
}

fn rank_wdl(child: Wdl, fifty_move_rule: bool) -> Rank {
    let (order, score): (i32, i32) = match child {
        Wdl::Loss => (WIN_RANK, TABLEBASE_WIN),
        Wdl::BlessedLoss => (WIN_RANK - 101, 1),
        Wdl::Draw => (0, 0),
        Wdl::CursedWin => (-WIN_RANK + 101, -1),
        Wdl::Win => (-WIN_RANK, -TABLEBASE_WIN),
    };
    let score = if fifty_move_rule {
        score
    } else {
        order.signum() * TABLEBASE_WIN
    };
    Rank { order, score }
}

pub(crate) fn is_checkmate(position: &Position) -> bool {
    position.is_in_check() && position.legal_moves().is_empty()
}

#[cfg(test)]
mod tests;

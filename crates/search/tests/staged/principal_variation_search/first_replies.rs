#![cfg(test)]
//! The D197 overlay of `plays.tsv` and the D196 rule for first replies.
//! The staged values come from python-chess. The rule check uses shakmaty's
//! legal captures and does not call the search's exchange calculation.

use std::{cmp::Reverse, collections::BTreeSet, error::Error};

use rules::{Move, Position, Promotion};
use shakmaty::{CastlingMode, Chess, Move as ChessMove, Position as _, Role, fen::Fen};

use super::{StagedNode, fields, legal_move, move_text, plays::StagedPlay, staged};
use crate::{move_order::piece_taken, play_legal_move};

const OVERLAY: &str = include_str!(
    "../../../../../verification/expectations/principal-variation-search/first-replies.tsv"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FirstReply<T> {
    Unspecified,
    Named(T),
    Quiet,
}

impl FirstReply<&str> {
    pub(super) fn allows(self, position: &Position, movement: Move) -> bool {
        match self {
            Self::Unspecified => true,
            Self::Named(text) => move_text(movement) == text,
            Self::Quiet => {
                piece_taken(position, movement).is_none()
                    && movement.promotion() != Some(Promotion::Queen)
            }
        }
    }
}

/// Each overlay line changes one named reply of an existing single cutoff.
/// The rest of the play, including its scored replies, stays as read.
pub(super) fn apply(plays: &mut [StagedPlay]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for line in staged(OVERLAY) {
        let [name, movement, old, new] = fields(line)?;
        if !seen.insert((name, movement)) {
            return Err(format!(
                "first-replies.tsv: duplicate site {name} after {movement}"
            ));
        }
        let mut sites = plays
            .iter_mut()
            .filter(|play| play.name == name && play.text == movement);
        let Some(play) = sites.next() else {
            return Err(format!(
                "first-replies.tsv: unknown site {name} after {movement}"
            ));
        };
        if sites.next().is_some()
            || play.first != FirstReply::Named(old)
            || play.kinds != ["cutoff"]
        {
            return Err(format!(
                "first-replies.tsv: {line} must match one named single cutoff"
            ));
        }
        play.first = match new {
            "quiet" => FirstReply::Quiet,
            new if new != old && play.replies.iter().any(|&(text, _)| text == new) => {
                FirstReply::Named(new)
            }
            _ => {
                return Err(format!(
                    "first-replies.tsv: {line} must change the reply requirement"
                ));
            }
        };
    }
    Ok(())
}

pub(super) fn check_first(node: &StagedNode, play: &StagedPlay) -> Result<(), Box<dyn Error>> {
    let after = play_legal_move(&node.position, legal_move(&node.position, play.text)?);
    let chess: Chess = after
        .to_fen()
        .parse::<Fen>()?
        .into_position(CastlingMode::Standard)?;
    let first = first_by_order(&chess, play.kinds.contains(&"cutoff"))?;
    let scored = match play.first {
        FirstReply::Unspecified | FirstReply::Quiet => true,
        FirstReply::Named(text) => play.replies.iter().any(|&(reply, _)| reply == text),
    };
    let given = match &first {
        FirstReply::Unspecified => FirstReply::Unspecified,
        FirstReply::Named(text) => FirstReply::Named(text.as_str()),
        FirstReply::Quiet => FirstReply::Quiet,
    };
    if play.first == given && scored {
        return Ok(());
    }
    Err(format!(
        "{} after {}: first reply staged {:?}, the capture order gives {first:?}",
        node.name, play.text, play.first
    )
    .into())
}

/// Where a reply sorts by class. The piece taken, highest first, and the
/// piece taking, lowest first, break ties within a capture class.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Losing,
    Quiet,
    Equal,
    Winning,
}

fn first_by_order(chess: &Chess, cutoff: bool) -> Result<FirstReply<String>, Box<dyn Error>> {
    // Without a capture, the retained expectations leave the first quiet
    // reply unspecified. Where all captures lose and a quiet move exists,
    // the successor explicitly requires the quiet class.
    if !cutoff || chess.capture_moves().is_empty() {
        return Ok(FirstReply::Unspecified);
    }

    let mut replies = chess
        .legal_moves()
        .into_iter()
        .map(|movement| Ok((priority(chess, movement)?, movement)))
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    replies.sort_unstable_by_key(|&(priority, _)| Reverse(priority));
    match replies.as_slice() {
        [((Class::Quiet, ..), _), ..] => Ok(FirstReply::Quiet),
        [(first, _), (second, _), ..] if first == second => Ok(FirstReply::Unspecified),
        [(_, movement), ..] => Ok(FirstReply::Named(
            movement.to_uci(CastlingMode::Standard).to_string(),
        )),
        [] => Ok(FirstReply::Unspecified),
    }
}

fn priority(
    chess: &Chess,
    movement: ChessMove,
) -> Result<(Class, i32, Reverse<i32>), Box<dyn Error>> {
    let Some(taken) = movement.capture() else {
        // The staged derivation does not assign an exchange class to this move.
        if movement.promotion() == Some(Role::Queen) {
            return Err("an exchange order for a promotion without capture is not staged".into());
        }
        return Ok((Class::Quiet, 0, Reverse(0)));
    };
    let class = match worth(chess, movement)?.cmp(&0) {
        std::cmp::Ordering::Less => Class::Losing,
        std::cmp::Ordering::Equal => Class::Equal,
        std::cmp::Ordering::Greater => Class::Winning,
    };
    Ok((class, material(taken), Reverse(material(movement.role()))))
}

/// The first capture is played. The next color can stop or take with the
/// least valuable legal piece, breaking ties by origin from a1 to h8.
fn worth(chess: &Chess, capture: ChessMove) -> Result<i32, Box<dyn Error>> {
    let taken = capture
        .capture()
        .ok_or("an exchange starts with a capture")?;
    let promotion = capture
        .promotion()
        .map_or(0, |role| material(role) - material(Role::Pawn));
    let after = chess
        .clone()
        .play(capture)
        .map_err(|_| "an illegal capture in the exchange")?;
    let recapture = after
        .capture_moves()
        .into_iter()
        .filter(|reply| {
            reply.to() == capture.to() && matches!(reply.promotion(), None | Some(Role::Queen))
        })
        .min_by_key(|reply| {
            (
                material(reply.role()),
                reply.from().map(shakmaty::Square::to_usize),
            )
        });
    let reply = recapture
        .map(|reply| worth(&after, reply))
        .transpose()?
        .unwrap_or(0);
    Ok(material(taken) + promotion - reply.max(0))
}

fn material(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight | Role::Bishop => 300,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => i32::MAX,
    }
}

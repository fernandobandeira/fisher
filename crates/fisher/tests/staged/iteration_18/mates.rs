use std::io;

use shakmaty::{Chess, Color, Position, Setup};

use super::super::reference_move;

// D143: the attacker needs one continuation. The defender can choose any
// legal move. A draw defeats the claim. The played variation is irrelevant.
pub(super) fn prove(
    earlier: &[Chess],
    root: &Chess,
    root_move: Option<&str>,
    report: &str,
) -> io::Result<()> {
    let Some(mate) = report.strip_prefix("mate ") else {
        return Ok(());
    };
    let mate: i16 = mate.parse().map_err(io::Error::other)?;
    let winner = if mate > 0 {
        side_to_move(root)
    } else {
        !side_to_move(root)
    };
    let plies = 2 * u32::from(mate.unsigned_abs()) - u32::from(mate > 0);
    let mut game = earlier.iter().map(sameness).collect::<Vec<_>>();
    let root_index = game.len();
    let (position, left) = if let Some(word) = root_move {
        let mut child = root.clone();
        let movement = reference_move(&child, word)
            .ok_or_else(|| io::Error::other(format!("illegal mate root move {word}")))?;
        let left = plies
            .checked_sub(1)
            .ok_or_else(|| io::Error::other("mate 0 has a move"))?;
        game.push(sameness(root));
        child.play_unchecked(movement);
        (child, left)
    } else {
        (root.clone(), plies)
    };
    if forces_mate(&position, winner, left, root_index, &mut game) {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "unproved {report} from {root_move:?}"
        )))
    }
}

fn side_to_move(position: &Chess) -> Color {
    position.turn() // glossary-allow: turn -- shakmaty names its operation this way.
}

fn sameness(position: &Chess) -> Setup {
    let mut setup = position.to_setup(shakmaty::EnPassantMode::Legal);
    setup.halfmoves = 0;
    setup.fullmoves = std::num::NonZeroU32::MIN;
    setup
}

fn forces_mate(
    position: &Chess,
    winner: Color,
    left: u32,
    root: usize,
    game: &mut Vec<Setup>,
) -> bool {
    let moves = position.legal_moves();
    if moves.is_empty() {
        return side_to_move(position) != winner && position.is_check();
    }
    let identity = sameness(position);
    if left == 0
        || position.halfmoves() >= 100
        || position.is_insufficient_material()
        || repetitions(&identity, root, game)
    {
        return false;
    }
    game.push(identity);
    let reply = |movement| {
        let mut child = position.clone();
        child.play_unchecked(movement);
        forces_mate(&child, winner, left - 1, root, game)
    };
    let wins = if side_to_move(position) == winner {
        moves.into_iter().any(reply)
    } else {
        moves.into_iter().all(reply)
    };
    game.pop();
    wins
}

fn repetitions(current: &Setup, root: usize, game: &[Setup]) -> bool {
    let earlier = game
        .iter()
        .take(root)
        .filter(|prior| *prior == current)
        .take(2)
        .count();
    earlier == 2 || game.iter().skip(root + 1).any(|prior| prior == current)
}

#[test]
fn mate_proof_requires_every_defence() {
    let roots = super::cases(super::MATES);
    let root = super::super::chess_from_fen(
        roots
            .iter()
            .find(|case| case["id"] == "mated-below-the-first-place")
            .unwrap()["fen"],
    )
    .unwrap();
    assert!(prove(&[], &root, Some("h7h6"), "mate -1").is_ok());
    let false_claim = prove(&[], &root, None, "mate -1").unwrap_err();
    assert!(false_claim.to_string().contains("unproved mate -1"));
    assert!(prove(&[], &root, Some("h7g8"), "mate -1").is_err());
}

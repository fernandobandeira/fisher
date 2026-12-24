use std::io;

use shakmaty::{Chess, Color, Position};

use super::super::{principal_variation, reference_move};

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
    let mut game = earlier.to_vec();
    let root_index = game.len();
    let (position, left) = if let Some(word) = root_move {
        let mut child = root.clone();
        let movement = reference_move(&child, word)
            .ok_or_else(|| io::Error::other(format!("illegal mate root move {word}")))?;
        let left = plies
            .checked_sub(1)
            .ok_or_else(|| io::Error::other("mate 0 has a move"))?;
        game.push(root.clone());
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

pub(super) fn side_to_move(position: &Chess) -> Color {
    position.turn() // glossary-allow: turn -- shakmaty names its operation this way.
}

fn forces_mate(
    position: &Chess,
    winner: Color,
    left: u32,
    root: usize,
    game: &mut Vec<Chess>,
) -> bool {
    let moves = position.legal_moves();
    if moves.is_empty() {
        return side_to_move(position) != winner && position.is_check();
    }
    if left == 0 {
        return false;
    }
    game.push(position.clone());
    if drawn_below_root(game, root) {
        game.pop();
        return false;
    }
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

fn drawn_below_root(game: &[Chess], root: usize) -> bool {
    game.len() > root + 1
        && (principal_variation::drawn_by_rule(game)
            || principal_variation::second_occurrence_after_root(game, root))
}

#[test]
fn repetition_counts_the_root_for_threefold_but_not_for_a_second_occurrence() -> io::Result<()> {
    let evidence = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/iteration-18/cutoff.tsv"
    ));
    let cases = super::cases(evidence);
    let case = cases
        .iter()
        .find(|case| case["id"] == "third-occurrence")
        .ok_or_else(|| io::Error::other("missing staged third-occurrence case"))?;
    let mut current = super::super::chess_from_fen(case["start"])?;
    let mut game = vec![current.clone()];
    for word in case["earlier-moves"].split_whitespace() {
        let movement = reference_move(&current, word)
            .ok_or_else(|| io::Error::other(format!("illegal staged move {word}")))?;
        current.play_unchecked(movement);
        game.push(current.clone());
    }
    // The first return to the root is only the second occurrence.
    let first_cycle = game
        .get(..5)
        .ok_or_else(|| io::Error::other("missing the first legal repetition cycle"))?;
    assert!(!drawn_below_root(first_cycle, 0));
    // With the first return as the root, the last position occurs for the
    // third time (plies 0, 4 and 8). The current root itself is exempt.
    assert!(drawn_below_root(&game, 4));
    assert!(!drawn_below_root(&game, 8));
    Ok(())
}

#[test]
fn mate_proof_requires_every_defence() {
    let roots = super::cases(super::MATES);
    let root = super::super::chess_from_fen(
        roots
            .iter()
            .find(|case| case["id"] == "mated-below-the-first-place")
            .unwrap_or_else(|| unreachable!("missing staged mate case"))["fen"],
    )
    .unwrap_or_else(|error| unreachable!("invalid staged mate position: {error}"));
    assert!(prove(&[], &root, Some("h7h6"), "mate -1").is_ok());
    let false_claim = prove(&[], &root, None, "mate -1").unwrap_err();
    assert!(false_claim.to_string().contains("unproved mate -1"));
    assert!(prove(&[], &root, Some("h7g8"), "mate -1").is_err());
}

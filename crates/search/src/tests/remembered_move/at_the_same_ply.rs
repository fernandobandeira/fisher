#![cfg(test)]

use std::error::Error;

use rules::{Move, Position};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, uci::UciMove};

use crate::tests::{comparison::move_text, plain_minimax::plain_minimax};

// D68, reasoned by hand from the rules and material. At depth 3, Bxb8 Kxb8
// trades bishop for knight, leaving White a rook against a pawn (+400).
// The search reaches Rb4 before Ra4+. After Rb4, the quiet Na6+ saves the
// knight and can cut off at +400 for White. After Ra4+, Na6+ blocks the check
// but White can play Rxa6. Black's other reply, Kb7, allows Bxb8. Either
// gives White +700. Replaying the move stored after Rb4 puts the rook back
// on b4, where it cannot take the knight, and wrongly cuts off Ra4+.
// White's king on c5 blocks Rc8, and the pawn on d7 prevents Nd7.
pub(in crate::tests) const ROOT: &str = "kn6/3p4/8/2K5/2R5/6B1/8/8 w - - 0 1";
pub(in crate::tests) const FIRST_ROOT_MOVE: &str = "c4b4";
pub(in crate::tests) const SECOND_ROOT_MOVE: &str = "c4a4";
pub(in crate::tests) const SHARED_REPLY: &str = "b8a6";

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn the_same_quiet_reply_leads_to_different_positions_and_scores() -> TestResult {
    let root = Position::from_fen(ROOT)?;
    let (first, first_position) = quiet_reply_after(&root, FIRST_ROOT_MOVE)?;
    let (second, second_position) = quiet_reply_after(&root, SECOND_ROOT_MOVE)?;
    assert_eq!(first, second);
    assert_ne!(first_position, second_position);
    assert_ne!(
        plain_minimax(&first_position, 1).score,
        plain_minimax(&second_position, 1).score
    );
    Ok(())
}

fn quiet_reply_after(root: &Position, root_move: &str) -> Result<(Move, Position), Box<dyn Error>> {
    let position = root
        .play(legal_move(root, root_move)?)
        .ok_or("expected legal root move")?;
    let reply = legal_move(&position, SHARED_REPLY)?;
    let chess = position
        .to_fen()
        .parse::<Fen>()?
        .into_position::<Chess>(CastlingMode::Standard)?;
    let reference = SHARED_REPLY.parse::<UciMove>()?.to_move(&chess)?;
    assert!(!reference.is_capture());
    assert_eq!(reference.promotion(), None);
    let after = position.play(reply).ok_or("expected legal reply")?;
    assert_eq!(
        after.to_fen(),
        Fen::from_position(&chess.play(reference)?, EnPassantMode::Always).to_string()
    );
    Ok((reply, after))
}

fn legal_move(position: &Position, text: &str) -> Result<Move, String> {
    position
        .legal_moves()
        .into_iter()
        .find(|&movement| move_text(movement) == text)
        .ok_or_else(|| format!("{text} is not legal at {}", position.to_fen()))
}

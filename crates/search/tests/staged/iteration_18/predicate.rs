#![cfg(test)]
#![expect(
    clippy::indexing_slicing,
    reason = "a missing fixture field or expected test observation fails the check"
)]

use std::collections::BTreeMap;

use rules::{PieceKind, Position, Square};

pub(super) const CUTOFF: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/cutoff.tsv"
));

pub(super) fn cases(text: &str) -> impl Iterator<Item = BTreeMap<&str, &str>> {
    let mut lines = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let names: Vec<_> = lines.next().expect("table header").split('\t').collect();
    lines.map(move |line| {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(names.len(), fields.len(), "{line}");
        names.iter().copied().zip(fields).collect()
    })
}

pub(super) struct Question<'a> {
    pub(super) position: &'a Position,
    pub(super) ply: u8,
    pub(super) remaining: u8,
    pub(super) alpha: i32,
    pub(super) beta: i32,
    pub(super) evaluation: i32,
    pub(super) below: bool,
    pub(super) drawn: bool,
    pub(super) probe_ended: bool,
}

fn pieces(position: &Position) -> (usize, bool) {
    let pieces: Vec<_> = Square::all()
        .filter_map(|square| position.piece_at(square))
        .collect();
    let has_piece = pieces.iter().any(|piece| {
        piece.color() == position.side_to_move()
            && !matches!(piece.kind(), PieceKind::King | PieceKind::Pawn)
    });
    (pieces.len(), has_piece)
}

fn safeguards(position: &Position) -> Vec<&'static str> {
    let mut rules = Vec::new();
    let (count, has_piece) = pieces(position);
    if count <= 7 {
        rules.push("seven-or-fewer");
    }
    if !has_piece {
        rules.push("king-and-pawns");
    }
    if position.is_in_check() {
        rules.push("in-check");
    }
    rules
}

impl Question<'_> {
    pub(super) fn forbidden(&self) -> Vec<&'static str> {
        let mut rules = safeguards(self.position);
        for (failed, label) in [
            (self.ply == 0, "root"),
            (self.remaining < 3, "remaining-depth"),
            (self.beta.checked_sub(self.alpha) != Some(1), "window"),
            (self.beta.unsigned_abs() > 12_751, "beta"),
            (self.evaluation < self.beta, "evaluation"),
            (self.position.legal_moves().is_empty(), "no-legal-move"),
            (self.drawn, "draw-by-rule"),
            (self.probe_ended, "probe-ended-search"),
            (self.below, "below-a-null-move"),
        ] {
            if failed {
                rules.push(label);
            }
        }
        rules.sort_unstable();
        rules
    }
}

#[test]
fn eligibility_positions_match_the_frozen_board_facts() {
    let table = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/iteration-18/eligibility.tsv"
    ));
    for case in cases(table) {
        let position = Position::from_fen(case["fen"]).unwrap();
        let (count, has_piece) = pieces(&position);
        assert_eq!(count, case["pieces"].parse::<usize>().unwrap(), "{case:?}");
        assert_eq!(
            has_piece,
            case["piece-besides-king-and-pawns"] == "yes",
            "{case:?}"
        );
        assert_eq!(
            position.is_in_check(),
            case["in-check"] == "yes",
            "{case:?}"
        );
        verify_terminal_case(&case, &position);
        let mut actual = safeguards(&position);
        actual.sort_unstable();
        assert_eq!(actual, labels(case["forbidden-by"]), "{case:?}");
    }
}

fn labels(staged: &str) -> Vec<&str> {
    let mut rules: Vec<_> = staged.split(',').filter(|&label| label != "none").collect();
    rules.sort_unstable();
    rules
}

#[test]
fn eligibility_predicate_rejects_the_frozen_forbidden_cases() {
    for case in cases(CUTOFF) {
        let staged = labels(case["forbidden-by"]);
        let position = Position::from_fen(case["fen"]).unwrap();
        let ply = case["ply"].parse().unwrap();
        let question = Question {
            position: &position,
            ply,
            remaining: case["remaining"].parse().unwrap(),
            alpha: bound(case["alpha"], ply),
            beta: bound(case["beta"], ply),
            evaluation: case["evaluation"].parse().unwrap(),
            below: case["below-a-null-move"] == "yes",
            drawn: staged.contains(&"draw-by-rule"),
            probe_ended: false,
        };
        assert_eq!(question.forbidden(), staged, "{case:?}");
        assert_eq!(
            staged.is_empty(),
            case["null-move"] != "not tried",
            "{case:?}"
        );
    }
}

pub(super) fn bound(value: &str, ply: u8) -> i32 {
    if let Ok(cp) = value.parse() {
        return cp;
    }
    let (kind, distance) = value.split_once("-in-").unwrap();
    let plies: i32 = distance.strip_suffix("-plies").unwrap().parse().unwrap();
    let mate = crate::CHECKMATE - plies - i32::from(ply);
    if kind == "mated" { -mate } else { mate }
}

fn verify_terminal_case(case: &BTreeMap<&str, &str>, position: &Position) {
    let legal = position.legal_moves().len();
    assert_eq!(
        legal,
        case["legal-moves"].parse::<usize>().unwrap(),
        "{case:?}"
    );
    let terminal = match (legal == 0, position.is_in_check()) {
        (false, _) => "no",
        (true, false) => "stalemate",
        (true, true) => "checkmate",
    };
    assert_eq!(terminal, case["terminal"], "{case:?}");
}

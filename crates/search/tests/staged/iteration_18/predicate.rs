#![cfg(test)]

use std::collections::BTreeMap;

use rules::{PieceKind, Position, Square};

pub(super) const CUTOFF: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-18/cutoff.tsv"
));

pub(super) trait RequiredFields<'a> {
    fn required(&self, name: &str) -> &'a str;

    fn flag(&self, name: &str) -> bool {
        match self.required(name) {
            "yes" => true,
            "no" => false,
            value => unreachable!("invalid {name} in staged data: {value:?}"),
        }
    }

    fn number<T: std::str::FromStr>(&self, name: &str) -> T {
        let value = self.required(name);
        value
            .parse()
            .unwrap_or_else(|_| unreachable!("invalid {name} in staged data: {value:?}"))
    }

    fn trial_outcome(&self) -> Option<bool> {
        match self.required("null-move") {
            "not tried" => None,
            "fails" => Some(false),
            "cuts off" => Some(true),
            value => unreachable!("invalid null-move outcome in staged data: {value:?}"),
        }
    }
}

impl<'a> RequiredFields<'a> for BTreeMap<&str, &'a str> {
    fn required(&self, name: &str) -> &'a str {
        self.get(name)
            .copied()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| unreachable!("missing {name} in {self:?}"))
    }
}

pub(super) fn cases(text: &str) -> impl Iterator<Item = BTreeMap<&str, &str>> {
    let mut lines = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .peekable();
    let names: Vec<_> = lines.next().expect("table header").split('\t').collect();
    assert!(
        lines.peek().is_some(),
        "no rows under staged header {names:?}"
    );
    assert!(
        names.iter().all(|name| !name.trim().is_empty()),
        "empty staged column: {names:?}"
    );
    lines.map(move |line| {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(names.len(), fields.len(), "wrong field count: {line}");
        for (name, value) in names.iter().zip(&fields) {
            assert!(
                !value.trim().is_empty(),
                "missing {name} in staged row: {line}"
            );
        }
        let case: BTreeMap<_, _> = names.iter().copied().zip(fields).collect();
        assert_eq!(
            case.len(),
            names.len(),
            "duplicate field in the staged header: {names:?}"
        );
        case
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
        let position = Position::from_fen(case.required("fen")).unwrap();
        let (count, has_piece) = pieces(&position);
        assert_eq!(count, case.number::<usize>("pieces"), "{case:?}");
        assert_eq!(
            has_piece,
            case.flag("piece-besides-king-and-pawns"),
            "{case:?}"
        );
        assert_eq!(position.is_in_check(), case.flag("in-check"), "{case:?}");
        verify_terminal_case(&case, &position);
        let mut actual = safeguards(&position);
        actual.sort_unstable();
        assert_eq!(actual, labels(case.required("forbidden-by")), "{case:?}");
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
        let staged = labels(case.required("forbidden-by"));
        let position = Position::from_fen(case.required("fen")).unwrap();
        let ply = case.number("ply");
        let question = Question {
            position: &position,
            ply,
            remaining: case.number("remaining"),
            alpha: bound(case.required("alpha"), ply),
            beta: bound(case.required("beta"), ply),
            evaluation: case.number("evaluation"),
            below: case.flag("below-a-null-move"),
            drawn: staged.contains(&"draw-by-rule"),
            probe_ended: false,
        };
        assert_eq!(question.forbidden(), staged, "{case:?}");
        assert_eq!(
            staged.is_empty(),
            case.trial_outcome().is_some(),
            "{case:?}"
        );
    }
}

pub(super) fn bound(value: &str, ply: u8) -> i32 {
    if let Ok(cp) = value.parse() {
        return cp;
    }
    let (kind, distance) = value
        .split_once("-in-")
        .unwrap_or_else(|| unreachable!("invalid staged bound: {value:?}"));
    let plies: i32 = distance
        .strip_suffix("-plies")
        .and_then(|word| word.parse().ok())
        .unwrap_or_else(|| unreachable!("invalid mate distance in staged bound: {value:?}"));
    let mate = crate::CHECKMATE - plies - i32::from(ply);
    match kind {
        "mated" => -mate,
        "mates" => mate,
        _ => unreachable!("invalid mate direction in staged bound: {value:?}"),
    }
}

fn verify_terminal_case(case: &BTreeMap<&str, &str>, position: &Position) {
    let legal = position.legal_moves().len();
    assert_eq!(legal, case.number::<usize>("legal-moves"), "{case:?}");
    let terminal = match (legal == 0, position.is_in_check()) {
        (false, _) => "no",
        (true, false) => "stalemate",
        (true, true) => "checkmate",
    };
    assert_eq!(terminal, case.required("terminal"), "{case:?}");
}

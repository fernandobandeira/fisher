//! Independent D196 exchange value and D198 move membership.
use shakmaty::{Chess, Move, Position as _, Role, Square};

const fn material(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight | Role::Bishop => 300,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 1_000,
    }
}

fn gain(movement: Move) -> i32 {
    let taken = if movement.is_en_passant() {
        material(Role::Pawn)
    } else {
        movement.capture().map_or(0, material)
    };
    taken
        + movement
            .promotion()
            .map_or(0, |role| material(role) - material(Role::Pawn))
}

fn recapture(position: &Chess, square: Square) -> Option<Move> {
    position
        .capture_moves()
        .into_iter()
        .filter(|movement| {
            movement.to() == square && matches!(movement.promotion(), None | Some(Role::Queen))
        })
        .min_by_key(|movement| (material(movement.role()), movement.from()))
}

fn from_forced_capture(mut position: Chess, capture: Move) -> i32 {
    position.play_unchecked(capture);
    let reply = recapture(&position, capture.to());
    gain(capture) - reply.map_or(0, |reply| from_forced_capture(position, reply).max(0))
}

pub(super) fn exchange(position: &Chess, capture: Move) -> i32 {
    assert!(capture.is_capture(), "{capture:?}");
    from_forced_capture(position.clone(), capture)
}

pub(super) fn eligible_outside_check(position: &Chess, movement: Move) -> bool {
    if movement.is_capture() {
        exchange(position, movement) >= 0
    } else {
        movement.promotion() == Some(Role::Queen)
    }
}

#[test]
fn independently_calculated_exchanges_equal_the_published_and_chosen_values()
-> Result<(), Box<dyn std::error::Error>> {
    use shakmaty::{CastlingMode, fen::Fen, uci::UciMove};
    const PUBLISHED: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/static-exchange-evaluation/published.tsv"
    ));
    const CHOSEN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/static-exchange-evaluation/chosen.tsv"
    ));
    let mut checked = 0;
    for line in PUBLISHED
        .lines()
        .chain(CHOSEN.lines())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let columns: Vec<_> = line.split('\t').collect();
        let [name, fen, movement, value, _, _] = columns.as_slice() else {
            return Err(format!("bad exchange fields: {line}").into());
        };
        let position: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
        let capture = movement.parse::<UciMove>()?.to_move(&position)?;
        assert_eq!(
            exchange(&position, capture),
            value.parse::<i32>()?,
            "{name} {movement}"
        );
        checked += 1;
    }
    assert_eq!(checked, 93);
    let alone = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/static-exchange-evaluation/alone.tsv"
    ));
    let eligible = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/static-exchange-evaluation/eligible.tsv"
    ));
    for (source, columns) in [(alone, (4, 5)), (eligible, (5, 7))] {
        for fields in source
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let fields: Vec<_> = fields.split('\t').collect();
            let [name, fen, _, path, ..] = fields.as_slice() else {
                return Err(format!("bad search exchange fields: {fields:?}").into());
            };
            let value = fields.get(columns.1).ok_or("missing exchange value")?;
            if *value == "-" {
                continue;
            }
            let mut position: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
            for movement in path.split_whitespace().filter(|&movement| movement != "-") {
                let legal = movement.parse::<UciMove>()?.to_move(&position)?;
                position.play_unchecked(legal);
            }
            let capture = fields
                .get(columns.0)
                .ok_or("missing capture")?
                .parse::<UciMove>()?
                .to_move(&position)?;
            assert_eq!(
                exchange(&position, capture),
                value.parse::<i32>()?,
                "{name} {capture:?}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 105);
    Ok(())
}

#[test]
fn outside_check_the_staged_losing_capture_is_ineligible_and_zero_and_winning_are_eligible()
-> Result<(), Box<dyn std::error::Error>> {
    use shakmaty::{CastlingMode, fen::Fen, uci::UciMove};
    const KEPT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/losing-captures/kept.tsv"
    ));
    const OMITTED: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verification/expectations/losing-captures/left-out.tsv"
    ));

    let mut values = Vec::new();
    for (source, eligible, value_index) in [(KEPT, true, 8), (OMITTED, false, 7)] {
        for line in source
            .lines()
            .filter(|line| line.starts_with("equal-winning-losing\t"))
        {
            let fields: Vec<_> = line.split('\t').collect();
            let [name, fen, _, _, path, _, movement, ..] = fields.as_slice() else {
                return Err(format!("bad eligibility fields: {line}").into());
            };
            let mut position: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
            for play in path.split_whitespace() {
                let legal = play.parse::<UciMove>()?.to_move(&position)?;
                position.play_unchecked(legal);
            }
            assert!(!position.is_check(), "{name}");
            let capture = movement.parse::<UciMove>()?.to_move(&position)?;
            let staged_value: i32 = fields
                .get(value_index)
                .ok_or("missing exchange value")?
                .parse()?;
            assert_eq!(
                exchange(&position, capture),
                staged_value,
                "{name} {movement}"
            );
            assert_eq!(
                eligible_outside_check(&position, capture),
                eligible,
                "{name} {movement} at exchange value {staged_value}"
            );
            values.push(staged_value);
        }
    }
    values.sort_unstable();
    assert_eq!(values, [-100, 0, 100]);
    Ok(())
}

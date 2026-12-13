#![cfg(test)]
//! Exercise the retry verifier with two windows on the retained search.

use std::error::Error;

use super::{
    Below, Event, Frame, History, KillerMoves, Move, Outcome, Position, Reached, Record, Replay,
    Rule, move_text, past_the_horizon_answer, score_value,
};
use crate::{
    DepthError, SearchProgress, TranspositionTable, play_legal_move, play_move, search,
    tests::{before_test_node, observer, plain_minimax::Horizon},
};

use super::super::cases::{Case, cases};

fn observe_reply(case: &Case, path: [Move; 3], (low, beta): (i32, i32)) -> Result<Record, String> {
    let mut killers = vec![KillerMoves::default(); usize::from(case.depth)];
    let mut history = History::default();
    let mut table = TranspositionTable::with_entries(0);
    let mut progress = SearchProgress::new(
        &case.earlier,
        &case.root,
        &mut killers,
        &mut history,
        &mut table,
    );
    let mut before_node = before_test_node(observer::asking(|| false));
    let (result, record) = observer::observe(&case.root, || -> Result<i32, DepthError> {
        let mut parent = case.root;
        for movement in [path[0], path[1]] {
            observer::before_ask(progress.nodes);
            before_node()?;
            parent = play_legal_move(&parent, movement);
            progress.nodes += 1;
            observer::counted(progress.nodes);
            progress.earlier.push(&parent);
        }
        play_move(
            (&parent, path[2]),
            3,
            &mut progress,
            &mut before_node,
            |after, progress, before_node| {
                for bounds in [(-low - 1, -low), (-beta, -low)] {
                    let mut replies = vec![Vec::new(); usize::from(case.depth - 3)];
                    let attempt =
                        observer::enter(after, 3, bounds, replies.len(), (progress.nodes, 0));
                    let score = search(after, 3, bounds, progress, &mut replies, &[], before_node);
                    observer::leave(attempt, &score, (progress.nodes, 0));
                    score?;
                }
                Ok(0)
            },
        )
    });
    result.map_err(|error| format!("the retained searches returned {error:?}"))?;
    observer::check_charges(&record, progress.nodes, progress.nodes)?;
    Ok(record)
}

fn check_reply(
    case: &Case,
    record: &Record,
    parent: &Position,
    bounds: (i32, i32),
) -> Result<Option<i32>, String> {
    let enter = record
        .events
        .iter()
        .position(|event| *event == Event::Enter(0))
        .ok_or("no first attempt")?;
    let first = record.attempts.first().ok_or("no first attempt")?;
    let movement = record.plays.get(2).ok_or("no play of the reply")?.movement;
    let mut replay = Replay::new(
        record,
        case.game(),
        case.depth,
        &case.expected,
        Rule::Search {
            principal_variation_search: true,
        },
    );
    replay.events = record
        .events
        .get(enter..)
        .ok_or("no first attempt event")?
        .iter()
        .peekable();
    replay.marks = first.entry;
    let frame = Frame {
        attempt: None,
        reached: Reached::By(1),
        ply: 2,
        bounds,
    };
    replay.reply(parent, frame, (2, movement, Below::Moves), bounds.0, true)
}

fn fortress_reply(case: &Case) -> Result<([Move; 3], Position, i32), Box<dyn Error>> {
    let texts = ["h1g2", "a8b8", "g2f3"];
    assert_eq!(case.expected.get(&texts.join(" ")), Some(&Below::Moves));
    let mut before = case.earlier.clone();
    let mut position = case.root;
    let mut path = Vec::new();
    for text in texts {
        let movement = position
            .legal_moves()
            .into_iter()
            .find(|&movement| move_text(movement) == text)
            .ok_or("illegal staged move")?;
        before.push(position);
        position = position.play(movement).ok_or("illegal staged move")?;
        path.push(movement);
    }
    let path: [Move; 3] = path.try_into().map_err(|_| "missing reply")?;
    let parent = before.pop().ok_or("missing parent")?;
    // Read the same reply from the reference's complete root move scores
    // at the parent, independently of the verifier's replay below it.
    let exact = past_the_horizon_answer(
        case.game().draws.rules(case.earlier.len()),
        Horizon::LookPast,
        &before,
        &parent,
        case.depth - 2,
    )
    .minimax
    .root_moves
    .into_iter()
    .find_map(|(movement, score)| (movement == path[2]).then(|| score_value(score)))
    .ok_or("no reference score for the reply")?;
    Ok((path, parent, exact))
}

fn outcome_of(record: &mut Record, search: usize) -> Result<&mut Option<Outcome>, String> {
    record
        .attempts
        .iter_mut()
        .filter(|attempt| attempt.parent.is_none())
        .nth(search)
        .map(|attempt| &mut attempt.outcome)
        .ok_or_else(|| format!("missing search {search} of the reply"))
}

#[test]
fn a_retry_requires_sound_returns_from_the_retained_search() -> Result<(), Box<dyn Error>> {
    let case = cases()?
        .into_iter()
        .find(|case| case.name == "fortress-depth-4")
        .ok_or("missing fortress")?;
    let (path, parent, exact) = fortress_reply(&case)?;

    let bounds = (exact - 2, exact + 2);
    let record = observe_reply(&case, path, bounds)?;
    assert_eq!(check_reply(&case, &record, &parent, bounds)?, Some(exact));

    let no_improvement = (exact, exact + 2);
    let mut false_high = observe_reply(&case, path, no_improvement)?;
    let first = outcome_of(&mut false_high, 0)?;
    assert_eq!(*first, Some(Outcome::Score(-exact)));
    *first = Some(Outcome::Score(-(no_improvement.0 + 1)));
    let error = check_reply(&case, &false_high, &parent, no_improvement)
        .expect_err("an unsound first return justified a retry");
    assert!(
        error.contains(&format!(
            "first retry bound {} exceeds the exact score {exact}",
            exact + 1
        )),
        "{error}"
    );

    let mut wider_fail_low = record.clone();
    *outcome_of(&mut wider_fail_low, 1)? = Some(Outcome::Score(-bounds.0));
    let error = check_reply(&case, &wider_fail_low, &parent, bounds)
        .expect_err("the wider search was allowed to return L");
    assert!(
        error.contains(&format!(
            "wider retry return {} is inconsistent with the exact score {exact}",
            bounds.0
        )),
        "{error}"
    );

    let bounds = (exact - 3, exact - 1);
    let mut at_beta = observe_reply(&case, path, bounds)?;
    // Deliberately weaken sound returns to the narrow upper bound and
    // the wider beta. Both still hold when the exact score is higher.
    *outcome_of(&mut at_beta, 0)? = Some(Outcome::Score(-(bounds.0 + 1)));
    *outcome_of(&mut at_beta, 1)? = Some(Outcome::Score(-bounds.1));
    assert_eq!(
        check_reply(&case, &at_beta, &parent, bounds)?,
        Some(bounds.1)
    );
    *outcome_of(&mut at_beta, 0)? = Some(Outcome::Score(-bounds.1));
    let error = check_reply(&case, &at_beta, &parent, bounds)
        .expect_err("the first return at beta justified a retry");
    assert!(error.contains("unexpected additional attempt"), "{error}");
    Ok(())
}

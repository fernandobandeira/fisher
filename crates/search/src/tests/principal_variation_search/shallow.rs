#![cfg(test)]
//! At a root depth of 1 or 2 the rule changes nothing (fisher-2a6). The
//! node counts of `one-eligible-move.uci` (22 and 8) stay the same even if
//! a candidate asks with bounds one point apart at depth 2, so they cannot
//! show the rule is off there. `observed.rs` reads the bounds each position
//! below the root is entered with at depths 1, 2 and 3, and judges them
//! here: at depths 1 and 2 every later move of a node is searched from the
//! node's own upper bound, as on main; at depth 3 some later move must not
//! be. These checks accept what main's search would record and reject
//! records of a search that narrows at depth 2.

use super::TestResult;

/// One search of a position, as the candidate records it at its start: the
/// ply, the position hash, the bounds, the remaining depth and the nodes
/// counted so far (README, "Activation").
pub(super) type Searched = (u8, u64, (i32, i32), usize, u64);

type Bounds = (i32, i32);

/// A node's bounds and those of each search one ply below it.
type Below = (Bounds, Vec<Bounds>);

/// Each search one ply below a node of the main search, with the bounds of
/// that node, in the order they were made. A position is the node of the
/// searches that follow it one ply deeper.
fn below_nodes(records: &[Searched]) -> Vec<Below> {
    let mut nodes: Vec<(u8, Bounds, Vec<Bounds>)> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for &(ply, _, window, _, _) in records {
        while open
            .last()
            .is_some_and(|&place| nodes.get(place).is_some_and(|node| node.0 >= ply))
        {
            open.pop();
        }
        if let Some(node) = open.last().and_then(|&place| nodes.get_mut(place))
            && node.0 + 1 == ply
        {
            node.2.push(window);
        }
        open.push(nodes.len());
        nodes.push((ply, window, Vec::new()));
    }
    nodes
        .into_iter()
        .filter(|node| node.0 > 0 && !node.2.is_empty())
        .map(|(_, window, below)| (window, below))
        .collect()
}

/// Every move searched below a node of the main search is entered with
/// the node's upper bound, from the other side, as its lower bound: no
/// bounds one point apart below `beta`. Returns how many later moves had a
/// lower bound one point or more below `beta` above them, where the rule
/// would ask with bounds one point apart.
pub(super) fn check_full_bounds_below(records: &[Searched]) -> Result<usize, String> {
    let mut later = 0;
    for ((_, beta), below) in below_nodes(records) {
        for (number, &(low, high)) in below.iter().enumerate() {
            if low != -beta {
                return Err(format!(
                    "move {} below a node with beta {beta} entered with {:?}",
                    number + 1,
                    (low, high)
                ));
            }
            later += usize::from(number > 0 && 1 - i64::from(high) < i64::from(beta));
        }
    }
    Ok(later)
}

/// How many moves below a node of the main search were entered with
/// bounds one point apart under the node's upper bound.
pub(super) fn narrowed(records: &[Searched]) -> usize {
    below_nodes(records)
        .iter()
        .map(|((_, beta), below)| {
            below
                .iter()
                .filter(|&&(low, high)| i64::from(high) - i64::from(low) == 1 && low != -beta)
                .count()
        })
        .sum()
}

/// Records of a node at ply 1 with bounds (-MAX, MAX) and three moves,
/// searched with the bounds main uses, then with the second and third
/// asked one point apart.
fn records(narrow: bool) -> Vec<Searched> {
    let full = (-i32::MAX, i32::MAX);
    let later = if narrow {
        (-101, -100)
    } else {
        (-i32::MAX, -100)
    };
    vec![
        (1, 1, full, 1, 0),
        (2, 2, full, 0, 1),
        (2, 3, later, 0, 4),
        (2, 4, later, 0, 6),
        (1, 5, (-i32::MAX, 100), 1, 8),
        (2, 6, (-100, i32::MAX), 0, 9),
    ]
}

#[test]
fn the_shallow_check_accepts_full_bounds_and_rejects_bounds_one_point_apart() -> TestResult {
    assert_eq!(check_full_bounds_below(&records(false)), Ok(2));
    assert_eq!(narrowed(&records(false)), 0);
    let error = check_full_bounds_below(&records(true))
        .err()
        .ok_or("bounds one point apart passed")?;
    assert!(
        error.contains("move 2 below a node with beta 2147483647"),
        "{error}"
    );
    assert_eq!(narrowed(&records(true)), 2);
    Ok(())
}

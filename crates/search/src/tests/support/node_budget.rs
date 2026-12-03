#![cfg(test)]

// Instrumented every default search test in the mutation profile. The
// largest finished depth played 217,937 nodes in the first-variation
// sample. One million leaves more than four times that count.
pub(crate) const NODES_PER_DEPTH: u64 = 1_000_000;

/// Interrupts a runaway search and preserves the caller's own stop.
pub(crate) fn with_node_budget(interrupted: impl FnMut() -> bool) -> impl FnMut() -> bool {
    with_budget(NODES_PER_DEPTH, interrupted)
}

pub(crate) fn with_budget(
    limit: u64,
    mut interrupted: impl FnMut() -> bool,
) -> impl FnMut() -> bool {
    let mut nodes = 0;
    move || {
        nodes += 1;
        nodes > limit || interrupted()
    }
}

#![cfg(test)]

use std::cell::Cell;

#[derive(Clone, Copy)]
struct Budget {
    remaining: u64,
    per_call: u64,
    exhausted: bool,
}

impl Budget {
    const fn new(remaining: u64, per_call: u64) -> Self {
        Self {
            remaining,
            per_call,
            exhausted: false,
        }
    }
}

thread_local! {
    // Both default suites were instrumented under the mutation profile.
    // Tests without an explicit budget used at most 4,737 total nodes
    // and 2,487 in one call. Both limits leave more than twice that work.
    static BUDGET: Cell<Budget> = const { Cell::new(Budget::new(10_000, 5_000)) };
}

pub(crate) struct TestBudget(Budget);

impl Drop for TestBudget {
    fn drop(&mut self) {
        let budget = BUDGET.replace(self.0);
        if !std::thread::panicking() {
            assert!(!budget.exhausted, "search exceeded its test node budget");
        }
    }
}

/// Two times the measured correct total and largest single search, across
/// all the searches in this test, including calls that deliberately stop.
pub(crate) fn measured_budget(total: u64, largest_call: u64) -> TestBudget {
    TestBudget(BUDGET.replace(Budget::new(total * 2, largest_call * 2)))
}

/// These full corpora run separately in release. Keep their existing
/// one-million-node limit per call, or the higher one for all deep lines.
pub(crate) fn release_budget(per_call: u64) -> TestBudget {
    TestBudget(BUDGET.replace(Budget::new(u64::MAX, per_call)))
}

/// Interrupts a runaway search and preserves the caller's own stop.
pub(crate) fn with_node_budget(mut interrupted: impl FnMut() -> bool) -> impl FnMut() -> bool {
    let mut nodes = 0;
    move || {
        nodes += 1;
        BUDGET.with(|current| {
            let mut budget = current.get();
            budget.exhausted |= nodes > budget.per_call || budget.remaining == 0;
            budget.remaining = budget.remaining.saturating_sub(1);
            current.set(budget);
            budget.exhausted
        }) || interrupted()
    }
}

#![cfg(test)]

use std::cell::Cell;

#[derive(Clone, Copy)]
struct Budget {
    remaining: u64,
    per_call: u64,
}

impl Budget {
    const fn new(remaining: u64, per_call: u64) -> Self {
        Self {
            remaining,
            per_call,
        }
    }
}

thread_local! {
    // By default, `with_node_budget` closures on one test thread share the
    // total. Each closure has its own per-call limit.
    static BUDGET: Cell<Budget> = const { Cell::new(Budget::new(10_000, 5_000)) };
}

pub(crate) struct TestBudget(Budget);

impl Drop for TestBudget {
    fn drop(&mut self) {
        BUDGET.set(self.0);
    }
}

/// Set both limits to four times the supplied counts to allow for changes
/// in legal-move order.
///
/// To measure each `measured_budget` scope, temporarily save the initial
/// `remaining` in `TestBudget` when the scope starts.
/// Each time `with_node_budget` decrements `remaining`, update a maximum in
/// `Budget` with the closure's `nodes`. Before `TestBudget::drop` restores the
/// previous limits, print the test name, initial minus current `remaining`
/// and the maximum.
///
/// The total counts only interrupt checks made through `with_node_budget`
/// on the test thread during that scope, including the check that stops a
/// search. The maximum is the most checks made through any one closure.
///
/// Run both suites without ignored tests on the revision being measured.
/// `cargo test --locked --profile mutation -p search --lib --test search -- --nocapture --test-threads=1`
pub(crate) fn measured_budget(total: u64, largest_call: u64) -> TestBudget {
    TestBudget(BUDGET.replace(Budget::new(total * 4, largest_call * 4)))
}

/// These full corpora run separately in release. Keep their existing
/// one-million-node limit per call, or the higher one for all deep lines.
pub(crate) fn release_budget(per_call: u64) -> TestBudget {
    TestBudget(BUDGET.replace(Budget::new(u64::MAX, per_call)))
}

/// Fails at the node limit. Only the caller can request an interruption.
pub(crate) fn with_node_budget(mut interrupted: impl FnMut() -> bool) -> impl FnMut() -> bool {
    let mut nodes = 0;
    move || {
        nodes += 1;
        BUDGET.with(|current| {
            let mut budget = current.get();
            assert!(
                nodes <= budget.per_call && budget.remaining > 0,
                "search exceeded its test node budget"
            );
            budget.remaining -= 1;
            current.set(budget);
        });
        interrupted()
    }
}

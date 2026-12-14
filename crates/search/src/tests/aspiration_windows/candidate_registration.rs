#![cfg(test)]
//! Registrations for the candidate. Only their ignore attributes change at activation.

use super::{TestResult, adapter, candidate};

#[test]
#[ignore = "activate the registration in fisher-2a6.4 after proving the retained failure"]
fn natural_runs_use_the_staged_root_attempts() -> TestResult {
    candidate::natural_runs()
}

#[test]
#[ignore = "activate the registration in fisher-2a6.4 after proving the retained failure"]
fn every_named_interruption_discards_the_unfinished_depth() -> TestResult {
    candidate::interruptions()
}

#[test]
#[ignore = "activate the registration in fisher-2a6.4 after proving the retained failure"]
fn failed_attempts_really_return_both_mate_signs_and_probe_the_tables() -> TestResult {
    candidate::failed_attempt_preconditions()
}

#[test]
#[ignore = "wire the real start and widening decisions in fisher-2a6.4"]
fn worked_starts_and_equalities_follow_the_staged_rule() -> TestResult {
    adapter::worked_controls()
}

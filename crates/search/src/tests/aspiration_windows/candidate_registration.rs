#![cfg(test)]
//! Registrations for the candidate. Only their ignore attributes change at activation.

use super::{TestResult, adapter, candidate};

#[test]
fn natural_runs_use_the_staged_root_attempts() -> TestResult {
    candidate::natural_runs()
}

#[test]
fn every_named_interruption_discards_the_unfinished_depth() -> TestResult {
    candidate::interruptions()
}

#[test]
fn failed_attempts_really_return_both_mate_signs_and_probe_the_tables() -> TestResult {
    candidate::failed_attempt_preconditions()
}

#[test]
fn worked_starts_and_equalities_follow_the_staged_rule() -> TestResult {
    adapter::worked_controls()
}

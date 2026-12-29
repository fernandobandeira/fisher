#[test]
fn active_search_mode_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/search_mode.rs").as_slice()
            == include_bytes!("staged/iteration_18/mode.rs").as_slice(),
        "the active search mode tests differ from the staged source",
    );
}

#[test]
fn active_predecessor_history_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/predecessor_history.rs").as_slice()
            == include_bytes!("staged/iteration_18/history.rs").as_slice(),
        "the active predecessor history tests differ from the staged source",
    );
}

#[test]
fn active_predicate_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/predicate.rs").as_slice()
            == include_bytes!("staged/iteration_18/predicate.rs").as_slice(),
        "the active predicate tests differ from the staged source",
    );
}

#[test]
fn active_reuse_matches_the_staged_source_after_the_test_marker() {
    assert!(
        include_bytes!("../src/tests/move_order_memory/reuse.rs").strip_prefix(b"#![cfg(test)]\n")
            == Some(include_bytes!("staged/search_mode/reuse.rs").as_slice()),
        "the active reuse tests must contain the test marker followed by the staged source",
    );
}

#[test]
fn active_null_move_trial_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/null_move_trial.rs").strip_prefix(b"#![cfg(test)]\n")
            == Some(include_bytes!("staged/iteration_20_futility/null_move_trial.rs").as_slice()),
        "the active null move trial differs from the staged source",
    );
}

#[test]
fn active_failed_trial_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/failed-trial.tsv").as_slice()
            == include_bytes!("staged/iteration_18/failed-trial.tsv").as_slice(),
        "the active failed trial differs from the staged source",
    );
}

#[test]
fn active_legal_dependency_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/legal-dependency.tsv").as_slice()
            == include_bytes!("staged/iteration_18/legal-dependency.tsv").as_slice(),
        "the active legal dependency differs from the staged source",
    );
}

#[test]
fn active_repeated_across_long_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/repeated-across-long.tsv").as_slice()
            == include_bytes!("staged/iteration_18/repeated-across-long.tsv").as_slice(),
        "the active repeated across long differs from the staged source",
    );
}

#[test]
fn active_restored_history_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/restored-history.tsv").as_slice()
            == include_bytes!("staged/iteration_18/restored-history.tsv").as_slice(),
        "the active restored history differs from the staged source",
    );
}

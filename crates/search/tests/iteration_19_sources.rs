#[test]
fn active_iteration_19_sources_match_the_staged_sources_after_the_test_marker() {
    let sources = [
        (
            "late_move_reduction.rs",
            include_bytes!("../src/tests/late_move_reduction.rs").as_slice(),
            include_bytes!("staged/iteration_20_futility/late_move_reduction.rs").as_slice(),
        ),
        (
            "futility_pruning.rs",
            include_bytes!("../src/tests/futility_pruning.rs").as_slice(),
            include_bytes!("staged/iteration_20_futility/futility_pruning.rs").as_slice(),
        ),
        (
            "late_move_reduction_receiving.rs",
            include_bytes!("../src/tests/late_move_reduction_receiving.rs").as_slice(),
            include_bytes!("staged/iteration_19/receiving.rs").as_slice(),
        ),
    ];
    for (name, active, staged) in sources {
        assert!(
            active.strip_prefix(b"#![cfg(test)]\n") == Some(staged),
            "{name}: expected the test marker followed by the staged bytes",
        );
    }
}

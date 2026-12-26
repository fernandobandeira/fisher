#[test]
fn active_remembered_mates_matches_the_staged_source_after_the_test_marker() {
    assert!(
        include_bytes!("../src/tests/remembered_mates.rs").strip_prefix(b"#![cfg(test)]\n")
            == Some(include_bytes!("staged/fisher_wrmg/mod.rs").as_slice()),
        "the active remembered mate tests must contain the test marker followed by the staged source",
    );
}

#[test]
fn active_ranked_reports_matches_the_staged_source_after_the_test_marker() {
    assert!(
        include_bytes!("../src/tests/syzygy/ranked_reports.rs").strip_prefix(b"#![cfg(test)]\n")
            == Some(include_bytes!("staged/fisher_fbtr/mod.rs").as_slice()),
        "the active ranked report tests must contain the test marker followed by the staged source",
    );
}

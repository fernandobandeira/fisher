#[test]
fn active_search_mode_matches_the_staged_source() {
    assert!(
        include_bytes!("../src/tests/search_mode.rs").strip_prefix(b"#![cfg(test)]\n")
            == Some(include_bytes!("staged/iteration_20_futility/search_mode.rs").as_slice()),
        "the active deepening search mode tests differ from the staged source",
    );
}

#[test]
fn active_transcripts_match_the_staged_source_after_the_test_marker() {
    let active = include_bytes!("support/futility_pruning_transcripts.rs");
    let staged = include_bytes!("staged/iteration_20_futility/transcripts.rs");
    assert!(
        active.strip_prefix(b"#![cfg(test)]\n") == Some(staged.as_slice()),
        "the active transcripts differ from the staged source"
    );
}

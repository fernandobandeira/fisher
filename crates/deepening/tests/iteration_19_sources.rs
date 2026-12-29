#[test]
fn active_limited_delivery_matches_the_staged_source_after_the_test_marker() {
    let active = include_bytes!("../src/tests/limited_delivery.rs");
    let staged = include_bytes!("staged/iteration_20_futility/limited_delivery.rs");
    assert!(
        active.strip_prefix(b"#![cfg(test)]\n") == Some(staged.as_slice()),
        "limited_delivery.rs: expected the test marker followed by the staged bytes",
    );
}

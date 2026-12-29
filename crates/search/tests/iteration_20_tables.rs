#[path = "staged/iteration_20_futility/derived_tables.rs"]
mod derived_tables;

#[test]
fn derived_tables_match_protected_inputs() {
    derived_tables::compare!(
        "iteration-18",
        "nodes.tsv",
        Some(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../verification/expectations/iteration-20/futility-pruning/nodes.tsv"
        )))
    );
    derived_tables::compare!("iteration-19", "effects.tsv");
    derived_tables::compare!("iteration-19", "moves.tsv");
    derived_tables::compare!("iteration-19", "stops.tsv");
    derived_tables::compare!("iteration-19", "unreadable.tsv");
    derived_tables::compare!("iteration-19", "delivery.tsv");
}

#[path = "staged/iteration_20_futility/derived_tables.rs"]
mod derived_tables;

#[test]
fn derived_tables_match_protected_inputs() {
    derived_tables::compare!("iteration-19", "delivery.tsv");
}

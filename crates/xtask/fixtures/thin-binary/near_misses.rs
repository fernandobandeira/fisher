#[doc = "Fixture wiring."]

fn main() {
    // fn pretend() {} use std::include as x;
    let wiring: fn() = || {};
    wiring();
    let _description = "fn pretend() {}";
    let description = r#"mod hidden; impl Parser {} include!("other.rs");"#;
    let r#mod = description;
    let _ = r#mod;
    let macro_rules = 1;
    let _ = macro_rules;
}

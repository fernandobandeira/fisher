discard! { { mod helpers; } mod misc; use super::*; }
mod sha256;
mod mate_in_two;
mod part;
mod search_;
mod part_of_search;
mod search_part3_trace;
mod commonwealth;
mod ordering {
    use super::{Position, table::*, utilities as tools};
    use {super::super::Position, crate::rules::*};
    use super::{self as search, table::{*}};
}
#[cfg /* tests only */ (test)]
#[path = "test_cases"]
mod checks {
    use super::*;
    mod support { use super::{*}; }
    mod search_support;
}
#[cfg(test)]
pub(crate) use super::*;
// mod helpers; use super::*;
/* mod search_2; /* use super::{*}; */ */
const PLAIN: &str = "mod misc; use super::*;";
const RAW: &str = r#"mod common; use super::*;"#;
macro_rules! discard { (mod helpers; use super::*;) => {}; }
discard!(mod helpers; use super::*;);
#[cfg(test, /* tests only */)]
mod cases { use super::*; }

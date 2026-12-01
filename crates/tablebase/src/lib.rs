//! Syzygy WDL and DTZ probes for standard chess.
//!
//! The format and probe algorithms follow Fathom and Pyrrhic. Their MIT
//! notices are in LICENSE-Fathom and LICENSE-Pyrrhic in this crate.

mod encoding;
mod handles;
mod material;
mod pairs;
mod probe;
mod read;
mod table;
mod tests;

pub use probe::{Tablebase, Wdl};

#[cfg(test)]
const TEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

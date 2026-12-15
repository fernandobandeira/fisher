#![cfg(test)]

use std::{error::Error, io, panic::resume_unwind, sync::mpsc, thread, time::Duration};

// Shared by the tests that open tablebase files. A worker can run setup and
// a complete matrix, keeping its node budget and observer on one thread.
// Three healthy aspiration-window tests reached 60 seconds in serial hosted
// coverage on PR #355.
const HANG_TIMEOUT: Duration = Duration::from_secs(180);

pub(crate) fn with_probe_timeout<T: Send + 'static>(
    probe: impl FnOnce() -> Result<T, Box<dyn Error>> + Send + 'static,
) -> Result<T, Box<dyn Error>> {
    let (running, finished) = mpsc::channel::<()>();
    let current = thread::current();
    let name = current.name().unwrap_or("tablebase probe").to_owned();
    let worker = thread::Builder::new().name(name).spawn(move || {
        // Search test errors need not be Send. Keep their message for libtest.
        let result = probe().map_err(|error| error.to_string());
        drop(running);
        result
    })?;

    // The sender closes on return or panic. A blocked worker owns only the
    // search state. Any temporary fixture belongs to the waiting test.
    if finished.recv_timeout(HANG_TIMEOUT) == Err(mpsc::RecvTimeoutError::Timeout) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("timed out after {HANG_TIMEOUT:?} waiting for tablebase probes"),
        )
        .into());
    }

    match worker.join() {
        Ok(result) => result.map_err(Into::into),
        Err(panic) => resume_unwind(panic),
    }
}

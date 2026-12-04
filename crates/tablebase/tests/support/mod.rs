use std::{
    panic::resume_unwind,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

// Leave room for coverage instrumentation, CPU contention, and slower runners.
// A blocked probe still fails well before the 120-second minimum for a mutant run.
const HANG_TIMEOUT: Duration = Duration::from_secs(15);

pub(super) fn with_probe_timeout(test: impl FnOnce() -> TestResult + Send + 'static) -> TestResult {
    let (running, finished) = mpsc::channel::<()>();
    let current = thread::current();
    let name = current.name().unwrap_or("tablebase probe").to_owned();
    let worker = thread::Builder::new().name(name).spawn(move || {
        let result = test();
        drop(running);
        result
    })?;

    // The sender closes after the test returns or unwinds. On timeout, leave
    // the worker blocked. Nextest runs each test in its own process.
    if finished.recv_timeout(HANG_TIMEOUT) == Err(RecvTimeoutError::Timeout) {
        return Err(
            format!("timed out after {HANG_TIMEOUT:?} waiting for tablebase probes").into(),
        );
    }

    match worker.join() {
        Ok(result) => result,
        Err(panic) => resume_unwind(panic),
    }
}

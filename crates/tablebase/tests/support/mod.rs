use std::{
    panic::resume_unwind,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

// Match the unit tests' hang timeout. The hosted mutation timing sample puts
// the slowest integration test it ran below half a second.
const HANG_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn with_probe_timeout(test: impl FnOnce() -> TestResult + Send + 'static) -> TestResult {
    let (running, finished) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let result = test();
        drop(running);
        result
    });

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

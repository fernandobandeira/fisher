use std::io::{self, Write};

const DIAGNOSTIC: &str =
    "info string setoption failed: SelectiveSearch requires true or false; exiting\n";

#[test]
fn an_invalid_idle_setting_ends_the_session_with_one_diagnostic() {
    // The six fatal cases from iteration-18/option-sessions. A second isready
    // is already in the input, so continuing would produce another readyok.
    for setting in [
        "SelectiveSearch",
        "SelectiveSearch value",
        "SelectiveSearch value maybe",
        "SelectiveSearch value 1",
        "SelectiveSearch value true extra",
        "selectivesearch value maybe",
    ] {
        let input = format!("isready\nsetoption name {setting}\nisready\nquit\n");
        let mut output = Vec::new();
        let result = uci::run_session(
            io::Cursor::new(input),
            &mut output,
            "test",
            deepening::try_search,
        );
        assert_eq!(
            output,
            format!("readyok\n{DIAGNOSTIC}").as_bytes(),
            "{setting}"
        );
        assert_eq!(
            result.unwrap_err().kind(),
            io::ErrorKind::InvalidInput,
            "{setting}"
        );
    }
}

#[derive(Clone, Copy, Debug)]
enum FailsOn {
    Write,
    Flush,
}

struct DiagnosticWriter<'a> {
    output: &'a mut Vec<u8>,
    failure: Option<FailsOn>,
    ready_flushed: bool,
}

impl Write for DiagnosticWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.ready_flushed && matches!(self.failure, Some(FailsOn::Write)) {
            self.failure = None;
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "diagnostic write failed",
            ));
        }
        self.output.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.ready_flushed && matches!(self.failure, Some(FailsOn::Flush)) {
            self.failure = None;
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "diagnostic flush failed",
            ));
        }
        self.ready_flushed = true;
        Ok(())
    }
}

#[test]
fn returns_the_diagnostic_writer_failure() {
    let input = &b"isready\nsetoption name SelectiveSearch value maybe\nisready\nquit\n"[..];
    // The first flush belongs to readyok. Fail once on the following
    // diagnostic so a later successful reply would also be visible.
    for (fails_on, kind, message, expected_tail) in [
        (
            FailsOn::Write,
            io::ErrorKind::BrokenPipe,
            "diagnostic write failed",
            "",
        ),
        (
            FailsOn::Flush,
            io::ErrorKind::TimedOut,
            "diagnostic flush failed",
            DIAGNOSTIC,
        ),
    ] {
        let mut output = Vec::new();
        let writer = DiagnosticWriter {
            output: &mut output,
            failure: Some(fails_on),
            ready_flushed: false,
        };
        let error = uci::run_session(input, writer, "test", deepening::try_search).unwrap_err();
        assert_eq!(error.kind(), kind, "{fails_on:?}");
        assert_eq!(error.to_string(), message);
        assert_eq!(output, format!("readyok\n{expected_tail}").as_bytes());
    }
}

#[test]
fn advertises_the_default_after_setting_false() -> io::Result<()> {
    let input = &b"setoption name selectivesearch value fAlSe\nuci\nquit\n"[..];
    let mut output = Vec::new();
    uci::run_session(input, &mut output, "test", deepening::try_search)?;

    // D110 and the staged selective-search/handshake.uci declaration order.
    assert!(output.ends_with(
        b"option name SyzygyProbeLimit type spin default 7 min 0 max 7\n\
        option name SelectiveSearch type check default true\n\
        uciok\n"
    ));
    Ok(())
}

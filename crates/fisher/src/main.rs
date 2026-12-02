use std::{env, io, process::ExitCode};

fn main() -> ExitCode {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let result = match bench::run_if_requested(env::args_os().nth(1).as_deref(), &mut output) {
        Ok(true) => Ok(()),
        Ok(false) => uci::run_session(
            io::stdin(),
            output,
            env!("CARGO_PKG_VERSION"),
            deepening::try_search,
        ),
        Err(error) => Err(error),
    };
    result.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS)
}

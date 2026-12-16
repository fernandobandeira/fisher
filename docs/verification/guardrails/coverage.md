# Per-crate region coverage

This page explains how coverage floors are set and which regions the tests leave uncovered.

Each crate has a separate report and floor. The check excludes dedicated test-only files. Source paths escaping `src/` and build scripts fail the layout check.

The search crate starts first and runs alongside the other crate measurements, which still run one at a time. Each crate keeps its own build and profile directories. Search uses one test harness thread because concurrent searches in the same test executable contend on LLVM's coverage counters. Search output is replayed as a labeled block, including all available diagnostics on interruption. An accepted stop prevents the next launch after setup. Coverage reports observed command and cleanup failures alongside the stop. The speedup needs idle CPUs, and at a 0.35 CPU quota the serial check took 796 s while the concurrent check took 1,028 s, 69% of the 25-minute job limit.

On failure, the guard returns the failure of the first crate in serial order, regardless of which command exits first. An earlier crate's failure stops search and replays its partial output, while a later crate's failure waits for search and is shown after search's full report. If search fails first, the other side still runs to its end.

The check compiles with `-C link-dead-code`. Without incremental compilation, rustc compiles a small function only in the crates that call it. In the function's own crate it leaves a record under the function's name with hash 0 and no counters. A test executable that never calls the function holds only that empty record. When llvm-cov reads it first, it can keep it and discard the counts another executable recorded under the same name. Which functions lose their counts changes with the source and the checkout path.

Cargo turns incremental compilation off when `CI` is set. The fault therefore appears in hosted runs and in local runs with `CI=true`, while a plain local run passes.

With the flag, the function's own crate compiles it, and a test crate that calls it still compiles a copy of its own under a different name. No empty record shares a name with a function in the profile, and llvm-cov combines the copies by source location.

The check carries the flag in `CARGO_BUILD_RUSTFLAGS`, after any flags the caller put there. Cargo joins that variable with the `build.rustflags` key of every config file it reads, included files too, so those flags reach the compiler together with the flag. `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_TARGET_<triple>_RUSTFLAGS` and a target's `rustflags` key each make Cargo ignore `build.rustflags`, and the flag with it.

The check does not work out which source Cargo will read. It asks Cargo to show each compiler command, and reads the flag back from them. It stops with a message when a crate in the report has no compiler command, or has one whose last `link-dead-code` setting is not on. It also stops when a crate's compiler command has an argument that starts with `@`. rustc takes more arguments from the response file such an argument names, and the check does not read that file, so a setting in it could turn the flag off unseen. A source that hides the flag therefore fails the check, and passes once it carries the flag itself. The compiler commands are left out of the check's own output.

The self-test runs the pinned cargo-llvm-cov on a crate whose compiler flags come from an included config file, so it needs the same installation as the check.

Coverage floors use the measured regions, rounded down to a half percentage point. The bench tests exercise a failed position write. The final total write and the final flush can also fail, but testing both would add two complete depth-5 benches to `scripts/check`.

The fixed perft data also leaves the invalid-FEN path uncovered. The rules constructors require kings and valid square coordinates, leaving defensive paths for a missing king or an out-of-bounds square outside public tests.

Deepening’s remaining gap is in its inline test code.

UCI’s uncovered regions include error propagation in response and move formatting, reader exit after the receiver disconnects, OS thread-spawn failure, and inline test code. Two defensive UCI branches are unreachable. A successful `peek` guarantees [the next token](../../../crates/uci/src/command.rs#L204), and a valid slice through byte four guarantees [the suffix slice](../../../crates/uci/src/lib.rs#L144).

The binary’s own bench and transcript tests cover both paths through `main`, including a failed bench write.

# Crate boundaries

This page lists the permitted workspace dependencies and the interface checks that need human review.

The [boundary table](../../scripts/check-crate-boundaries) permits these dependencies.

- `fisher` → `bench`, `deepening`, `uci`
- `bench` → `deepening`, `rules`
- `deepening` → `rules`, `search`
- `uci` → `deepening`, `rules`
- `search` → `rules`
- `rules` and `xtask` have no workspace dependencies.

[`scripts/check-source-paths`](../../scripts/check-source-paths) checks rustc dep-info for Cargo workspace targets on the host with default features and with all features enabled. It rejects symlinks under `crates/` and assigns each resolved input to its deepest enclosing package. A target can use inputs from its own package and its package's Cargo build-script output directory. The repository's `test-data/` and `expectations/` allow shared data reads. If either the recorded or resolved path is in a shared directory, neither path may end in `.rs`. Missing or invalid dep-info fails the check. The `--self-test` fixtures run in `scripts/check`. CI builds from a clean target directory, so rustc regenerates dep-info even when a source edit preserved its original mtime.

Every `.rs` file under `crates/*/src/` must be compiled by a target in its own crate in at least one of those builds. The inventory ends at `src/`, so staged integration tests under `tests/staged/` and fixtures elsewhere are outside it. Targets such as integration tests still contribute evidence when they compile files from their own crate's `src/`.

Rustc dep-info lists files read as data alongside files compiled as Rust. For inputs other than Cargo target roots, the check adds a comment to the files in a temporary workspace copy and checks them together. Rustc's lexer emits a warning at that comment when it parses the file as Rust. The original builds still verify the unmodified workspace. The temporary build keeps the compiler's options and writes its Cargo artifacts outside the copy.

The comment changes the bytes a data read sees. If a probe reports compiler errors and leaves gaps, the check removes comments from the files it already witnessed and retries the remaining files together. It fails if a witness is still missing.

Rustdoc has no stable dep-info output for doc examples. [`scripts/check-doctests`](../../scripts/check-doctests) requires doctests to be disabled for every workspace library target. [`scripts/check`](../../scripts/check) requires Cargo's doctest list to be empty.

A person reviews macro-generated exports and re-exports. The [crate interface rules](../../CODING_STANDARDS.md#crate-interfaces) explain what to look for.

- **Crate dependencies.** Each capability keeps a clear owner.
- **Deep modules.** Callers use a small, deliberate interface.
- **Development-only reference.** The reference can check engine behaviour independently of the engine.

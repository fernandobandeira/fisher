# Crate boundaries

This page lists the permitted workspace dependencies and the interface checks that need human review.

The [boundary table](../../../scripts/checks/check-crate-boundaries) permits these dependencies.

- `fisher` → `bench`, `deepening`, `uci`
- `bench` → `deepening`, `rules`
- `deepening` → `rules`, `search`
- `uci` → `deepening`, `rules`
- `search` → `rules`
- `rules` and `xtask` have no workspace dependencies.

[`scripts/checks/check-source-paths`](../../../scripts/checks/check-source-paths) checks rustc dep-info for Cargo workspace targets on the host with default features and with all features enabled. It rejects symlinks under `crates/` and assigns each resolved input to its deepest enclosing package. A target can use inputs from its own package and its package's Cargo build-script output directory. The repository's `verification/fixtures/` and `verification/expectations/` allow shared data reads. If either the recorded or resolved path is in a shared directory, neither path may end in `.rs`. Missing or invalid dep-info fails the check. The `--self-test` fixtures run in `scripts/check`. CI builds from a clean target directory, so rustc regenerates dep-info even when a source edit preserved its original mtime.

Every `.rs` file under `crates/*/src/` must be compiled by a target in its own crate in at least one of those builds. The inventory ends at `src/`, so staged integration tests under `tests/staged/` and fixtures elsewhere are outside it. Targets such as integration tests still contribute evidence when they compile files from their own crate's `src/`.

Rustc dep-info lists files read as data alongside files compiled as Rust. For inputs other than Cargo target roots, the check adds a comment to the files in a temporary workspace copy and checks them together. Rustc's lexer emits a warning at that comment when it parses the file as Rust. The original builds still verify the unmodified workspace. The temporary build keeps the compiler's options and writes its Cargo artifacts outside the copy.

The comment changes the bytes a data read sees. If a probe build fails and leaves files without a witness, the check builds the failed feature configurations in a second, unmodified copy. For targets whose pristine dep-info lists a remaining file from their own crate, it replays the rustc invocation against the marked copy with the pristine dependencies and a private output directory. The probe fails if any file still lacks a witness. A witness shows that rustc reached and parsed the file. An inner `cfg` can still disable items in that file, and this guard does not check whether individual tests ran.

Rustdoc has no stable dep-info output for doc examples. [`scripts/checks/check-doctests`](../../../scripts/checks/check-doctests) requires doctests to be disabled for every workspace library target. [`scripts/check`](../../../scripts/check) requires Cargo's doctest list to be empty.

A person reviews macro-generated exports and re-exports. The [crate interface rules](../../../CODING_STANDARDS.md#crate-interfaces) explain what to look for.

- **Crate dependencies.** Each capability keeps a clear owner.
- **Deep modules.** Callers use a small, deliberate interface.
- **Development-only reference.** The reference can check engine behaviour independently of the engine.

## Module names and parent imports

`scripts/check` runs `cargo xtask interfaces` over regular `.rs` files under `crates/*/src` and `crates/*/tests`.

- Module declarations with a final underscore-separated number or `part` followed by a number fail. Examples include `search_2`, `search_part3` and `part_2`. Names such as `sha256` and `mate_in_two` pass.
- The names `helpers`, `utils`, `misc`, `common` and `support` fail, including as underscore suffixes. Tests can declare `common`, `support` and names ending in `_support` for shared fixtures.
- Globs that import all items from a parent or ancestor fail outside tests, including `use super::*`, `use super::{*}` and `use super::super::*`. Name the items you need, as in `use super::{Position, Order}`. A glob from a named module, such as `use super::position::*`, is outside this rule.

Integration tests may use parent globs. Under `src`, the exemption applies to `#[cfg(test)]` on a module or import and `#![cfg(test)]` at the start of a module or file. The check accepts a trailing comma in `cfg(test,)`. A file name alone never exempts code under `src`. Start dedicated test sources under `src` with `#![cfg(test)]` as required by the coverage check. The exemption for an out-of-line `mod` declaration covers the declaration itself. Its source file is classified independently. Compound `cfg` conditions and attributes on functions or `impl` blocks receive the ordinary source checks.

The scan reads module names from `mod` declarations and skips comments, literals and macro token trees. Review macro-generated items and use the [module review questions](../../process.md#reviewing-new-and-split-modules) to judge the boundary.

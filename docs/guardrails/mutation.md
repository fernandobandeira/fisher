# Mutation testing

The Check workflow mutation-tests the whole workspace on pull requests outside the [prose pilot](prose-ci.md), pushes to `main`, and the weekly schedule. Eight jobs divide the workspace mutants into round-robin shards and upload their reports. The required `mutation` job requires successful parts, checks that the finished reports contain every mutant from the unsplit list exactly once, and reconciles surviving mutants against the reviewed equivalents over the combined results.

Diff scoping was removed because changes to shared tests, manifests, expected data and the gate itself can affect mutants outside the diff. `scripts/check-mutants` without arguments tests and reconciles the whole workspace locally.

Mutation builds use the `mutation` Cargo profile. It keeps the normal test assertions and the optimization of `rules` and `search`, omits debug information, and builds the same unit and integration targets that the gate runs. Local runs use disposable copies. Hosted parts use their disposable job checkout in place so that sccache can find compiler outputs at the same paths on `main` and pull requests.

The Check workflow saves separate compiler caches for check, coverage, and mutation on pushes to `main`. The mutation cache comes from an unmutated build. Pull requests restore the base revision’s cache or the most recent available cache for the job and run sccache in read-only mode. Compiler inputs determine cache hits. The jobs still build and run their own tests, and coverage collects fresh profile data in separate directories. On CI those directories use repeatable paths so the compiler cache can reuse the instrumented crates.

- **Mutation testing.** A surviving mutant identifies an assertion or proof the owner needs.

# Mutation testing

A surviving mutant identifies an assertion or proof the owner needs. Each mutant runs the unit and integration tests of its own crate.

On an eligible pull request, the Check workflow tests mutants in the changed crates and every crate that depends on them, including transitive normal, development and build dependencies, plus `xtask`. For example, changing `rules` can change whether tests in `uci` kill an unchanged `uci` mutant. The classifier reads the dependency graph from `cargo metadata` in a clean archive of the trusted base commit.

Dependencies through file reads are absent from Cargo's graph. The `xtask` tests run the glossary, interface and thin-binary checks against the real workspace, so every nonempty scope includes `xtask`. The required [crate source path check](crate-boundaries.md) rejects symlinks under `crates/` and uses rustc's recorded inputs to enforce crate boundaries for compiled sources, including inputs brought in through macros. It also checks common runtime reads built from `CARGO_MANIFEST_DIR`.

Only Rust sources under a crate's `src/`, `tests/`, `benches/` or `examples/`, and the crate's `build.rs`, can select that crate. Other files under `crates/`, including data, trigger full mutation, as do shared inputs in `expectations/` and `test-data/`. A runtime read the checks miss can leave a survivor that only full mutation on `main` or the weekly run exposes. The owner accepted this risk on 2026-11-29.

The workflow uses the same trusted-base and exact test-merge checks as the [prose pilot](prose-ci.md). It classifies both the pull request's contribution and the difference between the tested merge and its base. A rename contributes both paths. Recognized Markdown prose under `docs/` and the root `AGENTS.md`, `CODING_STANDARDS.md` and `README.md` do not add crates to the scope. When both diffs contain only such prose, the required `mutation` job reports success without running mutants.

A full run is required for `Cargo.lock`, either Rust toolchain file, any `Cargo.toml`, `.cargo/`, `expectations/`, `test-data/`, `GLOSSARY.md`, the mutation runner, the mutation classifier, the Check workflow and any path the classifier cannot place. This includes directories under `crates/` without a matching workspace package. An inconclusive classification, missing base classifier, retarget or stack layer also runs the full workspace. Pushes to `main`, the weekly schedule and local `scripts/check-mutants` without arguments always run the whole workspace.

Eight round-robin parts upload their reports. The required `mutation` job checks that successful reports contain every mutant from the unsplit list for the selected scope exactly once. It reconciles surviving mutants against the reviewed equivalents in that scope. Full runs, including the weekly recheck, reconcile the entire registry.

Mutation builds use the `mutation` Cargo profile. It keeps the normal test assertions and the optimization of `rules` and `search` and omits debug information. Each hosted part runs four cargo-mutants workers in separate source copies.

The Check workflow saves separate compiler caches for check and coverage on pushes to `main`. Pull requests restore the base revision's cache or the most recent available cache for the job, and use it in read-only mode. The check job can restore its cache on all PRs. Coverage restores its cache when the prose pilot requires coverage, including PRs that skip mutation but still run coverage. Coverage collects fresh profile data in separate directories at repeatable paths.

## Mutation budget

Measure the mutation budget from the last push or branch update until all required checks are green, including runner queues and report reconciliation. Record the slowest mutation part separately. About 10 minutes for that part leaves headroom before its 15-minute job limit.

Run `scripts/mutation-timing --pr <number>` for the current PR head or `scripts/mutation-timing --run <id>` for a particular Check run. The script uses GitHub's creation time for the first Check run since the PR head last changed as the recorded start of the push or branch update. For a PR opened after its branch was pushed, measurement starts with the opening checks. On `main`, it uses the Check run created by the push. It reports when the last required job finished successfully and how long the slowest part ran. It also reports the wall time from Check run creation to the mutation verdict, including queueing between parts and before reconciliation.

Each mutant's test timeout has a 120-second minimum. This leaves time for a part with several hung mutants to report them within its job limit.

## Why mutation stops at the crate boundary

A change to tests or to a cutoff can leave a mutant alive on an untouched line. A diff-scoped run would omit that mutant even when its crate is in scope. Search-only diff scoping is tracked in [the deferred guardrails](deferred.md) as fisher-5t6.

Use the push-to-green budget to find where time goes, and try scaling the number of parts to the scope (fisher-5gt) before narrowing to the diff. Revisit search-only diff scoping if either condition still holds:

- A search PR cannot keep its slowest mutation part under about 10 minutes with eight parts.
- A full mutation run on `main` exceeds 20 minutes of wall time, from Check run creation through the required `mutation` job's completion.

Keep full mutation on `main` and in the weekly run.

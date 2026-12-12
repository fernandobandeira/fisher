# Mutation testing

A surviving mutant identifies an assertion or proof the owner needs. Nextest runs the unit and integration tests of each mutant's own crate. Its default fail-fast stops scheduling tests after the first failure and lets any running tests finish.

The Check workflow runs mutation when a pull request is opened ready for review, marked ready for review, or updated while ready. An event without an explicit draft flag takes the ready path, including a fork event that omits the flag. Drafts run no mutation parts. A draft Check run reports `mutation deferred (draft)` and leaves the required `mutation` check missing. GitHub can count a skipped job as a passing required check, so the distinct name keeps the draft result from satisfying the gate before the ready run starts.

On an eligible ready pull request, the Check workflow tests mutants in the changed crates and every crate that depends on them, including transitive normal, development and build dependencies, plus `xtask`. For example, changing `rules` can change whether tests in `uci` kill an unchanged `uci` mutant. The classifier reads the dependency graph from `cargo metadata` in a clean archive of the trusted base commit.

Dependencies through file reads are absent from Cargo's graph. The `xtask` tests run the glossary, interface and thin-binary checks against the real workspace, so every nonempty scope includes `xtask`. The required [crate source path check](crate-boundaries.md) rejects symlinks under `crates/` and uses rustc's recorded inputs to enforce crate boundaries for compiled sources, including inputs brought in through macros. It also checks common runtime reads built from `CARGO_MANIFEST_DIR`.

Only Rust sources under a crate's `src/`, `tests/`, `benches/` or `examples/`, and the crate's `build.rs`, can select that crate. Other files under `crates/`, including data, trigger full mutation, as do shared inputs in `expectations/` and `test-data/`. A runtime read the checks miss can leave a survivor that only full mutation on `main` or the weekly run exposes. The owner accepted this risk on 2026-11-29.

The workflow uses the same trusted-base and exact test-merge checks as the [prose pilot](prose-ci.md). It classifies both the pull request's contribution and the difference between the tested merge and its base. A rename contributes both paths. Recognized Markdown prose under `docs/` and the root `AGENTS.md`, `CODING_STANDARDS.md` and `README.md` do not add crates to the scope. When both diffs contain only such prose, the required `mutation` job reports success without running mutants.

A full run is required for `Cargo.lock`, either Rust toolchain file, any `Cargo.toml`, `.cargo/`, `expectations/`, `test-data/`, `GLOSSARY.md`, the mutation runner, the mutation classifier, the Check workflow and any path the classifier cannot place. This includes directories under `crates/` without a matching workspace package. On a ready pull request, an inconclusive classification, missing base classifier, retarget or stack layer also runs the full workspace. Pushes to `main` require a whole-workspace verdict. The weekly schedule and local `scripts/check-mutants` without arguments always run the whole workspace.

Sixteen round-robin parts upload their reports. The required `mutation` job checks that successful reports contain every mutant from the unsplit list for the selected scope exactly once. It reconciles surviving mutants against the reviewed equivalents in that scope. Full runs, including the weekly recheck, reconcile the entire registry.

An equivalent in [the registry](../../.cargo/mutation-gate.json) can list `dependencies` as records with `file`, `function`, and `function_sha256`. Use the repository-relative file and the function name reported by cargo-mutants. Each digest covers the exact source in that function's span, including the body, and the file's module-level `use`, `mod`, `const`, `static` and type alias items, macro invocations and `macro_rules!` definitions, and associated constants and types in module-level `impl` blocks and traits. Associated items contribute their own item spans. This includes item attributes and items in inline modules. The parser includes conditional items such as those marked `#[cfg(test)]` without evaluating their attributes. Reconciliation fails if it cannot read or parse a reviewed file. A changed dependency or one whose span cannot be located uniquely fails the gate, including on scoped runs. Entries without `dependencies` use their enclosing function's digest.

Each listed function must belong to the mutant's crate or to a workspace crate reachable through normal edges in Cargo's resolved dependency graph. Development and build edges give the mutation classifier a wider test scope and cannot make a crate eligible as a proof dependency.

A dependency can instead specify `file` and `file_sha256` to pin an entire file. The gate hashes the exact bytes and rejects a missing, unreadable or changed file.

For example, if a future proof for a function in `crates/search/src/lib.rs` relies on the contents of `EN_PASSANT_SQUARES` in `move_order.rs`, run `shasum -a 256 crates/search/src/move_order.rs` from the repository root. Put the first field of its output in the entry's `dependencies` array as shown below. An edit to the table then makes the proof stale, even when the function and its imports are identical.

```json
{
  "file": "crates/search/src/move_order.rs",
  "file_sha256": "<digest from shasum>"
}
```

Outside the listed spans, a function digest leaves out the following.

- Same-file `struct` and `enum` definitions and their derives.
- Trait implementations selected by type.
- Items in other files, including macro definitions.
- Separate `const fn` bodies.
- `impl` blocks inside function bodies.
- Macro calls inside `impl` or trait blocks, whatever they expand to. For example, `value!(3);` inside an `impl` block might write out an associated constant.
- Trait method signatures.
- Trait method default bodies.
- Attributes on the enclosing `impl` block.

A change to any of these can invalidate the proof while its digest stays the same. If the proof relies on one of them, list the relevant function as a dependency where possible. Otherwise pin the whole defining file with `file_sha256`. Pin the relevant type definitions and implementations when a proof depends on which implementation or associated item is selected.

For example, a proof that relies on the order of `MovePriority` in `ordered_moves` needs the same `move_order.rs` file dependency shown above. Reordering the enum variants can change the derived `Ord` and the sort order while the `ordered_moves` digest stays the same. The file pin makes that edit fail reconciliation.

When a dependency's crate is in scope and the mutant's crate is outside it, reconciliation checks the enclosing function and all listed dependencies using the current source. Only mutants in scope need an outcome from the shards.

Mutation builds use the `mutation` Cargo profile. It keeps the normal test assertions and the optimization of `rules` and `search` and omits debug information. It also disables local Thin LTO, the compiler's optimization across pieces of the same crate. Each hosted part runs four cargo-mutants workers in separate source copies. Nextest uses one test thread per worker locally and in CI. In the hosted four-thread run, a running sibling test hung after the first failure on a tablebase mutant. With one thread, that mutant was caught. Thread count, stopping running tests at the first failure, and test order are measured in fisher-4ypr. The part runner checks for cargo-mutants 27.1.0 and cargo-nextest 0.9.152, the versions installed by the Check workflow. Running mutations requires Python 3.11 or newer to read Cargo configuration.

Local runs accept at most four jobs. With `CI=true`, the workflow controls the job count. Mutation and coverage take the same per-user lock at `/tmp/fisher-heavy-check-<uid>.lock` across worktrees and checkouts. A second run prints that it is waiting and starts its work after the first releases the lock. Do not edit the working tree during a local mutation run because cargo-mutants can copy it for workers after the baseline, and an edit can make a testable mutant appear unviable.

The mutation watchdog samples executables in the private target directory of each cargo-mutants source copy. The runner sets both Cargo's target and build directories to that copy's `target`. It also samples descendants such as Cargo and rustc that run from the toolchain. Target executables remain covered when they detach. The watchdog samples every 100 ms using physical footprint on macOS and resident memory plus swap on Linux. It sends SIGKILL to processes over 2 GiB and to the largest process when combined memory exceeds half of physical RAM. Each kill is printed and recorded in `memory-kills.log` beside `mutants.out`. Parts upload the log with their reports even after a failed mutation step. A hard job timeout uploads nothing. An empty file means zero kills. A missing file means the upload is incomplete. The reconciliation summary counts watchdog kills per crate and names caught mutants whose only test failures were watchdog kills. Nextest forwards Cargo's artifact records to the scenario log. A kill counts as a test failure only after a successful baseline and when those records identify the executable as a test.

The gate stops a mutant's tests at the first failure, so a watchdog kill on a caught mutant is usually its only failure and the summary names it. A kill-only catch shows that the mutant caused a test to exceed the memory limit. Apply the mutation diff and rerun the test from the scenario log while deciding whether to add an assertion that catches the change. The verdict stands while the owner considers that assertion.

The runner requires direct test launches. It rejects Cargo target runners in the environment and Cargo configuration before starting work, including runners configured only for inactive targets. It rejects a report if nextest detects a runner. It clears inherited `NEXTEST_*` settings, skips the user nextest configuration, ignores the default test filter, disables retries, and requires tests to run. Changes to the workspace's `.config/nextest.toml` require a `Guard-Change:` line.

The mutation runner accepts only exact-test priority overrides in `.config/nextest.toml`. Higher priorities run sooner across a crate's test binaries. Nextest 0.9.152 orders equal priorities by binary ID and then test name. Tests without overrides have priority zero. A surviving mutant still runs its crate's full test set, and `scripts/check` checks each priority's test name against the compiled binary.

An order can turn a catch into a timeout if a test that hangs under the mutant moves ahead of its catching test. The mutation gate fails the run on that timeout. An override that names a missing binary makes nextest fail every part, and `scripts/check` fails the name check. Changing the protected priority file requires a `Guard-Change:` line and triggers a full mutation run. After regenerating, replay each timed-out mutant from the sample with the new order, one test thread and default fail-fast. Record the first failing test and any earlier suspect. Check any suspect that precedes a known catch in default order with priorities disabled. Open a pull request and compare its full run's verdicts with main's, including timeout counts per crate.

Rebuild the checked-in list from the committed failures, baseline timings and the priorities at the comparison revision on main. Save that reference before generating the new file.

```sh
git show 6da57f6:.config/nextest.toml > current-priorities.toml
scripts/mutation_order.py --failures .config/nextest-failures.json --baseline .config/nextest-timings.tsv \
    --current current-priorities.toml > regenerated-priorities.toml
```

Regenerate from a fresh sample when changes to the tests make the order less effective. With an older list, surviving mutants still run all tests, but catches can take longer. The timeout and missing-binary failures above also apply.

To prepare the failure input from a hosted run, download its `mutation-part-*` artifacts. At the sampled source revision, list the whole workspace's mutants without splitting into parts. Then run the extractor with those two inputs.

```sh
cargo mutants --workspace --no-config --annotations=none --list --json > whole-mutants.json
scripts/mutation_order.py --reports downloaded-parts --mutants whole-mutants.json > .config/nextest-failures.json
```

The extractor requires all 16 finished parts. It compares each part's outcomes with its own mutant list and checks that the combined lists contain every mutant in the whole run exactly once. Both commands print the sample's test execution mode. The committed sample comes from nextest run [47205707653](https://github.com/fernandobandeira/fisher/actions/runs/47205707653) on `c08e287`, with `--no-fail-fast` and `--status-level=pass`. The extractor checks that a completed nextest test phase reports every test from the crate's baseline and that the results agree with its summary. A timeout verdict must have a timeout status in its final phase. It excludes partial suites from the catch counts used to estimate speed.

For each nextest test phase that timed out, the extractor records every test that genuinely finished, its elapsed time and whether it failed. Tests that reached 20 seconds, had a slow status or received a cancellation signal remain hang suspects. Cancellation times are excluded from modeled test durations. Re-extract the part reports if a saved nextest sample lacks this evidence. The generator gives suspects default priority and promotes only tests observed to finish promptly until a known prompt catch for that mutant is placed. It ranks those early slots by catches per second across outstanding timed-out mutants, breaking ties using the complete suites. The entire selected order requires a known catch before any unobserved or suspect test for each timeout. The local replays also cover tests the sample never started.

For a fresh sample, use a full run with `--no-fail-fast` on `cargo test` or `cargo nextest run` so tests in every binary can report failures. Keep libtest's own `--fail-fast` disabled. Legacy Cargo reports with the default cargo-level stop contain the failures from the first failing binary only. The extractor rejects libtest `--fail-fast` after Cargo's `--` separator and nextest runs that stop at the first failed test.

Take the next sample with one test thread per worker if its cost allows. The four-thread sample inflated baseline tests of at least 50 ms by roughly two to three times in most crates. Keeping four workers per part, the same sample is estimated at about 512 runner-minutes and 46 minutes for the slowest part with serial tests. This divides each crate's longer test durations by its median observed baseline inflation, leaves shorter tests and timeout budgets alone, and uses the observed build costs. Charging the original durations instead gives 990 runner-minutes and 84 minutes for the slowest part. These are estimates for budgeting a draft sample. The four-thread sample measured 487 runner-minutes and 37 minutes for its slowest part.

For fresh baseline timings, capture a nextest workspace baseline from the same source with one test thread and `--status-level=pass --final-status-level=none --color=never` under the `mutation` Cargo profile. Supply the log as `--baseline` and use `--save-timings .config/nextest-timings.tsv` to archive its measurements. Duration vectors give elapsed milliseconds by ascending crate test ID. The generator uses measured durations as recorded. A missing duration uses the baseline time with a 50 ms floor. The fallback is a cost estimate only. It does not verify that an unobserved test finishes under a timed-out mutant.

Once the generator has placed known catches for timed-out mutants, it ranks by additional mutants caught per second charged across the remaining mutants, including tests that pass. The model sums each mutant's own timings through its first observed failure, including the timed-out mutants with observed failures. It compares each crate's proposed order with default order and with the priority file passed as `--current`. For a new regeneration, use the priority file from the main revision being replaced. The generator keeps the current priorities when the candidate gives no strict gain, unless only the candidate has verified catches for every timeout. The selected order must have a verified catch for every timeout. `--omit-test BINARY TEST` drops the named override from the candidate and allows that entry to be absent from the new baseline. The generator rejects the result if it keeps a current order that still contains the omitted override. If the selected order retains the override, delete it from the file passed as `--current`. Follow the error for each flag when rerunning. Keep `--omit-test` if the candidate ranks that test. Remove the flag if the override came only from the reference file. An unmatched-omission error identifies which flags to remove.

The runner validates nextest's phase results before accepting a part's report. A caught mutant requires nextest's test-failure exit and a failed test without an execution error, leak, or flaky failure. A surviving mutant must run as many tests as its own crate ran in the baseline. An unviable mutant requires an error-level rustc diagnostic from the mutant's local crate with a primary span in the mutated file. An error code is optional. A truly unviable mutant without a primary span in the mutated file fails its part. Apply the mutation diff and rerun the build command from its log, then reshape the code or use the reproduction to change the mutation gate in a reviewed pull request. An internal compiler error, reported signal termination, or error without a source span fails the part even when another diagnostic supplies a qualifying span. The same veto applies when the error code is exactly one of E0460–E0464, E0514 or E0786, or rustc reports that an extern location does not exist. Input-read diagnostics veto the verdict when rustc reports E0583, says it couldn't read a file or that the file wasn't UTF-8, or names a backticked `.rs` path in an uncoded error. If rustc crashes, the failure names the mutant and directs you to reproduce it locally and inspect its log. The part fails if the baseline fails, the watchdog kills a compiler or launcher, or nextest reports an unexpected error or cancels for a reason other than a test failure.

Children inherit the lock. On SIGHUP or SIGTERM the wrapper drains the active workload. The mutation supervisor also drains the workload if the wrapper is SIGKILLed. If the coverage wrapper is SIGKILLed, its workload retains the lock until it exits.

The Check workflow saves separate compiler caches for check and coverage on pushes to `main`. Pull requests restore the base revision's cache or the most recent available cache for the job, and use it in read-only mode. The check job can restore its cache on all PRs. Coverage restores its cache when the prose pilot requires coverage, including PRs that skip mutation but still run coverage. Coverage collects fresh profile data in separate directories at repeatable paths.

## Check the mutation configuration and proofs

Run `scripts/check-mutants --check-proofs` from the repository root. It requires Python 3.11 or newer and the same pinned cargo-mutants and cargo-nextest versions as a local mutation run. It checks the Cargo mutation profile, runner configuration, nextest priority settings and the reviewed registry.

The workspace's `Cargo.toml` must declare `[profile.mutation]` with `inherits = "dev"`, integer `debug = 0` and `lto = "off"`, plus package overrides for `rules` and `search` containing integer `opt-level = 3` each. Extra settings within the declared profile fail the check. This checks the manifest declaration. Effective build settings also depend on the inherited profile, Cargo configuration files and environment overrides.

The command lists the whole workspace using the mutation runner's selection. Each reviewed equivalent must match exactly one listed mutant by file, function, replacement and changed lines. The enclosing function and each declared proof dependency must still resolve to the recorded digest, including module bindings for function dependencies and the full contents of pinned files. A malformed registry, empty workspace inventory, unresolved source, missing or ambiguous match, or changed digest makes the command exit nonzero.

This mode lists candidates without running mutants and writes no mutation reports. To obtain a mutation verdict, run `scripts/check-mutants` without arguments. Run `scripts/check-mutants --self-test` to exercise the proof checks and mutation runner fixtures. On Python 3.9 and 3.10, the self-test reports that it skips the `--check-proofs` fixture and runs the other fixtures.

## Local run on changed lines

Run `scripts/check-mutants --diff <base>` while iterating on a draft. Use the pull request's merge base with its target to select its changes. The script compares the base commit with the working tree, including committed, staged and unstaged tracked changes. Stage new files to include them. The runner gives cargo-mutants' `--in-diff` only added lines on the working-tree side of the patch. It selects mutants whose spans touch those lines, including whitespace changes. A rename treats the destination as added. A deletion by itself has no destination lines, and edits confined to tests select no mutants.

The run validates the baseline and mutant outcomes using the same checks as a mutation part. It reports survivors and timeouts and exits nonzero if it finds either. It gives no verdict for the mutation gate and ignores reviewed equivalents and outdated proofs. Use `scripts/check-mutants --scope <crate>` for a local crate run that reconciles its reviewed equivalents and checks proof dependencies. CI rejects `--diff`, and the option cannot be combined with testing a part or reconciling part reports.

## Reusing a verdict on `main`

GitHub tests a pull request by combining its head and base in a temporary merge commit. Squash merging creates a new commit on `main`. The lookup checks out the tip from before the push and runs that tip's decision script. It requires a one-commit fast-forward whose parent was that tip. Git reconstructs the final PR head's merge into the previous tip and compares the result with the landed tree. The first push that adds the decision, a force-push, a multi-commit push, a merge tested behind `main`, or a push changing the Check workflow or decision script runs full mutation. An ordinary fast-forward that restores an old squash commit after its parent was restored can reuse the original verified full verdict for that exact commit and tree. Other direct pushes run full mutation.

The lookup uses its workflow `GITHUB_TOKEN` with the same `contents: read` permission as Check. A complete lookup makes four GitHub API requests before any retries, for the commit's PR association, PRs sharing the branch, Check runs for the head, and jobs for the selected attempt. GitHub API responses identify the merged PR, its final head, the newest Check run on that head and a successful whole-workspace reconciliation step in the required `mutation` job. A branch and head shared by multiple PRs is ambiguous. A crate-scoped run has a separate reconciliation step. Prose-only skips lack a successful full step. Drafts report only `mutation deferred (draft)`, which cannot supply a verdict. GitHub evaluates the event ref and SHA in the full step's display name. The workflow pins the parts and gate checkouts to that SHA. The lookup reads the name from GitHub's structured job metadata, requires a successful checkout, fetches the identified commit and checks its parents and tree with Git. Failed or superseded runs, PR reruns, unreachable Git objects, incomplete API responses and lookup errors all select full mutation. A request that gets a 5xx retries once after one second, within the lookup's existing 90-second budget. A 4xx ends the lookup. The lookup job is optional. Its failure does not turn a passing Check run red.

Changes to the mutation runner, classifier, test order, registry and other test inputs can reuse a passing full result because those files are in the compared trees. Reuse assumes mutation behaves the same for the same files on a ready PR and a push.

- **What the check catches.** `scripts/check` checks literal GitHub event-context references in the workflow environment, classification and mutation job keys and steps, scripts they invoke and their local Python imports, workspace Rust files, the root and member Cargo manifests, and selected Cargo and nextest TOML files. It recognizes names such as `GITHUB_EVENT_NAME`, `GITHUB_ACTOR`, `github.actor`, and `GITHUB_TRIGGERING_ACTOR`, and the literal `_github_workflow/event.json` path. The allow-list covers scope classification, draft routing and naming, the weekly job limit, checkout and reconciliation identity, and the push-only summary.
- **What it misses.** It cannot see computed names or paths, environment enumeration, an indirect read of the event payload, a proxy such as `needs.classify`, code outside the files and imports it scans, or behavior inferred from Git state such as a second parent. It does not prove runtime independence.
- **What guard review covers.** Changes to protected paths such as the workflows, runner and helper scripts, root `Cargo.toml`, files under `.cargo/`, and `.config/nextest.toml` require a `Guard-Change:` line and owner review. The [protected-path list](../../.githooks/protected-paths) defines the exact boundary. Most crate sources, tests and member manifests receive ordinary PR review.
- **The weekly backstop.** The weekly run tests every mutant on `main` without reuse. It can expose event-dependent behavior that the literal check and review missed.

The push gate adds one line to the run summary with the source run, tested commit and tree on reuse, or the reason it selected full mutation. `check` and `coverage` still test the landed commit and save their caches. The weekly schedule runs fresh full mutation.

A local dry run can add unreferenced objects by fetching exact commits and reconstructing their merge tree. It leaves the repository and its worktrees otherwise unchanged, including refs, configuration, history depth and `FETCH_HEAD`.

To audit the first reuse, download the source PR's `mutation-part-*` artifacts before their seven-day retention ends. With write access, open the original push's Check run and choose **Re-run all jobs**. The lookup runs only on attempt 1. Re-running only the `mutation` job repeats the reuse. Re-running all jobs tests the original pushed commit in full and uploads fresh part reports under the push run. Investigate differing mutant outcomes. A timeout or watchdog kill in either run is a reason to repeat the fresh run before drawing a conclusion about reuse. Record the run IDs and landed SHA with the comparison.

## Push-to-green measure

Measure push-to-green from the later of marking ready and the last push or branch update until all required checks first pass for that head in the current ready period. This includes runner queues and report reconciliation. Pushes to `main` use the last push. Check run creation starts the separate mutation wall time. Record the slowest mutation part separately. Aim for about 10 minutes for that part. The whole job for each mutation part has a limit of 25 minutes on pull requests and pushes to `main`, and 60 minutes on the weekly schedule.

Run `scripts/mutation-timing --pr <number>` for the current PR head or `scripts/mutation-timing --run <id>` for a particular Check run. The script starts at GitHub's recorded branch activity for the ref and head. It labels the workflow creation timestamp as a fallback when branch activity is unavailable. Later runs from edits or retargets leave the first green time for that head and ready period intact. A new readiness transition starts a new period even on the same head. PRs into `main` require `check`, `mutation`, `coverage` and `guard-change`. Layers targeting another branch require the first three for this measure. A pending result exits with status 3. A finished draft reports deferred with status 4. The script also reports the slowest completed part and wall time from Check run creation to the mutation verdict for the selected run. It labels reused verdicts separately and gives the source run from the required job's reporting step.

Each mutant's test timeout has a 120-second minimum. This leaves time for a part with several hung mutants to report them within its job limit.

## Why mutation stops at the crate boundary

A change to tests or to a cutoff can leave a mutant alive on an untouched line. A diff-scoped run would omit that mutant even when its crate is in scope. Search-only diff scoping is tracked in [the deferred guardrails](deferred.md) as fisher-5t6.

Use the push-to-green measure to find where time goes, and try scaling the number of parts to the scope (fisher-5gt) before narrowing to the diff. Revisit search-only diff scoping if either condition still holds:

- A search PR cannot keep its slowest mutation part under about 10 minutes with sixteen parts.
- The median wall time of the last five full mutation runs on `main` exceeds 20 minutes, measured from each Check run's creation through the required `mutation` job's completion. Exclude runs marked as reused by `scripts/mutation-timing`.

Keep a whole-workspace verdict on `main` and a fresh full mutation run in the weekly schedule.

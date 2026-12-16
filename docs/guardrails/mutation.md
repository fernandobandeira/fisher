# Mutation testing

A surviving mutant identifies an assertion or proof the owner needs. Nextest runs the unit and integration tests of each mutant's own crate. Its default fail-fast stops scheduling tests after the first failure and lets any running tests finish.

The Check workflow runs the mutation runner's self-test and [proof check](#check-the-mutation-configuration-and-proofs) on every ready pull request, including prose-only changes, and on every push to `main`. The required `mutation` job uses the event's test merge commit for a pull request and the pushed commit for a push. A pull request event without an explicit draft flag takes the ready path. An explicit draft reports `mutation deferred (draft)`. GitHub can count a skipped job as passing, so the deferral and full-workspace jobs have names distinct from the required check.

Full workspace mutation runs on the latest `main` selected by GitHub each day at 07:17 UTC and on manual dispatch from `main`. On Mondays the same scheduled run also runs the weekly Check jobs. Each full run starts sixteen round-robin parts with a 60-minute job limit per part. The `mutation (full workspace)` job requires the parts to succeed and verifies that their reports contain every mutant from the unsplit workspace list exactly once. It checks survivors and rechecks every reviewed equivalent. Intermediate revisions can escape full mutation if they land and are replaced between samples.

An equivalent in [the registry](../../.cargo/mutation-gate.json) can list `dependencies` as records with `file`, `function`, and `function_sha256`. Use the repository-relative file and the function name reported by cargo-mutants. Each digest covers the exact source in that function's span, including the body, and the file's module-level `use`, `mod`, `const`, `static` and type alias items, macro invocations and `macro_rules!` definitions, and associated constants and types in module-level `impl` blocks and traits. Associated items contribute their own item spans. This includes item attributes and items in inline modules. The parser includes conditional items such as those marked `#[cfg(test)]` without evaluating their attributes. Reconciliation fails if it cannot read or parse a reviewed file. A changed dependency or one whose span cannot be located uniquely fails the gate, including on scoped runs. Entries without `dependencies` use their enclosing function's digest.

Each listed function must belong to the mutant's crate or to a workspace crate reachable through normal dependency edges in Cargo's resolved graph.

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

Local runs accept at most four jobs. With `CI=true`, the workflow controls the job count. Mutation and coverage take the same per-user lock at `/tmp/fisher-heavy-check-<uid>.lock` across worktrees and checkouts. A second run prints that it is waiting and starts its work after the first releases the lock.

Once a local mutation run holds the lock, it copies the checkout to a `.fisher-mutation-sources-*` directory beside it, before it selects changed lines or runs the baseline. That copy is the source for the baseline, every worker and proof reconciliation. The copy holds the files as they are on disk, including untracked and ignored files, and leaves out version-control directories, the top-level `target`, `mutants.out` and `mutants.out.old`. The runner keeps symbolic links. When a link resolves to a file in the checkout, the runner points it at the corresponding path in the copy. When a link reaches a file outside the checkout by way of another link in the checkout, workers read the destination it had when the copy was made, even if that checkout link is retargeted afterwards. When a link's target in the checkout is absent as the copy is made, it stays absent for workers even if the checkout gains that file later. A link to an excluded file can be broken in the copy. Everything outside the checkout stays outside the copy. Workers read those inputs as they are during the run. If a worker follows a link to an outside directory and continues below it, the path can lead back into the live checkout. This happens when the directory contains the checkout or holds a link back into it. If an access error stops the runner from establishing where a link leads, the run can fail.

The run then prints `Local mutation source revision:` with the commit at `HEAD`, `Mutation diff base:` when given `--diff`, and `Working changes tested:`. The listing shows each tracked path that Git reports as different from that commit after its Git status letter and each untracked or ignored file in the copy after `?`. It also shows the assume-unchanged and skip-worktree index flags, with each flag followed by the quoted path. It prints `none` only when there are no rows. Git can omit edits to flagged paths from its diff, and a flag row alone does not show that the file changed. The `--diff` option still selects the lines Git reports as changed. An edit in the checkout after that output does not change the files in the copy. The copy is made one file at a time, and a change made meanwhile can be captured in part. Do not edit, stage or commit in the checkout between the `Mutation scope:` line and that output. A run still waiting for the lock has copied nothing and tests the checkout as it is when its turn comes. The runner deletes the copy when the run finishes and writes reports to the checkout's `target/mutation` or the `--output` directory. A run stopped by SIGKILL can leave its copy behind.

The runner makes no copy when `CI` is non-empty and neither `0` nor `false`, or when `GITHUB_ACTIONS` is `true`, as in hosted runs, which start from a clean checkout. Do not edit the tree during a local run with either variable set, because cargo-mutants then copies the checkout for its later workers after the baseline.

The mutation watchdog samples executables in the private target directory of each cargo-mutants source copy. The runner sets both Cargo's target and build directories to that copy's `target`. It also samples descendants such as Cargo and rustc that run from the toolchain. Target executables remain covered when they detach. The watchdog samples every 100 ms using physical footprint on macOS and resident memory plus swap on Linux. It sends SIGKILL to processes over 2 GiB and to the largest process when combined memory exceeds half of physical RAM. Each kill is printed and recorded in `memory-kills.log` beside `mutants.out`. The watchdog creates the log empty before cargo-mutants starts, and a part uploads it with its report even after a failed mutation step. A part that fails before the watchdog starts has no log. Its job prints `The mutation part failed before the watchdog started.`, adds no failure of its own, and uploads any report files outside hidden paths. A mutation step that succeeds without a log fails the job. Cancellation or a hard job timeout uploads nothing. An empty log means the watchdog started and killed nothing. A missing log means the watchdog never started or the upload is incomplete. It never means zero kills, and reconciliation rejects a part without one. A failed part's upload is for diagnosis. The full run fails without reconciling, so it gives no verdict.

The reconciliation summary counts every log line in `Total` and in exactly one of three other counts. None of them changes a mutant's verdict. `Charged to mutants` counts kills of tests in a mutant's own crate. The summary lists them by crate and mutant and labels caught mutants whose only test failures were watchdog kills. Nextest forwards Cargo's artifact records to the scenario log. A kill counts as a test failure only after a successful baseline and when those records identify the executable as a test.

`During baseline` counts kills of unmutated code. Either the watchdog had not yet seen the baseline succeed, or the test executable belongs to the baseline's log. No mutant caused the kill, so no assertion is missing. A kill before the baseline succeeds also fails its part with `Mutation watchdog killed a process before baseline success`, and the full run then builds no summary. In both cases, find the record in the uploaded `memory-kills.log` files. It names the executable and whether the per-process or the combined limit was exceeded. Run that executable's tests on the sampled commit without a mutation. If one exceeds the per-process limit, reduce its memory use. Otherwise start a fresh full run.

`Not attributable` counts lines the summary can charge to neither a mutant nor the baseline. It prints each one with its part. Either the line is not a well-formed kill record, or it names no scenario log from the part's outcomes, or that log's artifact records do not identify the executable as a test of the mutant's crate. A well-formed record names the executable and any scenario log. Open that log in the part's artifact to see what was running. Any other line means the log is damaged or the watchdog and the summary disagree about its format. In each case the guard cannot explain a kill, so file a ticket with the printed line.

The gate stops a mutant's tests at the first failure, so a watchdog kill on a caught mutant is usually its only failure and the summary names it. A kill-only catch shows that the mutant caused a test to exceed the memory limit. Apply the mutation diff and rerun the test from the scenario log while deciding whether to add an assertion that catches the change. The verdict stands while the owner considers that assertion.

The runner requires direct test launches. It rejects Cargo target runners in the environment and Cargo configuration before starting work, including runners configured only for inactive targets. It rejects a report if nextest detects a runner. It clears inherited `NEXTEST_*` settings, skips the user nextest configuration, ignores the default test filter, disables retries, and requires tests to run. Changes to the workspace's `.config/nextest.toml` require a `Guard-Change:` line.

The mutation runner accepts only exact-test priority overrides in `.config/nextest.toml`. Higher priorities run sooner across a crate's test binaries. Nextest 0.9.152 orders equal priorities by binary ID and then test name. Tests without overrides have priority zero. A surviving mutant still runs its crate's full test set, and `scripts/check` checks each priority's test name against the compiled binary.

An order can turn a catch into a timeout if a test that hangs under the mutant moves ahead of its catching test. The mutation gate fails the run on that timeout. An override that names a missing binary makes nextest fail every part, and `scripts/check` fails the name check. Changing the protected priority file requires a `Guard-Change:` line. After regenerating, replay each timed-out mutant from the sample with the new order, one test thread and default fail-fast. Record the first failing test and any earlier suspect. Check any suspect that precedes a known catch in default order with priorities disabled. Compare complete full runs from before and after the priority change, including timeout counts per crate.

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

Children inherit the lock. When the wrapper returns normally after successful cleanup, it releases the lock even if a detached process still has a copy. A failed test alone does not prevent release. If cleanup fails, the wrapper exits through an exception, or a signal kills a coverage launcher, the wrapper leaves the lock in place. A compiler in another process group can outlive that launcher and keep the next run waiting until it closes its inherited descriptor. The lock is released when the last copy closes. The signal rule covers that launcher alone. If a signal instead kills a process the launcher started and the launcher then exits by itself, the wrapper releases the lock as on any normal return. In a constructed Linux coverage test, the next run then started while a stand-in for such a compiler was still running. If the Linux coverage supervisor dies before confirming cleanup, the workload can outlive it and any remaining holders retain the lock. The wrapper reports which workload lacks confirmation, including when it also reports an accepted stop. A launcher status from a Linux coverage supervisor requires cleanup confirmation. An unconfirmed supervisor's exit does not establish a Cargo failure.

On SIGHUP or SIGTERM the wrapper records the stop and drains the active workload. It checks for a stop after setup immediately before each launch. A stop accepted while temporary handlers are being restored still reaches the caller. A mutation wrapper forwards the stop from its wait loop and waits for the supervisor to exit. The mutation supervisor also drains the workload if the wrapper is SIGKILLed. If the coverage wrapper is SIGKILLed, its workload retains the lock until it exits. SIGKILL gives the process it hits no chance to clean up, so stop a run with SIGTERM or SIGHUP. If another run is waiting, check which process holds the lock. Let a live compiler finish. Stop a leftover process only after confirming it belongs to the ended run. Do not delete the lock file. A later run would lock a new file and start beside that process.

Cleanup stops the processes in a workload's process group and those still descended from its launcher. It finds any other process only if its executable is inside the run's private build directory: the `target` of a cargo-mutants source copy, or a crate's directory under `target/coverage-*` or the `--artifacts` path. Executables elsewhere do not match, including the rest of the checkout's `target` and a configured `CARGO_TARGET_DIR`.

On Linux, the mutation supervisor and a separate supervisor for each coverage workload adopt the processes their workload orphans, so a detached process still traces back to its workload. Cleanup stops it, and the mutation watchdog samples it, only if it does. An independent process does not, nor does a process of an overlapping coverage workload. Both are left alone, even when they run from the same private build directory. The sampler reads the thread-group leader's state. When Linux reports that leader as exited while another thread is still running, the sampler excludes the process from its live set and can still identify its live descendants. In the independent Linux replay at `0c920f1b` (`fisher-fu7x`), an ordinary run released the lock while such a helper was still running, including when the helper stayed in the launcher's group and no member was reported live. With the direct launcher in that state, the guard could keep waiting with the lock held after SIGTERM until the remaining thread exited. The Linux sampler and cleanup still permit both outcomes under those conditions.

On macOS the scripts cannot tell who started a process outside the group and the launcher's descendants, so every executable inside a private build directory matches. An independent, detached process running from a private build directory may still be stopped with SIGKILL, and the mutation watchdog counts its memory. If an executable path is unreadable, cleanup can stop the known group and identifiable workers, but cannot identify a detached process by that path. A failed lookup can therefore leave an inherited holder and keep a later run waiting.

Do not start your own programs from a private build directory during a mutation or coverage run. Do not leave a detached process behind in a test. Cleanup cannot find one whose executable is elsewhere. It can outlive the run and keep the lock if it inherited the descriptor and the wrapper did not release it.

The Check workflow saves separate compiler caches for check and coverage on pushes to `main`. Pull requests restore the base revision's cache or the most recent available cache for the job, and use it in read-only mode. The check job can restore its cache on all PRs. Coverage restores its cache when the prose pilot requires coverage. Coverage collects fresh profile data in separate directories at repeatable paths.

## Check the mutation configuration and proofs

Run `scripts/check-mutants --check-proofs` from the repository root. It requires Python 3.11 or newer and the same pinned cargo-mutants and cargo-nextest versions as a local mutation run. It checks the Cargo mutation profile, runner configuration, nextest priority settings and the reviewed registry.

The workspace's `Cargo.toml` must declare `[profile.mutation]` with `inherits = "dev"`, integer `debug = 0` and `lto = "off"`, plus package overrides for `rules` and `search` containing integer `opt-level = 3` each. Extra settings within the declared profile fail the check. This checks the manifest declaration. Effective build settings also depend on the inherited profile, Cargo configuration files and environment overrides.

The command lists the whole workspace using the mutation runner's selection. Each reviewed equivalent must match exactly one listed mutant by file, function, replacement and changed lines. The enclosing function and each declared proof dependency must still resolve to the recorded digest, including module bindings for function dependencies and the full contents of pinned files. A malformed registry, empty workspace inventory, unresolved source, missing or ambiguous match, or changed digest makes the command exit nonzero.

This mode lists candidates without running mutants and writes no mutation reports. To obtain a mutation verdict, run `scripts/check-mutants` without arguments. Run `scripts/check-mutants --self-test` to exercise the proof checks and mutation runner fixtures. On Python 3.9 and 3.10, the self-test reports that it skips the `--check-proofs` fixture and runs the other fixtures.

The [event-context check](../../scripts/check-mutation-event) allows direct GitHub event references for routing, naming and checkout identity. It scans the workflow's mutation jobs, their scripts and local Python imports, and workspace Rust and Cargo inputs. Guard review also checks for indirect use of event data.

## Local run on changed lines

Run `scripts/check-mutants --diff <base>` while iterating on a draft. Use the pull request's merge base with its target to select its changes. The script compares the base commit with the working tree, including committed, staged and unstaged tracked changes. Stage new files to include them. The runner gives cargo-mutants' `--in-diff` only added lines on the working-tree side of the patch. It selects mutants whose spans touch those lines, including whitespace changes. A rename treats the destination as added. A deletion by itself has no destination lines, and edits confined to tests select no mutants.

The run validates the baseline and mutant outcomes using the same checks as a mutation part. It reports survivors and timeouts and exits nonzero if it finds either. It gives no verdict for the mutation gate and ignores reviewed equivalents and outdated proofs. Use `scripts/check-mutants --scope <crate>` for a local crate run that reconciles its reviewed equivalents and checks proof dependencies. CI rejects `--diff`, and the option cannot be combined with testing a part or reconciling part reports.

## Check the full run or start a fresh one

In GitHub, open **Actions → Check** and inspect the latest scheduled run on `main`. Compare its date to the daily schedule and open the jobs for that run. With the CLI, find the run ID and sampled commit with:

```sh
gh run list --workflow check.yml --branch main --event schedule --limit 1 \
  --json databaseId,createdAt,headSha,status,conclusion,url
gh run view <run-id> --json headSha,status,conclusion,jobs,url
```

Full mutation passes when all sixteen numbered parts and `mutation (full workspace)` succeed for the sampled commit. The reconciliation step identifies the tested ref and commit. On Monday, inspect the full mutation job's result separately from the weekly check and coverage results. Missing, queued, cancelled, timed-out or incomplete evidence leaves the result unknown. Continue ordinary work and retry manually as needed. For a confirmed mutation finding, fix it before unrelated work and run full mutation again.

To start a fresh run in GitHub, open **Actions → Check → Run workflow**, choose the `main` branch, and select **Run workflow**. With the CLI:

```sh
gh workflow run check.yml --ref main
gh run list --workflow check.yml --branch main --event workflow_dispatch --limit 1 \
  --json databaseId,createdAt,headSha,status,conclusion,url
```

Open the new run and confirm its commit and jobs with the same status command. A fresh dispatch samples the current `main`. A rerun uses the original run's commit. Scheduled and manual full runs share one concurrency group so their parts cannot overlap.

## Push-to-green measure

Measure push-to-green from the later of marking ready and the last push or branch update until all required checks first pass for that head in the current ready period. Include runner queues. For pushes to `main`, use the last push. Run `scripts/mutation-timing --pr <number>` for the current PR head or `scripts/mutation-timing --run <id>` for a specific PR or push Check run. It uses the recorded branch activity and labels the workflow creation time as a fallback. Edits and retargets preserve the first green time within the same ready period. A new readiness transition starts a new period. Time full mutation separately from scheduled or manual Check run creation through `mutation (full workspace)`, and record the slowest numbered part.

Each mutant's test timeout has a 120-second minimum. This leaves time for a part with several hung mutants to report them within its job limit.

## Why local mutation can cover a whole crate

A change to a test or to a cutoff can leave a mutant alive on an untouched line. A local run on changed lines omits it. Use the crate scope or the whole workspace to test untouched lines too. Within that scope, each mutant is tested by the unit and integration tests of its own crate.

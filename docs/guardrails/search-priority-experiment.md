# Bounded search mutation priorities

`fisher-87qu` compares the existing nextest test order with limits of 8 and 48 exact search test priorities. An experiment may change a test's place in the queue. Every regular unit and integration test remains eligible and the mutation runner still stops at the first failure.

## Model

The archived full nextest sample completed every test for 403 caught search mutants across 189 source lines, with zero search timeouts. Replay charges each mutant's measured test times through its first modeled failure. Five SHA-256 folds group alternative replacements at the same file and source line. Each fold ranks tests using the other four folds by additional catches per second across mutants still pending. The deployed reference priorities were originally learned from the historical sample. The holdout applies to candidate ranking and selection by source line. [Archived sample from #255](https://github.com/fernandobandeira/fisher/actions/runs/47205707653)

The exploratory 48-slot order puts the production stack-overflow test `search tests::transposition_table::table_size::a_table_of_n_mib_reserves_its_whole_clusters` first, exactly once within the 48 slots. Every other selected test keeps its relative rank. Insertion drops the last ranked test only if the cap would be exceeded. In each fold and in full training, replay compares the resulting constrained order with the reference on training cases. A tie or loss uses the reference. The eight-slot ranking and its training rule are the same as in the original experiment. All other search tests in a candidate order run at default priority in nextest's binary-ID and test-name order.

| Sample and calculation | Reference (s) | Eight (s) | Original 48, rejected (s) | Constrained 48 (s) |
|---|---:|---:|---:|---:|
| Historical names and priorities, five-fold held-out | 14,429.716 | 14,429.716 | 5,736.807 | 5,422.378 |
| Historical names and priorities, full training | 14,429.716 | 14,429.716 | 2,458.339 | 2,531.507 |
| Current names and priorities, five-fold held-out | 14,485.647 | 14,485.647 | 6,182.788 | 5,955.524 |
| Current names and priorities, full training | 14,485.647 | 14,485.647 | 2,250.872 | 2,323.952 |

The current-name model uses the #255 outcomes and timings for the 235 names that match the 306 regular tests in #305. All 403 caught mutants retain a matching failure. The model covers those tests and catches. Builds, uncaught mutants and the 71 tests without timings are outside its scope. The eight-slot order kept the reference in every fold and in full training for both models. The constrained order won on each training split. Its held-out cost rose in four folds and fell in fold 2 compared with the original 48. In that fold the historical order had 48 ranked tests and lost its last test. The current-name order had 47 ranked tests and used the open slot. In full current-name training the overflow test moved from 46 to 1 without changing the selected set. The full-training costs are in-sample.

Preparation saves the rejected configuration as `original-forty-eight.toml` for comparison. The three runnable arms are baseline, forty-eight (constrained) and eight (a byte-for-byte repeat of the baseline). Preparation fails before writing configs if full training selects a different eight-slot order or the constrained order fails to beat the baseline.

Run the historical replay and match the test names against #305 while the hosted artifacts are available.

```sh
scratch=$(mktemp -d)
git show 779f9506:.config/nextest.toml > "$scratch/historical.toml"
python3 -B scripts/search_mutation_priority.py replay "$scratch/historical.toml"
gh run download 48299280204 --pattern 'mutation-part-*' --dir "$scratch/305"
python3 -B scripts/search_mutation_priority.py recent "$scratch/305" > "$scratch/current.json"
python3 -B scripts/search_mutation_priority.py prepare "$scratch/orders" --inventory "$scratch/current.json"
python3 -B scripts/search_mutation_priority.py recent "$scratch/305" --prepared "$scratch/orders"
```

## Recent evidence

In the reports below, replacing multiplication with division in `TranspositionTable::cluster_start` failed on the 258th of 306 tests at `tests::transposition_table::a_table_built_for_n_entries_holds_n`.

| Hosted report | Time of the failing test | Test phase |
|---|---:|---:|
| [#303, part 15](https://github.com/fernandobandeira/fisher/actions/runs/48119186353) | 11 ms | 335.781 s |
| [#304, part 15](https://github.com/fernandobandeira/fisher/actions/runs/48304639935) | 13 ms | 338.369 s |
| [#305, part 15](https://github.com/fernandobandeira/fisher/actions/runs/48299280204) | 2 ms | 236.961 s |

All three reports list the same 306 search tests. Under both 48-slot orders the witnessed `cluster_start` failure moves from 258 to 265. The archived catching test `tests::transposition_table::per_go::clearing_the_table_throws_out_every_entry_of_every_go` moves from 269 to 18 with the original order and to 19 with the constraint. The recent fail-fast logs ended before running it. Whether it still catches the mutant is open.

The constraint was chosen after replaying the #305 part 0 mutant that makes `TranspositionTable::with_slots_within_bytes` call itself through `Default`. The original 48-slot order hit a different test than the baseline and eight-slot repeat, so it failed the agreed same-test rule. In a focused local replay of the exact mutant, the baseline, constrained 48 and eight each hit the production table-size test at 7/306, 1/306 and 7/306, respectively. All three reported the test thread overflowing its stack, a Rust fatal stack overflow, signal 6 (SIGABRT) and nextest exit 100. The known abort informed the constraint and serves as a regression check. Independent validation and hosted verdict equality remain open. [#305, part 0](https://github.com/fernandobandeira/fisher/actions/runs/48299280204)

Across the 809 caught search mutants in #305, the constrained order moves 76 recorded first failures earlier and 733 later. Two tests move from positions 3 and 4 to 178 and 196. They accounted for 32 and 147 first failures, respectively. The reports identify the old first failing tests. The first failures under the new order must be measured. [#305 mutation results](https://github.com/fernandobandeira/fisher/actions/runs/48299280204)

The three recent runs spent 9,275–10,127 summed seconds testing search mutants and 25,578–27,288 seconds building them. The test share makes this worth measuring. The spread across recent revisions is also why held-out predictions and single-mutant timings cannot establish a hosted speedup.

## Hosted proof

The coordinator selects the execution revision and authorizes the run. Before release, check the compiled inventory and full mutant identities with their diffs, the baseline and eight byte equality, the constrained order and all non-search priorities against the qualified reference. Stop for requalification if a check differs or the training result changes. For the run, use one execution commit containing this draft and the [workflow template](search-priority-experiment.yml) copied to `.github/workflows/search-priority-experiment.yml`. The three lightweight tags below point to that same commit. GitHub can trigger a tag-push workflow from the tagged commit. Run one tag at a time, within the account's runner limit. Check the tag, SHA and run attempt before downloading each set of reports. The workflow template sits outside the active workflow directory in the draft. [GitHub workflow triggers](https://docs.github.com/en/actions/concepts/workflows-and-actions/workflows#workflow-triggers)

```sh
proof_revision=$(git rev-parse HEAD)
proof_tag=fisher-search-priority-$(git rev-parse --short HEAD)
# Push the baseline tag first. Push the next tag after the previous run finishes.
git tag "$proof_tag/baseline" "$proof_revision"
git push origin "refs/tags/$proof_tag/baseline"
git tag "$proof_tag/forty-eight" "$proof_revision"
git push origin "refs/tags/$proof_tag/forty-eight"
git tag "$proof_tag/eight" "$proof_revision"
git push origin "refs/tags/$proof_tag/eight"
```

The separate eight-slot run uses the baseline configuration and estimates timing variation. The experiment prints summed mutant test and build seconds, the slowest cargo-mutants part, and the witness's actual failure position. Use job durations from GitHub for the slowest complete job, including setup and artifact upload. Compare the 48-slot arm with both baseline measurements before claiming a timing improvement. Do not infer whole-workspace push-to-green time from a search-only experiment.

For each arm, download `search-prepared` and all 16 `mutation-part-*` artifacts from one successful run attempt into its own directory. Compare both candidates against the baseline at the tagged revision with the pinned cargo-mutants installed.

```sh
python3 -B scripts/search_mutation_priority.py compare baseline/search-prepared baseline forty-eight forty-eight
python3 -B scripts/search_mutation_priority.py compare baseline/search-prepared baseline eight eight
```

The comparator requires the same checkout revision, compiled search inventory and per-part runner image version across runs. It checks that the priorities used match the prepared file for each arm. It uses the normal report validator and verifies the 16 parts against the unsplit list of every search mutant, including those that do not compile. Exactly the same mutant identities, diffs and outcomes must appear in corresponding parts. Every baseline and surviving mutant must report the full inventory in order. Each caught mutant must report the same full-suite denominator and stop on a failed test at the end of the scheduled prefix. Any timeout, missing report, or watchdog kill invalidates the timing comparison. The experiment uses the normal mutation runner with no test filters or safeguard changes and keeps four mutation workers, one nextest test thread, zero retries, the pinned versions, and the 25-minute per-part limit used on ready pull requests.

Inspect raw Cargo and nextest evidence separately before using any timing result. Account for every abnormal exit and require a matching mutant and diff, test, signal and explained cause on each arm. A mismatch, incomplete evidence, watchdog kill or timeout leaves the comparison inconclusive. Keep all mutants in the comparison.

# Bounded search mutation priorities

`fisher-87qu` compares the existing nextest test order with limits of 8 and 48 exact search test priorities. An experiment may change a test's place in the queue. Every regular unit and integration test remains eligible and the mutation runner still stops at the first failure.

## Model

The archived [full nextest sample](https://github.com/fernandobandeira/fisher/actions/runs/47205707653) completed every test for 403 caught search mutants. The sample has zero search timeouts. The model uses each mutant's measured test times, including time spent passing before a failure. It groups alternative replacements at the same file and line in one of five folds using SHA-256. Each fold ranks tests on the other four folds by additional catches per second across mutants still pending. The budget applies to the total number of search overrides. All remaining tests run at default priority and retain nextest's binary-ID and test-name ordering. A candidate must beat the existing order on the training folds before it can be used on the held-out fold.

| Sample and inventory | Baseline test seconds | Up to 8 | Up to 48 |
|---|---:|---:|---:|
| Archived tests and #255 priorities | 14,429.716 | 14,429.716 | 5,736.807 |
| Archived outcomes restricted to tests present in #305 | 14,485.647 | 14,485.647 | 6,182.788 |

The second line retains 235 of the 306 current search tests by exact name. Every archived caught mutant still has at least one matching failed test. The model cannot charge time or predict failures for the 71 current tests it lacks. In both comparisons the 8-slot order keeps the baseline in every fold. With all the mapped cases for training, it also keeps the baseline. The 48-slot order helps enough in training to be evaluated on all five held-out folds. Some folds still have many late catches. Complete caught suites supply the model, so it does not predict time for builds, uncaught mutants, or newly introduced tests.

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

All three reports list the same 306 search tests. The 48-slot order moves the witnessed failure to position 265. It also moves `tests::transposition_table::per_go::clearing_the_table_throws_out_every_entry_of_every_go` to position 18. The latter caught the mutation in the archived sample. The recent fail-fast logs ended before running it, so whether it still catches the mutant is open.

The three recent runs spent 9,275–10,127 summed seconds testing search mutants and 25,578–27,288 seconds building them. The test share makes this worth measuring. The spread across recent revisions is also why held-out predictions and single-mutant timings cannot establish a hosted speedup.

## Hosted proof

After the coordinator authorizes the run, use one execution commit containing this draft and the [workflow template](search-priority-experiment.yml) copied to `.github/workflows/search-priority-experiment.yml`. The three lightweight tags below point to that same commit. GitHub can trigger a tag-push workflow from the tagged commit. Run one tag at a time, within the account's runner limit. Check the tag, SHA and run attempt before downloading each set of reports. The workflow template sits outside the active workflow directory in the draft. [GitHub workflow triggers](https://docs.github.com/en/actions/concepts/workflows-and-actions/workflows#workflow-triggers)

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

If the compiled 8-slot configuration is byte-for-byte the baseline, its separate run is a repeat of the baseline and estimates timing variation. The experiment prints summed mutant test and build seconds, the slowest cargo-mutants part, and the witness's actual failure position. Use job durations from GitHub for the slowest complete job, including setup and artifact upload. Compare the 48-slot arm with both baseline measurements before claiming a timing improvement. Do not infer whole-workspace push-to-green time from a search-only experiment.

For each arm, download `search-prepared` and all 16 `mutation-part-*` artifacts from one successful run attempt into its own directory. Compare both candidates against the baseline at the tagged revision with the pinned cargo-mutants installed.

```sh
python3 -B scripts/search_mutation_priority.py compare baseline/search-prepared baseline forty-eight forty-eight
python3 -B scripts/search_mutation_priority.py compare baseline/search-prepared baseline eight eight
```

The comparator requires the same checkout revision, compiled search inventory and per-part runner image version across runs. It checks that the priorities used match the prepared file for each arm. It uses the normal report validator and verifies the 16 parts against the unsplit list of every search mutant, including those that do not compile. Exactly the same mutant identities, diffs and outcomes must appear in corresponding parts. Every baseline and surviving mutant must report the full inventory in order. Each caught mutant must report the same full-suite denominator and stop on a failed test at the end of the scheduled prefix. Any timeout, missing report, or watchdog kill invalidates the timing comparison. The experiment uses the normal mutation runner with no test filters or safeguard changes and keeps four mutation workers, one nextest test thread, zero retries, the pinned versions, and the 25-minute per-part limit used on ready pull requests.

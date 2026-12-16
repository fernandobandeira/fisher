# Parallel ordering sample

## Routine development feedback

Use one manual **Parallel ordering sample** comparison as the first timing
check for routine development where the work's measurement rules allow it.
Freeze the base and measured revisions before dispatch. Supply their full
40-character lower-case commit IDs, both reachable from branches on GitHub.
On the CLI, set `BASE_SHA` and `MEASURED_SHA` to those IDs, then run:

```sh
gh workflow run parallel-ordering.yml --ref main -f profile=development -f base="$BASE_SHA" -f measured="$MEASURED_SHA"
```

The comparison uses the sample and depths committed at the workflow SHA for
all three builds. Record the first reading with the run link, workflow SHA,
sample digest, CPUs and both changes. Keep failed runs in that record and
stop if the evidence is broken. Never retime frozen work to get a different
result. A single dispatch includes its own comparison of identical builds.

Check capacity with the landing coordinator before dispatch, including
scheduled and manual batches. Run one ten-runner comparison at a time and
wait for competing large batches to finish. The five qualification runs
took 14:05–29:51 from dispatch through join and 108–137.5 runner-minutes each
(fisher-ei8j). The [29:51 identity run][identity-run] competed with a full
mutation batch and its last measurement job took nearly 15 minutes to start.
These were five cases on one night, so queue time and accuracy near the
official threshold are uncertain.

The development report is advisory. Use the [serial ordering
measurement](../README.md#measuring-move-order-d64) for official timing and
follow the applicable score, node and strength rules separately. Keep the
fixed series and first valid candidate measurement commitments. Do not
pre-time live D182 candidates or tune them on the official sample using
this workflow.

[identity-run]: https://github.com/fernandobandeira/fisher/actions/runs/49175009366

## Fixed qualification profiles

The five fixed profiles reproduce the qualification comparisons from
`fisher-ei8j`. Select one from `main` with both revision inputs empty.

| Profile | What it measures |
|---|---|
| `identity` | Three separate builds of the same revision at the current sample depths. |
| `one-percent` | The identity profile with an elapsed delay targeted at 1% of C's own search pass. |
| `two-and-a-half-percent` | The identity profile with an elapsed delay targeted at 2.5% of C's own search pass. |
| `gain` | The historical history-ordering change at its original depths. |
| `regression` | The historical removal of killer moves at its original depths. |

The [staged evidence](../../verification/expectations/parallel-ordering/README.md) records the
full revisions, sample digests, exact node totals, and earlier run IDs. The
workflow checks that all pinned revisions are reachable from GitHub's
branches. The gain and regression pins rely on the retained
`fisher-f1mu-history` and `fisher-f1mu-without-killer-moves` branches. Each
fixed profile reads its sample from its pinned base revision and checks
the digest of the entire file.

## Measurement

Runner `r` searches the 30 data rows whose zero-based numbers are congruent
to `r` modulo ten. Each runner builds A and B from the base revision and C
from the measured revision in separate source and target directories using
the revisions' pinned Rust toolchains. Each build runs one warm-up, followed
by six timed rounds that use all six orders of A, B and C. The starting order
rotates by runner number. Every pass starts a fresh UCI process and uses
`ucinewgame` and `isready` before each fixed-depth search.

In the two delay profiles, C sleeps once at the end of each timed pass for
the requested fraction of its measured search time. The monotonic clock
measures the whole interval through the sleep, including scheduling delay.
A, B and all warm-ups run without sleep. This checks whether the method
detects additional elapsed time of a known size. It leaves the engine's
search and node counts alone.

## Reading the report

The join requires ten artifacts from the same dispatch attempt and checkout.
Each contains the runner number and name, CPU model, profile, full build
revisions, sample digest, warm-ups and all timed passes, with raw elapsed and
search nanoseconds and the row, depth and node count of each search. The
join checks each partition, depth and round against the dispatch and its
sample. Per-position counts must repeat and match across builds of the
same revision. Development reports the observed A, B and C node totals
for each runner and overall. Fixed profiles also check the pinned totals.
A partial job rerun lacks the other runners' records for its attempt and
cannot produce a result.

For each runner, the join divides the median B or C time by the median A
time. It weights each ratio by that runner's share of all A nodes, using
exact fractions. It reports both weighted changes, the spread from the
fastest to the slowest pass for each build, and the range of runner-local
changes. B/A shows the variation observed between two builds of the same
revision. A wide range or disagreement across runners makes the weighted
estimate harder to interpret. The weights and timing method differ from
the single-runner comparison, so the previous timing changes are context.

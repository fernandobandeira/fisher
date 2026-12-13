# Parallel ordering sample

Dispatch **Parallel ordering sample** from `main` and choose one fixed
profile. This manual experiment reports timing comparisons for qualification
in `fisher-ei8j`. It makes no ordering time verdict.

| Profile | What it measures |
|---|---|
| `identity` | Three separate builds of the same revision at the current sample depths. |
| `one-percent` | The identity profile with an elapsed delay targeted at 1% of C's own search pass. |
| `two-and-a-half-percent` | The identity profile with an elapsed delay targeted at 2.5% of C's own search pass. |
| `gain` | The historical history-ordering change at its original depths. |
| `regression` | The historical removal of killer moves at its original depths. |

The [staged evidence](../expectations/parallel-ordering/README.md) records the
full revisions, sample digests, exact node totals, and earlier run IDs. The
workflow checks that all pinned revisions are reachable from GitHub's
branches. The gain and regression pins rely on the retained
`fisher-f1mu-history` and `fisher-f1mu-without-killer-moves` branches. Each
profile reads the exact sample file from its pinned base revision and hashes
the entire file.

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
join checks each partition and round, requires per-position node counts to
repeat, and matches aggregate node counts against the historical pins. A
partial job rerun lacks the other runners' records for its attempt and
cannot produce a result.

For each runner, the join divides the median B or C time by the median A
time. It weights each ratio by that runner's share of all A nodes, using
exact fractions. It reports both weighted changes, the spread from the
fastest to the slowest pass for each build, and the range of runner-local
changes. B/A shows the variation observed between two builds of the same
revision. A wide range or disagreement across runners makes the weighted
estimate harder to interpret. The weights and timing method differ from
the single-runner comparison, so the previous timing changes are context.

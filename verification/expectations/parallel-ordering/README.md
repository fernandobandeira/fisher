# The ordering sample on ten runners

Staged for fisher-frkk on 2026-12-13, before any of its code exists, by an
agent that does not implement it. Source of the method: the ticket
fisher-frkk ("Design before implementation"). Synthetic values were chosen
by hand and checked with exact fractions (Python `fractions.Fraction`).
Historical values were read from the job logs of three **Ordering sample**
runs and from the committed sample. No value came from running fisher.

[`strength/tests/test-parallel-ordering.py`](../../../strength/tests/test-parallel-ordering.py)
checks these observations in `scripts/check`. The tables describe the
observations. The experiment records its raw evidence as JSON.

## The method, as these values read it

- Runner `r` (0 to 9) searches the data rows of the sample whose zero-based
  number modulo ten is `r`: 30 positions each.
- Each runner times builds A and B (two builds of the base revision) and C
  (the measured revision) in six rounds, one round for each of the six
  orders of A, B and C.
- A runner's median of six times is the mean of the third and fourth
  smallest.
- A runner's ratio for B is its B median divided by its A median; for C,
  its C median divided by its A median.
- The overall ratio weights each runner's ratio by its share of A's nodes:
  the runner's A nodes divided by the sum of A nodes over all ten runners.
- The change is (overall ratio − 1) × 100%.

## Files

| File | What it holds |
|---|---|
| `rounds.tsv` | One valid observation: ten runners, six rounds each, the order of each round and the seconds of A, B and C. |
| `nodes.tsv` | Each runner's node total for A, B and C over its 30 positions, for `rounds.tsv`. |
| `controls.tsv` | Two planted slowdowns of C: `rounds.tsv` with C replaced, near 1% and 2.5%. |
| `invalid.tsv` | 25 observations that must be rejected, each one change from a valid observation. |
| `historical.tsv` | The identity, gain and regression profiles: run, CPU model, sample digest, full revisions, node totals and the six logged times. |
| `partitions.tsv` | For both sample digests, each runner's position count, depth sum, and first and last game and ply. |

## Arithmetic (`rounds.tsv`, `nodes.tsv`)

Runners differ in speed (A medians from 80 s to 200 s) and in node share
(1, 2 or 3 million A nodes). C's node shares run the other way (3, 2, 1
million), so weighting by C's nodes gives a different answer.

Each build's six times are its median plus the offsets +0.3, −0.1, +2.0,
−0.4, +0.1, −0.2 s, rotated by 0 (A), 2 (B) or 4 (C) rounds. The third and
fourth smallest are always median − 0.1 and median + 0.1, so the median is
neither of them, and the +2.0 s outlier moves the mean.

| Runner | A nodes | Share | A median | B median | C median | B/A | C/A |
|---|---|---|---|---|---|---|---|
| 0 | 1,000,000 | 1/20 | 100 | 100.5 | 95 | 1.005 | 0.95 |
| 1 | 1,000,000 | 1/20 | 200 | 199 | 210 | 0.995 | 1.05 |
| 2 | 1,000,000 | 1/20 | 80 | 80 | 84 | 1 | 1.05 |
| 3 | 2,000,000 | 1/10 | 120 | 121.2 | 114 | 1.01 | 0.95 |
| 4 | 2,000,000 | 1/10 | 150 | 150 | 153 | 1 | 1.02 |
| 5 | 2,000,000 | 1/10 | 90 | 89.1 | 90 | 0.99 | 1 |
| 6 | 2,000,000 | 1/10 | 110 | 110 | 107.8 | 1 | 0.98 |
| 7 | 3,000,000 | 3/20 | 100 | 100 | 99 | 1 | 0.99 |
| 8 | 3,000,000 | 3/20 | 160 | 161.6 | 160 | 1.01 | 1 |
| 9 | 3,000,000 | 3/20 | 140 | 139.3 | 141.4 | 0.995 | 1.01 |

A nodes total 20,000,000. By hand: the shares are k/20 with k = 1, 1, 1, 2,
2, 2, 2, 3, 3, 3, so the weighted ratio is Σ k × ratio / 20.

| Quantity | B against A | C against A |
|---|---|---|
| Weighted by A's node shares (**expected**) | 4003/4000, **+0.075%** | 399/400, **−0.25%** |
| Unweighted mean of runner ratios (wrong) | 2001/2000, +0.05% | 1, 0% |
| Summed medians, B or C over A (wrong) | 12507/12500, +0.056% | 6271/6250, +0.336% |
| Weighted by C's node shares (wrong) | 4001/4000, +0.025% | 401/400, +0.25% |
| Lower middle time as the median (wrong) | | −0.2503% |
| Upper middle time as the median (wrong) | | −0.2497% |
| Mean of six as the median (wrong) | | −0.2491% |

For C: Σ k × C/A = 3.05 + 2 × 3.95 + 3 × 3.00 = 19.95, and 19.95 / 20 =
0.9975. For B: 3.00 + 2 × 4.00 + 3 × 3.005 = 20.015, and 20.015 / 20 =
1.00075. The runner 0 A times sort to 99.6, 99.8, 99.9, 100.1, 100.3,
102.0, median 100.0.

Each runner's six orders are the six orders of A, B and C, each once,
starting from ABC, ACB, BAC, BCA, CAB, CBA rotated by the runner's number.
So every build runs first, second and third exactly twice on each runner.

## Planted controls (`controls.tsv`)

Each C time is the A time of the same runner and round multiplied by the
base factor plus the runner's offset: +0.006 on runners 0 to 2, 0 on 3 to
6, −0.002 on 7 to 9. Weighted by A's node shares the offsets cancel
(3 × 0.006 − 9 × 0.002 = 0), so the planted change is exact. B is as in
`rounds.tsv`, and C's nodes equal A's.

| Control | Base factor | Weighted C/A (**expected**) | Unweighted (wrong) | Summed medians (wrong) |
|---|---|---|---|---|
| `one-percent` | 1.01 | 101/100, **+1%** | 632/625, +1.12% | 63199/62500, +1.1184% |
| `two-and-a-half-percent` | 1.025 | 41/40, **+2.5%** | 5131/5000, +2.62% | 128273/125000, +2.6184% |

These are the arithmetic of a planted slowdown. What a hosted run of a
build that delays itself by about 1% or 2.5% must read is a criterion for
the qualification task, fixed there before timing.

## Invalid observations (`invalid.tsv`)

Each case must be rejected with no ratio or change reported, and the
rejection names the runner or the field. The valid observation is
`rounds.tsv` with `nodes.tsv`, or a historical profile below, whichever the
case names.

## Historical profiles (`historical.tsv`)

From the job logs of **Ordering sample** runs 49150477977, 48084490491 and
48082910177, read on 2026-12-13 with `gh run view <run> --log`.

| Profile | Run | Base | Measured | Sample SHA-256 | Base nodes | Measured nodes |
|---|---|---|---|---|---|---|
| Identity | 49150477977 | `7e282d9125a1b1f20e6c7afa0f68e46417f0dae0` | same | `fdb9fc82…2fe2679934` | 163,882,836 | 163,882,836 |
| Gain | 48084490491 | `71271d6d95932e902325605eaab2aba706b7269a` | `0cbf54983cb21507f239dfcfa9bda29ca4c4fe35` | `f43c47ab…1e092605f6` | 160,011,057 | 143,760,183 |
| Regression | 48082910177 | `71271d6d95932e902325605eaab2aba706b7269a` | `17feb3b82127c6ddf9f203764a3154810ad410aa` | `f43c47ab…1e092605f6` | 160,011,057 | 283,024,256 |

The gain and regression run at their original depths: the sample at
`71271d6d`, whose digest is `f43c47ab…`, the same file as at `0cbf5498`
and `17feb3b8`. The identity runs at the current depths, the sample at
`7e282d91`. Digests are of the whole file:

```sh
git show 7e282d9125a1b1f20e6c7afa0f68e46417f0dae0:strength/ordering-sample.tsv | shasum -a 256
git show 71271d6d95932e902325605eaab2aba706b7269a:strength/ordering-sample.tsv | shasum -a 256
```

Node totals are exact on any machine, so on ten runners the ten A totals
sum to the base nodes, and the ten C totals to the measured nodes. The
times are each run's single-runner pass times. The new experiment
estimates a different quantity, so the logged changes (+0.1867%, −6.5758%,
+80.9443%) are context, not expected values. The logged medians are
rounded to microseconds: the identity's measured median of the logged
times is 409.3390135 s, logged as 409.339013 s.

## Partitions (`partitions.tsv`)

```sh
git show 7e282d91:strength/ordering-sample.tsv | grep -v '^#' |
  awk -F'\t' '{r=(NR-1)%10; n[r]++; s[r]+=$2}
    END{for(r=0;r<10;r++) print r, n[r], s[r]}'
```

Every runner has 30 positions. The depth sums total 2,028 for `fdb9fc82…`
and 1,998 for `f43c47ab…`, as `strength/README.md` records. The FENs,
games and plies are the same in both samples; only depths differ.

## Proof obligations for the implementer

- `rounds.tsv` with `nodes.tsv` gives B +0.075% and C −0.25%, and each
  runner's medians and ratios as in the table. Show a broken copy that
  takes any wrong row of the arithmetic table failing.
- The two controls give exactly +1% and +2.5%.
- Every case of `invalid.tsv` is rejected, and a broken copy that skips
  each kind of validation (identity, coverage, nodes, order, rounds,
  malformed input) accepts at least one case.
- A historical profile with a wrong full revision, sample digest or node
  total is refused.

## Development comparisons (fisher-z7pg)

Staged for fisher-z7pg on 2026-12-13, before any of its code exists, by an
agent that does not implement it. Source: the owner's scope in fisher-z7pg
and the adoption decision in fisher-py8z (2026-12-14 UTC). Nothing above
this section changes: the five fixed profiles keep their pins, sample
digests and node total checks.

A development dispatch names the base and the measured revision as two full
commit hashes. A and B are built from the base, C from the measured
revision. Both builds search the sample committed in the workflow's own
checkout (`git show <workflow SHA>:strength/records/ordering-sample.tsv`), at its
depths, whichever revisions are measured. Every other rule of the method
above holds: ten runners, one warm-up per build, six orders, medians and
weighting by A's nodes.

| File | What it holds |
|---|---|
| `development-inputs.tsv` | Dispatch inputs, each accepted or refused before any build. |
| `development-invalid.tsv` | Development observations the join refuses, each one change from a valid one. |
| `development-smoke.tsv` | The hosted smoke case: each runner's node totals for `7e282d91` against itself on the current sample. |

### Arithmetic, reused

No new times are staged. A development observation with distinct revisions
is `rounds.tsv` with `nodes.tsv`. It gives B/A **+0.075%** and C/A
**−0.25%**, as in the table above, and reports observed totals of
20,000,000 nodes for A, B and C.

So that a report cannot print A's total as C's and still match, change
only runner 9's C nodes from 1,000,000 to 1,000,001 in every pass. The
report gives the same two changes (the weights are A's shares) and an
observed C total of **20,000,001**. The observation is accepted: a total
that differs from every historical pin is not a reason to refuse.

With identical revisions, use `rounds.tsv` with C's per-position nodes equal
to A's. B/A and C/A are again +0.075% and −0.25%.

### What a development report says

- It names itself a development comparison and advisory.
- It gives the run, attempt, workflow SHA, sample SHA-256 and the full base
  and measured hashes.
- It gives the observed A, B and C node totals, labelled as observed, and
  each runner's A nodes.
- It gives both weighted changes, B/A and C/A, and the range of runner
  changes, as the fixed profiles do.
- It gives no verdict: no ordering time threshold, no label of the serial
  measurement (`marginal`, `clear gain`, `clear fail`), and no comparison
  with `strength/records/ordering-threshold.tsv`.

A refused dispatch or join exits non-zero, names the input, runner or
field, and prints no ratio, change or node total.

### The hosted smoke case

After landing, dispatch the development option once from `main`, with base
and measured both `7e282d9125a1b1f20e6c7afa0f68e46417f0dae0`. It applies only
while the checkout's sample digest is
`fdb9fc82f3cae21f5fb29afdb4ec867811b51b716bb5d8936296712fe2679934`, as at
`5aa966e457d5c73516c41a358bb06aeb10f11219`:

```sh
git show <workflow SHA>:strength/records/ordering-sample.tsv | shasum -a 256
```

If the digest differs, stop and say so. Do not adapt the staged totals.

Expected: the join succeeds on attempt 1 and reports, for each runner, the A,
B and C totals of `development-smoke.tsv`, which sum to 163,882,836 per
build. The totals come from three earlier fixed-profile runs on two
workflow SHAs and agree with the serial run 49150477977. No timing value is
expected. Record the run ID, attempt, workflow SHA, CPU models, both changes
and the outcome in fisher-z7pg, a failure or refusal included. Do not rerun
it for its timing.

### Proof obligations for the implementer

- Every case of `development-inputs.tsv` has its outcome. A refused case
  starts no build. A broken copy that skips each check (full lower-case hash,
  commit object, reachability from origin's branches, both inputs present,
  no revision inputs with a fixed profile) accepts at least one refused case.
- Every case of `development-invalid.tsv` is refused, and a broken copy that
  binds records only to each other, not to the dispatch and the checkout's
  sample, accepts `sample-from-base`. A broken copy that compares only C's
  total with A's when the revisions are equal accepts `identical-row-moved`.
- The synthetic observations above give the stated changes and totals,
  including 20,000,001. A broken copy that reports A's total as C's fails.
- The report of a development observation states each item under "What a
  development report says", and contains none of the excluded labels.
- The fixed profiles keep passing every check above this section.
- The hosted smoke case matches `development-smoke.tsv`, recorded on the
  ticket whatever its outcome.

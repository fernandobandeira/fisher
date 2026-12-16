# Playing strength

A record of how strongly each revision of fisher plays. Compare matches played under the same numbered conditions.

The node-limited series is a repeatable record and judges no claim of
strength. The clocked SPRT uses SPRT bounds fixed before play to settle
claims of strength. Both run separately from `scripts/check`. See
[Evidence](../docs/verification/evidence.md).

Start with the [parallel ordering comparison](tools/parallel-ordering.md#routine-development-feedback)
for advisory development timing where the measurement rules allow it.


| Directory | What it holds |
|---|---|
| [`tools/`](tools/) | Commands for playing, replaying, measuring and auditing matches or samples. |
| [`positions/`](positions/) | Opening lists supplied to the tools. |
| [`records/`](records/) | Retained game and measurement results, and the reviewed ordering sample and threshold. |
| [`tests/`](tests/) | Tests of the tools and their local inputs. |

Independent expected answers for the tools live under [expectations](../verification/expectations/README.md).

## What is here

| Path | What it holds |
|---|---|
| `records/records.tsv` | One line per recorded series or match played by hand. |
| `tools/measure` | Plays a clocked match by hand under conditions 2. |
| `tools/summarise.py` | Counts results and queen-ahead games in a PGN. |
| `positions/openings.epd` | The 200 positions for conditions 1, 2 and 6. |
| `records/sprt-records.tsv` | One row per recorded clocked SPRT dispatch. |
| `tools/series` | Plays and validates ranges, checks for identical games, measures speed, and joins the games for a record. |
| `positions/series-openings.epd` | The 2,000 positions in draw order. Conditions 3, 4 and 5 use the first 2,000, 500 and 50 respectively. |
| `records/ordering-sample.tsv` | 300 positions from real play and the finished depths used to judge move order under D64. |
| `tools/ordering` | Draws the sample, compares two revisions, and calibrates the time threshold. |
| `records/ordering-threshold.tsv` | The time threshold and its runner, CPU model, date and run link. A header alone means calibration is pending. |
| `tools/puzzles` | Counts the tactical puzzles of D139 a revision solves at `go depth 4`. |
| `records/puzzle-records.tsv` | One row per measured revision: commit, count, date and the puzzle file's SHA-256. |

## Measuring move order (D64)

The committed sample judges whether a move order saves work. A series in
`records/records.tsv` records games. For D64, compare an ordering against the revision
immediately before it. Keep it if it searches fewer nodes on the sample and its
median time increase is at most the threshold. A time saving smaller than the
threshold counts as no gain in time.

Dispatch **Ordering sample** by hand from `main` on GitHub Actions with the
base and measured commits. The commits must be available in the repository. One
`ubuntu-latest` runner installs each pinned Rust channel in a fresh Rustup
directory before building both commits in release. The script warms up each
build on the full sample, then times six pairs of full-sample runs, switching
which build goes first in each pair. Each build goes first three times.
Each position starts a new UCI game, and the engine searches it with
`go depth N` using the depth in the sample. The script times the whole sample
using the runner's monotonic clock, excluding builds, warm-up, and UCI
process startup and shutdown. It reports each build's total cumulative nodes
at the specified depths, the six times and their median, and the measured
median's percentage change relative to the base. Node counts must repeat
exactly. The job log and summary include the results and the runner's CPU
model. The script also prints the CPU model associated with the recorded
threshold.

To repeat the node measurement locally, run
`strength/tools/ordering measure <base-commit> <measured-commit>` from the checkout
that contains the sample. Use the hosted run's times for D64.

### The same node count at each position

A change that must leave the search as it was, such as iteration 13
under D178, keeps the node count of every position of the sample, not
only the total: equal totals can hide differences that cancel. Run
`strength/tools/ordering nodes <base-commit> <measured-commit>` from the
checkout that contains the sample. It builds both revisions as `measure`
does, searches each position once with each build at the sample's depth,
prints each build's total, and names every position whose two counts
differ, with both counts. It exits nonzero when any one position differs,
when either build gives a count for other than every position of the
sample, or when a search fails, and prints `Same node count at each of the
300 positions` otherwise. It refuses two revisions that resolve to the same
commit, as `series` does, since that comparison could not show a change. It
times nothing. The counts come from the base revision when the comparison
runs, so none are committed; node counts are exact across machines, so a
local run decides. On 2026-12-07, before it refused one commit named twice,
it took 97 seconds for `09ee0854` against itself, which passed with
25,484,434 nodes each, and it failed `f04c029` against `09ee0854`, across
the change to PeSTO's tables, at 297 of the 300 positions.

`strength/tests/test-ordering.py` plants a difference in two positions whose
totals agree, and one in a single position, and checks that each fails
and names the positions; a copy of `nodes` that compares only totals fails
the first. It also plants a measured list one position short, two lists
that agree but are shorter than the sample, and a run that errors, each of
which fails, and checks that two names for one commit are refused before
anything is built. A copy without the length check fails the two shortened
fixtures, and a copy without the refusal fails the last. It also checks
that `verification/expectations/legal-move-order/moves.tsv` stages the sample's 300
FENs in the order of its data lines, which the test in `crates/rules` may
not read (`scripts/checks/check-source-paths`).

### Time threshold

The owner's agent settled the verdict rule on 2026-11-28. The recorded 1%
threshold in [`records/ordering-threshold.tsv`](records/ordering-threshold.tsv) always governs
a D64 verdict. A measurement on any hosted CPU model counts, and node counts
are exact across machines. The time verdict is about the measured median time
on the runner used.

The first run dispatched for a measured revision against its base decides.
Repeat a run only for a reason fixed before timing, such as a failed or
cancelled job, a failed build, or node counts that did not repeat. A timing
result is never a reason to repeat a run. Record the link, CPU model and result
of every run of the measured revision in the ordering's pull request.
Identify the run that supplied the verdict.

- If the measured median time change is at or below −2% or above +2%, take
  the time verdict from that run on any hosted CPU model. These bounds allow
  for the 1% threshold and the observed discrepancy of about one percentage
  point between the nominal and measured delay in the fixed-delay control.
- A change greater than −2% and at most +2% is marginal. Take the time
  verdict only on the recorded CPU model or from a paired run
  (`calibrate_first`) whose calibration is at most the recorded threshold.
  Any follow-up to resolve a marginal first run must use one of these routes,
  even if its result is clear. Otherwise, bring the marginal run to the owner.
  Do not dispatch again in search of a clear result. At the pace measured
  [on the depths from `21772ab9`](#on-the-depths-from-21772ab9) and
  [on the depths from `9e7dad8a`](#on-the-depths-from-9e7dad8a), a paired
  run would exceed the job limit.

Use the classification printed beside the percentage. The script classifies
the exact change before rounding the displayed percentage. If runs of the same
revision against its base indicate different verdicts, withhold the verdict and
bring all the runs to the owner.

Dispatch **Ordering sample** with the measured revision blank to calibrate.
The workflow builds the base twice and runs five self-comparisons. Divide each
absolute median gap by the base median and round the largest up to a whole
percent. Calibration takes 70 full-sample runs, including 10 warm-ups, and
allows up to 300 minutes. Calibration finished within that limit at the
depths from `9772649`. At the pace measured on the depths from `21772ab9`
or from `9e7dad8a`, it would take longer.

Set `calibrate_first` with a measured revision for a calibration check before
measurement on the same runner. The recorded threshold still governs. If the
paired calibration exceeds the recorded threshold, withhold the verdict
regardless of the measured time change and bring the run to the owner.

The accepted risk is that a paired run measures noise on its own runner and
cannot show whether the ordering costs more on another CPU. A real cost of up
to about 2% can read inside the threshold even on the recorded CPU.

#### On the depths from `21772ab9`

The recorded threshold was calibrated on the depths from `9772649`
(see [The earlier depths](#the-earlier-depths)). On the depths from
`21772ab9`, the first hosted self-comparison measured about 555 s per pass
on AMD EPYC 9V74. At that pace, a calibration (70 passes) would take about
648 minutes and `calibrate_first` with a measurement (84 passes) about
777 minutes. Both estimates exceed the 300-minute job limit. Each of the
five runs below used the usual measurement (14 passes).

Under D180, the recorded 1% threshold stands if all five hosted
self-comparison gaps are at most 1%. If any gap exceeds 1%, take no marginal
time verdict on this sample and bring the runs to the owner. Each
**Ordering sample** run compared `5db01b76190286f6a0faa888e8fa2c3aff0e2465`
against itself through the usual measurement. Both builds reported
**160,011,057 nodes** in every run.

| Hosted run | CPU model | Base median | Measured median | Measured time change |
|---|---|---|---|---|
| [47890557497](https://github.com/fernandobandeira/fisher/actions/runs/47890557497) | AMD EPYC 9V74 | 555.407 s | 556.214 s | +0.1453% |
| [47890576679](https://github.com/fernandobandeira/fisher/actions/runs/47890576679) | Intel Xeon 6975P-C | 505.315 s | 502.869 s | -0.4840% |
| [47917004794](https://github.com/fernandobandeira/fisher/actions/runs/47917004794) | AMD EPYC 9V74 | 554.573 s | 554.109 s | -0.0838% |
| [47917018605](https://github.com/fernandobandeira/fisher/actions/runs/47917018605) | AMD EPYC 9V74 | 554.923 s | 554.837 s | -0.0155% |
| [47917034296](https://github.com/fernandobandeira/fisher/actions/runs/47917034296) | AMD EPYC 9V74 | 553.580 s | 553.900 s | +0.0577% |

The largest absolute gap was **0.4840%**. Every gap was at or below 1%, so
the recorded **1%** threshold stands on these depths. None of the five runs
used the recorded CPU model (AMD EPYC 7763).

Until `calibrate_first` fits in a job again, the paired route cannot settle a
marginal run. Take a marginal time verdict only on the recorded CPU model, and
bring a marginal result on any other CPU model to the owner.

#### On the depths from `9e7dad8a`

On 2026-12-13 fisher-zdr6 derived the sample's depths again on `9e7dad8a`
(see [The earlier depths](#the-earlier-depths)). The five self-comparisons
of `5db01b76` and the estimates based on their first run's pass time apply
to the depths from `21772ab9`. The five runs below were timed at the depths
from `9e7dad8a`.

On these depths, the first hosted self-comparison measured about 409 s per
pass (a base median of 408.576 s) on AMD EPYC 7763, the recorded CPU model.
At that pace, a calibration (70 passes) would take about 477 minutes and
`calibrate_first` with a measurement (84 passes) about 572 minutes. Both
estimates exceed the 300-minute job limit. Each of the five runs below used
the usual measurement (14 passes).

fisher-zdr6 fixed how the runs are read at 18:57 UTC on 2026-12-13, before
the first was dispatched, by the method of D180. The recorded 1% threshold
stands on these depths if all five hosted self-comparison gaps are at most
1%. If any gap exceeds 1%, or cannot be told apart from 1%, take no marginal
time verdict on this sample and bring the runs to the owner. Each
**Ordering sample** run compared `7e282d9125a1b1f20e6c7afa0f68e46417f0dae0`,
the commit that put these depths on `main`, against itself through the
usual measurement. Both builds reported **163,882,836 nodes** in every run.

All five were dispatched at 19:01 UTC on 2026-12-13 and ran one at a time.
The first started at once, and the fifth finished at 02:24 UTC on
2026-12-14. Each finished on its first attempt, and none was repeated or
replaced.

| Hosted run | CPU model | Base median | Measured median | Measured time change |
|---|---|---|---|---|
| [49150477977](https://github.com/fernandobandeira/fisher/actions/runs/49150477977) | AMD EPYC 7763 | 408.576 s | 409.339 s | +0.1867% |
| [49150480910](https://github.com/fernandobandeira/fisher/actions/runs/49150480910) | AMD EPYC 9V74 | 321.833 s | 321.669 s | -0.0509% |
| [49150483850](https://github.com/fernandobandeira/fisher/actions/runs/49150483850) | Intel Xeon Platinum 8573C | 430.963 s | 430.462 s | -0.1163% |
| [49150486602](https://github.com/fernandobandeira/fisher/actions/runs/49150486602) | Intel Xeon 6975P-C | 319.456 s | 319.598 s | +0.0444% |
| [49150489542](https://github.com/fernandobandeira/fisher/actions/runs/49150489542) | AMD EPYC 7763 | 407.635 s | 406.533 s | -0.2704% |

The largest absolute gap was **0.2704%**, in the fifth run. Every gap was
below 1%, the largest by more than 0.7 of a percentage point, so the
recorded **1%** threshold stands on these depths. Two of the five runs, the
first and the fifth, used the recorded CPU model (AMD EPYC 7763). The other
three each used a different model.

The five runs settle only that the recorded threshold is kept for the
sample at these depths. They are not a calibration, and they measure no
change to the search. At the pace above, `calibrate_first` does not fit in
a job on these depths either, so the paragraph that closes
[On the depths from `21772ab9`](#on-the-depths-from-21772ab9) applies here
too.

### Hosted qualification

The owner's agent accepted `950e06e6aa78e4ceeaa51914fc71087d3efa4e82` on
2026-11-27 as the calibration base. It is the baseline immediately before
fisher-707.4. It has the same search and deepening as the previously named
`9772649`. FEN parsing, UCI command handling and the bench signature changed
between those revisions.

All three calibrations rounded to **1%**. The largest self-comparison gap
observed on AMD EPYC 7763 was **0.3931%** (0.39%). Both hosted base builds
reported **114,642,076 nodes**, matching the local result. These runs used
the sample's depths from `9772649`, replaced on 2026-12-07 (see
[The earlier depths](#the-earlier-depths)).

| Hosted run | CPU model | Result |
|---|---|---|
| [46035834751](https://github.com/fernandobandeira/fisher/actions/runs/46035834751) | AMD EPYC 9V74 | Initial calibration on main. Largest gap 0.3249%, rounded to 1%. |
| [46043088284](https://github.com/fernandobandeira/fisher/actions/runs/46043088284) | Intel Xeon 6975P-C | Fixed delay measured +2.1966% with equal nodes. The CPU differed from the initial calibration. |
| [46044717437](https://github.com/fernandobandeira/fisher/actions/runs/46044717437) | AMD EPYC 7763 | Largest calibration gap 0.3931%, rounded to 1%. The fixed delay of 2,843 µs per search was about 1.67% of the sample time. It measured +0.6521% with equal nodes and failed the control by staying within 1%. |
| [46056818707](https://github.com/fernandobandeira/fisher/actions/runs/46056818707) | AMD EPYC 7763 | Recorded calibration. Largest gap 0.1845%, rounded to 1%. The proportional delay raised the median from 51.249 s to 52.828 s (+3.0818%) with equal nodes. |
| [46043091865](https://github.com/fernandobandeira/fisher/actions/runs/46043091865) | AMD EPYC 7763 | Reversing legal move traversal below the root changed 114,642,076 nodes to 611,209,419. |

The fixed delay took a smaller share of the sample time on the slower CPU.
On EPYC 7763, the nominal delay of about 1.67% measured +0.65%, a discrepancy
of about one percentage point. The revised copy adds 2.5% of each search's
elapsed time before reporting the best move, so the delay scales with the
work the runner did.

Lightweight tags keep the three control revisions available to rebuild.

| Tag | Commit |
|---|---|
| `ordering-qualification/fixed-delay` | `8816e9e48e78d8d6b129377eccd944f4c0dcf1ed` |
| `ordering-qualification/proportional-delay` | `e8eaffda235a0189b21543afc4ee740df026cf83` |
| `ordering-qualification/reversed-order` | `5ae5a5882fddf0ee824aee9857dad19ea05aa639` |

```sh
git fetch origin 'refs/tags/ordering-qualification/*:refs/tags/ordering-qualification/*'
```

Run `python3 strength/tests/test-ordering.py` to check the timing comparison with
a planted first-run cost and verify classification at the time-change bounds.

### Reproduce the draw

The sample header names the source, digest, seed, generator and depth
revision. Reuse the joined `games.jsonl` from the conditions-3 series. To
rejoin the original run, install the pinned Python dependencies as in
[Play a range by hand](#play-a-range-by-hand), then run:

```sh
gh run download 45876884742 -p 'series-*' -D /tmp/fisher-ordering-ranges
strength/tools/series join -- d15ccc2 8b9c254 3 2026-11-26 success \
  /tmp/fisher-ordering-ranges /tmp/fisher-ordering-joined
strength/tools/ordering draw /tmp/fisher-ordering-joined/games.jsonl 9e7dad8a \
  > /tmp/fisher-ordering-sample.tsv
cmp strength/records/ordering-sample.tsv /tmp/fisher-ordering-sample.tsv
```

The join uses the played commit `d15ccc2` in the PGN tags, as described below.
Fetch that commit from GitHub if the checkout lacks it. Replay with CPython
3.9.6 and `chess==1.11.2` to reproduce the sample byte for byte. Each row
records its one-based game number in the joined JSONL and its ply after the
opening. The first row is from the first third, the next from the middle
third, the next from the last third, and the rotation repeats.

#### The earlier depths

The positions were drawn on 2026-11-27 with their depths from `9772649`,
whose evaluation counted material only. fisher-b2e.4 (`21772ab9`) made
fisher evaluate a position by PeSTO's piece-square tables, which reshapes
the tree. On 2026-12-07 fisher-f1mu derived the depths again on `21772ab9`
from the same joined games, so that D64 judges an ordering on that tree.
On 2026-12-13 fisher-zdr6 derived them a third time, on `9e7dad8a`, from
the same joined games. `9e7dad8a` was the head of `main` that day, and
iteration 14 (fisher-2a6) is to be measured at depths from the revision
before it. Each time, every FEN, game number and ply stayed the same. Only
the depth column and the header's depth revision changed. The calibration
and node totals under [Hosted qualification](#hosted-qualification) were
measured on the depths from `9772649`.

The depths from `9772649` ran from 4 to 7 (36 at 4, 197 at 5, 63 at 6, 4 at
7; 1,535 in all). The depths from `21772ab9` ran from 5 to 10 (6 at 5, 126
at 6, 140 at 7, 22 at 8, 4 at 9, 2 at 10; 1,998 in all). 279 of the 300
depths changed: one fell by 1, 122 rose by 1, 128 by 2, 26 by 3 and 2 by 4.
On `21772ab9` the sample takes 25,484,434 nodes at the depths from `9772649`
and 160,011,057 at its own; node totals are exact. A full pass at the depths
from `21772ab9` took roughly 12 times as long as a pass of the calibration
base `950e06e` at the depths from `9772649`. That time is rough: the passes
were timed in turn on one machine under load from other work. What this
meant for the time threshold is under
[On the depths from `21772ab9`](#on-the-depths-from-21772ab9).

The depths from `9e7dad8a` run from 5 to 10 (5 at 5, 103 at 6, 160 at 7, 26
at 8, 3 at 9, 3 at 10; 2,028 in all). Against the depths from `21772ab9`,
32 of the 300 changed: one fell by 1 and 31 rose by 1. On `9e7dad8a` the
sample takes 143,760,183 nodes at the depths from `21772ab9` and 163,882,836
at its own; node totals are exact. The times measured at these depths are
under [On the depths from `9e7dad8a`](#on-the-depths-from-9e7dad8a).

The sample with the depths from `9772649` is `strength/ordering-sample.tsv`
at `09ee0854`. To reproduce it, draw with the revision that supplied its
depths:

```sh
strength/tools/ordering draw /tmp/fisher-ordering-joined/games.jsonl 9772649 \
  > /tmp/fisher-ordering-earlier-sample.tsv
git show 09ee0854:strength/ordering-sample.tsv | \
  cmp - /tmp/fisher-ordering-earlier-sample.tsv
```

The sample with the depths from `21772ab9` is the file at `9e7dad8a`. It
reproduces the same way:

```sh
strength/tools/ordering draw /tmp/fisher-ordering-joined/games.jsonl 21772ab9 \
  > /tmp/fisher-ordering-21772ab9-sample.tsv
git show 9e7dad8a:strength/ordering-sample.tsv | \
  cmp - /tmp/fisher-ordering-21772ab9-sample.tsv
```

## Tactical puzzles (D139)

The generated file retains the original `Made by` path in its header.
The SHA-256 in the strength record covers every byte, including that header.

[`verification/expectations/tactical-puzzles/tactical-puzzles.tsv`](../verification/expectations/tactical-puzzles/tactical-puzzles.tsv)
holds 1,000 published Lichess puzzles with no mate theme. Run
`strength/tools/puzzles <revision>` from a checkout that contains the file, with
Python 3.9 or newer and Cargo. The script builds the revision in release and
plays every puzzle in one fresh process. For each puzzle it sends
`ucinewgame`, waits for `readyok`, then sends `position fen` and
`go depth 4`. A puzzle is solved when `bestmove` is exactly the published
move.

The script plays the puzzles twice, each time in a new process. It stops
with an error if any `bestmove` differs between the two runs. Otherwise it
prints the count, the time for the first run, a row for
`records/puzzle-records.tsv` and the IDs of the solved puzzles. The count needs no
hosted runner, because a depth limit makes it the same on every machine.

`records/puzzle-records.tsv` is a record, not a gate. Add a row for a revision whose
pull request makes a claim about the count, as fisher-esh does under D139,
and compare only rows with the same puzzle file SHA-256. At a fixed depth a
revision that searches past the horizon visits more nodes, so a higher
count shows that it reads tactics better, not that it plays stronger. The
gain test settles strength.

| Field | Meaning |
|---|---|
| `commit` | The commit of fisher that was measured. |
| `count` | Puzzles solved at `go depth 4`, out of 1,000. |
| `date` | The day of the measurement. |
| `puzzles_sha256` | The SHA-256 of `verification/expectations/tactical-puzzles/tactical-puzzles.tsv` that was measured. |

The first row is `main` at `99f76ba` (fisher-dlc). It solved 649 of 1,000.
The first run took 2.8 s on an Apple M5 Max, and a second
invocation gave the same count and IDs. Two deliberately broken builds
qualify the script. Each is one commit on `99f76ba`, kept reachable by a
lightweight tag and never merged:

| Tag | Commit | What it sends | Result |
|---|---|---|---|
| `puzzles-qualification/first-legal-move` | `7d4c266f1f3135f46890d46fa25d05f9ccc22b14` | The first legal move of the position | 60 of 1,000 |
| `puzzles-qualification/clock-move` | `e3a1b6e24cb072ccd1b649c7bc238d1118a29fc6` | A legal move chosen by the clock | Stopped: `bestmove` changed on 757 puzzles |

```sh
git fetch origin 'refs/tags/puzzles-qualification/*:refs/tags/puzzles-qualification/*'
strength/tools/puzzles puzzles-qualification/first-legal-move
```

## Taking a measurement

Dispatch the **Strength series** workflow by hand when cutting a release
or when a revision's strength claim warrants a record. Skip it as proof on
everyday pull requests. Give the measured revision, conditions 3 or 4, and
an opponent revision.
Do not dispatch conditions 4 until `fisher-y97` closes.
Leaving the opponent blank uses the measured revision from the last record
under those conditions.

Each of `range-01` through `range-20` plays a contiguous range in opening
order, with four games at a time. The ranges have 100 openings under
conditions 3 and 25 under conditions 4. `repeat-01` plays the first range
on a separate hosted runner. The last job checks the expected games and
compares the repeat. It prints a tab-separated record and saves the
record and joined games in the `strength-record` artifact. Add the
printed line to `records/records.tsv` in a pull request.

Artifacts expire after 90 days. A new dispatch reproduces the games. “Re-run failed jobs” joins ranges from different attempts and keeps the first attempt's date.

A series uses up to 11 hosted runners at once. The `plan` and `join`
jobs run on either side of the playing jobs. Ordinary series dispatches
share one queue across branches. A second and third dispatch remain pending in
Actions while the first runs. GitHub starts them one at a time, usually in
queue-entry order, but does not guarantee that order. Up to 100 runs can
wait. When the queue is full, additional dispatches show as canceled in
the Actions run list.
[GitHub Actions concurrency](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)

For conditions 3, the D89 pairing of `eebafa7` against `8ad2ee5` projects to
about **2 hours 47 minutes on eleven runners** or **3 hours 55 minutes on eight
runners**, plus any wait for runners.
[D89 projection](https://github.com/fernandobandeira/fisher/pull/183)

The earlier conditions-4 estimate of about **1 hour 26 to 30 minutes** on
eleven runners comes from series between two plain-minimax revisions.
Conditions 3 and 4 share a 152-minute playing-step limit. A conditions-4 range
for the D89 pairing projects to about 163 minutes (fisher-y97).

These estimates assign the 21 playing jobs in matrix order, from
`range-01` through `range-20` and then `repeat-01`, to the first available
runner and add the observed plan and record times.
The earlier 45-minute estimate used two plain-minimax
revisions, `a5dac71` and `4fd3002`, in runs
[45698177264](https://github.com/fernandobandeira/fisher/actions/runs/45698177264)
and [45713248835](https://github.com/fernandobandeira/fisher/actions/runs/45713248835).
The PGNs show about 55 plies per game in both the earlier and later series.
Each engine searches one million nodes per move, so the time per move is
one million divided by its nodes per second. Plain minimax took about
0.26 seconds per move. Alpha-beta before ordering (`8863d08`, fisher-4yn.2)
took 0.64 seconds per move, about 2.4 times as long. With the last principal
variation, captures and killer moves first (`55915a4`, fisher-707.4 through
fisher-707.6), it took 1.22 seconds per move, about 1.9 times as long per
node as `8863d08`. Since only one engine in the pairing uses those ordering
rules, they add a factor of about 1.45 to the time for the pairing.

The earlier 101.9-minute conditions-3 projection used the completed series of
`55915a4` against `8863d08` and eleven runners. Slower CPUs can extend the run.
[Run 46170668847](https://github.com/fernandobandeira/fisher/actions/runs/46170668847)

Conditions 4 project to 85.6 and 89.8 minutes using runs
[45698173508](https://github.com/fernandobandeira/fisher/actions/runs/45698173508)
and [45713145494](https://github.com/fernandobandeira/fisher/actions/runs/45713145494).

While a series plays, 9 of the account's 20 hosted slots remain available.
One PR can start seven required jobs together. A merge followed by update
pushes on waiting PRs, or a stack pushed together, can still make PR checks
wait for a runner.

Before building, each playing job installs the two revisions' pinned Rust
channels with the minimal profile in a fresh Rustup directory on the hosted runner.
The release builds explicitly use those installations.

For a clocked match by hand, check out the revision to measure and run
`strength/tools/measure stockfish /tmp/fisher-against-stockfish` with fastchess,
Stockfish and Python 3 with `chess==1.11.2`. Give a new directory for the
games. The script sets Stockfish's `UCI_Elo` to 1320 (conditions 2).
For conditions 6, use the same fastchess command with
`option.UCI_Elo=1800`. Change the opponent name to `stockfish-1800`
and record the new setting in the opponent field. The script itself
only plays at 1320.

## What a record says

Each line of `records/records.tsv` describes one match, from the measured revision's point of view.

The four alpha-beta records name the squash commit `5c5d6cf`. The conditions 4
series and both conditions 2 matches were played on `1a2d03d`, which has the
same tree. The conditions 3 series was played on `d15ccc2`, whose only engine
difference was a clock forecast factor that has no effect under a node limit.
Its record was joined locally from the artifacts of
[run 45876884742](https://github.com/fernandobandeira/fisher/actions/runs/45876884742)
after the played revision became unreachable to the record job.

| Field | Meaning |
|---|---|
| `date` | The day the match was played. |
| `revision` | The commit of fisher that was measured. |
| `opponent` | The commit of fisher it played, or the name Stockfish gives itself over UCI and its `UCI_Elo` or depth limit. |
| `conditions` | Which set of conditions below the match was played under. Only records with the same number can be compared. |
| `games` | Games in the record, excluding the repeat. |
| `won`, `drawn`, `lost` | Results for the measured revision. |
| `score` | The share of the points it took, in percent. A draw is half a point. |
| `queen_ahead_won`, `queen_ahead_drawn`, `queen_ahead_lost` | Results of the games in which it was a queen ahead. |
| `abnormal_endings` | Games whose PGN `Termination` tag is not `normal`: an engine crashed, played an illegal move or lost on time. Either engine may be at fault; the PGN says which. |
| `elo_difference`, `elo_interval` | The Elo difference and its 95% interval. A positive difference means the measured revision scored above 50%. Conditions 1, 2, 5 and 6 use the values printed by fastchess. The series computes them from the opening pairs and can print `inf` or `nan` for a one-sided score. |
| `runner` | The version of fastchess that ran the games. |
| `speed_ratio` | The median over the 20 playing ranges of measured to opponent bench speed on the same machine. Empty for conditions 1, 2, 5 and 6. |

A revision was a queen ahead in a game if its material minus the opponent's was at least 900 in two positions in a row, so that the lead outlasted a reply. The queen-ahead count uses fixed piece values: pawn 100, knight 300, bishop 300, rook 500, queen 900. The queen-ahead games it drew or lost are the games it failed to finish. The count does not say why: it may have been unable to give checkmate, or it may have blundered later.

`tools/summarise.py` replays the moves in the PGN with python-chess and stops if one is illegal. That checks the PGN, not the engines: when an engine plays an illegal move, fastchess ends the game, leaves the move out of the PGN, and the game is counted in `abnormal_endings`.

## Conditions

### 1 (closed)

- 400 games: each of the 200 positions in `positions/openings.epd` once with each color, in the order of the document.
- A game ends by checkmate, stalemate, threefold repetition, the fifty-move rule or insufficient material, or abnormally when an engine crashes, plays an illegal move or runs out of time. No game is adjudicated on its score, and no engine resigns.
- fisher gets a clock of 600 seconds plus 10 a move and no other limit. Revisions before `fisher-5sg.10` ignore the clock and search to their own fixed depth. The clock lets fastchess end a game if fisher hangs.
- Stockfish runs with `UCI_LimitStrength` on and `UCI_Elo` 1320, the lowest it allows, on one thread with a 16 MB hash and a clock of 10 seconds plus 0.1 a move.
- Eight games run at a time. Stockfish is on a clock, so a busy machine weakens it; run nothing else heavy during a match against it.

The conditions do not fix the Stockfish version or the machine. Compare two records against Stockfish only if `opponent` reads the same in both, and treat records from different machines with care.

### 2

Both engines get 10 seconds plus 0.1 seconds a move. The other conditions are the same as in conditions 1.

The last recorded revision under conditions 1, `dbe9113`, is measured again under conditions 2 so both sets of records include it. It ignores its clock and may lose games on time. Those games count toward `abnormal_endings`.

The 2026-12-11 row for `21772ab9` is a replay. On 2026-12-07 the same
revision won 376 games, drew 9 and lost 15 against Stockfish 19 at 1320
(95.1%). Stockfish lost seven games on time. The match note in fisher-r6y
reported other work on the machine and called for a replay before adding
a row. Stockfish lost one game on time in the replay.

### 3 and 4

| Conditions | Nodes for each move | Openings | Games |
|---|---:|---:|---:|
| 3 | 1,000,000 | 2,000 | 4,000 |
| 4 | 10,000,000 | The first 500 of the same list | 1,000 |

Each opening is played once with each color between two revisions of fisher.
Every `go` carries only `nodes N`. The games have no time control, score or
move-count adjudication, tablebase adjudication, or resignation.

### Play a range by hand

Put fastchess v1.8.3-alpha (`d7b47e8`) on `PATH`, then install the pinned
Python dependencies and run the series from a checkout with two distinct
revisions and enough of their ancestry to verify that both include
`4fd3002`, where fisher began to obey `go nodes`.
Both revisions must include `4fd3002`.

```sh
python3 -m venv /tmp/fisher-series-venv
. /tmp/fisher-series-venv/bin/activate
python3 -m pip install --only-binary :all: --require-hashes -r strength/tools/series-build-requirements.txt
python3 -m pip install --no-build-isolation --no-deps --require-hashes -r strength/tools/series-requirements.txt
strength/tools/series --concurrency 4 -- a5dac71 4fd3002 3 1 100 /tmp/fisher-series-3
```

Give the measured revision, opponent revision, conditions, first opening
(starting at 1), opening count, and a new directory. The script builds each
engine from its commit. Set concurrency to the number of games to play at
once, up to the machine's core count. The default is one.

The directory holds the PGN, fastchess log and ordered game data. To compute
the digest from the PGN, encode each game as a compact JSON array containing,
in order, the opening's one-based line number in `positions/series-openings.epd`, the opening FEN, White's
full commit, an array of UCI move strings, the result, and the termination.
Use ASCII escaping for JSON strings, no spaces around separators, and one
line feed (byte `0x0a`) after each array, including the last. Write the games
in ascending opening number, with the measured revision's game as White first
for each opening. The SHA-256 covers these concatenated bytes, which the
script writes to `games.jsonl`.

To validate an existing PGN and print its digest, pass `--pgn path/to/games.pgn`
before `--` with the same revisions and range and a fresh output directory.
An incomplete range, a recorded clock control, an abnormal ending, or a result
unsupported by the final position produces no digest.

Pass `--bench` to time both builds before playing. The jobs that play for a
series record always do this. Each job runs `fisher bench` on each build
once to warm up, then measures five samples per build, alternating which
build goes first in each pair.
Fishtest uses engine-reported milliseconds. Fisher’s bench reports only
nodes, so each sample divides the node count by wall time. The job
divides the measured median nodes per second by the opponent median.
The final record uses the median of the 20 range ratios. The repeated
range does not contribute. [Fishtest worker bench](https://github.com/official-stockfish/fishtest/blob/ea59d0c793613882480198bf5402401054046ad7/worker/games.py#L521-L538)

### 5 (Stockfish at depth 1)

Play the first 50 positions in `positions/series-openings.epd` in order, once with
each color. Run eight games at a time. Give fisher 250,000 nodes per move
and Stockfish a depth limit of 1, one thread and a 16 MB hash. Neither
engine has a clock. Use no `UCI_Elo` setting, adjudication or resignation.

The 2026-12-07 trial on an Apple M5 Max was first recorded in fisher-4b2.
The runner version comes from that note. The saved match log omits the
build string.

### 6 (Stockfish at UCI_Elo 1800)

Use conditions 2 and change only Stockfish's `UCI_Elo` from 1320 to 1800.
Both engines get 10 seconds plus 0.1 seconds per move.

## Outside match against Stockfish 19

Use **Outside match** to compare how two fisher revisions score against
the same Stockfish on one hosted Linux x86-64 runner. The match gives no
rating or verdict. Only the [clocked SPRT](#clocked-sprt) against the base
can settle a claim of strength.

### Run the comparison

In GitHub Actions, select **Outside match** and **Run workflow**. Choose
`main` for the workflow. Enter the starting revision in `base` and the
revision you want to compare in `measured`. Use full commit IDs so both
choices are fixed before play. They must name different commits.

The [match script](tools/outside_match.py) verifies the pinned
Stockfish 19 archive and opening file, the engine’s identity and its options.
Stockfish uses `Threads=1`, `Hash=16` (16 MB), `UCI_LimitStrength=true` and
`UCI_Elo=1800`. Each engine gets 10 seconds plus 0.1 seconds per move.
There is no other limit, adjudication or resignation.

Each release build plays all 200 positions in [openings.epd](positions/openings.epd)
in file order, once as White and once as Black. Two games run at a time.
For positions 1–20 the base plays all 40 games before the measured build
starts. The builds switch order every 20 positions through position 200.

### Read the result

Open the job summary or `summary.md` in the `outside-match-<run ID>-<attempt>`
artifact. It also holds `manifest.json`, PGNs, fastchess logs and commands.
Use only an attempt with `status` set to `complete` in the manifest. All 800
games must pass validation in that attempt, 400 per build. After a failure,
check any available logs and rerun the whole comparison. Never join attempts.

The summary lists wins, draws and losses, with forfeits by engine and cause.
It counts losses that fastchess awards for running out of time, crashing,
stalling or making an illegal move. A missing result invalidates the attempt.

Score is points divided by games, with one point per win and half per draw.
For each opening, divide each build’s points from both colors by two.
**Measured minus base** averages the 200 differences between these opening
scores in percentage points. Each standard error is the sample standard
deviation divided by √200. Use the opening scores for each build and the
200 paired differences for the comparison.
The measured/base score ratio is undefined if the base scores zero.
The series reports bench speed separately as `speed_ratio`.

Compare scores only within one attempt. Stockfish’s move choices and runner
load can vary. Keep these results out of `records/records.tsv` and separate from
local matches under conditions 6, which run eight games at a time.

## Identical games under a node limit (D80)

For a change that must keep the bench signature, dispatch **Strength series** from `main`
with `identical_games` enabled and conditions 3. Give the changed revision
and the revision it is based on as the opponent. Use full commits or
`origin/<branch>` for both. Ten hosted jobs play openings 1 through 100,
ten openings per job, with four games at a time and one million nodes per
move. The slowest playing range in the hosted qualification took about
90 minutes against a 152-minute playing limit. The node limit keeps the games
independent of runner speed.
The dispatch branch supplies the judge. Always select `main` so the PR
under test supplies only the engine revision. Identical-games dispatches
have their own queue.

The final job validates and joins all 200 games and compares the two UCI move sequences
for each opening in order. The engines exchange colors between the games.
On a difference, the check fails and prints the first opening and ply after
the opening, the side to move, and the move each engine played for that side.
If a game ended at the common prefix, its engine is shown with `<no move>`.
Missing or invalid games fail validation. A pass means every pair played the
same moves and the measured revision took exactly half the points.

Use the run verdict and link in the claims table. Each `series-range-*`
artifact keeps its PGN, fastchess log and any validated game data, including
files available after a playing failure. The `identical-games` artifact
keeps the joined PGN and validated games even when the moves differ.

With the [range dependencies](#play-a-range-by-hand) installed, run the
same check locally in one command:

```sh
strength/tools/series --identical-games --concurrency 4 -- <measured> <opponent> 3 1 100 /tmp/fisher-identical-games
```

Use `--pgn path/to/games.pgn` before `--` to replay a saved PGN with the
same revisions and range. Replay rejects a recorded clock control.
The PGN does not record the node budget, and conditions 3 and 4 share
the same openings. A replay verdict reports move equality on the given PGN.
A shorter range can exercise the command locally. D80 uses all 100 openings.

## How far to trust the numbers

Under a node limit, repeating the series gives the same games. The Elo
interval estimates how far the result might move with other openings.
Each opening contributes the mean score of its two games. The series
uses the mean of these pair scores and the 95% normal interval from their
variance. It converts the score and the two endpoints of the score interval
to Elo. The `elo_interval` field stores half the width of the Elo interval.
A mirror match scores exactly half on every pair, so its observed pair
variance is zero.
[fastchess paired Elo](https://github.com/Disservin/fastchess/blob/d7b47e8dec6b564aaf4cbb2922ab37e6c6761e75/app/src/matchmaking/elo/elo_pentanomial.cpp)

A node limit gives no credit for speed. The ratio compares the two builds
on each machine to catch large slowdowns. Treat values within about 1%
of 1 as noise. The first series had per-range ratios of 0.9813–1.0175 under
conditions 3 and 0.9557–1.0826 under conditions 4.

The four speed ratios in `records/records.tsv` dated 2026-11-25 and 2026-11-26 used
one direct search to depth 4 per position. For the two ratios near 0.19
(0.1927 and 0.1905), alpha-beta searched 94,178 nodes and plain minimax
searched 11,024,485.
[#123](https://github.com/fernandobandeira/fisher/pull/123) (`f15ffdf3`)
changed the bench to iterative deepening to depth 5, which totalled 4,401,572
nodes at that revision. The three speed ratios dated 2026-11-28 and 2026-11-29
used that depth-5 bench. Comparing ratios across #123 mixes workloads.

On 2026-11-27, a local check of `77cbff8` on an Apple M5 Max measured 1.9 ms
to start fisher and quit, and 32 ms for the whole depth-4 bench. Both times
are medians of 15 runs. That check established neither the cause of the low
ratios nor the share of process startup in bench time on hosted runners.

On 2026-12-15 UTC,
[run 49437029159](https://github.com/fernandobandeira/fisher/actions/runs/49437029159)
timed release builds of `f3c86967` (measured) and `21772ab9` (opponent) by two
methods on one hosted Ubuntu 26.04 runner with an AMD EPYC 9V74 processor.
Each method warmed up both builds once, then took five samples per build,
alternating which build went first.

The run first called `measure_speed` from `strength/series` at `f3c86967`
once, the same timing a series job performs for one range. A complete
series record takes the median of the 20 range ratios, excluding the repeat.

The script then timed direct searches. For each search it
started a new UCI game and sent `go nodes 3000000` from the starting
position. It divided the requested 3,000,000 nodes by the seconds until
`bestmove`. Both builds check the limit before each node. The last UCI
`info` count covers only the finished depths.

The [workflow at `5240c93f`](https://github.com/fernandobandeira/fisher/blob/5240c93f45680149b6c92825a103166e86ccf8d1/.github/workflows/strength-series.yml)
contains the timing script. Its unmerged experiment branch may disappear.
The [first commit of #360](https://github.com/fernandobandeira/fisher/pull/360/commits/1b2dc579186247ca5a3d6c6b95013b8989f5c512)
preserves all 20 timed samples after the run log expires.

| Method | What each sample times | Measured median (nodes/s) | Opponent median (nodes/s) | Ratio (measured to opponent) |
|---|---|---|---|---|
| Series | `fisher bench` from process start to exit, 403,124 nodes for the measured build and 608,223 for the opponent | 484,602.966 | 236,569.222 | 2.048461594 |
| Direct | `go nodes 3000000` to `bestmove`, excluding process startup and exit | 563,842.047 | 300,325.883 | 1.877434074 |

A ratio above 1 means the measured build searched more nodes per second.
The series ratio minus the direct ratio is +0.171027520.

That is one run on one runner with one pair of builds. The series searched
six positions to depth 5. Direct search used one position with a 3,000,000-node
limit. The run does not show what causes the difference between the two
ratios. No tolerance for that difference was agreed before the run, so it
gives no verdict on whether the ratios agree.
Neither ratio judges a claim of strength. See [Clocked SPRT](#clocked-sprt).

Scores against Stockfish under conditions 1, 2 and 6 vary from match to
match. None of the Stockfish matches establishes an Elo rating for fisher.
A score near 0% or 100% says little about how large the strength difference
is.

## Where the openings come from

`positions/openings.epd` holds 200 positions from `noob_3moves.epd` in [official-stockfish/books](https://github.com/official-stockfish/books) at commit `37751b0`, which that repository publishes under CC0. Each is a position after three moves by each color. fastchess drew them at random with `-srand 20261123` for the first match, before any result was known, and they are kept in the order it drew them.

The source for `positions/series-openings.epd` is
[`noob_3moves.epd.zip` at `37751b08db745aa02babfa74056dd1168b9da803`](https://github.com/official-stockfish/books/blob/37751b08db745aa02babfa74056dd1168b9da803/noob_3moves.epd.zip)
([raw download](https://raw.githubusercontent.com/official-stockfish/books/37751b08db745aa02babfa74056dd1168b9da803/noob_3moves.epd.zip)),
published under CC0. The archive SHA-256 is
`68fe2691e0876d0de54fffb68c797e752138d5ed363beab2ac6ca34be68ee9f3`.
Verify it before extracting `noob_3moves.epd`, whose SHA-256 is
`2011193b4854e9a8cfdc05312ca2dbaffa6ceae3abbdee20e2ead2a18a603347`.
The source has 150,932 distinct lines, each ending in a line feed.

For each line, remove its line feed and compute the lowercase hexadecimal
SHA-256 of the UTF-8 text `20261125:` followed by that line. Sort the lines
by that hash in ascending order. Write the first 2,000, with one line feed
after each, in that order. The seed `20261125` and draw were fixed before
any games were played.

| Openings | SHA-256 |
|---|---|
| First 100 | `e3b9fbc279c52b03e8c2f6ac6a6687f1d1d3fd63a0250ed362b08b5535ee0c42` |
| First 500 | `4c35b0ae9ae0783d1e344e896666a28a8006f84cfb8947ce4c22145019130130` |
| All 2,000 | `df2c41c8b88e220050d5de4462b4838f6eaff1a809f4d6f159860624fee7555a` |

## Clocked SPRT

The gain test settles "this change plays stronger" with SPRT bounds of
0 and 10 Elo. The no-loss test settles "this change does not play weaker"
with SPRT bounds of -10 and 0 Elo. Both tests set a 5% error rate in each
direction.

Both engines get 10 seconds plus 0.1 seconds per move. The two revisions
seed the draw from the published opening positions. The draw leaves out
the positions of the node-limited series. Each opening is played once with
each color. The points from both games are one observation. See
[how the openings are drawn](tools/clocked-sprt.md#draw-the-openings).

The judge counts pairs in draw order. The first log-likelihood ratio at
or beyond either threshold decides the verdict. The upper threshold is
log(19) for a pass and the lower threshold is -log(19) for a fail. The
jobs finish their requested ranges and keep games beyond the deciding
pair. The result is inconclusive if neither threshold is reached in
10,000 pairs.

Dispatch **Clocked SPRT** from the repository's default branch. Give the
measured revision and the gain or no-loss test. Use a commit ID or
`origin/<branch>` for the measured revision and opponent. A bare branch
name does not resolve in the checkout. A commit on a throwaway branch must
stay reachable until all replays of its games are done. A blank opponent
uses the merge base with `main` (the first parent for a revision already
on `main`). Set the first opening to 1 for a new test. The default request
is 1,000 pairs.

Enable `syzygy` to give both engine configurations the complete 3–5-piece
Syzygy set. One preparation job populates the cache on a miss. Each playing
job restores it and verifies the names and SHA-256 checksums of both the
committed and downloaded files before passing SyzygyPath. Fastchess skips
the option for an engine that does not declare it. Tablebase adjudication
stays off. The plan keeps the digest of the two table lists, and the record
row includes it in `detail`.

To reproduce the digest in the [recorded runs](records/sprt-records.tsv), use
the files at the workflow revision. The files live in `test-data/syzygy/` before
the repository layout change and in `verification/fixtures/syzygy/` afterward. Compute SHA-256
over the full bytes of each file separately. Concatenate the raw 32-byte
digest of `download.tsv` followed by the raw 32-byte digest of `SHA256SUMS`.
Hash those 64 bytes with SHA-256 and write the result in lowercase hex.

Each playing job runs two games at a time over at most 50 pairs. Up to
eight playing jobs run at once here and 11 run at once in a strength series.
The workflows have separate queues and share the account's hosted-job limit
with other workflows. At both caps they use 19 of the account's 20 slots.
For standard runners GitHub lists 20 concurrent jobs on Free and 40 on Pro.
[GitHub Actions job concurrency limits](https://docs.github.com/en/actions/reference/limits#job-concurrency-limits-for-github-hosted-runners)

The qualification played 256 pairs of `5c5d6cf` against `8b9c254` in
4 minutes 59 seconds of elapsed workflow time. The gain test counted 104
pairs. The last self-match dispatch played 376 pairs in 7 minutes 34
seconds and the gain test decided at cumulative pair 167. The last
self-match dispatch, the predecessor match and the 1,180- and 130-iteration
matches used about 7.3 to 7.7 runner-seconds per pair at two games at a
time. This includes building both engines. Treat it as a floor for later
revisions that use more of their clock. In these matches `5c5d6cf` spent
about 0.12 seconds per move from a starting allowance of about 0.43 seconds.
The hosted replays took 28 to 32 seconds each.
See the [predecessor run](https://github.com/fernandobandeira/fisher/actions/runs/46001457732),
the [self-match continuation](https://github.com/fernandobandeira/fisher/actions/runs/46000161044)
and the [qualification rows](records/sprt-records.tsv).

For a revision that spends its clock, estimate 20 to 30 runner-seconds
per pair, or about 17 to 25 minutes of play per 50-pair range. Each playing
job has a 100-minute limit. Restoring the Syzygy cache can take up to 10
minutes of that budget. The playing step still has a 75-minute limit.

After **no verdict yet**, keep the same revisions and test, set the first
opening to the next unplayed one, and enter the last run's numeric Actions
ID in `previous_run`. The plan replays the cumulative prefix from opening
1 and refuses a continuation if it already has a verdict or is incomplete.
It also refuses a continuation with a different Syzygy setting or digest.
The first hosted continuation added openings 9 through 24 to the first
eight pairs and named both runs in its record. A local replay of the
joined games reproduced the judge output byte for byte.
[First dispatch](https://github.com/fernandobandeira/fisher/actions/runs/45999763856)
and [first continuation](https://github.com/fernandobandeira/fisher/actions/runs/45999957928).

To replay a run, give its Actions ID in `replay_run`. Keep the revisions
in their original order. Start at opening 1 and include the full
cumulative range the run requested, even if some games are missing.
A replay plays no games. It inherits the original Syzygy setting and
prints a notice if the dispatch requests a different setting.

To recover a run with no row or only void rows, keep its test and view.
For example, leave `opponent_view` selected when recovering a replay
that scored the original opponent's points. Changing the test or view,
or replaying a run with any non-void result, requires a
[declared qualification](#qualification-declarations).

Both `previous_run` and `replay_run` require a manual dispatch of this
workflow from the default branch. They use the attempt with a non-void
result, including **no verdict yet**. Otherwise they use the latest
attempt that saved a plan or played games.

To check the arithmetic locally, pass the cumulative `games.pgn` from
the record artifact to `strength/tools/clocked-sprt --pgn`. Keep the revision
order and the full range starting at 1. Choose either test and add
`--opponent-view` to score the opponent's points. A local replay leaves
the hosted result unchanged. See the
[local replay instructions](tools/clocked-sprt.md).

### A verdict stands

A pass, a fail and an inconclusive result are final. Swapping the two
revisions, choosing the other test or changing the Syzygy setting still
counts as testing the same two revisions.

Before play, the plan job reads [`records/sprt-records.tsv`](records/sprt-records.tsv)
from the latest `main` and checks the saved plans and records of manual
dispatches on the default branch. A later plan can read a printed row
once the run uploads it or the row reaches `main`. A recovery row counts
for the original attempt. After the artifacts expire, the merged record
determines the result.

| Dispatch | What the plan job requires |
|---|---|
| New test from opening 1 | No earlier planned attempt for these two revisions, or an undisputed recorded void for each one. |
| Continuation with `previous_run` | The run you name played games and has **no verdict yet**. Its games must still be available. A final result or an outstanding plan without a row for these revisions blocks play. |
| Recovery with `replay_run` | The same test and view, with no non-void result for the run being recovered. |
| Other hosted replay | A [declared qualification](#qualification-declarations) matching the source run. |
| “Re-run all jobs” or “Re-run failed jobs” | Each earlier attempt of this run needs a recorded void, either directly or through recovery. The original request must still match and pass the checks above. |

For continuations and recoveries, the plan job checks every run back
to opening 1. Any competing continuation must have recorded void.
If a retained result contradicts a merged void for the same run and
attempt, the plan job blocks every pair the two records name. The void
can come from the attempt itself or from a recovery. If older workflows
played two independent tests of the pair without recording either,
neither can be recovered by replay and the pair stays blocked.

On a rerun, each playing job checks the request before play and the
record job checks it before printing a row. Actions can list earlier
jobs again. If a partial rerun carries over the plan and its jobs are
canceled or refused before play with no new artifacts, the original
result stands. If the original attempt has a saved plan and no row,
recover that attempt.

If a partial rerun played games, only its own ranges count for that
attempt, even during recovery. A continuation adds them to the earlier
games. A replay reads only the saved games.

Use a **new dispatch** in these cases because no test started.
The original run still needs a recorded void for every earlier
attempt before it can rerun.

- Planning failed before producing a plan and nothing played.
- Actions shows a setup failure or cancellation before the planning
  step succeeded. Downstream jobs were skipped and there is no evidence
  of a saved plan, play or a record.
- The plan job failed and Actions shows that the plan upload failed.
  There was no play, no record and no artifact contradicting that failure.
- Actions canceled the run before any jobs started and lists no artifacts.

A playing artifact (`sprt-<attempt>-<first>`) is evidence of play even
when Actions lists it as expired. Neither cancellation nor expiry
establishes a void. After cancellation the record job can still
report void for missing games. Only a recorded void permits a retry.

If an attempt has a saved plan but printed no row,
[recover the attempt](#record-and-artifacts) by replay. If the games
expire before recovery or continuation after **no verdict yet**, the
two revisions remain blocked.

A GitHub error or an inconsistent list of runs or artifacts stops
planning. Dispatch again once the error clears.

If the plan job succeeded or play began and no plan, record or recovery
survives, `Missing SPRT history` blocks every new dispatch. The same
block applies if Actions canceled the run after the planning step
succeeded and no evidence survives, or if a successful run has neither
listed jobs nor surviving evidence.

Check the named run and attempt against [`records/sprt-records.tsv`](records/sprt-records.tsv).
If you can verify the printed row, restore it in a
[record pull request](#record-and-artifacts) subject to the usual audit.
Otherwise report the missing data and leave the block in place.
Never delete a run or row, invent a void or use a local replay to
supply or override a result.

A rerun uses the workflow and scripts of the original commit, which
may predate these checks. `scripts/check` runs
`strength/tools/hosted-sprt audit strength/records/sprt-records.tsv` to check rows in
file order, including rows from older workflows and rows added by hand.
The header and first 13 rows through run 46013930062 must stay byte for
byte unchanged. They count when the audit checks each later row.

### Qualification declarations

A qualification match tests the judge and can use two revisions that
already have a final result. Before the first game, declare the match
and each planned reading of its games in
[`verification/expectations/sprt/sprt-qualifications.tsv`](../verification/expectations/sprt/sprt-qualifications.tsv).
Give the corresponding `id` in the `qualification` input.

| Field | Meaning |
|---|---|
| `id` | The name given in the `qualification` input. |
| `decision` | The decision that calls for the match, such as `D79`. |
| `measured`, `opponent` | Full commits in playing order. |
| `test`, `view` | Gain or no-loss, and the measured or opponent view. |
| `reads` | Empty for a match that plays. For a replay, the `id` of the played match whose games it reads. An opponent view needs one. |
| `expected` | The result fixed before play, which is pass, fail or inconclusive. |

Merge the declarations before dispatch. A commit that changes this
protected file needs a `Guard-Change` line. The plan job checks the
revisions, test and view against the declaration at the dispatched
commit. The replay declaration must already be present at the commit
that dispatched the first run of those games.

For the first reading under a replay declaration, set `replay_run` to
the playing run with the final result for the match named in `reads`.
Read the full chain from opening 1. A recovery replay or an earlier
run with **no verdict yet** cannot supply that first reading.

To [recover the reading](#record-and-artifacts), set `replay_run` to
the last replay that saved a plan and printed no row. Keep the same
test and view.

One declaration covers one match. A continuation or recovery inherits
its declaration, so you can leave `qualification` blank. The
[retry rules](#a-verdict-stands) still apply. The row gives
`qualification <id> (<decision>)` in `detail`. Compare the result with
`expected` in the saved plan.

The matches below predate declarations. Their rows stay as they are.

### Qualification on hosted runners

The self-match showed no detectable advantage for either side. Its 95%
intervals still allow a small advantage.

All slow copies add the same loop once per searched node. Local timing
divides the median wall time of five `go nodes 3000000` searches from the
starting position by the baseline median. Hosted timing sums the nodes and
milliseconds reported in the engine-attributed UCI `info` entries in each
fastchess log. Divide the baseline's nodes per millisecond by the copy's.
Fastchess logs these entries when a principal variation continues past a
threefold repetition. They sample those searches, and a search can
contribute more than one entry. There were 35 to 218 entries per job for
the two new measured copies, and 35 to 279 per engine per job across all
four runs. Grouping by engine, starting position and the moves played gives
22 to 129 distinct searches per engine per job. Using the median of the
last logged rate per search gave slowdown ratios within about 10% of
the ratios from summed nodes and time.

| Loop iterations | Revision | Local slowdown | Hosted slowdown overall (per job) | No-loss result |
|---:|---|---:|---:|---|
| 1,180 | `a30d6ba` | 16.26× | 5.09× (4.09–5.56×) | Fail at pair 104, -76.37 Elo ([run 46002462277](https://github.com/fernandobandeira/fisher/actions/runs/46002462277)) |
| 130 | `998f9a4` | 2.17× | 1.34× (1.23–1.41×) | Fail at pair 135 ([run 46003154219](https://github.com/fernandobandeira/fisher/actions/runs/46003154219)) |
| 6,400 | `bcd0b83` | 88.41× | 22.40× (17.27–26.57×) | Fail at pair 104 ([run 46013121250](https://github.com/fernandobandeira/fisher/actions/runs/46013121250)) |
| 380 | `057bf56` | 5.80× | 2.35× (2.02–3.75×) | Fail at pair 104 ([run 46013930062](https://github.com/fernandobandeira/fisher/actions/runs/46013930062)) |

The 1,180- and 130-iteration copies ran 5.09 and 1.34 times slower on the
hosted runners. The 6,400-iteration copy met D82's requirement of more
than fifteen times slower in every job and failed the no-loss test.

Each overall ratio pools the jobs in that run. It depends on the mix of
processors that played. The lowest ratios in the 6,400-, 380- and
1,180-iteration runs were 17.27×, 2.02× and 4.09× on the Xeon 8573C.
The 3.75× job was the only one on a Xeon 8370C. Across its sampled
searches, the 380-iteration copy ran at about half its usual node rate
while the baseline ran about 15% slower. The other 350 pairs gave
-39.88 Elo (95% interval [-49.76, -30.07]). All 400 gave -41.45 Elo.

<details>
<summary>Slowdown and processor by playing job</summary>

| Loop iterations | First opening | Processor | Slowdown |
|---:|---:|---|---:|
| 1,180 | 1 | EPYC 9V74 | 5.14× |
| 1,180 | 33 | EPYC 9V45 | 5.46× |
| 1,180 | 65 | EPYC 9V45 | 5.08× |
| 1,180 | 97 | EPYC 7763 | 4.97× |
| 1,180 | 129 | EPYC 7763 | 4.92× |
| 1,180 | 161 | EPYC 9V74 | 5.56× |
| 1,180 | 193 | EPYC 9V45 | 5.39× |
| 1,180 | 225 | Xeon 8573C | 4.09× |
| 130 | 1 | EPYC 9V45 | 1.37× |
| 130 | 51 | EPYC 9V74 | 1.38× |
| 130 | 101 | EPYC 9V74 | 1.31× |
| 130 | 151 | EPYC 9V74 | 1.30× |
| 130 | 201 | EPYC 9V74 | 1.39× |
| 130 | 251 | EPYC 7763 | 1.39× |
| 130 | 301 | EPYC 9V74 | 1.41× |
| 130 | 351 | Xeon 8573C | 1.23× |
| 6,400 | 1 | EPYC 9V74 | 23.08× |
| 6,400 | 33 | Xeon 8573C | 17.27× |
| 6,400 | 65 | EPYC 9V45 | 26.57× |
| 6,400 | 97 | EPYC 9V74 | 23.12× |
| 6,400 | 129 | EPYC 7763 | 22.81× |
| 6,400 | 161 | EPYC 9V74 | 20.75× |
| 6,400 | 193 | EPYC 9V74 | 22.54× |
| 6,400 | 225 | EPYC 9V74 | 22.44× |
| 380 | 1 | EPYC 9V45 | 2.37× |
| 380 | 51 | EPYC 9V45 | 2.35× |
| 380 | 101 | EPYC 9V74 | 2.35× |
| 380 | 151 | Xeon 8573C | 2.02× |
| 380 | 201 | EPYC 9V74 | 2.28× |
| 380 | 251 | Xeon 8370C | 3.75× |
| 380 | 301 | EPYC 7763 | 2.19× |
| 380 | 351 | EPYC 9V74 | 2.35× |

</details>

Each of the four copies scored exactly half under
a node limit and played the same moves in both games of all 25 opening pairs.

For measuring the cost of a slowdown, use all the pairs. Stopping at a
threshold can pull the estimate away from zero.

| Loop iterations | Elo difference at the deciding pair (95% interval) | Elo difference over all played pairs (95% interval) |
|---:|---|---|
| 1,180 | -76.37 [-96.53, -56.71] | -72.98 [-86.43, -59.75] over 256 pairs |
| 130 | -27.08 [-43.93, -10.35] | -23.92 [-33.45, -14.44] over 400 pairs |
| 6,400 | -114.18 [-138.95, -90.49] | -111.58 [-126.52, -97.02] over 256 pairs |
| 380 | -33.51 [-51.14, -16.05] | -41.45 [-50.64, -32.33] over 400 pairs |

Calibrate a planted slowdown on the machines that play, from the engines'
own node rates in the fastchess logs, and expect the machines to differ.

The lightweight tags `sprt-qualification/slow-1180`,
`sprt-qualification/slow-130`, `sprt-qualification/slow-6400` and
`sprt-qualification/slow-380` keep the four recorded commits reachable
after their branches are deleted.

The subjects of `sprt-qualification/slow-1180` and
`sprt-qualification/slow-130` give the local slowdowns. The hosted
runners measured 5.09× and 1.34×, respectively.

To fetch the commits in a checkout for local replay, run:

```sh
git fetch origin 'refs/tags/sprt-qualification/*:refs/tags/sprt-qualification/*'
```

### Record and artifacts

The record job replays the joined games with the judge and prints the row
for [`records/sprt-records.tsv`](records/sprt-records.tsv). Verify each printed row and
merge it promptly in a pull request, in the order the runs depend on
one another. This reduces GitHub API calls during planning.
See [A verdict stands](#a-verdict-stands).

The first attempt saves `sprt-record` and later attempts save
`sprt-record-<attempt>`. The artifact contains `record.tsv`, the judge
output, the plan, the current range in `range.pgn` and the cumulative
games in `games.pgn`. Later attempts link to `/attempts/<attempt>`
in the row. The first two rows are the fisher-mwa.4 trials played from
a throwaway branch before this workflow merged.

The judge reports pass, fail, no verdict yet, inconclusive or void.
If the judge finds missing or unreadable games, it reports void.
An inconsistent artifact list or a failed transfer of a listed artifact
stops the job without a row. An invalid request, judge refusal or
unforeseen error also fails the job.

If the record job printed a row but the upload failed, save the printed
row in `records/sprt-records.tsv`. To recover an attempt with a saved plan and
no row, dispatch a replay with the same test and view. If recovery
itself saved a plan but printed no row, set `replay_run` to the last
such replay.

The replay uses the saved plan, uploaded ranges and any saved earlier
games. Its row identifies the recovered run and attempt in `detail`.
If Actions lists a required range as expired, recovery stops without
declaring the attempt void.

| Fields | Meaning |
|---|---|
| `date`, `run` | UTC date the run was planned and its Actions URL. |
| `measured`, `opponent`, `view` | Full commits in original playing order and the side scored by this reading. |
| `test`, `sprt_low_elo`, `sprt_high_elo`, `time_control` | Gain or no-loss, its SPRT bounds in Elo, and the clock for both engines. |
| `seed`, `draw` | The two full commits separated by a colon and the [SHA-256 method that orders positions](tools/clocked-sprt.md#draw-the-openings). |
| `first`, `pairs_requested` | First opening and length of the range requested in this dispatch. |
| `pairs_counted`, `pair_counts` | Pairs used by the judge and their counts in order of 0, 0.5, 1, 1.5, and 2 points. |
| `elo_difference_and_95_interval`, `llr` | Logistic Elo difference with its 95% interval, when estimable, and the log-likelihood ratio at the last pair counted. |
| `losses_on_time`, `crashes_or_stalls`, `illegal_moves` | Counts across all games the judge read, including games beyond the deciding pair. |
| `result`, `detail` | Pass, fail, no verdict yet, inconclusive at the pair cap, or void. A void row gives the judge's reason and leaves its observation and ending counts blank. A replay gives its source run. A run with Syzygy gives the table set and its manifest digest. |
| `prior_runs` | Space-separated Actions IDs of the runs from which this run obtained its earlier games or its replay. Open those IDs in this repository's Actions runs. |

#### Keep the games and qualification logs

Keep every recorded run in a public GitHub prerelease, including
continuations and replays. When opening a pull request with new rows,
create or update a batch task in shared Beads for manual publication.
Actions normally keeps artifacts for 90 days. Check each artifact's
expiry date and set the task deadline before the earliest one.

1. Take every unpublished row in [`records/sprt-records.tsv`](records/sprt-records.tsv),
   whether pass, fail, no verdict yet, inconclusive or void.
   Read the run ID and attempt from the row's Actions URL. A URL without
   `/attempts/N` means attempt 1.
2. Download the original ZIPs from Actions without repacking them.
   For attempt 1, save `sprt-record` as `sprt-record-<run-id>.zip`.
   For later attempts, save `sprt-record-N` as
   `sprt-record-<run-id>-attempt-N.zip`. Check each `record.tsv` against
   its row.
3. Qualification runs test the judge and workflow. For each one that
   played games, keep every playing job's ZIP with its log. Put the ZIPs
   in `qualification-logs.zip` under
   `<run-id>/sprt-<attempt>-<first-opening>.zip`, with a `SHA256SUMS`
   at the top of that archive listing the ZIPs by relative path.
4. Check each original ZIP against the byte count and SHA-256 in GitHub's
   artifact list. Add one line per ZIP to `provenance.tsv` with the run ID,
   attempt, workflow commit, artifact ID, file path, SHA-256 and byte count.
   As a separate asset, include the full `records/sprt-records.tsv` from the
   commit to be tagged.
5. In a directory containing just these assets, run
   `shasum -a 256 *.tsv *.zip > SHA256SUMS`. Save the digest from
   `shasum -a 256 SHA256SUMS` before uploading anything.
6. Tag the commit on `main` containing the rows as
   `sprt-evidence-<run-id>` using the last row's run ID. Publish the assets
   and `SHA256SUMS` as a prerelease without changing the latest release.
   Leave published files and tags untouched. For a correction or a repeated
   run ID, use a fresh tag such as `sprt-evidence-<run-id>-2`.
7. Verify the public downloads without signing in. Use the example below
   with the new tag and the digest saved before upload. For every release
   or correction, add a row to the index below in a follow-up pull request
   to `main`. Close the batch task once verification passes and the row lands.

#### Release index

| Release tag | Tagged commit | Data rows covered | SHA-256 of `SHA256SUMS` |
|---|---|---|---|
| [sprt-evidence-47982324280](https://github.com/fernandobandeira/fisher/releases/tag/sprt-evidence-47982324280) | `f3c8696794294d4b1f7f476ce8b81b6e91c1286f` | 1–21 | `4c9cb2a5691408d4a43226249d2aabc5374f01b78e239a29174c0778a22d271a` |

#### Verify a release

Read `tag` and `expected` from the same index row on `main` so the
expected digest is independent of the download. This example uses the
first row.

```sh
(
  set -e
  tag=sprt-evidence-47982324280
  expected=4c9cb2a5691408d4a43226249d2aabc5374f01b78e239a29174c0778a22d271a
  base="https://github.com/fernandobandeira/fisher/releases/download/$tag"
  dir=$(mktemp -d)
  cd "$dir"
  pwd
  curl -fsSLO "$base/SHA256SUMS"
  printf '%s  SHA256SUMS\n' "$expected" | shasum -a 256 -c -
  while read -r digest name; do
    curl -fsSLO "$base/$name"
  done < SHA256SUMS
  shasum -a 256 -c SHA256SUMS
  if [ -f qualification-logs.zip ]; then
    unzip -q qualification-logs.zip -d qualification-logs
    (cd qualification-logs && shasum -a 256 -c SHA256SUMS)
  fi
)
```

Hosted replay and continuation require the original Actions artifacts.
After they expire, the public PGNs support [local replay](tools/clocked-sprt.md)
only. The checkout needs both commits from the row. Ten commits fall
outside the first release tag's ancestry. The `sprt-qualification/slow-*`
tags above preserve four of them. For any missing commit, try
`git fetch --no-tags origin <full-commit-id>` while it is still available.

Extract `games.pgn` from the record ZIP and start at opening 1. Keep the
commits in playing order and add `--opponent-view` if `view` is `opponent`.
For a continuation, the archived `Range:` line describes only the added
games. Run 46000161044 added openings 25–400, while replaying its
cumulative games covers 1–400.

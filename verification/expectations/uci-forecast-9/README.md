# Clock schedules for a depth growth factor of 9

Staged by fisher-jx1.1 on 2026-11-28, before the depth growth factor
changes, by an author who will not change it. Sources: fisher-r6y D49
(start the next depth only if the depth growth factor times the time the
last finished depth took fits in what is left) and its amendment of
2026-11-28 (the factor becomes 9), D50 (the time for the move and the
margin), D11, D20, D22, D31 and D52; the owner's decision on fisher-jx1
of 2026-11-28; and the clock schedules for a factor of 15, staged by
fisher-mhy in [`uci-forecast-15/`](../uci-forecast-15/README.md) and put
at [`uci-go-clocks/README.md`](../uci-go-clocks/README.md) by pull request
#86. Every value below was worked out by hand from D49 and D50 with a
factor of 9. No value came from running fisher.

No test reads this directory. The document
[`uci-go-clocks.md`](../uci-go-clocks/README.md) here is a full copy of the active
schedules for a factor of 15, with only the values listed here changed.
It replaces the document at `verification/expectations/uci-go-clocks/README.md` when
fisher-jx1.2 sets `DEPTH_GROWTH_FACTOR` to 9 (see
[Activation](#activation)). Until then the factor stays 15 and the tests
keep its schedules, so nothing here can fail. The directory holds no
`.uci` transcript: a real process on a real clock cannot place a depth on
a boundary of D49, so the check that every transcript under
`verification/expectations/uci/sessions/` is played or staged has nothing to list.

These values presume the search on main at f79e596: from the starting
position depth 1 enters 20 nodes, depth 2 brings the total to 79, and one
node of depth 3 makes 80 (fisher-4yn). The clock tests on main still
assert these totals with the move orderings of fisher-707.

## The rule with a factor of 9

D50 gives T, the time the search may use, from the clock of the side to
move. Let C be that clock, floored at zero; I its increment, or zero when
absent; and M the moves to go when positive, or 30 when absent or zero.
Divide C by M in whole milliseconds, rounding down, and add I. The time
for the move is the smaller of that sum and C. T is the time for the move
less the 10 ms margin, floored at zero.

Elapsed time is measured from the acceptance of `go`. When a depth
finishes, let d be its duration: the elapsed time when it finished less
the elapsed time when it started. Before the next depth starts, the
search reads the elapsed time again; call that reading s. The next depth
starts only if

    9 × d ≤ T − s

In the controlled schedules no time passes between the end of one depth
and that reading, so s equals the time at which the last depth finished.
The comparison is exact: equality starts the depth. Only the clock's T
enters it. A time given by `go movetime` does not follow D49 (D50), and
beside a clock it sets its own deadline (D52). The default of 30 moves to
go is a separate rule (D50) and does not change.

The deadline (T, or the movetime less the margin) is a separate rule: a
search stops before a node once the elapsed time reaches it. fisher reads
it every 1,024 nodes; the controlled schedules read it before every node,
as the active document says ("production polling cadence is outside the
expected values"). The reading s that decides a new depth is taken at
every depth boundary, whatever the cadence.

## Choosing the cases

A case that checks a boundary of D49 has to sit on that boundary for the
new factor. Each reworked case keeps the property its old version checked
and, where the property allows it, fails with a factor of 15, so the
implementer can see the new check fail before changing the constant. A
refusal cannot fail with a larger factor, because 15 × d refuses whenever
9 × d does. Those cases instead name the faulty rule they catch.

Two new clocks divide by 30 exactly, so T is a whole number of
milliseconds; `wtime 1050` stays:

| Clock | Time for the move | T |
|---|---:|---:|
| `wtime 600` | 600 ÷ 30 = 20 ms | 20 − 10 = 10 ms |
| `wtime 900` | 900 ÷ 30 = 30 ms | 30 − 10 = 20 ms |
| `wtime 1050` (unchanged) | 1050 ÷ 30 = 35 ms | 35 − 10 = 25 ms |

## Reworked cases

"Check N" is the Nth call of the test's node hook, made before node N is
entered. A schedule entry (N, t) sets the elapsed time to t at check N.
Each reading of the deadline before a node sees the elapsed time then.

### The starting-depth boundary: `wtime 780` becomes `wtime 600`

Old: T = 16 ms; depth 1 finishes at 1 ms; 15 × 1 = 15 = 16 − 1, so depth 2
starts at equality. With 9, 9 × 1 = 9 < 15 is no longer a boundary. Keep
depth 1 at 1 ms and choose T so that 9 × 1 = T − 1: T = 10 ms, a time for
the move of 10 + 10 = 20 ms, and a clock of 20 × 30 = 600 ms.

- **Equality.** Schedule (20, 1 ms), (22, 10 ms). Depth 1 starts at 0 and
  finishes at 1 ms: d = 1, s = 1. 9 × 1 = 9 ≤ 10 − 1 = 9, so depth 2
  starts. Check 21 at 1 ms enters node 21. Check 22 reads 10 ms ≥ T and
  enters nothing. **21 nodes entered**, depth 1 reported at 1 ms, the
  depth-1 move. With a factor of 15: 15 > 9 refuses depth 2 and enters
  20 nodes, so the case fails. A rule that starts only when the forecast
  is strictly less than what is left also fails it.
- **One microsecond later.** Start at 1 µs. Schedule (20, 1 ms + 1 µs),
  (22, 10 ms). d = 1 ms, s = 1.001 ms. 9 > 10 − 1.001 = 8.999, so depth 2
  does not start. **20 nodes entered**, depth 1 reported at 1 ms + 1 µs.
  Under the factor of 9 the old clock fails this case: 9 ≤ 16 − 1.001 =
  14.999 would start depth 2.

### The equality beside movetime: `wtime 780 movetime 50` becomes `wtime 600 movetime 50`

T from the clock is 10 ms; movetime 50 gives 50 − 10 = 40 ms (D22/D31).
Depth 1 finishes at 1 ms. 9 × 1 = 9 ≤ 10 − 1 = 9, so depth 2 starts at
equality. Schedule (20, 1 ms), (22, 9 ms), (23, 10 ms): check 21 enters at
1 ms, check 22 enters at 9 ms, check 23 reads 10 ms and the clock wins,
ahead of the 40 ms movetime deadline. **22 nodes entered**, depth 1 at
1 ms, the depth-1 move. With a factor of 15, 15 > 9 refuses depth 2 and
enters 20 nodes, so the case fails.

### The last depth, not the first: `wtime 1050`, depth 1 now ends at 2 ms

The case shows that D49 forecasts from the depth that just finished. Let
depth 1 end at f₁ and depth 2 at f₂, with d₁ = f₁ and d₂ = f₂ − f₁. With 9
the conditions are:

- depth 2 starts: 9 × d₁ ≤ T − f₁;
- depth 3 is refused: 9 × d₂ > T − f₂;
- depth 1's duration would admit depth 3: 9 × d₁ ≤ T − f₂;
- a factor of 15 refuses depth 2, so the case can fail: 15 × d₁ > T − f₁.

With the old depth 1 at 1 ms the first and last give 10 ≤ T < 16, and the
third gives T ≥ 9 + f₂ ≥ 11, so T would sit within a millisecond or two
of a bound. With d₁ = 2 ms they give 20 ≤ T < 32, and the old clock's
T = 25 ms fits with room. Keep depth 2's end at f₂ = 5 ms, so d₂ = 3 ms:

- 9 × 2 = 18 ≤ 25 − 2 = 23 starts depth 2;
- 9 × 3 = 27 > 25 − 5 = 20 refuses depth 3;
- 9 × 2 = 18 ≤ 20, so depth 1's duration would admit depth 3;
- 15 × 2 = 30 > 23, so a factor of 15 refuses depth 2.

Schedule (20, 2 ms), (79, 5 ms), (81, 25 ms). Check 79 at 5 ms enters
depth 2's last node. **79 nodes entered**, depths 1 and 2 at 2 and 5 ms,
the depth-2 move. If depth 3 were admitted, check 80 would enter node 80
and check 81 would read 25 ms and stop, so the entry fails the check at
once. With a factor of 15, depth 2 is refused and 20 nodes are entered.

Old: (20, 1 ms), (79, 5 ms), (81, 25 ms). Under the factor of 9 it still
passes (9 ≤ 24, 36 > 20) but no longer fails at 15 (15 ≤ 24), so it is
reworked to keep a failing check.

### The last depth, not the longest: `wtime 1260` becomes `wtime 900`

The case shows that a shorter second depth admits the third. Keep depth 1
at 2 ms and depth 2 at 3 ms (d₁ = 2, d₂ = 1). With 9:

- depth 2 starts: 9 × 2 = 18 ≤ T − 2, so T ≥ 20;
- depth 3 starts: 9 × 1 ≤ T − 3, so T ≥ 12;
- the longest duration would refuse depth 3: 9 × 2 = 18 > T − 3, so
  T ≤ 20.

T = 20 ms is the only value, and it keeps the old case's equality at the
start of depth 2: a time for the move of 30 ms and a clock of 900 ms.
Schedule (20, 2 ms), (79, 3 ms), (81, 20 ms). 18 ≤ 18 starts depth 2;
9 ≤ 17 starts depth 3; check 80 enters at 3 ms; check 81 reads 20 ms and
stops. **80 nodes entered**, depths 1 and 2 at 2 and 3 ms, the depth-2
move. The longest duration, or the first, forecasts 18 > 17 and enters
79. With a factor of 15, 30 > 18 refuses depth 2 and enters 20.

### The forecast beside another limit: `wtime 1500` with `movetime 80`, `depth 2` or `nodes 79`, both orders

T is 50 − 10 = 40 ms. Old: depth 1 finishes at 3 ms; 15 × 3 = 45 > 37
refuses depth 2. With 9, 9 × 3 = 27 ≤ 37 would start depth 2, so the case
no longer shows the forecast. The smallest whole-millisecond d with
9 × d > 40 − d is 5 (10 × d > 40; at d = 4, 36 ≤ 36 starts at equality).
Finish depth 1 at 5 ms: 9 × 5 = 45 > 40 − 5 = 35 refuses depth 2.
Schedule (20, 5 ms), (22, 80 ms). **20 nodes entered**, depth 1 at 5 ms,
the depth-1 move, for each of the three limits in each order. A rule
that drops the forecast beside another limit starts depth 2, enters node
21, then reads 80 ms at check 22 (past T and past movetime's 70 ms) and
stops, so it fails the case. A factor of 15 refuses as well.

### The forecast uses the clock alone: `wtime 3300 movetime 50`

Clock T is 110 − 10 = 100 ms; the movetime deadline is 40 ms. Old: depth 1
at 4 ms; 15 × 4 = 60 ≤ 96 admits depth 2. With 9 a depth 1 ending at d
must meet:

- factor 9 admits depth 2: 9 × d ≤ 100 − d, so d ≤ 10;
- forecasting against the time left before the movetime deadline would
  refuse it: 9 × d > 40 − d, so d ≥ 5;
- factor 15 refuses it, so the case can fail: 15 × d > 100 − d, so
  d ≥ 7 (at d = 6, 15 × 6 = 90 ≤ 94 admits).

d = 8 ms sits inside all three with room: 9 × 8 = 72 ≤ 92; 72 > 32;
15 × 8 = 120 > 92. (The old 4 ms passes at 9, 36 ≤ 96, but against the
movetime deadline 36 ≤ 36 would also admit, so it no longer tells the
two rules apart.) Schedule (20, 8 ms), (22, 39 ms), (23, 40 ms). Check 21
enters at 8 ms, check 22 enters at 39 ms, check 23 reads 40 ms and
movetime wins, ahead of the clock's 100 ms. **22 nodes entered**, depth 1
at 8 ms, the depth-1 move. With a factor of 15, or with the forecast
measured against movetime, depth 2 is refused and 20 nodes are entered.

### Movetime alone: `go movetime 50`

Kept as the check that D49 does not apply to a time given by movetime.
The deadline is 50 − 10 = 40 ms. Old: depth 1 at 3 ms; with 9, 27 ≤ 37,
so a faulty rule that applied the forecast to movetime would also admit
depth 2 and pass. Finish depth 1 at 5 ms, as in the cases beside a clock:
9 × 5 = 45 > 35, yet movetime admits depth 2. Schedule (20, 5 ms),
(22, 39 ms), (23, 40 ms). **22 nodes entered**, depth 1 at 5 ms, the
depth-1 move. No factor changes this case, so it passes at 15 too.

## Rechecked and unchanged

Each still holds with a factor of 9; only the arithmetic in the text
changes.

| Case | Factor 15 | Factor 9 | Values |
|---|---|---|---|
| `wtime 3300`, one depth-3 node | 15 ≤ 99 starts depth 2; 45 ≤ 96 starts depth 3 | 9 ≤ 99; 27 ≤ 96 | Unchanged: (20, 1 ms), (79, 4 ms), (81, 100 ms); 80 entered |
| Puzzle `001om`, `go btime 1500` and `go infinite btime 1500` | 15 ≤ 39 starts depth 2 | 9 ≤ 39 | Unchanged: (30, 1 ms), (60, 40 ms); 59 entered; `g5g2` |
| `wtime 1500 depth 1`, depth wins | 15 ≤ 39 would permit depth 2 | 9 ≤ 39 would permit depth 2 | Unchanged: (20, 1 ms); 20 entered |
| `wtime 1500`, `wtime 1500 depth 1` and `wtime 1500 nodes 19`, ending inside depth 1 | No depth finishes, so no forecast | Same | Unchanged |
| Only the other color's clock; the default depth | No clock for the side to move, so no forecast | Same | Unchanged |
| `btime 510 movestogo 1`, forced line to depth 5 | T = 500 ms; depths take microseconds | Same | Unchanged |

The time-for-the-move table keeps every row except the two clocks it had
only for these schedules: `wtime 780` (26, 16) and `wtime 1260` (42, 32)
become `wtime 600` (20, 10) and `wtime 900` (30, 20). `wtime 1050`
(35, 25) stays.

The scripted `uci` cases are unchanged. A scripted search emits fixed
reports and does not apply D49, so its commands (`go wtime 1230`,
`go wtime 2790`, `go wtime 2160`, `go wtime 1230 movetime 50`) and its
reports at 2 ms stay as they are, as fisher-mhy kept them. `crates/uci`
needs no change.

## Replayed against factor 15

The cases that can fail at 15 were replayed against main at f79e596, with
`DEPTH_GROWTH_FACTOR` left at 15, in a throwaway worktree: the Factor 9
column below was copied into `crates/deepening/src/tests/clocks.rs` and
`cargo test -p deepening --lib clocks` was run. fisher was not run with a
factor of 9.

| Case | Expected at 9 | Entered at 15 |
|---|---:|---:|
| `wtime 600`, equality | 21 | 20, fails |
| `wtime 600 movetime 50` | 22 | 20, fails |
| `wtime 1050`, depth 1 at 2 ms | 79 | 20, fails |
| `wtime 900` | 80 | 20, fails |
| `wtime 3300 movetime 50`, depth 1 at 8 ms | 22 | 20, fails |

`clock_and_movetime_can_each_end_the_search` holds two of these cases and
stops at the first failure, so each was run alone. The other reworked
cases (`wtime 600` one microsecond later, the forecast beside each limit
at 5 ms and movetime alone at 5 ms) passed at 15, as a refusal or a
movetime case must; the 13 other clock tests passed.

## Activation

The implementer of fisher-jx1.2 activates these values after this
document is on main, in the order the owner set on fisher-jx1: D53's
games and the clocked SPRT play a build whose engine differs from its
base only in the constant, and activation follows them as a pure rename,
as in pull request #86.

1. Before changing the constant, copy the Factor 9 column below into
   `crates/deepening/src/tests/clocks.rs`, run those tests with the factor
   of 15, and check that the five cases in the table above fail with 20
   nodes entered.
2. Change the constant to 9 and run the tests again. By the arithmetic
   above, two of the factor-15 tests fail at 9 if their values are left
   in place: the one-microsecond half of
   `starts_next_depth_at_equality_but_stops_one_microsecond_later`
   (9 ≤ 14.999 enters 21) and `clock_forecast_applies_beside_each_finite_limit`
   (27 ≤ 37 enters 21). The constant and the test values therefore
   cannot pass `scripts/check` apart.
3. Move the document with a pure rename, changing no line in it:
   `git mv verification/expectations/uci-forecast-9/uci-go-clocks.md verification/expectations/uci-go-clocks/README.md`.
   The rename touches `verification/expectations/`, so the commit carries a
   `Guard-Change:` line. Its links are relative to `verification/expectations/` one
   level down, so they hold at the new path. This README stays where it
   is as the record of the derivation.

The comment at `crates/deepening/src/tests/clocks.rs` line 117 names
`verification/expectations/uci-forecast-15/README.md` as the derivation of the forecast
clocks; it should name `verification/expectations/uci-forecast-9/README.md` after
activation. The comments at line 116 and line 278, and line 1 of
`crates/uci/tests/threaded_session/clocks.rs`, name the path
`verification/expectations/uci-go-clocks/README.md`, which then holds the factor-9
document, so they need no new path. Line numbers are at f79e596.

If the SPRT fails or is inconclusive, or D53 records a loss on time, the
factor stays 15 and this directory is removed in a commit with a
`Guard-Change:` line (owner's decision on fisher-jx1).

| Test (line at f79e596) | Factor 15 | Factor 9 | Fails at 15 |
|---|---|---|---|
| `time_for_the_move_uses_the_side_to_move_and_keeps_the_margin` (165, 187, 188) | `white(780, …, 26, 16)`, `white(1050, …, 35, 25)`, `white(1260, …, 42, 32)` | `white(600, …, 20, 10)`, `white(1050, …, 35, 25)`, `white(900, …, 30, 20)` | No; D50 only |
| `starts_next_depth_at_equality_but_stops_one_microsecond_later` (400–412) | `white_clock(780)`; schedule (20, 1 ms + start), (22, 16 ms); 21 and 20 entered | `white_clock(600)`; schedule (20, 1 ms + start), (22, 10 ms); 21 and 20 entered | Yes, at equality: 20 entered |
| `forecasts_with_the_duration_of_the_last_depth` (455–463) | `white_clock(3300)`; (20, 1 ms), (79, 4 ms), (81, 100 ms); 80 entered | Unchanged | No |
| `longer_second_depth_refuses_depth_three` (466–474) | `white_clock(1050)`; (20, 1 ms), (79, 5 ms), (81, 25 ms); 79 entered; reports at 1 and 5 ms | `white_clock(1050)`; (20, 2 ms), (79, 5 ms), (81, 25 ms); 79 entered; reports at 2 and 5 ms | Yes: 20 entered |
| `shorter_second_depth_admits_depth_three` (477–485) | `white_clock(1260)`; (20, 2 ms), (79, 3 ms), (81, 32 ms); 80 entered; reports at 2 and 3 ms | `white_clock(900)`; (20, 2 ms), (79, 3 ms), (81, 20 ms); 80 entered; reports at 2 and 3 ms | Yes: 20 entered |
| `clock_forecast_applies_beside_each_finite_limit` (488–514) | `wtime 1500` with `movetime 80`, `depth 2`, `nodes 79`; (20, 3 ms), (22, 80 ms); 20 entered; report at 3 ms | Same limits; (20, 5 ms), (22, 80 ms); 20 entered; report at 5 ms | No; a rule without the forecast enters 21 |
| `clock_and_movetime_can_each_end_the_search` (543–560) | `(3300, 4, 40)` and `(780, 1, 16)` as (clock, depth 1 ends, deadline); 22 entered each | `(3300, 8, 40)` and `(600, 1, 10)`; 22 entered each | Yes, both: 20 entered |
| `movetime_alone_does_not_forecast_the_next_depth` (563–574) | (20, 3 ms), (22, 39 ms), (23, 40 ms); 22 entered; report at 3 ms | (20, 5 ms), (22, 39 ms), (23, 40 ms); 22 entered; report at 5 ms | No; a rule that forecasts movetime enters 20 |

`running_out_of_search_time_inside_depth_two_keeps_the_puzzle_move`,
`clock_and_depth_can_each_end_the_search`,
`clock_and_nodes_can_each_end_the_search`,
`running_out_of_search_time_inside_depth_one_keeps_the_fallback`,
`a_healthy_clock_can_search_beyond_the_default_depth` and the tests of a
missing clock or the default depth keep their values.

Never replace a value here with one from running fisher. If the code with
a factor of 9 disagrees with a value, stop and say which.

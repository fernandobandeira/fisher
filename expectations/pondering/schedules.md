# Controlled schedules for ponderhit

Staged on 2026-11-29 by fisher-2ha.1 for fisher-2ha.5, and in its last
section for fisher-2ha.4, by an author who implements none of fisher-2ha.
No test reads this file yet. fisher-2ha.5 writes the tests it describes;
see [README.md, Activation](README.md#activation).

Sources: fisher-8ie rule 11 (D107): "`ponderhit` during pondering makes the
search the one its `go` would have been without `ponder`, with depth,
nodes and time counted from that `go`. If a limit was already reached, the
`bestmove` follows within 250 ms." fisher-r6y D112: "while it is set, no
limit of time ends the search. A limit of depth or nodes reached while
pondering ends the work, and `uci` holds the move." The time for the move,
the margin and the decision to start another depth are D22, D31, D49 (with
the depth growth factor of 9 of fisher-jx1) and D50, as
[`../uci-go-clocks/README.md`](../uci-go-clocks/README.md) works them out;
D11 and D20 for the move returned. Node totals: published perft and
fisher-4yn, as in that README. Stockfish 19 counted its time from the
`go` too: 1.7 s into `go ponder wtime 3000 btime 3000` it answered 0 ms
after `ponderhit`, and 29 ms in it answered 49 ms after the `go`
(probes.txt, go-ponder-clock-late-ponderhit and -early-ponderhit; also
go-ponder-movetime-early-ponderhit and go-ponder-clock-movetime). No value
here came from running fisher.

A schedule cannot be a transcript: the transcript grammar fixes the order
of lines, not when a reading of the clock observes a deadline, and
[`../README.md`](../README.md#uci-transcripts) forbids waiting a fixed time
to show that nothing was sent. The sessions in [`../uci/pondering/`](../uci/pondering/)
cover what order can show: no `bestmove` before `ponderhit`, the time limit
not applied while pondering (`go ponder movetime 1 depth 2`), and a
`ponderhit` that finds the time passed answering without more depths.

## What the test seam must offer

fisher-2ha.5 builds the seam; this file does not. It needs:

- **In private `deepening` tests**, the existing controlled search (an
  elapsed-time reading, a hook at each node entry and a depth cap, as
  `search_with_elapsed_time` offers today) plus a way to end pondering at a
  chosen point: at a node boundary, at a reading of the elapsed time, or
  between the end of one depth and the decision to start the next. The
  readings after it must be measured from the `go`'s `started`, never from
  the moment pondering ended. The test must see each node entered, each
  finished-depth report and the `BestMove` report, with the elapsed reading
  at which each happened.
- **In scripted `uci` tests**, the request's pondering field of D112 as the
  scripted search receives it: set for `go ponder` and clear for any other
  `go`, and cleared by the session when it handles `ponderhit`, before it
  reads the next command, so a test can wait for it as it waits for
  acknowledged commands today. The session must hold a `BestMove` reported
  while the field is set until `ponderhit`, `stop`, `quit` or the end of
  input.
- **A release measurement outside `scripts/check`** for the 250 ms of D10,
  as [`../uci-go-movetime/README.md`](../uci-go-movetime/README.md#release-measurements)
  measures `stop`: a release process, many runs, the time from flushing
  `ponderhit` to receipt of the complete `bestmove`, once where a depth
  limit already holds the move and once where the search is still
  deepening and the time for the move has passed. Record the build,
  machine, revision and times.

## Schedules

Set elapsed time to zero when `go ponder` is accepted. Use fresh searches.
"Handle `ponderhit` at t" means the search reads the pondering field cleared
at its first reading or node boundary at or after t. Compare a returned
move with the first move of the last finished depth's principal variation
(D5, D11), and with the first legal move when no depth finished (D20).

All schedules use the starting position. With cutoffs, depth 1 enters 20
nodes and depth 2 enters 59 more, 79 in all (fisher-4yn).

| Command and schedule | Private deepening observations | Scripted uci observations |
|---|---|---|
| `go ponder wtime 1500`. Finish depth 1 at 5 ms. Enter one depth-2 node, handle `ponderhit` at 20 ms, hold elapsed at 39 ms for a reading before the next node, enter it, then read 40 ms before the third. | The time for the move is 50 ms and T is 40 ms (D50). While pondering, depth 2 starts although 9 × 5 = 45 ms exceeds the 35 ms left (D112; without `ponder` D49 would end the search here, as the clock case `go wtime 1500 depth 2` does). After `ponderhit` T counts from the `go`: at the 40 ms reading enter no further node, discard depth 2 (D11) and return the depth-1 move. 22 nodes overall. A copy that counts the time from `ponderhit` (a deadline at 60 ms), or one that keeps pondering, enters the third node. | Report depth 1, then let the scripted search wait. Require the pondering field set at the `go` and clear after `ponderhit`. Release `BestMove` after `ponderhit`; require exactly the depth-1 `info` and one matching `bestmove` with no ponder move (D106). |
| `go ponder wtime 1500`. Finish depth 1 at 5 ms and depth 2 at 30 ms. Enter one depth-3 node, then handle `ponderhit` at 1,000 ms before the next. | While pondering depth 3 starts (D49 would refuse it: 9 × 25 = 225 ms > 10 ms). The first reading after `ponderhit` is past T = 40 ms: enter no further node, discard depth 3 and return the depth-2 move. 80 nodes overall. A copy that starts a fresh time for the move at `ponderhit` enters more depth-3 nodes. | Report depths 1 and 2, then `BestMove` only after `ponderhit`. Require one `bestmove` matching depth 2, naming as ponder move the second move of depth 2's variation 1. The release measurement times this case. |
| `go ponder wtime 1500`. Finish depth 1 at 5 ms and handle `ponderhit` at 5 ms, between the end of depth 1 and the decision to start depth 2. | D49 decides with the pondering field clear: 9 × 5 = 45 ms > 35 ms, so depth 2 does not start. Return the depth-1 move at 5 ms with 20 nodes. A copy that decides on the pondering state it read before `ponderhit` enters a depth-2 node. | No scripted case: a scripted search does not apply D49. |
| `go ponder wtime 1500 depth 2`. Finish depth 1 at 5 ms and depth 2 at 10 ms, then handle `ponderhit` at 1,000 ms. | While pondering D49 does not end the search, so depth 2 finishes and the depth limit ends the work (D112) with 79 nodes. Report `BestMove` with the depth-2 move at 10 ms; nothing at `ponderhit`, which only the session sees. Without `ponder` the search would return the depth-1 move at 5 ms (9 × 5 = 45 > 35). | Report depths 1 and 2 and `BestMove` at once. Require `readyok` for an `isready` sent next, then after `ponderhit` exactly one `bestmove` matching depth 2, with no `info` after the `ponderhit`. The release measurement times this case. |
| `go ponder wtime 3300 movetime 50`. Finish depth 1 at 8 ms. Enter one depth-2 node, handle `ponderhit` at 20 ms, hold elapsed at 39 ms for a reading before the next node, enter it, then read 40 ms before the third. | The clock gives T = 100 ms and `movetime 50` gives 40 ms (D22, D31, D50); D52 applies `movetime` beside the clock. After `ponderhit` both count from the `go`, so `movetime` ends the search at 40 ms: discard depth 2 and return the depth-1 move, 22 nodes overall. A copy that counts `movetime` from `ponderhit` (60 ms) or applies the clock alone (100 ms) enters the third node. | Report depth 1, release `BestMove` after `ponderhit`. Require the request to carry both limits and the pondering field, and one `bestmove` matching depth 1. |
| `go ponder nodes 30`. Finish depth 1 at node 20; handle `ponderhit` after node 25. | Nodes count from the `go` (rule 11): the search ends after node 30 with depth 2 unfinished, discards it and returns the depth-1 move. A copy that counts nodes from `ponderhit` enters node 31. | Require the request to carry `nodes 30` and the pondering field; release `BestMove` after `ponderhit`; one `bestmove` matching depth 1. |
| `go ponder movetime 50`. Finish depths 1, 2 and 3 at 5, 10 and 300 ms; enter one depth-4 node and handle `ponderhit` at 1,000 ms before the next. | While pondering `movetime` sets no limit (D112), so depths 2 and 3 finish past 40 ms. At `ponderhit` the 40 ms counted from the `go` have passed: enter no further node, discard depth 4, return the depth-3 move. | Report depths 1 to 3, then `BestMove` after `ponderhit`; one `bestmove` matching depth 3. |

The node totals at depth 3 have no outside value with cutoffs
([`../uci-go-clocks/README.md`](../uci-go-clocks/README.md#independent-search-values));
the schedules that reach depth 3 name no total for it.

## The Ponder option and the clock (fisher-2ha.4)

Added on 2026-11-29 by fisher-2ha.1 after review, for fisher-2ha.4. The
sessions `../uci/pondering/unchanged-true.uci` and `unchanged-false.uci`
compare two runs, but their only clock is `wtime 0`, which gives no time
at all, so they cannot see a change to the time for the move. Stockfish
adds a quarter to its time for the move when `Ponder` is true; D110 says
fisher does not. This case tells the two apart.

The arithmetic follows D49 to D52 (fisher-r6y), as
[`../uci-go-clocks/README.md`](../uci-go-clocks/README.md#time-for-the-move)
works them out:

- D50: White's `wtime 1500`, with no increment and no moves to go, gives a
  time for the move of 1500 ÷ 30 = 50 ms, no more than the clock. White's
  `wtime 14400000` (four hours) gives 14400000 ÷ 30 = 480000 ms. The
  margin of 10 ms (D22) leaves T = 479990 ms, the deadline at which the
  search enters no further node and starts no depth.
- D49: before depth 1 no depth has finished, so the forecast is zero and
  only T can refuse depth 1.
- D51: the clock is neither exhausted nor missing, so it sets the limit.
- D52: no other limit comes with it.
- With no depth finished, the move is the first legal move with no `info`
  line (D20).
- A quarter added before the margin, as Stockfish adds it: `wtime 1500`
  gives 50 + ⌊50 ÷ 4⌋ = 62 ms, and `wtime 14400000` gives 480000 + 120000
  = 600000 ms and T = 599990 ms. Read at 479990 ms, that copy still has
  120000 ms (two minutes) and starts depth 1, which from the starting
  position enters 20 nodes and finishes before its next reading of the
  clock (every 1,024 nodes). A copy that adds the quarter by starting the
  clock 120000 ms later reads 359990 ms there and does the same.

| Command and schedule | Observation | A copy with the quarter |
|---|---|---|
| Starting position; nothing set, then in fresh sessions `setoption name Ponder value true`, `value false` and `value TRUE`; then `go wtime 1500`. The search receives the request as the session builds it. | The request carries `wtime 1500` and no other limit, the same in all four sessions. | Added in `uci` to the clock, the request carries 1875 ms (or another limit) after `value true`. |
| The same four sessions with `go wtime 14400000`, and the search's start moved 479990 ms back, so that its first reading of elapsed time is at T or later. The real search runs. The test times the run from sending `go` to reading `bestmove`. | No depth starts: the first response is `bestmove` with the first legal move, and no `info` line comes before it, in all four. The run takes less than 120000 ms. | Added anywhere (in `uci` to the clock or to the start, or in `deepening`), depth 1 finishes first and `info depth 1 ...` precedes the `bestmove`; if 120000 ms or more passed first, the run fails its time instead, or its read of the reply gives up after the hang timeout of 30 s. |

The two rows are the tests of
[`crates/uci/tests/staged/ponder_option.rs`](../../crates/uci/tests/staged/ponder_option.rs),
which fisher-2ha.4 declares. Moving the start back by T is the one
controlled reading a `uci` test has: `deepening` reads the real clock, its
clock seam is private to its own tests, and fisher-2ha.4 may change only
`uci`. A correct fisher reads at least T on its first reading, however
slow the machine, so it cannot start depth 1, and it answers at once:
only a faulty copy waits. A copy with the quarter passes the first check
only if 120000 ms or more pass between the session building the request
and the search's first reading; both lie inside the timed run, so that
run fails its time instead, and the harness's read of the reply gives up
after its hang timeout of 30 s before that. No run passes such a copy.
The bound is generous because the gap is: a correct session paused for
anything under 30 s still passes.
The first version of this case used `wtime 1500`, where the gap was 12 ms:
a copy that added the quarter in `deepening` failed it at once, and passed
it 3 runs of 3 with 12 ms slept before the search. On 2026-11-29, after
the second review, the case with `wtime 600000` failed a copy that adds
the quarter to `deepening`'s time for the move 20 runs of 20 (`info depth
1 ... time 19990 pv b1a3` before the `bestmove`), and 20 of 20 with 12 ms
slept before the search; with 6000 ms slept it failed its time ("6.0s from
go to bestmove"). A copy of `uci` that starts the clock a quarter later
passed the first test and failed the second 20 runs of 20 (`time 14991`).
Today's session passed both, 20 runs of 20. `deepening`'s own clock cases
(`time_for_the_move_uses_the_side_to_move_and_keeps_the_margin`, which
expects 2000 ms and a deadline of 1990 ms for `wtime 60000`, and 50 ms and
40 ms for `wtime 1500`) failed the `deepening` copy too, on every run; they
cannot see the option, because `deepening` has no input for it (D110).

After the third review, `wtime 600000` gave a gap of only 5000 ms, and the
bound on the run was that gap: a reviewer paused the test thread after it
had read the correct `bestmove`, and today's session failed at 5.105 s.
On a loaded runner a correct fisher could fail the same way. The clock
became `wtime 14400000`, which puts the copy's deadline two minutes past
T and lets the bound be 120000 ms, four times the hang timeout. On
2026-11-29, with this revision: today's session passed both tests 20 runs
of 20; a copy that adds the quarter to `deepening`'s time for the move
failed 20 of 20 (`info depth 1 ... time 479991 pv b1a3` before the
`bestmove`); a copy of `uci` that starts the clock a quarter later failed
the second test 20 of 20 (`time 359991`) and passed the first. Today's
session with the test thread paused 10 s after reading `bestmove` passed
(the run took 40 s for the four settings, 10 s each); the `deepening`
copy with the search paused 125 s before its first reading failed at the
read of the reply after 30 s (`Timeout`).

# Sessions for go mate

Staged on 2026-11-28 by fisher-cyj.2, by an author who implements none of
fisher-6fu. No test reads this directory yet. fisher-6fu activates it; see
[Activation](#activation).

Restaged on 2026-12-08 by fisher-ycgn, by an author who implements neither
fisher-6fu nor fisher-7vo, for the search on main: it looks past the horizon
(fisher-r6y D141 to D143) and evaluates by PeSTO's tables (D162, D163). A
mate now shows a depth earlier, so every session stops a depth earlier, and
three positions no longer made their point and were replaced. The rules did
not change: the stopping rule below, the owner's decisions on fisher-6fu and
[`probes.txt`](probes.txt) are as they were. See
[Restaged past the horizon under the tables](#restaged-past-the-horizon-under-the-tables-fisher-ycgn).

fisher-6fu makes `go mate N` stop the search at the first finished depth
whose best variation has a mate, for either color, within N moves. These
files hold the sessions that the stop must pass and the values they expect.

| File | What it holds |
|---|---|
| [`stops-mating.uci`](../uci/go-mate/stops-mating.uci) | Two searches where fisher mates: `go mate 1` stopping at a mate in one on depth 1, `go mate 2 depth 6` stopping at a mate in two on depth 3. |
| [`stops-mated.uci`](../uci/go-mate/stops-mated.uci) | Two searches where fisher is mated: `go mate 1` stopping at mate -1 on depth 2, bare `go mate 3` stopping at mate -3 on depth 6. |
| [`beyond-limit.uci`](../uci/go-mate/beyond-limit.uci) | `go mate 1` on the two mates in two, for each color, reaching its depth limit. |
| [`mate-zero.uci`](../uci/go-mate/mate-zero.uci) | `go mate 0` treated as absent: the default depth of 4. |
| [`go-infinite-mate.uci`](../uci/go-mate/go-infinite-mate.uci) | `go infinite mate 1`: the mate stops the deepening at depth 1, and the move is held until `stop`. |
| [`interrupted-depth.uci`](../uci/go-mate/interrupted-depth.uci) | `go mate 2 nodes 48`: the node limit interrupts depth 2 after its mating root move was scored; the move of depth 1 is kept. |
| [`go-parameters-mate.txt`](go-parameters-mate.txt) | Not a session. The block that replaces the ignored `go mate 1` case in [`uci/go-parameters.uci`](../uci/go-parameters.uci): `go mate 1 depth 5` from the starting position. |
| [`reference.txt`](reference.txt) | The plain-minimax reference: its script, its output for every position here, and how the positions were found. fisher-esh.2 added the switch `--past-the-horizon` to `minimax.py` for fisher-esh.3 ([`../past-the-horizon/`](../past-the-horizon/README.md)), and fisher-b2e.2 the switch `--evaluation=tables`; without them the output is unchanged. Its last section holds fisher-ycgn's runs with both switches, the check with the second occurrence (D121), the node counts of the new interrupted fixture and the searches that found the new positions. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for each case, one fresh process each, and the script that ran them. |

The sessions use the record format of [`expectations/README.md`](../README.md#uci-transcripts)
and the full searched spelling of D41. Each file's header names its
sources; a comment above each response says where its value comes from.

## Where the values come from

Two sources, each for what the other cannot give.

**The stopping rule: Stockfish 19.**
[Stockfish 19 (sf_19)](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19),
revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, as fisher-6fu names it.
The rule is [`src/search.cpp` lines 549–552](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp#L549-L552),
read on 2026-11-28:

```cpp
// Have we found a "mate in x" after a completed iteration?
if (limits.mate && !threads.stop && is_mate_or_mated(rootMoves[0].score)
    && VALUE_MATE - std::abs(rootMoves[0].score) <= 2 * limits.mate)
    threads.stop = true;
```

`VALUE_MATE - |score|` is the number of plies from the root to the
checkmate. So the search stops after a finished depth (`!threads.stop`)
whose best variation (`rootMoves[0]`) ends in a checkmate, of either
color, at most 2N plies away. `limits.mate` of 0 is false, so N = 0 is
the same as no `mate`. UCI writes a mate by fisher in P plies as
`mate (P+1)/2` and a mate against fisher in P plies as `mate -P/2`
(glossary, mate distance), so the rule is the same as "the reported mate
is at most N moves, whatever its sign":

| Reported | Plies | Stops for N = 1 | Stops for N = 2 |
|---|---:|---|---|
| `mate 1` | 1 | Yes | Yes |
| `mate -1` | 2 | Yes, at the boundary | Yes |
| `mate 2` | 3 | No | Yes |
| `mate -2` | 4 | No | Yes, at the boundary |

For N = 3 the boundary for a mate against fisher is `mate -3`, 6 plies.

The probes ran the binary on 2026-11-28: the Homebrew arm64 bottle at
`/opt/homebrew/bin/stockfish`, whose first line of output is
`Stockfish 19 by the Stockfish developers (see AUTHORS file)`, as
fisher-2ou and fisher-qy2.1 probed it. Every probe agrees with the rule:

These probes ran on the positions of the first staging. `probes.txt` is
kept as it was: the rule they show does not depend on fisher's search, and
three of their positions are no longer in the sessions (the rook mated in
two is in `beyond-limit.uci` only; the two-captures position and its probe
are replaced, see [The interrupted depth](#the-interrupted-depth)).

| Probe | Stockfish |
|---|---|
| `mating-mate-1` | `mate 1` at depth 1, then `bestmove g6g7` |
| `mating-mate-0-depth-6` | `mate 1` at every depth 1 to 6, then `bestmove` |
| `mated-mate-1` | `mate -1` at depth 3, then `bestmove h8g8` |
| `mating-in-two-mate-1-depth-5` | `mate 2` from depth 3, on to depth 5 |
| `mating-in-two-mate-2` | `mate 2` at depth 3, then `bestmove d3c4` |
| `mated-in-two-mate-1-depth-6` | `mate -2` from depth 4, on to depth 6 |
| `mated-in-two-mate-2` | `mate -2` at depth 4, then `bestmove h8g8` |
| `startpos-mate-1-depth-5` | No mate; depths 1 to 5, then a legal `bestmove` |
| `interrupted-fixture-mate-1-nodes-38` | `mate 1` at depth 1 (24 nodes), then `bestmove e1e8`; see [The interrupted depth](#the-interrupted-depth) |
| `mating-infinite-mate-1` | `mate 1` at depth 1, then `bestmove g6g7` before `isready`; nothing after `stop`. See [Release under go infinite](#release-under-go-infinite). |

**The depths, scores and moves: an independent plain minimax.**
Stockfish's depths are not fisher's. Stockfish extends checks and examines
every position it reaches. When these sessions were first staged fisher
scored the horizon by material without asking whether the position there
had a legal move (fisher-2aj rules 2 and 3), so a mate on ply P first showed
at depth P + 1. Since D141 fisher looks past the horizon: a position there
with no legal move is a checkmate or a stalemate, in check every reply is
tried, and otherwise the side to move takes the best of standing pat and
its captures and promotions to a queen (D142). A mate whose last move is
quiet and lies on ply P now first shows at depth P, and earlier when the
moves that end it are checks answered or captures taken past the horizon:
the mate-in-one fixture reports `mate 1` at depth 1, as Stockfish does.
Every depth, score, principal variation, best move and exact node total in
these sessions comes from the plain minimax in [`reference.txt`](reference.txt),
written for this ticket on python-chess 1.11.2 (Python 3.9.6) from
fisher-2aj rules 1–7 alone, with the depth as a parameter, and run since
fisher-ycgn with `--past-the-horizon --evaluation=tables`. Nothing came from
running fisher or reading its search.

Before the first staging used it, the reference reproduced the values already committed
for the two fixtures it shares with `uci/`: 23, 15, 373 and 840 nodes at
plies 1 to 4 for the mate-in-one position (`uci/mate-in-one.uci`), and
1, 22, 52, 782 and 2281 nodes in the searches of depths 1 to 5 for the
forced position (`uci-depth-and-nodes/README.md`). From the starting
position its search of depth D enters the sum of the published perft
counts for depths 1 to D: 20, 420, 9322, 206,603 and 5,072,212 nodes for
D = 1 to 5.

### The positions

Past the horizon and under the tables, with the draws by rule of D119 and,
in `d121.py`, the second occurrence of D121 (the same scores, moves and
variations everywhere):

| Position | FEN | Mate | Reference | Origin |
|---|---|---|---|---|
| Mate in one | `7k/8/5KQ1/8/8/8/8/8 w - - 0 1` | Qg7 on ply 1 | `mate 1`, `pv g6g7`, from depth 1 | `uci/mate-in-one.uci` |
| Rook mate in two | `8/8/5R2/k7/8/3K4/8/8 w - - 0 1` | d3c4, a5a4 forced, f6a6 on ply 3 | `cp 556`, `pv f6f8`, at depth 1; `cp 535`, `pv d3c4 a5a4`, at depth 2; `mate 2`, `pv d3c4 a5a4 f6a6`, at depths 3 to 6 | Seeded search, `reference.txt` |
| Forced, mated in one | `7k/8/5K1Q/8/8/8/8/8 b - - 0 1` | h8g8, h6g7 on ply 2 | `cp -1022`, `pv h8g8`, at depth 1; `mate -1`, `pv h8g8 h6g7`, from depth 2 | `uci/go-depth.uci` |
| Forced, mated in two | `7k/8/R6K/8/8/8/8/8 b - - 0 1` | h8g8, a6f6, g8h8 forced, f6f8 on ply 4 | `cp -545`, `-577` and `-572` at depths 1 to 3, one variation each; `mate -2`, `pv h8g8 a6f6 g8h8 f6f8`, at depths 4 to 6 | Seeded search, `reference.txt` |
| Forced, mated in three | `8/8/8/8/8/2K5/3R4/2k5 b - - 0 1` | c1b1, then White mates on ply 6 | `cp -548`, `-565`, `-588` and `-606` at depths 1 to 4, one variation each; `cp -562` at depth 5, three variations; `mate -3` at depths 6 and 7, 39 variations | fisher-ycgn, seeded search (`find3.py`), `reference.txt` |
| Two captures | `k1K5/1rb4Q/2B5/8/8/8/6B1/8 w - - 0 1` | h7c7 takes the bishop, a8a7 forced, c7b7 takes the rook with checkmate on ply 3 | `cp 1306`, `pv c6b7 a8a7`, at depth 1 (c6b7 takes the rook, the only best move); `mate 2`, `pv h7c7 a8a7 c7b7`, at depth 2 | fisher-ycgn, seeded searches (`find-start.py`, `climb.py`), `reference.txt` |
| Starting position | `startpos` | None within 5 plies | `cp 36`, `0`, `35`, `0` and `33` at depths 1 to 5 | `uci/go-parameters.uci` |

At each mate depth where a session writes a literal, the reference finds
one best root move and one principal variation. A principal variation past
the horizon ends where the search past it stops: at the checkmate, or where
standing pat is best (D5, D142). Where several variations tie, the session
reads `{pv}`: the mated-in-three position at depths 5 and 6. Three root
moves reach the starting position's depth-5 `cp 33` (g1f3, b1c3, d2d4), so
its `bestmove` reads `{legal}`; its depths 3 to 5 come from
`../piece-square-tables/restage.py`'s search with cutoffs, since the plain
minimax past the horizon is too slow there (D152).

### Node totals

A node total stays exact only where no position at the horizon of any depth
up to it has a capture, a promotion to a queen, a check or no legal move
(D145); otherwise it depends on the cutoffs past the horizon and reads
`{nodes}`. `interrupt2.py` in `reference.txt` checks each position. Below the
three roots with one legal move (the forced positions) depth 1 is quiet, so
its total is 1. Everywhere else, and at depth 2 below every root here, a
check or a capture can stand at the horizon, so every other total reads
`{nodes}`, as do the starting position's from depth 2 in the
`go-parameters` block. The depth-1 totals of the first staging (23, 22, 24)
and the depth-2 totals below one legal move (23, 18) read `{nodes}` now.

### The interrupted depth

`interrupted-depth.uci` needs a depth that the node limit interrupts after
a mating root move was scored, where keeping that partial result would
change the move. The first staging built a position for it whose mate in
one by a capture showed at depth 2. Past the horizon every mate in one
shows at depth 1, since the position after it has no legal move, so that
position no longer has a depth 2 that adds a mate. Its replacement needs a
mate in two whose last move is a capture (so that it shows past the horizon
of depth 2 but not at depth 1, where the side to move stands pat), by a
root move that is itself a capture (so that its place in the move order is
known), and few enough nodes that a limit separates depth 1, the capture
group of depth 2, and the rest of depth 2. `find-start.py` and `climb.py` in
`reference.txt` found `k1K5/1rb4Q/2B5/8/8/8/6B1/8 w - - 0 1`. Its 34 legal
moves include two captures, the whole capture group: c6b7 takes the rook
with check and is the only best move at depth 1 (`cp 1306`); h7c7 takes the
bishop, Black's one reply is a8a7, and c7b7 takes the rook with checkmate,
which depth 2 finds as `mate 2`.

`go mate 2 nodes 48` gives (counts from `interrupt2.py`):

- Depth 1 plays at most 40 nodes, the count of the search without cutoffs
  past the horizon included (Knuth and Moore 1975: a search with cutoffs
  plays a subset of those moves, as `../uci/go-nodes.uci` argues), and at
  least its 34 root moves. So it finishes within the limit, with
  `pv c6b7 a8a7`; its total reads `{nodes}` (D145).
- Depth 2 gets at least 8 nodes and at most 14. Captures and promotions to
  a queen form one group, tried before the killer moves and the quiet moves
  that history orders (glossary, capture, killer move and history); c6b7,
  depth 1's best move, is in that group too. Without cutoffs c6b7 and its
  tree at depth 2 take 4 nodes, and h7c7 with its tree 4. So in either
  order h7c7 is scored as `mate 2` within the 8 nodes.
- Depth 2 cannot finish within 14 nodes: whatever the order and the
  pruning, it enters each of the 34 root moves at least once.

So the node limit interrupts depth 2 with `mate 2` for h7c7 already in hand,
and 3 plies are within 2N = 4. A search that kept the unfinished depth would
report depth 2 or send `bestmove h7c7`. The rule keeps depth 1's
`bestmove c6b7`. The statement of the order rests on the glossary alone:
nothing in it depends on the order inside the capture group, on killer
moves or on history (fisher-f1mu, merged as cd4b3a05). If fisher tried a
quiet move before the capture group, h7c7 might not be reached and the
session would pass without testing this, but it could never fail a correct
search.

Stockfish's probe of the first staging's fixture reported `mate 1` at
depth 1, because it examines the positions at its horizon, as fisher now
does. Only its rule (`!threads.stop`: an interrupted depth never triggers
the stop) applies here, and it does not depend on the position.

### Release under go infinite

The owner decided in fisher-6fu that under `go infinite` the held move is
kept until `stop`, and the April 2006 UCI specification says the same of
`infinite`: "search until the stop command. Do not exit the search
without being told so in this mode!" A mate within N moves therefore
ends the deepening, as it does without `infinite`, but not the wait for
`stop`. `go-infinite-mate.uci` expects depth 1 with `mate 1`, then
`readyok` with nothing between, then `bestmove g6g7` after `stop`.
g6g7 is the reference's only best move at depth 1.

Stockfish 19 differs, and that difference is recorded, not followed. The
probe `mating-infinite-mate-1` printed `mate 1` and `bestmove g6g7` before
`isready`, and nothing after `stop`. The mate sets `threads.stop`, and the
wait for `stop` under `infinite`
([line 224](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp#L224))
runs only while `threads.stop` is false.

## What each case can prove wrong

The observations fisher-6fu names, and the slip each one catches. The
line numbers are those of the restaged files.

| Slip | Fails at |
|---|---|
| The mate is not checked, or not for a mate by fisher | `stops-mating.uci:31` (depth 2 in place of `bestmove`) |
| Not for a mate against fisher | `stops-mated.uci:37` (depth 3 in place of `bestmove`) |
| Plies compared with N, not 2N | `stops-mated.uci:37` and `:54`; `stops-mating.uci:44` |
| `<` in place of `<=` on plies | `stops-mated.uci:37` and `:54`, both at the mated boundary |
| One ply too many allowed (`<= 2N + 1`) | `beyond-limit.uci:32` (`bestmove` in place of depth 4) |
| A mate beyond 2N plies stops the search, either sign | `beyond-limit.uci:32` and `:47` |
| `mate` does not lift the default depth of 4 | `stops-mated.uci:49` (`bestmove` in place of depth 5) |
| The mate is not checked when `depth` is also given | `stops-mating.uci:44` (depth 4 in place of `bestmove`) |
| `mate 0` read as a limit that lifts the default depth | `mate-zero.uci:30` (depth 5 in place of `bestmove`) |
| `mate 0` read as a limit that a mate in one meets | `mate-zero.uci:25` (`bestmove` in place of depth 2) |
| No mate, but the search stops early or reports a mate | The `go-parameters` block, before its depth-5 line |
| An interrupted depth's mate is reported or its move kept | `interrupted-depth.uci:45` (depth 2, or `bestmove h7c7`, in place of `bestmove c6b7`) |
| Under `go infinite`, the move is sent when the mate stops the search, as Stockfish does | `go-infinite-mate.uci:32` (`bestmove` in place of `readyok`) |
| Under `go infinite`, the mate does not stop the deepening | `go-infinite-mate.uci:32` or `:35`, when a later depth is reported before `stop` takes effect |

### Runs against fisher at cd4b3a05 (fisher-ycgn)

On 2026-12-08, in a throwaway worktree of `origin/main` at `cd4b3a05`, the
current runner played copies of the restaged sessions, and a copy of
`uci/go-parameters.uci` with the block replaced, placed under
`expectations/uci/` and registered by a throwaway change to
`crates/fisher/tests/transcripts.rs`; nothing of it was committed. fisher at
`cd4b3a05` parses `mate` and ignores it.

| Session | Result |
|---|---|
| `stops-mating.uci` | Failed at line 31: `info depth 2 ... score mate 1 ... pv g6g7` in place of `bestmove g6g7` |
| `stops-mating.uci`, second search alone | Failed at its `bestmove d3c4`: `info depth 4 ... score mate 2 ... pv d3c4 a5a4 f6a6` |
| `stops-mated.uci` | Failed at line 37: `info depth 3 ... score mate -1 ... pv h8g8 h6g7` in place of `bestmove h8g8` |
| `stops-mated.uci`, second search alone | Failed at its depth-5 line: `bestmove c1b1` after depth 4 |
| `beyond-limit.uci` | Passed |
| `mate-zero.uci` | Passed |
| `interrupted-depth.uci` | Passed |
| `go-infinite-mate.uci` | Failed at line 32: `info depth 2 ... score mate 1 ... pv g6g7` in place of `readyok` |
| `go-parameters.uci` with the block | Passed |

The four that pass describe behaviour fisher already has, since ignoring
`mate` is right for them: they guard the implementation against stopping too
early, against lifting the default depth for `mate 0`, and against a mate
from an unfinished depth. Every literal depth, score, principal variation and
best move in them, and in the parts of the failing sessions before the
failure, matched fisher. That agreement is a check of the transcripts' form,
not where any value came from. Asked `go depth 2` on the interrupted
fixture, fisher reported depth 1 `cp 1306` with 37 nodes, within the 40 of
the bound, and depth 2 `mate 2` with `pv h7c7 a8a7 c7b7`; `go mate 2 nodes
48` sent depth 1 alone and `bestmove c6b7`.

`interrupted-depth.uci` has not been seen failing in its restaged form. The
first staging showed its fixture failing against a broken copy of `search`;
building one now would mean reading fisher's search, which this restaging
does not do. fisher-6fu shows it failing once, against a broken copy that
keeps an interrupted depth's mate, before relying on it
([docs/evidence.md](../../docs/evidence.md)).

### Runs against fisher at 5a7d332 (the first staging)

Kept as the record; the sessions, positions and line numbers below are those
of the first staging, for the search that stopped at the horizon. The
current runner played copies of the sessions, and a copy of
`uci/go-parameters.uci` with the block replaced, placed in `uci/go-mate/`
and registered by a throwaway change to `crates/fisher/tests/transcripts.rs`,
since reverted. fisher at `5a7d332` parses `mate` and ignores it.

| Session | Result |
|---|---|
| `stops-mating.uci` | Failed at line 25: `info depth 3 ... score mate 1 ... pv g6g7` in place of `bestmove g6g7` |
| `stops-mating.uci`, second search alone | Failed at its `bestmove d3c4`: `info depth 5 ... score mate 2 ... pv d3c4 a5a4 f6a6` |
| `stops-mated.uci` | Failed at line 26: `info depth 4 ... score mate -1 ... pv h8g8 h6g7` in place of `bestmove h8g8` |
| `stops-mated.uci`, second search alone | Failed at its depth-5 line: `bestmove h8g8` after depth 4 |
| `beyond-limit.uci` | Passed |
| `mate-zero.uci` | Passed |
| `interrupted-depth.uci` | Passed |
| `interrupted-depth.uci`, against a broken copy of `search` that ends an interrupted depth with the root moves scored so far | Failed at line 27: `info depth 2 ... score mate 1 nodes 38 ... pv e1e8` in place of `bestmove d8a5` |
| `go-infinite-mate.uci` | Failed at line 26: `info depth 3 ... score mate 1 ... pv g6g7` in place of `readyok` |
| `go-parameters.uci` with the block | Passed |

`interrupted-depth.uci` (in its present form) and `go-infinite-mate.uci`
were run on 2026-11-28 at `92df2bd`, whose fisher is that of `aa032e1`
on main, after review of the first staging. The broken copy changed the root loop
of `search` so that an interrupted reply search ended the depth with the
moves already ranked, then was reverted. The four that pass describe
behaviour fisher already has, since ignoring
`mate` is right for them. They guard the implementation against
stopping too early, against lifting the default depth for `mate 0`, and
against a mate from an unfinished depth. Every literal depth, score,
principal variation and best move in them, and in the parts of the
failing sessions before the failure, matched fisher. That agreement is a
check of the transcripts' form, not where any value came from.

## What the staging does not show

- **An interrupted depth under other move orders.** The fixture tests a
  kept partial result only if fisher scores h7c7 within 8 nodes of depth 2,
  which trying the capture group first guarantees (see
  [The interrupted depth](#the-interrupted-depth)).
- **A stop under `go infinite` that the race hides.** If the mate did not
  stop the deepening and fisher read `stop` before reporting depth 2,
  `go-infinite-mate.uci` would pass. On main it failed at line 32; in the
  review's 30 replays against main it failed 22 times at line 32 and 8 times
  at line 35, each time on the extra depth-2 record. Only the deterministic
  check in [Activation](#activation) closes the race.
- **MultiPV.** Stockfish checks the first variation alone. No session
  sets `MultiPV` beside `mate`.
- **N greater than the search reaches**, negative N, or a non-numeric N.
  fisher-6fu claims none of them.
- **Bare `go mate N` with no mate to find.** It runs until another limit
  or `stop`, so every session that might not find a mate pairs `mate`
  with `depth` or `nodes`.
- **Node totals** other than the depth-1 totals below a root with one
  legal move, where the horizon is quiet (D145).

## Restaged past the horizon under the tables (fisher-ycgn)

fisher-cyj.2 staged these sessions for the search that stopped at the
horizon and counted material. fisher-esh.3 and fisher-qd7 restaged the active
sessions when the search began to look past the horizon (D141 to D143), and
fisher-b2e.3 those the tables change (D162, D163), but neither restaged this
directory. fisher-ycgn restaged it once for both, by running the reference of
[`reference.txt`](reference.txt) with `--past-the-horizon --evaluation=tables`
(the plain minimax directly; `../piece-square-tables/restage.py --plan` was
not used, since its grammar refuses `go mate` and a plan row has no column
for it). Every searched record was re-derived; the rules, the probes and the
derivation of the stop from Stockfish 19 did not change.

| Session | Change | Why |
|---|---|---|
| `stops-mating.uci` | The mate in one stops at depth 1 (`mate 1` from `cp 900` and depth 2); the rook mate in two stops at depth 3 with `cp 556` and `cp 535` before it (from depth 4, `cp 500` before it); depth-1 total `{nodes}` (from 22); literal variations at depths 1 and 2 | A mate shows a depth earlier past the horizon; the tables score every position; one root move and one variation reach each score; a check stands at the horizon of depth 1 (D145) |
| `stops-mated.uci` | The queen search stops at depth 2 (`mate -1`, from depth 3) with `cp -1022` at depth 1; depth-2 total `{nodes}` (from 23). The second search is a new position, the rook mate in three `8/8/8/8/8/2K5/3R4/2k5 b`, under `go mate 3`, stopping at depth 6 (`mate -3`) | The rook mated in two now shows its mate at depth 4, the default depth, so it could no longer show that `mate` lifts the default depth: a search that ignored that rule would stop at depth 4 anyway. A mate in two against fisher shows by depth 4 at the latest, so the boundary moved to N = 3, whose 6 plies show at depth 6 |
| `beyond-limit.uci` | The rook mate in two shows from depth 3, the rook mated in two from depth 4, each with new scores before it; totals at depth 1 of the rook mate and at depth 2 of the mated read `{nodes}` | As above; the sessions still reach their depth limits of 5 and 6 |
| `mate-zero.uci` | `mate 1` at every depth 1 to 4 (from `cp 900` at depth 1) | The mate shows at depth 1 |
| `go-infinite-mate.uci` | The mate stops the deepening at depth 1 (from depth 2) | The mate shows at depth 1 |
| `interrupted-depth.uci` | New position `k1K5/1rb4Q/2B5/8/8/8/6B1/8 w`, `go mate 2 nodes 48`, `bestmove c6b7` | Past the horizon the old fixture's mate in one showed at depth 1, so no depth was interrupted with a mate that depth 1 lacked; see [The interrupted depth](#the-interrupted-depth) |
| `go-parameters-mate.txt` | `cp 36`, `0`, `35`, `0`, `33` at depths 1 to 5 (from `cp 0` and `cp 100`); depth-1 total 20 stays | The tables; no position at the horizon of depth 1 has a capture or a check |

## Activation

[#328](https://github.com/fernandobandeira/fisher/pull/328) moved the six
sessions and activated the staged `go-parameters.uci` block.

fisher-6fu activates the staging in the slice that implements `mate`:

- Move the six `.uci` sessions unchanged into `expectations/uci/go-mate/`
  and register each in `register_transcripts!` in
  `crates/fisher/tests/transcripts.rs` under `play_transcript`, as
  `go-mate/stops-mating`, `go-mate/stops-mated`, `go-mate/beyond-limit`,
  `go-mate/mate-zero`, `go-mate/interrupted-depth` and
  `go-mate/go-infinite-mate`.
- In `expectations/uci/go-parameters.uci`, replace the records from
  `> go mate 1` through the first `< bestmove {legal}` after it, with
  the two comments between them, by the lines below `# ---` in
  [`go-parameters-mate.txt`](go-parameters-mate.txt), unchanged. The
  existing `go_parameters` test then plays it.
- Add the deterministic check that fisher-6fu carries from its comment of
  2026-11-28, with the restaged depths: under `go infinite mate 1` on the
  mate-in-one position, observe whether depth 2 starts after the qualifying
  mate at depth 1, before `stop` is sent (for example through the injected
  search in `uci`'s session tests, or a `deepening` unit test with a
  scripted search), and fail if it does. Past the horizon the mate shows at
  depth 1, so the depth that must not start is depth 2, not depth 3 as the
  comment was written. `go-infinite-mate.uci` alone can miss an engine that
  keeps searching when `stop` wins the race (see
  [What the staging does not show](#what-the-staging-does-not-show)).
- Show `interrupted-depth.uci` failing once against a broken copy of
  fisher that keeps, or reports, an interrupted depth's mate, before
  relying on it: the restaged fixture has not been seen failing (see
  [Runs against fisher at cd4b3a05](#runs-against-fisher-at-cd4b3a05-fisher-ycgn)).
- Leave this README, `reference.txt`, `probes.txt` and
  `go-parameters-mate.txt` here as the record, and add a line to this
  section naming the pull request that moved the sessions.
- The commit touches protected paths and carries a `Guard-Change:` line.

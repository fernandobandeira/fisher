# Sessions for go mate

Staged on 2026-11-28 by fisher-cyj.2, by an author who implements none of
fisher-6fu. No test reads this directory yet. fisher-6fu activates it; see
[Activation](#activation).

fisher-6fu makes `go mate N` stop the search at the first finished depth
whose best variation has a mate, for either color, within N moves. These
files hold the sessions that the stop must pass and the values they expect.

| File | What it holds |
|---|---|
| [`stops-mating.uci`](stops-mating.uci) | Two searches where fisher mates: `go mate 1` stopping at a mate in one, `go mate 2 depth 6` stopping at a mate in two. |
| [`stops-mated.uci`](stops-mated.uci) | Two searches where fisher is mated: `go mate 1` stopping at mate -1, bare `go mate 2` stopping at mate -2 on depth 5. |
| [`beyond-limit.uci`](beyond-limit.uci) | `go mate 1` on the same two-move mates, for each color, reaching its depth limit. |
| [`mate-zero.uci`](mate-zero.uci) | `go mate 0` treated as absent: the default depth of 4. |
| [`go-infinite-mate.uci`](go-infinite-mate.uci) | `go infinite mate 1`: the mate stops the deepening at depth 2, and the move is held until `stop`. |
| [`interrupted-depth.uci`](interrupted-depth.uci) | `go mate 1 nodes 38`: the node limit interrupts depth 2 after its mating root move was scored; the move of depth 1 is kept. |
| [`go-parameters-mate.txt`](go-parameters-mate.txt) | Not a session. The block that replaces the ignored `go mate 1` case in [`uci/go-parameters.uci`](../uci/go-parameters.uci): `go mate 1 depth 5` from the starting position. |
| [`reference.txt`](reference.txt) | The plain-minimax reference: its script, its output for every position here, and how the positions were found. fisher-esh.2 added the switch `--past-the-horizon` to `minimax.py` for fisher-esh.3 ([`../past-the-horizon/`](../past-the-horizon/README.md)); without it the output is unchanged. |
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

The probes ran the binary on 2026-11-28: the Homebrew arm64 bottle at
`/opt/homebrew/bin/stockfish`, whose first line of output is
`Stockfish 19 by the Stockfish developers (see AUTHORS file)`, as
fisher-2ou and fisher-qy2.1 probed it. Every probe agrees with the rule:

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
every position it reaches, so it reports `mate 1` at depth 1 and `mate 2`
at depth 3. fisher scores the horizon by material without asking whether
the position there has a legal move (fisher-2aj rules 2 and 3), so a mate
on ply P first shows at depth P + 1: the mate-in-one fixture reports
`cp 900` at depth 1 and `mate 1` from depth 2. Every depth, score,
principal variation, best move and exact node total in these sessions
comes from the plain minimax in [`reference.txt`](reference.txt), written
for this ticket on python-chess 1.11.2 (Python 3.9.6) from fisher-2aj
rules 1–7 alone, with the depth as a parameter. Nothing came from running
fisher or reading its search.

Before using it, the reference reproduced the values already committed
for the two fixtures it shares with `uci/`: 23, 15, 373 and 840 nodes at
plies 1 to 4 for the mate-in-one position (`uci/mate-in-one.uci`), and
1, 22, 52, 782 and 2281 nodes in the searches of depths 1 to 5 for the
forced position (`uci-depth-and-nodes/README.md`). From the starting
position its search of depth D enters the sum of the published perft
counts for depths 1 to D: 20, 420, 9322, 206,603 and 5,072,212 nodes for
D = 1 to 5.

### The positions

| Position | FEN | Mate | Reference | Origin |
|---|---|---|---|---|
| Mate in one | `7k/8/5KQ1/8/8/8/8/8 w - - 0 1` | Qg7 on ply 1 | `cp 900` at depth 1; `mate 1`, `pv g6g7`, from depth 2 | `uci/mate-in-one.uci` |
| Rook mate in two | `8/8/5R2/k7/8/3K4/8/8 w - - 0 1` | d3c4, a5a4 forced, f6a6 on ply 3 | `cp 500` at depths 1–3; `mate 2`, `pv d3c4 a5a4 f6a6`, at depths 4 and 5 | Seeded search, `reference.txt` |
| Forced, mated in one | `7k/8/5K1Q/8/8/8/8/8 b - - 0 1` | h8g8, h6g7 on ply 2 | `cp -900` at depths 1–2; `mate -1`, `pv h8g8 h6g7`, from depth 3 | `uci/go-depth.uci` |
| Forced, mated in two | `7k/8/R6K/8/8/8/8/8 b - - 0 1` | h8g8, a6f6, g8h8 forced, f6f8 on ply 4 | `cp -500` at depths 1–4; `mate -2`, `pv h8g8 a6f6 g8h8 f6f8`, at depths 5 and 6 | Seeded search, `reference.txt` |
| Two captures | `3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1` | e1e8 takes the bishop with checkmate on ply 1 | `cp 300`, `pv d8a5`, at depth 1 (d8a5 takes the queen, the only best move); `mate 1`, `pv e1e8`, at depth 2 | Built for this ticket, `reference.txt` |
| Starting position | `startpos` | None within 5 plies | `cp 0` at depths 1–4; `cp 100` at depth 5 | `uci/go-parameters.uci` |

At each mate depth the reference finds one best root move and one
principal variation, so the move and the variation are literal. A
principal variation ends at the checkmate, shorter than the depth (D5).
Where several variations tie, the session reads `{pv}`, and the runner's
replay under D5 checks it at depths 1 to 4. The starting position's
depth-5 `cp 100` is a pawn taken on ply 5 and scored at the horizon
before any recapture; six root moves reach it (c2c3, c2c4, b2b3, e2e3,
e2e4, g2g3), so its `bestmove` reads `{legal}`.

### Node totals

Each depth-1 total is the number of legal moves at the root: 23, 22, 1, 1,
24 and 20. Below a root with one legal move the depth-2 total is exact under
the owner decision on PR #74: 23 for the forced queen position (as in
`uci/go-depth.uci`) and 18 for the forced rook position (1 node at
depth 1, then h8g8 and its 16 replies). Every other total at depth 2 or
more reads `{nodes}` (fisher-4yn.1), including the starting position's
depth 2 in the `go-parameters` block, as in the other blocks of that
session, which follow earlier searches.

### The interrupted depth

`interrupted-depth.uci` needs a depth that the node limit interrupts after
a mating root move was scored, where keeping that partial result would
change the move. The two-captures position was built for it. Its 24 legal
moves include two captures: d8a5 takes the queen and is the only best
move at depth 1 (`cp 300`), and e1e8 takes the bishop with checkmate,
which depth 1 scores by material at the horizon (`cp -300`) and depth 2
finds as `mate 1`.

`go mate 1 nodes 38` gives:

- Depth 1 enters exactly the 24 root moves, within the limit, so it
  finishes with `pv d8a5`.
- Depth 2 gets nodes 25 to 38, 14 nodes. Captures are tried before quiet
  moves (glossary, capture and killer move), and depth 1's best move
  d8a5 is a capture. If d8a5 comes first it costs at most 1 + 12 nodes
  (its 12 replies stand at the horizon), and e1e8 is then entered as node
  38 at the latest. If e1e8 comes first it is node 25. Either way, the
  checkmate is scored when e1e8 is entered, because the position it
  reaches has no legal move.
- Depth 2 cannot finish within 14 nodes: whatever the order and the
  pruning, it enters each of the 24 root moves at least once.

So the node limit interrupts depth 2 with `mate 1` for e1e8 already in
hand. A search that kept the unfinished depth would report depth 2 or
send `bestmove e1e8`. The rule keeps depth 1's `bestmove d8a5`. The
counts are in `reference.txt` (`interrupt.py`). If fisher tried quiet
moves before captures, e1e8 might not be reached and the session would
pass without testing this, but it could never fail a correct search.

Stockfish's own probe of this fixture reports `mate 1` at depth 1, from
24 nodes, because it examines the positions at its horizon. Only its rule
(`!threads.stop`: an interrupted depth never triggers the stop) applies
here.

### Release under go infinite

The owner decided in fisher-6fu that under `go infinite` the held move is
kept until `stop`, and the April 2006 UCI specification says the same of
`infinite`: "search until the stop command. Do not exit the search
without being told so in this mode!" A mate within N moves therefore
ends the deepening, as it does without `infinite`, but not the wait for
`stop`. `go-infinite-mate.uci` expects depth 2 with `mate 1`, then
`readyok` with nothing between, then `bestmove g6g7` after `stop`.
g6g7 is the reference's only best move at depth 2.

Stockfish 19 differs, and that difference is recorded, not followed. The
probe `mating-infinite-mate-1` printed `mate 1` and `bestmove g6g7` before
`isready`, and nothing after `stop`. The mate sets `threads.stop`, and the
wait for `stop` under `infinite`
([line 224](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp#L224))
runs only while `threads.stop` is false.

## What each case can prove wrong

The observations fisher-6fu names, and the slip each one catches. The
line numbers are those of the staged files.

| Slip | Fails at |
|---|---|
| The mate is not checked, or not for a mate by fisher | `stops-mating.uci:25` (depth 3 in place of `bestmove`) |
| Not for a mate against fisher | `stops-mated.uci:26` (depth 4 in place of `bestmove`) |
| Plies compared with N, not 2N | `stops-mated.uci:26`; `stops-mating.uci:38` |
| `<` in place of `<=` on plies | `stops-mated.uci:26` and `:43`, both at the mated boundary |
| One ply too many allowed (`<= 2N + 1`) | `beyond-limit.uci:24` (`bestmove` in place of depth 5) |
| A mate beyond 2N plies stops the search, either sign | `beyond-limit.uci:24` and `:37` |
| `mate` does not lift the default depth of 4 | `stops-mated.uci:41` (`bestmove` in place of depth 5) |
| The mate is not checked when `depth` is also given | `stops-mating.uci:38` (depth 5 in place of `bestmove`) |
| `mate 0` read as a limit that lifts the default depth | `mate-zero.uci:24` (depth 5 in place of `bestmove`) |
| `mate 0` read as a limit that a mate in one meets | `mate-zero.uci:20` (`bestmove` in place of depth 3) |
| No mate, but the search stops early or reports a mate | The `go-parameters` block, before its depth-5 line |
| An interrupted depth's mate is reported or its move kept | `interrupted-depth.uci:27` (depth 2, or `bestmove e1e8`, in place of `bestmove d8a5`) |
| Under `go infinite`, the move is sent when the mate stops the search, as Stockfish does | `go-infinite-mate.uci:26` (`bestmove` in place of `readyok`) |
| Under `go infinite`, the mate does not stop the deepening | `go-infinite-mate.uci:26` or `:29`, when a later depth is reported before `stop` takes effect |

### Runs against fisher at 5a7d332

The current runner played copies of the sessions, and a copy of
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
  kept partial result only if fisher reaches e1e8 within 14 nodes of
  depth 2, which captures-first order guarantees (see
  [The interrupted depth](#the-interrupted-depth)).
- **A stop under `go infinite` that the race hides.** If the mate did not
  stop the deepening and fisher read `stop` before reporting depth 3,
  `go-infinite-mate.uci` would pass. On main it failed at line 26.
- **MultiPV.** Stockfish checks the first variation alone. No session
  sets `MultiPV` beside `mate`.
- **N greater than the search reaches**, negative N, or a non-numeric N.
  fisher-6fu claims none of them.
- **Bare `go mate N` with no mate to find.** It runs until another limit
  or `stop`, so every session that might not find a mate pairs `mate`
  with `depth` or `nodes`.
- **Node totals** at depth 2 or more, other than the two below a root
  with one legal move, as in every session since fisher-4yn.1.

## Activation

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
- Leave this README, `reference.txt`, `probes.txt` and
  `go-parameters-mate.txt` here as the record, and add a line to this
  section naming the pull request that moved the sessions.
- The commit touches protected paths and carries a `Guard-Change:` line.

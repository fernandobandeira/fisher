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
| [`interrupted-depth.uci`](interrupted-depth.uci) | `go mate 1 nodes 24`: the node limit interrupts the depth that would find mate -1. |
| [`go-parameters-mate.txt`](go-parameters-mate.txt) | Not a session. The block that replaces the ignored `go mate 1` case in [`uci/go-parameters.uci`](../uci/go-parameters.uci): `go mate 1 depth 5` from the starting position. |
| [`reference.txt`](reference.txt) | The plain-minimax reference: its script, its output for every position here, and how the positions were found. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for each case, one fresh process each, and the script that ran them. |

The sessions use the record format of [`expectations/README.md`](../README.md#uci-transcripts)
and the full searched spelling of D41. Each file's header names its
sources; a comment above each response says where its value comes from.

## Where the values come from

Two sources, each for what the other cannot give.

**The stopping rule and the protocol: Stockfish 19.**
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
| `mating-infinite-mate-1` | See [What the staging does not show](#what-the-staging-does-not-show). |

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

Each depth-1 total is the number of legal moves at the root: 23, 22, 1, 1
and 20. Below a root with one legal move the depth-2 total is exact under
the owner decision on PR #74: 23 for the forced queen position (as in
`uci/go-depth.uci`) and 18 for the forced rook position (1 node at
depth 1, then h8g8 and its 16 replies). Every other total at depth 2 or
more reads `{nodes}` (fisher-4yn.1), including the starting position's
depth 2 in the `go-parameters` block, as in the other blocks of that
session, which follow earlier searches.

`interrupted-depth.uci` sends `go nodes 24` beside `mate 1`. Depth 2
finishes at 23 nodes, within the limit (fisher-5sg.5: a limit equal to a
finished depth's total lets that depth finish). Depth 3 cannot finish
within one more node: it must enter h8g8 and at least one reply. So the
node limit interrupts depth 3, which is the depth that would report
`mate -1`.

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
| An interrupted depth's mate is reported | `interrupted-depth.uci:22` (depth 3 in place of `bestmove`) |

### Runs against fisher at 5a7d332

The current runner played copies of the five sessions, and a copy of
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
| `go-parameters.uci` with the block | Passed |

The four that pass describe behaviour fisher already has, since ignoring
`mate` is right for them. They guard the implementation against
stopping too early, against lifting the default depth for `mate 0`, and
against a mate from an unfinished depth. Every literal depth, score,
principal variation and best move in them, and in the parts of the
failing sessions before the failure, matched fisher. That agreement is a
check of the transcripts' form, not where any value came from.

## What the staging does not show

- **`go infinite mate N`.** fisher-6fu says the held move is kept until
  `stop` under `go infinite`. Stockfish 19 does otherwise once a mate
  stops it: the probe `mating-infinite-mate-1` printed `mate 1` and
  `bestmove g6g7` before `isready`, and nothing after `stop`. The stop
  sets `threads.stop`, and the wait for `stop` under `infinite`
  ([line 224](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp#L224))
  runs only while `threads.stop` is false. The April 2006 specification
  says `infinite` searches until `stop`. Which of the two fisher follows
  when a mate is found is the owner's decision, so no session covers it.
- **An interrupted depth, fully.** Over UCI an interrupted depth ends the
  search whatever `mate` says, so the only sign of a mate taken from it is
  a report of that depth. `interrupted-depth.uci` checks that. A rule that
  read an unfinished depth's mate but did not report it cannot be seen.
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

- Move the five `.uci` sessions unchanged into `expectations/uci/go-mate/`
  and register each in `register_transcripts!` in
  `crates/fisher/tests/transcripts.rs` under `play_transcript`, as
  `go-mate/stops-mating`, `go-mate/stops-mated`, `go-mate/beyond-limit`,
  `go-mate/mate-zero` and `go-mate/interrupted-depth`.
- In `expectations/uci/go-parameters.uci`, replace the records from
  `> go mate 1` through the first `< bestmove {legal}` after it, with
  the two comments between them, by the lines below `# ---` in
  [`go-parameters-mate.txt`](go-parameters-mate.txt), unchanged. The
  existing `go_parameters` test then plays it.
- Leave this README, `reference.txt`, `probes.txt` and
  `go-parameters-mate.txt` here as the record, and add a line to this
  section naming the pull request that moved the sessions.
- The commit touches protected paths and carries a `Guard-Change:` line.

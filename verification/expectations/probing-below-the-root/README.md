# Whether a search probes below its root: two examples

**Dormant.** Staged on 2026-12-22 for fisher-18i8.2 against main
`79253639f43c0d1089207c89e8e7c4e43159c49e`. No test reads these files yet. The
author writes neither the verifier nor the fix (fisher-r6y D192). The values
come from python-chess 1.11.2, shakmaty-syzygy 0.28.1 and two implementations
of the rules, never from fisher's output.

D200 refuses a remembered score when the search in hand and the search that
found it differ in whether they probe below the root. The two examples are:

1. an ordinary bound that differs only because of probes below it;
2. one root and one `SyzygyPath` where the root moves a search may play decide
   whether it probes.

| File | What it holds |
|---|---|
| [`bounds.tsv`](bounds.tsv) | Example 1: every reply's plain minimax score, and the bound the window must leave |
| [`eligible-moves.tsv`](eligible-moves.tsv) | Example 2: the table data after each root move, and on or off for each list |
| [`stockfish.txt`](stockfish.txt) | Stockfish 19's own answer for example 2, from [`stockfish.py`](stockfish.py) |
| [`derive.py`](derive.py) | The derivation, its checks and its controls |
| [`sources.sha256`](sources.sha256) | The merged inputs the derivation reads |

"On" and "off" mean whether the search probes below its root, in effect.

## Example 1: an ordinary bound that depends on probes below it

The node is `8/4p3/3k4/5Q2/8/8/8/2K5 b - - 1 1`, at ply 1 with a remaining depth
of 2, searched in the window (-883, -882). The tables are the committed ones
with the default options, so the limit in use is 4 pieces and the probe depth
in use is 0 (D155, D159).

| Probing | Plain score | Bound to expect | Probes with nothing remembered |
|---|---|---|---|
| off | -880, by e7e6 | ordinary Lower, at least -882 | none |
| on | -886, by d6c7 | ordinary Upper, at most -883 | after e7e6 and after e7e5, both answered |

- **The bound is ordinary in both.** The halfmove clock is 1, so D128 does not
  probe the node itself.
- **Where the difference comes from.** e7e6 and e7e5 set the clock to 0. With
  probing on, the position after each is probed at ply 2 and is a win for
  White: Lower 19998, which is 20000 counted from that position. That ends
  its search. With probing off, e7e6 scores -880 and reaches the window.
- **Compare the side, not a number.** A fail-soft search may return any sound
  bound: from -882 to -880 off, and from -886 to -883 on.
- **An Upper need not supply a move.** No reply reaches the window with probing
  on. Check that the move is kept only where the slot holds one. The Lower has
  a move that reached the window, and only e7e6 can.

What D200 asks of a read at the same clock, remaining depth and window. Use a
separate copy of the table for each.

| Slot from | Read with | Expected |
|---|---|---|
| off, Lower | off | It ends the search, at least -882 |
| on, Upper | on | It ends the search, at most -883 |
| off, Lower | on | Refused. The search then returns at most -883 |
| on, Upper | off | Refused. The search then returns at least -882 |

In the last two, scores of the positions below the node come from the same
earlier search. They must be refused too, a direct probe's score included, or
the result can still land on the wrong side.

## Example 2: the moves a search may play decide it

The root is `random-3:320` of [`random-3.tsv`](../syzygy/random-3.tsv),
`8/8/2p5/8/8/8/k7/4K3 b - - 0 1`. The path is one directory with the 35 `.rtbw`
files of `verification/fixtures/syzygy` and no `.rtbz` file. All six legal
moves win.

| `searchmoves` | Below the root | Why |
|---|---|---|
| none (all six moves) | on | The five king moves need the missing DTZ file, so the root is ranked by WDL, and it is won |
| c6c5 | off | A pawn move is ranked from the WDL after it, so no probe fails |
| c6c5 a2b3 | on | a2b3 needs the missing DTZ file |

- **The rule** is D137, which follows Stockfish 19's
  `Tablebases::rank_root_moves` (`src/syzygy/tbprobe.cpp` lines 1790 to 1960 at
  `edb0d9db6731067ec50ce619ff372b463bc4dd5d`). It reads the root moves left after
  `searchmoves`. Probing stays on only when a probe misses its DTZ file and the
  best of those moves wins.
- **The data** is in `eligible-moves.tsv`, one row for each root move. Both
  table witnesses miss the DTZ file after the same five moves.
- **Stockfish 19 agrees.** At a ranked root it counts one table hit for each
  root move. Any more are probes below the root: 42 hits for 6 moves, 1 for 1,
  and 38 for 2.
- **Do not judge the c6c5 list with a helper that asks about every legal move.**
  `probes_inside` in [`reference.py`](../syzygy/search/reference.py) and in the
  tests of `search` does, and answers "on".
- **Observe the state itself.** That the root is ranked, or that a search with a
  full window returns, does not show whether a remembered score was refused.

## How it was checked

- `derive.py`'s search and the merged `reference.py` with D198 give the same
  score for every reply and for the node, on and off.
- The bound's side and the probes hold in all 24 orders of the four replies.
- python-chess and shakmaty-syzygy agree on every position asked.
- `derive.py` first checks its inputs against `sources.sha256`, and every table
  against the fixture's `SHA256SUMS`.

`derive.py PROBE --controls` breaks one rule at a time. Each stopped the
derivation on 2026-12-22:

| Broken rule | What stopped it |
|---|---|
| A positive clock is probed | d6c7 scores -19998, not -886 |
| Nothing is probed | e7e6 scores -880, not -19998 |
| A table score is one ply off | e7e6 scores -19997, not -19998 |
| No capture past the horizon | d6c6 scores -883, not -963 |
| The state comes from every legal root move | c6c5 is on; Stockfish 19 is off |
| The state comes from the path alone | c6c5 is on; Stockfish 19 is off |
| Any ranked root is off | All moves are off; Stockfish 19 is on |
| A pawn move needs a DTZ file | c6c5 is on; Stockfish 19 is off |
| A quiet move needs no DTZ file | All moves are off; Stockfish 19 is on |

## Limits

- The two searches share PeSTO, the D196 exchange value and python-chess.
- D198 is applied but changes no score here.
- The probes in the table above are for a search that remembers nothing. A
  remembered score that fits may replace one.
- Nothing here says what fisher does today. The verifier shows its checks
  failing on its own parent.
- The Stockfish counts can change with the build. Only "more than the ranked
  moves" is read.

## Producing the files again

From the repository root, with python-chess 1.11.2, Stockfish 19 as `STOCKFISH`
and an output directory `OUT`:

```sh
cargo build --release --manifest-path verification/expectations/syzygy/shakmaty-probe/Cargo.toml --target-dir OUT
python3 -I verification/expectations/probing-below-the-root/derive.py OUT/release/shakmaty-probe --check
python3 -I verification/expectations/probing-below-the-root/derive.py OUT/release/shakmaty-probe --controls
python3 -I verification/expectations/probing-below-the-root/stockfish.py STOCKFISH
```

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| In the window (-883, -882) the node leaves an ordinary Lower of at least -882 with probing off, and an ordinary Upper of at most -883 with it on | Another plain score or side, or a probe of the node itself | `reference.py` with D198 and `derive.py`'s search; both table witnesses | -880 off and -886 on, in both searches; the side holds in 24 of 24 orders | 79253639 |
| The difference comes from direct probes after e7e6 and e7e5 | Another set of probes, or a kind or score other than Lower 19998 | D128; both table witnesses | Both probed in all 24 orders with probing on, none with it off | 79253639 |
| With the WDL files alone, `random-3:320` probes below the root for all moves and for c6c5 a2b3, and not for c6c5 | Another answer from the data after the eligible moves, or from Stockfish 19 | D137; both table witnesses; Stockfish 19 | On, on and off; Stockfish 19 agrees on all three | 79253639 |
| Each check can fail | A broken rule passes | The nine controls above | 9 of 9 stop | 79253639 |

Open: the use and refusal of real slots is fisher-18i8.2's to show.

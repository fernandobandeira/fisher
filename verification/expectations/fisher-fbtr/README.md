# The first line at a root whose moves have different tablebase ranks

**Dormant.** Staged on 2026-12-25 by fisher-fbtr.1 for fisher-fbtr, against
main `bd2323654a79c90736254bb4bf3f132c53bb79d1`. No test reads these files yet.
The author writes neither the verifier nor the fix (fisher-r6y D192). The values
come from python-chess 1.11.2, shakmaty-syzygy 0.28.1 and the merged plain
minimax, never from fisher's output.

At a root the tables rank, fisher takes its first line from the best tablebase
rank. A move of a lower rank can hold out longer, so a losing mate on that line
need not be forced. fisher-fbtr is such a case.

| File | What it holds |
|---|---|
| [`roots.tsv`](roots.tsv) | 13 positions and where each is from |
| [`moves.tsv`](moves.tsv) | Every legal root move: the tables after it, its rank and table score, and its forced mate |
| [`sessions.tsv`](sessions.tsv) | 37 sessions: what to send, the last depth, why it ends, `bestmove` and ponder |
| [`reports.tsv`](reports.tsv) | Every finished depth and place of each session |
| [`derive.py`](derive.py) | The derivation, its checks, its controls and the Stockfish witness |
| [`sources.sha256`](sources.sha256) | The merged inputs the derivation reads |

## The rule

The owner's answer to Q5 on 2026-12-25, in the coordinator's thread at position
2614: "Yes, use the table score and shorter line". It applies when all of these
hold:

- The tables rank the root.
- The moves the search may play, after `searchmoves`, have more than one rank.
  MultiPV does not matter: a lower rank counts even if the search never plays it.
- The line is the first one, and its score is a losing mate no further away than
  the finished depth.

The line then reports the root move's own table score (D154) and leaves out the
checkmating move, and only that move. This holds for a mate that is forced, too.
The coordinator confirmed these readings on 2026-12-25:

- **Ranks, not scores.** Two moves can both score `cp -20000` at different ranks.
- **Only the first line changes.** A second line keeps its losing mate even at
  the first line's rank.
- **A mate beyond the depth** is already a table score with its line cut to the
  depth. It loses no further move.
- **`go mate N`** goes on to its depth limit when the only mate within N moves is
  one the report no longer shows, even a forced one. This assumes nothing else
  stops the search, as in every session here.

Everything else stays as it is. `bestmove` is the first move of the first line.
It carries a ponder move only when the line shown has a second move.

## How to ask

Each row of `sessions.tsv` is two sessions, one with `SelectiveSearch` false and
one with true, each in a fresh process. The expected values are the same: no
root has more than 4 pieces, and D202 allows no null move with 7 or fewer. Send
the options, `isready`, `position` and `go`, in that order. Set `MultiPV` to the
row's value. `tables` says which other options to send:

| `tables` | Options |
|---|---|
| `dtz` | `SyzygyPath` is `verification/fixtures/syzygy` |
| `wdl` | `SyzygyPath` is a directory with that fixture's 35 `.rtbw` files and no `.rtbz` file |
| `rule-off` | As `dtz`, and `Syzygy50MoveRule` is false |
| `limit-3` | As `dtz`, and `SyzygyProbeLimit` is 3, so the tables do not rank this 4-piece root |
| `none` | No `SyzygyPath` |

## The columns

**`moves.tsv`.** `wdl-after` and `dtz-after` are the tables' answers after the
move, for the side to move there. `root-dtz` counts from the root. `rank` is
Stockfish 19's number, and only its order matters. `mate-plies` is the forced
mate after the move when the losing side lasts as long as it can. It is negative
when the root's side is mated, and `>6` when there is none within 6 plies.

**`sessions.tsv`.** `ends-by` is `depth` for the depth limit and `mate` for the
mate limit. `ponder` is `none` when `bestmove` must not carry one.

**`reports.tsv`.** `report` says what decides the row:

| `report` | Meaning |
|---|---|
| `shortened` | The rule applies. `full-line` ends in checkmate and `line` is what fisher reports |
| `kept` | A mate, reported with its whole line |
| `cut-to-depth` | A mate beyond the depth: a table score, and `line` is the first moves of `full-line` up to the depth |
| `table` | A table score without a mate |
| `search` | The tables do not rank the root, so the score is the search's own |

- **`forced`**, for a losing mate on the first line: `yes` when no eligible move
  lasts longer, `no` when one does. Every `kept` row there is `yes`.
- **` | `** separates lines that are equally good. Any one of them is right.
- **`*`** is a value this ticket does not decide. It is not a free pass: the line
  must still pass the existing legal replay and score checks.

## What each root is for

| Root | What it shows |
|---|---|
| `parent` | The bug. a1b1 is mated in two plies and c3c2 lasts four. The report is `cp -20000 pv a1b1` at every depth, with no ponder move |
| `parent-95` | One ply earlier both moves have one rank. c3c2 comes first and `mate -2` stays |
| `parent-98` | Both ranks lie in the band near the fifty-move draw and still differ |
| `parent-mirror` | The same for White |
| `forced-in-two` | Both moves are mated in two plies. The first line is shortened and the second keeps `mate -1` |
| `defence-lasts` | A longer mate that is not forced: `c1b1 f8a3 d3d2 a3b2` loses only a3b2 and keeps f8a3 to ponder. c1d1 has the same rank and keeps its mate in second place |
| `capture-ends-it` | The same three moves at depth 3, cut to the depth, and at depth 4, shortened |
| `forced-in-four` | A longer mate that is forced, at halfmove clock 0: three pieces rank by distance |
| `forced-in-six` | Two checkmating moves are equally good, and one line is left once they are gone |
| `one-move` | A single legal move keeps `mate -2` and ends `go mate 2` |
| `drawn-first` | A draw comes first, and a losing mate in third place stays |
| `won-in-one`, `won-in-two` | Winning mates stay whole, though the ranks differ |

The other `parent` sessions restrict the root moves, rank by WDL, or do not rank
at all.

## A mate that is proved, and a line that is replayed

They answer different questions. Replaying `a1b1 e8e1` shows that the line is
legal and ends in checkmate. It says nothing about c3c2. Only the enumeration
over every eligible move does, in `mate-plies` and `forced` (D143, D202).

A shortened line can be checked without trusting `line`: play it, then find one
legal move that gives checkmate and completes a `full-line`. Do this on
`defence-lasts` and `forced-in-four` above all, where leaving out too much would
still look legal.

## Where the values come from

- **Ranks and table scores:** Stockfish 19's `root_probe` and `root_probe_wdl`
  (`src/syzygy/tbprobe.cpp` lines 1790 to 1902 at
  `edb0d9db6731067ec50ce619ff372b463bc4dd5d`), written again in `derive.py`, with
  D154's scores. Both table witnesses agree on every probe.
- **Mates and their lines:** `derive.py` enumerates every legal move, with the
  draws by rule. [`tables.py`](../halfmove-clock-reuse/tables.py), a separate
  plain minimax, finds the same mates for every root move at depths 1 to 4.
  Beyond depth 4 the enumeration stands alone.
- **The first move before a mate is seen**, up to depth 4: that plain minimax.
- **Where `go mate` stops:** [`../go-mate/`](../go-mate/README.md).

Stockfish 19 gives the same distance for each of the mates it was asked about,
one root move at a time and without tables. It is no witness for the rule: with
tables it keeps the losing mate on the first line (`src/search.cpp` lines 2297
and 2298), and the owner chose otherwise.

## Node counts

No node count is staged, because none can be derived here. The verifier has to
show separately that the search itself does not change: for every fixed-depth
session, `nodes` at each finished depth equals that of the fix's actual parent,
given the same input. A `go mate` session can now run longer than its parent.
Compare only the depths both finished.

## Controls

`derive.py PROBE --controls` derives the files under one wrong rule at a time.
All of them changed the files on 2026-12-25:

| Wrong rule | Sessions that change | Such as |
|---|---|---|
| The mate stays | 20 | `parent-depth-2`, `parent-later-depths`, `parent-mate-1` |
| The mate stays and its line is cut | 20 | `parent-depth-2`, `parent-later-depths`, `parent-mate-1` |
| The table score keeps the full line | 20 | `parent-depth-2`, `parent-later-depths`, `parent-mate-1` |
| The last two moves go | 7 | `defence-lasts-depth-6`, `defence-lasts-mate-2`, `defence-lasts-multipv` |
| Only the root move is shown | 7 | `defence-lasts-depth-6`, `defence-lasts-mate-2`, `defence-lasts-multipv` |
| One eligible rank is enough | 10 | `parent-a1b1-listed`, `parent-a1b1-mate-1`, `parent-c3c2-listed` |
| Every place is changed | 5 | `parent-multipv`, `forced-in-two-multipv`, `defence-lasts-multipv` |
| Wins are changed too | 3 | `won-in-one-mate-1`, `won-in-two-depth-4`, `won-in-two-mate-2` |
| A forced mate is kept | 6 | `forced-in-two-multipv`, `forced-in-two-mate-1`, `capture-ends-it-depth-5` |
| Ranks of the reported moves only | 16 | `parent-depth-2`, `parent-later-depths`, `parent-mate-1` |
| Ranks of every legal move | 6 | `parent-a1b1-listed`, `parent-a1b1-mate-1`, `parent-c3c2-listed` |
| Table scores compared, not ranks | 20 | `parent-depth-2`, `parent-later-depths`, `parent-mate-1` |
| A halfmove clock below 96 is left alone | 3 | `forced-in-four-depth-6`, `forced-in-four-mate-2`, `forced-in-six-multipv` |
| The hidden mate ends go mate | 6 | `parent-mate-1`, `parent-mate-2`, `parent-mirror-mate-1` |
| A line cut to the depth loses another move | 1 | `capture-ends-it-depth-5` |

## Limits

- No table score here is other than `cp -20000`, `cp 0` or `cp 20000`. No
  shortened line with a blessed loss turned up while choosing the roots.
- Every root has 3 or 4 pieces, so nothing here tells the two search modes apart.
- `parent-played` is the only session with a played move, and no position repeats.
- For an unranked root, scores and lines before the mate depth are `*`. Such a
  search may report a mate beyond the depth.

## Producing the files again

From the repository root, with python-chess 1.11.2, Stockfish 19 as `STOCKFISH`
and an output directory `OUT`:

```sh
cargo build --release --manifest-path verification/expectations/syzygy/shakmaty-probe/Cargo.toml --target-dir OUT
python3 -I verification/expectations/fisher-fbtr/derive.py OUT/release/shakmaty-probe --check
python3 -I verification/expectations/fisher-fbtr/derive.py OUT/release/shakmaty-probe --controls
python3 -I verification/expectations/fisher-fbtr/derive.py OUT/release/shakmaty-probe --stockfish STOCKFISH
```

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| At clock 96 the two root moves have different ranks, and c3c2 avoids an immediate mate | Equal ranks, or a White move that mates after c3c2 | python-chess enumeration, Stockfish 19 perft, both table witnesses | Ranks -130974 and -262144. White has 26 moves after a1b1 and 27 after c3c2, and none of the 27 mates | bd232365 |
| The reports separate Q5's exception from every other ranked report | A wrong rule leaves the files unchanged, or a line does not replay | Q5, D143, D154, D202, legal replay | 15 of 15 wrong rules change the files, and every staged line replays | bd232365 |
| The sessions tell a fixed depth from a mate search | Ending `go mate` on the mate no longer shown changes no session | Q5, `../go-mate/` | It changes 6 sessions. The mates still reported end 7 `go mate` sessions | bd232365 |
| The mate distances are right | Plain minimax or Stockfish 19 finds another | `tables.py` to depth 4, Stockfish 19 one move at a time | All agree | bd232365 |
| The inputs are independent and additive | A value taken from fisher, or a change outside this directory | D192, the diff | No fisher run. Seven new files here and nothing else | bd232365 |

Open: the two modes and the node counts are the verifier's to show.

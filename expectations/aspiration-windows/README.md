# Aspiration windows

Staged on 2026-12-14 for fisher-2a6.3 and fisher-2a6.4, before any check
or implementation of aspiration windows exists. The stager implements
neither ticket. It has run and read no implementation of the technique,
no draft, and nothing of #335 (its values, verifier, oracle or acceptance).
Fisher's own search gave no value here. The base is
`7227b198ffa057e2f643f428eb4549f217b141cd`.

The rule is the one the coordinator fixed on fisher-2a6.3 on 2026-12-14
at 06:07 UTC (Beads comment `80c773b8`). The stager chose the cases and
derived every value only after reading it. [`rule.py`](rule.py) writes
that rule as arithmetic. The scores come from plain minimax (D35) under
the rules of the search on main. Two implementations give them, written
apart, and they must agree on every root move at every staged depth:

- [`minimax.py`](minimax.py), written for this staging. It also gives the
  origin of each score: evaluation, draw by rule, second occurrence,
  stalemate, checkmate or a table's answer.
- The existing plain minimax of
  [`../searchmoves/reference.py`](../searchmoves/reference.py) (no
  tables) or [`../syzygy/search/reference.py`](../syzygy/search/reference.py)
  (with tables). Both run past the horizon under PeSTO's tables, with D121
  added as [`../past-the-horizon/second-occurrence.py`](../past-the-horizon/second-occurrence.py)
  adds it.

The software is python-chess 1.11.2 on Python 3.9.6.

| File | What it holds |
|---|---|
| [`rule.py`](rule.py) | The rule as arithmetic: when a depth starts narrow, and which attempts follow from the depth's exact score. It also holds 18 broken copies of the rule (`FAULTS`). |
| [`minimax.py`](minimax.py) | Alpha-beta between closed bounds, with the origin of every score. |
| [`derive.py`](derive.py) | Writes the three value files. `--check` exits 1 if any of them differs from what it writes. `--controls` runs the broken copies. |
| [`roots.tsv`](roots.tsv) | 24 roots, and each root move's score and origin at each depth from 1 to 5 or 6. |
| [`runs.tsv`](runs.tsv) | 33 runs. For each depth of each run: its attempts, their bounds and outcomes, its finished score, best moves and root entry. Also 8 interruptions. |
| [`worked.tsv`](worked.tsv) | The rule on numbers chosen by hand, not on positions: 23 starts and 102 attempt sequences. |

## Reproduce

From this directory, with python-chess 1.11.2:

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I derive.py --check      # the three files unchanged; about 12 minutes here
venv/bin/python -I derive.py --controls   # every broken copy caught; about 12 minutes
```

`derive.py` reads the committed tables in `../../test-data/syzygy/` and
`../../test-data/syzygy/cursed-win/`. It runs the existing references on
every staged root at every staged depth (all but `ranked`, which stages no
scores), and it stops at the first root move where they differ from
`minimax.py`. It also refuses to write if the evaluation's bound is not
12,751.

## The rule

What `rule.py` encodes, from `80c773b8`:

- **When a depth starts narrow.** At depth `d`, only when all of these
  hold:
  - `d >= 5`;
  - exactly one variation was requested, read before any clipping;
  - the root has no tablebase rank;
  - depth `d - 1` finished in the same `go` with an exact, nonempty
    result `s`;
  - `s` is known to be ordinary: an evaluation or a draw by rule (the
    glossary's third occurrence, fifty-move rule or insufficient
    material), at 0 or ±1 too.

  Otherwise the depth gets full bounds at once. That covers a gap, a first
  depth, a terminal root, a mate distance of either sign, any tablebase
  score (0 and ±1 included), and a score of ambiguous origin. A
  transposition table entry never supplies `s`.
- **The attempts**, all at depth `d`, in this order:
  1. `(s - 32, s + 32)`;
  2. `(s - 128, s + 128)`, about the same `s`;
  3. `(-2147483647, 2147483647)`.

  An attempt fails when its result is equal to a bound or beyond it, and
  the next attempt follows. After a second failure of any kind come full
  bounds.

`rule.py` is a function of `s` and the depth's exact score `v`. Fail-soft
alpha-beta returns a result at or below the low bound exactly when
`v <= low`, at or above the high bound exactly when `v >= high`, and `v`
itself otherwise. So the outcome of each attempt follows from `v`. The
value a failed attempt returns does not, and nothing here stages it.

The widths, the limit of two failures and the conditions for starting
are Fisher's. The coordinator compared the rule with Stockfish 19 at
`edb0d9db`, `src/search.cpp` lines 375 to 440. The one point taken from
Stockfish is that a result equal to a bound fails. Nothing here attributes
anything else to Stockfish.

The evaluation's largest magnitude under PeSTO is 12,751, as the rule
says. `derive.py` (`evaluation_bound`) computes it again from
`../piece-square-tables/pesto.tsv` and refuses to write if it differs.
The evaluation is a weighted mean of the opening and endgame differences,
so it is at most the larger of the two. For one side, each difference is
at most this sum: its king on its best square, less the other king on its
worst; eight pawns, each a pawn or a promoted queen on its best square;
and a queen, two rooks, two bishops and two knights on their best
squares. Any other piece of the other side subtracts at least 47. The
opening sum is 12,751, and the endgame sum is 11,369. Every endpoint of
an attempt therefore lies within ±12,879, below the tablebase band
(19,745) and the mate band (99,745). `worked.tsv` stages both extremes
(`start ... 4:12751:eval narrow` and its negative, and the attempt
sequences about `s = ±12751`).

## Natural roots and worked controls

Two kinds of case, never mixed:

- **Natural roots** (`roots.tsv`, `runs.tsv`). Real positions, with their
  exact scores from both references. The attempts are what the rule gives
  for those scores. A check searches these positions and observes the
  attempts.
- **Worked controls** (`worked.tsv`). The rule applied to chosen numbers
  where no natural root was found or needed: offsets of exactly ±32 and
  ±128 from `s`, both extremes of the evaluation, a mate or table score as
  `v`, and starts whose `d - 1` origin no natural root shows (a stalemate,
  an evaluation that ties a table draw). They test a check's own model of
  the rule, not the search. No position stands behind them, and none is
  claimed.

How the roots were found: `minimax.py` scored every position one ply from
the random positions of `../syzygy/random-3.tsv`, `random-4.tsv` and
`random-5.tsv` (and of a few of their successors), with and without the
committed tables, at depths 4 to 6. The stager then kept positions whose
score at depth 4 to 5 or 5 to 6 crossed the bounds the rule sets. Two
roots were built by hand from the cursed-win tables:
`blessed-loss` is `blessed-capture` of `../syzygy/options/positions.tsv`,
and `cursed-win` puts a queen where `cursed-capture` has a knight. Both
references then scored every staged root.

No natural root ends exactly 128 from `s`. The nearest found was 129 (at
depth 6 from `8/8/4P2k/3p4/6N1/8/8/2K5 b`, not staged). The
equalities at ±128 are in `worked.tsv` only, and the natural equalities are
at ±32 (`upper-equality`, `lower-equality`).

## roots.tsv

Lines split at tabs:

- `root`: name, FEN, tables (`none`, `syzygy` for `../../test-data/syzygy`
  or `cursed-win` for its `cursed-win/` folder), deepest depth, what it is
  for.
- `depth`: name, depth, the root's score, its best moves (every move that
  ties at the best score, in python-chess's legal order), the origin of
  the best score, then `move=score/origin` for every root move.

Scores are Fisher's: centipawns, `±(100000 - plies)` for a mate distance,
and `±(20000 - plies)` for a table win or loss (D128). Origins are the
tags of `minimax.py` joined by `+`. A score that two kinds of line reach
carries both tags. The `ranked` root has a tablebase rank, so it has no
`depth` lines. Its root moves' scores come from the tables (D137), and the
existing checks of `../syzygy/` stage them. `stalemate` is terminal at
every depth.

With tables, every value assumes the defaults of `../syzygy/options/`:
`SyzygyProbeDepth` 1, `SyzygyProbeLimit` 7 and `Syzygy50MoveRule` true.

## runs.tsv

A run is one sequence of depths on one memory of the search: a `go`
through the deepening crate, or the same calls the deepening crate
makes. Lines split at tabs:

- `run`: name, root, MultiPV, searchmoves (`-` for none), transposition
  table, depths, standing, what it shows.
  - The table is `none` (no slot), `empty` (slots and no entry) or
    `after <run>` (the table that run left; a new `go` searches it again).
  - Depths are the depths searched in order, for example `1-6` or `1-3,5`.
    `1-3,5` means depth 4 is never searched, so depth 5 has no finished
    depth 4 in its `go`.
  - The standing is `settled`, or `open: <question>` when the run rests
    on a reading of the rule that the coordinator has not confirmed (see
    "Open questions").
- `attempt`: run, depth, number, low, high, outcome, the depth's exact
  score, reason. Low and high are the root's bounds from its side to move.
  The outcome is `fail-low`, `fail-high` or `exact`. The exact score is
  the depth's score, the same on every attempt line of that depth. It is
  not a failed attempt's result. The reason is `narrow start`,
  `after fail-low`, `after fail-high`, `…, second failure`, or `full:`
  with the conditions that kept the window from starting.
- `finish`: run, depth, score, best moves, root entry. The root entry is
  `exact <score> at depth <d>`, or `none` for a restricted or ranked root.
- `terminal`: a root with no legal move. No depth is searched.
- `interrupt`: run, depth, the attempt inside which the search is
  stopped, then the depth that must stand, its score, its best moves and
  its root entry.

Depths 1 to 4 always have one full attempt with the reason
`depth below 5`. Where a run has an `empty` or `after` table, its scores
are the same plain minimax values. See "Tables" below.

### What the runs cover

| Ticket case | Runs |
|---|---|
| Fail-high once, then exact inside `±128` | `fail-high` depth 5 (174 → 265) |
| Fail-high twice, then full | `fail-high` depth 6 (265 → 886), `mate-entry` depth 5 (1099 → 1264) |
| Fail-low once | `fail-low` depth 5 (-309 → -369) |
| Fail-low twice, then full | `fail-low-twice` depth 5 (-160 → -827) |
| Result equal to the upper bound fails | `upper-equality` depth 5 (-173 → -141 = `s + 32`) |
| Result equal to the lower bound fails, three moves tied | `lower-equality` depth 5 (-1763 → -1795 = `s - 32`) |
| Inside the first bounds | `inside` depths 5 and 6, `fail-high-restricted` depth 6, `one-legal-move` depth 5, `evaluated-one`, `drawn-by-rule`, `drawn-by-rule-with-tables` |
| Into the mate band after an ordinary score | `mate-entry` depth 6 (1264 → 99993, three attempts), `mated-entry` depth 5 (-1264 → -99994) |
| Mate distance at `d - 1`: full | `mated-entry` depth 6, `mates-next`, `mated-next` |
| Into the tablebase band | `tablebase-win-entry` (1143 → 19996), `tablebase-loss-entry` (-320 → -19996), each three attempts |
| Table score at `d - 1`: full | `tablebase-win` (19997), `tablebase-draw` (0), `blessed-loss` (-1), `cursed-win` (1) |
| Small ordinary scores start a window | `evaluated-one` (evaluation 1), `drawn-by-rule` (0 by insufficient material), `drawn-by-rule-with-tables` (the same with tables loaded) |
| Depth 4 never narrows, depth 5 does | every run's depths 4 and 5 |
| Same `go`, a gap, a first depth | `fail-high-gap` (no depth 4), `fail-high-gap-6` (no depth 5), `fail-high-fresh` (depth 5 alone) |
| Several variations | `fail-high-two-variations`, `one-legal-move-two-variations` (two requested, one move: read before clipping) |
| Eligible moves under searchmoves | `fail-high-restricted` (windows about the eligible score; no root entry) |
| Ranked root | `ranked` (full at every depth, no root entry) |
| Terminal root | `stalemate` |
| Retained table | `fail-high-empty`, then `fail-high-again` on the table it left: depth 5 centres on this `go`'s depth 4 (174), not on the table's 886 at depth 6 |
| Ties | `lower-equality`, `unrelated-probes`, `tablebase-draw`, `ambiguous-draw` |
| Interruption during an attempt | the eight `interrupt` lines (below) |
| Ambiguous origin, unrelated probes | `ambiguous-draw`, `unrelated-probes` (both open) |

## worked.tsv

- `start`: depth, requested, clipped, ranked, the previous depth as
  `depth:score:origin` (`-` for none), `narrow` or `full`, the reasons,
  what it shows.
- `attempts`: `s`, `v`, the number of attempts, then each attempt as
  `(low,high):outcome`. `s` takes the values 0, 1, -1, 150, 12751 and
  -12751. `v` takes `s` plus each offset in 0, ±31, ±32, ±33, ±127,
  ±128 and ±129, then 99995, -99995, 19996 and -19996.

## What the checks of fisher-2a6.3 observe

These checks read the files above. They are written by a separate session
and do not exist yet. Each needs the root search to tell the test which
attempts it makes. The checks fail on main, which never narrows, at the
first windowed depth of each run.

1. **Attempts.** For every depth of every run: the number of root
   attempts, their bounds in order, and the remaining depth `d` for
   each. A depth staged `full` has one attempt with
   `(-2147483647, 2147483647)`. Where the run says a window starts, the
   first attempt is `(s - 32, s + 32)` with `s` read from the `finish` line
   of `d - 1`. Where it fails, the next one follows at the same depth. The
   check also reads which bound each failed attempt reached: at or below
   the low bound, or at or above the high bound.
2. **The finished depth.** Its score is the `finish` score. Its first move
   is one of the staged best moves. Under D73 it is depth `d - 1`'s move
   when that move is still among them. For example, `lower-equality`
   depth 5 keeps depth 4's move, whichever of `e5f4` and `e5e4` Fisher's
   legal order put first. The variation replays to the score.
3. **Publication.** A depth gives one `info` line, after its last attempt.
   A failed attempt publishes nothing: no score, no bound-qualified score,
   no variation, no depth. The remembered finished score and variation
   stay those of `d - 1` until the depth finishes.
4. **go mate.** A failed attempt cannot satisfy `go mate`.
   - `go mate 4` on `mate-entry` stops only after depth 6 finishes with
     its third attempt: `score mate 4`, `bestmove e6e7`. Depth 6's first
     two attempts fail high, and a fail-soft result there can itself be a
     mate score.
   - `go mate 3` on `mated-entry` stops only after depth 5 finishes with
     its third attempt: `score mate -3`, `bestmove d8c8`.
5. **Counts.** The plays, the deepest ply and the successful tablebase
   probes of a depth are the sums over all its attempts. The record of
   attempts gives each attempt's share, and the reported counts must equal
   their totals. This uses the existing node and probe accounting (D38,
   D190). Nothing here stages a number of plays, since it depends on move
   order.
6. **Storage.** The root's transposition table entry is
   `exact <score> at depth <d>` only after depth `d` finishes, for a root
   that is neither restricted nor ranked (`finish` lines). A failed
   attempt stores no exact root score. A restricted or ranked root stores
   none at any depth.
7. **Interruption.** For each `interrupt` line, stop the run inside that
   attempt. The stop goes through the interrupt callback (`go nodes N`
   through the deepening crate), with `N` read from the same run's own
   uninterrupted record: an ask that falls inside the named attempt. The
   whole unfinished depth is then discarded. The result is the depth the
   line names, with its score, best moves and root entry. Nothing of the
   unfinished depth is published or stored.

   | Run | Depth | Inside attempt | What stands |
   |---|---|---|---|
   | `fail-high` | 5 | 1 (the first narrow) | depth 4: 174, `f5f6` |
   | `fail-high` | 5 | 2 (the second, which would finish) | depth 4 |
   | `fail-high` | 6 | 2 | depth 5: 265, `f5f6` |
   | `fail-high` | 6 | 3 (full, after two failures) | depth 5 |
   | `fail-low` | 5 | 2 | depth 4: -309, `d4e5` |
   | `fail-low-twice` | 5 | 3 | depth 4: -160, `b2c3` |
   | `mate-entry` | 6 | 3 (full, which would find the mate) | depth 5: 1264, `e6e7` |
   | `tablebase-loss-entry` | 5 | 3 (full, which would reach the table loss) | depth 4: -320, `d4e5` |

   `N` decides no result: it only places the stop. If the uninterrupted
   record has no ask inside the named attempt, the check fails and says
   so.
8. **Preconditions the check asserts.** `unrelated-probes` must show at
   least one successful probe during depth 4. `minimax.py` counts 4 in its
   own order, but Fisher's order may differ. If Fisher shows none, the
   case does not test what it names, and the check fails rather than pass
   vacuously. With `ranked`, the root must be ranked.

### Tables

D191 holds. Without a transposition table, every score is the plain
minimax value, exactly. With one (`empty`, `after`), a score that differs
from the staged value fails unless the difference is proven under D191.
Then, and only then, the attempts follow `rule.py` applied to the observed
`s` and `v`, and the proof goes into the record. The first slot (`none`)
of each case is never subject to that exception.

## Open questions

The rule does not settle these, and the coordinator must answer them
before a check relies on the runs they touch.

1. **Mixed origin** (`ambiguous-draw`). At depth 4 the best score 0 is
   reached by a draw by rule and also by a table draw. The rule asks for
   full bounds on an ambiguous origin, and the staged value is `full`. A
   search that keeps one variation sees one origin. If it keeps the
   draw-by-rule line, it would start a window `(-32, 32)` and finish
   exact 0 in one attempt. The scores are the same either way, and only
   the attempts differ.
2. **An unrelated probe** (`unrelated-probes`). The tables answer probes
   in lines that do not decide the score, and the best score is an
   evaluation. It is staged as a window. The reading is that "an
   unrelated probe does not establish the origin" means such a probe
   neither makes the score a table score nor makes it ambiguous. The
   other reading gives full bounds at depth 5.
3. **Stalemate at 0.** The rule names an evaluation or a draw by rule. A
   stalemate is neither in the glossary. `worked.tsv` stages a stalemate
   origin as `full`, and no natural run depends on it.
4. **Second occurrence at 0** (D121). The glossary's draw by rule excludes
   it, so `rule.py` reads it as not ordinary, and full bounds follow. No
   staged root reaches its best score at depth 4 or 5 through a second
   occurrence, so no run depends on it.

## Controls

`derive.py --controls` breaks each part separately and shows that the
staged values tell it from the rule:

- Each fault of `rule.py` (`FAULTS`) must change something a check
  observes: the number of attempts at a depth, an attempt's bounds or
  outcome, or whether a depth starts narrow. The comparison drops the
  reasons first (`decisive`), so a fault that only changes why full bounds
  are given does not count. A fault is `caught by runs.tsv` when a natural
  run shows it, and `worked only` when only the chosen numbers of
  `worked.tsv` do.
- A fault that ignores one kind of score (`mate-ignored`,
  `tablebase-ignored`) treats that kind as ordinary. Under it a window
  really starts on the score, rather than falling through to "origin not
  known to be ordinary". For example, under `tablebase-ignored`,
  `tablebase-draw` depth 5 starts with `(-32, 32)` instead of full bounds.
- `ranked-ignored` is `worked only`. The `ranked` root's score is a table
  score that no staged value gives (its ranks are the `../syzygy/`
  checks'), so its runs stage `s` as unknown, and the start is full
  whatever the rank condition says. Only `worked.tsv`'s ranked start with
  an evaluation at `d - 1` separates that condition.
- `any-probe` reads the probes `minimax.py` counts in its own move order.
  It is a control of the rule's model, not of Fisher's probe count.
- Each fault of `minimax.py` must give a score that differs from the
  existing references at some staged root and depth. The check tries
  depths in order, shallowest first. The six faults:
  - `no-second-occurrence`: D121 is dropped;
  - `no-insufficient-material`: insufficient material is not a draw;
  - `checks-past-the-horizon`: quiet checks are tried past the horizon;
  - `evaluation-floored`: PeSTO's division floors instead of truncating;
  - `cursed-win-two`: a cursed win or blessed loss counts as ±2;
  - `win-a-ply-short`: a table win's or loss's bound is one ply off.

Output at this revision:

```text
rule fault from-depth-4 (windows start at depth 4 or later): caught by runs.tsv; first: attempt fail-high 4 1 -2147483647 2147483647 exact 174  becomes  attempt fail-high 4 1 166 230 exact 174
rule fault from-depth-6 (windows start at depth 6 or later): caught by runs.tsv; first: attempt fail-high 5 1 142 206 fail-high 265  becomes  attempt fail-high 5 1 -2147483647 2147483647 exact 265
rule fault strict-bounds (an attempt fails only beyond a bound, not on it): caught by runs.tsv; first: attempt upper-equality 5 1 -205 -141 fail-high -141  becomes  attempt upper-equality 5 1 -205 -141 exact -141
rule fault lower-equality-passes (a result equal to the lower bound does not fail): caught by runs.tsv; first: attempt lower-equality 5 1 -1795 -1731 fail-low -1795  becomes  attempt lower-equality 5 1 -1795 -1731 exact -1795
rule fault upper-equality-passes (a result equal to the upper bound does not fail): caught by runs.tsv; first: attempt upper-equality 5 1 -205 -141 fail-high -141  becomes  attempt upper-equality 5 1 -205 -141 exact -141
rule fault towards-failure (after a failure the bounds move towards the failing side only, as Stockfish's do): caught by runs.tsv; first: attempt fail-high 5 2 46 302 exact 265  becomes  attempt fail-high 5 2 142 302 exact 265
rule fault third-narrow (after two failures a third narrow attempt (s-512, s+512) comes before full bounds): caught by runs.tsv; first: attempt fail-high 6 3 -2147483647 2147483647 exact 886  becomes  attempt fail-high 6 3 -247 777 fail-high 886
rule fault one-width (after the first failure, full bounds at once): caught by runs.tsv; first: attempt fail-high 5 2 46 302 exact 265  becomes  attempt fail-high 5 2 -2147483647 2147483647 exact 265
rule fault widths-swapped (the first attempt is (s-128, s+128) and the second (s-32, s+32)): caught by runs.tsv; first: attempt fail-high 5 1 142 206 fail-high 265  becomes  attempt fail-high 5 1 46 302 exact 265
rule fault multipv-ignored (a window starts whatever the number of variations requested): caught by runs.tsv; first: attempt fail-high-two-variations 5 1 -2147483647 2147483647 exact 265  becomes  attempt fail-high-two-variations 5 1 142 206 fail-high 265
rule fault clipped-multipv (the number of variations is read after clipping to the eligible moves): caught by runs.tsv; first: attempt one-legal-move-two-variations 5 1 -2147483647 2147483647 exact -916  becomes  attempt one-legal-move-two-variations 5 1 -943 -879 exact -916
rule fault ranked-ignored (a window starts at a root with a tablebase rank): worked only; first: start 5 1 1 yes 4:50:eval full  becomes  start 5 1 1 yes 4:50:eval narrow
rule fault gap-ignored (a window starts on the last finished score of the go, even with a depth missing between): caught by runs.tsv; first: attempt fail-high-gap 5 1 -2147483647 2147483647 exact 265  becomes  attempt fail-high-gap 5 1 166 230 fail-high 265
rule fault mate-ignored (a window starts on a mate distance): caught by runs.tsv; first: attempt mated-entry 6 1 -2147483647 2147483647 exact -99994  becomes  attempt mated-entry 6 1 -100026 -99962 exact -99994
rule fault tablebase-ignored (a window starts on a tablebase score): caught by runs.tsv; first: attempt tablebase-draw 5 1 -2147483647 2147483647 exact 0  becomes  attempt tablebase-draw 5 1 -32 32 exact 0
rule fault value-only (the origin is read from the value alone: 0, 1 and -1 never start a window): caught by runs.tsv; first: attempt evaluated-one 5 1 -31 33 exact -22  becomes  attempt evaluated-one 5 1 -2147483647 2147483647 exact -22
rule fault any-probe (a window never starts once a table answered a probe in the depth before): caught by runs.tsv; first: attempt tablebase-loss-entry 5 1 -352 -288 fail-low -19996  becomes  attempt tablebase-loss-entry 5 1 -2147483647 2147483647 exact -19996
rule fault restricted-bypass (a root restricted by searchmoves never starts a window): caught by runs.tsv; first: attempt fail-high-restricted 5 1 114 178 fail-high 183  becomes  attempt fail-high-restricted 5 1 -2147483647 2147483647 exact 183
minimax fault no-second-occurrence: refused at upper-equality depth 5: h3h2 reference -160, broken -187
minimax fault no-insufficient-material: refused at ambiguous-draw depth 2: g6g7 reference 0, broken -38
minimax fault checks-past-the-horizon: refused at ambiguous-draw depth 1: g5f5 reference -95, broken -96
minimax fault evaluation-floored: refused at blessed-loss depth 1: f3f2 reference -598, broken -599
minimax fault cursed-win-two: refused at blessed-loss depth 2: f3f4 reference -1, broken -2
minimax fault win-a-ply-short: refused at tablebase-draw depth 3: d6c7 reference -19998, broken -19997

(tabs shown as spaces)
```

## Limits

- Both references and `minimax.py` follow the same decisions (D35, D119,
  D121, D128, D137, D141 to D143, D151, D162). A decision misread the same
  way in all of them would not show.
- The scores of `minimax.py` are checked against the references at every
  staged root and depth (`EXHAUSTIVE_LIMIT` is empty). The origins come
  from `minimax.py` alone. The existing references give no origin.
- The interruption budgets are counted on the search being checked. They
  place a stop and decide no result.
- The number of plays per attempt depends on move order and is not
  staged. Only the accounting across attempts is.
- The `ranked` root stages only its attempts and its lack of a root entry.
  Its ranks are the existing `../syzygy/` checks'.
- Both references and `minimax.py` apply D121, but no root move's score in
  `roots.tsv` is tagged `second-occurrence`. So no staged value rests on
  a second occurrence, and the reading in "Open questions" item 4 decides
  no run.

## Digests

SHA-256 at this revision (`shasum -a 256 <file>` from this directory):

| File | SHA-256 |
|---|---|
| `rule.py` | `7205ff5709c311b2a958a722679fe9b56fde6935dbcd2fe728ecd41f03419eb6` |
| `minimax.py` | `e15dc90496e5476b1189d8be3be71ed4b501c89f7615ace03c76deae137f206a` |
| `derive.py` | `4ab7197a3417b88912698a818643f63f3f1dff52e6e4c74fe5dfd7422cde2ba6` |
| `roots.tsv` | `8aa15887147515b453c0d9ab09b4306dd55d32ed4f92587f420968076cf6ced0` |
| `runs.tsv` | `40fcf2886b2f9664cafee27f38950afeae8760a827e1ed203cd9e763fd284501` |
| `worked.tsv` | `642f30f08a1bd5b4d2ec53e1a20eaa300e40264e6ed5f131e3d5cd21c42dee9f` |
| `../searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `../syzygy/search/reference.py` | `a05cec8f4032b6a3cf3386dd5c0a6438fea16bff2efb0db6299ec2caea7c0676` |
| `../past-the-horizon/second-occurrence.py` | `da339c8f06f64b0959df40df0527b1c8df8f823cc77b4648a58bf88a6ba0f4e6` |
| `../piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `../piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |

The tables in `../../test-data/syzygy/` and its `cursed-win/` folder are
those of each folder's `SHA256SUMS`. The README does not digest itself.

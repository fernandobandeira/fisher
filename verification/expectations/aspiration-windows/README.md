# Aspiration windows

Staged on 2026-12-14 for fisher-2a6.3 and fisher-2a6.4, before any check
or implementation of aspiration windows exists. The stager implements
neither ticket. It has run and read no implementation of the technique,
no draft, and nothing of #335 (its values, verifier, oracle or acceptance).
Fisher's own search gave no value here. The base is
`7227b198ffa057e2f643f428eb4549f217b141cd`.

The first staging is `c925dbdac99d3f3891d01bb8094a96acae2a4410`. A second
commit by the same stager extends it, still before any check was
committed. Its proposals came from an independent review of these
verification/expectations, which found no numeric error but found gaps in what the
evidence tells apart, and from the coordinator's readings of 2026-12-14 at
13:18 UTC (Beads comment `3f90c89e`). It changes no value that was staged
and adds, all within this folder:

- the D73 ranking of every finished depth, with fisher's legal order
  derived from the source of the `rules` crate ([`legal_order.py`](legal_order.py),
  "Ties and legal order");
- the origin a window reads taken from the kept move's own score, not the
  union over the tied moves, checked again without pruning
  ([`origins.py`](origins.py), "Selected origin");
- six runs, one root, four interruptions with a transposition table, and
  worked starts for a second occurrence, an unresolved kept origin and the
  selection ("Added after the expectation review");
- corrected prose on counts, publication, `go mate`, storage and
  interruption ("What the checks of fisher-2a6.3 observe").

A third commit by the same stager, still before any check was committed,
replaces one part of the second: how a kept move whose optimal variations have
sources of different kinds starts the next depth. The second commit read
such a move as unresolved and gave full bounds. The coordinator settled
the ambiguity of `3f90c89e` afterwards: the source is that of the variation the
search actually selected under the kept move. The third commit stages the
starts conditionally on that variation ("Conditional starts", [`variations.tsv`](variations.tsv)).
It replaces only that extension; the first staging's inputs and every
other value stand.

Every value of the first staging is unchanged. Its own `derive.py
--check` still reproduces it at `c925dbda`. Compared line by line with
what this revision writes, every line it staged is still there with the
same values; what differs is two standings, one worked reason, the
header of `roots.tsv`, and the added lines.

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
| [`legal_order.py`](legal_order.py) | Fisher's legal order, written again from the source of the `rules` crate, for the ties of D73. |
| [`origins.py`](origins.py) | The origin of a kept score again, by the reference's plain negamax with no pruning. |
| [`derive.py`](derive.py) | Writes the four value files. `--check` exits 1 if any of them differs from what it writes. `--controls` runs the broken copies, of the rule (`rule.FAULTS`) and of this staging's reading (`DERIVE_FAULTS`). |
| [`roots.tsv`](roots.tsv) | 25 roots, and each root move's score and origin at each depth from 1 to 5 or 6. |
| [`runs.tsv`](runs.tsv) | 39 runs. For each depth of each run: its attempts, their bounds and outcomes, its finished score, best moves and root entry, and its ranked places. Also 12 interruptions. |
| [`variations.tsv`](variations.tsv) | The depths whose start depends on the variation the search selected at `d - 1`: each complete optimal variation of the kept move, its source, and the attempts that follow from each source ("Conditional starts"). |
| [`worked.tsv`](worked.tsv) | The rule on numbers chosen by hand, not on positions: 25 starts, 8 selections, 9 selected variations and 102 attempt sequences. |

## Reproduce

From this directory, with python-chess 1.11.2:

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I derive.py --check      # the four files unchanged; about 16 minutes here
venv/bin/python -I derive.py --controls   # every broken copy caught; about 16 minutes
```

`derive.py` reads the committed tables in `../../fixtures/syzygy/` and
`../../fixtures/syzygy/cursed-win/`. It runs the existing references on
every staged root at every staged depth (all but `ranked`, which stages no
scores), and it stops at the first root move where they differ from
`minimax.py`. It also refuses to write if the evaluation's bound is not
12,751, if `legal_order.py` differs from the recorded order of the
`rules` crate ("Ties and legal order"), or if `origins.py` gives another
score or origin for a kept score a window reads ("Selected origin").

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

**The origin of `s`.** The coordinator's reading 1 of `3f90c89e`, as the
coordinator settled it after `330c285f`: `s` has the source of the
selected finished score, the score of the move depth `d - 1` keeps first
under D73, including the continuation the search actually chose under
that move. It is not the union over every move that ties at the best
score, nor over every optimal variation of the kept move. Another optimal variation
with another source does not make a known source unresolved, and pruned
replies need not be searched to find one. Full bounds follow only when
the selected source is genuinely unknown (the `unresolved` inputs of
`worked.tsv`). Where the kept move's optimal variations have sources that give
different starts, the next depth is conditional on the variation selected
("Conditional starts"). Nothing here chooses that variation. `derive.py` ranks
every finished depth under D73 ("Ties and legal order") and gives
`rule.py` the kept move's own origin, or one source per branch. Reading
2: a probe elsewhere in the tree is no reason to bypass a window. Readings
3 and 4: a stalemate and a second occurrence (D121) at 0 are neither an
evaluation nor a draw by rule, so each gives full bounds.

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
a narrow attempt therefore lies within ±12,879 (a full attempt's are
±2,147,483,647), below the tablebase band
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
  `v`, starts whose `d - 1` origin no natural run keeps (a stalemate, a
  second occurrence, a selected score whose source is not known), the
  selection of the origin among tied moves, and the source of the
  selected variation among a move's optimal variations. They test a check's own model of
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
references then scored every staged root. `selected-origin` was found
later by a scan of its own ("Selected origin").

No natural root ends exactly 128 from `s`. The nearest found was 129 (at
depth 6 from `8/8/4P2k/3p4/6N1/8/8/2K5 b`, not staged). The
equalities at ±128 are in `worked.tsv` only, and the natural equalities are
at ±32 (`upper-equality`, `lower-equality`).

## roots.tsv

Lines split at tabs:

- `root`: name, FEN, tables (`none`, `syzygy` for `../../fixtures/syzygy`
  or `cursed-win` for its `cursed-win/` folder), deepest depth, what it is
  for.
- `depth`: name, depth, the root's score, its best moves (every move that
  ties at the best score, in python-chess's legal order), the union of the
  origins of those tied moves, then `move=score/origin` for every root
  move, in python-chess's legal order.

The union column is an aggregate over the tied moves. It is not the
origin a window reads, which is the kept move's own (`rank` lines of
`runs.tsv`, place 1). Tied best moves differ in origin only at
`ambiguous-draw` depths 2 to 5 and `selected-origin` depths 3 and 4
(unrestricted; the run restricts that root to two moves). Elsewhere the
union is every tied move's own origin. Every `move=score/origin` entry is
the move's own.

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
    Each `after` run starts from its own copy of what `<run>` left, never
    from what another `after` run left.
  - Depths are the depths searched in order, for example `1-6` or `1-3,5`.
    `1-3,5` means depth 4 is never searched, so depth 5 has no finished
    depth 4 in its `go`.
  - The standing is `settled`, `settled: <reading>` where it rests on a
    reading of `3f90c89e` ("Readings of the coordinator"), or
    `conditional: <depth> follows ...` where a depth's start depends on
    the variation selected at the depth before ("Conditional starts"). No run
    is open.
- `attempt`: run, depth, number, low, high, outcome, the depth's exact
  score, reason. Low and high are the root's bounds from its side to move.
  The outcome is `fail-low`, `fail-high` or `exact`. The exact score is
  the depth's score, the same on every attempt line of that depth. It is
  not a failed attempt's result. The reason is `narrow start`,
  `after fail-low`, `after fail-high`, `…, second failure`, or `full:`
  with the conditions that kept the window from starting.
- `finish`: run, depth, score, best moves, root entry. The root entry is
  the exact write the search offers for the root when the depth
  finishes: `exact <score> at depth <d>`, or `none` for a restricted or
  ranked root, which offers none. It is not what a slot holds afterwards.
  That follows the transposition table's own policy, and an entry from an
  earlier `go` may still be there: the last root write `fail-high-empty`
  offered is 886 at depth 6, and `fail-high-again` and
  `fail-high-fresh-again` start on the table it left.
- `rank`: run, depth, place, move, score, that move's own origin, why it
  holds that place. One line per reported place, from 1 to the number of
  variations requested, clipped to the eligible moves. Place 1 is the move
  the depth keeps, whose origin the next depth reads. The why is `the
  only best`, `kept from the last finished depth (D73)`, `first of the
  tied in legal order`, `tied, legal order` or `score`.
- `terminal`: a root with no legal move. No depth is searched.
- `interrupt`: run, depth, the attempt inside which the search is
  stopped, then the depth that must stand, its score, its best moves and
  its root entry (the last exact root write offered, as on `finish`).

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
| Depth 5 first on a retained table | `fail-high-fresh-again`: full bounds, since the `go` finished no depth 4 and the table's root entry never supplies `s` |
| Ranked root with slots | `ranked-empty`: full bounds and no exact root write at any depth |
| Ties | `lower-equality`, `unrelated-probes`, `tablebase-draw`, `ambiguous-draw`, `mates-next-restricted`, `selected-origin` |
| D73: the kept move outranks the first in legal order | `lower-equality` and `unrelated-probes` depth 3 (e5f5 kept ahead of e5f4), `mates-next-restricted` depth 5 (b1c1 kept ahead of b1a1), `selected-origin` depths 3 to 5 (b2b5 kept ahead of c1b1) |
| D73: a tie across the last requested place | `mates-next-restricted-two-variations` depth 5: b1c1, then b1a1; b1b2, tied, is left out |
| Interruption during an attempt | the twelve `interrupt` lines (below), four of them with a transposition table |
| Ambiguous origin, unrelated probes | `ambiguous-draw`, `unrelated-probes` (both settled by `3f90c89e`) |
| The kept move's origin, not the union | `selected-origin` (window) |
| The source of the selected variation, not of every optimal variation | `ambiguous-draw-restricted` depth 5, conditional (`variations.tsv`): full after the table-draw variation, a window after either draw-by-rule variation |

## worked.tsv

- `start`: depth, requested, clipped, ranked, the previous depth as
  `depth:score:origin` (`-` for none), `narrow` or `full`, the reasons,
  what it shows. The origin `unresolved` is an input chosen by hand: the
  source of the selected score is not known. It never stands for a move
  that has optimal variations of more than one source.
- `select`: the move kept at depth 3 (`-` for none), every move tied at
  the best score of depth 4 as `move=origin` in fisher's legal order (all
  score 0), the move depth 4 keeps under D73, its own origin, then
  whether depth 5 starts `narrow` or `full`, the reasons and what it
  shows. The moves are labels `a`, `b`, `c`, not moves of a position.
- `variation`: the sources of the kept move's optimal variations (comma-separated
  tags, no spaces), the source of the variation the search selected (one tag,
  or `unresolved`), whether depth 5 starts `narrow` or `full` from depth
  4 at 0, the reasons and what it shows.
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
2. **The finished depth.** Its score is the `finish` score. Its reported
   places are the `rank` lines, in order: the move and score of each
   place. Under D73 the move of the last finished depth stays first while
   it is still equal best, and the other tied moves keep fisher's legal
   order ("Ties and legal order"). For example, `lower-equality` depth 3
   ties all three moves and keeps e5f5 from depth 2, although e5f4 is
   first in legal order; depth 4 ties e5f4 and e5e4 and keeps e5f4, first
   in legal order; and depth 5 keeps e5f4 among three tied moves. `mates-next-restricted` depth 5 ties
   b1a1, b1b2 and b1c1 at a mate and keeps b1c1, last of the three in
   legal order. With two variations
   (`mates-next-restricted-two-variations`), place 2 is b1a1 and the tied
   b1b2 is not reported, and place 1 equals the move of the same depth of
   `mates-next-restricted` (variation 1 agrees with MultiPV 1). Each
   reported variation replays to its place's score.
3. **Publication.** A finished depth gives one `info` line per reported
   variation (one per `rank` line), after its last attempt. A failed
   attempt publishes nothing: no score, no bound-qualified score, no
   variation, no depth. The remembered finished score and variations stay
   those of `d - 1` until the depth finishes.
4. **go mate.** A failed attempt cannot satisfy `go mate`.
   - `go mate 4` on `mate-entry` stops only after depth 6 finishes with
     its third attempt: `score mate 4`, `bestmove e6e7`. Depth 6's first
     two attempts fail high.
   - `go mate 3` on `mated-entry` stops only after depth 5 finishes with
     its third attempt: `score mate -3`, `bestmove d8c8`.

   A failed attempt that never returns a mate score would pass this
   vacuously. So the check needs a positive witness. In at least one of
   these failed attempts, the record must show the attempt's own result
   (its fail-soft value, which nothing here stages) as a mate distance
   that would satisfy the limit if it were accepted, while the search
   goes on. If no failed attempt of these two runs shows one, the check
   fails and says so rather than passing.
5. **Counts.** Over all the attempts of a depth, the plays and the
   successful tablebase probes are sums, and the selective depth is the
   maximum ply any attempt reached, never a sum (`3f90c89e`; the
   glossary's selective depth is "the deepest ply a finished depth
   reached"). The record of attempts gives each attempt's share, and the
   reported counts must equal these totals. This uses the existing node
   and probe accounting (D38, D190). Nothing here stages a number of
   plays, since it depends on move order.

   The sum of probes over attempts needs a positive witness too: a failed
   attempt with at least one successful probe, in a run with tables
   (`tablebase-win-entry` or `tablebase-loss-entry` depth 5, attempts 1
   and 2; `unrelated-probes` depth 5, attempt 1). Whether fisher probes
   inside a failed attempt depends on its move order, which nothing here
   stages. If none of these failed attempts shows a successful probe, the
   check fails and says so.
6. **Storage.** Three things are told apart: a write the search offers
   for the root, what a slot holds, and an entry an earlier `go` left.
   - The root's exact write `exact <score> at depth <d>` is offered only
     after depth `d` finishes, for a root that is neither restricted nor
     ranked (`finish` lines). A failed attempt offers no exact write for
     the root. A restricted or ranked root offers none at any depth,
     with slots too (`fail-high-restricted`, `mates-next-restricted`,
     `ranked-empty`).
   - With table `none` there is no slot. The check observes the exact
     write offered for the root at ply 0 and never requires a populated
     slot.
   - With `empty` and `after <run>`, the check tells actual write calls
     from an entry already in a slot, and the table's own policy for
     keeping or replacing an entry is preserved. An entry an earlier `go`
     left (886 at depth 6 for `fail-high-again` and
     `fail-high-fresh-again`) may still be in the root's slot; it is not
     a write of this `go`, and it never supplies `s`.
   - Writes below the root made during a failed attempt are legitimate
     work and may remain. Only an exact write for the root itself is
     ruled out.
7. **Interruption.** For each `interrupt` line, stop the run inside that
   attempt, through the interrupt callback (`go nodes N` through the
   deepening crate). The deepening crate asks before each play, root moves
   included, and refuses the ask after `N` accepted plays of the `go`.
   - From the same run's own uninterrupted record, take the number `k`
     of an ask inside the named attempt that comes after at least one
     accepted play of that attempt (where the attempt has only one ask,
     that ask), counted over the whole `go`: every depth and every
     attempt before it. Then `N = k - 1`.
   - Run it in the same configuration as the record: the same root,
     MultiPV, searchmoves, tables, and transposition table (`none`,
     `empty` or the same `after` table). A budget counted with no slot is
     never carried over to a run with slots, or back: each run counts its
     own.
   - Confirm from the interrupted run's record that the stop fell inside
     the named attempt: that attempt started and did not finish, and no
     later attempt started.
   - The whole unfinished depth is then discarded. The result is the
     depth the line names, with its score, best moves and root entry.
     Nothing of the unfinished depth is published or offered as a root
     write.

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
   | `fail-high-empty` | 5 | 2 (a retry, with slots) | depth 4: 174, `f5f6` |
   | `fail-high-empty` | 6 | 3 (full, after two failures, with slots) | depth 5: 265, `f5f6` |
   | `fail-high-again` | 5 | 2 (a retry, on the retained table) | depth 4: 174, `f5f6` |
   | `fail-high-again` | 6 | 3 (full, on the retained table) | depth 5: 265, `f5f6` |

   `N` decides no result: it only places the stop. Each of the four
   attempts named with a table finishes exact, so it considers every
   eligible root move and plays each of the five (an exact result needs
   each move searched, though a bound below the best suffices and not
   every move's exact score), and its record has an ask after an accepted
   play inside it
   whatever the table holds. A retry that fails high can end after one
   play if an entry answers below it, which is why none is named with a
   table. If the uninterrupted record has no ask inside a named attempt,
   the check fails and says so.
8. **Preconditions the check asserts.** `unrelated-probes` must show at
   least one successful probe during depth 4. `minimax.py` counts 4 in its
   own order, but Fisher's order may differ. If Fisher shows none, the
   case does not test what it names, and the check fails rather than pass
   vacuously. With `ranked` and `ranked-empty`, the root must be ranked.
   The positive witnesses of items 4 and 5 are preconditions of the same
   kind.

### Tables

D191 holds. Without a transposition table, every score is the plain
minimax value, exactly. With one (`empty`, `after`), a score that differs
from the staged value fails unless the difference is proven under D191.
Then, and only then, the attempts follow `rule.py` applied to the observed
`s` and `v`, and the proof goes into the record. The first slot (`none`)
of each case is never subject to that exception.

## Readings of the coordinator (`3f90c89e`)

The first staging left four questions open. The coordinator answered
them on 2026-12-14 at 13:18 UTC (Beads comment `3f90c89e`). They are
readings, not owner decisions. Applied here, they change no staged start:

1. **Mixed origin** (`ambiguous-draw`). `s` has the origin of the kept
   move's own score. g5f5 is the only best move at depth 1 and still ties
   at depths 2 to 4, so D73 keeps it, and its score at depth 4 is a table
   draw (`0/tb-exact`). Depth 5 is full on that move alone, as first
   staged. The run is now `settled`. The first staging read the union of
   the tied moves' origins. That gave the same start here, and the two
   readings agree on every run of the first staging.
2. **A probe elsewhere** (`unrelated-probes`). No reason to bypass a
   window. Depth 5 starts `(-1795, -1731)`, equals the lower bound and
   fails low, and `(-1891, -1635)` finishes, as first staged. The run is
   now `settled`. Its precondition (item 8) stands.
3. **Stalemate at 0** and 4. **a second occurrence at 0 (D121).** Neither
   is an evaluation or a draw by rule, so each gives full bounds.
   `worked.tsv` stages both starts (`4:0:stalemate` and
   `4:0:second-occurrence`). No natural run keeps a move whose score has
   either origin at depth 4 or 5.

## Ties and legal order

D73: among equal-best root moves, the root move of the last finished
depth stays first while it is still equal best, and the other tied moves
keep legal order. Below the best, a higher score comes first and equal
scores keep legal order. `derive.py` (`ranking`) applies this to every
finished depth of every run, with the move of place 1 of the depth before
in the same run. A gap does not reset it: the last finished depth is
kept.

The legal order is fisher's, not python-chess's. [`legal_order.py`](legal_order.py)
writes it again from the source of the `rules` crate at the base
(`Position::legal_moves` in `crates/rules/src/legal_moves.rs`, and
`Square::all` in `crates/rules/src/lib.rs`): origin squares a1 to h8, rank
by rank, then each piece's moves in the order of its offsets or rays. The
crate has not changed since `9e7dad8a`. No fisher program was run for it.
Two checks support it, and `derive.py` stops if either fails
(`check_legal_order`):

- For every position it orders, its set of moves is python-chess's set of
  legal moves (`legal_order.order` refuses otherwise).
- It gives exactly the order recorded from the `rules` crate itself, on
  383 positions and 9,944 moves: the 380 positions of
  [`../legal-move-order/moves.tsv`](../legal-move-order/moves.tsv), which
  `crates/rules/tests/legal_move_order.rs` holds the crate to on main
  (D179), and the three lists of
  [`../principal-variation-search/derive.py`](../principal-variation-search/derive.py)
  (`LEGAL_ORDER`). Those cover every kind of piece, castling, promotion
  and en passant.

The orders the staged ties need:

| Root | Tied moves | Fisher's legal order | python-chess's |
|---|---|---|---|
| `mates-next` | b1a1, b1b2, b1c1 | b1a1, b1b2, b1c1 (a rook's rays: towards the a-file, then up, then towards the h-file) | b1b2, b1c1, b1a1 |
| `lower-equality` | e5f4, e5e4, e5f5 | e5f4, e5e4, e5f5 (king steps: diagonals, then orthogonals) | e5f5, e5f4, e5e4 |
| `selected-origin` | c1b1, b2b5 | c1b1 (from c1), then b2b5 (from b2) | b2b5, c1b1 |
| `ambiguous-draw` | g5f5, g5f4, g6g7 | g5f4, g5f5, g6g7 | g5f5, g5f4, g6g7 |

`mates-next-restricted` is the case D73 asks for. Under searchmoves
b1a1, b1b2 and b1c1, b1c1 alone is best at depths 1 to 4 (574, 569, 583,
588), and at depth 5 all three mate in three (99995). D73 keeps b1c1
first, although it is last of the three in legal order. With two
variations, place 2 is b1a1, first of the other two in legal order, and
b1b2, tied at the same mate, is left out: the tie runs across the last
requested place. Place 2 is b1b2 at depths 1 to 4, by its score. With one
variation, depth 5 also starts a window on b1c1's evaluation of 588 and
fails high twice into the mate.

Three broken readings show the ranking is observed (`DERIVE_FAULTS`,
"Controls"):

- `no-retention` (legal order alone) ranks e5f4 first at depth 3 of
  `lower-equality`, where D73 keeps e5f5 from depth 2, and b1a1 first at
  depth 5 of `mates-next-restricted`. It also makes depth 5 of
  `selected-origin` conditional, with full bounds after the table-draw
  variation (below);
- `python-chess-order` ranks b1b2 second at depth 5 of
  `mates-next-restricted-two-variations`.

## Selected origin

`ambiguous-draw-restricted` tries the case the review named: searchmoves
g6g7 and g5f4. D73 keeps g6g7 from depth 1 on (-107, then a draw by rule
at depths 2 and 3), and at depth 4 g6g7 and g5f4 tie at 0. g6g7's own
score at depth 4 has three optimal variations, all through g6g7 f1c4. They part
at White's third ply, not at a reply of Black's: g5f5 ends in a table
draw, and g7g8q or g7g8r, each answered by c4g8 and then g5f5, ends in a
draw by rule. Depth 5 therefore follows the variation the search selected
("Conditional starts"): full bounds after the table draw, `(-32, 32)`
after either draw by rule. The union over the tied moves gives full bounds
whichever variation is selected. At depth 4 of `ambiguous-draw` no tied move has a single ordinary
origin (g5f5 `tb-exact`, g5f4 and g6g7 `rule+tb-exact`), so no
restriction of that root can.

`selected-origin` does. It is one ply (a4a3) from `random-5:848` of
[`../syzygy/random-5.tsv`](../syzygy/random-5.tsv). It was found with
`minimax.py` and the tables of `../../fixtures/syzygy/` by scanning the
35,461 positions of `random-3.tsv` to `random-5.tsv` and one ply from
them. The scan skipped roots the tables rank, kept those whose best score
at depth 1 or 2 was 0 or ±1 or tied moves of different origins, and
looked at depth 4 for a move with a single ordinary origin tied with a
move of another origin, kept under D73 either unrestricted or under
searchmoves naming the two. It found this one position, and only under a
restriction. The scan is not committed. Under searchmoves b2b5 and c1b1:

| Depth | b2b5 | c1b1 | Kept |
|---|---|---|---|
| 1 | 6, evaluation | -10, evaluation | b2b5 |
| 2 | -32, evaluation | -49, evaluation | b2b5 |
| 3 | 0, draw by rule | 0, draw by rule and table draw | b2b5 (D73; c1b1 is first in legal order) |
| 4 | 0, draw by rule | 0, draw by rule and table draw | b2b5 (D73) |
| 5 | 0, draw by rule | 0, draw by rule and table draw | b2b5 (D73) |

At depth 4 the kept score is a draw by rule, so depth 5 starts
`(-32, 32)` and finishes exact 0 in one attempt. The union over the tied
moves would include the table draw and give full bounds (`union-origin`
in "Controls"). Without D73 retention, c1b1 would be kept from depth 3,
and its optimal variations at depth 4 end in a draw by rule and a table draw,
so depth 5 would be conditional, full after the table-draw variation
(`no-retention`). The root is not
ranked: `../../fixtures/syzygy/` has no table for its five pieces
(KRvKNP), and `derive.py` asks the reference's `probes_inside`, as for
every root.

`worked.tsv`'s `select` lines show the same distinction on labels:
eight selections, of which five start a window that the union would
refuse.

**The origin a window reads, checked twice.** `minimax.py` gives every
origin, with alpha-beta between closed bounds. For each kept score a
depth of 5 or more reads (the place 1 of each depth `d - 1`),
[`origins.py`](origins.py) gives the score and origin again with the
reference's plain negamax and no pruning (on the rules of
`../syzygy/search/reference.py`, with D121 added). `derive.py` stops if
the score or the set of origins differs. Both carry the origins of every
variation that reaches the score, so a move whose own score has two origins is
reported as such by both. Neither chooses a variation; where the sources give
different starts, `variations.tsv` stages one branch per source.

## Conditional starts

Staged in a third commit, still before any check was committed. It
replaces one part of the second commit (`330c285f`), not the first
staging's inputs. The second commit read a kept move whose optimal variations
have sources of different kinds as unresolved and gave full bounds. The
coordinator settled the ambiguity in `3f90c89e` on 2026-12-14, after
`330c285f`, as an interpretation of the rule of `80c773b8`, not a change
to it:

- The source of `s` is the source of the actual selected finished score,
  including the continuation the search actually chose under the selected
  move.
- Another optimal continuation with a different source does not make a
  known source unresolved. Pruned replies need not be searched to collect
  a union.
- Full bounds remain required when the source is genuinely unknown, as in
  the `unresolved` starts of `worked.tsv`. A search may not declare its
  source unresolved when its actual source can be verified.

So where the kept move's optimal variations at `d - 1` have sources that give
different starts at `d`, the start depends on the variation the search
selected, and the staged value is conditional. Nothing here chooses or
pins the variation; a check reads which variation the search selected and holds it
to that variation's branch.

**How the variations are found.** [`origins.py`](origins.py)
(`root_move_variations`) enumerates every optimal variation of the kept move with
the reference's plain negamax and no pruning, on the rules of
`../syzygy/search/reference.py` with D121 added. Its score must equal
`minimax.py`'s. A variation ends where the search stops: an evaluation (stand
pat past the horizon), a draw by rule, a second occurrence, a stalemate, a
mate, or a table probe. An exact probe ends a variation, so a variation through a
position the tables answer exactly stops there and never continues past
it. A table bound equal to the score ends a variation as `tb-bound`.
`derive.py` (`check_variation`) then verifies each variation on its own: every move
is legal; past the horizon each move is a capture or a queen promotion,
or the side to move is in check; no earlier position on it ends the
search (a draw, or an exact probe with depth remaining); its last position
gives the stated source; and the value there, signed for the side to
move, equals the kept score. A shorter variation that ends legitimately is
enumerated and staged as its own variation.

**variations.tsv.** Lines split at tabs. Moves inside a field are UCI,
separated by single spaces.

- `variation`: run, depth `d - 1`, the kept move, the variation's number, the moves
  from the root through the last move of the variation, the variation's source (one
  tag), and whether depth `d` starts `narrow` or `full` after it.
- `branch`: run, depth `d`, a source, the attempt's number, low, high,
  outcome, the depth's exact score, and the reasons. Each source has its
  own sequence of attempts.

The variation the search reports for depth `d - 1` must equal one staged
`variation` exactly: the same moves, in order, through the last move. A prefix
is not enough, even when every variation that extends it has the same start,
and a reported variation longer than the staged one is not a match. Depth `d` must then
follow the `branch` lines of that variation's source. A variation that matches
no staged variation contradicts these verification/expectations.

**The staged case.** `ambiguous-draw-restricted`, depth 4, kept move g6g7,
score 0:

| Variation | Moves | Source | Depth 5 |
|---|---|---|---|
| 1 | g6g7 f1c4 g5f5 | table draw (`tb-exact`) | full, exact 0 |
| 2 | g6g7 f1c4 g7g8q c4g8 g5f5 | draw by rule (insufficient material) | `(-32, 32)`, exact 0 |
| 3 | g6g7 f1c4 g7g8r c4g8 g5f5 | draw by rule (insufficient material) | `(-32, 32)`, exact 0 |

The coordinator's settlement named two variations; the enumeration found the
third (g7g8r), staged here as its own variation. `runs.tsv` shows the full
branch for depth 5, with a reason that names `variations.tsv`; `variations.tsv`
holds both. No other staged run has a kept move with optimal variations of
sources that start differently and a depth after it: the only other kept
score of two sources at depth 4 or more is `drawn-by-rule-with-tables`
depth 5 (`rule+tb-exact`), its last depth. The controls
`mixed-always-full` and `mixed-always-narrow` therefore change only this
run, `variations.tsv` and `worked.tsv`.

**worked.tsv.** Three lines of `worked.tsv` at `330c285f` (its lines 25,
28 and 36) gave full bounds to a kept move reached by two kinds of
variation: the starts `4:0:eval+tb-exact` (first staged at `c925dbda`)
and `4:0:rule+tb-exact`, and the selection whose kept `b` was
`rule+tb-exact`. Under the settlement two sources do not make a known
source unknown, so these inputs no longer say what they meant. They keep
their full bounds, with the input now `unresolved`: a selected score
whose source is not known, chosen by hand and not inferred from the
existence of other optimal variations. The nine `variation` lines stage
the rest on labels: a selected evaluation or draw by rule starts a window
whatever sources the other variations have, and a selected table draw or
second occurrence, or an unknown selection, gives full bounds. Of them,
`mixed-always-full` changes the four whose selected source is ordinary
while another is not, and `mixed-always-narrow` the four whose selected
source is a table draw, a second occurrence or unknown.

## Added after the expectation review

Staged on 2026-12-14 in a second commit, before any check of
fisher-2a6.3 was committed, by the stager of the first. The proposals
came from an independent review of the first staging and from the
coordinator's readings in `3f90c89e`. Every value comes from the
derivations above: `minimax.py` and the existing references for scores,
`minimax.py` and `origins.py` for origins, `legal_order.py` for ties,
`rule.py` for attempts. None came from fisher's search, a draft or a
candidate, and no value of the first staging was adjusted.

| Added | What it shows |
|---|---|
| root `selected-origin`, run `selected-origin` | the kept move's own origin, not the union, decides the start ("Selected origin") |
| run `ambiguous-draw-restricted` | a kept move whose own score has two origins (replaced by the third commit: the start follows the selected variation, "Conditional starts") |
| runs `mates-next-restricted`, `mates-next-restricted-two-variations` | D73 retention over legal order, a tie across the last requested place, MultiPV 1 against 2, no root entry under searchmoves, and a restricted root entering the mate band through two failures |
| run `ranked-empty` | a ranked root offers no exact root write with slots either |
| run `fail-high-fresh-again` | depth 5 first in a new `go` on a retained table whose root entry (886 at depth 6) cannot centre it |
| four `interrupt` lines on `fail-high-empty` and `fail-high-again` | an interruption inside a retry with a transposition table, at attempts that must play every root move |
| `rank` lines in every run | the reported places of each finished depth under D73 |
| worked starts `4:0:second-occurrence`, `4:0:rule+tb-exact` | D121 and an unresolved kept origin give full bounds (the third commit names the second input `4:0:unresolved`) |
| worked `select` lines | the selection of the origin on labels |
| `DERIVE_FAULTS` | three broken readings, each caught |

Changed without changing a value: the standings of `ambiguous-draw` and
`unrelated-probes` (now `settled`), the header of `roots.tsv` (its origin
column is named a union), and one reason in `rule.py`.

The third commit changes no decisive value either. It adds `variations.tsv`,
nine worked `variation` lines and the faults `mixed-always-full` and
`mixed-always-narrow`. It renames the inputs of worked starts 25 and 28
and of the sixth `select` line to `unresolved`, with the same full
bounds. It gives `ambiguous-draw-restricted` the standing `conditional`
and a depth 5 reason that names `variations.tsv`; its staged attempts are the
full branch's, as before. `rule.py` gives full bounds for `unresolved`
only, not for every set of two tags.

## Controls

`derive.py --controls` breaks each part separately and shows that the
staged values tell it from the rule:

- Each fault of `rule.py` (`FAULTS`) must change something a check
  observes: the number of attempts at a depth, an attempt's bounds or
  outcome, or whether a depth starts narrow. The comparison drops the
  reasons first (`decisive`), so a fault that only changes why full bounds
  are given does not count. A fault is `caught by runs.tsv` when a natural
  run shows it, `caught by variations.tsv` when no natural run
  does but the conditional variations or branches do (when the broken copy
  writes fewer lines, the report gives the line counts instead of the first
  difference), and `worked only` when only the chosen numbers of
  `worked.tsv` do.
- A fault that ignores one kind of score (`mate-ignored`,
  `tablebase-ignored`) treats that kind as ordinary. Under it a window
  really starts on the score, rather than falling through to "origin not
  known to be ordinary". For example, under `tablebase-ignored`,
  `tablebase-draw` depth 5 starts with `(-32, 32)` instead of full bounds.
- `ranked-ignored` is `worked only`. The `ranked` root's score at a depth
  is a table score or a mate distance, which no staged value gives (its
  ranks are the `../syzygy/` checks'), so its runs stage `s` as unknown, and the start is full
  whatever the rank condition says. Only `worked.tsv`'s ranked start with
  an evaluation at `d - 1` separates that condition.
- `any-probe` reads the probes `minimax.py` counts in its own move order.
  It is a control of the rule's model, not of Fisher's probe count.
- Each fault of this staging's reading (`DERIVE_FAULTS` in `derive.py`)
  must change the same observed lines, or a reported place (the run,
  depth, place, move and score of a `rank` line; its origin and why are
  dropped first), or a `select` or `variation` line's kept move or start, or
  a `variations.tsv` line (reasons dropped):
  - `union-origin`: the origin a window reads is the union over every
    tied best move (the first staging's reading);
  - `no-retention`: ties in legal order alone, without D73's kept move;
  - `python-chess-order`: ties in python-chess's legal order, not
    fisher's;
  - `mixed-always-full`: a kept move whose optimal variations have sources of
    different kinds gives full bounds whatever variation was selected (the
    reading of `330c285f`);
  - `mixed-always-narrow`: such a move starts a window whatever variation was
    selected.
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
reading fault union-origin (the origin a window reads is the union over every tied best move, not the kept move's own): caught by runs.tsv; first: attempt selected-origin 5 1 -32 32 exact 0  becomes  attempt selected-origin 5 1 -2147483647 2147483647 exact 0
reading fault no-retention (ties are ranked in legal order alone: the move of the last finished depth is not kept first (D73)): caught by runs.tsv; first: rank lower-equality 3 1 e5f5 -1763  becomes  rank lower-equality 3 1 e5f4 -1763
reading fault python-chess-order (ties follow python-chess's legal order instead of fisher's): caught by runs.tsv; first: rank mates-next-restricted-two-variations 5 2 b1a1 99995  becomes  rank mates-next-restricted-two-variations 5 2 b1b2 99995
reading fault mixed-always-full (a kept move whose optimal variations have different sources gives full bounds whatever variation was selected (the reading of 330c285f)): caught by variations.tsv; first: 10 lines become 5
reading fault mixed-always-narrow (a kept move whose optimal variations have different sources starts a window whatever variation was selected): caught by runs.tsv; first: attempt ambiguous-draw-restricted 5 1 -2147483647 2147483647 exact 0  becomes  attempt ambiguous-draw-restricted 5 1 -32 32 exact 0
minimax fault no-second-occurrence: refused at upper-equality depth 5: h3h2 reference -160, broken -187
minimax fault no-insufficient-material: refused at selected-origin depth 1: c1c2 reference 0, broken -318
minimax fault checks-past-the-horizon: refused at ambiguous-draw depth 1: g5f5 reference -95, broken -96
minimax fault evaluation-floored: refused at blessed-loss depth 1: f3f2 reference -598, broken -599
minimax fault cursed-win-two: refused at blessed-loss depth 2: f3f4 reference -1, broken -2
minimax fault win-a-ply-short: refused at selected-origin depth 3: b2b7 reference -19998, broken -19997

(tabs shown as spaces)
```

## Limits

- Both references and `minimax.py` follow the same decisions (D35, D119,
  D121, D128, D137, D141 to D143, D151, D162). A decision misread the same
  way in all of them would not show.
- The scores of `minimax.py` are checked against the references at every
  staged root and depth (`EXHAUSTIVE_LIMIT` is empty). The existing
  references give no origin. The origin of every kept score a window
  reads is given twice, by `minimax.py` and by `origins.py` on the
  reference's rules; the origins of other moves (in `roots.tsv` and on
  `rank` lines below place 1) come from `minimax.py` alone. Both read the
  same decisions for what each origin is.
- The conditional start rests on the enumeration of every optimal variation
  being complete. `origins.py` searches without pruning and `check_variation`
  verifies each variation it returns, but no second implementation
  enumerates the variations. A missing variation would show as a reported variation
  that matches no staged variation.
- An origin is the set of kinds of line that reach a score, not the set
  of rules that decide it. A rule can change a score through lines the
  best play avoids.
- Fisher's legal order is written from the `rules` crate's source, not
  printed by fisher for this staging. The records it agrees with were
  printed from that crate by earlier stagers. If the crate's order
  changed, `crates/rules/tests/legal_move_order.rs` would fail on main
  before any staged tie here became wrong.
- No unrestricted natural root was found where the kept move's origin
  and the union differ. The only natural witness, `selected-origin`, uses
  searchmoves.
- Whether a failed attempt returns a mate score, or probes a table, depends
  on fisher's move order. Items 4 and 5 make the check find a positive
  witness instead of staging one.
- The interruption budgets are counted on the search being checked. They
  place a stop and decide no result.
- The number of plays per attempt depends on move order and is not
  staged. Only the accounting across attempts is.
- The `ranked` root stages only its attempts and its lack of a root entry.
  Its ranks are the existing `../syzygy/` checks'.
- Both references and `minimax.py` apply D121. One root move's score in
  `roots.tsv` carries the tag `second-occurrence` among others (b2a2 at
  `selected-origin` depth 5, which no run reports), but staged scores
  rest on D121 beyond its tags: a tag names the line that reaches a score, and D121 can change
  a score through a line the best play avoids. `upper-equality` depth 5
  shows it: h3h2 is -160 with D121 and -187 without, while its tag is
  `eval` (`no-second-occurrence` in "Controls"). A scan of every staged
  root and depth with D121 dropped (not committed) found no other root
  move whose score changes, and no best score, kept move or start that
  changes. No kept move's
  score at depth 4 or 5 is tagged `second-occurrence`, so reading 4 of
  `3f90c89e` decides no natural run; `worked.tsv` stages its start.

## Digests

These are the original SHA-256 digests at `fce56f93`. Verify a row from
the repository root with `git show fce56f93:<path> | shasum -a 256`.

| Original repository-root path | SHA-256 |
|---|---|
| `expectations/aspiration-windows/rule.py` | `c4a18f21911f29efcd8c29d951ad4fb1d0dce6f0e1933e279ebf6689dc7a63a5` |
| `expectations/aspiration-windows/minimax.py` | `e15dc90496e5476b1189d8be3be71ed4b501c89f7615ace03c76deae137f206a` |
| `expectations/aspiration-windows/legal_order.py` | `6df39c0fabc5ac83e33719e9aab58dbb550a5c6a70f059c218bd90daf37732bb` |
| `expectations/aspiration-windows/origins.py` | `63bf21133249a276d0b47bb1eb31ac1fd9f3ebb96800a8b6e61a2db08b2cebb6` |
| `expectations/aspiration-windows/derive.py` | `babcaf2f30cd2bfeccf55beef4414c44b964e16e1c5f58f36a4fc0be8d10735f` |
| `expectations/aspiration-windows/roots.tsv` | `9524bd1567dcd70f4370fea627d7d1e3dcfa10238c6f3075c64a2ad6b18ed094` |
| `expectations/aspiration-windows/runs.tsv` | `e84197b1aafd688406c6f889dfc24aeb975e09a3d10e4a988df0676556e90ac2` |
| `expectations/aspiration-windows/variations.tsv` | `6767a3716b3dfd8b00b00e0db84b38390f501df6e033c41449fb343fb0ce9620` |
| `expectations/aspiration-windows/worked.tsv` | `76a5c417f560b83dc73e0d9cdc7ac8eacf1b9c2fbe2242ae4a034430697c47a4` |
| `expectations/searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `expectations/syzygy/search/reference.py` | `a05cec8f4032b6a3cf3386dd5c0a6438fea16bff2efb0db6299ec2caea7c0676` |
| `expectations/past-the-horizon/second-occurrence.py` | `da339c8f06f64b0959df40df0527b1c8df8f823cc77b4648a58bf88a6ba0f4e6` |
| `expectations/piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `expectations/piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |
| `expectations/legal-move-order/moves.tsv` | `2346d21969e8a9a21303744f64dd29f337e5e64dd39408144beb2c6ba9169373` |
| `expectations/principal-variation-search/derive.py` | `008ce68431e01f80308d16b07f163224190a3c1a4538877f4f646bde074d68f2` |

### Digests after relocation

The files below changed when paths were updated. Other rows retain their
original digests at the relocated paths.

| Repository-root path | SHA-256 after relocation |
|---|---|
| `verification/expectations/aspiration-windows/derive.py` | `0fe20f2cddcf88a3e889b2af97b0f220c1e04607f7d65ebe88adfefde08c1661` |
| `verification/expectations/searchmoves/reference.py` | `938850980faaf1ce9d75d8710fe00afaa5d53d6aeedb838a8c9cc936e00376b8` |
| `verification/expectations/syzygy/search/reference.py` | `fe330ad7471a21d9b613fadf031cf51fd0293c2bcc691bef8374d21e6d558570` |
| `verification/expectations/past-the-horizon/second-occurrence.py` | `fc588da2c8b95c26bae9d2d93d56b2edeec7714e57f6b0fa658c8ac113069d69` |
| `verification/expectations/piece-square-tables/pesto.py` | `d2e5d475df26bf245acef4f36d750c8ee472a81ec12f757bed049e54a683a50a` |
| `verification/expectations/legal-move-order/moves.tsv` | `ec1fe1e683f6664861df231129c627e7a7d48b7f2d29557860071a1e4a92165c` |

| File | SHA-256 |
|---|---|

The tables in `../../fixtures/syzygy/` and its `cursed-win/` folder are
those of each folder's `SHA256SUMS`. The README does not digest itself.

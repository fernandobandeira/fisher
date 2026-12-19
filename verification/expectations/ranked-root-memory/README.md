# A remembered score across the ranked-root boundary

**Dormant.** Staged on 2026-12-19 by fisher-18i8.1 for fisher-18i8, against
main `2f507150316536277c01e3fe6514d5bb8dd2738b`, by an author who implements
nothing in fisher-18i8 (fisher-r6y D192). Nothing here is registered or read
by a test, and this commit changes no other file. The expected values come from
python-chess 1.11.2 and shakmaty-syzygy probes of the fixture tables, and
from two plain minimax implementations. One is the staged
[`../syzygy/search/reference.py`](../syzygy/search/reference.py) with D198.
The other is written for this ticket. Both use the staged PeSTO evaluation and
D196 exchange values. None of them comes from fisher's output. fisher's runs
are in [`discovery.txt`](discovery.txt), kept apart.

This is separate from fisher-3awv and its expected values (fisher-3awv.1).
fisher-3awv reuses a score across different halfmove clocks. Here, every
position involved has one full FEN, halfmove clock included.

## The cases

A root is **ranked** when the tables hold it: at most 4 pieces with the fixture
set and no castling right. Its root moves get a tablebase rank. Under D137,
the search below it probes nothing, so its interior scores are **ordinary**.
UCI reports each ranked root move's table score (D154). Below a root
**outside** the tables, every position with at most 4 pieces, a halfmove
clock of 0 and no castling right is probed (D128). A probed draw is a score
(**table-exact**). A probed win or loss is a **bound**, and it decides the
root move's score when the search below it does not pass it (**table-bound**).

| Case | First search (same session) | Second search | Expected at the second search's depth 2 |
|---|---|---|---|
| forward | `8/8/4K3/k7/1p6/8/2P5/8 b - - 0 1`, ranked, `go depth 2 searchmoves b4b3` | `8/8/4K3/k7/2p5/1P6/2P5/8 b - - 0 1`, outside, `go depth 2 searchmoves a5b4 c4b3` | c4b3 cp 0 (table-exact), pv `c4b3`; a5b4 cp -98 |
| forward-all | the same | the same root, `go depth 2` | c4b3 cp 0, unique best; c4c3 cp -87 next |
| C2 (forward, found by Fable) | `8/8/1K6/2n5/5k2/8/5P2/8 w - - 0 1`, ranked, `go depth 2 searchmoves f2f3` | `8/8/1K6/2n5/5k2/5p2/4P3/8 w - - 0 1`, outside, `go depth 2` | e2f3 cp 0 (table-exact), unique best; e2e3 cp -143 next |
| reverse | `8/4p3/3k4/5p2/8/8/8/1QK5 w - - 0 1`, outside, `go depth 3 searchmoves b1f5` | `8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1`, ranked, `go depth 2` | e7e6, unique best below the root (cp -880 ordinary), reported cp -20000 (D154); d6c7 next at cp -886 |

**Forward.** b4b3 from the first root and c4b3 from the second reach the same
position, `8/8/4K3/k7/8/1p6/2P5/8 w - - 0 2`, at the same halfmove clock of 0.
It is a draw in the tables (WDL 0, DTZ 0, both witnesses). In the first
search it lies below a ranked root, so it is not probed. With a remaining
depth of 1, its ordinary score for White is 139: c2b3 wins the pawn. In the
second search it lies below a root outside the tables, so it is probed at
ply 1 and scores 0 exactly. c4b3 is then the best root move.

**C2** is the same direction with an unrestricted second search. Fable
(Claude Fable 5.2) found it independently and the coordinator passed it on.
f2f3 and e2f3 both reach `8/8/1K6/2n5/5k2/5P2/8/8 b - - 0 1` at clock 0,
a table draw. Its ordinary score for Black at remaining depth 1 is 219.

**Reverse.** b1f5 from the first root reaches the second root itself
(`8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1`, clock 0). In the first search that
position lies at ply 1 below a root outside the tables. It is probed as a loss
for Black, an upper bound that decides b1f5's score: cp 19999, pv `b1f5`
(table-bound). The search continues below it, where the pawn moves e7e6 and
e7e5 reach probed positions. In the second search that position is the
ranked root. All four root moves share the best rank, a loss within the
fifty-move rule, and D154 reports each as cp -20000. Nothing below the root is
probed, so the move played is the one with the best ordinary score: e7e6.

`root-scores.tsv` has every root move at every depth of every search, with
and without the tables. `ranks.tsv` has the ranks of the three ranked roots.
`tables.tsv` has every position probed. `sessions.tsv` gives each form's
commands and expectation. `derivation.txt` gives the cross-checks and the
two hypotheses below in numbers.

## Facts and hypotheses

**Facts** (derived here, or reproduced in `discovery.txt` at 2f507150):

- The two routes of each forward case (forward and C2) reach one full FEN
  with clock 0. The reverse route
  reaches the second root's full FEN.
- The expected values above hold for plain minimax under D119, D128, D137,
  D141, D142, D151, D154 and D198. The two minimax implementations agree on
  each of the 104 root-move rows, and the two table witnesses agree on each
  of the 18 positions asked of the tables.
- The staged forms leave ties, remembered moves and repetition alone. No
  pinned place is a tie (`{tie}` marks one the rows cannot order). No position
  repeats in any tree (`derive.py` stops if one does), so the proved
  repetition exception of D117, D191 and D195 is not involved.
- D198 changes none of these values. With the exchange filter removed from
  both implementations, every generated file is byte for byte the same.
- At 2f507150, five forms differ from these values. Forward retained,
  MultiPV 1: a5b4 cp -98, tbhits 0 at depth 2. Forward-all retained: c4c3
  cp -87. C2 retained, MultiPV 1: e2e3 cp -143. Reverse retained, MultiPV 1
  and MultiPV 2: d6c7 first. In each case, `ucinewgame` before the second
  position or a fresh process gives the expected value.
- At 2f507150, forward and C2 retained MultiPV 2 give the expected best move
  first (c4b3 and e2f3 cp 0). In one retained session, the first variation
  therefore depends on MultiPV, against D48. The forward controls without tables, with the first search on
  a5b6 or at depth 1, and every cleared and fresh form give the expected
  values.

**Hypotheses** (consistent with the facts, not proved by them):

- **H1, forward.** The first search leaves the shared position's ordinary
  score (139 for White, remaining depth 1) in the transposition table. The
  second search uses it instead of probing. With that substitution c4b3
  scores cp -139, and the best moves become exactly the observed a5b4
  cp -98 and c4c3 cp -87 (`derivation.txt`). The tbhits 0 at depth 2 fits a
  probe that never ran. For C2 the same substitution (cp -219 for e2f3) gives
  the observed e2e3 cp -143.
- **H2, reverse.** The first search leaves scores below the second root
  that its probes decided. With probing on below that root, e7e6 and e7e5
  would score cp -19999 and d6c7 cp -886. d6c7 would then be first, as
  observed (`derivation.txt`).
- **Not the clock.** The coordinator reproduced the forward case on a
  scratch build that matches the halfmove clock exactly. This directory does
  not re-run that build.
- Which way a fix should stop the reuse is not decided here.

## Controls, and what a partial fix would miss

The controls must pass before and after any fix. The two directions
distinguish fixes that act on only one side. These consequences are
**hypotheses** that follow from H1 and H2. Neither has been tried.

| Form | Expected | Why it is here |
|---|---|---|
| `control-no-tables-retained`, `-cleared` | a5b4 cp -98 both | No probe anywhere, so reuse at one FEN is sound. A fix must not change it. |
| `reverse-no-tables-retained`, `-cleared` | e7e6 cp -880 both | The same, for the reverse pair. |
| `c2-no-tables-retained`, `-cleared` | e2e3 cp -143 both | The same, for C2. |
| `control-other-move` | c4b3 cp 0 | The first search never reaches the shared position. |
| `control-shallow` | c4b3 cp 0 | At depth 1 the first search meets the shared position only at the horizon. |
| `forward-retained-multipv2`, `forward-fresh-multipv2` | c4b3 cp 0, a5b4 cp -98 | D48: the same first variation as MultiPV 1. Retained passes at 2f507150. |
| `c2-retained-multipv2`, `c2-fresh-multipv2` | e2f3 cp 0, e2e3 cp -143 | The same, for C2. |

- A fix that matches the halfmove clock alone leaves both directions failing:
  every clock here is the same.
- A fix that keeps a ranked root's search from storing scores would fix
  forward but not reverse, where the scores come from a search outside the
  tables.
- A fix that ignores remembered scores below a ranked root, or that probes
  before reading the transposition table, would fix one direction and not
  the other.

## Activation

For whoever writes the checks, after the coordinator chooses the fix and
assigns the verifier. That is not this ticket.

1. Rerun `derive.py PROBE --check` from the repository root. It must print
   `every generated file matches`. Then reproduce `discovery.txt`'s five
   differing forms on the retained parent.
2. Turn each form of `sessions.tsv` into a transcript under the runner's
   rules (`../README.md`) and register it with its ticket. Pin `bestmove`,
   the score and the variation that the expectation gives for the last
   finished depth of the last `go`. Leave the earlier `go`, `nodes`, `nps`,
   `time` and `seldepth` as allowances, and leave `tbhits` as `{tbhits}`.
   After a fix, the retained forms may answer from a remembered table score
   without probing. Do not pin a number that the rows cannot order: depth 1
   of the reverse root ties d6c7 and e7e6 at cp -869, so leave that depth
   open.
3. At a ranked root, the variation is the searched one below the root
   (D137). Earlier staging leaves it open as `{pv}`. Pin it only if the owner
   of the check accepts that. `bestmove` and the D154 score do not depend on
   it.
4. Show each check failing for the intended reason on the retained parent
   before any fix: the five forms in `discovery.txt`. Then show it passing
   on the candidate, unchanged. Keep the controls passing on both.
5. Compare any score below the root with the `root-scores.tsv` row of the
   same case, search, tables and depth. Use `origin` to check that a
   table-exact or table-bound score comes from a probe in a search with its
   root outside the tables, never below a ranked root.

## Producing the files again

From the repository root, with the probe of
[`../syzygy/README.md`](../syzygy/README.md#producing-the-files-again) built
into `PROBE` and python-chess 1.11.2:

```sh
cargo build --release --manifest-path verification/expectations/syzygy/shakmaty-probe/Cargo.toml --target-dir /tmp/syzygy-probe
python3 -I verification/expectations/ranked-root-memory/derive.py /tmp/syzygy-probe/release/shakmaty-probe --check
```

It takes about three seconds. Without `--check` it writes the five generated
files (`root-scores.tsv`, `ranks.tsv`, `tables.tsv`, `sessions.tsv`,
`derivation.txt`) into the directory given instead. It writes nothing if the
two minimax implementations or the two table witnesses disagree.

Each cross-check was seen to fail on a scratch copy of this directory that
was not committed. When `Minimax` ignores a loss bound, it stops at the
reverse first root, depth 2: `reference 19999, Minimax 865`. When its
exchange filter is inverted, it stops at the shared position's ordinary
score. When one `root-scores.tsv` score is changed, `--check` reports that
file.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| In each staged clock-identical form, the last finished depth gives the move and score of plain minimax under D128, D137, D154 and D198, so no table score is reused where the rules forbid it | Another score or best move on a row of `root-scores.tsv` when `derive.py` is rerun, or a disagreement between its two implementations | python-chess 1.11.2 and shakmaty-syzygy probes, `../syzygy/search/reference.py` with D198, and `derive.py`'s Minimax | 104 rows agree; 18 table positions agree | 2f507150 |
| The forward case is not the halfmove-clock reuse of fisher-3awv | The two routes reach different full FENs | python-chess FEN after b4b3 and c4b3, and after f2f3 and e2f3 (C2) | Same FEN, clock 0, in both | 2f507150 |
| The staged retained forms fail on main for the stated reason | A retained form matches its expectation at 2f507150, or a cleared or fresh form does not | `discovery.txt`, fisher at 2f507150 (discovery only) | 5 retained forms differ; every cleared, fresh and control form matches | 2f507150 |
| The staging changes nothing else | The commit touches a path outside this directory | `git diff --stat origin/main` | One new directory | 2f507150 |

## Open

- H1 and H2 explain the observations but are not traced in fisher's code.
  Here, the cause is a hypothesis. The verifier or the fix should trace it.
- The coordinator's scratch build with exact clock matching is not
  reproduced here.
- The variation at a ranked root (activation step 3) is for the owner of the
  check.
- No Stockfish run was made. Stockfish 19 also reads its transposition
  table before probing, but whether it shows the same reuse was not tested.
  fisher's exact mode is judged against plain minimax (D16, D198), not
  against Stockfish.

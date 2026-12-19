# A remembered score across the ranked-root boundary

**Dormant.** Staged on 2026-12-19 by fisher-18i8.1 for fisher-18i8, against
main `2f507150316536277c01e3fe6514d5bb8dd2738b`, by an author who implements
nothing in fisher-18i8 (fisher-r6y D192). Nothing here is registered or read
by a test, and no file outside this directory changes. The expected values
come from python-chess 1.11.2 and shakmaty-syzygy probes of the fixture
tables, and from two plain minimax implementations. One is the staged
[`../syzygy/search/reference.py`](../syzygy/search/reference.py) with D198.
The other is written for this ticket. Both use the staged PeSTO evaluation
and D196 exchange values. None of them comes from fisher's output. fisher's
runs are in [`discovery.txt`](discovery.txt), kept apart.

This is separate from fisher-3awv and its expected values (fisher-3awv.1).
fisher-3awv reuses a score across different halfmove clocks. Here, every
position involved has one full FEN, halfmove clock included.

## The cases

The DTZ files are loaded in every case with tables. A root is then
**ranked** when the tables hold it: at most 4 pieces with the fixture set,
no castling right, and a table answer after every legal root move. D137
turns probing off below a ranked root, so its interior scores are
**ordinary**. (With WDL files alone, D137 keeps probing below a root that
is a win or a cursed win. No case here takes that path.) UCI reports each
ranked root move's table score (D154). Below a root **outside** the tables,
D128 probes a position inside the depth (at least one ply of remaining
depth) with at most 4 pieces, a halfmove clock of 0 and no castling right.
A probed draw is a score (**table-exact**). A probed win or loss is a
**bound**. It decides the root move's score when the search below it does
not pass it (**table-bound**).

| Case | First search (same session) | Second search | Expected at the second search's depth 2 |
|---|---|---|---|
| forward | `8/8/4K3/k7/1p6/8/2P5/8 b - - 0 1`, ranked, `go depth 2 searchmoves b4b3` | `8/8/4K3/k7/2p5/1P6/2P5/8 b - - 0 1`, outside, `go depth 2 searchmoves a5b4 c4b3` | c4b3 cp 0 (table-exact), pv `c4b3`; a5b4 cp -98 |
| forward-all | the same | the same root, `go depth 2` | c4b3 cp 0, unique best; c4c3 cp -87 next |
| C2 (forward, found by Fable) | `8/8/1K6/2n5/5k2/8/5P2/8 w - - 0 1`, ranked, `go depth 2 searchmoves f2f3` | `8/8/1K6/2n5/5k2/5p2/4P3/8 w - - 0 1`, outside, `go depth 2` | e2f3 cp 0 (table-exact), unique best; e2e3 cp -143 next |
| reverse | `8/4p3/3k4/5p2/8/8/8/1QK5 w - - 0 1`, outside, `go depth 3 searchmoves b1f5` | `8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1`, ranked, `go depth 2` | e7e6 first (cp -880 below the root), reported cp -20000 (D154), pv `e7e6 f5g5`; d6c7 next (cp -886), pv `d6c7 c1c2` |

**Forward.** b4b3 from the first root and c4b3 from the second reach the
same position, `8/8/4K3/k7/8/1p6/2P5/8 w - - 0 2`, at the same halfmove
clock of 0. It is a draw in the tables (WDL 0, DTZ 0, both witnesses). In
the first search it lies below a ranked root, so it is not probed. With a
remaining depth of 1, its ordinary score for White is 139: c2b3 wins the
pawn. In the second search it lies below a root outside the tables, so it is
probed at ply 1 and scores 0 exactly. c4b3 is then the best root move.

**C2** is the same direction with an unrestricted second search. Fable
(Claude Fable 5.2) found it independently and the coordinator passed it on.
f2f3 and e2f3 both reach `8/8/1K6/2n5/5k2/5P2/8/8 b - - 0 1` at clock 0, a
table draw. Its ordinary score for Black at remaining depth 1 is 219.

**Reverse.** b1f5 from the first root reaches the second root itself
(`8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1`, clock 0). The 118 positions one and
two plies below it also have the same full FEN on both routes. In the first
search that position lies at ply 1 below a root outside the tables. It is
probed as a loss for Black, an upper bound that decides b1f5's score:
cp 19999, pv `b1f5` (table-bound). The search continues below it, where the
pawn moves e7e6 and e7e5 reach probed positions. In the second search that
position is the ranked root. All four root moves share the best rank, a
loss within the fifty-move rule, and D154 reports each as cp -20000. Nothing
below the root is probed, so the move played is the one with the best
ordinary score: e7e6.

| File | What it holds |
|---|---|
| `root-scores.tsv` | Every searched root move at every depth of every search, with and without the tables: 104 rows. |
| `ranks.tsv` | Every root move of the three ranked roots, with its rank and D154 score: 16 rows. |
| `tables.tsv` | Every position whose table result `derive.py` read, with both witnesses' values and what each read was for: 18 positions. |
| `sessions.tsv` | 30 session forms in 418 records: each command and every line fisher must answer. |
| `derivation.txt` | The cross-checks, the counts and the two hypotheses below, in numbers. |

## How the derivation is checked

- **Two walks.** For each searched root move and depth, `reference.py`'s
  `negamax` and `derive.py`'s `Minimax` walk the same subtree. They must
  give the same score and probe exactly the same positions. Neither walks a
  root move that `searchmoves` or the best rank leaves out. The walks probe
  6 positions in all.
- **Shared root-ranking inputs.** Both walks take two inputs from one
  place: whether a root is ranked, from `reference.probes_inside`, and the
  list of best-rank moves, from `../syzygy/search/search.py`'s
  `rank_root_moves`, which follows Stockfish 19's `root_probe`. To check the
  first, `derive.py`'s `ranked_by_rule` decides rankedness again from the
  rule and must agree. The rank arithmetic itself has one implementation,
  `search.py`. Its inputs are the WDL and DTZ after every legal root move,
  searched or not (16 positions), each answered by both table witnesses.
  `ranks.tsv` lists the result.
- **Table reads.** Every table read, by either walk, by root ranking, for a
  fact or for a hypothesis, is asked of python-chess and of shakmaty-syzygy,
  which must agree. `tables.tsv` lists each read with its use: 16 for root
  ranking, 6 in the walks, 2 for facts, 4 for hypotheses, 18 positions in
  all (some have more than one use).
- **Repetition and D198.** No position repeats in any tree (`derive.py`
  stops if one does), so the repetition exception of D117, D191 and D195 is
  not involved. D198 changes none of these values: with the exchange filter
  removed from both implementations, every generated file is byte for byte
  the same.

## The sessions

`sessions.tsv` gives each form's records in order after the `uci`
handshake: what to send, and every line fisher must answer. A form runs in
one fresh process with the default Hash, from the repository root. The
header of the file explains its columns.

- **Found lines.** `info string Found 35 WDL and 35 DTZ tablebase files (up
  to 4-man).` follows `SyzygyPath` and every `ucinewgame` while it is set,
  as in `../syzygy/sessions/found-files.uci`.
- **Scores.** Every score is literal, at every finished depth of every `go`:
  plain minimax, or D154's table score at a ranked root. The runner accepts
  `{score}` at depths 1 to 4 only for positions listed in
  `verification/fixtures/open-scores.txt`, and these are not.
- **Variations.** A variation is literal where `root-scores.tsv` has exactly
  one for that place, and `{pv}` where it has more. At a ranked root it is
  literal only on the reverse second root at depth 2, where each place shown
  has one variation; `root-scores.tsv` has every other one. Two variations
  are not unique. C2's e2e3 has more than one at depths 1 and 2, with or
  without tables, so it is `{pv}` there. The reverse root's d6c6 has more
  than one at depth 2, and no form shows it.
- **tbhits.** The field is absent without tables. With tables:
  - A literal `0` where no position inside the depth is eligible, so nothing
    can be probed: depth 1 below a root outside the tables.
  - `{tbhits}`, a positive count, at a ranked root, where the ranked root
    moves count (D154).
  - `{tbhits}` in the first `go` after `ucinewgame` below a root outside the
    tables, where every eligible position reached is probed. This follows
    `../syzygy/search/README.md`.
  - `{tbhits:open}` in a `go` that follows another in the same table, below a
    root outside the tables. There an eligible position may be answered from
    a remembered score without a probe. No count has independent support,
    and no runner slot accepts every count including 0. It is an open item,
    not a slot (12 records).
- **Ties.** `{tie}` marks a place whose move the rows cannot order. At a
  ranked root that means equal tablebase rank and equal score below the
  root. Equal D154 scores are not enough: all four reverse root moves report
  cp -20000 and differ below the root. Below a root outside the tables, a
  tie is an equal score. Two records have a tie: depth 1 of the reverse
  root at MultiPV 2, place 2, where d6c7 and e7e6 both score cp -869 below
  the root. The score there is literal, and the move and variation are
  `{tie}`.
- **move** names the root move at each place, so a check outside the runner
  can test it where the variation is `{pv}`.
- **role** is `witness` for the lines of the last `go`'s last finished depth
  and its `bestmove`, and `context` for the rest.

## Observations

At 2f507150 (`discovery.txt`, discovery only), exactly five of the 30 forms
differ from the expected values, each only on witness lines:

1. `forward-retained`: a5b4 cp -98 first, with tbhits 0 at depth 2.
2. `forward-all-retained`: c4c3 cp -87 first.
3. `c2-retained`: e2e3 cp -143 first.
4. `reverse-retained`: d6c7 first.
5. `reverse-retained-multipv2`: d6c7 first and d6c6 second.

The other 25 match on every record, the move column included. They include
the retained MultiPV 2 forms of forward, forward-all and C2, every cleared
and fresh form, and every control. In a retained session, the first
variation of forward, forward-all and C2 therefore depends on MultiPV,
against D48.

These scores are the evidence that fisher reuses a score improperly. The
converse does not hold: correct scores alone do not show that no score was
reused where the rules forbid it. They show only that no such reuse changed
these results.

**Corroboration, not an expected value or a trace.** The coordinator
reported that the reverse case reproduces with retained MultiPV 1 and 2 on
2f507150. On a disposable prototype that matches the exact halfmove clock
only, the retained form gives d6c7 and the cleared form gives e7e6. On a
prototype that also tracks the probing context, both forms give e7e6.
cp -20000 holds throughout. The coordinator also reproduced the forward case
on a scratch build that matches the halfmove clock exactly. This directory
re-runs none of those builds.

## Hypotheses

These stay hypotheses until fisher-18i8.2 traces them in fisher's code. They
are separate from the five observations above, which do not depend on them.

- **H1, forward and C2.** The first search leaves the shared position's
  ordinary score (139 for White at remaining depth 1) in the transposition
  table, and the second search uses it instead of probing. With that
  substitution c4b3 scores cp -139, and the best moves become exactly the
  observed a5b4 cp -98 and c4c3 cp -87 (`derivation.txt`). The tbhits 0 at
  depth 2 fits a probe that never ran. For C2 the same substitution (cp -219
  for e2f3) gives the observed e2e3 cp -143.
- **H2, reverse.** The first search leaves scores below the second root that
  its probes decided. With probing on below that root, e7e6 and e7e5 would
  score cp -19999, d6c7 cp -886 and d6c6 cp -963, so d6c7 would come first
  and d6c6 second, as observed (`derivation.txt`).
- **What a partial fix would miss**, if H1 and H2 hold. A fix that matches
  the halfmove clock alone leaves both directions failing, since every clock
  here is the same; the coordinator's prototype is consistent with this for
  the reverse case. A fix that keeps a ranked root's search from storing
  scores would fix forward but not reverse. A fix that ignores remembered
  scores below a ranked root, or that probes before reading the
  transposition table, would fix one direction and not the other. None of
  these was tried here. Which way a fix should stop the reuse is not decided
  here.

## Controls

The controls must pass before and after any fix.

| Form | Expected | Why it is here |
|---|---|---|
| `control-no-tables-retained`, `-cleared` | a5b4 cp -98 in both | No probe anywhere, so reuse at one FEN is sound. A fix must not change it. |
| `forward-all-no-tables-retained`, `-cleared` | c4c3 cp -87 in both | The same, for forward-all. |
| `reverse-no-tables-retained`, `-cleared` | e7e6 cp -880 in both | The same, for the reverse pair. |
| `c2-no-tables-retained`, `-cleared` | e2e3 cp -143 in both | The same, for C2. |
| `control-other-move` | c4b3 cp 0 | The first search never reaches the shared position. |
| `control-shallow` | c4b3 cp 0 | At depth 1 the first search meets the shared position only at the horizon. |
| the `-retained-multipv2` and `-fresh-multipv2` forms | The first two places of the rows | D48: the same first variation as MultiPV 1. |

## Activation

For fisher-18i8.2, and whoever writes the checks after the coordinator
chooses the fix. This ticket does none of it.

1. Rerun `derive.py PROBE --check` from the repository root. It must print
   `every generated file matches`. Then reproduce the five observations on
   the retained parent.
2. Turn each form of `sessions.tsv` into a transcript under the runner's
   rules (`../README.md`), unchanged, and register it with its ticket. Each
   `send` record is a `>` line and each `expect` record a `<` line. Use the
   runner's slots as they are. A transcript cannot carry `{tie}` or
   `{tbhits:open}`. Settle each with the coordinator before activation:
   either a value with independent support, or a check outside the runner.
   Do not add a runner allowance for them.
3. Enforce `bestmove`, the move at each place, each literal score
   (including D154's at a ranked root), and each literal variation with its
   legal replay. Where the variation is `{pv}`, check the move at that place
   outside the runner, from the `move` column. Do not treat `{pv}` as a
   claim that the variation is unique.
4. Show each check failing for the intended reason on the retained parent
   before any fix: the five observations. Then show it passing on the
   candidate, unchanged. Keep the other 25 forms passing on both.
5. Compare any score below the root with the `root-scores.tsv` row of the
   same case, search, tables and depth. Use `origin` to check that a
   table-exact or table-bound score comes from a probe below a root outside
   the tables, never below a ranked root.

## Producing the files again

From the repository root, with the probe of
[`../syzygy/README.md`](../syzygy/README.md#producing-the-files-again) built
into `PROBE` and python-chess 1.11.2:

```sh
cargo build --release --manifest-path verification/expectations/syzygy/shakmaty-probe/Cargo.toml --target-dir /tmp/syzygy-probe
python3 -I verification/expectations/ranked-root-memory/derive.py /tmp/syzygy-probe/release/shakmaty-probe --check
```

It takes about a second. Without `--check` it writes the five generated
files (`root-scores.tsv`, `ranks.tsv`, `tables.tsv`, `sessions.tsv`,
`derivation.txt`) into the directory given instead. It writes nothing if any
cross-check fails.

Each cross-check was seen to fail on a scratch copy of this directory that
was not committed:

- `Minimax` ignores a loss bound: it stops at the reverse first root,
  depth 2, with `reference 19999, Minimax 865`.
- Its exchange filter is inverted: it stops at the shared position's
  ordinary score.
- The reference walk takes every legal root move: it stops at the reverse
  first root, depth 3, with `the walks probe different positions` (b1e4
  f5e4 reaches `8/4p3/3k4/8/4p3/8/8/2K5 w - - 0 2`).
- WDL reads go unrecorded: it stops at the forward second root, depth 2,
  on the same check.
- One `root-scores.tsv` score is changed: `--check` reports that file.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Each staged root move's score and order is plain minimax's under D119, D128, D137 (DTZ loaded), D141, D142, D151, D154 and D198 | A row of `root-scores.tsv` changes when `derive.py` is rerun, or its two implementations disagree | python-chess 1.11.2 and shakmaty-syzygy probes, `../syzygy/search/reference.py` with D198, and `derive.py`'s Minimax | 104 rows and 16 ranks agree | 2f507150 |
| Every table read of the derivation is answered by both witnesses, and the walks probe only eligible positions on searched root moves | A read missing from `tables.tsv`, a disagreement between the witnesses, or the two walks probing different positions | python-chess and shakmaty-syzygy; the walk comparison in `derive.py` | 18 positions agree; both walks probe the same 6 | 2f507150 |
| The routes of each case are clock-identical | Two routes reach different full FENs | python-chess FENs: the forward and C2 shared positions, and the reverse root with the 118 positions below it | Same full FEN, clock 0 | 2f507150 |
| On 2f507150 exactly five retained forms differ from the staged values, and the other 25 match | Another form differs, or one of the five matches | `discovery.txt`, fisher at 2f507150 (discovery only) | Five differ, only on witness lines; 25 match on every record | 2f507150 |
| The staging changes nothing outside this directory | The branch touches another path | `git diff --stat origin/main` | One new directory | 2f507150 |

## Open

- H1 and H2 are hypotheses until fisher-18i8.2 traces them.
- `{tbhits:open}` (12 records) and `{tie}` (2 records) have no runner slot.
  Activation step 2 leaves them to the coordinator.
- The coordinator's prototypes are corroboration, not reproduced here.
- No Stockfish run was made. Stockfish 19 also reads its transposition
  table before probing, but whether it shows the same reuse was not tested.
  fisher's exact mode is judged against plain minimax (D16, D198), not
  against Stockfish.

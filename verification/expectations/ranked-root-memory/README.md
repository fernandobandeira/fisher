# A remembered score across the ranked-root boundary

**Dormant.** Staged on 2026-12-19 by fisher-18i8.1 for fisher-18i8, against
main `2f507150316536277c01e3fe6514d5bb8dd2738b`, the engine base: the rules
the values describe and the fisher binary of `discovery.txt`. The derivation
is the staged scripts of this directory at the reviewed head of its pull
request. The author implements
nothing in fisher-18i8 (fisher-r6y D192). Nothing here is registered or read
by a test, and no file outside this directory changes. The expected values
come from python-chess 1.11.2 and shakmaty-syzygy probes of the fixture
tables, and from two plain minimax implementations. One is the staged
[`../syzygy/search/reference.py`](../syzygy/search/reference.py) with D198.
The other is written for this ticket. Both use the staged PeSTO evaluation
and D196 exchange values. Tied places follow fisher's legal order from
[`../aspiration-windows/legal_order.py`](../aspiration-windows/legal_order.py).
None of them comes from fisher's output. fisher's runs are in
[`discovery.txt`](discovery.txt), kept apart.

This is separate from fisher-3awv and its expected values (fisher-3awv.1).
fisher-3awv reuses a score across different halfmove clocks. Here, every
position involved has one full FEN on both of its routes, halfmove clock
included.

## The cases

The DTZ files are loaded in every case with tables. A search's root is then
**ranked** when the tables hold it: at most 4 pieces with the fixture set,
no castling right, and a table answer after every root move the search may
play, that is after `searchmoves` (Stockfish 19's `root_probe` over its root
moves). D137 turns probing off below a ranked root, so its interior scores
are **ordinary**. (With WDL files alone, D137 keeps probing below a root that
is a win or a cursed win. No case here takes that path.) The search ranks
only those moves, and these cases need them to share one rank: `derive.py`
stops otherwise, since Stockfish 19 fills MultiPV places rank by rank and
nothing here stages that. UCI reports each ranked root move's table score,
and ends its variation within the depth (D154). Below a root **outside** the
tables, D128 probes a position inside the depth (at least one ply of
remaining depth) with at most 4 pieces, a halfmove clock of 0 and no
castling right. A probed draw is a score (**table-exact**). A probed win or
loss is a **bound**. It decides the root move's score when the search below
it does not pass it (**table-bound**).

| Case | First search (same session) | Second search | Expected at the second search's depth 2 |
|---|---|---|---|
| forward | `8/8/4K3/k7/1p6/8/2P5/8 b - - 0 1`, ranked on b4b3, `go depth 2 searchmoves b4b3` | `8/8/4K3/k7/2p5/1P6/2P5/8 b - - 0 1`, outside, `go depth 2 searchmoves a5b4 c4b3` | c4b3 cp 0 (table-exact), pv `c4b3`; a5b4 cp -98 |
| forward-all | the same | the same root, `go depth 2` | c4b3 cp 0, unique best; c4c3 cp -87 next |
| C2 (forward, found by Fable) | `8/8/1K6/2n5/5k2/8/5P2/8 w - - 0 1`, ranked on f2f3, `go depth 2 searchmoves f2f3` | `8/8/1K6/2n5/5k2/5p2/4P3/8 w - - 0 1`, outside, `go depth 2` | e2f3 cp 0 (table-exact), unique best; e2e3 cp -143 next |
| reverse | `8/4p3/3k4/5p2/8/8/8/1QK5 w - - 0 1`, outside, `go depth 3 searchmoves b1f5` | `8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1`, ranked on its four moves, `go depth 2` | e7e6 first (cp -880 below the root), reported cp -20000 (D154), pv `e7e6 f5g5`; d6c7 next (cp -886), pv `d6c7 c1c2` |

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
(`8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1`, clock 0). The tree the two routes
share has the same full FEN on both, clock included, for each of the 118
positions one and two plies below that root. As a description of that common
tree only, their clocks are 4 at 0, 54 at 1 and 60 at 2. In the
first search the second root lies at ply 1 below a root outside the tables.
It is probed as a loss for Black, an upper bound that decides b1f5's score:
cp 19999, pv `b1f5` (table-bound). The search continues below it, where the
pawn moves e7e6 and e7e5 reach probed positions. In the second search that
position is the ranked root. Its four moves share one rank, a loss within
the fifty-move rule, and D154 reports each as cp -20000. Nothing below the
root is probed, so the move played is the one with the best ordinary score:
e7e6.

| File | What it holds |
|---|---|
| `root-scores.tsv` | Every searched root move at every depth of every search, with and without the tables: 104 rows. Its variation is the search's own full line, past the horizon included. At a ranked root that is not the reported variation (see below). |
| `ranks.tsv` | Supplemental: every legal root move of the three ranked roots, with its rank and D154 score, 16 rows. A search ranks only the moves it may play. `best` marks the top rank of this all-legal inventory. |
| `tables.tsv` | Every position whose table result `derive.py` read, with both witnesses' values and what each read was for: 18 positions. |
| `sessions.tsv` | 30 session forms in 418 records: each command and every line fisher must answer. |
| `derivation.txt` | The cross-checks, the counts, the session decisions and the two hypotheses below, in numbers. |

## How the derivation is checked

- **Two walks, move by move.** For each searched root move at each depth,
  `reference.py`'s `negamax` and `derive.py`'s `Minimax` walk the same
  subtree. They must give the same score and probe exactly the same
  positions, compared for that move alone: 104 pairs, one for each row of
  `root-scores.tsv`. Each side's reads are taken as actually requested,
  for that move's walk only: the reference's through its recorded table,
  and Minimax's at `Probe.ask` before the cache is consulted, so a repeated
  request counts too. A read for any other use inside a slice stops the
  derivation. Neither walks a root move that `searchmoves` or the
  ranking leaves out. Whether a score is table-exact or table-bound is read
  from that move's own probes. The walks probe 6 positions in all.
- **Rankedness and ranks.** `derive.py`'s `ranked_by_rule` decides from the
  rule which roots are ranked, asking only after the moves each search may
  play. Both walks take that decision. The shared reference's
  `probes_inside` asks after every legal move instead, a limitation of that
  reference. It is kept as a supplemental check and must agree here, which
  it does because every legal move of these roots has a table answer. The
  rank arithmetic has one implementation, `search.py`'s `rank_root_moves`,
  which follows Stockfish 19's `root_probe`. It also takes every legal move,
  so `ranks.tsv` is an inventory, and `derive.py` reads only the ranks of the
  moves each search may play. Its inputs are answered by both table
  witnesses.
- **Table reads.** Every read is asked of python-chess and of
  shakmaty-syzygy, which must agree. `tables.tsv` lists each with its use:
  7 for root ranking (after the moves each ranked search may play), 16 in
  the supplemental all-legal inventory, 6 in the walks, 2 for facts and 4 for
  hypotheses, 18 positions in all (some have more than one use).
  shakmaty-probe's answer is used only when it is exactly one line of three
  fields, echoes the requested full FEN, and gives a WDL from -2 to 2 and an
  integer DTZ that agrees with it. Eleven malformed answers are refused on
  every run before anything is probed.
- **Repetition and D198.** No position repeats in any tree (`derive.py`
  stops if one does), so the repetition exception of D117, D191 and D195 is
  not involved. D198 changes none of these values: with the exchange filter
  removed from both implementations, every generated file is byte for byte
  the same.
- **Nothing partial.** Every check, the sessions' included, passes before
  the first generated file is written.

## The sessions

`sessions.tsv` gives each form's records in order after the `uci`
handshake: what to send, and every line fisher must answer. A form runs in
one fresh process with the default Hash, from the repository root. Every
slot is the runner's, with its documented meaning. The file's header
explains the columns.

- **Found lines.** `info string Found 35 WDL and 35 DTZ tablebase files (up
  to 4-man).` follows `SyzygyPath` and every `ucinewgame` while it is set,
  as in `../syzygy/sessions/found-files.uci`.
- **Scores.** Every score is literal, at every finished depth of every `go`:
  plain minimax, or D154's table score at a ranked root. The runner accepts
  `{score}` at depths 1 to 4 only for positions listed in
  `verification/fixtures/open-scores.txt`, and these are not.
- **Variations.**
  - Below a root outside the tables: `root-scores.tsv`'s line where it is
    unique, `{pv}` where it is not. C2's e2e3 has more than one at depths 1
    and 2, with or without tables.
  - At a ranked root: the line cut at the depth (D154), literal where it is
    proved unique. "Proved" means every best line of an enumeration of plain
    minimax gives that cut line, and `reference.py`'s best lines begin with
    it. So the forward first search reports `b4b3` at depth 1, while
    `b4b3 c2b3` is the search's own line in `root-scores.tsv`. Nine
    ranked lines are literal. The reverse root's d6c6 at depth 2, whose full
    line is not unique in `root-scores.tsv`, is in no form.
  - A tied place has `{pv}` (D5, D48), and its move is checked apart from the
    runner (below).
- **Ties.** Places with equal scores follow D48 and D73. At a ranked root,
  "equal" means equal rank and equal score below the root: equal D154
  scores alone are not a tie. Among equal-best moves, the move of the last
  finished depth of this `go` comes first (D73). Every other tie keeps
  fisher's legal order, from `../aspiration-windows/legal_order.py`.
  - The tie shown: depth 1 of the reverse root at MultiPV 2. d6c6 is best at
    cp -865. d6c7 and e7e6 tie at cp -869 below the root with the same rank.
    No earlier depth exists, and the tie is not for best, so legal order
    (d6c7, d6c6, e7e6, e7e5) puts d6c7 in place 2. The two records
    (`reverse-retained-multipv2` step 15, `reverse-fresh-multipv2` step 9)
    have `pv {pv}` and `move` d6c7.
  - The check verifies the legal-order rule, not a variation pinned for good.
    `legal_order.py` was written from the rules crate at 7227b198, and those
    sources are unchanged through 2f507150.
- **tbhits.** The field is absent without tables. With tables:
  - A literal `0` where no position inside the depth is eligible, so nothing
    can be probed: depth 1 below a root outside the tables.
  - `{tbhits}` at a ranked root. The source for this is fisher-wkh.6 (comment
    1a8e12fe, from Stockfish 19): one hit for each ranked root move, once per
    `go`. That is 1 on the restricted first searches and 4 on the reverse
    root, which probes nothing inside. The count is not pinned. D154 covers
    the reported score and the cut variation.
  - `{tbhits}` in the first `go` after `ucinewgame` below a root outside the
    tables, where every eligible position reached is probed, following
    `../syzygy/search/README.md`.
  - `{tbhits}` in the 11 records of a second `go` in the same table, in 8
    forms. `derive.py` checks the premises for each record and stops if one
    fails:
    - the earlier `go` has a ranked root with no interior probes, so it
      leaves no probe answer and only scores found with probing off, which
      D200 keeps from a search that probes;
    - depth 1 of this `go` reaches the horizon without a probe;
    - at depth 2 the best root move is unique, and its exact score is the
      table draw of the position after it, which no ordinary search of that
      position gives (139 and 219 for the side to move). A cutoff outside
      the window gives a bound, not that score.

    So that position is probed during this `go`. `tbhits` totals the probes
    since `go` (D130, as Stockfish does), so it is positive on every line of
    that depth, at both places. One premise is a rule, not checked: root
    ranking stores no probe answer (Stockfish 19's `rank_root_moves` writes
    no table entry). The derivation covers these scenarios only. It says
    nothing of other retained histories, and no count is pinned.
- **move** names the root move at each place, so a check apart from the
  runner can test it, where the variation is `{pv}` above all.
- **role** is `witness` for the lines of the last `go`'s last finished depth
  and its `bestmove`, and `context` for the rest.

**Count correction.** The previous revision (433df779) said 12
`{tbhits:open}` records. There were 11, in these 8 forms; its count
included a header line. That slot and `{tie}` no longer exist.

## Observations

At 2f507150 (`discovery.txt`, discovery only), exactly five of the 30 forms
differ from the expected values, each only on witness lines:

1. `forward-retained`: a5b4 cp -98 first, with tbhits 0 at depth 2.
2. `forward-all-retained`: c4c3 cp -87 first, with tbhits 0.
3. `c2-retained`: e2e3 cp -143 first.
4. `reverse-retained`: d6c7 first.
5. `reverse-retained-multipv2`: d6c7 first and d6c6 second.

The other 25 match on every record, the move column included. They include
the retained MultiPV 2 forms of forward, forward-all and C2, every cleared
and fresh form, and every control. In each of the five, the result depends
on the earlier `go` in the same table: the same root after `ucinewgame`, or
in a fresh process, gives the expected value. How it depends is left to
independent traces (fisher-18i8.2). In a retained session, the first
variation of forward, forward-all and C2 also depends on MultiPV, against
D48.

These scores are the evidence that the result depends on the earlier `go`.
The converse does not hold. Correct scores alone do not show that no score
was reused where the rules forbid it. They show only that no such reuse
changed these results.

A fix that clears the whole table between `go` commands would pass all 30
forms. D200 rules that out ("no extra clearing of the whole table"). Its
rejection, and the checks that a fitting score is still used in the same
context, are fisher-18i8.2's.

**Corroboration, not an expected value or a trace.** The coordinator
reported that the reverse case reproduces with retained MultiPV 1 and 2 on
2f507150. On a disposable prototype that matches only the exact halfmove
clock, the retained form gives d6c7 and the cleared form gives e7e6. On a
prototype that also tracks the probing context, both forms give e7e6.
cp -20000 holds throughout. The coordinator also reproduced the forward case
on a scratch build that matches the halfmove clock exactly. This directory
reruns none of those builds. Instrumentation by another reviewer is recorded
on fisher-18i8.1 and fisher-18i8.2 as supplemental evidence. This directory
traces nothing.

## Hypotheses

These stay hypotheses until fisher-18i8.2 traces them in fisher's code. They
are separate from the five observations above, which do not depend on them.

- **H1, forward and C2.** The first search leaves the shared position's
  ordinary score (139 for White at remaining depth 1) in the transposition
  table, and the second search uses it instead of probing. With that
  substitution c4b3 scores cp -139, and the best moves become the observed
  a5b4 cp -98 and c4c3 cp -87 (`derivation.txt`). For C2 the same
  substitution (cp -219 for e2f3) gives the observed e2e3 cp -143.
- **H2, reverse.** The first search leaves scores below the second root that
  its probes decided. With probing on below that root, e7e6 and e7e5 would
  score cp -19999, d6c7 cp -886 and d6c6 cp -963, so d6c7 would come first
  and d6c6 second (`derivation.txt`).
- **What a partial fix would miss**, if H1 and H2 hold:
  - A fix that matches the halfmove clock alone leaves both directions
    failing, since every clock on a route here is the same. The
    coordinator's prototype is consistent with this for the reverse case.
  - A fix that keeps a ranked root's search from storing scores would fix
    forward but not reverse.
  - A fix that ignores remembered scores below a ranked root, or that probes
    before reading the transposition table, would fix one direction and not
    the other.

  None of these was tried here, and which way a fix should stop the reuse is
  not decided here.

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
   `send` record is a `>` line and each `expect` record a `<` line. Every
   slot is the runner's, and no runner change is needed. End each transcript
   with `> quit` and `! exit`.
3. Enforce `bestmove`, the move at each place (the `move` column), each
   literal score (D154's at a ranked root included), and each literal
   variation with its legal replay. Where the variation is `{pv}`, check the
   move at that place apart from the runner. At the two tied places, that
   check verifies D48 and D73 with legal order. Do not treat `{pv}` as a
   claim that a variation is unique.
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

It takes a few seconds. Without `--check` it writes the five generated files
(`root-scores.tsv`, `ranks.tsv`, `tables.tsv`, `sessions.tsv`,
`derivation.txt`) into the directory given instead. It writes nothing if any
check fails.

Each check was seen to fail on a scratch copy of this directory that was not
committed:

- `Minimax` ignores a loss bound: it stops at the reverse first root,
  depth 2, with `reference 19999, Minimax 865`.
- Its exchange filter is inverted: it stops at the shared position's
  ordinary score.
- The reference walk takes every legal root move (seen at 433df779, before
  the walks were compared move by move): it stopped at the reverse first
  root with `the walks probe different positions` (b1e4 f5e4).
- `Minimax` also asks for C2's shared position in the walk of b6c5, a
  request answered from the cache, either from the position after b6c5 or
  right after that move's walk. The union of the walks is unchanged, and the
  check stops with `depth 2 b6c5: the walks probe different positions`.
- `Minimax` asks for the forward shared position where it means C2's (both
  are cached draws, so no score changes): it stops with `depth 2 e2f3: the
  walks probe different positions`.
- A request for another use inside a move's slice: it stops with `a read
  for another use inside the walk`.
- shakmaty-probe answers with another FEN echoed (correct numbers), two
  lines, two fields, `error` in place of the WDL, or exit status 1: each
  stops with its own message.
- Reversing legal order changes the tied place in `sessions.tsv`. Sorting by
  D154 scores alone also fails the checks.
- A positive count after a first search that probes inside its tree (the
  forward second root after the reverse first search), or with the best
  move's score taken as ordinary: it stops with `no positive count is
  derived`, and an empty output directory stays empty.
- One `root-scores.tsv` score is changed: `--check` reports that file.

Synthetic lines written by hand, not fisher's output, were matched against
the records with the runner's documented slots: `tbhits 0` at a retained
`{tbhits}` record is refused, as is e7e6 at the tied place 2, while a
positive count and d6c7 pass.

## Claims

The revision is the engine base. The derivation claims hold for the staged
scripts at the reviewed head of this directory's pull request.

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Each staged root move's score and order is plain minimax's under D119, D128, D137 (DTZ loaded, eligible moves), D141, D142, D151, D154 and D198 | A row of `root-scores.tsv` changes when `derive.py` is rerun, or its two implementations disagree | python-chess 1.11.2 and shakmaty-syzygy probes, `../syzygy/search/reference.py` with D198, and `derive.py`'s Minimax | 104 rows and 16 ranks agree, unchanged from 433df779 | 2f507150 |
| Both walks probe the same positions for every searched move at every depth, and every table read is validated and answered alike by both witnesses | A per-move set differs, a read is missing from `tables.tsv`, an answer is malformed, or the witnesses disagree | python-chess and shakmaty-syzygy; the per-move comparison and `parse_answer` in `derive.py` | 104 pairs; 18 positions; 11 malformed answers refused | 2f507150 |
| The routes of each case reach one full FEN, clock included | Two routes reach different full FENs | python-chess FENs: the forward and C2 shared positions at clock 0, and the reverse root with the 118 positions below it | Same full FEN; the common reverse tree's clocks, as a description only: 4 at 0, 54 at 1, 60 at 2 | 2f507150 |
| Each session record is fixed by the rules, not by fisher's output: tied places by D48 and D73 with legal order, a positive tbhits by the premises above, a ranked variation by D154 where proved unique | Another order, a premise failing, or a second best line within the depth | `legal_order.py`; `derive.py`'s premise checks and line enumeration; D130, D154, D200 | Place 2 d6c7; 11 positive records in 8 forms; 9 ranked lines literal | 2f507150 |
| On 2f507150 exactly five retained forms differ, and the other 25 match | Another form differs, or one of the five matches | `discovery.txt`, fisher at 2f507150 (discovery only) | Five differ on witness lines only; 25 match on every record | 2f507150 |
| The staging changes nothing outside this directory | The branch touches another path | `git diff --stat origin/main` | One new directory | 2f507150 |

## Open

- H1 and H2 are hypotheses until fisher-18i8.2 traces them.
- Rejecting a fix that clears the whole table, and the same-context checks,
  are fisher-18i8.2's.
- One premise of the positive counts is a rule, not checked here: root
  ranking stores no probe answer.
- The coordinator's prototypes and the other reviewer's instrumentation are
  corroboration, not reproduced here.
- No Stockfish run was made. Stockfish 19 also reads its transposition
  table before probing, but whether it shows the same reuse was not tested.
  fisher's exact mode is judged against plain minimax (D16, D198), not
  against Stockfish.

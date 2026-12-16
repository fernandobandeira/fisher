# Principal variation search

Staged on 2026-12-13 by fisher-2a6.1 for fisher-2a6.2, under the rule the
grilling of fisher-2a6 recorded (fisher-r6y D35, D38, D73, D145, D181, D182,
D184 and D185). The author implements neither fisher-2a6.2 nor fisher-2a6.4
and has run or read no implementation of principal variation search. The
base is `9e7dad8a6a02876fce514dec05a507627d4671d0`.

Every score of the first three value files comes from python-chess 1.11.2
(Python 3.9.6) through
[`../searchmoves/reference.py`](../searchmoves/reference.py) with
`--past-the-horizon` and `--evaluation=tables`: plain minimax with nothing
pruned (D35, rule 7 of fisher-2aj), the rules past the horizon of D141 to
D143 and D151, the draws by rule of D119 and PeSTO's evaluation (D162).
The windows each search must use, and what each search must play one ply
below a move, come from the rule below, applied by hand in
[`derive.py`](derive.py) to those scores. No expected value here came from
fisher's search. The tablebase witness of
[`tablebase-bound.tsv`](tablebase-bound.tsv) comes from python-chess and
the committed tables through [`tablebase.py`](tablebase.py). Only the node
budgets of [`budgets.tsv`](budgets.tsv) were counted on fisher's search on
main, as the budgets of the existing tests were: they bound the work of a
test and decide no result.

| File | What it holds |
|---|---|
| [`derive.py`](derive.py) | Writes the three value files. `--check` exits 1 if any differs from what it writes. |
| [`narrow-windows.tsv`](narrow-windows.tsv) | 170 nodes, each reached by one move from one of ten roots, with its score from its side to move at a remaining depth of 2 or 3, entered one ply below a root. |
| [`nodes.tsv`](nodes.tsv) | Seven nodes, with every move's score and the searches the rule makes of their moves, in order, with their bounds. |
| [`plays.tsv`](plays.tsv) | For each move of the seven nodes, what each of its searches must play one ply below it, every reply's score, and the table entry that answers the first search of one move and not its second. |
| [`first-replies.tsv`](first-replies.tsv) | The eight first replies of `plays.tsv` that change when losing captures come last. Used by the active first-reply check. |
| [`first_replies.py`](first_replies.py) | Writes `first-replies.tsv`. `--check` exits 1 if it differs, or if anything else would change. |
| [`tablebase-bound.tsv`](tablebase-bound.tsv) | One node whose lower bound a tablebase win raises before its first move, with the searches the rule makes of its moves. |
| [`tablebase.py`](tablebase.py) | Writes `tablebase-bound.tsv`. `--check` exits 1 if it differs. |
| [`budgets.tsv`](budgets.tsv) | The node budget of each new test, counted on main for the calls the test makes. |
| [`observed.rs`](observed.rs) | The checks that need the technique, for fisher-2a6.2 to activate unchanged ("Activation"). |

## Reproduce

From this directory, with python-chess 1.11.2:

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I derive.py --check   # three files unchanged; about 40 s
venv/bin/python -I tablebase.py --check   # tablebase-bound.tsv unchanged
```

With uv instead, as the reviews ran it:
`uv run --offline --no-project --with chess==1.11.2 python -I -B tablebase.py --check`
(Python 3.15.1 here). `tablebase.py` reads the committed tables in
`../../fixtures/syzygy/`.

`derive.py` also needs fisher's legal order for the three positions of
`nodes.tsv` (`LEGAL_ORDER`), which principal variation search does not
change (D179). It was printed by a throwaway test of `rules` at the base
revision, not committed, and `derive.py` checks each list against
python-chess's set of legal moves. Only the quiet moves' order matters:
the search tries the table's move first, then captures by the piece taken
and then the piece taking, then quiet moves in legal order
(`crates/search/src/move_order.rs` at the base). A node entered with no
killer move and no history, as every staged node is, gives no quiet move a
priority of its own.

## The rule

As recorded on fisher-2a6 ("Principal variation search"). At a root depth
of at least 3, the search below the root, before quiescence search,
searches the move it tries first between the bounds the node was entered
with, `alpha` and `beta`. For a later move, let `L` be the effective lower
bound: the greater of `alpha` and the best score so far, with any tablebase
adjustment, one point lower when the move is entitled to a tie (the
allowance `wins_tie` in `search` at the base). When `L + 1 < beta`
it first searches the move between `L` and `L + 1`. Only for a result
strictly between `L` and `beta` does it search the move again, between `L`
and `beta`, at the same remaining depth and without playing it again. A
result at or below `L` proves no improvement; a result at or above `beta`
is a cutoff at once. When `L + 1 >= beta` it searches between `L` and
`beta` once, as the base does. Plays are counted as D38 counts them: the move once, and each
move below it each time it is played.

Stockfish 19 (`edb0d9db6731067ec50ce619ff372b463bc4dd5d`,
[`src/search.cpp`](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp)
lines 1394 to 1422, steps 19 and 20, file SHA-256
`a934524dd2f386ec38cdf95b7b2e41cecdc85c9b17e12c0668621e6ae16be28a`)
searches a later move with bounds one point apart, and in a PV node
searches it again with the node's full bounds whenever the result exceeds
alpha: line 1409 is `if (PvNode && (moveCount == 1 || value > alpha))`,
with no test against beta, so it searches again even at or above beta.
Fisher deliberately does not: a result at or above `beta` is a cutoff at
once, and only a result strictly between `L` and `beta` is searched again.
Fisher also keeps its own root loop and ranking and searches again at the
same remaining depth with no reduction. Nothing here attributes a
threshold of fisher's to Stockfish.

## narrow-windows.tsv

Fields: a name, the root's FEN, the root move, the FEN of the node it leads
to, the remaining depth, and the node's score from its side to move, as
fisher holds it one ply below a root: centipawns, or a mate counted in
plies from the root against fisher's `CHECKMATE` of 100,000 (`99998` is a
checkmate the node gives with its move; `-99999` a node that is itself
checkmated; `-99997` one whose side to move is checkmated after its reply).

The roots are five positions and the same five with the colors exchanged
(python-chess's `Board.mirror`, suffix `-mirrored`), so every node has a
twin with the other side to move:

| Name | Root | Remaining depth | What its nodes give |
|---|---|---|---|
| `capture-mates` | `3Bb2k/6pp/8/q7/8/8/8/4R1K1 w` | 2 | Scores from `-99999` (after Rxe8 mate) and `-344` up to `1430` |
| `rook-takes-knight` | `1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w` | 2 | 29 negative scores, the exchange of `past-the-horizon/README.md` |
| `en-passant-opens-a-file` | `4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6` | 2 | 12 positive scores, the en passant exchange of the same README |
| `mated-next` | `7k/8/6K1/8/8/8/8/1R6 b` | 3 | One node, `99998`: after Kg8 the rook mates |
| `mates-next` | `6k1/8/6K1/8/8/8/8/1R6 w` | 3 | 19 negative scores, among them `-99999` and `-99997` |

So each sign occurs with each side to move, in centipawns and as a mate.
No node is drawn by rule, and none can repeat a position inside its depth:
a repetition takes four plies, and past the horizon only captures and
replies to check are played.

## nodes.tsv

Three kinds of line, split at tabs:

- `node`: name, FEN, remaining depth, `alpha`, `beta` (the full window is
  `-2147483647` to `2147483647`), the move a table entry hands the node
  first or `-`, the node's score, and its best move.
- `score`: name, move, the move's score from the node's side to move, in
  the order the node tries its moves.
- `search`: name, number, move, kind, low, high, the remaining depth of the
  position the move leads to, and the result. Low and high are the bounds
  from the node's side to move. Kinds: `first`, the move tried first,
  between the node's bounds; `narrow`, between `L` and `L + 1`; `again`,
  the second search, between `L` and `beta`; `bounds`, once between `L` and
  `beta` when `L + 1 >= beta`. Results: `exact S`; `at-most-low`, at or
  below low, so no second search; `from-high-to S`, from high up to the
  move's score `S`, below `beta`, so a second search; `at-least-high S`.

| Node | Position, remaining depth, bounds | What it holds |
|---|---|---|
| `later-capture-mates` | `3Bb2k/6pp/8/q7/8/8/8/4R1K1 w`, 2, full | Bxa5 first at 327; Rxe8, a later capture, mates: searched between 327 and 328 and again between 327 and `beta`; 22 quiet moves that cannot improve, each once between 99998 and 99999 |
| `later-capture-mates-deeper` | the same, 3, full | The same at the next depth, Bxa5 at 344 |
| `cutoff-at-beta` | the same, 2, `beta` 99998 | Rxe8's result between 327 and 328 equals `beta`: a cutoff, no second search |
| `cutoff-above-beta` | the same, 2, `beta` 1000 | Rxe8's result exceeds `beta`: a cutoff, no second search |
| `one-point-left` | the same, 2, `beta` 328 | After Bxa5 at 327, `L + 1 = beta`: Rxe8 once between 327 and 328, a cutoff |
| `tie-after-table-move` | `3n3k/6pp/8/8/8/8/K7/3RR3 w`, 2, full, table move Re8 | Re8 and Rxd8 both mate. Rxd8, a capture, is entitled to the tie: searched between 99997 and 99998, again between 99997 and `beta`, and takes the best move |
| `quiet-moves-improve` | `4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6`, 2, full | exd6 first at -251; Kf2, Nc3 and Nd4 each improve (two searches each); eight quiet moves cannot (one each); best Nd4 at -116 |

The results that decide a second search are certain. A result above
`L + 1` is a lower bound no greater than the move's score, so a score below
`beta` always leaves the bound open. Where a score reaches `beta`, the move
checkmates at once (Rxe8), so the position it leads to has no legal move and
its score is exact whatever the bounds.

## plays.tsv

Three kinds of line, split at tabs:

- `play`: node name, move, how many times the rule searches it (from
  `nodes.tsv`), what each of those searches must play one ply below the
  move, the number of replies, and the reply played first when it is
  certain, or `-`.
- `reply`: node name, move, reply, and the reply's score from the node's
  side to move, by the same reference as every other score here.
- `seed`: node name, move, the FEN the move leads to, its remaining depth,
  its score from its own side to move, and `upper`.

A reply cuts a search of its move off exactly when the reply's exact score,
from the node's side to move, is at or below the search's lower bound: a
search between bounds returns a value at or below the lower bound only for
an exact score at or below it, and between the bounds only for the exact
score, as `search` at the base does (fail-soft). So for each search of a
move, between `low` and its high bound:

| Kind | When | What the search plays one ply below the move |
|---|---|---|
| `every` | No reply scores at or below `low` | Every reply, once |
| `cutoff` | Every reply scores at or below `low` | The first reply alone |
| `open` | Some do and some do not | From one reply to all, by the order |

None of this depends on how the move's own replies are searched: a second
search plays no move again (the rule), so a reply below a move with bounds
one point apart is still played once per search of the move. A move that
checkmates at once has no reply. The first reply is staged only where the
position after the move has captures and one comes first in fisher's
capture order (the piece taken, highest first, then the piece taking,
lowest first; `derive.py`, `first_reply`); otherwise killer moves or legal
order decide, and only the count is staged.

So, for example, `g1f2` of `quiet-moves-improve` is searched twice, between
-251 and -250 and again between -251 and `beta`; none of its 13 replies
scores at or below -251, so each of the 13 is played in each search: 26
plays one ply below `g1f2`, and `g1f2` itself played once. After each
quiet move of `later-capture-mates`, searched between 99998 and 99999,
every reply scores at most 99996 (the node can checkmate at ply 4 at the
soonest), so the first reply alone is played.

The `seed` line holds the position after `e2d4` of `quiet-moves-improve`
(`4r2k/8/8/3pP3/3N1P2/8/8/6K1 b - - 1 1`, remaining depth 1) with its
exact score 116 from its side to move, stored as an upper bound. The rule
searches `e2d4` between -118 and -117, which from that position's side is
between 117 and 118: the entry's 116 is at or below 117, so the table
answers that search before any reply is played. The second search, between
-118 and `beta`, is between `-beta` and 118 from that side: 116 is above
`-beta`, so the entry does not answer it and every reply is played once.
`derive.py` asserts both, and that the first search's result, -116, lies
strictly between -118 and `beta`, so the rule searches the move again.

## tablebase-bound.tsv

A node whose lower bound a tablebase raises before its first move. The
overall coordinator proposed it on 2026-12-13 from its own probe, before
any candidate; `tablebase.py` derives every value again from python-chess
1.11.2, the committed tables and fisher-r6y D128, and asserts each step.

The root `6kB/8/8/8/8/8/8/KR6 b - - 0 1` is restricted to `g8h8` and
searched to depth 3 with `SyzygyProbeLimit` 3, every other option at its
default, and a transposition table of no entries. The root has four
pieces, more than the limit, so it is not ranked. After Kxh8 the node
`7k/8/8/8/8/8/8/KR6 w - - 0 2`, at ply 1 with two plies left, has three
pieces, a halfmove clock of 0 and no castling right, so the search probes
it: WDL 2 (DTZ 19), a win, scored by D128 as a lower bound of
20000 - 1 = 19999. Its lower bound and its best score so far both become
19999 before its first move.

Its 15 moves are all quiet king or rook moves, so no position below it has
a clock of 0 and none is probed; none of them, nor any of their 39 legal
replies, is checkmate, stalemate or drawn by rule; and after each reply
the side to move is not in check and has no capture, so quiescence search
returns the evaluation, which for a rook and king against a lone king is
in the hundreds of centipawns. Every move therefore scores below 19999
(the search on main agrees: `tablebase_bound::the_staged_tablebase_node_agrees_with_the_search_on_main`),
and the rule asks:

| Line | Kind | Bounds from the node's side | How many | Remaining depth below |
|---|---|---|---|---|
| `search first` | the move tried first | 19999 to `i32::MAX` | 1 | 1 |
| `search narrow` | each later move, with `L` = 19999 | 19999 to 20000 | 14 | 1 |
| `search again` | second searches | none | 0 | |

The root's score is -19999. Which move comes first is fisher's order and
is not staged; the check reads it from the record.

A candidate that asks a later move from the node's incoming lower bound
alone (`-i32::MAX` here), or drops the raised bound from both the lower
bound and the best score, enters a later move with other bounds and fails
`observed::a_node_raised_by_a_tablebase_asks_from_its_raised_bound`. A
candidate that takes `window.0.max(best.score)` in place of
`alpha.max(best.score)` is equivalent here and everywhere (the probe that
raises the lower bound also starts the best score at the same value, and
the best score never falls), so no check requires it to fail.

## first-replies.tsv

Staged on 2026-12-16 by fisher-qda.5 for fisher-qda.3, under fisher-r6y D196
and D197. It was dormant at staging. The active first-reply check reads it.
The base is `bc36d726e0b5775cec0bd70ed5440d8d58f74c2b`. The author implements
nothing in iteration 16 and wrote no check for it.

`plays.tsv` names first replies by the capture order of its base. Fisher-qda.3
introduced the order of winning captures, equal captures, quiet moves, then
losing captures. Eight of the 45 named first replies are losing captures that the new
order tries later. The owner approved changing those eight and nothing else.

| Move | Lines of `plays.tsv` | First reply there | In the new order | Why |
|---|---|---|---|---|
| `e1d1` | 20, 773 | `a5d8` | `quiet` | `a5d8` is the only capture and loses 600: it takes 300, and `d1d8` takes 900 |
| `g1f2` | 391, 1144 | `a5e1` | `a5d8` | `a5e1` loses 400: it takes 500, and `f2e1` takes 900. `a5d8` wins 300 |
| `g1f1` | 459, 1212 | `a5e1` | `a5d8` | `a5e1` loses 400: it takes 500, and `f1e1` takes 900. `a5d8` wins 300 |
| `d8h4` | 725, 1478 | `a5e1` | `quiet` | `a5e1` is the only capture and loses 400: it takes 500, and `h4e1` takes 900 |

The first line of each pair belongs to `later-capture-mates`, the second to
`later-capture-mates-deeper`.

Fields, split at tabs: name, move, the first reply in `plays.tsv`, and the
first reply in the new order. That last field is one of two things:

- **A UCI move.** The one reply played is that move.
- **`quiet`.** Exactly one reply is played, and it is a quiet move as
  `GLOSSARY.md` defines it. Any of the 32 legal quiet moves passes, because
  the rules for quiet moves choose among them. The losing capture fails.

`quiet` is not the `-` of `plays.tsv`. A `-` asks nothing of the first reply,
so a losing capture played first would pass it.

Every other line and field of `plays.tsv` holds in the new order as it stands:
the scores, the kinds of search, the numbers of replies, the `seed` line and
the other 37 named first replies. The 22 moves of `tie-after-table-move` with
a `cutoff` and a `-` keep the `-`. They leave nothing to take, so every reply
there is quiet. `nodes.tsv` does not change either: no capture of its seven
nodes loses.

### Derive them again

[`first_replies.py`](first_replies.py) takes the class of each capture from
[`../static-exchange-evaluation/exchange.py`](../static-exchange-evaluation/exchange.py),
and the order within a class, the scores and the bounds from `derive.py`. It
derives every line of `nodes.tsv` and `plays.tsv` again in the new order, and
exits 1 if anything but a first reply differs from them. From this directory,
with the same python-chess 1.11.2:

```sh
venv/bin/python -I -B first_replies.py --check   # about 40 s
```

It prints:

```text
nodes.tsv: 261 lines, none differs
plays.tsv: 1949 lines, 8 first replies differ and nothing else
first-replies.tsv: 8 lines, unchanged
```

No value came from fisher's search. The legal order in `derive.py` came from
`rules` ("Reproduce"). It orders the quiet moves of `nodes.tsv` and decides
none of the eight.

### When the new order is tried

- **Until then** nothing reads this file, and `plays.tsv` is the active
  evidence in full.
- **The candidate of fisher-qda.3** is judged by `plays.tsv` with the last
  field of these eight lines taken from this file. A check finds each line by
  its name and move, and requires its first reply in `plays.tsv` to be the one
  this file gives. Neither file is edited, so both `--check` commands still
  pass. The checks, and the steps that activate them, come from another author.
- **If the order is kept**, these eight replace those of `plays.tsv` for good.
- **If it is dropped**, this file stays inactive and `plays.tsv` stays active
  as it is.

## budgets.tsv

`measured_budget` allows four times what it is given, as for every test of
`search`. In the header, "main" means the search retained from
the base commit `9e7dad8a`. The two measurements used staging commits
`3576585d` and `d121ad3d` on this branch.

For the first seven budgets the stager used a temporary copy of
`3576585d156f4bae11c2559ea4a4be50ec283d8d` with the tests under
development. The guide at that commit described only `searched`. The
stager's commands show that the copy also recorded `played`. In
`with_node_budget` a separate counter counted calls to the interrupt
callback and kept the largest count for one search. Neither record
added nodes.

The stager saved the two records from that copy as `records.patch`.
The budgets landed on this branch at `600b2a6a` and the patch at
`d121ad3d`. To compare the committed patch with the one saved at the
time, run this from the repository root.

    git show d121ad3d:expectations/principal-variation-search/records.patch | shasum -a 256

The result matches the digest recorded for the temporary copy in
fisher-2a6.1 on 2026-12-13 at 20:39 UTC,
`a473e8ee6d4cc1d2b7e0bce31d0bbd5bf23c1100cf624b9eef61fc452d804ab6`.

- `interrupt_inside_a_second_search` replaces the budget of the sweep of
  three nodes (16970, 114), which `observed.rs` had copied. Its test
  searches all seven nodes once (792 on main, largest 420), then searches
  again for each refusal inside a second search. Main makes no second
  search, so each of the three refusals the rule makes in
  `quiet-moves-improve` (inside the second searches of `g1f2`, `e2c3` and
  `e2d4`) is counted as a whole search of that node on main, 114: 792 +
  3 × 114 = 1134.
- `plays_as_the_rule_says` makes the same calls as
  `each_staged_node_gives_its_score_and_inside_its_bounds_its_best_move`
  and takes its measured 1485 and 420.
- The others among the first seven are the counts of every call of the
  test on main.

The last four budgets were counted at
`d121ad3d87ddebef25e2098a1fa863eda458f02c` (search unchanged from the
base) with the observer record of "The record" added, by counting every
ask of the interrupt callback in the calls each test makes, with no check
in the way:

- `seeded_charges`: the seeded search of `quiet-moves-improve` once (114),
  then once for each refusal from 1 to 114: 6669 in all.
- `shallow_depths_from_each_start`: the twelve roots of `shallow_roots`
  (the ten of `narrow-windows.tsv`, the starting position restricted to
  `c2c3` and `3N4/KP6/8/1p6/8/8/8/4k3 w` restricted to `a7b8`) at depths 1
  and 2, from each of the five starts of `charges.rs` (fresh with no table,
  fresh with 4096 empty entries, kept from depth 1 to depth 2 with either,
  and a second `go` on a table a first left): 7553, largest 345. It
  replaces `shallow_depths` (1471, 345), whose test is folded into it.
- `depths_three_and_four`: the same roots and starts at depths 1 to 4:
  132077, largest 5328.
- `tablebase_bound`: the one search of `tablebase-bound.tsv`: 31.

A second search adds work the counts on main do not hold, and nothing
bounds that work at twice the first search. Whether each budget holds for
the candidate is shown first on the candidate ("Proofs owed on the
candidate").

## Digests

### Initial staging at `bfdd2a96`

These are the original SHA-256 digests at `bfdd2a96`. Verify a row from
the repository root with `git show bfdd2a96:<path> | shasum -a 256`.

| Original repository-root path | SHA-256 |
|---|---|
| `expectations/principal-variation-search/derive.py` | `008ce68431e01f80308d16b07f163224190a3c1a4538877f4f646bde074d68f2` |
| `expectations/searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `expectations/piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `expectations/piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |
| `expectations/principal-variation-search/narrow-windows.tsv` | `6c36272785d45d4743fc5e5605461840be98d884ed7bcf84345f53a23fdb85bd` |
| `expectations/principal-variation-search/nodes.tsv` | `366dfb5daa3715f02528640f7b2396fb15fc17794399ce895409239886da183a` |
| `expectations/principal-variation-search/plays.tsv` | `e34016d40edd859387b9f3e9730378a7f2a7533270563840e9bc7c01a3fdccc5` |
| `expectations/principal-variation-search/tablebase.py` | `6c890c7ffdee62e8e494fc5f635dcb300809a73355e1d6028b9ca2de2995fe1c` |
| `test-data/syzygy/KRvK.rtbw` | `386fbde73308e49a4207836922c68b30b664e83c5a37f7fa37305a15cd16f2f1` (as in that folder's `SHA256SUMS`) |
| `test-data/syzygy/KRvK.rtbz` | `cab59f42e75c2a25da3939231850a79fa838593fff5c28d7772da92062ed965a` (the same) |
| `expectations/principal-variation-search/tablebase-bound.tsv` | `813f873fe1ed2a58903326914b295181e5086f11bf278c6a03c5df8dc572f46f` |
| `expectations/principal-variation-search/budgets.tsv` | `62d2b0956d85973e4853e7d8356e6f4a0557a10fdd4f7365ddd53f4ff9eb9ae6` |
| `expectations/principal-variation-search/observed.rs` | `3a50f592ceccb656a11b950347ee49a16e162b16303f40659624def00e60dd4d` |

### Reviewed revision at `571df96f`

Verify the original paths with `git show 571df96f:<path> | shasum -a 256`.
This revision includes the eight first replies and their derivation.
The [staged check guide](../../../crates/search/tests/staged/principal_variation_search/README.md#reviewed-activation-at-571df96f)
records the five digests for the original activation.

| Original repository-root path | SHA-256 |
|---|---|
| `expectations/principal-variation-search/derive.py` | `008ce68431e01f80308d16b07f163224190a3c1a4538877f4f646bde074d68f2` |
| `expectations/searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `expectations/piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `expectations/piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |
| `expectations/principal-variation-search/narrow-windows.tsv` | `6c36272785d45d4743fc5e5605461840be98d884ed7bcf84345f53a23fdb85bd` |
| `expectations/principal-variation-search/nodes.tsv` | `366dfb5daa3715f02528640f7b2396fb15fc17794399ce895409239886da183a` |
| `expectations/principal-variation-search/plays.tsv` | `e34016d40edd859387b9f3e9730378a7f2a7533270563840e9bc7c01a3fdccc5` |
| `expectations/static-exchange-evaluation/exchange.py` | `3a40b90fd854a90630603f11185f9c28decab82d36f20bc9c9ccb57b717fc996` |
| `expectations/principal-variation-search/first_replies.py` | `f1488e763eac78f90774c74e9ed774e5619b6e843398d363e3c41d49cad76405` |
| `expectations/principal-variation-search/first-replies.tsv` | `e9fa2b2ec1a7e127802d8d4233032a259054b79e2320658668f3e9025e4256c8` |
| `expectations/principal-variation-search/tablebase.py` | `6c890c7ffdee62e8e494fc5f635dcb300809a73355e1d6028b9ca2de2995fe1c` |
| `test-data/syzygy/KRvK.rtbw` | `386fbde73308e49a4207836922c68b30b664e83c5a37f7fa37305a15cd16f2f1` (as in that folder's `SHA256SUMS`) |
| `test-data/syzygy/KRvK.rtbz` | `cab59f42e75c2a25da3939231850a79fa838593fff5c28d7772da92062ed965a` (the same) |
| `expectations/principal-variation-search/tablebase-bound.tsv` | `813f873fe1ed2a58903326914b295181e5086f11bf278c6a03c5df8dc572f46f` |
| `expectations/principal-variation-search/budgets.tsv` | `62d2b0956d85973e4853e7d8356e6f4a0557a10fdd4f7365ddd53f4ff9eb9ae6` |
| `expectations/principal-variation-search/observed.rs` | `3a50f592ceccb656a11b950347ee49a16e162b16303f40659624def00e60dd4d` |

### Digests after relocation

These files have path changes relative to `571df96f`. All other files
in the reviewed table retain their digests at the relocated paths.
The digest for [`observed.rs`](observed.rs) identifies the historical test
source. The [active test](../../../crates/search/src/tests/principal_variation_search/observed.rs)
has included `with_probe_timeout` since `1d70882a`. Keep that wrapper.

| Repository-root path | SHA-256 |
|---|---|
| `verification/expectations/searchmoves/reference.py` | `938850980faaf1ce9d75d8710fe00afaa5d53d6aeedb838a8c9cc936e00376b8` |
| `verification/expectations/piece-square-tables/pesto.py` | `d2e5d475df26bf245acef4f36d750c8ee472a81ec12f757bed049e54a683a50a` |
| `verification/expectations/principal-variation-search/tablebase.py` | `0d37139e4f87e5ecb496df13912ecf6f766cb341bc44da87611a4d9d9fd50cb4` |
| `verification/expectations/principal-variation-search/tablebase-bound.tsv` | `5d1783e99850b07c06352fd8fe58ff8867225207c3616f47c19d5190498076e7` |
| `verification/expectations/principal-variation-search/observed.rs` | `2c949df6b6b19d5eed832b8ca7fe7a1366ab8250161ffc54abe9ab6193ca0961` |

## The record

One record of what a search actually does, for tests only, shared by these
checks and by the checks of plain minimax paths that fisher-3zv7 stages
(D190 there). It lives in
[`crates/search/src/tests/observer.rs`](../../../crates/search/src/tests/observer.rs),
registered as `pub(super) mod observer;` in `tests.rs`, so any module under
`crate::tests` reaches it as `super::observer` (from
`tests::past_the_horizon`) or `crate::tests::observer`. Nothing is
exported from the crate. This ticket owns the record and how it is
filled; fisher-3zv7 owns checking paths against plain minimax, in its own
files.

Three hooks fill it, each a `#[cfg(test)]` statement in an unpinned
function of `crates/search/src/lib.rs`:

- `play_legal_move` calls `observer::played(from, movement, to)` after it
  plays a move: the move in full (from, to, promotion) and the positions
  before and after. It is the only place in `search` that turns a move
  into a position, so a move played outside `play_move` is recorded too.
- `search_move`, inside the closure it gives `play_move`, calls
  `observer::enter(position, ply, bounds, remaining, (nodes, tablebase_hits))`
  just before `search` and `observer::leave(attempt, &score, (nodes, tablebase_hits))`
  just after, with the same arguments `search` receives. Each pair is one
  attempt: one search of the position a move leads to.
- The test's interrupt callback is wrapped in `observer::asking(callback)`,
  which records each ask and whether it was refused.

Outside `observer::observe(root, || ...)` each hook costs one
thread-local check and records nothing. A guard clears the record when
`observe` returns or unwinds, and nesting is refused. `observe` returns
the closure's result and a `Record`:

- `plays: Vec<Play>`: for each successful play in order, `movement`,
  `from` (`Reached::Root`, `Reached::By(index of the play that led
  there)`, or `Reached::Elsewhere` when the position is not on the current
  variation), `depth` (plays from the root), `hash` of the position
  reached (for reading only; nothing is merged by it) and `attempt`, the
  innermost attempt open when it was played.
- `attempts: Vec<Attempt>`: `parent` (the enclosing attempt), `reached`
  (the play that led to its position), `ply`, `bounds`, `remaining`,
  `entry` and `exit` marks (plays, asks, refusals, nodes and tablebase
  hits so far) and `outcome` (`Score(s)`, `Interrupted` or `Tablebase`,
  the last when `search` returned before its moves because a tablebase
  answered).
- `events: Vec<Event>`: `Ask { refused }`, `Play(i)`, `Enter(i)` and
  `Leave(i)` in the order they happened, so each callback ask and play can
  be matched and each refusal placed.
- `asks`, `refusals` and `unbalanced` (a `leave` with no open attempt).
- `variation(play)`, `children(attempt)`, `moves_of(attempt)` and
  `asks_in(attempt)` read it.

`check_charges(record, nodes, asks)` is the accounting both tickets use:
every allowed ask is followed at once by a play and every play preceded at
once by an allowed ask; after a refusal only interrupted leaves follow;
in each attempt the plays, the nodes counted and the allowed asks agree;
no move is played twice from one place in one attempt; nothing is played
or searched from `Elsewhere`; and the totals agree with the search's
counts.

What the candidate of fisher-2a6.2 keeps so the record still observes the
same thing:

- every search of a position below the root, the second search included,
  goes through `search_move`'s call of `search`, bracketed by `enter` and
  `leave` with the arguments `search` receives;
- `play_legal_move` stays the only place a move becomes a position, and
  keeps its `played` call;
- the hooks keep their arguments and stay out of the pinned functions.

A candidate that needs any of these to change stops and raises it with the
coordinator and fisher-3zv7 first.

## Checks that read these values

[`crates/search/src/tests/principal_variation_search.rs`](../../../crates/search/src/tests/principal_variation_search.rs)
and its modules `fresh_state.rs`, `plays.rs`, `variation.rs`,
`shallow.rs`, `charges.rs`, `structure.rs`, `traces.rs` and
`tablebase_bound.rs` beside it, with the record of "The record", run on
main and pass there. Their tests search the
staged positions through `search` at ply 1, as a root search reaches them.

| Test | What would prove the candidate wrong |
|---|---|
| `the_staged_scores_agree_with_the_reference_of_these_tests` | A staged score differs from the plain minimax past the horizon in the tests of `search` (`Reference::PastTheHorizonWithCutoffsInside`). All 327 scores agree, so two references written apart give the same values. |
| `each_staged_score_lies_beside_bounds_one_point_apart` | For a staged score `s`, bounds `s - 1` and `s` give less than `s`, bounds `s` and `s + 1` give more than `s`, or the full window gives other than `s`. The three searches of a node run one after another on one memory, so only the first sees the state the test names (no table, an empty table, the table a search of its root one ply deeper left); the second and third see the entries the first left. The next test covers each state for each search. |
| `fresh_state::each_staged_score_lies_beside_bounds_one_point_apart_from_a_state_built_for_each_search` | The same three results, for each of the 1530 searches (170 nodes, three bounds, three states), each from a state built from nothing just before it and checked before the search: no table (no slot), an empty table (4096 empty slots), or the table a new `go` to one more ply from the node's root leaves, the same slot for slot (remaining depth and move) as the first time it was built for that root. On main the kept table holds an entry for 166 of the 170 nodes, so both cases occur; the test requires only that both do. |
| `each_staged_node_gives_its_score_and_inside_its_bounds_its_best_move` | A staged node's score differs, or, inside its bounds, its variation does not begin with the staged best move or does not replay to the score. With no table, an empty table and a table that hands the staged move first. It does not catch a variation taken from the first search of a move searched again: in `quiet-moves-improve` that search of Nd4 leaves the same reply, `h8g7`, as the second. |
| `variation::the_seed_answers_the_first_search_of_its_move_and_not_the_second` | The seed of `plays.tsv`, alone in a table, does not answer a probe between 117 and 118 with 116 and no move, or answers one between `-beta` and 118; or storing an entry for the node and for every position its moves lead to, as the node's search does, moves it from its slot. |
| `variation::a_move_searched_again_gives_the_variation_of_its_second_search` | With the seed, `quiet-moves-improve` does not give -116, its variation does not begin with Nd4 and replay to -116, or it is Nd4 alone. The replay refuses Nd4 alone (`principal variation expected 2 plies, got 1`), which is what a variation taken from the first search leaves when the table answers that search. |
| `every_move_played_asks_once_and_counts_one_node` | The interrupt check is asked a different number of times than nodes are counted, for a staged node or at root depths 1 to 4 with and without table entries. |
| `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | Stopped at any move of three staged nodes, the search gives a score, was asked a different number of times, or leaves the node's entry other than it was; or an entry it leaves for a position one or two plies below the node answers a probe in a way the exact score of that position contradicts (`sound` below). |
| `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` | Stopped at the `k`th ask in any of those three nodes, the search gives a score, was asked other than `k` times, or counted other than `k - 1` nodes: the refused move is counted. |
| `an_interrupt_at_any_move_of_depth_three_keeps_depth_two` | Stopped at any move of depth 3 from `4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6`, the depth finishes, its variation is not depth 2's, or the root entry is not depth 2's. |
| `a_restricted_root_stores_no_score_at_depths_three_and_four` | A root restricted to `c2c3` leaves an entry at depths 1 to 4. |
| `a_ranked_root_stores_no_score_at_depths_three_and_four` | A root ranked by the committed tables (`7k/4R3/5K2/8/8/8/8/8 w`) leaves an entry at depths 1 to 4. |
| `every_staged_trace_passes_its_check`, `the_trace_check_rejects_each_broken_trace` | `check_searches` refuses a staged trace, or accepts one of eight broken traces: the bounds kept, the second search dropped, a second search at `beta`, one from `alpha` instead of `L`, one a ply shallower, the tie left out, the move played again for the second search, a second search with no need. |
| `every_staged_node_is_searched_with_moves_from_its_position` | A staged search names a move that is not legal in its node. |
| `plays::the_staged_replies_agree_with_the_reference_of_these_tests` | The moves of `plays.tsv` are not those of `nodes.tsv`, in order, or a reply's score differs from the Rust reference's. All 1857 agree. |
| `plays::each_staged_kind_follows_from_the_staged_bounds_and_reply_scores` | A staged kind (`every`, `cutoff`, `open`) does not follow from the bounds in `nodes.tsv` and the reply scores, for any of the 97 searches; or a staged first reply is not the one capture that comes alone first in `capture_priority` (`move_order.rs`, unchanged by the technique), or one is missing where it should be staged. |
| `plays::every_staged_play_trace_passes_its_checks`, `plays::the_play_checks_reject_each_broken_trace` | `check_plays` or `check_charged` refuses a trace built from `plays.tsv`, with and without the seed, or accepts one of nine broken traces (below). |
| `charges::every_move_played_is_asked_about_and_counted_once` | For any staged node and table, `check_charges` refuses the record (below), or a completed search of a move leaves a score its bounds do not allow beside the move's staged score; or, stopped at the `k`th ask in any of three swept nodes, the search was asked other than `k` times. |
| `charges::the_seeded_search_charges_each_play_and_leaves_every_entry_true` | The seeded search of `quiet-moves-improve` (the table answers Nd4's first search with no move) breaks `check_charges`, including in the first search of Nd4, which plays nothing; or, stopped at each ask through the last play (114 on the retained search), it misses the refusal, gives a score, stores an entry for the unfinished node, or leaves an entry below the node that its exact score contradicts. |
| `charges::every_search_below_the_root_keeps_the_bounds_of_main_at_depths_one_and_two` | At root depths 1 and 2, from each of five starts (no table, 4096 empty slots, a table kept from depth 1 with either, a second `go` on the table a first `go` left), on the twelve roots of `shallow_roots`: `check_charges` refuses a depth, `check_structure` refuses it, any search is asked with bounds one point apart or asked again, a root move is searched other than once from `-i32::MAX`, or a depth-1 search has a search below its root moves. |
| `charges::the_record_places_every_play_on_its_variation_from_the_root` | A play of a depth-2 search does not replay from the root, along its recorded variation, to the position it was played from and its recorded depth. |
| `structure::the_structure_check_accepts_a_search_that_follows_the_rule`, `structure::the_structure_check_rejects_each_broken_search` | `check_structure` refuses a hand-written record of root depth 3 that follows the rule (with and without the tie allowance), or accepts one of eleven broken records ("Which broken records fail which checks"). |
| `plays::every_staged_record_passes_its_checks`, `plays::the_record_checks_reject_each_broken_record` | `check_each_search`, `check_charges` or the aggregate `check_plays` refuses a record built from `plays.tsv` with and without the seed, or one of five broken records is accepted by a check the table below says refuses it, or refused by one it says passes it. |
| `tablebase_bound::the_staged_tablebase_node_agrees_with_the_search_on_main` | On main, the witness of `tablebase-bound.tsv` does not hold: the node's moves or reply counts differ from the rules, the root score is not -19999, the node is not probed once before its first move, its first move is not searched from 19999 to `i32::MAX` from the node's side, a later move is searched other than once from 19999, or any move is searched with a different remaining depth from the staged one ply. |
| `observer::mechanism::*` (six) | The record keeps anything outside `observe`; survives a search that unwinds; places a move played from off the variation anywhere but `Elsewhere`; lets `check_charges` accept a play with no ask; merges two plays of one move; or records a search and its interrupt as other than one attempt with an `Interrupted` outcome. |
| `shallow::the_shallow_check_accepts_full_bounds_and_rejects_bounds_one_point_apart` | `check_full_bounds_below` refuses the bounds main uses below a node, or accepts a later move asked about with bounds one point apart; or `narrowed` miscounts them. |

The nine broken play traces, each with the check that refuses it:

| Broken trace | Refused with |
|---|---|
| The replies after Kf2 (`g1f2`) played, neither asked about nor counted | `111 moves played, 85 nodes counted` |
| The refused move counted | `9 moves played, 10 nodes counted, 10 asks` |
| The refused move played | `10 moves played, 9 nodes counted, 10 asks` |
| One more ask and count for Kf2's second search, with no play | `111 moves played, 112 nodes counted` |
| Kf2 played again for its second search | `13 moves played, staged 12` |
| Kf2 searched once: its replies played once | `below g1f2 (every,every), 13 replies played, staged from 26 to 26` |
| A reply of Kf2's second search left out and another played twice | `played 3 times, staged 2` |
| A second reply after the reply that cuts off `e1d1` | `below e1d1 (cutoff), 2 replies played, staged from 1 to 1` |
| The first search of Nd4, which the seed answers, played its replies | `below e2d4 (table,every), 24 replies played, staged from 12 to 12` |

### Each fails on a fault

Each fault was made alone in a throwaway copy of the base with this file
added, then undone, with `cargo test -q -p search --lib -- --exact
tests::principal_variation_search::<test>`.

| Fault | Test | First failure |
|---|---|---|
| A cutoff in `search` returns `beta - 1` | `each_staged_score_lies_beside_bounds_one_point_apart` | `capture-mates after d8e7 with no table: score 1398, between 1397 and 1398 gave Some(1397)` |
| `search` returns `alpha + 1` for a result at or below `alpha` | the same | `capture-mates after d8e7 with no table: score 1398, between 1398 and 1399 gave Some(1399)` |
| `search` remembers every result below the root as exact | the same | `capture-mates after d8e7 with a table kept from the root: score 1398, between 1397 and 1398 gave Some(1133)`; no table and the empty table pass |
| A later move entitled to a tie does not take the best move | `each_staged_node_gives_its_score_and_inside_its_bounds_its_best_move` | `tie-after-table-move with a table that hands its move first: variation starts with Some("e1e8"), not d1d8` |
| `play_move` asks the interrupt check only above ply 3 | `every_move_played_asks_once_and_counts_one_node` | `later-capture-mates with no table`: asked 24, counted 101 |
| An interrupted node remembers its best score so far | `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | `later-capture-mates refused at 1: score None, asked 1, entry at remaining depth Some(2), before None` |
| An interrupted depth of 3 or more finishes with the root moves searched | `an_interrupt_at_any_move_of_depth_three_keeps_depth_two` | `... at depth 3 refused at 119: finished true, asked 119, root entry at Some(3)` |
| A restricted root stores its score at depth 3 or more | `a_restricted_root_stores_no_score_at_depths_three_and_four` | `depth 3` |
| A ranked root stores its score at depth 3 or more | `a_ranked_root_stores_no_score_at_depths_three_and_four` | `depth 3` |
| `narrow-windows.tsv` stages 1399 for `capture-mates` after d8e7 | the agreement and the narrow bounds | both fail |
| `nodes.tsv` stages 328 for Bxa5 of `later-capture-mates` | the agreement | fails, listing both sets of scores |
| `nodes.tsv` names e1f8 for search 2 of `later-capture-mates` | `every_staged_node_is_searched_with_moves_from_its_position`, `every_staged_trace_passes_its_check` | `e1f8 is not legal in 3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1` |

The restricted and ranked faults store from depth 3 on, which the depth 1
checks on main (`table_entries::eligible_root_moves_do_not_leave_a_restricted_score_in_the_table`,
`syzygy::a_ranked_root_does_not_store_an_exact_transposition_score`) do
not reach.

These faults were made the same way, each alone, on a copy of `3576585d`
with the tests under development and the two records later saved in
`records.patch`. No test in this table reads either record.

| Fault | Test | Result |
|---|---|---|
| `search` at ply 1, entered with a table that has slots and no entry for its position, returns `beta` when its best score equals `alpha` | `each_staged_score_lies_beside_bounds_one_point_apart` | passes: the search below the score, made first on the same memory, leaves an entry for the node, so the search above it finds one; with no table there is no slot |
| the same | `fresh_state::each_staged_score_lies_beside_bounds_one_point_apart_from_a_state_built_for_each_search` | `capture-mates after d8e7 from EmptyTable: score 1398, above (1398, 1399) gave Some(1399)` |
| `play_move` counts the node before it asks the interrupt check | `every_move_played_asks_once_and_counts_one_node`, `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | both pass |
| the same | `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` | `later-capture-mates refused at 1: score None, asked 1, 1 nodes counted` |
| `plays.tsv` scores `h8g8` after `d8a5` one point higher | `plays::the_staged_replies_agree_with_the_reference_of_these_tests` | `later-capture-mates after d8a5`, listing both sets |
| `plays.tsv` stages `every,cutoff` for `g1f2` | `plays::each_staged_kind_follows_from_the_staged_bounds_and_reply_scores` | `quiet-moves-improve g1f2`: `["every", "every"]` |
| `plays.tsv` stages `a5d8` first after `e1e5` | the same | `later-capture-mates after e1e5: first reply staged Some("a5d8"), the capture order gives Some("a5e5")` |
| `plays.tsv` seeds 118 | `variation::the_seed_answers_the_first_search_of_its_move_and_not_the_second` | the probe between 117 and 118 gives `None` |

### Broken copies the record catches

Each fault below was made alone in a throwaway copy of this revision
(`copy`) and, for comparison, of d121ad3d with `records.patch` applied and
the `observed.rs` of that revision activated (`d121ad3d`), the previous
staging of this ticket. Run with `cargo test -q -p search --lib --
--exact tests::principal_variation_search::<test>`.

| Fault | Copy and test | Result |
|---|---|---|
| None (control) | `copy`, `charges::every_move_played_is_asked_about_and_counted_once` | passes |
| `search_move` calls `play_legal_move` once before `play_move`, outside it | `copy`, `charges::every_move_played_is_asked_about_and_counted_once` | `later-capture-mates with no table: play 0: played with no allowed ask right before it` |
| the same | `copy`, `every_move_played_asks_once_and_counts_one_node`, `an_interrupt_at_any_move_counts_no_node_for_the_refused_move`; `d121ad3d`, `every_move_played_asks_once_and_counts_one_node` | all pass: counts alone do not see a play that changes nothing the search returns |
| An interrupted search below ply 1 remembers its best score so far as exact | `copy`, `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | `later-capture-mates refused at 5: after d8a5 the table answers (-328, -327) with -634; the exact score is -327` |
| the same | `copy`, `charges::the_seeded_search_charges_each_play_and_leaves_every_entry_true` | `refused at 21: after g1f2 the table answers (121, 122) with -330; the exact score is 122` |
| the same | `d121ad3d`, `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | passes: it read only the node's own entry |
| Bounds one point apart at root depth 2 when the table has slots | `copy`, `charges::every_search_below_the_root_keeps_the_bounds_of_main_at_depths_one_and_two` | `3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1 at depth 2 from Fresh(4096): node 0 at ply 1: move 1: searched 1 times, first with (633, 634); the rule asks for (-2147483647, 634) once` |
| the same | `d121ad3d`, `observed::no_bounds_one_point_apart_at_root_depths_one_and_two` | passes: it searched with no table only |
| Bounds one point apart at root depth 2 when the table hands a move first | `copy`, the same test | `1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w - - 0 1 at depth 2 from SecondGo: ... first with (717, 718) ...` |
| the same | `d121ad3d`, the same | passes |
| Bounds one point apart at the root | `copy`, the same test | `3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1 at depth 1 from Fresh(0): root move 1 entered with (-346, -345), not from -i32::MAX` |
| the same | `d121ad3d`, the same | passes: it looked below ply 1 only |

### Faults checked during review

The coordinator made each fault separately in a disposable copy and ran
`cargo test --locked -p search --lib -- <test>`. For the first three
faults the named test passed at `8157afc7` and failed at `50592a0f`.
The last fault passed at `50592a0f` and failed when the reader checked
the remaining depth in both rows of the witness.

| Fault | Test | Failure |
|---|---|---|
| When a move at ply 1 is interrupted after an earlier move improved the score, store the best score so far as exact for the unfinished parent. Only the child after Nd4 was seeded. | `the_seeded_search_charges_each_play_and_leaves_every_entry_true` | `refused at 18: stored an entry for the unfinished parent` |
| At a node with a tablebase lower bound, give a move with legal index above zero no remaining plies while no move has improved the score or supplied a variation. | `the_staged_tablebase_node_agrees_with_the_search_on_main` | `search 3 below the tablebase probe` had 0 plies left. The staged depth is 1. |
| In `search_node_until`, refuse at `refuse_at.saturating_sub(1)`. | `the_seeded_search_charges_each_play_and_leaves_every_entry_true` | `refused at 2` with 1 ask instead of 2. |
| In a copy of `tablebase-bound.tsv`, change only the remaining depth of the `narrow` row from 1 to 0. | `the_staged_tablebase_node_agrees_with_the_search_on_main` | `depth below later moves` gave `Some(0)` against `Some(1)` for the first move. |

The refusal numbers belong to those runs. The candidate must also catch an
entry stored only when the seed answered the first search and the retry
was interrupted.

### Which broken records fail which checks

The record checks are shown on records written by hand, since main never
narrows. `plays::the_record_checks_reject_each_broken_record` builds each
broken record from `plays.tsv` and runs three checks on it: the check of
each search (`check_each_search`, which reads the plays between each
search's entry and exit), the charges (`check_charges`) and the aggregate
count of plays below each move (`check_plays`, the check of the previous
staging).

| Broken record | Each search | Charges | Aggregate plays |
|---|---|---|---|
| Kf2's first search plays `e8f8` in place of `e8a8`, its second `e8a8` in place of `e8f8` | `search 1 of g1f2: (every) played ...` | `played twice from one place in one search` | passes: every reply is played twice in all |
| The first search of Nd4, which the seed answers, asks the callback | `search 1 of e2d4: (table) played [], 1 asks, 0 nodes` | `an allowed ask with no play after it` | passes |
| Kf2 played again for its second search, charged each time | `moves played ...` | `played twice from one place in one search` | `13 moves played, staged 12` |
| A second reply after the reply that cuts off `e1d1` | `of e1d1: (cutoff) played ...` | passes: the reply is asked and counted | `below e1d1 (cutoff), 2 replies played, staged from 1 to 1` |
| After a refusal, the refused move played anyway with no charge | `moves played ["e5d6", "g1f2"]` | `played with no allowed ask right before it` | `2 moves played, staged 12` |

What this shows about checks that look at less:

- A replay that is charged each time (asked, counted, played) keeps plays,
  asks and nodes equal, so the count check of main
  (`every_move_played_asks_once_and_counts_one_node`) passes it. The
  charges refuse it because no move is played twice from one place in one
  search.
- A refused move played with no charge leaves the ask count and the node
  count as they should be; a check that compares only those counts
  passes it.
- Leaving out the second search keeps the score of `later-capture-mates`:
  its later move Rxe8 mates at once, so the first search already returns
  the mate score. Only the checks of each search and of structure catch
  that copy, not the score checks.

`structure::the_structure_check_rejects_each_broken_search` runs
`check_structure` on a hand-written record of root depth 3 with two root
moves, a node at ply 1 whose later move is searched again, and nodes at
ply 2, one ply before quiescence search, whose later moves are asked about
with bounds one point apart (one with no room for them):

| Broken record | Refused with |
|---|---|
| F1: no bounds one point apart with one ply left | `the rule asks first for (9, 10)` |
| F2: bounds one point apart only at ply 1 | `the rule asks first for (9, 10)` |
| F3: bounds one point apart at the root | `not from -i32::MAX` |
| The second search left out | `no second search followed` |
| A second search after a result at or below `L` | `and a second search followed` |
| The second search between the node's own bounds | `the rule asks for (-2147483647, -10)` |
| The second search a ply shallower | `another remaining depth` |
| The narrow search asked from the node's lower bound alone, not the best so far | `is not one of [10, 9]` |
| The first move asked about with bounds one point apart | `the first move entered with (14, 15)` |
| A move searched after a result at or above `beta` | `reached beta and the node went on` |
| A second search after an interrupted narrow search | `searched again after an interrupt` |

The same record with the tie allowance (`L - 1`) passes.

## Checks on main that already cover the rest

These existing checks bear on the candidate. Staging changes none of
them, and does not claim each passes unchanged on a candidate:

- Every finished score against plain minimax:
  `past_the_horizon::moved::every_moved_check_passes_on_the_small_corpus`
  (depths 1 to 6: 17 cases at depth 1, 17 at 2, 14 at 3, three at 4,
  three at 5 and two at 6, counted by listing `small_corpus()` at
  3576585d; settings 1, 2, 3 and 255, every reported variation). Its node
  bound, that the search plays no more moves than plain minimax, can be
  exceeded by a correct second search. The owner has approved changing
  that check (distinct paths in plain minimax, exact charges, every replay
  verified), which the coordinator stages under its own ticket; this
  staging leaves the check and its guard as they are and does not require
  the old bound to pass on a candidate.
- The corpus with tables in `table_positions/with_table.rs`:
  `the_corpus_from_an_empty_table_past_the_horizon`,
  `the_corpus_from_a_table_filled_two_plies_before_past_the_horizon`,
  `the_corpus_from_a_table_a_deeper_search_filled_past_the_horizon`,
  `every_reported_variation_with_a_table_past_the_horizon`,
  `the_window_edges_past_the_horizon` and
  `an_interrupted_search_leaves_no_entry_for_its_position_past_the_horizon`.
- Interrupt checks asked once per node over seeded sequences:
  `table_positions::with_scores::sequence::a_seeded_sequence_of_searches_below_the_root_past_the_horizon`
  and `a_seeded_sequence_of_gos_at_the_root_past_the_horizon`.
- Ties at the root: `table_positions::the_root_positions_tie_across_the_last_requested_place`
  and `past_the_horizon::moved::ties_keep_the_previous_best_then_follow_legal_order_past_the_horizon`.
- The tablebase at depths 1 to 4: `syzygy::options::the_search_gives_every_staged_score_under_the_options`,
  `syzygy::options::the_search_gives_the_robust_scores_with_remembered_entries_under_the_tables`
  and `syzygy::past_the_horizon::every_staged_variation_replays_past_the_horizon`.
- D181: [`uci/go-mate/interrupted-depth.uci`](../go-mate/sessions/interrupted-depth.uci)
  line 45 (`bestmove c6b7`), run by `go_mate_interrupted_depth` in
  `crates/fisher/tests/transcripts.rs`, and
  `go_infinite_mate_never_starts_depth_two` in
  `crates/deepening/src/tests/mate.rs`.
- Below root depth 3: [`uci/searchmoves/one-eligible-move.uci`](../searchmoves/sessions/one-eligible-move.uci)
  lines 31 (`nodes 22`, `c2c3`) and 37 (`nodes 8`, `a7b8`), run by
  `searchmoves_one_eligible_move`. Both horizons are quiet, so bounds one
  point apart at depth 2 would leave both counts as they are; they cannot
  show the technique is off there.
  `charges::every_search_below_the_root_keeps_the_bounds_of_main_at_depths_one_and_two`
  observes it directly, on these two roots and the ten tactical roots of
  `narrow-windows.tsv`.

The tree is meant to change (D182), so the bench totals change too:
`crates/bench/tests/signature.rs` (606513 and its ceiling) and
`an_empty_directory_leaves_the_bench_at_606513_nodes` in
`crates/deepening/src/tests/syzygy.rs`. The coordinator takes them up
with the owner; nothing here touches them.

## Activation

Fisher-qda.3 activated the check by applying the staged patch and registering
the copied module following the [first-reply activation guide](../../../crates/search/tests/staged/principal_variation_search/README.md#activation).
The active reader uses `first-replies.tsv` at the eight approved sites.
Both TSVs retain the staged bytes. The active `observed.rs` keeps its
probe timeout wrapper.

### Original activation for fisher-2a6.2

At `7227b198`, the candidate copied the staged `observed.rs` unchanged
and registered it with `mod observed;` in `principal_variation_search.rs`.
To verify that historical comparison, run these commands from the
repository root. Both paths at that revision identify the same Git blob.

```sh
git rev-parse 7227b198:expectations/principal-variation-search/observed.rs
git rev-parse 7227b198:crates/search/src/tests/principal_variation_search/observed.rs
```

The following checks and results describe that original activation.

| Test | What would prove the candidate wrong |
|---|---|
| `each_staged_node_searches_its_moves_as_the_rule_says` | A search of a staged node's moves differs from `nodes.tsv` in move, order, bounds or remaining depth, or `check_node_search` (the charges, and every completed child sound beside its staged score) refuses it. |
| `an_interrupt_inside_a_second_search_leaves_no_score_and_every_entry_true` | Stopped at the first ask inside each qualifying second search (at least three refusals), the search gives a score, was asked other than the refused number of times, changes the node's entry, the refusal is not inside the second search of its move, or an entry one or two plies below the node answers a probe its exact score contradicts. This catches a retry that, interrupted, stores the first search's bound as exact, without requiring any particular wrong bound. |
| `each_staged_node_plays_what_the_rule_says_in_each_search` | The aggregate plays differ from `plays.tsv`, or a single search plays other than its kind allows: `every` plays each reply once, `cutoff` exactly one (the staged first, where staged), `open` at least one and none twice, `table` nothing, with no ask and no node. Nothing is played or asked between two searches of one move. |
| `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation` | With the seed, Nd4 is not searched twice with the staged bounds, its first search plays or asks anything, the charges fail, or the score and variation are not -116 and a replay of it. |
| `bounds_one_point_apart_from_root_depth_three` | At depth 3 no move below a node at ply 1 is entered with bounds one point apart below the node's upper bound. |
| `every_node_below_the_root_follows_the_rule_at_depths_three_and_four` | On the twelve roots of `shallow_roots`, at depths 1 to 4, from each of the five starts: `check_charges` or `check_structure` refuses a depth; or, over all roots and starts at depth 3 or 4, bounds one point apart are not seen at exactly the parent plies 1 to depth - 1 (the last one before quiescence search included), no node with one ply left narrows, no move is searched again, or no narrow search settles a move by itself. At depths 1 and 2 nothing is narrowed or searched again. No node is raised by a tablebase on these roots (`probed` is 0), so the check skips none. |
| `a_node_raised_by_a_tablebase_asks_from_its_raised_bound` | For `tablebase-bound.tsv`: the first move is not searched once from 19999 to `i32::MAX`, a later move is not searched once from 19999 to 20000 (from the node's side), there are not 14 later moves, or any move is searched again. |

For the interruption test, `inside_second_searches` picks one ask per
qualifying retry. It picks `seen.nodes + 1` when that falls before the
next move's search or the end of the node's search. The separate seeded
test, `the_seeded_search_charges_each_play_and_leaves_every_entry_true`,
refuses each ask in turn through the last play.

`check_structure` takes the root depth as the ply plus the remaining depth
of each search (exact while the main search neither extends nor reduces).
It reads, for each node with moves left: whether the node narrows
(`ply + remaining >= 3`); that every child search is at `remaining - 1`;
that the first move is searched once between the node's bounds; and, for
each later move, `L` from the node's lower bound and best result so far
(`L` or `L - 1`, the tie allowance), a narrow search `(L, L + 1)` when
there is room, a second search `(L, beta)` at the same depth exactly when
`L < r < beta`, none after an interrupt, and nothing after a result at or
above `beta`. Root moves are searched once each from `-i32::MAX`. A node
whose first child already saw a tablebase hit is counted as probed and
left to the witness of `tablebase-bound.tsv`.

On main (this revision with `observed.rs` activated), all seven fail as
they should, since main never narrows:

| Test | First failure |
|---|---|
| `each_staged_node_searches_its_moves_as_the_rule_says` | `no table: later-capture-mates: search 2 entered e1e8 with (-2147483647, -327) ... the rule asks for narrow e1e8 with (-328, -327)` |
| `an_interrupt_inside_a_second_search_leaves_no_score_and_every_entry_true` | `0 interrupts inside a second search` |
| `each_staged_node_plays_what_the_rule_says_in_each_search` | `e1e8 searched 1 times, staged 2` |
| `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation` | `search 2 entered g1f2 with (-2147483647, 251) ... (250, 251)` |
| `bounds_one_point_apart_from_root_depth_three` | `no bounds one point apart at depth 3` |
| `every_node_below_the_root_follows_the_rule_at_depths_three_and_four` | `3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1 at depth 3 from Fresh(0): node 0 at ply 1: move 1: entered with (-2147483647, 641); the rule asks first for (640, 641)` |
| `a_node_raised_by_a_tablebase_asks_from_its_raised_bound` | `a1a2 left [(19999, 2147483647)] right [(19999, 20000)]` |

`cargo clippy -p search --all-targets -- -D warnings` passes with it
activated. It was then taken out again.

## Proofs owed on the candidate

Before the candidate's checks count, its pull request records each of
these as a broken copy of the candidate, made alone, with the command and
the failure. Main cannot show them: each needs a search that asks with
bounds one point apart. The hand-written records above show only that the
checks refuse such searches when they occur.

| Broken copy | Expected to fail |
|---|---|
| F1: no bounds one point apart with one ply left | `every_node_below_the_root_follows_the_rule_at_depths_three_and_four` |
| F2: bounds one point apart only at ply 1 | the same |
| F3: bounds one point apart at the root | the same, and `charges::every_search_below_the_root_keeps_the_bounds_of_main_at_depths_one_and_two` |
| Bounds one point apart at root depth 3 only with a table of 4096 slots, or only with none | the same depths test (it runs both) |
| No second search | `each_staged_node_searches_its_moves_as_the_rule_says` (`again e1e8`), `each_staged_node_plays_what_the_rule_says_in_each_search` and the depths test. The score of `later-capture-mates` may stay right (Rxe8 mates at once). |
| A second search at or above `beta`, from `alpha` rather than `L`, from `L + 1`, or a ply shallower | `each_staged_node_searches_its_moves_as_the_rule_says` and the depths test |
| The tie allowance left out of `L` | `each_staged_node_searches_its_moves_as_the_rule_says` on `tie-after-table-move` (`narrow d1d8`) |
| A later move asked from the node's incoming lower bound alone, or with the tablebase-raised bound dropped from both the lower bound and the best score | `a_node_raised_by_a_tablebase_asks_from_its_raised_bound` |
| `window.0.max(best.score)` in place of `alpha.max(best.score)` | nothing: equivalent ("tablebase-bound.tsv"); no check is required to fail |
| Kf2's first search plays `e8f8` for `e8a8` and its second the reverse | `each_staged_node_plays_what_the_rule_says_in_each_search` and the charges |
| The move played again for its second search | the same, and `check_node_search` |
| A spurious ask in the first search of Nd4, which the seed answers | `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation` and `charges::the_seeded_search_charges_each_play_and_leaves_every_entry_true` |
| A refused move counted or played; a play outside `play_move` | `charges::every_move_played_is_asked_about_and_counted_once` and `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` |
| The variation taken from the first search between `L` and `L + 1` | `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation` and `variation::a_move_searched_again_gives_the_variation_of_its_second_search` |
| An entry remembered from a search between `L` and `L + 1` as exact | `each_staged_score_lies_beside_bounds_one_point_apart` with the kept table, the `fresh_state` test, and `check_entries_below` where a stored answer contradicts a staged score |
| An interrupted second search that stores the first search's bound as an exact score | `an_interrupt_inside_a_second_search_leaves_no_score_and_every_entry_true` |
| The two broken copies of fisher-6fu for D181 | `go_mate_interrupted_depth` and `go_infinite_mate_never_starts_depth_two` |

The candidate also records, for each test above and in `budgets.tsv`,
the nodes it asks for on the correct candidate against the budget. If a
test of these fails on the correct candidate, or a budget is exceeded,
report it with the counts. Neither these files nor a budget changes to
let the candidate pass.

### Mutation proofs

The hooks sit in `search_move` and `play_legal_move`, which no pinned
digest of `.cargo/mutation-gate.json` covers, and
`scripts/checks/check-mutants --check-proofs` passes on this revision ("Checked 2
reviewed mutants and 3 proof dependencies"). The candidate changes
`search`, a proof dependency of the reviewed `BestReply::wins_tie` mutant,
so its pull request runs `--check-proofs`, re-argues that mutant's premise
(every stored order comes from an earlier iteration) for a search that may
search a move twice, and updates the digests with a `Guard-Change:` line.

## Limits

- The scores rest on `searchmoves/reference.py`; the Rust reference of
  the tests agrees with all 327 node and move scores and all 1857 reply
  scores, but both apply the same decisions, so a decision misread in
  both would not show.
- The tablebase witness is one node. `check_structure` skips nodes a
  tablebase raised and leaves them to it.
- The general structure check accepts either lower bound when a tie
  could matter. The staged tie case fixes the exact bound. For the
  small corpus, fisher-3zv7 (D190) must reconstruct the move order and
  tie entitlement independently from the position and recorded plays
  and results. Each retry must use the exact bound for that move.
- The structure check reads the root depth as ply plus remaining depth.
  A candidate that extends or reduces changes that, and these checks with
  it.
- A move drawn by rule is played and counted but not searched, so it has
  no attempt; the check scores it 0.
- The depths test requires bounds one point apart at every parent ply,
  second searches and settled narrow searches somewhere among its roots.
  These hold on the staged nodes by the rule, but that the twelve roots
  reach every one at depths 3 and 4 is shown first on the candidate.
- The traces need certain results, so they use moves that checkmate at
  once or lead to scores the bounds cannot hide. They cover the kinds of
  search the rule names, not every move order a real search meets; the
  corpus checks above cover the rest through scores and variations.
- `plays.tsv` fixes the plays one ply below each move only where they are
  certain (`every`, `cutoff`); for `open` searches it fixes only a range,
  and it fixes nothing further below, where the count depends on the
  order. The first reply is fixed only where one capture comes alone
  first.
- The budgets were counted on main. A second search adds work main does
  not do, and nothing bounds it at twice the first search; whether each
  budget holds is shown on the candidate.
- The record's `hash` is for reading. A position is placed by comparing
  whole positions along the current variation, so two positions with one
  hash stay apart, but a position reached twice on one variation is
  placed at the later one.
- No staged position can repeat inside its depth, so the draw history of
  a second search is covered by the corpus and sequence checks above, not
  here.

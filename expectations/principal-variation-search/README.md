# Principal variation search

Staged on 2026-12-13 by fisher-2a6.1 for fisher-2a6.2, under the rule the
grilling of fisher-2a6 recorded (fisher-r6y D35, D38, D73, D145, D181, D182,
D184 and D185). The author implements neither fisher-2a6.2 nor fisher-2a6.4
and has run or read no implementation of principal variation search. The
base is `9e7dad8a6a02876fce514dec05a507627d4671d0`.

Every score here comes from python-chess 1.11.2 (Python 3.9.6) through
[`../searchmoves/reference.py`](../searchmoves/reference.py) with
`--past-the-horizon` and `--evaluation=tables`: plain minimax with nothing
pruned (D35, rule 7 of fisher-2aj), the rules past the horizon of D141 to
D143 and D151, the draws by rule of D119 and PeSTO's evaluation (D162).
The windows each search must use come from the rule below, applied by hand
in [`derive.py`](derive.py) to those scores. Nothing here came from
fisher's search.

| File | What it holds |
|---|---|
| [`derive.py`](derive.py) | Writes both value files. `--check` exits 1 if either differs from what it writes. |
| [`narrow-windows.tsv`](narrow-windows.tsv) | 170 nodes, each reached by one move from one of ten roots, with its score from its side to move at a remaining depth of 2 or 3, entered one ply below a root. |
| [`nodes.tsv`](nodes.tsv) | Seven nodes, with every move's score and the searches the rule makes of their moves, in order, with their bounds. |

## Reproduce

From this directory, with python-chess 1.11.2:

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I derive.py --check   # both files unchanged; about 35 s
```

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
lines 1395 to 1425, steps 19 and 20) searches a later move with bounds one
point apart and again with the full bounds when the result lies above
alpha and below beta. Fisher keeps its own root loop and ranking, searches
again at the same remaining depth with no reduction, and never searches
again at beta. Nothing here attributes a threshold of fisher's to
Stockfish.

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

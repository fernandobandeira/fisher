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
The windows each search must use, and what each search must play one ply
below a move, come from the rule below, applied by hand in
[`derive.py`](derive.py) to those scores. No expected value here came from
fisher's search. Only the node budgets of [`budgets.tsv`](budgets.tsv) were
counted on fisher's search on main, as the budgets of the existing tests
were: they bound the work of a test and decide no result.

| File | What it holds |
|---|---|
| [`derive.py`](derive.py) | Writes the three value files. `--check` exits 1 if any differs from what it writes. |
| [`narrow-windows.tsv`](narrow-windows.tsv) | 170 nodes, each reached by one move from one of ten roots, with its score from its side to move at a remaining depth of 2 or 3, entered one ply below a root. |
| [`nodes.tsv`](nodes.tsv) | Seven nodes, with every move's score and the searches the rule makes of their moves, in order, with their bounds. |
| [`plays.tsv`](plays.tsv) | For each move of the seven nodes, what each of its searches must play one ply below it, every reply's score, and the table entry that answers the first search of one move and not its second. |
| [`budgets.tsv`](budgets.tsv) | The node budget of each new test, counted on main for the calls the test makes. |

## Reproduce

From this directory, with python-chess 1.11.2:

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I derive.py --check   # three files unchanged; about 40 s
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

## budgets.tsv

`measured_budget` allows four times what it is given, as for every test of
`search`. Each budget was counted on main at
`3576585d156f4bae11c2559ea4a4be50ec283d8d` (search unchanged from the
base) in a throwaway copy with the two test records of "Activation"
added, by counting every ask of the interrupt callback in the calls the
test makes. The records count nothing. No budget came from any search that
asks with bounds one point apart.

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
- The others are the counts of every call of the test on main.

A second search adds work the counts on main do not hold, and nothing
bounds that work at twice the first search. Whether each budget holds for
the candidate is shown first on the candidate ("Proofs owed on the
candidate").

## Digests

SHA-256 of the inputs and outputs of the values, at the commit that staged
them:

| File | SHA-256 |
|---|---|
| `derive.py` | `d9129afe16af883a0a445a6dc7335118ca55265a85b9027dc4929357561be198` |
| `../searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `../piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `../piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |
| `narrow-windows.tsv` | `6c36272785d45d4743fc5e5605461840be98d884ed7bcf84345f53a23fdb85bd` |
| `nodes.tsv` | `366dfb5daa3715f02528640f7b2396fb15fc17794399ce895409239886da183a` |
| `plays.tsv` | `e34016d40edd859387b9f3e9730378a7f2a7533270563840e9bc7c01a3fdccc5` |
| `budgets.tsv` | `ea45d61a42f79821c7ca5e6091e6aa4270feca645da26b09fb5900eee76cf8df` |

## Checks that read these values

[`crates/search/src/tests/principal_variation_search.rs`](../../crates/search/src/tests/principal_variation_search.rs)
and its modules `fresh_state.rs`, `plays.rs`, `variation.rs` and
`shallow.rs` beside it run on main and pass there. Their tests search the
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
| `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | Stopped at any move of three staged nodes, the search gives a score, was asked a different number of times, or leaves the node's entry other than it was. |
| `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` | Stopped at the `k`th ask in any of those three nodes, the search gives a score, was asked other than `k` times, or counted other than `k - 1` nodes: the refused move is counted. |
| `an_interrupt_at_any_move_of_depth_three_keeps_depth_two` | Stopped at any move of depth 3 from `4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6`, the depth finishes, its variation is not depth 2's, or the root entry is not depth 2's. |
| `a_restricted_root_stores_no_score_at_depths_three_and_four` | A root restricted to `c2c3` leaves an entry at depths 1 to 4. |
| `a_ranked_root_stores_no_score_at_depths_three_and_four` | A root ranked by the committed tables (`7k/4R3/5K2/8/8/8/8/8 w`) leaves an entry at depths 1 to 4. |
| `every_staged_trace_passes_its_check`, `the_trace_check_rejects_each_broken_trace` | `check_searches` refuses a staged trace, or accepts one of eight broken traces: the bounds kept, the second search dropped, a second search at `beta`, one from `alpha` instead of `L`, one a ply shallower, the tie left out, the move played again for the second search, a second search with no need. |
| `every_staged_node_is_searched_with_moves_from_its_position` | A staged search names a move that is not legal in its node. |
| `plays::the_staged_replies_agree_with_the_reference_of_these_tests` | The moves of `plays.tsv` are not those of `nodes.tsv`, in order, or a reply's score differs from the Rust reference's. All 1857 agree. |
| `plays::each_staged_kind_follows_from_the_staged_bounds_and_reply_scores` | A staged kind (`every`, `cutoff`, `open`) does not follow from the bounds in `nodes.tsv` and the reply scores, for any of the 97 searches; or a staged first reply is not the one capture that comes alone first in `capture_priority` (`move_order.rs`, unchanged by the technique), or one is missing where it should be staged. |
| `plays::every_staged_play_trace_passes_its_checks`, `plays::the_play_checks_reject_each_broken_trace` | `check_plays` or `check_charged` refuses a trace built from `plays.tsv`, with and without the seed, or accepts one of nine broken traces (below). |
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

These faults were made the same way, each alone, on 3576585d with the
files of this revision and `records.patch` added (the records count
nothing, and no test in this table reads them):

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

Faults that need the records of "Activation" are listed there.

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
- D181: [`uci/go-mate/interrupted-depth.uci`](../uci/go-mate/interrupted-depth.uci)
  line 45 (`bestmove c6b7`), run by `go_mate_interrupted_depth` in
  `crates/fisher/tests/transcripts.rs`, and
  `go_infinite_mate_never_starts_depth_two` in
  `crates/deepening/src/tests/mate.rs`.
- Below root depth 3: [`uci/searchmoves/one-eligible-move.uci`](../uci/searchmoves/one-eligible-move.uci)
  lines 31 (`nodes 22`, `c2c3`) and 37 (`nodes 8`, `a7b8`), run by
  `searchmoves_one_eligible_move`. Both horizons are quiet, so bounds one
  point apart at depth 2 would leave both counts as they are; they cannot
  show the technique is off there. `no_bounds_one_point_apart_at_root_depths_one_and_two`
  below observes it directly, on these two roots and the ten tactical
  roots of `narrow-windows.tsv`.

The tree is meant to change (D182), so the bench totals change too:
`crates/bench/tests/signature.rs` (606513 and its ceiling) and
`an_empty_directory_leaves_the_bench_at_606513_nodes` in
`crates/deepening/src/tests/syzygy.rs`. The coordinator takes them up
with the owner; nothing here touches them.

## Activation

[`observed.rs`](observed.rs) reads two records the candidate keeps for
tests only. Main keeps neither, so the file is not compiled until the
candidate, before it changes the search:

1. Applies [`records.patch`](records.patch) to `crates/search/src/lib.rs`
   at the base (`git apply expectations/principal-variation-search/records.patch`).
   It adds, under `#[cfg(test)]` and to nothing exported:
   - `type Searched = (u8, u64, (i32, i32), usize, u64);` and the field
     `searched: Vec<Searched>` of `SearchProgress`, pushed as the first
     statement of `search`: the ply, the position hash, the bounds, the
     remaining depth (`variations.len()`) and `progress.nodes`;
   - the field `played: Vec<(u8, u64)>` of `SearchProgress`, pushed in
     `play_move` right after `play_legal_move` and before the draw checks:
     the ply and hash of the position the move leads to. Every move the
     search plays goes through `play_move`, inside the depth and past the
     horizon, so this records every play apart from the count and the
     interrupt callback.
2. Moves `observed.rs` unchanged to
   `crates/search/src/tests/principal_variation_search/observed.rs`.
3. Adds `mod observed;` beside the other modules of
   `crates/search/src/tests/principal_variation_search.rs`.

Then `observed.rs` checks:

| Test | What would prove the candidate wrong |
|---|---|
| `each_staged_node_searches_its_moves_as_the_rule_says` | A search of a staged node's moves differs from `nodes.tsv` in move, order, bounds or remaining depth, or the node asks and counts differently. |
| `an_interrupt_inside_a_second_search_leaves_no_score_and_no_entry` | Stopped at the first move played inside each second search that plays one (at least three), the search gives a score, asks other than the refused number of times, or changes the node's entry. |
| `every_move_played_is_asked_about_and_counted_once` | For any staged node and table, the moves played differ in number from the nodes counted or the asks; or, stopped at the `k`th ask in any of the three swept nodes, other than `k - 1` moves were played and counted. |
| `each_staged_node_plays_what_the_rule_says` | The node's moves are not each played once in the staged order, or below a move the plays differ from `plays.tsv`: every reply the staged number of times, the first reply alone, or a count outside the staged range. |
| `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation` | With the seed, Nd4 is not searched twice with the staged bounds, something is played between the start of its first search and the start of its second, its replies are not each played once, or the score and variation are not -116 and a replay of it. The first search played nothing, so a variation of more than Nd4 can only come from the second. |
| `no_bounds_one_point_apart_at_root_depths_one_and_two` | At depth 1 a search starts below ply 1; or at depth 2 a move below a node at ply 1 is entered with a lower bound other than the node's upper bound, from the other side. At least one later move where the rule would narrow at a greater depth must be seen. Roots: the ten of `narrow-windows.tsv`, the starting position restricted to `c2c3` and `3N4/KP6/8/1p6/8/8/8/4k3 w` restricted to `a7b8`. |
| `bounds_one_point_apart_from_root_depth_three` | At depth 3 no move below a node at ply 1 on those roots is entered with bounds one point apart below the node's upper bound. |

`observed.rs` calls `search` at ply 1 with a remaining depth of 2 or 3,
which a root search of depth 3 or 4 reaches, and `search_root_moves`
directly with depths 1, 2 and 3. The candidate takes the root depth as
the ply plus the remaining depth below the root (exact while the main
search neither extends nor reduces) and the depth argument at the root.
If it reads the root depth some other way, these calls must still see
those depths.

With the records on main (3576585d plus `records.patch`, with this
revision's files), as they should:

- pass: `every_move_played_is_asked_about_and_counted_once` (18455 nodes
  asked) and `no_bounds_one_point_apart_at_root_depths_one_and_two` (1471);
- fail, since main makes no second search and never narrows:
  `each_staged_node_searches_its_moves_as_the_rule_says` (`no table:
  later-capture-mates: search 2 entered e1e8 with (-2147483647, -327) and
  1 plies left; the rule asks for narrow e1e8 with (-328, -327) and 1
  plies left`), `an_interrupt_inside_a_second_search_leaves_no_score_and_no_entry`
  (`0 interrupts inside a second search`), `each_staged_node_plays_what_the_rule_says`
  (`no table: quiet-moves-improve: below g1f2 (every,every), 13 replies
  played, staged from 26 to 26`), `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation`
  (`quiet-moves-improve: search 2 entered g1f2 with (-2147483647, 251)
  ...`) and `bounds_one_point_apart_from_root_depth_three` (`no bounds one
  point apart at depth 3`).

`cargo clippy -p search --all-targets -- -D warnings` passes on that copy.
Each of these faults, made alone on that copy, passes the checks that run
on main and fails the record check (`cargo test -q -p search --lib --
--exact tests::principal_variation_search::<test>`):

| Fault | Passes | Fails |
|---|---|---|
| Below Kf2 of `quiet-moves-improve`, moves played with neither an ask nor a count | `every_move_played_asks_once_and_counts_one_node`, `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node` | `observed::every_move_played_is_asked_about_and_counted_once`: `quiet-moves-improve with no table: 114 moves played, 97 nodes counted, 97 asks` |
| One more ask and count when Kf2 is searched, with no play | `every_move_played_asks_once_and_counts_one_node` | the same: `114 moves played, 115 nodes counted, 115 asks` |
| `play_move` counts the node before it asks | `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node`, `every_move_played_asks_once_and_counts_one_node` | the same: `later-capture-mates: 0 moves played, 1 nodes counted, 1 asks, refused at Some(1)`; and `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` |
| `play_move` plays the move before it asks | `an_interrupt_at_any_move_leaves_no_score_and_no_entry_for_the_node`, `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` | the same: `later-capture-mates: 1 moves played, 0 nodes counted, 1 asks, refused at Some(1)` |

## Proofs owed on the candidate

Before the candidate's checks count, its pull request records each of
these as a broken copy of the candidate, made alone, with the command and
the failure. Main cannot show them: each needs a search that asks with
bounds one point apart.

| Broken copy | Expected to fail |
|---|---|
| No second search | `each_staged_node_searches_its_moves_as_the_rule_says` (`again e1e8`), `each_staged_node_plays_what_the_rule_says` (`below g1f2 (every,every), 13 replies played`) and the score check for `later-capture-mates` |
| A second search at or above `beta` | `each_staged_node_searches_its_moves_as_the_rule_says` on `cutoff-at-beta` and `cutoff-above-beta` |
| A second search from `alpha` rather than `L`, or from `L + 1` | the same, on `quiet-moves-improve` |
| A second search one ply shallower | the same (`again g1f2`) |
| The tie allowance left out of `L` | the same, on `tie-after-table-move` (`narrow d1d8`) |
| The move played again for its second search | `each_staged_node_plays_what_the_rule_says` (`13 moves played, staged 12`) and `every_move_played_is_asked_about_and_counted_once` |
| A second search that asks and counts the move again without playing it | `every_move_played_is_asked_about_and_counted_once` (more nodes than moves played) |
| Replies inside a second search played with no ask or no count | the same (more moves played than nodes) |
| A refused move counted or played | `an_interrupt_at_any_move_counts_no_node_for_the_refused_move` and `every_move_played_is_asked_about_and_counted_once` |
| The variation taken from the first search between `L` and `L + 1` | `the_second_search_of_a_move_the_table_answers_first_supplies_its_variation` and `variation::a_move_searched_again_gives_the_variation_of_its_second_search` (`principal variation expected 2 plies, got 1`). Not `each_staged_node_gives_its_score_and_inside_its_bounds_its_best_move`: there the first search of Nd4 leaves the same `h8g7` as the second, so that check passes this copy. |
| An entry remembered from a search between `L` and `L + 1` as exact | `each_staged_score_lies_beside_bounds_one_point_apart` with the kept table, and the `fresh_state` test |
| An interrupt inside a second search that keeps a score or an entry | `an_interrupt_inside_a_second_search_leaves_no_score_and_no_entry` |
| Bounds one point apart at root depth 2 | `no_bounds_one_point_apart_at_root_depths_one_and_two`. `searchmoves_one_eligible_move` (`nodes 22`, `nodes 8`) may pass this copy: both horizons are quiet. |
| No bounds one point apart at root depth 3 | `bounds_one_point_apart_from_root_depth_three` |
| The two broken copies of fisher-6fu for D181 | `go_mate_interrupted_depth` and `go_infinite_mate_never_starts_depth_two` |

The candidate also records, for each test above and in `budgets.tsv`,
the nodes it asks for on the correct candidate against the budget. If a
test of these fails on the correct candidate, or a budget is exceeded,
report it with the counts. Neither these files nor a budget changes to
let the candidate pass.

## Limits

- The scores rest on `searchmoves/reference.py`; the Rust reference of
  the tests agrees with all 327 node and move scores and all 1857 reply
  scores, but both apply the same decisions, so a decision misread in
  both would not show.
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
- `check_searches`, `check_plays`, `check_charged` and the shallow checks
  were shown to accept the staged traces and reject the broken ones, and
  ran on main with the records. Whether a correct candidate passes
  `observed.rs` is shown first on the candidate.
- The records are written by the candidate. `records.patch` fixes where;
  a record placed elsewhere would observe something else, so the
  candidate's pull request shows the patch applied unchanged.
- No staged position can repeat inside its depth, so the draw history of
  a second search is covered by the corpus and sequence checks above, not
  here.

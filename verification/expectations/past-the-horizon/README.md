# Looking past the horizon

Staged on 2026-12-01 by fisher-esh.2 for fisher-esh.5, under fisher-r6y
D140 to D143, D147 and D151. The author implements none of fisher-esh.5,
and nothing here came from fisher's search: the expected values come from
hand counts, from a plain minimax written twice (on python-chess and, in the
tests of `search`, on shakmaty), and from the published mates in two.

The tests of `search` read this directory now, to check the reference
(`crates/search/src/tests/past_the_horizon/`). The checks of the exported
search are ignored until fisher-esh.5 activates them; see
[Activation](#activation).

fisher-esh.3 added, on 2026-12-01, by an author who implements none of
fisher-esh.5 or fisher-esh.6 (D140, D144, D145, D152): the sessions of
`../uci/sessions/` whose literal values change once the search looks past the
horizon, restaged in [`uci/`](https://github.com/fernandobandeira/fisher/tree/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci); a session with a mate found only past
the horizon; the comparisons of the tests of `search` moved to this
reference; and, in [`seldepth/`](seldepth/README.md), the `seldepth`
allowance that fisher-esh.6 activates. See
[Restaged sessions](#restaged-sessions-fisher-esh3) and
[Moved comparisons](#moved-comparisons-fisher-esh3).

fisher-esh.7 added, on 2026-12-01, by an author who implements none of
fisher-esh.5 (D153): a third form of the reference, with cutoffs inside the
depth as well as past the horizon, pinned to the two slower forms wherever
they finish, and the deep weekly comparisons judged by it at today's depths.
See [The reference with cutoffs inside the depth](#the-reference-with-cutoffs-inside-the-depth-fisher-esh7).

fisher-esh.8 added, on 2026-12-02, by an author who implements none of
fisher-esh.5: the Syzygy values and sessions of `../syzygy/search/` past the
horizon, in [`syzygy/`](syzygy/), the successors of the Syzygy checks of
`search` and `deepening`, and a check, which runs now, that nothing is
probed at the horizon or past it. See
[The Syzygy values](#the-syzygy-values-fisher-esh8).

fisher-esh.11 fixed, on 2026-12-03, a staging error in all of them: the
checks of the search judged with D119 alone, while the search on main also
scores the second occurrence after the root (D121). See
[The second occurrence in the staged successors](#the-second-occurrence-in-the-staged-successors-fisher-esh11).

| File | What it holds |
|---|---|
| [`exchanges.tsv`](exchanges.tsv) | Seven positions where fisher's search today chooses a capture or promotion that is taken back past the horizon, with the score counted by hand and every root move that reaches it. |
| [`reference.txt`](reference.txt) | python-chess's reference on the seven, stopping at the horizon and looking past it. |
| [`root-scores.py`](root-scores.py) | Writes `root-scores.tsv` from python-chess's reference. |
| [`root-scores.tsv`](root-scores.tsv) | The root's score, every root move's score, the node count and the deepest ply, for 42 positions and depths, past the horizon. The reference in Rust must give each. A root with no legal move scores `mate -0` (checkmated) or `cp 0` (stalemated). |
| [`uci/`](https://github.com/fernandobandeira/fisher/tree/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci) | fisher-esh.3: 40 successors of sessions in `../uci/`, at the same paths, and [`mate-past-the-horizon.uci`](https://github.com/fernandobandeira/fisher/blob/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci/mate-past-the-horizon.uci). |
| [`sessions.py`](sessions.py) | fisher-esh.3: finds the literal searched values of a session that change past the horizon, and writes the successor. |
| [`tied-root-moves.txt`](tied-root-moves.txt) | fisher-esh.3: the two D73 positions of `../../fixtures/tied-root-moves.txt`, the first replaced, for the moved tie checks. |
| [`seldepth/`](seldepth/README.md) | fisher-esh.3: the `seldepth` allowance, Stockfish 19's probes and a session, for fisher-esh.6. |
| [`draws-root-scores.tsv`](draws-root-scores.tsv) | fisher-qd7: `../draws/root-scores.tsv` past the horizon, every root move of its 13 finished depths. |
| [`draws-root-scores.py`](draws-root-scores.py) | fisher-qd7: writes `draws-root-scores.tsv`. |
| [`syzygy/`](syzygy/) | fisher-esh.8: `../syzygy/search/root-scores.tsv` past the horizon, `reference.py --past-the-horizon`'s output, and the successors of the 9 sessions of `../syzygy/sessions/search/` whose records change, at the same names. |

## Second-occurrence drift test

Under D161 (fisher-esh.12), the search tests and the transcript replay each
run their own D121 rule over every row of
[`verification/fixtures/second-occurrence-fortress.tsv`](../../fixtures/second-occurrence-fortress.tsv).
[`second-occurrence.py`](second-occurrence.py) verifies the scores of the
listed root moves with the python-chess minimax under D119 and D121. It
also verifies the verdicts with python-chess's repetition check restricted
to positions after the root. The script's header has the command.

## The rule

The decisions of fisher-r6y, as both references apply them:

- **At the horizon and past it, a position with no legal move** is a
  checkmate if the side to move is in check, and a stalemate otherwise, with
  no standing pat (D141, D151). Stockfish 19 checks for stalemate past the
  horizon only under narrow conditions (below); D151 differs from it on
  purpose. The seventh exchange depends on it.
- **Not in check**, the side to move takes the best of standing pat on its
  material and every move of the Capture group: every capture, en passant
  included, and every promotion to a queen (D142).
- **In check**, it takes the best of every legal move, and may not stand pat
  (D142).
- **A move that gives check** and is not in the Capture group is not tried
  (D142).
- **Draws by rule** (D119) apply at every position but the root, past the
  horizon too. The checks of the search also score the second occurrence
  after the root (D121), as the search on main does
  ([fisher-esh.11](#the-second-occurrence-in-the-staged-successors-fisher-esh11)). **No table** is probed past the horizon (D128). **No depth
  limit** applies past it.
- **Every move played is a node** (D38). A tie keeps the first move in legal
  order, and standing pat keeps a tie with every move, as Stockfish's
  `qsearch` takes a move only when it scores more.
- **A checkmate past the horizon** is a mate score at its distance from the
  root (D143).

## Stockfish 19

Read at tag `sf_19`, revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, on
2026-12-01, and probed with the Homebrew arm64 build at
`/opt/homebrew/bin/stockfish` (`Stockfish 19 by the Stockfish developers`).

**Moves that give check are left out past the horizon. D142 stands.**

- `src/search.cpp` lines 729 to 731: at a depth of zero the search calls
  `qsearch`.
- `src/movepick.cpp` lines 172 to 176: in check the move picker gives the
  evasions (`EVASION_TT`); otherwise, at a depth of zero or less, the
  `QSEARCH_TT` stages. Lines 294 to 295 and 370: those stages generate
  `MoveList<CAPTURES>` and give every move of it. No quiet check is
  generated.
- `src/movegen.cpp` line 245: `CAPTURES` "Generates all pseudo-legal
  captures plus queen promotions". Lines 92 to 99: a queen promotion is
  generated whether or not it takes; a promotion to a rook, bishop or
  knight only when it takes.
- `src/search.cpp` lines 1781 to 1782 and 1814 to 1815: `givesCheck` is
  computed only for pruning; a move with `!capture` is skipped.
  `src/position.h` lines 365 to 377: `capture_stage` is true for a capture,
  en passant and a queen promotion. So a capture that gives check is
  tried, as a capture, and nothing else that gives check is.

**Which promotions it tries.** Every promotion to a queen, and promotions to
a rook, bishop or knight that take a piece, which are captures. That is the
Capture group of the glossary.

**In check.** `src/search.cpp` lines 1713 to 1716: in check the best value
starts at `-VALUE_INFINITE`, so there is no standing pat. Out of check,
lines 1744 to 1757: the static evaluation is the best value, and returns at
once when it reaches beta. Line 1832: a move replaces the best only with a
greater value. Stockfish also prunes evasions once one is found (lines 1787
to 1820); D142 tries every evasion.

**No legal move.** `src/search.cpp` lines 1852 to 1860: in check with no
move searched, `qsearch` returns `mated_in(ss->ply)`, a mate at its distance
from the root, which UCI writes as `mate N` (D143). Lines 1863 to 1868: out
of check it scores a stalemate only when the side has no pawn push, no piece
but pawns and king, the last move took a knight or more, and there is no
legal move. Otherwise it stands pat on the evaluation. D151 differs: past
the horizon, no legal move out of check is always a stalemate. Line 1693:
the draws of `is_draw` apply in `qsearch`.

**Selective depth.** `src/search.cpp` lines 1689 to 1691 and 781 to 783: at a
PV node, `selDepth` rises to `ss->ply + 1`, so it counts from 1 where the ply
counts from 0. Line 373: it is reset for each depth and each variation.
Line 1474: a root move keeps the `selDepth` of its search. `src/uci.cpp`
line 659: the info line writes `depth`, then `seldepth`. It can be below the
depth: after `position fen k7/8/1QK5/8/8/8/8/8 w - - 0 1` and `go depth 3`,
Stockfish 19 sends

    info depth 3 seldepth 2 multipv 1 score mate 1 nodes 74 nps 74000 hashfull 0 tbhits 0 time 1 pv b6b7

for a mate in one (D151). No check here asks that it reach the depth. The
reference's selective depth is the deepest ply any move of its walk reached,
on every line, not only the principal variation: on that position at depth 3
it is 4 (`root-scores.tsv`, "mate in one"). Stockfish counts only the nodes
it searches as principal-variation nodes, and adds one. How fisher counts it
is fisher-esh.6's to settle.

## The exchanges

For each position: the material count by hand, as fisher's evaluation
counts it (pawn 100, knight and bishop 300, rook 500, queen 900), from the
root's side, White. "Today" is fisher's search at `99f76ba`; the staged
check run on it fails with exactly these moves.

1. **A queen takes a defended pawn.** `7k/8/2p5/3p4/8/8/8/3Q3K w`, depth 1.
   White 900, Black 200: +700. Today d1d5 at `cp 800`. Past the horizon,
   Qxd5 cxd5 leaves White 0 and Black 100: -100. A queen move that no pawn
   attacks (not b5, c4, e4 or d5) keeps +700, and so does a king move: 19
   root moves at `cp 700`.
2. **En passant opens a file.** `4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6`, depth 1.
   White 300 + 100 + 100, Black 500 + 100: -100. Today e5d6 (en passant) at
   `cp 0`. Past it, exd6 empties e5, and Re8xe2 takes the knight, which
   nothing takes back: -300. e5e6 lets Rxe6 take the pawn, and f4f5 leaves
   e5 to Rxe5: -200 each. Every other move keeps e5 blocked and defended;
   Rxe5 would lose the rook to fxe5, so Black stands pat: `cp -100`, nine
   root moves. No
   capture can be taken back by en passant, which only answers a pawn's
   two-square move; here en passant is the capture at the last ply, and its
   cost lies past it.
3. **An exchange that comes out even.** `7k/6p1/5n2/2p5/4N3/3P4/8/6K1 w`,
   depth 1. White 300 + 100, Black 300 + 200: -100. Today e4f6 at `cp 200`.
   Past it, Nxf6 gxf6 is a knight for a knight: -100. Nxc5 takes a pawn
   nothing defends: `cp 0`, the only best move.
4. **A capture that gives check, so that every reply is searched.**
   `r5k1/8/8/3p2p1/7n/8/8/1K5Q w`, depth 1. White 900, Black 500 + 300 +
   200: -100. Today h1h4 at `cp 200`. Past it, Qxh4 gxh4: -700. Qxd5+
   checks the king on g8 and attacks the rook on a8. Black has no capture
   and no block, only king moves, which past the horizon are tried because
   Black is in check; then Qxa8: White 900, Black 300 + 100: `cp 500`, the
   only best move. Standing pat in check would leave it at `cp 0`.
5. **A promotion to a queen taken at once.**
   `7r/1P6/8/2p5/8/3N4/6K1/k7 w`, depth 1. White 100 + 300, Black 500 + 100:
   -200. Today b7b8q at `cp 600`. Past it, Rxb8: -300, and so for every
   promotion. Nxc5 takes a free pawn: `cp -100`, the only best move.
6. **A capture at the second ply taken back.**
   `1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w`, depth 2. White 500 + 500 + 300, Black
   500 + 300 + 100: +400. Today c1h6 at `cp 500`, because Rxd5 Rxd5 ends
   the depth with Black's capture: +200. Past it, Rd3xd5 takes back:
   White 800, Black 100: `cp 700`. If Black does not take, the knight is
   gone and the rook on d8 must flee: still `cp 700`, the only best move.
7. **A capture that stalemates past the horizon (D151).**
   `k7/8/1p6/1Q6/8/8/8/7K w`, depth 1. White 900, Black 100: +800. Today
   b5b6 at `cp 900`. Past it, Black has no legal move and is not in check:
   a stalemate, 0, with no standing pat. Qa6+ forces Kb8, and Qxb6+ takes
   the pawn: `cp 900`, the only best move. The in-check rule finds it.

python-chess's reference agrees on every score and best move
([`reference.txt`](reference.txt)); so does the reference in Rust, with the
same node counts and deepest plies ([`root-scores.tsv`](root-scores.tsv)).

## The mates in two

The 100 positions of [`../mate-in-two/mate-in-two.tsv`](../mate-in-two/mate-in-two.tsv) at depth 3:
the published move and `mate 2`, a checkmate three plies away, on the
horizon (D147). The values are published; the check needs no reference.
Today the search finds them at depth 4. A rook mate in two
(`8/8/5R2/k7/8/3K4/8/8 w`, d3c4, from [`../go-mate/`](../go-mate/README.md))
shows the check failing when the reference scores a checkmate on the horizon
by material.

## How fast the reference is

The reference plays every move past the horizon, as D140 asks. On a
position with many pieces that takes far too long: every capture opens
others, and without cutoffs every order is played. Measured in release on an
Apple arm64 machine, one case per process:

| Case | Without cutoffs | With cutoffs past the horizon |
|---|---|---|
| The starting position, depths 1 and 2 | 0 and 1 ms | 0 and 1 ms |
| The starting position, depth 3 | over 20 s | 33 ms |
| Perft position 2, depth 1 | over 6 minutes for its first root move | 0.4 s |
| Perft position 2, depths 2 and 3 | — | 18 s; over 60 s |
| Perft position 3, depths 1 to 3 | 0, 3 and 56 ms | 0, 2 and 28 ms |
| Perft positions 4, 5 and 6, depth 1 | over 20 s each | 26, 8 and 26 ms |
| Perft positions 4, 5 and 6, depth 3 | — | 48 s, 17 s, over 60 s |
| The seeded walks, depths 1 and 2 | over 20 s at most positions, even at depth 1 | under 5 ms at depth 1, under 0.3 s at depth 2 |
| The 100 published mates in two, depth 3 | 3 of 12 within 30 s | 416 s in all, at most 34 s |

Remembering positions already scored past the horizon (D140 allows it: it
changes no score and no node count, `remembering_changes_nothing`) is what
makes the small positions fast; it does not save the large ones. What it
remembers holds the position and the reversible moves since the last
capture or pawn move, with the root's place among them
(`what_is_remembered_holds_the_reversible_moves_and_the_root`, which fails
if that history is left out).

So the reference without cutoffs judges a small corpus: the staged
exchanges, the examples of the comparison corpus at depths 1 to 3, perft
position 3 at depths 1 to 3, the starting position at depths 1 and 2, three
small positions of the open scores at depths 1 to 3, the six roots of
`draws::staged` after their earlier positions, and the eleven roots of the
second occurrence.

**The owner's decision (D152).** The same reference with cutoffs past the
horizon only (`Horizon::LookPastWithCutoffs`) judges the whole comparison
corpus at today's depths: each position at the horizon is searched with no
bound, with the captures ordered by the piece they take, so every root
move's score is still exact. The comparison asks the search once for one
variation, for the score, the chosen root move, the nodes and the principal
variation, and once for a variation per root move, and requires every root
move's score to be the reference's. It keeps the number of root moves as the
lower bound on nodes. Under D152 the reference without cutoffs also supplied
the upper bound on the node count.

**The owner's decision (D190).** When the reference without cutoffs judges
a real search in `compare`, each counted node must correspond to a move
actually played after the interrupt callback allows it. A refusal counts
nothing. Each complete variation from the root must be among those plain
minimax plays, with promotions and with the same stops for draws and the
second occurrence. Variations that reach one position stay separate. A
repeat requires a permitted retry of the position reached by one play in
its actual parent search, after the first search returns and before another
move is played there. The retry keeps the depth and counts its descendants
as they are played. The retained search permits no retries. The candidate
for fisher-2a6.2 enables its retry rule explicitly. The reference standing
in for the search still uses the D152 upper bound and the comparisons with
cutoffs keep their existing checks.

The checks read the test-only observer from fisher-2a6.1. In `play_move`
the observer samples the cumulative node count immediately before the
interrupt callback and immediately after each successful play, before the
draw check or any further search. Each count must agree with the successful
plays so far (D38). The callback, attempt and final counts also have to
agree. `play_legal_move` still records plays outside `play_move`. The
worked traces supply their own counts after each play through the same hook.

The real searches here start with fresh move order memory, a transposition
table of zero entries and no tablebases. To check the order of play, the
replay uses the same `ordered_moves`, `KillerMoves` and `History` as the
search. It updates its own memory from observed cutoffs. To decide which
quiet move wins a tie, it finds each move in the legal list before
ordering. It uses `piece_taken` and the promotion to identify quiet
moves. The [staged cases](node-check/README.md) give the independent
variations and worked traces for the check. Their README describes the
day they were staged, before the Rust tests read them. The tests now
check all 21 trace verdicts. The live checks reject a missing staged
variation through `observe` and a wrong bound on the first root move even
when every charge is correct.

For each retry in a real search, unpruned plain minimax scores the position
reached by replaying its complete variation. It uses the remaining depth,
the same horizon and draws, and the history before and after the original
root. The result is expressed from the parent's side to move, with mate
distance counted from the original root. The first return must be a sound
lower bound. A completed wider return must exceed the effective lower bound
L. Below beta it must equal the reference score. At or above beta it must
be a sound lower bound. The first return at beta cannot justify a retry.
These reference scores are only checked for retries in this comparison.
The worked traces still use their stipulated evaluations.

The replay checks the current root loop, move order, bounds and cutoffs.
These assumptions apply to the retained search and to the candidate of
fisher-2a6.2. Before measuring that candidate, verify that the move order
and history routines are unchanged. A later change to those assumptions,
including retries at the root, needs its own evidence.

To activate D190 for fisher-2a6.2, change only `principal_variation_search`
from `false` to `true` in the `SEARCH_RULE` constant in
[`attempts.rs`](../../../crates/search/src/tests/past_the_horizon/node_check/attempts.rs).
Reverse that one edit in a temporary copy and compare it byte for byte with
the staged file. Keep the other D190 tests and all staged values unchanged.

**Where each check runs.** The mutation job runs the tests of `search` once
per mutant, so a test that takes more than a couple of seconds in debug does
not run by default. Measured in release:

The mutation job's baseline runs the default tests of every crate in its
scope, with four jobs on a small runner, so their CPU time counts. The
default tests of this ticket add about 3% to the CPU time of
`cargo test -p search -p fisher` in debug.

- **By default** (`cargo test`, so in `scripts/check` and once per mutant):
  - the reference without cutoffs against python-chess on the 33 lines of
    `root-scores.tsv` of depth 1 and 2 (scores, node counts, deepest plies);
  - the other forms of the reference (without remembering, with cutoffs past
    the horizon, with an empty table directory) on its lines of depth 1;
  - the walk with the horizon scored by material on the examples and perft
    position 3;
  - the exchanges, with the reference standing in for the search and with
    the broken references; the rook mate; the replay; the remembering key;
    a wrong score on an unchosen root move.
- **Ignored, run once in release by `scripts/check`** (about 1.1 s in all):
  python-chess's lines and every form on all 42 lines of `root-scores.tsv`;
  the two forms on the small corpus; the walk with the horizon scored by
  material on the whole comparison corpus; the comparison on the small
  corpus with the reference standing in for the search, as it is and broken.
- **Weekly, in `scripts/checks/check-published-suite`** (about a minute or more,
  as D152 says): the reference's own pass over the 100 mates in two at
  depth 3, and, once fisher-esh.5 activates it, the comparison of the search
  on the whole corpus. With the reference standing in for the search, that
  comparison took 126 s in release without perft positions 2, 4 and 6 at
  depth 3, one case 44 s. `scripts/check` keeps the comparison on the small
  corpus.

The pass over the 100 mates already uses the form with cutoffs past the
horizon, as D152 asks for every case outside the small corpus; nothing in it
needs the form without cutoffs. It takes 385 s in release here and 702 s on
the weekly Ubuntu runner (run 46688274911), 34 s at most for one mate, and
only 46 of the 100 take less than a second each. Its cost is the form itself:
inside the depth it plays every move, so that every root move's score is
exact, and each of the thousands of positions at the horizon starts a search
with no bound. Two speedups that keep every score and node count were tried
and dropped: matching fisher's moves to shakmaty's once per position, and
remembering the exact score at each position on the horizon; the first made
it slower, the second saved nothing. Running it in well under a minute would
need cutoffs inside the depth as well, which is another reference than
D152's, so the pass stays weekly.

If a weekly case does not finish within the workflow's time limit, its depth
goes to the owner.

## Restaged sessions (fisher-esh.3)

**How they were found.** [`sessions.py`](sessions.py) plays every session of
`../uci/sessions/` the way the transcript runner follows positions, and for each
searched record with a literal score, node total or principal variation, and
each literal `bestmove`, compares two forms of the plain minimax of
`../searchmoves/reference.py`, both with the draws by rule: the horizon
scored by material, as today's search does, and `--past-the-horizon`. Where
its own position tracking disagreed with a session (a rejected `position`, an
unknown token before `position`, a position sent while pondering), the
session's position was settled by hand. Positions with many pieces are too
slow for the reference without cutoffs (D152); for them `sessions.py --rust`
asks the reference in the tests of `search` with cutoffs past the horizon,
whose every root move's score is exact (`past_the_horizon::print`). That
covers `draws/opening-4-*.uci`, `go-parameters.uci`, `equal-scores.uci`,
`multipv/retained-setting.uci`, `fen-pilot/move-letter-case.uci`,
`pondering/scores-*.uci`, `pondering/unchanged-*.uci`, `startpos.uci`,
`position-moves.uci` and `rejected-position.uci`; the only changed values
there are at small positions, except the two `opening-4` sessions and the
position after 1.e4 d5.

**What stays literal.**

- A node total stays exact only where no position at the horizon of any
  depth up to it has a capture, a promotion to a queen, a check or no legal
  move (D145); otherwise it reads `{nodes}`.
- A principal variation stays literal only where one variation reaches the
  score, and, with several variations, where no other root move has that
  score. A `bestmove` stays literal only where one root move has the best
  score, and its ponder move only where every variation of it has the same
  second move.
- Every searched record keeps its depth and the spelling of D41.

**What replaces the 59 of D38.** Past the horizon a position two plies from
the start can have a capture (1.e4 d5, then exd5), so the starting
position's depth-2 total of 59, and the 79 since the `go`, depend on the
order of moves. The same derivation holds where nothing can be captured or
give check within two plies: `4k3/8/8/p7/P7/8/8/4K3 w - - 0 1`, kings far
apart and the pawns blocked. Depth 1 plays the 5 king moves. Depth 2 plays
the first root move and its 5 replies (6 nodes), then each of the other 4
root moves and one reply, which already scores cp 0 and cuts off (2 nodes
each): 14, whatever the order of moves, and nothing is tried past the
horizon. The total since the `go` is 5 + 14 = 19. reference.py
`--past-the-horizon` plays 5 and 30 nodes without cutoffs, deepest ply 1
and 2. Today's search also reports 5 and 19 there (`startpos-depth-2.uci`
passes on today's search). So:

- `startpos-depth-2.uci` reads `{nodes}` at the starting position's depth 2,
  and gains the blocked pawns with 5 and 19;
- `go-nodes.uci` moves its boundary cases from 78 and 79 at the starting
  position to 18 and 19 at the blocked pawns;
- `go-depth.uci`'s limit beside depth 1 becomes 497, the total through depth
  2 of the reference that plays every move (20 + 477), by Knuth and Moore's
  argument that `go-nodes.uci` already uses;
- the depth-5 bound of the forced position in `go-nodes.uci` becomes 3276
  (1 + 32 + 52 + 990 + 2201), from 3138.

**New positions.**

- **Pondering.** Past the horizon the promotion position
  `8/1P6/1k6/2R3n1/5K2/2n5/8/8 w` of the pondering sessions has two best
  moves, c5b5 and b7b8q, at cp 600 at every depth from 1 to 4, and its depth-1
  total is no longer its 21 legal moves. Its place is taken by
  `3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`, found by a seeded search over small
  positions and checked with `../pondering/second-moves.py --past-the-horizon`
  ([`../pondering/second-moves.txt`](../pondering/second-moves.txt)): d8f8
  is the only best move at depths 1 to 4 (cp 300, 500, 500, 600); g5e6 is
  the only reply that reaches its score at depths 2 to 4, and no reply of
  another root move at depths 2 and 3 is g5e6, which `pondering/multipv.uci`
  needs; no root move allows a capture or gives check, so depth 1 enters its
  10 legal moves, which `go ponder nodes 10` uses. The variation of depth 2
  is `d8f8 g5e6 d7d8q e6d8 f8d8`, past the depth, and the only one.
- **Tied root moves.** Past the horizon the first D73 position of
  `../../fixtures/tied-root-moves.txt` ties at depth 1 already, so the
  depth-1 choice stays first at depth 2.
  [`tied-root-moves.txt`](tied-root-moves.txt) replaces it and keeps the
  second; the moved tie checks read it, and
  `the_tied_positions_tie_past_the_horizon` checks both against the
  reference on every commit. Run against the old file, it fails:
  `assertion left != right failed: B7/8/4p3/3p4/2P5/8/8/K6k w - - 0 1`.

**A mate found only past the horizon (D143).**
[`uci/mate-past-the-horizon.uci`](https://github.com/fernandobandeira/fisher/blob/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci/mate-past-the-horizon.uci):
`q6k/8/4Q1K1/p2p4/8/8/1p6/B7 w - - 0 1` at depth 1 reports `score mate 2`
with `pv a1b2 d5d4 b2d4`, a checkmate two plies past the horizon, and
`bestmove a1b2 ponder d5d4`. reference.py `--past-the-horizon`: mate 2 by
a1b2 alone, one variation, 837 nodes, deepest ply 13. Stockfish 19 at depth
1 sends the same score and variation
([`seldepth/probes.txt`](seldepth/probes.txt)). Today's search sends `cp 100`
with `pv a1b2`.

**On today's search.** Played against fisher at `f5ba00a` with the runner's
`SEARCH_LOOKS_PAST_THE_HORIZON` on, every successor loads, and 36 of the 41
fail at a changed value or at the replay of a variation that stops in
check. The five that pass changed only a literal total to `{nodes}`
(`castling-letters/*.uci`, `pondering/wrong-guess.uci`), or add only the
blocked pawns, which today's search meets (`startpos-depth-2.uci`).

### Every changed session, old and new

Records are shortened: `d2 mpv1 mate -1 n {nodes} pv {pv}` stands for
`< info depth 2 multipv 1 score mate -1 nodes {nodes} nps {nps} time {time} pv {pv}`.
Comments changed with the values; each successor starts with a note naming
this README.

##### `draws/opening-4-fen.uci` and `draws/opening-4-moves.uci`

MultiPV 36, every root move at depths 1 to 4 (the reference in the tests of
`search`, cutoffs past the horizon only, every root move's score exact):

| | Depth 1 | Depth 2 | Depth 3 | Depth 4 |
|---|---|---|---|---|
| FEN, before | 1500, 35×1400 | 35×1300, 600 | 2×1600, 5×1500, 25×1400, 3×1300, 600 | 34×1300, 1200, 600 |
| FEN, after | 28×1400, 7×1300, 600 | the same | the same | the same |
| Moves, before | 1500, 34×1400, 0 | 34×1300, 600, 0 | 1600, 5×1500, 25×1400, 3×1300, 600, 0 | 33×1300, 1200, 600, 0 |
| Moves, after | 28×1400, 6×1300, 600, 0 | the same | the same | the same |

a2b1 is among the 1300s from the FEN, and alone at cp 0 with the moves (the
third occurrence), with its literal variation `a2b1`. The literal `pv a2d2`
at depth 1 goes (28 moves tie at cp 1400); `pv a2d2 f3d2` at depth 2 stays.
`bestmove` stays `{legal}`.

##### `castling-letters/kingside-h.uci`

- `d1 mpv1 cp 500 n 15 pv {pv}` → `d1 mpv1 cp 500 n {nodes} pv {pv}`

##### `castling-letters/kingside-k.uci`

- `d1 mpv1 cp 500 n 15 pv {pv}` → `d1 mpv1 cp 500 n {nodes} pv {pv}`

##### `castling-letters/kingside-kk.uci`

- `d1 mpv1 cp 500 n 15 pv {pv}` → `d1 mpv1 cp 500 n {nodes} pv {pv}`

##### `draws/insufficient-material.uci`

- `d1 mpv5 cp 200 n {nodes} pv {pv}` → `d1 mpv5 cp 0 n {nodes} pv {pv}`
- `d1 mpv6 cp 200 n {nodes} pv {pv}` → `d1 mpv6 cp 0 n {nodes} pv {pv}`
- `d1 mpv7 cp 200 n {nodes} pv {pv}` → `d1 mpv7 cp 0 n {nodes} pv {pv}`
- `d1 mpv8 cp 200 n {nodes} pv {pv}` → `d1 mpv8 cp -100 n {nodes} pv {pv}`
- `d1 mpv9 cp 200 n {nodes} pv {pv}` → `d1 mpv9 cp -100 n {nodes} pv {pv}`
- `d1 mpv10 cp 0 n {nodes} pv d2c3` → `d1 mpv10 cp -100 n {nodes} pv {pv}`
- `d2 mpv5 cp 0 n {nodes} pv d2c3` → `d2 mpv5 cp 0 n {nodes} pv {pv}`
- `d2 mpv6 cp -100 n {nodes} pv {pv}` → `d2 mpv6 cp 0 n {nodes} pv {pv}`
- `d2 mpv7 cp -100 n {nodes} pv {pv}` → `d2 mpv7 cp 0 n {nodes} pv {pv}`

##### `fen-pilot/field-counts.uci`

- `d1 mpv1 cp 500 n 14 pv h1h8` → `d1 mpv1 cp 500 n {nodes} pv {pv}`
- `d1 mpv1 cp 500 n 14 pv h8h1` → `d1 mpv1 cp 500 n {nodes} pv {pv}`
- `d1 mpv1 cp 500 n 15 pv h1h8` → `d1 mpv1 cp 500 n {nodes} pv {pv}` (2×)
- `d1 mpv1 cp 0 n 12 pv {pv}` → `d1 mpv1 cp 0 n {nodes} pv {pv}`
- `d1 mpv1 cp 500 n 15 pv {pv}` → `d1 mpv1 cp 500 n {nodes} pv {pv}`

##### `fen-pilot/move-letter-case.uci`

- `d1 mpv1 cp 0 n 20 pv {pv}` → `d1 mpv1 cp 0 n {nodes} pv {pv}`
- `d1 mpv1 cp 100 n 31 pv e4d5` → `d1 mpv1 cp 0 n {nodes} pv {pv}`
- `bestmove e4d5` → `bestmove {legal}`
- added after it: `position startpos moves e2E4 D7d5 E4D5`, `go depth 1`, `d1 mpv1 cp 0 n {nodes} pv d8d5`, `bestmove d8d5` (the review of pull request #225: the reply after e4 d5 is also the starting position's, so this one tells a parser that dropped the moves apart)

##### `go-depth.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp 0 n 79 pv {pv}` → `d2 mpv1 cp 0 n {nodes} pv {pv}`
- `go depth 1 nodes 79` → `go depth 1 nodes 497`
- `go nodes 79 depth 1` → `go nodes 497 depth 1`

##### `go-infinite.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}` (4×)
- `d2 mpv1 cp -900 n 27 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}` (2×)

##### `go-nodes.uci`

- `(none)` → `position fen 4k3/8/8/p7/P7/8/8/4K3 w - - 0 1`
- `go nodes 78` → `go nodes 18`
- `d1 mpv1 cp 0 n 20 pv {pv}` → `d1 mpv1 cp 0 n 5 pv {pv}` (2×)
- `go nodes 79` → `go nodes 19`
- `d2 mpv1 cp 0 n 79 pv {pv}` → `d2 mpv1 cp 0 n 19 pv {pv}`
- `go nodes 3138` → `go nodes 3276`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `go-parameters.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp -900 n 27 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}` (3×)

##### `halfmove-clock.uci`

- `d2 mpv1 cp -900 n 27 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `mate-in-one.uci`

- `d1 mpv1 cp 900 n 23 pv {pv}` → `d1 mpv1 mate 1 n {nodes} pv {pv}`

##### `multipv/finished-depths.uci`

- `d1 mpv1 cp 900 n {nodes} pv {pv}` → `d1 mpv1 mate 1 n {nodes} pv {pv}`

##### `multipv/retained-setting.uci`

- `d1 mpv1 cp 100 n {nodes} pv e4d5` → `d1 mpv1 cp 0 n {nodes} pv {pv}`
- `bestmove e4d5` → `bestmove {legal}`

##### `new-game.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/depths.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8` (4×)
- `bestmove b7b8q` → `bestmove d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8` (3×)
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6` (3×)
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}` (2×)
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}` (3×)
- `bestmove h8g8` → `bestmove h8g8 ponder h6g7`
- `d2 mpv1 cp 0 n 79 pv {pv}` → `d2 mpv1 cp 0 n {nodes} pv {pv}`

##### `pondering/end-of-input-while-deepening.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/end-of-input-while-held.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8`
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`

##### `pondering/held-move.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8`
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/infinite.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/limit-held.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8` (5×)
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8` (4×)
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6` (4×)
- `go ponder nodes 21` → `go ponder nodes 10`
- `bestmove b7b8q` → `bestmove d8f8`
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/multipv.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n {nodes} pv b7b8q` → `d1 mpv1 cp 300 n {nodes} pv d8f8` (2×)
- `d1 mpv2 cp 400 n {nodes} pv b7b8r` → `d1 mpv2 cp 0 n {nodes} pv {pv}` (2×)
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8` (2×)
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `d3 mpv2 cp 300 n {nodes} pv {pv}` → `d3 mpv2 cp 200 n {nodes} pv {pv}`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6` (2×)
- `d1 mpv3 cp 300 n {nodes} pv {pv}` → `d1 mpv3 cp 0 n {nodes} pv {pv}`
- `d2 mpv3 cp 200 n {nodes} pv {pv}` → `d2 mpv3 cp 0 n {nodes} pv {pv}`

##### `pondering/no-ponder-move.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 900 n 23 pv {pv}` → `d1 mpv1 mate 1 n {nodes} pv {pv}`

##### `pondering/option-values.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/ponderhit-ignored.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8` (2×)
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8` (2×)
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6` (2×)
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/quit-while-deepening.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/quit-while-held.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8`
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`

##### `pondering/rejected.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8` (3×)
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv d8f8 g5e6 d7d8q e6d8 f8d8`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`
- `bestmove b7b8q` → `bestmove d8f8` (2×)

##### `pondering/scores-go.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv {pv}`
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp 0 n 79 pv {pv}` → `d2 mpv1 cp 0 n {nodes} pv {pv}`

##### `pondering/scores-ponder.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8`
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv {pv}`
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q ponder b6c5` → `bestmove d8f8 ponder g5e6`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp 0 n 79 pv {pv}` → `d2 mpv1 cp 0 n {nodes} pv {pv}`

##### `pondering/unchanged-false.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8` (2×)
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv {pv}` (3×)
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q` → `bestmove d8f8` (3×)
- `d1 mpv1 cp 800 n {nodes} pv b7b8q` → `d1 mpv1 cp 300 n {nodes} pv {pv}`
- `d1 mpv2 cp 400 n {nodes} pv b7b8r` → `d1 mpv2 cp 0 n {nodes} pv {pv}`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/unchanged-true.uci`

- `position fen 8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` → `position fen 3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1`
- `d1 mpv1 cp 800 n 21 pv b7b8q` → `d1 mpv1 cp 300 n 10 pv d8f8` (2×)
- `d2 mpv1 cp 300 n {nodes} pv b7b8q b6c5` → `d2 mpv1 cp 500 n {nodes} pv {pv}` (3×)
- `d3 mpv1 cp 600 n {nodes} pv b7b8q b6c5 f4g5` → `d3 mpv1 cp 500 n {nodes} pv {pv}`
- `bestmove b7b8q` → `bestmove d8f8` (3×)
- `d1 mpv1 cp 800 n {nodes} pv b7b8q` → `d1 mpv1 cp 300 n {nodes} pv {pv}`
- `d1 mpv2 cp 400 n {nodes} pv b7b8r` → `d1 mpv2 cp 0 n {nodes} pv {pv}`
- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `pondering/wrong-guess.uci`

- `d1 mpv1 cp 0 n 29 pv {pv}` → `d1 mpv1 cp 0 n {nodes} pv {pv}`
- `d1 mpv1 cp 0 n 30 pv {pv}` → `d1 mpv1 cp 0 n {nodes} pv {pv}`

##### `position-moves.uci`

- `d1 mpv1 {score} n 30 pv {pv}` → `d1 mpv1 {score} n {nodes} pv {pv}`
- `d2 mpv1 cp -2500 n 66 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 {score} n 42 pv {pv}` → `d2 mpv1 {score} n {nodes} pv {pv}`
- `d2 mpv1 cp -1700 n 41 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp 0 n {nodes} pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`
- `d2 mpv1 cp -900 n 27 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `rejected-position-opposite-check.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

##### `rejected-position.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}` (7×)

##### `startpos-depth-2.uci`

- `d2 mpv1 cp 0 n 79 pv {pv}` → `d2 mpv1 cp 0 n {nodes} pv {pv} / bestmove {legal} / ucinewgame / position fen 4k3/8/8/p7/P7/8/8/4K3 w - - 0 1 / go depth 2 / d1 mpv1 cp 0 n 5 pv {pv} / d2 mpv1 cp 0 n 19 pv {pv}`

##### `stop-position-go.uci`

- `d2 mpv1 cp -900 n 23 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}` (3×)
- `d2 mpv1 cp -900 n 27 pv {pv}` → `d2 mpv1 mate -1 n {nodes} pv {pv}`

## Moved comparisons (fisher-esh.3)

By D71 the tests of `search` judge the exported search against plain
minimax; by D152 the reference without cutoffs judges the small corpus, and
the reference with cutoffs past the horizon the whole corpus at today's
depths. Each comparison that judged against the reference that stops at the
horizon has a successor in `crates/search/src/tests/past_the_horizon/moved.rs`,
ignored until fisher-esh.5, which then deletes the old one:

| Before | After | Where it runs after fisher-esh.5 |
|---|---|---|
| `comparison.rs`: perft positions at depths 1–3, seeded walks at 1–2, examples, open scores, mate `000Zo` at 4, 10 mates on the horizon | `every_moved_check_passes_on_the_small_corpus` (no cutoffs) and `every_moved_check_passes_on_the_corpus_with_cutoffs_inside` (fisher-esh.7: judged by the third form), which replaces the whole-corpus test of `staged.rs` | small corpus by default; whole corpus weekly |
| `comparison.rs`: `prefix_check_rejects_a_variation_through_a_worse_reply` | the prefix check past the horizon is shown failing by `every_broken_reference_fails_the_comparison_on_the_small_corpus` (fisher-esh.2: "after g6c6, 2 plies into the variation, the reference scores mate 2, not cp 1500") | as fisher-esh.2 set |
| `comparison.rs`: `perft_positions_at_depths_four_and_five`, `last_position_of_each_seeded_walk_at_depth_four`, `all_published_mates_in_two_at_depth_four`, and `carried_move_order_memory_keeps_plain_minimax_scores` on the same cases | fisher-esh.7, judged by the third form: `every_moved_check_passes_on_the_perft_positions_at_depths_four_and_five`, `every_moved_check_passes_on_the_last_position_of_each_seeded_walk_at_depth_four`, `every_moved_check_passes_on_all_published_mates_at_depth_four`; `check_case` carries the memory on each | weekly |
| `comparison/hash_size.rs`, `comparison/kept_table.rs`: the deeper games on 1 MiB and on a kept table | `deeper_games_on_kept_tables_keep_the_reference_s_scores` (fisher-esh.7: judged by the third form) | by hand in release, as before; neither is in the weekly suite today |
| `several_variations.rs`: `search_passes_the_comparison_corpus` (settings 2, 3, 255) | part of `check_case` in the two corpus tests above | as above |
| `move_order_memory.rs`: `carried_memory_keeps_the_full_minimax_ranking`, `carried_memory_keeps_the_minimax_score_and_an_equal_best_move` | part of `check_case` | as above |
| `move_order_memory.rs`: `ties_keep_the_previous_best_then_follow_legal_order` | `ties_keep_the_previous_best_then_follow_legal_order_past_the_horizon`, on [`tied-root-moves.txt`](tied-root-moves.txt) | by default |
| `move_order_memory.rs`: `a_previous_best_loses_priority_when_it_is_no_longer_equal_best` | `a_previous_best_loses_priority_when_it_is_no_longer_equal_best_past_the_horizon` on `5n2/8/8/8/1K6/4b3/2k2B2/4R3 b`, and `a_previous_best_loses_priority_in_the_reference_s_ranking` (now): past the horizon its old position has f8h6 alone best at both depths | by default |
| `tied_root_moves.rs` | `the_tied_positions_tie_past_the_horizon` | by default, now |
| `remembered_move/at_the_same_ply.rs`, `remembered_move/from_previous_root.rs` | `a_remembered_reply_keeps_the_reference_s_result`, `the_remembered_move_keeps_the_reference_s_result_from_the_position_in_hand` | by default |
| `draws/staged.rs`, `draws/second_occurrence/staged.rs` (their roots and checks) | every root of both is in the small corpus of `staged.rs`, after its earlier positions and with its draws; `compare` now also checks that a variation per root move comes best first, that the result's score is the first variation's, and every prefix of every variation, and `check_case` asks settings 2, 3 and 255 there too | by default, as fisher-esh.2 set |
| `draws/staged.rs`: the staged root scores of `../draws/` (`compare_staged_depth`); `table_positions/` | fisher-qd7 (below) | — |
| the Syzygy comparisons | fisher-esh.8 ([The Syzygy values](#the-syzygy-values-fisher-esh8)) | by default |

`check_case` makes, at one root and depth, every check those comparisons
made: `compare` of fisher-esh.2 (score, chosen move, node bound, replay and
prefixes, every root move's score, and, after the review of pull request
#225, the order of the variations, the result's score against the first
variation's and the prefixes of every variation, with the root's earlier
positions); at settings 2, 3 and 255 the count, distinct root moves with the
reference's scores ranked best first, the result's score the first
variation's, each variation's replay and prefixes, and the first variation
equal to setting 1, with the earlier positions too. For a root given alone
it also checks `minimax` and `minimax_until_interrupted` equal to one
variation, and, with memory carried from depth 1, the exact ranking with
D73's ties, an empty variation failing, and at setting 1 the score of the
result and of its first variation, before the conversion to `SearchResult`
drops the second, an equal-best move and the prefixes. The published mates
check the move the search actually chose in those results, and in each
result of the games on kept tables. One process computes each reference
answer once for all of them.

Shown failing on broken copies (by default):
`variations_out_of_order_fail_on_a_root_with_history` in `staged.rs`
(variations listed worst first, and a result score that is not the first
variation's, on a draw root after its earlier positions; without the new
checks it fails with "reversed variations passed"), and
`an_empty_variation_or_a_wrong_first_score_fails` (an empty carried
variation, and a wrong first-variation score that `check_single` passes).

Run with `--ignored` in release on fisher at `f5ba00a`, every moved check
fails on today's search, except
`the_remembered_move_keeps_the_reference_s_result_from_the_position_in_hand`,
whose position has nothing to try past the horizon at depth 1, so today's
search already meets it:

- small corpus: `8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1: principal
  variation ends in check after 1 plies, where the side to move may not
  stand pat`;
- whole corpus: `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w
  KQkq - 0 1 after 0 earlier positions at depth 1: the search scores cp 300,
  the reference cp 0`;
- remembered reply: `the first variation scores Centipawns(700), the
  reference Centipawns(400)`;
- a previous best losing priority: `5n2/8/8/8/1K6/4b3/2k2B2/4R3 b - - 0 1
  at depth 1, setting 2: ranking [("e3f2", Centipawns(100)), ("c2d3",
  Centipawns(-200))], the reference [("e3f2", Centipawns(100)), ("e3d2",
  Centipawns(0))]`;
- ties: the variations of `2B1k3/8/1p6/8/6pP/8/7K/8 w` differ from the
  reference's.

Not moved here: `table_positions/` (the positions of
the transposition-table checks were chosen by properties of the reference
that stops at the horizon, and `with_table.rs` and `with_scores.rs` judge
against it), the integration tests in `crates/search/tests/search.rs`
(hand-reasoned values such as 59 nodes), the tests of `deepening` (59 and 79
nodes), and the Syzygy sessions and values staged for fisher-wkh.5 and
fisher-wkh.6, and the staged root scores of `../draws/`. They are outside
what this slice may change, or need new positions chosen against the
reference past the horizon. fisher-qd7 restaged all but the Syzygy ones
([Restaged tests](#restaged-tests-outside-fisher-esh3-fisher-qd7)); the
Syzygy ones moved to fisher-esh.8
([The Syzygy values](#the-syzygy-values-fisher-esh8)).

### How long the moved comparisons take

The reference with cutoffs past the horizon, alone, in release, one case per
process, on an 18-core Apple arm64 machine (several cases ran at once); the
weekly runner took 1.8 times as long as this machine on fisher-esh.2's mates:

| Case | Depth | Time |
|---|---|---|
| Starting position | 4 | 1.0 s |
| Perft position 2 | 3 | 1052 s |
| Perft position 2 | 4 | over 1200 s, stopped |
| Perft position 3 | 4 | 0.4 s |
| Perft position 4 | 3 | 64 s |
| Perft position 4 | 4 | over 1200 s, stopped |
| Perft position 5 | 4 | 980 s |
| Perft position 6 | 3 | 116 s |
| Perft position 6 | 4 | over 1200 s, stopped |
| Seeded walk endpoints 1, 2, 3 | 4 | 40 s, 21 s, 592 s |
| First nine published mates | 4 | 13, 418, 8, 59, 145, 9, 10, … s |
| Any perft position | 5 | not run: depth 4 already over 20 minutes |

fisher-esh.2 measured the rest of the whole corpus at today's depths at 126 s
with the reference standing in, without perft positions 2, 4 and 6 at depth
3. With them the whole corpus takes about 1,360 s here, about 41 minutes on
the runner, before the 25 minutes the published suite already takes. The
deeper cases take hours. So neither fits the weekly suite's 40 minutes, and
none is in `scripts/checks/check-published-suite`. The owner chose (D153) a third
form of the reference, with cutoffs inside the depth too, to judge the deep
weekly comparisons: fisher-esh.7, after this slice. Its timings follow.

## The reference with cutoffs inside the depth (fisher-esh.7)

By D153, `Horizon::LookPastWithCutoffsInside` has alpha-beta cutoffs inside
the depth as well as past the horizon
(`crates/search/src/tests/plain_minimax/draws/past_the_horizon.rs`). Each
root move is searched with no bound, so its score is exact; below it each
position gets the bounds its parent passes, and past the horizon it is the
search of D152's form, with those bounds. The rules past the horizon, the
draws by rule and the tables are the other forms' (D141 to D143, D151,
D128). Inside the depth it tries the moves of the Capture group first, most
promising first, then quiet moves that caused a cutoff at the same ply
(matched by their squares and promotion, not by the position they reach),
then the rest in legal order. Order changes no score; it changes which variation
is kept among equal ones, so the moved checks replay each variation and the
score after each of its prefixes rather than compare variations.

**Pinned to the slower forms** (`past_the_horizon/cutoffs_inside.rs`): at
every case, the root's score and every root move's score in legal order are
the slower form's, there is one variation per root move and each starts with
its root move and replays past the horizon to its score, and against the form
with no cutoffs the node count is at most its count. Without the first two of
those, variations swapped between tied root moves or a missing last variation
passed (`swapped_or_missing_variations_fail_the_pin`, from the review of pull
request #228).

- Against the form with no cutoffs: the small corpus of `staged.rs`, each
  root after its earlier positions and with its draws, and every line of
  `root-scores.tsv`. Once in release by `scripts/check`.
- Against the form with cutoffs past the horizon: the same small corpus
  (`scripts/check`), and the whole comparison corpus at today's depths but
  perft position 2 at depth 3, which that form takes 1052 s to finish
  (weekly, `with_cutoffs_inside_the_reference_scores_the_corpus_as_with_cutoffs_past_the_horizon`).
- By default: the lines of `root-scores.tsv` of depth 1, the examples and
  the starting position at depth 2, against both; and, with the committed
  Syzygy tables, the two table roots of `witness.rs` at depths 1 to 3
  against the form with no cutoffs.

**Shown failing on broken copies** (`every_broken_cutoff_fails_against_each_slower_form`,
`scripts/check`), each against each slower form, with the first case it
fails:

| Broken copy | Against the form with no cutoffs (small corpus) | Against the form with cutoffs past the horizon (comparison corpus) |
|---|---|---|
| Each root move after the first searched with the best root score so far as its lower bound | perft position 3 at depth 1: g2g3 scores cp 0, the slower form cp -100 | perft position 2 at depth 1: e1d1 scores cp -200, the slower form cp -300 |
| Past the horizon, when standing pat reaches the upper bound, standing pat dropped for the best capture | the starting position at depth 2: b1c3 scores cp -200, the slower form cp 0 | the same |

**The deep weekly comparisons** use it at today's depths (see
[Moved comparisons](#moved-comparisons-fisher-esh3)). Run with `--ignored`
in release on today's search, each fails:

- whole corpus: `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w
  KQkq - 0 1 after 0 earlier positions at depth 1: the search scores cp 300,
  the reference cp 0`;
- perft positions: `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
  after 0 earlier positions at depth 5: the search scores cp 100, the
  reference cp 0`;
- walk endpoints: `rnbqkb1r/1pppp2p/p5p1/1N5n/4p2N/8/PPPPKPPP/R1BQ1B1R w kq
  - 2 7 after 0 earlier positions at depth 4: the search scores cp -300, the
  reference cp -100`;
- published mates: `4r3/1k6/pp3P2/1b5p/3R1p2/P1R2P2/1P4PP/6K1 b - - 0 35 at
  depth 1, setting 2: ranking [("b5a4", Centipawns(-400)), ("b5c4",
  Centipawns(-400))], the reference [("e8e2", Centipawns(-400)), ("e8e1",
  Centipawns(-400))]`;
- games on kept tables: `rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq
  e3 0 1 at depth 4 on 1 MiB: the first variation scores Centipawns(-100), the
  reference Centipawns(0)`.

With the reference standing in for the search
(the four tests `the_reference_standing_in_passes_*` of `moved.rs`), every
check of the corpus and the deep cases passes on the reference's own
answers. They run weekly now: it shows the checks accept an honest
search, and it times the reference's share of the comparisons until
fisher-esh.5 activates them.

**Folded in by fisher-qd7:** the checks of `table_positions` on the whole
corpus are judged by the third form too, with their stand-in in the weekly
part `deep-table`
([`table_positions/`](#table_positions) under fisher-qd7).

### How long the third form takes

The third form alone, in release, one case per process, on the machine
above (`print.rs` with `PRINT_CUTOFFS_INSIDE`):

| Case | Depth 4 | Depth 5 |
|---|---|---|
| Starting position | under 0.1 s, 11,222 nodes | 0.1 s, 41,467 nodes |
| Perft position 2 | 1.8 s, 321,604 nodes | 25.4 s, 4,863,791 nodes |
| Perft position 3 | under 0.1 s | 0.1 s |
| Perft position 4 | 0.2 s | 1.3 s |
| Perft position 5 | 0.5 s | 1.3 s |
| Perft position 6 | 0.9 s | 11.7 s |

Perft position 2 at depth 3, which took the form with cutoffs past the
horizon 1052 s, takes it under 2 s (211,531 nodes).

These are after the review of pull request #228, which matched the quiet
moves that caused a cutoff by their squares instead of by the position they
reach. That changed no score; on perft positions 2 and 6 at depth 5 it
played 4% and 8% fewer moves. The weekly times below were measured before
it. Run again locally after it, all five at once, each took 3% to 16%
longer than below, the pin included, though its slower form does not use
those moves: the machine was busier, so the runner was not measured again.

The weekly tests, in release, on the machine above (several at once), and
on the weekly Ubuntu runner:

| Test | Here | Runner |
|---|---|---|
| The third form against the form with cutoffs past the horizon on the comparison corpus | 247 s | 558 s |
| The moved checks on the whole corpus, the reference standing in | 67 s | 149 s |
| The moved checks on the six perft positions at depths 4 and 5, the reference standing in | 440 s | 827 s |
| The moved checks on the three walk endpoints at depth 4, the reference standing in | 5 s | 12 s |
| The moved checks on the 100 published mates at depth 4, the reference standing in | 234 s | 565 s |

Together they would pass the 40 minutes of one job on the runner, beside the
published suite's own steps (the reference's pass over the 100 mates at
depth 3 alone took 891 s in run 46735345709). So the weekly workflow runs
three jobs in parallel, each with its own 40 minutes:
`scripts/checks/check-published-suite published` (today's steps, with the Syzygy
download), `deep` (the pin, the corpus, the walk endpoints and the mates)
and `deep-perft` (the perft positions). In run 46775530544 on this branch
the three jobs took 19.6, 22.0 and 14.3 minutes from start to end, toolchain
and build included; the runner took 1.9 to 2.4 times as long as the machine
above on each test. With these cases active, the old comparisons of
`published` go (163 s here), and the four stand-ins give way to the exported
tests.

Once fisher-esh.5 activates the comparisons of the search, each exported
test takes the place of its stand-in in the same part: the reference's share
stays as measured here, and the search's own time is added to it. That
share is unknown until the search looks past the horizon. If a part then
passes its limit, it is split again; no depth is lowered.

## Restaged tests outside fisher-esh.3 (fisher-qd7)

Restaged on 2026-12-01 by fisher-qd7, by an author who implements none of
fisher-esh.5 (D140, D145, D152): the tests outside fisher-esh.3's paths
whose values or positions assumed a search that stops at the horizon. Each
now either holds whether the search stops at the horizon or looks past it,
or has a successor judged past the horizon, ignored until fisher-esh.5,
which deletes the test it replaces. Every new value came from the reference
past the horizon (`print`, with `PRINT_WITHOUT_CUTOFFS` unless the case says
cutoffs, and reference.py `--past-the-horizon`), from a hand count that
holds either way, or from published counts; none came from fisher's search.

### Two positions for node counts and depths

- **The blocked pawns**, `4k3/8/8/p7/P7/8/8/4K3` with either side to move,
  replace the starting position wherever a test needs the total of depth 2
  or later (fisher-esh.3 used them for `go-nodes.uci`, above). No capture,
  promotion or check is possible within five plies, so nothing is tried past
  the horizon there: depth 1 plays 5 moves and depth 2 14 more, whatever the
  order of moves (19 since the `go`), and plain minimax plays 5, 30, 200,
  1356 and 9244 moves at depths 1 to 5, with and without looking past the
  horizon, deepest ply equal to the depth. The starting position's nodes 20,
  79, 80 and 81 of the schedules are their 5, 19, 20 and 21.
- **The fork**, `3r3k/6p1/8/1p4N1/N7/3P4/8/7K b - - 0 1`, replaces the
  puzzle of `deepening`'s tests (`5r1k/pp4pp/5p2/1BbQp1r1/7K/7P/1PP3P1/3R3R
  b`), which past the horizon scores mate 2 by c5f2 already at depth 1 with
  229 nodes (cutoffs), so its depths 1 and 2 no longer choose different
  moves. Found by hand against the reference. After any Black move White
  has no capture and is not in check, so depth 1 plays its 15 legal moves
  either way: b5a4 alone best, cp 300, variation b5a4. Past the horizon
  depth 2 answers b5a4 with Ng5f7+, which forks the king and the rook: d8d3
  alone best, cp 100, 647 moves without cutoffs. Today's search keeps b5a4
  at depth 2.

### Values that hold either way

| Test | Before | After |
|---|---|---|
| `search.rs` `starting_position_depth_two_counts_only_moves_played` | starting position, 59 | `depth_two_counts_only_moves_played`: blocked pawns, 14 |
| `search.rs` `checks_for_an_interrupt_before_each_node` | starting position, 59 nodes, interrupts at 1, 2, 22, 59 | blocked pawns, 14 nodes, at 1, 2, 7, 14 |
| `search.rs` `tied_root_moves_keep_legal_order_across_the_last_requested_place` | `7k/q7/8/8/8/8/8/R6K w`: a1a7 500, a1a2 and a1a3 -400 | `7k/n7/8/8/8/8/8/R6K w`: a1a7 500, a1a2 and a1a3 200; 15 nodes both ways. Past the horizon the queen takes a rook left on the a-file: a1a2 scores -900 |
| `deepening` `reports_totals_from_the_start_of_go` | starting position, 20 and 79 | blocked pawns, 5 and 19 |
| `deepening` `node_limit_counts_entries_even_when_a_depth_is_interrupted` | limits 0, 19, 20, 21, 78, 79 | 0, 4, 5, 6, 18, 19 on the blocked pawns |
| `deepening` `depth_is_clamped_before_narrowing`, `the_first_limit_reached_ends_search` | 79, [20, 79]; limits (1, 79), (2, 20) | 19, [5, 19]; (1, 19), (2, 5) |
| `deepening` clocks: `missing_clock_keeps_the_default_or_explicit_depth`, `the_other_colors_clock_does_not_limit_white`, `a_request_without_any_limits_finishes_the_default_depth` | starting position: 20, 79, 80..=9762, up to 216,365 more | blocked pawns: 5, 19, 24..=219, then 5 to 1356 more |
| `deepening` `the_other_colors_clock_does_not_limit_black` | `7k/8/5K1Q/8/8/8/8/8 b`: cp -900 at depth 2, mate -1 after | blocked pawns, Black to move: past the horizon Qg7 is already checkmate at depth 2 there (D141) |
| `deepening` `forecasts_with_the_duration_of_the_last_depth`, `longer_second_depth_refuses_depth_three`, `shorter_second_depth_admits_depth_three` | readings at 20, 79, 81; 80, 79, 80 entered | at 5, 19, 21; 20, 19, 20 |
| `deepening` `running_out_of_search_time_inside_depth_two_keeps_the_puzzle_move` | puzzle: readings at 30 and 60, 59 entered, g5g2 | fork: at 15 and 20, 19 entered, b5a4 |
| `deepening` `expiry_or_interrupt_inside_depth_two_keeps_the_puzzle_move` | puzzle: every 60 nodes, readings 0, 30, 30, 60, g5g2 | fork: every 20, readings 0, 15, 15, 20, b5a4 |
| `deepening` `expiry_inside_depth_three_keeps_the_second_variation` | every 81, 80 entered, 20 and 79 | blocked pawns: every 21, 20 entered, 5 and 19 |
| `deepening` `reads_elapsed_time_at_depth_boundaries_and_every_1024_nodes`, `counts_entries_until_nodes_or_movetime_refuses_entry` | starts with 20, 79; expiry at 81 | blocked pawns: 5, 19; expiry at 21 |
| `deepening` pondering: `ponderhit_keeps_the_clock_from_go_after_expiry`, `depth_limit_ends_the_work_while_pondering`, `ponderhit_keeps_movetime_from_go_after_expiry` | schedules at 20, 79, 80, 81 | blocked pawns at 5, 19, 20, 21 |
| `deepening/tests/game.rs` `the_variation_of_an_earlier_go_does_not_break_ties` | after 1.e4 e5 2.Nf3: a7a6 at cp 0 | `8/8/8/3K4/4N3/k3p3/6B1/8 b`: a3b2 at cp -500 |
| `uci/tests/staged/pondering.rs` | a comment citing 59 and 79 | the comment; `nodes 30` falls inside depth 2 either way |

The last but one: past the horizon Nxe5 is seen at depth 1 after 2.Nf3, so
a7a6 scores -100 and d7d6 is the first equal-best move at depths 1, 2 and 3
(cp 0, cutoffs), and the earlier `go` could send the first move itself. The
new position was found by a seeded search against both forms of
reference.py and checked with `print`: no Black capture or check, and after
no Black move can White take, so every move scores -500 to depth 1 either
way and a3b2 is first in fisher's legal order; to depth 3 e3e2 alone is
best, +300, both ways.

Unchanged because they hold either way: the depth-1 tests at the starting
position (20 nodes), the nodes and clock readings inside depth 2 (21 to 30),
the interrupts inside the puzzle's depth 1 (15 and 14 nodes), the mate in one
and the free capture of `search.rs`, the first ten mates in two at depth 4,
and the starting position's equal scores at depths 1 and 2 (every root move
cp 0 past the horizon too, 477 nodes without cutoffs).

### Successors judged past the horizon

Each is ignored until fisher-esh.5, which deletes the test in the second
column.

| Successor | Replaces | Expected |
|---|---|---|
| `search.rs` `stalemate_on_the_horizon_scores_0_past_it` | `stalemate_is_avoided_before_the_horizon_and_scored_as_material_on_it` | depths 1 and 2: cp 900 by b5a6 alone (the seventh exchange) |
| `search.rs` `quiet_move_beats_a_capture_taken_back_past_the_horizon` | `quiet_move_beats_a_capture_that_allows_a_recapture` | depth 1 cp 700, not d1d5 (the first exchange); depth 2 cp 800 by d1c2 or d1c1, which win the pawn on c6 past the horizon |
| `search.rs` `free_knight_capture_keeps_the_remaining_material_past_the_horizon` | `free_knight_capture_keeps_the_remaining_material_after_a_reply` | cp 1500, the variation replayed past the horizon |
| `search.rs` `depth_one_searches_each_legal_move_past_the_horizon` | `depth_one_counts_each_legal_move_from_the_published_positions`, which stays exact until then (depth-1 nodes = published D1 count) | one variation per root move = published D1 count, and at least that many nodes (D144) |
| `deepening/tests/search.rs` `reports_the_finished_depth_before_the_best_move_past_the_horizon`, `explicit_limits_can_search_beyond_four_plies_past_the_horizon` | the same tests without `_past_the_horizon`, which keep the totals of `../uci-depth-and-nodes/` until then (1, 23, 24..=75, 25..=857, 26..=3138; `nodes 3138`) | the forced position `7k/8/5K1Q/8/8/8/8/8 b`: 1, 23..=33, 24..=85, 25..=1075, 26..=3276; `nodes 3276`. The reference without cutoffs plays 1, 32, 52, 990 and 2201 moves at depths 1 to 5 (as for `go-nodes.uci` above) |
| `deepening` `the_fork_keeps_the_last_finished_depth_past_the_horizon` | `puzzle_keeps_the_last_finished_depth` | the fork; depth 1 as above; interrupted at node 20: 19 entered, b5a4 with no ponder move; finished: depth 2 between 30 and 662 nodes, cp 100, variation from d8d3, and a second move, the ponder move, that is one of the four replies the reference scores best after d8d3 (a4b2, a4b6, a4c5, g5f7, cp -100 for White) |
| `draws/staged.rs` `the_staged_root_scores_past_the_horizon_with_earlier_positions`, `the_staged_root_scores_of_the_openings_past_the_horizon` | `the_staged_root_scores_with_earlier_positions_and_a_table_of_no_entries` | `draws-root-scores.tsv` (below), and `past_the_horizon::compare` at each depth |
| `table_positions/`: every check that runs the search, with `_past_the_horizon` added to its name, and the six corpus checks also `..._on_the_whole_corpus_past_the_horizon` | the same test without it | the reference past the horizon (below) |

`draws/staged.rs`'s other two comparisons (the corpus with no earlier
positions, and `ROOTS`) were moved by fisher-esh.3: the corpus checks of
`moved.rs` with the draws by rule, and the roots in the small corpus.
fisher-esh.5 deletes them too.

### The staged root scores of `../draws/`

[`draws-root-scores.tsv`](draws-root-scores.tsv) holds every root move of
the 13 finished depths of `../draws/root-scores.tsv` past the horizon, in
its fields: 374 root moves. [`draws-root-scores.py`](draws-root-scores.py)
wrote it. The roots of `fifty-moves` and `insufficient-material` come from
reference.py `--past-the-horizon` with the earlier positions, which plays
every move, and `print` without cutoffs gives the same scores at every
depth; a variation is literal where exactly one reaches its score. The two
openings come from `print` with cutoffs past the horizon (D152), as
fisher-esh.3 took them for `draws/opening-4-*.uci`, and agree with its
counts: from the FEN 28 root moves at cp 1400, 7 at cp 1300 and one at cp
600 at every depth; with the moves 28, 6 and one, and a2b1 at cp 0, the
third occurrence, its variation a2b1 alone. What changes past the horizon:
in `insufficient-material` Bxc3 reaches king and bishop against king, and
Ke2 and Kd1, after which Black takes the bishop and the king takes the pawn,
king against king: cp 0, both draws by rule; Bf4, Kf2 and Kf1 lose the
bishop, cp -100. The openings' 1500, 1600 and 1200 go.

`the_reference_past_the_horizon_gives_the_staged_root_scores_of_small_roots`
checks the small roots on every commit (86 root moves);
`the_reference_past_the_horizon_gives_the_staged_root_scores_of_the_openings`
checks the 288 of the openings with the third form (D153), which gives
every row the form with cutoffs past the horizon wrote: 0.25 s in release,
in the release step of `scripts/check` (20 s with the form that wrote
them).

### `table_positions/`

Every check there is judged by a `Reference`: `AtTheHorizon`, plain minimax
as before, or `PastTheHorizon`, the reference without cutoffs with the draws
by rule. The checks of positions now run both. Each check that runs the
search has a successor named `..._past_the_horizon`, ignored until
fisher-esh.5, that runs the same body with `Reference::PastTheHorizon` and
its positions; the corpus checks there visit the roots given alone of the
small corpus of `staged.rs` (D152). The six corpus checks (from an empty
table with `TRANSPOSED`, filled two plies before, filled by a deeper
search, from a small table, after an interrupted search, and every
reported variation) also keep the whole corpus at today's depths with the
same table setups, judged by the third form
(`Reference::PastTheHorizonWithCutoffsInside`, D153), in successors named
`..._on_the_whole_corpus_past_the_horizon` (the review of pull request
#230: a stale bound that a search two plies earlier leaves on a seeded walk
escapes the small corpus). Where a property failed past the horizon, the
positions changed:

- **`DEEPER_ENTRY`** (`4k3/8/2p5/3p4/8/8/8/3RK3 w`): past the horizon Rxd5
  cxd5 is seen with one ply left, so it scores +300 to one ply and to two.
  `DEEPER_ENTRY_PAST_THE_HORIZON` is `7k/8/8/8/3p1n2/8/8/3R2K1 w`, chosen by
  hand: Rxd4 alone scores +200 to one ply and every other move but Rd3 +100;
  to two plies Black answers Rxd4 with Ne2+, a quiet check that forks the
  king and the rook (not tried past the horizon, D142), and after the rook
  is taken king and knight against king is a draw by rule: 0. The best moves
  to two plies, +100, are the quiet rook and king moves after which Black has
  no capture and no check. `DeeperEntry` now records the four scores each
  check needs (300, 400, 300, -100 before; 100, 200, 100, 0 past the
  horizon).
- **`MATES` and `IS_MATED`** keep their positions; past the horizon the
  mates are seen one ply earlier (D141), so their first depths are 3 and 4,
  not 4 and 5. At the first depth plus 2 the reference gives the same mates
  as before (mate 2 and mate 3 for the fast and slow root moves; mate -3 for
  a7a6 and mate -2 for a7a5). `each_mate_is_reached_at_two_plies` now also
  checks that one ply less does not see the mate.
- **`INTERRUPTED`** (perft position 2) keeps its property, but the reference
  without cutoffs does not finish it. `INTERRUPTED_PAST_THE_HORIZON` is
  `2K2k2/4q3/1b6/5B2/8/2R5/3r4/Q7 w`, found by a seeded search over two
  kings, queens, rooks and bishops: 39 legal moves, none a check, each
  leaving at least 19 replies; cp 0 to two plies, 13,039 nodes.
- **`for_a_game.rs`'s `INTERRUPTED_GO`** plays up to 270 moves to depth 1
  past the horizon, so the 21st move asked can fall inside depth 1. Its
  successor uses the fork, whose depth 1 plays 15 and whose best move
  changes at depth 2 (`the_interrupted_go_past_the_horizon_finishes_depth_one_first`
  checks both now).
- **`TRANSPOSED`** (until fisher-esh.13 staged a smaller position, which
  both forms judge), the knights' game from the starting position, the roots
  two plies after the corpus's, and the tie after c2c3 are judged by the
  third form: the form without cutoffs did not finish one of the two-ply
  roots in nine minutes. The tie after c2c3 holds past the horizon (b4a6,
  b4c6 and d7d5 at cp 0, b4a6 first) with the form with cutoffs past the
  horizon (2.2 s in release) and with the third form (0.05 s), which the
  release step of `scripts/check` runs.

Unchanged and checked past the horizon now: `TWO_CAPTURES` ties at depth 1
(d1d5, h3g5) and at depth 3 across the second place (h3g5 at 800, four
moves at 700), the free queen's tie of quiet moves below the root, the
shared slot, the same hash, the bound position's variation of three plies,
and the losing capture and its colors swapped to depth 4.

Not checkable before fisher-esh.5: whether its search still returns bounds
away from the score at `MINOR_PIECES` and the losing captures
(`the_sequence_positions_return_bounds_away_from_their_scores_past_the_horizon`),
whether it still reaches `TRANSPOSED`'s transposition, whether depth 3 at
`TIE_AFTER_THE_PREVIOUS_VARIATION` still begins c2c3 b4c6, and whether
`FIRST_VARIATION_SAMPLE` still shows a difference. Each test says what to do
if not.

### Seen failing

Run with `--ignored` in release on fisher at `87a0d00` with these changes,
36 of the 47 successors that run the search fail on today's search: every
one of `with_table.rs` but one, on the small corpus and on the whole corpus,
both sequences, the deeper entry, the mates, the interrupted positions, the
earlier roots and games, the staged root scores of `../draws/`, the
stalemate and the recapture of `search.rs`, and the fork of `deepening`.
These 11 pass, because on their positions today's search already gives what
they ask:

- `a_remembered_move_is_played_from_the_position_in_hand` (the free queen:
  nothing past the horizon changes Rxa7),
  `a_fail_low_keeps_the_move_of_an_existing_entry`,
  `a_table_move_that_captures_does_not_become_a_killer_move` (beta at 0,
  which the capture reaches either way),
  `a_finished_root_stores_its_best_score_at_two_variations` (only two
  different scores are asked), `a_bound_at_alpha_does_not_answer_alpha_minus_one`
  and `an_interrupted_search_leaves_nothing_false_below_it` (`TWO_CAPTURES`
  and `LOSING_CAPTURE` score the same either way at their depths), and
  `the_sequence_positions_return_bounds_away_from_their_scores`: each runs
  the same body as the test it replaces, which fisher-cba.4, fisher-cba.7
  and fisher-cba.8 showed failing on their broken copies; only the
  reference and the positions differ. The review of pull request #230 saw
  each fail on a broken copy outside the checkout.
- `free_knight_capture_keeps_the_remaining_material_past_the_horizon`: the
  same score either way.
- `depth_one_searches_each_legal_move_past_the_horizon` and the two forced
  position successors of `deepening/tests/search.rs`: their bounds are
  wider than today's exact counts, which the tests they replace keep until
  fisher-esh.5.

### Where the slow ones run

- **The release step of `scripts/check`**: the tie after c2c3
  (0.05 s) and the staged root scores of the openings (0.25 s), both with
  the third form.
- **Before fisher-esh.5**, the weekly part `deep-table` ran
  `the_reference_standing_in_passes_the_table_checks_on_the_whole_corpus`
  to time the reference's share of the six whole-corpus checks. The test
  took 119 s in release on the machine above and 254.78 s on the weekly
  runner. On the runner the test and compilation together took 275 s, and
  the job took 4.9 minutes with toolchain setup included. In that run
  `published`, `deep` and `deep-perft` took 13.5, 15.4 and 17.8 minutes.
  [Weekly run 46883473171](https://github.com/fernandobandeira/fisher/actions/runs/46883473171).
- **With the search active**, `deep-table` runs three whole-corpus checks
  and the staged root scores of the openings. `deep-table-kept` runs the
  other three whole-corpus checks and the knights' game. Each check runs in
  its own release process. The openings supply the earlier positions of the
  game, which the stand-in never exercised. The openings took 4.38 s and
  the knights' game took 0.62 s, measured by the test runner. The full jobs
  took 17m 30s for `published`, 17m 25s for `deep`, 16m 40s for
  `deep-perft`, 3m 18s for `deep-table` and 1m 07s for `deep-table-kept`,
  all at the same depths.
  [fisher-esh.5 weekly run at `b42449b`](https://github.com/fernandobandeira/fisher/actions/runs/47133336502).

## The Syzygy values (fisher-esh.8)

Restaged on 2026-12-02 by fisher-esh.8, by an author who implements none of
fisher-esh.5 (D140, D150): the values and sessions that fisher-wkh.4 staged
for fisher-wkh.5 and fisher-wkh.6 from the reference that stops at the
horizon, and the checks of `search` and `deepening` that compare the search
with the tables against them. Each check now either holds whether the search
stops at the horizon or looks past it, or has a successor judged past the
horizon with the tables (`Rules::Tables`), named as it is with
`_past_the_horizon` added and ignored until fisher-esh.5, which deletes the
check it replaces. The bench check of `deepening`'s Syzygy tests, pinned at
240,735 nodes, is left alone: it moves with fisher-esh.5's own bench update.

### Where the values come from

- **Two witnesses, as fisher-wkh.4 had.** `../syzygy/search/reference.py`
  gained `--past-the-horizon`: its step 2, the horizon scored by material,
  becomes the rule of D141, D142 and D151 as `../searchmoves/reference.py
  --past-the-horizon` applies it, and the tables are probed inside the depth
  only, as before (D128, D142). Without the switch it prints what it printed
  before: `search.py sessions`, run again in a staging directory as
  `../syzygy/search/README.md` says, wrote `root-scores.tsv`,
  `reference.txt` and the sessions of `../syzygy/sessions/search/` byte for
  byte. Without tables it gives the scores of
  `../searchmoves/reference.py --past-the-horizon` (won-capture at depths 1
  and 2, checked by hand). `search.py sessions --past-the-horizon`, in the
  same staging directory, wrote
  [`syzygy/root-scores.tsv`](syzygy/root-scores.tsv),
  [`syzygy/reference.txt`](syzygy/reference.txt) and
  [`syzygy/uci/`](https://github.com/fernandobandeira/fisher/tree/da7bad3bc64928a7f223fa15ccb6338633d7cd2b/expectations/past-the-horizon/syzygy/uci), with the same checks as before: 688 rows,
  D137 on random-3:320 with DTZ and with the WDL files alone, a best score
  that no remembered score can change at every depth of every session with
  tables, and a `tbhits` that is surely positive or surely 0.
- The reference in the tests of `search` that looks past the horizon with
  the tables, probing through shakmaty-syzygy, gives every score and every
  literal variation of `syzygy/root-scores.tsv`
  (`the_reference_past_the_horizon_gives_every_staged_root_score`, by
  default, 688 root moves), and every literal variation replays past the
  horizon (`every_staged_variation_replays_past_the_horizon`; 70 of them run
  past the depth). The check asks the third form (D153), 0.3 s in debug;
  the form without cutoffs gives every row too, in 2.2 s, too long for a
  test run once per mutant, and python-chess's reference, which wrote the
  rows, has no cutoffs.
- The other new values come from the reference past the horizon in the
  tests of `search`: without cutoffs on the small roots, and with cutoffs
  inside the depth (D153) on the published perft positions, where the form
  without cutoffs does not finish perft position 2 (D152). None came from
  fisher's search.

### What changes in the staged values

Of the 688 root moves, 178 change score (87 of the 344 with tables) and 112
change variation. The 26 rows that are not robust are the same 26 as
before, so the robust rows are still 318. The best score of the sessions
with tables changes at 4 records of 3 sessions:

| Session | Old | New |
|---|---|---|
| `won-capture.uci` | `d1 cp 400 tbhits 0 pv d4e5` | `d1 cp 300 tbhits 0 pv {pv}`: White's king takes the knight after d4e5 past the horizon, so d4e5 scores cp 100; d4e3, f2e4, f2d3, f2h1 and f2d1 share cp 300 |
| `won-capture-mate.uci` | `d1 cp 1000 pv h5h7`; `d3 cp 19999 pv h5h7` | `d1 cp 1000 pv {pv}` (f6f7 ties h5h7); `d3 mate 2 pv {pv}`: the checkmate at ply 3 is found on the horizon (D141), beyond the table's bound |
| `lost-capture.uci` | `d3 cp -700 pv {pv}` | `d3 cp -1000 pv {pv}` |

Records shortened as in [Every changed session](#every-changed-session-old-and-new),
with `tbhits` kept. Every `bestmove` stays. `won-capture-castling.uci`,
`drawn-capture.uci` and `castling-right-kept.uci` keep every record, so they
have no successor; their depth 1 already reads `tbhits 0`. The six sessions
without a path all change (as fisher gives every root move's score there);
their successors are in `syzygy/uci/`, and `syzygy/reference.txt` holds every
root move's old and new score beside them.

### The successors

| Successor | Replaces | Expected |
|---|---|---|
| `syzygy/past_the_horizon.rs` `the_search_gives_all_344_staged_scores_without_remembered_entries_past_the_horizon` | `the_search_gives_all_344_staged_scores_without_remembered_entries` | every row with tables of `syzygy/root-scores.tsv`, its literal variations, each variation replayed past the horizon (`verify_past_the_horizon_drawn_by`, D137's table scores) |
| `..._the_318_robust_scores_with_remembered_entries_past_the_horizon` | `the_search_gives_the_318_robust_scores_with_remembered_entries` | the 318 robust rows of `syzygy/root-scores.tsv`, the same way |
| `the_search_uses_the_staged_ranks_with_and_without_dtz_past_the_horizon` | `the_search_uses_the_staged_ranks_with_and_without_dtz` | the root moves searched at depth 1, each once, are exactly those of the best rank (`raw_root_scores`, at both horizons since the review of pull request #232); depth 1's nodes: exactly those moves before; now at least those and at most each of them plus every move the reference past the horizon plays below it, nothing cut off (D144). The ranks, the table scores of D154, the one-move variations and the hits are as before |
| `the_search_ranks_the_staged_five_piece_roots_past_the_horizon` | `the_search_ranks_the_staged_five_piece_roots` (weekly) | the same, on the 5-piece roots |
| `below_the_staged_table_roots_the_search_follows_d137_past_the_horizon` | `below_the_staged_table_roots_the_search_follows_d137` | the raw scores of the best rank at depths 1 to 3 equal `past_the_horizon_with_tables`, not `plain_minimax_with_tables`: on random-3:295 at depth 3, f6g6 scored 500 (the checkmate on the horizon scored by material) and scores mate at ply 3 (99997); the hits are as before |
| `wdl_only_keeps_probing_for_a_win_when_dtz_is_needed_past_the_horizon` | `wdl_only_keeps_probing_for_a_win_when_dtz_is_needed` | the reference past the horizon with the WDL files alone (`Rules::WdlTables`, new) at depth 2: at `5k2/8/4K3/4p3/8/8/8/8 w`, e6d5 and e6f5 scored -100 and score 0 |
| `the_search_compares_with_the_table_reference_on_published_perft_roots_past_the_horizon` | `the_search_compares_with_the_table_reference_on_published_perft_roots` | the third form with the tables at depths 1 to 3: at perft position 2 at depth 1, a1b1 scored cp 0 and scores cp -300 |
| `multipv_fills_the_requested_lines_in_tablebase_rank_order_past_the_horizon` | `multipv_fills_the_requested_lines_in_tablebase_rank_order` | the nine root moves of the two best ranks searched, each once (`raw_root_scores`, at both horizons since the review of pull request #232); nodes 9 before; now 9 to 10, the bound above for those nine |
| `deepening` `tablebase_search_reports_match_the_six_staged_sessions_past_the_horizon` | `tablebase_search_reports_match_the_six_staged_sessions` | the three successors of `syzygy/uci/` and the three sessions that keep every record |

The node bound (`nodes_within`) takes, for each root move the search plays,
the reference's node count past the horizon from the position it reaches,
which plays every move there. A search with cutoffs over the same moves plays
a subset of them; where a root move reaches a draw by rule the search plays
nothing below it, so the bound is loose there, never too tight.

D154 says that at a ranked root fisher reports the table score and "still
reports no move beyond the searched depth". The successors keep the one-move
variations of depth 1 at a ranked root, as the checks they replace do. No
root move of the 103 roots of `../syzygy/search/root-ranks.tsv` scores a
checkmate past the horizon at depth 1 (`reference.py --past-the-horizon`),
so D143 and D154 do not meet there.

### Values that hold either way

| Test | Before | After |
|---|---|---|
| `deepening` `an_interrupted_depth_counts_its_successful_tablebase_probe` | won-capture; node limit 15, its 14 legal moves and the position after d4e5 at depth 2, where d4e5 was depth 1's only best move | drawn-capture, whose depth 1 is d3e5 alone at cp 600 either way; the limit is depth 1's total plus 1, read from depth 1 searched alone, since past the horizon that total depends on cutoffs (D145); at depth 2 d3e5, tried first, reaches the knights against the king, a draw the tables give: hits 0, then 1 |

Unchanged, because they hold either way; the reference past the horizon
gives the values they assert (the six `kept_` tests of
`syzygy/past_the_horizon.rs`, by default):
the checkmate at the fifty-move limit (Qg7 mate 1, the other root moves 0),
the repeated won root (after c6c5 nothing is tried past the horizon: 1
node), the lower rank with more material (Qh5's score is the best of any
root move, cp 400), the queen against the rook (the best searched score below
the table win is cp 900, so the bound decides), the five-piece root (Kxg7 at
cp -19999 with either reference, 1 hit), and depth 0 (cp 200, 0 nodes). The
rest of the Syzygy tests of `search` and `deepening` check the tables, the
ranking, the transposition table, errors and the replay, which do not depend
on the horizon, or check the reference that stops at the horizon, which
stays.

### Nothing is probed at the horizon or past it

D142 forbids a probe past the horizon (Stockfish 19's `qsearch` does not
probe either). The comparison that fails if a position past the horizon
probes the tables lands here, not in fisher-esh.5: it holds for today's
search and must hold for fisher-esh.5's, so it runs now, on every commit.

`no_position_at_the_horizon_or_past_it_is_probed` (`syzygy/past_the_horizon.rs`)
runs the search on roots outside the tables at depths where no position
inside the depth meets D128's conditions. There, every position the tables
could hold is at the horizon or past it. It makes two observations, each
against the search with no table loaded:

- **Successful probes.** With the committed tables the result is the same
  and the search counts no successful probe.
- **Probe attempts.** With a copy of the committed set in which every file
  is corrupt (the bad-magic files of `../../fixtures/syzygy/broken/`, under
  each of the 70 names), the result is the same and the depth finishes. A
  probe that reads any table of at most four pieces ends the depth with the
  reader's error, whether its result is used, counted or dropped. The
  search exports no count of probe attempts, and none was added: that would
  be code outside the tests.

**The bounds it covers.** A search sees a probe only at a position it
enters, under the bound it enters with. So each root is searched at each of
its depths alone, twice (from the reviews of pull request #232):

- with every root move asked for, so each root move is searched with no
  bound;
- with one variation, as UCI asks by default, so every root move after the
  first is searched with the best score so far as its bound.

A position at the horizon is then entered with these bounds:

| Depth, variations | Lower bound | Upper bound |
|---|---|---|
| 1, every root move | none | none |
| 1, one | none | none, then finite |
| 2, every root move | none | none, then finite |
| 2, one | none or finite | none or finite, and both finite below a root move after the first and a reply after the first |
| 3, either | as at depth 2, one ply further down | as at depth 2, one ply further down |

Which bounds a root reaches at a table position depends on the order in
which the search tries moves. So a companion test fixes the windows
instead (from the fourth review of pull request #232).
`no_window_at_the_horizon_probes_the_tables` gives `search` each position
on each line below as a position at the horizon, with no ply of depth left,
at its ply on the line. It uses seven windows: no bound, a lower bound
alone, an upper bound alone, both bounds wide apart, the null window
(-1, 0), and the null windows just below and just above the position's own
score. It makes the same two observations against the search with no table
loaded: 19 positions, 133 searches. It reaches `search`, which is private
to the crate, from the tests of `search` without new code.

Broken copies that probe at the position at the horizon only when its lower
bound is finite, only when its upper bound is finite, only when both are, or
only on a null window fail both tests, each with the result used and with it
dropped. The copy gated on both bounds finite fails the root-based test on
`8/4Pk2/...` and `8/K7/Q3q3/...`, both at depth 2 with one variation.
The companion test fails it on the first line's position with no help
from the order of moves. See [Seen failing](#seen-failing-1).

**The roots,** with a line from each to a position the committed tables
hold, its ply, and the depths searched. The test checks each line: the
root is outside the tables, nothing before the end of the line has four
pieces, the forced positions have one legal move, the committed tables hold
the end, and no position inside the deepest depth meets D128's conditions.

| Root | Line | Ply | Depths |
|---|---|---|---|
| the five of `../syzygy/search/` | d4e5, h5h7, h1h2, d3e5, c5c6 | 1 | 1 |
| `4r1k1/8/8/4p3/3P4/8/8/3R2K1 w` | d4e5 e8e5 | 2 | 1, 2 |
| `5k2/7K/5q2/2p3Q1/3r4/8/8/8 b` | f6g7 g5g7 f8e8 g7d4 | 4 | 1 to 3 |
| `7k/8/3p4/8/3R1p2/8/8/K7 w` | d4d6, and d4f4 | 1 | 1 |
| `8/Kr6/6k1/8/8/6P1/2p5/1R6 w` | a7b7 c2b1q | 2 | 1, 2 |
| `8/4Pk2/5bR1/8/6p1/8/8/6K1 b` | f7e7 g6g4 | 2 | 1, 2 |
| `8/K7/Q3q3/8/4r3/1k6/8/4R3 w` | e1e4 e6e4 | 2 | 1, 2 |

- The five roots of `../syzygy/search/` reach a table position at ply 1, so
  at depth 2 that position has a ply of depth below it, and D128 probes it.
  They run at depth 1 only.
- The `5k2/7K/...` root came from a seeded search over random positions.
  f6g7 checks and leaves White one legal move, Qxg7+. That move checks and
  leaves Black one legal move, Ke8. With every root move asked for, each of
  those positions is searched with no bound, and so is the position after
  Ke8, where every capture is tried. Qxd4 then reaches king and queen
  against king and pawn, four pieces, at ply 4. No position within two plies
  of the root has four pieces, so it is the one root searched at depth 3.
- `7k/8/3p4/...` came from the second review: with one variation the rook
  capture searched second enters the table position with a finite upper
  bound.
- `8/Kr6/...` came from the third review: at depth 2 with one variation the
  position after Kxb7 cxb1=Q is entered with a finite lower bound.
- `8/4Pk2/...` came from a seeded search over 3,000 random six-piece roots
  with at least three two-capture lines to four pieces. It is the first
  root where the copy that probes only with both bounds finite fails the
  root-based test, at depth 2 with one variation.
- `8/K7/Q3q3/...` came from the fourth review: at depth 2 with one
  variation the search enters ply 2 with the null window (499, 500), and
  Rxe4 Qxe4 reaches king and queen against king and queen there.

**What it does not see.**

- A probe the reader refuses before reading a file: the position has more
  pieces than the largest table or a castling right, or `syzygy::probe`
  sees a halfmove clock other than 0. Also a probe that reads a file but
  swallows the reader's error as well as its result. None of these can
  change the result or the count.
- A probe at a position that is on none of these lines and that the search
  does not enter on these roots at these depths. That includes a probe gated
  on a ply deeper than these lines reach (past ply 4) or on a depth above 3.
- A probe gated on a window the seven do not give, at a position on these
  lines, for example one made only when the bounds are between 2 and 99
  apart. Positions below the one given to `search` are entered with the
  bounds the search passes them, which depend on its order of moves.

Other checks also fail on a search that probes there. Depth 1 of every
session reads `tbhits 0`. `deepening`'s
`a_failed_table_read_ends_the_legacy_report_stream_without_a_best_move`
needs depth 1 to finish while Rxb3 reaches a corrupt table at the horizon.

### Seen failing

Run with `--ignored` on fisher at `b152ede` with these changes, 6 of the 8
successors run here fail on today's search:

- the 344 and the 318: `won-capture f2e4 at depth 1`, variation `f2e4`, not
  `f2e4 g3f4`;
- D137: `random-3:295`, raw score `{"f6g6": 500}`, not `{"f6g6": 99997}`;
- WDL only: `5k2/8/4K3/4p3/8/8/8/8 w - - 0 1`, `{"e6d5": -100, "e6e5": 0,
  "e6f5": -100}`, not all 0;
- perft roots: perft position 2 at depth 1, a1b1 `Centipawns(0)`, not
  `Centipawns(-300)`;
- the sessions: won-capture's depth 1 reads `cp 300 ... pv {pv}`;
The 5-piece roots were not run here, for want of the download; that
successor runs the body of the 3- and 4-piece one on the 5-piece roots.

The two that pass ask for the root moves searched and a node count within a
bound, both of which today's search meets. Since the review of pull request
#232 the root moves searched are checked exactly (`raw_root_scores`, each
once), for the staged ranks with 3 to 5 pieces, at both horizons, and for
MultiPV. The node bound alone accepted a search that left out a root move
tied in rank and played one more move past the horizon in its place.

Each was seen failing outside the checkout, on a broken copy of the search
with a quiescence search that tries the Capture group and probes nothing:

- **Every root move searched at a ranked root:** `random-3:295: 22 nodes,
  not within 1..=1` and `22 nodes, not within 9..=10`.
- **A tied root move left out, with one more node in its place:**
  - MultiPV: `random-3:295: root moves searched`, e7e5 missing.
  - Staged ranks: f6g5 missing.
  - 5-piece roots: `random-5:659`, b5b4 missing, run with the 5-piece
    tables those roots reach (38 files from `scripts/maintenance/fetch-syzygy`).
  - Before the review the MultiPV successor passed on that copy. The
    staged-ranks one failed only later, at its search of every root move
    (19 variations, not 20).

The same copy without either break passes both, and passes every successor
whose values it can give. It keeps no variation past the depth, so the 344
and the 318 fail on `f2e4 g3f4`. The checks they replace, run on today's
search, pass with the exact root moves too: the 5-piece one with the tables
above.

`no_position_at_the_horizon_or_past_it_is_probed` passes on today's search.
It was seen failing on twelve broken copies outside the checkout, each with
that quiescence search probing the tables. The first eight probe only at
the position at the horizon, gated by its bounds. At d80674f, before the
third review of pull request #232 asked for depths 2 and 3, the copies
gated on a finite lower bound and on both bounds finite passed. The copies
gated on a finite upper bound already failed there, at `7k/8/3p4/...` at
depth 1 with one variation. The two null-window copies passed at 0284796,
before the fourth review. The test stops at the first failure. Searching
each root to the end, the roots that fail each gated copy are listed too.

| Where the broken copy probes | First failure | Roots that fail it |
|---|---|---|
| Lower bound finite, result used | `5k2/7K/5q2/2p3Q1/3r4/8/8/8 b - - 0 1 at depth 3, 255 variations asked: successful probes`, 2 | that root at depth 3, every root move; `8/Kr6/...`, `8/4Pk2/...` and `8/K7/Q3q3/...` at depth 2, one variation |
| Lower bound finite, result dropped | the same: `a table was read: ... KQRvK.rtbw has a bad magic number` | the same four |
| Upper bound finite, result used | the same root at depth 3, one variation: 11 | that root at depth 3 and `7k/8/3p4/...` at depth 1, one variation; `8/Kr6/...` at depth 2, every root move; `8/4Pk2/...` and `8/K7/Q3q3/...` at depth 2, both variation settings |
| Upper bound finite, result dropped | the same: `KRPvK.rtbw has a bad magic number` | the same five |
| Both finite, result used | `8/4Pk2/5bR1/8/6p1/8/8/6K1 b - - 0 1 at depth 2, 1 variations asked: successful probes`, 1 | that root and `8/K7/Q3q3/...` at depth 2, one variation |
| Both finite, result dropped | the same: `KRvKB.rtbw has a bad magic number` | the same two |
| Null window, result used | `8/K7/Q3q3/8/4r3/1k6/8/4R3 w - - 0 1 at depth 2, 1 variations asked: successful probes`, 1 | that root alone at depth 2, one variation |
| Null window, result dropped | the same: `KQvKQ.rtbw has a bad magic number` | the same root |
| At every position it searches | `8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1 at depth 1, 255 variations asked: successful probes`, 10 | |
| Only below the position at the horizon | the same root, 9 | |
| Only four-piece positions at ply 4 | `4r1k1/8/8/4p3/3P4/8/8/3R2K1 w - - 0 1 at depth 2, 255 variations asked: successful probes`, 1 | |
| At every position with a halfmove clock of 0, reading the table but counting and using nothing | `8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1 at depth 1, 255 variations asked: a table was read: ... KPvK.rtbw has a bad magic number` | |

With the committed tables alone, each copy that drops its result passes.

`no_window_at_the_horizon_probes_the_tables` passes on today's search and
fails on all twelve copies. Each but the copy gated on ply 4 fails first
at the position after d4e5 of `8/8/4p3/4P3/3k4/6K1/5n2/8 b`, at ply 1. A copy whose result is used counts
a successful probe there. A copy whose result is dropped reads the corrupt
`KPvK.rtbw` there.

| Copy | First window that fails |
|---|---|
| Lower bound finite | (-200, MAX) |
| Upper bound finite | (-MAX, 0) |
| Both finite | (-200, 0) |
| Null window | (-1, 0) |
| At every position, below the position at the horizon, or reading without using | no bound |
| Four-piece positions at ply 4 | no bound, at the position after f6g7 of `5k2/7K/...` |

On the copy that probes everywhere, `deepening`'s session successor and its
corrupt-table check fail too.

### What it costs

The new tests that run by default take, in debug on the machine above:
`the_reference_past_the_horizon_gives_every_staged_root_score` 0.3 s, and
the rest a few milliseconds each, the probe check's corrupt copy of the
70 files included. Once activated, every successor but
the perft roots takes under a second in debug on the broken copy above. The
perft roots take the third form 11 s in debug and 2 s in release, so that
successor keeps an ignore that says to run it in release mode: fisher-esh.5
adds it to the release step of `scripts/check`.

## The second occurrence in the staged successors (fisher-esh.11)

Fixed on 2026-12-03 by an author who implements none of fisher-esh.5. D121
(fisher-01c.6, fisher-01c.7) is on main: the search scores a position 0 at
its second occurrence when the earlier one lies after the root, as
Stockfish does. The successors above were staged with D119 alone wherever
the root had no earlier positions, so a search that applies D121 could not
meet them. fisher-esh.5 stopped on it: at the fortress
`k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1` at depth 5, with two variations
and carried memory, `h1g1 a8b8 g1h1 b8a8 h1g1` repeats the position after
h1g1 at ply 5. The search scores cp 0, the score
`draws/second_occurrence.rs` works out by hand, and the carried ranking
expected cp -200. This is a staging error, not a new decision: D121 stays.

Every check of the search now judges with D119 and D121
(`Draws::SecondOccurrence`, `Rules::SecondOccurrenceAfter`), the root at
its index in the game. No expected value came from fisher's search: each
comes from the reference with D121, the hand-worked scores of
`draws/second_occurrence.rs`, or the staged rows, which the reference with
D121 is shown to give.

### How the changes were found

A temporary test, not committed, asked the reference under D119 and under
D121 for every root move's score at every case the successors use, at every
depth from 1 to the case's: the small corpus (without cutoffs) and the root
two plies after each of its roots; the comparison corpus and the root two
plies after each of its cases, the perft positions to depth 5, every
position of the seeded walks and the 100 published mates to depth 4 (the
third form); the perft positions to depth 3 with the committed tables
(third form), and the 3- and 4-piece roots of `../syzygy/search/root-ranks.tsv`
to depth 3 with the tables (without cutoffs). D121 changed these, and
nothing else:

| Case | Depth | Old (D119) | New (D121) |
|---|---|---|---|
| `k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w` (the fortress, White to move) | 5, 6 | h1g1, h1g2, h1h2 cp -200; root cp -200 | each cp 0; root cp 0 |
| `k2b4/p1pPp3/P1P1P3/8/8/8/8/7K b` (Black to move) | 5, 6 | a8b8 cp 200 | cp 0 |
| `1k1b4/p1pPp3/P1P1P3/8/8/8/6K1/8 w - - 2 2` (two plies after the fortress) | 5, 6 | g2f1, g2f3, g2h1, g2h3, g2f2, g2g1, g2g3, g2h2 cp -200 | each cp 0 |
| `1k1b4/p1pPp3/P1P1P3/8/8/8/6K1/8 b - - 2 2` (two plies after, Black to move) | 5, 6 | b8a8 cp 200 | cp 0 |
| published mate `009zR`, `3Q4/p1p2ppp/4k3/8/5P2/4P3/Prqn2PP/3R1RK1 b` | 4 | d2f1 cp 100 | cp 0; the root stays mate 2 and d2f3 the published move |

At `009zR`, after d2f1 White checks with d8d5 and d5d8, and the king steps
out and back (e6f6 or e6e7, then e6), an evasion past the horizon that
repeats the position after d2f1 at ply 5 (python-chess 1.11.2 agrees that
the two positions are the same). fisher-esh.5's weekly run of the `deep`
part met it as `d2f1 d8d5 e6e7 d5d8 e7e6`: fisher cp 0, the reference with
D119 alone cp 100. The form with cutoffs past the horizon (D152) gives the
same, cp 100 under D119 and cp 0 under D121 by that very line, and the third
form passes its pin to it under both (359 s in release). The
fortress roots were already judged with D121 by `compare` (fisher-esh.2
gave the small corpus the draws of each case); the D119 values were in the
carried checks of `moved.rs` and in `table_positions`.

### The successors changed

| Successor | What judged it with D119 alone | Values that change |
|---|---|---|
| `moved.rs` `every_moved_check_passes_on_the_small_corpus` | the carried rankings and the carried variation (`root_moves`, `carried_rankings`, `check_single`'s replay and prefixes) at the roots given alone | the fortress at depths 5 and 6, both colors: cp -200 and cp 200 become cp 0 (above) |
| `moved.rs` `every_moved_check_passes_on_all_published_mates_at_depth_four`, its stand-in, `deeper_games_on_kept_tables_keep_the_reference_s_scores` | every check of a root given alone (`check_alone`) and the games' `check_finished` | `009zR` d2f1 cp 100 becomes cp 0 |
| `moved.rs` corpus, perft positions at depths 4 and 5, walk endpoints at depth 4, their stand-ins; the tie, remembered-move and previous-best successors | the same | none |
| `moved.rs` `every_moved_check_passes_on_the_small_corpus`, `every_moved_check_passes_on_the_corpus_with_cutoffs_inside` | the roots given alone and the roots of `draws::staged` (`ROOTS`), and the whole corpus | none |
| `exchanges.rs` `the_search_meets_every_exchange` | `compare` | none |
| `table_positions/` successors (`Reference::PastTheHorizon`, `PastTheHorizonWithCutoffsInside`): among them the six fisher-esh.5 met, from an empty table, from a small table, filled by a deeper search, after an interrupted search, every reported variation, and filled two plies before | the reference, the replay and the prefixes | the fortress and `1k1b4/...` at depths 5 and 6 (above); every-variation flagged h1g2, repeated after `a8b8 g2f1 b8a8 f1g2` |
| `draws/staged.rs` `the_staged_root_scores_past_the_horizon_with_earlier_positions`, `..._of_the_openings_past_the_horizon` | `compare` | none: `the_staged_root_scores_hold_with_the_second_occurrence` (new, release step of `scripts/check`) gives all 374 rows of `draws-root-scores.tsv` under D121 |
| `syzygy/past_the_horizon.rs` successors | the reference with the tables (`Rules::Tables`, `Rules::WdlTables`), the replay of the 344 and the 318, and `nodes_within` | none: `the_staged_root_scores_hold_with_the_second_occurrence` (new, by default) gives all 688 rows of `syzygy/root-scores.tsv` under D121 |
| `deepening` successors | their bounds came from `reference.py --past-the-horizon` (D119) | none: under D121 the reference without cutoffs gives the forced position `7k/8/5K1Q/8/8/8/8/8 b` 1, 32, 52, 990 and 2201 nodes at depths 1 to 5, and the fork, `8/8/8/3K4/4N3/k3p3/6B1/8 b` and the blocked pawns the same scores, nodes and variations as under D119 |

### The forms of the reference

The form without cutoffs, D152's and D153's already took D121 through
`Rules::SecondOccurrenceAfter` (fisher-01c.6). The forms with the Syzygy
tables did not: `Rules::TablesSecondOccurrenceAfter` and
`Rules::WdlTablesSecondOccurrenceAfter` add it, and the second replaces
`Rules::WdlTables`, which only a successor used.
`the_table_forms_with_the_second_occurrence_score_the_fortress_draw` shows
both score the fortress at depth 5 cp 0, where `Rules::Tables` gives
cp -200, and with no table the table form with D121 equals the form with
D121 on the lines of depth 1 of `root-scores.tsv`.

The pins between forms now pin them under D121: D153 against the slower
forms on the small corpus (`scripts/check`), against D152's on the
comparison corpus (weekly) and on the small roots (by default), and against
the form without cutoffs with the tables on the roots of `witness.rs`. They
pass.

### Left with D119 alone on purpose

- The witnesses against python-chess, whose reference scores D119 alone:
  `witness.rs` (every line of `root-scores.tsv`, remembering, the walk
  scored by material, the tables), `draws.rs`'s
  `the_reference_past_the_horizon_gives_the_staged_root_scores_*`, and
  `syzygy/past_the_horizon.rs`'s
  `the_reference_past_the_horizon_gives_every_staged_root_score` and
  `every_staged_variation_replays_past_the_horizon`. They check that the
  reference reproduces the rows python-chess wrote; the new checks above
  show the rows hold under D121 too.
- Checks of the checks at depth 1 to 3, where D121 cannot change a score
  and the check is of `compare` or the pin, not of the search:
  `a_wrong_score_for_an_unchosen_root_move_fails` (`staged.rs`),
  `swapped_or_missing_variations_fail_the_pin` (`cutoffs_inside.rs`), and
  the reference's own pass over the mates in two at depth 3 (`mates.rs`).
- `print.rs` prints D121 now; `PRINT_BY_RULE_ONLY` gives D119 alone, as
  python-chess's reference.

### Seen failing

`the_carried_rankings_take_the_second_occurrence_at_the_fortress`
(`moved.rs`, by default) expects h1g1, h1g2 and h1h2 at cp 0 at depth 5 with
carried memory, and gives cp -200 for each under D119 alone, the value the
check expected before. Run with `--ignored` in release on today's search,
44 of the 50 successors of `search` fail, each at its first case, as
before; the six that pass are the six that passed before, for the reasons
given above. The five-piece roots were not run, for want of the download.

### From the review of pull request #236

- **A position entered below the root.** `with_table::search_node` hands
  the search a position at ply 1 or more, and the search counts that
  position itself as lying after the root: `is_repetition_draw` takes a
  match at a distance less than the ply as after the root. The references
  of `table_positions` took such a position as the root, whose own
  occurrence does not count. They now take the ply
  (`Reference::minimax_at`, `check_each_prefix_at`, and the sequence's
  `Plain`), with `Rules::SecondOccurrenceBelowTheRoot`, under which every
  position of the game counts. `check_exact`, the scores held below the
  root of `with_scores`, the sequences, the interrupted `go` of
  `for_a_game`, the entries of `DeeperEntry` searched at ply 1, and the
  bounds of the sequence positions use it. Where the whole line from the
  root is known (the ties below the root, the mates reached at two plies,
  the replies to the losing capture), the reference is given that line
  (`Reference::minimax_after`). The earlier root of `for_a_game` keeps the
  root's rule: the entry its search reads was stored by a search of the
  root.
  `below_the_root_the_position_entered_counts_for_the_second_occurrence`
  (`with_table.rs`, by default) enters the white fortress at ply 1 with 4
  plies left. The search on main scores it cp 0, and both references below
  the root agree, variation included. With the root's rule, `check_exact`
  failed: `score Centipawns(0), the reference Centipawns(-200)`.
- **The replay of `crates/search/tests/search.rs`.**
  `search_and_replay_past_the_horizon`, which the stalemate, free-knight
  and recapture successors use, replayed with D119 alone. It now replays
  with D121 (`replay_past_the_horizon`).
  `the_replay_past_the_horizon_ends_a_variation_at_a_second_occurrence`
  accepts `h1g1 a8b8 g1h1 b8a8 h1g1` at the fortress at depth 5 with cp 0,
  which the replay with D119 alone rejects. It still rejects that line with
  cp -200, the line going on after the draw, and the line back to the root
  at ply 4 with cp 0, at depth 4 or 5. On today's search the stalemate and
  recapture successors still fail and the free-knight one still passes, as
  above. The transcript replay in `crates/fisher` is fisher-3gq6.

### What it costs

`cargo test -p search` in debug took 26.8 s and 27.2 s of CPU with the
fixes of the review, against 26.3 s twice on main at da7bad3, on the
machine above: 2% to 3.5% more. The
release step of `scripts/check` gains one test (ten, 1.3 s in all). The
weekly tests D121 touches all pass with it: the pin and the three stand-ins
of `deep`, the stand-in of `deep-perft` and that of `deep-table`, 553 s in
release here with the six running at once (the longest, the perft
positions, took 440 s alone before).

## Checks staged with a depth limit (fisher-esh.10)

Found by fisher-esh.5's implementer on 2026-12-03 and fixed by an author who
implements none of it: three checks judged the search with a verifier or a
fixture that only works while the search stops at the horizon. Each now
works either way, or is turned on by the switch fisher-esh.5 already sets.
No expected value came from fisher's search: the lines and scores below are
fisher-esh.8's (python-chess's reference past the horizon with the tables),
the table results shakmaty-syzygy's, and the hash counts the table's own.

### The transcript runner with a `SyzygyPath`

With tables the runner replayed every searched line through
`verify_with_tables`, which stops at the horizon, whatever search it
expected. With fisher-esh.5's quiescence search, its switch on and the
successors of `syzygy/uci/` in place, two of them matched their scores and
failed at the replay:

- `lost-capture.uci` at depth 3, cp -1000, `c5b5 a6a7 b5c6 a7a8q c6b5`:
  "principal variation exceeds depth 3";
- `won-capture-mate.uci` at depth 1, cp 1000, `h5h7 a7b8`:
  "principal variation exceeds depth 1".

The runner also had no rule for a root the tables rank. fisher-wkh.6 made
fisher report each root move's table result there (D154: 20000 for a win,
whatever the ply), which the runner read as material, so a session at a
ranked root could not pass. No session has one.

`crates/fisher/tests/support/principal_variation.rs` now has:

- **At a ranked root** (D154), with either replay: the root is ranked when
  it has no more pieces than the largest table, no castling right, a legal
  move, and every root move's result in the tables (Stockfish 19's
  `rank_root_moves`, as `rank_moves` in `search` writes it). The variation
  has legal moves, none beyond the searched depth and none after a draw by
  rule or a second occurrence after the root. If it ends in checkmate its
  score is that mate; otherwise its score is no mate, and it is exactly its
  root move's D154 score, as `table_score` in the tests of `search` gives
  it, with the distances read by shakmaty-syzygy: 0 for a root move drawn
  by rule; ranked by WDL, the WDL after the move (20000, 1, 0, -1, -20000);
  ranked by DTZ, the sign of the root move's DTZ (Stockfish 19's
  `root_probe`: `dtz_before_zeroing` after a capture or pawn move,
  otherwise the DTZ after the move, negated and moved one ply from 0), at
  20000 while that DTZ and the root's halfmove clock together stay within
  100, and 1 past it. This replaces the runner's D137 rule, which read a
  ranked root's score as material and probed below it only for a win
  without DTZ: D137 still decides what the search probes, but at a ranked
  root it no longer decides the score.
- **Inside the depth, with either replay**: before each further move, a
  position at ply 1 to the depth minus 1 that meets D128's conditions is
  probed as the search probes it. A draw, a cursed win or a blessed loss is
  exact and ends the variation there with its score; a win or a loss is a
  bound, and the variation either ends there with the table's score (the
  bound cut) or plays on to a score on the bound's side. Nothing at the
  horizon or past it is probed (D142).
- **Elsewhere, past the horizon**: `verify_past_the_horizon_with_tables`
  replays as `verify_past_the_horizon_after` does.

`transcripts.rs` replays with `verify_past_the_horizon_with_tables` when
`SEARCH_LOOKS_PAST_THE_HORIZON` is on, and with `verify_with_tables`
otherwise. fisher-esh.5 turns it on with the switch it already sets, and
moves the files of `syzygy/uci/` as [Activation](#activation) says; nothing
else changes. In a copy at da7bad3 with fisher-esh.5's search, the switch on
and the successors moved, all 18 Syzygy sessions pass; with the runner of
da7bad3 the two above fail as quoted.

The runner's tests show the replay accepting the two lines past the
horizon and at ranked roots, and rejecting: an illegal move; a line that does
not reach its score (cp -700 for the lost capture, 900 for the mate line, a
table win for d4e5 on the horizon, where nothing is probed); a quiet move
past the horizon out of check; a line that stops in check; and at a ranked
root material, the table win counted from the ply, the wrong sign, a mate
the line does not reach, and a line beyond the depth, with either replay.
`the_runner_replays_a_syzygy_session_past_the_horizon_when_it_expects_that_search`
plays both lines through the runner against a stand-in: accepted with the
switch on, "exceeds depth" with it off, and a line past the depth at a
ranked root refused either way.

GPT-6.2 Astra's review of pull request #238 found five lines the replay at
666ea1d accepted. Each now has a test that the old replay passes and this
one fails, with either replay:

| Line | Was accepted | Now |
|---|---|---|
| `8/8/2p5/8/8/8/k7/4K3 b` (`RANKED_WON`), depth 2, `cp 1 pv c6c5` | any win ranked by DTZ took 20000 or 1 | c6c5's root DTZ is 1, so it scores 20000 alone; at the boundary a2b1 (root DTZ 9) scores 20000 at a clock of 91 and 1 at 92, and e1d2 at `RANKED_LOST` (-4) -20000 at 96 and -1 at 97 (python-chess's Syzygy reader; fisher reports the same) |
| `8/8/7k/n3P3/8/3n4/4K3/8 b` (drawn-capture), depth 2, `cp 600 pv d3e5 e2f1` | only the last position was probed | after d3e5 the tables give an exact draw with a ply left: the line ends there at 0; past the win of h5h7 at `8/k6p/5R2/7R/2K5/8/8/8 w`, a line may reach mate 2 but not cp 1000 by material |
| `7k/8/5KQ1/8/8/8/8/8 w - - 99 1`, depth 1, `cp 20000 pv g6g7` | a mate was checked only when one was reported | g6g7 mates: the score is mate 1 (99999) |
| `k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w` (the fortress), depth 6, `cp 0 pv h1g2 a8b8 g2f1 b8a8 f1g2 a8b8`, in the replay that stops at the horizon | the second occurrence was seen only at the end | no move after the second occurrence after the root, in either replay; a draw of D119 still waits for fisher-1ei there |
| `RANKED_WON` at a clock of 99, depth 2, `cp 0 pv a2b1 e1d2` | the ranked path ended no line at a draw | a2b1 reaches the hundredth ply: the line ends there at 0 |

**Note of 2026-12-15, on the fortress row.** The draw of D119 no longer
waits for fisher-1ei. Since
[pull request #342](https://github.com/fernandobandeira/fisher/pull/342)
(`7425eeb1`) both replays reject a variation that continues past the first
draw by rule after the root, whether or not the search stops at the
horizon. `a_variation_stops_at_a_draw_by_rule` in
[`replay.rs`](https://github.com/fernandobandeira/fisher/blob/7425eeb10b7755f957c4e77653806ad55d3feec8/crates/search/src/tests/past_the_horizon/replay.rs#L133-L148)
and in
[`transcripts.rs`](https://github.com/fernandobandeira/fisher/blob/7425eeb10b7755f957c4e77653806ad55d3feec8/crates/fisher/tests/transcripts.rs#L4769-L4785)
accepts d1d4, which reaches the fifty-move draw, and rejects d1d4 g7d4
after 1 ply. The second occurrence in that row is D121's and keeps its own
check. These tests do not cover it.

Astra's re-check of 4bcf584 found three more, each now with a test that
fails on 4bcf584:

| Line | Was | Now |
|---|---|---|
| `8/8/8/8/8/6K1/4Q3/7k b`, ranked, depth 2, `cp -20000 pv h1g1 e2d1`, main's own output | refused: every reached checkmate needed its mate score | a search that stops at the horizon scores a checkmate there by material, so two plies or more from the root the root move's table score stands; past the horizon the mate is seen and `mate -1` is needed (fisher-esh.5's draft sends it) |
| `7k/8/5KQ1/8/8/8/8/8 w - - 99 1`, depth 1, `cp 99999 pv g6g7`, through the runner | accepted: `cp 99999` and `mate 1` parsed to the same integer | the runner refuses a `cp` in the range the replay reads as a mate, so the kind survives parsing |
| `8/k6p/5R2/7R/2K5/8/8/8 w`, depth 4, `cp -2147483648 pv h5h7 a7b8 c4b5 b8c8` | a panic in debug: the bound check negated i32::MIN | refused by the runner as above; the replay widens to i64 where it negates or takes the magnitude of a reported score, and gives an error for i32::MIN and i32::MAX in every form |

The third review, of a1fa06a, found two more, each now with a test that
fails on a1fa06a:

| Line | Was | Now |
|---|---|---|
| From the starting position, `info depth 4 score cp -2147483648 nodes 20`, a record with no variation | accepted: the runner checked a score only with a variation | every searched record's score has its kind and range checked; the mate distance is held to the depth only where a variation is replayed, as `../uci-runner/`'s `literal-mate-score` fixture needs |
| From the starting position, a legal line of 256 plies at depth 255, past the horizon | a panic: the ply count overflowed its `u8` | refused: "principal variation runs past 255 plies" |

On main's search and on fisher-esh.5's draft (switch on, successors moved),
every test of `fisher` passes with the corrected replay (209).

### The size of the table

`crates/fisher/tests/staged/hash.rs` searched the starting position to depth
6 and required 1, 16 and 64 MiB to report differently. Past the horizon all
three reported 34,641 nodes and `bestmove b1a3 ponder a7a6`.

Counted in copies whose table records every write, the starting position
at depth 6 writes 15,846 distinct positions at the horizon and 5,222 past
it. A table of 1 MiB holds 43,688 entries, in clusters of 4 (16 MiB 699,048,
64 MiB 2,796,200; `search`'s `table_size.rs`). Today's search lost 230
entries at 1 MiB, only to clusters that happened to fill, and reported 19
more nodes; past the horizon it lost none, so every size searched alike.

The fixture is now `4k3/p1pppppp/8/8/8/8/P1PPPPPP/4K3 w - - 0 1` at depth
10, the full pawn ranks without the b-pawns, as GPT-6.2 Astra's review of
pull request #238 found (with them it wrote 82,533 and 59,452 positions at
about 40% more cost):

| | At the horizon (3861dca) | Past it (fisher-esh.5's search) |
|---|---|---|
| Distinct positions written (16 and 64 MiB) | 45,409 | 47,572 |
| Times the 43,688 entries of 1 MiB | 1.04 | 1.09 |
| Entries 1 MiB must give up, at least | 1,721 | 3,884 |
| Entries 1 MiB gave up | 13,948 | 17,164 |
| Nodes at 1, 16, 64 MiB | 358,666; 356,371; 356,371 | 410,457; 404,677; 404,677 |

Since it writes more positions than 1 MiB holds, 1 MiB must lose some,
however the search picks clusters, and the checks see the loss in the
results. At 16 MiB it lost none today and 3 past the horizon, and 16 and
64 MiB report the same; no check relies on them differing. Kings and pawns
make few moves past the horizon, so the search writes about one position
for every 8 nodes either way.

`uci`'s `a_hash_change_sizes_the_real_workers_table` uses the same search.
To keep the checks' CPU time, each fresh search at a size runs once for all
the checks, and the first search of a process that searches twice is
`go depth 6`, which only leaves entries behind; each check that relies on
them keeps its control. In debug the eight checks of `hash.rs` and the
real worker's take 2.6 s of CPU on today's search and 6.2 s past the
horizon; all nine pass on both. On a copy of either search that builds
every table at 16 MiB, `the_size_reaches_the_search`,
`a_hash_change_sizes_the_next_search`,
`a_hash_of_sixty_four_mib_holds_its_memory` and the real worker's check
fail.

### Checks of `search` fed fisher's own variation

`several_variations.rs` `rejects_a_later_variation_with_a_worse_reply` gave
`check_variations`, which judges by plain minimax that stops at the
horizon, fisher's own first variation on perft position 2 at depth 3. Past
the horizon that variation scores cp 0 where plain minimax gives e2a6 cp
300, so the check failed at variation 1 and never reached the bad reply of
variation 2 it is there for. Variation 1 now comes from plain minimax
(`plain_first_variation`), and passes alone; the assertion on variation 2
is unchanged. The check no longer runs fisher's search, so it holds either
way; it fails ("accepted: after h3g2, 2 plies into the principal
variation...") on a copy whose `check_variations` skips the prefixes.

Every other place in the tests of `search` and `deepening` where a verifier
that stops at the horizon (`principal_variation::verify`, `verify_after`,
`verify_with_tables`, `check_variations`, `check_each_prefix`, plain
minimax) meets the live search, found by reading every call and by running
the tests on a copy with fisher-esh.5's search (52 fail there):

| Check | Status |
|---|---|
| `comparison.rs`: the perft positions, seeded walks, examples, open scores, mates on the horizon, `prefix_check_rejects_a_variation_through_a_worse_reply` | moved by fisher-esh.3 ([Moved comparisons](#moved-comparisons-fisher-esh3)); fisher-esh.5 deletes them |
| `several_variations.rs` `search_passes_the_comparison_corpus`; `move_order_memory.rs` (four checks); `remembered_move/` | moved by fisher-esh.3 |
| `draws/staged.rs`, `draws/second_occurrence/staged.rs` | moved by fisher-esh.3 and fisher-qd7 |
| `table_positions/` (every check that runs the search) | successors named `..._past_the_horizon` (fisher-qd7) |
| `search.rs`: `quiet_move_beats_a_capture_that_allows_a_recapture`, `stalemate_is_avoided_before_the_horizon_and_scored_as_material_on_it`, `free_knight_capture_keeps_the_remaining_material_after_a_reply`, `depth_one_counts_each_legal_move_from_the_published_positions` | successors (fisher-qd7) |
| `search.rs`: the mate in one, the free capture, the first ten mates in two, the terminal roots and depth 0 | hold either way (fisher-qd7); they pass on the copy |
| `syzygy.rs` and `deepening`'s Syzygy tests | successors (fisher-esh.8) |
| `deepening`: `puzzle_keeps_the_last_finished_depth`, `explicit_limits_can_search_beyond_four_plies`, `reports_the_finished_depth_before_the_best_move` | successors (fisher-qd7) |
| `table_positions.rs` `the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie` | a new position, chosen here with the references ([below](#positions-chosen-by-todays-search)) |
| `several_variations.rs` `rejects_a_later_variation_with_a_worse_reply` | fixed here |

The one other failure on that copy is no verifier: `deepening`'s
`an_empty_directory_leaves_the_bench_at_240735_nodes` pins a node total,
which moves with fisher-esh.5's own bench update (fisher-esh.8).

### The second occurrence in the transcript replay (fisher-3gq6)

The replay of `crates/fisher/tests/support/principal_variation.rs` ended a
variation only at a draw of D119 and D120. The search on main also scores a
second occurrence after the root as a draw (D121, fisher-01c.7), at the
horizon and past it, so the replay now ends a variation there too, with a
score of 0, as Stockfish 19's `Position::is_repetition` and `draw_policy.rs`
in the tests of `search` state it: an occurrence at the root or before it
does not count, and needs a third (D119). The replay keeps its own copy of
that rule, as it already kept its own `sameness` and draws by rule:
including `draw_policy.rs` and `draw_rules.rs` of `search` from the tests of
`fisher`, as `crates/search/tests/search.rs` does inside its own crate, is
refused by `scripts/checks/check-source-paths` ("rustc used
crates/search/src/tests/support/draw_policy.rs").

`a_second_occurrence_after_the_root_ends_a_variation_with_score_0` uses the
fortress `k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w` of `search`'s
`draws/second_occurrence.rs`, which scores it cp 0 at depth 5. With either
replay, `h1g2 a8b8 g2f1 b8a8 f1g2` at depth 5 now needs cp 0 (the position
after h1g2 again) and refuses -200, its material; `h1g2 a8b8 g2h1 b8a8` at
depth 4, back at the root, still needs -200; and with the first two moves
played by the position command, the line that comes back to the position
after h1g2 is no draw either, since that occurrence lies before the root.
With the D121 line taken out of the replay, the check fails: "principal
variation ends with material -200, not the score 0". No committed session
meets it: they search to depth 4 at most, and the runner replays depths 1
to 4.

### Transcripts and fixtures of `fisher` and `uci`

Played on fisher-esh.5's search (draft pull request #235) with
`SEARCH_LOOKS_PAST_THE_HORIZON` on, the successors of [`uci/`](https://github.com/fernandobandeira/fisher/tree/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci) and
[`syzygy/uci/`](https://github.com/fernandobandeira/fisher/tree/da7bad3bc64928a7f223fa15ccb6338633d7cd2b/expectations/past-the-horizon/syzygy/uci) moved over their namesakes, and the changes
here, every test of `fisher` passes (209) and so does every test of
`uci` except the two whose successors are below. Every session that failed
on that draft has a successor, or holds either way:

| Session | Status |
|---|---|
| `castling-letters/kingside-{h,k,kk}`, `draws/insufficient-material`, `draws/opening-4-{fen,moves}`, `fen-pilot/{field-counts,move-letter-case}`, `go-depth`, `go-infinite`, `go-nodes`, `go-parameters`, `halfmove-clock`, `mate-in-one`, `multipv/{finished-depths,retained-setting}`, `new-game`, `pondering/` (18 sessions), `position-moves`, `rejected-position{,-opposite-check}`, `startpos-depth-2`, `stop-position-go` | successors in [`uci/`](https://github.com/fernandobandeira/fisher/tree/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci) (fisher-esh.3) |
| `syzygy/search/` (9 sessions) | successors in [`syzygy/uci/`](https://github.com/fernandobandeira/fisher/tree/da7bad3bc64928a7f223fa15ccb6338633d7cd2b/expectations/past-the-horizon/syzygy/uci) (fisher-esh.8), replayed past the horizon (above) |
| `draws/opening-4-replace-position` | built from `draws/opening-4-fen`'s responses, so it follows that successor |
| `hash/during-search`, `multipv/setoption-during-search`, `pondering/during-search`, `syzygy/during-search` | hold either way: they leave the score and variation open, and failed on the draft only because the switch was off ("does not end in the reported mate", a mate past the depth) |

The fixtures of `uci` that run the real search:

| Test | Before | Now |
|---|---|---|
| `threaded_session.rs` `quit_interrupts_real_search_and_exits_after_bestmove`, `eof_interrupts_real_search_and_exits_after_bestmove` | the puzzle `5r1k/pp4pp/5p2/1BbQp1r1/7K/7P/1PP3P1/3R3R b`: depth 1 cp -600, 30 nodes, g5g2 | the fork `3r3k/6p1/8/1p4N1/N7/3P4/8/7K b` of fisher-qd7: depth 1 cp 300, 15 nodes, b5a4, either way |
| `threaded_session.rs` `commands_on_either_side_of_the_depth_limit` | the puzzle at depths 1 and 2 (past the horizon it scores mate 2 by c5f2 at depth 1) | kept until fisher-esh.5; successor `..._past_the_horizon` on the fork: depth 1 as above; depth 2 cp 100, d8d3, a reply among a4b2, a4b6, a4c5 and g5f7 sent as the ponder move, 30 to 662 nodes since the `go` (15 + 647, the moves the reference without cutoffs plays), as `deepening`'s fork successor reads it |
| `threaded_session.rs` `holds_the_move_at_the_production_depth_cap` | `6bk/5p1p/5P1P/8/8/p1p5/P7/K7 b`: c3c2, the only move, stalemates; cp 400 at depth 1, 0 after | kept until fisher-esh.5; successor `..._past_the_horizon`: cp 0 at every depth (D141) |
| `session.rs` `a_hash_change_sizes_the_real_workers_table` | the starting position at depth 6: 34,641 nodes at 1 and 16 MiB past the horizon | the size fixture of `hash.rs` (above), either way |

reference.py, without and with `--past-the-horizon`, gives the fork b5a4
alone at cp 300 over its 15 moves at depth 1 either way, and d8d3 alone at
cp 100 over 647 moves at depth 2 past the horizon; and the depth-cap
position c3c2 at cp 400 at depth 1 and 0 at depth 2 at the horizon, 0 at
both past it. On the draft the successors pass and the tests they replace
fail.

### Positions chosen by today's search

fisher-qd7 kept four positions chosen by how today's search behaves, each
with a test that says to scan again if its property stops holding. On
fisher-esh.5's draft:

- **The sequence positions** (`MINOR_PIECES` and the losing captures) still
  return bounds away from their scores:
  `the_sequence_positions_return_bounds_away_from_their_scores_past_the_horizon`
  passes there.
- **The tie after the previous variation**: sample line 76's first
  variation at depth 3 begins a1b1 b4a6 past the horizon, not c2c3 b4c6.
  `TIE_AFTER_THE_PREVIOUS_VARIATION` is now
  `r3kbn1/ppqbp1r1/2pp3p/1B3Pp1/P2K4/2PP2PP/RP1B1P2/1N1Q2NR w`, chosen with
  the references alone, so that what the check needs follows from them: D73
  keeps d1h5 at the root at depths 3 and 4, e8d8 is the only best reply
  after it with two plies left, and with three g7f7, quiet and earlier in
  legal order, ties e8d8, under plain minimax and under the third form past
  the horizon. Of 4,000 positions of seeded walks from the starting position
  (seed 20261203, 6 to 35 plies) it is the only one with all three; none of
  the 300 sample positions has them. Both checks of those properties run:
  `after_the_root_move_an_earlier_quiet_reply_ties_the_previous_variation_s_reply`
  on every commit, its `_past_the_horizon` form in the release step of
  `scripts/check` (renamed there and in `scripts/checks/test-advisory-db`). The
  check passes on today's search and on the draft, at settings 1 and 255,
  and fails on both with fisher-9qg's broken copy (`previous_reply.is_some()`
  forced to false): "depth 4, setting 1: [d1h5, g7f7]".
- **`FIRST_VARIATION_SAMPLE`** was chosen as the positions where fisher-cba.4
  at 9ad1cba (the table's move without its order in a tie) gives another
  first variation at a setting above 1 than at 1. Rebuilt on both searches
  (that order's check in `BestReply::wins_tie` forced to false), the copy
  shows that at 74 of 4,300 positions today (the 300 of the sample and the
  4,000 walks above) and at 10 past the horizon, none of them both, and at
  none of the twelve past the horizon. The sample keeps its twelve and gains
  four of those 10, the ones where the copy differs at most settings; the
  expected value is still the result at a setting of 1 (D48, D73). The check
  passes on both searches, and fails on the copy of each: today at the
  first position of the twelve, past the horizon at
  `rn4nr/2kpb2p/2b3pP/pp2pp2/6q1/3P2NR/2PKPPP1/2RQ1BN1 w`.
- **`TRANSPOSED`** was the one sample position whose variation at depth 4
  passes a position reached before with other counters, so that a copy
  that plays the remembered `Move` as stored (D68) fails there when
  deepening from an empty table. Past the horizon its variation runs
  c6c5 d1c2 c5c4 e1d1 and no longer passes it. The copy, rebuilt on both
  searches (each stored best move kept whole and played as stored), fails
  that deepening at 8 positions of the 4,300 today, `TRANSPOSED` among
  them, and at none past the horizon, though it does take effect there:
  `a_remembered_move_is_played_from_the_position_in_hand_past_the_horizon`
  fails on it ("a1a7 is not legal after 0 plies"). That check, whose two
  positions share a hash and no search chose, catches the copy either way;
  `TRANSPOSED` keeps it at the horizon, and the comment on it says so. No
  position for the deepening check past the horizon was found at depth 4;
  fisher-esh.13 found one at depth 5 (see
  [A witness for the D68 copy past the horizon](#a-witness-for-the-d68-copy-past-the-horizon-fisher-esh13)).

## A witness for the D68 copy past the horizon (fisher-esh.13)

On 2026-12-13, fisher-dsl7 retired the D68 broken-engine demonstration,
including its script, patch and rule to rerun the copy and replace roots
after move order changes. D68 still requires a remembered move to be
played from the position in hand. [ADR 0002](../../../docs/decisions/0002-play-a-move-on-a-position.md)
records D177: a move holds two squares and an optional promotion, and
playing it checks legality in the given position. Storing and playing the
whole move now plays the same move in that position.

D189 requires a new proof before accepting a change that makes a
`Move`, a `MoveKey` or a transposition table entry carry the position
it came from, the position it leads to, or either position's counters.
Make a deliberately broken copy for that representation. Choose roots
for that copy and replace any root that no longer exposes the fault.
Show the reference checks failing on the copy and record the run with
the change.

Every reference check stays. Plain minimax past the horizon supplies the
expected values: without cutoffs for `TRANSPOSED` on every commit, and
with the third form (D153) for the seven roots below, five of them on
every commit and all seven weekly.

In fisher-esh.13, D162 approved using the D68 copy to choose the roots
and plain minimax to judge them. The demonstration showed that playing a
remembered `Move` as stored could fail a check that deepens one root from
an empty table: `the_transposed_position_from_an_empty_table_past_the_horizon`.
Which root exposed the fault depended on the move order, so D162 kept all
seven as reference checks.

### What the copy needs

At the time of D162, a `Move` carried the position it led to. The copy
showed the fault where a variation passed a position with the same hash
but other counters and kept the table entry's move. That took three things:

- **A transposition.** Two orders of the same moves reach one position
  with another halfmove clock: a pawn move or a capture comes earlier in
  one order. That takes at least three plies, so the position lies at
  ply 3 or deeper.
- **No stored score that ends the search there.** A stored score is used
  only when its remaining depth equals the remaining depth in hand, and
  then it ends the search of the position only when its bound settles the
  window. When it does, no move is played there.
- **A move played.** The position must be searched with plies left, not
  reached at the horizon, where quiescence search plays captures of its
  own and reads no move from the table.

How `TRANSPOSED` meets these across finished depths: depth 3 reaches ply 3
at the horizon and stores no move there, so depth 4 is the first depth that
can store a move at the position after ...d3 Ka2 Kb5, and depth 5 the first
that can meet it again with that move kept from an earlier finished depth.
Depth 5 meets it by the other order at ply 3 with two plies left; the
entry has one, so its stored score does not end the search, and its move
is tried first and stays on the variation.

That is the mechanism across finished depths, for this root. It is not a
least depth for the copy in general: within depth 4 another order can
reach a stored position with one ply left, where a stored score of the
same remaining depth ends the search only when its bound settles the
window, and otherwise its move is played. The scans below found the copy
at depth 5 and none at depth 4; that is evidence about those scans, not a
proof. The scan of fisher-esh.10 deepened 4,300 positions to depth 4 only.

### What was tried

The copy was rebuilt on main at `ddab861` (each stored best move kept whole
in the entry, beside its origin, destination and promotion, and played as
stored where the table's move comes first) and deepened from an empty
table of 4,096 entries. A root counts when its first variation at some
depth contains a move that is not one of the legal moves of the position it
is played from.

- **700 seeded endgames**, 100 each of KPP v KPP, KPPP v KPP, KP v KP,
  KNP v KP, KBPP v KPP, KRP v KRP and KPP v KN, with random squares and
  side to move, pawns off the first and last ranks, the side not to move
  out of check: none at depth 4, 6 by depth 5, 11 by depth 6.
- **The 300 positions of `strength/records/ordering-sample.tsv`** at depth 5: 22.
  Nine of the last ten printed repeat a position by a piece going out and
  back, so the entry is the earlier occurrence's, with other counters.

`TRANSPOSED` is the depth 5 find with the fewest pieces. Seven of the
finds were judged with the deepening check against plain minimax past the
horizon. At the time of D162 in fisher-esh.13, each failed on the copy
and passed on main.

### The seven checks (D162)

| Root | Depth | Where it runs | Nodes | Debug, third form | Release, without cutoffs |
|---|---|---|---|---|---|
| `8/8/k7/8/3pP3/8/8/1K6 b - - 0 30` (`TRANSPOSED`) | 5 | each commit, both forms; weekly | 793 | 0.01 s | 0.03 s |
| `8/8/1P4p1/6kp/P7/7P/8/5K2 b - - 0 30` | 5 | each commit; weekly | 1,223 | 0.04 s | 0.06 s |
| `8/4p3/N6P/1k6/8/5K2/8/8 b - - 0 30` | 5 | each commit; weekly | 1,625 | 0.06 s | 0.22 s |
| `8/3p4/7P/4K2P/4p3/8/8/4k3 w - - 0 30` | 6 | each commit; weekly | 3,492 | 0.15 s | 0.75 s |
| `8/8/1K1PP2p/8/2p5/8/7k/8 w - - 0 30` | 6 | each commit; weekly | 5,681 | 0.26 s | 1.3 s |
| `3k4/7R/8/8/8/p1P5/5r2/1K6 w - - 0 30` | 6 | weekly | 10,407 | 0.98 s | 207 s |
| `8/3k3B/8/3P3p/1P6/5Kp1/8/8 w - - 0 30` | 6 | weekly | 11,963 | 0.35 s | 5.5 s |

Nodes are the search's, over all depths from an empty table. The times are
the whole check, search and reference, on one machine.

- **Each commit:** `the_transposed_position_from_an_empty_table_past_the_horizon`
  judges `TRANSPOSED` without cutoffs (793 nodes), and
  `five_transposed_positions_from_an_empty_table_past_the_horizon` judges
  the first five with the third form (12,814 nodes, 0.5 s in debug; the
  form without cutoffs takes 6 s on the same five).
- **Weekly:** `all_seven_transposed_positions_from_an_empty_table_past_the_horizon`
  judges all seven with the third form (35,184 nodes, 0.5 s in release),
  in the part `deep-table` of `scripts/checks/check-published-suite`.
- **Seven positions:** `the_seven_transposed_positions_are_distinct`
  checks on each commit that no root is listed twice, compared without
  the move counters, so the check on all seven deepens seven positions.
- **Why two are weekly only:** the rook and the bishop roots search 10,407
  and 11,963 nodes, together more than the other five (12,814), and took
  1.3 s of the 1.9 s that all seven took in debug. The rook root without
  cutoffs takes 207 s in release, so no check judges it that way.

### Historical runs

On 2026-12-04, the copy failed all seven roots on the commit that added
the script (after `49c9a58`, on main at `ddab861`). The original
[`d68-copy`](https://github.com/fernandobandeira/fisher/blob/8015b47727dfbac52c7f11cbd9d7a66ce8504677/expectations/past-the-horizon/d68-copy)
and [`d68-copy.patch`](https://github.com/fernandobandeira/fisher/blob/8015b47727dfbac52c7f11cbd9d7a66ce8504677/expectations/past-the-horizon/d68-copy.patch)
are in `8015b477` (fisher-esh.13, PR #267). The script required the
dedicated remembered-move check and the single-root, five-root and
seven-root checks to report the copy's illegal move at every root.

| Root | The copy's first illegal move |
|---|---|
| `8/8/k7/8/3pP3/8/8/1K6 b - - 0 30` (`TRANSPOSED`) | a2b1 after 3 plies |
| `8/8/1P4p1/6kp/P7/7P/8/5K2 b - - 0 30` | h3g2 after 4 plies |
| `8/4p3/N6P/1k6/8/5K2/8/8 b - - 0 30` | b5a4 after 4 plies |
| `8/3p4/7P/4K2P/4p3/8/8/4k3 w - - 0 30` | c1b2 after 5 plies |
| `8/8/1K1PP2p/8/2p5/8/7k/8 w - - 0 30` | d8c7 after 4 plies |
| `3k4/7R/8/8/8/p1P5/5r2/1K6 w - - 0 30` | c2c3 after 3 plies |
| `8/3k3B/8/3P3p/1P6/5Kp1/8/8 w - - 0 30` | d6d5 after 3 plies |

`TRANSPOSED` failed the same way without cutoffs, and
`a_remembered_move_is_played_from_the_position_in_hand_past_the_horizon`
failed ("a1a7 is not legal after 0 plies"). Without the copy every check
passed.

On 2026-12-13, fisher-dsl7 reran the demonstration in release mode. The
copy still failed all seven roots at `e995a309`. At `21772ab9` (PeSTO),
only the third root in the table failed (b5c4 after 4 plies), and the
dedicated check still failed. At `6a07b541` (ADR 0002), all four checks
passed on the copy. The patch stopped applying at `cd4b3a05`. At
`9e7dad8a`, the original patch failed to apply, and the same copy rebuilt
against that revision passed all four checks and all seven roots.

### The witness at the time of D162

Black to move with a king and a d-pawn against a king and an e-pawn. At
depth 4 the table keeps the position after ...d3 Ka2 Kb5 (halfmove clock 2)
with its best move a2b1. At depth 5 the variation runs ...Kb5 Ka2 d3 to the
same position with clock 0, plays the table's move first, and keeps it.
`the_two_orders_reach_one_hash_with_other_counters` checks the two orders on
shakmaty's position hash and their clocks. `../searchmoves/reference.py
--past-the-horizon '8/8/k7/8/3pP3/8/8/1K6 b - - 0 30' 5` (python-chess
1.11.2, Python 3.9.6) agrees on the score at every depth, cp 0. At depth 5
five root moves are equal best at cp 0, the five king moves a6b7, a6a7,
a6b6, a6b5 and a6a5, and d4d3 scores cp -100. The variation was the
search's choice among those five, so whether the position exposed the
fault depended on the move order.

## Reproducing

    python3 -m venv venv && venv/bin/pip install chess==1.11.2
    cd ../searchmoves
    ../past-the-horizon/venv/bin/python -I reference.py --past-the-horizon '<fen>' <depth>
    cd ../past-the-horizon
    venv/bin/python -I root-scores.py ../searchmoves > root-scores.tsv

`reference.txt` lists each command it ran. The last one, restricted to
h1g1, shows the root move's ply counted in the deepest ply: before the
review of pull request #223 the script reported 0 there. The go-mate reference gained the
same switch (`minimax.py --past-the-horizon`, in
[`../go-mate/reference.txt`](../go-mate/reference.txt)) for fisher-esh.3.
Without the switch, both print what they printed before: the 14 commands of
[`../searchmoves/reference.txt`](../searchmoves/reference.txt) and the five
small positions of `../go-mate/reference.txt` were run again and match byte
for byte.

fisher-esh.3's sessions:

    cd ..
    past-the-horizon/venv/bin/python -I past-the-horizon/sessions.py searchmoves --write=<dir> <feature>/sessions/<session.uci>...

`sessions.py` says how to ask the reference in the tests of `search` with
`--rust`. `../pondering/second-moves.py` gained the same `--past-the-horizon`
switch; without it, it prints what it printed before (the promotion position
of `../pondering/second-moves.txt` was run again and matches).

fisher-esh.8's Syzygy values: `../syzygy/search/README.md` ("Producing
the files again") runs `search.py sessions` and then `sessions
--past-the-horizon` in a staging directory and compares the second with
[`syzygy/`](syzygy/). One root, from `../syzygy/search/`:

    ../../past-the-horizon/venv/bin/python -I reference.py --past-the-horizon '<fen>' <depth> ../../../fixtures/syzygy

## Activation

fisher-esh.5 deletes each `#[ignore = "fisher-esh.5 ..."]` in
`crates/search/src/tests/past_the_horizon/`. The comparison on the whole
corpus instead keeps an ignore that says to run it in release mode, and
gains a line in `scripts/checks/check-published-suite`. fisher-esh.5 also sets
`SEARCH_LOOKS_PAST_THE_HORIZON` to `true` in
`crates/fisher/tests/transcripts.rs`: the transcript runner then accepts a
principal variation and a mate distance past the depth, and replays the
variation by D141 to D143 and D151. The runner's own tests of the grammar of
a search that stops at the horizon keep that grammar; three tests run the
new one now: a variation past the depth under the `{pv}` allowance, a mate
past the depth, and a mate its variation cannot reach. Nothing else there changes. With the switch on and today's search,
21 session transcripts fail: their sessions are fisher-esh.3's to restage. Run with `--ignored` on fisher at `99f76ba`, the
exchanges fail with today's moves (above), the small corpus fails at perft
position 3 at depth 1, whose variation ends in check, and every mate in two
fails at depth 3.

fisher-esh.3 moved the other comparisons of the tests of `search`
([Moved comparisons](#moved-comparisons-fisher-esh3)). fisher-esh.5 also:

1. moves every file of [`uci/`](https://github.com/fernandobandeira/fisher/tree/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci) over its namesake in `../uci/`, moves
   `uci/mate-past-the-horizon.uci` into `../uci/sessions/` and registers it in
   `register_transcripts!`;
2. deletes the comparisons the table above names as "Before", and the
   `#[ignore = "fisher-esh.5 ..."]` of `moved.rs`; the corpus test and the
   three deep tests there (fisher-esh.7) keep an ignore that says to run them
   in release mode, and `scripts/checks/check-published-suite` runs them in place
   of the steps that run the four `the_reference_standing_in_passes_*`, as
   [How long the third form takes](#how-long-the-third-form-takes) lays out;
   the corpus test replaces
   `the_search_passes_the_comparison_on_the_corpus_with_cutoffs_past_the_horizon`
   of `staged.rs`; the games on kept tables stay a test run by hand;
3. updates `../pondering/README.md` and `../README.md` where they cite the
   promotion position, the 59 and 79, and the 3138;
4. for fisher-qd7 ([Restaged tests](#restaged-tests-outside-fisher-esh3-fisher-qd7)):
   deletes the tests the successors replace, in `crates/search/tests/search.rs`,
   `crates/deepening/src/tests.rs`, `draws/staged.rs` (its three comparisons
   with the search) and `table_positions/` (each check run at the horizon
   whose successor runs it past it, with the `Reference::AtTheHorizon` arms
   and constants that only they use), and deletes each `#[ignore =
   "fisher-esh.5 ..."]` there; the successors whose ignore says to run them
   in release mode keep it and replace the stand-in of `deep-table`
   ([Where the slow ones run](#where-the-slow-ones-run)). The checks of
   positions run both references until then, and keep the one past the
   horizon.

5. for fisher-esh.8 ([The Syzygy values](#the-syzygy-values-fisher-esh8)):
   deletes the checks the successors replace, in
   `crates/search/src/tests/syzygy.rs` and
   `crates/deepening/src/tests/syzygy.rs`, with the `Searched` arms only they
   use, and the ignores of the successors; the perft roots keep an ignore
   that says to run them in release mode and join the release step of
   `scripts/check`, and the 5-piece roots take the place of
   `the_search_ranks_the_staged_five_piece_roots` in
   `scripts/checks/check-published-suite`. The files of [`syzygy/`](syzygy/) stay
   where they are: the checks of the reference that stops at the horizon
   keep reading `../syzygy/search/root-scores.tsv`, and `search.py sessions`
   still writes it. It moves each session of [`syzygy/uci/`](https://github.com/fernandobandeira/fisher/tree/da7bad3bc64928a7f223fa15ccb6338633d7cd2b/expectations/past-the-horizon/syzygy/uci)
   over its namesake in `../syzygy/sessions/search/`, where the transcript runner
   plays it (fisher-a2q.7), and points `deepening`'s session successor at
   them. With `SEARCH_LOOKS_PAST_THE_HORIZON` on, the runner replays those
   sessions past the horizon outside a ranked root
   ([fisher-esh.10](#checks-staged-with-a-depth-limit-fisher-esh10)).

`seldepth/` waits for fisher-esh.6.

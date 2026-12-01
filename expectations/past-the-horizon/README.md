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

| File | What it holds |
|---|---|
| [`exchanges.tsv`](exchanges.tsv) | Seven positions where fisher's search today chooses a capture or promotion that is taken back past the horizon, with the score counted by hand and every root move that reaches it. |
| [`reference.txt`](reference.txt) | python-chess's reference on the seven, stopping at the horizon and looking past it. |
| [`root-scores.py`](root-scores.py) | Writes `root-scores.tsv` from python-chess's reference. |
| [`root-scores.tsv`](root-scores.tsv) | The root's score, every root move's score, the node count and the deepest ply, for 42 positions and depths, past the horizon. The reference in Rust must give each. A root with no legal move scores `mate -0` (checkmated) or `cp 0` (stalemated). |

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
  horizon too. **No table** is probed past the horizon (D128). **No depth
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

The 100 positions of [`../mate-in-two.tsv`](../mate-in-two.tsv) at depth 3:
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
lower bound on nodes; only the upper bound needs the reference without
cutoffs.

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
- **Weekly, in `scripts/check-published-suite`** (about a minute or more,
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

## Activation

fisher-esh.5 deletes each `#[ignore = "fisher-esh.5 ..."]` in
`crates/search/src/tests/past_the_horizon/`. The comparison on the whole
corpus instead keeps an ignore that says to run it in release mode, and
gains a line in `scripts/check-published-suite`. fisher-esh.5 also sets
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

The other comparisons of the tests of `search` still use the reference that
stops at the horizon, and fail once the search looks past it. Moving them to
`past_the_horizon_*` is fisher-esh.3's (D152).

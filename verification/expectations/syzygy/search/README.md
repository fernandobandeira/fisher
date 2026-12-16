# Expected values for the search with the Syzygy tables

Staged on 2026-11-30 by fisher-wkh.4, by an author who implements none of
fisher-wkh.5 or fisher-wkh.6 (fisher-r6y D134), for fisher-wkh.5 (the
search scores a table position inside the tree), fisher-wkh.6 (fisher ranks
its root moves by the tables) and fisher-a2q.7 (the SyzygyPath option). See [Activation](#activation).

These values are those of a search that stops at the horizon. fisher-esh.8
restaged them, on 2026-12-02, for the search that looks past it
(fisher-esh.5): `reference.py --past-the-horizon` and `search.py sessions
--past-the-horizon` wrote [`../../past-the-horizon/syzygy/`](../../past-the-horizon/syzygy/) (see [Producing the files again](#producing-the-files-again)),
and [`../../past-the-horizon/README.md`](../../past-the-horizon/README.md#the-syzygy-values-fisher-esh8)
lists each changed value and test. Nothing in this directory changed but
the two scripts, which without the switch write what they wrote before.

The tables are the 3 and 4 piece set of
[`verification/fixtures/syzygy/`](../../../fixtures/syzygy/README.md), and for 5 pieces
the directory [`scripts/maintenance/fetch-syzygy`](../../../../scripts/maintenance/fetch-syzygy) fills.
Every table result here comes from the two witnesses of D131, python-chess
1.11.2 and shakmaty-syzygy 0.28.1, as in [`../README.md`](../README.md#the-witnesses).

| File | What it holds |
|---|---|
| [`reference.py`](reference.py) | Plain minimax with the draws by rule (D119) and the tables (D128 and D137), probing through python-chess. With `--past-the-horizon` (fisher-esh.8) it looks past the horizon (D141, D142, D151), probing nothing there. |
| [`root-scores.tsv`](root-scores.tsv) | Every root move's score at every depth of the twelve sessions, with and without the tables, from `reference.py`, and castling-right-kept at depth 4 as well, one depth past its sessions: 688 root moves, 344 of them with the tables. |
| [`reference.txt`](reference.txt) | `reference.py`'s output for every session, with the checks of [Remembered scores](#remembered-scores). |
| [`uci/syzygy/search/`](../sessions/search/) | Twelve search sessions: six roots, each with `SyzygyPath` `verification/fixtures/syzygy` and with no path. |
| [`root-ranks.tsv`](root-ranks.tsv) | 103 roots inside the tables, 3 to 5 pieces, each kind of result, and the root moves of the best DTZ rank and of the best WDL rank. |
| [`root-moves.tsv`](root-moves.tsv) | Every root move of those roots: the WDL and DTZ after it, and its two ranks. |
| [`won-roots.tsv`](won-roots.tsv) | 29 won roots for the self-play. |
| [`self-play.py`](self-play.py) | The self-play of fisher-wkh.6: fisher against itself from each won root, judged by python-chess, and its negative control. |
| [`stockfish.txt`](stockfish.txt) | What Stockfish 19 did with the staged roots and the self-play. Not an expected value. |
| [`search.py`](search.py) | The script that wrote every file above but `reference.py`, `self-play.py`, `stockfish.txt` and this README. `sessions --past-the-horizon` (fisher-esh.8) writes the files of `../../past-the-horizon/syzygy/`. |

The reference in the tests of `search`
(`crates/search/src/tests/plain_minimax/draws.rs`, `plain_minimax_with_tables`,
with the rules in `crates/search/src/tests/support/table_rules.rs`) probes
through shakmaty-syzygy, and gives every score and variation of
`root-scores.tsv`. `search.py sessions` checks the number of rows it writes,
and `search.py ranks` and `won` the number of roots, and write nothing when
one differs. So every staged search score has both witnesses behind
its table results, and two independent implementations of D128 behind its
arithmetic.

## D128 in numbers

D128 says the search uses Stockfish 19's rules in fisher's units. Read at
tag `sf_19` (revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`) on
2026-11-30:

| What | Stockfish 19 | fisher (D128) |
|---|---|---|
| When to probe | `src/search.cpp` lines 922 to 929: not the root, not an excluded move, no more pieces than the largest table (`TB::MaxCardinality`), and with `SyzygyProbeDepth` 1 a remaining depth of at least one ply; a halfmove clock of 0 and no castling right. The draws by rule (lines 787 to 790, step 2) come first. | The same, after the draws of D119. At the horizon nothing is probed. |
| A win | `VALUE_TB - ss->ply` (line 944), a lower bound (line 952). `VALUE_TB` is `VALUE_MATE_IN_MAX_PLY - 1` = 31753 (`src/types.h` lines 157 to 163), between every evaluation and every mate. | `20000 - ply`, a lower bound, `ply` counted from the root. |
| A loss | `-(VALUE_TB - ss->ply)`, an upper bound (lines 947 to 951). | `-(20000 - ply)`, an upper bound. |
| A draw, a cursed win, a blessed loss | `VALUE_DRAW + 2 * wdl * drawScore` with `drawScore` 1 under the default `Syzygy50MoveRule` (lines 942, 949): 0, 2 and -2 internal units, exact. | 0, 1 and -1, exact (D128 sets these). |
| A bound that cuts | Returns at once: an exact bound, a lower bound at or above beta, an upper bound at or below alpha (lines 955 to 962). | The same. |
| A bound that does not cut | At a PV node, a lower bound becomes the best score and raises alpha; an upper bound caps the best score once every move is searched (lines 964 to 970, 1611 to 1612). At another node it is dropped. | Plain minimax has no window, so no bound cuts and every bound is kept as at a PV node: a win scores the larger of its bound and the searched score, a loss the smaller. |
| Over UCI | `TB_CP` 20000 (`src/uci.cpp` lines 566 to 581, `src/score.cpp` lines 36 to 40): a win `VALUE_TB - ply` is written `cp 20000 - ply`, a loss `cp -20000 + ply`. | `cp 20000 - ply` and `cp -20000 + ply`, the score itself. |

Two points follow D128 where Stockfish shows something else. The owner
reads them at merge:

- **Where a variation ends.** Where a table's bound decides the score, the
  variation ends at the table position, as D5 asks of a variation: it must
  support the score. Only a score beyond the bound, a checkmate inside the
  depth, keeps the moves below it. Stockfish keeps the searched moves below
  a loss it caps (line 1612 caps the score, not the variation), and then
  extends a table score's variation past the depth with the DTZ tables
  (`syzygy_extend_pv`, lines 2136 to 2271, called at line 2304). fisher
  reports no move beyond the depth (D5), so it does neither.
- **Cursed wins and blessed losses** score 1 and -1, D128's numbers.
  Stockfish's 2 and -2 internal units are written as a centipawn count that
  depends on the material (`UCIEngine::to_cp`).

**When the root is in the tables** (D137). Stockfish 19's
`Tablebases::rank_root_moves` (`src/syzygy/tbprobe.cpp` lines 1904 to
1960) turns probing inside the search off when the root is in the tables:
when the root has no more pieces than the largest table and no castling
right, and the probes of `root_probe` all succeed (line 1954). When a DTZ
table is missing it ranks by WDL instead, and probing stays on only when
the best root move's `tbScore` is above `VALUE_DRAW`: a win, or a cursed
win, whose `tbScore` is `VALUE_DRAW + 2` (line 146). Both references do the
same (`probes_inside` in `reference.py` and in `table_rules.rs`). The roots
of the sessions are outside the tables, so D137 changes none of their
values. On random-3:320 of `root-ranks.tsv`, a won root, the references
give c6c5 `cp 100` at depth 2 with DTZ, its material after a reply, and
`cp 19999` with the WDL files alone, where the position after it is probed.
Everything that stages or replays a score follows the same decision:
`search.py`'s score intervals and `tbhits` (`below_root`), checked on that
root with DTZ and with the WDL files alone before `sessions` writes
anything (`check_d137`), and the replay of D5 in the tests of `search`
(`replay_scores`, tested by `the_replay_follows_d137_below_a_root_in_the_tables`),
as fisher's replay already does.

`stockfish.txt` shows Stockfish 19 scoring the won-capture root `cp 19999`
from depth 2, the win at ply 1, and avoiding the capture of the
lost-capture root.

## The sessions

Header paths are relative to where the records were staged.

Each root is outside the tables: 5 pieces with tables of up to 4, or 4
pieces with a castling right. The session with `SyzygyPath` and the one
without differ only where D128 says they should.

| Root | FEN | Depth | What it pins |
|---|---|---|---|
| `won-capture` | `8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1` | 4 | Kxe5 gives up the knight two plies later, but enters a win of 4 pieces: `cp 19999` from depth 2 and chosen, where by material d4e3 is. At depth 1 the position after Kxe5 is at the horizon: `cp 400`. |
| `won-capture-mate` | `8/k6p/5R2/7R/2K5/8/8/8 w - - 0 1` | 4 | Rxh7+ enters a win: `cp 19999` at depths 2 and 3, and `mate 2` at depth 4, where the search below the table position finds the checkmate beyond the bound. |
| `won-capture-castling` | `4k3/8/8/8/8/8/7p/4K2R w K - 0 1` | 4 | 4 pieces with a castling right: Rxh2 enters a 3-piece win at ply 1. Every other root move leaves a halfmove clock of 1, so nothing after it is probed until a capture or a pawn move. |
| `drawn-capture` | `8/8/7k/n3P3/8/3n4/4K3/8 b - - 0 1` | 4 | Nxe5 wins the pawn but enters a draw of two knights against a king: `cp 0` from depth 2, and a move that keeps 5 pieces is chosen. |
| `lost-capture` | `8/8/P1R5/2k4P/7K/8/8/8 b - - 0 1` | 4 | Kxc6 takes a whole rook and enters a loss against two pawns: `cp -19999` from depth 2, and not chosen. |
| `castling-right-kept` | `4k3/8/8/8/8/1p6/P7/4K2R b K - 0 1` | 3 | bxa2 leaves 4 pieces after a capture while White keeps its castling right: nothing is probed, every score is the one without tables. `root-scores.tsv` goes on to depth 4, where b3a2 scores `cp -400` ahead of b3b2 at `cp -500`. |

Each session sends `setoption name MultiPV`, then for the table form
`setoption name SyzygyPath value verification/fixtures/syzygy` and expects Stockfish's
`info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).`
(D130, as in [`found-files.uci`](../sessions/found-files.uci)), then
`position fen` and `go depth`, and reads every finished depth and
`bestmove`. They run with the repository root as fisher's working
directory.

- **With tables**, MultiPV 1: the best score at every depth, literal.
  The variation and `bestmove` are literal where one root move holds the
  best score whatever is remembered (below), and one variation reaches it.
  `tbhits` sits after `nps` (D130) and, as Stockfish's does, totals the
  successful probes since `go`, as `nodes` does. Its number depends on the
  search's cutoffs, but whether it is 0 does not:
  - a literal `0` at every depth where the reference's whole tree probes
    nothing: depth 1 of every session, where each position below the root
    is at the horizon, and every depth of `castling-right-kept`. A search
    visits part of that tree, so it probes nothing either;
  - the allowance `{tbhits}`, a positive count, from depth 2 of the other
    five: a root move there enters a position a table holds. Every search
    visits each root move, and probes the position it reaches once a ply of
    depth remains below it; the count stays positive at later depths.
  fisher-a2q.7 adds the `tbhits` slot to the runner, with `{tbhits}`
  accepting a decimal count above 0.
- **Without tables**, MultiPV of every legal root move: every root move's
  score, literal, as fisher gives it today. All six ran on fisher at
  `0c6d163` on 2026-11-30 (`target/release/fisher`, the commands of each
  session, `bestmove` read before `quit`) and every line matched,
  `bestmove` included. That is fisher-wkh's claim "With no path set, nothing
  changes" seen from the outside.

### Remembered scores

A table is probed only at a halfmove clock of 0, which the position hash
does not hold (D86). A position reached by a capture and then quiet moves on
one path, and by quiet moves and then the capture on another, is probed on
the second and not the first. A search that remembers a score on the hash
(D117) may carry one path's score to the other. `search.py` counts these
positions in every tree (`reference.txt`: 23, 38, 25, 33, 0 and 0 for the
six roots with tables) and computes each root move's score as an interval
over both choices at each of them. `root-scores.tsv`'s last column, `robust`,
is `yes` when the interval is one score: no remembered score can change it.
26 root moves are `no`: 25 in won-capture, won-capture-mate and
won-capture-castling at depth 4, and b3a2 of castling-right-kept at depth
4. The sessions with tables show only the best score, which is robust at
every depth of every session: `search.py` stops if it is not.
`castling-right-kept` stops at depth 3 because at depth 4 its best score is
not. No position is a draw by rule on one path and not on another.

A search that remembers no score, with a transposition table of zero
entries, has nothing to carry from one path to the other, so it gives
every row exactly, `robust` `no` included: f2h3 of won-capture at depth 4
must score `cp 19997`. `robust` matters only for a search that remembers.

## The root positions

For fisher-wkh.6. When the root is in the tables, D128 ranks the root moves
as Stockfish 19's `Tablebases::rank_root_moves` does and searches only the
moves of the best rank (`src/syzygy/tbprobe.cpp`; `src/search.cpp` lines
354 to 369 and 1134).

- **By DTZ**, `root_probe` (lines 1790 to 1863): for each root move, a
  capture or pawn move takes `dtz_before_zeroing` of the WDL after it
  (lines 177 to 183: 1, 101, 0, -101 or -1); a move to a draw by rule
  takes 0; any other the DTZ after it, negated and moved one ply further
  from 0. A checkmating move with a DTZ of 2 becomes 1. The rank (lines
  1844 to 1848) puts every win that converts before the fifty-move rule
  at `MAX_DTZ` (2^18), less the DTZ only when `rankDTZ`; a win the rule
  would draw lower by DTZ plus the halfmove clock; losses mirror it; a
  draw 0. The search calls it with `rankDTZ` false
  (`src/thread.cpp` line 323), made true when the root's pieces are a
  king against a king and one piece, or two minor pieces and no pawn
  (`dtz_is_dtm`, `src/position.h` lines 346 to 349; line 1932).
- **By WDL**, `root_probe_wdl` (lines 1870 to 1902), used without DTZ
  files: each root move ranks by the WDL after it, `WDL_to_rank` (line
  1872).

Both with `Syzygy50MoveRule` true and no earlier positions, so no
repetition. [`root-ranks.tsv`](root-ranks.tsv) gives each root's WDL and
DTZ, whether it ranks by DTZ (`rank-dtz`), and the root moves of the best
rank of each kind, in python-chess's legal order. [`root-moves.tsv`](root-moves.tsv)
gives every root move's numbers, so a mismatch can be traced.

The roots: 8 of each kind the piece count holds, from `random-3.tsv`,
`random-4.tsv` and `random-5.tsv`, chosen with seed 20261130 (won, drawn
and lost with 3 and 4 pieces; won, cursed, drawn, blessed and lost with 5):
88 roots. Five of the 3-piece roots have no pawn, so they rank by DTZ. Then
three chosen 4-piece roots of minor pieces alone, which rank by DTZ and
which no random row holds: `chosen:1` and `chosen:2`, king, bishop and
knight against king with each color to move, and `chosen:3`, two bishops.
Then 12 of the 4 and 5 piece won and lost roots again at a halfmove clock
near 100 (`@clock` in the id), where the clock enters the DTZ rank: in 7 of
the 12 the moves of the best DTZ rank differ from those at a clock of 0.
103 roots in all, 57 of them with 3 or 4 pieces. Every result
comes from both witnesses, which agree on every root and every position
after a root move; `search.py` stops if they do not.

Below a root of `root-ranks.tsv`, D137 decides whether anything is probed
([D128 in numbers](#d128-in-numbers)). The reference in the tests of
`search` follows it, so fisher-wkh.6 can compare its search on these roots
with `plain_minimax_with_tables`: with the committed tables, every root of 3
or 4 pieces scores as with no table at depths 1 to 3
(`with_dtz_a_root_in_the_tables_probes_nothing_below_it`).

## The self-play

[`self-play.py`](self-play.py) plays an engine against itself from each
root of [`won-roots.tsv`](won-roots.tsv) at a fixed `go depth` or
`go nodes`, and python-chess 1.11.2 judges each game. A game passes when the
color that wins checkmates before the other color, to move, can claim a
draw under the fifty-move rule or by repetition (`can_claim_draw`, which
counts a claim on the move about to be made, FIDE Laws articles 9.2 and
9.3). A stalemate, insufficient material, or 500 plies fail it.

An illegal or missing `bestmove`, the engine ending, or no reply by the
hang timeout is a run error in both modes, not a game the judge failed: the
run stops at once with exit status 1, naming the root and the ply.

The engine must answer `SyzygyPath` with Stockfish's `Found` line first,
and the script reads its counts. In the default mode, `tables`, two checks
must pass before anything is played. The engine's: the line must count at
least the complete set's WDL and DTZ tables up to the largest root played
(35 each for the committed roots, 145 with 5 pieces) and reach that many
pieces. The path's: every set of pieces of that complete set
(`chess.syzygy.tablenames`) must have both its `.rtbw` and its `.rtbz` file
in a directory of the path, and python-chess must probe each root's WDL and
DTZ there. Otherwise nothing is played: an engine that loaded no table, or
too few, fails at once, and so does a path with one table swapped for
another, which the counts alone would pass. The mode `control` is the
negative control: the line must count 0 WDL and 0 DTZ, and the run passes
only when every game is played legally to its end and the judge fails at
least one of them.

Every wait for the engine has one deadline, 120 seconds (`HANG_TIMEOUT`)
after the wait starts, which lines such as `info` do not move. It is a hang
timeout, never an expected duration (CODING_STANDARDS.md, Flaky tests).

The won roots: `chosen:1` (DTZ 58) and `chosen:3` (DTZ 32), then for each
piece count the longest win of each set of pieces among the random rows:
3 with 3 pieces, 12 with 4 and 12 with 5, chosen with seed 20261201.
`tables` says whether `verification/fixtures/syzygy` alone holds them.

`stockfish.txt` records these runs:

- Stockfish 19 with every table up to 5 pieces at `go depth 4`: 29 of 29
  games won.
- Stockfish 19 with `verification/fixtures/syzygy/empty`, no table, at `go depth 16` in
  the default mode: refused, `Found 0 WDL and 0 DTZ`, nothing played. The
  script before the review played and passed these games.
- Stockfish 19 with `verification/fixtures/syzygy/empty` at `go nodes 1` on the
  committed roots, mode `control`: 6 of 17 won, the others failed by a
  claim, a stalemate or insufficient material. The check is seen to fail.
- fisher at `0c6d163`: refused, no `Found` line, because fisher does not
  declare `SyzygyPath` yet.

## Claims

The rows of fisher-wkh's claims table this staging supplies:

| Claim | Proved wrong by | Expected value from | Files |
|---|---|---|---|
| Every finished depth with a table of the root's tree scores as plain minimax with the tables (D128) | With the committed tables, a session's score, variation or `bestmove` differs, or the search's root scores differ from the robust rows of `root-scores.tsv` | The reference, written by an agent that does not implement it, twice: `reference.py` on python-chess, and the reference in the tests of `search` on shakmaty-syzygy | `uci/syzygy/search/*.uci` without `-no-path`, `root-scores.tsv` |
| Below a root in the tables, fisher probes only as D137 says | With the committed tables, a root of `root-ranks.tsv` with 3 or 4 pieces where the search's root scores differ from `plain_minimax_with_tables` | Stockfish 19's `rank_root_moves`, in both references | `root-ranks.tsv` |
| The root moves fisher searches in a table root are those of Stockfish's best rank | The root moves differ from `best-dtz` with DTZ files, or `best-wdl` without | Stockfish 19's `rank_root_moves`, applied to both witnesses' results | `root-ranks.tsv`, `root-moves.tsv` |
| From a won table position, fisher wins before the fifty-move rule ends the game | In games fisher plays against itself from `won-roots.tsv`, one ends without checkmate, or after a claim was open to the other color | python-chess judges each game | `won-roots.tsv`, `self-play.py` |
| With no path set, nothing changes | A session without `SyzygyPath` differs | The revision before: fisher at `0c6d163` passes all six | `uci/syzygy/search/*-no-path.uci` |

## What the staging does not pin

- **Cursed wins and blessed losses inside the search.** No 3 or 4 piece
  table holds one, and the sessions use the committed set. The scores 1 and
  -1 are pinned by the reference's rule (`a_probe_scores_as_d128_says`),
  not by a session.
- **Root moves of a table root over UCI.** D154 in `fisher-r6y`
  decides what fisher reports. The table backs the score, and the variation
  still ends within the searched depth.
- **`tbhits` as a number**: it depends on cutoffs. Only whether it is 0 is
  pinned.

## Activation

1. **fisher-wkh.5, the search.** In the tests of `search`, with the
   exported search given the tables of `verification/fixtures/syzygy` (through the
   type fisher-wkh.3 exports):
   - With a transposition table of zero entries, compare every row of
     `root-scores.tsv` whose `tables` is `verification/fixtures/syzygy`, all 344,
     `robust` `no` included, with the search's root scores, and its
     literal variations; `tests/syzygy.rs` has the parser and
     `check_root_scores` to reuse. With a table that remembers scores,
     compare the rows whose `robust` is `yes`. Replay each variation with
     `principal_variation::verify_with_tables`, giving it the table's
     score only where `table_rules::probes_inside` says the root probes
     (D137).
   - Compare the search with `plain_minimax_with_tables` on any other root,
     where no position of the tree is probed on one path and not on
     another, and on the roots of `root-ranks.tsv`, where D137 applies.
   - Show that the search with tables loaded from `verification/fixtures/syzygy/empty`
     gives the bench signature of the revision before.
2. **fisher-wkh.6, the root.** Compare the root moves fisher searches in
   each root of `root-ranks.tsv` with `best-dtz`, and without DTZ files
   with `best-wdl`; the 5-piece roots need the downloaded set, in an ignored
   test of the weekly published suite. Run `self-play.py` on fisher with
   `verification/fixtures/syzygy:DIRECTORY` and a depth or node limit chosen before the
   run, and record the output in the claims table.
3. **fisher-a2q.7, the option.** Plays all twelve
   [search sessions](../sessions/search/) from the repository root.
   For each session that sets the path, the runner loads the same directories
   through shakmaty-syzygy and uses the independent table results to check
   where the principal variation ends under D5 and D128.
   Once fisher-esh.5 has landed, each session of
   [the Syzygy sessions](../sessions/search/) was to be restaged past the horizon
   (fisher-esh.8).

## Producing the files again

From this directory, with the virtual environment, the probe and the
download of [`../README.md`](../README.md#producing-the-files-again):

```sh
P=/tmp/syzygy-probe/release/shakmaty-probe
/tmp/syzygy-venv/bin/python -I search.py ranks $P ../../../fixtures/syzygy /tmp/syzygy-download
/tmp/syzygy-venv/bin/python -I search.py won $P ../../../fixtures/syzygy /tmp/syzygy-download
/tmp/syzygy-venv/bin/python -I reference.py '8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1' 4 ../../../fixtures/syzygy
/tmp/syzygy-venv/bin/python -I reference.py --wdl-only '8/8/2p5/8/8/8/k7/4K3 b - - 0 1' 2 ../../../fixtures/syzygy
```

From this directory, regenerate the sessions into a scratch staging
directory and compare them byte for byte with the active fixtures:

```sh
staging=$(mktemp -d)
cp search.py reference.py "$staging/"
/tmp/syzygy-venv/bin/python -I "$staging/search.py" sessions "$PWD/../../../fixtures/syzygy"
diff -r "$staging/uci" ../sessions/search
cmp "$staging/root-scores.tsv" root-scores.tsv
cmp "$staging/reference.txt" reference.txt
```

The values past the horizon (fisher-esh.8), in the same staging directory
after the commands above:

```sh
/tmp/syzygy-venv/bin/python -I "$staging/search.py" sessions --past-the-horizon "$PWD/../../../fixtures/syzygy"
diff -r "$staging/past-the-horizon" ../../past-the-horizon/syzygy
```

The runs of `stockfish.txt`, from the repository root:

```sh
S=verification/expectations/syzygy/search/self-play.py
/tmp/syzygy-venv/bin/python -I $S stockfish verification/fixtures/syzygy:/tmp/syzygy-download depth=4
/tmp/syzygy-venv/bin/python -I $S stockfish verification/fixtures/syzygy/empty depth=16
/tmp/syzygy-venv/bin/python -I $S stockfish verification/fixtures/syzygy/empty nodes=1 committed control
```

`sessions` takes a few seconds and needs neither the probe nor the
download. Each command checks what it writes and writes nothing when a
check fails. If a staged value looks wrong, the implementer stops and says
why. Nobody edits these files to make a test pass.

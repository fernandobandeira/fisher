# Successors under the piece-square tables

Staged by fisher-b2e.3 on 2026-12-05, by an author who implements none of
fisher-b2e.4 (fisher-r6y D162, D163, D168). Each session here is the
successor of its namesake in [`../../uci/`](../../uci/): fisher-b2e.4 moves
it over that file in the change that makes the search evaluate by PeSTO's
tables. No test reads these files until then. None of their values came from
fisher.

## How they were made

[`../restage.py`](../restage.py) `--evaluation=tables --write` wrote every
record of these sessions from their namesakes, under the rules in
[Restaging sessions](../README.md#restaging-sessions-fisher-b2e3). It
accepted each of them in full. `draws/fifty-moves.uci` is the exception:
its header says `../../draws/draws.py sessions` writes it, so it is that
script's output under `--evaluation=tables`. `draws.py` uses reference.py
without cutoffs, and `restage.py` gives the same score on every record of
that file. `draws.py` also makes literal the variations of c1c2 at depths 2
and 3, which are now the only ones that reach its score. `restage.py` keeps
an allowance as it is, so it would have left them `{pv}`.

Run on the files here, `restage.py --evaluation=tables` changes no record:
every successor is its own fixed point. Each file starts with a note naming
this README, and a paragraph with the values that changed. The older
comments below the note are kept; any score they quote was counted by
material.

## A new search in `startpos-depth-2.uci`

Under the tables the moves of the blocked pawns `4k3/8/8/p7/P7/8/8/4K3 w` no
longer all score cp 0. A reply after the first root move then need not cut
off at once, so their depth-2 total of 19 depends on the order of the
replies (requirement 3 of the fisher-b2e.2 comments) and reads `{nodes}`.
Their depth-1 total, 5, stays.

The session gains a root with one legal move to keep an exact depth-2 total:
`7k/5K2/8/8/8/3R2P1/8/8 b - - 0 1`. A seeded search over small positions
found it, and the restager's own checks confirmed it.

- Black's only move is h8h7.
- No position within three plies has a capture, a promotion or a check.
- Depth 1 plays 1 node. Depth 2 plays the root move and all 18 replies,
  since the root bounds none of them: 20 nodes since the `go`, whatever the
  evaluation.
- `reference.py --past-the-horizon --evaluation=tables` gives cp -651 and
  cp -671, with the one variation h8h7 d3d8, so the ponder move is d3d8.
- Today's search reports 1 and 20 nodes there, and cp -600 (material).

## Sessions restaged from positions settled by hand

`../restage.py` refuses 15 sessions of `pondering/` (`go ponder`, `go infinite`,
`go nodes`, `ponderhit`, rejected commands, option spellings). For them
[`../plan.tsv`](../plan.tsv) gives, for each search, the lines of its records,
its position, its MultiPV and the depths its bestmove may come from, each
with the reason. `restage.py --plan` derives every value from there, the same
way as for an accepted session, and refuses a session that leaves a literal
outside every row. A bestmove judged at "any" depth (a clock or an infinite
search, whose last finished depth is not known) is literal only at a root
with one legal move, h8g8 here. Scored by material, the plan reproduces all
16 sessions as committed. `no-ponder-move.uci` changes nothing under the
tables (`mate 1` stands), and `terminal.uci` holds no value the evaluation
sets, so neither has a successor.

In those 15 sessions only scores change, 69 of them, at the promotion
position, h8g8, the starting position, and after 1.e4 e5 and 1.e4 c5. In
`limit-held.uci`, `go ponder nodes 10` still finishes depth 1 alone: its
10 legal moves leave no capture, promotion or check at the horizon (D145), so
depth 1 enters exactly 10 nodes whatever the evaluation, and depth 2 cannot
start.

## The other sessions restaged from positions settled by hand

[`../plan.tsv`](../plan.tsv) also covers the 28 sessions of `../../uci/`
outside `pondering/` and `syzygy/` that `restage.py` refuses and whose
records hold a value the evaluation sets: `castling-letters/kingside-h` and
`-kk` (castling letters), `fen-boards/` (rejected FENs),
`fen-pilot/` (FENs of two to seven fields, moves in uppercase),
`go-depth`, `go-nodes`, `go-infinite`, `go-movetime`,
`go-parameters`, `go-black-clock-exhausted`, `halfmove-clock`,
`hash/`, `multipv/option-values`, `setoption-during-search` and
`settings`, `rejected-position`, `rejected-position-opposite-check`,
`selective-depth`, `setoption-name/` and `stop-position-go`. Each row says
which position a search starts from and why: the position a rejected command
kept, the defaults of a short FEN, the case of a move, the word a setoption
consumed. Scored by material the plan reproduces all 28 as committed, except
the blocked pawns' depth-2 total of 19 in `go-nodes.uci` and
`selective-depth.uci`, which holds by material alone (requirement 3).
`go-black-clock-exhausted.uci` and `go-movetime.uci` change nothing under
the tables: their only literals are the bestmove of a root with one legal
move. The other terminal sessions (`go-clock-terminal`,
`go-infinite-terminal`, `quit-while-held`, `end-of-input-while-held`,
`position-fen-four-fields` and `-five-fields`,
`whitespace/no-break-space-in-fen`) hold no value the evaluation sets.

Where the material count cannot tell two positions apart, the material check
cannot either. In `go-infinite.uci` and `go-parameters.uci` the kept
position `7k/8/5K1Q/8/8/8/8/8 b` and its replacement
`7k/8/5K2/6Q1/8/8/8/8 b` both score cp -900, but cp -1022 and cp -1049 under
the tables. Their rows follow the sessions' own comments: `go-infinite.uci`
keeps the original position until the `position` of its line 90, and
requirement 2 of the fisher-b2e.2 comments names its lines 73 and 83 as
cp -1022. `go-parameters.uci` applies the position behind `\xff unknown` at
line 125 (the bestmove h8h7 at line 135 shows it), and the setoption of an
undeclared option at line 137 consumes the rest of its line.

Each terminal record (a depth-0 score and `bestmove 0000`) sits in a row
that establishes its checkmate or stalemate, as plan mode now requires
(second review of #276). The rows added for that are in
`castling-letters/kingside-h` and `-kk`, two in `go-depth`, one in
`go-nodes`, and two in `pondering/no-ponder-move` (layer 3). With only its
line 79 changed from `mate 0` to `cp 0`, `go-depth.uci` is written back with
`mate 0`, and refused when that row is missing: `test-restage.py` holds both.
With only its line 80 changed from `bestmove 0000` to `bestmove a1a2`, or to
`bestmove 0000 ponder e2e4`, it is refused under the whole plan, since a root
with no legal move answers `bestmove 0000` alone (third review of #276).

Four rule-level points:

- **Node limits.** A `go nodes` row is kept only where the limit decides
  whether a depth finishes whatever the evaluation. That holds at the
  starting position's 20 and 21, because depth 1 enters its 20 legal moves
  with no capture, promotion or check at its horizon. It holds at the forced
  position's 3276, the count without cutoffs through depth 5. It holds at
  the 10 of the promotion position. It does not hold at the blocked pawns'
  19, which needs every reply after the first root move to cut off at once.
  So `go-nodes.uci`'s boundary moves to `7k/5K2/8/8/8/3R2P1/8/8 b` (see
  `startpos-depth-2.uci` above), at 19 and 20 nodes. Today's search stops
  after depth 1 at 19 and finishes depth 2 with 20 nodes at 20. The block was
  written by hand. [`../plan-successors.tsv`](../plan-successors.tsv) holds
  rows for the successor's own lines, and with them `restage.py
  --evaluation=tables --plan=../plan-successors.tsv --sessions=. go-nodes.uci`
  changes no record of it, `--self-test` included. In both files the `go
  infinite nodes 1` search judges its bestmove at depth 1: one node, h8g8
  alone, finishes depth 1 and leaves none for depth 2 (values review of #276).
- **Seldepth.** In plan mode a literal seldepth stays only where the horizon
  is quiet and every leaf of the tree lies at that ply. Then no order of
  moves changes the deepest ply. That holds for all four literals of
  `selective-depth.uci`: the starting position at depth 1; kings alone at
  depth 3, where every move reaches insufficient material at ply 1; and the
  blocked pawns at depths 1 and 2.
- **`derive.py`.** The script in `../../fen-pilot/README.md` scores depth 1
  without looking past the horizon (it predates D141). Under the tables it
  agrees with these records at 21 of the 27 searches of the two `fen-pilot/`
  sessions. It differs at the six where a check or a capture follows a root
  move:
  - the four searches of `4k2r/8/8/8/8/8/8/4K2R` with White or Black to move,
    the kingside right, and the position kept after a rejected command (517
    against 483);
  - the same after e1g1 (15 against 9);
  - 1.e4 d5 (95 against 30).

  `reference.py` without the switch gives `derive.py`'s values, and with
  `--past-the-horizon` it gives these records. That was checked for the
  rook position and e1g1. 1.e4 d5 is too large for `reference.py` past the
  horizon (D152): its walk did not finish in ten minutes, even with the
  memory of `../../past-the-horizon/sessions.py`. Its values come from
  `restage.py`, as fisher-esh.3 took such positions from the form with
  cutoffs. The independent values review of #276 found the same values with a
  search of its own on shakmaty. (Corrected after that review: an earlier
  version of this paragraph said 24 agreed and 3 differed.) Scored by material, `restage.py`
  reproduces every literal of the large positions it reads (both
  `draws/opening-4-*` sessions, `position-moves.uci`, the starting position
  to depth 4).

`restage.py --self-test` agrees with `reference.py` under both evaluations
at every search of the 27 other sessions of this part.
`move-letter-case.uci` did not finish, for the position above.
- **Positions settled by the castling letters.** In `kingside-h` and
  `kingside-kk`, `H` and `KK` grant the kingside right (owner decision on
  fisher-4h7), so the search starts from `kingside-k.uci`'s position.

## Every changed value, old and new

Line numbers are those of the namesake in `../../uci/`. Every change is a
score, except `startpos-depth-2.uci` line 53, a node total that becomes
`{nodes}` for the reason above. No literal variation, bestmove or ponder
move of these sessions changes: where a session had one, it is still the
only one under the tables.

#### `draws/fifty-moves.uci`

| Line | Change |
|---|---|
| 22 | score cp 1400 → cp 1385 (c1c2, depth 1) |
| 44 | score cp 1400 → cp 1375 (depth 2); pv `{pv}` → c1c2 e5f4 |
| 66 | score cp 1400 → cp 1448 (depth 3); pv `{pv}` → c1c2 e5f4 h1d5 |

#### `castling-letters/kingside-k.uci`

| Line | Change |
|---|---|
| 26 | score cp 500 → cp 522 |

#### `draws/insufficient-material.uci`

| Line | Change |
|---|---|
| 38 | score cp 200 → cp 86 |
| 39 | score cp 200 → cp 77 |
| 40 | score cp 200 → cp 76 |
| 41 | score cp 200 → cp 50 |
| 45 | score cp -100 → cp -240 |
| 46 | score cp -100 → cp -251 |
| 47 | score cp -100 → cp -269 |
| 48 | score cp 200 → cp 14 |
| 49 | score cp 200 → cp 5 |
| 50 | score cp 200 → cp 5 |
| 51 | score cp 200 → cp 0 |
| 54 | score cp 0 → cp -20 |
| 55 | score cp -100 → cp -240 |
| 56 | score cp -100 → cp -251 |
| 57 | score cp -100 → cp -269 |

#### `draws/opening-4-moves.uci`

<details><summary>The records</summary>

| Line | Change |
|---|---|
| 39 | score cp 1400 → cp 1443 |
| 40 | score cp 1400 → cp 1443 |
| 41 | score cp 1400 → cp 1439 |
| 42 | score cp 1400 → cp 1434 |
| 43 | score cp 1400 → cp 1433 |
| 44 | score cp 1400 → cp 1425 |
| 45 | score cp 1400 → cp 1420 |
| 46 | score cp 1400 → cp 1414 |
| 47 | score cp 1400 → cp 1411 |
| 48 | score cp 1400 → cp 1410 |
| 49 | score cp 1400 → cp 1410 |
| 50 | score cp 1400 → cp 1410 |
| 51 | score cp 1400 → cp 1405 |
| 52 | score cp 1400 → cp 1404 |
| 53 | score cp 1400 → cp 1404 |
| 54 | score cp 1400 → cp 1402 |
| 56 | score cp 1400 → cp 1398 |
| 57 | score cp 1400 → cp 1398 |
| 58 | score cp 1400 → cp 1394 |
| 59 | score cp 1400 → cp 1394 |
| 60 | score cp 1400 → cp 1389 |
| 61 | score cp 1400 → cp 1389 |
| 62 | score cp 1400 → cp 1388 |
| 63 | score cp 1400 → cp 1387 |
| 64 | score cp 1400 → cp 1386 |
| 65 | score cp 1400 → cp 1382 |
| 66 | score cp 1400 → cp 1376 |
| 67 | score cp 1300 → cp 1305 |
| 68 | score cp 1300 → cp 1304 |
| 69 | score cp 1300 → cp 1301 |
| 70 | score cp 1300 → cp 1296 |
| 71 | score cp 1300 → cp 1295 |
| 72 | score cp 1300 → cp 1295 |
| 73 | score cp 600 → cp 496 |
| 75 | score cp 1400 → cp 1438 |
| 76 | score cp 1400 → cp 1435 |
| 77 | score cp 1400 → cp 1426 |
| 78 | score cp 1400 → cp 1424 |
| 79 | score cp 1400 → cp 1417 |
| 80 | score cp 1400 → cp 1412 |
| 81 | score cp 1400 → cp 1410 |
| 82 | score cp 1400 → cp 1406 |
| 83 | score cp 1400 → cp 1403 |
| 84 | score cp 1400 → cp 1403 |
| 85 | score cp 1400 → cp 1402 |
| 86 | score cp 1400 → cp 1397 |
| 87 | score cp 1400 → cp 1396 |
| 88 | score cp 1400 → cp 1394 |
| 89 | score cp 1400 → cp 1392 |
| 90 | score cp 1400 → cp 1390 |
| 91 | score cp 1400 → cp 1390 |
| 92 | score cp 1400 → cp 1387 |
| 93 | score cp 1400 → cp 1386 |
| 94 | score cp 1400 → cp 1384 |
| 95 | score cp 1400 → cp 1384 |
| 96 | score cp 1400 → cp 1381 |
| 97 | score cp 1400 → cp 1381 |
| 98 | score cp 1400 → cp 1380 |
| 99 | score cp 1400 → cp 1377 |
| 100 | score cp 1400 → cp 1373 |
| 101 | score cp 1400 → cp 1372 |
| 102 | score cp 1400 → cp 1354 |
| 103 | score cp 1300 → cp 1305 |
| 104 | score cp 1300 → cp 1304 |
| 105 | score cp 1300 → cp 1301 |
| 106 | score cp 1300 → cp 1296 |
| 107 | score cp 1300 → cp 1295 |
| 108 | score cp 1300 → cp 1295 |
| 109 | score cp 600 → cp 496 |
| 111 | score cp 1400 → cp 1476 |
| 112 | score cp 1400 → cp 1458 |
| 113 | score cp 1400 → cp 1451 |
| 114 | score cp 1400 → cp 1444 |
| 115 | score cp 1400 → cp 1442 |
| 116 | score cp 1400 → cp 1438 |
| 117 | score cp 1400 → cp 1432 |
| 118 | score cp 1400 → cp 1428 |
| 119 | score cp 1400 → cp 1426 |
| 120 | score cp 1400 → cp 1426 |
| 121 | score cp 1400 → cp 1419 |
| 122 | score cp 1400 → cp 1413 |
| 123 | score cp 1400 → cp 1410 |
| 124 | score cp 1400 → cp 1409 |
| 125 | score cp 1400 → cp 1407 |
| 126 | score cp 1400 → cp 1401 |
| 127 | score cp 1400 → cp 1401 |
| 128 | score cp 1400 → cp 1398 |
| 129 | score cp 1400 → cp 1397 |
| 130 | score cp 1400 → cp 1395 |
| 131 | score cp 1400 → cp 1393 |
| 132 | score cp 1400 → cp 1393 |
| 133 | score cp 1400 → cp 1388 |
| 134 | score cp 1400 → cp 1388 |
| 135 | score cp 1400 → cp 1388 |
| 136 | score cp 1400 → cp 1385 |
| 137 | score cp 1400 → cp 1380 |
| 138 | score cp 1400 → cp 1376 |
| 139 | score cp 1300 → cp 1345 |
| 140 | score cp 1300 → cp 1342 |
| 141 | score cp 1300 → cp 1337 |
| 142 | score cp 1300 → cp 1337 |
| 143 | score cp 1300 → cp 1336 |
| 144 | score cp 1300 → cp 1330 |
| 145 | score cp 600 → cp 539 |
| 147 | score cp 1400 → cp 1459 |
| 148 | score cp 1400 → cp 1450 |
| 149 | score cp 1400 → cp 1450 |
| 150 | score cp 1400 → cp 1450 |
| 151 | score cp 1400 → cp 1431 |
| 152 | score cp 1400 → cp 1429 |
| 153 | score cp 1400 → cp 1424 |
| 154 | score cp 1400 → cp 1421 |
| 155 | score cp 1400 → cp 1420 |
| 156 | score cp 1400 → cp 1416 |
| 157 | score cp 1400 → cp 1414 |
| 158 | score cp 1400 → cp 1410 |
| 159 | score cp 1400 → cp 1405 |
| 160 | score cp 1400 → cp 1404 |
| 161 | score cp 1400 → cp 1401 |
| 162 | score cp 1400 → cp 1395 |
| 163 | score cp 1400 → cp 1393 |
| 164 | score cp 1400 → cp 1389 |
| 165 | score cp 1400 → cp 1389 |
| 166 | score cp 1400 → cp 1389 |
| 167 | score cp 1400 → cp 1384 |
| 168 | score cp 1400 → cp 1384 |
| 169 | score cp 1400 → cp 1380 |
| 170 | score cp 1400 → cp 1379 |
| 171 | score cp 1400 → cp 1379 |
| 172 | score cp 1400 → cp 1376 |
| 173 | score cp 1400 → cp 1373 |
| 174 | score cp 1400 → cp 1367 |
| 175 | score cp 1300 → cp 1343 |
| 176 | score cp 1300 → cp 1334 |
| 177 | score cp 1300 → cp 1332 |
| 178 | score cp 1300 → cp 1332 |
| 179 | score cp 1300 → cp 1327 |
| 180 | score cp 1300 → cp 1325 |
| 181 | score cp 600 → cp 518 |

</details>

#### `draws/opening-4-fen.uci`

<details><summary>The records</summary>

| Line | Change |
|---|---|
| 42 | score cp 1400 → cp 1443 |
| 43 | score cp 1400 → cp 1443 |
| 44 | score cp 1400 → cp 1439 |
| 45 | score cp 1400 → cp 1434 |
| 46 | score cp 1400 → cp 1433 |
| 47 | score cp 1400 → cp 1425 |
| 48 | score cp 1400 → cp 1420 |
| 49 | score cp 1400 → cp 1414 |
| 50 | score cp 1400 → cp 1411 |
| 51 | score cp 1400 → cp 1410 |
| 52 | score cp 1400 → cp 1410 |
| 53 | score cp 1400 → cp 1410 |
| 54 | score cp 1400 → cp 1405 |
| 55 | score cp 1400 → cp 1404 |
| 56 | score cp 1400 → cp 1404 |
| 57 | score cp 1400 → cp 1402 |
| 59 | score cp 1400 → cp 1398 |
| 60 | score cp 1400 → cp 1398 |
| 61 | score cp 1400 → cp 1394 |
| 62 | score cp 1400 → cp 1394 |
| 63 | score cp 1400 → cp 1389 |
| 64 | score cp 1400 → cp 1389 |
| 65 | score cp 1400 → cp 1388 |
| 66 | score cp 1400 → cp 1387 |
| 67 | score cp 1400 → cp 1386 |
| 68 | score cp 1400 → cp 1382 |
| 69 | score cp 1400 → cp 1376 |
| 70 | score cp 1300 → cp 1321 |
| 71 | score cp 1300 → cp 1305 |
| 72 | score cp 1300 → cp 1304 |
| 73 | score cp 1300 → cp 1301 |
| 74 | score cp 1300 → cp 1296 |
| 75 | score cp 1300 → cp 1295 |
| 76 | score cp 1300 → cp 1295 |
| 77 | score cp 600 → cp 496 |
| 78 | score cp 1400 → cp 1438 |
| 79 | score cp 1400 → cp 1435 |
| 80 | score cp 1400 → cp 1426 |
| 81 | score cp 1400 → cp 1424 |
| 82 | score cp 1400 → cp 1417 |
| 83 | score cp 1400 → cp 1412 |
| 84 | score cp 1400 → cp 1410 |
| 85 | score cp 1400 → cp 1406 |
| 86 | score cp 1400 → cp 1403 |
| 87 | score cp 1400 → cp 1403 |
| 88 | score cp 1400 → cp 1402 |
| 89 | score cp 1400 → cp 1397 |
| 90 | score cp 1400 → cp 1396 |
| 91 | score cp 1400 → cp 1394 |
| 92 | score cp 1400 → cp 1392 |
| 93 | score cp 1400 → cp 1390 |
| 94 | score cp 1400 → cp 1390 |
| 95 | score cp 1400 → cp 1387 |
| 96 | score cp 1400 → cp 1386 |
| 97 | score cp 1400 → cp 1384 |
| 98 | score cp 1400 → cp 1384 |
| 99 | score cp 1400 → cp 1381 |
| 100 | score cp 1400 → cp 1381 |
| 101 | score cp 1400 → cp 1380 |
| 102 | score cp 1400 → cp 1377 |
| 103 | score cp 1400 → cp 1373 |
| 104 | score cp 1400 → cp 1372 |
| 105 | score cp 1400 → cp 1354 |
| 106 | score cp 1300 → cp 1321 |
| 107 | score cp 1300 → cp 1305 |
| 108 | score cp 1300 → cp 1304 |
| 109 | score cp 1300 → cp 1301 |
| 110 | score cp 1300 → cp 1296 |
| 111 | score cp 1300 → cp 1295 |
| 112 | score cp 1300 → cp 1295 |
| 113 | score cp 600 → cp 496 |
| 114 | score cp 1400 → cp 1476 |
| 115 | score cp 1400 → cp 1458 |
| 116 | score cp 1400 → cp 1451 |
| 117 | score cp 1400 → cp 1444 |
| 118 | score cp 1400 → cp 1442 |
| 119 | score cp 1400 → cp 1438 |
| 120 | score cp 1400 → cp 1432 |
| 121 | score cp 1400 → cp 1428 |
| 122 | score cp 1400 → cp 1426 |
| 123 | score cp 1400 → cp 1426 |
| 124 | score cp 1400 → cp 1419 |
| 125 | score cp 1400 → cp 1413 |
| 126 | score cp 1400 → cp 1410 |
| 127 | score cp 1400 → cp 1409 |
| 128 | score cp 1400 → cp 1407 |
| 129 | score cp 1400 → cp 1401 |
| 130 | score cp 1400 → cp 1401 |
| 131 | score cp 1400 → cp 1398 |
| 132 | score cp 1400 → cp 1397 |
| 133 | score cp 1400 → cp 1395 |
| 134 | score cp 1400 → cp 1393 |
| 135 | score cp 1400 → cp 1393 |
| 136 | score cp 1400 → cp 1388 |
| 137 | score cp 1400 → cp 1388 |
| 138 | score cp 1400 → cp 1388 |
| 139 | score cp 1400 → cp 1385 |
| 140 | score cp 1400 → cp 1380 |
| 141 | score cp 1400 → cp 1376 |
| 142 | score cp 1300 → cp 1362 |
| 143 | score cp 1300 → cp 1345 |
| 144 | score cp 1300 → cp 1342 |
| 145 | score cp 1300 → cp 1337 |
| 146 | score cp 1300 → cp 1337 |
| 147 | score cp 1300 → cp 1336 |
| 148 | score cp 1300 → cp 1330 |
| 149 | score cp 600 → cp 539 |
| 150 | score cp 1400 → cp 1459 |
| 151 | score cp 1400 → cp 1450 |
| 152 | score cp 1400 → cp 1450 |
| 153 | score cp 1400 → cp 1450 |
| 154 | score cp 1400 → cp 1431 |
| 155 | score cp 1400 → cp 1429 |
| 156 | score cp 1400 → cp 1424 |
| 157 | score cp 1400 → cp 1421 |
| 158 | score cp 1400 → cp 1420 |
| 159 | score cp 1400 → cp 1416 |
| 160 | score cp 1400 → cp 1414 |
| 161 | score cp 1400 → cp 1410 |
| 162 | score cp 1400 → cp 1405 |
| 163 | score cp 1400 → cp 1404 |
| 164 | score cp 1400 → cp 1401 |
| 165 | score cp 1400 → cp 1395 |
| 166 | score cp 1400 → cp 1393 |
| 167 | score cp 1400 → cp 1389 |
| 168 | score cp 1400 → cp 1389 |
| 169 | score cp 1400 → cp 1389 |
| 170 | score cp 1400 → cp 1384 |
| 171 | score cp 1400 → cp 1384 |
| 172 | score cp 1400 → cp 1380 |
| 173 | score cp 1400 → cp 1379 |
| 174 | score cp 1400 → cp 1379 |
| 175 | score cp 1400 → cp 1376 |
| 176 | score cp 1400 → cp 1373 |
| 177 | score cp 1400 → cp 1367 |
| 178 | score cp 1300 → cp 1357 |
| 179 | score cp 1300 → cp 1343 |
| 180 | score cp 1300 → cp 1334 |
| 181 | score cp 1300 → cp 1332 |
| 182 | score cp 1300 → cp 1332 |
| 183 | score cp 1300 → cp 1327 |
| 184 | score cp 1300 → cp 1325 |
| 185 | score cp 600 → cp 518 |

</details>

#### `equal-scores.uci`

| Line | Change |
|---|---|
| 35 | score cp 0 → cp 36 |
| 37 | score cp 0 → cp 35 |

#### `multipv/finished-depths.uci`

| Line | Change |
|---|---|
| 33 | score cp 900 → cp 1070 |
| 34 | score cp 900 → cp 1059 |
| 36 | score cp 900 → cp 1049 |
| 37 | score cp 900 → cp 1041 |

#### `multipv/root-move-count.uci`

| Line | Change |
|---|---|
| 23 | score cp -900 → cp -1022 |
| 28 | score cp 0 → cp 36 |
| 29 | score cp 0 → cp 35 |
| 30 | score cp 0 → cp 33 |
| 31 | score cp 0 → cp 32 |
| 32 | score cp 0 → cp 18 |
| 33 | score cp 0 → cp 16 |
| 34 | score cp 0 → cp 15 |
| 35 | score cp 0 → cp 13 |
| 36 | score cp 0 → cp 10 |
| 37 | score cp 0 → cp 9 |
| 38 | score cp 0 → cp 8 |
| 39 | score cp 0 → cp 3 |
| 40 | score cp 0 → cp -1 |
| 41 | score cp 0 → cp -2 |
| 42 | score cp 0 → cp -3 |
| 43 | score cp 0 → cp -3 |
| 44 | score cp 0 → cp -5 |
| 45 | score cp 0 → cp -18 |
| 46 | score cp 0 → cp -21 |
| 47 | score cp 0 → cp -28 |

#### `multipv/retained-setting.uci`

| Line | Change |
|---|---|
| 31 | score cp 0 → cp 36 |
| 32 | score cp 0 → cp 35 |
| 33 | score cp 0 → cp 33 |
| 38 | score cp 0 → cp 30 |
| 39 | score cp 0 → cp 24 |
| 40 | score cp 0 → cp 12 |

#### `pondering/depths.uci`

| Line | Change |
|---|---|
| 45 | score cp 300 → cp 443 |
| 49 | score cp 300 → cp 443 |
| 50 | score cp 500 → cp 523 |
| 54 | score cp 300 → cp 443 |
| 55 | score cp 500 → cp 523 |
| 56 | score cp 500 → cp 523 |
| 59 | score cp 300 → cp 443 |
| 60 | score cp 500 → cp 523 |
| 61 | score cp 500 → cp 523 |
| 64 | score cp 600 → cp 723 |
| 70 | score cp -900 → cp -1022 |
| 74 | score cp -900 → cp -1022 |
| 81 | score cp -900 → cp -1022 |
| 88 | score cp -900 → cp -1022 |
| 98 | score cp 0 → cp 36 |

#### `new-game.uci`

| Line | Change |
|---|---|
| 45 | score cp -900 → cp -1022 |

#### `pondering/multipv.uci`

| Line | Change |
|---|---|
| 40 | score cp 300 → cp 443 |
| 41 | score cp 0 → cp 171 |
| 42 | score cp 500 → cp 523 |
| 43 | score cp 200 → cp 230 |
| 44 | score cp 500 → cp 523 |
| 45 | score cp 200 → cp 230 |
| 50 | score cp 300 → cp 443 |
| 51 | score cp 0 → cp 171 |
| 52 | score cp 0 → cp 169 |
| 53 | score cp 500 → cp 523 |
| 54 | score cp 200 → cp 230 |
| 55 | score cp 0 → cp 156 |

#### `pondering/scores-go.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 42 | score cp 600 → cp 723 |
| 46 | score cp -900 → cp -1022 |
| 53 | score cp 0 → cp 36 |
| 55 | score cp 0 → cp 35 |

#### `startpos.uci`

| Line | Change |
|---|---|
| 37 | score cp 0 → cp 36 |
| 39 | score cp 0 → cp 35 |
| 47 | score cp 0 → cp 36 |
| 49 | score cp 0 → cp 35 |

#### `startpos-depth-2.uci`

| Line | Change |
|---|---|
| 45 | score cp 0 → cp 36 |
| 52 | score cp 0 → cp 42 |
| 53 | nodes 19 → `{nodes}` (D145 or the order of cutoffs) |

#### `position-moves.uci`

| Line | Change |
|---|---|
| 55 | score cp -2500 → cp -2679 |
| 80 | score cp -1700 → cp -1716 |
| 102 | score cp 0 → cp -91 |
| 113 | score cp 0 → cp 36 |
| 115 | score cp 0 → cp 35 |
| 125 | score cp -900 → cp -1049 |
| 134 | score cp 0 → cp 36 |
| 136 | score cp 0 → cp 35 |

#### `pondering/during-search.uci`

| Line | Change |
|---|---|
| 18 | score cp -900 → cp -1022 |

#### `pondering/end-of-input-while-deepening.uci`

| Line | Change |
|---|---|
| 23 | score cp -900 → cp -1022 |

#### `pondering/end-of-input-while-held.uci`

| Line | Change |
|---|---|
| 33 | score cp 300 → cp 443 |
| 34 | score cp 500 → cp 523 |
| 35 | score cp 500 → cp 523 |
| 36 | score cp 600 → cp 723 |

#### `pondering/held-move.uci`

| Line | Change |
|---|---|
| 37 | score cp 300 → cp 443 |
| 38 | score cp 500 → cp 523 |
| 39 | score cp 500 → cp 523 |
| 52 | score cp -900 → cp -1022 |

#### `pondering/infinite.uci`

| Line | Change |
|---|---|
| 37 | score cp 300 → cp 443 |
| 38 | score cp 500 → cp 523 |
| 50 | score cp -900 → cp -1022 |

#### `pondering/limit-held.uci`

| Line | Change |
|---|---|
| 45 | score cp 300 → cp 443 |
| 46 | score cp 500 → cp 523 |
| 59 | score cp 300 → cp 443 |
| 74 | score cp 300 → cp 443 |
| 75 | score cp 500 → cp 523 |
| 85 | score cp 300 → cp 443 |
| 86 | score cp 500 → cp 523 |
| 94 | score cp 300 → cp 443 |
| 95 | score cp 500 → cp 523 |
| 96 | score cp 500 → cp 523 |
| 97 | score cp 600 → cp 723 |
| 117 | score cp -900 → cp -1022 |

#### `pondering/option-values.uci`

| Line | Change |
|---|---|
| 75 | score cp -900 → cp -1022 |

#### `pondering/ponderhit-ignored.uci`

| Line | Change |
|---|---|
| 50 | score cp 300 → cp 443 |
| 51 | score cp 500 → cp 523 |
| 59 | score cp 300 → cp 443 |
| 60 | score cp 500 → cp 523 |
| 76 | score cp -900 → cp -1022 |

#### `pondering/quit-while-deepening.uci`

| Line | Change |
|---|---|
| 23 | score cp -900 → cp -1022 |

#### `pondering/quit-while-held.uci`

| Line | Change |
|---|---|
| 33 | score cp 300 → cp 443 |
| 34 | score cp 500 → cp 523 |
| 35 | score cp 500 → cp 523 |
| 36 | score cp 600 → cp 723 |

#### `pondering/rejected.uci`

| Line | Change |
|---|---|
| 35 | score cp 300 → cp 443 |
| 36 | score cp 500 → cp 523 |
| 51 | score cp 300 → cp 443 |
| 56 | score cp 300 → cp 443 |

#### `pondering/scores-ponder.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 42 | score cp 600 → cp 723 |
| 49 | score cp -900 → cp -1022 |
| 59 | score cp 0 → cp 36 |
| 61 | score cp 0 → cp 35 |

#### `pondering/unchanged-false.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 48 | score cp 300 → cp 443 |
| 49 | score cp 500 → cp 523 |
| 56 | score cp 300 → cp 443 |
| 57 | score cp 0 → cp 171 |
| 58 | score cp 500 → cp 523 |
| 59 | score cp 200 → cp 230 |
| 64 | score cp -900 → cp -1022 |

#### `pondering/unchanged-true.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 48 | score cp 300 → cp 443 |
| 49 | score cp 500 → cp 523 |
| 56 | score cp 300 → cp 443 |
| 57 | score cp 0 → cp 171 |
| 58 | score cp 500 → cp 523 |
| 59 | score cp 200 → cp 230 |
| 64 | score cp -900 → cp -1022 |

#### `pondering/wrong-guess.uci`

| Line | Change |
|---|---|
| 32 | score cp 0 → cp 36 |
| 40 | score cp 0 → cp 53 |

#### `castling-letters/kingside-h.uci`

| Line | Change |
|---|---|
| 26 | score cp 500 → cp 522 |

#### `castling-letters/kingside-kk.uci`

| Line | Change |
|---|---|
| 26 | score cp 500 → cp 522 |

#### `fen-boards/excess-material-black.uci`

| Line | Change |
|---|---|
| 40 | score cp -900 → cp -1022 |
| 58 | score cp 2200 → cp 2170 |

#### `fen-boards/excess-material-white.uci`

| Line | Change |
|---|---|
| 42 | score cp -900 → cp -1022 |
| 58 | score cp 2500 → cp 2546 |

#### `fen-boards/nine-pawns.uci`

| Line | Change |
|---|---|
| 30 | score cp -900 → cp -1022 |
| 46 | score cp 1300 → cp 1292 |

#### `fen-boards/promoted-marker.uci`

| Line | Change |
|---|---|
| 32 | score cp -900 → cp -1022 |

#### `fen-pilot/field-counts.uci`

| Line | Change |
|---|---|
| 39 | score cp -900 → cp -1022 |
| 49 | score cp 500 → cp 483 |
| 54 | score cp 500 → cp 483 |
| 61 | score cp 500 → cp 483 |
| 72 | score cp 500 → cp 483 |
| 78 | score cp 0 → cp 9 |
| 84 | score cp 0 → cp 63 |
| 89 | score cp 100 → cp 161 |
| 94 | score cp 100 → cp 150 |
| 99 | score cp 100 → cp 161 |
| 104 | score cp 100 → cp 150 |
| 112 | score cp 500 → cp 533 |
| 117 | score cp -500 → cp -499 |
| 129 | score cp -500 → cp -499 |
| 152 | score cp -500 → cp -499 |

#### `fen-pilot/move-letter-case.uci`

| Line | Change |
|---|---|
| 40 | score cp -900 → cp -1022 |
| 45 | score cp 0 → cp 4 |
| 52 | score cp 0 → cp 30 |
| 66 | score cp 0 → cp -12 |
| 75 | score cp -900 → cp -912 |
| 87 | score cp -900 → cp -912 |
| 103 | score cp -900 → cp -912 |
| 108 | score cp -500 → cp -468 |
| 117 | score cp -500 → cp -468 |
| 124 | score cp 900 → cp 938 |

#### `go-depth.uci`

| Line | Change |
|---|---|
| 31 | score cp -900 → cp -1022 |
| 40 | score cp -900 → cp -1022 |
| 48 | score cp 0 → cp 36 |
| 51 | score cp 0 → cp 36 |
| 62 | score cp 0 → cp 36 |
| 65 | score cp 0 → cp 36 |
| 70 | score cp 0 → cp 36 |
| 73 | score cp 0 → cp 36 |

#### `go-infinite.uci`

| Line | Change |
|---|---|
| 34 | score cp -900 → cp -1022 |
| 48 | score cp -900 → cp -1022 |
| 73 | score cp -900 → cp -1022 |
| 83 | score cp -900 → cp -1022 |
| 95 | score cp -900 → cp -1049 |
| 105 | score cp -900 → cp -1049 |

#### `go-nodes.uci`

Lines 83 to 97 (the blocked pawns at 18 and 19 nodes) are replaced by the
block at `7k/5K2/8/8/8/3R2P1/8/8 b` described above; the rows below for 89,
95 and 96 are what the restager gave for the old block before it was
replaced.


| Line | Change |
|---|---|
| 75 | score cp 0 → cp 36 |
| 80 | score cp 0 → cp 36 |
| 89 | score cp 0 → cp 42 |
| 95 | score cp 0 → cp 42 |
| 96 | nodes 19 → `{nodes}` (D145 or the order of cutoffs) |
| 109 | score cp -900 → cp -1022 |
| 119 | score cp -900 → cp -1022 |

#### `go-parameters.uci`

| Line | Change |
|---|---|
| 30 | score cp 0 → cp 36 |
| 36 | score cp 0 → cp 36 |
| 55 | score cp 0 → cp 36 |
| 57 | score cp 0 → cp 35 |
| 63 | score cp 0 → cp 36 |
| 65 | score cp 0 → cp 35 |
| 71 | score cp 0 → cp 36 |
| 73 | score cp 0 → cp 35 |
| 79 | score cp 0 → cp 36 |
| 81 | score cp 0 → cp 35 |
| 87 | score cp 0 → cp 36 |
| 89 | score cp 0 → cp 35 |
| 95 | score cp 0 → cp 36 |
| 97 | score cp 0 → cp 35 |
| 103 | score cp 0 → cp 36 |
| 105 | score cp 0 → cp 35 |
| 119 | score cp -900 → cp -1022 |
| 130 | score cp -900 → cp -1049 |
| 142 | score cp -900 → cp -1049 |
| 152 | score cp -900 → cp -1049 |

#### `halfmove-clock.uci`

| Line | Change |
|---|---|
| 41 | score cp -900 → cp -1049 |
| 54 | score cp -900 → cp -1022 |

#### `hash/accepted-values.uci`

| Line | Change |
|---|---|
| 20 | score cp 0 → cp 36 |

#### `hash/during-search.uci`

| Line | Change |
|---|---|
| 16 | score cp -900 → cp -1022 |

#### `multipv/option-values.uci`

| Line | Change |
|---|---|
| 25 | score cp 0 → cp 36 |
| 26 | score cp 0 → cp 35 |
| 27 | score cp 0 → cp 33 |
| 35 | score cp 0 → cp 36 |
| 36 | score cp 0 → cp 35 |
| 37 | score cp 0 → cp 33 |
| 45 | score cp 0 → cp 36 |
| 46 | score cp 0 → cp 35 |
| 47 | score cp 0 → cp 33 |
| 55 | score cp 0 → cp 36 |
| 56 | score cp 0 → cp 35 |
| 57 | score cp 0 → cp 33 |
| 65 | score cp 0 → cp 36 |
| 66 | score cp 0 → cp 35 |
| 67 | score cp 0 → cp 33 |
| 75 | score cp 0 → cp 36 |
| 76 | score cp 0 → cp 35 |
| 77 | score cp 0 → cp 33 |

#### `multipv/setoption-during-search.uci`

| Line | Change |
|---|---|
| 24 | score cp -900 → cp -1022 |
| 37 | score cp 0 → cp 36 |
| 38 | score cp 0 → cp 35 |
| 39 | score cp 0 → cp 33 |

#### `multipv/settings.uci`

| Line | Change |
|---|---|
| 15 | score cp 0 → cp 36 |
| 21 | score cp 0 → cp 36 |
| 22 | score cp 0 → cp 35 |
| 23 | score cp 0 → cp 33 |
| 28 | score cp 0 → cp 36 |

#### `rejected-position-opposite-check.uci`

| Line | Change |
|---|---|
| 49 | score cp -900 → cp -1022 |

#### `rejected-position.uci`

| Line | Change |
|---|---|
| 51 | score cp -900 → cp -1022 |
| 67 | score cp -900 → cp -1022 |
| 83 | score cp -900 → cp -1022 |
| 99 | score cp -900 → cp -1022 |
| 113 | score cp -900 → cp -1022 |
| 126 | score cp -900 → cp -1022 |
| 139 | score cp -900 → cp -1022 |

#### `selective-depth.uci`

| Line | Change |
|---|---|
| 23 | score cp 0 → cp 36 |
| 43 | score cp 0 → cp 42 |
| 44 | nodes 19 → `{nodes}` (D145 or the order of cutoffs) |

#### `setoption-name/any-word.uci`

| Line | Change |
|---|---|
| 24 | score cp 0 → cp 36 |
| 25 | score cp 0 → cp 35 |

#### `setoption-name/missing-name-word.uci`

| Line | Change |
|---|---|
| 26 | score cp 0 → cp 36 |

#### `setoption-name/no-break-space-name.uci`

| Line | Change |
|---|---|
| 26 | score cp 0 → cp 36 |
| 27 | score cp 0 → cp 35 |

#### `setoption-name/value-in-name-position.uci`

| Line | Change |
|---|---|
| 25 | score cp 0 → cp 36 |
| 26 | score cp 0 → cp 35 |

#### `stop-position-go.uci`

| Line | Change |
|---|---|
| 32 | score cp -900 → cp -1022 |
| 45 | score cp -900 → cp -1022 |
| 52 | score cp -900 → cp -1022 |
| 68 | score cp -900 → cp -1049 |


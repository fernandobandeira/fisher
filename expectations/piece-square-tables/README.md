# PeSTO's piece-square tables

Staged on 2026-12-05 by fisher-b2e.2 for fisher-b2e.4, under fisher-r6y
D162 to D166. The author implements none of fisher-b2e.4, and nothing here
came from fisher: the numbers are PeSTO's, as the Chess Programming Wiki
publishes them; the evaluations come from a Python evaluation that reads
them, and from counts made by hand.

fisher-b2e.4 makes fisher's evaluation equal these values (D163, the first
claim of D165). The check in the tests of `search` that compares the two is
ignored until then; see [Activation](#activation).

## Files

| File | What it holds | Where it comes from | Written by |
|---|---|---|---|
| [`pesto.c`](pesto.c) | PeSTO's code, as published, under a header with its source | The code block of [PeSTO's Evaluation Function](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function), fetched on 2026-12-05 | Copied by hand, unchanged below the header |
| [`pesto.tsv`](pesto.tsv) | The data file: the piece values, the 12 piece-square tables and the phase weights | Every number of `pesto.c` | `python3 -I stage.py tables` |
| [`pesto.py`](pesto.py) | The Python evaluation every reference imports; prints the evaluation of a FEN, or with `--count` the count behind it | The computation below | Written for this ticket |
| [`evaluations.tsv`](evaluations.tsv) | The evaluation of the 300 positions of `strength/ordering-sample.tsv` and the 2,000 of `strength/series-openings.epd` | `pesto.py` | `python3 -I stage.py evaluations` |
| [`counted.tsv`](counted.tsv) | Nine positions chosen and counted by hand | [Counted by hand](#counted-by-hand) | By hand; `stage.py check` confirms them |
| [`stage.py`](stage.py) | Writes `pesto.tsv` and `evaluations.tsv`, checks all three files, runs the broken copies | — | Written for this ticket |

Run every command from this directory with python-chess 1.11.2 and Python
3.9.6, the versions the other references use:

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I stage.py tables        # pesto.tsv from pesto.c
venv/bin/python -I stage.py evaluations   # evaluations.tsv
venv/bin/python -I stage.py check         # 2309 staged values checked; 0 failures
venv/bin/python -I stage.py broken        # each broken copy fails; see Seen failing
venv/bin/python -I pesto.py --count '<fen>'
```

## Source and licence

- **Page.** <https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function>,
  section "Source Code". Fetched on 2026-12-05 (UTC). The wiki is a
  "temporary, read-only recovery" and shows no revision number, so
  `pesto.c` keeps the block, and its header gives the block's SHA-256
  (`7e99555f…7575644d`, 237 lines). The page names GerdIsenberg as its
  contributor.
- **Author.** Ronald Friederich, whose engine RofChade the values come
  from (tuned by Texel's method, the page says). The code is "based on
  Pawel Koziol's implementation in TSCP by Tom Kerrigan".
- **Licence.** The page's footer: "The chessprogrammingwiki is licensed CC
  BY-SA 3.0 by its contributors." CC BY-SA 3.0 allows copying and adapting
  with attribution, the adaptation under the same licence. `pesto.c` is the
  block unchanged under an attribution header; `pesto.tsv` is an adaptation
  and says it is under CC BY-SA 3.0. See [Open questions](#open-questions)
  for what this means for fisher-b2e.4.
- **A second copy.** Koziol's PeSTO version of TSCP,
  <http://www.tckerrigan.com/Chess/TSCP/Community/tscp_pesto.zip> (posted on
  2021-02-10; SHA-256 of the zip
  `1f283313afc25d7c0c4cb01c36422a2185f0bb9fb879368f918053ff63a03fd6`),
  `src/eval.c`, holds the same 12 tables and 12 piece values, number for
  number (checked by parsing both). It is not kept here; it is read only
  where the wiki's block leaves the board layout unsaid.

## How PeSTO computes the evaluation

Lines are those of [`pesto.c`](pesto.c); line *n* of the published block is
line *n* + 20 there.

1. **Piece kinds and colors.** PAWN to KING are 0 to 5 (lines 21–26), WHITE
   0 and BLACK 1 (29–30). A piece code is 2 × kind + color (32–43), and
   PCOLOR takes the color back (46).
2. **Piece values.** `mg_value` and `eg_value` (54–55): pawn 82 and 94,
   knight 337 and 281, bishop 365 and 297, rook 477 and 512, queen 1025 and
   936, king 0 and 0. `mg` is the opening, `eg` the endgame. A king adds
   its table entry alone.
3. **The tables.** Twelve arrays of 64 entries, an opening and an endgame
   table for each piece kind (60–190), gathered by kind in `mg_pesto_table`
   and `eg_pesto_table` (192–210). `init_tables` (216–227) adds the piece
   value to every entry: `mg_table[pc][sq] = mg_value[p] +
   mg_pesto_table[p][sq]`, and the same for the endgame.
4. **Which square an entry belongs to, for White.** A White piece on
   board square `sq` reads entry `sq` (221–222). The code does not say
   which square `board[0]` is (49). The board is TSCP's, whose `defs.h`
   (in the zip above, lines 30–45) sets `A8` to 0 and `H1` to 63, rank 8
   first and file a first in each rank; its `data.c` starts the board with
   Black's pieces (`init_color`, lines 159–168). So the tables are laid out
   from a8, as they read on the page: the first row of each array is rank 8
   as White sees it. The numbers agree: the pawn tables' first and last rows
   are 0 (a pawn never stands on rank 1 or 8), the second row is the
   largest (`mg_pawn_table` 98, 134, …; `eg_pawn_table` 178, 173, …, a
   White pawn one step from promotion), and the opening king table's last
   row rewards g1 (24) and c1 (12), where a White king stands after
   castling, over e1 (8) and d1 (−54).
5. **Which square, for Black.** A Black piece on `sq` reads entry
   `FLIP(sq)` (223–224), where `FLIP(sq)` is `sq ^ 56` (51): the same file,
   the rank mirrored (rank 1 for rank 8, rank 2 for rank 7). A Black piece
   on d7 reads the entry a White piece reads on d2. TSCP's `flip` array
   (`eval.c` 18–27) is the same mapping. Not the board turned half round:
   a Black piece on a8 reads a1's entry, not h1's.
6. **Phase weights.** `gamephaseInc` (212), indexed by piece code: pawn 0,
   knight 1, bishop 1, rook 2, queen 4, king 0, the same for both colors.
   Each piece adds its weight to `gamePhase` (246). The pieces of the
   starting position weigh 4 + 4 + 8 + 8 = 24.
7. **The cap.** `if (mgPhase > 24) mgPhase = 24; /* in case of early
   promotion */` (254). A promotion can raise the game phase above 24 (a
   pawn weighs 0, a queen 4); the opening weight is then 24 and the endgame
   weight 0, never negative.
8. **The sums.** Each piece adds its opening entry to its color's opening
   sum and its endgame entry to its color's endgame sum (244–245).
9. **Side to move.** `mgScore = mg[side2move] - mg[OTHER(side2move)]` and
   the same for `egScore` (251–252): both are for the side to move, and so
   is the result (256). There is no term for having the move: a position
   and the same position with the other side to move evaluate to opposite
   numbers.
10. **The mix.** `return (mgScore * mgPhase + egScore * egPhase) / 24;`
    (256), with `egPhase = 24 - mgPhase` (255).
11. **The rounding.** C's `/` on `int` truncates toward zero (C99 6.5.5):
    −6748 / 24 is −281, where Python's `//` gives −282. `pesto.py`
    divides the magnitude and puts the sign back (`truncate`); Rust's `/`
    on `i32` truncates as C's does.
12. **One more check of the sign.** TSCP's version computes the mix for
    White and negates it when Black is to move (`eval.c` 286–299). That
    agrees with the wiki's because truncation toward zero gives −(x / 24)
    for (−x) / 24. A flooring division would not: the two orders would give
    different numbers.

`pesto.tsv` writes these numbers as records: `value`, `table` (one record a
rank, rank 8 first, files a to h), `weight` and `maximum` (24, the cap and
the divisor). Its header says which lines of `pesto.c` each record comes
from. Opening and endgame are the names of `mg` and `eg` there.

## Counted by hand

Each count reads the entries from `pesto.c`, with the line of the rank row
it comes from. A table's rank *r* row is on the line of its declaration
plus 9 − *r*. `pesto.py --count '<fen>'` prints the same count, and
`stage.py check` confirms every total.

### `start`: the starting position, 0

`rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`. Every Black
piece stands on the square mirrored from a White piece of the same kind (a8
from a1, e7 from e2, …), and reads that square's entry, so the two colors'
opening sums are equal, and so are their endgame sums. Opening score 0,
endgame score 0. Game phase 4 × 1 + 4 × 1 + 4 × 2 + 2 × 4 = 24.
(0 × 24 + 0 × 0) / 24 = **0**.

### `mirrored-*`: one position, both sides to move, and its mirror

`4k3/8/8/8/8/5N2/8/4K3`: White Ke1, Nf3; Black Ke8.

| Piece | Entry read | Opening | Endgame |
|---|---|---|---|
| White knight f3 | f3: `mg_knight_table` rank 3 (line 88) 17, `eg_knight_table` rank 3 (line 99) −3 | 337 + 17 = 354 | 281 − 3 = 278 |
| White king e1 | e1: `mg_king_table` rank 1 (line 178) 8, `eg_king_table` rank 1 (line 189) −28 | 8 | −28 |
| Black king e8 | e1, mirrored | 8 | −28 |

White's sums 362 and 250; Black's 8 and −28. Game phase 1 (the knight).

- `mirrored-white`, White to move: opening score 354, endgame score 278.
  (354 × 1 + 278 × 23) / 24 = (354 + 6394) / 24 = 6748 / 24 = 281.17,
  **281**.
- `mirrored-black`, Black to move: −6748 / 24 = −281.17, **−281** (C
  truncates; flooring gives −282).
- `mirrored-colors-black`, `4k3/8/5n2/8/8/8/8/4K3 b`: the board mirrored
  and the colors swapped (Black Nf6, which reads f3's entries; the kings as
  before). Black to move: **281**, equal to `mirrored-white`.
- `mirrored-colors-white`, the same with White to move: **−281**.

### `phase-above-maximum`: seven queens, 1035

`qqq3k1/8/8/8/8/8/8/QQQQ2K1 w - - 0 1`: White Qa1, Qb1, Qc1, Qd1, Kg1;
Black Qa8, Qb8, Qc8, Kg8. Three White and two Black queens must have come
from promotions.

| Piece | Entry read | Opening | Endgame |
|---|---|---|---|
| White queen a1 | `mg_queen_table` rank 1 (line 156) −1; `eg_queen_table` rank 1 (line 167) −33 | 1025 − 1 = 1024 | 936 − 33 = 903 |
| White queen b1 | −18; −28 | 1007 | 908 |
| White queen c1 | −9; −22 | 1016 | 914 |
| White queen d1 | 10; −43 | 1035 | 893 |
| White king g1 | `mg_king_table` rank 1 (line 178) 24; `eg_king_table` rank 1 (line 189) −24 | 24 | −24 |
| Black queens a8, b8, c8 | a1, b1, c1, mirrored | 1024, 1007, 1016 | 903, 908, 914 |
| Black king g8 | g1, mirrored | 24 | −24 |

White's sums 4106 and 3594; Black's 3071 and 2701. White to move: opening
score 1035, endgame score 893. Game phase 7 × 4 = 28, capped at 24:
(1035 × 24 + 893 × 0) / 24 = **1035**. Without the cap: (1035 × 28 + 893 ×
(24 − 28)) / 24 = (28980 − 3572) / 24 = 25408 / 24 = 1058.67, 1058.

### `kings-and-pawns-*`: the endgame table alone, 87

`8/8/4k3/8/3P4/4K3/8/8`: White Ke3, Pd4; Black Ke6.

| Piece | Entry read | Opening | Endgame |
|---|---|---|---|
| White pawn d4 | `mg_pawn_table` rank 4 (line 65) 12; `eg_pawn_table` rank 4 (line 76) −7 | 82 + 12 = 94 | 94 − 7 = 87 |
| White king e3 | `mg_king_table` rank 3 (line 176) −44; `eg_king_table` rank 3 (line 187) 23 | −44 | 23 |
| Black king e6 | e3, mirrored | −44 | 23 |

White's sums 50 and 110; Black's −44 and 23. Game phase 0, so the endgame
score decides alone. `kings-and-pawns-white`: (94 × 0 + 87 × 24) / 24 =
2088 / 24 = **87**. `kings-and-pawns-black`: **−87**. An evaluation that
ignores the endgame table gives the opening score, 94.

### `negative-mix`: a negative mix that truncation and flooring round apart, −499

`6k1/8/8/8/8/8/8/R5K1 b - - 0 1`: White Ra1, Kg1; Black Kg8; Black to move.

| Piece | Entry read | Opening | Endgame |
|---|---|---|---|
| White rook a1 | `mg_rook_table` rank 1 (line 134) −19; `eg_rook_table` rank 1 (line 145) −9 | 477 − 19 = 458 | 512 − 9 = 503 |
| White king g1 | 24; −24 (lines 178, 189) | 24 | −24 |
| Black king g8 | g1, mirrored | 24 | −24 |

White's sums 482 and 479; Black's 24 and −24. Black to move: opening score
−458, endgame score −503. Game phase 2 (the rook). (−458 × 2 − 503 × 22) /
24 = (−916 − 11066) / 24 = −11982 / 24 = −499.25: **−499**, where flooring
gives −500.

## Positions nobody picked

`evaluations.tsv` holds `pesto.py`'s evaluation of every row of
`strength/ordering-sample.tsv` (300 positions drawn from games by the seed in
its header, at every stage of a game) and every line of
`strength/series-openings.epd` (2,000 openings, three moves for each side,
White to move). 1,997 of the openings have a game phase of 24, so they
check the tables and the squares more than the mix; the sample checks the
mix, the rounding and the endgame tables. None of the 2,300 has a game phase
above 24.

## The references read the tables

D162: the Python references and the shakmaty replays read the tables
through this directory, behind a switch that keeps today's material output.
fisher-b2e.3 uses the switch to restage; fisher-b2e.4 flips the Rust
replays.

**Python references.** Each reference that scored a position by its
material gains `--evaluation=tables`, which scores it by `pesto.py`
instead, for the side to move. `--evaluation=material` is the default. The
switch may stand anywhere among the arguments.

| Reference | Where it counted material |
|---|---|
| `../searchmoves/reference.py` | the horizon, and standing pat with `--past-the-horizon` |
| `../draws/reference.py` | the horizon |
| `../syzygy/search/reference.py` | the horizon, and standing pat with `--past-the-horizon` |
| `minimax.py` in `../go-mate/reference.txt` | the horizon, and standing pat with `--past-the-horizon`; it imports `pesto.py` from its own directory, so the commands in its header link it there |
| `derive.py` in `../fen-pilot/README.md` | each root move that is no draw by rule, for the color that moved: `-pesto.evaluate(board)` on the position after it |

**Drivers.** Every script under `expectations/` that imports one of those
references and writes or prints scores passes the switch on to it, at every
command, before its own arguments are read. Run through the driver itself,
each shows a material/tables difference:

| Driver | Run | Material | Tables |
|---|---|---|---|
| `../draws/draws.py sessions` | in a copy of the tree | `reference.txt`, `root-scores.tsv` as committed | both differ, and all 4 sessions it writes |
| `../syzygy/search/search.py sessions [--past-the-horizon] test-data/syzygy` | in a copy | outputs as committed | stops at its own D137 check: `c6c5 scores cp 65, not cp 100; nothing written` (below) |
| `../syzygy/options/options.py sessions [--past-the-horizon]` | in a copy | outputs as committed | stops before writing, in both forms (below); with that stop bypassed in a scratch copy, see below |
| `../pondering/second-moves.py '8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1' 1` | prints | `best cp 800` | `best cp 871` |
| `../past-the-horizon/root-scores.py ../searchmoves` | prints | `root-scores.tsv` as committed | 33 of its lines differ |
| `../past-the-horizon/second-occurrence.py` | asserts the fixture | passes | `fortress: ply 1: expected 0, got -206` |
| `../past-the-horizon/sessions.py ../searchmoves mate-in-one.uci` | prints | `OFF-MISMATCH score cp 900` | `OFF-MISMATCH score cp 1070` |
| `startpos.py`, `startpos5.py` in `../go-mate/reference.txt` | first lines | depth 1 `cp 0`; g1h3 `0` | depth 1 `cp 36`; g1h3 `9` |
| `derive.py` in `../fen-pilot/README.md`, from `../uci/fen-pilot/` | prints 27 lines | the 27 lines HEAD's script prints | 25 of 27 differ; `7k/8/5K1Q/8/8/8/8/8 b` scores `cp -1022` (the root move h8g8 leaves White a position `pesto.py` gives 1022) |

`options.py sessions` refuses `--evaluation=tables` in both horizon forms
before writing anything. Its defaults sessions copy the committed search
transcripts of `../uci/syzygy/search/`, which are scored by material; and
its run past the horizon compares against the sessions the ordinary run
wrote, so it cannot run either. fisher-b2e.3 restages the search
transcripts with the tables first, then lifts the stop
(`require_material_sources`). Every other session it writes now takes its
scores from the reference. The three during-search sessions also take the
opening score of their `go infinite`: `cp -900` by material, `cp -1022`
under the tables, in the record and its header comment.

To check that, the stop was bypassed in a scratch copy of the tree on
2026-12-05: `require_material_sources` did nothing and the defaults step
wrote nothing. Baseline: the same script's output with material, also
generated in a scratch copy.

- Ordinary output directory: 14 of its 25 generated sessions differ (the 6
  defaults sessions excluded), together with `reference.txt` and
  `root-scores.tsv`.
- `past-the-horizon/`: 10 of its 10 sessions differ, together with
  `reference.txt` and `root-scores.tsv`.

The other 11 ordinary sessions are the same under both evaluations. Ten
hold only table scores (`cp 20000`, `cp 1`, `cp 0`, `cp -1`, `cp -20000`),
which the evaluation does not change. In `probe-depth-3-fewer-pieces`,
depth 1 scores h1h2 `cp 500`, and the tables happen to give the same: the
position after it, `4k3/8/8/8/8/8/7R/4K3 b`, is −12010 / 24, truncated to
−500.

Two drivers ask the Rust reference in the tests of `search`, which shares
fisher's own evaluation (D35), the material count until fisher-b2e.4:
`sessions.py --rust=<script>`, and `draws-root-scores.py` for its roots of
more than eight pieces. With `--evaluation=tables` both stop with a message
instead of mixing the two evaluations.

Two material values inside the scripts stop a tables run, and fisher-b2e.3
restages them rather than this ticket: the `cp 100` of `search.py`'s D137
check (now marked in its comment), and the scores of
`test-data/second-occurrence-fortress.tsv` that `second-occurrence.py`
asserts. Sessions written by hand also carry literal scores no driver
regenerates, such as `cp 0` and `cp -900` in
`../uci/syzygy/options/accepted-values.uci` and `during-search.uci`.

No other Python file under `expectations/` scores a position: `syzygy.py`,
`self-play.py`, `tactical-puzzles.py` and the go-mate `interrupt.py` and
`find.py` count nothing, and `board_material` in `search.py` names a set of
pieces.

**The sweep for scores that bypass the switch** (2026-12-05, after two
review rounds each found one). Every Python file under `expectations/` was
parsed, and every string in its code was searched for a score (`cp N`,
`mate N`) and for a session record with a literal score or move. Every file
read was listed, to find committed transcripts copied into output. What
remains, and why it is safe:

- `search.py`'s D137 values (`cp 100`, `cp 19999`) stop a tables run before
  anything is written.
- `options.py` writes `< bestmove h8g8`, the sole legal move of the `go
  infinite` position, which `infinite_opening` asserts.
- The defaults sessions of `options.py` are copies of committed
  transcripts; the run refuses the tables, as above.
- The past-the-horizon runs of `search.py` and `options.py` compare against
  the ordinary run's output. Neither can run under the tables until
  fisher-b2e.3 restages their stops.
- `sessions.py --write` (`../past-the-horizon/`) replaces a literal record
  it reads where the selected evaluation gives another value. Under the
  tables it first checks every session given, before writing any
  (`preflight`), and refuses each one it cannot score, naming the file, the
  line and the reason. The third review of #271 found two such cases. Its
  parser skips records with `tbhits` and copies them through. Its position
  tracking adopts a `position` the engine rejected while searching, and it
  misses a `go` behind unknown words.
  - **What is refused.** Syzygy commands or records; a command sent or
    rejected while a search runs; a command after unknown words; a literal
    score or move record the parser does not read, or one outside any
    search. Then a material pre-pass: scored by material, the selected
    reference must reproduce every literal value the session holds, with
    nothing left for review by hand. The terminal `info depth 0 score mate
    0` (or `cp 0`), a `bestmove 0000` with no legal move, and a bestmove
    that is the root's only legal move are allowed, since no evaluation
    changes them.
  - **Over the 168 sessions of `../uci/`, one at a time, on 2026-12-05.**
    81 are accepted; 77 are refused (47 for Syzygy, 39 for records the
    parser does not read, such as `seldepth` or `tbhits` fields, 14 for the
    busy state, 2 for a command after unknown words, and 2 by the material
    pre-pass alone: `fen-boards/promoted-marker.uci` and
    `fen-pilot/field-counts.uci`); 10 did not finish within five minutes.
    Some sessions are refused for more than one reason. fisher-b2e.3
    restages the refused ones by other means.
  - **Checked against the reference.** `go-depth.uci`, accepted, is
    rewritten with `cp -1022` for h8g8 and `cp 36` for the starting position
    at depth 1, and keeps `cp 0` at depth 2. That is what
    `../searchmoves/reference.py --past-the-horizon --evaluation=tables`
    gives.
  - **Material output.** It is unchanged: the original and the new script
    print the same for 157 of the 168 sessions, and the 34 sessions both
    write are byte for byte the same. The other 11, the large positions
    `--rust` exists for, did not finish within two minutes per run, nor six
    of them within fifteen, so they were not compared. On the material path
    the script differs from the original only in printing through `say`
    and collecting what it does not reproduce.
- `draws-root-scores.py` reads `../draws/root-scores.tsv` for its roots and
  depths alone. `second-occurrence.py` asserts a fixture and fails under
  the tables. `draws.py` reads games and PGNs, and `syzygy.py`,
  `self-play.py` and `search.py ranks`/`won` read table rows; none of these
  is a score.

Prose is not regenerated: the hand-written header comments of the
`options.py` and `search.py` sessions explain each case with the values
of the time, some of them material counts such as `cp 300` and `cp 400`.
fisher-b2e.3 rewrites those headers when it restages.

**What reproduces today's output.** With the switch on material, rerun on
2026-12-05 with python-chess 1.11.2 and Python 3.9.6, against HEAD:

| Committed output | Regenerated by | Against HEAD |
|---|---|---|
| `../searchmoves/reference.txt` | its 14 `$` commands | 14 of 14 the same, with and without `--evaluation=material` |
| `../past-the-horizon/reference.txt` | its 15 `$` commands, from `../searchmoves/` | 15 of 15 the same, both ways |
| `../pondering/second-moves.txt` | its 6 `$` commands | 6 of 6 the same |
| `../go-mate/reference.txt`, "Small positions" | `minimax.py`, its 4 positions at their depths | 4 of 4 the same, both ways |
| `../go-mate/reference.txt`, starting position | `startpos.py`, `startpos5.py` | depths 1–3 and the first two root moves the same; the rest not rerun (minutes in Python) |
| `../draws/reference.txt`, `../draws/root-scores.tsv` | `draws.py sessions` | the same |
| `../uci/draws/fifty-moves.uci` | `draws.py sessions` | the same |
| `../syzygy/search/reference.txt`, `root-scores.tsv` | `search.py sessions test-data/syzygy` | the same |
| `../past-the-horizon/syzygy/reference.txt`, `root-scores.tsv` | `search.py sessions --past-the-horizon test-data/syzygy` | the same |
| `../uci/syzygy/search/` (12 sessions) | `search.py sessions`, one form or the other | 12 of 12 byte for byte |
| `../syzygy/options/reference.txt`, `root-scores.tsv`, and `past-the-horizon/` | `options.py sessions [--past-the-horizon]` | the same |
| `../uci/syzygy/options/` (31 of its 46 sessions) | `options.py sessions`, one form or the other | 31 of 31 the same records; the header comments differ, since their relative links were rewritten when the sessions moved into `../uci/` |
| `../past-the-horizon/root-scores.tsv` | `root-scores.py ../searchmoves` | the same |
| The derivation of `../fen-pilot/README.md` | `derive.py` | its 27 lines the same as HEAD's `derive.py` prints |

Not regenerated by any command, so not compared at HEAD:

- `../uci/draws/insufficient-material.uci`, `opening-4-fen.uci` and
  `opening-4-moves.uci`: fisher-esh.3 restaged them with `sessions.py` and
  fixes by hand (`../past-the-horizon/README.md`, "Restaged sessions"), and
  fisher-esh.5 moved them in. Compared with history instead: what `draws.py
  sessions` writes equals the versions it last committed, at 15eb6bd8.
- The other 15 sessions of `../uci/syzygy/options/`, which test option
  parsing and were written by hand.
- The outputs that need the shakmaty probe (`options.py positions`,
  `search.py ranks` and `won`, `draws.py insufficient`), whose scores do
  not come from a reference, and `draws-root-scores.tsv`, whose two openings
  need the Rust script.

**Rust.** Both shakmaty replays of a principal variation gain the switch
`EVALUATE_BY_TABLES`, false today:

- `crates/search/src/tests/support/principal_variation.rs`, which declares
  `support/piece_square_tables.rs` so that the tests of `search` and the
  `search` integration test both have it;
- `crates/fisher/tests/support/principal_variation.rs`, with a copy of the
  same evaluation in a module of its own, as the two copies of the
  second-occurrence rule are kept (D161).

Each reads `pesto.tsv` with `include_str!`, when its tests are built, and
holds none of its numbers. D5's fourth check now reads "the evaluation at
its end equals the reported score" (D166) in both replays; with the switch
off, the evaluation is the material count, and the failure message still
says "material".

With the switch on, the replays reject today's search, which evaluates by
material: 62 tests of `search`'s library and 111 of fisher's transcripts
fail, for example `k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1: principal
variation ends with evaluation 167, not the score -200`.

`plain_minimax` in the tests of `search` calls fisher's own evaluation (D35)
and is unchanged.

## The checks

In the tests of `search`, `tests::evaluation`:

| Check | Runs | What it compares |
|---|---|---|
| `every_position_nobody_picked_and_every_counted_example_is_staged` | now | 300 + 2,000 + 9 values are read |
| `the_replay_s_evaluation_meets_every_staged_value` | now | the replay's shakmaty evaluation against all 2,309 values |
| `a_black_piece_on_the_square_turned_half_round_fails_the_staged_values` and three more | now | each broken copy misses staged values, among them the named counted examples |
| `fisher_s_evaluation_meets_every_staged_value` | ignored until fisher-b2e.4 | fisher's evaluation against all 2,309 values |

In fisher's transcript tests,
`principal_variation::piece_square_tables::the_replay_s_evaluation_meets_every_staged_value`
holds the fisher replay's copy to the same 2,309 values.

`stage.py check` holds `pesto.tsv` to `pesto.c`, `evaluations.tsv` to
`pesto.py`, and `pesto.py` to every hand count.

Together they show that the Python evaluation and both shakmaty replays
agree on every staged position.

## Seen failing

The broken copies of the acceptance criteria, and one more:

| Broken copy | `stage.py broken` (Python) | Tests of `search` | fisher's replay copy, broken by hand |
|---|---|---|---|
| A Black piece reads the board turned half round (a1 reads h8), not mirrored | 2306 of 2309 wrong; every counted example | fails (`BLACK_ROTATED`) | 2306 missed |
| A Black piece reads its own square, as White does (not flipped at all) | 2309 of 2309 wrong | — | — |
| The game phase not capped | 1 of 2309: `phase-above-maximum` | fails (`PHASE_UNCAPPED`) | 1 missed |
| Flooring instead of truncation | 65 of 2309; `mirrored-black`, `mirrored-colors-white`, `negative-mix` | fails (`FLOORED`) | 65 missed |
| The endgame table ignored (the evaluation is the opening score) | 159 of 2309; every counted example but `start` and `phase-above-maximum` | fails (`ENDGAME_IGNORED`) | 159 missed |

The tests of `search` assert that each broken copy misses at least one
staged value, and the counted examples it names; they pass because the
copies fail. The fisher column was run on 2026-12-05 by editing the copy
each way, running the test, and restoring it. Only the counted example
`phase-above-maximum` catches the missing cap: no position nobody picked has
more than the pieces of the starting position.

`fisher_s_evaluation_meets_every_staged_value`, run today with `--ignored`,
fails as it must: fisher's material count misses 2291 of the 2309 values.

## Activation

fisher-b2e.4, in the same change that makes the search evaluate by the
tables:

1. points `fisher_evaluation` in `crates/search/src/tests/evaluation.rs` at
   the new evaluation and removes the `#[ignore]` of
   `fisher_s_evaluation_meets_every_staged_value`;
2. sets `EVALUATE_BY_TABLES` to true in both replays.

The values here are not edited. The literal scores of the sessions are
restaged first, by fisher-b2e.3, with `--evaluation=tables`.

## Open questions

- **The licence and fisher's own code.** CC BY-SA 3.0 covers `pesto.c` and
  `pesto.tsv` here. Whether numbers fisher-b2e.4 builds into fisher's
  evaluation make fisher an adaptation under the same licence is for the
  owner (the repository states no licence of its own). The tests read the
  file and copy nothing.
- The wiki is a read-only recovery with no revision numbers. If it comes
  back with a history, the revision of 2026-12-05 can be recorded in the
  header of `pesto.c`.

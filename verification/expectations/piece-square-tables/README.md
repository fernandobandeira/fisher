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
| [`evaluations.tsv`](evaluations.tsv) | The evaluation of the 300 positions of `strength/records/ordering-sample.tsv` and the 2,000 of `strength/positions/series-openings.epd` | `pesto.py` | `python3 -I stage.py evaluations` |
| [`counted.tsv`](counted.tsv) | Nine positions chosen and counted by hand | [Counted by hand](#counted-by-hand) | By hand; `stage.py check` confirms them |
| [`stage.py`](stage.py) | Writes `pesto.tsv` and `evaluations.tsv`, checks all three files, runs the broken copies | — | Written for this ticket |
| [`restage.py`](restage.py) | Restages the literal searched values of a session under the tables, or refuses it | [Restaging sessions](#restaging-sessions-fisher-b2e3) | Written by fisher-b2e.3 |
| [`uci/`](uci/README.md) | The successors of the sessions of `../uci/sessions/` that the tables change | [`uci/README.md`](uci/README.md) | `restage.py --evaluation=tables --write`, or the script the session names |
| [`plan-successors.tsv`](plan-successors.tsv) | Rows for a staged successor's own lines where they differ from its namesake's (the hand-written block of `uci/go-nodes.uci`) | Read from the successor by hand | Written by fisher-b2e.3 |
| `syzygy/`, `draws/`, `past-the-horizon/` | The successors of the root-score tables of `../syzygy/`, `../draws/` and `../past-the-horizon/`, with their `reference.txt` | [`uci/README.md`](uci/README.md), "The root-score tables" | The script that wrote each, with `--evaluation=tables` |
| [`fortress.py`](fortress.py) | Every root move's score and variation lengths at the chosen roots of a kings-only fortress, and the errors of each broken draw rule | `../searchmoves/reference.py` with `../past-the-horizon/second-occurrence.py`'s D121 | Written by fisher-b2e.3 |
| [`plan.tsv`](plan.tsv) | For each search of a session `restage.py` refuses, its lines, position, MultiPV and bestmove depths, and why | Read from each session by hand | Written by fisher-b2e.3 |
| [`test-restage.py`](test-restage.py) | The six requirements on restaging, as cases, and a broken copy of `restage.py` for each | — | Written by fisher-b2e.3 |
| [`draws-in-the-corpus.tsv`](draws-in-the-corpus.tsv) | The roots and depths of the comparison corpus where the draws by rule change a score under the tables | `draws-in-the-corpus.py` | `python3 -I draws-in-the-corpus.py --evaluation=tables > draws-in-the-corpus.tsv` |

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
  and says it is under CC BY-SA 3.0. See [Licence](#licence) for D169.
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
`strength/records/ordering-sample.tsv` (300 positions drawn from games by the seed in
its header, at every stage of a game) and every line of
`strength/positions/series-openings.epd` (2,000 openings, three moves for each side,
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

**Drivers.** Every script under `verification/expectations/` that imports one of those
references and writes or prints scores passes the switch on to it, at every
command, before its own arguments are read. Run through the driver itself,
each shows a material/tables difference:

| Driver | Run | Material | Tables |
|---|---|---|---|
| `../draws/draws.py sessions` | in a copy of the tree | `reference.txt`, `root-scores.tsv` as committed | both differ, and all 4 sessions it writes |
| `../syzygy/search/search.py sessions [--past-the-horizon] verification/fixtures/syzygy` | in a copy | outputs as committed | stops at its own D137 check: `c6c5 scores cp 65, not cp 100; nothing written` (below) |
| `../syzygy/options/options.py sessions [--past-the-horizon]` | in a copy | outputs as committed | stops before writing, in both forms (below); with that stop bypassed in a scratch copy, see below |
| `../pondering/second-moves.py '8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1' 1` | prints | `best cp 800` | `best cp 871` |
| `../past-the-horizon/root-scores.py ../searchmoves` | prints | `root-scores.tsv` as committed | 33 of its lines differ |
| `../past-the-horizon/second-occurrence.py` | asserts the fixture | passes | `fortress: ply 1: expected 0, got -206` |
| `../past-the-horizon/sessions.py ../searchmoves mate-in-one.uci` | prints | as before | refuses before reading any session (below) |
| `startpos.py`, `startpos5.py` in `../go-mate/reference.txt` | first lines | depth 1 `cp 0`; g1h3 `0` | depth 1 `cp 36`; g1h3 `9` |
| `derive.py` in `../fen-pilot/README.md`, from `../fen-pilot/sessions/` | prints 27 lines | the 27 lines HEAD's script prints | 25 of 27 differ; `7k/8/5K1Q/8/8/8/8/8 b` scores `cp -1022` (the root move h8g8 leaves White a position `pesto.py` gives 1022) |

**Since fisher-b2e.3 (2026-12-05).** `search.py`'s D137 check expects
c6c5 at the value of the evaluation in use (cp 100 by material, cp 65
under the tables). `options.py` no longer refuses the tables: its defaults
sessions copy the search successors staged in `uci/syzygy/search/` where
one exists, and a run past the horizon checks that the ordinary run used the
same evaluation. Both are run that way to write the successors in `uci/` and
the tables beside it. `draws-root-scores.py` scores its two openings with
`restage.py` under the tables. See `uci/README.md`, "The Syzygy sessions"
and "The root-score tables". The paragraphs below describe the state
fisher-b2e.2 left.

`options.py sessions` refused `--evaluation=tables` in both horizon forms
before writing anything. Its defaults sessions copy the committed search
transcripts of `../syzygy/sessions/search/`, which are scored by material; and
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

`draws-root-scores.py` asks the Rust reference in the tests of `search` for
its roots of more than eight pieces. That reference shares fisher's own
evaluation (D35), the material count until fisher-b2e.4, so with
`--evaluation=tables` it stops with a message instead of mixing the two
evaluations. `sessions.py`, whose `--rust` asks the same reference, refuses
the tables altogether (below).

Two material values inside the scripts stop a tables run, and fisher-b2e.3
restages them rather than this ticket: the `cp 100` of `search.py`'s D137
check (now marked in its comment), and the scores of
`verification/fixtures/second-occurrence-fortress.tsv` that `second-occurrence.py`
asserts. Sessions written by hand also carry literal scores no driver
regenerates, such as `cp 0` and `cp -900` in
`../syzygy/sessions/options/accepted-values.uci` and `during-search.uci`.

No other Python file under `verification/expectations/` scores a position: `syzygy.py`,
`self-play.py`, `tactical-puzzles.py` and the go-mate `interrupt.py` and
`find.py` count nothing, and `board_material` in `search.py` names a set of
pieces.

**The sweep for scores that bypass the switch** (2026-12-05, after two
review rounds each found one). Every Python file under `verification/expectations/` was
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
- `../past-the-horizon/sessions.py` refuses `--evaluation=tables` outright,
  wherever the switch stands, with or without `--write`. So is any argument
  that starts with `--evaluation` and is not exactly `--evaluation=material`:
  a bare `--evaluation` with its value apart, or another spelling. It refuses
  before it imports python-chess or reads any session, and keeps its material
  behaviour unchanged.
  - **Test.** `../past-the-horizon/test-sessions.py`, which `scripts/check`
    runs, holds the refusal with the switch after the sessions, between them,
    before them and before the reference's directory. It covers the bare and
    misspelt forms, and a session already in the output directory that must
    keep its bytes. Each case checks that nothing is written.
  - **The other drivers** accept exactly `--evaluation=material` or
    `--evaluation=tables` and stop on any other argument that starts with
    `--evaluation`. `root-scores.py`, `draws-root-scores.py` and the go-mate
    `startpos.py` and `startpos5.py` check that before taking their directory
    and script from the remaining arguments. Reviews of #271 found values it cannot
  establish under the tables:
  - records with `tbhits` that its parser skips and copies through;
  - a `position` the engine rejected while searching, which it adopts;
  - a `go` or `stop` behind unknown words, which it misses;
  - a rejected `position startpos Moves e2e4`, which it plays;
  - node counts that depend on the order of cutoffs;
  - a literal bestmove checked at the wrong depth;
  - literal moves in record shapes its parser does not read.

  Restaging sessions with the tables is fisher-b2e.3's work, and that
  ticket records these findings as requirements on whatever it uses.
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
| `../draws/sessions/fifty-moves.uci` | `draws.py sessions` | the same |
| `../syzygy/search/reference.txt`, `root-scores.tsv` | `search.py sessions verification/fixtures/syzygy` | the same |
| `../past-the-horizon/syzygy/reference.txt`, `root-scores.tsv` | `search.py sessions --past-the-horizon verification/fixtures/syzygy` | the same |
| `../syzygy/sessions/search/` (12 sessions) | `search.py sessions`, one form or the other | 12 of 12 byte for byte |
| `../syzygy/options/reference.txt`, `root-scores.tsv`, and `past-the-horizon/` | `options.py sessions [--past-the-horizon]` | the same |
| `../syzygy/sessions/options/` (31 of its 46 sessions) | `options.py sessions`, one form or the other | 31 of 31 the same records; the header comments differ, since their relative links were rewritten when the sessions moved into `../uci/sessions/` |
| `../past-the-horizon/root-scores.tsv` | `root-scores.py ../searchmoves` | the same |
| The derivation of `../fen-pilot/README.md` | `derive.py` | its 27 lines the same as HEAD's `derive.py` prints |

Not regenerated by any command, so not compared at HEAD:

- `../draws/sessions/insufficient-material.uci`, `opening-4-fen.uci` and
  `opening-4-moves.uci`: fisher-esh.3 restaged them with `sessions.py` and
  fixes by hand (`../past-the-horizon/README.md`, "Restaged sessions"), and
  fisher-esh.5 moved them in. Compared with history instead: what `draws.py
  sessions` writes equals the versions it last committed, at 15eb6bd8.
- The other 15 sessions of `../syzygy/sessions/options/`, which test option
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

## Successors in the tests of `search` and `deepening` (fisher-b2e.3)

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4. These are the tests of `search` and `deepening` outside the
sessions and root-score tables whose literal scores, node totals, best moves
or principal variations hold under the material count and not under the
tables. Each new value came from `../searchmoves/reference.py
--past-the-horizon --evaluation=tables` (python-chess 1.11.2, Python 3.9.6),
from a count that holds under either evaluation, or from the rules crate;
none came from fisher's search.

**The form.** A check whose values depend on the evaluation takes an
`Evaluation`: `MaterialCount` or `PieceSquareTables`. The check keeps its
name and runs with `MaterialCount`; its successor, named `<check>_under_the_tables`
and ignored until fisher-b2e.4 (`#[ignore = "fisher-b2e.4 activates it:
..."]`, as `tests/evaluation.rs` does), runs the same body with
`PieceSquareTables`. Only the values differ. Where a position's counts hold
under either evaluation, today's check moved to it now, so the successor
differs from it in its scores alone.

**How it was checked.** Run with `--ignored`, every successor fails on
today's search. On a scratch tree whose search evaluates by the tables
(`material()` in `crates/search/src/lib.rs` replaced by `PeSTO`'s evaluation
read from `pesto.tsv`, and `EVALUATE_BY_TABLES` on in both replays; it
meets all 2,309 values of `tests::evaluation`; not committed), every
successor passes and every check it replaces fails.

### `deepening`

**The root with one legal move**, `7k/5K2/8/8/8/3R2P1/8/8 b` and, with the
board mirrored and the colors swapped, `8/8/3r2p1/8/8/8/5k2/7K w`, replaces
the blocked pawns `4k3/8/8/p7/P7/8/8/4K3` wherever a check needs the total
of depth 2, in today's checks too. The blocked pawns' depth 2 of 14 moves
holds by the material count alone: every reply scores 0, so the first one
cuts off. Under the tables the replies score apart, and the total depends on
the order of moves (19 or 23 since the `go`). At the new root the king's one
move h8h7 is followed by White's 18 moves, none a capture, a promotion or a
check, so depths 1 and 2 play every move and nothing past the horizon
whatever the evaluation and the order: 1 and 20 since the `go`. reference.py
plays 1, 19, 64 and 1027 moves at depths 1 to 4 under both evaluations. Its
scores at depths 1 to 4 are cp -600, -600, -600 and mate -2 by the material
count, and cp -651, -671, -684 and mate -2 under the tables (h8h7 d3d6 h7h8
d6h6 both ways). The blocked pawns' nodes 5, 19, 20 and 21 of the schedules
are its 1, 20, 21 and 22.

| Check (successor: `_under_the_tables` added, unless named) | Before | Today | Successor under the tables |
|---|---|---|---|
| `reports_totals_from_the_start_of_go` | blocked pawns: 5 and 19, cp 0 | one reply: 1 and 20, cp -600 | cp -651 and -671 |
| `node_limit_counts_entries_even_when_a_depth_is_interrupted` (successor `node_limit_counts_entries_under_the_tables`) | limits 0, 4, 5, 6, 18, 19 | 0, 1, 2, 19, 20; no limit falls inside a depth 1 of one node (the puzzle's limit of 14 does) | the scores |
| `depth_is_clamped_before_narrowing` (successor `depth_is_clamped_under_the_tables`) | 19; [5, 19] | 20; [1, 20] | the scores |
| `the_first_limit_reached_ends_search` | (1, 19), (2, 5): 5 | (1, 20), (2, 1): 1 | the scores |
| clocks: `missing_clock_keeps_the_default_or_explicit_depth`, `the_other_colors_clock_does_not_limit_white`, `the_other_colors_clock_does_not_limit_black`, `a_request_without_any_limits_finishes_the_default_depth` | 5, 19, then up to 200 and 1356 more; cp 0 | 1, 20, then up to 64 and 1027 more; cp -600 to depth 3, mate -2 at 4 | cp -651, -671, -684, mate -2 |
| clocks: `forecasts_with_the_duration_of_the_last_depth`, `longer_second_depth_refuses_depth_three`, `shorter_second_depth_admits_depth_three` | readings at 5, 19, 21; 20, 19, 20 entered | at 1, 20, 22; 21, 20, 21 entered | the scores |
| clocks at the starting position: `starts_next_depth_at_equality_but_stops_one_microsecond_later`, `clock_forecast_applies_beside_each_finite_limit`, `clock_and_depth_can_each_end_the_search`, `clock_and_movetime_can_each_end_the_search`, `movetime_alone_does_not_forecast_the_next_depth` | depth 1 at cp 0 | unchanged | cp 36 (g1f3 alone; 20 nodes under both) |
| movetime at the starting position: `expiry_after_a_root_move_does_not_report_an_unfinished_depth`, `largest_movetime_survives_thirty_nine_milliseconds`, `explicit_depth_ends_search_before_movetime` | depth 1 at cp 0 | unchanged | cp 36 |
| `expiry_inside_depth_three_keeps_the_second_variation` | blocked pawns, read every 21 nodes, expiry at node 21: 20 entered; 5 and 19 | one reply, every 22, at node 22: 21 entered; 1 and 20 | the scores |
| `counts_entries_until_nodes_or_movetime_refuses_entry` | read every 21 nodes; blocked pawns, expiry at 21: 20 | every 22; one reply, at 22: 21 | cp 36 and the scores |
| the fork: `the_fork_keeps_the_last_finished_depth_past_the_horizon` (successor `the_fork_keeps_the_last_finished_depth_under_the_tables`), `running_out_of_search_time_inside_depth_two_keeps_the_puzzle_move`, `expiry_or_interrupt_inside_depth_two_keeps_the_puzzle_move` | b5a4 cp 300 to depth 1; d8d3 cp 100 to depth 2, reply a4b2, a4b6, a4c5 or g5f7 | unchanged | b5a4 cp 337; d8d3 cp 103, reply a4c5 alone (the one variation reaching cp -103 for White); same counts |
| `deepening/tests/game.rs` `the_variation_of_an_earlier_go_does_not_break_ties` | `8/8/8/3K4/4N3/k3p3/6B1/8 b`: a3b2 at cp -500 | unchanged | `8/8/4p3/8/8/3B4/5K2/2k5 b`: c1b2, the first legal move, at cp -203 |
| pondering: `ponderhit_keeps_the_clock_from_go_after_expiry`, `depth_limit_ends_the_work_while_pondering`, `ponderhit_keeps_movetime_from_go_after_expiry` | blocked pawns at 5, 19, 20, 21 | one reply at 1, 20, 21, 22 | none: no score is checked |
| `reads_elapsed_time_at_depth_boundaries_and_every_1024_nodes` | starts with 5, 19 | starts with 1, 20 | none: no score is checked |

The tie at `PROMOTION` goes under the tables: e3e2 alone is best at depth 1.
`8/8/4p3/8/8/3B4/5K2/2k5 b` was found by a seeded search over kings, pawns
and one minor piece, Black to move, with reference.py under the tables: to
depth 1 c1b2 and c1d2 tie at cp -203 (c1d1 -237, e6e5 -242), and to depth 3
c1d2 alone is best at cp -200. So `go depth 3` sends c1d2, and a later `go
depth 1` must send c1b2, the first legal move; a copy that keeps the move
order memory for the game sends c1d2. The check names the earlier `go`'s
move exactly, e3e2 at `PROMOTION` and c1d2 here: only a move that ties the
first legal move to depth 1 can carry the tie into the next `go` (c1d1 and
e6e5 score -237 and -242). By the material count every move ties
to depth 3, so the successor fails on today's search at its first check
that the earlier `go` sends another move. Only the check it replaces reads
the constant `PROMOTION`, so [step 10](#activation) deletes it.

### `search`: the integration tests and the checks of several variations

Two positions hold their values under any evaluation, by D119's draw at a
halfmove clock of 100 (every position but the root, unless checkmate), so
today's checks moved to them:

- **The blocked pawns at a halfmove clock of 98**, `4k3/8/8/p7/P7/8/8/4K3 w
  - - 98 50`. Every move is a king move, so every reply at ply 2 is a draw
  by rule, cp 0. Depth 2 then plays 14 moves whatever the evaluation and the
  order: the first root move and its 5 replies, and each other root move
  with one reply, which cuts off. With the clock at 0, the replies scored 0
  by the material count alone.
- **The blocked pawns at a halfmove clock of 99**: every root move is a
  draw by rule, so all five tie at cp 0 (reference.py `--past-the-horizon`,
  both evaluations). Used at depth 1 only: at depth 2 every line would end
  at ply 1, so the check uses the clock of 98 there, where all five root
  moves still score 0 after their replies are searched (30 moves).

| Check (successor: `_under_the_tables` added, unless named) | Before | Today | Successor under the tables |
|---|---|---|---|
| `search.rs` `depth_two_counts_only_moves_played`, `checks_for_an_interrupt_before_each_node` | blocked pawns, clock 0: 14 | clock 98: 14, the same interrupts | none: holds either way |
| `search.rs` `several_variations_keep_legal_move_order_on_ties` | starting position, depths 1 and 2 | the five moves in legal order: blocked pawns at clock 99 to depth 1, at clock 98 to depth 2 | none |
| `search.rs` `tied_root_moves_keep_legal_order_across_the_last_requested_place` | `7k/n7/8/8/8/8/8/R6K w`: a1a7 cp 500, then two at cp 200 | `k7/8/1QK5/8/8/8/8/8 w - - 99 50`: b6b7 mate 1, then the first two others in legal order at cp 0 (draws by rule; 23 nodes) | none |
| `search.rs` `stalemate_on_the_horizon_scores_0_past_it` | b5a6 cp 900 at depths 1 and 2 | unchanged | b5a6 alone, cp 935 at both |
| `search.rs` `free_capture_scores_the_material_left` | cp 500 | unchanged | cp 521 |
| `search.rs` `free_knight_capture_keeps_the_remaining_material_past_the_horizon` (successor `free_knight_capture_keeps_the_remaining_material_under_the_tables`) | cp 1500 at depth 2 | unchanged | cp 1577 |
| `search.rs` `quiet_move_beats_a_capture_taken_back_past_the_horizon` (successor `quiet_move_beats_a_capture_taken_back_under_the_tables`) | cp 700, not d1d5; cp 800 by d1c2 or d1c1 | unchanged | d1g4 cp 809; cp 840 by d1c2 or d1c1 |
| `search.rs` `equal_scores_keep_the_first_legal_move` | starting position: first legal move, cp 0, 20 nodes | unchanged | the starting position: g1f3 alone, cp 36, 20 nodes; the tie of `deepening`'s `game.rs` witness: c1b2 at cp -203, 4 nodes |
| `search.rs` `replay_rejects_a_variation_that_does_not_support_the_score` | a1a7 at cp 500 | unchanged | cp 521 (pesto.py: -521 for Black after Rxa7) |
| `search.rs` `the_replay_past_the_horizon_accepts_a_capture_taken_back` | d1d5 c6d5 at cp -100 | unchanged | cp -87 (pesto.py) |

The checks of several variations judge hand-written variations by
`plain_minimax`, which stops at the horizon, so their values come from
reference.py `--evaluation=tables` without `--past-the-horizon`. A
variation must hold its rank before the check reaches what it tests, and
the starting position's moves no longer tie, so most successors take the
best moves there: g1f3 alone at cp 36 to depth 1 and cp 0 to depth 2 (by
g1f3 g8f6), d2d4 second at cp 35 and cp -1; e2e4 scores cp 32 to depth 1.

| Check in `several_variations.rs` | Before | Successor under the tables |
|---|---|---|
| `accepts_three_tied_root_moves_in_either_order` | starting position: e4, d4, c4 at cp 0 | today and after: `6k1/5ppp/8/8/8/8/8/QR1R2K1 w` at depth 2, Qa8, Rb8 and Rd8 each mate 1, under either evaluation; no successor |
| `accepts_mate_before_centipawns_and_rejects_the_reversed_order` | g6h5 h8g8 at cp 900 | g6h5's place is g6g5's: g6g5 h8h7 at cp 1049 |
| `rejects_the_wrong_count_for_the_setting_or_root` | h8g8 cp -900 | cp -1022 |
| `rejects_a_repeated_missing_or_illegal_root_move` | e2e4 at cp 0 | g1f3 at cp 36, and g8f6 is not a root move |
| `rejects_wrong_centipawns_mate_distance_and_mate_winner` | "plain minimax scores e2e4 as Centipawns(0)" | as Centipawns(32) |
| `rejects_illegal_and_wrong_length_variations` | e2e4 at cp 0 | g1f3 at cp 0 (depth 2) and cp 36 (depth 1) |
| `rejects_an_exact_root_score_that_the_moves_do_not_support` | a1a7 b5a7 at cp -200; "ends with material 300" | cp -156; "ends with evaluation 303" (pesto.py after a1a7 h8g8) |
| `rejects_a_reply_copied_from_a_different_variation` | d2d4 e7e5, then e2e4 with that e7e5, at cp 0 | g1f3 g8f6 at cp 0, then d2d4 at cp -1 with that g8f6 |
| `rejects_a_later_variation_with_a_worse_reply` | perft position 2: d5d6 h3g2 e2a6 at cp 200; 800 after h3g2 | a new root, below |
| `corpus_rejects_a_different_first_variation_at_setting_255` | the starting position: "first variation differs from the result at setting 1" | today and after: the runner visits `8/8/4p3/8/8/3B4/5K2/2k5 b` first, below; no successor |

- **A later variation with a worse reply.** At perft position 2, d5d6 is
  still second to depth 3 under the tables (cp 343; e2a6 first at cp 415),
  but none of its three-ply variations through a reply that is not best
  ends at cp 343 (searched with pesto.py), so the replay rejects it before
  the prefixes are reached. `8/5n2/8/5K2/8/7r/4B3/2k5 w` was found by a
  seeded search with reference.py `--evaluation=tables` at the horizon:
  e2c4 alone best at cp -436, f5f6 alone second at cp -438 to depth 3. f5f6
  f7g5 f6g6 ends at -438 for White, but after f7g5 White takes the knight,
  f6g5, cp -162 to depth 1. The successor expects "after f7g5, 2 plies into
  the principal variation, plain minimax scores Centipawns(-162), not
  Centipawns(-438)".
- **A different first variation at setting 255.** The broken copy swaps the
  first two variations at setting 255. By the material count the starting
  position, which the corpus visits first, tied its best two moves, so the
  swapped variations kept their ranks and only the comparison with setting 1
  caught them. Under the tables g1f3 (cp 36) and d2d4 (cp 35) do not tie,
  and the rank would catch the swap first. So the runner now visits
  `8/8/4p3/8/8/3B4/5K2/2k5 b` at depth 1 before the corpus. There c1b2, the
  first legal move, and c1d2 tie under either evaluation (cp -200 with every
  move by the material count, cp -203 alone under the tables; reference.py
  at the horizon), and the check expects the comparison with setting 1 to
  catch the swap there. A copy of the runner that no longer makes that
  comparison fails it on today's search and on the scratch tables tree (from
  GPT-6.2 Astra's review of #281).

### `search`: past the horizon, quiescence and killer moves

| Check (successor: `_under_the_tables` added, unless named) | Before | Successor under the tables | From |
|---|---|---|---|
| `past_the_horizon::replay::a_capture_taken_back_past_the_depth_ends_where_the_material_is_the_score` (successor `…_ends_where_the_evaluation_is_the_score`) | d1d5 c6d5 ends at -100 ("material") | -87 ("evaluation") | pesto.py, `7k/8/8/3p4/8/8/8/7K w` |
| `past_the_horizon::replay::past_the_depth_a_side_in_check_plays_any_move_and_may_not_stand_pat` | h1d5 g8h7 d5a8 at 500 | 555 | pesto.py, -555 for Black |
| `past_the_horizon::replay::past_the_depth_a_stalemate_scores_0` | the stalemate at the horizon, 900 | 966 | pesto.py, -966 for Black |
| `quiescence::quiescence_scores_check_as_a_draw_and_otherwise_uses_material_at_the_maximum_ply` (successor `…_uses_the_evaluation_at_the_maximum_ply`) | 800 and -900 | 921 and -1055; the two in check stay 0 | pesto.py |
| `killer_moves::a_quiet_cutoff_fills_only_the_killer_slot_at_its_ply` | window (-501, -500), -500 | window (-581, -580), -580 | pesto.py: 580 for White after Kh7 |
| `past_the_horizon::staged::a_wrong_score_for_an_unchosen_root_move_fails` | the reference scores d1d5 cp -100 | cp -87 | reference.py `--past-the-horizon --evaluation=tables` |
| `past_the_horizon::mates::stopping_at_the_horizon_misses_the_rook_mate_at_depth_three` | d3c2 cp 500 (twenty moves tied) | d3c4 cp 546, alone | reference.py `--evaluation=tables`, at the horizon |
| `past_the_horizon::mates::every_broken_reference_is_seen_by_the_rook_mate` | the mate scored as material: d3c2 cp 500 | d3c4 cp 546; the other three still find the mate | the copy of reference.py below |
| `past_the_horizon::exchanges::the_reference_meets_every_exchange`, `the_search_meets_every_exchange` | `../past-the-horizon/exchanges.tsv` | [`past-the-horizon/exchanges.tsv`](../past-the-horizon/exchanges.tsv) | below |

**The exchanges.** [`past-the-horizon/exchanges.tsv`](../past-the-horizon/exchanges.tsv)
is the successor of `../past-the-horizon/exchanges.tsv`, in its fields.
Under the tables reference.py at the horizon still chooses each move of
today alone, and past the horizon one root move reaches the best score in
each position: d1g4 cp 809, e2d4 cp -83, e4c5 cp 36, h1d5 cp 541, d3c5
cp 153, d4d5 cp 718 (depth 2), b5a6 cp 935. The check
`the_staged_exchanges_under_the_tables_keep_the_moves_of_today` runs now:
the names, positions, depths and moves of today are those of the file it
replaces, and no listed best move is the move of today.

**The rook mate scored as material.** The broken reference `MateAsMaterial`
scores a checkmate at the horizon or past it by the evaluation. The value
came from this copy of reference.py's search, run from
`../searchmoves/`:

```python
import chess, reference as R
R.PAST_THE_HORIZON, R.EVALUATION = True, "tables"
searched = R.past_the_horizon
def mate_as_evaluation(board, ply):
    if board.is_check() and not any(board.legal_moves):
        return R.evaluation(board), [[]], 0
    return searched(board, ply)
R.past_the_horizon = mate_as_evaluation
results, _ = R.root(chess.Board("8/8/5R2/k7/8/3K4/8/8 w - - 0 1"), 3, set())
# best cp 546, by d3c4 alone; by the material count twenty moves tie at cp 500
```

Only `every_broken_reference_is_seen_by_the_rook_mate` reads the constant
`BROKEN` of `past_the_horizon/mates.rs`, so [step 10](#activation) deletes it
once that check is replaced. The `BROKEN` of `past_the_horizon/exchanges.rs`
is another constant, which takes the value of `BROKEN_UNDER_THE_TABLES` in
step 7.

**The broken references at the exchanges.** `past_the_horizon::exchanges::every_broken_reference_fails_an_exchange`
pins the first error of each broken reference at each exchange, 28
messages formed by `check_exchange` and the comparison of
`past_the_horizon.rs`. Its successor,
`every_broken_reference_fails_an_exchange_under_the_tables`, reads the
staged exchanges and `BROKEN_UNDER_THE_TABLES`. The messages come from
[`broken-exchanges.py`](broken-exchanges.py), which builds the reference
past the horizon, its four broken copies and the checks of `errors` in
Python, in the order the test runs them, from python-chess and `pesto.py`
alone:

```sh
venv/bin/python -I broken-exchanges.py --evaluation=material ../past-the-horizon/exchanges.tsv  # BROKEN as committed
venv/bin/python -I broken-exchanges.py --evaluation=tables past-the-horizon/exchanges.tsv       # BROKEN_UNDER_THE_TABLES
```

By the material count with the committed exchanges it prints `BROKEN`
exactly, all 28 messages: that is the confidence check. Under the tables,
standing pat in check no longer changes the first exchange (its best move,
d1g4, gives no check), the other 27 cells keep their pass or fail outcome
(the kind of error may change: standing pat in check at the sixth exchange
now gives a score mismatch, d3c3 cp 389 against cp 29, where a variation
ended in check before), and each of the first three breakages still fails at
least one exchange. On the scratch tree that evaluates by the tables, the
tests' own broken references give the same 28 messages, and the check it
replaces fails. At activation the staged file and `BROKEN_UNDER_THE_TABLES`
replace the exchanges and `BROKEN`, and the successor goes with the other
readers of the staged file ([steps 3 and 7](#activation)).

### The broken references and cutoffs on the small corpus

Three checks of `past_the_horizon/` pin the first error a broken form gives
on the small corpus of `staged.rs` (and, for the cutoffs, on the comparison
corpus):

- `staged::stopping_at_the_horizon_fails_the_comparison_on_the_small_corpus`
  (`STOPPING`), which runs in debug with the other tests;
- `staged::every_broken_reference_fails_the_comparison_on_the_small_corpus`
  (`BROKEN`, four broken references), a release check of `scripts/check`;
- `cutoffs_inside::every_broken_cutoff_fails_against_each_slower_form`
  (`BROKEN`, two broken copies of the form with cutoffs inside the depth,
  against each slower form), a release check of `scripts/check`.
 The small corpus is written inline in `staged.rs`
and reads nothing the session stack restages. Each first error comes before
its cases with earlier positions.

The new messages come from [`broken-small-corpus.py`](broken-small-corpus.py),
which imports [`broken-exchanges.py`](broken-exchanges.py) and adds the
reference that stops at the horizon, the form with cutoffs inside the depth
(its move order, its quiet moves that caused a cutoff, and its two
breakages) and `pin`, from python-chess and `pesto.py` alone:

```sh
venv/bin/python -I broken-small-corpus.py --evaluation=material  # STOPPING and both BROKEN as committed
venv/bin/python -I broken-small-corpus.py --evaluation=tables    # the successors' values
```

By the material count it prints the three committed values exactly; that
is the confidence check. Under the tables:

- the reference that stops at the horizon first fails at perft position 3
  at depth 1, on its score (cp 128 against cp 85), where its variation ended
  in check before;
- of the broken references, standing pat in check first fails at the free
  queen at depth 2, and scoring a checkmate by the evaluation fails at the
  free knight's root on a root move's score, where a prefix caught it before;
- both broken cutoff forms first fail at the starting position at depth 2,
  against either slower form.

Each check gets a successor, `<check>_under_the_tables`, ignored until
fisher-b2e.4, that reads `STOPPING_UNDER_THE_TABLES` or
`BROKEN_UNDER_THE_TABLES`. Run with `--ignored` (the successors of the two
release checks in release), each fails on today's search. On the scratch tree that
evaluates by the tables, each passes, so the tests' own references and
broken forms give the same messages as the script, and each check it replaces
fails. Since `scripts/check` runs the two release checks by name, at
activation fisher-b2e.4 replaces `STOPPING` and the two `BROKEN` by their
`_UNDER_THE_TABLES` values and deletes the three successors ([step 7](#activation)).
The rule for a successor would instead delete the checks, and
`scripts/check` would then find 12 of its 14 release checks.

### `search`: the draws by rule in the comparison corpus

Two checks read the corpus of `visit_comparison_corpus` (fisher-4yn) with
the draws by rule of D119 on one side and not the other. Both held only
because a draw by rule scores 0 and so did the material count wherever the
corpus reaches one: king against king after b6a7 or b6b8 in
`k7/8/1QK5/8/8/8/8/8 w - - 0 1`, when the king takes the queen. PeSTO's
tables score that position by the kings' squares, so at depths 2 and 3 the
two sides part. The owner decided both on 2026-12-06.

| Check | Material count | Successor under the tables | From |
|---|---|---|---|
| `several_variations::plain_minimax_passes_the_comparison_corpus` (successor `…_under_the_tables`) | `plain_minimax` and `scored_variations`, which know no draw, against the D5 replay, which scores the draw 0 | `plain_minimax_after` and `scored_variations_after` with no earlier positions, and the prefix check of `draws::staged`, so the reference and the replay apply the same draws | — |
| `draws::the_draws_change_no_score_in_the_corpus` (successor `the_draws_change_the_staged_scores_under_the_tables`) | no root or depth where the draws change a score | exactly the roots and depths of [`draws-in-the-corpus.tsv`](draws-in-the-corpus.tsv): `k7/8/1QK5/8/8/8/8/8 w - - 0 1` at depths 2 and 3 | `draws-in-the-corpus.py` |

[`draws-in-the-corpus.py`](draws-in-the-corpus.py) rebuilds the corpus with
python-chess (the seeded walks by fisher's legal order) and runs plain
minimax at the horizon with and without the draws, at every root and depth,
from python-chess and `pesto.py` alone. By the material count it prints the
header and no root: that is the confidence check, and the reason the check
of today holds.

**The corpus check's successor passes today.** By the material count the
two plain minimaxes agree on the whole corpus, so the check with the draws
cannot fail today; its producer changes too. The check of today stays as it
was, because only it holds `scored_variations` to the corpus: with that
producer broken to drop its last variation (the queen root, depth 2,
setting 255) it fails with `expected 23 variations, got 22`; the successor
fails the same way with the same breakage in `scored_variations_after`. On
the scratch tree that evaluates by the tables the check of today fails:
`k7/8/1QK5/8/8/8/8/8 w - - 0 1 at depth 2, setting 255: variation 15: …
principal variation ends at a draw by rule after 2 plies, so the score is
0, not 57`. `scripts/check` runs the check of today by name, so at
activation fisher-b2e.4 moves the successor's body into it and deletes the
successor ([step 7](#activation)).

**The draws successor fails today**, with no root found against the two
staged. On the scratch tree it passes, and
`the_draws_change_no_score_in_the_corpus` fails at the same root (root
moves at depth 2).

## Activation

fisher-b2e.4 follows this list from top to bottom, in the change that makes
the search evaluate by PeSTO's tables. Paths are from the root of the
repository, and `PST/` stands for `verification/expectations/piece-square-tables/`. Where
a step names a page, the "Activation" section of that page is the whole
step. No staged value is edited.

**The rule for a successor.** A successor is a test marked
`#[ignore = "fisher-b2e.4 activates it: the search evaluates by PeSTO's tables"]`.
To activate it, remove that line, then delete the test it replaces, with the
doc comment and attributes above it. The successor keeps its name and its
body. The test it replaces is in the same file. Its name is the successor's
without `_under_the_tables`. If no test has that name, it is the
successor's with `_past_the_horizon` in place of `_under_the_tables`. These
successors name the test they replace differently:

| Successor | File | Replaces |
|---|---|---|
| `node_limit_counts_entries_under_the_tables` | `crates/deepening/src/tests.rs` | `node_limit_counts_entries_even_when_a_depth_is_interrupted` |
| `depth_is_clamped_under_the_tables` | `crates/deepening/src/tests.rs` | `depth_is_clamped_before_narrowing` |
| `a_probe_limit_change_discards_scores_under_the_tables` | `crates/deepening/src/tests/syzygy.rs` | `changing_the_probe_limit_discards_scores_from_the_previous_limit` |
| `a_capture_taken_back_past_the_depth_ends_where_the_evaluation_is_the_score` | `crates/search/src/tests/past_the_horizon/replay.rs`, and again in `crates/fisher/tests/transcripts.rs` | `a_capture_taken_back_past_the_depth_ends_where_the_material_is_the_score` in the same file |
| `quiescence_scores_check_as_a_draw_and_otherwise_uses_the_evaluation_at_the_maximum_ply` | `crates/search/src/tests/quiescence.rs` | `quiescence_scores_check_as_a_draw_and_otherwise_uses_material_at_the_maximum_ply` |
| `the_draws_change_the_staged_scores_under_the_tables` | `crates/search/src/tests/draws.rs` | `the_draws_change_no_score_in_the_corpus` |
| `the_search_gives_the_317_robust_scores_with_remembered_entries_past_the_horizon_under_the_tables` | `crates/search/src/tests/syzygy/past_the_horizon.rs` | `the_search_gives_the_318_robust_scores_with_remembered_entries_past_the_horizon` |

Two more successors replace no whole test. `fisher_s_evaluation_meets_every_staged_value`
replaces nothing (step 1), and `with_dtz_random_3_320_scores_c6c5_by_the_tables`
replaces one assertion (step 8).

1. **The evaluation.** In `crates/search/src/tests/evaluation.rs`, point
   `fisher_evaluation` at the search's new evaluation. Then remove the
   `#[ignore …]` line of `fisher_s_evaluation_meets_every_staged_value`.
2. **The replays.** Set `EVALUATE_BY_TABLES` to `true` in
   `crates/search/src/tests/support/principal_variation.rs` and in
   `crates/fisher/tests/support/principal_variation.rs`.
3. **The staged files.** Move each of these 107 files over its namesake
   (`git mv -f`):
   - every file under `PST/uci/` except `PST/uci/README.md`, to the same
     path under `verification/expectations/uci/sessions/` (91 sessions);
   - every file under `PST/syzygy/`, `PST/draws/` and `PST/past-the-horizon/`,
     to the same path under `verification/expectations/` (13 files, among them
     `past-the-horizon/exchanges.tsv`);
   - `PST/test-data/second-occurrence-fortress.tsv`, to
     `verification/fixtures/second-occurrence-fortress.tsv`;
   - `PST/uci-runner/ponder-move.json` and
     `PST/uci-runner/repeated-searched-info.json`, to `verification/expectations/uci-runner/`.

   `PST/uci/README.md` stays where it is. Every moved session names it by
   that path as the record of how it was restaged. No other file moves in a
   later step.
4. **The witnesses of the table checks:** [table-witnesses.md](table-witnesses.md#activation).
5. **The roots of the draws checks:** [inline-roots.md](inline-roots.md#activation).
6. **The scripted runner fixtures:** [runner-fixtures.md](runner-fixtures.md#activation).
7. **The checks of this README whose successor is deleted instead.** The
   checks below keep their names and take their successors' values:
   - **The exchanges** ([above](#search-past-the-horizon-quiescence-and-killer-moves)),
     in `crates/search/src/tests/past_the_horizon/exchanges.rs`:
     1. delete the successors `the_reference_meets_every_exchange_under_the_tables`,
        `the_search_meets_every_exchange_under_the_tables` and
        `every_broken_reference_fails_an_exchange_under_the_tables`;
     2. delete the test `the_staged_exchanges_under_the_tables_keep_the_moves_of_today`;
     3. give `BROKEN` the value of `BROKEN_UNDER_THE_TABLES`;
     4. delete the constants `BROKEN_UNDER_THE_TABLES` and `EXCHANGES_UNDER_THE_TABLES`.

     The three checks that read `EXCHANGES` stay, and read the file step 3
     moved.
   - **The small corpus** ([above](#the-broken-references-and-cutoffs-on-the-small-corpus)):
     1. in `crates/search/src/tests/past_the_horizon/staged.rs`, give
        `STOPPING` and `BROKEN` the values of `STOPPING_UNDER_THE_TABLES`
        and `BROKEN_UNDER_THE_TABLES`;
     2. in `crates/search/src/tests/past_the_horizon/cutoffs_inside.rs`,
        give `BROKEN` the value of `BROKEN_UNDER_THE_TABLES`;
     3. delete the three successors:
        - `stopping_at_the_horizon_fails_the_comparison_on_the_small_corpus_under_the_tables`;
        - `every_broken_reference_fails_the_comparison_on_the_small_corpus_under_the_tables`;
        - `every_broken_cutoff_fails_against_each_slower_form_under_the_tables`;
     4. delete the three `_UNDER_THE_TABLES` constants that steps 1 and 2 read.

     `scripts/check` runs two of the three checks by name in release.
   - **The corpus check** ([above](#search-the-draws-by-rule-in-the-comparison-corpus)),
     in `crates/search/src/tests/several_variations.rs`:
     1. give `plain_minimax_passes_the_comparison_corpus` the body of
        `plain_minimax_passes_the_comparison_corpus_under_the_tables`;
     2. delete that successor.

     `scripts/check` runs the check by name in release.
8. **The Syzygy and fortress successors:** [uci/README.md](uci/README.md#activation).
9. **Every successor still ignored** follows the rule above. After steps 1
   to 8 that is 106 successors in 25 files. Afterwards
   `grep -rF 'fisher-b2e.4 activates it' crates` finds nothing.
10. **What only the deleted tests read.** Delete each of these, or the test
    build fails under `deny(warnings)`:
    - the constant `PROMOTION` in `crates/deepening/tests/game.rs`;
    - the constant `BROKEN` in `crates/search/src/tests/past_the_horizon/mates.rs`.
      The `BROKEN` of `exchanges.rs` stays, with the value from step 7;
    - the constants `WITHOUT_THE_SECOND_OCCURRENCE` and
      `COUNTING_BEFORE_THE_ROOT` in `crates/search/src/tests/draws/second_occurrence.rs`.
      Two doc comments there open with links to them, those of
      `WITHOUT_THE_SECOND_OCCURRENCE_UNDER_THE_TABLES` and
      `COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES`. Turn each link into a
      plain code span;
    - the imports `CHOSEN`, `COUNTING_BEFORE_THE_ROOT`,
      `FORTRESS_BLACK_TO_MOVE` and `WITHOUT_THE_SECOND_OCCURRENCE`, from the
      `use super::{…}` of `crates/search/src/tests/draws/second_occurrence/staged.rs`;
    - the constants `QUIET_VARIATION_SCORES` and `FORTRESS` in
      `crates/fisher/tests/transcripts.rs`;
    - the constant `FORK_SCORES` in `crates/uci/tests/threaded_session.rs`.
11. **The material values of `deepening`.** In `crates/deepening/src/tests.rs`:
    1. delete the variant `MaterialCount` of `enum Evaluation`;
    2. delete its three match arms, in `one_reply`, `starting` and
       `fork_values`.

    Five calls still pass `Evaluation::MaterialCount`. Change each to pass
    `Evaluation::PieceSquareTables`:
    - in `crates/deepening/src/tests/clocks.rs`, one in
      `running_out_of_search_time_inside_depth_one_keeps_the_fallback` and
      two in `clock_and_nodes_can_each_end_the_search`;
    - in `crates/deepening/src/tests/movetime.rs`, one in
      `reads_elapsed_time_at_depth_boundaries_and_every_1024_nodes`;
    - in `crates/deepening/src/tests/pondering.rs`, one in
      `run_one_reply_schedule`.

    None of these calls checks a score.
12. **The checks.** These must pass:
    - `cargo check --workspace --tests`;
    - `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`,
      as `scripts/check` runs it;
    - `cargo test --locked --workspace`. The exceptions are the two
      bench-node tests that fisher-b2e.4 restages under D39:
      - `reports_the_depth_five_signature_within_the_published_bounds` in
        `crates/bench/tests/signature.rs`;
      - `tests::syzygy::an_empty_directory_leaves_the_bench_at_368554_nodes`
        in `deepening`;
    - the 14 release checks named in `scripts/check`, which keep their names
      through step 7;
    - `cargo test -p fisher --test transcripts`.

**Rehearsed** on 2026-12-06 by fisher-b2e.3, in a scratch copy of this
branch (not committed). `material()` in `crates/search/src/lib.rs` was
replaced by PeSTO's evaluation, which meets all 2,309 staged values. The
steps were followed as written, in order: 107 files moved, and step 9
activated 106 successors in 25 files. Results:
- `cargo check` and the Clippy command of step 12 passed;
- `cargo test --locked --workspace` passed 958 tests and ignored 38; the two
  bench-node tests above failed;
- the 14 release checks named in `scripts/check` all passed;
- the transcript tests passed 266 of 266.

## Restaging sessions (fisher-b2e.3)

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4. [`restage.py`](restage.py) restages the literal searched values
of a session of `../uci/sessions/` under an evaluation, for the successors fisher-b2e.4
moves over the active sessions. It replaces `../past-the-horizon/sessions.py`
for that work, which still refuses the tables: the reviews of fisher-b2e.2
found six ways that driver wrote values it had not established, and recorded
them as requirements on fisher-b2e.3. `restage.py` is built the other way
round: it reads a narrow grammar in full, refuses a whole session the moment
a record falls outside it, and only then derives values. A refused session is
restaged by hand from the references, and the README of its successors says
how.

```sh
venv/bin/python -I restage.py --evaluation=tables ../uci/sessions/startpos.uci              # report
venv/bin/python -I restage.py --evaluation=tables --write=<dir> ../uci/sessions/<s>.uci...  # write successors
venv/bin/python -I restage.py --evaluation=material ../uci/sessions/<s>.uci...             # the confidence check
venv/bin/python -I restage.py --evaluation=tables --self-test ../uci/sessions/<s>.uci...   # against reference.py
venv/bin/python -I restage.py --evaluation=tables --plan=plan.tsv --write=<dir> ../uci/sessions/<s>.uci...  # a refused session
venv/bin/python -I test-restage.py            # the six requirements, the plan and the review's; all cases pass
venv/bin/python -I test-restage.py --broken   # every broken copy fails its case
```

Its docstring gives the grammar and the rule for each value. In short:

- **What it reads.** The sends `uci`, `isready`, `ucinewgame`, `quit`,
  `setoption name MultiPV|Hash|Ponder value V`, `position startpos|fen <six
  fields> [moves ...]` and `go` or `go depth N`, each one command of ASCII
  words and single spaces; the replies `uciok`, `readyok`, `id`, `option`,
  the full-spelling searched record with `{nps}`, `{time}` and no literal
  seldepth, the depth-0 record and `bestmove`. A `go` must be answered by
  every depth from 1 to N, each with every variation, and one `bestmove`,
  before anything else is sent or read.
- **What it refuses.** Anything else: `go infinite`, `go nodes`, `go ponder`,
  `stop`, `ponderhit`, Syzygy options, `>CR`, escaped bytes, repeated
  records, `tbhits`, a FEN that python-chess does not read back field for
  field, a castling field other than KQkq letters, and every session with an
  `info string` reply, since that reply is how fisher rejects a command.
- **The values.** Every root move's exact score comes from a negamax with
  cutoffs written in `restage.py` on the rules of `../searchmoves/reference.py`
  (whose evaluation, draws by rule and capture group it imports), with D119
  and the second occurrence after the root (D121, as
  `../past-the-horizon/second-occurrence.py` tests it), searched from each
  root move with a full window. A score is always literal. A principal
  variation stays literal only where one root move holds the place and one
  variation reaches its score; a `bestmove` only where one root move is best
  at the last depth of its `go`, and its ponder move only where every
  variation of that move shares the second move. A node total stays literal
  only at depth 1, or at depth 2 below a root with one legal move, where no
  position at the horizon has a capture, a queen promotion, a check or no
  legal move (D145), and must equal the count without cutoffs. Every other
  literal becomes the allowance of `../README.md` with the reason printed.
  An allowance never becomes a literal.
- **Comments** are not rewritten. Each comment that names a value that
  changed is printed as `PROSE`, for a rewrite by hand.

### Sessions the grammar refuses

`--plan=plan.tsv` restages a session the grammar refuses. The plan stands in
for following the commands: each row names one search's record lines, its
position and moves, its MultiPV and the depths its bestmove may come from
(`N`, `A-B`, `any` or `-`), with the reason, all read from the session by
hand. Every value is then derived as above. The session is refused if a
literal searched value lies outside every row, a row has a literal nps, time
or `tbhits`, or a literal sits inside a repeated record. A literal seldepth
stays only where the horizon is quiet and every leaf of the tree lies at that
ply; otherwise it reads `{seldepth}`. It is also
refused if `any` stands at a root with more than one legal move, or a literal
bestmove has no depth. A literal bestmove over a range of depths needs the
same answer at each. Scored by material, the plan reproduces every session it
covers as committed. A terminal score and `bestmove 0000` count as literals
too, so each must sit in a row that establishes its position. A row's search
ends at its `bestmove`: a search reply after it in the same row refuses the
session (second review of #276), a repeated `<*` record too. At a root with
no legal move every `bestmove` reply in the row must read `bestmove 0000`,
as outside a plan, since only the terminal score is derived there (third
review of #276). `test-restage.py` has 17 cases for plan mode, and eight
broken copies.

### The six requirements

From the fisher-b2e.2 comments on fisher-b2e.3 (2026-12-05). Each has a case
in `test-restage.py`, and `--broken` undoes each in a copy of `restage.py`:

| Requirement | How `restage.py` meets it | Case | Broken copy fails |
|---|---|---|---|
| 1. Records the parser skips are copied through (`tbhits`) | A reply that is not one of its shapes refuses the session | `1 tbhits record` | yes |
| 2. A position rejected while searching is adopted; `unknown go infinite` is missed | No send is read between a `go` and its `bestmove`; `go infinite` and every unknown word refuse; an `info string` refuses | `2 go infinite`, `2 prefixed go`, `2 position while searching`, `2 info string ...` | yes |
| 3. Node totals that depend on the order of cutoffs | A total stays literal only where every move is played whatever the evaluation (above); `go nodes` refuses | `3 cutoff-order nodes` (the blocked pawns' 19 becomes `{nodes}`, their 5 stays), `3 go nodes` | yes |
| 4. A rejected `position startpos Moves e2e4` is played | `moves` exactly, each move lowercase and legal, or the session is refused | `4 Moves`, `4 uppercase move` | yes |
| 5. A literal `bestmove` judged at a stale depth | The `bestmove` is judged at the go's own depth N, after the shape check has required every depth up to N | `5 bestmove at the last depth` (a5a4 at depth 1, c7e6 at depth 2), `5 a missing depth` | yes |
| 6. Literal moves in unread shapes, records after `bestmove` | `{seldepth}` is read; a literal seldepth, a repeated record, and any searched record after `bestmove` refuse | `6 seldepth placeholder with a literal pv` (b1a3 becomes g1f3), `6 literal seldepth`, `6 record after bestmove`, `6 repeated record` | yes |

### From the review of pull request #272

GPT-6.2 Astra's review (at a9a3468) found the cutoff search in agreement
with the reference wherever it compared. Its findings were about which
position or record gets read, and each has a case in `test-restage.py` and a
broken copy that fails it:

1. **The terminal score.** A root with no legal move keeps its score, which
   is checked against check: `mate 0` for checkmate and `cp 0` for stalemate,
   written right where a session swaps them.
2. **FENs fisher rejects.** `fisher_fen_error` follows
   `crates/rules/src/fen.rs` rule by rule. It covers move counters within
   u64 (and a fullmove number of at least 1), eight ranks of eight files, one
   king each and not adjacent, the side not to move not in check, no pawn on
   rank 1 or 8, excess material, castling pieces at home, and an en passant
   square with its pawn. A FEN it rejects refuses the session, since fisher
   would keep its old position.
3. **Line endings.** The session is read as bytes and split at LF, as the
   runner's `lines()` splits it. A CR anywhere refuses the session, since
   Python's text mode would read a lone CR as a line of its own. The written
   successor comes from the same lines.
4. **Option limits.** `MultiPV` 1 to 255, `Hash` 1 to 33554432 and `Ponder`
   `true` or `false`, as `crates/uci/src/lib.rs` declares them. Any other
   value, option or spelling refuses the session.
5. **Replies tied to their commands.** `id`, `option` and `uciok` must answer
   an earlier `uci`, and `readyok` an earlier `isready`, once each. After
   `quit` or `! eof` no command may follow.
6. **`--broken`** first requires the unchanged suite to pass in a scratch
   copy, and then each broken copy to fail the case named for it.
7. **`--self-test`** gives reference.py its own D119 and the D121 of
   `../past-the-horizon/second-occurrence.py`, not this script's rule.
   `test-restage.py` checks `Rules.second_occurrence` against the eight D121
   verdicts of `verification/fixtures/second-occurrence-fortress.tsv`.
8. **A malformed move** (`a1a1`) is a line-numbered refusal. An unexpected
   error refuses its session alone, and the batch goes on.
9. **CI.** `.github/workflows/restage.yml` runs `test-restage.py` and
   `--broken` with python-chess from the hash-pinned requirements of the
   real-clock match.

Astra's second review (at 112619c) added three:

- **A move is fisher's UCI text.** It must equal the `.uci()` text of a
  legal move. `e1h1`, which python-chess also reads as castling, is
  refused, as fisher refuses it.
- **The handshake is fisher's, line for line.** After `uci` come
  `id name fisher {version}`, `id author`, the seven `option` lines in
  fisher's order, and `uciok`. An invented, missing or duplicated line
  refuses the session.
- **A wrong terminal score is written right, not refused.** A stalemate
  reported as `mate 0`, or a checkmate as `cp 0`, is corrected: it does not
  depend on the evaluation, and it is checked against the position the
  session establishes.

After the fixes, scored by material, the script still accepts the same 29
sessions and reproduces them as before. Under the tables it writes every
session it wrote before, byte for byte.

### The confidence check

With `--evaluation=material`, on every session of `../uci/sessions/` (2026-12-05, at
ec5c37f): 29 of the 168 accepted, 139 refused. Of the 119 sessions that
hold a literal searched value, 26 accepted and 93 refused (41 of them
Syzygy sessions). On the 29 accepted, `restage.py` reproduces every record
as committed but one: the blocked pawns' depth-2 total of 19 in
`startpos-depth-2.uci`, which it writes `{nodes}`. That total is settled by
an argument that holds under material alone (every reply scores cp 0, so the
first reply cuts off; `../past-the-horizon/README.md`), and requirement 3 is
that it does not hold under the tables, so `restage.py` does not encode it.

`--self-test` compares every root move's score and its variations (at most
four, as reference.py lists them) with reference.py's search without
cutoffs, with this script's draws handed to it, at the positions of each
accepted session, to depth 3 where at most 12 pieces stand and depth 2
otherwise (D152). On 2026-12-05, under both evaluations, 25 of the 28 accepted sessions that
search agree on every root move at every position (50 runs). Three hold
positions too large for the search without cutoffs: `draws/opening-4-fen.uci`
and `draws/opening-4-moves.uci` (36 root moves with many captures past the
horizon) and `multipv/retained-setting.uci`. Their runs did not finish in the
40 minutes they were given; for them the check is the material reproduction
above, which matched all 144 literal scores of each opening session.

### Sessions refused with the material check

| First refusal | Sessions |
|---|---|
| a position this script does not read back exactly | 13: `castling-letters/kingside-h`, `castling-letters/kingside-kk`, `fen-boards/excess-material-black`, `fen-boards/excess-material-white`, `fen-boards/nine-pawns`, `fen-boards/promoted-marker`, `fen-pilot/field-counts`, `fen-pilot/move-letter-case`, `halfmove-clock`, `position-fen-five-fields`, `position-fen-four-fields`, `rejected-position-opposite-check`, `rejected-position` |
| `go infinite` | 12: `end-of-input-while-held`, `go-infinite-terminal`, `hash/during-search`, `multipv/setoption-during-search`, `pondering/during-search`, `pondering/held-move`, `quit-while-held`, `stop-position-go`, `syzygy/during-search`, `syzygy/options/during-search-limit`, `syzygy/options/during-search-rule`, `syzygy/options/during-search` |
| a clock | 2: `go-black-clock-exhausted`, `go-clock-terminal` |
| `go depth` with another limit or 0 | 2: `go-depth`, `go-infinite` |
| `go movetime` | 1: `go-movetime` |
| `go nodes` | 5: `go-nodes`, `go-parameters`, `pondering/no-ponder-move`, `pondering/unchanged-false`, `pondering/unchanged-true` |
| a setoption spelling fisher reads but this script does not | 7: `hash/accepted-values`, `multipv/option-values`, `multipv/settings`, `pondering/option-values`, `setoption-name/any-word`, `setoption-name/missing-name-word`, `setoption-name/value-in-name-position` |
| `go ponder` | 10: `pondering/end-of-input-while-deepening`, `pondering/end-of-input-while-held`, `pondering/infinite`, `pondering/limit-held`, `pondering/quit-while-deepening`, `pondering/quit-while-held`, `pondering/rejected`, `pondering/scores-ponder`, `pondering/terminal`, `pondering/wrong-guess` |
| a command this script does not follow | 1: `pondering/ponderhit-ignored` |
| a literal seldepth | 1: `selective-depth` |
| a send this script does not split | 2: `setoption-name/no-break-space-name`, `whitespace/no-break-space-in-fen` |
| a Syzygy option | 37: `syzygy/options/accepted-values`, `syzygy/options/blessed-capture-rule-off`, `syzygy/options/blessed-capture`, `syzygy/options/blessed-root-rule-off`, `syzygy/options/blessed-root`, `syzygy/options/cursed-capture-rule-off`, `syzygy/options/cursed-capture`, `syzygy/options/cursed-root-clock-99-rule-off`, `syzygy/options/cursed-root-clock-99-wdl-only-rule-off`, `syzygy/options/cursed-root-clock-99-wdl-only`, `syzygy/options/cursed-root-clock-99`, `syzygy/options/cursed-root-rule-off`, `syzygy/options/cursed-root-wdl-only-rule-off`, `syzygy/options/cursed-root-wdl-only`, `syzygy/options/cursed-root`, `syzygy/options/defaults/castling-right-kept`, `syzygy/options/defaults/drawn-capture`, `syzygy/options/defaults/lost-capture`, `syzygy/options/defaults/won-capture-castling`, `syzygy/options/defaults/won-capture-mate`, `syzygy/options/defaults/won-capture`, `syzygy/options/during-search-probe-depth`, `syzygy/options/fifty-moves-rule-off`, `syzygy/options/limit-0-ranked-root`, `syzygy/options/limit-0`, `syzygy/options/limit-3-ranked-root`, `syzygy/options/limit-3`, `syzygy/options/probe-depth-2-limit-above`, `syzygy/options/probe-depth-2`, `syzygy/options/probe-depth-3-fewer-pieces`, `syzygy/search/castling-right-kept`, `syzygy/search/drawn-capture`, `syzygy/search/lost-capture`, `syzygy/search/won-capture-castling`, `syzygy/search/won-capture-mate`, `syzygy/search/won-capture`, `syzygy/tbhits` |


## Licence

D169 puts fisher under the [MIT licence](../../../LICENSE) and builds PeSTO's
attributed values and tables into
[`crates/search/src/evaluation/pesto.rs`](../../../crates/search/src/evaluation/pesto.rs).
CC BY-SA 3.0 covers `pesto.c` and `pesto.tsv` here.

## Open questions

- The wiki is a read-only recovery with no revision numbers. If it comes
  back with a history, the revision of 2026-12-05 can be recorded in the
  header of `pesto.c`.

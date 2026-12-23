# A null move: position examples and endgame contrasts

**Dormant.** Staged on 2026-12-23 for fisher-d4k.2.2 against main
`984e3b24dfb5cd1bca746cb51f2ef4951d375468`. No test, check or harness reads
these files. The author writes no verifier, test or production code in
iteration 18 (fisher-r6y D192). No value comes from fisher's output.

A null move is hypothetical (D201): the side to move changes and no piece
moves. It is never a legal move, and it is not standing pat.

| File | What it holds |
|---|---|
| [`positions.tsv`](positions.tsv) | 96 positions, each with the position after a null move, or `rejected` |
| [`endgames.tsv`](endgames.tsv) | 39 endgames, each with the same placement and the other side to move, and the result of both |
| [`witnesses.txt`](witnesses.txt) | Which fields shakmaty and Stockfish 19 agree on, row by row |
| [`controls.txt`](controls.txt) | 34 wrong rules or readings and one wrong transcription, and the rows that catch each |
| [`derive.py`](derive.py) | The derivation, its checks and its controls |
| [`witnesses/`](witnesses/) | The two small programs that ask shakmaty and Stockfish |

## Position examples

| Field | After a null move |
|---|---|
| Pieces | Unchanged |
| Side to move | The other color |
| Castling rights | Unchanged |
| En passant target | None, whether or not a capture was legal |
| Halfmove clock | Unchanged |
| Fullmove number | Unchanged, for both colors |

- **In check, there is no null move.** The row says `rejected`.
- **The position before** still reads as `before` once the null move is made,
  once it is taken back, and when it is rejected.
- **Both colors.** Each row is followed by its `-mirror`, the same position with
  the colors exchanged.
- **`target`** says whether the en passant target can be captured legally. The
  rows that cannot have no pawn beside it, a pinned pawn, or a king exposed when
  both pawns leave the rank.
- **The extremes** are 0 and 2^64 - 1 for the halfmove clock, and 1 and 2^64 - 1
  for the fullmove number. The others are the edges of the fifty-move rule and
  of the witnesses' own ranges. Several such FENs come from no real game.

### Who witnessed each field

`derive.py` works from the text of the FEN, with its own reading of checks and
en passant captures. Three independent programs were then asked.

| Witness | Agrees on | Not used for |
|---|---|---|
| shakmaty 0.30.3, `Position::swap_turn` | All six fields, and the refusal in check | A counter above 2^32 - 1. It stops there |
| Stockfish 19, `Position::do_null_move` | Pieces, side, castling, target, halfmove clock, and the position before when undone | The fullmove number (below), a clock above 32767 or a fullmove number above 100000, which it cannot read |
| python-chess 1.11.2, `Move.null()` | Pieces, side, castling, target, check, legal en passant, and the position before when undone | Both counters. It adds 1 to the halfmove clock, and 1 to the fullmove number after Black |

- **Only the FEN derivation covers `clock-u64` and `number-u64`** and their
  mirrors, in the counters above 2^32 - 1.
- **Stockfish refuses nothing in check.** `do_null_move` asserts that the side
  to move is not in check, and search.cpp skips it there (line 975).

### Stockfish prints another fullmove number

Read and run at `edb0d9db6731067ec50ce619ff372b463bc4dd5d`. Stockfish keeps no
fullmove number. It keeps `gamePly`, a count of plies, and `do_null_move`
(position.cpp line 1344) leaves it alone. `Position::fen` (line 605) prints
`1 + (gamePly - (sideToMove == BLACK)) / 2`, and the side to move has changed.

| Null move by | Fullmove number before | Printed after |
|---|---|---|
| White | 2 or more | One lower |
| White | 1 | 1, by integer division |
| Black | Any | The same |

The drop comes from how Stockfish prints a number it does not keep. No legal ply
was played, so the staged number is unchanged, as D201 has it. The coordinator
of iteration 18 ruled so on 2026-12-23, before the value was staged.
`number-1` and `number-2` hold the two cases for White.

## Endgames

Where moving makes things worse, chess books speak of zugzwang. Search programs
that try a null move assume the opposite, so these positions can mislead them.

Every value is read for the side to move of `fen`:

- **`moves`** is its result when it moves, as the rules require.
- **`stays`** is its result when the other color moves instead. The tables give
  `contrast-wdl` for that other color, so the sign is turned.
- **`gain`** is `better` when `stays` beats `moves`, then `same` or `worse`.

`wdl` is 2 for a win, 0 for a draw and -2 for a loss. `dtz` and `contrast-dtz`
are the signed values the tables store, with Syzygy's rounding, and are not
necessarily exact distances ([details](../syzygy/README.md#the-witnesses)).

| Kind | Rows | What it shows |
|---|---|---|
| `gain` | 25 | Not moving would be better. In 8 the side to move has its king and pawns, in 16 it also has a piece that is not a pawn, and in 1 it has its king alone |
| `boundary` | 8 | Not moving would not be better, in a position a source discusses for this, or with the pieces of a `gain` row |
| `control` | 6 | Moving is at least as good, in positions published as ordinary wins, draws or losses |

- **`kppkp-n02-b` and `kppkp-n02-ep-b`** differ only in the en passant target.
  Without it the obligation to move loses. With it Black captures and wins.
- **`kqkr-philidor-b` and `kbpkn-taimanov-b`** are called zugzwang in print, and
  the side to move loses either way. Not moving does not change the result.
- **After `kbkp-z02-w`** the contrast is a stalemate.
- **A lone rule does not separate the kinds.** `controls.txt` shows it for "not
  moving helps exactly when the mover has no piece", which is wrong on 24 of 39
  rows.

### What the rows do not say

Each row is an observation of one position. None says that a set of pieces
always or never gives a gain. Two statements here are wider, and both are
published for positions of 3 to 5 pieces:

- There are 33 positions where whoever moves loses, up to symmetry, and each has
  at least two pawns (`mzugs`, page 228).
- Rook and pawn against rook has 209 positions where White to move draws and
  Black to move loses (`mzugs`, Table 1).

### Sources

`source-moves` and `source-stays` hold what the source says, and `?` means that
it says nothing. All were read on 2026-12-23. The FENs were typed by hand, so
`derive.py` reads the sources again and refuses a row that differs:

| Rows | Read by `derive.py` from the source | Read by hand |
|---|---|---|
| 11 of `mzugs` | Placement and type, which gives both results | Nothing |
| 4 of `zugzwangs` Z, 3 of N | Placement, side, target and both results | Nothing |
| `kppkp-n02-ep-b` | Placement and side | The added target. The paper says only that it ends the zugzwang |
| 2 of `zugzwangs` S | Placement, side and target | The results |
| 15 of Wikipedia | Placement, from the diagram with the caption in `derive.py` | Side and results, from the caption and the text beside it |
| 3 of `none` | Nothing | Nothing |

**Results alone do not check a transcription.** `kbpkn-taimanov-b` was first
staged with its white king on g6. The diagram has it on f6, and both positions
have the same WDL and DTZ. The last line of `controls.txt` is that mistake. Only
the comparison with the source refuses it.

| `source` | Where |
|---|---|
| `mzugs` | Haworth, Karrer, Tamplin and Wirth, "3-5-man chess: Maximals and mzugs", ICGA Journal 24(4), 2001, pages 225 to 230, Table 2, by endgame and type (`ww`, `bw`, `fp`). <https://centaur.reading.ac.uk/4581/> |
| `zugzwangs` | Bleicher and Haworth, "6-man chess and zugzwangs", LNCS 6048, 2010, pages 123 to 135, Tables 1 (`Z`) and 5 (`N`, `S`). <https://centaur.reading.ac.uk/4518/> |
| `hooper`, `flear-13`, `katai`, `taimanov` | Wikipedia, "Zugzwang", revision 1390511732, citing Hooper 1970 page 21, Flear 2004 page 13, Soltis 2009 page 15 (after 3.Kf4) and Fischer against Taimanov, 1971, game 2 (after 85.Bf5) |
| `krpkr-25`, `krpkr-karpov` | Wikipedia, "Rook and pawn versus rook endgame", revision 1390265044, citing Haworth's list, number KRPKR-00025, and Károlyi and Aplin 2007 page 22 |
| `ece`, `marshall`, `sixth-rank` | Wikipedia, "King and pawn versus king endgame", revision 1369231680, citing ECE volume 1 number 17, Maróczy against Marshall, 1903, and the diagram of case 2 |
| `pawnless` | Wikipedia, "Pawnless chess endgame", revision 1392124816, the Philidor position of 1777 |
| `none` | No source. The table probe alone. Chosen as one king step from a `gain` row |

- **The papers are independent of the probe.** They used other tables than
  Syzygy's.
- **`mzugs`** scanned Nalimov's tables, which count to mate, for these positions.
  It reports full agreement with Wirth's, which count to conversion. It names a
  type by White's result: `ww` is a draw with White to move and a win for White
  with Black to move, `bw` a win for Black and a draw, and in `fp` whoever moves
  loses. `derive.py` turns that to the side to move.
- **`zugzwangs`** used almost only Nalimov's tables. It gives results for the
  player who moves first in the position (section 2 and note 10 of Table 1), so
  the loss of `Z04` is Black's. `moves` and `stays` need no turning.
- **Wikipedia is a secondary source.** The books it cites were not read.

### The tables and the readers

python-chess 1.11.2 and shakmaty-syzygy 0.28.1 with shakmaty 0.30.3
([`shakmaty-probe`](../syzygy/shakmaty-probe/)) agree on every WDL and DTZ. Both
take the halfmove clock as 0. `derive.py` checks each table against its
published sha256 before it probes. The provenance is in
[the fixture's README](../../fixtures/syzygy/README.md).

`table-is` says where the table is. `committed` rows, 25 of them, need only
`verification/fixtures/syzygy`. `fetched` rows, 14 of them, need KBPvKN, KBPvKP,
KNPvKN, KNPvKP, KPPvKP, KRPvKP and KRPvKR from
[`download.tsv`](../../fixtures/syzygy/download.tsv).

## Limits

- **More than 5 pieces.** No endgame here has them. Tables 4 and 5 of `zugzwangs`
  list positions with 6 and 7 pieces, and the fixtures lack their tables. No
  complete tables exist for the larger middlegame examples in print.
- **Castling.** Syzygy tables hold no castling right, so `zugzwangs P01` and
  `P02` are left out. The paper says that adding the right ends the zugzwang in
  `P01` and leaves `P02` one.
- **A stalemated side to move.** D201 tries no null move there. No row says what
  an operation on the position alone answers, because D201 does not.
- **Both readers use the same tables.** Only the papers check the data itself.
- **The position hash** is not staged. It follows from the position after.
- Nothing here says which positions a search may skip, or how strong it plays.

## Producing the files again

From the repository root, with python-chess 1.11.2 and Poppler's `pdftotext`, and
OUT, TABLES and SOURCES as empty directories. STOCKFISH is the `src` directory of
Stockfish at the revision above. The `curl` commands, `fetch-syzygy` and `cargo`
use the network. `derive.py` does not: it reads local files, and refuses a table
or a source whose sha256 is another. The sources are not kept in this repository.

```sh
cargo build --release --locked --manifest-path verification/expectations/null-move/witnesses/shakmaty/Cargo.toml --target-dir OUT/swap
cargo build --release --locked --manifest-path verification/expectations/syzygy/shakmaty-probe/Cargo.toml --target-dir OUT/probe
python3 -I scripts/maintenance/fetch-syzygy TABLES {KBPvKN,KBPvKP,KNPvKN,KNPvKP,KPPvKP,KRPvKP,KRPvKR}.rtb{w,z}
wiki='https://en.wikipedia.org/w/index.php?action=raw&oldid='
curl -fsSL "${wiki}1390511732" -o SOURCES/zugzwang.wiki
curl -fsSL "${wiki}1390265044" -o SOURCES/rook-and-pawn.wiki
curl -fsSL "${wiki}1369231680" -o SOURCES/king-and-pawn.wiki
curl -fsSL "${wiki}1392124816" -o SOURCES/pawnless.wiki
curl -fsSL 'https://centaur.reading.ac.uk/4581/1/2001j_ICGA_J_HKTW_3-5-man_Chess_Maximals_%26_Mzugs.pdf' \
    -o SOURCES/mzugs.pdf
curl -fsSL 'https://centaur.reading.ac.uk/4518/1/ACG12_6-man_Chess_and_Zugzwangs_v9.19.pdf' -o SOURCES/zugzwangs.pdf
c++ -std=c++20 -O1 -march=armv8.2-a+dotprod -DNNUE_EMBEDDING_OFF -DIS_64BIT -DUSE_PTHREADS -DUSE_POPCNT \
    -DUSE_NEON=8 -DUSE_NEON_DOTPROD -I STOCKFISH -o OUT/stockfish-null \
    verification/expectations/null-move/witnesses/stockfish.cpp \
    $(find STOCKFISH -name '*.cpp' -not -name main.cpp -not -path '*/universal/*')
python3 -I verification/expectations/null-move/derive.py OUT/swap/release/shakmaty-null OUT/stockfish-null \
    OUT/probe/release/shakmaty-probe TABLES SOURCES --check
```

The compiler flags are for Apple silicon. Run on 2026-12-23 with Apple clang
21.0.0 and pdftotext 26.12.0. These are the sha256 digests of what was read:

```text
79bb06e1f73768e1a7e6ce39766fde94f481327168cf0aa2580f55a0865f8dec  Stockfish src/position.cpp
a934524dd2f386ec38cdf95b7b2e41cecdc85c9b17e12c0668621e6ae16be28a  Stockfish src/search.cpp
112f34413cdc32e9c15d74798cd57583bfc228c42e8dd30570d1af62305fcdc4  shakmaty-0.30.3.crate
24b16b1750dfcbbdee863037af8bebdc37e8f66fbb988e48c6e3e1576b2934fb  shakmaty-syzygy-0.28.1.crate
3f0112edd3a6a4abd0797ddfa97269f2f07c73d5b66a955056f88d27b910f9f8  mzugs.pdf
215a1cf01de482c32676adcadeee08274a2d316685849c1e1914a009aa43c896  zugzwangs.pdf
969ff447e17924dce25637cbbb7ef9458489ef8ccf09e3cdef56b7c489beda0c  zugzwang.wiki
208cb839e19e2621425d198023640bb78f1bcf2dad4d5f7fec0c144a1dc0b729  rook-and-pawn.wiki
bcb1fd336a891fa6589999c7aa39ae679f38de818ed1b09d0e7268ca8f85def8  king-and-pawn.wiki
bfbf60be04e04d25bf23183b6a46a9a0836e418488c84f5ee7bb2a11f4874dab  pawnless.wiki
```

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Each example gives the position after a null move as D201 has it | A fresh derivation disagrees on a field, or a row depends on fisher output | The rules of chess, an independent FEN derivation, shakmaty, python-chess and Stockfish 19 `do_null_move` | 96 of 96 rows, 80 with a position and 16 rejected. shakmaty agrees on all six fields up to 2^32 - 1. The two counters above that rest on the derivation alone | 984e3b24 |
| The examples separate the cases a wrong null move would confuse | A deliberately wrong rule escapes the rows | The 28 faults of `controls.txt` | 28 of 28 caught. Eight of them, put one at a time into a disposable copy of `derive.py`, each stopped it | 984e3b24 |
| Each endgame shows what its row says | A probe gives another result, or a side is wrong | python-chess and shakmaty-syzygy | Both readers agree on 78 of 78 probes. Six wrong readings are caught | 984e3b24 |
| Each published endgame is the position its source prints, with the results it states | A placement, or a side, target or result that the source prints, differs from the row | The two papers and four Wikipedia revisions above, by digest | 36 of 36 placements agree, and each printed side, target and result. The king on g6 in `kbpkn-taimanov-b`, as first staged, is refused, and so is a white king moved one square in each of the 36 | 984e3b24 |
| The four generated files are the derivation's, byte for byte | `--check` accepts a file with other bytes | `derive.py`, and copies with other line endings | All four agree. CRLF is refused in each | 984e3b24 |
| No row claims more than it shows | A row states a rule for a class of positions without a published source, or a contrast lacks a control | The rows, their sources and review | Both wider statements cite their source. Each of king and pawns, and a piece, has rows that are better, same and worse | 984e3b24 |
| Prior evidence stays active | An existing file changes, or something active reads this directory | The parent tree, the diff and `scripts/check` | Only this directory is added, and nothing names it | 984e3b24 |

The white king of `kbpkn-taimanov-b`, what is said of the two papers and of `P01`
and `P02`, two counts in `controls.txt` and the comparison of bytes were
corrected on 2026-12-23, after the first review. fisher-d4k.2.2 has the findings.

Open: independent reviews of that correction.

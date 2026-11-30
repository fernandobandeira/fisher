# Expected values for the Syzygy tablebases

Staged on 2026-11-30 by fisher-wkh.1, by an author who implements none of
fisher-wkh's other slices (fisher-r6y D134). No test reads these files until
fisher-wkh.3 (the reader), fisher-wkh.4 (the reference) and fisher-a2q.7
(the option) take them up. See [Activation](#activation).

fisher-wkh makes fisher read the Syzygy tables. These files hold what two
independent readers say the tables give, over the published suites and
random positions reached by legal games; broken copies of one table and
what each must give; and the sessions for the SyzygyPath option. The tables are in
[`test-data/syzygy/`](../../test-data/syzygy/README.md).

| File | What it holds |
|---|---|
| [`published-3-4.tsv`](published-3-4.tsv) | The 400 positions of the two published suites with 3 or 4 pieces (200 from each), with their WDL and DTZ. |
| [`published-5.tsv`](published-5.tsv) | The 11 with 5 pieces. |
| [`published-6-7.tsv`](published-6-7.tsv) | The 5 with 6 or 7 pieces. |
| [`random-3.tsv`](random-3.tsv), [`random-4.tsv`](random-4.tsv), [`random-5.tsv`](random-5.tsv) | Random positions with 3, 4 and 5 pieces, each reached by a game of legal moves, with their WDL and DTZ: 1,100, 1,200 and 1,250. |
| [`random-games.tsv`](random-games.tsv) | The games the random positions come from, as UCI moves from the starting position. |
| [`broken.tsv`](broken.tsv) | The six broken copies of `KRvKN.rtbw` and `KRvKN.rtbz` in `test-data/syzygy/broken/`, what each witness gives on them, and what fisher must give. |
| [`uci/`](uci/) | Twelve SyzygyPath sessions. See [The sessions](#the-sessions). |
| [`probes.txt`](probes.txt) | What Stockfish 19 did with the same commands. |
| [`syzygy.py`](syzygy.py) | The script that wrote every file above but the sessions, the probes and this README. |
| [`shakmaty-probe/`](shakmaty-probe/) | A program outside fisher's workspace that probes the tables with shakmaty-syzygy. |
| [`search/`](search/README.md) | fisher-wkh.4's expected values for the search with the tables: the reference of D128, the search sessions, the root ranks and the self-play. |

## The columns

Each `.tsv` starts with comment lines (`#`) that give its sources and date,
then a header line, then one position per line, split at tabs.

| Column | Meaning |
|---|---|
| `id` | `endgame.epd:N` or `chess.csv:N` for line N of a published suite; `random-P:N` for the Nth random position with P pieces. |
| `game`, `ply` | Random positions only: the position after the first `ply` moves of game `game` in `random-games.tsv`, with the halfmove clock set to 0 and the fullmove number to 1. |
| `fen` | The full six-field FEN, written by python-chess: no castling right, a halfmove clock of 0 and a fullmove number of 1. The en passant square is written only when an en passant capture is legal. |
| `side` | The side to move, `w` or `b`. It is also the FEN's second field. |
| `wdl` | 2 win, 1 cursed win, 0 draw, -1 blessed loss, -2 loss, for the side to move, as if the halfmove clock were 0. |
| `dtz` | The DTZ, signed for the side to move, with the rounding the tables store (see [The witnesses](#the-witnesses)). |
| `published-wdl`, `published-dtz` | The values the suite itself gives (`wdl` and `dtz` in `endgame.epd`; the second and third columns of `chess.csv`). |
| `kind` | How a random position was chosen: `random`, `checkmate`, `stalemate`, `en-passant`, `en-passant-matters`, `cursed-win` or `blessed-loss` (see [Random positions](#random-positions)). |
| `dtz-table` | File metadata: which side to move the DTZ file of the position's pieces stores. `this` when it stores the position's side to move, `other` when it stores only the other side, `both` when the two sides have the same pieces. |
| `dtz-probe` | How the DTZ probe uses the DTZ table at the root: `table` when it reads the root's DTZ from it, `one-ply` when the table stores only the other side to move and the probe plays each move and probes the positions after it, `none` when it never reads the table at the root (a draw, or a result that the WDL probe or a capture or pawn move settles). |

Neither label is an expected value. `dtz-table` is read from the DTZ
table's header with python-chess's own reader
(`DtzTable._probe_dtz_table` returning `-1`). It says only what the file
stores: a row labelled `other` does not by itself send a probe to the
one-ply fallback, because a draw, or a position whose result a capture or
pawn move settles, never reads the DTZ table at the root.

`dtz-probe` is traced while python-chess probes the row: `syzygy.py`
wraps `Tablebase.probe_dtz_no_ep` and `Tablebase.probe_dtz_table`, and
records what the root's read of the DTZ table returns. `one-ply` rows are
those on which python-chess's fallback search really runs at the root;
fisher-wkh.3 tests its own fallback on them. Every `one-ply` row is also
`other`; `syzygy.py` stops if one is not. The counts are under
[Random positions](#random-positions).

## The witnesses

D131 names two readers, both GPL-3, and both outside fisher's build.
Neither is read by fisher-wkh.3's implementer (D126). A value is staged only
where they agree; `syzygy.py` stops and writes nothing if they differ on
any position, or if they differ from a published value. They agree on
every position here.

- **python-chess 1.11.2**, `chess.syzygy`
  (`pip install chess==1.11.2`, the version the other staged references
  use). `Tablebase.probe_wdl` gives the WDL "assuming the position has been
  reached directly after a capture or pawn move", so with a halfmove clock
  of 0. `Tablebase.probe_dtz` gives the DTZ "with rounding": a value of n
  can mean a capture or pawn move in n + 1 plies, but never on the edge of
  the fifty-move rule (its docstring and
  <https://syzygy-tables.info/metrics#dtz>).
- **shakmaty-syzygy 0.28.1** with shakmaty 0.30.3, the shakmaty of fisher's
  `Cargo.lock` (crate sha256
  `24b16b1750dfcbbdee863037af8bebdc37e8f66fbb988e48c6e3e1576b2934fb`,
  source revision `4588149` of the shakmaty repository).
  [`shakmaty-probe/`](shakmaty-probe/) is its own Cargo workspace, so
  fisher's build never sees it, as for `../draws/shakmaty-probe/`. It prints
  `probe_wdl_after_zeroing`, the WDL with the halfmove clock taken as 0,
  and `probe_dtz` with `ignore_rounding`, as shakmaty-syzygy's own suite
  compares them.

Both give a checkmated side to move a WDL of -2 and a DTZ of -1, and a
stalemate 0 and 0. Both take an en passant capture into account: the
tables hold positions without one, and each reader tries the capture
before it trusts the table.

## The published suites

| Suite | Source | sha256 | Positions |
|---|---|---|---|
| `endgame.epd` | python-chess's `data/endgame.epd` at tag v1.11.2 (`fa2785d`), <https://raw.githubusercontent.com/niklasf/python-chess/v1.11.2/data/endgame.epd> | `0c9c03315a05cdffb1cbbadc8e75f6501dcbd0c92f2751d901deb17e97030d83` | 200: 5 with 3 pieces, 195 with 4 |
| `chess.csv` | shakmaty-syzygy's `tests/chess.csv` in the 0.28.1 crate, <https://static.crates.io/crates/shakmaty-syzygy/shakmaty-syzygy-0.28.1.crate> | `86b310d9ba2fe0de0b47df1c534633b95ed5e17f5c8f2c767f6838b3e623cc57` | 216: 5 with 3 pieces, 195 with 4, 11 with 5, 4 with 6, 1 with 7 |

The first 200 positions of `chess.csv` are those of `endgame.epd`, in the
same order; both are kept, under their own ids. Each suite gives its own
WDL and DTZ for every position, and the witnesses agree with every one of
them, so the published values are staged beside the witnesses' in
`published-wdl` and `published-dtz`. They are equal on every row.

For the 6 and 7 piece claim of fisher-wkh, "The same holds for 6 and 7
pieces at the published positions", the published values are the expected
values, and the witnesses agree with them.

### Which tables each position needs

`syzygy.py needed` starts each 6 and 7 piece position from the committed
set and the 5-piece set alone, probes it with both witnesses, and adds each
table a witness reports missing until both answer:

| Position | Tables beyond the 5-piece set |
|---|---|
| `chess.csv:202` to `chess.csv:205` (`6Q1/5NR1/...`, 6 pieces) | `KQRNvKQ.rtbw`, `KQRNvKQ.rtbz` |
| `chess.csv:211` (`7k/8/5K2/4Q3/3Q4/2Q5/1Q6/Q7 b`, 7 pieces) | `KQQQQQvK.rtbw`, `KQQQQQvK.rtbz` |

Without the 7-piece table, shakmaty-syzygy answers "too many pieces" and
python-chess "did not find wdl table KQQQQQvK"; `needed` stops on any
other error from a witness.

[`test-data/syzygy/download.tsv`](../../test-data/syzygy/download.tsv) lists
exactly those tables beside the 5-piece set. No published position needs
more than 5 GB of tables, so none was left out (the ticket's limit). The
sizes are in [`test-data/syzygy/README.md`](../../test-data/syzygy/README.md#the-download).

## Random positions

Every random position is reached by a game of legal moves from the starting
position, so it is a position a game can reach, not only one python-chess's
`Board.is_valid` accepts. A position placed square by square can be
impossible to reach: a pawn on its starting square giving check to a king
that could not have walked into it, or an en passant square behind a double
push that the position before it would not have allowed.

`syzygy.py random` plays games with one random generator, seed 20261130,
until every count below is met. A game stops when python-chess says it is
over (checkmate, stalemate, insufficient material, the seventy-five-move
rule or a fifth occurrence), so no move follows the end of a game. Its moves
are random, steered only by choosing among legal moves:

- On the way down, a capture is chosen four times in five when there is
  one; half the games capture a piece before a pawn when they can, so that
  pawn endings occur.
- At a piece count that still needs rows, the game lingers for up to 60
  plies, mostly without captures. A position it visits becomes a `random`
  row one time in four, at most 8 per game and piece count, unless it is a
  checkmate, a stalemate, has an en passant capture or a castling right.
- Before each move, every legal move is tried: if it gives a checkmate, a
  stalemate, an en passant capture, or with 5 pieces a cursed win or a
  blessed loss that is still needed, it is played and the position kept.
- While a piece count needs checkmates, the color that wins plays, seven
  times in ten, a move without a capture that keeps the win with the
  smallest DTZ after it.
- While en passant positions are needed, four games in five keep two pawns
  of neighbouring files for one, aimed at 4 or 5 pieces in proportion to
  the rows still missing: the capturing pawn steps up to its fifth rank, the
  other waits on its starting square, and neither is captured. Once the
  game is down to that count, the waiting pawn's double push is one of the
  moves tried before each move, and the game lingers up to 180 plies so
  that the kings can reach a position where the capture matters.

The rows, for each piece count:

- **1,000 `random` positions**, 500 with White to move and 500 with Black.
- **50 `checkmate` and 50 `stalemate` positions**, 25 of each with each
  color to move.
- **100 en passant positions**, with 4 and 5 pieces only (3 pieces cannot
  hold a pawn of each color), 50 with each color to move. The last move of
  the game is the double push, and python-chess's `has_legal_en_passant` is
  true. At least 50 are `en-passant-matters`: python-chess gives a
  different WDL or DTZ for the same position without the en passant
  square, so a reader that ignores the capture fails them. The others are
  `en-passant`.
- **25 `cursed-win` and 25 `blessed-loss` positions**, with 5 pieces only.
  No table of 3 or 4 pieces gives either result, while D128 scores them
  apart from a win and a loss.

No FEN appears twice in a file. The counts:

| File | random | checkmate | stalemate | en passant (matters) | cursed win, blessed loss | White, Black to move | `dtz-table` this, other, both | `dtz-probe` table, one-ply, none | Tables |
|---|---|---|---|---|---|---|---|---|---|
| `random-3.tsv` | 1,000 | 50 | 50 | none | none | 550, 550 | 495, 605, 0 | 135, 497, 468 | 8 |
| `random-4.tsv` | 1,000 | 50 | 50 | 100 (50) | none | 600, 600 | 284, 377, 539 | 245, 275, 680 | 41 |
| `random-5.tsv` | 1,000 | 50 | 50 | 100 (50) | 25, 25 | 625, 625 | 573, 677, 0 | 103, 548, 599 | 77 |

The last column counts the sets of pieces the rows hold, White's named
first, so that KQvK (White has the queen) and KvKQ count apart. The 457 games that
supply the rows are in `random-games.tsv` (597 KB).

`dtz-probe` is `one-ply` on 497, 275 and 548 rows: those are the rows that
test a reader's one-ply fallback at the root. Every one of them is
`dtz-table` `other`, but 108, 102 and 129 rows labelled `other` are not
`one-ply`, because their probe never reads the DTZ table at the root.
`published-3-4.tsv`, `published-5.tsv` and `published-6-7.tsv` have 132, 5
and 3 `one-ply` rows, among them `chess.csv:202`, `chess.csv:204` (6
pieces) and `chess.csv:211` (7 pieces).

The cursed win and blessed loss column counts every row whose WDL is 1 or
-1; no other row met one. `published-5.tsv` holds one more blessed loss. No file with 3 or 4 pieces holds either.

### Replaying a row

[`random-games.tsv`](random-games.tsv) holds one game per line: its number
and its moves in UCI from the starting position, up to the last position a
row takes from it. Row `game` G, `ply` N is the position after the first N
moves of game G, written with a halfmove clock of 0 and a fullmove number
of 1, as the table results assume. For an en passant row, move N is the
double push behind the en passant square. `syzygy.py replay` replays every
row and checks that each move is legal, that the game was not over before
it, that the position matches the row's FEN, and that an en passant row
ends with a double push; `syzygy.py random` runs the same check before it
writes anything.

## The broken copies

[`broken.tsv`](broken.tsv) records the six copies under
`test-data/syzygy/broken/`, the position probed, each witness's WDL and DTZ
on it, and what fisher must give (`required`).
[`test-data/syzygy/README.md`](../../test-data/syzygy/README.md#the-broken-copies)
says what each copy changes.

Under D135 only structural failures are errors: a missing table, a
truncated one, a bad magic number, or a size or layout that does not match
the header. fisher verifies no checksum. So:

- **The truncated and bad-magic copies** must give an error, never a
  result and never a panic, on every probe that reads the broken table
  (`required` is `error`). A DTZ probe reads the WDL table first, so a
  broken WDL table fails the DTZ probe too. A WDL probe beside a broken DTZ
  table may give the intact WDL, or an error if the reader checks every
  table when it opens the directory (`-2 or error`).
- **The flipped bytes** are evidence that this corruption goes undetected,
  not a test that fisher catches it (`not detected (D135)`). With the WDL
  byte flipped, both witnesses give WDL 0 and DTZ 0 where the intact table
  gives -2 and -1; with the DTZ byte flipped, both give DTZ -15 where the
  intact table gives -1. fisher-wkh.3 may check that it gives the same
  wrong answer, which would show it reads the same block; it must not
  claim to detect it.

`syzygy.py broken` checks the intact pair with both witnesses first, then
requires each witness's exact structural error, from its normal error
path, on each structural copy: python-chess raises `OSError` with
`invalid file size` or `invalid magic header` and the copy's path;
shakmaty-probe exits 1 with
`Error: Custom { kind: InvalidData, error: "unexpected file size" }` when
it adds a truncated table, and prints
`failed to probe <wdl|dtz> table KRvKN: invalid magic header bytes: [...]`
with the copy's first four bytes in place of the value for a bad magic
number. Another exception type, another exit code, a signal or a panic is
refused even when its text matches. It requires the same number from both
witnesses on each flipped copy. It makes and probes every copy in a
staging directory, and replaces `test-data/syzygy/broken/` and
`broken.tsv` only once every probe passes, so anything else stops it and
leaves the committed files as they were.

## The sessions

The sessions use the record format of
[`expectations/README.md`](../README.md#uci-transcripts), and run with the
repository root as fisher's working directory: every path in them is
relative to it. The sources are fisher-r6y D129 and D130 and Stockfish 19 at
`sf_19` (`edb0d9d`), read on 2026-11-30 (`src/engine.cpp`,
`src/ucioption.cpp`, `src/uci.cpp`, `src/syzygy/tbprobe.cpp`) and run the
same day ([`probes.txt`](probes.txt)). Each session's header names the
passage it rests on.

| Session | What it covers |
|---|---|
| [`handshake.uci`](uci/handshake.uci) | Successor of `uci/multipv/handshake.uci`: `option name SyzygyPath type string default <empty>` after MultiPV. |
| [`option-line-after-value.uci`](uci/option-line-after-value.uci) | Successor of `uci/pondering/option-line-after-value.uci`: after a path is set, the line still names the default. |
| [`found-files.uci`](uci/found-files.uci) | `test-data/syzygy` gives `Found 35 WDL and 35 DTZ tablebase files (up to 4-man).`, again after `ucinewgame`, and again on the same value. |
| [`empty.uci`](uci/empty.uci) | `<empty>` turns the tables off and prints nothing, nor at `ucinewgame`. |
| [`no-value.uci`](uci/no-value.uci) | An empty value, or no `value` token, does the same, as in Stockfish: after each, `ucinewgame` writes no Found line before `readyok`, so an engine that ignored the command fails. |
| [`two-directories.uci`](uci/two-directories.uci) | `test-data/syzygy:test-data/syzygy/five pieces` gives 36 and 36, up to 5-man. |
| [`whitespace.uci`](uci/whitespace.uci) | Leading, trailing and inner runs of spaces and tabs collapse as Stockfish's do; the second directory is found only after the collapse. |
| [`missing-directory.uci`](uci/missing-directory.uci) | A directory that does not exist ends fisher (D130). |
| [`one-missing-directory.uci`](uci/one-missing-directory.uci) | `test-data/syzygy:test-data/syzygy/missing` ends fisher with the same text, naming the missing directory, although the first one holds tables (D136). |
| [`empty-directory.uci`](uci/empty-directory.uci) | A directory with no table ends fisher (D130). |
| [`during-search.uci`](uci/during-search.uci) | SyzygyPath during `go infinite` is rejected under D46, for a good path and a missing one, and no table is loaded after `stop`. |
| [`tbhits.uci`](uci/tbhits.uci) | No `tbhits` without a path; `tbhits 0` after `nps` with one; none again after `<empty>`. |

Sessions in which the search uses the tables, for scores and choices, are
fisher-wkh.4's, in [`search/`](search/README.md#the-sessions).

### The texts fisher ends with

D130 leaves the texts to the owner, who reads them at merge. Proposed:

| When | Info string |
|---|---|
| A directory in the value does not exist, or is not a directory, alone or among others (D136) | `info string setoption failed: SyzygyPath test-data/syzygy/missing is not a directory; exiting` |
| The directories hold no table | `info string setoption failed: SyzygyPath test-data/syzygy/empty holds no table; exiting` |

They keep the form of the Hash texts (`setoption failed: ...; exiting`,
fisher-a2q.1.1). The first names the directory that is missing, as fisher
read it after the whitespace collapse, also when the value names others;
the second names the value. They say "table", not "tablebase file", because the
glossary keeps "file" for the board (see the proposed **Tablebase** entry).

A third text is proposed for fisher-wkh.3 and fisher-wkh.5, for a table that
fails a structural check (D135): a truncated table, a bad magic number, or a
size or layout that does not match the header. No session here stages it,
because when it is written depends on when the reader checks a table. For
the bad-magic copy, for example:

```text
info string tablebase failed: test-data/syzygy/broken/wdl-bad-magic/KRvKN.rtbw has a bad magic number; exiting
```

and for a truncated one, `... KRvKN.rtbz has the wrong size; exiting`. No
text is proposed for a checksum: fisher verifies none (D135).

### Choices made here

The owner reads these at merge.

- **An empty value** (`no-value.uci`) turns the tables off, as Stockfish
  does. D129 names only `<empty>`. For Hash, an empty value ends fisher
  (D102), but an empty string is a valid value of a string option.
- **A path during a search** is rejected whatever its value, so a path that
  would end fisher when idle does not end it during a search: the order
  fisher-a2q.1.1 chose for Hash.
- **`tbhits` goes after `nps`** and before `time`, where Stockfish writes it
  (`hashfull` comes between them in Stockfish, and fisher writes none).
- **A value naming the same directory twice, or a table found in two
  directories**, counts each table once, as Stockfish's `TBTables::add`
  does. No session stages it.

## Claims

The rows of fisher-wkh's claims table this staging supplies:

| Claim | Proved wrong by | Expected value from | Files |
|---|---|---|---|
| fisher's reader gives the WDL and DTZ of every 3 and 4 piece position it is asked about | On the published suites and on random reachable positions, a result differs | Independent implementations: python-chess and shakmaty-syzygy, staged | `published-3-4.tsv`, `random-3.tsv`, `random-4.tsv`; tables in `test-data/syzygy/` |
| The same holds for 5 pieces | Same, on 5-piece positions, in the weekly published suite | Same | `published-5.tsv`, `random-5.tsv`; tables from `scripts/fetch-syzygy` |
| The same holds for 6 and 7 pieces at the published positions | A result differs at one of them | The published suites | `published-6-7.tsv`; tables from `scripts/fetch-syzygy` |
| A missing, truncated or structurally corrupt file is reported, never read as a result (D135: a bad magic number, or a size or layout that does not match the header) | A probe on a truncated or bad-magic copy returns a result, or panics | Invariant | `test-data/syzygy/broken/` (four structural copies), `broken.tsv`; `missing-directory.uci`, `one-missing-directory.uci`, `empty-directory.uci` |
| A byte flipped inside a compressed block is not detected (D135) | — (a recorded limit, not a check) | Both witnesses: WDL 0 for -2, DTZ -15 for -1 | `broken/wdl-flipped-byte/`, `broken/dtz-flipped-byte/`, `broken.tsv` |
| fisher speaks SyzygyPath as D129 and D130 say | A staged session differs | Stockfish 19's source and D130 | `uci/`, `probes.txt` |

## What the staging does not pin

- **The `;` separator on Windows.** No session runs there.
- **A structurally broken table through UCI.** When fisher ends depends on
  when the reader checks the table (at the path, or at the first probe),
  which is fisher-wkh.3's choice.
- **A flipped byte inside a compressed block.** D135: undetected. The two
  flipped copies record what the witnesses read, not what fisher must
  catch.
- **Scores, choices and `tbhits` above 0.** fisher-wkh.4's, in
  [`search/`](search/README.md).
- **The rounding of DTZ.** Both witnesses give the stored value; neither
  file says which rows are rounded.

## Activation

1. **fisher-wkh.3, the reader.** In the tests of `tablebase`:
   - Probe every row of `published-3-4.tsv`, `random-3.tsv` and
     `random-4.tsv` with the tables of `test-data/syzygy/` and compare the
     WDL and DTZ.
   - Probe `published-5.tsv`, `random-5.tsv` and `published-6-7.tsv` in an
     ignored test that the weekly published suite runs, with
     `test-data/syzygy` and the directory `scripts/fetch-syzygy` fills
     (`$RUNNER_TEMP/syzygy-download` in the workflow). Add it to
     `scripts/check-published-suite`.
   - Open each directory under `test-data/syzygy/broken/` alone and probe
     the position of `broken.tsv`, WDL and DTZ, and compare with its
     `required` column. `error`: the probe gives an error, never a result
     and never a panic (the truncated and bad-magic copies, and the DTZ
     probe beside a broken WDL table). `-2 or error`: the WDL probe beside
     a broken DTZ table. `not detected (D135)`: the flipped copies; nothing
     is required, and no test may claim fisher detects them. Each
     directory holds the other table of the pair intact, so a DTZ error
     there comes from the broken table, not from a missing one.
   - Test the one-ply DTZ fallback on the rows whose `dtz-probe` is
     `one-ply`: there the root's DTZ table stores only the other side to
     move. `dtz-table` alone is file metadata and does not select them.
   - Check that `test-data/syzygy` holds 35 WDL and 35 DTZ tables up to 4
     pieces, and `test-data/syzygy:test-data/syzygy/five pieces` 36 and 36
     up to 5.
2. **fisher-a2q.7, the option.**
   - Move the twelve sessions unchanged into `expectations/uci/syzygy/`,
     except `handshake.uci` and `option-line-after-value.uci`, which replace
     `uci/multipv/handshake.uci` and `uci/pondering/option-line-after-value.uci`.
     Register the others as `syzygy/<name>`.
   - Start fisher with the repository root as its working directory for
     these sessions; today the runner inherits `crates/fisher`.
   - Give the searched spelling an optional `tbhits N` slot between `nps`
     and `time` (`tbhits.uci`), in the runner and in the allowance pattern
     of [`expectations/README.md`](../README.md#searched-moves).
   - Add the SyzygyPath line to the session checker,
     `crates/uci/tests/support/session_rules.rs` (a protected path), and to
     the literal handshake tests in `crates/uci/tests/session.rs`.
   - Leave the rest of this directory here, and update the links in this
     README and in [`expectations/README.md`](../README.md).

## Producing the files again

From this directory, with the tables of
[`test-data/syzygy/`](../../test-data/syzygy/README.md). The download and
`random` take most of the time, about 9 minutes for `random`:

```sh
python3 -m venv /tmp/syzygy-venv && /tmp/syzygy-venv/bin/pip install chess==1.11.2
cargo build --release --manifest-path shakmaty-probe/Cargo.toml --target-dir /tmp/syzygy-probe
python3 -I ../../scripts/fetch-syzygy /tmp/syzygy-download
curl -sSfLo /tmp/endgame.epd https://raw.githubusercontent.com/niklasf/python-chess/v1.11.2/data/endgame.epd
curl -sSfL https://static.crates.io/crates/shakmaty-syzygy/shakmaty-syzygy-0.28.1.crate | tar -xzO shakmaty-syzygy-0.28.1/tests/chess.csv > /tmp/chess.csv
P=/tmp/syzygy-probe/release/shakmaty-probe
/tmp/syzygy-venv/bin/python -I syzygy.py published $P /tmp/endgame.epd /tmp/chess.csv ../../test-data/syzygy /tmp/syzygy-download
/tmp/syzygy-venv/bin/python -I syzygy.py random $P ../../test-data/syzygy /tmp/syzygy-download
/tmp/syzygy-venv/bin/python -I syzygy.py broken $P
/tmp/syzygy-venv/bin/python -I syzygy.py replay
```

`replay` needs neither the tables nor the probe: it checks that every
random row is what its game gives.

`syzygy.py needed` needs a directory with the 5-piece set alone, and the
directory of candidate tables; see its docstring.

If a staged value looks wrong, the implementer stops and says why. Nobody
edits these files to make a test pass.

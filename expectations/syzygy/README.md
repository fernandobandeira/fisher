# Expected values for the Syzygy tablebases

Staged on 2026-11-30 by fisher-wkh.1, by an author who implements none of
fisher-wkh's other slices (fisher-r6y D134). No test reads these files until
fisher-wkh.3 (the reader), fisher-wkh.4 (the reference) and fisher-a2q.7
(the option) take them up. See [Activation](#activation).

fisher-wkh makes fisher read the Syzygy tables. These files hold what two
independent readers say the tables give, over the published suites and
random positions; three broken tables and the result each must give; and
the sessions for the SyzygyPath option. The tables are in
[`test-data/syzygy/`](../../test-data/syzygy/README.md).

| File | What it holds |
|---|---|
| [`published-3-4.tsv`](published-3-4.tsv) | The 400 positions of the two published suites with 3 or 4 pieces (200 from each), with their WDL and DTZ. |
| [`published-5.tsv`](published-5.tsv) | The 11 with 5 pieces. |
| [`published-6-7.tsv`](published-6-7.tsv) | The 5 with 6 or 7 pieces. |
| [`random-3.tsv`](random-3.tsv), [`random-4.tsv`](random-4.tsv), [`random-5.tsv`](random-5.tsv) | Random legal positions with 3, 4 and 5 pieces, with their WDL and DTZ: 1,100, 1,200 and 1,250. |
| [`broken.tsv`](broken.tsv) | The three broken copies of `KRvKN.rtbw` in `test-data/syzygy/broken/`, and what each witness gives on them. |
| [`uci/`](uci/) | Eleven SyzygyPath sessions. See [The sessions](#the-sessions). |
| [`probes.txt`](probes.txt) | What Stockfish 19 did with the same commands. |
| [`syzygy.py`](syzygy.py) | The script that wrote every file above but the sessions, the probes and this README. |
| [`shakmaty-probe/`](shakmaty-probe/) | A program outside fisher's workspace that probes the tables with shakmaty-syzygy. |

## The columns

Each `.tsv` starts with comment lines (`#`) that give its sources and date,
then a header line, then one position per line, split at tabs.

| Column | Meaning |
|---|---|
| `id` | `endgame.epd:N` or `chess.csv:N` for line N of a published suite; `random-P:N` for the Nth random position with P pieces. |
| `fen` | The full six-field FEN, written by python-chess: no castling right, a halfmove clock of 0 and a fullmove number of 1. The en passant square is written only when an en passant capture is legal. |
| `side` | The side to move, `w` or `b`. It is also the FEN's second field. |
| `wdl` | 2 win, 1 cursed win, 0 draw, -1 blessed loss, -2 loss, for the side to move, as if the halfmove clock were 0. |
| `dtz` | The DTZ, signed for the side to move, with the rounding the tables store (see [The witnesses](#the-witnesses)). |
| `published-wdl`, `published-dtz` | The values the suite itself gives (`wdl` and `dtz` in `endgame.epd`; the second and third columns of `chess.csv`). |
| `kind` | How a random position was chosen: `random`, `checkmate`, `stalemate`, `en-passant`, `en-passant-matters`, `cursed-win` or `blessed-loss` (see [Random positions](#random-positions)). |
| `dtz-table` | `this` when the DTZ table of the position's pieces holds its side to move, `other` when it holds only the other side to move, `both` when the two sides have the same pieces. |

`dtz-table` is a label, not an expected value: it says which rows exercise
a DTZ probe that has to play one ply because the table does not hold the
side to move. It is read from the DTZ table's header with python-chess's
own reader (`DtzTable._probe_dtz_table` returning `-1`).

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

`syzygy.py random` draws, for each piece count, with the seed 20261130 plus
the count:

- **1,000 `random` positions**, the side to move alternating White and
  Black. Each picks a table of that piece count at random, which color
  holds its first side at random, and squares at random (no pawn on the
  first or last rank), until python-chess's `Board.is_valid` accepts the
  position. That rejects, among others, kings next to each other and the
  side not to move in check.
- **50 `checkmate` and 50 `stalemate` positions**, drawn the same way until
  the side to move is checkmated or stalemated, alternating colors.
- **100 en passant positions**, with 4 and 5 pieces only (3 pieces cannot
  hold a pawn of each color). A pawn has just made a two-square move next
  to a pawn of the other color, and python-chess's `has_legal_en_passant`
  is true. At least 50 are `en-passant-matters`: python-chess gives a
  different WDL or DTZ for the same position without the en passant square,
  so a reader that ignores the capture fails them. The rest are drawn
  without that condition and labelled `en-passant-matters` or `en-passant`
  by the same test.
- **25 `cursed-win` and 25 `blessed-loss` positions**, with 5 pieces only,
  drawn as the `random` ones until python-chess's WDL is 1 or -1. No table
  of 3 or 4 pieces gives either result, and the random draw met only four
  in 1,000 five-piece positions, while D128 scores them apart from a win
  and a loss.

No FEN appears twice in a file. The counts:

| File | random | checkmate | stalemate | en passant (matters) | cursed win, blessed loss | White, Black to move | `dtz-table` this, other, both |
|---|---|---|---|---|---|---|---|
| `random-3.tsv` | 1,000 | 50 | 50 | none | none | 550, 550 | 459, 641, 0 |
| `random-4.tsv` | 1,000 | 50 | 50 | 100 (61) | none | 600, 600 | 417, 599, 184 |
| `random-5.tsv` | 1,000 | 50 | 50 | 100 (59) | 28, 26 | 626, 624 | 471, 779, 0 |

A position the random draw makes need not be reachable from the starting
position: it is a legal position under the rules python-chess checks, which
is what the tables hold.

The cursed win and blessed loss column counts every row whose WDL is 1 or
-1: the 25 chosen for each, and three cursed wins and one blessed loss the
`random` draw met.
`published-5.tsv` holds one more blessed loss. No file with 3 or 4 pieces
holds either.

## The broken copies

[`broken.tsv`](broken.tsv) records the three copies of
`test-data/syzygy/KRvKN.rtbw` under `test-data/syzygy/broken/`, the position
probed, and each witness's answer. [`test-data/syzygy/README.md`](../../test-data/syzygy/README.md#the-broken-copies)
says what each copy changes and what each must give: an error, never a
result and never a panic. The flipped byte is read as a draw by both
witnesses where the intact table says loss, so only the table's own
checksum can tell; fisher-wkh.3 has to check it.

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
| [`no-value.uci`](uci/no-value.uci) | An empty value, or no `value` token, does the same, as in Stockfish. |
| [`two-directories.uci`](uci/two-directories.uci) | `test-data/syzygy:test-data/syzygy/five pieces` gives 36 and 36, up to 5-man. |
| [`whitespace.uci`](uci/whitespace.uci) | Leading, trailing and inner runs of spaces and tabs collapse as Stockfish's do; the second directory is found only after the collapse. |
| [`missing-directory.uci`](uci/missing-directory.uci) | A directory that does not exist ends fisher (D130). |
| [`empty-directory.uci`](uci/empty-directory.uci) | A directory with no table ends fisher (D130). |
| [`during-search.uci`](uci/during-search.uci) | SyzygyPath during `go infinite` is rejected under D46, for a good path and a missing one, and no table is loaded after `stop`. |
| [`tbhits.uci`](uci/tbhits.uci) | No `tbhits` without a path; `tbhits 0` after `nps` with one; none again after `<empty>`. |

Sessions in which the search uses the tables, for scores and choices, are
fisher-wkh.4's, not these.

### The texts fisher ends with

D130 leaves the texts to the owner, who reads them at merge. Proposed:

| When | Info string |
|---|---|
| A directory in the value does not exist, or is not a directory | `info string setoption failed: SyzygyPath test-data/syzygy/missing is not a directory; exiting` |
| The directories hold no table | `info string setoption failed: SyzygyPath test-data/syzygy/empty holds no table; exiting` |

They keep the form of the Hash texts (`setoption failed: ...; exiting`,
fisher-a2q.1.1). Each names the value as fisher read it, after the
whitespace collapse. They say "table", not "tablebase file", because the
glossary keeps "file" for the board (see the proposed **Tablebase** entry).

A third text is proposed for fisher-wkh.3 and fisher-wkh.5, for a table that
fails its check when it is read. No session here stages it, because when it
is written depends on when the reader checks a table:

```text
info string tablebase failed: test-data/syzygy/broken/flipped-byte/KRvKN.rtbw does not match its checksum; exiting
```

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
| A missing, truncated or corrupt file is reported, never read as a result | A probe on a broken copy returns a result, or panics | Invariant | `test-data/syzygy/broken/`, `broken.tsv`; `missing-directory.uci`, `empty-directory.uci` |
| fisher speaks SyzygyPath as D129 and D130 say | A staged session differs | Stockfish 19's source and D130 | `uci/`, `probes.txt` |

## What the staging does not pin

- **A value with one missing directory among others.** D130 says a path
  "that names no directory" ends fisher; whether one missing directory
  among several found ones does is open. No session sends one.
- **The `;` separator on Windows.** No session runs there.
- **A corrupt table through UCI.** When fisher ends depends on when the
  reader checks the table (at the path, or at the first probe), which is
  fisher-wkh.3's choice.
- **Scores, choices and `tbhits` above 0.** fisher-wkh.4's.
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
     the position of `broken.tsv`, WDL and DTZ: each must give an error.
   - Check that `test-data/syzygy` holds 35 WDL and 35 DTZ tables up to 4
     pieces, and `test-data/syzygy:test-data/syzygy/five pieces` 36 and 36
     up to 5.
2. **fisher-a2q.7, the option.**
   - Move the eleven sessions unchanged into `expectations/uci/syzygy/`,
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
[`test-data/syzygy/`](../../test-data/syzygy/README.md) (a few minutes, most
of it the download):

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
```

`syzygy.py needed` needs a directory with the 5-piece set alone, and the
directory of candidate tables; see its docstring.

If a staged value looks wrong, the implementer stops and says why. Nobody
edits these files to make a test pass.

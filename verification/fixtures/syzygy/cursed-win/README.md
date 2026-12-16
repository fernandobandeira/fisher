# The 5-piece pair with a cursed win

Staged on 2026-12-03 for fisher-a2q.10, fisher-a2q.11 and fisher-a2q.12
under fisher-r6y D158, which amends D131: one small 5-piece WDL and DTZ pair
that holds both a cursed win and a blessed loss is committed, so that
`scripts/check`, mutation and coverage reach the code for them. The
expected values that use it are in
[`verification/expectations/syzygy/options/`](../../../expectations/syzygy/options/README.md).

| File | Bytes | Published sha256 |
|---|---|---|
| `KRBvKR.rtbw` | 2,035,280 | `6343cff1ca9d4026aed57ede37ebd29004d11c9d8ec932351b04b4e8018ce8b9` |
| `KRBvKR.rtbz` | 575,440 | `e6ee6691bde20eceedd44b26adab5b3328d9ca758153693775b65d3a51ae11cb` |

Both were downloaded on 2026-12-03 from
<https://tablebase.lichess.ovh/tables/standard/> (`3-4-5-wdl/` and
`3-4-5-dtz/`) and match the server's published
[`sha256`](https://tablebase.lichess.ovh/tables/standard/sha256) list, whose
own sha256 is still
`6dc75697fd9af1e171f45b48ceed5910a913054bf9f48b8c83163232d784a783`, the
value [`../README.md`](../README.md#where-the-tables-come-from) recorded on
2026-11-30. They are the rows of [`../download.tsv`](../download.tsv) of the
same names. Check them from this directory with
`shasum -a 256 -c SHA256SUMS`; `options.py` checks them before it writes
anything. They are redistributable for the reason `../README.md` gives.

## Why this pair

No 3 or 4 piece table holds a cursed win or a blessed loss. The published
statistics of syzygy-tables.info
([`stats.json`](https://syzygy-tables.info/stats.json), sha256
`f5dce72fd30c98d03136b0b05825e992100cac1b9d536d51416168f2fb87fd08`, read on
2026-12-03) count every position of every table by its WDL, for each side
to move: all 35 tables of the committed set have 0 cursed wins and 0
blessed losses for both sides. That agrees with
[`verification/expectations/syzygy/README.md`](../../../expectations/syzygy/README.md),
whose random 3 and 4 piece positions hold neither.

Among the 5-piece tables whose statistics count at least one cursed win and
at least one blessed loss, KRBvKR's pair is the smallest (2,610,720 bytes
together); the next are KQPvKP (3,461,920) and KBNvKN (5,402,592). KRBvKR
has 2,180 cursed wins with White to move and 675 blessed losses with Black
to move.

## The positions

The statistics list one cursed win, the longest:
`8/3B4/8/1R6/5r2/8/3K4/5k2 w - -`, White to move, DTZ 116. Its one move
that keeps the cursed win, d2e3, leaves a blessed loss for Black, DTZ -115.
Both witnesses of D131 give these results, and the result after every root
move of both positions: [`positions.tsv`](../../../expectations/syzygy/options/positions.tsv)
and [`root-moves.tsv`](../../../expectations/syzygy/options/root-moves.tsv).

A `SyzygyPath` of `verification/fixtures/syzygy:verification/fixtures/syzygy/cursed-win` loads 36
WDL and 36 DTZ tables, up to 5 pieces. `verification/fixtures/syzygy` alone still loads
35 and 35: fisher does not read subdirectories, as Stockfish does not.

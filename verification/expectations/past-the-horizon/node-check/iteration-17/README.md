# The node check when losing captures are left out

Staged on 2026-12-17 for fisher-d4k.1.2 (iteration 17), under fisher-r6y
D190, D196 and D198, with `main` at
`9451cc000d6624521a4839b251dd3fcc3e5ae15a`. The author writes no search code,
no reference in Rust and no check in Rust (D192).

Nothing here came from fisher: no crate, no test, no output of a search and no
prototype. The variations come from python-chess 1.11.2 and the exchange rule
staged by fisher-qda.1, and again from a walk that uses neither.

**Nothing reads this directory yet.** The files in the [directory above](../README.md)
are the ones in force until iteration 17 activates these.

Two of the eleven cases change. `promotion-depth-2` goes from 547 variations
to 545, and `last-pawn-depth-3` from 494 to 465. The other nine keep every
row.

| File | What it holds |
|---|---|
| [`cases.tsv`](cases.tsv) | The eleven cases with their new counts. Nine rows equal those above. |
| [`variations/`](variations/) | The two cases that change, whole. |
| [`losing-captures.tsv`](losing-captures.tsv) | Nine groups: a losing capture left out, a quiet move left out at the same position, and a variation that is played. |
| [`changes.tsv`](changes.tsv) | The 40 rows of `variations/` that differ: 31 gone, 9 with another value. |
| [`files.tsv`](files.tsv) | Which directory holds each file of the new corpus, with its digest. |
| [`derive.py`](derive.py) | Writes every file above and `SHA256SUMS`, checks them byte for byte, or puts the corpus together. |
| [`cross-check.py`](cross-check.py) | Walks the eleven cases without python-chess and compares every line. |
| [`reference-count.py`](reference-count.py) | Counts each case with the reference of fisher-esh.2. |
| [`SHA256SUMS`](SHA256SUMS) | The digest of every file above and of the three scripts. |

## The rule

At the horizon and past it, with the side to move **not in check**, plain
minimax plays:

- every capture whose [static exchange value](../../../static-exchange-evaluation/README.md#the-rule)
  is 0 or more, and
- every promotion to a queen that takes nothing.

A capture below 0 is left out, also when it gives check. No exception is
needed for one that promotes or mates, as neither can be below 0
([why](#what-these-cases-cannot-show)). In check every legal move is played,
and inside the depth too. Draws by rule, the second occurrence, checkmate and
stalemate end a variation as before.

## When nothing is played

`variations/` and `cases.tsv` use one value the directory above does not have:

| Value | At the horizon or past it, below the position the variation reaches |
|---|---|
| `every-capture-loses` | Nothing is played. The side to move is not in check and has a legal capture, every legal capture loses, and no promotion to a queen takes nothing. Quiet moves may be legal too. |
| `only-quiet-moves` | Nothing is played. The side to move is not in check, and every legal move is a quiet move. No capture is legal. |
| `checkmate`, `stalemate` | Nothing is played, as no move is legal. |

The first two positions have a legal move, so each scores by standing pat and
neither is a stalemate. All nine positions with `every-capture-loses` have
quiet legal moves. No case here reaches a stalemate. A check that has one
value for both would accept a reference that never looked at the capture.

## What changes

| Case | Before | Now | Gone | Other value | File |
|---|---|---|---|---|---|
| `fortress-depth-4` | 42 | 42 | 0 | 0 | above |
| `fortress-depth-6` | 234 | 234 | 0 | 0 | above |
| `fortress-after-a-return-depth-6` | 219 | 219 | 0 | 0 | above |
| `fortress-black-to-move-depth-3` | 7 | 7 | 0 | 0 | above |
| `promotion-depth-1` | 19 | 19 | 0 | 0 | above |
| `promotion-depth-2` | 547 | 545 | 2 | 1 | here |
| `checkmate-on-the-hundredth-ply-depth-2` | 19 | 19 | 0 | 0 | above |
| `halfmove-clock-of-100-at-the-root-depth-2` | 28 | 28 | 0 | 0 | above |
| `third-occurrence-at-the-root-depth-1` | 169 | 169 | 0 | 0 | above |
| `last-pawn-depth-3` | 494 | 465 | 29 | 8 | here |
| `fortress-black-to-move-depth-5` | 43 | 43 | 0 | 0 | above |

No variation is new. Every one that is gone goes through a losing capture past
the horizon, and each of the nine other values is `moves` turning into
`every-capture-loses`. No deepest ply changes.

### Counted by hand

- **`promotion-depth-2`.** After `b7b8q c8g8` the queen may take the rook on g8
  and is taken by the king: 500 - 900 = -400. The king's reply is the only
  move that follows, so 2 variations go.
- **`last-pawn-depth-3`, the bishop on b2.** After `a1a2 h8g8 a2b3 b2b1q c1b2`
  the queen takes the bishop and the king on b3 takes back: 300 - 900 = -600.
  White's king then has three moves (a4, c4, and taking on b2), so 4
  variations go. The same with the king on h7: 8 in all.
- **`last-pawn-depth-3`, the bishop on c1.** After `a1b1 h8g8 b1c2 b2b1q c2d2`
  the queen takes the bishop and the king takes back: -600. White's king has
  three moves (d3, e2, and taking on c1), so 4 variations go. From d1 it has
  two (e2, and taking on c1), so 3 go. Black's king can stand on g7, g8 or h7:
  (4 + 3) x 3 = 21.
- 8 + 21 = 29.

## `losing-captures.tsv`

One variation per line: the group, the case, `left-out` or `played`, the
variation, the exchange value of its last move (`-` when it takes nothing),
why, and what is played below it (`-` when left out).

The first two lines of a group leave the same position, which has the value
`every-capture-loses`. One is a capture that loses, and one a quiet move. Both
are outside the corpus, each for its own reason. `outside.tsv` above has quiet
moves past the horizon, moves that are not legal, and moves below a draw by
rule or a second occurrence. It has no capture left out for its exchange
value. The third line is a variation that stays, with the same capture after
one other move before it:

| Groups | The third line | What the group tells apart |
|---|---|---|
| `queen-takes-a-defended-rook` | `b7b8r c8g8 b8g8`, 0 | The same capture by a rook is equal and stays. A rule that also leaves out equal captures loses it. |
| `queen-takes-the-bishop-on-b2-*` | `a1a2 h8g7 a2b3 b2b1q c1b2 b1b2`, -600 | The same capture at the same loss, with Black's king on g7 and in check from the bishop. It stays. |
| `queen-takes-the-bishop-on-c1-*` | `... c2c3 b1c1`, 300 | The same capture with White's king on c3, where it cannot take back. It wins and stays. |

There is one group for every losing capture the eleven cases meet past the
horizon out of check. Each of the nine captures gives check, and the king
takes back.

`cross-check.py` judges each group whole. It has to hold one losing capture,
one legal quiet move from the same position and one played capture, in that
order. The played capture takes the same piece on the same squares after
exactly one other move. The two positions may differ only in what the family
says: the piece that takes, the king of the color that takes, or the other
king. The name has to fit the position, and every capture its own walk leaves
out needs exactly one group.

## The files that stay

`files.tsv` lists the eighteen data files of the new corpus. Fourteen are
those of the directory above: nine of `variations/`, and `outside.tsv`,
`same-position.tsv`, `retries.tsv`, `repeats.tsv` and `traces.tsv`.

`derive.py` shows that each is right under the new rule and does not only
compare it. It checks the digests of the directory above, then gives the
variations derived here to that directory's own functions. They judge every
retry, every count of plays and every whole search again, and their text has
to be the bytes already there. So each variation those files name is still
played or still outside for the reason given, and what they say about a
variation played twice stands. The header of a file that stays still
describes the rule without D198. Its rows are the same under both.

## Using the new corpus

`files.tsv` gives each path, the word `retained` (read it in the directory
above) or `successor` (read it here), and the digest. A check can read both
directories by that list. To have the corpus in one new directory:

```sh
uv run --no-project --with chess==1.11.2 python -I -B \
  verification/expectations/past-the-horizon/node-check/iteration-17/derive.py \
  --assemble <new directory>
```

It checks the digest of each file just before it writes that file, so a
failure can leave part of the corpus there. To activate:

1. Run the three commands under [Reproducing](#reproducing) and
   `shasum -a 256 -c SHA256SUMS`, here and in the directory above.
2. Read `cases.tsv` and the two files of `variations/` here, and the other
   nine above. Copy nothing and edit nothing.
3. Give the check a value of its own for `every-capture-loses`. The check at
   `9451cc00` refuses a value it does not know.
4. Read `losing-captures.tsv`: a `left-out` variation is not in the corpus, a
   `played` one is, the first two lines of a group leave a position whose
   value is `every-capture-loses`, and the last move of each has the stated
   exchange value and reason.
5. Keep `outside.tsv`, `same-position.tsv`, `retries.tsv`, `repeats.tsv` and
   `traces.tsv` read from above.
6. Show the check failing with the old rule on this corpus, and with the new
   rule on the old one. A search that leaves moves out passes the first
   condition of D190 on the old corpus, as it plays a part of it. Only the
   comparison of every staged variation with the reference shows that
   difference.

Whether the files above are then removed or kept is not decided here.

## Reproducing

From the repository root:

```sh
corpus=verification/expectations/past-the-horizon/node-check/iteration-17
uv run --no-project --with chess==1.11.2 python -I -B "$corpus/derive.py" --check
python3 -I -B "$corpus/cross-check.py"
uv run --no-project --with chess==1.11.2 python -I -B "$corpus/reference-count.py"
```

The first prints a line per case and `7 files are as derived`. The other two
print lines that each start with `same`. Run on 2026-12-17 with uv 0.13.5 on
macOS arm64: `derive.py` under CPython 3.15.1 and 3.9, with the same bytes,
`cross-check.py` under CPython 3.9.6, and `reference-count.py` under 3.15.1.

The numbers come three ways:

1. **`derive.py`** walks each case on python-chess and asks
   `static-exchange-evaluation/exchange.py` for the value of a capture.
2. **`cross-check.py`** has its own board, legal moves, draws and exchange
   value, and imports only the standard library. It first finds all 105
   exchange values staged by fisher-qda.1, and the moves at the four positions
   of `eligible.tsv`. It then compares every variation, what follows it, every
   field of `cases.tsv` and every field of `losing-captures.tsv`.
3. **`reference-count.py`** uses the reference of fisher-esh.2, with losing
   captures taken out of its group. It compares the number of nodes and the
   deepest ply.

What each compares differs. `derive.py` alone checks digests, `files.tsv`,
`changes.tsv` and `SHA256SUMS`, and it compares whole files byte for byte.
`cross-check.py` compares rows. From `files.tsv` it takes only which directory
to read, and it does not read the digests there or `changes.tsv`.
`reference-count.py` reads two numbers of each case.

One author wrote all three, so a wrong reading of the rule could be in each.

| Input at `9451cc00`, below `verification/expectations/` | SHA-256 |
|---|---|
| `static-exchange-evaluation/exchange.py` | `3a40b90fd854a90630603f11185f9c28decab82d36f20bc9c9ccb57b717fc996` |
| `past-the-horizon/node-check/derive.py` | `b5e453caf55371098eb752b3a40ded2c1b623dfdd93fafed67a7b2f86400fb1a` |
| `past-the-horizon/node-check/SHA256SUMS` | `0760a7d3fa892532102a9528ed47c3b2fa6139c1559738e1b3c786298041ab0c` |

`derive.py` refuses other bytes for these three.

## What these cases cannot show

- **A losing capture left out inside the depth.** No case has a losing capture
  there, so a reference with that fault passes all eleven.
- **A losing capture beside a move that stays.** At each of the nine positions
  the losing capture is the only capture. A reference that plays nothing as
  soon as one capture loses passes all eleven.
- **A stalemate.** No case reaches one.

Three kinds of capture are never below 0 by D196, so no case could have one
left out:

- **A capture that promotes.** It gains the piece taken and the piece promoted
  to, less the pawn. The other color can win at most the promoted piece: it
  has no pawn that promotes on that rank, and the first color may stop after
  that. So the value is at least the piece taken less 100, and no piece is
  worth less than 100.
- **A capture that mates.** Nothing can take back, so the value is the whole
  gain.
- **En passant.** The [rule](../../../static-exchange-evaluation/README.md#the-rule)
  shows that its value is from 0 to 100.

The positions `inside-the-depth` and `quiescence-search` of
[`eligible.tsv`](../../../static-exchange-evaluation/eligible.tsv) show the
first two faults. `cross-check.py` fails on either fault there. A check of
iteration 17 needs those positions, or others like them, beside this corpus.

Also not here: no score, no total of a real search, no order of moves, and no
Syzygy table. The scores of iteration 17 are staged by fisher-d4k.1.1.

# Static exchange evaluation

Staged on 2026-12-16 by fisher-qda.1 for iteration 16 (fisher-qda), under
fisher-r6y D196, before any code that has to meet it. The author implements
nothing in iteration 16 and wrote no test for it. No value here came from
fisher. The base is `42546770c34e9bddeb78d8f864170f8377eddfa8`.

| File | What it holds | Where its values come from |
|---|---|---|
| [`chosen.tsv`](chosen.tsv) | 42 captures, one or more for each hard case | Counted by hand, and worked out again by `exchange.py` |
| [`published.tsv`](published.tsv) | 51 captures | Leorik's `see.epd`, and worked out again by `exchange.py` |
| [`alone.tsv`](alone.tsv) | Three positions where a losing capture alone reaches the score | The Python reference of [`../past-the-horizon`](../past-the-horizon/README.md) |
| [`eligible.tsv`](eligible.tsv) | Four positions with every move the search must try there | python-chess's legal moves and the same reference |
| [`exchange.py`](exchange.py) | The rule below, on python-chess 1.11.2 | Written for this ticket |
| [`derive.py`](derive.py) | Writes the four value files | Written for this ticket |
| [`LICENSE.leorik`](LICENSE.leorik) | The license of `see.epd` | Leorik |

## Reproduce

From this directory, with python-chess 1.11.2 (Python 3.9.6 here):

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I -B derive.py --check
venv/bin/python -I -B exchange.py '7k/8/4p3/3r4/8/8/8/3Q3K w - - 0 1' d1d5
```

To compare `published.tsv` with the file it came from:

```sh
curl -fsSLO https://raw.githubusercontent.com/lithander/Leorik/1768b138531261dc65c378f909085d5c49bc056c/Leorik.Test/see.epd
venv/bin/python -I -B derive.py --published see.epd
```

## The rule

The value of a capture is the material its color gains or loses on the
destination square, in centipawns.

1. **The first capture is made.** It has to be legal. Its color may not
   decline it, so a value can be negative.
2. **Then the colors alternate on that square.** The color to move next may
   stop, or take there. It does what leaves it more material.
3. **The least valuable piece takes.** Pawn 100, knight 300, bishop 300,
   rook 500, queen 900. The king takes last.
4. **Only legal moves take**, each judged in the position the captures before
   it have led to. A pinned piece may take along the pin. A pin ends when the
   pinning piece leaves the line. A king may take only on a square the other
   color does not attack, and a pinned piece still attacks.
5. **A revealed piece joins**, of either color, whichever piece moved out of
   its way.
6. **Equal pieces:** the one whose origin comes first in a1, b1, to h1, a2,
   to h8 takes. The order is the same for both colors, so exchanging the
   colors of a position can change which piece takes.
7. **Promotion.** A first capture that promotes gains the piece taken, plus
   the piece promoted to, less the pawn. That piece is what the other color
   can take. A pawn that takes back onto the last rank promotes to a queen,
   counted the same way. It still counts as a pawn when the least valuable
   piece is chosen.
8. **En passant.** The first capture takes a pawn from its own square and
   leaves its own pawn on the destination square. Both vacated squares can
   reveal a piece.

A value above 0 is `winning`, 0 is `equal` and below 0 is `losing`.

To count a capture by hand, write down what each capture takes when neither
color stops. Go from the last capture back: what a recapture is worth is what
it takes less what the next one is worth, and at least 0, because its color
may stop. The value is what the first capture takes less what the first
recapture is worth, and that may be below 0.

**An en passant capture never loses.** It gains 100 and leaves a pawn on the
third or sixth rank. The other color can win at most that pawn, 100, before
it would have to be taken in turn. The value is therefore from 0 to 100. The
rows have a winning and an equal one.

**A promotion that takes no piece has no value here.** The rule is for
captures. A promotion to a queen stays eligible in quiescence search, as
today.

## chosen.tsv and published.tsv

Fields, separated by tabs: name, FEN, capture as a UCI move, value, class,
and the captures in order when neither color stops. Skip blank lines and
lines starting with `#`. In `chosen.tsv` the comment above a row gives the
case it reaches and the count by hand.

A check compares the value. The class is its sign. The last field helps to
find a fault and asks nothing of the search: both colors may stop before it
ends.

| Hard case | Rows of `chosen.tsv` |
|---|---|
| Winning, equal, losing | `undefended-knight`, `bishop-for-bishop`, `queen-for-rook` |
| The first capture is made although it loses | `queen-for-pawn` |
| Each color stops | `other-color-stops`, `capturing-color-stops` |
| The least valuable piece takes | `least-valuable-takes` |
| A revealed piece | `own-bishop-revealed`, `other-rook-revealed`, `other-bishop-revealed` |
| A pinned piece cannot take, or takes along the pin | `pinned-knight-cannot-take`, `pinned-rook-takes-along-the-pin` |
| A pin ends, or a check appears, during the exchange | `pinning-queen-leaves-the-pin`, `check-uncovered` |
| The king may take, or may not | `king-takes-back`, `king-takes-first`, `king-may-not-take` and the two rows named after it |
| The king takes last | `king-takes-last` |
| En passant, winning and equal | `en-passant-wins-a-pawn`, `en-passant-taken-back`, `en-passant-by-black` |
| En passant reveals a piece | `en-passant-reveals-own-rook`, `en-passant-reveals-own-bishop`, `en-passant-reveals-other-rook`, `black-en-passant-reveals-rook` |
| The four promotions | `promotes-to-a-queen`, `-rook`, `-bishop`, `-knight` |
| The piece promoted to is taken back | `promoted-queen-taken-back`, `promoted-rook-taken-back`, `promoted-bishop-taken-back`, `promoted-knight-taken-back` |
| A pawn takes back onto the last rank | `pawn-promotes-taking-back`, `pawn-promotes-and-is-taken` |
| Equal pieces, where the choice changes the value | `equal-bishops-lower-rank-first`, `equal-bishops-same-rank`, `bishop-before-knight`, `knight-before-bishop` |

The last two cases differ only in where White's knight stands. After
`c7d5`, the bishop on c4 takes before a knight on f4. That opens the
diagonal from b3 for Black's bishop, so Black keeps the pawn's value of
100. A knight on c3 takes before the bishop on c4. The diagonal stays
blocked and Black loses 200. Always preferring either piece fails one case.

### The published rows

`published.tsv` takes the position, the capture and the value from
[`see.epd`](https://github.com/lithander/Leorik/blob/1768b138531261dc65c378f909085d5c49bc056c/Leorik.Test/see.epd)
at `1768b138531261dc65c378f909085d5c49bc056c`, read on 2026-12-16. Its
SHA-256 is
`24ea7758a41ec8cb3feeb6f9a1a4a5cce652f6e9c09ad00090466de81ba96ec6`. A row's
name ends with its line number there. The file has four FEN fields, so the
clocks `0 1` were added, and its moves are written as UCI moves. Its comments
were not copied.

Leorik had no license for its code at that commit. It took the MIT License in
`248dbdbeb0a4564a436835fa83c48b66b72618c9`, where `see.epd` has the same
SHA-256.

Leorik uses the same piece values and lets either color stop. It lets a
pinned piece take, and a pawn that would promote takes back after the rooks.
Its [choice of piece](https://github.com/lithander/Leorik/blob/1768b138531261dc65c378f909085d5c49bc056c/Leorik.Core/Evaluation/StaticExchange.cs#L142-L308)
also puts knights before bishops and tries the pawn on the higher file first.
On lines 29 and 30 Leorik takes back with the knight on d7 before the bishop
on f6. On line 70 it promotes the pawn on e7 before the pawn on c7.
The rule above chooses the other piece first in all three cases. The
values agree, so the rows stay. The last field records the captures
that `exchange.py` derives.

Of the 74 lines, 51 are used and 23 are left out.

| Line | Why it is left out |
|---|---|
| 7 to 14, 50 to 60, 74 | The first move takes no piece, so the rule gives it no value |
| 19 | The published 0 has the pawn on f6 take on e5. The queen on h4 pins it to the king on e7. By the rule the value is 100 |
| 71 | The published 0 has the bishop on g4 take back before the pawn on c2, which would promote. By the rule the pawn takes first and the value is -800 |
| 72 | `Nxd1` names two legal captures, from c3 and from e3. By the rule both are worth the published -800 |

On line 1 Leorik also lets the queen on g5 take, which the rook on g4 pins to
the king on g8. Taking would lose the queen, so Black stops there by either
rule and the value is the same.

## alone.tsv

Each row names a losing capture that alone reaches the reference score.
Leaving it out changes the score of the root.

Fields: name, root FEN, depth, the moves from the root to the position where
the capture is tried (`-` for the root itself), the losing capture, its
value, the root's score, and the root's score with that capture left out in
that position. Scores are in UCI form, for the root's side to move.

In all three, the rook takes the pawn on e5, which the pawn on d6 defends. It
loses 400 on e5. But the pawn on d6 stands between the queens: if it takes the
rook, the white queen takes the black one. So Black does not take back, and
White has won a pawn. The three rows try the capture in quiescence search, one
ply below the root with one ply of depth left, and at the root.

## eligible.tsv

Each row is one move that the search must try in one position. Together, the
rows with the same name are every such move, and no other move is tried
there. Their order means nothing.

Fields: name, root FEN, depth, the moves from the root to the position, the
root's score, the move, its class and its value (`-` for a move that takes no
piece), and the root's score with that move alone left out in that position.

| Name | The position | The moves |
|---|---|---|
| `quiescence-search` | Quiescence search, not in check | Every capture and every promotion to a queen |
| `quiescence-search-in-check` | Quiescence search, in check | Every legal move |
| `inside-the-depth` | One ply of depth left | Every legal move |
| `two-captures-in-check` | Quiescence search, in check, with a winning and a losing capture | Every legal move |

The last position comes from review of fisher-qda.2 at `93e5d45d`.
It adds a black pawn on a7 to `quiescence-search-in-check`. Black still
has only `a2b4`. White can take the pawn with the king for 100, take the
knight with the queen and lose the queen to the king for a net loss of
600, or play `a6b7`. Ordering by the piece taken puts the knight first.
The original position has only one capture, so it cannot show whether
the search puts a losing capture before a winning one in check.

In each, leaving out the losing capture leaves the root's score as it was. A
check of the score cannot see that it is missing. A check of the moves played
can.

**No cutoff may end these positions.** The root has one legal move, so the
position below it is searched with the root's bounds. This holds for one
search at the depth given, with all of these:

- a table of no entries, and nothing remembered from an earlier search
- no bounds narrowed around a previous score
- `MultiPV` at 1, every root move eligible and no tablebase
- no earlier positions

Under a cutoff the search may leave moves unplayed, and these rows say
nothing about that.

## Checks in search

The active tests in
[`static_exchange_evaluation.rs`](../../../crates/search/src/tests/static_exchange_evaluation.rs)
compare all seven root scores with the staged scores and with plain minimax
that looks past the horizon. The eligible-move check uses a single search
at the stated depth and verifies the bounds and outcome at the position
reached by the given path. It compares every recorded move there with the
staged list, including how many times each move was played. The four lists
contain 25 moves in total.

The staged originals are in
[`crates/search/tests/staged/static_exchange_evaluation/`](../../../crates/search/tests/staged/static_exchange_evaluation/).
The active search tests use copies of `value.rs` and `inside.rs` under
`crates/search/src/tests/static_exchange_evaluation/`. The `quiescence.rs`
check is staged for fisher-qda.4. Verify the digests below before activation. Copy each
selected file unchanged to `crates/search/src/tests/static_exchange_evaluation/`
and declare its module in `static_exchange_evaluation.rs`. Compare the file
with its staged form byte for byte.

The [staged `within_class.rs`](../../../crates/search/tests/staged/static_exchange_evaluation/within_class.rs)
is copied unchanged to [`crates/search/src/tests/within_class.rs`](../../../crates/search/src/tests/within_class.rs)
and registered in `crates/search/src/tests.rs`. It checks the order within
capture classes and the placement of queen promotions that take nothing
inside the depth and at the root.

| Module | When to activate | What it reads |
|---|---|---|
| `value` | With the first caller of the calculation | All 105 capture values across the 42 chosen rows, 51 published rows and 12 captures in the search cases |
| `inside` | With the order inside the depth (fisher-qda.3) | The staged capture classes, reference score at the eligible site, and score reached only by a losing capture |
| `quiescence` | With the order in quiescence search (fisher-qda.4) | The staged capture classes and eligible moves at all three quiescence sites, including both in-check cases |

For `value`, add a test-private `exchange_value(&Position, Move) -> i32`
adapter in the parent test module that calls the candidate's calculation.
The two ordering modules use the existing search and observer and can be
registered independently. Evidence from the candidate, including the
deliberate failures it must show, belongs on its ticket.

For fisher-qda.4, also keep the retained capture order only in check in a
disposable copy. The order check must reject the losing capture before the
winning capture at `two-captures-in-check` while the score and eligible
moves still agree.

### Compare the other search phase with the retained parent

In disposable checkouts of the candidate and its immediate retained parent,
add the same temporary test to `static_exchange_evaluation.rs`. For each
site from `eligible()` and `alone()`, print the source table, site name,
path and the UCI moves returned by `observed_moves(site)` in play order.
The path length and the staged depth identify the phase. Use the same
one-depth search conditions as the eligible-move check. Diff the printed
lines for quiescence search on fisher-qda.3 and for the search inside the
depth, including the root, on fisher-qda.4. Keep the moves in their
recorded order, including repeats. Record both revisions and the result
on the candidate ticket. The comparison judges each candidate against
its own parent, including when fisher-qda.4 starts after a dropped order.

In each candidate's disposable copy, swap two eligible plays in the
search phase under comparison while keeping their membership. The trace
comparison must detect the swap. Keep the temporary test and fault out of
the candidate commit.

## What these files do not settle

- **The order of the moves.** No row says which move is tried first. The
  ticket that adds an order stages or cites its own expected order.
- **Whether an order is worth its cost.** D64 judges each on its own run. The
  files stay if neither order is kept.
- **How the search finds a value.** `exchange.py` plays the captures on a
  board. The search need not.

## Broken copies

On 2026-12-16 the rule was broken one part at a time in copies of
`exchange.py`, which are not committed. Every copy gives at least one row of
`chosen.tsv` a different value. The copies, the command and the rows are in a
comment on fisher-qda.1. Further copies recorded in review try a knight
or a bishop first regardless of its square, leave a queen on the square
after every promotion, or leave the white pawn on e4 when Black takes it
en passant. Each changes a value in the rows added in review.

## Digests

### Initial staging at `bc36d726`

These are the original SHA-256 digests at `bc36d726`. Verify a row from
the repository root with `git show bc36d726:<path> | shasum -a 256`.

| Original repository-root path | SHA-256 |
|---|---|
| `expectations/static-exchange-evaluation/derive.py` | `4aabf7f18b85e9c714348d85f364b494dde009a9443dbc52ad93806b3bd576fe` |
| `expectations/static-exchange-evaluation/exchange.py` | `3a40b90fd854a90630603f11185f9c28decab82d36f20bc9c9ccb57b717fc996` |
| `expectations/searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `expectations/piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `expectations/piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |
| `expectations/static-exchange-evaluation/alone.tsv` | `11c9638cb73377edb36a24aa769ef02ad34c47a2aa9a818384fe13761ecb073f` |
| `expectations/static-exchange-evaluation/chosen.tsv` | `ecfc45adbd324bbe3f5fc3bed37ef1b9736d0c49be53b64bdb5d40ef3ecc9482` |
| `expectations/static-exchange-evaluation/eligible.tsv` | `d574f26618cf4983f2a5ec10cb16377dc3d4d37997160b36f33a492c39dfec70` |
| `expectations/static-exchange-evaluation/published.tsv` | `e0d58765903b72e556e209aac2f81a53d29d6ac5cedb367a6f83c300bac41fa0` |
| `expectations/static-exchange-evaluation/LICENSE.leorik` | `4c3aab9fb280b27489f1bea958078776bfbc5c4658b5a2601a0c72aa05059b39` |

### Reviewed revision at `73ce6701`

Verify these paths in the original tree with
`git show 73ce6701:<path> | shasum -a 256`. This revision includes all four
eligible-move positions and the active and staged search checks.

| Original repository-root path | SHA-256 |
|---|---|
| `expectations/static-exchange-evaluation/derive.py` | `8737515b5744e2fbce0c1682ad4a3baceed19b9c1699a3e24b4d1cab015f0b3e` |
| `expectations/static-exchange-evaluation/exchange.py` | `3a40b90fd854a90630603f11185f9c28decab82d36f20bc9c9ccb57b717fc996` |
| `expectations/searchmoves/reference.py` | `cc81ed3aa7942954b5e33e09983a5a9275559dafe9782f1e308a36417ce61699` |
| `expectations/piece-square-tables/pesto.py` | `6cc321a164499b5000692c4d82fd9b0048a4e6bf578e2e2e47c7688f738b9d1a` |
| `expectations/piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |
| `expectations/static-exchange-evaluation/alone.tsv` | `11c9638cb73377edb36a24aa769ef02ad34c47a2aa9a818384fe13761ecb073f` |
| `expectations/static-exchange-evaluation/chosen.tsv` | `ecfc45adbd324bbe3f5fc3bed37ef1b9736d0c49be53b64bdb5d40ef3ecc9482` |
| `expectations/static-exchange-evaluation/eligible.tsv` | `bec3182091aa8e9c49d27090bd7c857a4b5c1c27aa9137115855353e12b9a95c` |
| `expectations/static-exchange-evaluation/published.tsv` | `e0d58765903b72e556e209aac2f81a53d29d6ac5cedb367a6f83c300bac41fa0` |
| `expectations/static-exchange-evaluation/LICENSE.leorik` | `4c3aab9fb280b27489f1bea958078776bfbc5c4658b5a2601a0c72aa05059b39` |
| `crates/search/src/tests/static_exchange_evaluation.rs` | `1ab75b51176b15fa61440204680fac31ebf73491800e659615fca81f55f69061` |
| `crates/search/tests/staged/static_exchange_evaluation/value.rs` | `179148cc832bb370551662d83e712f5343fb69141105f216dfe71110174b5f2f` |
| `crates/search/tests/staged/static_exchange_evaluation/inside.rs` | `e587a9e2d19765b761bcb9785cc0b53079771892e8b467bf318d43caef8bd1bd` |
| `crates/search/tests/staged/static_exchange_evaluation/quiescence.rs` | `96a23f972c7f7039fb4d3f8e8e874e3f62ae1bb808891a70d6f4b1a0dafb3d76` |

### Relocated digests at the preactivation parent `8afc2b59`

These files have path changes relative to `73ce6701`. All other files
in the reviewed table retain their digests at the relocated paths at
`8afc2b59`.

| Repository-root path | SHA-256 |
|---|---|
| `verification/expectations/searchmoves/reference.py` | `938850980faaf1ce9d75d8710fe00afaa5d53d6aeedb838a8c9cc936e00376b8` |
| `verification/expectations/piece-square-tables/pesto.py` | `d2e5d475df26bf245acef4f36d750c8ee472a81ec12f757bed049e54a683a50a` |
| `crates/search/src/tests/static_exchange_evaluation.rs` | `79982dcf99634ac647c69ecfd96047c046f00a27ec68a392b7a42d0a706a6634` |
| `crates/search/tests/staged/static_exchange_evaluation/value.rs` | `6d5ef7d97425acbc60979ca7d94c2844bb68eed205518c2483815ce915f3c727` |

### Digests for fisher-qda.3 activation

The active parent test module below registers the value and inside checks.
The staged and active copies of the within-class check share a digest.

| Repository-root path | SHA-256 |
|---|---|
| Active `crates/search/src/tests/static_exchange_evaluation.rs` | `2b286ced571bcc31c3be45d595c32f71a70c6217a0c60dc69b3efc527e1d6f94` |
| Staged `crates/search/tests/staged/static_exchange_evaluation/within_class.rs` | `47217e06fef0c76d3e7168ce5f559181c682fb8241cbc1cf7e66093b03c4f5dd` |
| Active `crates/search/src/tests/within_class.rs` | `47217e06fef0c76d3e7168ce5f559181c682fb8241cbc1cf7e66093b03c4f5dd` |

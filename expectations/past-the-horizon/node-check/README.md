# The node check by variation

Staged on 2026-12-13 for fisher-3zv7, item 1, under fisher-r6y D190, with
`main` at `5e9aac73`. The author implements neither principal variation
search nor aspiration windows, and writes no check of `search`.

Nothing here came from fisher: no crate, no test, no output of a search and
no prototype. The variations come from python-chess 1.11.2 and the rule in
[`../README.md`](../README.md#the-rule). The verdicts on retries come from
the rule of fisher-2a6, reasoned by hand. No total of a search is staged, and
the count a prototype played on the fortress is not here.

Nothing reads this directory yet. The checks of fisher-3zv7, item 2, are to
read these files as they are.

| File | What it holds |
|---|---|
| [`cases.tsv`](cases.tsv) | The ten cases: a root, its earlier moves, a depth, and how many variations plain minimax plays. |
| [`variations/`](variations/) | One file per case: every variation plain minimax plays, and what is played below it. |
| [`same-position.tsv`](same-position.tsv) | The variations of the fortress at depth 4 that reach one position by different moves. |
| [`outside.tsv`](outside.tsv) | Seventeen variations no case plays, each beside one it does, and why. |
| [`retries.tsv`](retries.tsv) | Twenty-four retries a search might be seen to make, permitted or not. |
| [`repeats.tsv`](repeats.tsv) | Fourteen counts of plays of one variation, permitted or not by the retries above it. |
| [`traces.tsv`](traces.tsv) | Thirteen whole searches of the smallest case, accepted or not. |
| [`derive.py`](derive.py) | Writes every file above and `SHA256SUMS`, or checks them byte for byte. |
| [`cross-check.py`](cross-check.py) | Counts each case again with the reference staged by fisher-esh.2. |
| [`SHA256SUMS`](SHA256SUMS) | The digest of every file above and of both scripts. |

## The rule these serve

D190 replaces the upper end of the node check of the small corpus, for a real
search compared with the reference without cutoffs, by three conditions:

1. Every variation from the root on which the search counts a node is one
   plain minimax plays in that case. `variations/` holds what it plays,
   `outside.tsv` what it does not, and `same-position.tsv` variations that
   must stay apart.
2. Every counted node is a move actually played, and a refused move is not
   charged. `traces.tsv` has both kinds of wrong charge and a refusal.
3. A variation is played again only under a permitted retry. `retries.tsv`
   says which retries the rule permits, and `repeats.tsv` and `traces.tsv`
   which plays they cover.

## The cases

| Case | Depth | Variations | What it reaches |
|---|---|---|---|
| `fortress-depth-4` | 4 | 42 | The prototype case of D190. Fourteen pairs and two triples of variations reach one position. |
| `fortress-depth-6` | 6 | 234 | A second occurrence (D121) at ply 5, with a ply of depth left: 18 variations end there. The root's own return at ply 4 ends nothing. |
| `fortress-after-a-return-depth-6` | 6 | 219 | The same root after `h1g1 a8b8 g1h1 b8a8`. The earlier positions count for a third occurrence (D119, 7 variations, from ply 4) and not for a second (D121, 11 variations). |
| `fortress-black-to-move-depth-3` | 3 | 7 | The smallest tree where a retry can come: one root move, three replies, one reply to each. |
| `promotion-depth-1` | 1 | 19 | All eight promotions of one pawn as root moves, taking and not. |
| `promotion-depth-2` | 2 | 547 | The same promotions past the horizon: to a queen always, to another piece only when it takes. |
| `checkmate-on-the-hundredth-ply-depth-2` | 2 | 19 | A halfmove clock of 100 after every root move but the checkmate: no reply is played. |
| `halfmove-clock-of-100-at-the-root-depth-2` | 2 | 28 | The root is not a draw. Only the capture, which resets the clock, has replies. |
| `third-occurrence-at-the-root-depth-1` | 1 | 169 | `e1d1` makes a third occurrence with the earlier positions, so the capture that would follow past the horizon is not played. |
| `last-pawn-depth-3` | 3 | 494 | Promotions inside the depth and past it, check evasions past the horizon, and 119 variations that end in insufficient material. |

Five cases are cases of the small corpus of `search` as it stands at
`5e9aac73`: the fortress at depths 4 and 6, and the three draws. The other
five are not, and are small enough for the reference without cutoffs.

Two cases use positions made for this directory:

- **`promotion-*`**: `2r4k/1P6/8/8/8/8/8/K7 w - - 0 1`. The pawn on b7 can
  move to b8 or take the rook on c8.
- **`last-pawn-depth-3`**: `7k/8/8/8/8/8/1p6/K1B5 w - - 0 1`. White is in
  check from the pawn. The game is drawn by insufficient material once the
  pawn is taken, or once it takes the bishop and becomes a bishop or a
  knight.

The fortress is the one of `crates/search/src/tests/draws/second_occurrence.rs`:
only the kings can move, and Black has one legal move at every position.

### Counted by hand

Five cases are small enough to count without a tool. `derive.py` and
`cross-check.py` give the same numbers.

- **The fortress at depth 4.** Three root moves by the king (g1, g2, h2),
  Black's one reply to each, then 5, 8 and 5 king moves, and one reply to
  each: 3 + 3 + 18 + 18 = 42. By root move: 12, 18 and 12.
- **The fortress with Black to move at depth 3.** 1 + 3 + 3 = 7.
- **The promotion at depth 1.** Eleven root moves: three by the king, four
  promotions on b8 and four on c8. Past the horizon the rook takes each
  piece on b8 (4). The queen and the rook on c8 give check, and the king
  has two squares against each (4). The bishop and the knight on c8 leave
  insufficient material. 11 + 8 = 19.
- **The checkmate on the hundredth ply.** Fourteen rook moves and five king
  moves. `a1a8` is checkmate, and the other eighteen reach a halfmove clock
  of 100: 19, none with a reply.
- **A halfmove clock of 100 at the root.** Four rook moves, two king moves
  and sixteen queen moves: 22. Only `c1c2` takes, and the black king then
  has six squares: 22 + 6 = 28.

## How the files read

Every file is ASCII with one record per line, ending in a newline. A line
that starts with `#` is a comment. Fields are separated by one tab. A
variation is its moves in UCI form, separated by one space, from the root. A
dash stands for nothing: no earlier moves, the root as a parent, or a value
not seen.

### `cases.tsv`

Name, FEN, the earlier moves from the FEN to the root, depth, the number of
variations, the deepest ply, the number of variations at each ply from ply 1,
the number of different positions reached, and the number of variations for
each thing played below them.

The root is the position after the earlier moves. A position is the pieces
on their squares, the side to move, the castling rights and the en passant
square when a legal en passant capture exists, with no clock, as the position
hash sees it.

### `variations/<case>.tsv`

The variation, then what plain minimax plays below it:

| Value | Below the position the variation reaches |
|---|---|
| `moves` | At least one move is played. |
| `only-quiet-moves` | Nothing: it is at the horizon or past it, the side to move is not in check, and every legal move is a quiet move. |
| `checkmate`, `stalemate` | Nothing: there is no legal move. |
| `third-occurrence`, `halfmove-clock`, `insufficient-material` | Nothing: a draw by rule (D119). |
| `second-occurrence` | Nothing: the position occurred before at a position after the root (D121). |

The file holds every variation, not only the longest: a variation of four
moves comes with the three it extends. Its number of lines is the number of
moves plain minimax plays. The lines are sorted as bytes, and the order says
nothing about a search.

Where two draws apply, the value is the first of the third occurrence, the
halfmove clock, insufficient material and the second occurrence. A checkmate
with a halfmove clock of 100 is a checkmate.

### `same-position.tsv`

The FEN reached, then the variation. Lines with one FEN are together. All
six fields of the FEN are equal within a group, the clocks too.

### `outside.tsv`

The case, the variation, and why plain minimax does not play it:

- `not-a-legal-move`;
- `a-quiet-move-past-the-horizon`: the move is legal, but the side to move
  is at the horizon or past it and not in check, and the move is not a
  capture or a promotion to a queen;
- `below-a-third-occurrence`, `below-a-halfmove-clock-of-100`,
  `below-insufficient-material`, `below-a-second-occurrence`: the move
  follows a position where the variation ended.

`h1g1 a8b8 g1f1 b8a8 f1g1 a8b8` in `fortress-depth-6` reaches a position that
`h1g1 a8b8` also reaches. The second is played and the first is not, so a
check that knows a variation by its last position takes one for the other.

### `retries.tsv`

| Field | Meaning |
|---|---|
| name | What `repeats.tsv` and `traces.tsv` call the retry. |
| case, depth | The case and its root depth. |
| parent | The variation from the root to the position whose move is searched twice. |
| move | That move. |
| tried | Its place among the moves tried at the parent in this search of it. 1 is the move tried first. |
| lower, beta | The effective lower bound L and beta at the parent when the move is tried. |
| first search | Lower bound, upper bound and remaining depth of the first search of the position after the move. |
| result | What the first search returned. |
| second search | Lower bound, upper bound and remaining depth of the second search. |
| verdict | `permitted` or `not-permitted`. |
| why | Every clause broken, separated by a comma and a space. |

Every bound and result is seen by the side to move at the parent. The
position after the move belongs to the other color, and is entered with the
bounds exchanged and their signs reversed. The remaining depth is that of the
position after the move: the depth less the ply of the move.

The numbers are whole numbers on one scale. They are chosen to meet each
clause and are not scores of the positions. 30000 stands for a bound wider
than any result here.

### `repeats.tsv`

Name, case, the variation, the number of times it is played, the retries
seen (names of `retries.tsv` separated by one space), the verdict, and why
not.

### `traces.tsv`

The trace, an event, and its argument, in the order seen:

| Event | Argument |
|---|---|
| `case` | The case, first in every trace. |
| `ask` | `allowed` or `refused`: the callback before a node. |
| `play` | The variation completed by a move actually played. |
| `retry` | The name of a retry of `retries.tsv`, seen at that point. |
| `finished` | The node count the search reports for the depth. |
| `interrupted` | The nodes the search had counted when it was refused. |
| `verdict` | `accepted`, or the one condition broken, last in every trace. |

The order of the moves at a position is an example. No verdict depends on
it.

## Where the variations come from

The rule is the one in [`../README.md`](../README.md#the-rule), for the
reference without cutoffs under D119 and D121:

- Inside the depth, every legal move is played.
- At the horizon and past it, every legal move is played when the side to
  move is in check. Otherwise every capture, en passant included, and every
  promotion to a queen is played, and nothing else (D142).
- No move is played below a position, other than the root, that is drawn by
  rule: a third occurrence counting the earlier positions, a halfmove clock
  of 100 or more without checkmate, or insufficient material (D119, D120).
- No move is played below a position that occurred before at a position
  after the root (D121). An occurrence at the root or among the earlier
  positions does not count for this.
- Every move played is a node (D38).

Without cutoffs the moves played do not depend on the evaluation, so no
score is computed.

The numbers were derived three ways:

1. **`derive.py`** walks each case on python-chess and lists the variations.
   It decides the two repetition rules twice, from its own list of positions
   and from python-chess's repetition count, and fails if they differ. It
   also holds nineteen variations chosen by hand with what must be played
   below each, and the seventeen of `outside.tsv`, and fails if the walk
   disagrees.
2. **`cross-check.py`** shares no code with it. It asks
   `../../searchmoves/reference.py --past-the-horizon` (fisher-esh.2) for the
   node count and the deepest ply of each case, with D121 as
   `../second-occurrence.py` decides it (fisher-esh.12). Both agree on all
   ten cases.
3. **By hand**, for the five cases above.

`derive.py` and `cross-check.py` both rest on python-chess for the legal
moves, check, captures and insufficient material. The positions drawn by
insufficient material here are king against king, and a king with one bishop
or one knight against a king, which D120 names.

## The retry rule

fisher-2a6, "Principal variation search", as its body stood on 2026-12-13
(updated 19:04 UTC):

> At a root depth of at least 3, change only the search below the root before
> quiescence search. Keep the existing root loop and ranking. Search the move
> tried first between the existing bounds. For a later move let L be the
> effective lower bound, including any tablebase adjustment and the one-point
> allowance for wins_tie in search. When L + 1 < beta ask first between L and
> L + 1, reversing signs for the reply. Otherwise use the existing bounds. In
> the mover's view search again between L and beta at unchanged remaining
> depth only for L < result < beta. At or below L no improvement is proved.
> At or above beta take the cutoff immediately.
>
> Reuse the played position, including the correct draw history. Charge the
> move once and each descendant every time it is actually played (D38).

A retry is permitted when it breaks none of these clauses:

| Clause in `why` | From the rule |
|---|---|
| `root-depth-below-3` | "At a root depth of at least 3". |
| `parent-is-the-root` | "only the search below the root", "Keep the existing root loop". |
| `parent-at-the-horizon-or-past-it` | "before quiescence search". |
| `move-tried-first` | "Search the move tried first between the existing bounds." |
| `no-room-between-lower-and-beta` | "When L + 1 < beta ... Otherwise use the existing bounds." |
| `first-search-not-between-lower-and-lower-plus-1` | "ask first between L and L + 1". |
| `no-result-of-the-first-search` | D190: "the outcome of the first search that make it due". |
| `result-at-or-below-lower` | "At or below L no improvement is proved." |
| `result-at-or-above-beta` | "At or above beta take the cutoff immediately." |
| `second-search-not-between-lower-and-beta` | "search again between L and beta". |
| `remaining-depth-changed` | "at unchanged remaining depth". |

For the move tried first only the clauses above it and its own apply. Where
no room is left between L and beta, the clauses about the two searches do not
apply, as the existing bounds are used and no result lies between them.

The verdicts were reasoned from the text one retry at a time. `derive.py`
holds the clauses as a function and fails if a verdict or a `why` differs
from the hand's.

`retries.tsv` covers principal variation search only. A retry of the root
under an aspiration window is staged by fisher-2a6.3.

### Three readings

The text leaves three points to its reader. Each is staged as read here, and
is for the coordinator to confirm.

1. **A parent one ply before the horizon** (`reaching-the-horizon`,
   permitted). "Before quiescence search" is read as bounding the parent: a
   parent inside the depth asks the question of every later move, even when
   the position after the move is at the horizon and its search is a
   quiescence search. Stockfish 19 does the same: its `search` asks every
   later move between adjacent bounds (line 1402) and searches again (line
   1422), and either call dives into `qsearch` at a depth of zero (lines 729
   to 731). A parent at the horizon or past it never retries
   (`past-the-horizon`).
2. **The retried move is charged once**
   (`the-retried-move-itself-again`, not permitted). "Reuse the played
   position" and "Charge the move once" are read as: the retried move is not
   played again, and only the variations below it are. Stockfish 19 makes
   the move once and takes it back after both searches (line 1426).
3. **Where the first search is not seen** (`no-first-search-seen`, not
   permitted). D190 asks for "the outcome of the first search", so a retry
   with nothing seen of one justifies no repeat.

Stockfish was read on 2026-12-13 at revision
`edb0d9db6731067ec50ce619ff372b463bc4dd5d`, `src/search.cpp`, the revision
fisher-2a6 names. Where its rule and fisher-2a6's differ, fisher-2a6's is
staged: Stockfish also searches again at or above beta, and fisher does not.

## How often a variation may be played

Once, and once more for each permitted retry of a move strictly above it:
a retry at a parent, of a move, covers the variations that begin with the
parent's variation and that move and go on.

The reason is in the rule. A search of a position plays each move from it at
most once. A position is searched once, and once more for each retry of a
move on the way to it. Between bounds one point apart no question is asked
below, because no room is left between L and beta there, so only the second
search of a retried move holds further retries.

So in `fortress-depth-6`, with a retry of `g1g2` and one of `g2f3` below it,
the reply to `g2f3` may be played three times and `g2f3` itself twice.

A retry that is not permitted covers nothing, and neither does a retry of
another move. With no retry seen, every variation is played at most once,
which is what D190 asks of the retained `main`.

## The traces

All thirteen are of `fortress-black-to-move-depth-3`, whose seven variations
are counted by hand above. A trace is accepted when:

- every `play` is a variation of the case;
- every `ask` that is `allowed` is followed by its `play`, every `play` comes
  after its own `ask`, and nothing is played after a `refused`;
- `finished` and `interrupted` give the number of moves played; and
- each variation is played as often as `repeats.tsv` permits for the retries
  seen.

| Trace | Verdict |
|---|---|
| `every-variation-once` | accepted |
| `a-charge-too-many` | seven moves played, eight counted |
| `a-charge-missing` | seven moves played, six counted |
| `a-move-played-without-asking` | a move played with no callback before it |
| `allowed-and-not-played` | a callback allowed, and no move played |
| `a-refusal-ends-the-search` | accepted: four moves played, the fifth refused, four counted |
| `a-refused-move-charged` | the refused move counted |
| `a-refused-move-played` | the refused move played |
| `a-quiet-move-past-the-horizon-in-place-of-a-reply` | a variation outside the reference, among seven different variations, as many as the reference plays |
| `a-reply-again-under-a-permitted-retry` | accepted: the control |
| `a-reply-again-with-no-retry` | a variation played again with no permitted retry |
| `a-reply-again-under-a-retry-at-beta` | the same, as the retry seen is not permitted |
| `a-reply-again-and-not-counted` | the reply played again is not counted |

## Reproducing

Run from the repository root. Both need only python-chess 1.11.2:

    uv run --no-project --with chess==1.11.2 python -I -B expectations/past-the-horizon/node-check/derive.py --check
    uv run --no-project --with chess==1.11.2 python -I -B expectations/past-the-horizon/node-check/cross-check.py

The first prints `17 files are as derived`. The second prints one line per
case, each starting with `same`. Then, from this directory:

    shasum -a 256 -c SHA256SUMS

They were run on 2026-12-13 with uv 0.13.5 on macOS arm64, under CPython
3.15.1 and again under CPython 3.9.6 (`--python 3.9`), with the same bytes.

`derive.py --write` writes the files again. `SHA256SUMS` covers the sixteen
derived files and the two scripts, and not this README.

## What is not here

- No check, no change to a test and no change to another file. Activation is
  fisher-3zv7, item 2.
- No total of a real search, and no order of moves a search must follow.
- No en passant capture and no castling: no case reaches one.
- No Syzygy table. Every case is searched without one.
- No retry of an aspiration window (fisher-2a6.3).
- No score. The bounds and results of `retries.tsv` are examples of the
  rule, not values a search must return.

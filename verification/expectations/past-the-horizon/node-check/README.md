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

The first staging at `3795345d` contained thirteen traces. After review,
the same author added a case, two retries and seven traces at `5d1d1ad1`.
The derivation had counted plays across a whole search, accepting the
control even with its retry moved to where it covered nothing. It now
judges each search separately ([Where a repeat must lie](#where-a-repeat-must-lie)).
The coordinator added the twenty-first trace at `e54e1c11` from a reviewer's
example, before work on the Rust check. Both additions preserve every
earlier data row and verdict.

| File | What it holds |
|---|---|
| [`cases.tsv`](cases.tsv) | The eleven cases: a root, its earlier moves, a depth, and how many variations plain minimax plays. |
| [`variations/`](variations/) | One file per case: every variation plain minimax plays, and what is played below it. |
| [`same-position.tsv`](same-position.tsv) | The variations of the fortress at depth 4 that reach one position by different moves. |
| [`outside.tsv`](outside.tsv) | Seventeen variations no case plays, each beside one it does, and why. |
| [`retries.tsv`](retries.tsv) | Twenty-six retries a search might be seen to make, permitted or not, each judged alone. |
| [`repeats.tsv`](repeats.tsv) | Fourteen counts of plays of one variation, within the limit the retries above it set or not. |
| [`traces.tsv`](traces.tsv) | Twenty-one whole searches of the fortress with Black to move, accepted or not. |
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
   says which retries the rule permits, `repeats.tsv` how many plays they
   can cover at most, and `traces.tsv` where a retry must be seen to cover
   a play.

## The cases

| Case | Depth | Variations | What it reaches |
|---|---|---|---|
| `fortress-depth-4` | 4 | 42 | The prototype case of D190. Fourteen pairs and two triples of variations reach one position. |
| `fortress-depth-6` | 6 | 234 | A second occurrence (D121) at ply 5, with a ply of depth left: 18 variations end there. The root's own return at ply 4 ends nothing. |
| `fortress-after-a-return-depth-6` | 6 | 219 | The same root after `h1g1 a8b8 g1h1 b8a8`. The earlier positions count for a third occurrence (D119, 7 variations, from ply 4) and not for a second (D121, 11 variations). |
| `fortress-black-to-move-depth-3` | 3 | 7 | The smallest tree where a retry can come: one root move, three replies, one reply to each. |
| `promotion-depth-1` | 1 | 19 | All eight promotions of one pawn as root moves, taking and not. |
| `promotion-depth-2` | 2 | 547 | The same promotions past the horizon: to a queen always, to another piece only when it takes. |
| `checkmate-on-the-hundredth-ply-depth-2` | 2 | 19 | All 19 moves bring the halfmove clock to 100. Checkmate takes precedence on `a1a8`. The reference plays no replies. |
| `halfmove-clock-of-100-at-the-root-depth-2` | 2 | 28 | The root is not a draw. Only the capture, which resets the clock, has replies. |
| `third-occurrence-at-the-root-depth-1` | 1 | 169 | `e1d1` makes a third occurrence with the earlier positions, so the capture that would follow past the horizon is not played. |
| `last-pawn-depth-3` | 3 | 494 | Promotions inside the depth and past it, check evasions past the horizon, and 119 variations that end in insufficient material. |
| `fortress-black-to-move-depth-5` | 5 | 43 | The smallest tree here where one retry can come inside another. Three variations end at a second occurrence. |

Five cases are cases of the small corpus of `search` as it stands at
`5e9aac73`: the fortress at depths 4 and 6, and the three draws. The other
six are not, and are small enough for the reference without cutoffs.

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

Six cases are small enough to count without a tool. `derive.py` and
`cross-check.py` give the same numbers.

- **The fortress at depth 4.** Three root moves by the king (g1, g2, h2),
  Black's one reply to each, then 5, 8 and 5 king moves, and one reply to
  each: 3 + 3 + 18 + 18 = 42. By root move: 12, 18 and 12.
- **The fortress with Black to move at depth 3.** 1 + 3 + 3 = 7.
- **The fortress with Black to move at depth 5.** Black's one root move,
  White's three king moves and the one reply to each, then 5, 8 and 5 king
  moves and the one reply to each: 1 + 3 + 3 + 18 + 18 = 43. After White's
  king returns to h1 at ply 4 the root is back, which ends nothing (D121).
  Black's reply then reaches the position of ply 1 again: three variations
  end at a second occurrence, one below each of White's moves at ply 2.
- **The promotion at depth 1.** Eleven root moves: three by the king, four
  promotions on b8 and four on c8. Past the horizon the rook takes each
  piece on b8 (4). The queen and the rook on c8 give check, and the king
  has two squares against each (4). The bishop and the knight on c8 leave
  insufficient material. 11 + 8 = 19.
- **The checkmate on the hundredth ply.** All fourteen rook moves and five
  king moves bring the halfmove clock to 100. The reference stops at
  checkmate on `a1a8` and at a draw on the other eighteen moves.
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

Each row is judged alone, and two rows need not agree
([What a row judges](#what-a-row-judges-and-what-it-does-not)).

### `repeats.tsv`

Name, case, the variation, the number of times it is played, the retries
seen (names of `retries.tsv` separated by one space), the verdict, and why
not.

A row judges the count alone, taking each retry it names as seen once and in
its place. `permitted` says the count is within the limit of
[How often a variation may be played](#how-often-a-variation-may-be-played).
It does not say that a search with that count is accepted.

### `traces.tsv`

The trace, an event, and its argument, in the order seen:

| Event | Argument |
|---|---|
| `case` | The case, first in every trace. |
| `ask` | `allowed` or `refused`: the callback before a node. |
| `play` | The variation completed by a move actually played. |
| `retry` | The name of a retry of `retries.tsv`, seen at that point: the first search of the position after its move has returned, and the second begins. |
| `finished` | The node count the search reports for the depth. |
| `interrupted` | The nodes the search had counted when it was refused. |
| `verdict` | `accepted`, or the one condition broken, last in every trace. |

The order of the moves at a position is an example. No verdict depends on
it. Where a `retry` is seen among the plays is part of the verdict.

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
   also holds twenty-four variations chosen by hand with what must be played
   below each, and the seventeen of `outside.tsv`, and fails if the walk
   disagrees.
2. **`cross-check.py`** shares no code with it. It asks
   `../../searchmoves/reference.py --past-the-horizon` (fisher-esh.2) for the
   node count and the deepest ply of each case, with D121 as
   `../second-occurrence.py` decides it (fisher-esh.12). Both agree on all
   eleven cases.
3. **By hand**, for the six cases above.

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

### What a row judges, and what it does not

A row of `retries.tsv` answers one question: would a retry with these
numbers, of this move at this parent, be permitted? Its numbers are chosen
to meet or break a clause. They are not scores of the positions, and the
numbers of two rows need not agree. A row of `repeats.tsv` judges a count,
taking each retry it names as seen once and in its place. Neither file
describes a search.

So two retries named together in `repeats.tsv` are not claimed to come from
one search, and one pair cannot. `a-capture-past-the-horizon-three-times`
names `with-captures-below` and `reaching-the-horizon`, both in
`last-pawn-depth-3`:

- `with-captures-below` has the first search of the position after
  `a1a2 h8g7` return 450 to Black, asked between 300 and 301. A result above
  the bounds says the position is worth at least that much to Black.
- `reaching-the-horizon` has White's `a2a3`, from that same position at the
  same remaining depth, return -420 to White, asked between -450 and -449.
  That says the position is worth at least -420 to White, and so at most
  420 to Black.
- Neither number is a score of the position. After `a1a2 h8g7`, `c1b2`
  takes the last pawn and the game is drawn by insufficient material
  (`variations/last-pawn-depth-3.tsv`). White can always play it, so the
  position is worth no more than a draw to Black, and no search shows Black
  a lower bound of 300 there.

The rows and their verdicts stand as what they are. Each retry is permitted
by its own numbers, and three plays are within the limit that two permitted
retries above a variation set.

Whole searches are in `traces.tsv`. An accepted trace that shows a retry is
one search the rule can make: its retries' numbers agree with each other and
with one evaluation of the case, given under
[One retry inside another](#one-retry-inside-another). A trace that is not
accepted is a faulty search. The retry it names stands for what that search
showed, and its numbers need not be reachable in the case.

### Three readings

The text leaves three points to its reader. Each is staged as read here.
The coordinator of fisher-x1an confirmed all three on 2026-12-13, as its own
interpretations following the epic and not as decisions of the owner. The
confirmation is in a comment on fisher-3zv7.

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

At most once, and once more for each permitted retry of a move strictly
above it: a retry at a parent, of a move, covers the variations that begin
with the parent's variation and that move and go on.

This is a limit, and it is what `repeats.tsv` judges. More plays than it
allows are never permitted. A count within it is permitted only when the
plays lie where the next section says.

The reason is in the rule. A search of a position plays each move from it at
most once. A position is searched once, and once more for each retry of a
move on the way to it. Between bounds one point apart no question is asked
below, because no room is left between L and beta there, so only the second
search of a retried move holds further retries.

So in `fortress-depth-6`, with a retry of `g1g2` and one of `g2f3` below it,
the reply to `g2f3` may be played at most three times and `g2f3` itself at
most twice.

A retry that is not permitted covers nothing, and neither does a retry of
another move. With no retry seen, every variation is played at most once,
which is what D190 asks of the retained `main`.

## Where a repeat must lie

The count is not the rule. D190 asks that each repeat be matched to a retry
"observed at the correct parent with the actual bounds, the remaining depth
and the outcome of the first search that make it due". Followed search by
search, the rule of fisher-2a6 says:

1. One search of a position plays each move from it at most once. "Charge
   the move once": the retried move is not played again.
2. A play is followed by one search of the position it reaches, the first.
3. A permitted retry of that move begins a second search of that position,
   once. It comes at the parent, in the same search of the parent that made
   the play, after the first search has returned its result and before the
   parent plays its next move. Nothing begins a third search after one play.

So a play of a variation is covered when the variation was not played before
in the same search of its parent. Two plays of one variation lie in
different searches of their parent in two ways only. A permitted retry of
the move that reaches the parent separates them: one is in the first search
after a play of that move, and one in the second. Or they follow different
plays of that move, and those plays are judged the same way, one move up.

It follows that:

- a retry seen after both plays, before both, or after the parent has gone
  on to another move covers nothing, as both plays lie in one search;
- a retry seen twice after one play of its move begins one second search,
  not two;
- a retry seen under one play of its move covers nothing under another play
  of it; and
- the limit of the section above holds, and does not stand in for this:
  plays within the limit can still share a search.

### How a trace shows it

A `play` extends the current variation after any moves taken back. A `retry` is seen where the first search of the
position after its move has returned and the second begins. The plays below
the move before the `retry` are the first search's. Those after it, up to
the next play that is not below the move, are the second's.

A `retry` begins no search when the last play is neither its move nor below
it, when its row is not permitted or is of another case, or when one was
already seen after the same play of its move.

### What a check of a real search must still do

A trace names its retry. A search cannot, and the name stands in for an
observation. On a real search the check reads the retry from the searches it
observed: two searches of one position after one play of the move, the
first asked between L and L + 1 and returned with its result, the second
asked between L and beta at the same remaining depth, each with the plays it
covers, and L and beta taken from the search of the parent that made the
play. A name, a flag or a count that the search or a test supplies justifies
nothing (D190).

These files cannot show a retry whose bounds are wrong for the place where
it is seen. `retries.tsv` judges the numbers and `traces.tsv` the place,
each on its own. For example, moving the inner retry and its repeated
reply into the first search after `h1g2` while keeping the name
`inner-in-one-search` borrows the bounds of the second search. The
derivation accepts that name. The first search has bounds 60 and 61,
so it has no room to retry. The check of a real search must reject that
copy and any third search after a single play, even if it plays nothing.

## The traces

The first eighteen are of `fortress-black-to-move-depth-3`, whose seven
variations are counted by hand above. The last three are of
`fortress-black-to-move-depth-5`. A trace is accepted when:

- every `play` is a variation of the case;
- every `ask` that is `allowed` is followed by its `play`, every `play` comes
  after its own `ask`, and nothing is played after a `refused`;
- `finished` and `interrupted` give the number of moves played; and
- each play follows a parent on the current variation, and no variation is
  played twice in one search of its parent
  ([Where a repeat must lie](#where-a-repeat-must-lie)).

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

The next seven traces show where a retry occurs. The first five are
of the smallest case and name the permitted retry of the control. In each of
the six that are not accepted, the node count is the number of moves played,
so one condition is broken. A play is numbered among the plays of its trace,
from 1.

| Trace | Verdict |
|---|---|
| `a-retry-seen-after-both-plays-of-the-reply` | not accepted: both plays of the reply lie in the first search of the position after `h1g2`, and the second (play 6) is covered by nothing |
| `a-retry-seen-before-either-play-of-the-reply` | not accepted: both lie in the second search (play 6) |
| `a-retry-seen-after-the-next-move-is-searched` | not accepted: the retry is seen after `h1h2` and its reply, at no play of `h1g2` (play 6) |
| `the-same-retry-seen-twice-and-the-reply-played-three-times` | not accepted: the second play is covered, and the third (play 7) is not, as one play of `h1g2` has one second search |
| `the-retried-move-played-again-for-its-retry` | not accepted: `h1g2` is played twice in the one search of its parent (play 6). The reply after it is not a second fault: it follows another play of its parent |
| `a-reply-three-times-under-a-retry-inside-a-retry` | accepted: the second control, below |
| `the-inner-retry-seen-in-the-first-search-of-the-outer-move` | not accepted: the 51 plays of the second control, with the inner retry seen under the play of `g2f3` that the first search of `h1g2` makes. The reply played again under the later play of `g2f3` (play 29) is covered by nothing |

Each of the six has the verdict
`a-variation-played-again-with-no-permitted-retry`. The derivation as first
staged counted the plays of a variation against the retries seen. It
accepted the first four and the last, and rejected the fifth: `trace_faults`
of `derive.py` at `3795345d` shows it, given the added retries to look up
and the case of each trace.

Astra found the final trace, `the-inner-retry-before-its-parent-is-reached-again`,
in review of `5d1d1ad1`. The coordinator staged it before work on the Rust
check. Move the inner retry and its reply in the control to just after the
outer retry. The first search of `h1g2` has returned. The new search has
yet to play `b8a8 g2f3`, so the reply `a8b8` at play 22 has no parent in
that search. The verdict is `a-variation-played-again-with-no-permitted-retry`.
The old derivation accepted all 51 plays because it kept the first
search's descendants on the current variation. The derivation now removes them as
soon as the next search begins.

### One retry inside another

`a-reply-three-times-under-a-retry-inside-a-retry` is one whole search of
`fortress-black-to-move-depth-5`, worked by hand from the rule and one
evaluation. Three plays of one variation are accepted in it, and a variation
is still never played twice in one search of its parent.

The evaluation is chosen by hand and is not fisher's. Nothing is played, and
no draw applies, only at ply 5, with Black's king on b8 and White to move.
The score there, for White, by the square of White's king:

| g2 | f1 | f2 | h2 | f3 | g1 | g3 | h3 |
|---|---|---|---|---|---|---|---|
| 60 | 40 | 50 | 45 | 90 | 70 | 80 | 65 |

A variation that ends at a second occurrence scores 0. White's moves are
tried in the order of `variations/fortress-black-to-move-depth-5.tsv`,
except that `g1g2` is tried first below `a8b8 h1g1 b8a8`. Every number is
seen by White, the side to move at `a8b8`.

1. **The root.** Black's one move `a8b8` (play 1) is searched between the
   widest bounds. The rule changes nothing at the root.
2. **`h1g1`, the move tried first at `a8b8`** (plays 2 to 13), between the
   widest bounds. After `b8a8`, `g1g2` is tried first and scores 60. `g1f1`,
   `g1f2`, `g1h1` and `g1h2` are each asked between 60 and 61 and return 40,
   50, 0 and 45. None is above 60, so nothing is searched again. Result 60.
3. **`h1g2`, first search** (plays 14 to 21). L is 60 and beta the widest
   bound, so it is asked between 60 and 61, at a remaining depth of 3. After
   `b8a8` no room is left between L and beta, and each of White's moves is
   searched once: `g2f1` 40, `g2f2` 50, and `g2f3` 90, which is at or above
   61 and ends the search. Result 90.
4. **`outer-in-one-search`.** 60 < 90 < beta, so `h1g2` is searched again
   between 60 and the widest bound, at a remaining depth of 3.
5. **`h1g2`, second search** (plays 22 to 39). `b8a8` again. `g2f1`, tried
   first, returns 40, so L stays 60. `g2f2` is asked between 60 and 61 and
   returns 50. `g2f3` is asked between 60 and 61 at a remaining depth of 1,
   and its reply (play 28) returns 90.
6. **`inner-in-one-search`.** 60 < 90 < beta, so `g2f3` is searched again
   between 60 and the widest bound, and its reply is played again (play 29).
   L becomes 90. `g2g1`, `g2g3`, `g2h1`, `g2h2` and `g2h3` are each asked
   between 90 and 91 and return 70, 80, 0, 45 and 65. Result 90.
7. **`h1h2`** (plays 40 to 51). L is 90, so it is asked between 90 and 91.
   `h2g1`, `h2g2`, `h2g3`, `h2h1` and `h2h3` return 70, 60, 80, 0 and 65.
   None reaches 91, the result is 80, and nothing is searched again.

That is 51 plays on all 43 variations. `a8b8 h1g2 b8a8 g2f3 a8b8` is played
three times: in the first search of `h1g2` (play 21), and in the first and
the second search of `g2f3` inside the second search of `h1g2` (plays 28 and
29). Six variations are played twice, once in each search of `h1g2`:
`a8b8 h1g2 b8a8`, and `g2f1`, `g2f2` and `g2f3` below it with the replies to
the first two.

`derive.py` plays the quoted rule on the case with these scores
(`searched_by_the_rule`) and fails unless it gives the same plays in the
same order, and each retry where the trace shows it, with the numbers of its
row. It does the same for `every-variation-once`, with g1 -150, g2 -180 and
h2 -200, and for `a-reply-again-under-a-permitted-retry`, with g1 -180,
g2 -150 and h2 -200, both with Black's king on a8 at ply 3. That function is
not a search of fisher's and judges nothing. It shows that the numbers of an
accepted trace agree with each other.

It is one search the rule allows on those scores, not one fisher must make.
It has no table and no tablebase, and no move is given the one-point
allowance for a tie. Every result is at least ten points from the bound it is
compared with, so a bound one point lower changes no decision here.

## Reproducing

Run these commands from the repository root with python-chess 1.11.2.
The docstrings in the two scripts record their original invocation. The
scripts retain their staged bytes and SHA-256 digests after the move.

    uv run --no-project --with chess==1.11.2 python -I -B verification/expectations/past-the-horizon/node-check/derive.py --check
    uv run --no-project --with chess==1.11.2 python -I -B verification/expectations/past-the-horizon/node-check/cross-check.py

The first prints `18 files are as derived`. The second prints one line per
case, each starting with `same`. Then, from this directory:

    shasum -a 256 -c SHA256SUMS

They were run on 2026-12-13 with uv 0.13.5 on macOS arm64, under CPython
3.15.1 and again under CPython 3.9.6 (`--python 3.9`), with the same bytes.

`derive.py --write` writes the files again. `SHA256SUMS` covers the seventeen
derived files and the two scripts, and not this README.

Against the first staging, from the repository root:

    git diff --numstat 3795345d 5aa966e4 -- expectations/past-the-horizon/node-check/

It shows no line removed from `cases.tsv`, `retries.tsv`, `repeats.tsv` or
`traces.tsv`, and no other staged file but `derive.py`, `SHA256SUMS` and
this README changed.

## What is not here

- No check, no change to a test and no change to another file. Activation is
  fisher-3zv7, item 2.
- No total of a real search, and no order of moves a search must follow.
- No en passant capture and no castling: no case reaches one.
- No Syzygy table. Every case is searched without one.
- No retry of an aspiration window (fisher-2a6.3).
- No score. The bounds and results of `retries.tsv` are examples of the
  rule, not values a search must return.
- No retry read from a search. A trace names its retry, so no file here
  shows a retry whose bounds are wrong for the place where it is seen, and
  none shows a retry between a callback and its play.
- No whole search with a table, a tablebase, a move given the one-point
  allowance for a tie, more than one root move, or a move played at the
  horizon or past it under a retry.

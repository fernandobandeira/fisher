# Iteration 18: selective search beside exact search

Staged by fisher-d4k.2.3 on 2026-12-23, from main at
`984e3b24dfb5cd1bca746cb51f2ef4951d375468`, by an author who writes no
verifier, test or production code in iteration 18 (D192). No value came from
fisher, and the author read neither its search nor the other evidence staged
for fisher-d4k.2.

**Dormant.** Nothing reads this directory. The sessions are in
`option-sessions/`, not `sessions/`, so the transcript runner does not find
them. Once merged the files are frozen: a value that looks wrong stops the work.

| File | What it holds |
|---|---|
| [exact-search-prefix.txt](exact-search-prefix.txt) | The three records that select exact search, and where in a session they go |
| [option-sessions/](option-sessions/) | Ten sessions for the `SelectiveSearch` option |
| [eligibility.tsv](eligibility.tsv) | What the owner's safeguards read in a position, and which of them forbids a null move |
| [endgames.tsv](endgames.tsv), [endgame-moves.tsv](endgame-moves.tsv), [endgame-scores.tsv](endgame-scores.tsv) | Roots whose best move leaves a position where not moving is proved better, every root move's proved result, and exact scores |
| [cutoff.tsv](cutoff.tsv) | Whether a position's answer reaches beta, in exact and in selective search |
| [mate-behind-a-null-move.tsv](mate-behind-a-null-move.tsv) | Two null moves that find a mate: one where nothing else comes back, and one where the order of moves decides |
| [nodes.tsv](nodes.tsv) | The nodes below a null move at every node limit, counted rightly and in three wrong ways |
| [mates.tsv](mates.tsv), [mate-moves.tsv](mate-moves.tsv), [mate-scores.tsv](mate-scores.tsv), [mate-commands.tsv](mate-commands.tsv) | Proved mate distances, exact scores, and commands to ask with |
| [rule.py](rule.py), [derive.py](derive.py) | The derivation of every `.tsv` file above |
| [witness.py](witness.py), [stockfish.py](stockfish.py), [syzygy.py](syzygy.py) | Three checks of it. The last two write `stockfish.txt` and `syzygy.txt` |
| [tables.sha256](tables.sha256), [sources.sha256](sources.sha256) | Digests of the downloaded tables and of the files in this repository the scripts read |

## The rule the rows follow

From D202 in fisher-r6y, as fisher-d4k.2 states it.

- **The owner's safeguards.** No null move with seven or fewer pieces on the
  board (kings and pawns counted, both colors together), where the side to move
  has only its king and pawns, in check, or anywhere below an earlier null move.
- **The other conditions.** A null move is tried only inside the depth and below
  the root, at a remaining depth of 3 or more, after the terminal, draw and
  probe rules, where a legal move exists, the window is one centipawn wide, beta
  has a magnitude of at most 12,751 and the evaluation is at least beta.
- **What follows.** The search after it runs at the remaining depth less 3. Only
  an ordinary fail high counts, and the position then scores beta. The null move
  is no node and no legal ply. The halfmove clock and the fullmove number stay
  as they were. No repetition is found across it.

Everything else follows the decisions in force before iteration 18: PeSTO's
evaluation, the search past the horizon of D141, D142, D151 and D198, and the
draws of D119 and D121. "Exact" means plain minimax to the depth named. It is
not the result of the game.

## How a row is to be asked

Each row is one question, asked alone. Its values hold only with all of this:

- **An empty transposition table for every question.** It is emptied again
  before the next row, the next node limit, and the same row in the other search.
  Otherwise a search that looks a score up before it tries a null move can answer
  from another question. `wider-window` and then `control`, both in selective
  search, are such a pair: the same position, remaining depth and clock. The first
  scores exactly -53, inside its window. That is below the beta of `control`, whose
  own answer is `at least`, by a null move.
- **Only the earlier positions the row gives.** With `-` under `start` there are
  none. Otherwise the game is `start` and `earlier-moves`, and its last move is
  the one that leads from the root to the position asked about at ply 1.
  A row with `-` puts its question at `ply` directly. It does not claim that a
  root or a game leads there, and four positions have no possible last move
  ([below](#columns), under `mate-behind-a-null-move.tsv`).
- **Syzygy probing off.** No row uses a Syzygy table's score. This matters where seven
  pieces or fewer are left, `endgame-scores.tsv` above all.
- **An empty history, no killer moves.** They change the order of moves alone, so
  no value here should depend on them.

A root in the endgame and mate files is searched in a new game, with an empty
transposition table before its first depth. The exact scores there are plain
minimax's. What a table kept from one depth to the next may do to them is a
matter for the decisions about that table, and no row settles it.

## What a row shows, and what it does not

A row is an observation of its position. Four statements reach further. They
follow from the rule, and assume that no score comes from the transposition
table, which can hold one from another depth or path.

1. **No null move below a root of seven or fewer pieces.** A move can only lower
   the number of pieces. That is what the endgame rows show. They do not show
   that selective search solves such endgames in general.
2. **Depths 1 to 3 give the same scores in both searches.** The first position
   below the root then has a remaining depth of 2 at most.
3. **No null move in a window about mates.** A null move needs a beta from
   -12,751 to 12,751. A one-centipawn window with a beta of 12,753 or more has
   child windows with a beta of -12,752 or less, and the other way round. Both
   are outside that range, so none is tried anywhere below. A beta of 12,752 is
   the one exception: its child's is -12,751.
4. **Fewer orders matter in one-centipawn windows, but the order can still
   matter.** Every window below one is one centipawn wide too, so exact search
   answers "at least beta?" alike in every order. Selective search does as well,
   unless a null move is in doubt: the search after it can bring back an ordinary
   score, which counts, or a mate, which does not, and the first good enough move
   it tries decides.

Statement 4 is why `cutoff.tsv` can state an answer for selective search at all.
It states one only where every order gives it. That was checked for each staged
row, not proved for others: `rule.py` settles every doubt once for each color,
and `witness.py` follows every score that can come back. Both assume a search that
returns the best score it found. `mate-or-an-ordinary-score` in
`mate-behind-a-null-move.tsv` is a position where the order decides. It has no
single answer, and no test may expect one.

**A difference is not a proof.** In some rows of `cutoff.tsv` exact search says
`below` and selective search `at least`. Those are two searches to a finite
depth, one of them reduced. They tell the searches apart. They do not show that
not moving gives a better result in the game. Only the endgame rows show
something of that kind, by tables or by a mate, and each says which. Above seven
pieces the owner accepts that selective search may miss a move where not moving
is best (D202). No row requires finding what the owner allows it to miss.

## Columns

A name that ends in `-mirrored` is the same case with the ranks mirrored and the
colors exchanged, derived again from the start. Where `start` and
`earlier-moves` give a game, the mirrored moves are played from the mirrored
start, so a fullmove number rises after Black's move. Where they are `-`, the FEN
stands alone and its mirror keeps its counters.

**eligibility.tsv.** `forbidden-by` lists every safeguard that forbids a null
move there, or `none`. It does not say that a null move is tried: `stalemate`
has no legal move, for one. `terminal` says whether the game is over there, by
`checkmate` or `stalemate`. `in-check-with-one-escape` is neither. The fourth
safeguard depends on the search and is in `cutoff.tsv`.

**cutoff.tsv.** The position is asked, at `ply` with `remaining` depth, in the
window from `alpha` to `beta`.

- `after-null-move` is the position after a null move, `none` in check.
  `null-move-score` is minus its exact score at the remaining depth less 3, the
  draws by rule included. It is worked out where a null move is forbidden too.
- `evaluation` leaves the draws by rule out. In `fifty-move-draw` it is 145, and
  both the position and the one after a null move are drawn and score 0.
- `exact-score` is the position's exact score. `forbidden-by` names every
  condition that fails. `null-move` says whether one is tried, and what becomes
  of it.
- `exact-search` and `selective-search` are the two answers: `at least` beta,
  `below` it, or the score itself in a wider window.
- `cutoff-score` is what the position scores when a null move cuts off: beta,
  also where the search after it found more.
- A mate is written as its distance in plies from the position. As a number it
  is 1,000,000 less the plies. The verifier turns it into the search's own.

**mate-behind-a-null-move.tsv.** At ply 1 and a remaining depth of 5 every
condition holds, and the other color has one reply. A row is one answer to it,
with its exact score for the color that did not move. `comes-back` says what the
search after the null move can return, over all its orders. The table lists every
answer, so it is the proof: with only the mate at beta or more, no order brings
back anything else.

Its four positions are composed, and so are the two rows of `cutoff.tsv` that
share one. No legal move leads to any of them. Their halfmove clock of 99 rules out
a pawn move and a capture, there is no rook to castle with, and the one move left,
b7a8 (b2a1 in the mirror), starts with the kings side by side. python-chess's
`is_valid()` accepts them, because it reads the position alone. They are questions
put directly at ply 1. They show what a search does with the mate there, and not
that any root or game reaches it.

**nodes.tsv.** In each case a null move cuts off, every reply is played and every
reply ends at once, so the values hold for every order. The counts are those
below the position asked about, and its own node is not among them. The limit is
what is left for them. A search asks before it enters each node. A refusal ends
it, and `finishes` is then `no`. A limit equal to the count does finish, as in
[../uci-depth-and-nodes/](../uci-depth-and-nodes/README.md#controlled-schedules).
`deepest-ply` counts from the position's own ply and is reached only by a node
that was entered, so it is +0 when none is.

Three wrong ways to count the null move have their own columns:

| Prefix | What it does | Rows that show it, of 42 |
|---|---|---|
| `extra-ply` | Puts the replies one ply deeper. Charges nothing | 32, all by the deepest ply. Not those where no reply is entered |
| `extra-node` | Charges a node. Adds no ply | 22: 18 by the count or by not finishing, and the 4 with a limit of 1 and a reply to play by the deepest ply alone |
| `as-a-move` | Both, as if it were a legal move | 34 |

A null move that records a ply for itself and charges nothing is a fourth way.
The +0 of `no-reply-played` rejects it.

`shows-in` names the columns that differ from the right ones, or `-`. A row with
`-` cannot tell that wrong rule from the right one, and must not be used for it.
A charged node in particular leaves the total at the limit wherever the limit
stops both, so it does not show in the count at a limit of 2 to 9 in
`ten-replies`.

What the cases prove: that the null move is tried before any move, that its cutoff
ends the question, and how its replies are charged, counted and stopped. They are
not vacuous, because exact search says `below` in all three. A search that tries
no null move has to play every move of the position, 6, 6 and 10 of them, and at
least one reply to each, so without a limit it enters at least 12, 12 and 20 nodes
where these rows have 0, 2 and 10. They say nothing of the count of a whole
search, or of where in one a limit falls.

**endgames.tsv.** `root-result` is for the side to move at the root. `must-move`
and `not-moving` are both for the side to move at `reached`: its result when it
has to move, and when the other color moves instead. Where `proof` is `tables`
these are results of the game under the fifty-move rule. Where it is `mate` they
are distances only: in `morphy` the side to move is mated in 2 plies when it has
to move, and the other color has no mate in 1 when it moves instead. That does
not say how the game would end. In `endgame-moves.tsv` the result and the DTZ of
a root move are for the root's side to move. The DTZ is what the probes give, with
the rounding the tables store: n can mean a capture or pawn move in n + 1 plies
([../syzygy/](../syzygy/README.md#the-witnesses)). It is no exact distance.

**mates.tsv and mate-moves.tsv.** Distances are in plies from the root, with
UCI's spelling beside them. They are exact: every line was walked, without an
evaluation, up to and including `plies-looked-at`. `none` means that neither color
can force a mate in that many plies of the root or fewer. It says nothing about a
longer mate, for or against. `null-move-would-claim` is what a search would find
if it took a mate from below a null move at that position.

**endgame-scores.tsv.** The exact score of the best move and of the next best at
each depth, in centipawns or as a mate. They come from minimax with probing off,
not from the Syzygy tables that prove the results. Such a table says who wins. It
is no witness for a score.

**mate-scores.tsv.** Every root move's exact score at each depth, best first.
`both` marks what holds in either search (statement 2). `exact` holds with
`SelectiveSearch` false. Every mate in it is proved: `derive.py` stops at one that
`mate-moves.tsv` does not hold at that distance or a shorter one.

**mate-commands.tsv.** `go mate` rows give the depth that ends the search and the
mate reported at the first place there. `-` means that the first place has no mate
within the limit by that depth. The stopping rule is that of
[../go-mate/](../go-mate/README.md): the first finished depth whose first
variation has a mate within the limit, for either color. For a `go nodes` row no
report can be derived.

The `go mate` rows with a MultiPV above 1 test which place counts. A root move at
a lower place has a mate within the limit (`lower-mate`) at the depth under
`any-place-would-stop-at`. The search must go on past it to `last-depth`. In
`mated-below-the-first-place` with MultiPV 3, `go mate 1 depth 3` finds h7h6 to be
mate -1 at the third place from depth 2, while the first place is cp -756 there
and cp -831 at depth 3. It ends at depth 3. A search that heeds the lower place
ends at depth 2. These rows stay within depth 3, where both searches agree.

22 `go mate` rows marked `both`, all with MultiPV 1, end at a depth above 3, where
statement 2 does not reach. They test that nothing ends the search before its
depth limit, and rest on something else. A mate at the first place says that one
color can force mate from the root. In these rows neither can within the number of
moves asked for: that is 6 plies at most, and the walk to 7 plies settles it. A
reported mate is proved in both searches (D143, and D202 for selective search), so
neither can have one there that stops it. The rows do not say that the two
searches give the same scores, order or best move at those depths.

**Judging a reported mate.** A mate in N is right when the color it names can
force mate within N moves. It need not be the shortest (D143). The table settles it
when it has a mate for that move: the color must be the same and the report no shorter. When the table says `none`,
a report within `plies-looked-at` is false, and a longer one is **not** settled
here. It needs its own proof, a walk over every defence to the distance reported.
That it is not shorter than the table allows is no such proof, and neither is a
variation that ends in checkmate.

## Each wrong rule and the rows that notice it

Each wrong rule was a change to a disposable copy of `rule.py`, which is not
committed. The copy was asked every row of `cutoff.tsv`. Run on 2026-12-23. The
mirrored rows notice the same ones.

**A changed answer.** Each of these 24 gives another answer in the rows named:
`at least` for `below`, `below` for `at least`, or `at least` for the score in
`wider-window`. No copy scored a position after a null move where the king could be
taken.

| Wrong rule | Rows whose answer changes |
|---|---|
| Tries a null move at a remaining depth of 2 | `remaining-depth-2`, `evaluation-below-beta`, `less-3-not-2-refuted` |
| Tries a null move only from a remaining depth of 4 | `control`, `control-lower-beta`, `beta-12751`, `one-ply-before-the-draw` |
| Searches after the null move at the remaining depth less 2 | `control`, `control-lower-beta`, `control-deeper`, `beta-12751`, `one-ply-before-the-draw`, `less-3-not-2`, `less-3-not-2-refuted`, `repeated-across`, `same-without-earlier-positions` |
| Searches after the null move at the remaining depth less 4 | `control-tried-and-failed`, `less-3-not-4` |
| Does not compare the evaluation with beta | `evaluation-below-beta` |
| Asks for an evaluation above beta instead of at least beta | `control`, `one-ply-before-the-draw` |
| Tries a null move in a window wider than one centipawn | `wider-window`, `window-of-two` |
| Tries a null move whatever beta is | `beta-12752` |
| Takes a beta of magnitude 12,751 for one outside the ordinary range | `beta-12751` |
| Tries a null move before looking for a legal move | `no-legal-move` |
| Tries a null move before the draws by rule | `third-occurrence` |
| Leaves the fifty-move draw out before and after a null move | `fifty-move-draw` |
| Tries a null move with exactly seven pieces | `seven-pieces`, `capture-leaves-seven`, `morphy-reached` |
| Forbids a null move with eight pieces too | `control`, `control-lower-beta`, `control-deeper`, `one-ply-before-the-draw`, `less-3-not-2`, `repeated-across`, `same-without-earlier-positions` |
| Has no rule on the number of pieces | `seven-pieces`, `capture-leaves-seven`, `zugzwang.002-reached`, `morphy-reached` |
| Tries a null move for a side with only its king and pawns | `king-and-pawns` |
| Forbids a null move when the other color has only its king and pawns | `control`, `control-lower-beta`, `control-deeper`, `one-ply-before-the-draw`, `less-3-not-2` |
| Tries a null move below an earlier null move | `below-a-null-move`, `no-second-null-move-after-a-reply` |
| Forbids one only directly after another null move | `no-second-null-move-after-a-reply` |
| Tries a null move at the root | `root` |
| Finds a repetition across a null move | `repeated-across` |
| Adds a ply to the halfmove clock on a null move | `one-ply-before-the-draw` |
| Takes a mate from below a null move | `only-a-mate-reaches-beta` |
| Takes a mate from below a null move, whatever beta and the evaluation are | `evaluation-below-beta`, `beta-12752`, `only-a-mate-reaches-beta`, `no-mate-within-three-plies`, `mate-that-is-farther` |

**A changed score.** A search that scores what comes back from the null move,
instead of beta, still answers `at least`. Only `cutoff-score` tells it apart: 145
for 100 in `control-lower-beta`, and -210 for -12,751 in `beta-12751`.

**An attempt, and no changed answer.** A search that tries a null move in check is
told apart in `in-check` and its mirror by the attempt alone. The position with the
other color to move is illegal there, because the king could be taken (c6h1, and
c3h8 in the mirror). It has no score, so this rule has no wrong answer to state.
The copy left out the condition `in-check` and nothing else, and a detector stood
before the point where the switched position is made:

- In those two rows no condition was left, and the copy asked for a null move at
  the position itself. The detector recorded it. No other row asked for one in
  check, at its position or below it.
- Where the copy stopped at the attempt, the two rows had no answer. Where it
  recorded the attempt and went on without a null move, all 72 answers were the
  staged ones.
- The right rule made no such attempt in any row. A copy of `witness.py` with the
  same condition left out made the same two, and gave the staged answer in all 68
  rows whose window is one centipawn wide.

So a check of this safeguard has to observe whether a null move is asked for. The
answer `below` does not show that none was, and neither does an exception by
itself.

**Wrong counts.** `nodes.tsv` works out what a null move counted as a node, a ply
or both gives, in the rows its `shows-in` columns name. No copy ran for these.

A row that no wrong rule notices still holds. It has two reasons for its answer,
or shows a null move that is tried and fails. `checkmated` is one: its side to
move is in check and has no legal move.

`fifty-move-draw` does not notice a copy that only tries the null move before the
draws, because the position after it is drawn too. `third-occurrence` does: the
position after its null move has no earlier one to repeat.

`beta-12752` uses the negative end of the range. A beta of 12,752 forbids
nothing that the evaluation does not, because no evaluation reaches it.

## Sources

- **The rule.** D201 and D202 in fisher-r6y, and fisher-d4k.2.
- **The option.** D202, answer 1, for the name, the default and the words. D156
  for the form of the message that ends fisher, D46 and D159 for a value sent
  during a search, D110 for the option line after a change, and the
  [April 2006 UCI text](https://backscattering.de/chess/uci/).
- **zugzwang.002.** The Chess Programming Wiki,
  [Null Move Test-Positions](https://www.chessprogramming.org/Null_Move_Test-Positions),
  read on 2026-12-23: the position and its best move g5h6. The wiki's text is
  under CC BY-SA 3.0. Only the position and the move are used.
- **morphy.** Wikipedia,
  [Zugzwang, revision 1390511732](https://en.wikipedia.org/w/index.php?title=Zugzwang&oldid=1390511732),
  read on 2026-12-23, which credits the position to Morphy. The original was not
  read. Text under CC BY-SA 4.0. Only the position and its key move are used.
- **pawn-root.** Derived here and not found published. Its best move leaves
  each color's king beside the other's pawn, where whoever must move loses.
- **The two mates in two.** [../mate-in-two/mate-in-two.tsv](../mate-in-two/mate-in-two.tsv).
- **Every other position** was composed or found by a search of the author's own
  over small positions, for what its row shows.
- **Tables.** The 3 and 4 piece tables of
  [../../fixtures/syzygy](../../fixtures/syzygy), and six
  more from <https://tablebase.lichess.ovh/tables/standard/>, which are not
  committed. `tables.sha256` has their published digests.

## Reproduction

Python 3.9.6 with [python-chess 1.11.2](https://pypi.org/project/chess/1.11.2/),
Stockfish 19 (`edb0d9db6731067ec50ce619ff372b463bc4dd5d`, the Homebrew arm64
binary, SHA-256 `186aaee236524939aeae9d0f0019fbecbfc954c6ed3bdedfb641075b1045d5c0`),
and [../syzygy/shakmaty-probe](../syzygy/shakmaty-probe) as it stands (shakmaty
0.30.3, shakmaty-syzygy 0.28.1), built with rustc 1.99.1. From this directory,
with the six tables in `<tables>`:

```sh
python3 -I -B derive.py <tables> --check
python3 -I -B witness.py
python3 -I -B stockfish.py <stockfish>
python3 -I -B syzygy.py <shakmaty-probe> <tables>
(cd ../../.. && shasum -a 256 -c verification/expectations/iteration-18/sources.sha256)
```

What each one witnesses, all on 2026-12-23 and with no difference left:

| Check | What it shares with derive.py | What it confirms |
|---|---|---|
| witness.py | python-chess, PeSTO's tables, exchange values | Eligibility from the FEN's text; every score and answer of `cutoff.tsv` and `mate-behind-a-null-move.tsv`; `nodes.tsv` by a walk that the limit itself stops, in 50 shuffled orders; every row of `mate-scores.tsv` and `endgame-scores.tsv`; the `go mate` rows from those scores |
| stockfish.py | nothing | Check, legal moves, checkmate and stalemate in every eligibility row; every mate distance; the mates after a null move; that a mate at the third place does not end `go mate`. For a `none` it reports no mate that short, which supports the walk and does not prove it |
| syzygy.py | the table files | Every result that tables prove, and the DTZ as the tables round it. No score |

**What rests on one derivation.** That a `none` in `mate-moves.tsv` holds to 7
plies rests on the walk of `derive.py`. The `go mate` rows are worked out twice,
both times from the scores of `mate-scores.tsv`. All centipawn scores share
PeSTO's tables and the exchange values, which have their own evidence in their
directories. Nothing has run the option sessions.

The checks were seen to fail. One value at a time was changed in a copy, and the
check named beside it ended with exit status 1:

- witness.py: `pieces` and `forbidden-by` in `eligibility.tsv`; the evaluation,
  the position after the null move, both scores and the selective answer in
  `cutoff.tsv`, the 145 that `fifty-move-draw` once had among them; `comes-back`
  and a score in `mate-behind-a-null-move.tsv`; a score in `mate-scores.tsv` and in
  `endgame-scores.tsv`; `last-depth` 2 for the `go mate 1 depth 3` above; and
  in `nodes.tsv` the count and the deepest ply, the +1 that `two-replies` and
  `ten-replies` once had at a limit of 0 among them
- stockfish.py: `in-check`, `legal-moves` and `terminal` in `eligibility.tsv`; a
  report in `mate-moves.tsv`; the same `last-depth`
- syzygy.py: a result in `endgame-moves.tsv`; `not-moving` in `endgames.tsv`

**Mistakes found while this was staged,** all on 2026-12-23 and corrected before
it was merged:

- `derive.py` counted the root as an earlier occurrence, which D121 does not. Two
  scores changed. `witness.py` found it.
- The deepest ply came from a walk without a limit, in both scripts, so rows with
  a limit of 0 had +1. Review found it.
- `null-move-score` left out the draw in `fifty-move-draw`. Review found it.
- No row showed a mate taken with every other condition met. Review found that,
  and both positions of `mate-behind-a-null-move.tsv`, which were then derived
  here.
- `endgame-scores.tsv` had one derivation. Review derived its 20 rows again, and
  `witness.py` now does.
- Every `go mate` row had MultiPV 1, so none showed which place counts. Review
  found it.
- The list of wrong rules said that a null move tried in check changes an answer.
  The copy had made up a score for an illegal position. `evaluation-one-below` and
  then `control` were named as a pair that a kept table would mix up. The first
  finds 145, an upper bound, which does not answer a question whose alpha is 144.
  Review found both, and that `mate-behind-a-null-move.tsv` has positions no move
  leads to.
- A position with one escape was named `checkmate`, and mates were looked for up
  to 5 plies while a score reported one at 7. Review found both.

## The prefix and the live sessions

On the main revision above there are 186 live sessions. 131 of them expect a
search's report, and none of the 131 sends `uci`:

```sh
git grep -lE '^<.*info depth ([1-9]|\{)' -- 'verification/expectations/*/sessions/*.uci' | wc -l
git grep -lE '^> *uci *$' -- 'verification/expectations/*/sessions/*.uci'
```

The second command names `multipv/sessions/handshake.uci` and
`pondering/sessions/option-line-after-value.uci`. Neither expects a score. No
live session names `SelectiveSearch`.

## What is not here

- **A session that shows the value arriving.** An unknown option is ignored in
  silence, so a session that only sends a value cannot tell. At the root the
  two searches' scores differ only in ways that depend on the order of moves, so
  no score is staged for a session to compare. This does not excuse anyone from
  showing it. The verifier needs its own checks that the value reaches the search
  through each layer of the real engine, and that the default, true and false are
  told apart. The rows of `cutoff.tsv` where the two answers differ serve a check
  that asks below the root.
- **Scores of selective search from depth 4.** Which windows are asked depends
  on the order of moves. `mate-scores.tsv` marks those rows `exact`. The endgame
  scores hold in both searches at every depth staged (statement 1).
- **Node counts at the root,** and where in a whole search a limit falls, for
  the same reason.
- **Results from tables below a null move, and the probe rule before one.** No
  position can be both probed and open to a null move, which needs eight pieces.
  The default fixture directory holds tables of three and four pieces, so four
  captures would have to lie between. Two 5-piece sets are committed in
  directories of their own, KPPPvK in `five pieces/` and KRBvKR in `cursed-win/`,
  and with one of them three captures would do. These rows do not go that deep.
- **The wiki's other positions.** zugzwang.001, .004 and .005 have 14 pieces
  each and zugzwang.003 has seven. No independent proof was made of any, so none
  is staged, not even as an observation above seven pieces.
- **The positions where not moving changes nothing.** They are paired endgame
  results, which belong to fisher-d4k.2.2.

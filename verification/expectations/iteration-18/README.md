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
| [endgames.tsv](endgames.tsv), [endgame-moves.tsv](endgame-moves.tsv), [endgame-scores.tsv](endgame-scores.tsv) | Roots whose best move leaves a position where not moving is better, every root move's proved result, and exact scores |
| [cutoff.tsv](cutoff.tsv) | Whether a position's answer reaches beta, in exact and in selective search |
| [nodes.tsv](nodes.tsv) | The nodes below a null move, with and without a node limit |
| [mates.tsv](mates.tsv), [mate-moves.tsv](mate-moves.tsv), [mate-scores.tsv](mate-scores.tsv), [mate-commands.tsv](mate-commands.tsv) | Proved mate distances, exact scores, and commands to ask with |
| [rule.py](rule.py), [derive.py](derive.py) | The derivation of every table above |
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

Everything else is the search main has: PeSTO's evaluation, plain minimax past
the horizon with D141, D142, D151 and D198, and the draws of D119 and D121.

## What a row shows, and what it does not

A row is an observation of its position. These statements hold beyond the rows,
because they follow from the rule:

1. **No null move below a root of seven or fewer pieces.** A move can only lower
   the number of pieces. That is what the endgame rows show. They do not show
   that selective search solves such endgames in general.
2. **Depths 1 to 3 are alike in both searches.** The first position below the
   root then has a remaining depth of 2 at most.
3. **Selective search answers a mate's question exactly.** In a one-centipawn
   window whose beta has a magnitude of 12,753 or more, every window below has
   one too, so no null move is tried there.
4. **An answer in a one-centipawn window does not depend on the order of moves.**
   Every window below it is one centipawn wide too. This is why `cutoff.tsv` can
   state answers for selective search.

Above seven pieces selective search may miss a move where not moving is best.
The owner accepts that (D202). The rows of `cutoff.tsv` where exact search says
`below` and selective search `at least` are such misses, staged to tell the two
searches apart. No row requires finding what the owner allows it to miss.

## Columns

A name that ends in `-mirrored` is the same case with the ranks mirrored
and the colors exchanged, derived again from the start.

**eligibility.tsv.** `forbidden-by` lists every safeguard that forbids a null
move there, or `none`. It does not say that a null move is tried: `stalemate`
has no legal move, for one. The fourth safeguard depends on the search and is in
`cutoff.tsv`.

**cutoff.tsv.** The position is asked, at `ply` with `remaining` depth, in the
window from `alpha` to `beta`.

- `start` and `earlier-moves` give a game where the row needs one.
- `after-null-move` is the position after a null move, `none` in check.
  `null-move-score` is minus its exact score at the remaining depth less 3.
- `exact-score` is the position's exact score. `forbidden-by` names every
  condition that fails. `null-move` says whether one is tried, and what becomes
  of it.
- `exact-search` and `selective-search` are the two answers: `at least` beta,
  `below` it, or the score itself in a wider window.
- `cutoff-score` is what the position scores when a null move cuts off: beta,
  also where the search after it found more.
- A mate is written as its distance in plies from the position. As a number it
  is 1,000,000 less the plies. The verifier turns it into the search's own.

**nodes.tsv.** In each case a null move cuts off, and every order of the replies
enters the same nodes. The counts are those below the position asked about. The
position's own node is not among them. `finishes` says whether a limit lets the
question be answered: a limit equal to the count does, as in
[../uci-depth-and-nodes/](../uci-depth-and-nodes/README.md#controlled-schedules).
The `null-move-charged` and `null-move-counted` columns are the values of a
search that charges the null move as a node or counts it as a ply. Deepest plies
count from the position's own.

**endgames.tsv.** `root-result` is for the side to move at the root. `must-move`
and `not-moving` are both for the side to move at `reached`: its result when it
has to move, and when the other color moves instead. In `endgame-moves.tsv`
the result and the DTZ of a root move are for the root's side to move.

**mates.tsv and mate-moves.tsv.** Distances are in plies from the root, with
UCI's spelling beside them. `none` means no mate within `plies-looked-at`, found
by trying every move. `null-move-would-claim` is what a search would find if it
took a mate from below a null move at that position.

**mate-scores.tsv.** Every root move's exact score at each depth, best first.
`both` marks what holds in either search (statement 2). `exact` holds with
`SelectiveSearch` false.

**mate-commands.tsv.** `go mate` rows give the depth that ends the search and
the report at the first place, or `-` where no reported mate may be that short.
The stopping rule is that of [../go-mate/](../go-mate/README.md). For a `go nodes`
row no report can be derived. What every row asks of either search, at every
place: a reported mate is never shorter than the distance in `mate-moves.tsv`
nor for the other color, and the nodes never exceed the limit.

## Each wrong rule and the rows that notice it

Each wrong rule was one change to a disposable copy of `rule.py`, which is not
committed. The copy answered every row of `cutoff.tsv`, and the rows named here
are those whose answer or score changed. Run on 2026-12-23. The mirrored rows
notice the same ones. `derive.py` stops if the right rule's answer depends on
D121 or on taking a mate from below a null move, so no row rests on those.

| Wrong rule | Rows that change |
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
| Tries a null move before the draws by rule | `fifty-move-draw` |
| Tries a null move with exactly seven pieces | `seven-pieces`, `capture-leaves-seven`, `morphy-reached` |
| Forbids a null move with eight pieces too | `control`, `control-lower-beta`, `control-deeper`, `one-ply-before-the-draw`, `less-3-not-2`, `repeated-across`, `same-without-earlier-positions` |
| Has no rule on the number of pieces | `seven-pieces`, `capture-leaves-seven`, `zugzwang.002-reached`, `morphy-reached` |
| Tries a null move for a side with only its king and pawns | `king-and-pawns` |
| Forbids a null move when the other color has only its king and pawns | `control`, `control-lower-beta`, `control-deeper`, `one-ply-before-the-draw`, `less-3-not-2` |
| Tries a null move in check | `in-check` |
| Tries a null move below an earlier null move | `below-a-null-move`, `null-move-two-plies-above` |
| Tries a null move at the root | `root` |
| Finds a repetition across a null move | `repeated-across` |
| Adds a ply to the halfmove clock on a null move | `one-ply-before-the-draw` |
| Tries a null move whatever beta and the evaluation are, and takes a mate from below it | `evaluation-below-beta`, `beta-12752`, `mate-that-is-not-there`, `mate-that-is-farther` |
| Scores what the search after the null move returns instead of beta | `control-lower-beta`, `beta-12751` |
| Charges the null move as a node, or counts it as a ply | Every case of `nodes.tsv` |

Some rows change under none of these: they are `below` or `at least` for two
reasons at once, or show a null move that is tried and fails.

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
- **Tables.** Those of [../../fixtures/syzygy](../../fixtures/syzygy), and six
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
| witness.py | python-chess, PeSTO's tables, exchange values | Eligibility from the FEN's text, every answer and score of `cutoff.tsv`, `nodes.tsv` in 200 shuffled orders, every row of `mate-scores.tsv` |
| stockfish.py | nothing | Check and the number of legal moves in every eligibility row, every mate distance, and the mates after a null move |
| syzygy.py | the table files | Every result and DTZ that tables prove |

`witness.py` found one mistake while this was staged. `derive.py` had counted
the root itself as an earlier occurrence, and D121 counts only positions after
the root. Two scores were wrong, both of `no-mate-after-a-null-move`.

The checks were seen to fail. One value at a time was changed in a copy, and the
check named beside it ended with exit status 1:

- witness.py: `pieces` and `forbidden-by` in `eligibility.tsv`; the evaluation,
  the position after the null move, both scores and the selective answer in
  `cutoff.tsv`; `nodes` in `nodes.tsv`; a score in `mate-scores.tsv`
- stockfish.py: `in-check` and `legal-moves` in `eligibility.tsv`; a report in
  `mate-moves.tsv`
- syzygy.py: a result in `endgame-moves.tsv`; `not-moving` in `endgames.tsv`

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
  no score is staged for a session to compare. The answers of `cutoff.tsv` differ
  between the two, and a check below the root can ask them.
- **Scores of selective search from depth 4.** Which windows are asked depends
  on the order of moves. `mate-scores.tsv` marks those rows `exact`. The endgame
  scores hold in both searches at every depth staged (statement 1).
- **Node counts at the root,** and where in a whole search a limit falls, for
  the same reason.
- **A mate behind an ordinary fail high.** Whether a search below a null move
  returns the mate or an ordinary bound depends on the order of moves. No row
  rests on it: `derive.py` and `witness.py` both check that.
- **Results from tables below a null move, and the probe rule before one.** The
  committed tables hold four pieces at most and a null move needs eight, so four
  captures would have to lie between the two, deeper than these rows go. No
  position can be both probed and open to a null move.
- **The wiki's other positions.** zugzwang.001, .004 and .005 have 14 pieces
  each and zugzwang.003 has seven. No independent proof was made of any, so none
  is staged, not even as an observation above seven pieces.
- **The positions where not moving changes nothing.** They are paired endgame
  results, which belong to fisher-d4k.2.2.

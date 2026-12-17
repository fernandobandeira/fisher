# Losing captures in quiescence search

Staged on 2026-12-17 by fisher-d4k.1.1 for iteration 17 (fisher-d4k.1), before
any code that has to meet it. The author implements nothing in iteration 17 and
wrote no test for it. No value here came from fisher. The base is
`9451cc000d6624521a4839b251dd3fcc3e5ae15a`. Nothing reads these files yet.

| File | What it holds |
|---|---|
| [`sites.tsv`](sites.tsv) | 22 positions, how to reach each one, and the root's score with and without the rule |
| [`kept.tsv`](kept.tsv) | The 129 moves the search must try in them |
| [`left-out.tsv`](left-out.tsv) | The 15 captures the search must not play in them |
| [`derive.py`](derive.py) | Writes the three value files, checks them and breaks the rule |
| [`witness.py`](witness.py) | Derives every value again with no chess library |

## The rule

The owner approved it for fisher-d4k.1.

1. **Quiescence search, not in check:** a capture is left out exactly when its
   [static exchange value](../static-exchange-evaluation/README.md#the-rule)
   (fisher-r6y D196) is below 0. A capture worth 0 is tried.
2. **A promotion to a queen that takes nothing** is tried, whatever could take
   the queen. It has no static exchange value.
3. **In check** every legal move is tried, losing captures too.
4. **At the root and inside the depth** every legal move is tried.
5. **The moves that stay keep the order they have on the base.**

The rule holds at the horizon and at every ply past it. A position with a legal
move where the rule leaves nothing to try scores its evaluation: it is not a
stalemate.

Four facts follow from the static exchange value. They tell which captures
need a case.

- **Only a knight, bishop, rook or queen can make a losing capture.** A pawn
  takes at least what it can lose. A king takes only on a square where nothing
  can take it.
- **En passant never loses.** Its value is from 0 to 100.
- **A capture that promotes never loses.** It gains at least 300 + 200 and can
  lose the piece it promoted to, so it is worth at least 200.
- **A capture that gives checkmate never loses.** No legal move takes back.

## Reproduce

From this directory, with python-chess 1.11.2 (Python 3.9.6 here):

```sh
python3 -m venv venv && venv/bin/pip install chess==1.11.2
venv/bin/python -I -B derive.py --check
venv/bin/python -I -B derive.py --broken
python3 -I -B witness.py '3q4/8/3p4/4p3/8/2Pk4/1K6/3QR3 b - - 0 1' 1
```

`derive.py` stops unless all of these agree for every position:

- the captures and their values, with those counted by hand below
- the moves tried and left out, with `witness.py`
- the root's score, worked out by `derive.py`, by
  [`../searchmoves/reference.py`](../searchmoves/reference.py) with its choice
  of moves replaced by the rule, and by `witness.py`
- the root's score on the base, with `reference.py`. Here too `derive.py`
  replaces the choice of moves, by its own copy of the base's
- each score with one move more or one move fewer, with `witness.py`

`witness.py` has its own board, legal moves, evaluation and static exchange
value. It shares only the numbers of
[`pesto.tsv`](../piece-square-tables/pesto.tsv) with the others. It does not
castle and knows nothing of the fifty-move rule. No position here needs either.

**What the agreement does not show.** One author wrote `derive.py` and
`witness.py`, so both can share a misreading of the rule. `derive.py` scores
repetition as `reference.py` does, at the third occurrence. `witness.py` does
so at the second, counting the root. Their agreement says nothing about
repetition.

Two further runs on 2026-12-17, in scratch scripts, closed what could be
closed. `reference.py` with nothing replaced gives the same root score on the
base at all 22 positions. No position occurred twice in any search that
`derive.py --check` makes, so the two ways of scoring repetition never differ
here.

## The fields

Fields are separated by tabs. Skip lines starting with `#`. The three files
start each line with the same five fields: name, root FEN, the root move
searched (`-` for every root move), depth, and the moves from the root to the
position (`-` for the root itself). Scores are in UCI form, for the root's side
to move.

| File | The fields after those |
|---|---|
| `sites.tsv` | Phase, the FEN of the position, the root's score, the root's score on the base, how many moves are tried there, how many captures are left out, and the order of the moves tried or `-` |
| `kept.tsv` | The root's score, the move, its class and value (`-` for a move that takes nothing), and the root's score with that move alone left out there |
| `left-out.tsv` | The root's score, the losing capture, its value, and the root's score if that capture alone were tried there as well |

The phase is `quiescence`, `quiescence-in-check`, `inside` or `root`. The rule
leaves captures out in `quiescence` only.

The last field of a row tells whether the score can notice a fault. In
`left-out.tsv`, 5 captures change the root's score when they are tried and 10
do not. Only the moves played can show those 10.

In `in-check-only-a-losing-capture`, leaving out the only legal move is scored
as checkmate.

## Conditions for a check

**No cutoff may end these positions.** Each move on the way is the only legal
one, or the only root move searched, so the position is searched with the
root's bounds. This holds for one search at the depth given, with all of these:

- a table of no entries, and nothing remembered from an earlier search
- no bounds narrowed around a previous score
- `MultiPV` at 1 and no tablebase
- no earlier positions
- in two positions, `only-losing-captures` and `two-plies-past-the-horizon`,
  the root move of the third field as the only eligible root move

A check of one position has to show four things:

1. **The position was searched,** with full bounds, and no cutoff ended it.
   Without this, zero plays of a capture prove nothing. In three positions the
   rule leaves no move to try.
2. **Each row of `kept.tsv` was played once** and nothing else was played.
3. **Each row of `left-out.tsv` was played zero times.**
4. **The root's score** is the one in `sites.tsv`.

### The position two plies past the horizon

`two-plies-past-the-horizon` needs another way to show point 1. The search
reaches it from quiescence search, which calls itself. The hook that records
bounds and outcome for a check stands in `search_move`, which is not called
there. So the position after `b5h5 h4g4` has no attempt in the record, and
`moves_at_site` in
[`static_exchange_evaluation.rs`](../../../crates/search/src/tests/static_exchange_evaluation.rs)
stops with "expected one attempt". Changing its sum of ply and remaining depth
does not help.

Its bounds follow from those of the position before it:

1. `b5h5` is the only root move searched, at depth 1 and with full bounds. The
   position after it has an attempt at ply 1 with remaining depth 0 and full
   bounds.
2. White is in check there, so there is no standing pat to raise a bound, and
   `h4g4` is the only legal move. It is searched before any other score exists,
   so the bounds pass on as they are, with the colors exchanged.
3. After `h4g4` Black is not in check. Standing pat raises the lower bound
   only. No score reaches the upper bound, so no cutoff ends the position.

A check can show all of it from the record:

- one attempt after `b5h5`, with full bounds, remaining depth 0 and a score
  between the bounds
- one play from there, `h4g4`
- the plays from the position that this play led to: `a5e1` once, `f3g3` never
  and nothing else

The play of `a5e1` shows that the search was there and did not stop at standing
pat. To see the bounds themselves, record them in `quiescence`.

On 2026-12-17 a disposable copy of the base printed the bounds on entry to
`quiescence`, with the root restricted to `b5h5`. They were full at ply 1, in
check with one legal move, and full at ply 2, out of check. The base then
played `a5e1` and `f3g3` from there, once each. That run shows the way to the
position. No value here comes from it.

### The earlier rows stay in use

The change that activates the rule must not take `f1b5` out of
[`eligible.tsv`](../static-exchange-evaluation/eligible.tsv). The active tests
in [`inside.rs`](../../../crates/search/src/tests/static_exchange_evaluation/inside.rs)
read the same `quiescence-search` rows to search that position at the root and
with one ply of depth left. `f1b5` is a legal move there, stays, and has to be
known as a losing capture for its place in the order. Only the checks of what
quiescence search plays move to `kept.tsv` and `left-out.tsv`.

### Order

**Every position that tries a move needs a check of its order.** Counting the
plays, in any order, is not enough. `sites.tsv` gives the order in its last
field for 9 positions: the piece taken, highest first, then the piece taking,
lowest first, then promotions to a queen that take nothing.

The other 10 positions that try a move have `-` there:

| Phase | Positions |
|---|---|
| `quiescence` | `eligible-quiescence-search`, `losing-check`, `capture-promotions` |
| `quiescence-in-check` | `eligible-quiescence-search-in-check`, `eligible-two-captures-in-check`, `in-check-losing-alone`, `in-check-only-a-losing-capture` |
| `inside` | `alone-inside-the-depth`, `eligible-inside-the-depth` |
| `root` | `alone-at-the-root` |

In the first row two moves tie, and fisher's own legal order decides, which
this author did not derive. In the others the order also depends on that of the
quiet moves. **A check has to compare all 10 with the base:**

1. Search the same root on the base, with the same depth, root move and
   conditions, and record the plays at the same position in the order made.
2. Take out the moves that `left-out.tsv` names for that position, and nothing
   else. It names one in `eligible-quiescence-search` and one in
   `losing-check`. In the other 8 nothing is taken out.
3. The plays of the new search there must be the same list in the same order.

**A control that has to fail.** Put losing captures last in quiescence search,
in check too. At `eligible-two-captures-in-check` the search then plays `a6a7`
`c4b4` `a6b7`. Every move is played once, the score agrees and every order
given in `sites.tsv` holds. The order of the base is `c4b4` `a6a7` `a6b7`: the
knight is worth more than the pawn, and the quiet move comes last. A check that
accepts the first list does not check the order.

## The positions

The values below are counted by hand. P 100, N and B 300, R 500, Q 900.

### The seven earlier positions

They are those of
[`../static-exchange-evaluation`](../static-exchange-evaluation/README.md), with
`alone-` or `eligible-` before the name to tell the two files apart.

| Position | Under the rule |
|---|---|
| `alone-quiescence-search` | `e1e5` (-400) is left out and the score changes from `cp -494` to `cp -395`. `d1d6` (100 - 900) is left out unseen by the score. Nothing is left to try |
| `alone-inside-the-depth`, `alone-at-the-root` | `e1e5` stays and still reaches the score alone |
| `eligible-quiescence-search` | `f1b5` (100 - 900) is left out. The score stays `cp -1298` |
| `eligible-quiescence-search-in-check`, `eligible-two-captures-in-check` | `c4b4` (300 - 900) stays, with every other evasion |
| `eligible-inside-the-depth` | `a2c2` (300 - 500) stays |

### Around zero

| Position | What it shows | By hand |
|---|---|---|
| `equal-alone` | An equal capture alone reaches the score. It would be losing if a bishop were worth more than a knight | `c3d2` 300 - 300; `c6d5` 100 - 900; `c6e6` takes a pawn nothing defends |
| `equal-winning-losing` | One rook has a winning, an equal and a losing capture. The losing one loses the least possible, 100 | `e4g4` 100; `e4e2` 500 - 500; `e4b4` 300 - 500 + 100 |

### Where counting or an exception goes wrong

| Position | What it shows | By hand |
|---|---|---|
| `losing-check` | A losing capture that gives check is left out. Here it leads to checkmate, and the rule does not see it: `mate -2` becomes `cp -1649` | `a1c1` 500 - 900 + 300; `f4e5` and `a1e5` 100; `f4d2` 300 |
| `checkmate-by-capture` | `g3g7` takes a pawn defended by a bishop and gives checkmate. The rook on h1 pins the bishop, so the value is 100 and the move stays | `g3g7` and `f6g7` 100; `h1h6` 300 - 500 |
| `pinned-defender` | The queen on c5 pins the rook on f2, so nothing can take back on f5 | `h3f5` and `f6f5` 100; `c5f2` 500 - 900 |
| `revealed-defender` | The queen leaves c2 and the rook on e2 then defends a2 | `c2a2` 100 - 900; `c2e2` 500 |
| `defended-and-winning` | Two pieces can take a defended pawn. The knight wins it and the rook does not | `f6h7` 100 - 300 + 300, and Black stops at 100; `d7h7` 100 - 500 + 300 |

### Promotion and en passant

| Position | What it shows | By hand |
|---|---|---|
| `queen-promotion-into-attack` | The rook on e3 takes the new queen at once. The move still stays, and alone reaches the score | No capture |
| `capture-promotions` | All four stay, beside a promotion to a queen that takes nothing. Promotions of that kind to a rook, bishop or knight are not tried, as on the base | Queen 300 + 800 - 900; rook 300 + 400 - 500; bishop and knight 300 + 200 - 300 |
| `equal-en-passant` | En passant worth 0 alone reaches the score | `c5b6` 100 - 100; `e5e6` 100; `a4b5` 100 - 300 |

### Nothing left to try

| Position | What it shows | By hand |
|---|---|---|
| `only-losing-captures` | The only two legal moves are losing captures. White stands pat. The position is not a stalemate | `h8f7` and `h8g6` 100 - 300 |
| `losing-capture-that-draws` | The capture leaves too little material to checkmate. The rule makes no exception: `cp 0` becomes `cp 5` | `c3a2` 100 - 300 |

### In check and deeper

| Position | What it shows | By hand |
|---|---|---|
| `in-check-losing-alone` | A losing capture is the best of eight evasions | `b5b4` 500 - 900 |
| `in-check-only-a-losing-capture` | A losing capture is the only legal move | `h4f2` 300 - 900 |
| `two-plies-past-the-horizon` | The rule holds past an evasion too | `a5e1` 500; `f3g3` 100 - 500 |

## Expectations the rule changes

`derive.py --check` first requires the SHA-256 digests below for `alone.tsv` and
`eligible.tsv`. Then it compares their 28 rows with this directory. 26 hold and
two do not:

| Row | On the base | Under the rule |
|---|---|---|
| `alone.tsv`, `quiescence-search`, `e1e5` | Must be played. The root scores `cp -494`, and `cp -395` without it | Must not be played. The root scores `cp -395` |
| `eligible.tsv`, `quiescence-search`, `f1b5` | Must be played | Must not be played. The score and the other four rows stay |

The digests catch what the rows alone do not. On scratch copies of
`eligible.tsv`, the script stops when the class of `b3a4` is changed, when the
row of `b3a2` stands twice and when the value of `f1b5` is -700. Without the
digests it passed all three.

Both files keep their bytes. They are the record of the base, and their checks
stay active until the rule is. `../static-exchange-evaluation/derive.py` keeps
the base's choice of moves, so it still reproduces them.

Two new positions show what the rule costs. Under it `losing-check` misses a
checkmate and `losing-capture-that-draws` misses a draw. Those are the expected
scores, not faults.

## Broken copies

`derive.py --broken` breaks one part of the rule at a time in its own minimax
and prints every position that notices, by the moves tried there or by the
root's score. Each of the 22 faults is noticed. Recorded on 2026-12-17:

| Fault | Positions that differ by moves | By score | One that notices |
|---|---|---|---|
| Keeps every capture, as on the base | 13 | 5 | `eligible-quiescence-search` |
| Leaves out equal captures too | 4 | 4 | `equal-alone` |
| Leaves out every capture | 11 | 15 | `pinned-defender` |
| Leaves out only what loses more than 100 | 3 | 1 | `equal-winning-losing` |
| Leaves out losing captures in check | 4 | 2 | `in-check-losing-alone` |
| Leaves out losing captures inside the depth | 2 | 1 | `alone-inside-the-depth` |
| Leaves out losing captures at the root | 1 | 1 | `alone-at-the-root` |
| Applies the rule at the horizon only | 1 | 1 | `two-plies-past-the-horizon` |
| Applies the rule deeper than the horizon only | 12 | 4 | `alone-quiescence-search` |
| Values a promotion to a queen that takes nothing | 1 | 1 | `queen-promotion-into-attack` |
| Leaves out promotions to a queen that take nothing | 3 | 4 | `queen-promotion-into-attack` |
| Counts no gain for a promotion | 1 | 1 | `capture-promotions` |
| Values every capture that promotes at -800 | 1 | 1 | `capture-promotions` |
| Counts a queen lost whatever the pawn promoted to | 1 | 0 | `capture-promotions` |
| Takes nothing en passant | 1 | 1 | `equal-en-passant` |
| Lets a pinned piece take back | 2 | 3 | `checkmate-by-capture` |
| Misses a revealed piece | 1 | 0 | `revealed-defender` |
| Counts with PeSTO's endgame values | 1 | 1 | `equal-alone` |
| Compares only the two pieces on a defended square | 4 | 3 | `defended-and-winning` |
| Keeps losing captures that give check | 6 | 2 | `losing-check` |
| Keeps losing captures that draw by material | 1 | 1 | `losing-capture-that-draws` |
| Calls it stalemate when nothing is left to try | 0 | 19 | `only-losing-captures` |

The two faults in promotion are not the same. The first gives all four captures
on g8 the value -800, whatever they gain. None is tried, and the score changes
from `cp -688` to `cp -687`. The second counts the right gain and then takes
900 for the piece taken back:

| Capture | Right value | Counting a queen lost |
|---|---|---|
| `h7g8q` | 300 + 800 - 900 = 200 | 300 + 800 - 900 = 200 |
| `h7g8r` | 300 + 400 - 500 = 200 | 300 + 400 - 900 = -200 |
| `h7g8b`, `h7g8n` | 300 + 200 - 300 = 200 | 300 + 200 - 900 = -400 |

It leaves out three captures and keeps `h7g8q`, which alone reaches the score.
The score stays `cp -688`, so only the moves played show this fault. The same
holds for the revealed piece.

These runs show that the positions can tell the faults apart. They show nothing
about fisher.

### What the search itself still has to show

The authors of the check and of the search owe these on disposable copies of
the search. Each has to fail for the reason named.

| Break in the search | Has to fail |
|---|---|
| Try losing captures again outside check | A play count in `eligible-quiescence-search`, where the score agrees, and the score of `alone-quiescence-search` |
| Leave out captures worth 0 | `equal-alone` and `equal-en-passant` |
| Leave out losing captures in check | `in-check-losing-alone` by score, `eligible-two-captures-in-check` by plays |
| Leave them out with one ply of depth left, or at the root | `alone-inside-the-depth`, `alone-at-the-root` |
| Apply the rule at the first ply of quiescence search only | `two-plies-past-the-horizon` |
| Ask for a value of a promotion that takes nothing, or drop it | `queen-promotion-into-attack` |
| Take a queen for any promoted piece taken back | The plays in `capture-promotions`. The score agrees |
| Score a position with nothing left to try as a draw or a loss | `only-losing-captures` |
| Change the order of two moves that stay | The order in `equal-winning-losing` |
| Put losing captures last in check | The order in `eligible-two-captures-in-check`, compared with the base |
| Break the rule in the Rust minimax and not in the search, then the reverse | The comparison between the two |

Faults inside the static exchange value itself already fail on the rows of
[`chosen.tsv`](../static-exchange-evaluation/chosen.tsv).

## What these files do not settle

- **Whether the rule plays stronger.** A match judges whether the nodes it saves
  are worth what it misses.
- **How many nodes a search takes.** No count here is an expectation.
- **The order of the moves in the 10 positions with `-`.** It comes from the
  base, as above.
- **Other expectations.** The node corpus, `past-the-horizon/root-scores.tsv`
  and the UCI sessions have their own authors under fisher-d4k.1.
- **The glossary.** Its entry for quiescence search says that the side to move
  may try the captures. The rule narrows that, and the change that activates
  the rule has to say so.

## Digests

SHA-256, from the repository root with `shasum -a 256 <path>`.

| Path under `verification/expectations/` | SHA-256 |
|---|---|
| `losing-captures/derive.py` | `e84acace7d626ddcb1afc2c8d7f9cfb57b5e04001da41adfc2f5e0c829feeb16` |
| `losing-captures/witness.py` | `ab8d8214acf7dfc582239c08d1f952c7a8d7f105b6fd941af4943e35d66bed0a` |
| `losing-captures/sites.tsv` | `3dddf44d4a426f862b1dc6056d330523735d1355f4dfeb8fc93932a4415bba06` |
| `losing-captures/kept.tsv` | `22ed8ba98404fe49bc1169ebe37cec25b014b5e084b748ff4cb6259d73cdae09` |
| `losing-captures/left-out.tsv` | `63385416092e7e1bd9c8feb2b529bdb7a9e2455e994d59d0d6081360f439268b` |
| `static-exchange-evaluation/exchange.py` | `3a40b90fd854a90630603f11185f9c28decab82d36f20bc9c9ccb57b717fc996` |
| `static-exchange-evaluation/alone.tsv` | `11c9638cb73377edb36a24aa769ef02ad34c47a2aa9a818384fe13761ecb073f` |
| `static-exchange-evaluation/eligible.tsv` | `bec3182091aa8e9c49d27090bd7c857a4b5c1c27aa9137115855353e12b9a95c` |
| `searchmoves/reference.py` | `938850980faaf1ce9d75d8710fe00afaa5d53d6aeedb838a8c9cc936e00376b8` |
| `piece-square-tables/pesto.py` | `d2e5d475df26bf245acef4f36d750c8ee472a81ec12f757bed049e54a683a50a` |
| `piece-square-tables/pesto.tsv` | `91207383c9622fd44a5699da6f28bc7590b5f30727fe57d77c04c2a9ca3ac47d` |

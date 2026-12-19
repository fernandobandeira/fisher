# A remembered score at another halfmove clock

**Dormant.** fisher-3awv.1 stages independent expected values for the bug
fisher-3awv, measured against `main` at
`2f507150316536277c01e3fe6514d5bb8dd2738b`. No check reads this
directory. Nothing here is a verifier, a search change or a choice of fix.
The author implements nothing in fisher-3awv. No expected value came from
fisher's output.

The position hash leaves out the halfmove clock (GLOSSARY: Position hash).
So the transposition table can hand a score found at one clock to the same
placement at another clock. In both directions that crosses the fifty-move
rule. A mate found at a low clock can be reported where the fifty-move rule
draws first, and a draw found near 100 can hide a mate or a material win at a
low clock. The table also crosses the Syzygy probe condition of D128 (a probe
needs a halfmove clock of 0). Each case below sends a seed search, then a root
search that reaches the seed's placement at another clock.

## Files

| File | What it holds |
|---|---|
| [`cases.tsv`](cases.tsv) | The 28 staged cases: seed, root, the listed root moves, and the expected depth-1 and depth-2 scores and best move. |
| [`rules.txt`](rules.txt) | The rules proof: every reply enumerated for each mate, draw by rule and table draw that the values rest on. |
| [`stockfish.txt`](stockfish.txt) | Stockfish 19's scores and order for the eight distinct roots: the separate reference for what the rules decide. |
| [`reproduction.txt`](reproduction.txt) | Discovery and reproduction only: fisher's output at `2f507150` and `783650bb`, beside the staged values. |
| [`sources.sha256`](sources.sha256) | Digests of the inputs the derivation reads outside this directory. |
| `derive.py`, `reference.py`, `tables.py`, `minimax.py`, `rules.py`, `stockfish.py`, `reproduce.py` | The scripts that produce the files above. |

Reproduce from the repository root with python-chess 1.11.2 (`pip install
chess==1.11.2` in a fresh virtual environment, then `-I` for every script):

```sh
shasum -a 256 -c verification/expectations/halfmove-clock-reuse/sources.sha256
cd verification/expectations/halfmove-clock-reuse
python3 -I derive.py > cases.tsv        # stops if the two minimax walks differ
python3 -I rules.py > rules.txt
python3 -I stockfish.py "$(command -v stockfish)" > stockfish.txt
python3 -I reproduce.py ../../../target/release/fisher   # reproduction only
```

Each regenerated file must be byte-identical to the staged one, except
`stockfish.txt` and `reproduction.txt`, which record a run of a binary.

## Discovery and derivation

The two are separate. Discovery found inputs. Derivation chose the values.

**Discovery.** The coordinator of fisher-d4k found witnesses 1 to 4
(`discovered_by` = `coordinator` in `cases.tsv`). They compared retained
and cleared sessions on fisher release builds at `2f507150` and `783650bb`,
which predates iteration 17. Witnesses 2 to 4 came from an exploratory random
UCI differential (rows 2 and 3) and a targeted comparison that Fable proposed
(row 4). The stager added the other inputs from the rules
(`discovered_by` = `stager`): the nearby clocks, the reversed clock direction,
the checkmate on the hundredth ply, and the mirrored colors.
`reproduction.txt` records fisher's output for every case and form at both
revisions. It shows where today's fisher fails. It supplies no value.

**Derivation.** Every value in `cases.tsv` is a property of the root alone. An
earlier `go` decides only what the transposition table holds, and in exact
mode it must not change a finished depth's best move or root scores. The
values come from four sources, none of them fisher:

1. **The rules** (`rules.py`, `rules.txt`). Exhaustive over every legal move
   at each step named, with no evaluation.
2. **Two separately written depth-limited minimax walks** (`reference.py` or
   `tables.py`, and `minimax.py`). They give the exact depth-1 and depth-2
   scores. `reference.py` and `tables.py` run the archived
   `searchmoves/reference.py` and `syzygy/search/reference.py` with
   `--past-the-horizon --evaluation=tables`. Each applies in memory the one
   D198 line change that `past-the-horizon/iteration-17/DERIVATION.md`
   gives, and checks the line before changing it. `minimax.py` was written
   from the glossary and the decisions without importing either. The two
   share only python-chess, PeSTO (`pesto.py`) and the exchange value
   (`exchange.py`). `derive.py` stops if they differ for any root move at
   either depth. They agree on all 28 roots.
3. **D73** for the reported order when root moves have equal scores: the
   root move of the last finished depth stays first while it is still equal
   best, and the others keep legal order.
4. **Stockfish 19** (`stockfish.txt`, depth 18, one thread) as the separate
   reference for each value the rules decide: a mate distance, a draw by the
   fifty-move rule, by insufficient material or by the tables, and the order
   these give. Stockfish searches much deeper than depth 2 and evaluates
   differently, so it is no witness for a depth-2 centipawn score.

## The witnesses

The same facts hold for each witness's mirrored case. `Board.mirror`
exchanges the colors and reflects the ranks. `rules.txt` proves witness 1's
mirror separately.

### Witness 1: a mate across the hundredth ply

Seed `q6k/8/4Q1K1/p2r4/8/8/8/2B5 w - - 0 1`, `go depth 1`. Root
`q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - C 1`, `go depth 2 searchmoves a5a4 d8d5`
(and `d8e8` at C = 98). After `d8d5` the root reaches the seed's placement
at clock C + 1.

- **a5a4 is a forced mate at every clock.** The pawn move sets the clock
  to 0. No White reply mates at once. `c1b2+` leaves the single legal
  reply `d8d4`, and `b2d4` mates. Shortest: 3 plies, `mate -2`.
- **d8d5 at clock 96 is a forced mate too.** `c1b2+` (98) leaves both rook
  blocks `d5d4` and `d5e5` (99), and `b2d4` and `b2e5` mate. A capture that
  checkmates stands whatever the clock. So both root moves score `mate -2`,
  and D73 keeps the depth-1 best `a5a4` first. Clock 95 is the same.
- **d8d5 at clocks 97 to 99 is not lost.** At 97, `rules.txt` lists all 30
  White replies with a Black reply that holds against each:
  - 27 of them, `c1b2+` and its two rook blocks included, leave a Black
    reply that reaches clock 100 without checkmate. That is a draw by the
    fifty-move rule.
  - `e6g8+` and `e6e8+` leave only captures of the queen, and `e6d5` is
    itself a capture that `a8d5` answers. Each leaves White a king and a
    bishop. That material has no forced checkmate within 9 plies, and it can
    never force one: a lone bishop mates only when the defender's own men
    take the king's flight squares, and the defender need not allow that.
    Stockfish 19 scores `d8d5` `cp 0`.

  No White reply checkmates. At 98 every White move but `e6d5` reaches 100
  at once. At 99 `d8d5` itself reaches 100.
- **The hundredth ply.** At clock 98, `d8e8` is answered by `c1b2`, which
  checkmates on the hundredth ply. The checkmate stands: `mate -1`.
- **Depth-2 value of d8d5.** It is `cp 0` at 97 to 99. Both walks agree.
  The minimum of 0 comes from White's checks whose every reply is a draw by
  rule (`c1b2+` above). Standing pat holds every other reply at or above 0
  for Black.

The seed placement at clock 0 is a forced mate in 3 plies for White
(`c1b2+`, either block, the capture mates). That is the score the table
remembers. At root clocks 97 to 99 it is wrong.

### Witness 2: a draw near 100 reused at clock 1, no mate

Seed `3K4/1k6/8/8/2B4r/8/8/8 w - - S 1` (S = 97, 98, 99), `go depth 1`. Root
`3K4/1k6/8/8/2B2r2/8/8/8 b - - 0 1`, `go depth 2 searchmoves f4f3 f4h4`.
After `f4h4` the root reaches the seed's placement at clock 1.

- `f4f3` loses the rook. `c4d5+` leaves four king moves, each allows
  `d5f3`, and a king and bishop against a king is insufficient material: `cp 0`.
- `f4h4` keeps the rook: `cp 199` at depth 2. Stockfish agrees on the order
  (`f4h4` `cp 14` over `f4f3` `cp 0` at depth 18).
- With the seed at 98, 235 of its 239 two-ply sequences reach clock 100
  without a capture. The other four are Black taking the bishop, and White
  need not allow that. So White draws by rule from the seed there, and the
  table carries that 0 to clock 1. At 97 no sequence reaches 100 in two
  plies.

### Witness 3: checks and countercheck reach 100 only at the seed's clock

Seed `1K6/8/1k6/1r6/8/2B5/8/8 w - - S 1` (S = 96, 97, 98), `go depth 1`. Root
`1K6/8/1k6/3r4/8/2B5/8/8 b - - 0 1`, `go depth 2 searchmoves b6b5 d5b5`.
After `d5b5` the root reaches the seed's placement at clock 1.

- At seed clock 97, `c3d4+` (98) has four legal replies. Each of the three
  king moves `b6c6`, `b6a6` and `b6a5` (99) uncovers check from the rook on
  b5, and every legal White reply is quiet and reaches 100. The block
  `b5c5` is different: White can reset the clock with `d4c5`. Of the
  seed's whole three-ply tree, 1,378 of 1,416 sequences end in a draw by
  rule at 97 and at 98, and none at 96 (`rules.txt`). This case catches a
  repair that judges the clock only along the principal variation, or that
  is off by one ply.
- Expected at depth 2: `d5b5` `cp 197`, `b6b5` `cp 178`. Only the two
  walks give these. Stockfish at depth 18 prefers `b6b5` (31 against 26),
  which is a deeper question and not this one.

### Witness 4: a remembered score preempts a Syzygy probe at clock 0

`setoption name SyzygyPath value verification/fixtures/syzygy`. The largest
table there has four pieces. Seed `8/5R2/8/8/6r1/3K4/k7/8 b - - 0 1`,
`go depth 2 searchmoves a2a3`. Root `8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1`,
`go depth 2 searchmoves g4g3 a2a3`.

- The seed's `a2a3` is a quiet king move (clock 1). The root's `a2a3`
  captures the bishop (clock 0) and reaches the same placement and side to
  move.
- The root has five pieces, so it is outside the tables and probing below it
  stays on (D137). Its child after `a2a3` has a clock of 0, a remaining depth
  of 1 and four pieces. D128 probes it, and the KRvKR table gives WDL 0
  and DTZ 0. So `a2a3` scores exactly `cp 0`.
- No reply to `g4g3` resets the clock, so nothing below `g4g3` is probed
  inside the depth: `cp -15`. Stockfish with the same tables scores `a2a3`
  `cp 0`. It scores `g4g3` 0 as well, deeper.

## Expected values

`cases.tsv` holds them. In short (depth 2, reported order; the mirrored cases
carry the mirrored moves):

| Cases | Root clock | Expected at depth 2 | Best move |
|---|---|---|---|
| `w1-97` | 97 | d8d5 cp 0, a5a4 mate -2 | d8d5 |
| `w1-98-hundredth-ply` | 98 | d8d5 cp 0, a5a4 mate -2, d8e8 mate -1 | d8d5 |
| `w1-99` | 99 | d8d5 cp 0, a5a4 mate -2 | d8d5 |
| `w1-96-control`, `w1-reverse-96` | 96 | a5a4 mate -2, d8d5 mate -2 | a5a4 |
| `w1-95-control`, `w1-reverse-95` | 95 | a5a4 mate -2, d8d5 mate -2 | a5a4 |
| `w2-97`, `w2-98`, `w2-99` | 0 | f4h4 cp 199, f4f3 cp 0 | f4h4 |
| `w3-96`, `w3-97`, `w3-98` | 0 | d5b5 cp 197, b6b5 cp 178 | d5b5 |
| `w4-tables` | 0 | a2a3 cp 0, g4g3 cp -15 | a2a3 |

The reversed seeds are the seed placement at clock 98 for root clock 96
and at 97 for 95. There the seed is a draw by rule and the root a mate.

## Activation guidance

How a verifier is built and where it runs belongs to its own slice. These
are the observations the staged values support, and their limits.

- **Forms.** Run every case in five forms, each a fresh process with the
  default `Hash`, waiting for `bestmove` after every `go`:
  - `retained`: `ucinewgame`, the seed, then the root.
  - `retained-N`: `retained` with `setoption name MultiPV value N` first,
    N the number of listed moves.
  - `cleared`: `retained` with `ucinewgame` between the searches.
  - `fresh`: the root alone.
  - `fresh-N`: the root alone at MultiPV N.

  A case with tables sets `SyzygyPath` before the first `ucinewgame`.
  `reproduce.py` shows the commands.
- **What to compare.** Compare the root search only. Its `bestmove` must be
  the staged best move. At the last finished depth (2), the variations with
  `multipv` 1 to N must name the staged root moves in the staged order,
  each with its staged score. At MultiPV 1, compare variation 1 alone. Its
  first move is the best move, and D48 keeps it the same at MultiPV N.
- **What not to compare.** Do not compare principal variations beyond their
  first move: legal replies with equal scores can differ between forms, and
  this staging claims nothing about them. Do not compare node counts, times
  or the seed search's output.
- **Which cases fail today.** At both revisions, only the `retained` form at
  MultiPV 1 differs. It differs on `w1-97`, `w2-98`, `w3-97`, `w3-98`,
  `w4-tables` and their mirrors (`reproduction.txt`). The other 18 cases,
  and every other form, agree today. They are controls: a repair must keep
  them, at the boundary clocks 95 to 99, on the hundredth-ply checkmate, in
  the reversed direction and in both colors.
- **Unchanged activation.** Activate the staged files unchanged and compare
  them with this commit. When the fix lands, the activating change updates
  the [expectations guide](../README.md), outside this directory.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Each staged root's depth-2 scores, reported order and best move follow from the rules, D73 and the documented exact-mode search at the clock in hand | The two walks differ, the rules proof finds a defence or alternative it missed, or Stockfish 19 disagrees on a value the rules decide | `rules.txt`, `reference.py`/`tables.py` and `minimax.py`, D73, `stockfish.txt` | 28 of 28 roots agree in both walks; Stockfish agrees on every value the rules decide | 2f507150 |
| The staged cases fail today for the intended reason and only there | A `retained` MultiPV 1 case named above agrees with the staged values, or another form or case differs | `reproduction.txt` against the values in `cases.tsv` | 20 of 140 runs differ at each revision, all `retained` at MultiPV 1, identically at both | 2f507150, 783650bb |
| The staging changes nothing outside this directory and preserves every input it reads | The diff touches another path, or a digest in `sources.sha256` fails | `git diff --stat`, `shasum -c sources.sha256` | Additions here only; all 8 digests match | 2f507150 |

Open:

- A centipawn score at depth 2 rests on the two walks alone. Both use the
  same PeSTO tables and exchange value, so a mistake shared by those two
  modules would not show. Stockfish witnesses the rules-decided values
  only: witness 3's order is not one of them.
- The "no forced checkmate" step for a king and bishop is exhaustive to 9
  plies, and beyond that rests on the chess argument above and on
  Stockfish. The depth-2 values need only the 9 plies.
- Controls fail today on no build. Showing that each one catches a
  deliberately broken copy belongs to the verifier slice. Two examples of
  such a copy: one that scores clock 100 as a draw before checking for
  checkmate, and one that compares clocks only along the principal
  variation.
- Repetition (D117, D191, D195) is out of scope. Each root is sent without
  moves, and in a one-off run on 2026-12-19, with python-chess's
  `is_repetition` wrapped to count second occurrences, `derive.py`'s two
  walks met no position twice on any path. The wrapper is not committed.

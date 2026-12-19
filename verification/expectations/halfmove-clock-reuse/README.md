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
| [`stockfish.txt`](stockfish.txt) | Stockfish 19's depth-18 scores and order for the eight distinct roots: the separate reference for the mate distances and draws the rules decide, and for nothing else. |
| [`reproduction.txt`](reproduction.txt) | Discovery and reproduction only: fisher's output at `2f507150` and `783650bb`, beside the staged values. |
| [`sources.sha256`](sources.sha256) | Digests of the inputs the derivation reads outside this directory. |
| [`branches.txt`](branches.txt) | Witness 1: how each White reply to `d8d5` gets its depth-2 value (terminal draw, standing pat, captures, evasions). |
| `derive.py`, `reference.py`, `tables.py`, `minimax.py`, `rules.py`, `branches.py`, `stockfish.py`, `reproduce.py` | The scripts that produce the files above. |

Reproduce from the repository root with python-chess 1.11.2 (`pip install
chess==1.11.2` in a fresh virtual environment, then `-I` for every script):

```sh
shasum -a 256 -c verification/expectations/halfmove-clock-reuse/sources.sha256
cd verification/expectations/halfmove-clock-reuse
python3 -I derive.py > cases.tsv        # stops if the two minimax walks differ
python3 -I rules.py > rules.txt
python3 -I branches.py > branches.txt
python3 -I stockfish.py "$(command -v stockfish)" > stockfish.txt
python3 -I reproduce.py self-test
python3 -I reproduce.py summarize reproduction.txt
```

Each regenerated file must be byte-identical to the staged one, except
`stockfish.txt` and `reproduction.txt`, which record a run of a binary.
`reproduce.py run <revision> <binary>` writes one revision's block of
`reproduction.txt`. `reproduce.py summarize reproduction.txt` recounts the
record. `reproduce.py self-test` shows that the comparison rejects
truncated, repeated, extra, shallow or malformed transcripts, and that
`summarize` rejects tampered records.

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

**Derivation.** Every value in `cases.tsv` is computed from the root alone,
at the root's own halfmove clock. The seed decides only what the
transposition table holds. For these staged roots, and for the best move and
root scores at depth 2 only, fisher-3awv claims the seed must not change the
result. This staging claims nothing about other roots, about principal
variations beyond their first move, or about reuse across repetition
(D117, D191, D195). The values come from four sources, none of them fisher:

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
   reference for the values the rules decide: a mate distance, and a draw by
   the fifty-move rule, by insufficient material or by the tables.
   Stockfish searches much deeper than depth 2 and evaluates differently.
   It is no witness for a depth-2 centipawn score, and none for an order
   that the rules do not decide:
   - **Witness 1:** it decides the order at clocks 97 to 99 (a draw over a
     mate). At 95 and 96 both moves are `mate -2`. The staged order there
     follows D73, while Stockfish lists `d8d5` first.
   - **Witness 2:** the staged order is not decided by a rule. Stockfish's
     preference for `f4h4` matches it by coincidence. With the fixture
     tables, which these sessions do not load, both `f4f3` and `f4h4` lead
     to WDL 0 and DTZ 0.
   - **Witness 3:** Stockfish reverses the staged order. Both root moves
     lead to WDL 0 and DTZ 0 in the fixture tables, and these sessions do
     not load them either.
   - **Witness 4:** Stockfish scores both root moves 0. It witnesses
     `a2a3`'s table draw only.

## The witnesses

The same facts hold for each witness's mirrored case. `Board.mirror`
exchanges the colors and reflects the ranks. `rules.txt` proves witness 1's
mirror separately.

### Witness 1: a mate across the hundredth ply

Seed `q6k/8/4Q1K1/p2r4/8/8/8/2B5 w - - 0 1`, `go depth 1`. Root
`q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - C 1`, `go depth 2 searchmoves a5a4 d8d5`
(and `d8e8` at C = 98). After `d8d5` the root reaches the seed's placement
at clock C + 1.

Every "no forced checkmate" below is finite: within 9 plies of the root
move, checked over every legal move. That bound is enough for what is
staged. Refuting `mate -2` needs only 3 plies, and the depth-2 values come
from the two walks.

- **a5a4 is a forced mate at every clock.** The pawn move sets the clock
  to 0. No White reply mates at once. `c1b2+` leaves the single legal
  reply `d8d4`, and `b2d4` mates. Shortest: 3 plies, `mate -2`.
- **The root boundary: d8d5 is mated at clocks 95 and 96, not from 97.** At
  root clock 96, `c1b2+` (98) leaves both rook blocks `d5d4` and `d5e5`
  (99), and `b2d4` and `b2e5` mate. A checkmating capture resets the
  clock, and a checkmate stands in any case. So both root moves score
  `mate -2`, and D73 keeps the depth-1 best `a5a4` first. Clock 95 is the
  same. From root clock 97, each block is the hundredth ply.
- **The seed boundary: the seed placement is a mate for White up to clock
  97, and not from 98.** At seed clock 97, `c1b2+` (98) and either block
  (99) still leave the checkmating capture. At seed clock 98 both blocks
  reach 100 without checkmate. At 99, `c1b2+` itself reaches 100.
  `rules.txt` derives both boundaries in both colors.
- **d8d5 from root clock 97: every White reply, finite.** `rules.txt` lists
  all 30 White replies after `d8d5` (clock 98). Two kinds of branch end
  with no forced checkmate within the bound:
  - **27 replies:** quiet moves, and checks with a quiet evasion (`c1b2+`,
    `e6c8+`, `e6e5+`, `e6f6+`, `e6h3+`). Black has a reply that is neither
    a capture nor a pawn move. It reaches clock 100 in a position that is
    not checkmate, which is a terminal draw by the fifty-move rule.
  - **3 replies:** `e6g8+` and `e6e8+` allow only captures of the queen
    (`h8g8` or `a8g8`, and `a8e8`). `e6d5` is itself a capture (clock 0).
    For each, `rules.txt` lists every Black reply with White's material
    after it, and whether White then forces checkmate within the 7 plies
    left. After every capture of the queen White has a king and bishop and
    no forced checkmate within 7 plies. After `e6d5`, `a8d5` leaves the
    same. So does `a8g8`, `a8e8` or `a8a6`, though White keeps the queen.
    Several other Black replies do lose to a forced checkmate, so Black
    must choose one of those four.

  No White reply checkmates. These finite facts are all that the staged
  values need. This staging does not claim that `d8d5` draws with best
  play.
- **d8d5 at root clocks 98 and 99: terminal draws.** At 98 (clock 99),
  every White reply except `e6d5` reaches clock 100 and is not checkmate,
  so that position is a terminal draw before any Black reply. `e6d5` is
  handled as at 97. At 99, `d8d5` itself reaches clock 100, not
  checkmate: a terminal draw, and no reply is played.
- **The hundredth ply.** At clock 98, `d8e8` is answered by `c1b2`, which
  checkmates on the hundredth ply. The checkmate stands: `mate -1`.
- **The depth-2 value of d8d5 is `cp 0` at root clocks 97 to 99.** Both
  walks agree, and `branches.txt` shows each branch. At 97, Black's position after White's reply (ply 2) is at
  the horizon. Out of check, Black may stand pat on the evaluation or play
  a capture with an exchange value of 0 or more. In check, Black has no
  standing pat and plays every evasion. After `c1b2+`, `e6f6+` or `e6h3+`,
  every evasion reaches clock 100, so each of those branches is exactly 0
  and `d8d5` scores at most 0. The walks score each of the other 27 White
  replies above 0 for Black. At 98, every reply except `e6d5` is a terminal
  draw at ply 2. After `e6d5` Black is not in check. Standing pat alone
  gives `cp -315` (White has taken the rook), and the recapture `a8d5`,
  with an exchange value of 0 or more, gives `cp 725`. So that branch is
  `cp 725`. Standing pat is an option only out of check. After `e6g8+` and
  `e6e8+` at 97, Black must capture the queen (`cp 1190`, `cp 1193`). At
  99 the child is terminal.

The seed at clock 0 is a mate for White in 3 plies: `c1b2+`, either block,
then the checkmating capture. That is the score the table remembers. At root
clocks 97 to 99 it is wrong.

### Witness 2: a draw near 100 reused at clock 1, no mate

Seed `3K4/1k6/8/8/2B4r/8/8/8 w - - S 1` (S = 97, 98, 99), `go depth 1`. Root
`3K4/1k6/8/8/2B2r2/8/8/8 b - - 0 1`, `go depth 2 searchmoves f4f3 f4h4`.
After `f4h4` the root reaches the seed's placement at clock 1.

- `f4f3` loses the rook. `c4d5+` leaves four king moves, each allows
  `d5f3`, and a king and bishop against a king is insufficient material: `cp 0`.
- `f4h4` keeps the rook: `cp 199` at depth 2, from the two walks. Stockfish
  also puts `f4h4` first (`cp 14` against `cp 0` at depth 18), but no rule
  decides that order (see Derivation, item 4).
- The seed's two-ply tree, each sequence stopped at its first terminal
  position (checkmate first, then stalemate, the fifty-move rule,
  insufficient material):
  - at seed clock 97, all 239 sequences are live at ply 2;
  - at 98, 235 reach the fifty-move rule at ply 2 and 4 are live (Black
    takes the bishop, which White need not allow);
  - at 99, all 14 White moves reach the fifty-move rule at ply 1.

  So from 98 White draws by rule from the seed, and the table carries that
  0 to clock 1.

### Witness 3: checks and countercheck reach 100 only at the seed's clock

Seed `1K6/8/1k6/1r6/8/2B5/8/8 w - - S 1` (S = 96, 97, 98), `go depth 1`. Root
`1K6/8/1k6/3r4/8/2B5/8/8 b - - 0 1`, `go depth 2 searchmoves b6b5 d5b5`.
After `d5b5` the root reaches the seed's placement at clock 1.

- At seed clock 97, `c3d4+` (98) has four legal replies. Each of the three
  king moves `b6c6`, `b6a6` and `b6a5` (99) uncovers check from the rook on
  b5, and every legal White reply is quiet and reaches 100. The block
  `b5c5` is different: White can reset the clock with `d4c5`. At seed
  clock 98 every reply to `c3d4+` already reaches 100, so no White reply is
  played. The seed's three-ply tree, each sequence stopped at its first
  terminal position (`rules.txt`):
  - at seed clock 96: 1,416 sequences, 27 insufficient material at ply 3
    and 1,389 live;
  - at 97: 1,416 sequences, 1,378 fifty-move rule at ply 3, 27
    insufficient material at ply 3 and 11 live;
  - at 98: 169 sequences, 158 fifty-move rule at ply 2 and 11 live at
    ply 3.

  This case catches a repair that judges the clock only along the
  principal variation, or that is off by one ply.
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
- **The seed differs in probing context as well as clock.** The seed root
  has four pieces and is in the tables. Every root probe succeeds, so D137
  ranks it by the tables and turns probing below it off (`rules.txt`).
  Its child after `a2a3` is therefore searched without the tables, whatever
  its clock. `tables.py` gives `a2a3` `cp -25` at depth 2 there, which is
  +25 for White at the child. The seed's root score comes from the ranking
  instead. So this case changes two things at once, the probing context
  (off against on) and the clock (1 against 0), and it cannot isolate the
  clock. The coordinator accepted it on those terms under D200: it is a
  regression in which the clock goes from 1 to 0 and the probing context
  changes with it. fisher-18i8 covers a change of context at the same
  clock.
- **Observed, not expected.** In the discovery runs, the seed reports
  `cp 0` with `tbhits 1`. The failing retained root reports `tbhits 0` at
  depth 2, and the fresh root `tbhits 1`. The count of probes is fisher's
  own output and is not staged.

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

Clock directions, from the two boundaries above:

- **`w1-reverse-96` reverses the direction.** Its seed is at clock 98,
  where the seed is not a mate. Its root at 96 reaches the placement at 97,
  where it is a mate.
- **`w1-reverse-95` does not.** Its seed is at clock 97, still a mate, and
  its root at 95 reaches the placement at 96, also a mate. It is a control
  in which the seed and the child are both mates at different clocks.
- **`w1-97` to `w1-99`** take the other direction: the seed at 0 is a mate,
  and the child at 98 to 100 is not.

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
- **Which cases fail today.** At each revision, 10 of the 140 runs differ.
  All 10 are the `retained` form at MultiPV 1, on `w1-97`, `w2-98`, `w3-97`,
  `w3-98`, `w4-tables` and their mirrors, and the same 10 at both revisions.
  `reproduce.py summarize reproduction.txt` recounts this and fails if the
  record disagrees. The other 18 cases, and every other form, agree today. They are controls: a repair must keep
  them, at the boundary clocks 95 to 99, on the hundredth-ply checkmate, in
  the reversed direction and in both colors.
- **Unchanged activation.** Activate the staged files unchanged and compare
  them with this commit. When the fix lands, the activating change updates
  the [expectations guide](../README.md), outside this directory.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Each staged root's depth-2 scores, reported order and best move follow from the rules, D73 and the documented exact-mode search at the clock in hand | The two walks differ, the rules proof finds a defence or alternative it missed, or Stockfish 19 disagrees on a value the rules decide | `rules.txt`, `reference.py`/`tables.py` and `minimax.py` (with `branches.txt` for witness 1), D73; `stockfish.txt` for rules-decided values only | 28 of 28 roots agree in both walks. Stockfish agrees on every mate distance and draw the rules decide. It witnesses no depth-2 centipawn score and no order beyond witness 1 at clocks 97 to 99 | 2f507150 |
| The staged cases fail today for the intended reason and only there | A `retained` MultiPV 1 case named above agrees with the staged values, or another form or case differs | `reproduction.txt` against the values in `cases.tsv`, under the strict comparison in `reproduce.py` (requested final depth, ranks 1 to K once each, moves, scores, bestmove); `reproduce.py summarize` | 10 of 140 runs differ at each revision (20 of 280 in all), all `retained` at MultiPV 1, the same 10 at both; the self-test rejects 14 broken transcripts and 4 tampered records | 2f507150, 783650bb |
| The staging changes nothing outside this directory and preserves every input it reads | The diff touches another path, or a digest in `sources.sha256` fails | `git diff --stat`, `shasum -c sources.sha256` | Additions here only; all 8 digests match | 2f507150 |

Open:

- A centipawn score at depth 2 rests on the two walks alone. Both use the
  same PeSTO tables and exchange value, so a mistake shared by those two
  modules would not show. Stockfish witnesses the rules-decided values
  only: witness 3's order is not one of them.
- Every "no forced checkmate" statement is bounded at 9 plies from the
  root move. Nothing here claims that `d8d5` draws with best play.
  Stockfish's `cp 0` for it at depth 18 is a bounded search and no proof.
- Witness 4 changes the probing context (D137) and the clock together, so
  it cannot show that the clock alone causes its difference. fisher-18i8
  covers the context alone.
- Controls fail today on no build. Showing that each one catches a
  deliberately broken copy belongs to the verifier slice. Two examples of
  such a copy: one that scores clock 100 as a draw before checking for
  checkmate, and one that compares clocks only along the principal
  variation.
- Repetition (D117, D191, D195) is out of scope. Each root is sent without
  moves, and in a one-off run on 2026-12-19, with python-chess's
  `is_repetition` wrapped to count second occurrences, `derive.py`'s two
  walks met no position twice on any path. The wrapper is not committed.

# A remembered mate after a repeated position

**Dormant.** Staged on 2026-12-25 for fisher-wrmg.1 against main
`bd2323654a79c90736254bb4bf3f132c53bb79d1`. No test reads these files yet. The
author writes neither the verifier nor the fix (D192). No expected value comes
from fisher's output or from any trial build of a fix.

fisher can report a forced mate that the defender avoids. The mate was true
when it was remembered. Later in the game a position on the way to it has
already occurred twice, so playing it again is a draw.

## The rule

Fernando approved it on 2026-12-25 (Q3 for fisher-wrmg). It narrows D117 in
both settings of `SelectiveSearch`:

> withholding a saved mate score when a position has already repeated since the
> last pawn move or capture. Fisher would still use the saved move for ordering
> and reuse ordinary scores as before.

fisher-wrmg.1 gives the detail the files follow:

- **Which positions count.** The supplied FEN, the played moves, the root, the
  path and the current position, each once, from the position the last capture or
  pawn move reached. Any one of them occurring twice is enough. It need not be
  the current one.
- **Which scores.** An ordinary search score of either sign, exact or a bound,
  whose stored size is 99,745 to 100,000. The size is judged before the
  receiving ply is taken off.
- **What stays.** The remembered move, every other score, and D117, D128 and
  D200.

## Files

| File | What it holds |
|---|---|
| [`sessions.tsv`](sessions.tsv) | 10 sessions: the 5 of fisher-wrmg and the same with the colors exchanged |
| [`root-mates.tsv`](root-mates.tsv) | The shortest forced mate after every root move, up to 9 plies, with the supplied game counted |
| [`claims.tsv`](claims.tsv) | 39 reported mates, each proved or not. They test a verifier's judge |
| [`histories.tsv`](histories.tsv) | 35 receiving games and paths, and whether a position repeats |
| [`reads.tsv`](reads.tsv) | 432 reads of one stored score, and what each must give |
| [`histories.py`](histories.py) | The cases written by hand, each with its expected outcome |
| [`derive.py`](derive.py) | The derivation, its checks and its controls |
| [`stockfish.txt`](stockfish.txt) | Stockfish 19's answers, from [`stockfish.py`](stockfish.py) |
| [`SHA256SUMS`](SHA256SUMS) | Digests of the files above |

## The sessions

Run each row in both settings of `SelectiveSearch`, with the default `Hash` and
no Syzygy tables. Wait for `bestmove` after every `go`. Use three forms, each in
a fresh process:

- **Warmed:** `earlier_multipv`, `earlier_position` and `earlier_go`, then
  `multipv`, `position` and `go`.
- **Cleared:** the same with `ucinewgame` between the two searches.
- **Fresh:** the second search alone.

Judge every searched `info` line of the second search that reports a mate, at
every place and every depth:

| Report | Proved when |
|---|---|
| `mate N` at any place | The reported move forces mate within 2N - 1 plies |
| `mate -N` at place 1 | Every eligible root move loses within 2N plies |
| `mate -N` at a lower place | The reported move loses within 2N plies |

- **A longer distance is not an error.** D143 allows one that is not the shortest.
- **Mates past 9 plies.** `root-mates.tsv` says `none-9`. Ask
  `derive.py --claim ROOT PLACE MOVE MATE`, which searches as far as the claim.
- **An early stop.** `stop_before_depth` says when `go mate 3 depth 5` may end
  before depth 5. White must finish: `d3d2` mates in 4 at best. **Black may stop,
  but only on `mate -3`**, which is true, because `a2b1` holds for 6 plies.
  Requiring depth 5 of Black would be wrong.
- **Not staged:** any centipawn score, the order of tied moves, a replacement
  move, or which proved mate comes third.

### Why the three reports are false

| Root | Report | Defence | After it |
|---|---|---|---|
| `black` | `mate -2`, a2b3 | a2b1 | None of 44 White moves mates within 3 plies. The shortest true report is `mate -3` |
| `white` | `mate 3`, d3d2 | a2b1 | The same position. The shortest true report is `mate 4` |
| `third` | `mate 3`, d1e2 at place 3 | b2b1 | None of 47 White moves mates within 3 plies. The shortest true report is `mate 4` |

With the game left out, d2d3 mates in time in the first two and e2d3 in the
third. Each reaches the supplied FEN's position for the third time.
`after-defence-short` is the same position as `after-defence` with nothing
repeated, and there d2d3 is `mate 2`.

## The reads

Each row of `reads.tsv` stores one score for the current position of a history
and reads it once, at the receiving `ply` and `clock` in `histories.tsv`.

- **`stored_score`** counts a mate from the position itself. `score` is what the
  read must return, counted from the root. `-` means no score, and `refused_by`
  names every rule that refuses it.
- **`withheld`** is the new rule. The others stay: `depth` and `guard` (D117),
  `clock` (D200), `probing` (D200, D128), and `window`, a score that does not
  reach alpha or beta.
- **`move`** is the remembered move. It must come back in every row that stores
  one, withheld or not. A direct probe stores none.
- **`within_probe_limit`** is an input: whether the position has few enough
  pieces to be probed.

| Group | Rows | What it isolates |
|---|---|---|
| `range` | 136 | 17 stored values, each as lower, upper and exact against both edges of the window, on one unique and one repeated history |
| `history` | 132 | Every history a search reads at, with a mate for each side and 99,744 for each side |
| `kept-rules` | 144 | Each rule that stays, allowed and refused, on unique and repeated histories |
| `probe` | 20 | A direct probe, read at clock 0 after a reset, and refused elsewhere |

- **The pairs.** In `histories.tsv`, each history named as a control has the same
  current position, clock and ply as the next row. Only the repeat differs.
- **The boundary.** 99,745 at ply 3 becomes 99,742, outside the range, and is
  still withheld. 99,744 is ordinary and is used.
- **The values are arithmetic.** The current positions do not have these mates,
  scores or lengths. Test the read itself with them, not a search.
- **Two histories are `drawn`.** There the current position is a second
  occurrence after the root or a third occurrence, so the search scores it 0
  before any read. They have no rows in `reads.tsv`. A test of the repeat alone
  can still use them.

## Sources

| Input | Used for |
|---|---|
| python-chess 1.11.2 | Legal moves, check, draws and repetitions |
| Stockfish 19 (`edb0d9db`), depth 26 | A second witness for the mates and repeats |
| Fernando's Q3 and fisher-wrmg.1 | The rule |
| D119, D121 | Draws by the third occurrence, and by the second after the root |
| D117, D128, D143, D200 in fisher-r6y | The rules that stay |
| `transposition_table.rs` (blob `ea72ffbb4f7b`) and `lib.rs` (blob `89c4b64e797d`) under `crates/search/src`, at `bd232365` | How a score is written: 100,000 less the plies to mate, up to 255 plies, and the table range 19,745 to 20,000 |

The last row is read from the source for units only. It decides no outcome.

## How it was checked

- **Two mate walks agree** on all 230 root moves, to 5 plies for a win and 6
  for a loss, and to 7 where a report is disputed. One plays every line with its
  whole move stack. The other remembers positions. The first also ran with
  D121's second occurrence as a draw, with the same distances.
- **Stockfish 19** gives the staged distance for 187 of those moves and none
  within 9 plies for 41. For d2f4 and d2g5 it found a mate one move longer. The
  whole-stack walk finds the staged one.
- **Repeats** are counted from the FEN fields, by python-chess's own count, and
  from Stockfish's position keys. All three agree on 35 histories.
- **The outcomes** were written by hand in `histories.py`. `derive.py` works them
  out from the rules and stops on any difference.
- **Controls.** `derive.py --controls` breaks one rule at a time. All 39 wrong
  forms of the rules change a read. With repetition ignored, all three false
  reports come out proved.

## What fisher does today

An observation, never an expected value. A release build of `bd232365` ran every
session in every form and both settings, 60 runs.

- **18 runs fail, all warmed:** 9 of the 10 sessions in each setting. The four
  `go mate` rows also stop early.
- **`third-place-mirror` passes warmed.** It is a control, not a regression.
- **All 40 cleared and fresh runs pass.** Black's `go mate 3 depth 5` stops there
  at depth 4 on `mate -3`.

## Limits

- `none-9` means no forced mate within 9 plies. It says nothing about later.
- Both walks and the text count use python-chess's moves. Stockfish is the only
  witness that does not.
- The sessions show false reports, not their cause. No row shows that the rule
  is enough for every game.
- A null move is not covered. The table gives and takes no score below one (D202).
- A read at ply 0 is not covered.

## Producing the files again

From the repository root, in a virtual environment with `chess==1.11.2`:

```sh
(cd verification/expectations/fisher-wrmg && shasum -a 256 -c SHA256SUMS)
python3 -I verification/expectations/fisher-wrmg/derive.py --check      # about 3 minutes
python3 -I verification/expectations/fisher-wrmg/derive.py --controls
python3 -I verification/expectations/fisher-wrmg/stockfish.py STOCKFISH
```

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The reads tell the approved rule from its wrong forms, and keep moves, ordinary scores, D117, D128 and D200 | A wrong form that changes no read, or an outcome that differs from the one written by hand | Q3, fisher-wrmg.1, D117, D128, D200 | 432 of 432 agree, 39 of 39 wrong forms change a read | bd232365 |
| `mate -2` for `black` and `mate 3` for `white` are false | One of 44 White moves after a2b1 mates within 3 plies with the whole game counted | python-chess, two walks; Stockfish 19 | None does. The shortest are `mate -3` and `mate 4` | bd232365 |
| `mate 3` for d1e2 in `third` is false at any place | One of 47 White moves after b2b1 mates within 3 plies | The same | None does. The shortest is `mate 4` | bd232365 |
| Every history repeats, or not, as staged | Another count from python-chess, or another pattern of Stockfish keys | GLOSSARY, Repetition | 35 of 35 agree in all three | bd232365 |
| The files are dormant and add nothing outside this directory | Another path in the diff, or a test that reads them | `git diff --stat` | Additions here only | bd232365 |

Open: the reads and sessions run against fisher are the verifier's to show.

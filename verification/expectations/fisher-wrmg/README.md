# A remembered mate after a repeated position

**Dormant.** Staged on 2026-12-25 for fisher-wrmg.1 against main
`bd2323654a79c90736254bb4bf3f132c53bb79d1`. No test reads these files yet. The
author writes neither the verifier nor the fix (D192). No expected value comes
from fisher's output or from any trial build of a fix.

fisher can report a forced mate that the defender avoids. The mate was true
when it was remembered. Later in the game a position on the way to it has
already occurred twice, so playing it again is a draw.

## The rule

Fernando approved it on 2026-12-25 (Q3 for fisher-wrmg, D204). It narrows D117 in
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
| [`root-mates.tsv`](root-mates.tsv) | The shortest forced mate after every move of 13 roots, up to 9 plies, with the supplied game counted |
| [`claims.tsv`](claims.tsv) | 61 reported mates, each proved or not. They test a verifier's judge |
| [`histories.tsv`](histories.tsv) | 39 receiving games and paths, and whether a position repeats |
| [`reads.tsv`](reads.tsv) | 452 reads of one stored score, and what each must give |
| [`sequences.tsv`](sequences.tsv) | 52 sequences of one write and three reads of the same table |
| [`histories.py`](histories.py) | The cases written by hand, each with its expected outcome |
| [`derive.py`](derive.py) | The derivation, its checks, its controls and the claim helper |
| [`king_and_queen.py`](king_and_queen.py) | King and queen against king, solved without python-chess |
| [`stockfish.txt`](stockfish.txt) | Stockfish 19's answers, from [`stockfish.py`](stockfish.py) |
| [`SHA256SUMS`](SHA256SUMS) | Digests of the files above |

**Run every read, every sequence and every session in both settings of
`SelectiveSearch`.** The rule is the same in both, so each row has one expected
outcome and must meet it twice.

## The sessions

Run each row in both settings of `SelectiveSearch`, with the default `Hash` and
no Syzygy tables. Wait for `bestmove` after every `go`. Use three forms, each in
a fresh process:

- **Warmed:** `earlier_multipv`, `earlier_position` and `earlier_go`, then
  `multipv`, `position` and `go`.
- **Cleared:** the same with `ucinewgame` and `isready` between the two searches.
  Wait for `readyok`.
- **Fresh:** the second search alone.

Judge every searched `info` line that reports a mate, **in both searches**, at
every place and every depth. `earlier_root` names the root of the first search
and `root` that of the second. The moves of the line must be legal from there
and end in checkmate at the reported distance (D143). The report must also be
proved, since a legal line to checkmate alone proves nothing:

| Report | Proved when |
|---|---|
| `mate N` at any place | The reported move forces mate within 2N - 1 plies |
| `mate -N` at place 1 | Every eligible root move loses within 2N plies |
| `mate -N` at a lower place | The reported move loses within 2N plies |

- **A longer distance is not an error.** D143 allows one that is not the shortest.
- **`none-9` is not a verdict.** It rules out a mate within 9 plies. A report
  that reaches further is neither accepted nor rejected by it
  ([below](#reports-past-9-plies)).
- **An early stop.** `stop_before_depth` says when `go mate 3 depth 5` may end
  before depth 5. White must finish: `d3d2` mates in 4 at best. **Black may stop,
  but only on `mate -3`**, which is true, because `a2b1` holds for 6 plies.
  Requiring depth 5 of Black would be wrong.
- **Not staged:** any centipawn score, the order of tied moves, a replacement
  move, or which proved mate comes third.

### Reports past 9 plies

`derive.py --claim ROOT PLACE MOVE MATE` answers for one report:

| Answer | Exit status | Meaning |
|---|---|---|
| `true` | 0 | Proved |
| `false` | 4 | Disproved |
| `indeterminate` | 3 | Not decided. The verifier must stop and say so, not pass or fail the report |
| none, with a message | 2 | A root, place, move or mate it cannot read. Status 1 is a crash |

It searches at most 15 plies and remembers at most 400,000 positions for each
root move, about a minute and a half. A mate found sooner proves any longer
report of it, so `mate 47` can be true. A loss at place 1 needs every eligible
root move, so it can take several minutes. These rows of `claims.tsv` test a
judge. Compare its `verdict` with theirs, not its reason:

| Move in `third` | Shortest | Reports |
|---|---|---|
| a5d8 | 9 plies, the last the table holds | `mate 5` true, `mate 4` false |
| a5a3 | 15 plies, `none-9` in the table | `mate 5` false from the table. `mate 7` false, `mate 8` and `mate 47` true, all three only from the helper |

The 15 plies have a second proof. The only legal reply to a5a3 is b2a3, which
leaves king and queen against king. `king_and_queen.py` solves every such
position and gives White exactly 13 more plies.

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

## The sequences

A refused read proves nothing if the table held no score. Each sequence of
`sequences.tsv` starts with an empty table and makes one write, through
`SearchProgress`, as the search does. Three reads follow, with no other write.

- **Two histories share the position.** They are a pair from `histories.tsv`,
  with the same clock and ply. One repeats a position and one does not.
- **Both orders.** Written under the repeat: refused, used under the unique
  partner, refused. Written under the unique history: used, refused, used. So a
  suppressed write, a deleted score or a rule that judges the writer's history
  fails.
- **Before every read, observe the entry.** The `stored_` columns must be in the
  table, score, bound and move included. After the last read they still are.
- **`value` counts from the root**, at the receiving ply, so the writer stores
  `stored_score`. Every value is one the writer can hold after that change.
- **Scores.** A mate for each side on all 10 pairs, as a bound. On the first pair
  also exact, and an ordinary 150 for each side, which is used every time.

## The reads

Each row of `reads.tsv` stores one score for the current position of a history
and reads it once, at the receiving `ply` and `clock` in `histories.tsv`.

- **`stored_score`** counts a mate from the position itself. `score` is what the
  read must return, counted from the root. `-` means no score, and `refused_by`
  names every rule that refuses it.
- **`withheld`** is the new rule. The others stay: `depth` and `guard` (D117),
  `clock` (D200), `probing` (D200, D128, D137), and `window`, a score that does not
  reach alpha or beta.
- **`move`** is the remembered move. It must come back in every row that stores
  one, withheld or not. A direct probe stores none.
- **Observe the entry first**, as in the sequences. A read that gives no score
  counts only when the stored score, bound and move were there.
- **`within_probe_limit`** is an input: whether the position has few enough
  pieces to be probed. It is `no` whenever `read_probing` is `off`: with no
  tables, a limit of 0, or probing switched off by root ranking, there is no
  limit to be within. `on` with `no` for 4 pieces is a `SyzygyProbeLimit` of 3.

### Installing the entry

Every entry can be stored by the methods on main. Call `writer` with
`write_ply`, `write_depth`, `write_value`, the window `write_alpha` to
`write_beta`, and `stored_clock`, `stored_plies`, `stored_probing` and
`stored_move`. `derive.py` works out the slot from those and stops if it is not
the stored columns.

- **Every write is at ply 0**, where a score counted from the root and one
  counted from the position are the same. At a deeper ply the writer would judge
  99,745 after the ply is taken off, and store another value.
- **`remember_value`** stores a score only where its clock plus its depth is
  below 100. To isolate the same rule on the read, the `guard` rows store at
  clock 94 with depth 2 and read at clock 98. Both clocks are reached from the
  same FEN: `b1c3 b8c6 g1f3 g8f6` takes 4 plies and the staged games take 8.
- **`remember_probe`** takes the bound with the value and no window. It stores 6
  more than the depth it is given, so 7 is the least.

| Group | Rows | What it isolates |
|---|---|---|
| `range` | 136 | 17 stored values, each as lower, upper and exact against both edges of the window, on one unique and one repeated history |
| `history` | 132 | Every history a search reads at, with a mate for each side and 99,744 for each side |
| `kept-rules` | 144 | Each rule that stays, allowed and refused, on unique and repeated histories |
| `probe` | 20 | A direct probe, read at clock 0 after a reset, and refused elsewhere |
| `inside` | 4 | An exact mate of each side inside the window. It ends no search, and the move is kept |
| `spacing` | 16 | A repeat 6 or 12 plies apart, with a mate for each side and 99,744 for each side |

- **The pairs.** In `histories.tsv`, each history named as a control has the same
  current position, clock and ply as the next row. Only the repeat differs.
- **How far apart.** In every other repeated history some repeat is exactly 4
  plies apart, so a form that looks only 4 plies back passes them all. In
  `six-apart` and `twelve-apart` the only repeat is 6 and 12 plies apart. Each
  has a unique partner in which the white king reaches f1 through e2 and not e1.
- **The boundary.** 99,745 at ply 3 becomes 99,742, outside the range, and is
  still withheld. 99,744 is ordinary and is used.
- **The values are arithmetic.** The current positions do not have these mates,
  scores, table results or lengths, and a search writes at ply 0 only with a full
  window. Test the methods with them, not a search.
- **Two histories are `drawn`.** There the current position is a second
  occurrence after the root or a third occurrence, so the search scores it 0
  before any read. They have no rows in `reads.tsv`. A test of the repeat alone
  can still use them.

## Sources

| Input | Used for |
|---|---|
| [python-chess 1.11.2](https://pypi.org/project/chess/1.11.2/) | Legal moves, check, draws and repetitions |
| [Stockfish 19](https://github.com/official-stockfish/Stockfish/tree/sf_19) (`edb0d9db`), depth 26 | A second witness for the mates and repeats |
| The rules of chess, in `king_and_queen.py` | The 15-ply mate |
| Fernando's Q3 and fisher-wrmg.1 | The rule |
| D119, D121 | Draws by the third occurrence, and by the second after the root |
| D117, D128, D137, D143, D200 in fisher-r6y | The rules that stay |
| `transposition_table.rs` (blob `ea72ffbb4f7b`) and `lib.rs` (blob `89c4b64e797d`) under `crates/search/src`, at `bd232365` | How a score is written: 100,000 less the plies to mate, up to 255 plies, and the table range 19,745 to 20,000. What `remember_value` and `remember_probe` store |
| `syzygy.rs` (blob `c8122ab32975`), in the same place | When a position is within the probe limit |

The last two rows are read from the source for units and for what an entry and a
read can hold. They decide no outcome.

## How it was checked

- **Two mate walks agree** on all 282 moves of the 8 unmirrored roots, to 5 plies
  for a win and 6 for a loss, and to 7 where a report is disputed or where a5d8
  must not be faster. One plays every line with its whole move stack. The other
  remembers positions. The first also ran with D121's second occurrence as a
  draw, with the same distances.
- **Stockfish 19** gives the staged distance for 233 of those moves and none
  within 9 plies for 47. It gives a5a3 `mate 8`. For d2f4 and d2g5 it found a mate one move longer. The
  whole-stack walk finds the staged one.
- **`king_and_queen.py`** finds a win in all 144,508 positions with White to
  move, the longest in 10 moves, as published for this ending.
- **Repeats** are counted from the FEN fields, by python-chess's own count, and
  from Stockfish's position keys. All three agree on 39 histories.
- **The outcomes** were written by hand in `histories.py`. `derive.py` works them
  out from the rules and stops on any difference.
- **Controls.** `derive.py --controls` breaks one rule at a time. A form is
  caught only when a `score` or `move` changes, never for `refused_by` alone. All
  51 wrong forms change a read, and 4 more change a sequence. With repetition
  ignored, all three false reports come out proved. It also shows that the setup
  check refuses the three kinds of input corrected below.
- **Corrected on 2026-12-25**, after reviews of the first commit, `47f1c524`. It
  stored 8 scores that
  the writer refuses (`r301`, `r302`, `r337`, `r338`, `r373`, `r374`, `r409`,
  `r410`), gave 4 direct probes a depth of 1 (`r414`, `r418`, `r424`, `r428`), and
  put 4 reads within a probe limit with probing off (`r415`, `r419`, `r425`,
  `r429`). Only those inputs changed. Every outcome it staged is the same: all its
  reads, root mates, claims, histories and sessions. The rest is added.
- **Extended on 2026-12-25**, after a review of the second commit, `299a0681`,
  found that a form looking only 4 plies back passed everything. The last 4
  histories, 16 reads and 8 sequences are added. Every earlier row is unchanged.

## What fisher does today

An observation, never an expected value. A release build of `bd232365` ran every
session in every form and both settings, 60 runs.

- **Reports.** All 80 mate reports of the earlier searches are proved. Of the 92
  in the second searches, 74 are proved and 18 are false. The longest is 7 plies,
  so the table decides them all. Every line replays to checkmate.
- **18 runs fail, all warmed:** 9 of the 10 sessions in each setting. The four
  `go mate` rows also stop early.
- **`third-place-mirror` passes warmed.** It is a control, not a regression.
- **All 40 cleared and fresh runs pass.** Black's `go mate 3 depth 5` stops there
  at depth 4 on `mate -3`.

## Limits

- `none-9` means no forced mate within 9 plies. It says nothing about later.
- Both walks and the text count use python-chess's moves. Stockfish does not, and
  `king_and_queen.py` does not.
- A true mate past 15 plies stays indeterminate.
- The sessions show false reports, not their cause. No row shows that the rule
  is enough for every game.
- A null move is not covered. The table gives and takes no score below one (D202).
- A read at ply 0 is not covered.
- No repeat is staged more than 12 plies apart. A form that looks 12 plies back
  and no further would pass.
- That each entry can be stored is worked out from the source. No write or read
  was run against fisher here.

## Producing the files again

From the repository root, in a virtual environment with `chess==1.11.2`:

```sh
(cd verification/expectations/fisher-wrmg && shasum -a 256 -c SHA256SUMS)
python3 -I verification/expectations/fisher-wrmg/derive.py --check      # 6 to 12 minutes
python3 -I verification/expectations/fisher-wrmg/derive.py --controls
python3 -I verification/expectations/fisher-wrmg/stockfish.py STOCKFISH
```

`--check` took 6 minutes on Python 3.15, and a reviewer saw about 12 on Python
3.9. Allow more on a busy machine. `--claim` slows in the same way.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The reads tell the approved rule from its wrong forms, and keep moves, ordinary scores, D117, D128 and D200 | A wrong form that changes no read, or an outcome that differs from the one written by hand | Q3, fisher-wrmg.1, D117, D128, D200 | 452 of 452 agree, 51 of 51 wrong forms change a score or a move | bd232365 |
| A refusal leaves the stored score, bound and move for a later read | A suppressed write, a deleted score or entry, or a rule on the writer's history that changes no read | Q3, fisher-wrmg.1 | 52 sequences, 4 of 4 wrong forms caught | bd232365 |
| Every staged entry can be stored, and every read made, by the methods on main | An entry whose slot differs from the stored columns, or a probe limit that the read's probing cannot have | D117, D128, D137, and the source for the writer's arithmetic | 452 of 452 reads and 52 of 52 writes. The 16 rows of `47f1c524` that failed are corrected | bd232365 |
| The rule holds however far apart the repeat is, to 12 plies | A form that looks 4, 6 or 10 plies back, or only at multiples of 4, and changes no read | D204, GLOSSARY, Repetition | Each changes a read. The first passed all 436 reads of `299a0681` | bd232365 |
| `mate -2` for `black` and `mate 3` for `white` are false | One of 44 White moves after a2b1 mates within 3 plies with the whole game counted | python-chess, two walks; Stockfish 19 | None does. The shortest are `mate -3` and `mate 4` | bd232365 |
| `mate 3` for d1e2 in `third` is false at any place | One of 47 White moves after b2b1 mates within 3 plies | The same | None does. The shortest is `mate 4` | bd232365 |
| A judge can decide each side of the 9-ply edge | `mate 4` proved or `mate 5` disproved for a5d8, or `mate 7` proved or `mate 8` disproved for a5a3 | For a5d8, the remembering walk, with the whole-stack walk ruling out 7 plies. For a5a3, that walk and `king_and_queen.py`. Stockfish 19 for both | 9 and 15 plies | bd232365 |
| Every history repeats, or not, as staged | Another count from python-chess, or another pattern of Stockfish keys | GLOSSARY, Repetition | 39 of 39 agree in all three | bd232365 |
| The files are dormant and add nothing outside this directory | Another path in the diff, or a test that reads them | `git diff --stat` | Additions here only | bd232365 |

Open: the reads, sequences and sessions run against fisher, in both settings, are
the verifier's to show.

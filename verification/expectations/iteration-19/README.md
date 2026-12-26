# Iteration 19: late move reduction

**Dormant.** Staged on 2026-12-26 for fisher-d4k.3.1 against main
`caa096f4cfca4181bc4ec0f78470e12a92f50ecf`. No test reads these files yet. The
author writes neither the verifier nor the production code (D192). No expected
value comes from fisher's output or from a trial build. The author did read
fisher's search source, and says [below](#what-was-read-in-fisher) what for.

Once merged the files are frozen. A value that looks wrong stops the work.

**These cases cannot show that every dismissal is harmless.** One of them,
`dismissed-though-a-full-search-reaches-beta`, is a dismissal that loses a
cutoff, and the rule asks for it.

## The rule

From the 2026-12-25 specification on fisher-d4k.3 and its comment 6834548d. A
move is searched one ply shorter only when all of these hold:

- **The search.** `SelectiveSearch` is true, the position is below the root, and
  no null move is above it.
- **The position.** Not in check, more than seven pieces with both kings counted,
  and the side to move has a knight, bishop, rook or queen.
- **The bounds.** R, the position's own remaining depth, is 3 or more,
  `beta - alpha` is 1, and beta is from -12,751 to 12,751.
- **The move.** Fourth or later among all legal moves in search order. A quiet
  move, ordered by history or not. No capture, promotion or check, and not the
  transposition table's move, the previous variation's or a killer move.

The move is played, charged and tested for a draw once. A draw ends it. Otherwise
the reply is searched with `(-beta, -alpha)`:

| Attempt | Remaining depth | When | What stands |
|---|---|---|---|
| shorter | R - 2 | always | Everything, if no full attempt follows: the move is dismissed |
| full | R - 1 | the shorter score, from the mover's view, is at least beta, or in the mate band (99,745 to 100,000), or in the tablebase band (19,745 to 20,000), of either sign, or has a known tablebase origin | Its score, origin and variation. The longer of the two lengths |

A length here is D200's: the most plies before the first pawn move or capture.

## The two questions asked first

**1. A shorter attempt does return a known tablebase origin outside both bands.**
It happens for both signs, cold and warm, always below beta, so the origin alone
asks for the full attempt. The path is eight pieces, ply 1, R = 6: a quiet move,
three captures, and `KRBvKR` at ply 5 with a clock of 0. The committed
[`cursed-win/`](../../fixtures/syzygy/cursed-win/README.md) table answers +1 for a
cursed win and -1 for a blessed loss. [`origin.tsv`](origin.tsv) has the cases and
[`origin-trace.tsv`](origin-trace.tsv) what each search up to the question
received.

**2. The shipped questions that reach a reduction keep their answers.** Cases and
searches are counted apart, because one case can be asked twice.

| Shipped source | Cases | Searches | Searches that reach a reduction | Answers that change |
|---|---|---|---|---|
| `iteration-18/cutoff.tsv` | 72 | 72 | 15 | 0 |
| Every other direct question of the search tests, 13 sources | 80 | 82 | 19 | 0 |
| Searches from a root: mates, perft roots, commands, 8 sources | 53 | 147 | 20 | 0 |
| `fisher-wrmg/histories.tsv`, in one mode | 39, of them 24 above seven pieces | 192 | 0 | 0 |

- **`fisher-wrmg/` reads and sequences search nothing.** They are 608 table reads
  and 504 writes. The 192 searches of a first reply have 1 remaining and one
  play allowed.
- **Live sessions** hold 362 `go` commands. 256 have seven pieces or fewer and 80
  stop at depth 4 or less. Of the other 26, 15 end before depth 5, 2 finish it,
  and 9 end by time or `stop`. A search from a root cannot reduce before depth 5.
  No session above seven pieces pins a score of the default mode, so the 2 and
  the 9 have structural checks alone.
- **Statement 4 of [`iteration-18/README.md`](../iteration-18/README.md) is not
  used.** It says the order of moves rarely matters. With a reduction the order
  decides which moves are fourth or later. Every answer above was derived in the
  real order, with the real table.

## Files

| File | What it holds |
|---|---|
| [`origin.tsv`](origin.tsv), [`origin-trace.tsv`](origin-trace.tsv) | 24 rows: 8 questions, each cold, warm and with the table's answer remembered. 96 returns |
| [`origin-witness.tsv`](origin-witness.tsv) | shakmaty-syzygy's reading of the 8 table positions |
| [`audit-totals.tsv`](audit-totals.tsv) | The count of cases, searches, reductions and changed answers for each shipped source |
| [`audit.tsv`](audit.tsv), [`audit-roots.tsv`](audit-roots.tsv), [`audit-reads.tsv`](audit-reads.tsv), [`audit-sessions.tsv`](audit-sessions.tsv) | 154 direct questions, 147 searches from a root, 39 histories and 26 `go` commands, one by one |
| [`questions.tsv`](questions.tsv), [`moves.tsv`](moves.tsv), [`effects.tsv`](effects.tsv) | 188 direct questions: how to ask, the 2,194 moves played, and what is left behind |
| [`stops.tsv`](stops.tsv) | 68 questions stopped by a refused play or an unreadable table |
| [`faults.tsv`](faults.tsv) | 45 wrong forms of the rule and how many questions show each, and 3 that are the same rule |
| [`root-mates.tsv`](root-mates.tsv), [`claims.tsv`](claims.tsv), [`mates-witness.tsv`](mates-witness.tsv) | What each of 236 root moves leads to against every defence, 48 reports to judge, and Stockfish's answers |
| [`sessions.tsv`](sessions.tsv) | 44 sessions above seven pieces |
| [`delivery.tsv`](delivery.tsv), [`actual-roots.tsv`](actual-roots.tsv) | 20 node limits that fall in a reduction, and where 16 actual searches reduce |
| [`model.py`](model.py), [`proof.py`](proof.py), [`questions.py`](questions.py), [`play.py`](play.py), [`tables.py`](tables.py) | The selective search written again, the mate prover, the outcomes written by hand, and helpers |
| [`origin.py`](origin.py), [`audit.py`](audit.py), [`derive.py`](derive.py), [`mates.py`](mates.py), [`delivery.py`](delivery.py) | What writes the tables above |
| [`witness.py`](witness.py), [`selftest.py`](selftest.py) | A second derivation, and checks of the tools |
| [`sources.sha256`](sources.sha256), [`SHA256SUMS`](SHA256SUMS) | Digests of the files read here and of the files above |

Every case comes with its mirror, the colors exchanged. A mirror is a case of its
own: legal order is not symmetric, so its moves can take other places and its
counts differ.

## Asking a direct question

A direct question is put to a position itself. It does not claim that a game or a
root leads there. Where it needs earlier positions, `moves-played` is a legal
game from `start`, and `fen` is where it ends.

Ask `questions.tsv` in this state:

- **Table.** Empty, apart from `table-entries`. A score there is as the table
  stores it: from the side to move of that position, a mate or table win counted
  from the position. `after g1f1` is the position one move on. `-` in the place of
  a move means the entry has none. Every entry was written with probing off.
- **Killer moves** at the question's own ply, the newer first. None elsewhere.
- **History** as listed, each move with its value, for the color that plays it.
- **`previous-variation`** is what the last depth left from this position on.
- **`asked-first`** is a question to ask before, with the same memory, at that R
  and with that beta. Then add the entries, killer moves and history.
- **Probing** is off when `tables` is `none`. Otherwise load the two named fixture
  directories with the default options.
- **`below-a-null-move`** says that the question is itself inside the search after
  a null move.

Separate the questions by what they rest on. In `attempts`, `memory` and
`lengths` most shorter scores are **seeds**: they are put into the table to reach
an edge, and the position does not have that score. They test what the search does
with a return. Only `origin.tsv` shows a real probe outside the bands.

### What to check for every move

`moves.tsv` has one row for each move the question plays, in order:

| Column | Meaning |
|---|---|
| `place`, `legal-place` | The move's place in search order, and in legal order. The first decides |
| `group` | The move's group in search order |
| `reduced`, `refused-by` | Whether it is searched shorter first, and every condition that forbids it. `refused-by` explains, and need not be observed |
| `drawn` | The draw that ended the play. No attempt follows |
| `attempts` | Each search of the reply and its remaining depth, in order. `only` is a move with no reduction |
| `window` | The bounds each attempt gets, from the reply's view |
| `plays` | Plays charged by each attempt. The first number includes the move itself, so `1` for a shorter attempt means the table answered it |
| `first-to-beta`, `first-band`, `first-origin` | The shorter return from the mover's view |
| `retried-for` | Every reason for the full attempt |
| `second-to-beta` | The full return. Only this one can end the question |

Both attempts are at one ply more than the question, on one play. **Do not pin
the score of a dismissed move.** Only its relation to beta, its band and its
origin are staged.

### What to check afterwards

| Column of `effects.tsv` | Meaning |
|---|---|
| `answer` | The question's score against its bounds |
| `ended-by` | What ended it before any move, or `its moves` |
| `null-move` | `not tried`, `fails` or `cuts off` at the question itself |
| `nodes` | Every play charged, descendants and a null move's search included |
| `length` | The D200 length the question returns |
| `origin` | Where its score came from |
| `variation` | The variation it keeps, where a row says one |
| `entry` | What the table then holds for the question. No score is given |
| `killer-moves-at-ply`, `credited` | Killer moves at the question's ply, and the history value of the move that ended it. Neither changes for a shorter attempt alone |
| `replies-remembered` | The remaining depth the table holds for each reply played: R - 2 after a dismissal, R - 1 after a full attempt |
| `shorter-attempts-below` | How many reductions happened under the question's replies |
| `killer-moves-one-ply-below`, `history-of-the-other-side` | What the replies left, both attempts included |

### Questions that need care

- **`warm-from-one-depth-sooner`.** The table answers every shorter attempt, so
  none plays a move.
- **`full-variation-stands`.** A question that fails low still keeps a variation.
  This is the one place to see that the full attempt's variation replaced the
  shorter one's. The one-centipawn window keeps it from reaching a first
  variation.
- **`overturned-by-play`** is `evaluation-below-beta` of `iteration-18/cutoff.tsv`
  in the real order. After a5b4 only a king and pawns are to move, so e5e4 is
  searched in full. In the mirror these are a4b5 and e4e5.
- **`mate-withheld-after-a-repeat`** keeps D204: the remembered mate is not used,
  so the shorter attempt plays.
- **`leaf-remembered`** in `origin.tsv`. The table gives back the same score with
  an unresolved origin, and the move is dismissed. That is the difference between
  a probe and a remembered one.

## Stops and errors

Each row of `stops.tsv` asks a question of `questions.tsv` or `origin.tsv` again
and stops it.

- **`refused play` N** means the caller refuses the Nth play. `charged` is then
  N - 1. `where` names the move and the attempt it falls in. With
  `first-of-its-attempt` `yes` in a full attempt, it is the first play between the
  two attempts: the move itself must not be admitted or charged again.
- **`after the last play`** is the control. The question finishes.
- **`unreadable`** tables raise the search's error at the first probe of that set
  of pieces, inside the attempt named. `KRvKN` has broken copies under
  `verification/fixtures/syzygy/broken/`.
- **Every stop** leaves the earlier positions as they were, writes no entry and no
  killer move for the question, and returns no score. Entries that finished
  replies wrote stay.

`delivery.tsv` does the same from an actual root. Send `position` and `go nodes N`
in the default mode, with the default `Hash` and no tables. Play `refused-play` is
the first one refused, and it falls where `where` says, at a position with
`remaining` at `ply`. The unfinished depth is thrown away: the last reported depth
is `last-finished-depth`, and `bestmove` and its ponder move are the first two
moves of that depth's first variation. `nodes` is exact. A stop with no finished
depth cannot fall in a reduction, which needs depth 5 from a root. The existing
`go nodes 0` and `go nodes 19` sessions keep that fallback.

`actual-roots.tsv` shows that the root itself never reduces, in 16 searches to
depth 6. It also shows none at ply 1. **A search from an actual root cannot stand
in for a direct question at ply 1**: the root searches its moves with a wide
window, so a position at ply 1 gets one a centipawn wide only when an aspiration
window happens to leave exactly that. The number of reductions in this file is
what the model did, not a value to pin.

## Mates above seven pieces

Run each row of `sessions.tsv` in a fresh process, once in each setting of
`SelectiveSearch`, with the default `Hash` and no tables. A root is `forced` (the
side to move mates), `mated` (it is mated whatever it plays) or `avoidable` (some
moves are mated and others are not).

- **`must-finish`** is a depth the search has to finish. Stopping sooner would be a
  mate it cannot have.
- **`may-stop-on`** is the proved report that may end `go mate 3` before its depth.
  For a `mated` root it is `mate -3`, true at the first place.
- **The columns that end in `by-the-model`** say what the model did. They show that
  a reduction is reached. Do not pin them. In three sessions of
  `win-queen-and-knight-mirrored` the model reduces nothing.

**Judge every reported mate, at every place and depth, in both modes.** The moves
must be legal from the root and end in checkmate at the reported distance (D143).
That alone proves nothing, so the report must also hold against every defence:

| Report | True when |
|---|---|
| `mate N` at any place | The reported move forces mate within 2N - 1 plies |
| `mate -N` at the first place | Every root move loses within 2N plies |
| `mate -N` at a lower place | The reported move loses within 2N plies |

`none-6` in `root-mates.tsv` rules out a mate within 6 plies and says nothing
further. A report that reaches further is decided by
`mates.py --claim ROOT PLACE MOVE MATE`: exit status 0 is true, 4 is false, and 3
is indeterminate, past 10 plies. A verifier must stop there, not pass or fail.
`claims.tsv` tests a judge at each side of the shortest distance, and with losses
that are true at the second place and false at the first.

For every new session above seven pieces, check structure and not scores:

- every variation replays legally from its root;
- the places of one depth have distinct eligible root moves, in tablebase rank;
- `bestmove` is the first move of the last first variation, and the ponder move is
  its second, or absent;
- D199 allows another first recommendation with another `MultiPV` or mode.

## Controls that stay as they are

No file here replaces an earlier check. Run these with the reduction on:

| Control | How | What it keeps |
|---|---|---|
| [`fisher-wrmg/sessions.tsv`](../fisher-wrmg/sessions.tsv), the three reports and their mirrors | Warmed, cleared and fresh, in both modes | D204. Remembered mates are withheld after a repeat |
| [`fisher-wrmg/`](../fisher-wrmg/README.md) reads and sequences | Both modes | D117, D200, D204 |
| [`fisher-fbtr/sessions.tsv`](../fisher-fbtr/sessions.tsv) | The 42 sessions, in both modes | D205. The first place across unequal tablebase ranks |
| [`iteration-18/`](../iteration-18/README.md) and the staged search tests | As shipped, with real null moves | D201, D202, and the lengths of D200 |
| The literal sessions and their default checks | As shipped | D190, D199 |

The `fisher-wrmg` sessions have five pieces at most and the `fisher-fbtr` roots
four, so nothing there may be reduced and their expected values stand. Judge them
by their own READMEs.

## Sources

| Input | Used for |
|---|---|
| fisher-d4k.3, the 2026-12-25 specification and comment 6834548d | The rule |
| D117, D119, D121, D128, D137, D141, D142, D151, D181, D198, D200, D201, D202, D204 in fisher-r6y | Everything around the rule |
| [python-chess 1.11.2](https://pypi.org/project/chess/1.11.2/) | Legal moves, checks, draws, and the reading of WDL tables |
| `KRBvKR` and the other tables in `verification/fixtures/syzygy/`, published by lichess | Table results |
| `../syzygy/shakmaty-probe` (shakmaty 0.30.3, shakmaty-syzygy 0.28.1) | A second reader of those tables |
| [Stockfish 19](https://github.com/official-stockfish/Stockfish/tree/sf_19) (`edb0d9db`) | A second witness for the mates, and a second list of legal moves |
| `../piece-square-tables/`, `../static-exchange-evaluation/`, `../aspiration-windows/legal_order.py` | PeSTO's values, exchange values and legal order, as staged before |
| `../halfmove-clock-reuse/reference.py` | Plain minimax, for the second derivation |

[`sources.sha256`](sources.sha256) has the digest of every file of this
repository that the scripts open.

### What was read in fisher

`crates/search/src` at `caa096f4`, which has no late move reduction. It was read
for three things the decisions leave open: which returns count as a known
tablebase origin, what an entry holds, and which ties are asked again. The staged
tests were read for how each shipped question is asked.

With the reduction off, the finished model was compared once with the counts in
`crates/bench/tests/signature.rs`. All 12 agreed, and nothing was changed to make
them. `selftest.py` still compares the six default ones. They test the model and
are no expected value here. A shared misreading of the search as shipped would not
show in this comparison. The reduction itself has no counterpart to misread.

## How it was checked

- **The outcomes were written by hand** in `questions.py`: the first moves in
  order, each move kept at full depth and why, each full attempt and why, and the
  answer. `derive.py` plays the model and stops at any difference. Several first
  drafts were wrong. Each was settled by working the position out again from the
  rule.
- **A second derivation**, `witness.py`, imports nothing from this directory. Legal
  moves and checks come from Stockfish, the pieces from the FEN's text, and
  whether an attempt reaches beta from plain minimax. It agrees on 188 questions,
  2,194 moves, of which 1,277 are searched shorter, 1,043 attempts and the 24 origin rows.
  It judges an attempt with less than 3 remaining and no remembered reply.
- **Wrong forms.** `derive.py --faults` breaks one rule at a time. Each of 45 wrong
  forms changes an observable of at least two questions. A changed reason alone
  does not count.
- **Three forms are the same rule**, so no test can tell them apart and none is
  asked for. The table's move is always first. The previous variation's move is
  first or second. A win in either band is always above beta, since beta is 12,751
  at most.
- **The mates** were proved by `proof.py`, which tries every defence. Stockfish 19
  agrees on all 236 root moves. All mates the model reports in the 44 sessions are
  proved, in both modes.
- **The tools** were tested by `selftest.py`: published position keys, 300
  evaluations, 20 published mates in two, a mate that a repetition stops, and
  seven wrong rows that `witness.py` must refuse.
- **Two interpreters**, CPython 3.15.1 and PyPy 3.11, write the same bytes.

## Limits

- **No case shows that a dismissal is safe**, or that the reduction makes fisher
  stronger.
- **Only a negative score isolates a band.** A positive one is at least beta anyway.
- **`table-loss-past-the-band`** seeds a score of -20,001, which no probe gives.
- **The counts in `nodes`, `plays`, `stops.tsv` and `delivery.tsv` rest on the
  whole search as shipped**: move order, table, quiescence search and null moves.
  A later change to any of these can move them without a fault in the reduction.
- **`witness.py` does not judge** attempts with 3 or more remaining, table
  effects, lengths or node counts. The model alone gives those, checked by the
  outcomes written by hand where they say one.
- **No table entry was installed in fisher and no question was run against it.**
  That is the verifier's work.
- **The roots and the origin cases were found by searches that are not kept.** Each
  stands on what the scripts here prove about it.

## Producing the files again

From the repository root, in a virtual environment with `chess==1.11.2`:

```sh
D=verification/expectations/iteration-19
(cd $D && shasum -a 256 -c SHA256SUMS)
shasum -a 256 -c $D/sources.sha256
cargo build --release --locked --manifest-path verification/expectations/syzygy/shakmaty-probe/Cargo.toml --target-dir TARGET
export PYTHONDONTWRITEBYTECODE=1
python3 $D/origin.py --check --witness TARGET/release/shakmaty-probe
python3 $D/audit.py --check
python3 $D/derive.py --check
python3 $D/derive.py --faults --check
python3 $D/mates.py --check
python3 $D/mates.py --stockfish STOCKFISH --check
python3 $D/delivery.py --check
python3 $D/selftest.py STOCKFISH
python3 -I -B $D/witness.py STOCKFISH
```

`STOCKFISH` is the path of a Stockfish 19 binary, and `TARGET` a directory outside
the repository. With CPython 3.15.1 the nine commands took 8 minutes in all, the
longest `mates.py --check` at under 3.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Known tablebase origin alone can require a full attempt | No real shorter reply outside both bands and below beta, another reason to retry it, or a second reader that gives another result | Legal captures by python-chess, the committed `KRBvKR` table, shakmaty-syzygy | 16 of 16 cold and warm rows, both signs. Without the origin rule none has a full attempt. 8 of 8 table positions agree | caa096f4 |
| Every shipped question that reaches a reduction is found, and its answer stands | A shipped question missing from the list, another count, or an answer, length or null-move outcome that differs from its staged value | The shipped cases, asked again in real order by `model.py` | 54 of 301 direct and root searches reach one, 0 answers change. 608 reads and 504 writes search nothing | caa096f4 |
| The cases tell the approved rule from its wrong forms: eligibility, place, attempts, memory, lengths, charges | A wrong form that no question shows, or an outcome that differs from the one written by hand or from the second derivation | The specification, 6834548d, D200, D202, D204. `witness.py` with Stockfish and plain minimax | 188 of 188 agree with both. 45 of 45 wrong forms shown | caa096f4 |
| The mate and delivery cases reach a reduction, and every staged mate holds against every defence | A kind of root with no reduction, a defence that escapes, or a stop that leaves something behind | `proof.py`, Stockfish 19, D143, D190, D199 | 236 of 236 root moves agree. 41 of 44 sessions reduce. 68 of 68 stops leave the question as it was, or finish it | caa096f4 |
| The evidence reproduces byte for byte | A regenerated file or digest that differs | The sources above | Every table, with CPython and PyPy | caa096f4 |
| The files are dormant and add nothing outside this directory | Another path in the diff, or a test that reads them | `git diff --stat` | Additions here only | caa096f4 |

Open: independent review, the verifier's run of every case against fisher, and
green landing.

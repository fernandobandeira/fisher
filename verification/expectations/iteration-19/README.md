# Iteration 19: late move reduction

**Dormant.** Staged on 2026-12-26 for fisher-d4k.3.1 against main
`caa096f4cfca4181bc4ec0f78470e12a92f50ecf`. No test reads these files yet. The
author writes neither the verifier nor the production code (D192). No expected
value comes from fisher's output or from a trial build. The author did read
fisher's search source, and says [below](#what-was-read-in-fisher) what for.

Once merged the files are frozen. A value that looks wrong stops the work.

**Corrected twice on 2026-12-26**, before any merge, after independent readings. Two
staged stops of the first version were wrong and are withdrawn: a damaged `KRvKN`
that no reader opens. No other staged outcome changed, and no shipped answer did.
[Every change](#what-the-corrections-changed) is listed at the end.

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
  move, ordered by history or not. No capture or promotion, no check by any piece,
  whether it moved or not, and not the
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
It happens for a positive, a negative and a zero score, cold and warm, always below
beta, so the origin alone asks for the full attempt. The path is eight pieces, ply 1, R = 6: a quiet move,
three captures, and `KRBvKR` at ply 5 with a clock of 0. The committed
[`cursed-win/`](../../fixtures/syzygy/cursed-win/README.md) table answers +1 for a
cursed win, -1 for a blessed loss and 0 for a draw. [`origin.tsv`](origin.tsv) has the cases and
[`origin-trace.tsv`](origin-trace.tsv) what each search up to the question
received. `eligible()` in `origin.py` asks python-chess, not the model, whether each
of these moves may be reduced. In both colors the move is sixth or later with no
history to help it.

**2. The shipped questions that have an eligible move keep their answers.** Three
things are counted apart. A **call** is one time a shipped test asks. A **question**
is one position with its bounds, limits and memory. A **control** is a search made
here that no shipped test makes.

| Shipped source | Questions | Calls | With an eligible move | Of those, with a shorter attempt | Answers that change |
|---|---|---|---|---|---|
| Direct questions of the search tests, 15 groups | 140 | 158 | 34 | 30 | 0 |
| Searches from a root: mates, commands, perft roots, `bench`, 8 groups | 150 | 230 | 20 | 20 | 0 |
| `fisher-wrmg/histories.tsv`, in one mode | - | 192 | 0 | 0 | 0 |

- **Eligible is not the same as searched shorter.** A draw ends an eligible move
  before any attempt. In four calls every eligible move draws, so no attempt is
  made: `only-a-mate-reaches-beta` and its mirror, once from `cutoff.tsv` and once
  from `mate-behind-a-null-move.tsv`. `audit-totals.tsv` counts eligible moves,
  draws, shorter attempts and full attempts in columns of their own.
- **Each call is asked as its test asks it.** `nodes.tsv` is asked with its play
  limits: 24 of its 42 calls are interrupted. The six calls with a previous
  variation or a killer move are in. The two ply-0 rows of `cutoff.tsv` are never
  asked directly, so they count as one fresh depth 3 from the root. The perft
  roots are searched in both modes, because their test compares the null moves.
- **A losing mate at the first place is proved for every eligible root move**, not
  for the reported one alone. h7h6 `mate -1` in `mated-below-the-first-place` is
  true at a lower place and false at the first. No shipped report fails this.
- **`fisher-wrmg/` reads and sequences search nothing.** They are 608 table reads
  and 504 writes. The 192 searches of a first reply have 1 remaining and one
  play allowed.
- **Live sessions** send 363 `go` commands and fisher obeys 357. It refuses the other
  6, sent while a search runs. Of the 357, 264 have seven pieces or fewer, and 67 stop at
  depth 4 or less. Of the other 26, 16 cannot begin depth 5, 2 have to finish it and 8 end
  by time or `stop`. Only the clock of the side to move lifts the default depth of 4. A
  search from a root cannot reduce before depth 5, and no session above seven pieces pins
  a score of the default mode, so the 2 and the 8 have structural checks alone.
- **A refused command changes nothing.** The position before it stays. fisher refuses 32
  of the 270 `position` commands. `transcripts.py` finds each refusal by the rules, and
  again in the replies written in the session, and stops where the two differ. It also
  reads a command that follows unknown words, and one queued behind a `stop`.
- **`bench` calls.** Five full runs ask each position once. Two runs write to a closed
  output, one in `crates/bench/tests/signature.rs` and one in `crates/fisher/tests/bench.rs`.
  `bench` searches before it writes, so each asks position 1 and ends there. Position 1 has
  7 calls and the group 32.
- **Three searches of one forced line** start with c3c2 and go one play deeper with each
  depth. One runs to depth 255. The other two end at 5: one is stopped once depth 5 is
  reported, one has that cap. Each has a row and is a question of its own.
- **`go mate 1 depth 5`** of `go-parameters.uci` follows eight searches in its
  process, two of them ended by time. What those two leave in the table is not
  known, so no single search is the shipped one. Three controls bracket it, none
  with an eligible move.
- **`audit-others.tsv`** lists the other selective searches of the shipped tests. They
  have seven pieces or fewer, or stop before depth 5. That list is by reading.
- **`bench`.** `crates/bench/tests/signature.rs` pins node counts measured on fisher.
  Two of its six roots have eligible moves, so those counts will move. They are a
  baseline of a revision, not an answer.
- **Statement 4 of [`iteration-18/README.md`](../iteration-18/README.md) is not
  used.** It says the order of moves rarely matters. With a reduction the order
  decides which moves are fourth or later. Every answer above was derived in the
  real order, with the real table.

## Files

| File | What it holds |
|---|---|
| [`origin.tsv`](origin.tsv), [`origin-trace.tsv`](origin-trace.tsv) | 30 rows: 10 questions, each cold, warm and with the table's answer remembered. 120 returns |
| [`origin-witness.tsv`](origin-witness.tsv) | shakmaty-syzygy's reading of the 10 table positions |
| [`audit-totals.tsv`](audit-totals.tsv) | Cases, questions, calls, eligible moves, draws, attempts and changed answers for each source. `kind` tells a shipped call from a control |
| [`audit.tsv`](audit.tsv), [`audit-roots.tsv`](audit-roots.tsv), [`audit-reads.tsv`](audit-reads.tsv), [`audit-sessions.tsv`](audit-sessions.tsv), [`audit-others.tsv`](audit-others.tsv) | 158 direct calls, 153 searches from a root (3 are controls), 39 histories, 26 `go` commands and 14 groups of other searches, one by one |
| [`questions.tsv`](questions.tsv), [`moves.tsv`](moves.tsv), [`effects.tsv`](effects.tsv) | 206 direct questions: how to ask, the 2,382 moves played, and what is left behind |
| [`below-null.tsv`](below-null.tsv) | 34 moves below a null move that only the null move keeps from a reduction |
| [`stops.tsv`](stops.tsv) | 65 questions stopped by a refused play, and their controls |
| [`unreadable.tsv`](unreadable.tsv) | 6 questions asked with whole, missing and damaged tables, 34 rows |
| [`unreadable-witness.tsv`](unreadable-witness.tsv) | shakmaty-syzygy's reading with each damaged table: 10 positions asked, and one directory it refuses |
| [`faults.tsv`](faults.tsv) | 56 wrong forms of the rule and how many questions show each, and 3 that are the same rule |
| [`root-mates.tsv`](root-mates.tsv), [`claims.tsv`](claims.tsv), [`mates-witness.tsv`](mates-witness.tsv) | What each of 236 root moves leads to against every defence, 48 reports to judge, and Stockfish's answers |
| [`sessions.tsv`](sessions.tsv) | 48 sessions above seven pieces |
| [`delivery.tsv`](delivery.tsv), [`actual-roots.tsv`](actual-roots.tsv) | 20 stops that fall in a reduction, at 17 different node limits, and where 16 actual searches reduce |
| [`model.py`](model.py), [`proof.py`](proof.py), [`questions.py`](questions.py), [`play.py`](play.py), [`transcripts.py`](transcripts.py), [`tables.py`](tables.py) | The selective search written again, the mate prover, the outcomes written by hand, the commands a session obeys, and helpers |
| [`origin.py`](origin.py), [`audit.py`](audit.py), [`derive.py`](derive.py), [`unreadable.py`](unreadable.py), [`mates.py`](mates.py), [`delivery.py`](delivery.py) | What writes the tables above |
| [`witness.py`](witness.py), [`selftest.py`](selftest.py) | A second derivation, and checks of the tools |
| [`sources.sha256`](sources.sha256), [`SHA256SUMS`](SHA256SUMS) | Digests of the files read here and of the files above |

Every case comes with its mirror, the colors exchanged. A mirror is a case of its
own: legal order is not symmetric, so its moves can take other places and its
counts differ. A mirror repeats the claim of its original, with the original's
moves.

## Asking a direct question

A direct question is put to a position itself. It does not claim that a game or a
root leads there. Where it needs earlier positions, `moves-played` is a legal
game from `start`, and `fen` is where it ends.

Ask `questions.tsv` in this state:

- **Table.** A new one of 4,096 entries (1,024 clusters of four), empty apart from
  `table-entries`. The size matters: with another one the count of
  `after-a-failed-null-move` differs. A score there is as the table
  stores it: from the side to move of that position, a mate or table win counted
  from the position. `after g1f1` is the position one move on. `-` in the place of
  a move means the entry has none. Every entry was written with probing off.
- **Killer moves** at the question's own ply, the newer first. None elsewhere.
- **History** as listed, each move with its value, for the color that plays it.
- **`previous-variation`** is what the last depth left from this position on.
- **`asked-first`** is a question to ask before, with the same memory, at that R
  and with that beta. Then add the entries, killer moves and history.
- **Probing** is off when `tables` is `none`. Otherwise load
  `verification/fixtures/syzygy` and `verification/fixtures/syzygy/cursed-win`, with
  the default options: probe limit 7, probe depth 1, fifty-move rule on.
- **`below-a-null-move`** says that the question is itself inside the search after
  a null move.

`origin.tsv` is asked the same way, with both directories loaded, at ply 1 and R 6:

- **`cold`** starts from an empty table and empty order memory.
- **`warm`** first asks the same question at R 5, with the same bounds and memory.
- **`leaf-remembered`** starts with one entry, at `table-position`: the table's WDL
  answer as an exact score, tablebase origin unresolved, no move, length 0, and
  remaining depth 7. A probe with 1 remaining stores its answer 6 deeper.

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
| `reduced`, `refused-by` | Whether the move is eligible, and every condition that forbids it. `yes` with a `drawn` value is an eligible move that a draw ended, with no attempt. `refused-by` explains, and need not be observed |
| `drawn` | The draw that ended the play. No attempt follows |
| `attempts` | Each search of the reply and its remaining depth, in order. `shorter` and `full` belong to an eligible move. The others do not: `only` is one search with the question's own bounds. In a window two or more wide, `narrow` is the one-centipawn search that a later move gets first, as shipped, and `wide` the search with the question's bounds that may follow |
| `window` | The bounds each attempt gets, from the reply's view |
| `plays` | Plays charged by each attempt. The first number includes the move itself. `1` for a shorter attempt means that the reply needed no play, and `lookups` says whether the table answered. It did in 140 of 150. In 8, all in `replies-of-replies` and its mirror, the reply's null move cuts off at once. In 2, `a-stalemate-is-dismissed` and its mirror, the reply has no legal move |
| `first-to-beta`, `first-band`, `first-origin` | The shorter return from the mover's view |
| `retried-for` | Every reason for the full attempt |
| `second-to-beta` | The full return. Only this one can end the question |
| `lookups` | What each attempt's own read of the table at the reply gave: a score, a move or nothing. `-` when no attempt follows |

Both attempts are at one ply more than the question, on one play. Three things
about them do not show in a node count everywhere, so a verifier has to see the
attempts themselves:

- **One shared path.** The move puts the reply on the earlier positions once, and
  both attempts search with that same path. `full-attempt-holds-the-reply-once` and
  `shorter-attempt-holds-the-reply-once` differ by one play when it is there twice,
  and the two without `-once` when it is missing.
- **One lookup in each attempt.** The full attempt reads the table at the reply
  again. It never gets a score there: a score needs an entry at exactly R - 1, and
  after a shorter attempt the entry is at R - 2. It can get the move the shorter
  attempt left, as in `full-attempt-reads-the-shorter-one-s-move`. For the other
  rows, observe the lookup even when it gives nothing.
- **A second attempt only for a reason in `retried-for`.** After
  `a-stalemate-is-dismissed` a needless one plays nothing and costs nothing.

`with-another-node-count` in `faults.tsv` says how many questions show each wrong
form by node count alone, origin questions included. Where it is 0 or small, the events
above or `effects.tsv` have to show it. The column describes the model. Do not pin it.

**Do not pin the score of a dismissed move.** Only its relation to beta, its band
and its origin are staged.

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
| `killer-moves-at-ply`, `credited` | Killer moves at the question's ply, and the history value of the move that ended the question. `none` means no move of its own was credited. Moves below it may still have changed history, as `history-of-the-other-side` shows. Neither changes for a shorter attempt alone |
| `replies-remembered` | The remaining depth the table holds for each reply played: R - 2 after a dismissal, R - 1 after a full attempt |
| `shorter-attempts-below` | How many reductions happened under the question's replies |
| `killer-moves-one-ply-below`, `history-of-the-other-side` | What the replies left, both attempts included |

### Questions that need care

- **`discovered-check`** and **`castling-that-checks`**. The fourth move meets every other
  condition and checks the king, but the piece that moves does not attack it. A bishop does
  in the first, and the castling rook in the second. Look at the attempts of that move:
  `only`, at R - 1. The same number of plays can come from another form.
- **`table-draw-rook`** in `origin.tsv`. The shorter reply returns 0, from a drawn
  `KRBvKR` that a probe answered. A 0 from a rule draw or a stalemate has another origin
  and is dismissed, as `a-stalemate-is-dismissed` shows. A form that skips the origin at a
  score of 0 differs here and nowhere else.
- **`below-a-null-move`** and `below-a-null-move-after-a-reply`. `below-null.tsv` has
  each move there that is fourth or later and meets every other condition. Each has one
  attempt, `only`, at R - 1. The second pair starts above the null move, at R 7: it
  shows that the guard outlasts a reply. A form that lets reductions return after
  one legal reply differs there and nowhere else.
- **`after-a-failed-null-move`** shows reductions at the question once its null move
  has failed. It says little about the search under that null move.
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
- **Every stop** leaves the earlier positions as they were, writes no entry and no
  killer move for the question, and returns no score. Entries that finished
  replies wrote stay.

### Missing and damaged tables

`unreadable.tsv` asks six questions with the tables whole, one table missing, or one
damaged. A table matters only when a probe opens it, and these are three different things:

| Table | What a probe does | What the question does |
|---|---|---|
| Missing (`missing KRvKN`) | No answer, and no error (D139). fisher checks that it has the position's own table before it looks at captures | Finishes. The search goes on past the position, so the count differs from whole tables |
| Damaged, never opened (`blessed-loss-knight` with a damaged `KRvKN`) | The rook takes the knight and wins, so the answer comes from `KRvK` | Finishes, with the count of whole tables |
| Damaged and opened | An error | Ends in the attempt named, with nothing written for the question |

- **`full-attempt-meets-the-error`** opens a damaged `KRvKN` first in a full attempt,
  after the shorter one has returned. **`shorter-attempt-meets-the-error`** opens it in
  a shorter attempt. Both use committed copies.
- **`reader-error`** is python-chess's message. An error of another reader needs other
  words, for the same table at the same position.
- **`again-with-whole-tables`** is the answer when the question is asked again with whole
  tables and the memory the error left. It is the answer of whole tables in all 10 rows.
- **`broken/wdl-bad-magic`** is `KRvKN.rtbw` with byte 0 XOR 0xFF.
  **`broken/wdl-truncated`** is its first 63,231 bytes.
- **`prepared KRBvKR`** is not committed as a damaged copy. Prepare it in a temporary
  directory from `cursed-win/KRBvKR.rtbw`, byte 0 XOR 0xFF.
- **A `missing` table** needs a directory with every other file of the two table
  directories.
- **Order of directories.** With two copies of a table fisher keeps the first
  directory's, and python-chess and shakmaty-syzygy the last one's. Put the damaged
  directory first for fisher.
- **Healthy controls.** `none`, and `broken/dtz-bad-magic`, whose WDL file is whole.
  Run each question again with whole tables after the error: it must finish.
- **The two readers meet a damaged file at different times.** python-chess and fisher open
  a table at the first probe that needs it, so `broken/wdl-truncated` fails there.
  shakmaty-syzygy checks the size when the directory is added and refuses it before any
  position. It therefore confirms 6 of the 10 errors at their positions, the ones with a
  bad magic number. The 4 truncated rows rest on python-chess alone.
- **Do not use `broken/wdl-flipped-byte`** here. It reads wrong and raises nothing.

### Stops from an actual root

`delivery.tsv` stops a search from an actual root. Send `position` and `go nodes N` in
the default mode, with the default `Hash` and no tables. Its 20 rows have 17 different
limits, because one play can be both the first and the last of an attempt.

Two positions matter, and they are not the same:

- **The position that reduces.** `reducing-line` leads to it from the root, at
  `reducing-ply` with `reducing-remaining`. It plays `reduced-move`. The reply is at
  `reply-ply`, one more, with `shorter-remaining` and `full-remaining`, 2 and 1 less.
- **The refused play.** `refused-play` is its number, `refused-move` the move, and
  `refused-ply` the ply it would reach. It is the reduced move itself, or any play
  below it.

No single layer sees a whole row:

| Where | What to check |
|---|---|
| A UCI client | The last reported depth is `last-finished-depth`, and its node count `last-reported-nodes`, both exact. `bestmove` and its ponder move are the first two moves of that depth's first variation. `bestmove` carries no node count |
| The return value of the crate `deepening` | `nodes`, exact: every play charged, the unfinished depth included. Do not ask UCI for it. `go nodes 9263` reports 5,960 at depth 5 and spends 3,303 more that no client sees |
| Inside the search | `refused-play`, `where`, and the ply and depth columns |

The unfinished depth is thrown away. A stop with no finished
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
  For a `mated` root it is `mate -3`, true at the first place. `go mate 3 depth 8`
  leaves room for that stop: `exact-search-stops-by` 6 is the depth at which the
  exact search has to have ended. A search that ignores a losing mate runs on to 8.
  With `depth 6` it would pass.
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
| D117, D119, D121, D128, D137, D139, D141, D142, D151, D181, D198, D200, D201, D202, D204 in fisher-r6y. That ticket has two decisions numbered D139. The one meant here is of 2026-12-01, on what a missing table means | Everything around the rule |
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

An independent reader (comment 18d97755) ran the eight cold `origin.tsv` questions in
shipped fisher with tables, and found another count in four. The model answered a
missing table through a capture, which D139 rules out. Following D139, it gives
fisher's nodes and probes in all four: 16,253 and 17, 17,988 and 17, 1,142 and 14,
2,686 and 15.

## How it was checked

- **The outcomes were written by hand** in `questions.py`: the first moves in
  order, each move kept at full depth and why, each full attempt and why, and the
  answer. `derive.py` plays the model and stops at any difference. Several first
  drafts were wrong. Each was settled by working the position out again from the
  rule.
- **A second derivation**, `witness.py`, imports nothing from this directory. Legal
  moves and checks come from Stockfish, the pieces from the FEN's text, and
  whether an attempt reaches beta from plain minimax. It agrees on 206 questions,
  2,382 moves, of which 1,395 are searched shorter, 1,129 attempts, the 34 moves below a
  null move and the 30 origin rows. It judges an attempt with less than 3 remaining and
  no score remembered at the reply or one move past it.
- **Wrong forms.** `derive.py --faults` breaks one rule at a time. Each of 56 wrong
  forms changes an observable of at least two questions. A changed reason alone
  does not count.
- **Three forms are the same rule**, so no test can tell them apart and none is
  asked for. The table's move is always first. The previous variation's move is
  first or second. A win in either band is always above beta, since beta is 12,751
  at most.
- **The mates** were proved by `proof.py`, which tries every defence. Stockfish 19
  agrees on all 236 root moves. All mates the model reports in the 48 sessions are
  proved, in both modes.
- **The tools** were tested by `selftest.py`: published position keys, 300
  evaluations, 20 published mates in two, a mate that a repetition stops,
  nine wrong rows that `witness.py` must refuse, a losing mate that holds at a
  lower place and not at the first, and a session with a refusal taken out or put in.
- **Damaged tables** were opened by python-chess in all 10 rows that end in an error.
  shakmaty-syzygy fails at the same position, on the same table's WDL file, in 6, and
  refuses the truncated file of the other 4 before any position. Both read every
  position with whole tables. A reader counts only when it runs to its end and echoes the
  position. `selftest.py` has six false readers that must not count, among them a crash
  and an error in the DTZ file alone.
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
- **A missing table is read as fisher reads it, not as the other readers do.**
  python-chess, shakmaty-syzygy and Stockfish look at captures first, so they can
  answer for a position whose own table is missing. fisher gives no answer (D139).
  `model.py` follows fisher, and `unreadable.tsv` rests on that: with captures first,
  `full-attempt-meets-the-error` would fail sooner, in the shorter attempt. On whole
  tables the two ways gave the same `origin.tsv` and `origin-trace.tsv`.
- **`witness.py` cannot see a killer move or a remembered move** in `below-null.tsv`,
  which leaves them out by the model.
- **No table entry was installed in fisher and no question was run against it.**
  That is the verifier's work.
- **The roots and the origin cases were found by searches that are not kept.** Each
  stands on what the scripts here prove about it. An independent reader named the two
  missing shapes, a discovered check and an origin at a score of 0, with an example
  position for each. Neither position is staged, and no value from that reading was used.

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
python3 $D/unreadable.py --check --witness TARGET/release/shakmaty-probe
python3 $D/mates.py --check
python3 $D/mates.py --stockfish STOCKFISH --check
python3 $D/delivery.py --check
python3 $D/selftest.py STOCKFISH
python3 -I -B $D/witness.py STOCKFISH
```

`STOCKFISH` is the path of a Stockfish 19 binary, and `TARGET` a directory outside
the repository. With CPython 3.15.1 the ten commands took 10 minutes in all, the longest
`audit.py --check` at 3.

## What the corrections changed

Every row of an earlier version is still here with the same values, apart from these.

The first correction:

- **`delivery.tsv`** paired the reply's ply with the R of the position that reduces.
  The two now have columns of their own. Limits and node counts are unchanged.
- **`stops.tsv`** lost its three unreadable rows. Two raised an error for a damaged
  `KRvKN` that no reader opens. `unreadable.tsv` replaces them with errors met by a real
  reader, and has the third, a damaged `KRBvKR`, with the same count of 335.
- **The audit** asks each call in its shipped setup, proves first-place losses for
  every eligible move, and counts calls, questions and controls apart. It gained six
  direct calls and two searches from a root, and lost two direct rows that no test asks.
- **The count of reductions below a null move** always read 0, because nothing
  updated it. `below-null.tsv` and two wrong forms now test it.
- **14 questions, 4 sessions and 9 wrong forms** are new. The claim of
  `after-a-failed-null-move` was too wide and is corrected.
- **New columns:** `lookups`, `with-another-node-count`, `exact-search-stops-by` and
  `last-depth-of-the-exact-search-by-the-model`.

The second correction:

- **Two shapes were missing.** `discovered-check`, `castling-that-checks` and
  `table-draw-rook` are new, each with its mirror, and so are two wrong forms that nothing
  staged before could show. Counts in `faults.tsv` rise by the new questions.
- **`origin.tsv`** gives the move's `place` in every row. It was left out when the
  table was not empty.
- **`faults.tsv`** said that ignoring the origin changes no node count. It had not looked
  at the origin questions. All of them change.
- **The second reader** was said to meet all 10 table errors. It meets 6, and
  `unreadable-witness.tsv` shows it. Two columns of `unreadable.tsv` are new.
- **`last-reported-nodes`** in `delivery.tsv` is new. The text had asked a UCI client for
  a number it never gets.
- **The audit** counts the two `bench` runs with a closed output, gives the three c3c2
  searches a row each, and follows only the commands a session obeys. One `go` command
  joins the list, for 16 that cannot begin depth 5. The 2 and the 8 are the same.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Known tablebase origin alone can require a full attempt | No real shorter reply outside both bands and below beta, another reason to retry it, or a second reader that gives another result | Legal captures by python-chess, the committed `KRBvKR` table, shakmaty-syzygy | 20 of 20 cold and warm rows, scores 1, -1 and 0. Without the origin rule none has a full attempt. 10 of 10 table positions agree | caa096f4 |
| Every shipped question with an eligible move is found, and its answer stands | A shipped question missing from the list, another count, or an answer, length or null-move outcome that differs from its staged value | The shipped cases, asked again in real order by `model.py` | 54 of 308 direct calls and root questions have an eligible move, 50 make a shorter attempt, 0 answers change. 608 reads and 504 writes search nothing | caa096f4 |
| The cases tell the approved rule from its wrong forms: eligibility, place, attempts, memory, lengths, charges | A wrong form that no question shows, or an outcome that differs from the one written by hand or from the second derivation | The specification, 6834548d, D200, D202, D204. `witness.py` with Stockfish and plain minimax | 206 of 206 agree with both. 56 of 56 wrong forms shown | caa096f4 |
| The mate and delivery cases reach a reduction, and every staged mate holds against every defence | A kind of root with no reduction, a defence that escapes, a stop that leaves something behind, or a table error that python-chess does not raise at the position | `proof.py`, Stockfish 19, D143, D190, D199 | 236 of 236 root moves agree. 45 of 48 sessions reduce. 65 of 65 stops and 34 of 34 table rows leave the question as it was, or finish it. 10 of 10 table errors met by python-chess, 6 of them by shakmaty-syzygy too | caa096f4 |
| The evidence reproduces byte for byte | A regenerated file or digest that differs | The sources above | Every table, with CPython and PyPy | caa096f4 |
| The files are dormant and add nothing outside this directory | Another path in the diff, or a test that reads them | `git diff --stat` | Additions here only | caa096f4 |

Open: independent review, the verifier's run of every case against fisher, and
green landing.

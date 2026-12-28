# Iteration 20: futility pruning

**Dormant.** Staged on 2026-12-28 for fisher-d4k.4.1 against main
`8deb2807e876d4f432a8ace03ba0bf291c396149`. No test reads these files yet. The author
writes no verifier, test or production code in iteration 20 (D192). No value here comes
from fisher's output, from a measurement or from the model of the audit that listed the
cases. Once merged the files are frozen. A value that looks wrong stops the work.

**These cases cannot show that every move left unplayed is harmless.** In three of them the
rule misses a draw that would cut off, and D216 accepts that.

## The rule

D216 in fisher-r6y, section 6. In a position at one ply of remaining depth, a move is not
played when all of these hold:

- **The search.** `SelectiveSearch` is true and the position is below the root. A null move
  or a late move reduction above it changes nothing.
- **The position.** Not in check, more than seven pieces with both kings counted, and the
  side to move has a knight, bishop, rook or queen.
- **The bounds.** `beta - alpha` is 1, and beta is from -12,751 to 12,751.
- **The move.** Not the first one tried. It takes and promotes nothing and gives no check,
  by any piece or by the castling rook. The halfmove clock is below 99, or it is a pawn move.
- **The evaluation.** E is at most alpha. E is the evaluation of the position the move
  reaches, seen by the side that moves.

Nothing is asked of a limit and nothing is charged. No ply, draw, cutoff or remembered
move comes of it. The move keeps its place, and scores E with origin evaluation. Its
length is 1, or 0 for a pawn move, and its variation is the move alone. A tie leaves the
earlier move standing.

## Files

| File | What it holds |
|---|---|
| [`successors.tsv`](successors.tsv) | 1,280 changed cells in the 971 rows of iterations 18 and 19 that D218 names |
| [`refusals.tsv`](refusals.tsv) | Iteration 19's 85 stop controls, before and after: 75 refuse a play, and in 10 the search finishes |
| [`cases.tsv`](cases.tsv), [`case-faults.tsv`](case-faults.tsv) | 61 direct questions and their mirrors, and which of them show each of 40 wrong forms |
| [`nodes.tsv`](nodes.tsv), [`windows.tsv`](windows.tsv) | Null moves that still play every reply: 48 rows by play limit and 12 windows, in the columns of iteration 18's `nodes.tsv` and `cutoff.tsv` |
| [`replies.tsv`](replies.tsv), [`repetitions.tsv`](repetitions.tsv), [`forms.tsv`](forms.tsv) | What each of those 36 replies returns and which limit refuses it, what each way to keep earlier positions answers, and 9 wrong forms |
| [`corpus.tsv`](corpus.tsv) | 98 generated positions with E and the check of every move that takes and promotes nothing |
| [`mates.tsv`](mates.tsv), [`standing.tsv`](standing.tsv) | The 48 mate sessions, every reported mate proved, and the shipped questions asked again |
| [`old-limits.tsv`](old-limits.tsv) | The 20 node limits of iteration 19's `delivery.tsv`, asked as they were |
| [`retained-faults.tsv`](retained-faults.tsv) | Iteration 19's 56 wrong forms, and the 3 that are the same rule, asked with futility pruning |
| [`coverage.tsv`](coverage.tsv) | What each audited test reads, and where that is shown now |
| [`futility.py`](futility.py), [`plain.py`](plain.py) | The rule on iteration 19's model, and the rule read a second time without python-chess or that model |
| [`successors.py`](successors.py), [`cases.py`](cases.py), [`replies.py`](replies.py), [`corpus.py`](corpus.py), [`standing.py`](standing.py), [`coverage.py`](coverage.py), [`obligations.py`](obligations.py) | What writes the tables, and what checks the map |
| [`selfcheck.py`](selfcheck.py) | Checks that the checks can fail, those of the map and of `standing.py` among them, the caller's length, and Stockfish as a witness |
| [`sources.sha256`](sources.sha256), [`SHA256SUMS`](SHA256SUMS) | Digests of the files read here, and of the files above |

Every case has a mirror, the colors exchanged. Legal order is not symmetric, so a mirror
can try its moves in another order.

## The rows that change

**No earlier file changes.** To read a retained table with futility pruning, lay
`successors.tsv` over it: at `line` of `file`, `field` holds `retained` and becomes
`successor`. Stop when the retained value is another one. `laid_over()` in `futility.py`
does this, and `selfcheck.py` shows it refusing a changed cell.

| Table | Rows that change | Fields |
|---|---|---|
| `iteration-19/moves.tsv` | 676 of 2,382 | `plays` |
| `iteration-19/effects.tsv` | 166 of 206 | `nodes` |
| `iteration-19/stops.tsv` | 51 of 65 | `refused-play`, `charged` |
| `iteration-19/unreadable.tsv` | 34 of 34 | `charged` |
| `iteration-19/delivery.tsv` | 20 of 20 | `go`, `refused-play`, `last-reported-nodes`, `nodes`, and in one row `refused-move` and `refused-ply` |
| `iteration-18/nodes.tsv` | 24 of 42 | `replies`, and what the limit does |

`below-null.tsv`, `origin.tsv`, `origin-trace.tsv` and `actual-roots.tsv` do not change. Neither
does any answer, attempt, order, length, origin, variation or remembered move of iteration 19's
206 questions, and no outcome written by hand there.

The 24 rows are `ten-replies` and its mirror without a limit and at limits 1 to 11. **Read
the other 18 rows as well**, the two limits of 0 among them. In those two `replies` still
says 10. A limit of 0 stops the search before any reply, and the tests ask only that the
number is not 0.

**The audit and `successors.tsv` count different things.** The audit on fisher-d4k.4 lists
what fails when the old numbers are kept: the test asks for an old play number and finds
something else there. `successors.tsv` gives the same observations at their new play numbers.
So `refused-play`, `charged`, `go` and the counts at a limit change in it, though 66 of the 75
refusals still refuse the same play. For `ten-replies` it also changes `replies` and the
columns of the wrong counts. At the old limits themselves the go of iteration 19 still ends at
its limit. `old-limits.tsv` has what it reports then: another count in all 20 rows, and depth 6
instead of 5 in the ten of `avoidable-knight-and-bishop`. It explains the failures. No test
needs its values.

**One stop refuses another play for a reason of its own.** The last play inside the shorter
attempt of `avoidable-knight-and-bishop-mirrored` was `b3g8` at ply 5. That move is now left
unplayed, so the last play is `g4e6` at ply 6, inside the same attempt. The next limit
refuses the first play of the full attempt, as before. Eight rows of `stops.tsv` name
another last play for the same reason. `same-request` in `refusals.tsv` marks all nine.
`remaining` and `place` there describe the position that refuses the play.

### Two derivations of every changed row

`successors.py` works each row out twice and stops where the two differ:

1. **Played.** Iteration 19's own scripts run unchanged on the search of `futility.py`.
2. **Counted.** The retained search runs with no futility pruning. `plain.py` says which of
   its plays the rule leaves out, and the numbers are counted again without them.

The second way holds only if a play left out has no play below it and changes nothing
after it. So the plays that stay are compared with the plays of the first way one by one:
position, move and ply, in 244 searches with 40,643 plays left out. They are the same.
The two ways share the retained model and its move order. They share no code for the rule.

## Null moves that still play every reply

`ten-replies` was the one position with many replies to a null move. Nine of them are now
left unplayed. D218 asks for positions that still play several, and D220 for both of these:

| | `eight-king-replies` | `ten-quiet-replies` |
|---|---|---|
| Why every reply is played | The side that replies has a king and pawns alone | The halfmove clock is 99, and no reply is a pawn move |
| How a reply ends | The other side stands pat, at a clock of 1 | A draw by the fifty-move rule, at a clock of 100 |
| What the trial returns | -365, origin evaluation, length 1 | 0, origin draw, length 1 |
| What the question returns | beta, 290, origin unresolved, length 1 | beta, -100, origin unresolved, length 1 |
| Replies refused by a limit | 0 to 7 | 0 to 9 |
| Finishes at a limit of | 8, 9 and none | 10, 11 and none |

Together they keep each purpose of the old rows. `ten-replies` stays beside them and shows
what the rule removes. **Neither family shows a reply that is played because E is above
alpha.** For that see `null-move-above-decides` in `cases.tsv`: below a real null move,
thirteen replies are played and thirteen are left unplayed, and fourteen and twelve in the
mirror, where another reply is first. E is above, equal to and below alpha among them.

**`ten-quiet-replies` is a direct question only.** Three things follow, for the mirror too:

- **No game reaches it.** White's only two legal moves are pawn moves, so no move by White
  keeps that clock. None could have kept it before either, for no pawn has moved in those 99
  plies: the king has only g2 beside it, which the pawns on f3 and h3 attack. The bishop on g1
  could only have come over f2 or h2, and both hold pawns that have never moved. Do not
  present the position as reached from a root.
- **The merged `iteration-18/derive.py` refuses these rows**, because it assumes that no reply
  is a draw. Another condition holds here. Every reply moves a king or a rook,
  takes nothing, gives no check, reaches a clock of 100 and leaves a legal move. The draw
  comes before standing pat. `endings()` in `replies.py` checks each of these.
- **The argument that exact search needs at least 20 nodes does not carry over.** It counted
  ten legal moves and a reply to each. White has two legal moves here. Compare the trial and
  the exact answer directly: exact search says `below` with -206.

**The caller's length.** D220 asks for six questions without a limit: the two old ones of
`ten-replies` and the four new ones. The test's filter, ids that start with `ten-replies`,
finds only the old two. All six need two different observations:

- **The event built by hand.** A `Leave` with score beta, origin evaluation and length 1 must
  accept a caller's length of 1 and refuse 0. It tests the checker, whatever a search returns.
- **The real return.** Observe what the trial returned, and then what the caller got: beta,
  origin unresolved and length 1 in all six. The trial's own return differs.

| Questions, each with its mirror | Beta | The trial returns | Origin | Length |
|---|---|---|---|---|
| `ten-replies`, one reply played and nine not | 84 | -84 | evaluation | 1 |
| `eight-king-replies` | 290 | -365 | evaluation | 1 |
| `ten-quiet-replies` | -100 | 0 | **draw** | 1 |

`selfcheck.py` asks the six, and shows that a cutoff which forgets the length gives 0 in each.

**Killer moves.** The trial must read neither slot, and each wrong read is a form of its own:
`killer-of-the-ply` and `killer-of-the-next-ply`. Seed the last reply of `replies.tsv`, first
at the question's ply and then one ply further: `b5c5` and `b4c4` in the eight, `a7h7` and
`a3a4` in the ten. **Do not turn the move for the mirror.** `a7h7` becomes `a2h2`, which is
eighth of ten there. Either wrong read moves the seed to first. The
ordinary exact search of the switched position does put a killer move of its own ply first,
which shows that the seed is live. Assert that the filter finds four rows, two in each color.

**A table score below the null move.** Of the two only the eight can show it. At a clock of
99 the stored score is refused by the clock already.

### Repetition across a null move

`king-repeated-across` and `king-repeated-across-long` reach the position of the eight by a
game. After `b5a4` the king stands where it stood twice before. A search that discards
earlier positions at the null move answers `at least`. `repetitions.tsv` has what the wrong
ways answer:

| Kept across the null move | Short game | Long game | Either without earlier positions |
|---|---|---|---|
| Nothing but the switched position, as it should be | at least | at least | at least |
| The earlier positions | **below** | **below** | at least |
| The earlier positions and the switched one | at least | **below** | at least |
| Nothing | at least | at least | at least |

So the short game alone cannot show the second wrong form. Each game has a control at its
own clock, `king-same-without-earlier-positions` and `king-same-without-earlier-positions-long`.

## The new questions

Ask `cases.tsv` as [iteration 19's README](../../iteration-19/README.md#asking-a-direct-question)
says, with probing off. `history` gives its moves in order, the first with 1,000 and each next
one 100 less.

| Column | Meaning |
|---|---|
| `played` | Each move played at the question, in order, with every reason. Reasons explain and need not be observed |
| `unplayed` | Each move left unplayed at the question, in order, with E |
| `unplayed-below` | How many moves are left unplayed deeper in the search |
| `answer`, `score`, `length`, `origin`, `variation` | What the question returns. After a cutoff `variation` is `-`, which means **not asserted**: the caller may still find the line of an earlier move there |
| `claim` | What the row shows. In a mirror it names the mirror's own moves, and says so where the other order shows less |
| `nodes` | Every play charged. With one play fewer allowed, the question stops |
| `nodes-without-the-rule`, `answer-without-the-rule` | The same question to the retained search. They are not pinned |

- **`evaluation-below-alpha`, `-equal-to-alpha` and `-above-alpha`** put alpha at 20, 19 and
  18 around `a1d1`, which leads to 19.
- **`beta-less-12751` and its neighbour** play the same. No evaluation reaches that low, so
  the lower end of beta's range cannot be observed.
- **`beta-less-2700` and `beta-less-2745`** hold the rule far below zero, where evaluations do
  reach. In the first every later move is left unplayed. In the second the evaluation keeps one.
- **`stalemate-at-beta`, `third-occurrence` and `second-occurrence`** answer `below` where the
  retained search answers `at least`, by the draw that is missed. `stalemate-below-beta` scores
  the stalemate by its evaluation.
- **`first-move-loses-by-mate`** has a first move that the reply mates. See below.
- **`clock-98`, `clock-99` and `clock-99-pawns`** hold each side of the clock's limit.
- **`shorter-attempt`** is iteration 19's `confirmed-by-play`.

**A first move that loses by mate changes nothing.** In `first-move-loses-by-mate` White takes a pawn
with `a1a7` and leaves the last rank. `e8e1` takes the bishop and mates. White's best score is then
-99,997, and D216 still leaves each of the 16 later moves unplayed. `a1a6` has the greatest E, 155, below
alpha at 200. It gives the score, the origin, the length of 1 and the line, though it would be mated too:
an unplayed move is judged by its evaluation alone.

- **The wrong form.** `played-while-losing-by-mate` plays on until some score is no loss by mate.
  Stockfish prunes with such a condition. Here the second move is then played. Its reply stands pat, so score,
  origin, length and line all stay the same. **Only the moves played and the charge tell: 3 plays instead
  of 2.** Assert both.
- **Which score the wrong form reads.** The best score of the moves already tried at the position. It is
  not alpha, which is never a mate where the rule applies, and not the greater of the two: a condition on
  either never holds. It is not the value that stands for "no move tried yet" either. The first move is
  always played, so no move is left unplayed while that value stands.

**No question is itself a draw.** A search looks for a draw when it plays the move that reaches
a position. A direct question starts after that, so it would search a drawn position that no
caller would. `cases.py` stops at one. Two rows need earlier positions:

| Question | The question itself | The missed draw |
|---|---|---|
| `third-occurrence`, ply 1 | A second occurrence. The first is before the root, so it is no draw | `g1f3` makes a third |
| `second-occurrence`, ply 4 | A second occurrence. The first is the root, and only one after the root counts | `f1e1` at ply 5 makes a second, and the first is ply 1 |

`third-occurrence` started one move earlier in the first version of these files. That made
the question itself a third occurrence.

`standing.tsv` leaves out six questions of iteration 19's audit. Each hands on a previous
variation, and four also seed a killer move below the null move. They need a later reply,
which `ten-replies` no longer has. `forms.tsv` asks for the killer moves on the two new
families. **Nothing here hands on a previous variation below a null move.**

`corpus.tsv` serves the two exact checks D218 approved. Before a move is left unplayed,
its predicted E and check must equal those of the position it reaches. The file has every
piece kind with every way it can give check, uncovered and double checks and both kinds of
castling among them. `corpus.py` checks 85,133 moves both ways
as it generates, those of the positions it keeps among them.

**Compare E as a number.** The sets of played and unplayed moves in `cases.tsv` do not show an E that
forgets the castling rook. It is 11 to 13 too low there, and alpha is 2,999. The numbers in
`unplayed` and in `corpus.tsv` show it.

## Columns of the other tables

The headers of the tables send a reader here. `cases.tsv` is described above. `nodes.tsv` and
`windows.tsv` have the columns of iteration 18's `nodes.tsv` and `cutoff.tsv`, and
[its README](../../iteration-18/README.md) describes them.

| Table | Columns |
|---|---|
| `successors.tsv` | `row` names the row for a reader. `file`, `line` and `field` find the cell |
| `refusals.tsv` | `row` is the control and its old play number. `retained-play` and `play` are the old and the new number, and `charged` the plays before it. `position`, `move` and `ply` are the refused play now, and `retained-move` and `retained-ply` the one refused before |
| `mates.tsv` | One selective session a row. `name`, `root`, `multipv`, `go`, `must-finish` and `may-stop-on` are those of iteration 19's `sessions.tsv`. `last-depth` is the depth it stops at now, and `last-depth-in-iteration-19` the one before. `mates-proved` counts the mates it reports, at every depth and place: each is proved, or the script stops. `unplayed` counts the moves left unplayed in the whole session |
| `standing.tsv` | One source of questions a row. `source` is the table or session, by the name `audit.py` gives it. `kind` says whether a shipped test asks it or it is a control of the audit. `questions` is how many there are. `stand` is how many pass what is compared: `all`, or the script stops. What that is differs by source, see below. `unplayed` counts the moves left unplayed over all their searches. `audit.py` asks a direct question twice, with the late move reduction and without |
| `old-limits.tsv` | `name`, `go` and `nodes` are the old limits. The other columns are the last finished depth and the last reported count at that limit, now and in iteration 19 |
| `replies.tsv` | One reply to the null move a row, in order. `position` and `reached` are before and after it. `ends-by` says how it ends, and `score`, `origin` and `length` what it returns to the side that replies. A limit of `refused-at-limit` refuses it, with `charged-when-refused` plays before it |
| `repetitions.tsv` | One question and one way to search it a row. `search` is `right` or one of the wrong ways above. `repeating-reply` is the reply that repeats, and `earlier-occurrences` how often its position stood before |
| `forms.tsv` | `right` and `wrong` are the plays below the null move with the score and length returned, in the right form and in the wrong `form`. `shown` says whether the two differ |
| `corpus.tsv` | `moves` has every move that takes and promotes nothing, with E and `check` where it gives one |
| `case-faults.tsv` | `cases-that-show-it` counts the cases that differ under the wrong form, `with-another-node-count` those whose charge differs, and `the-first-ones` names three |
| `retained-faults.tsv` | The questions of iteration 19 that show each of its wrong forms, now and in its own `faults.tsv` |

**What `standing.py` compares.** It asks 305 questions, and 291 of them have a staged value to compare with:

| Questions | Compared |
|---|---|
| 142 direct | The side of beta, or that a limit stops the search, and what the null move does where it is staged. For 8 the returned length, for 42 the plays and the deepest ply, for 61 the score of the cutoff, and for the 4 with a refused mate the null move's score |
| 10 direct, a draw by rule or a second occurrence | Score 0, the origin, no play and no null move |
| 139 from a root | For 2 the side of beta, for 18 every reported score, for 58 the depth and report of `go mate`, for 54 the plays at a limit, for 4 depth 5 with no mate, for 3 one play a depth |
| 6 `perft.epd` roots, null moves | No staged value. Some root of the six plays a null move, and exact search none |
| 6 `perft.epd` roots, `go depth 5` | No staged value. Each finishes depth 5 |
| 2 with kings and pawns | No staged value. Two sizes of Hash give different counts |

- **`audit.py` compares less.** It has nothing staged for the four second occurrences at ply 5, and no null
  move for the two third occurrences and the four refused mates. `against()` in `standing.py` adds the
  draws, the scores of the cutoffs and the scores behind a refused mate. They come from the retained tables
  and from what `null_move_trial.rs` asserts. The deepest ply of a draw is not compared.
- **The mate sessions.** 36 of the 48 have a staged last depth. Of the other twelve, eight end early, on the mate
  that `sessions.tsv` lets them stop on. Four reach the depth of their command. `last-depth-in-iteration-19` is not compared.

## Coverage

`coverage.tsv` maps each item of the two audits on fisher-d4k.4 (`63e23d9c` and `968bf143`), one row for
each table that a test reads or for each separate observation. The items are the twelve tests that fail
(`test 1` to `test 12`), the 24 that the rule reaches and that still hold (`holds 1` to `holds 24`, in the
order of the audit), and the 32 of the second audit under their own names.

| Column | Meaning |
|---|---|
| `item`, `obligation` | The item of the audit, and the name of one thing it asks for |
| `reader` | The test, or the script or README that reads the rows |
| `reads`, `rows` | A selection of a retained table, and how many rows it finds. `none:` says what a test without a table does |
| `scope` | `all` when these are all the rows the test keeps of that table, `part` for some of them, `named` where a procedure names them |
| `changed` | How many of those rows `successors.tsv` changes, and in which columns |
| `names`, `colors` | The cases found, mirrors aside, and whether both colors are there |
| `now`, `rows-now` | Where the observation is shown now. `unchanged` and `laid-over` are the same rows, without a successor and with it. `same-rows` keeps the rows of a new table that name the retained ones |
| `refuses` | The wrong form or mistake that the rows refuse |
| `run-here` | What was asked here with the rule, and what was not |
| `left-to` | Who has to use the row |

**The tests' own source decides what they read.** `coverage.py` takes it from `8deb2807` with `git show`,
so it needs a checkout with that commit. It works out the tables that each test names, itself or through
the functions it calls. The filters of the tests are transcribed there by hand, beside words of the source
that have to be in it.

**Each obligation has its own rows.** `obligations.py` gives the reader, the retained rows and the rows
that show them now, by name, limit, form, search or refused play. It was written by hand from the
audits, the source and the retained tables, and does not read the map. One author wrote both.
`coverage.py` compares both sides row by row, each row once. An obligation without a table has words of
its reader's source in place of rows, and so have three that share their rows with another.

- **Tests 1 and 2 share the direct questions.** A question belongs to test 2 when one of its moves is
  searched shorter or its effects count shorter attempts below, and to test 1 otherwise:

| | Questions | Of these, effects that change | Rows of `moves.tsv` | Of these, rows that change |
|---|---|---|---|---|
| Test 1 | 50 | 14 | 366 | 112 |
| Test 2 | 156 | 152 | 2,016 | 564 |

- **The 971 rows are read once each** by tests 1, 2, 4, 5, 6 and 9 together. Test 3 reads four rows of
  test 2 again, tests 7 and 8 the rows of test 6, and test 10 two of test 9.
- **`selfcheck.py` alters the map**, one thing at a time, and `coverage.py` refuses each alteration it tries:
  a row dropped, told twice, or in the place of another of its item, also under that one's name. A row
  under every other reader. A selection with a row missing, with another or a repeated row in its place, or
  without the mirrors. In a selection of more than 100 rows that is tried for one row of each case. The
  four selections of another limit, or of the right search, that an earlier version took are tried by name.
- **What is read by people alone:** `observation`, `refuses`, `run-here` and `left-to`, apart from the names of the wrong
  forms and the words quoted from a source. In 14 pairs of rows from two items the rest is the same, so
  only these words and the names tell the two apart. The transcribed filters and `obligations.py` are read by people too.
- **The map covers these audits.** It is no list of every test that the rule reaches.

**Twelve of the 24 that hold were not asked here.** `holds 10`, `12`, `13`, `16`, `17`, `18`, `20`, `22` and
`23` have no table, and that they hold rests on the audit alone. The rule cannot reach the other three:
`holds 14` searches in exact mode, and `holds 15` and `24` have fewer than eight pieces. `standing.py` asks the
16 actual roots of `holds 2` and the 45 sessions of `holds 3` that reduce. `run-here` says what was asked
for each of the rest.

### Left to the verifier

- **An unplayed move asks for nothing.** Show that none reaches the request for a play: no
  admission, no limit asked, no charge. A count that is right does not show it alone.
- **What a move left unplayed is worth.** Compare E and the check of a generated move with the position it
  reaches, by `corpus.tsv`, as numbers. The set of moves left unplayed does not show a wrong castling rook.
- **A loss by mate suspends nothing.** `first-move-loses-by-mate` and its mirror, by the moves played and the
  charge.
- **Every filter finds its rows.** The six of E3, four rows for the killer moves and six for the
  caller's length. Assert the number, since a loop over no row passes.
- **Both killer reads, both observations of the caller's length, and the count of each mode.**
- **A previous variation handed on below the null move**, apart from the killer reads and from a changed clock.
  `a_trial_ignores_killers_in_both_relevant_slots` has to ask the four rows of `nodes.tsv` without a limit, three
  times each: with no killer move, with one at the ply and with one a ply further. The parent needs a previous
  variation in every run, its first legal move, since an empty one hides the fault. Only the
  entry in the trace shows it: no answer or count here does. The faults of the entry itself, left out,
  told twice or late, need the same rows where a killer move is seeded.
- **The wrong forms.** All runs here are runs of the model. What was run with futility pruning:

| Wrong forms | Run here | Left |
|---|---|---|
| 40 of the rule | `case-faults.tsv` | In fisher |
| 56 of iteration 19 and 3 that are the same rule | `retained-faults.tsv` | In fisher |
| 9 of the null move on the new replies, and 2 that keep earlier positions | `forms.tsv`, `repetitions.tsv` | In fisher |
| The 34 others of iteration 18, and 2 that only the trace shows, a changed clock and a previous variation | **None on their own rows.** Only the right search was asked again | In fisher, by the rows iteration 18 names |

**The mode switch has no staged number.** The test measures the fresh count of each mode
and compares both the clear and the reuse with the count of that same mode.

**The optional fault procedures** of the iteration 19 README and `faults.py` name fixed plays.
The new places are in `coverage.tsv` under P1 to P6. In `confirmed-by-play` play number 63
now falls past the horizon. The stop that took its place is play 52, an ordered choice.

## Sources

| Input | Used for |
|---|---|
| D216 (`f37e7cb3`), D218 (`ca91d498`), D220 (`586ed749`), D221 (`1060f56d`) on fisher-r6y | The rule, the scope, and what both reply families must show |
| `iteration-19/model.py` and its scripts, unchanged | The search around the rule. What that model rests on is in [its README](../../iteration-19/README.md#sources) |
| `iteration-18/rule.py` and `derive.py`, unchanged | Exact scores, null move scores and the walk behind `nodes.tsv` |
| [`pesto.tsv`](../../piece-square-tables/pesto.tsv) | E, read once by `pesto.py` and once by `plain.py` |
| The two lists of the audits | Which rows and observations to map. Their predicted counts were not used |
| python-chess 1.11.2 on CPython 3.15.1 and PyPy 3.11.17 | Legal moves and checks. Both write the same bytes |
| Stockfish 19 | A second list of legal moves and checks: 4,502 moves of 168 positions |

The positions of both reply families and both games came from a separate investigation on
fisher-d4k.4 (`e8d381ce`). Every value was derived here before that investigation's tables
were opened. The comparison covers every field of the 48 + 12 rows, matched by id and, in
`nodes.tsv`, by limit, and the four killer moves that D220 names. The first version of these
files (`cd298b5f`) differed in two things, which D221 (`1060f56d`) settles:

- **Four ids.** The controls of the games were named
  `king-repeated-across[-long][-mirrored]-without-earlier-positions` here and
  `king-same-without-earlier-positions[-long][-mirrored]` there. They now have the ids of the
  investigation. Their other 18 fields were equal, and are as they were.
- **One killer move.** The mirrored ten was seeded with `a2h2`, not `a3a4`. Two cells of
  `forms.tsv` changed, and each wrong read was shown before and is shown now.

All 60 rows now match in every field.

## Reproduction

From this directory, with python-chess 1.11.2 on a path that holds no other version:

```sh
shasum -a 256 -c SHA256SUMS
python3 -B successors.py --check         # needs no network, 6 processes
python3 -B cases.py --check
python3 -B cases.py --faults --check
python3 -B cases.py --retained-faults --check
python3 -B replies.py --check
python3 -B corpus.py --check
python3 -B standing.py --check
python3 -B coverage.py                   # reads the tests at 8deb2807 with git
python3 -B selfcheck.py STOCKFISH
```

`sources.sha256` has paths from the repository root. Run `shasum -a 256 -c` on it there.

## Limits

- **One model stands behind most counts.** The second derivation shares its move order and
  everything but the rule. A mistake in the retained model would be in both.
- **python-chess is behind both readings of the search.** `plain.py` and Stockfish confirm
  evaluations, checks and legal moves without it, and nothing about the search.
- **The model hands on no previous variation below a null move, and has no trace.** `replies.py` passes none, and
  `standing.py` leaves out the calls of `audit.py` that do.
- **The lower end of beta's range cannot be shown.** `beta-less-12752` plays the same with the
  condition and without it.
- **`omission-deepens` cannot be shown.** The first move is always played and reaches the same
  ply. It is listed as the same rule.
- **No run of fisher is reported.** The wrong forms here are forms of the model. That a wrong
  fisher fails is for the verifier to show, both killer reads and both colors included.
- **No bench count is staged.** Those are measured under their own review (D215, D218).

## Claims

The sources are those of main at `8deb2807e876d4f432a8ace03ba0bf291c396149`, whose tables and `crates/` this
branch does not change. "This change" is the commit that last touched this file. Its own hash cannot stand
here and is recorded on fisher-d4k.4.1 and on the pull request.

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The 971 rows are what D216 gives | A cell differs between the two derivations, or another row changes | D216, by the two ways above | The same in every cell. 971 rows, no other | This change, on 8deb2807 |
| What was asked again of iterations 18 and 19 holds, as far as it is compared | A compared answer or a hand-written outcome changes | Their frozen files | None changes in 206 outcomes, 16 actual roots, the side of beta and the null move of 72 cutoffs, and what is compared in 291 of the 305 questions of `standing.tsv`. The other 14 have no staged value | This change, on 8deb2807 |
| Both reply families and both games show what D220 asks | One of 48 + 12 rows differs, a reply is left unplayed, or a wrong form escapes | `iteration-18/rule.py`, and the search of `futility.py` with the rule and without it | All hold. Each of 9 wrong forms is shown, in both colors | This change, on 8deb2807 |
| The questions show each of the 40 wrong forms tried, in both colors | A wrong form changes no case of a color | Outcomes written by hand in `cases.py` | 40 of 40. The lower end of beta's range has no form that shows | This change |
| A first move that loses by mate suspends nothing | A later move played, another score, line or length, or more than 2 plays | D216, written by hand from the evaluations of `plain.py`, and the mate by python-chess and Stockfish | Holds in both colors. The wrong form charges 3 | This change |
| No question is a draw itself, and three miss a draw that cuts off | A question that is drawn, or a missed draw that the retained search does not cut off by | D119, D121 and D216, by the model's draw rule and python-chess | None in 122. The three and their mirrors hold | This change |
| None of the 56 wrong forms of iteration 19 escapes | A form is shown by fewer questions than before | `iteration-19/faults.tsv` | 56 of 56, each by as many questions | This change, on 8deb2807 |
| E and the check of a move are exact | A generated move differs in either reading | `pesto.tsv` and the rules of chess, by python-chess, `plain.py` and, for checks and legal moves, Stockfish | None differs in 85,133 checks of the generation pass | This change |
| No reported mate is false | A mate that some defence escapes | `iteration-19/proof.py` | Every mate the 48 sessions report is proved | This change, on 8deb2807 |
| Each obligation of the map has its reader and its exact rows, before and now | A row missing, repeated or in the place of another, another reader, a missing or repeated obligation, or an alteration tried by `selfcheck.py` that passes | The source of 52 tests, by filters transcribed by hand, and the two audits, by `obligations.py` | 132 rows for all 68 items. Every alteration tried is refused | This change, tests at 8deb2807 |
| `standing.py` stops at a wrong draw, cutoff score or score behind a refused mate | One of these altered answers passes | The retained tables and the assertions of `null_move_trial.rs` | All refused. `audit.py` alone accepts four of them | This change, tests at 8deb2807 |

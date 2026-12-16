# Expectations

Expected values that came from outside the implementer: published perft counts, solved test positions, examples the owner approved. Tests read these files. See [evidence rules](../../docs/verification/evidence.md).

Use the feature folders for expected answers, derivations and playback
sessions. Shared inputs live in [fixtures](../fixtures/README.md), and
completed measurements live in [strength records](../../strength/README.md).

- [Rules and positions](#published-perft) covers perft, mates and hashes.
- [UCI transcripts](#uci-transcripts) explains the session format and playback.
- [Search and evaluation](#looking-past-the-horizon) covers search reference
  values, evaluation, move ordering and search windows.
- [Match and guard cases](#outside-match-records) covers outside matches,
  SPRT history and guard fixtures.

## Rules

- Every file starts with where its values came from (a link, a tool and its version) and the date they were taken.
- A value is committed before the code that has to meet it, in a commit of its own.
- For [a case first found in review](../../docs/verification/evidence.md#a-case-first-found-in-review), the regression test may follow the code under review if that code already handles the case correctly. Someone other than the implementer derives the expected value from a published result, an independent implementation or an external tool and stages the case in a separate commit before activation. Never use fisher's own output for this case. Before activating it unchanged, show the test failing for the intended reason on a deliberately broken copy of fisher and record the run. Do not commit the broken copy.
- The agent implementing a ticket does not edit this directory. If a value looks wrong, it stops and says why.
- This directory is a protected path: a commit that touches it needs a `Guard-Change: <why>` line on its own in the commit body, and the human reads it.

fisher-l7f.1 supplied the original UCI transcripts before protocol code, and
fisher-l7f.2 supplied the published perft counts before move generation.
The 15 searched transcripts that expect an `info` line come from fisher-2aj.2.

## UCI transcripts

The runner plays sessions in each feature's `sessions/` directory when a
transcript test names them. General protocol sessions live in
[`uci/sessions/`](uci/sessions/), including whitespace, castling letters and
FEN board cases. Every `.uci` file in a session directory needs a playback
registration or a staged entry with its activation ticket.
Each `.uci` file describes one session with a fresh fisher process. Read
the records top to bottom. Blank lines and lines starting with `#` are
comments. The header gives the sources and date. A comment above a command
or response names the passage or owner decision that supplies its expectation.

| Record | Meaning |
|---|---|
| `> text` | Send the text and flush standard input. Append LF. Preserve whitespace after the prefix. |
| `>CR text` | Send and flush as above. Append CR. |
| `< text` | Read the next standard-output line and compare its text exactly, excluding the line ending. |
| `<* text` | Consume zero or more consecutive matching searched `info` lines before the next reply or clean exit. See [Repeated searched info](#repeated-searched-info). |
| `! eof` | Close standard input. |
| `! exit` | Require clean process exit and no further standard output. If input is still open, keep it open until exit. |
| `! fail` | Require no further standard output and a process exit with a non-zero status, not a signal. If input is still open, keep it open until exit. See [A failed exit](#a-failed-exit). |

In both send records, decode `\t` as TAB, `\r` as CR, `\\` as a backslash,
and `\xNN` as one byte written with two hexadecimal digits.

The following expected lines have special meanings. All other responses are exact.

| Expected line | Match |
|---|---|
| `< id name fisher {version}` | Substitute the version of the fisher binary under test. |
| `< info string {message}` | Match one `info string` line with any message. |
| `< info string {message:fragment}` | Match one `info string` line whose message contains the case-sensitive fragment. |
| `< bestmove {legal}` | Match one `bestmove` whose move an independent implementation lists as legal in the current position, and whose ponder part is right (see [The ponder move](#the-ponder-move)). |
| `< bestmove M`, M a UCI move or `0000` | Match one `bestmove` whose move is exactly M, and whose ponder part is right. |
| `< bestmove M ponder P` | As `< bestmove M`, and the ponder part must name exactly P. |
| `< info depth D seldepth {seldepth} multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}` | For a literal positive depth D, match one searched `info` line against the [allowance pattern](#searched-moves). |
| `< info depth 4 score {score} nodes {nodes}` | Used only by the scripted runner fixtures. Match one short searched `info` line with the S and N forms of [Repeated searched info](#repeated-searched-info). |

For `{legal}`, the reference starts at the starting position and follows
accepted `position` commands and their move lists. A `bestmove` reply does
not itself advance the position. For `go infinite`, check `readyok` before
sending `stop` so an early `bestmove` fails by output order. The runner uses a
hang timeout for reads and process exit.

### The ponder move

A `bestmove` line is `bestmove M` or `bestmove M ponder P`: single spaces,
M and P each a UCI move, nothing after P (UCI, `bestmove`). Any other text
after M fails.

The runner decides from the search's own lines whether a ponder move is
required, and which (fisher-r6y D106). The last finished depth is the last
group of full-spelling searched `info` lines the runner read since the
previous `bestmove`; variation 1 is its line with `multipv 1`.

- **Required** when M is not `0000`, a last finished depth exists, and the
  principal variation of its variation 1 has two or more moves. P must be
  that variation's second move, and shakmaty must list P as legal in the
  position after M is played on the search's position.
- **Absent** in every other case: no searched line before the `bestmove`
  (no depth finished, D20), a depth-0 line (no legal move, D41), a variation
  of one move (depth 1, or a best move that ends the game, D5), or M equal
  to `0000`. A short-spelling line (`info depth D score S nodes N`, used by
  the runner fixtures alone) has no variation, so after one the ponder move
  is absent.
- If a ponder move is required and the runner cannot know the search's
  position, it fails and asks the session to read `bestmove` before sending
  the next `position` or `go`, as for `{legal}`.

The comparison of `equal-scores.uci`'s two runs compares M only. Each run's
ponder move is checked as above.

A literal `ponder P` in a record is an expected value from outside fisher:
the staged sessions use one only where the plain minimax of
[`searchmoves/reference.py`](searchmoves/reference.py) gives every
principal variation of the best root move the same second move
([`second-moves.txt`](pondering/second-moves.txt)).

### Searched moves

The sessions that read an `info` line before sending `isready` under
`go infinite` expect that line before `readyok`. The owner approved both
terminal `info` lines on 2026-11-23 in a comment on fisher-2aj.2.

Run [equal-scores.uci](uci/sessions/equal-scores.uci) twice in fresh
processes. Require each `bestmove` to match `{legal}` and compare the two
actual UCI moves for equality, as required by rule 6. This comparison is
part of running that transcript and uses the existing `{legal}` record.
Run [material-zero.uci](uci/sessions/material-zero.uci) once to check the
exact score for a position with no captures within four plies.

The depth-four searched lines in `uci/` use fisher-r6y D41 and Stockfish sf_19
(edb0d9d), read on 2026-11-24.
See [`UCIEngine::on_update_full`](https://github.com/official-stockfish/Stockfish/blob/edb0d9d/src/uci.cpp#L654)
and [`SearchManager::output_pv`](https://github.com/official-stockfish/Stockfish/blob/edb0d9d/src/search.cpp#L2273).

```text
< info depth 4 seldepth {seldepth} multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}
```

Match the entire output line after removing its line ending. With every
allowance in place, use this anchored regular expression. Require exact
text for any literal score or node count. Only `position-moves.uci` uses
the score and node allowances together.

```regex
^info depth [1-9][0-9]* seldepth [1-9][0-9]* multipv [1-9][0-9]* score (?:cp (?:0|-?[1-9][0-9]*)|mate -?[1-9][0-9]*) nodes (?:0|[1-9][0-9]*) nps (?:0|[1-9][0-9]*) time [1-9][0-9]* pv [a-h][1-8][a-h][1-8][qrbn]?(?: [a-h][1-8][a-h][1-8][qrbn]?)*$
```

The depth in the expected line is a literal; `{depth}` belongs to the
repeated record alone. Time is a whole number of milliseconds of at least
1 with no leading zero. The principal variation contains one or more UCI
moves separated by single spaces. It can run past the horizon (D143).
`seldepth N` follows `depth D`. N is at least 1 and at least the number of
moves in the principal variation. A record may state N, use `{seldepth}`,
or omit the slot to accept any valid N. See the
[seldepth allowance](past-the-horizon/seldepth/README.md). Each move contains two squares
and an optional lowercase promotion suffix. The move pattern excludes
`0000`. Digits in every allowance are ASCII. The runner checks the nodes
per second from the reported nodes and time. At depths 1 to 4 it also
checks the principal variation under D5. A literal score is itself the
expected value.

The runner cannot tell whether a `{score}` is the right score: it does not
compare the score end to end with the search, which would need a
dependency from `fisher` on `search` or a table of literal scores that
every change to the evaluation would rewrite (D35, D47). The check is
split instead (fisher-4yn.4):

- The tests of `search` compare the search with plain minimax at every
  position in [`verification/fixtures/open-scores.txt`](../fixtures/open-scores.txt),
  at depths 1 to 4.
- The runner fails on a `{score}` at depths 1 to 4, in any searched `info`
  line with or without a principal variation, from a position that file
  does not list.
- The tests of `uci` check that the `info` line carries the score the
  search returned.

The runner checks a `{score}` only against a position it is sure of, and
fails loudly when it is not sure. It may fail a valid transcript; it must
never check against the wrong position.

- It splits each record into commands where `uci` ends a line: at CR, and
  at LF unless LF follows CR. It reads nothing after `quit`.
- It sets a position up as `uci` does: `startpos` or a FEN with at least
  piece placement and side to move. Missing fields default to no castling
  rights, no en passant square, a halfmove clock of 0 and a fullmove number
  of 1. The runner ignores tokens after the sixth FEN field up to the exact
  word `moves` and matches the moves ignoring ASCII letter case. After
  applying the UCI field defaults and castling aliases, it accepts exactly
  the FENs `rules::Position::from_fen` accepts. It keeps the move counters
  in 64 bits and retains the position after a rejection.
- A search's position is known only when its `go` was sent while fisher
  was known to be idle: at the start, after the previous search's
  `bestmove` was read, or after `stop`, since fisher finishes a stopped
  search before it reads on. The search's `info` lines and `bestmove` are
  checked against that position.
- A `position`, `ucinewgame` or `go` sent while a search might still be
  running makes the position unknown until a `position` sent while fisher
  is known to be idle. A `{score}` at depths 1 to 4, a principal variation
  or a `bestmove {legal}` from a search with an unknown position fails,
  and the message asks the session to read `bestmove` first or to use a
  literal value. Such a `go` also leaves every later search's position
  unknown, because the runner cannot tell whether fisher started it. During
  `go infinite` before `stop`, fisher always rejects `position` and `go`,
  so those leave the position known.

A searched line at depth 5 or deeper gets the spelling, length and
node-rate checks only, `{score}` included, as the `full-spelling` case in
[`uci-runner/`](uci-runner/) expects. The repeated matcher does not require
the depths to increase, so a repeated record can match such a line, and
nothing checks whether its score is right.

### Transcripts for search on its own thread

fisher-2aj.5 activates the five sessions authored in fisher-5sg.12 in [`uci/`](uci/sessions/).

### Iterative deepening transcripts

fisher-5sg.13 independently derived the [active sessions](uci/sessions/) on
2026-11-24. The `go depth`, `go nodes` and `go movetime` cases each start a
fresh session in `go-depth.uci`, `go-nodes.uci` and `go-movetime.uci`. The depth
and node cases use the default depth of four until their limits are implemented.
The movetime case runs within the stated time for the move.

Each finished depth has its own required reply with a literal depth.
For depth D, the node total adds the counts of every search from depth 1
through D. Each individual search counts the nodes at plies 1 through its
depth. For example, a search without cutoffs reports 20, 440, 9762 and
216365 nodes from the starting position. The three score allowances in
`position-moves.uci` retain `{score}` at every depth. The derivation
script and its results are on fisher-5sg.13.

fisher-4yn.1 replaced every node total at depth 2 or more in `uci/` with
`{nodes}` on 2026-11-25. Once the search makes cutoffs, such a total depends
on the order of legal moves, which nobody chose (fisher-4yn). Scores,
depths, principal variations and `bestmove` stay exact, and so does every
total at depth 1, which is the number of legal moves at the root. So does
a depth-2 total below a root with one legal move, where depth 2 plays
every reply (owner decision on PR #74, 2026-11-25). See
[Search with cutoffs](#search-with-cutoffs).

The runner compares moves from two fresh processes for `equal-scores.uci`.
The `terminal-positions.uci` session requires one depth-zero line for each
position. The bare searches are included in the active [`go-infinite.uci`](uci/sessions/go-infinite.uci).

Rules 2 and 3 of fisher-2aj score a position at the horizon by material
without asking whether it has a legal move. A mate one ply beyond the
depth searched therefore reads as material: the mate-in-one position
reports `cp 900` at depth 1 and `mate 1` from depth 2. Stockfish would
report `mate 1` at depth 1.

### Search that deepens until stop

fisher-5sg.3 independently derived these sessions and the
[controlled schedules](uci-deepen-until-stop/README.md) on 2026-11-24.

| Active session | What it covers |
|---|---|
| [`go-infinite.uci`](uci/sessions/go-infinite.uci) | Search during commands and bare searches. |
| [`go-infinite-terminal.uci`](uci/sessions/go-infinite-terminal.uci) | A terminal position. |
| [`stop-position-go.uci`](uci/sessions/stop-position-go.uci) | D24 and a rejected position leaving the root unchanged. |
| [`quit-while-held.uci`](uci/sessions/quit-while-held.uci) and [`end-of-input-while-held.uci`](uci/sessions/end-of-input-while-held.uci) | Exit with a held move. |
| [`quit-while-deepening.uci`](uci/sessions/quit-while-deepening.uci) and [`end-of-input-while-deepening.uci`](uci/sessions/end-of-input-while-deepening.uci) | Exit during a search that may report finished depths. |

### Limits on depth and nodes

fisher-5sg.5 derived the [successor sessions and controlled schedules](uci-depth-and-nodes/README.md)
on 2026-11-25. The runner reads the active [depth session](uci-depth-and-nodes/sessions/go-depth.uci)
and [nodes session](uci-depth-and-nodes/sessions/go-nodes.uci). fisher-5sg.6 uses the controlled
schedules for node entry and command order. The sessions distinguish explicit
limits that finish depth 5 from the default search through depth 4.

### Repeated searched info

Source: fisher-r6y D15 and fisher-5sg decision 1, approved by the owner on
2026-11-24. See the [runner fixtures](uci-runner/repeated-searched-info.md).

After the literal prefix `<* `, use the full spelling under D41. The
scripted fixtures also use a short spelling. The spelling in the record
selects the grammar for every match.

```text
info depth D seldepth L multipv 1 score S nodes N nps R [tbhits H] time T pv P
info depth D score S nodes N
```

The fixtures also use the short spelling in ordinary `< ` responses,
where it accepts allowances at literal depth 4.

fisher-8hc.6 chose the verdicts of every fixture, and fisher-8hc.7
implements the checks. Five fixtures reject one fault of the full
spelling each: `time-zero`, `missing-multipv`, `multipv-two`, `old-order`
(nodes, time and nps out of Stockfish's order), and `nps-mismatch` (an nps
that is not 1000 times the nodes divided by the time, rounded down).

Match the entire line, excluding its ending, with single ASCII spaces.
Each slot accepts its corresponding allowance or a literal of the same
form. A literal requires an exact text match. Transcript authors supply
no regular expressions. The brackets mark the optional `tbhits` field.
If the record omits it, the output must omit it too.

| Slot | Allowance | Form of literal and text matched by the allowance |
|---|---|---|
| D | `{depth}` | Positive ASCII decimal, `[1-9][0-9]*`. |
| L | `{seldepth}` | Positive ASCII decimal, `[1-9][0-9]*`, at least the length of the principal variation. Omitting the slot in a full-spelling record accepts the allowance. |
| S | `{score}` | `cp 0`, `cp` followed by a signed decimal, or `mate` followed by a signed decimal. Here a signed decimal is `-?[1-9][0-9]*`. |
| N | `{nodes}` | Nonnegative ASCII decimal, `0\|[1-9][0-9]*`. |
| T | `{time}` | Positive ASCII decimal, `[1-9][0-9]*`. |
| R | `{nps}` | Same decimal form as N. |
| H | `{tbhits}` | A literal uses the same form as N. The allowance matches a positive ASCII decimal. |
| P | `{pv}` | One or more UCI moves separated by single spaces, each spelled `[a-h][1-8][a-h][1-8][qrbn]?`. |

The principal variation may run past the depth (D143). The repetition
checks that P contains at most L moves and checks the spelling of each
move. With literal L and P, check the bound at load time. With
`{seldepth}`, check it against each output line.

Reject unknown or misplaced allowances and malformed patterns at load
time, including when stdout would supply zero matches. For example,
`<* info depth {depth} score mate -1 nodes {nodes}` is valid.
`<* info depth 0 score cp 0` is invalid because it reports a terminal
position at depth zero, outside either positive-depth searched spelling.
`<* info depth 1 score banana nodes {nodes}` is invalid because the score
literal has neither score form.

The next record must be an ordinary `< ` reply, `! exit` or `! fail`, ignoring
comments and blank lines. A send (`> ` or `>CR `), `! eof` (even if
followed by `! exit`), end of transcript, or another `<* ` at that
position is a load-time error. The fixtures show each placement.

Execute all preceding sends before starting the observation. Consume
consecutive matches until the first nonmatch, then hand that same line
to the ordinary reply comparison. EOF before a required reply fails.
For `! exit`, the first nonmatch must be stdout EOF and the process must
exit cleanly. The allowance ends at its delimiter. An early `bestmove`,
malformed `info`, or unsolicited diagnostic still reaches the ordinary
comparison or exit check.

Matching is greedy. If the next ordinary reply can also match the
repetition, the repetition consumes that line. To require a depth report
that can match the repetition, put the mandatory reply before the
repetition. For example, require depth 1, allow depths 2 through 4 to
match a following `{depth}` repetition, then require `readyok`. A stream
with depths 1 through 4 followed by `readyok` passes in that order.

Start the hang timeout when each observation starts. It covers all
matches and the delimiter read, including stdout EOF for `! exit`.
Matching lines do not renew it. For `! exit`, start a separate hang
timeout for the process exit-status wait at stdout EOF.

To check silence after a command, synchronize with a search or held move
and use a strict exit. A repetition before exit alone cannot establish
when buffered output was written.

### Search with cutoffs

fisher-4yn.1 staged the [sessions for a search that makes cutoffs](uci-cutoff/README.md)
on 2026-11-25. fisher-4yn.2 moved them into `uci/` and installed the four
successor READMEs of controlled schedules. The sessions pin the starting
position's total of 79 nodes at depth 2 and move the node limits that sat
on a total of the search without cutoffs. The staging README records the
derivations and the changes to each schedule.

The active sessions now use the [values staged for quiescence search](past-the-horizon/README.md).
Where a node limit needs an exact total, the blocked-pawn position plays
5 nodes at depth 1 and 19 in all by depth 2. The forced king-and-queen
session uses a limit of 3276, the no-cutoff reference's bound through
depth 5 including quiescence.

### MultiPV

fisher-8hc.4 recorded the [MultiPV sessions](multipv/sessions/) and fisher-8hc.5
activated them. Each transcript test passes a session name relative to
`verification/expectations/`. The runner appends `.uci` to that name. For example,
the `handshake` test passes `multipv/sessions/handshake` and the runner reads
[`multipv/sessions/handshake.uci`](multipv/sessions/handshake.uci).

During a search, fisher rejects `setoption` for a declared option
(`MultiPV`) with `setoption rejected: waiting for stop` and leaves the
setting unchanged (D46). It silently ignores `setoption` for undeclared
names whether or not a search is running (fisher-8hc, answer 4).

The searched lines of one finished depth are consecutive. Their literal
`multipv` numbers start at 1 and increase by one without gaps. No two
variations start with the same root move. Every line carries the same
depth, nodes, time and nps, sampled since the `go`. A terminal position's
depth-0 response has no `multipv`.

The runner checks these properties at every finished depth it reads and
replays each variation under D5. It matches `bestmove` to the root move of
variation 1 of the last finished depth. The scores are best first under D13.
Equal scores keep legal move order under D48 and the 2026-11-27 comment on
fisher-8hc. The sessions leave the choice of tied root moves open.

The searched records keep the [allowance forms](#searched-moves) and put
each expected variation number in its literal `multipv` slot. A setting
of 1 retains literal node totals where published perft fixes them.
A setting above 1 uses `{nodes}`. The infinite search in
[`setoption-during-search.uci`](multipv/sessions/setoption-during-search.uci)
uses a root with one legal move, so its repeated records use the
existing `multipv 1` spelling.

### A failed exit

fisher-a2q.1.1 added `! fail` on 2026-11-29 for fisher-r6y D101 and D102:
a value fisher cannot honour ends fisher with one info string on standard
output, then a non-zero exit status, and nothing after it. Like `! exit`, it
is the last record of a transcript, and it ends a repeated record the same
way. The [fixtures](uci-runner/failed-exit.json) use the format of the
[repeated searched info fixtures](uci-runner/repeated-searched-info.md). One
rejects a clean exit, one output after the last reply, and one an exit
status that does not come within the hang timeout. The scripted runner and
the live one judge the exit with the same function, and
`a_live_process_is_judged_by_how_it_ended` in the runner's tests runs the
record against a live process.

## Hash

fisher-a2q.1.1 staged the [sessions and values for the Hash option](hash/README.md)
on 2026-11-29 for fisher-a2q.1.2. No test reads them until that ticket moves
them into `uci/` as the README says: a successor of
[`multipv/sessions/handshake.uci`](multipv/sessions/handshake.uci) with Stockfish 19's
Hash line before the MultiPV line (D100), ten sessions in which a malformed
or out-of-range value ends fisher (D102), one for accepted values, and one
for a Hash change during a search (D46). The README lists the staged checks
in `fisher`, `search` and `uci`, the proposed texts, and the bench signature
of the revision before.

## Published perft

[`perft/perft.epd`](perft/perft.epd) holds one position per data line. Split at semicolons.
The first field is the full six-field FEN. Each remaining field has the form
`D<depth> <count>`, with both values written in decimal. Skip blank lines and
lines starting with `#`. Read counts as `u128` to accommodate depth 15.
Keep the records in published order, from the starting position through
Position 6, because the tests assign depths in that order.
The comments record the first depths at which the source reports en passant
captures, castling, and promotions.

## Published mate-in-two positions

[`mate-in-two/mate-in-two.tsv`](mate-in-two/mate-in-two.tsv) holds one puzzle per data line. Skip
blank lines and lines starting with `#`. Split each remaining line at
literal tabs into three fields in this order.

1. The case-sensitive Lichess puzzle ID.
2. The full six-field FEN after the first published move. The spaces inside
   the FEN are part of this field. The en passant square is written after
   a two-square pawn move even when no en passant capture is legal.
3. The published first move of the solution, written as a UCI move.

The records retain the order of the first 100 puzzles tagged `mateIn2`
in the export. In each position, exactly one legal move forces checkmate
within three plies, and no legal move gives checkmate in one ply.

## Published tactical puzzles

fisher-esh.4 staged [`tactical-puzzles/tactical-puzzles.tsv`](tactical-puzzles/tactical-puzzles.tsv) under
owner decision D139. It has the same three tab-separated fields as
`mate-in-two/mate-in-two.tsv`, except that the third field is the published second move:
the first move of the solution, after the opponent's first move.

The rows are the first 1,000 puzzles in the export's order whose themes
include none of `mate` and `mateIn1` to `mateIn5`. There is no other filter.
They come from the same export as `mate-in-two/mate-in-two.tsv`, whose SHA-256 still
matched when it was taken again on 2026-12-01.
[`tactical-puzzles/tactical-puzzles.py`](tactical-puzzles/tactical-puzzles.py) writes the file again from the
export, with python-chess 1.11.2 as pinned in
[`strength/tools/series-requirements.txt`](../../strength/tools/series-requirements.txt) and
`zstd` on the path. The same rule for the position and the move reproduces
all 100 rows of `mate-in-two/mate-in-two.tsv` from that export.

[`strength/tools/puzzles`](../../strength/tools/puzzles) counts how many of them a revision
solves. See [Tactical puzzles](../../strength/README.md#tactical-puzzles-d139).

## Published Polyglot keys

fisher-cba.2 staged [`position-hash/polyglot-keys.tsv`](position-hash/polyglot-keys.tsv) on 2026-11-28
under fisher-r6y D94. It holds the nine test keys published with the
[Polyglot book format](http://hgm.nubati.net/book_format.html), each
compared with the page and with shakmaty 0.30.3. Skip blank lines and lines
starting with `#`. Split each remaining line at literal tabs into three
fields in this order.

1. The key, written as 16 lowercase hexadecimal digits.
2. The moves from the starting position, written as UCI moves separated by
   single spaces, or `-` for none.
3. The full six-field FEN, as the page prints it.

The records keep the page's order. The file's header names one move list
corrected against its FEN, and three halfmove clocks kept as printed where
the rules give another value. The key leaves the clock out.

The Polyglot format counts the en passant file whenever a pawn of the side
to move stands beside the pawn that has just moved two squares, even when
the capture is not legal. The position hash of D86 counts it only when a
legal en passant capture exists. The two rules agree at all nine positions:
only the fifth and eighth have such a pawn, and both captures are legal. So
these keys cannot tell the rules apart. The
[position hash pairs](#position-hash-pairs) do.

[`crates/rules/tests/position_hash.rs`](../../crates/rules/tests/position_hash.rs)
checks each key against shakmaty's hash under both rules and replays each
move list in fisher and in shakmaty. `the_published_keys` in
[`position_hash/hash.rs`](../../crates/rules/tests/position_hash/hash.rs)
requires fisher's position hash to equal each key, for the position read
from the FEN and for the one reached by the moves.

## Position hash pairs

fisher-cba.2 staged [`position-hash/position-hash-pairs.tsv`](position-hash/position-hash-pairs.tsv) on
2026-11-28, chosen by an agent that does not implement the hash. It holds
18 pairs of positions and whether the position hash of fisher-r6y D86 gives
both the same number. The verdicts were reasoned by hand from D86 and the
FIDE Laws of Chess, Article 3. Skip blank lines and lines starting with
`#`. Split each remaining line at literal tabs into five fields in this
order.

1. What differs: `en-passant`, `halfmove`, `fullmove`, `side`, `piece` or
   `castling`.
2. `same` or `different`, for the two position hashes.
3. The first full six-field FEN.
4. The second full six-field FEN.
5. The legal en passant captures in the first position, written as UCI
   moves separated by commas, or `-` for none.

In an `en-passant` pair the second FEN is the first without its en passant
square, and the two hash alike exactly when no en passant capture is legal.
In every other pair the two FENs differ only in the field named. The hash
covers the pieces on their squares, the side to move and the castling
rights, and leaves out the halfmove clock and the fullmove number.

Seven of the eight `en-passant` pairs have a pawn beside the pawn that
moved, so the Polyglot format would count the en passant file in all seven.
Three of them have a legal capture: D86 counts the file too, and those
pairs are `different`. The other four separate D86 from the Polyglot rule:
two pinned pawns, a capture that would uncover the king along the rank, and
a capture that does not answer a discovered check. None has a legal
capture, so the Polyglot format would count the en passant file and D86
does not. D86 decides, and those pairs are `same`.

[`crates/rules/tests/position_hash.rs`](../../crates/rules/tests/position_hash.rs)
checks, with shakmaty 0.30.3 and with fisher's legal moves, that each
`en-passant` pair has the captures it lists. It also checks that shakmaty's
hash with a legal en passant capture agrees with every verdict. Among the
`en-passant` pairs marked `same`, it checks that shakmaty's hash under the
Polyglot rule differs from its hash under the legal rule at exactly those
four.
`the_pairs_hash_alike_exactly_when_d86_says` in
[`position_hash/hash.rs`](../../crates/rules/tests/position_hash/hash.rs)
holds fisher's position hash to every verdict.

## Outside match records

fisher-4b2 staged five files of records that the
[outside match](../../strength/README.md#outside-match-against-stockfish-19)
must accept or reject (#351). Each row gives one record, most by changing a
committed one, and the verdict in `expected`: `accept` or `reject`. In
every file, skip lines starting with `#`, split each remaining line at
literal tabs, and decode `\n` in a field as a line feed. A comment line
names the fields.

| File | Dated | Rows | Expected values from |
|---|---|---:|---|
| [`outside-match/outside-match.tsv`](outside-match/outside-match.tsv) | 2026-12-14 | 9 | python-chess 1.11.2 on the fixture's FEN, which rejects `a1a1` and accepts `a2a3`. |
| [`outside-match/outside-match-validation.tsv`](outside-match/outside-match-validation.tsv) | 2026-12-14 | 19 | Review of #351 at `452b9d82`, and the whole reply of Stockfish 19 to `uci`, its four `setoption` commands, `isready` and `quit`. |
| [`outside-match/outside-match-endings.tsv`](outside-match/outside-match-endings.tsv) | 2026-12-15 | 14 | #351 at `ff4383dd`: the standard examples of UCI moves, python-chess 1.11.2 on the fixture's FEN, and fastchess `d7b47e8` for where an ending reason is written. |
| [`outside-match/outside-match-limits.tsv`](outside-match/outside-match-limits.tsv) | 2026-12-15 | 5 | fastchess `d7b47e8` and the Stockfish 19 settings of the match. |
| [`outside-match/outside-match-draws.tsv`](outside-match/outside-match-draws.tsv) | 2026-12-15 | 6 | The rules of chess, python-chess 1.11.2 and `match.hpp` of fastchess `d7b47e8`. |

`outside-match/outside-match.tsv` has four fields.

1. The fixture: a file of
   [`strength/tests/clocked-sprt-fixtures/`](../../strength/tests/clocked-sprt-fixtures/),
   as it stood at `f3c86967`.
2. The text to find.
3. The text that replaces its first occurrence. A row whose second and
   third fields are the same keeps the original.
4. `accept` or `reject`.

The validation, endings and limits files have six fields.

1. The fixture, or `stockfish-19-uci` for Stockfish's reply.
2. How many times the text to find occurs. Every occurrence is replaced.
3. The text to find.
4. The text that replaces it.
5. `accept` or `reject`.
6. The reason.

The first data row of `outside-match/outside-match-validation.tsv` has the count 0 and
holds the whole reply in its fourth field. Each later `stockfish-19-uci`
row, in that file and in `outside-match/outside-match-limits.tsv`, changes that reply.

`outside-match/outside-match-draws.tsv` has four fields: the full six-field FEN, one move
written as a UCI move, the reason for the draw that the record gives after
that move, and `accept` or `reject`.

An accepted pair of games gives fisher two wins. An accepted reply names
Stockfish 19. An accepted draw is a normal ending.

[`strength/tests/test-outside-match.py`](../../strength/tests/test-outside-match.py) is the
only reader, and holds [`strength/tools/outside_match.py`](../../strength/tools/outside_match.py)
to every row. `test_staged_pgn_replay` reads `outside-match/outside-match.tsv`.
`test_staged_validation`, `test_staged_endings` and `test_staged_limits`
read the three files of six fields, each taking Stockfish's reply from the
first row of `outside-match/outside-match-validation.tsv`. `test_staged_draws` reads
`outside-match/outside-match-draws.tsv`. `scripts/check` runs them as
`Outside match fixtures`, and the **Outside match** workflow runs them
before it plays.

## Clocked SPRT histories

fisher-57e.1 staged six files for the checks that a
[clocked SPRT](../../strength/README.md#clocked-sprt) makes of its own history
(#357), under fisher-r6y D78, D79 and D82. Every run is checked when its
ranges are planned. A rerun is checked again before it plays and before it
records. They are apart from the records of the tests played, in
[`strength/records/sprt-records.tsv`](../../strength/records/sprt-records.tsv), and from
[the arithmetic of the SPRT](#the-arithmetic-of-the-sprt).

Five hold 115 requests, each with the history it meets and whether the
request is allowed. The comments describe each history. The values come
from the review of #357, from the clarifications recorded on fisher-57e.1,
and from the jobs of the Actions runs that the comments link.

| File | Dated | Rows | What its histories cover |
|---|---|---:|---|
| [`sprt/sprt-history.tsv`](sprt/sprt-history.tsv) | 2026-12-14 | 38 | Runs with no record, forks of one history, replays, partial reruns and qualification readings. |
| [`sprt/sprt-incomplete-attempts.tsv`](sprt/sprt-incomplete-attempts.tsv) | 2026-12-15 | 16 | Attempts that stopped partway: a record job that failed before it wrote `record.tsv`, after which its `always()` upload kept the files already written, a failed checkout, a plan that was not saved. |
| [`sprt/sprt-early-cancellation.tsv`](sprt/sprt-early-cancellation.tsv) | 2026-12-15 | 14 | Runs cancelled in the plan job or in the playing job. |
| [`sprt/sprt-recovery-conflicts.tsv`](sprt/sprt-recovery-conflicts.tsv) | No date in its header. Landed on 2026-12-15 | 20 | Recoveries and committed rows that disagree, with and without a qualification. |
| [`sprt/sprt-retry-history.tsv`](sprt/sprt-retry-history.tsv) | No date in its header. Landed on 2026-12-15 | 27 | Retries after a void, a failure or a cancellation, and recoveries of a rerun. |

In each of the five, skip lines starting with `#`. The first remaining line
names the fields, and every later line is one request, split at literal
tabs into ten fields in this order.

1. `history`: the name of the history, as the comments and the reader use
   it.
2. `operation`: what is requested. `fresh` plays the same two revisions
   anew and `other` an unrelated pair. `continue` and `replay` act on the
   run in `source`, and `rerun` is a second attempt of the run in `run`. `committed`
   plays the pair of the committed void in its history. `audit`,
   `audit-open`, `audit-pass` and `audit-fail` audit a temporary copy of
   the committed records with rows added at its end. The committed file
   is not written.
3. `run`: the ID of the run that makes the request.
4. `source`: the earlier run it continues, replays or recovers, or `-`.
5. `first`: the first opening of the range.
6. `pairs`: the number of pairs in the range.
7. `test`: `gain` or `no-loss`.
8. `view`: `measured` or `opponent`.
9. `expected`: `allow` or `refuse`.
10. `blocker`: the run that a refusal must name, or `-`.

A refusal gives no plan and no matrix, and its error names the run in
`blocker`. Six refusals have `-` there. The error of the four in
`sprt/sprt-history.tsv` must name the qualification, and the error of the two
in `sprt/sprt-retry-history.tsv` the qualification or run 101. For every
operation but an audit, the reader gives the history to
`strength/tools/hosted-sprt` through a stand-in for `gh`. An audit reads the
copy of the records and the declarations, takes its field names from the
first line of `strength/records/sprt-records.tsv` in the checkout it runs from,
which in the tests is a fixture, and reads no history from Actions.

[`sprt/sprt-qualifications.tsv`](sprt/sprt-qualifications.tsv) is a different kind of
file: the declarations of the qualification matches, which
[Qualification declarations](../../strength/README.md#qualification-declarations)
describes with its eight fields. It holds the line of field names and no
declaration, and it has no comment lines.

[`strength/tests/test_sprt_history.py`](../../strength/tests/test_sprt_history.py) reads the
five files of requests, one test each: `test_review_history_matrix`,
`test_incomplete_attempts`, `test_early_cancellation`,
`test_recovery_conflicts` and `test_retry_history`.
[`strength/tests/test-hosted-sprt`](../../strength/tests/test-hosted-sprt) runs them, and
`scripts/check` runs that as `Hosted SPRT fixtures`. Those tests write
declarations of their own into a scratch repository and do not read the
committed `sprt/sprt-qualifications.tsv`.
[`strength/tools/hosted-sprt`](../../strength/tools/hosted-sprt) reads it: the plan of a
run reads the declarations at the dispatched commit, and `audit` reads the
file in the working tree, which `scripts/check` runs as
`Committed SPRT records`.

## The combined memory limit

fisher-vjj6 staged [`guard-memory/combined-memory.tsv`](guard-memory/combined-memory.tsv) on
2026-12-15 (#366). It holds one case for the mutation watchdog: three
processes whose sizes pass the combined memory limit only together. Any two
of them fit, and so does each alone under the limit for one process. The
sizes were chosen by hand and checked with `itertools.combinations` and
`sum` of Python 3.9.6. The limits are those of
`HeavyCheckTests.run_fixture("combined")` in
[`scripts/checks/test-heavy-checks`](../../scripts/checks/test-heavy-checks), and the rule,
that the largest process is the one stopped, is that of
[docs/verification/guardrails/mutation.md](../../docs/verification/guardrails/mutation.md) at `0c920f1b`.

Skip blank lines and lines starting with `#`. The last comment line names
the fields. Split the one remaining line at literal tabs into eight fields
in this order. Every size is in KiB.

1. `first_kib`, the size of the first process.
2. `second_kib`, the size of the second.
3. `third_kib`, the size of the third.
4. `per_process_limit_kib`, the limit for one process.
5. `combined_limit_kib`, the limit for all of them together.
6. `total_kib`, the sum of the three sizes.
7. `victim_position`, the place of the process to stop, counted from 1.
8. `limit`, the limit that was passed: `combined`.

`test_only_sum_exceeds_combined_limit` in
[`scripts/checks/test-combined-memory-limit`](../../scripts/checks/test-combined-memory-limit)
is the only reader. It requires exactly one data row, checks that the three
sizes add up to the total, and holds `over_memory_limit` of
`scripts/checks/mutation_watchdog.py` to the victim and the limit. `scripts/check`
runs it as `Combined memory limit fixture`.

## Movetime transcripts

The active [`go-movetime.uci`](uci-go-movetime/sessions/go-movetime.uci) uses the
[derivation and controlled schedules](uci-go-movetime/README.md) from fisher-5sg.7
for the deadline, command ordering and several limits. The active
[nodes and movetime session](uci-go-movetime/sessions/go-nodes-movetime.uci) exercises both limits
from fisher-5sg.6 and fisher-5sg.8.

The repeated record matches zero or more searched reports. It cannot
assert consecutive depths, exact cumulative node counts for a variable
number of reports, an elapsed-time reading or which event wins a race. The
controlled schedules fix the elapsed time and command order and
specify their exact reports. Release measurements cover elapsed
time outside `scripts/check`.

## Searches on the clock

fisher-5sg.9 derives the [clock sessions and controlled schedules](uci-go-clocks/README.md)
from the owner's answers on fisher-5sg.10, 2026-11-25. The runner selects
the four active sessions and the [successor go-parameters session](uci/sessions/go-parameters.uci)
activated by fisher-5sg.10. The
controlled schedules fix the time for the move and the time the search may
use after the margin, the decision to start another depth and the order
of responses when several limits apply.

fisher-mhy staged the [clock schedules for a forecast factor of 15](uci-forecast-15/README.md)
on 2026-11-26, before `deepening` changes the factor of D49 from 30 to 15.
No test reads them until that change. They rework every controlled case
that sits on a boundary of D49 and keep the others.

fisher-jx1.1 staged the [clock schedules for a depth growth factor of 9](uci-forecast-9/README.md)
on 2026-11-28, before fisher-jx1.2 changes the factor from 15 to 9 under
the owner's amendment to D49. No test reads them until that change. Five
of the reworked cases fail with the factor of 15.

## Short FEN transcripts

The [four-field session](uci-short-fen/sessions/position-fen-four-fields.uci) and
[five-field session](uci-short-fen/sessions/position-fen-five-fields.uci) are active for fisher-og6.
The [source record](uci-short-fen/README.md) gives Stockfish 19's treatment of
omitted FEN fields and fisher's responses to the equivalent six-field commands.

## Command whitespace transcripts

fisher-82i staged the [whitespace sessions](uci/sessions/whitespace/README.md) on
2026-11-26, and fisher-b0b activated them in pull request #109 (`2d517cf`).
They follow Stockfish 19's
token separators: U+00A0 stays inside a token, while horizontal and vertical
tab separate tokens. The README records the probes and a hex dump of every
send that holds a special byte.

## Castling letters

fisher-vls staged the [sessions for kingside castling with `KK` and `H`](uci/sessions/castling-letters/README.md)
on 2026-11-26, and fisher-4h7 activated them in pull request #114
(`3a4ce0d`) with transcript tests that name them as `castling-letters/<name>`.

## Any word in the name position of setoption

The [setoption name-position sessions](uci/sessions/setoption-name/README.md) were
staged on 2026-11-27 before the engine changes and activated by fisher-38w
in pull request #125. They follow Stockfish 19, which consumes whatever
token stands in the name position. Transcript tests play each session by
naming it as `setoption-name/<name>`.

## Boards a FEN may hold

fisher-2ou staged the [sessions for a promoted-piece marker and nine pawns](uci/sessions/fen-boards/README.md)
on 2026-11-27 and activated them in pull request #128. Transcript tests
name them as `fen-boards/promoted-marker` and `fen-boards/nine-pawns`.

## FEN verdicts

fisher-qy2.1 staged the [FEN verdicts](fen-verdicts/README.md) on
2026-11-28 for fisher-qy2: excess material, checks no game reaches, and
placement that is not eight ranks of eight squares. Every verdict is
Stockfish 19's. fisher-qy2.5 added eight placement rows on 2026-11-28:
adjacent digits that add up to eight (accepted), and a missing rank, a
rank of seven or nine squares, the digits 0 and 9 and a doubled `/`
(rejected).
[`fen-verdicts/verdicts.tsv`](fen-verdicts/verdicts.tsv) holds one FEN per
data line. Skip blank lines and lines starting with `#`. Split each other
line at tabs into four fields: a unique id, the verdict (`accept` or
`reject`), the rule the row tests (`control`, `excess-material`, `checks`
or `placement`), and the full six-field FEN. [Pull request #160](https://github.com/fernandobandeira/fisher/pull/160)
(fisher-qy2.2) activated the control and excess-material verdicts for
this slice and moved both sessions unchanged into
[`uci/fen-boards/`](uci/sessions/fen-boards/README.md).

## go mate

fisher-cyj.2 staged the [sessions for `go mate`](go-mate/README.md) on
2026-11-28 for fisher-6fu. fisher-ycgn restaged them for PeSTO and
quiescence search on 2026-12-08. fisher-6fu activated the
[sessions](go-mate/sessions/) and replaced the `mate` case in
[`uci/sessions/go-parameters.uci`](uci/sessions/go-parameters.uci) with `go mate 1 depth 5`
from the starting position. The sessions check the stop after a finished
depth with a mate within 2N plies in variation 1, for either color. They
also cover mates beyond the limit, `mate 0`, an interrupted depth, and the
held move under `go infinite`. The stopping rule comes from Stockfish 19.
The depths, scores and moves come from independent plain minimax with
the tables and quiescence search.

## Searchmoves

fisher-cyj.1 staged the [sessions and values for `go searchmoves`](searchmoves/README.md)
on 2026-11-28 for fisher-7vo. fisher-ycgn restaged them for PeSTO and
quiescence search on 2026-12-08. fisher-7vo activated the
[sessions](searchmoves/sessions/) and replaced the `searchmoves` case in
[`uci/sessions/go-parameters.uci`](uci/sessions/go-parameters.uci). The eligible root moves
come from Stockfish 19 and the owner's decision on fisher-7vo, the scores
from a plain minimax restricted at the root, and the node totals from
fisher's node rule. One session follows the UCI specification where
Stockfish differs: `go searchmoves e2e4 depth 5` stops at depth 5.

The [tablebase sessions](searchmoves/README.md#with-the-tablebase-fisher-7vo)
check the early fallback (`syzygy-fallback`) and finished variations
(`syzygy-ranking`) when the best overall rank is excluded.
`syzygy-partial-coverage` checks root ranking when some excluded moves
lack tables. `syzygy-excluded-broken-table` checks that the engine skips
probes of excluded moves that would read a broken table. The expected
table results come from python-chess and shakmaty-syzygy, with Stockfish
19's root ranking.

## Pondering

fisher-2ha.1 staged the [sessions, values and checks for pondering](pondering/README.md)
on 2026-11-29 for fisher-2ha.3, fisher-2ha.4 and fisher-2ha.5, from the
owner's decisions D106 to D114 on fisher-r6y and the session rules of
fisher-8ie as amended that day (rule 2 amended, rules 11 and 12 added). No
test reads them until those slices. They hold the meaning the `bestmove`
record takes once a `bestmove` may name a ponder move
([`pondering/bestmove-record.md`](pondering/bestmove-record.md)), which
changes no active session; sessions for the ponder move, the `Ponder`
option, `go ponder` and `ponderhit`; the successors of
`multipv/sessions/handshake.uci` (with and without the `Hash` line of
fisher-a2q.1), `uci/sessions/ignored-commands.uci`, the `go ponder`
case of `uci/sessions/go-parameters.uci` and two runner fixtures; and controlled
schedules for the time counted from the `go`. The values come from the
UCI specification, Stockfish 19 and the plain minimax of
`searchmoves/reference.py`, except where a decision differs from Stockfish.

### Ponder option

fisher-2ha.4 activated the [Ponder option sessions](pondering/sessions/) and the
successor of [`multipv/sessions/handshake.uci`](multipv/sessions/handshake.uci):
the `Ponder` line before the `MultiPV` line, as Stockfish 19 orders them.

### Go ponder and ponderhit

fisher-2ha.5 activated the [pondering sessions](pondering/sessions/), the successors
of [`uci/sessions/ignored-commands.uci`](uci/sessions/ignored-commands.uci) and the `go ponder`
case in [`uci/sessions/go-parameters.uci`](uci/sessions/go-parameters.uci), and the
[controlled schedules](pondering/schedules.md) for time and nodes counted
from the `go`.

## Draws by rule

fisher-01c.1 staged the [verdicts, positions and sessions for the draws by rule](draws/README.md)
on 2026-11-29 for fisher-01c.3, fisher-01c.4 and fisher-01c.5, under
fisher-r6y D119, D120 and D123. They hold python-chess 1.11.2's third occurrence, fifty-move rule, checkmate and
insufficient material for every position of 12 games, six of them fisher's
games from Actions run 45876884742. Seventeen chosen positions give
shakmaty 0.30.3's and python-chess's insufficient material, with the
verdict of FIDE Laws article 5.2.2. fisher-01c.5 activated four sessions:

- [Opening 4 with moves](draws/sessions/opening-4-moves.uci) scores a2b1 at `cp 0`
  and chooses a different move.
- [Opening 4 from FEN](draws/sessions/opening-4-fen.uci) keeps the scores from
  2e40154.
- [Fifty-move rule](draws/sessions/fifty-moves.uci) starts at a halfmove clock of 99.
- [Insufficient material](draws/sessions/insufficient-material.uci) reaches a draw
  by capture.

Plain minimax with the draw rules gives every score.

## Syzygy tablebases

fisher-wkh.1 staged the [table results, broken copies and SyzygyPath sessions](syzygy/README.md)
on 2026-11-30 for fisher-wkh.3, fisher-wkh.4 and fisher-a2q.7, under
fisher-r6y D127 to D131, D135 and D136. Every WDL
and DTZ is python-chess 1.11.2's and shakmaty-syzygy 0.28.1's, which agree
on every staged position: the two published suites, split by piece count,
and at least 1,000 random positions each with 3, 4 and 5 pieces, each
reached by a recorded game of legal moves. The tables themselves are in
[`verification/fixtures/syzygy/`](../fixtures/syzygy/README.md). The twelve sessions
follow Stockfish 19, except where D130 and D136 end fisher on a directory
that is missing, alone or among others, or on directories that hold no
table, and keep `tbhits` out of every line while no table is loaded. The owner reads the two exit texts at merge.

fisher-wkh.4 staged the [expected values of the search with the tables](syzygy/search/README.md)
on 2026-11-30 for fisher-wkh.5, fisher-wkh.6 and fisher-a2q.7, under D128.
Plain minimax with the draws and the tables, written twice (on python-chess
and, in the tests of `search`, on shakmaty-syzygy), gives every score of
twelve search sessions: six roots outside the tables, each with
`SyzygyPath` and without, where a capture enters a win, a draw or a loss of
the tables, or a castling right keeps a position out of them. The sessions
with and without a path run through the transcript runner. Stockfish 19's `rank_root_moves` ranks
the root moves of 103 roots inside the tables, from results both witnesses
agree on, and `self-play.py` plays fisher against itself from 29 won roots.
Both references follow D137: below a root the tables hold, nothing is
probed unless DTZ is missing and the root is won.

### The other Syzygy options

The stager of fisher-a2q.10, fisher-a2q.11 and fisher-a2q.12 staged the
[sessions and values for `SyzygyProbeDepth`, `Syzygy50MoveRule` and
`SyzygyProbeLimit`](syzygy/options/README.md) on 2026-12-03, under fisher-r6y
D155 to D159. No test plays the sessions until the implementation moves them
into `uci/syzygy/options/` as the README says: the successors of the
handshake with D155's three lines, 13 bad values that end fisher (D156), the
rejection during a search and searches after it that show the rejected value
changed nothing, and 22 searches, among them the cursed-win root at a
halfmove clock of 99 and without its DTZ file. The scores come from
`syzygy/search/reference.py`, which gained the options, and the reference
in the tests of `search` gives every one of them; Stockfish 19's
`rank_root_moves` and probe give the rules. The cursed win and blessed loss
are in the KRBvKR pair D158 commits under
[`verification/fixtures/syzygy/cursed-win/`](../fixtures/syzygy/cursed-win/README.md)
(and its WDL file alone under `verification/fixtures/syzygy/cursed-win-wdl/`),
from both witnesses of D131. The owner reads the three exit texts at merge.

## Looking past the horizon

fisher-esh.2 staged the [reference, exchanges and checks for looking past the horizon](past-the-horizon/README.md)
on 2026-12-01 for fisher-esh.5, under fisher-r6y D140 to D143, D147 and
D151. Seven exchanges where fisher's search today makes a capture or
promotion that is taken back past the horizon carry a score counted by
hand, which python-chess's reference confirms. The plain minimax in the
tests of `search` looks past the horizon by the same rule, and gives every
root score, node count and deepest ply of 42 lines (17 positions at one
or more depths) as python-chess does. The published mates in two are checked at depth 3. The Stockfish 19
lines read for D142 are in the README. Without cutoffs the reference is too
slow for positions with many pieces, so by D152 it judges a small corpus,
and the same reference with cutoffs past the horizon only judges the whole
corpus; the README holds the timings.

fisher-esh.3 staged the successors of the 40 sessions of `uci/` whose
literal score, node total, principal variation or `bestmove` changes once the
search looks past the horizon (D145), in
[`past-the-horizon/uci/`](https://github.com/fernandobandeira/fisher/tree/23434d3101fb48384d866457607b9d47876d2f73/expectations/past-the-horizon/uci) at the same paths, for
fisher-esh.5 to move over the active ones, and a session with a mate found
only past the horizon (D143). A node total stays exact only where no position
at the horizon has a capture, a promotion to a queen or a check: the 59 of
D38 goes, and the blocked pawns `4k3/8/8/p7/P7/8/8/4K3 w`, 5 and 19 nodes,
take its place. The pondering sessions move to a position whose best move
and ponder move stay unique past the horizon. It also staged the
[`seldepth` allowance](past-the-horizon/seldepth/README.md) for fisher-esh.6.
The [past-the-horizon README](past-the-horizon/README.md#restaged-sessions-fisher-esh3)
lists every changed value, old and new. The link to the staged directory
shows it as pull request #225 (`23434d31`) left it. Pull request #235
(`c3dd10ec`) moved its 41 sessions into `uci/` unchanged: 40 replaced the
active sessions of the same names, and `mate-past-the-horizon.uci` was
new. The directory is gone from later revisions.

## Piece-square tables

fisher-b2e.2 staged [PeSTO's piece-square tables and the evaluations they give](piece-square-tables/README.md)
on 2026-12-05 for fisher-b2e.4, under fisher-r6y D162 to D166. The data
file `piece-square-tables/pesto.tsv` holds PeSTO's piece values, tables and
phase weights, transcribed by a script from the code the Chess Programming
Wiki publishes (CC BY-SA 3.0), which `pesto.c` keeps with its source and
date. `pesto.py` computes the evaluation from it as that code does, with the
lines cited in the README. `evaluations.tsv` gives the evaluation of the 300
positions of `strength/records/ordering-sample.tsv` and the 2,000 of
`strength/positions/series-openings.epd`; `counted.tsv` nine positions counted by hand,
with the counts in the README. The Python references, the scripts that
drive them, and both shakmaty replays of a principal variation read the
tables. Both shakmaty replays now check that the evaluation at the end of
a principal variation equals the reported score, where D5's fourth check
applies. The `search` tests compare fisher's own evaluation against all
2,309 staged values. The session restager `past-the-horizon/sessions.py`
refuses the tables, which fisher-b2e.3 handles.

fisher-b2e.3 wrote [`piece-square-tables/restage.py`](piece-square-tables/README.md#restaging-sessions-fisher-b2e3)
on 2026-12-05 to restage sessions under the tables in its place. It reads a
narrow grammar in full and refuses a whole session whose records fall outside
it, so it meets the six requirements the reviews of fisher-b2e.2 recorded;
`piece-square-tables/test-restage.py` holds each, and a broken copy of the
script fails each case. Scored by material it reproduces the sessions it
accepts as committed, but for one node total that holds by material alone.
It wrote the [successors](piece-square-tables/uci/README.md) of the 16
sessions outside Syzygy that it accepts and the tables change, in
`piece-square-tables/uci/` at the same paths, for fisher-b2e.4 to move over
the active ones.
The sessions it refuses are restaged from positions settled by hand in
[`piece-square-tables/plan.tsv`](piece-square-tables/plan.tsv): 15 of
`uci/pondering/` and 26 more outside `uci/syzygy/`. The 34 Syzygy successors
come from `syzygy/search/search.py` and `syzygy/options/options.py` with
`--evaluation=tables`, and four by hand, and the root-score tables the tests
of `search` read are staged beside them, at their paths, for the same move.

## The order of the legal moves

fisher-8mk.1 staged [the order of the legal moves and the positions they lead to](legal-move-order/README.md)
on 2026-12-07 for fisher-8mk.2 and fisher-8mk.3, under fisher-r6y D178
and D179, before `rules` changes how it generates and plays moves.
`legal-move-order/moves.tsv` lists, for the 300 positions of
`strength/records/ordering-sample.tsv`, the six of `perft/perft.epd` and 74 chosen by
hand, every legal move in the order `Position::legal_moves()` gives it at
`09ee0854`, with the FEN and position hash it leads to. shakmaty 0.30.3
agreed on every set of moves, FEN and hash; only the order is fisher's
alone. `legal-move-order/refused.tsv` stages 26 moves that are legal in
one position and not in another, for the check that playing a move
refuses one that is not legal there (D177).

## Principal variation search

fisher-2a6.1 staged the [scores and searches for principal variation search](principal-variation-search/README.md)
on 2026-12-13 for fisher-2a6.2, under the rule recorded on fisher-2a6.
`principal-variation-search/narrow-windows.tsv` holds 170 positions one
ply below a root, with each score at a remaining depth of 2 or 3, of
either sign and for either side to move, for the check that bounds one
point apart on either side of a score give a result on that side.
`principal-variation-search/nodes.tsv` holds seven positions with every
move's score and the searches the rule makes of their moves, with their
bounds. `principal-variation-search/plays.tsv` holds, for each move of
those seven positions, what each of its searches must play one ply below
it, with every reply's score, and a table entry that answers the first
search of one move and not its second. The scores come from python-chess
1.11.2 through `searchmoves/reference.py` past the horizon under the
tables; the searches and plays come from applying the rule to those
scores. `principal-variation-search/tablebase-bound.tsv` holds one node
whose lower bound a tablebase win raises before its first move, with the
searches the rule makes of its moves, derived by
`principal-variation-search/tablebase.py` from python-chess 1.11.2 and the
committed tables in `verification/fixtures/syzygy/`. `principal-variation-search/budgets.tsv`
holds the node budgets of the new tests, counted on main.

## Aspiration windows

The [expected values for aspiration windows](aspiration-windows/README.md)
were staged on 2026-12-14 for fisher-2a6.3 and fisher-2a6.4, by a stager
who implements neither. The guide gives the rule, the roots and runs
chosen, and how to derive every value again. The tests of `search` read
`roots.tsv`, `runs.tsv`, `variations.tsv`, `worked.tsv` and
`supplemental/fail-high-seed.tsv` through
[`aspiration_windows/data.rs`](../../crates/search/src/tests/aspiration_windows/data.rs).
[`CHECKS.md`](../../crates/search/src/tests/aspiration_windows/CHECKS.md)
beside it lists the checks and the digest of each file.
[`supplemental/NOTE.md`](aspiration-windows/supplemental/NOTE.md) is the
staging note of `fail-high-seed.tsv`. It says that the file is staged and
not active, and that no check reads its folder. That was so on the day it
was staged. `CHECKS.md` says that the file was staged in one commit and
activated in a later one. Both were commits of #340, which `main` holds as
one. `CHECKS.md` describes the check that reads the file.

## The arithmetic of the SPRT

fisher-mwa.2 staged [the arithmetic of the SPRT](sprt-arithmetic/README.md)
on 2026-11-26, before the judge of a clocked SPRT existed.
`sprt-arithmetic/counts.tsv` holds 16 cases of pair counts with the
log-likelihood ratio of each test, `sequences.tsv` six sequences with the
observation at which each test ends and its result, and `trace.tsv` every
observation of those sequences. fastchess and Fishtest printed every
log-likelihood ratio and every result, and fisher none. The guide's
`generate.py` chose the cases and the sequences, and took as the
observation at which a test ends the first one where fastchess gives a
result.
[`strength/tests/test-clocked-sprt`](../../strength/tests/test-clocked-sprt) reads all three
files, and `scripts/check` runs it as `Clocked SPRT fixtures`. The guide's
second paragraph says that no check reads the directory. That was so on the
day it was staged.

## The ordering sample on ten runners

fisher-frkk staged [the arithmetic and observations of the ordering sample on ten runners](parallel-ordering/README.md)
on 2026-12-13, before its experiment exists. `parallel-ordering/rounds.tsv`
and `nodes.tsv` hold one synthetic observation, chosen by hand, whose
ratios weighted by the base's node shares are +0.075% for the second base
build and −0.25% for the measured build. `controls.tsv` plants slowdowns of
exactly 1% and 2.5%. `invalid.tsv` holds 25 observations to reject.
`historical.tsv` holds the identity, gain and regression profiles read
from the logs of three **Ordering sample** runs, and `partitions.tsv` each
runner's share of the two samples.

## FEN pilot decisions

fisher-cke.2 staged the [expected values for the five FEN pilot decisions](fen-pilot/README.md)
on 2026-11-28, from the owner's decisions of that day on fisher-aii,
fisher-ec3, fisher-vue, fisher-bdh and fisher-3mg. No test reads them until
the pull request that implements all five. `fen-pilot/commands.tsv` holds
83 `position` commands with the verdict and position each must get, for
fisher, the runner and the session checker. Two sessions prove the
positions end to end: FENs of two to seven fields with a misspelled
`moves`, and moves written in uppercase. The values are Stockfish 19's,
except the large move counters, which fisher keeps by the decision on
fisher-ec3 and python-chess 1.11.2 witnesses, and five verdicts that the
decisions alone set.

## Guard cancellation

fisher-4lcp, fisher-t0xu, fisher-lkj6 and fisher-uyg7 staged
[`guard-cancellation/guard-cancellation.tsv`](guard-cancellation/guard-cancellation.tsv) on 2026-12-15, after
draft #370 and before its replacement. It says how coverage and mutation
handle stops and failures during setup, execution, cleanup and replay.
`4d9e6aff` staged 60 records. `603d290a` added five. `ba7f3fd3`
added two for stops before another crate starts while search is running.
Each addition kept all earlier records byte for byte. At `9082e1d2`,
`scripts/checks/test-guard-cancellation` reads all 67 records (154 combinations).

Review of #374 uncovered more cases. On 2026-12-15, before the fixes,
`130db068` staged [`guard-cancellation/guard-cancellation-review.tsv`](guard-cancellation/guard-cancellation-review.tsv)
separately. Its 16 records (22 combinations) use the same fields.
At `d878cf17` the check reads both files.

Further review of `d878cf17` found cases involving supervisor failures,
cleanup and interrupted reports. On 2026-12-16 UTC, `402c3118` staged
[`guard-cancellation/guard-cancellation-supervisor.tsv`](guard-cancellation/guard-cancellation-supervisor.tsv)
before the next fixes. It adds 15 records (31 combinations). At `2dca92f4`
the check reads all three files.

Review of `2dca92f4` found that some diagnostics disappeared or changed
order when several failures occurred together. On 2026-12-16 UTC,
`50c1cbcc` staged [`guard-cancellation/guard-cancellation-diagnostics.tsv`](guard-cancellation/guard-cancellation-diagnostics.tsv)
before the corrections. It adds 16 records (22 combinations). At
`82d2ebd5` the check reads all four files (114 records, 229 combinations).

Review of `82d2ebd5` found that a supervisor could publish a stop while
the caller kept waiting for a peer or a pipe. On 2026-12-16 UTC, `97224f2a`
staged [`guard-cancellation/guard-cancellation-active.tsv`](guard-cancellation/guard-cancellation-active.tsv)
before the next fixes. It adds six records (17 combinations). At
`e30e7401` the check reads all five files (120 records, 246 combinations).

Review of `e30e7401` found that coverage could lose compiler diagnostics
or a supervisor traceback when cleanup was unconfirmed. On 2026-12-16 UTC,
`a974af0a` staged [`guard-cancellation/guard-cancellation-stderr.tsv`](guard-cancellation/guard-cancellation-stderr.tsv)
before the correction. It adds four records (eight combinations). At
`a9c1d8f8` the check reads all six files (124 records, 254 combinations).

Review of `a9c1d8f8` found that a stop just after launch could hide
compiler diagnostics already waiting in the pipe. On 2026-12-16 UTC,
`1326333a` staged [`guard-cancellation/guard-cancellation-postlaunch.tsv`](guard-cancellation/guard-cancellation-postlaunch.tsv)
before the next correction. The check at that commit does not yet read
these four records (seven combinations).

Skip blank lines and lines starting with `#`. Split each remaining line at
literal tabs into ten fields in this order. The first four are inputs and
the other six are expected.

1. `case`: the name of the record.
2. `scope`: the guard, workload or command the case applies to.
3. `stop`: the point at which the stop is delivered, or `-` for none.
4. `input`: what the simulated processes and lookups do.
5. `result`: `interrupted`, `fail` or `pass`. It is `-` in `inner`, which
   checks only that its launcher never starts.
6. `status`: the reported source of a status and its value, or `-`.
7. `causes`: the diagnostics to keep beside the result, or `-`.
8. `effect`: what the guard does, such as `drain`, `no-launch` or `prompt`.
9. `replay`: `signal`, `full` or `-`, for the replay of a coverage log.
10. `lock`: `held`, `released` or `free`, for a separate waiter after the
    owner exits, or `-` in `inner`.

In an input field `|` separates alternatives, each expanded on its own. `+`
combines events or required observations. Across the seven files the 128 records
expand to 261 combinations. The comments above each group define its words.

All seven files share these limits.

- Every case is for inert callbacks and simulated processes. Signal 15, the
  statuses, bytes, PIDs and time budgets are test inputs. No case asserts a
  bound in real time, an atomic launch, a new ownership rule or a new
  watchdog policy, and none simulates the reuse of a PID or a group.
- In `command` and `command-stop` the path error is supplied as a synthetic
  cleanup diagnostic, because a reaped launcher without targets gives no
  root for a path scan. `command-list`, `command-list-stop` and
  `cancelled-list` instead fail, once, the listing of processes that group
  confirmation on macOS still makes after the launcher is reaped.
- `held` models an inherited copy of the lock outside the targets. The lock
  lasts until that copy is closed, and a waiter must then get in. A copy of
  the lock is no evidence that its holder belongs to the workload.

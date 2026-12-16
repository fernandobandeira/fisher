# The bestmove record once a bestmove may name a ponder move

Staged on 2026-11-29 by fisher-2ha.1 for fisher-2ha.3, by an author who
implements none of fisher-2ha. No runner reads it yet. fisher-2ha.3 puts
the text under [The record](#the-record) into
[`verification/expectations/README.md`](../README.md#uci-transcripts) and makes the
runner in `crates/fisher/tests/transcripts.rs` match it; see
[README.md, Activation](README.md#activation).

Sources: the April 2006 UCI specification,
[`bestmove`](https://backscattering.de/chess/uci/#engine-bestmove):
"bestmove <move1> [ ponder <move2> ]", "the engine has stopped searching
and found the move <move> best in this position", and "the engine can send
the move it likes to ponder on"; fisher-r6y D106: "fisher sends
`bestmove <move> ponder <move>` whenever the principal variation of the last
finished depth has a second move [...] The ponder move is that second move.
No ponder move is sent when no depth finished, when the variation has one
move (depth 1, or a best move that ends the game), or with `0000`"; the
2ha.3 ticket: "With MultiPV above 1 it comes from variation 1"; fisher-r6y
D114: shakmaty for whether a ponder move is legal after the best move, and
fisher's own `info` lines for the property, as D5 checks the principal
variation.

## One change of meaning, not 65 edits

Of the 75 `.uci` sessions under `verification/expectations/` on 2026-11-29, 65 read a
`bestmove` with a `< bestmove` record (`grep -l '^< bestmove'`). Every
`bestmove` fisher sends after fisher-2ha.3 can carry a ponder move, and
which one it carries is already fixed by the `info` lines the same session
reads before it: the runner checks each of those lines under D5 and knows
the principal variation of variation 1 of the last finished depth. So the
meaning of the record changes once, here, and no active session is edited.
A session cannot state the ponder move literally in most places anyway:
where moves tie, the principal variation reads `{pv}`, and its second move
is whichever fisher's search found (D5, fisher-4yn).

No active session under `verification/expectations/uci/sessions/` needs a successor for this
change. The search found none whose record would turn wrong:

- Every searched `info` line a session reads belongs to the search whose
  `bestmove` comes next, because nothing of a search follows its `bestmove`
  (fisher-8ie rule 3) and searches do not overlap. This holds even where the
  runner cannot know a search's position.
- Where a variation of two or more moves is read at depths 1 to 4, the
  runner already requires the search's position (a principal variation from
  a search whose position it cannot know fails today), so the legality check
  below always has its position. At depth 5 and deeper the runner checks
  spelling and length only, and the legality check below is the only check
  of the ponder move; the same search reported depths 1 to 4 first, and
  those already needed its position.
- Sessions whose `bestmove` follows no finished depth (`go nodes 0`,
  `go depth 0`, exhausted clocks, `stop` before depth 1), a depth-0 line, a
  mate in one or `0000` keep their record unchanged: the ponder move must be
  absent there, and fisher sends none (D106).

Two runner fixtures do need successors, because their scripted engine sends
`bestmove e2e4` after a principal variation `e2e4 e7e5 ...` and expects
the runner to accept it: `full-spelling` and `full-spelling-literals` in
[`uci-runner/repeated-searched-info.json`](../uci-runner/repeated-searched-info.json).
The successor is
[`../uci-runner/repeated-searched-info.json`](../uci-runner/repeated-searched-info.json),
which changes only those two lines of scripted output to
`bestmove e2e4 ponder e7e5`, their reasons, and the source line.
[`../uci-runner/ponder-move.json`](../uci-runner/ponder-move.json)
adds 14 fixtures for the record itself.

The staged sessions under `verification/expectations/searchmoves/`, `verification/expectations/go-mate/`
and `verification/expectations/fen-pilot/` read `bestmove` the same way and take the same
meaning when they are activated.

## The record

The text below replaces the `< bestmove {legal}` row of the table of
expected lines in `verification/expectations/README.md` and adds a subsection after it.

| Expected line | Match |
|---|---|
| `< bestmove {legal}` | Match one `bestmove` whose move an independent implementation lists as legal in the current position, and whose ponder part is right (see [The ponder move](#the-ponder-move)). |
| `< bestmove M`, M a UCI move or `0000` | Match one `bestmove` whose move is exactly M, and whose ponder part is right. |
| `< bestmove M ponder P` | As `< bestmove M`, and the ponder part must name exactly P. |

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
[`../searchmoves/reference.py`](../searchmoves/reference.py) gives every
principal variation of the best root move the same second move
([`second-moves.txt`](second-moves.txt)).

## What the runner must show failing

fisher-2ha.3 shows each check failing once before relying on it (docs/verification/evidence.md):

- The 14 fixtures of [`ponder-move.json`](../uci-runner/ponder-move.json):
  a ponder move missing, not the second move, after depth 1, without a
  finished depth, with `0000`, not legal after M (a depth-5 variation the
  runner does not replay), taken from variation 2, a literal that differs,
  and the held move released without it. Run against the runner of
  `cce5740`, 6 of them got the wrong verdict and the other 8 got the right
  verdict for the wrong reason: today's runner rejects every line with a
  ponder part, because `bestmove e2e4 ponder e7e5` is not a legal move.
  The fixture harness compares verdicts only, so fisher-2ha.3 must also see
  each rejection come from the new check.
- The copies of fisher-2ha.3's acceptance criteria against the staged
  sessions in [`sessions/`](sessions/): a copy that sends the second
  move of another variation fails `multipv.uci`; one that sends a ponder
  move after depth 1 fails `depths.uci` at its first `go depth 1`; one that
  drops it fails `depths.uci` at its first `go depth 2`.

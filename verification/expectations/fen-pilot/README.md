# Expected values for the five FEN pilot decisions

Staged on 2026-11-28 by fisher-cke.2, by an author who implements none of
the five tickets. The FEN fuzzing pilot (fisher-6bx) found five classes of
`position` command on which fisher, the transcript runner, the session
checker and Stockfish 19 disagree. The owner decided each one on
2026-11-28, in a comment on its ticket. The implementation of all five
follows in one pull request by a different author.

On 2026-11-30 fisher-cke.3, another author who implements none of the
five, restaged the search after `a7a8N` in `move-letter-case.uci` under
the draws by rule the owner decided on 2026-11-29 (fisher-r6y D119 and
D120), and reran the derivation of every search line. See
[Derivation of the session lines](#derivation-of-the-session-lines).

PR #213 activated these values for all five tickets (see
[Activation](#activation)). Three row tests read every row of
`commands.tsv` in place: `position_matches_staged_fen_pilot_commands`
(fisher, `crates/uci/src/session/tests.rs`),
`the_runner_matches_staged_fen_pilot_commands` (the runner,
`crates/fisher/tests/transcripts.rs`) and
`the_session_checker_matches_staged_fen_pilot_commands` (the session
checker, `crates/uci/tests/session_rules.rs`). The two sessions moved
unchanged to `verification/expectations/fen-pilot/sessions/` and are registered in
`register_transcripts!` as `fen_pilot_field_counts`
(`fen-pilot/field-counts`) and `fen_pilot_move_letter_case`
(`fen-pilot/move-letter-case`).

| File | What it holds |
|---|---|
| [`commands.tsv`](commands.tsv) | 83 `position` commands, each with the verdict it must get, the decision it follows, the source of the value and the position it must leave. The format is in the file's header. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for every row, one fresh process each, under the row's id, and the script that produced them. |
| [`sessions/field-counts.uci`](sessions/field-counts.uci) | A session for fisher-aii: FENs of two to seven fields, misspelled `moves`, a junk token before `moves`, and three rejections. |
| [`sessions/move-letter-case.uci`](sessions/move-letter-case.uci) | A session for fisher-vue: uppercase and mixed-case moves, three illegal ones, and a lowercase `bestmove`. |

## Sources

**Stockfish 19.** [sf_19](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19),
revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, the Homebrew arm64
bottle at `/opt/homebrew/bin/stockfish`, as fisher-2ou, fisher-qy2.1 and
the pilot probed it. Its first line of output is `Stockfish 19 by the
Stockfish developers (see AUTHORS file)`; `brew info stockfish` reports
stable 19; the SHA-256 of `/opt/homebrew/Cellar/stockfish/19/bin/stockfish`
is `186aaee236524939aeae9d0f0019fbecbfc954c6ed3bdedfb641075b1045d5c0`.
Each row was sent in a fresh process followed by `d`, `go perft 1` and
`quit`. `probes.txt` holds the script and every output.

The source at that revision, read on 2026-11-28:

| Where | What it does |
|---|---|
| [`src/uci.cpp` 498–522](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/uci.cpp#L498-L522) | `position fen` joins every token up to the exact word `moves` into the FEN; every token after `moves` is a move. After `startpos` it consumes one token, whatever it is, and treats the rest as moves. |
| [`src/position.cpp` 292–300](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L292-L300) | The side to move must be `w` or `b`, followed by whitespace. A FEN that ends after the placement fails: `Invalid FEN. Unexpected end of stream.` |
| [`src/position.cpp` 302–381](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L302-L381) | Castling rights are read until whitespace or the end of the stream. A missing field leaves none. |
| [`src/position.cpp` 383–418](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L383-L418) | The en passant field starts as `-` and keeps it when nothing is left to read. A square is kept only when a legal capture exists. |
| [`src/position.cpp` 420–433](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L420-L433) | The clocks are read without requiring the reads to succeed; the zeroed state leaves halfmove clock 0 and game ply 0, which `d` prints as fullmove number 1 for either color ([line 605](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L605)). A halfmove clock above 32767 or a fullmove number above 100000 fails. Nothing reads past the fullmove number. |
| [`src/uci.cpp` 640–648](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/uci.cpp#L640-L648) | A move token is lowercased, then compared with the spelling of each legal move. With `UCI_Chess960` off, castling is spelled with the king's destination square. |
| [`src/engine.cpp` 195–214](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/engine.cpp#L195-L214) | A move that matches no legal move fails the whole command: `Illegal move: <token>`. |

**python-chess 1.11.2** ([PyPI](https://pypi.org/project/chess/1.11.2/))
is the witness for the large clocks that Stockfish rejects, as the decision
on fisher-ec3 names it. It also printed the same FEN as Stockfish for every
accepted row it can read once the defaults of fisher-aii are filled in and
the moves lowercased; that cross-check judges no verdict about field counts
or letter case.

**The owner decisions** are the comments of 2026-11-28 on fisher-aii,
fisher-ec3, fisher-vue, fisher-bdh and fisher-3mg. A row whose `source`
is `decision` takes its verdict from one of them alone: Stockfish gives
the other verdict, or, for the two `2^64` rows, the same one because of
its own cap on the counters.

## What each row tests

Rows are named by ticket. For every accepted row, `fen` is Stockfish's
`Fen:` line, or python-chess's FEN where Stockfish rejects.

### fisher-aii: field counts and tokens before `moves`

Decision: follow Stockfish 19 for the `position fen` form. 32 rows.

- **Defaults.** Probes and source agree: a missing castling field leaves no
  rights, a missing en passant field leaves none, a missing halfmove clock
  is 0 and a missing fullmove number is 1, for White and Black to move.
  `aii-two-fields-no-castling` shows the missing castling field taking
  away `e1g1`; `aii-three-fields-no-en-passant` shows the missing en passant
  field taking away `e5d6`.
- **Two to eight fields.** Two and three fields are accepted; four to six
  as before; any token after the sixth field is ignored
  (`aii-seven-fields*`, `aii-eight-fields`).
- **`moves` misspelled.** `Moves`, `MOVES`, `move` and `moves,` after six
  fields set the position and play nothing. `aii-junk-then-moves` plays
  the moves after an ignored token.
- **Moves after a short FEN.** `aii-two-fields-then-moves` plays `e1e2`.
- **Still rejected.** One field (`aii-one-field`); `Moves` where the
  castling field stands (`aii-two-fields-then-Moves`, which Stockfish also
  rejects: `Expected castling rights. Got: M`); and `position startpos
  Moves e2e4` (`aii-startpos-word`). Stockfish accepts that last one and
  plays `e2e4`. Its verdict is `decision`: the decision on fisher-aii
  scopes itself to the `fen` form and leaves `position startpos <word>`
  rejected, as the owner decided in `uci/rejected-position.uci`.
- **Replacements for crate tests.** `aii-three-fields-test-board`,
  `aii-seven-fields-extra`, `aii-three-fields-startpos-board` and
  `aii-seven-fields-plus-signs` hold the exact FENs of four crate test
  cases that now expect the opposite verdict. See
  [Existing values the decisions contradict](#existing-values-the-decisions-contradict).

The session `field-counts.uci` proves the positions end to end. After each
accepted command, `go depth 1` must report a node total (the number of
legal moves, Stockfish's `go perft 1` count), a score or a literal
principal variation that the search before it does not, so a command
rejected by mistake shows. Where one move alone has the best score, the
principal variation and `bestmove` are literal. The scores are material under
fisher-2aj rules 2 and 3, except that a root move leaving a draw by rule
scores 0 (fisher-r6y D119 and D120), enumerated with python-chess 1.11.2
over every legal move; see
[Derivation of the session lines](#derivation-of-the-session-lines).

### fisher-ec3: large move counters

Decision: keep accepting halfmove clocks and fullmove numbers above
Stockfish 19's caps, up to what fisher stores (`u64`); `2^64` is
rejected. 12 rows.

| Rows | Verdict | Source |
|---|---|---|
| `ec3-halfmove-32767`, `ec3-fullmove-100000` | accept | `stockfish`: Stockfish's caps. |
| `ec3-halfmove-32768`, `ec3-fullmove-100001` | accept | `python-chess`. Stockfish: `Rule50 counter out of range`, `Game ply out of range`. |
| `ec3-halfmove-2-32`, `ec3-fullmove-2-32`, `ec3-halfmove-u64-max`, `ec3-fullmove-u64-max` | accept | `python-chess`. Stockfish rejects each, with the same messages. |
| `ec3-halfmove-2-64`, `ec3-fullmove-2-64` | reject | `decision`. Stockfish rejects them; python-chess, whose integers have no bound, accepts them. Only the owner decision sets the bound. |
| `ec3-move-past-stockfish-caps` | accept, `8/4k3/8/8/8/8/8/4K3 w - - 32768 100001` | `python-chess`. Black's quiet move takes both counters past Stockfish's caps. Stockfish accepted the FEN and `d` printed the same clocks; its `go perft 1` then rejected them. |
| `ec3-move-past-u32` | accept, `8/4k3/8/8/8/8/8/4K3 w - - 4294967296 4294967296` | `python-chess`. Both counters pass `u32`, shakmaty's limit, after a move. |

The session checker keeps no clocks. These rows test its verdict only;
they test fisher and the runner in full.

The halfmove clocks of 100 and more in these rows are about the range of
the counter. The meaning of such a clock is left to fisher-01c (draw
rules), as the decision says.

**The runner test's fullmove number.** `move_counters_keep_fisher_s_range`
(`crates/fisher/tests/transcripts.rs:2006`) expects the FEN
`rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 4294967296` back
and the text `- 0 4294967296 is not compared`. fisher-4yn.4 took that
value from fisher's own range. Row `ec3-fullmove-2-32` holds the same
command, with the expected FEN taken from python-chess 1.11.2. The test
should read that row from `commands.tsv` and compare `Tracked::fen()` with
its `fen` field, and build the expected text of the error from the last
three fields of that `fen` (`- 0 4294967296`), keeping its check of the
exact fullmove number reported. Row `ec3-move-past-u32` can back the same
check after a move.

**Play at `u64` max stays unpinned.** fisher (`crates/rules/src/legal_moves.rs:291`
and `:294`) and the runner (`reference_position` in
`crates/fisher/tests/transcripts.rs`) both saturate a counter at `u64` max
when a move would increase it. No outside source chooses that value:
Stockfish rejects the FEN, and python-chess counts on to
18446744073709551616, which fisher cannot store. Pinning saturation would
pin the implementer's choice, and the two readers make the same one, so a
comparison between them could not catch a fault. No row plays a move from
a counter at `u64` max.

### fisher-vue: letter case in a move

Decision: in `position ... moves`, a move token is matched ignoring ASCII
letter case, legality is still checked, an illegal mixed-case move is
rejected as any illegal move, and `bestmove` stays lowercase. 10 rows.

- `E2E4`, `e2E4 D7d5`, `a7a8Q` (the pilot's input), `A7A8Q`, `a7a8N`,
  `E1G1` and `E1D2 E8D7` play like their lowercase forms.
- `E2E5`, `e2e4 E7e4` and `E1H1` are rejected. `E1H1` is the king onto its
  rook (fisher-3mg) once lowercased.

The session `move-letter-case.uci` proves the positions with `go depth 1`
as above. Two searches pin `bestmove` in lowercase: `e4d5` after
`e2E4 D7d5`, and the queen promotion `a7a8q` after `E1D2 E8D7`, each the
only move with the best score. The diagnostic for an illegal move must
contain `illegal UCI move`, as `uci/rejected-position.uci` requires for
an illegal move; how it spells the move is open.

### fisher-bdh: an underscore between FEN fields

Decision: the session checker rejects `_` at each join it hands to
shakmaty; the expected value is fisher's owner-approved grammar, and
Stockfish accepting `-_0` is the clock leniency fisher-qy2 declined.
18 rows.

The checker passes `"{pieces} {color} {castling} {en_passant}"` to
shakmaty, which also reads `_` as a field separator. One row per join:

| Join | Row | Stockfish 19 |
|---|---|---|
| placement and side to move | `bdh-placement-side` | rejects |
| side to move and castling | `bdh-side-castling`, `bdh-side-castling-pilot` (the pilot's input) | rejects: `Expected whitespace after side to move.` |
| castling and en passant | `bdh-castling-en-passant` (`K_-`), `bdh-castling-en-passant-dash` (`-_-`) | rejects |
| en passant and halfmove clock | `bdh-en-passant-halfmove` (`-_0`, the pilot's input), `bdh-en-passant-square-halfmove` (`d6_0`) | accepts both. Their verdict is `decision`. python-chess 1.11.2 also rejects both: `invalid en passant part in fen`. |

Each rejected row has whitespace controls, which every reader and
Stockfish 19 accept: the same command with a space and with a TAB at the
exact join where the `_` stood. A TAB separates tokens in Stockfish 19,
fisher and the runner (`uci/whitespace/README.md`).

| Rejected row | Space control | TAB control |
|---|---|---|
| `bdh-placement-side` | `bdh-side-castling-space` (same command) | `bdh-placement-side-tab` |
| `bdh-side-castling` | `bdh-side-castling-space` | `bdh-side-castling-tab` |
| `bdh-side-castling-pilot` | `bdh-side-castling-pilot-space` | `bdh-side-castling-pilot-tab` |
| `bdh-castling-en-passant` | `bdh-castling-en-passant-space` | `bdh-castling-en-passant-tab` |
| `bdh-castling-en-passant-dash` | `bdh-side-castling-space` (same command) | `bdh-castling-en-passant-dash-tab` |
| `bdh-en-passant-halfmove` | `bdh-side-castling-space` (same command) | `bdh-en-passant-halfmove-tab` |
| `bdh-en-passant-square-halfmove` | `bdh-en-passant-square-halfmove-space` | `bdh-en-passant-square-halfmove-tab` |

With a space at the join, four of the rejected rows become the same
command, so they share one space control.

### fisher-3mg: castling written as the king onto its rook

Decision: the checker requires the king's destination square for
standard castling, in an incoming `position ... moves` and in its
`bestmove` check. 11 rows.

- One position for each color, kingside and queenside, each with only
  that rook and that right: `e1g1`, `e1c1`, `e8g8` and `e8c8` are
  accepted, and `e1h1`, `e1a1`, `e8h8` and `e8a8` are rejected
  (Stockfish: `Illegal move`).
- From the starting position, an Italian opening where both kings castle
  short: `e1g1 e8g8` is accepted, and `e1h1` or `e1g1 e8h8` is rejected.

**The `bestmove` check.** fisher never sends `e1h1`, so the check needs a
record with a fake engine reply, built from the test helpers of
`crates/uci/tests/session_rules.rs`:

```text
Command("position fen 4k3/8/8/8/8/8/8/4K2R w K - 0 1")
GO
Report(SearchReport::BestMove(Some(<the move e1g1 from rules>)))
Response("bestmove e1h1\n")
QUIT
```

The expected verdict is a breach of rule 5, `bestmove is illegal in the
accepted position`. Repeat it for each of the four positions above, with
`e1a1`, `e8h8` and `e8a8` (the reply to a search in Black's positions).
With `bestmove e1g1` in place of `e1h1`, the record must be accepted.

The report carries `e1g1`, so today's checker does breach a rule, but the
wrong one: it finds `e1h1` legal and stops at rule 3, `bestmove did not
match the search's BestMove report`. That is how the implementer shows the
check failing: assert rule 5 against today's checker (`rejects(5, ...)`
fails with `Got Err(Violation { rule: 3, ... })`), then fix it. A test that
only asserts some breach would pass before the fix.

## Existing values the decisions contradict

**In `verification/expectations/`: none.** Every send record of every `.uci` file was
checked against the five decisions. No session sends a two-, three- or
seven-field FEN, a misspelled `moves`, an uppercase move, an underscore
join or a king onto its rook. The `position startpos e2e4` of
`uci/rejected-position.uci` stays rejected (fisher-aii). The two
five-field FENs of `uci/whitespace/no-break-space-in-fen.uci` stay
rejected for their en passant field, which fisher-aii does not touch.

`verification/expectations/README.md` describes the runner as setting up "a FEN of
four, five or six fields". PR #213 updated that text with the runner.

**In crate tests: five cases.** They expected rejection where fisher-aii
requires acceptance. Changing them before the implementation would have
failed `scripts/check`, so the replacements were staged as rows. PR #213
changed all five: the two cases of
`position_fen_rejects_three_and_seven_fields` are read from their rows by
`position_matches_staged_fen_pilot_commands`, and the other three cases
are accepted where they stand, citing their rows: two in
`the_runner_sets_up_the_fens_fisher_accepts` and one in
`fen_clocks_follow_the_engines_existing_decimal_rules`. The line numbers
below are those of 2026-11-28:

| Test | Case | Replacement row |
|---|---|---|
| `position_fen_rejects_three_and_seven_fields` (`crates/uci/src/session/tests.rs:144`) | `7k/8/5K2/6Q1/8/8/8/8 w -` | `aii-three-fields-test-board`: accept |
| same | `7k/8/5K2/6Q1/8/8/8/8 w - - 0 1 extra` | `aii-seven-fields-extra`: accept |
| `the_runner_sets_up_the_fens_fisher_accepts` (`crates/fisher/tests/transcripts.rs:1683`) | `{board} w KQkq - 0 1 +3+3`, `false` | `aii-seven-fields-plus-signs`: accept |
| same (`:1684`) | `{board} w KQkq`, `false` | `aii-three-fields-startpos-board`: accept |
| `fen_clocks_follow_the_engines_existing_decimal_rules` (`crates/uci/tests/session_rules.rs:1137`) | `" 0 1 extra"`, `false` | `aii-seven-fields-extra`: accept |

`move_counters_keep_fisher_s_range` agrees with fisher-ec3 but took its
value from fisher; see [fisher-ec3](#fisher-ec3-large-move-counters). The
runner test `the_runner_keeps_the_position_after_a_joined_en_passant_field`
asserts the runner's internal message `FEN must have six fields` for two
five-field FENs; their verdict does not change, and the message is the
implementer's.

## Which rows each reader gets wrong today

This is the state before PR #213, whose three row tests now check every
row for each reader. Measured on 2026-11-28 at `3ce2b9d` with throwaway
tests, since deleted,
that read every row: fisher through `parse_command` and `setup_position`
in `crates/uci/src/session.rs`; the runner through `command_tokens`,
`reference_command` and `reference_position`; the checker through
`command_tokens`, `recognized_command` and `position` in
`crates/uci/tests/support/session_rules.rs`. An accepted row also had to
leave the row's position: six fields for fisher and the runner, the first
four for the checker.

| Ticket | fisher | Runner | Session checker |
|---|---|---|---|
| fisher-aii | 22 accepted rows rejected: every two-, three-, seven- and eight-field row and every misspelled `moves` | the same 22 | the same 22 |
| fisher-ec3 | none | none | none |
| fisher-vue | the 7 accepted rows rejected | the same 7 | 5 rejected; it already accepts `a7a8Q` and `a7a8N` |
| fisher-bdh | none | none | 4 rejected rows accepted: `bdh-side-castling`, `bdh-side-castling-pilot`, `bdh-en-passant-halfmove`, `bdh-en-passant-square-halfmove` |
| fisher-3mg | none | none | the 6 rejected rows accepted |

Every other row already gets its verdict and position from all three.
The fisher-ec3 rows pass today; they pin the decision against a later
change to Stockfish's caps.

Both sessions fail against fisher at `3ce2b9d`, through the current
runner, at their first command in a new form: `field-counts.uci` line 29
gets `info string position rejected: invalid FEN: FEN must have six
fields`, and `move-letter-case.uci` line 26 gets `info string position
rejected: malformed UCI move "E2E4"`. Copies with each command rewritten
to the six-field, lowercase form fisher already accepts (the same
positions) passed in full. That run checks the derived search lines
against fisher; it is not their source. It predates the draws by rule:
the search after `a7a8N`, which it passed at `cp -300`, is now staged at
`cp 0`.

## Derivation of the session lines

For each accepted command, python-chess 1.11.2 set up the position as
Stockfish 19 reads the command: the FEN fields up to the exact word
`moves`, the missing ones filled with the defaults of fisher-aii, then
each move lowercased and played. The positions those moves pass through
are the earlier positions. The FEN it reached equals the row's `fen` in
`commands.tsv`, Stockfish's `Fen:` line, for every accepted command of both
sessions; the first command of each, from `rejected-position.uci`, has no
row and gives a six-field FEN. python-chess then listed the legal moves (their count equals Stockfish's
`go perft 1` total for every position) and scored each root move:

- 0 if the position after it is a draw by rule (fisher-r6y D119 and
  D120): insufficient material, as python-chess's
  `is_insufficient_material` answers; a halfmove clock of 100 or more
  unless the side to move is checkmated; or the third occurrence of the
  position, counting the earlier positions;
- otherwise by material after the move, for the color that moved, with
  fisher-2aj rule 2's values: pawn 100, knight 300, bishop 300, rook 500,
  queen 900.

The switch `--evaluation=tables`, added by fisher-b2e.2 on 2026-12-05
(fisher-r6y D162), scores a root move that is no draw by PeSTO's
evaluation instead of its material: `pesto.py` of
[`../piece-square-tables/`](../piece-square-tables/README.md) evaluates
the position after the move for its side to move, the other color, so the
root move's score is its negation. `--evaluation=material`, the default,
leaves the output unchanged. The draws by rule come first either way.

The root itself is never scored as a draw (D119). The depth-1 score is the
best of the root moves' scores.

```python
import chess
from pathlib import Path
VALUES = {chess.PAWN: 100, chess.KNIGHT: 300, chess.BISHOP: 300,
          chess.ROOK: 500, chess.QUEEN: 900, chess.KING: 0}
DEFAULTS = ["w", "-", "-", "0", "1"]

def material(board, color):
    return sum(VALUES[p.piece_type] * (1 if p.color == color else -1)
               for p in board.piece_map().values())

EVALUATION = "material"  # or "tables", by --evaluation=

def root_move_score(board):
    # The position after a root move, scored for the color that moved.
    if EVALUATION == "tables":
        # Run from verification/expectations/fen-pilot/sessions/: pesto.py is two levels up.
        sys.path.insert(0, str(Path.cwd().parents[1] / "piece-square-tables"))
        import pesto
        return -pesto.evaluate(board)
    return material(board, not board.turn)

def draw_by_rule(board):
    return (board.is_insufficient_material()
            or (board.halfmove_clock >= 100 and not board.is_checkmate())
            or board.is_repetition(3))

def position(command):
    words = command.split()
    if words[1] == "startpos":
        board, moves = chess.Board(), words[3:]
    else:
        fields = []
        for i, word in enumerate(words[2:], 2):
            if word == "moves":
                break
            fields.append(word)
        moves = words[i + 1:] if word == "moves" else []
        board = chess.Board(" ".join((fields + DEFAULTS[len(fields) - 1:])[:6]))
    for move in moves:
        board.push_uci(move.lower())
    return board

def depth_one(command):
    board = position(command)
    scores, drawn = {}, []
    for move in board.legal_moves:
        board.push(move)
        if draw_by_rule(board):
            scores[move.uci()] = 0
            drawn.append(move.uci())
        else:
            scores[move.uci()] = root_move_score(board)
        board.pop()
    best = max(scores.values())
    return (len(scores), best,
            sorted(m for m, s in scores.items() if s == best), sorted(drawn))

def searches(session):
    # Each go depth 1 with the command that set its position. A command
    # answered by info string was rejected and leaves the earlier one.
    lines = [l for l in open(session).read().splitlines()
             if not l.startswith("#")]
    command, kept = None, ""
    for i, line in enumerate(lines):
        if line.startswith("> position "):
            if lines[i + 1].startswith("< info string"):
                kept = " (kept after a rejected command)"
            else:
                command, kept = line[2:], ""
        elif line == "> go depth 1":
            yield command + kept, command

import sys
sessions = []
for argument in sys.argv[1:]:
    if argument.startswith("--evaluation"):
        # Exactly --evaluation=material or --evaluation=tables, never a path.
        name, _, value = argument.partition("=")
        if name != "--evaluation" or value not in ("material", "tables"):
            sys.exit(f"{argument!r}: use --evaluation=material or --evaluation=tables")
        EVALUATION = value
    else:
        sessions.append(argument)
for session in sessions:
    for label, command in searches(session):
        nodes, score, best, drawn = depth_one(command)
        print(session, label, f"nodes {nodes}", f"cp {score}",
              best[0] if len(best) == 1 else f"{len(best)} tied",
              "drawn: " + (" ".join(drawn) or "none"), sep="\t")
```

**Historical (fisher-b2e.3, 2026-12-05).** `derive.py` scores depth 1 at
the horizon, as fisher's search did when this was written. Since D141 the
search looks past the horizon, and `derive.py` was never brought up to that
rule. By material it still gives the values below. Under
`--evaluation=tables` it agrees with the references at 21 of the 27
searches and differs at the six where a check or a capture follows a root
move past the horizon: the four searches of `4k2r/8/8/8/8/8/8/4K2R` (517
against 483, the position kept after a rejected command included), the
same after e1g1 (15 against 9), and 1.e4 d5 (95 against 30). The successors of both sessions are produced by
[`../piece-square-tables/restage.py`](../piece-square-tables/README.md#restaging-sessions-fisher-b2e3)
`--plan`, whose rows in `../piece-square-tables/plan.tsv` give each search's
position from the decisions above. They are listed in
[`../piece-square-tables/uci/README.md`](../piece-square-tables/uci/README.md).
Use that, not `derive.py`, for these sessions' values.

Saved as `derive.py`, it runs from `verification/expectations/fen-pilot/sessions/` as
`python3 derive.py [--evaluation=tables] field-counts.uci move-letter-case.uci` with
python-chess 1.11.2, and prints one line for each of the 27 searches (the
position from `rejected-position.uci` opens both sessions): the
session, the command that set the position, the node total, the score, the
best move or the number tied, and the root moves drawn by rule. Its output
is the table below and the staged lines of both sessions.

| Command in the session | Nodes | Score | Best moves | Root moves drawn by rule |
|---|---|---|---|---|
| `7k/8/5K1Q/8/8/8/8/8 b - - 0 1` | 1 | cp -900 | h8g8 | none |
| `4k2r/8/8/8/8/8/8/4K2R w` | 14 | cp 500 | h1h8 | none |
| `4k2r/8/8/8/8/8/8/4K2R b` | 14 | cp 500 | h8h1 | none |
| `4k2r/8/8/8/8/8/8/4K2R w K` | 15 | cp 500 | h1h8 | none |
| `... w K moves e1g1` | 12 | cp 0 | 12 tied | none |
| `4k3/8/8/3pP3/8/8/8/4K3 w -` | 6 | cp 0 | 6 tied | none |
| `... w - d6`, `... w - d6 0 1` | 7 | cp 100 | e5d6 | none |
| `4k3/8/8/8/3pP3/8/8/4K3 b - e3 0`, `... b - e3 0 1 7` | 7 | cp 100 | d4e3 | none |
| `4k3/8/8/8/8/8/8/R3K3 w - - 0 1 Moves e1e2` | 15 | cp 500 | 15 tied | none |
| `... R3K3 w moves e1e2`, `... 0 1 junk moves e1e2` | 5 | cp -500 | 5 tied | none |
| `4k3/8/8/8/8/8/8/4K3 w - - 0 1 7` | 5 | cp 0 | 5 tied | all 5: king against king |
| `startpos moves E2E4` | 20 | cp 0 | 20 tied | none |
| `startpos moves e2E4 D7d5` | 31 | cp 100 | e4d5 | none |
| `... moves a7a8Q`, `A7A8Q` | 3 | cp -900 | 3 tied | none |
| `... moves a7a8N` | 5 | cp 0 | 5 tied | all 5: a king and a knight against a king |
| `... 4K2R w K - 0 1 moves E1G1` | 3 | cp -500 | 3 tied | none |
| `... moves E1D2 E8D7` | 12 | cp 900 | a7a8q | a7a8n and a7a8b: a king and one minor piece against a king |

**Restaged on 2026-11-30 (fisher-cke.3).** fisher-cke.2 derived the lines
on 2026-11-28 by material alone, before the owner decided the draws by
rule. Rerun with the draws by rule over every `go depth 1` line of both
sessions, the derivation changes one line: the search after `a7a8N`,
from `cp -300` to `cp 0`. Under material alone each of Black's five
replies left a knight against it; each now leaves insufficient material.
Two other searches meet a draw by rule without changing: after
`4k3/8/8/8/8/8/8/4K3 w - - 0 1 7` every root move scored 0 by material
already, and after `E1D2 E8D7` the underpromotions `a7a8n` and `a7a8b`
fall from 300 to 0 below `a7a8q`'s 900. Neither of the other rules
applies: the halfmove clock is at most 2 at a root and 3 after a root
move (after `E1D2 E8D7`, then any king move), far below 100; and no
`position` command plays more than two moves, too few for any position to
occur a third time. D121's second occurrence after the root cannot arise
at depth 1 either.

The first search in each session sets the expected output. Each of the 20
later searches after an accepted command still reports something the
search before it does not, and each of the 4 searches after a rejected
command repeats it. The new `cp 0 nodes 5` differs in its score and node
total from the `cp -900 nodes 3` before it (after `a7a8Q`) and after it
(after `A7A8Q`). Four searches differ from the one before only in their
literal principal variation and `bestmove`: `4k2r/8/8/8/8/8/8/4K2R b`
(`h8h1` after `h1h8`) and the three searches from `... b - e3 0` to
`... b - e3 0 1 7`, which alternate `d4e3` and `e5d6`.

The python-chess FENs of the fisher-ec3 rows came from this script,
run on `commands.tsv`:

```python
import chess, sys
for line in open(sys.argv[1]):
    if line.startswith("#") or not line.strip(): continue
    id_, ticket, _verdict, _source, cmd, _fen = line.rstrip("\n").split("\t")
    if ticket != "fisher-ec3": continue
    words = cmd.split()
    board = chess.Board(" ".join(words[2:8]))
    for move in words[9:]:
        board.push_uci(move)
    print(id_, board.fen(), sep="\t")
```

It printed each row's `fen`, and the FENs with `18446744073709551616` for
the two `2^64` rows, which the decision rejects.

## How a reader compares a row

- Decode `\t` in the command as TAB.
- **fisher and the runner** compare all six fields. fisher keeps an en
  passant square that has no legal capture (fisher-l7f.5), and the rows
  write one only when a capture exists, so fisher's comparison drops a
  square with no legal capture, as the pilot's shim did. Two accepted rows
  end after a double pawn push: `vue-uppercase-squares` (fisher keeps
  `e3`) and `vue-mixed-case-squares` (`d6`).
- **The session checker** keeps no clocks. It compares the first four
  fields.
- A rejected row must leave the earlier position in place, with one
  `info string` diagnostic, under the owner decision in
  `uci/rejected-position.uci`.

## Activation

PR #213 did this activation for all five tickets. The list below is the
record of what it required, as staged.

- **Sessions.** Move `field-counts.uci` and `move-letter-case.uci`
  unchanged into `verification/expectations/fen-pilot/sessions/` and register them in
  `register_transcripts!` (`crates/fisher/tests/transcripts.rs`) as
  `fen-pilot/field-counts` and `fen-pilot/move-letter-case`. They test
  fisher through the runner, so the runner's reference must also accept
  the new forms (fisher-aii, fisher-vue).
- **`commands.tsv` stays here.** Tests read it in place, as they read
  `fen-verdicts/verdicts.tsv`. One test per reader reads every row:
  - fisher: a unit test beside `position_fen_uses_stockfish_clock_defaults`
    in `crates/uci/src/session/tests.rs`;
  - the runner: a test beside `the_runner_matches_staged_fen_verdicts` in
    `crates/fisher/tests/transcripts.rs`;
  - the session checker: a test beside
    `the_session_checker_matches_staged_fen_verdicts` in
    `crates/uci/tests/session_rules.rs`, which runs each command through
    `check`: an accepted row with `READY`, `READY_OK`; a rejected row
    after an earlier position, with the rejection diagnostic, as
    `check_fen_board_rejection` does. A passing `check` on an accepted row
    is not enough: a checker that accepted the command but dropped its
    moves or castling rights would pass it. For each accepted row the test
    also compares the first four fields of the position the checker sets
    up (shakmaty's FEN with `EnPassantMode::Legal`) with the first four
    fields of the row's `fen`, through a helper in
    `crates/uci/tests/support/session_rules.rs` that returns the position
    `position` builds.
- **Per ticket**, the rows each reader must turn are in
  [Which rows each reader gets wrong today](#which-rows-each-reader-gets-wrong-today).
  fisher-ec3 replaces the value of `move_counters_keep_fisher_s_range`
  with row `ec3-fullmove-2-32`. fisher-3mg adds the four fake-reply
  records of [the `bestmove` check](#fisher-3mg-castling-written-as-the-king-onto-its-rook)
  and shows them failing first. fisher-aii flips the five crate test cases
  in [the table above](#existing-values-the-decisions-contradict), citing
  their rows, and updates the runner's description in
  `verification/expectations/README.md`.

## What the staging does not show

- **The diagnostic's wording**, apart from the fragments `illegal UCI
  move` and `expected moves`, which `uci/rejected-position.uci` already
  requires.
- **Clocks over UCI.** fisher prints no clocks, so the sessions cannot
  observe them; the rows test them through each reader directly.
- **Counters at `u64` max after a move**, left unpinned above.
- **`go searchmoves` with uppercase moves**, which the decision on
  fisher-vue leaves to fisher-7vo.
- **`position startpos <word>`**, which stays rejected. Following
  Stockfish there is a question for the owner, as the decision on
  fisher-aii notes.
- **Stockfish exiting.** Stockfish exits after a rejected command; fisher
  keeps running and keeps the earlier position, as the owner decided.

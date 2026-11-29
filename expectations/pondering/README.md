# Expected sessions and values for pondering

Staged on 2026-11-29 by fisher-2ha.1, by an author who implements none of
fisher-2ha.3, fisher-2ha.4 or fisher-2ha.5. No test reads this directory
yet: the transcript tests read only `expectations/uci/`. Each later slice
activates what it needs; see [Activation](#activation).

The behaviour is the owner's decisions D106 to D114 on fisher-r6y and the
session rules of fisher-8ie as amended on 2026-11-29 (rule 2 amended,
rules 11 and 12 added). In short: every `bestmove` names the ponder move
when the principal variation of the last finished depth has a second move
(D106); fisher declares `option name Ponder type check default false` and
accepting it changes nothing (D110); after `go ponder` no `bestmove` comes
before `ponderhit` or `stop`, whatever limit the `go` carries, and a
position with no legal move holds `0000` (rule 2, D107); `ponderhit` makes
the search the one its `go` would have been, with depth, nodes and time
counted from that `go`, and under `infinite` the move stays held until
`stop` (rule 11); a `ponderhit` when fisher is not pondering is ignored
(rule 12). GLOSSARY.md names **pondering**, the **ponder move** and the
**held move** (D111).

| File | What it holds | For |
|---|---|---|
| [`bestmove-record.md`](bestmove-record.md) | What a `< bestmove` record matches once a `bestmove` may name a ponder move, and why no active session needs a successor. | fisher-2ha.3 |
| [`ponder-move/depths.uci`](ponder-move/depths.uci) | The ponder move after depths 1 to 4, literal where the reference fixes it and none after depth 1. | fisher-2ha.3 |
| [`ponder-move/no-ponder-move.uci`](ponder-move/no-ponder-move.uci) | No ponder move after no finished depth (`go nodes 0`, `go depth 0`, an exhausted clock), after a best move that ends the game, and with `0000`. | fisher-2ha.3 |
| [`ponder-move/held-move.uci`](ponder-move/held-move.uci) | The move held under `go infinite` released with its ponder move. | fisher-2ha.3 |
| [`ponder-move/multipv.uci`](ponder-move/multipv.uci) | MultiPV 2 and 3: the ponder move comes from variation 1. | fisher-2ha.3 |
| [`ponder-move/uci-runner/repeated-searched-info.json`](ponder-move/uci-runner/repeated-searched-info.json) | The successor of the runner fixtures, with the two scripted `bestmove` lines that must now name `ponder e7e5`. | fisher-2ha.3 |
| [`ponder-move/uci-runner/ponder-move.json`](ponder-move/uci-runner/ponder-move.json) | 14 runner fixtures for the record, with their verdicts. | fisher-2ha.3 |
| [`ponder-option/handshake.uci`](ponder-option/handshake.uci) | The successor of `uci/multipv/handshake.uci`: the `Ponder` line before the `MultiPV` line, as Stockfish 19 orders them. | fisher-2ha.4 |
| [`ponder-option/option-values.uci`](ponder-option/option-values.uci) | `true` and `false`, the name and value in other cases, bad values, and the option line after a value is set. | fisher-2ha.4 |
| [`ponder-option/during-search.uci`](ponder-option/during-search.uci) | `setoption name Ponder` during a search, rejected as MultiPV is. | fisher-2ha.4 |
| [`ponder-option/unchanged-true.uci`](ponder-option/unchanged-true.uci) and [`unchanged-false.uci`](ponder-option/unchanged-false.uci) | One session in two copies that differ only in the value set: the option changes no response. | fisher-2ha.4 |
| [`go-ponder/limit-held.uci`](go-ponder/limit-held.uci) | Rule 2: a depth limit, a node limit, an expired `movetime` and an exhausted clock while pondering, each holding the move; `isready` answered meanwhile; `ponderhit` releasing it, once; `ponderhit` with the time passed while still deepening. | fisher-2ha.5 |
| [`go-ponder/wrong-guess.uci`](go-ponder/wrong-guess.uci) | Rules 1, 3 and 8: `stop` during pondering, then `position` and `go` at once, as a GUI sends after a wrong guess. | fisher-2ha.5 |
| [`go-ponder/terminal.uci`](go-ponder/terminal.uci) | Rule 2: `0000` held after `go ponder` on checkmate and stalemate, and through `ponderhit` under `go ponder infinite`. | fisher-2ha.5 |
| [`go-ponder/infinite.uci`](go-ponder/infinite.uci) | Rule 11: `go ponder infinite`, then `ponderhit`, then `stop`. | fisher-2ha.5 |
| [`go-ponder/ponderhit-ignored.uci`](go-ponder/ponderhit-ignored.uci) | Rule 12: `ponderhit` with no search, after a search, during `go infinite`, during `go depth 4`, and twice. | fisher-2ha.5 |
| [`go-ponder/rejected.uci`](go-ponder/rejected.uci) | Rule 8: `position`, `go`, `go ponder` and `setoption` rejected during pondering. | fisher-2ha.5 |
| [`go-ponder/quit-while-held.uci`](go-ponder/quit-while-held.uci), [`end-of-input-while-held.uci`](go-ponder/end-of-input-while-held.uci), [`quit-while-deepening.uci`](go-ponder/quit-while-deepening.uci), [`end-of-input-while-deepening.uci`](go-ponder/end-of-input-while-deepening.uci) | Rule 9 during pondering, with the move held and while still deepening. | fisher-2ha.5 |
| [`go-ponder/scores-go.uci`](go-ponder/scores-go.uci) and [`scores-ponder.uci`](go-ponder/scores-ponder.uci) | Pondering changes no score: `go depth N` beside `go ponder depth N` then `ponderhit`. | fisher-2ha.5 |
| [`go-ponder/go-parameters-case.txt`](go-ponder/go-parameters-case.txt) | The successor of the `go ponder` case in `uci/go-parameters.uci`. | fisher-2ha.5 |
| [`go-ponder/ignored-commands.uci`](go-ponder/ignored-commands.uci) | The successor of `uci/ignored-commands.uci`: the same session, with `ponderhit` ignored by rule 12. | fisher-2ha.5 |
| [`schedules.md`](schedules.md) | Rule 11's time counted from the `go`: controlled schedules, and what the test seam must offer. | fisher-2ha.5 |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for 36 sessions, one fresh process each. | all |
| [`second-moves.py`](second-moves.py) and [`second-moves.txt`](second-moves.txt) | Every second move of every principal variation, from the plain minimax of `../searchmoves/reference.py`. | all |

The session checker is extended in place, and its real-session tests are
staged in code; see [The session checker](#the-session-checker).

Every `.uci` file uses fisher's transcript format and allowances
([`expectations/README.md`](../README.md#uci-transcripts)), the searched
`info` spelling of fisher-r6y D41, and the `bestmove` record of
[`bestmove-record.md`](bestmove-record.md). Each file's header names the
source of every value in it, and a comment above each command gives the
passage or decision.

## Where the values come from

### The UCI specification

The [April 2006 specification](https://backscattering.de/chess/uci/), read
on 2026-11-29. The passages used:

- [`go ponder`](https://backscattering.de/chess/uci/#gui-go-ponder): "start
  searching in pondering mode. Do not exit the search in ponder mode, even
  if it's mate!"
- [`ponderhit`](https://backscattering.de/chess/uci/#gui-ponderhit): "the
  user has played the expected move. This will be sent if the engine was
  told to ponder on the same move the user has played. The engine should
  continue searching but switch from pondering to normal search."
- [`stop`](https://backscattering.de/chess/uci/#gui-stop): "don't forget the
  bestmove and possibly the ponder token when finishing the search".
- [`bestmove`](https://backscattering.de/chess/uci/#engine-bestmove):
  "bestmove move1 [ ponder move2 ]", "the engine can send the move it likes
  to ponder on", and "this command must always be sent if the engine stops
  searching, also in pondering mode if there is a stop command, so for
  every go command a bestmove command is needed!"
- [Option `Ponder`](https://backscattering.de/chess/uci/#engine-option-ponder):
  "id = Ponder, type check", "this means that the engine is able to ponder.
  The GUI will send this whenever pondering is possible or not."; type
  [`check`](https://backscattering.de/chess/uci/#engine-option-type-check):
  "a checkbox that can either be true or false".
- [`setoption`](https://backscattering.de/chess/uci/#gui-setoption): "The
  name and value of the option in id should not be case sensitive".
- [Unknown commands](https://backscattering.de/chess/uci/#unknown): "if the
  engine receives a command which is not supposed to come, for example stop
  when the engine is not calculating, it should also just ignore it."

### Stockfish 19

[Stockfish 19 (sf_19)](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19),
revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, the Homebrew arm64
bottle at `/opt/homebrew/bin/stockfish`, as fisher-qy2.1 and fisher-cyj.1
probed it. Probed on 2026-11-29 in 36 fresh processes;
[`probes.txt`](probes.txt) holds each script and its full output, with the
milliseconds since each `go`. What the probes supply:

- The option line, `option name Ponder type check default false`, and its
  place before `MultiPV` (probe `uci`).
- That `bestmove` names a ponder move with `Ponder` false, and that the
  ponder move of a held or stopped search, and under MultiPV, is the second
  move of the best variation (`depths-*`, `infinite-stop`, `multipv`).
- That nothing is sent for `setoption name Ponder` with any value
  (`ponder-option-values`), and that the option line keeps `default false`
  after a value is set.
- Under `go ponder`: no `bestmove` before `ponderhit` or `stop` whatever
  the depth, node or time limit; `bestmove` at once on `ponderhit` once a
  limit holds; time counted from the `go`; one `bestmove` at `stop`, then
  `position` and `go` accepted; `quit` and the end of input release the
  move and exit; nothing for `ponderhit` when not pondering, and `go
  movetime 600` and `go infinite` unchanged by one (`go-ponder-*`,
  `wrong-guess`, `ponderhit-*`, `quit-*`, `eof-*`).

Stockfish's scores, node counts and choice among moves are its own
search's and are not used.

### Decisions where fisher differs from Stockfish

Each of these is the decision's value, recorded as such in the session that
holds it.

| Case | Stockfish 19 | fisher | Source |
|---|---|---|---|
| `go ponder` on a position with no legal move | `info depth 0 ...` and `bestmove (none)` at once | The depth-0 line at once, `0000` held until `ponderhit` or `stop` (`go-ponder/terminal.uci`) | D107, rule 2 |
| The ponder move after depth 1 | Taken from its table: `bestmove c5b5 ponder b6b5` | None (`ponder-move/depths.uci`) | D106 |
| `setoption name Ponder value maybe` | Nothing | An `info string` naming `Ponder` (`ponder-option/option-values.uci`) | D110 |
| `setoption name Ponder value TRUE` | Refused silently | Accepted as true | The specification, `setoption` |
| `setoption` during a search | Waits for the search to end, so under `go infinite` it read nothing more, not even `stop` | Rejected with `setoption rejected: waiting for stop` | D46 |
| `position` and `go` during pondering | Waits for the search to end, so under `go ponder` it read nothing more | Rejected with one `info string` each (`go-ponder/rejected.uci`) | Rule 8, D23 |
| `go nodes 0` | No node limit | The first legal move at once, no ponder move | D20 |
| Time for the move with `Ponder` true | A quarter more | Unchanged | D110 |

The value `TRUE` follows the specification, which speaks to it, as
[`../searchmoves/`](../searchmoves/README.md) follows the specification
where Stockfish differs. It is an open point for the owner; see
[Open points](#open-points).

### The reference minimax

Scores and principal variations come from the plain minimax of
[`../searchmoves/reference.py`](../searchmoves/reference.py) (fisher-2aj
rules 1 to 7, python-chess 1.11.2), already checked there against values in
`expectations/`. [`second-moves.py`](second-moves.py) asks one more
question of it: for each root move, which replies start a principal
variation that reaches that root move's score. Its output is
[`second-moves.txt`](second-moves.txt). A session names a ponder move
literally only where every principal variation of the best root move has
the same second move:

| Position | Depth 1 | Depth 2 | Depth 3 | Depth 4 |
|---|---|---|---|---|
| Promotion position `8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` | cp 800, b7b8q, no ponder move | cp 300, b7b8q b6c5 | cp 600, b7b8q b6c5 f4g5 | cp 600, b7b8q b6c5 ... |
| `7k/8/5K1Q/8/8/8/8/8 b - - 0 1` | cp -900, h8g8, no ponder move | cp -900, 21 second moves tie | mate -1, h8g8 h6g7 | mate -1, h8g8 h6g7 |
| `7k/8/5KQ1/8/8/8/8/8 w - - 0 1` | cp 900, 23 moves tie | mate 1, g6g7 alone | | |

Under MultiPV on the promotion position, variation 2 ties at every depth;
none of the second moves it can carry is b6c5, so a ponder move taken from
variation 2 fails the literal record. Node totals follow the rules the
active sessions already use: a depth-1 total is the number of legal moves,
a depth-2 total below a root with one legal move is exact (owner decision on
PR #74), and every other total reads `{nodes}` (fisher-4yn.1). python-chess
1.11.2 gives 29 legal moves after e2e4 e7e5 and 30 after e2e4 c7c5, none a
capture, for `go-ponder/wrong-guess.uci`.

## Coverage

Each rule and each claim of fisher-2ha, and what would catch it broken.

| Rule or claim | Sessions | Checker | Schedules |
|---|---|---|---|
| Rule 2 as amended: no `bestmove` after `go ponder` before `ponderhit` or `stop`, whatever the limit, and with no legal move | `go-ponder/limit-held`, `terminal`, `go-parameters-case.txt`, `scores-ponder`, `quit-*`, `end-of-input-*` | Rule 2 (`rule_2_go_ponder_holds_its_move`; the model's `PonderLimitReleases`); staged `holds_the_move_when_a_limit_is_reached_while_pondering`, `a_position_with_no_legal_move_holds_0000_while_pondering` and the four-step sequences | The depth-limit schedule |
| Rule 11: `ponderhit` makes the search its `go`'s, counted from the `go`; at once if a limit holds; held under `infinite` | `go-ponder/limit-held` (expired `movetime` and clock), `infinite`, `terminal`, `scores-ponder` | Rule 11 (`rule_11_ponderhit_makes_the_search_its_go`; the model's `PonderhitReleasesPonderInfinite`); staged `ponderhit_leaves_go_ponder_infinite_held_until_stop` | All seven, and the release measurement for 250 ms |
| Rule 12: `ponderhit` when not pondering is ignored | `go-ponder/ponderhit-ignored`, `ignored-commands.uci`, `limit-held` (twice) | Rule 12 (`rule_12_ponderhit_without_pondering_changes_nothing`; the model's `PonderhitReleasesInfinite` and `IdlePonderhitRepeats`); staged `ponderhit_during_go_infinite_changes_nothing`, `ponderhit_during_a_finite_real_search_does_not_interrupt_it` | |
| Rules 1, 3, 8 and 9 during pondering | `go-ponder/wrong-guess`, `rejected`, `quit-*`, `end-of-input-*` | `rules_1_3_8_and_9_apply_to_pondering`; staged `stop_during_pondering_...`, `position_go_and_setoption_are_rejected_...`, `quit_and_end_of_input_...` | |
| Every `bestmove` names the ponder move exactly when variation 1 of the last finished depth has a second move, and it is that move | `ponder-move/*`, and every active session through the record | `a_ponder_move_is_the_second_move_of_variation_one`: a ponder move sent must be legal and right; whether one is required is the runner's | |
| fisher declares `Ponder`, and setting it changes nothing | `ponder-option/*` | `the_ponder_option_is_declared_and_its_values_read` | |
| A `stop` during pondering gets one `bestmove`, and the `position` and `go` that follow are accepted | `go-ponder/wrong-guess` | `rules_1_3_8_and_9_apply_to_pondering`; staged `stop_during_pondering_...` | |
| `ponderhit` when not pondering is ignored | as rule 12 | as rule 12 | |
| No order of commands and reports releases a move early or twice | | The model with `go ponder`, `go ponder infinite` and `ponderhit` (`model_records_with_pondering_obey_session_rules`); staged `checks_every_sequence_with_pondering_up_to_four_steps` | |
| Pondering changes no score | `go-ponder/scores-go` and `scores-ponder`, compared by a runner check fisher-2ha.5 adds | | |
| fisher survives games with pondering on | None here | None here | None here: fisher-2ha.2 stages the script of D109 |

One claim of the parent has no check staged here: games with pondering on.
D109 and D113 give it to fisher-2ha.2, a separate staging ticket.

## The session checker

[`crates/uci/tests/support/session_rules.rs`](../../crates/uci/tests/support/session_rules.rs)
now knows, from the rules and not from any implementation:

- `go ponder` holds its move until `ponderhit`, `stop` or exit (rule 2),
  `ponderhit` ends pondering and leaves `infinite` held (rule 11), and a
  `ponderhit` with no pondering changes nothing and causes no response
  (rule 12). Commands after a finite search's `BestMove` may be handled on
  either side of its `bestmove` once pondering has ended, as for `go`.
- The response to `uci` declares `Ponder` before `MultiPV`, and
  `setoption name Ponder` takes `true` or `false` in any case, with a
  diagnostic starting `setoption rejected: Ponder ` for any other value and
  the busy rejection during a search (D110, D46).
- A `bestmove` may name a ponder move, which must be legal after the move
  (rule 5) and be the second move of variation 1 of the last finished
  depth (rule 3). Whether one must be named is left to the runner: the
  checker's records of real searches, made before fisher-2ha.3, name none.

These are live now: no record the checker reads today sends `go ponder`,
`ponderhit`, `uci` or `setoption name Ponder` to the real session, so
nothing fisher does is judged differently. Its histories in
[`crates/uci/tests/session_rules.rs`](../../crates/uci/tests/session_rules.rs)
gained five tests, and its model a second alphabet with `go ponder`,
`go ponder infinite` and `ponderhit` and four faulty engines, each of which
emits a record the checker rejects. Each new part was shown failing once on
a throwaway copy of the checker, on 2026-11-29 at `cce5740`:

| Copy of the checker | Failed |
|---|---|
| No rule 2 for `go ponder` | `rule_2_go_ponder_holds_its_move` and the pondering model (`PonderLimitReleases` accepted) |
| `ponderhit` never ends pondering | 5 tests, among them the pondering model |
| The ponder move not compared with variation 1 | `a_ponder_move_is_the_second_move_of_variation_one` |
| `uci` response without `Ponder` | `rule_10_responses_are_whole_lines` |

What runs the checker over the real session with pondering is staged in
[`crates/uci/tests/staged/pondering.rs`](../../crates/uci/tests/staged/pondering.rs),
as fisher-cba.2 staged its checks: nothing declares the module, so
`scripts/check` stays green. It holds eight tests and every sequence of up
to four steps over an alphabet of 11 (16,105 sessions; the existing
11,111-session test took 3.1 s in debug). Declared for a trial run at
`cce5740`, it compiled and five of its nine tests failed, each on the first
`bestmove` that today's session sends at once after `go ponder`; the
sequence test failed with "rule 2 at event 3: go ponder released its move
before ponderhit, stop or exit". Today's session is therefore the planted
copy of D108.

The histories build every `BestMove` report through one function,
`reported_best_move`, and the checker matches `SearchReport::BestMove(best_move, ..)`,
so the export change of D112 touches one line of the protected histories.

## Planted faults

fisher-2ha.5 shows each of these failing a staged session and the checker
(D108). If one passes both, it stops and reports: that is the new trigger of
the TLA+ row in [`docs/guardrails/deferred.md`](../../docs/guardrails/deferred.md).

| Copy | Fails |
|---|---|
| Releases the move when a limit is reached while pondering (D108) | `go-ponder/limit-held.uci` at the first `readyok`; staged `holds_the_move_...` and the sequences (rule 2) |
| `ponderhit` releases a move held under `go infinite` | `go-ponder/ponderhit-ignored.uci`; `rule_12_...` and the model (rule 12) |
| `ponderhit` releases a move held under `go ponder infinite` | `go-ponder/infinite.uci`, `terminal.uci`; staged `ponderhit_leaves_go_ponder_infinite_held_until_stop` (rule 11) |
| `ponderhit` with no pondering interrupts a finite search | `go-ponder/ponderhit-ignored.uci` (`go depth 4` loses depths); staged `ponderhit_during_a_finite_real_search_does_not_interrupt_it` |
| `ponderhit` restarts the time for the move | The first, second, fifth and sixth schedules |
| Applies a time limit while pondering | `go-ponder/limit-held.uci` (`go ponder movetime 1 depth 2` loses its depths) |
| Answers `bestmove 0000` at once after `go ponder` on a position with no legal move, as Stockfish 19 does | `go-ponder/terminal.uci`; staged `a_position_with_no_legal_move_holds_0000_while_pondering` |

The copies fisher-2ha.3 and fisher-2ha.4 must show failing are in their
tickets, and [Activation](#activation) names the session that catches each.

## Activation

The expected values are not edited at activation. Each step that moves a
file is a pure rename; a step that changes `expectations/README.md` adds or
replaces a section with text given here. Each is a commit to a protected
path and carries `Guard-Change:`. If a staged value looks wrong, the
implementer stops and says why. The slices may land in any order the
tickets allow: the sessions for fisher-2ha.4 name no ponder move literally,
so they pass before and after fisher-2ha.3.

### fisher-2ha.3: every bestmove names the ponder move

1. Replace the `< bestmove {legal}` row of the expected-lines table in
   `expectations/README.md` with the rows and subsection of
   [`bestmove-record.md`](bestmove-record.md#the-record).
2. Move `ponder-move/*.uci` unchanged into `expectations/uci/pondering/`
   and register each in `register_transcripts!` in
   `crates/fisher/tests/transcripts.rs`, for example
   `pondering_depths => "pondering/depths"`.
3. Move `ponder-move/uci-runner/repeated-searched-info.json` over
   `expectations/uci-runner/repeated-searched-info.json`, and
   `ponder-move/uci-runner/ponder-move.json` beside it; read both with the
   fixture loader of `crates/fisher/tests/support/scripted_transcripts.rs`.
4. Runner checks to add, each shown failing once: parse `bestmove M` and
   `bestmove M ponder P`; require P exactly when variation 1 of the last
   finished depth has a second move and M is not `0000`, equal to it and
   legal after M by shakmaty; compare M alone in `compare_best_moves`.
5. Copies to show failing: one that sends the second move of variation 2
   (fails `multipv.uci`), one that sends a ponder move after depth 1 (fails
   `depths.uci`), one that drops it (fails `depths.uci` and
   `held-move.uci`).
6. Adapt `reported_best_move` in `crates/uci/tests/session_rules.rs` and
   the checker's pattern if the shape of `SearchReport::BestMove` changes
   (D112). See [Open points](#open-points).

### fisher-2ha.4: declare and accept the Ponder option

1. Move `ponder-option/handshake.uci` over
   `expectations/uci/multipv/handshake.uci`, and the other four
   `ponder-option/*.uci` into `expectations/uci/pondering/`; register them.
2. Runner check to add, shown failing once: play `unchanged-true` and
   `unchanged-false` in fresh processes and require the same responses
   apart from `nps` and `time`, as `compare_best_moves` compares two runs.
3. Copies to show failing: one without the option line (fails
   `handshake.uci` and `option-values.uci`); one where `Ponder` true
   changes a response (fails the comparison of the two `unchanged` runs);
   one that accepts a bad value silently (fails `option-values.uci`).
4. The checker already expects the `Ponder` line and the diagnostic; it
   changes nothing there.

### fisher-2ha.5: go ponder and ponderhit

1. Move `go-ponder/*.uci` except `ignored-commands.uci` into
   `expectations/uci/pondering/` and register them; move
   `go-ponder/ignored-commands.uci` over `expectations/uci/ignored-commands.uci`.
2. Replace the `go ponder` case of `expectations/uci/go-parameters.uci` with
   the lines of [`go-ponder/go-parameters-case.txt`](go-ponder/go-parameters-case.txt)
   below its marker, and add the header line it gives.
3. Declare the staged module with
   `#[path = "staged/pondering.rs"] mod pondering;` in
   `crates/uci/tests/threaded_session.rs`. Change nothing else in it or in
   the checker, apart from what the exports of D112 force.
4. Runner checks to add in `crates/fisher/tests/transcripts.rs`, each shown
   failing once: in `track_line`, a search under `go ponder` keeps fisher
   busy until `ponderhit` or `stop`, as `infinite` does until `stop`, so a
   `position` or `go` sent meanwhile is rejected and leaves the position
   known; a `ponderhit` ends that certainty unless the `go` also had
   `infinite`; and play `go-ponder/scores-go` and `scores-ponder` in fresh
   processes and require the same searched `info` and `bestmove` lines
   apart from `nps` and `time`.
5. Write the controlled schedules and the release measurement of
   [`schedules.md`](schedules.md) on the seam it describes.
6. Show every copy of [Planted faults](#planted-faults) failing.

Leave `README.md`, `bestmove-record.md`, `schedules.md`, `probes.txt` and
`second-moves.*` here, update the links in this README, and add a section to
[`expectations/README.md`](../README.md) for each activated part, as for the
other staged directories.

## Runs against fisher at cce5740

Made on 2026-11-29 and then removed. None supplied a value.

- **The sessions.** Copies of every staged `.uci` file, registered for a run
  of the current runner, all loaded. 18 of 22 failed where they should: at
  the first literal ponder move, the first `readyok` that today's session
  answers with `bestmove`, the `Ponder` option line, or the first
  `setoption name Ponder` diagnostic. The four that passed name no ponder
  move and send no `go ponder`: `no-ponder-move`, the two `unchanged`
  sessions and the `ignored-commands` successor. With the ` ponder P` part
  removed from their bestmove records, `ponder-move/*` and
  `go-ponder/ponderhit-ignored` passed whole: fisher's search agrees with
  the reference on every score, principal variation and node total there.
- **The fixtures.** With the runner of `cce5740`, the successor of
  `repeated-searched-info.json` failed only its two changed cases, and 6 of
  the 14 fixtures of `ponder-move.json` got the wrong verdict; the other 8
  were rejected for a reason other than the record (see
  [`bestmove-record.md`](bestmove-record.md#what-the-runner-must-show-failing)).
- **The staged module and the checker copies**: see
  [The session checker](#the-session-checker).

## What the staging does not pin

- **The diagnostic for a bad `Ponder` value** past `setoption rejected:
  Ponder `. The sessions match any `info string` that contains `Ponder`, as
  the MultiPV sessions match `MultiPV`.
- **The ponder move where moves tie**, which the record checks against
  fisher's own `info` line (D5, D106).
- **Node totals beyond the exact kinds**, as in `expectations/uci/`.
- **How soon `bestmove` follows a `ponderhit` that finds a limit reached.**
  The transcripts see only order; the 250 ms is the release measurement's.

## Open points

1. **`TRUE` and `False` as values of `Ponder`.** The specification says the
   value should not be case sensitive; Stockfish 19 refuses `TRUE`. The
   sessions and the checker follow the specification. D110 does not say;
   the owner may prefer Stockfish.
2. **Activation edits `expectations/`.** fisher-2ha.3, .4 and .5 each say
   `expectations/` is not theirs to change, yet activating these files
   moves them under `expectations/uci/` and edits `expectations/README.md`,
   as fisher-7vo will do for `searchmoves/`. The steps above are pure
   renames and given text.
3. **The export of D112 and the checker.** If fisher-2ha.3 changes the
   fields of `SearchReport::BestMove`, `reported_best_move` in the protected
   histories needs a one-line change, and the checker's pattern a change if
   the variant stops being a tuple. fisher-2ha.3 says the session checker is
   not its to change.
4. **The checker does not require the ponder move.** Its records of real
   searches name none today; once fisher-2ha.3 lands, requiring it is a
   one-line change in the checker that the owner may want with that slice.
5. **D49 while pondering.** The schedules read "no limit of time ends the
   search while pondering" (D112) as covering the decision of D49 not to
   start another depth.

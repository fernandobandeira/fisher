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
| [`../uci/pondering/depths.uci`](../uci/pondering/depths.uci) | The ponder move after depths 1 to 4, literal where the reference fixes it and none after depth 1. | fisher-2ha.3 |
| [`../uci/pondering/no-ponder-move.uci`](../uci/pondering/no-ponder-move.uci) | No ponder move after no finished depth (`go nodes 0`, `go depth 0`, an exhausted clock), after a best move that ends the game, and with `0000`. | fisher-2ha.3 |
| [`../uci/pondering/held-move.uci`](../uci/pondering/held-move.uci) | The move held under `go infinite` released with its ponder move. | fisher-2ha.3 |
| [`../uci/pondering/multipv.uci`](../uci/pondering/multipv.uci) | MultiPV 2 and 3: the ponder move comes from variation 1. | fisher-2ha.3 |
| [`../uci-runner/repeated-searched-info.json`](../uci-runner/repeated-searched-info.json) | The successor of the runner fixtures, with the two scripted `bestmove` lines that must now name `ponder e7e5`. | fisher-2ha.3 |
| [`../uci-runner/ponder-move.json`](../uci-runner/ponder-move.json) | 14 runner fixtures for the record, with their verdicts. | fisher-2ha.3 |
| [`uci/multipv/handshake.uci`](../uci/multipv/handshake.uci) | The active handshake declares `Hash`, `Ponder` and `MultiPV` in that order. fisher-a2q.1.2 moved `handshake-with-hash.uci` here. | fisher-2ha.4, fisher-a2q.1.2 |
| [`uci/pondering/option-values.uci`](../uci/pondering/option-values.uci) | `true` and `false`, the name and value in other cases, and bad values. | fisher-2ha.4 |
| [`uci/pondering/option-line-after-value.uci`](../uci/pondering/option-line-after-value.uci) | After setting `Ponder`, the handshake still names its default. fisher-a2q.1.2 moved `option-line-after-value-with-hash.uci` here. | fisher-2ha.4, fisher-a2q.1.2 |
| [`uci/pondering/during-search.uci`](../uci/pondering/during-search.uci) | `setoption name Ponder` during a search, rejected as MultiPV is. | fisher-2ha.4 |
| [`uci/pondering/unchanged-true.uci`](../uci/pondering/unchanged-true.uci) and [`uci/pondering/unchanged-false.uci`](../uci/pondering/unchanged-false.uci) | One session in two copies that differ only in the value set: the option changes no response. | fisher-2ha.4 |
| [`uci/pondering/limit-held.uci`](../uci/pondering/limit-held.uci) | Rule 2: a depth limit, a node limit, an expired `movetime` and an exhausted clock while pondering, each holding the move; `isready` answered meanwhile; `ponderhit` releasing it, once; `ponderhit` with the time passed while still deepening. | fisher-2ha.5 |
| [`uci/pondering/wrong-guess.uci`](../uci/pondering/wrong-guess.uci) | Rules 1, 3 and 8: `stop` during pondering, then `position` and `go` at once, as a GUI sends after a wrong guess. | fisher-2ha.5 |
| [`uci/pondering/terminal.uci`](../uci/pondering/terminal.uci) | Rule 2: `0000` held after `go ponder` on checkmate and stalemate, and through `ponderhit` under `go ponder infinite`. | fisher-2ha.5 |
| [`uci/pondering/infinite.uci`](../uci/pondering/infinite.uci) | Rule 11: `go ponder infinite`, then `ponderhit`, then `stop`. | fisher-2ha.5 |
| [`uci/pondering/ponderhit-ignored.uci`](../uci/pondering/ponderhit-ignored.uci) | Rule 12: `ponderhit` with no search, after a search, during `go infinite`, during `go depth 4`, and twice. | fisher-2ha.5 |
| [`uci/pondering/rejected.uci`](../uci/pondering/rejected.uci) | Rule 8: `position`, `go`, `go ponder` and `setoption` rejected during pondering. | fisher-2ha.5 |
| [`uci/pondering/quit-while-held.uci`](../uci/pondering/quit-while-held.uci), [`end-of-input-while-held.uci`](../uci/pondering/end-of-input-while-held.uci), [`quit-while-deepening.uci`](../uci/pondering/quit-while-deepening.uci), [`end-of-input-while-deepening.uci`](../uci/pondering/end-of-input-while-deepening.uci) | Rule 9 during pondering, with the move held and while still deepening. | fisher-2ha.5 |
| [`uci/pondering/scores-go.uci`](../uci/pondering/scores-go.uci) and [`scores-ponder.uci`](../uci/pondering/scores-ponder.uci) | Pondering changes no score: `go depth N` beside `go ponder depth N` then `ponderhit`. | fisher-2ha.5 |
| [`go-ponder/go-parameters-case.txt`](go-ponder/go-parameters-case.txt) | The successor of the `go ponder` case in `uci/go-parameters.uci`. | fisher-2ha.5 |
| [`uci/ignored-commands.uci`](../uci/ignored-commands.uci) | The successor of `uci/ignored-commands.uci`: the same session, with `ponderhit` ignored by rule 12. | fisher-2ha.5 |
| [`schedules.md`](schedules.md) | Rule 11's time counted from the `go`: controlled schedules, and what the test seam must offer. Its last section is the clock case for `Ponder` true. | fisher-2ha.5, fisher-2ha.4 |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for 36 sessions, one fresh process each. | all |
| [`second-moves.py`](second-moves.py) and [`second-moves.txt`](second-moves.txt) | Every second move of every principal variation, from the plain minimax of `../searchmoves/reference.py`. | all |

The session checker is extended in place, with two verdicts staged behind
flags, and its real-session tests are staged in code; see
[The session checker](#the-session-checker).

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
| `go ponder` on a position with no legal move | `info depth 0 ...` and `bestmove (none)` at once | The depth-0 line at once, `0000` held until `ponderhit` or `stop` (`../uci/pondering/terminal.uci`) | D107, rule 2 |
| The ponder move after depth 1 | Taken from its table: `bestmove c5b5 ponder b6b5` | None (`../uci/pondering/depths.uci`) | D106 |
| `setoption name Ponder value maybe` | Nothing | An `info string` naming `Ponder` (`../uci/pondering/option-values.uci`) | D110 |
| `setoption name Ponder value TRUE` | Refused silently | Accepted as true | The specification, `setoption` |
| `setoption` during a search | Waits for the search to end, so under `go infinite` it read nothing more, not even `stop` | Rejected with `setoption rejected: waiting for stop` | D46 |
| `position` and `go` during pondering | Waits for the search to end, so under `go ponder` it read nothing more | Rejected with one `info string` each (`../uci/pondering/rejected.uci`) | Rule 8, D23 |
| `go nodes 0` | No node limit | The first legal move at once, no ponder move | D20 |
| Time for the move with `Ponder` true | A quarter more | Unchanged ([`schedules.md`](schedules.md#the-ponder-option-and-the-clock-fisher-2ha4)) | D110 |

The value `TRUE` follows the specification, which speaks to it, as
[`../searchmoves/`](../searchmoves/README.md) follows the specification
where Stockfish differs (decision 1 on fisher-2ha; see
[Decided after staging](#decided-after-staging)).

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
capture, for `../uci/pondering/wrong-guess.uci`.

The table above records the earlier search that stopped at the horizon.
The active [pondering transcripts](../uci/pondering/) use the
[restaged quiescence values](../past-the-horizon/README.md#restaged-sessions-fisher-esh3).
In the old promotion position, the depth-one best variation changes to
`c5b5` at cp 600 and can continue past the horizon. Where a session needs
the queen promotion itself to be the best move, it uses the restaged
promotion position.

## Coverage

Each rule and each claim of fisher-2ha, and what would catch it broken.

| Rule or claim | Sessions | Checker | Schedules |
|---|---|---|---|
| Rule 2 as amended: no `bestmove` after `go ponder` before `ponderhit` or `stop`, whatever the limit, and with no legal move | `../uci/pondering/limit-held`, `terminal`, `go-ponder/go-parameters-case.txt`, `scores-ponder`, `quit-*`, `end-of-input-*` | Rule 2 (`rule_2_go_ponder_holds_its_move`; the model's `PonderLimitReleases`); staged `holds_the_move_when_a_limit_is_reached_while_pondering`, `a_position_with_no_legal_move_holds_0000_while_pondering` and the four-step sequences | The depth-limit schedule |
| Rule 11: `ponderhit` makes the search its `go`'s, counted from the `go`; at once if a limit holds; held under `infinite` | `../uci/pondering/limit-held` (expired `movetime` and clock), `infinite`, `terminal`, `scores-ponder` | Rule 11 (`rule_11_ponderhit_makes_the_search_its_go`, `ponderhit_does_not_cut_a_finite_search_short`; the model's `PonderhitReleasesPonderInfinite`); staged `ponderhit_leaves_go_ponder_infinite_held_until_stop`, `ponderhit_during_a_finite_ponder_search_does_not_cut_it_short` | All seven, and the release measurement for 250 ms |
| Rule 12: `ponderhit` when not pondering is ignored | `../uci/pondering/ponderhit-ignored`, `../uci/ignored-commands.uci`, `limit-held` (twice) | Rule 12 (`rule_12_ponderhit_without_pondering_changes_nothing`, `ponderhit_does_not_cut_a_finite_search_short`; the model's `PonderhitReleasesInfinite` and `IdlePonderhitRepeats`); staged `ponderhit_during_go_infinite_changes_nothing`, `ponderhit_during_a_finite_real_search_does_not_interrupt_it` | |
| Rules 1, 3, 8 and 9 during pondering | `../uci/pondering/wrong-guess`, `rejected`, `quit-*`, `end-of-input-*` | `rules_1_3_8_and_9_apply_to_pondering`; staged `stop_during_pondering_...`, `position_go_and_setoption_are_rejected_...`, `quit_and_end_of_input_...` | |
| Every `bestmove` names the ponder move exactly when variation 1 of the last finished depth has a second move, and it is that move | `../uci/pondering/*`, and every active session through the record | `a_ponder_move_is_the_second_move_of_variation_one`: a ponder move sent must be legal and right now; from fisher-2ha.3 on (`PONDER_MOVE_REQUIRED`) one must be sent | |
| fisher declares `Ponder`, and setting it changes nothing | `../uci/multipv/handshake.uci`, the option sessions of `../uci/pondering/` (`option-values`, `option-line-after-value`, `during-search`, `unchanged-*`); fisher-a2q.1.2 moved the two `-with-hash` files over `handshake` and `option-line-after-value` | `the_ponder_option_is_declared_and_its_values_read` and `the_real_reply_to_uci_agrees_with_the_session_checker`, with the staged verdicts from fisher-2ha.4 on (`PONDER_OPTION_DECLARED`); `ponder_changes_no_request_and_no_reply` (`staged/ponder_invariance.rs`) over 40 command sequences | The clock case for `Ponder` true, staged as `staged/ponder_option.rs` |
| A `stop` during pondering gets one `bestmove`, and the `position` and `go` that follow are accepted | `../uci/pondering/wrong-guess` | `rules_1_3_8_and_9_apply_to_pondering`; staged `stop_during_pondering_...` | |
| `ponderhit` when not pondering is ignored | as rule 12 | as rule 12 | |
| No order of commands and reports releases a move early or twice | | The model with `go ponder`, `go ponder infinite` and `ponderhit` (`model_records_with_pondering_obey_session_rules`); staged `checks_every_sequence_with_pondering_up_to_four_steps` | |
| Pondering changes no score | `../uci/pondering/scores-go` and `scores-ponder`, compared by a runner check fisher-2ha.5 adds | | |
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
- A `go`'s depth limit is its last valid `depth`, and a depth above 255
  asks for the depth cap of 255 plies (D23 on fisher-r6y), so
  `go ponder depth 256` ends at depth 255. With no valid depth it is the
  default depth of 4 when nothing else can end the search (D28: no valid
  `nodes` or `movetime`, no clock of the side to move, no `infinite`), so
  plain `go ponder` searches to depth 4; with such a limit and no depth it
  is the cap of 255. A zero depth or node limit permits no searched depth
  (deepening's `search`), while pondering too: a finished depth under
  `depth 0` or `nodes 0` breaks rule 3.
- While pondering no limit of time ends the search (D112). Before
  `ponderhit`, `stop` or exit, a search on a position with a legal move
  reports `BestMove` only at its depth limit or under a valid `nodes`;
  ending sooner breaks rule 11. So under `go depth 5 btime 0 ponder` or
  `go movetime 0 ponder` the search ends after `ponderhit`, at once,
  because the time counted from the `go` has passed; it cannot end before.
  A depth or node limit reached while pondering ends the work and the move
  is held (`go depth 0 ponder`, `go nodes 0 ponder`, `go ponder` after
  depth 4). The hand-written histories, the model and the staged
  real-session tests whose scripted search may report `BestMove` at any
  depth therefore send `go nodes 1 ponder` (and `go nodes 1`,
  `go nodes 1 ponder infinite`): a node limit is the one limit that can
  end a search at any point while pondering.
- After a `ponderhit`, a `go` (with or without `ponder`) with no other
  limit that can end the search sooner still ends at its depth limit: a
  `bestmove` released after a shallower last depth, with no `stop` or exit
  before it, breaks rule 11 under `go ponder` and rule 12 under `go`. The checker
  reads the tokens of a `go` in order: a parameter's value is the token
  after it ("depth <x>", UCI, go), and a token that is not a valid value is
  no value and is read in its own right, as `uci/go-infinite.uci` stages
  for `go depth infinite` (fisher-5sg). So `go depth ponder 256` ponders
  with no depth and its 256 is a stray word: the checker holds that search
  to the default depth of 4. An unknown word or an invalid value is ignored (UCI: "If the
  engine or the GUI receives an unknown command or token it should just
  ignore it"), and of two valid values for one parameter the later counts,
  as Stockfish 19 reads them (`go depth 3 depth 1` finished depth 1 alone,
  probe of 2026-11-29). The limits that can end the search before its depth
  are a valid `nodes` or `movetime` and the clock of the side to move,
  which the checker knows from the accepted position (D7, D23, D51; a
  clock below zero is read as zero and still limits). An increment or
  `movestogo` alone sets no time, nor does the other side's clock (D50,
  D51). `searchmoves` takes the moves after it and ends at the first word
  that is not one; with no legal listed move every legal move is searched,
  so it never ends a search early (`expectations/searchmoves/`). `mate` is
  ignored at this revision (D7) and ends nothing; see
  [fisher-6fu](#when-fisher-6fu-lands-go-mate). Where a real limit can end
  the search, the checker cannot see the fault (the staged real-session
  tests with `movetime` and a clock do), and a plain `go` with no
  `ponderhit` is judged as before.
  - **Note of 2026-12-14.** The sentence on `mate` above records the
    staging of 2026-11-29, before fisher obeyed `mate`. It no longer
    describes the checker. A positive `mate` is now a limit. With no
    `depth` it lifts the default depth of 4 to the cap of 255. Under
    `mate N` it explains an end before the depth limit only when variation
    1 of the last finished depth scores a mate of either sign at most N
    moves away. The rule as merged is in the module comment and
    `short_of_its_depth` in
    [`session_rules.rs`](../../crates/uci/tests/support/session_rules.rs).
    [Pull request #328](https://github.com/fernandobandeira/fisher/pull/328)
    is what fisher-6fu landed. D188 on fisher-r6y, landed for fisher-zqae in
    [pull request #331](https://github.com/fernandobandeira/fisher/pull/331),
    sets the mate an early end must show.
- A `bestmove` may name a ponder move, which must be legal after the move
  (rule 5) and be the second move of variation 1 of the last finished
  depth (rule 3).
- The response to `uci` may carry `option name Hash type spin default 16
  min 1 max 33554432` before the other options, as Stockfish 19 orders
  them, because fisher-a2q.1 declares it (D100 of the Hash decisions,
  staged in pull request #189). Either slice may land first.

Two verdicts are staged behind constants at the top of the checker, each
turned on by a one-line change in the slice that makes it true:

| Constant | Today | Set to `true` by | Then |
|---|---|---|---|
| `PONDER_MOVE_REQUIRED` | A `bestmove` without a ponder move is accepted: fisher names none. | fisher-2ha.3 (decision 4 on fisher-2ha) | A `bestmove` must name the ponder move whenever variation 1 of the last finished depth has a second move. The history in `a_ponder_move_is_the_second_move_of_variation_one` switches from accepting `bestmove h8g8` after `pv h8g8 h6g7` to rejecting it. |
| `PONDER_OPTION_DECLARED` | The response to `uci` is today's (no `Ponder`), and `setoption name Ponder` gets no response, idle or busy: fisher ignores the name. | fisher-2ha.4 | The response to `uci` declares `Ponder` before `MultiPV`; `setoption name Ponder` takes `true` or `false` in any case, a diagnostic starting `setoption rejected: Ponder ` for any other value, and the busy rejection during a search (D110, D46). The histories switch to the staged verdicts. |

What turning each on does today, at the head of this pull request:
`PONDER_OPTION_DECLARED` fails one test,
`the_real_reply_to_uci_agrees_with_the_session_checker`, because today's
fisher does not declare `Ponder`. `PONDER_MOVE_REQUIRED` fails 14 tests of
`threaded_session.rs`, each with "bestmove omitted the second move of the
last finished depth's variation 1": today's fisher is the copy that drops
the ponder move. Every history passes with either constant on.

Everything else is live now. The only records with pondering commands that
the checker reads today are hand-written histories and
`the_real_reply_to_uci_agrees_with_the_session_checker`, which runs
`uci::run_session` on `uci`, `setoption name Ponder value true`,
`setoption name Ponder value maybe`, `isready` and `quit`, and checks the
reply the session writes. Its histories in
[`crates/uci/tests/session_rules.rs`](../../crates/uci/tests/session_rules.rs)
gained eight tests, and its model a second alphabet with `go ponder`,
`go ponder infinite` and `ponderhit` (sent as `go nodes 1 ponder` and
`go nodes 1 ponder infinite` since the fifth review) and four faulty
engines, each of which emits a record the checker rejects. Each new part was shown failing once,
on 2026-11-29:

| Copy of the checker, or the checker before the change | Failed |
|---|---|
| No rule 2 for `go ponder` (at `cce5740`) | `rule_2_go_ponder_holds_its_move` and the pondering model (`PonderLimitReleases` accepted) |
| `ponderhit` never ends pondering (at `cce5740`) | 5 tests, among them the pondering model |
| The ponder move not compared with variation 1 (at `cce5740`) | `a_ponder_move_is_the_second_move_of_variation_one` |
| `uci` response without `Ponder`, with `Ponder` expected (at `cce5740`) | `rule_10_responses_are_whole_lines` |
| The checker of `5aaadc0`, before the depth check | `ponderhit_does_not_cut_a_finite_search_short`: the record `go ponder depth 4`, depth 1, `ponderhit`, `BestMove`, its `info`, `bestmove h8g8` was accepted |
| The checker of `5aaadc0`, which required `Ponder` | `the_real_reply_to_uci_agrees_with_the_session_checker`: rule 10 at event 8, today's `MultiPV` line |
| `PONDER_MOVE_REQUIRED` on | The 14 tests above, on today's fisher |
| The checker of `1f07204`, which let any other word lift the depth | `ponderhit_is_judged_by_the_limits_that_can_end_a_search`: 12 records with depth 1, `ponderhit`, `bestmove h8g8` on a `go` with depth 5 and no real limit were accepted (see [After the fourth review](#after-the-fourth-review)) |
| The checker of `72fb50a`, with time ending pondering, no default depth and zero limits unchecked | `pondering_ends_only_at_a_depth_or_node_limit` (6 records accepted), `a_go_with_no_depth_searches_to_the_default_depth_of_four` (16) and `a_zero_depth_or_node_limit_permits_no_searched_depth` (7); see [After the fifth review](#after-the-fifth-review) |

The checker of this revision accepts the reply of the debug binary built
from it, captured from `target/debug/fisher` for the same five commands.

What runs the checker over the real session with pondering is staged in
[`crates/uci/tests/staged/pondering.rs`](../../crates/uci/tests/staged/pondering.rs),
as fisher-cba.2 staged its checks: nothing declares the module, so
`scripts/check` stays green. It now holds eleven tests and every sequence of up
to four steps over an alphabet of 11 (16,105 sessions; the existing
11,111-session test took 3.1 s in debug). Declared for a trial run at
`cce5740`, it compiled and five of its nine tests failed, each on the first
`bestmove` that today's session sends at once after `go ponder`; the
sequence test failed with "rule 2 at event 3: go ponder released its move
before ponderhit, stop or exit". Today's session is therefore the planted
copy of D108. Declared again after the first review, the same five
failed, and the new `ponderhit_during_a_finite_ponder_search_does_not_cut_it_short`
passed. Declared after the second review, the same five failed and the
other seven passed, the two new tests with `movetime` and a clock among
them. Declared after the fifth review, with its scripted go commands
carrying `nodes 1`, the same five failed in the same way (the sequence
test with "go ponder released its move", rule 2 at event 3 or 4 as the
threads run, now on `go nodes 1 ponder`) and the other seven passed, as
they did at `72fb50a`. The clock case for `Ponder` true is staged the same way, in
[`crates/uci/tests/staged/ponder_option.rs`](../../crates/uci/tests/staged/ponder_option.rs),
for fisher-2ha.4; see [`schedules.md`](schedules.md#the-ponder-option-and-the-clock-fisher-2ha4).
After the review of pull request #198 the alphabet gained `go ponder depth 0`
and `go ponder nodes 0`, whose scripted search reports no finished depth:
13 steps and 30,941 sessions (7.4 s in debug), and the module gained the
real-session cases of [Planted faults](#planted-faults) marked "after #198
review".

The histories build every `BestMove` report through one function,
`reported_best_move`, and the checker matches `SearchReport::BestMove(best_move, ..)`,
so the export change of D112 touches one line of the protected histories.

## Planted faults

fisher-2ha.5 shows each of these failing a staged session and the checker
(D108). If one passes both, it stops and reports: that is the new trigger of
the TLA+ row in [`docs/guardrails/deferred.md`](../../docs/guardrails/deferred.md).
That trigger was met on 2026-11-29 in the review of pull request #198: a
copy that sends the search pondering only for a nonzero depth released
`bestmove b1a3` at once after `go ponder depth 0` and passed both, because
every real-session history used `go nodes 1 ponder` and none delivered the
worker's fallback move before `ponderhit`. The cases added in response are
the rows marked "after #198 review" below; the decision on the guardrail is
fisher-8sw.

| Copy | Fails |
|---|---|
| Releases the move when a limit is reached while pondering (D108) | `../uci/pondering/limit-held.uci` at the first `readyok`; staged `holds_the_move_...` and the sequences (rule 2) |
| `ponderhit` releases a move held under `go infinite` | `../uci/pondering/ponderhit-ignored.uci`; `rule_12_...` and the model (rule 12) |
| `ponderhit` releases a move held under `go ponder infinite` | `../uci/pondering/infinite.uci`, `terminal.uci`; staged `ponderhit_leaves_go_ponder_infinite_held_until_stop` (rule 11) |
| `ponderhit` acts as `stop`: it sets the interrupt of a finite ponder search before its limit | Staged `ponderhit_during_a_finite_ponder_search_does_not_cut_it_short` (`go ponder depth 3`, held after depth 1; the copy sends `bestmove h8g8` where `info depth 2` is due); the checker's rule 11 (`ponderhit_does_not_cut_a_finite_search_short`, at depth 4 and at the cap: `go ponder depth 256` ends at depth 255; `ponderhit_is_judged_by_the_limits_that_can_end_a_search`, at depth 5 beside words that end nothing). No session: a transcript cannot hold a search before its limit, and every staged `ponderhit` under `go ponder` arrives after a limit was reached, after the time passed, or under `infinite` |
| `ponderhit` acts as `stop` only when the `go` has a time limit (`movetime` or a clock) | Staged `ponderhit_during_a_ponder_search_with_movetime_does_not_cut_it_short` (`go ponder movetime 60000`) and `..._on_the_clock_...` (`go ponder wtime 600000 btime 600000`): held after depth 1, then `ponderhit`, `isready` and `readyok`; the copy has set the interrupt (and, read on, sends `bestmove h8g8` where `info depth 2` is due). Not the checker: under a time limit it cannot tell that release from expiry. This copy passes the depth case above |
| `ponderhit` with no pondering interrupts a finite search | Staged `ponderhit_during_a_finite_real_search_does_not_interrupt_it`, which holds `go depth 2` before it starts and requires both depths after `ponderhit`; the checker's rule 12 (`ponderhit_does_not_cut_a_finite_search_short`). `../uci/pondering/ponderhit-ignored.uci` sends `ponderhit` during `go depth 4` on a position with one legal move, but that search most likely finishes before the `ponderhit` arrives, so the session does not catch this copy |
| `ponderhit` restarts the time for the move | The first, second, fifth and seventh schedules |
| `ponderhit` restarts the count of nodes | The sixth schedule (`go ponder nodes 30`: the copy enters node 31) |
| Applies a time limit while pondering | `../uci/pondering/limit-held.uci` (`go ponder movetime 1 depth 2` loses its depths) |
| Answers `bestmove 0000` at once after `go ponder` on a position with no legal move, as Stockfish 19 does | `../uci/pondering/terminal.uci`; staged `a_position_with_no_legal_move_holds_0000_while_pondering` |
| With `Ponder` true: a quarter added to `wtime` only when the `go` has `winc` (fisher-2ha.4) | `ponder_changes_no_request_and_no_reply` (`go wtime 60000 btime 50000 winc 1000 binc 2000`: the search receives `wtime` 75 s). Passes `staged/ponder_option.rs` |
| With `Ponder` true: a quarter added to `btime` (fisher-2ha.4) | The same check (`go wtime 60000 btime 60000`: `btime` 75 s). Passes `staged/ponder_option.rs` |
| With `Ponder` true: a quarter added to `movetime` (fisher-2ha.4) | The same check (`go movetime 1000`: 1.25 s). Passes `staged/ponder_option.rs` |
| With `Ponder` true: a quarter added to `wtime` only when the `go` has `movestogo` (fisher-2ha.4) | The same check (`go wtime 60000 btime 60000 movestogo 20`). Passes `staged/ponder_option.rs` |
| With `Ponder` true: one node more under `nodes` (fisher-2ha.4) | The same check (`go nodes 1000`: 1001). Passes `staged/ponder_option.rs` |
| With `Ponder` true: a quarter added to `wtime` only after `ucinewgame` (fisher-2ha.4) | The same check (the first case with `ucinewgame`). Passes `staged/ponder_option.rs` |
| With `Ponder` true: MultiPV 2 after `ucinewgame` (fisher-2ha.4) | The same check (`requested_variations` 2 where 1 was set). Passes `staged/ponder_option.rs` |
| With `Ponder` true: a quarter added to `wtime` always (fisher-2ha.4) | The same check, and both tests of `staged/ponder_option.rs` |
| With `Ponder` true: the search's start moved 250 ms later (fisher-2ha.4) | The same check (`started` no longer between sending the `go` and the search receiving it), and `ponder_true_adds_no_time_at_the_deadline` |
| With `Ponder` true: the interrupt set before the request is sent when a finite `go` has `winc` (fisher-2ha.4) | The same check (`go wtime 60000 btime 50000 winc 1000 binc 2000`: the search receives the request interrupted, and the session sends `bestmove b1a3` where `info depth 1` and `bestmove b1a3 ponder a7a6` are due). The real binary answers `go depth 3 wtime 60000 btime 50000 winc 1000 binc 2000` at once with `bestmove b1a3` and no finished depth. Passes `staged/ponder_option.rs` |
| With `Ponder` true: the interrupt set before the request is sent under `go ponder` with `nodes` (fisher-2ha.4) | The same check (`go ponder nodes 1000`, a held search: received interrupted, and the session sends `bestmove b1a3` before `stop`, with no finished depth). Passes `staged/ponder_option.rs` |
| Sends the search pondering only for a nonzero depth (after #198 review; met D108's trigger) | Staged `a_zero_depth_or_node_limit_holds_the_fallback_move_while_pondering` (`go ponder depth 0` on position A: `bestmove h8g8` where `readyok` is due) and `checks_every_sequence_with_pondering_up_to_four_steps` with `go ponder depth 0` in its alphabet ("rule 2 at event 4: go ponder released its move before ponderhit, stop or exit", `bestmove b1a3` from the starting position) |
| Sends the search pondering only for a nonzero node limit (after #198 review) | The same two tests (`go ponder nodes 0`; the sequences at event 3) |
| Sends the search pondering only for a nonzero `movetime` (after #198 review) | Staged `a_zero_time_limit_holds_the_move_while_pondering` (`go ponder movetime 0`: the worker's fallback move first and `bestmove h8g8` where `readyok` is due). Not the sequences: their scripted search reads no limit |
| Sends the search pondering only when the side to move's clock is nonzero (after #198 review) | The same test (`go ponder wtime 60000 btime 0`, Black to move) |
| Checks the node limit only between depths while pondering (after #198 review) | Staged `a_node_limit_inside_a_depth_ends_the_search_while_pondering` (`go ponder nodes 30` from the starting position: the worker reports depth 2 at 79 nodes where `BestMove` is due after node 30) and deepening's `node_limit_inside_a_depth_ends_the_work_while_pondering` (5 reports where 2 are due). Every other test passed it |
| `ponderhit` clears pondering only for a finite search (after #198 review) | Staged `ponderhit_ends_pondering_under_infinite` (`go ponder infinite movetime 1`: the field still set after `ponderhit` and `readyok`). Every other test passed it; on the real search the copy reports more depths past the expired `movetime` until `stop` |
| After `ponderhit`, reads the clock only at the interval's next reading, not at the first node (after #198 review; the `was_pondering` clause removed) | Deepening's `ponderhit_reads_the_clock_at_the_next_node_between_readings`, which reads the clock every 4 nodes (23 nodes where 21 are due). Every other schedule reads the clock at every node and passed it |
| With `Ponder` true: `go infinite` sent pondering (after #198 review) | `ponder_changes_no_request_and_no_reply` (`go infinite`, `stop`: `pondering_at_receipt` true where false is due). With that field left out of the comparison the check passes this copy: the replies do not change. A copy that sends every `go` pondering when `Ponder` is true fails the same check without the field, because the session then holds a finite move and the check times out |

The copies fisher-2ha.3 and fisher-2ha.4 must show failing are in their
tickets, and [Activation](#activation) names the session that catches each.
The reviewers of pull request #195 planted the first seven rows marked
fisher-2ha.4, and each passed every test then. The stager of that pull
request added `staged/ponder_invariance.rs` and showed all nine rows
failing it. A later review planted the tenth, which passed that check
because it did not compare the interrupt; the check now records the
interrupt's value when the search receives each request, and fails the
tenth and eleventh rows.

## Activation

Activation is complete as of `5a38695`: fisher-2ha.3, fisher-2ha.4 and
fisher-2ha.5 had moved their files by `826f12a`, and fisher-a2q.1.2
activated the two `-with-hash` files as [The Hash option](#the-hash-option)
says. The rest of this README names each moved file by its current path.
The steps below are kept as they were run, so they name the staging paths
the files were moved from. What stays here is
`go-ponder/go-parameters-case.txt`, whose lines step 2 of fisher-2ha.5
copied into `../uci/go-parameters.uci`.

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
   (D112; decision 3 on fisher-2ha).
7. In the same commit as the code, set `PONDER_MOVE_REQUIRED` to `true` in
   `crates/uci/tests/support/session_rules.rs` (decision 4 on fisher-2ha),
   with `Guard-Change:`. That one line swaps in the staged successor
   verdict of `a_ponder_move_is_the_second_move_of_variation_one`, which
   then rejects `bestmove h8g8` after `pv h8g8 h6g7`, and makes the checker
   require the ponder move wherever the runner does. At this revision it
   fails 14 tests of `threaded_session.rs` on today's fisher; with the
   ponder move sent, and the scripted searches there reporting it through
   the export of D112, they pass. Change nothing else in the checker.
8. If `staged/ponder_invariance.rs` is declared, change its `best_move`
   to report the ponder move as the export of D112 does; the function's
   comment gives the line. Nothing else in it changes.

### fisher-2ha.4: declare and accept the Ponder option

1. Look at `expectations/uci/multipv/handshake.uci`. The `Hash` option of
   fisher-a2q.1.2 (staged in pull request #189) may have landed first;
   Stockfish 19 sends `Hash` before `Ponder` and `MultiPV`, so the files
   differ only in that line.
   - **It has no `Hash` line.** Move `ponder-option/handshake.uci` over
     it, and `ponder-option/option-line-after-value.uci` into
     `expectations/uci/pondering/`. Leave the two `-with-hash` files here
     for fisher-a2q.1.2 (see [The Hash option](#the-hash-option)).
   - **It has the `Hash` line.** Move
     `ponder-option/handshake-with-hash.uci` over it, and
     `ponder-option/option-line-after-value-with-hash.uci` to
     `expectations/uci/pondering/option-line-after-value.uci`. Leave the
     two files without `Hash` here; nothing reads them.

   The response to `uci` that each pair expects, after the `id` lines:

   ```text
   # Hash not yet declared          # Hash already declared
                                    option name Hash type spin default 16 min 1 max 33554432
   option name Ponder type check default false
   option name MultiPV type spin default 1 min 1 max 255
   uciok
   ```

2. Move `option-values.uci`, `during-search.uci`, `unchanged-true.uci` and
   `unchanged-false.uci` into `expectations/uci/pondering/`. Register every
   moved session in `register_transcripts!`; `handshake` keeps its name.
3. In the same commit as the code, set `PONDER_OPTION_DECLARED` to `true`
   in `crates/uci/tests/support/session_rules.rs`, with `Guard-Change:`.
   That one line swaps in the staged verdicts of
   `the_ponder_option_is_declared_and_its_values_read` and the `Ponder`
   line of `rule_10_responses_are_whole_lines`, and
   `the_real_reply_to_uci_agrees_with_the_session_checker` then requires
   the new reply. With the option declared and the constant left `false`,
   that test fails; with the constant set and the option not declared, it
   fails too. Change nothing else in the checker.
4. Declare `#[path = "staged/ponder_option.rs"] mod ponder_option;` in
   `crates/uci/tests/threaded_session.rs`: the clock case of
   [`schedules.md`](schedules.md#the-ponder-option-and-the-clock-fisher-2ha4).
   Declare `#[path = "staged/ponder_invariance.rs"] mod ponder_invariance;`
   beside it: a session with `Ponder` true, false or `TRUE` hands the
   search the same requests and sends the same replies as one with no
   setting, over a table of command sequences (D110). The stager of pull
   request #195 declared it there, after review.
5. Runner check to add, shown failing once: play `unchanged-true` and
   `unchanged-false` in fresh processes and require the same responses
   apart from `nps` and `time`, as `compare_best_moves` compares two runs.
6. Copies to show failing: one without the option line (fails
   `handshake.uci`, `option-line-after-value.uci`, `option-values.uci` and
   the real-reply test); one where `Ponder` true changes a response (fails
   the comparison of the two `unchanged` runs); one that adds a quarter to
   the time for the move when `Ponder` is true (fails
   `ponder_true_adds_no_time_at_the_deadline`, and
   `ponder_true_hands_the_search_the_clock_as_sent` if the quarter is added
   in `uci`); one that accepts a bad value silently (fails
   `option-values.uci`); and the rows marked fisher-2ha.4 in
   [Planted faults](#planted-faults) (each fails
   `ponder_changes_no_request_and_no_reply`).

#### The Hash option

If fisher-2ha.4 lands first, `expectations/uci/multipv/handshake.uci`
declares `Ponder` and not `Hash`. The successor that fisher-a2q.1.2 must
then move over it is `ponder-option/handshake-with-hash.uci`, not
`expectations/hash/handshake.uci` as staged in pull request #189, which
has no `Ponder` line and would fail a correct fisher; and
`ponder-option/option-line-after-value-with-hash.uci` replaces
`expectations/uci/pondering/option-line-after-value.uci`. Both are pure
renames. The session checker needs no change for `Hash` in either order.
fisher-2ha.4 landed first, and fisher-a2q.1.2 made both moves in `5a38695`.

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
   the checker, apart from what the exports of D112 force. Its
   `ponderhit_during_a_finite_ponder_search_does_not_cut_it_short` and its
   two siblings with `movetime` and a clock are the only staged checks that
   hold a ponder search before its limit.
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
6. Show every copy of [Planted faults](#planted-faults) failing, the rows
   marked fisher-2ha.4 included: `ponder_changes_no_request_and_no_reply`
   must still catch them once `go ponder` holds its move. Its scripted
   search holds every `go ponder` until the session interrupts it, and
   every case ends one with `stop`; add a case for each new path through
   the session.
7. The unit test `ignored_commands_consume_the_rest_of_the_line` in
   `crates/uci/src/command/tests/commands.rs`, which no guard protects,
   expects `ponderhit quit` to parse as `Input::Ignored`. Parsing
   `ponderhit` changes that case. Its successor keeps the test's purpose:
   a `quit` on the same line as `ponderhit` is never executed. The
   protected `readiness_after_an_unknown_prefix` in
   `crates/uci/tests/session_rules.rs` needs no successor: rule 12 keeps
   an idle `ponderhit isready` silent.

### When fisher-6fu lands (go mate)

> **Note of 2026-12-14.** This section records what the staging of
> 2026-11-29 asked of fisher-6fu. It is kept as written and no longer
> describes the checker.
>
> [Pull request #328](https://github.com/fernandobandeira/fisher/pull/328)
> landed fisher-6fu. `mate` moved to the limits in `go_parameters`, a
> positive value with no `depth` lifts the default depth of 4 to the cap
> of 255, and the `go depth 5 mate 2 ponder` case went from rejected to
> accepted.
>
> The checker differs from the text below in two ways. `mate` does not
> count as `nodes` does: a valid `nodes` may end a search at any point,
> and a positive `mate` never before a depth has finished. And D188 on
> fisher-r6y, landed for fisher-zqae in
> [pull request #331](https://github.com/fernandobandeira/fisher/pull/331),
> accepts an end before the depth limit only when variation 1 of the last
> finished depth scores a mate of either sign at most N moves away. So a
> `go depth 5 mate 2 ponder` record that ends after a centipawn score is
> rejected again.
>
> The rule as merged is in the module comment and `short_of_its_depth` in
> [`session_rules.rs`](../../crates/uci/tests/support/session_rules.rs).

The checker reads `mate` as a limit that ends nothing, because fisher
ignores it at this revision (D7). fisher-6fu makes fisher stop at the first
finished depth that finds a mate within N moves, which can end a search
before its depth. In the same commit fisher-6fu must move `mate` in
`go_parameters` (in `crates/uci/tests/support/session_rules.rs`, a
protected path, so with `Guard-Change:`) from the words whose value is read
and dropped to the limits that can end the search early, counting a valid
value above 0 (its N = 0 is treated as absent). A mate found ends a search
at a finished depth whether or not it is pondering, so `mate` counts as
`nodes` does (`Limits::nodes`), not as a time limit; whether a `mate` with no
`depth` keeps the default depth of 4 (D28) or the cap of 255 is fisher-6fu's
to decide and to write into `go_parameters`. Turn the
`go depth 5 mate 2 ponder` case of
`ponderhit_is_judged_by_the_limits_that_can_end_a_search` from rejected to
accepted. Until then the checker would reject a correct fisher that stops
at a mate before its depth after a `ponderhit`. fisher-7vo, which makes
fisher obey `searchmoves`, needs no change here: a list never ends a search
early.

Leave `README.md`, `bestmove-record.md`, `schedules.md`, `probes.txt` and
`second-moves.*` here, update the links in this README, and add a section to
[`expectations/README.md`](../README.md) for each activated part, as for the
other staged directories.

## Runs against fisher

### At `cce5740`

Made on 2026-11-29 and then removed. None supplied a value.

- **The sessions.** Copies of every staged `.uci` file, registered for a run
  of the current runner, all loaded. 18 of 22 failed where they should: at
  the first literal ponder move, the first `readyok` that today's session
  answers with `bestmove`, the `Ponder` option line, or the first
  `setoption name Ponder` diagnostic. The four that passed name no ponder
  move and send no `go ponder`: `no-ponder-move`, the two `unchanged`
  sessions and the `ignored-commands` successor. With the ` ponder P` part
  removed from their bestmove records, `../uci/pondering/*` and
  `../uci/pondering/ponderhit-ignored` passed whole: fisher's search agrees with
  the reference on every score, principal variation and node total there.
- **The fixtures.** With the runner of `cce5740`, the successor of
  `repeated-searched-info.json` failed only its two changed cases, and 6 of
  the 14 fixtures of `../uci-runner/ponder-move.json` got the wrong verdict; the other 8
  were rejected for a reason other than the record (see
  [`bestmove-record.md`](bestmove-record.md#what-the-runner-must-show-failing)).
- **The staged module and the checker copies**: see
  [The session checker](#the-session-checker).

### After review, at `5aaadc0` and this revision

Made on 2026-11-29 and then removed. None supplied a value.

- **The `uci` sessions.** `handshake.uci`, `handshake-with-hash.uci`,
  `option-values.uci` and both `option-line-after-value` sessions,
  registered for a run of the current runner, all loaded and all failed
  where they should: at the `Ponder` line, at the `Hash` line, or at the
  first `{message:Ponder}`.
- **The binary.** `target/debug/fisher` answered `uci`,
  `setoption name Ponder value true`, `setoption name Ponder value maybe`,
  `isready` and `quit` with `id name fisher 0.1.0`, `id author Fernando
  Bandeira`, the `MultiPV` line, `uciok` and `readyok`, and nothing for
  either `setoption`. The checker of `5aaadc0` rejected that reply at the
  `MultiPV` line; the checker of this revision accepts it.
- **`ponderhit` acting as `stop`.** On a copy of `uci` that sets the
  interrupt at `ponderhit` and reads on,
  `ponderhit_during_a_finite_ponder_search_does_not_cut_it_short` failed
  with `bestmove h8g8` where `info depth 2` was due, and
  `ponderhit_during_a_finite_real_search_does_not_interrupt_it` failed
  too. On a copy that parses `ponderhit` as `stop`, both failed after the
  hang timeout, because that session will not answer `isready` while the
  held search waits. Today's session passes both.
- **The quarter.** See [`schedules.md`](schedules.md#the-ponder-option-and-the-clock-fisher-2ha4).

### After the second review

Made on 2026-11-29 and then removed. None supplied a value.

- **The depth cap.** The checker before this fix rejected
  `go ponder depth 256`, `ponderhit`, depths 1 to 255 with their `info`
  lines and `bestmove h8g8` under rule 11 at event 515 ("ponderhit cut the
  search short of its go's depth"), and the same with `go depth 256` under
  rule 12. It now takes the depth as at most 255 (D23) and accepts both;
  the same history stopped at depth 254 is still rejected under rule 11.
- **`ponderhit` acting as `stop` under a time limit.** On a copy of `uci`
  that parses `ponderhit` and sets the interrupt only when the `go` has
  `movetime`, `wtime` or `btime`, the two new staged tests failed, each
  with "ponderhit set the interrupt"; with that assertion taken out they
  failed at "bestmove h8g8" where `info depth 2` was due. The depth case,
  `ponderhit_during_a_finite_real_search_does_not_interrupt_it` and the
  checker's histories passed that copy. Today's session passes both new
  tests, 20 runs of 20.
- **The quarter at the deadline.** See [`schedules.md`](schedules.md#the-ponder-option-and-the-clock-fisher-2ha4).

### After the third review

Made on 2026-11-29 and then removed. None supplied a value.

- **The tokens of a `go`, in order.** The checker before this fix took
  out `ponder` before it read `depth`, so it joined tokens that were never
  adjacent: it read `go depth ponder 256` as `depth 256`. It rejected
  `go depth ponder 256`, depth 1, `ponderhit`, depths 2 to 4 with their
  `info` lines and `bestmove h8g8` under rule 11 at event 13 ("ponderhit
  cut the search short of its go's depth"). That history is what a
  correct session does: `depth` has no value, `ponder` is read as itself,
  the stray 256 is skipped, and the search goes to the default depth of 4
  (D28). The checker now reads the tokens in order and accepts it; `go
  depth 256 ponder` with the move released after depth 1 is still
  rejected under rule 11. The checker's other readers of a `go`, for
  `infinite` and `ponder`, looked for the word anywhere on the line. That
  agreed with the in-order reading, because no value is either word (a
  value is a number, and `searchmoves` takes moves), but all three now
  come from the one in-order reader.
- **The quarter at the deadline.** The gap between T and a copy's deadline
  grew from 5 s to two minutes, so that a correct session paused on a
  loaded runner still passes. See [`schedules.md`](schedules.md#the-ponder-option-and-the-clock-fisher-2ha4).

### After the fourth review

Made on 2026-11-29 and then removed. None supplied a value.

- **Which limits can end a search before its depth.** The checker of
  `1f07204` lifted the depth of a `go` on any word besides `ponder`,
  `infinite` and `depth`, valid or not, so it accepted a `bestmove` right
  after `ponderhit` at depth 1 on lines where fisher searches to depth 5
  and nothing can end the search early. Each of these, with depth 1,
  `ponderhit`, `BestMove`, its `info` and `bestmove h8g8` on position A
  (Black to move), was accepted by that checker and is now rejected at
  event 7, rule 11 (rule 12 for the line without `ponder`):
  `go depth 5 stray ponder`, `go depth 5 nodes bogus ponder`,
  `go depth 5 stray`, `go depth 5 depth -1 ponder`,
  `go depth 5 searchmoves e2e4 ponder`, `go searchmoves h8g8 ponder depth 5`,
  `go depth 5 winc 10 ponder`, `go depth 5 binc 10 movestogo 5 ponder`,
  `go depth 5 wtime 1 ponder`, `go depth 5 mate 2 ponder`; with White to
  move (`7K/8/5k1q/8/8/8/8/8 w`), `go depth 5 btime 1 ponder`; and
  `go depth 5 nodes bogus ponder` with the move reported before the
  `ponderhit` and held. Each of the first ten is accepted when depths 1
  to 5 finish. Still accepted, because a real limit can end the search at
  depth 1: `go depth 5 nodes 30 ponder` (also with the move reported and
  held before `ponderhit`), `nodes bogus nodes 30`, `movetime 100`,
  `btime 1` and `btime 1 btime bogus` on A, `wtime 1` and `wtime -1 btime 1
  binc 10` with White to move, `go depth 5 depth 1 ponder`,
  `go searchmoves h8g8 depth 5 movetime 100 ponder`, and
  `go depth 5 btime -1 ponder` with no finished depth (D51: no time for
  the move). `go depth 1 depth 5 ponder` released after depth 1 was already
  rejected and still is. The depth-256 cap cases and `go depth ponder 256`
  are unchanged. fisher's reading agrees: `parse_go` in
  `crates/uci/src/command.rs` reads a value only when it parses, takes a
  later value over an earlier one, ends `searchmoves` at the first word
  that is not a move and reads a minus clock as zero, and deepening's
  `SearchLimits` ends a search before its depth only on the interrupt, the
  node limit, `movetime` or the time from the clock of the side to move,
  and gives no time for an increment without that clock.

### After the fifth review

Made on 2026-11-29 and then removed. None supplied a value. GPT-6.2 Astra
checked `72fb50a`; each history below was accepted by that checker and is
rejected now, unless it says otherwise. Position A has Black to move.

- **A time limit does not end pondering (blocks).** Under D112 no limit of
  time ends a search while pondering, so with a legal move, no `stop` or
  exit, no node limit and the depth not reached, the search cannot report
  `BestMove` before `ponderhit`. On A, `go depth 5 btime 0 ponder`,
  `BestMove`, `ponderhit`, `bestmove h8g8` was accepted; it is now rejected
  at event 3 under rule 11, as are `btime -1` (the history the fourth
  review had added as accepted), `movetime 0`, `go btime 0 ponder`,
  `go movetime 0 ponder infinite` (then `ponderhit`, `stop`) and
  `go depth 5 movetime 100 ponder` ended at depth 1 before `ponderhit`.
  Each is accepted with `BestMove` after `ponderhit` (the time from the
  `go` has passed, so the search ends at once), and with `stop` or `quit`
  before `BestMove`. Still accepted with the move held before `ponderhit`:
  `go depth 0 ponder`, `go nodes 0 ponder`, `go depth 5 nodes 0 ponder`,
  `go depth 0 btime 0 ponder`, `go nodes 30 btime 0 ponder`,
  `go depth 1 movetime 0 ponder` after depth 1, and `0000` on a position
  with no legal move.
- **The default depth of 4 (should fix).** With no valid depth and nothing
  else that can end the search, fisher searches to depth 4 (D28). Depth 1
  (and depths 1 to 3), `ponderhit`, `BestMove`, `bestmove h8g8` was
  accepted under `go ponder`, `go depth ponder 256`, `go depth -1 ponder`,
  `go nodes bogus ponder` and `go wtime 1 winc 10 ponder` (White's clock,
  Black to move), and under `go` with an ignored `ponderhit`; they are
  rejected under rule 11 (rule 12 for `go`) and accepted when depths 1 to
  4 finish. With White to move, `go btime 1 ponder` at depth 1 is rejected
  and accepted at depth 4; `go wtime 1 ponder` at depth 1 stays accepted.
  Held before `ponderhit`: `go ponder` after depth 4 is accepted and after
  depth 3 rejected; `go ponder infinite` (then `ponderhit` and `stop`) and
  `go movetime 100 ponder` after depth 4 are rejected, since with such a
  limit and no depth the limit is the cap of 255; `go nodes 30 ponder` and
  `go nodes 30 ponder infinite` after depth 1 stay accepted.
- **Zero limits (note).** A zero depth or node limit permits no searched
  depth. `go depth 0 ponder`, `go nodes 0 ponder`, `go depth 0`,
  `go nodes 0`, `go depth 5 nodes 0 ponder`, `go depth 1 depth 0 ponder`
  and `go nodes 30 nodes 0 ponder` with a finished depth 1 were accepted;
  each is rejected at that depth under rule 3, and accepted with no
  finished depth. `go depth 0 depth 1 ponder` with depth 1 stays accepted.
- **Histories that were wrong under D28 and D112.** The hand-written
  histories, the pondering model and the staged real-session tests sent a
  bare `go ponder` (and `go ponder infinite`, and `go` with a `ponderhit`)
  whose scripted search reported `BestMove` with no depth finished and no
  limit reached. The new checker rejects them under rule 11 (rule 12),
  and each now carries `nodes 1`, so each test keeps its purpose. The
  planted release of D108 (`go ponder depth 2`) now reaches depth 2 before
  its `BestMove`, and is still rejected under rule 2. Run against the
  checker of `72fb50a`, none of the new accepted histories is rejected.
- **Not checked.** A finished depth beyond a nonzero depth limit: the
  existing sequence test of `threaded_session.rs` scripts six depths under
  a bare `go`, so that check would need a change outside this ticket's
  histories. A zero time without `ponder` (deepening's "zero time limit
  permits no searched depth") is not checked either.

## What the staging does not pin

- **The diagnostic for a bad `Ponder` value** past `setoption rejected:
  Ponder `. The sessions match any `info string` that contains `Ponder`, as
  the MultiPV sessions match `MultiPV`.
- **The ponder move where moves tie**, which the record checks against
  fisher's own `info` line (D5, D106).
- **Node totals beyond the exact kinds**, as in `expectations/uci/`.
- **How soon `bestmove` follows a `ponderhit` that finds a limit reached.**
  The transcripts see only order; the 250 ms is the release measurement's.

## Decided after staging

The open points of the first staging were settled on 2026-11-29 by the
agent decisions in the comments on fisher-2ha (within D106 to D115):

1. `setoption name Ponder value TRUE` is accepted: the specification
   speaks to it, and wins over Stockfish 19, which refuses it.
2. Activation may move files out of this directory and edit
   `expectations/README.md`, but only by the renames and the text this
   README gives, with `Guard-Change:`. Any other edit to `expectations/`
   stops the slice.
3. fisher-2ha.3 may make the one-line change to `reported_best_move` that
   the export of D112 needs, and nothing else in the checker but step 7 of
   its activation.
4. fisher-2ha.3 makes the checker require the ponder move where the runner
   does: the constant `PONDER_MOVE_REQUIRED`.
5. While pondering, D49's forecast does not refuse a new depth: no limit
   of time applies until `ponderhit`. After `ponderhit` D49 applies with
   time counted from the `go`. The schedules follow this.

The constant `PONDER_OPTION_DECLARED`, set by fisher-2ha.4, follows the
same pattern as decision 4: one line in the checker, in the commit that
makes the reply true.

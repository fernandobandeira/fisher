# Pondering model

A TLA+ model of when a session may send `bestmove` during and after pondering, checked by TLC. The owner chose it in fisher-8sw to cover the early release described under [History](#history).

Four checks work together. Each covers something the others do not.

| Check | What runs | What it covers | Where it stops |
|---|---|---|---|
| The bounded model | TLC checks [`Pondering.tla`](Pondering.tla) and the independent clock rule in [`PonderingWitnesses.tla`](PonderingWitnesses.tla) using [`Pondering.cfg`](Pondering.cfg) | Every order of commands and worker reports in a session with at most two accepted `go` commands | It checks the model, not the Rust code |
| The replay | [`model_schedules_meet_the_session_rules`](../../../crates/uci/tests/threaded_session/pondering_model.rs) | The 24 schedules in [`pondering-replays.tsv`](../../fixtures/pondering-replays.tsv), sent to the real session with a scripted search | 24 schedules, and no real search |
| The real worker at zero limits | `a_zero_depth_or_node_limit_holds_the_fallback_move_while_pondering` and `a_zero_time_limit_holds_the_move_while_pondering` in [the staged pondering tests](../../../crates/uci/tests/staged/pondering.rs) | The real session with the real deepening worker under `go ponder` with `depth 0`, `nodes 0`, `movetime 0` and a zero clock for the side to move, each released by `ponderhit` and by `stop` | Those four `go` lines |
| The clock bounds | The existing [release measurement](../../expectations/pondering/schedules.md#what-the-test-seam-must-offer), and for `stop` also the [ponder match](../../../docs/verification/guardrails/behaviour-evidence.md#ponder-match) | The 250 ms allowed after `stop`, and the 250 ms after a `ponderhit` that finds a move already due: a held move, or a limit already reached. A search that continues after `ponderhit` has no such bound. The ponder match does not measure the `ponderhit` bound; it charges that time to the engine's clock | Not part of this model, which has no time |

## The bounded model

A `go` in the model carries a mode (plain, `ponder`, `infinite` or `ponder infinite`) and one limit shape: none, `depth 0`, `nodes 0`, `depth 2`, a positive node limit, a terminal position, or one of three zero time limits (`movetime 0`, a zero clock for the side to move, a zero clock for the other color), each either alone or with `nodes 1` beside it. The other events are `ponderhit`, `stop`, `quit`, end of input, `isready`, `position`, and three from the worker: a finished depth, a best move, and a time limit reached.

The limit shape is there because the early release of 2026-11-29 depended on it: a model whose `go` has no limit cannot describe that fault.

A zero time shape with `nodes 1` allows a worker report during pondering. For the bare shapes the model allows a report during pondering once a release command interrupts the worker. Real searches with `movetime` or the mover's clock can reach the worker's depth cap of 255 while pondering, and the session would hold that report. The model omits the report at the depth cap. After `ponderhit`, `movetime 0` and the mover's zero clock enable the modeled time limit event.

TLC checks these properties over every reachable order:

| Property | What it says |
|---|---|
| `CommandRecord` | An accepted `go` starts a search, records its mode and limit shape, sets pondering from the mode, clears the recorded hit and release, and adds one to the count of accepted `go` commands. Every other event keeps the mode, the limit shape and the count. Only a `ponderhit` handled on a working or held search that began with `ponder` records a hit. Only a `stop`, `quit` or end of input handled on a working or held search records a release, and it records which command. Both records stay through the reply until the next accepted `go`. A finished depth or `isready` records neither |
| `NoEarlyPonderBestMove` | After `go ponder`, no `bestmove` before `ponderhit`, `stop`, `quit` or end of input, whatever the limit |
| `NoEarlyInfiniteBestMove` | After `go infinite` or `go ponder infinite`, no `bestmove` before `stop`, `quit` or end of input. `ponderhit` does not release it |
| `HoldFollowsCommands` | Whether the search is pondering follows from the `go` line and whether `ponderhit` arrived, and from nothing else |
| `OneBestMovePerGo` | The count of `bestmove` replies equals the count of accepted `go` commands, less one while a search is working or its move is held. So no `go` gets two, and none is passed over. It does not say the outstanding one arrives |
| `SentMatchesReply` | That count rises by one exactly when the session's reply is a `bestmove`, and only a working or held search produces one. So it counts replies a GUI would see |
| `HeldRequiresHold` | A move is held only while something holds it: pondering not yet ended by `ponderhit`, or `infinite`, and no `stop`, `quit` or end of input |
| `PonderHitOrder` | `ponderhit` is accepted while the session is idle, working or holding a move, unless a release is pending. On a pondering search it records the hit and ends pondering. A working search then continues and a move held under `ponder infinite` stays held. Both keep their search details and send no `bestmove` at the hit. A held move of a finite search is sent. When no search is pondering, `ponderhit` changes nothing |
| `TimeEventEligibility` | The time limit event is eligible exactly when the worker is searching outside pondering and the input carries `movetime 0` or the mover's zero clock |
| `RejectBusyCommands` | `position` and `go` are rejected while a search is working or its move is held, unless `stop` has already been handled, when they wait |
| `ReleaseBarrier` | After `stop`, `quit` or end of input, the session handles only worker reports until the best move arrives, and nothing after it closes |
| `ReleaseCommandOrder` | `stop`, `quit` or end of input on a held move sends its `bestmove` at once. The session is then idle after `stop` and closed after `quit` or end of input. On a working search the same commands send nothing and wait for the worker's report |
| `WorkerReportOrder` | A move the worker reports, by itself or at a time limit, is held with no reply while a hold continues. Otherwise it sends the `bestmove`, and the session is then idle, or closed if `quit` or end of input interrupted the search |
| `WorkingSearchEndsOnReport` | In a reachable working state, every enabled `Step` for a modeled event other than a move report or a time limit leaves the search working. This includes finished depths, `isready` and the release commands that start the wait for the worker's move |
| `WorkingSearchExitHasReport` | Every actual transition that leaves the working state must match a move report or time limit step. This also checks transitions added directly to `Next` |
| `IdleGoStartsSearch` | While idle and below the bound of two accepted searches, each combination of the four modes and twelve limit shapes must be in the event set and have a start step admitted by `Next`. Its successor must record that mode and limit shape and increment the accepted count. The check lists the combinations independently of the event set |
| `ReleaseCompletes` | That wait ends with the `bestmove` sent and the session where the original command leads: idle after `stop`, closed after `quit` or end of input. This holds given that an interrupted worker reports. The model assumes that report, whatever it leads to, and does not prove it |

## The replay

[`PonderingWitnesses.tla`](PonderingWitnesses.tla) lists 24 schedules chosen to reach the cases that matter: a move held and then released under zero or positive limits or with no legal move, a move reported after two finished depths and held until `ponderhit`, `ponderhit` while the worker is still working, `ponderhit` under `infinite`, `stop` before and after the worker's report, `quit` and end of input in both orders, `quit` and end of input on a move still held under `infinite` and under `ponder infinite` after `ponderhit`, rejected commands, and `ponderhit` after a search has ended. TLC confirms that the model allows each schedule with the replies listed, and exports the inputs alone to `pondering-replays.tsv`.

`PonderingWitnesses.tla` gives independent expectations for the six D51 and D112 cases. The three time shapes are `movetime 0`, the mover's zero clock and the other color's zero clock. Each appears alone and with `nodes 1`. For the clock cases Black is to move, both clocks are supplied and the nonzero clock is 60000 ms.

The three bare sequences run in TLC without a Rust replay. With `movetime 0` or the mover's zero clock, the worker finishes a depth and the time limit event releases the move after `ponderhit`. With the other color's zero clock, the worker finishes another depth after `ponderhit` and releases after `stop`. The modeled event represents zero time only. The later expiry of Black's positive clock is outside the model. TLC also explores a nonterminal search with no limit, which the 24 replays omit.

The Rust test requires 24 distinct schedules. It accepts an end of input only at the end of the schedule or immediately before a final `@report` step. The second form needs exactly one `go` before the end of input, because the test waits there for that one search to be interrupted. It sends each schedule to `uci::run_session` through the `Session` and `Script` test support that the other threaded session tests use. The session checker in [`session_rules.rs`](../../../crates/uci/tests/support/session_rules.rs) judges the record. The checker was staged from the session rules before the pondering code; the model does not judge the real session.

The search in the replay is scripted: it reports when the schedule says so. For that reason the replayed `movetime 0` and zero-clock schedules are the shapes with `nodes 1`, which gives the scripted report a valid cause, and the schedule with `ponderhit` while the worker is working uses `go ponder depth 2`, which allows its two finished depths. The schedule that holds a move after two finished depths uses the same `go`. In the four schedules that exit on a move held under `infinite` or `ponder infinite`, `ponderhit` comes before the `quit` or end of input. The [real-worker zero-time test](../../../crates/uci/tests/staged/pondering.rs#L303) covers bare `movetime 0` and the mover's zero clock. The three model-only sequences also cover the other color's zero clock.

When a finite ponder search reports first, the driver observes one held `bestmove` after `ponderhit` and before the next `readyok`, or before it sends `quit` on the busy schedule. When `ponderhit` comes first, the driver allows the worker to finish its second depth and report its move. It observes a `bestmove` before sending `quit`, on either side of the second `readyok`. The staged checker judges the whole record, including the absence of a move while work continues, the depth replies and exactly one `bestmove` for the search. These observations cover reply order on the selected scripted inputs. The separate clock checks measure elapsed time.

## How to run it

```sh
verification/models/pondering/check
cargo test --locked -p uci --test threaded_session -- --exact \
  pondering_model::model_schedules_meet_the_session_rules \
  pondering::a_zero_depth_or_node_limit_holds_the_fallback_move_while_pondering \
  pondering::a_zero_time_limit_holds_the_move_while_pondering
```

`check` needs Java. It downloads TLC 2.19 from the TLA+ 1.7.4 release, verifies its SHA-256, checks the model, checks the 24 schedules against it, and fails if [`verification/fixtures/pondering-replays.tsv`](../../fixtures/pondering-replays.tsv) differs from what TLC exports. `PONDERING_JAVA` names the Java binary and `PONDERING_TLC_JAR` a jar already downloaded. After changing the schedules, run `check --update-replays` and commit the result.

The three tests need no Java. They run in `scripts/check` with the rest of the workspace tests, and so in the required `check` job.

The [Pondering model workflow](../../../.github/workflows/pondering-model.yml) runs both commands on pull requests that change the model, the session, the deepening worker or these tests, and on manual dispatch. That workflow is not one of the required checks, and `scripts/check` does not run TLC.

## Limits

- The model is written by hand from the session rules. Nothing derives it from `crates/uci/src/session.rs`, so a fault in the Rust code is caught only if one of the 24 schedules, or another test, reaches it.
- Two accepted `go` commands per session. A fault that needs a third is outside the bound.
- The idle check establishes that each start is available in the model. The transition check compares states before and after a step. A branch in `Next` that produces the same pair of states as a report is indistinguishable here. The separate `Step` check uses the modeled input to catch a non-report event that produces such a pair.
- The model has no `searchmoves`, `mate`, `setoption` or `ucinewgame`, no chess positions beyond "terminal or not", no choice of move, and one worker.
- The model has no time. It says a zero time limit cannot end pondering; it says nothing about how soon a move follows `stop` or `ponderhit`.
- Rule 4 requires an idle `stop` to be silent and leave the session idle. Silence and remaining idle are unchecked. `SentMatchesReply` already forbids a `bestmove` there. None of the 24 schedules sends an idle `stop`.
- A search that is never stopped and whose worker never reports is allowed by the model. Only the wait after `stop`, `quit` or end of input is required to end.
- The recorded sessions in `verification/expectations/pondering/sessions/` are not checked against the model.

## History

TLA+ was first deferred in the [fuzzing and formal verification research](../../../docs/verification/guardrails/research/fuzzing-and-formal-verification.md), and again when work on `go ponder` and `ponderhit` began (fisher-2ha, D108 of fisher-r6y). The condition for returning to it was an early release while pondering, planted or found, that passed both the staged pondering sessions and the session checker.

That happened on 2026-11-29 in the review of pull request #198. A planted copy sent the search pondering only for a nonzero depth. After `go ponder depth 0` it sent the fallback move at once, and it passed both, because every real-session test used `go nodes 1 ponder` and none delivered the fallback move before `ponderhit`. The first response, before that pull request merged, was the real worker tests at zero limits and two zero-limit `go ponder` lines in the checker's sequences ([Planted faults](../../expectations/pondering/README.md#planted-faults)).

On 2026-12-14 the owner chose the model if it proved feasible, without changing the required checks. It proved feasible the same day. fisher-8sw records the decision and the planted faults. The independent baseline preceded the first model trial. The detailed criteria followed that trial and preceded the final invariants and replays.

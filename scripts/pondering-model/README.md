# Pondering model

A TLA+ model of when a session may send `bestmove` during and after pondering, checked by TLC. The owner chose it in fisher-8sw to cover the early release described under [History](#history).

Four checks work together. Each covers something the others do not.

| Check | What runs | What it covers | Where it stops |
|---|---|---|---|
| The bounded model | TLC on [`Pondering.tla`](Pondering.tla) with [`Pondering.cfg`](Pondering.cfg) | Every order of commands and worker reports in a session with at most two accepted `go` commands | It checks the model, not the Rust code |
| The replay | [`model_schedules_meet_the_session_rules`](../../crates/uci/tests/threaded_session/pondering_model.rs) | The 19 schedules in [`pondering_replays.tsv`](../../crates/uci/tests/threaded_session/pondering_replays.tsv), sent to the real session with a scripted search | 19 schedules, and no real search |
| The real worker at zero limits | `a_zero_depth_or_node_limit_holds_the_fallback_move_while_pondering` and `a_zero_time_limit_holds_the_move_while_pondering` in [the staged pondering tests](../../crates/uci/tests/staged/pondering.rs) | The real session with the real deepening worker under `go ponder` with `depth 0`, `nodes 0`, `movetime 0` and a zero clock for the side to move, each released by `ponderhit` and by `stop` | Those four `go` lines |
| The clock bounds | The existing [release measurement](../../expectations/pondering/schedules.md#L53), and for `stop` also the [ponder match](../../docs/guardrails/behaviour-evidence.md#ponder-match) | The 250 ms allowed after `stop`, and the 250 ms after a `ponderhit` that finds a move already due: a held move, or a limit already reached. A search that continues after `ponderhit` has no such bound. The ponder match does not measure the `ponderhit` bound; it charges that time to the engine's clock | Not part of this model, which has no time |

## The bounded model

A `go` in the model carries a mode (plain, `ponder`, `infinite` or `ponder infinite`) and one limit shape: none, `depth 0`, `nodes 0`, `movetime 0`, a zero clock for the side to move, a zero clock for the other color, a positive limit, or a terminal position. The other events are `ponderhit`, `stop`, `quit`, end of input, `isready`, `position`, and three from the worker: a finished depth, a best move, and a time limit reached.

The limit shape is there because the early release of 2026-11-29 depended on it: a model whose `go` has no limit cannot describe that fault.

TLC checks these properties over every reachable order:

| Property in `Pondering.tla` | What it says |
|---|---|
| `NoEarlyPonderBestMove` | After `go ponder`, no `bestmove` before `ponderhit`, `stop`, `quit` or end of input, whatever the limit |
| `NoEarlyInfiniteBestMove` | After `go infinite` or `go ponder infinite`, no `bestmove` before `stop`, `quit` or end of input. `ponderhit` does not release it |
| `HoldFollowsCommands` | Whether the search is pondering follows from the `go` line and whether `ponderhit` arrived, and from nothing else |
| `OneBestMovePerGo` | The count of `bestmove` replies equals the count of accepted `go` commands, less one while a search is working or its move is held. So no `go` gets two, and none is passed over. It does not say the outstanding one arrives |
| `PonderHitOrder` | `ponderhit` releases a held move of a finite search, lets a working search continue, and changes nothing when no search is pondering |
| `RejectBusyCommands` | `position` and `go` are rejected while a search is working or its move is held, unless `stop` has already been handled, when they wait |
| `ReleaseBarrier` | After `stop`, `quit` or end of input, the session handles only worker reports until the best move arrives, and nothing after it closes |
| `ReleaseCompletes` | That wait ends, given that an interrupted worker reports its move. The model assumes this and does not prove it; without it the property does not hold |

## The replay

[`PonderingWitnesses.tla`](PonderingWitnesses.tla) lists 19 schedules chosen to reach the cases that matter: a move held and then released under zero or positive limits or with no legal move, `ponderhit` while the worker is still working, `ponderhit` under `infinite`, `stop` before and after the worker's report, `quit` and end of input in both orders, rejected commands, and `ponderhit` after a search has ended. TLC confirms that the model allows each schedule with the replies listed, and exports the inputs alone to `pondering_replays.tsv`. The model also explores a nonterminal search with no limit. The 19 schedules omit that case.

The Rust test sends each schedule to `uci::run_session` through the `Session` and `Script` test support that the other threaded session tests use. The session checker in [`session_rules.rs`](../../crates/uci/tests/support/session_rules.rs) judges the record. The checker was staged from the session rules before the pondering code; the model does not judge the real session.

The search in the replay is scripted: it reports when the schedule says so. For that reason the `movetime 0` and zero-clock schedules also carry `nodes 1`, which gives the scripted report a valid cause. A zero time limit with nothing beside it is covered by the real worker test.

## How to run it

```sh
scripts/pondering-model/check
cargo test --locked -p uci --test threaded_session -- --exact \
  pondering_model::model_schedules_meet_the_session_rules \
  pondering::a_zero_depth_or_node_limit_holds_the_fallback_move_while_pondering \
  pondering::a_zero_time_limit_holds_the_move_while_pondering
```

`check` needs Java. It downloads TLC 2.19 from the TLA+ 1.7.4 release, verifies its SHA-256, checks the model, checks the 19 schedules against it, and fails if `pondering_replays.tsv` differs from what TLC exports. `PONDERING_JAVA` names the Java binary and `PONDERING_TLC_JAR` a jar already downloaded. After changing the schedules, run `check --update-replays` and commit the result.

The three tests need no Java. They run in `scripts/check` with the rest of the workspace tests, and so in the required `check` job.

The [Pondering model workflow](../../.github/workflows/pondering-model.yml) runs both commands on pull requests that change the model, the session, the deepening worker or these tests, and on manual dispatch. That workflow is not one of the required checks, and `scripts/check` does not run TLC.

## Limits

- The model is written by hand from the session rules. Nothing derives it from `crates/uci/src/session.rs`, so a fault in the Rust code is caught only if one of the 19 schedules, or another test, reaches it.
- Two accepted `go` commands per session. A fault that needs a third is outside the bound.
- The model has no `searchmoves`, `mate`, `setoption` or `ucinewgame`, no chess positions beyond "terminal or not", and one worker.
- The model has no time. It says a zero time limit cannot end pondering; it says nothing about how soon a move follows `stop` or `ponderhit`.
- A search that is never stopped and whose worker never reports is allowed by the model. Only the wait after `stop`, `quit` or end of input is required to end.
- The recorded sessions in `expectations/uci/pondering/` are not checked against the model.

## History

TLA+ was first deferred in the [fuzzing and formal verification research](../../docs/guardrails/research/fuzzing-and-formal-verification.md), and again when work on `go ponder` and `ponderhit` began (fisher-2ha, D108 of fisher-r6y). The condition for returning to it was an early release while pondering, planted or found, that passed both the staged pondering sessions and the session checker.

That happened on 2026-11-29 in the review of pull request #198. A planted copy sent the search pondering only for a nonzero depth. After `go ponder depth 0` it sent the fallback move at once, and it passed both, because every real-session test used `go nodes 1 ponder` and none delivered the fallback move before `ponderhit`. The first response, before that pull request merged, was the real worker tests at zero limits and two zero-limit `go ponder` lines in the checker's sequences ([Planted faults](../../expectations/pondering/README.md#planted-faults)).

On 2026-12-14 the owner chose the model if it proved feasible, without changing the required checks. It proved feasible the same day. fisher-8sw records the decision and the planted faults. The independent baseline preceded the first model trial. The detailed criteria followed that trial and preceded the final invariants and replays.

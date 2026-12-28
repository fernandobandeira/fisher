# Measurement

The experiment measures two different things and never mixes them.

| | Porting | Routine work |
|---|---|---|
| What | Writing the candidate from the control, once | The same small change made in both engines |
| Recorded on | Each ticket of `fisher-38nd` | An evidence directory from `blood/compare/`, summarised on `fisher-38nd.8` |
| Answers | What this port cost | What a change costs in each language |

The port began with a finished design, a working engine to read, and tests and expected values already chosen. That head start rules out comparing the port's elapsed time with the cost of writing the control.

Nothing recorded so far supports a general statement about speed, cost or effort in either language. The local timings below come from one busy machine.

## Time to the first push

On 28 December 2026 the first porting briefs went out around 15:32 UTC. The first complete engine push, [`a2998986`](parity.md#engine-commit-a2998986), followed at 16:41 UTC. Work and checks overlapped during those roughly 69 minutes.

The `fisher-38nd` review found timing or measurement notes on all 15 child tickets. Several describe retries without counting each attempt or intervention. Token counts and prices were unavailable. The record supports elapsed time to that push only.

## What is recorded

| Measure | Definition |
|---|---|
| Latency | Wall time from starting a command to its exit, for a command whose verdict executed |
| Attempt | One edit followed by one check |
| Retry | A command run again with no edit in between, with the reason |
| Intervention | A message from the coordinator or the owner that changed what the implementer did next. Say which kind: a clearer task, a corrected approach, a tool or environment fix, or a fact about chess or the engine |
| Missed defect | A fault that passed a gate built to reject it. Record the fault, the gate that passed it, and what found it later |
| Cost | Wall time from the start of the work to the accepted report, the number of attempts, and the token count where the agent's harness reports one |

Record each measure as it happens. A run that failed or was abandoned is a result and stays in the record.

## Latency

Each timing carries its command, working directory, changed environment variables, exit status, machine and toolchain versions. Three more labels decide what it can be compared with:

| Label | Blood | Rust |
|---|---|---|
| Cold | An empty store (`--db` on a new directory) | An empty target directory |
| Warm, executed | A used store, with `BLOOD_NO_VERDICT_CACHE=1` | A used target directory. `cargo test` always runs the tests it selects |
| Cached verdict | A used store, default settings, `executed=0` | Does not exist |

Compare warm with warm and cold with cold. A cached verdict is reported in its own line as the time to be told an old answer. It is never averaged with executed runs and never counts as a run of the check.

A timing taken while other work loads the machine is labelled so and left out of any comparison. Report the median of at least three runs and keep every sample.

## The same edit in both engines

`python3 -B blood/compare/compare.py development <directory> --pairs 3` times one routine edit in each engine: adding the published depth-2 perft assertion for the starting position to a test. The directory must be new and outside the checkout. For each pair it runs six stages on each engine and alternates which engine goes first:

| Stage | What it shows |
|---|---|
| `baseline` | The test before the edit, built and executed in a new build tree |
| `edited` | The first check after the edit, executed |
| `unchanged-default` | The same check again with default settings. Blood may answer with a cached verdict |
| `unchanged-forced` | The same check again, executed |
| `fault` | The assertion's expected count raised by one. The check must compile, run and fail on that assertion |
| `restored` | The correct assertion again, executed |

It writes every command, exit status and duration to `commands.jsonl`, the output of each to a log, and the per-stage medians to `manifest.json`. A cached verdict presented as a run, a fault that fails to compile, or a fault that passes stops the measurement.

This measures the wait for a verdict after an edit to one test in `rules`. It does not measure an edit to engine code, a change across packages, or the work of finding a fault.

### Recorded timings

Median wall seconds on arm64 macOS 26.5.1 under load, Blood 0.0.25 and Rust 1.99.1. The first run used [snapshot B](parity.md#what-was-tested). The second used the [tree of `a2998986`](parity.md#engine-commit-a2998986) and `--pairs 6`, with optimization level 3 for Rust `rules` and 0 for Blood.

| Stage | Rust, 3 pairs | Blood, 3 pairs | Rust, 6 pairs | Blood, 6 pairs |
|---|---:|---:|---:|---:|
| `baseline` | 10.003 | 1.940 | 4.580 | 0.888 |
| `edited` | 0.710 | 0.296 | 0.355 | 0.112 |
| `unchanged-default` | 0.069 | 0.250 cached | 0.026 | 0.084 cached |
| `unchanged-forced` | 0.066 | 0.253 | 0.024 | 0.103 |
| `fault` | 0.574 | 0.308 | 0.355 | 0.110 |
| `restored` | 0.779 | 0.220 | 0.359 | 0.112 |

How far to trust them:

- In the first run, one Blood `baseline` took 7.8 s where the other two took 1.8 and 1.9 s.
- A run of the same tool on an earlier snapshot the same day gave `edited` medians of 1.201 s for Rust and 0.228 s for Blood (`fisher-38nd.15`). The spread between runs is as large as some differences between the engines.
- In both runs, only the unchanged default Blood checks used cached verdicts. Both engines rejected the fault in every pair, with exit status 101 for Rust and 1 for Blood.
- The numbers describe one edit to one test file. They are not a measure of either language.

## Search under a node limit

On [snapshot E](parity.md#what-was-tested), both engines gave the same UCI lines through `bestmove` in eight paired searches at 2,000,000 nodes, ignoring `time` and `nps`. The trial used the starting position and position 2 from `perft.epd`. Each engine first searched each position for 100,000 nodes. Four pairs per position then alternated which engine went first, with a fresh process for each search.

From sending `position` and `go` after `readyok` to receiving `bestmove`, the median was 4.114 s for Rust and 3.462 s for Blood. The machine was busy. This trial leaves [relative speed](parity.md#strength-and-speed) open.

## Agent effort

The epic's fourth claim is about agents, not commands: that the effort to make a change is comparable. It is proved wrong by unequal slices, hidden retries, or cached verdicts presented as runs.

1. Write the slice once, in words that name the behaviour and the observation that would prove it wrong, and no language.
2. Fix before the run: the model and its settings, each engine's starting revision, the checks available, and when the work counts as done.
3. Stage the same expected value for both engines first.
4. Give each engine a new agent session. Across slices, alternate which engine goes first.
5. Record latency, attempts, retries, interventions and cost for each. Keep the full command log.
6. Afterwards, plant the same fault in both results and record which gate rejects it, and how long after the edit.

A slice that needs a new interface in one engine and not in the other is not a pair. Report it on its own.

### The pilot slice

One slice has been run, as a trial of the protocol. It fills no line of the checklist.

| | |
|---|---|
| Brief | The same text for both engines, written before the run (`fisher-38nd.8`) |
| Agents | Two new sessions of the same model at the same setting (Sol 6.2, high), one for each engine, working independently |
| Starting point | Identical archives: the control at the pin, plus `blood/rules` at Git tree `18f267d76f35d528d0e3366097923682182c1aad` |
| Task | Add a test that goes through the public interface: for position 2 of `perft.epd`, sum the legal replies to every legal move and compare with the published depth-2 count, 2039. Then leave one legal move out and confirm the count fails. Then restore the test |

| | Rust | Blood |
|---|---|---|
| Session, 28 December 2026 UTC | 16:02:02 to 16:03:37 | 16:02:11 to 16:03:59 |
| Time to the first passing run | About 55 s | About 83 s |
| Cold build and run | 9.632 s, including a wait for Cargo's package cache lock | 2.326 s |
| Unchanged, executed | 0.212 s | 0.981 s, with the verdict cache off |
| Move left out, rejected | 1.285 s | 1.676 s |
| Restored | 1.144 s | 0.868 s |
| Passed at the first attempt | Yes | Yes |
| Test commands run | 4 | 4 |
| Source writes | 3 | 3 |
| Mistaken documentation lookups | 1 | 1 |
| Human interventions | 0 | 0 |
| Tokens and cost | Not reported | Not reported |

What it does not show:

- It is one slice, and both sessions ran at the same time on a loaded machine. Which engine went first was not alternated.
- The session times include setup.
- The edit is a test in `rules` with a published expected value. It touches no engine code and needs no new interface.
- Cost is unknown for both.

## Missed defects

For each fault found during the work, record the attempt that introduced it, what found it, and what had to be run again. The cost of a missed defect is the time and the attempts between those two points.

Faults that passed a check or a reading during the port, and what found them:

| Fault | What had passed | What found it | Now checked by |
|---|---|---|---|
| The candidate stalled when standard input was a regular file, and exited with status 1 on `/dev/null` | The control's 338 executable tests, which feed the engine through pipes | Running both engines on redirected files during integration (`.6`) | `blood/fisher/check-input` |
| `move_text` stopped the process on a `Move` with an impossible square or promotion | The 13 rules tests and the author's reading | Independent review (`.1`) | A rules test |
| The public getters for the side to move, the clocks and castling could be broken with no rules test failing | The rules tests | Independent review (`.1`) | Assertions against the staged FEN fields |
| An executable whose `main` only exits with status 0 built and passed the `fisher` package's own test | `blood/check` | A planted fault (`.7`) | The `isready` check on the release build |
| Ranking tablebase root moves reopened and reparsed tables on every lookup. A review measured releases of 271 and 307 ms against the 250 ms limit | The tablebase tests and the pondering probe | Independent review (`.14`). The slow releases did not recur when the ticket repeated the run | `blood/oracles/tablebase-timing` |
| `compare.py check` accepted a duplicate `bestmove`, unasked output and bench counts on standard error. The search witness launcher passed with a test removed. The pondering probe passed a session that dropped the owed move on `quit` | Each tool's own tests | Planted faults (`.15`) | The revised tools |
| Evaluation and move order declarations of `search` were public | Every check. No check looks at visibility | Reading the source for this documentation (`.9`) | Nothing. Made private by hand |

Planted faults measure the gates directly. `blood/check self-test` and the negative controls in [`blood/oracles/README.md`](../oracles/README.md) plant them for the candidate. A planted fault that no gate rejects goes in the [open gaps](parity.md#open-gaps).

The [full UCI run](parity.md#engine-commit-a2998986) found ten surviving mutants after the default sample had found none. Only UCI was measured in full.

## Which numbers answer which question

| Question | Use | Do not use |
|---|---|---|
| How long does a check take? | Stage medians from the same edit in both engines, on an idle machine | Timings from the port, or any timing taken under load |
| How much effort does a change take? | Paired slices under the protocol above | The port's tickets, or the pilot slice alone |
| What did the port cost? | The port's tickets | |
| Are the candidate's checks as strong? | Negative controls, and the mutation and function-entry measurements run in full, with their [stated limits](gates.md#guard-counterparts) | Counts of tests or lines, or the three-per-package samples |
| Is the candidate as fast? | Bench wall times from `compare.py check` on an idle machine, with equal node counts shown first | A single run, or a run under load |
| Does the candidate play as well? | The clocked SPRT at the bounds fixed before play | Bench speed, node counts or short matches |

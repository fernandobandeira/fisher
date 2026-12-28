# The Blood experiment

This branch runs a native Blood version of fisher alongside the pinned Rust engine. The experiment asks three questions.

1. Does the port behave as the Rust engine does?
2. Do its checks reject the faults the Rust checks reject?
3. What does the same piece of development work cost in each?

The experiment lives on the `blood` branch and does not merge to `main`. The tracker epic is `fisher-38nd`.

| Name | Meaning |
|---|---|
| Control | fisher's Rust engine at commit `8deb2807e876d4f432a8ace03ba0bf291c396149`. |
| Candidate | The engine under `blood/`, built with Blood 0.0.25. |

## Rules of the experiment

- The control, `verification/expectations/` and `verification/fixtures/` stay as they are at the pin.
- The candidate is its own executable. It never calls the control to answer a question.
- No expected value is invented. Each comes from where fisher's [evidence rules](../docs/verification/evidence.md) allow: a published result, an independent implementation, a staged fixture, or the control where those rules use the previous revision.
- Tests come first. A new check is shown failing on a deliberately broken copy before anyone relies on it.
- A result counts only from a run that executed. A cached verdict is not a run.
- A result names what was tested: a commit, or a source snapshot identified by its Git tree and the SHA-256 of the executable built from it. It says nothing about a later revision.
- Timings, attempts, interventions, gaps and review are recorded on the ticket that owns the work.

## What is here

| Path | What it holds | Ticket |
|---|---|---|
| `workspace.blood`, `package.lock` | The toolchain pin, the seven packages and an empty lock | `fisher-38nd.7` |
| `rules/` | Positions, FEN, legal moves, the position hash | `.1` |
| `search/` | Evaluation and move order (`.2`), search, transposition table and Syzygy probing in the search (`.4`) | `.2`, `.4` |
| `tablebase/` | Reading and probing Syzygy tables. The game owns the open tables and closes them | `.3`, `.14` |
| `deepening/` | Iterative deepening, limits, clocks, pondering | `.5` |
| `uci/`, `bench/`, `fisher/` | The session, the bench signature and the executable. `fisher/check-input` checks redirected input, input diagnostics and end of input on a built executable | `.6`, `.12` |
| `check`, `guards/` | The candidate's local check and its guards. Branch CI is [`.github/workflows/blood.yml`](../.github/workflows/blood.yml) | `.7` |
| `compare/` | Tools that compare the two engines and time the same test edit in both | `.8`, `.15` |
| `oracles/` | Independent witnesses for rules and search, the control's executable tests, and the probes for pondering, shutdown and tablebase timing | `.10`, `.11`, `.12`, `.14`, `.15` |
| `strength/` | Adapters that run the control's clocked SPRT and real-clock match with a Blood candidate | `.13` |
| `docs/` | This documentation | `.9` |

## Getting started

You need Blood 0.0.25 (`blood --version`), the Rust toolchain in [`rust-toolchain.toml`](../rust-toolchain.toml) for the control and its test runners, and Python 3.10 or newer.

From `blood/`:

```sh
blood check                              # types and ownership, every package
BLOOD_NO_VERDICT_CACHE=1 blood test      # every test, executed
blood build fisher.main --release -o "$OUT/fisher"
```

`blood build` takes `--release` or `--opt 3`. A bare `--opt` is refused, because the flag needs a value.

`blood test` ends with a summary such as `ok listed=0 picked=2 executed=2 passed=2 failed=0 skipped=0 refused=0`. When it reads `executed=0` and `cached=2`, nothing ran: Blood reused stored verdicts. See [gates](docs/gates.md#a-run-that-executed).

From the repository root, with `$C` the absolute path of the built candidate and `$D` a new directory outside the checkout:

```sh
blood/check self-test                    # the guards reject their negative controls
blood/check                              # source rules, compiler, lint, every package's tests, release build
blood/oracles/check rules                # legal moves, positions and hashes against shakmaty
blood/oracles/check search               # staged root scores and published mates
blood/oracles/transcripts "$C"           # the control's bench and transcript tests, unchanged
blood/oracles/pondering "$C"             # release of the held move, quit and end of input
blood/fisher/check-input "$C"            # redirected files, input diagnostics, end of input while pondering
python3 -B blood/compare/compare.py check "$D"   # rules, bench and UCI against the control
```

`blood/oracles/transcripts` needs `python3` with `chess==1.11.2`. Each tool's own page has its options: [`guards/README.md`](guards/README.md), [`oracles/README.md`](oracles/README.md), [`compare/README.md`](compare/README.md), [`strength/README.md`](strength/README.md).

## Read next

| Document | Answers |
|---|---|
| [Architecture](docs/architecture.md) | Which packages exist, what each exports, and where the port differs from the control |
| [Independent assets](docs/assets.md) | Which expected values and references the port is judged against, and who chose them |
| [Gates](docs/gates.md) | What must pass, what counts as a run, and which control guards have a counterpart |
| [Workflow](docs/workflow.md) | How one piece of the port goes from ticket to recorded evidence |
| [Measurement](docs/measurement.md) | How latency, attempts, interventions, missed defects and cost are recorded, and what has been measured |
| [Parity checklist](docs/parity.md) | Every claim, the check that could prove it wrong, its result and what was tested, and the open gaps |

## Status

Results are stated in one place, the [parity checklist](docs/parity.md). In short:

- On the last source snapshot recorded there, the candidate passed its own check, the witnesses from outside both engines, the control's executable tests and the comparison with the control. That is agreement on the inputs those checks use. It is not a claim that the two engines are equivalent.
- The witnesses from outside both engines judge the rules and exact search. Search with default options is judged only against the control.
- No claim of strength is tested. Nothing here says which language is faster or cheaper to work in.
- One difference from the control's behaviour is known and open: a refused table allocation ends the candidate with a different exit status.
- The results come from one machine, under load, and from source snapshots taken before the port had a commit. No hosted run is recorded.

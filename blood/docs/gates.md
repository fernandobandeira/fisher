# Gates

What has to pass before a result about the candidate is believed, and how each of the control's guards is answered in the port.

## What must pass

Run from the repository root. `$C` is the absolute path of a candidate built with `blood build fisher.main --release`. `$D` is a new directory outside the checkout.

| Gate | Command | What it stops |
|---|---|---|
| Repository green | `scripts/check` | Any failure in the control. The experiment must not turn it red |
| Candidate green | `blood/check` | See below |
| Guards reject their negative controls | `blood/check self-test` | A guard that passes everything |
| Witnesses from outside both engines | `blood/oracles/check rules`, `search`, `scores`, `mates` | A rules fault or an exact search fault, including one copied from the control |
| The control's executable tests | `blood/oracles/transcripts $C` | A transcript or bench difference in the built executable |
| Release of the held move, and shutdown | `blood/oracles/pondering $C` | A `bestmove` more than 250 ms after `stop`, a due `ponderhit`, `quit` or end of input, a move sent early, or a process that does not exit |
| Release while ranking tablebase root moves | `blood/oracles/tablebase-timing $C <tables>` | The same 250 ms limit on the staged `random-5:1250` root, which needs the downloaded KNNvKP tables |
| Input handling | `blood/fisher/check-input $C` | A stall or wrong reply on a redirected file or `/dev/null`, a diagnostic that differs from the control's, or a missing move at end of input while pondering |
| Three FEN readers agree | `scripts/checks/fen-comparison/run.py <manifest> --binary $C` | The candidate accepting, rejecting or reading a generated `position` command differently from the control's two reference readers |
| Agreement with the control | `python3 -B blood/compare/compare.py check $D` | A rules, bench or UCI difference from the control built at the pin |

The FEN comparison is the control's own tool, used unchanged. Build its readers from the pinned commit, then point it at the candidate:

```sh
control=8deb2807e876d4f432a8ace03ba0bf291c396149
mkdir "$D/control" && git archive "$control" | tar -xf - -C "$D/control"
python3 -B "$D/control/scripts/checks/fen-comparison/build.py" "$D/fen"
python3 -B "$D/control/scripts/checks/fen-comparison/run.py" "$D/fen/binaries.json" --binary "$C"
```

It needs Python 3.12 with `chess==1.11.2`, as its [instructions](../../scripts/checks/fen-comparison/README.md) say.

`scripts/check` at the pin runs no Blood command, and neither do the pre-commit hook or the Claude Code stop hook. Locally, nothing runs `blood/check` for you. Run it, and record the run.

### What `blood/check` does

In order:

1. Compares the control's paths with the pin: `git diff` of `Cargo.lock`, `Cargo.toml`, `GLOSSARY.md`, `crates`, `rust-toolchain.toml`, `scripts/check`, `scripts/checks` and `verification` against `8deb2807` must be empty.
2. Reads the source without the compiler: the workspace pins Blood 0.0.25 and lists exactly the seven packages, `package.lock` holds no outside package, every dependency is in the permitted table and has no other source or override, no file reaches a package its manifest does not declare, each file's namespace is its package, no file uses `extern` or `std.Unsafe`, no identifier uses wording the [glossary](../../GLOSSARY.md) bans in code, no narrowing conversion (`to_u8`, `to_i32` and the like) appears without a reason, and neither a `verification` path nor a `blood-lint.json` lint settings file sits inside the workspace, as a file or a symlink.
3. Runs `blood check` and `blood lint` with a new, empty store, offline, with `--frozen`. A lint warning fails the check. Advice, such as `large_copy_struct`, does not.
4. Runs each package's tests by name and reads the compiler's JSON report. It fails if a test belongs to another package, if any verdict was cached, skipped, refused or omitted, if a test stopped before all its cases, or if a test named in [`blood/guards/required-tests.json`](../guards/required-tests.json) did not run. Deleting a test, or replacing it with another, fails the check.
5. Builds `fisher.main` with `--release`, sends it `isready` and `quit`, and requires exactly `readyok` and exit status 0.

`blood/check source` runs steps 1 and 2 alone. [`blood/guards/README.md`](../guards/README.md) lists what the source check cannot see.

### In CI

The [`Blood experiment`](../../.github/workflows/blood.yml) workflow runs on every push and pull request to `blood`. It installs the Blood 0.0.25 release after checking its sha256.

| Job | Runs |
|---|---|
| `blood-check` | `blood/check self-test`, then `blood/check` |
| `blood-pondering-model` | `verification/models/pondering/check`: the TLC run of the model and its 24 replay inputs |
| `blood-witness` | One job each for `blood/oracles/check rules`, `blood/oracles/check search`, `blood/oracles/pondering`, `compare.py check` (its logs are kept as an artifact for seven days), and the transcripts job |
| `blood-witness`, transcripts | `blood/oracles/transcripts` on a release build, then `blood/fisher/check-input`, the unit tests of `blood/compare/` and `blood/strength/`, and the FEN comparison on both seeds |
| `blood-measure` | `blood/check coverage` and `blood/check mutation`, after `blood-check` |

No hosted run of the workflow is recorded. Until one is, every line of the [parity checklist](parity.md) rests on local runs. The control's own Check workflow runs on pull requests and on `main`, so a plain push to `blood` does not run `scripts/check` in CI. No ruleset requires the `Blood experiment` workflow.

## A run that executed

Blood stores test verdicts and reuses them. `blood test` then reports `ok` with `executed=0` and `cached=N`, without running anything. A stored verdict says the test passed once. It does not say the test passes now on this machine, and it takes almost no time, so it also spoils any timing.

A run counts as evidence when all three hold:

- `BLOOD_NO_VERDICT_CACHE=1` was set, or the store was new (`--db` on an empty directory).
- The summary shows `executed` equal to `picked`, and no `cached`, `skipped` or `refused` count above zero.
- The record names the command, what was tested and the summary.

`blood/check`, `blood/oracles/check` and `compare.py development` set this up themselves and read the counts from the runner's JSON report. A hand-run `blood test` does not.

"What was tested" is a commit, or a source snapshot named by its Git tree together with the SHA-256 of the release executable built from it. A result does not carry over to a later commit or snapshot. Repeat the run there.

For the control, `cargo test` always runs the tests it selects. It reuses compiled artifacts, which affects timing only. See [measurement](measurement.md#latency).

## Showing a check fail

A check that has never failed is not evidence. Before a result rests on a new check:

1. Copy the package to a temporary directory. Break the copy in the way the check exists to catch.
2. Run the check on the copy, executed, and confirm it fails for that reason and not for a compile error or a missing file.
3. Record the fault, the command and the failing summary on the ticket.
4. Delete the copy. A broken copy is never committed.

Guards follow the same rule through `blood/check self-test`. It builds a small workspace in a temporary directory and requires each of these to be rejected: a forbidden dependency, a dependency with another source or an FFI override, a wrong namespace, access to a package the manifest does not declare, a banned identifier, a narrowing conversion, an exception without a name and a reason, FFI and `std.Unsafe`, an outside package in the lock, a `verification` directory or symlink in the workspace, a lint settings file or a symlink to one, a required test that was deleted or replaced, a release executable that exits cleanly without answering `isready`, and a test report that claims a cached verdict. It then changes only a file a test reads and requires that test to fail with the source unchanged, and checks that the mutation and function-entry measurements count a package's own tests and no caller's.

`blood/oracles/transcripts` runs 338 registered tests, and not all of them test the candidate. A stand-in executable that only exits with status 77 fails both bench tests and 228 of the 335 transcript tests. The other 107 transcript tests pass without a working engine, and the FEN reference reader never starts it. The harness copies the executable when it starts: replacing the file during a run did not change what was tested.

The executable checks have their own negative controls, recorded on their tickets: a wrong executable must fail the binding probes of `blood/oracles/transcripts` (`.10`), a duplicate `bestmove`, extra output or bench counts on standard error must fail `compare.py check` (`.15`), a session that drops the owed move on `quit` or end of input must fail `blood/oracles/pondering` (`.15`), and a table read that takes too long must fail `blood/oracles/tablebase-timing` (`.14`).

## Guard counterparts

The control's guards are listed in the [guard inventory](../../docs/verification/guardrails/README.md). A counterpart below is what the port runs in its place. It is not a claim that the two reject the same faults: that claim is line G8 of the [parity checklist](parity.md#guards) and stays open.

| Control guard | Counterpart | What differs |
|---|---|---|
| `scripts/check`, pre-commit hook, stop hook | `blood/check`, run by hand | No hook runs it |
| Required CI jobs on pull requests to `main` | The `Blood experiment` workflow on the `blood` branch | No ruleset requires it. The branch opens no pull request to `main`, so the `main gates` ruleset never applies |
| `cargo fmt --check` | None | `blood fmt` answers "formatting is not implemented yet" in 0.0.25 |
| Compiler and Clippy lints | `blood check`, `blood lint`, and the narrowing check | No mapping exists from each Clippy lint to a Blood rule. `blood lint` did stop the check once, on a `catch` arm that discarded a failure (`empty_catch_swallow`) |
| Forbidden `unsafe` | The source check rejects `extern` and `std.Unsafe` | A token scan, not a compiler lint |
| `#[expect(lint, reason)]`, never `#[allow]` | `// glossary-allow: <word> -- <reason>` and `// narrowing-allow: <name> -- <reason>` on the line or the line before | A `blood-lint.json` file could disable lint rules with no reason. The source check rejects one |
| Cognitive complexity of 8 | None | |
| `unreachable_pub` | None | Declarations of `search` stayed public by accident until snapshot C and no check noticed |
| Crate dependencies | The permitted table in `blood/guards/source.py`, copied from the control's | The copy can drift from the control's table. Nothing compares them |
| Deep modules, module names, parent imports | `pub` and `priv` in the language. No check of names | The port exposes more than the control. See [architecture](architecture.md#where-the-port-differs-from-the-control) |
| Crate source paths | The workspace must not contain a `verification` path | Nothing shows that every `.blood` file is compiled or that a test reads only permitted inputs. The oracle and comparison workspaces are not checked |
| Development-only reference | shakmaty is used only by the Rust program under `blood/oracles/reference/`, which no package can depend on | By construction, not by a check |
| Glossary | The source check reads the banned wording from `GLOSSARY.md` | Splits identifiers into words itself, apart from `cargo xtask glossary` |
| Evidence of behaviour | The behaviour lines of the [parity checklist](parity.md#behaviour) | |
| Test ownership | The runner requires every test's name to start with its package | |
| Mutation testing, proofs, reviewed equivalents | `blood/check mutation` | Flips `==` and `!=` and constant boolean function bodies, and by default tries the first three candidates in each package. cargo-mutants generates many more kinds. No list of reviewed equivalents |
| Region coverage floors | `blood/check coverage` | Reports which functions a package's own tests entered, three per package by default. A function entered once counts whatever its branches do. No floor |
| `cargo deny` | The lock must hold no outside package, and Blood runs offline with `--frozen` | Nothing checks the Blood toolchain or its standard library against an advisory list |
| Protected paths and `Guard-Change:` | None for `blood/` | `.githooks/protected-paths` does not list `blood/`, so a change to `blood/check`, `blood/guards/` or `blood/oracles/` needs no `Guard-Change:` line. A workflow under `.github/workflows/` does |
| Pondering model | The 24 schedules replayed through the candidate's session, `blood/oracles/pondering` on the built executable, and the unchanged TLC run in the workflow | The replay drives the session's dispatcher with scripted events. It does not exercise the input reader or the scheduling of the search worker |
| FEN comparison workflow | The same tool with `--binary`, by hand and in the transcripts job | No hosted run yet |
| Weekly published suite | The rules test with `FISHER_PERFT_DEPTHS=6,5,7,5,5,5`, by hand | No schedule runs it |
| Syzygy witnesses on downloaded tables | The tablebase test with `FISHER_BLOOD_SYZYGY_DOWNLOAD` set to the verified download | By hand |
| Ponder match | [`strength/tools/check-ponder-match`](../../strength/tools/check-ponder-match) takes any executable | Four games played by hand. No workflow runs it for the candidate |
| Real-clock match, clocked SPRT | [`blood/strength/check-clock-match`](../strength/README.md#real-clock-match) and [`blood/strength/clocked-sprt`](../strength/README.md#clocked-sprt) | Both build the candidate from a commit. Neither has run on one |

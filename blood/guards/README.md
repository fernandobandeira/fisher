# Blood checks

Run from the repository root with Blood 0.0.25, Clang, and Python 3.10 or later on PATH.

```sh
blood/check source
blood/check self-test
blood/check
blood/check coverage
blood/check coverage --limit-per-package 0
blood/check mutation
blood/check mutation --limit-per-package 0
```

The experimental workflow runs on pushes and pull requests targeting the `blood` branch. It downloads the upstream Linux x86-64 release archive and checks its pinned SHA-256 before unpacking it. The workflow runs the controls and the engine checks first. Separate jobs then measure coverage and mutation. The independent rules, search, pondering, full executable transcript, and pinned-engine comparison jobs run alongside those checks, with the comparison logs available as a workflow artifact. Another job runs the existing TLC model and checks the 24 exported replay inputs. The Rust checks run through their existing entry points.

The transcript job reuses its Blood release executable for `blood/fisher/check-input` and for the pinned [FEN comparison](../../scripts/checks/fen-comparison/README.md). The input check covers redirected stdin, exact rejection diagnostics, and EOF during pondering. The FEN comparison builds the Rust readers and uses the fixtures from the pinned control, then substitutes the Blood release with `--binary`. Both seeds run 87,000 commands each. The comparison checks the Blood binary's rejection verdicts and compares the positions reached by the two Rust readers. It cannot see the position reached by Blood. The job also runs `python3 -B -m unittest discover -s blood/compare` and `python3 -B blood/strength/test_strength_match.py` in the existing Python 3.12 virtual environment.

## What the checks establish

The comparison uses Rust revision `8deb2807e876d4f432a8ace03ba0bf291c396149`. The source check compares the tracked Rust engine, checking scripts, glossary, and verification data with that revision. A local path named `verification` inside the Blood workspace is rejected, including symlinks and differing case, so tests use the pinned fixtures outside it. Blood's seven engine packages use the dependency directions from the Rust boundary table. The Blood check rejects other manifest sources, dependency overrides, an unexpected namespace, symlinks in package inputs, and visible references across undeclared package edges.

Blood source identifiers, including identifiers in string interpolation, are checked against the existing glossary. A same-line or preceding-line `// glossary-allow: <phrase> -- <reason>` records a terminology exception. Calls named `to_i8`, `to_i16`, `to_i32`, `to_u8`, `to_u16`, `to_u32`, `to_isize`, and `to_usize` require a checked conversion or an explicit same-line or preceding-line `// narrowing-allow: <method> -- <reason>` describing the bound. The source guard also rejects direct `extern` and `std.Unsafe` use.

The engine check runs the compiler and linter, then runs the tests for each package separately before building `fisher.main` in release mode. It sends `isready` and `quit` to the binary and requires exactly one `readyok` line and a successful exit. The test runner uses a temporary store and disables verdict reuse. Its JSON report must account for each picked case in each package. The fixture control changes a temporary file with the Blood source head held constant and requires an assertion failure followed by a pass after restoration.

The test strength commands edit temporary copies and use only tests selected for the owning package. Mutation flips equality operators and one-expression Boolean constants in the eligible named function bodies. An assertion failure records a kill. The output lists survivors and unresolved runs. Coverage probes one function at a time. The probe emits a marker and traps immediately to bound log output even in hot functions. The default for both commands uses the first three eligible candidates per package. A limit of zero tries every eligible candidate. The owner-test control demonstrates that the same caller evidence would otherwise conceal a survivor and an unobserved entry.

## Differences from the Rust guards

| Rust control | Blood coverage |
|---|---|
| Formatting, workspace lint inheritance, Clippy, cognitive complexity, visibility lints, and reasoned lint suppression | Blood type, ownership, and lint diagnostics plus the source checks above. The source check does not infer argument types, check sign changes to 64-bit types, prove bounds in exceptions, or cover all ways to bypass memory safety. |
| Root exports, private modules, alternate entry points, source ownership and test-only references | Exact workspace and package roots, allowed direct edges and qualified-access/import checks. Compiler visibility still applies. The lexical guard does not resolve aliases, inferred receivers, generated exports, or all possible source inputs. It does not audit the separate comparison and oracle workspaces. |
| LLVM region coverage and reviewed floors | Observed function entries only. The default probes a small sample. Generated functions, contracts, and declarations which the instrumentation cannot identify are outside the eligible set. No reviewed floor is applied. |
| Whole-workspace mutation, equivalence proofs, and reviewed survivors | Two small operator families. No exhaustive mutation set, equivalent-mutant adjudication, reviewed survivor proofs, or Rust watchdog and shard reconciliation. |
| Dependency advisories and source policy | Frozen empty external lock and workspace-only dependencies. No advisory scan of the Blood compiler or standard library. |
| Guard change reviews, repository integrity, pre-commit and stop checks | The experimental workflow and explicit local commands. The Rust hook, protected-path, and branch-policy files do not define Blood-specific review or enforcement. |
| Published weekly suites, independent reference comparisons, Syzygy witness downloads, pondering model replays, transcripts, bench signatures, and clocked matches | Package tests run with the existing fixtures available. CI also runs the independent rules and search witnesses, the pondering model and executable checks, the full executable transcripts, the release input check, both FEN comparison seeds, the pinned-engine comparison, and tests of the comparison and strength tools. Syzygy witness downloads, the weekly Rust suite, and real-clock matches have separate entry points. |

The compiler and verifier are shared across local checks and CI. The deliberately broken copies in `blood/check self-test` check whether those guards fail for the intended reasons.

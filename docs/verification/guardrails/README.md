# Guardrails

A guardrail catches a failure or makes it visible to the owner. Before merging, the change must pass the required checks and receive the review required by its tier.

- [Checks before handoff and merge](#checks-before-handoff-and-merge) — Catch failures before work is committed, handed back or merged.
- [Code shape](#code-shape) — Make Rust code easier to read and check.
- [Crate boundaries](#crate-boundaries) — Give each capability a clear owner behind a small, deliberate interface.
- [Vocabulary](#vocabulary) — Use names that mean the same thing across crates.
- [Evidence of behaviour](#evidence-of-behaviour) — Test claims about the engine against independent evidence.
- [Strength of the tests](#strength-of-the-tests) — Make each crate’s unit and integration tests defend its own code.
- [Dependencies](#dependencies) — Check third-party dependencies even when an implementation change is small.
- [Guarding the guards](#guarding-the-guards) — Make changes to what passes easy for the owner to find and review.
- [Review](#review) — Focus the owner’s review on claims, interfaces and guards.
- [Deferred guardrails](#deferred-guardrails) — Revisit checks when their adoption triggers occur.

## Checks before handoff and merge

Catch failures before work is committed, handed back or merged.

The `main gates` ruleset requires the Actions `check`, `mutation`, `coverage`, and `guard-change` jobs to pass for the pull request head. The branch may be behind `main`.

Draft pull requests report deferred proof checks under a separate job name. Marking ready for review starts the required [mutation proof check](mutation.md) on the same head.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| CI | Missing shared check results | [Check workflow](../../../.github/workflows/check.yml) | All PRs and pushes to `main`. Full mutation daily and on manual dispatch. Standard jobs also weekly |
| Syzygy cursed results | A cursed win or blessed loss differs from the committed WDL or DTZ witness | [KNNvKP witness test](../../../crates/tablebase/tests/syzygy.rs) in the Check workflow, using the [cached tables](../../../verification/fixtures/syzygy/README.md#the-download) | All PRs |
| Repository integrity | Changes to keys in the shared config other than per-branch settings, and changes that leave a new or different shallow boundary | [Exit comparison](../../../scripts/checks/check-repository-state.py) in `scripts/check` | Each commit and CI run |
| Git commands | Literal depth options on fetch, clone and pull, config writes without an explicit file or documented fixture call site, and init outside documented fixture call sites | [Git command check](../../../scripts/checks/check-git-commands), with the [literal forms and limits](../../../CODING_STANDARDS.md#git-in-fixtures) | Each commit and CI run |
| Pre-commit hook | Committing after a failed local check | [Pre-commit hook](../../../.githooks/pre-commit) | Every commit with the hooks installed |
| Claude Code stop hook | Ending a turn with unchecked changes | [Stop hook](../../../.claude/hooks/stop-check) | End of a dirty Claude Code turn |

The exit comparison reads the common config file directly. It compares the `include.path` key itself and does not follow it to compare the target file. It reports a change in the config path type, lists up to ten changed keys, and saves the exact starting config outside the repository with owner-only permissions for manual comparison. Per-worktree config is outside the comparison. A shallow repository can become complete without failing the check.

The required checks, real-clock match, and published suite install the checkout’s pinned Rust toolchain in a fresh Rustup home for each job.

See [merge gates](merge-gates.md) for the branch protections.

## Code shape

Make Rust code easier to read and check.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Formatter | Layout drift | [`cargo fmt --all -- --check`](../../../scripts/check) | Each commit and CI run |
| Workspace lint inheritance | A crate omitting the workspace lints | [`scripts/check`](../../../scripts/check) checks each manifest | Each commit and CI run |
| Compiler and Clippy lints | Discarded results, panic shortcuts, unchecked conversions and catch-all match arms | [Workspace lints](../../../Cargo.toml) via [`scripts/check`](../../../scripts/check) | Each commit and CI run |
| Forbidden `unsafe` | Code that bypasses Rust's safety checks | [Workspace lint](../../../Cargo.toml) and [ADR](../../decisions/0001-rust-with-unsafe-forbidden.md) | Each commit and CI run |
| Reasoned lint exceptions | Silent suppression with `#[allow]` | [Workspace lints](../../../Cargo.toml), [AGENTS.md](../../../AGENTS.md#guards) | Each commit and CI run |
| Cognitive complexity | Functions that exceed a complexity of 8 | [Workspace lint](../../../Cargo.toml), [threshold](../../../clippy.toml) | Each commit and CI run |
| `unreachable_pub` | Unnecessarily public items inside private modules | [Workspace lint](../../../Cargo.toml) | Each commit and CI run |

See [code shape](code-shape.md) for what each check contributes.

## Crate boundaries

Give each capability a clear owner behind a small, deliberate interface.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Crate dependencies | Edges outside the allowed directions | [Boundary table](../../../scripts/checks/check-crate-boundaries) | Each commit and CI run |
| Deep modules | Direct public module declarations at the library root and alternate library entry paths | [`cargo xtask interfaces`](../../../crates/xtask/src/interfaces.rs), [`lib.rs` path check](../../../scripts/checks/check-crate-boundaries), [interface rules](../../../CODING_STANDARDS.md#crate-interfaces) | Each commit and CI run. Macro-generated exports and re-exports in review |
| Module names and parent imports | Numbered parts, generic bucket names and parent glob imports in production code | [`cargo xtask interfaces`](../../../crates/xtask/src/interfaces.rs), [scope and exceptions](crate-boundaries.md#module-names-and-parent-imports) | Each commit and CI run. Module responsibilities in [review](../../process.md#reviewing-new-and-split-modules) |
| Crate source paths | Uncompiled Rust files under `crates/*/src/`, symlinks under `crates/`, and inputs outside the target’s crate, its own build output, and the shared data exceptions | [`scripts/checks/check-source-paths`](../../../scripts/checks/check-source-paths) and its `--self-test` fixtures | Each commit and CI run |
| Development-only reference | Shipping the independent chess reference as an engine dependency | [`shakmaty` dependency check](../../../scripts/checks/check-crate-boundaries) | Each commit and CI run |

See [crate boundaries](crate-boundaries.md) for the permitted dependencies and interface review.

## Vocabulary

Use names that mean the same thing across crates.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Glossary | Banned wording in identifiers | [Glossary](../../../GLOSSARY.md) and [`cargo xtask glossary`](../../../crates/xtask/src/glossary.rs) | Each commit and CI run |

## Evidence of behaviour

Give each claim about what the engine does an observation that could prove it wrong, from a source other than the implementer.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Independent expected values | Tests that attest to the implementer's own output | [`verification/expectations/`](../../../verification/expectations/README.md), [evidence rules](../evidence.md) | Tests each commit and CI run. Provenance in review |
| Published perft | Differences from published perft counts or sums of those counts | [Expected counts](../../../verification/expectations/perft/perft.epd). [Rules perft](../../../crates/rules/tests/positions.rs) in `shallow_perft_matches_published_counts` and `perft_at_selected_depths`. [Search at depth one](../../../crates/search/tests/search.rs) in `depth_one_counts_each_legal_move_from_the_published_positions`. [Plain minimax](../../../crates/search/src/tests/plain_minimax.rs) in `node_count_matches_published_perft_at_two_plies` and `node_count_matches_published_perft_at_four_plies` | Shallow perft, depth-one search and two-ply plain minimax in `scripts/check`. Deep perft and four-ply plain minimax in the weekly published suite |
| Published mates | Incorrect mate distances or a best move that differs from the published move | [`first_ten_published_mates_in_two` and `all_published_mates_in_two`](../../../crates/search/tests/search.rs); the reference that looks past the horizon in [`the_reference_finds_every_published_mate_in_two_at_depth_three`](../../../crates/search/src/tests/past_the_horizon/mates.rs) | First ten in `scripts/check`. All 100, and the reference's pass at depth 3, in the weekly published suite |
| Weekly published suite | Differences from published perft counts or mates, disagreements with test-only plain minimax or between ordinary and interruptible search, and principal variations that fail shakmaty replay | [Published suite workflow](../../../.github/workflows/published-suite.yml), [suite script](../../../scripts/checks/check-published-suite) | Weekly and on manual dispatch |
| Weekly real-clock match | Missing parts, wrong openings or colors, losses on time, abnormal endings, illegal or incomplete PGN records, missing match completion and unrecognized fastchess output | [Real-clock match workflow](../../../.github/workflows/clock-match.yml) | Weekly and on manual dispatch |
| Ponder match | Engine errors and exits, shutdowns that are not clean, illegal best moves and ponder moves (also in reply to `stop`), losses on time, a `bestmove` sent while pondering before `ponderhit` or `stop`, a `bestmove` that answers no outstanding `go`, a `bestmove` more than 250 ms after `stop`, engines that do not declare `Ponder`, and runs with no `ponderhit` or no `stop` after a missed ponder move | [Ponder match script](../../../strength/tools/check-ponder-match), [fixtures](../../../strength/tests/test-check-ponder-match) | By hand before a change to pondering merges (D109 of fisher-r6y). Fixtures in `scripts/check` |
| Pondering model | In a TLA+ model of a session with at most two accepted `go` commands: a `bestmove` after `go ponder` or `go infinite` before the command that may release it, at any limit including a zero one; a count of `bestmove` replies that does not match the accepted `go` commands, with one outstanding allowed; a `ponderhit` that releases a move it must leave held; a release by `stop`, `quit` or end of input that sends no `bestmove` or leaves the session in the wrong place; and a `position` or `go` accepted during a search. In the real session: a broken session rule on any of the 24 schedules taken from the model | [Model, limits and how to run it](../../../verification/models/pondering/README.md), [replay test](../../../crates/uci/tests/threaded_session/pondering_model.rs), [schedules](../../../verification/fixtures/pondering-replays.tsv), [Pondering model workflow](../../../.github/workflows/pondering-model.yml) | Replay test in `scripts/check`, and so in the required `check` job. TLC in its own workflow, on pull requests that change the session, the deepening worker, the model or these tests, and on manual dispatch. Only that workflow is outside the required checks |
| Seeded rules comparison with shakmaty | Differences in legal moves, resulting positions or check detection | [`legal_moves_and_resulting_positions_match_reference_games`](../../../crates/rules/tests/positions.rs) | In `scripts/check` |
| Search comparisons | Differences from plain minimax in scores or best moves, node counts outside the expected bounds, different results from ordinary and interruptible search when there is no interruption, or principal variations that fail shakmaty replay or plain minimax score checks | [Search tests](../../../crates/search/src/tests/comparison.rs), including `seeded_walks_at_depths_one_and_two`, `perft_positions_at_depths_four_and_five`, `last_position_of_each_seeded_walk_at_depth_four` and `all_published_mates_in_two_at_depth_four` | In `scripts/check`, including seeded walks. The weekly published suite compares the six perft positions, the last position of each seeded walk and all 100 published mate positions |
| The plain minimax that looks past the horizon | Differences from python-chess's reference, between its forms, or from the plain minimax before it inside the depth | [Its tests](../../../crates/search/src/tests/past_the_horizon/), [expected values](../../../verification/expectations/past-the-horizon/README.md) | By default on a small corpus. Nine ignored checks once in release from `scripts/check`. All 100 published mates at depth 3, the form with cutoffs inside the depth against the form with cutoffs past the horizon on the comparison corpus, and the moved comparisons and the checks of the transposition table with the reference standing in for the search, in the weekly published suite |
| UCI transcripts | Incorrect responses, process exits or search reports | [Transcript runner](../../../crates/fisher/tests/transcripts.rs), [expected transcripts](../../../verification/expectations/uci/sessions) | In `scripts/check` |
| FEN comparison | fisher's binary, the transcript runner and the session checker giving different verdicts on a generated `position` command, or the runner and the checker reaching different positions from it | [FEN comparison workflow](../../../.github/workflows/fen-comparison.yml), [scripts and limits](../../../scripts/checks/fen-comparison/README.md) | All PRs, pushes to `main` and manual dispatch. Not in the `main gates` ruleset |
| Bench signature | A changed depth-5 iterative deepening node count | [Signature test](../../../crates/bench/tests/signature.rs), [`fisher bench` and commit record](../../process.md#recording-the-bench-signature) | Signature test each commit and CI run. Commit record in review |
| Strength record | Unsupported claims about playing strength | [`strength/tools/measure` and records](../../../strength/README.md) | When claiming a strength change |

See [evidence of behaviour](behaviour-evidence.md) for what each check shows and when to run the full mate suite.

See [independent expected values](expected-values.md) for how those values are chosen and where they stop applying.

## Strength of the tests

Make each crate’s unit and integration tests defend its own code.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Test ownership | A caller’s tests supplying the evidence for a crate | [Mutation](../../../scripts/checks/check-mutants) and [coverage](../../../scripts/checks/check-coverage). The [dependency check](../../../scripts/checks/check-crate-boundaries) enforces allowed edges | Mutation and coverage runs. Dependencies in `scripts/check` |
| Mutation proofs | Invalid mutation configuration or reviewed proofs | [`scripts/checks/check-mutants --check-proofs`](../../../scripts/checks/check-mutants) | Every ready PR and push to `main` |
| Mutation testing | A crate’s own tests passing despite a behaviour change | [`scripts/checks/check-mutants`](../../../scripts/checks/check-mutants) runs each mutant’s tests through nextest with fail-fast and checks survivors against [reviewed equivalents](../../../.cargo/mutation-gate.json) | Whole workspace daily and on manual dispatch from `main` |
| Per-crate region coverage | Losing coverage supplied by a crate’s own tests | [`scripts/checks/check-coverage`](../../../scripts/checks/check-coverage), [reviewed floors](../../../.cargo/coverage-floors.json) | Full runs |

The [prose pilot](prose-ci.md) governs coverage exemptions. The proof check also runs on prose-only PRs. The weekly Check runs full coverage alongside that day's full mutation run.

See [mutation testing](mutation.md) for how the proof check and full mutation runs work. See [coverage](coverage.md) for floors and uncovered regions.

## Dependencies

Check third-party dependencies even when an implementation change is small.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Dependency advisories and sources | Known vulnerable dependencies and unauthorized sources | [`cargo deny`](../../../scripts/check), [configuration](../../../deny.toml) | Each commit and CI run |

## Guarding the guards

Make changes to what passes easy for the owner to find and review.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Protected paths and `Guard-Change:` | Changes to checking policy without a stated reason | [Protected paths](../../../.githooks/protected-paths), [commit-message hook](../../../.githooks/commit-msg), [Guard-Change workflow](../../../.github/workflows/guard-change.yml) | Commits with the hooks installed, pull requests into `main` (including retargeting), and pushes to `main` |

See [the `Guard-Change:` line](guard-change.md) for how the hook works and where it stops.

## Review

Focus the owner’s review on claims, interfaces and guards.

| Guardrail | What it stops | Where enforced | When |
|---|---|---|---|
| Review and tiers | Merging behaviour or commitments without the required review | [Process tiers](../../process.md#tiers) and [review](../../process.md#what-the-human-reads-in-order) | Prose only |
| Ticketed TODO | Deferred work with no owner-visible record | [Deferred work rules](../../../CODING_STANDARDS.md#deferred-work-tickets) | Prose only |

See [review](review.md) for how review tiers and ticketed work help the owner.

## Deferred guardrails

The [deferred checks](deferred.md) pair each guardrail fisher has considered with the change that would make it worth adopting, drawing on the [fuzzing and formal verification research](research/fuzzing-and-formal-verification.md).

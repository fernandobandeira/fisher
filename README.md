# fisher

A chess engine in Rust, built almost entirely by coding agents, and set up so that their work is checked by experiments instead of by reading every line.

Fisher plays chess over UCI using iterative deepening, alpha-beta pruning and evaluation by PeSTO's piece-square tables. The [acceptance record](docs/verification/uci-acceptance.md) documents the earlier random-play release's protocol sessions, perft counts and timed games.

Fisher is licensed under the [MIT licence](LICENSE).

## Set up a fresh clone

```sh
git config core.hooksPath .githooks                           # run the check before every commit
cargo install cargo-deny --version 0.22.0 --locked             # check dependency advisories and sources
scripts/check                                                 # run the local checks
```

The scripts use Python 3.9 or newer with `venv` for the crate boundary check and fixtures. On macOS, install it with `brew install python`. On Ubuntu, use `sudo apt-get install python3 python3-venv`. The pre-commit hook runs the local gate. Rust comes from [rustup](https://rustup.rs). The version is pinned in `rust-toolchain.toml`.

Running mutations with [`scripts/checks/check-mutants`](docs/verification/guardrails/mutation.md) requires Python 3.11 or newer for Cargo configuration parsing.

The first run of the clock match fixtures installs the pinned PGN replay library into a virtual environment under `target/clock-match-venv/`. Later runs reuse it if the installed library passes its integrity check and the requirements, helper, and Python major and minor versions still match.

If the RustSec refresh fails, the gate reports the date of the cached snapshot and uses it if its checkout is intact and the later of its HEAD commit time and last successful refresh is at most seven days old. After verifying the refreshed checkout, the gate records the refresh time and HEAD commit beside the checkout in Cargo's `advisory-dbs` directory. A refresh marker applies only to that commit. Missing, malformed or future-dated markers fall back to the commit time.

The checkout must configure the exact RustSec HTTPS origin. Global and system Git rewrites are accepted when the effective URL still points to the same RustSec repository. The gate rejects rewrites from local, worktree and command-scope config, including settings inherited through local config includes.

Set `CARGO_NET_OFFLINE=true` to check with a usable snapshot and cached Cargo dependencies. CI uses `FISHER_ADVISORY_DB_REFRESH_RESULT` (`success` or `failure`) to pass the outcome of its separate refresh step to `scripts/check`. The gate reads this variable only when `CI=true`. Local runs attempt their own refresh unless offline mode is set.

CI runs the local checks and coverage on pull requests, pushes to `main`, and weekly, with [a coverage exemption for qualifying prose edits](docs/verification/guardrails/prose-ci.md). The weekly run requires a successful RustSec refresh. Ready pull requests and pushes to `main` run the mutation runner's self-test and proof check. Full mutation runs daily and on manual dispatch from `main`. CI checks commit messages for `Guard-Change:` on pull requests and pushes to `main`.

A separate weekly workflow runs the approved deep perft, all 100 published mates, comparisons against plain minimax, one plain-minimax four-ply node-count test, the plain minimax that looks past the horizon on all 100 published mates at depth 3, and, in two parallel jobs, its form with cutoffs inside the depth against its slower form and the comparisons moved to it. Run `scripts/checks/check-published-suite` locally to run the same suite.

## Start work

Start by sizing the change you want to make. Follow the steps in [docs/process.md](docs/process.md).

## Find your way around

| If you are looking for | Start here |
|---|---|
| Engine code and public crate interfaces | [Architecture](docs/architecture/README.md) |
| Decisions about the engine and its code | [Architecture decision records](docs/decisions/README.md) |
| Evidence rules and what the checks cover | [Verification guide](docs/verification/README.md) |
| Expected answers and how they were derived | [Expectations by feature](verification/expectations/README.md) |
| Shared test inputs and the pondering model | [Verification files](verification/README.md) |
| How to run a match or read its results | [Strength guide](strength/README.md) |
| Local checks, CI helpers and maintenance commands | [Scripts guide](scripts/README.md) |

## Read

- [AGENTS.md](AGENTS.md): the rules every agent works under.
- [evidence rules](docs/verification/evidence.md): what counts as evidence that a change works.
- [docs/process.md](docs/process.md): the steps, the tiers, and what the human reads.
- [CODING_STANDARDS.md](CODING_STANDARDS.md): how a review comment becomes a check.
- [GLOSSARY.md](GLOSSARY.md): the vocabulary the build enforces.
- [How a chess engine chooses a move](https://www.bandeira.io/blog/how-a-chess-engine-chooses-a-move/) covers Fisher's first search, which used four-ply minimax and counted material.
- [How a chess engine looks further ahead](https://www.bandeira.io/blog/how-a-chess-engine-looks-further-ahead/) covers the subsequent addition of iterative deepening and alpha-beta pruning.

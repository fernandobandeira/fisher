# Compare Blood with the pinned Rust engine

Run these commands from the repository root. Use Python 3.9 or newer, Rust
1.99.1 through rustup, and Blood 0.0.25. Each command takes a **new** directory
outside the checkout. It saves command lines, wall times, exit statuses and
separate stdout and stderr logs there. The manifest records the pinned
revision, hashes and results. Keep the command log and both streams with any
reported measurement.

```sh
out=$(mktemp -d)
python3 -B blood/compare/compare.py control "$out/control"
python3 -B blood/compare/compare.py check "$out/check"
python3 -B blood/compare/compare.py development "$out/development" --pairs 3
python3 -B -m unittest discover -s blood/compare
```

## Correctness and bench

The control uses `git archive` of
`8deb2807e876d4f432a8ace03ba0bf291c396149` and Cargo's locked inputs. The
candidate build takes a copy of the current Blood sources. Run from a
consistent snapshot when another session is editing those sources.

- The rules probes check published perft counts at depth 3 on the six
  standard positions. They check each position in the staged legal-move
  order, including the starting FEN and hash and the UCI move, FEN and
  hash after every listed move. Use `--perft-depth 5` for a longer run.
- Both executables run one bench warmup and five timed samples in alternating
  order. Every per-position count and the sum must match on stdout across all runs.
  The samples include process start and exit. The ratio compares median
  nodes per second on the same machine. Record other work running on it
  when interpreting the times.
- The name, author and options must match in order, and stderr must be
  empty. Twelve deterministic UCI searches use the same six positions at depth 5
  and at a 1,000-node limit. The comparison allows `time` and `nps` to vary.
  It matches the rest of each response, including the depth, score, nodes,
  principal variation and ponder move. A single `readyok` must be the next
  reply at each readiness boundary, including after the final best move.
  After `quit`, the engine must reach EOF without another reply and exit
  successfully. A node-limited search may return a best move before a depth
  finishes. When bench is included, the depth-5 UCI node counts must also
  agree with bench.

Use `check --control-only` to qualify the Rust inputs, or select `--scope
rules`, `--scope bench`, or `--scope uci` to isolate a failure. To use an
external candidate, pass `--engine PATH` and, for rules, `--rules-probe PATH`.
The probe accepts a perft depth or `moves` as its first argument and a FEN
as its second argument. The full set of pinned UCI fixtures is run by the
[transcript oracle](../oracles/transcripts).

Use `--controlled-bench` to add a second measurement on the same source
snapshots. It takes the same number of samples for the default and controlled
pairs. All four executables must agree on every position's node count.

```sh
python3 -B blood/compare/compare.py check --scope bench --controlled-bench "$out/bench"
```

| Build | Default bench | Controlled bench |
|---|---|---|
| Pinned Rust | Cargo release at opt-level 3, host target defaults, default release overflow checks off | Release at opt-level 3, `-C target-cpu=generic`, `profile.release.overflow-checks=true` |
| Blood | `--opt=3`, Blood target defaults (`x86-64-v3` on x86-64), checked overflow by default | `--opt=3`, `BLOOD_CPU=generic`, checked overflow by default |

Explicit wrapping operations keep their semantics in all builds. Each compiler
uses its own target defaults for features and its own code generation and runtime.
The manifest records settings and binary hashes in `builds`, and reports the two
sets of samples and ratios in `bench` and `controlled_bench`.

The runner removes inherited `BLOOD_*`, `CARGO_BUILD_*`, `CARGO_PROFILE_*`,
`CARGO_TARGET_*`, `CARGO_INCREMENTAL`, `RUSTC_*`, `RUSTC`, `RUSTFLAGS`, and
`CARGO_ENCODED_RUSTFLAGS` before launching commands. The manifest records only the
names of the removed variables. The command log records the harness's explicit
overrides. Keep the output directory's ancestors and Cargo home free of Cargo
config files that would be loaded alongside the archived workspace config.

## Node-limited games

Install the dependencies and the pinned fastchess build described in the
[Fisher strength series instructions](../../strength/README.md#play-a-range-by-hand).
This command plays the first opening with colors exchanged at 1,000 nodes
per move, then runs the pinned series validator and identical-games check.

```sh
python3 -B blood/compare/compare.py series "$out/games"
```

The manifest records the opening range, node limit, executable hashes and the
game digest. Keep the PGN and match log. A replay uses the candidate hash
recorded by the play command.

```sh
python3 -B blood/compare/compare.py series "$out/replay" \
  --pgn "$out/games/games.pgn" --candidate-sha256 CANDIDATE_SHA256
```

Use the same `--first` and `--count` for play and replay. The PGN lets the
validator check the moves and results. The node limit comes from the play
command. The default range is a local exercise of the tooling. Fisher's
D80 procedure uses 100 opening pairs at 1,000,000 nodes per move. A claim
about strength requires the clocked SPRT described in the
[Fisher strength instructions](../../strength/README.md#clocked-sprt).

## Development edit timing

Each fresh build tree starts with one assertion for the published depth-1
perft count of the starting position. After that test builds and runs, the
same edit on each side adds the published depth-2 assertion. The harness
times the edited test, two unchanged runs, a deliberately wrong assertion,
and the restored assertion. Implementation order reverses on alternating
pairs.

Rust runs the test even when Cargo reuses its build. For Blood, the harness
uses the runner's JSON counts to distinguish actual execution from cached
verdicts. `BLOOD_NO_VERDICT_CACHE=1` forces execution for the edited run and
one unchanged run. Both implementations must execute and reject the faulty
assertion. A compiler error or reused passing verdict fails the trial.

The samples measure time from the test command to its verdict for this one edit
under each project's development defaults. Cargo's test profile inherits the
pinned dev settings and builds the Rust `rules` crate at opt-level 3. Blood's
`test` command defaults to development mode at O0. Build work, warm command
latency and cached verdicts are specific to these settings and this edit.

Agent timing requires a paired exercise with fresh sessions, the same model and
task, and a shared expected result. Record elapsed agent time, retries,
interventions and available cost separately. One slice on a machine shared with
other work gives a pilot result for that slice. See the
[measurement protocol](../docs/measurement.md#agent-effort).

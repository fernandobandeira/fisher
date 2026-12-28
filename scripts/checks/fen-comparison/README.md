# FEN comparison

These scripts send the same generated `position` commands to three readers and fail when the readers disagree:

- **fisher**, the release binary.
- **The transcript runner**, through the ignored test `fen_comparison_runner` in [`crates/fisher/tests/transcripts.rs`](../../../crates/fisher/tests/transcripts.rs).
- **The session checker**, through the ignored test `fen_comparison_checker` in [`crates/uci/tests/session_rules.rs`](../../../crates/uci/tests/session_rules.rs).

The readers disagree on a command when fisher rejects it and the runner does not (or the reverse), when the runner and the checker give different verdicts, or when both of those accept it and reach different positions.

The [FEN comparison workflow](../../../.github/workflows/fen-comparison.yml) runs the scripts on every pull request, on pushes to `main` and on manual dispatch.

## Run it locally

Use the pinned Rust toolchain and python-chess 1.11.2 in a fresh Python 3.12 virtual environment. CI uses CPython 3.12.16. From the repository root, with `$out` set to a directory outside the checkout:

```sh
python3.12 -m venv "$out/venv"
python="$out/venv/bin/python"
"$python" -m pip install --only-binary :all: --require-hashes -r strength/tools/clock-match-build-requirements.txt
"$python" -m pip install --no-build-isolation --no-deps --require-hashes -r strength/tools/clock-match-requirements.txt
"$python" scripts/checks/fen-comparison/build.py "$out"
"$python" scripts/checks/fen-comparison/run.py "$out/binaries.json"
```

The two installs use the clock match's hash-pinned lists: setuptools first, then python-chess 1.11.2, built with that setuptools.

`build.py` builds the three readers in release mode from the checkout it sits in, copies them to `$out` and lists their paths in `$out/binaries.json`. `run.py` sends 87,000 commands for seed 1 and 87,000 for seed 2. Do not pass `-I` to Python: the scripts import each other from their own directory.

A seed with no disagreement prints one line:

```text
Seed 1: 87,000 commands agree, SHA-256 <digest of the commands sent>
```

Two runs sent the same commands when their digests match. The exit status is 0 only when both seeds agree.

## Reuse generated commands

By default, `run.py` generates the commands afresh. To reuse a verified stream locally, create a directory outside the checkout and pass its physical path. Run the last command again to use the saved entry.

```sh
mkdir -m 700 "$out/commands"
cache=$(cd "$out/commands" && pwd -P)
"$python" scripts/checks/fen-comparison/run.py "$out/binaries.json" --cache-dir "$cache"
```

Each entry contains at most 20 MiB of raw UTF-8 command bytes, with seed 1 followed by seed 2. LF alone separates commands. In particular, NUL, U+0085 and U+2028 are part of the command bytes. The comparison checks the size, SHA-256 and framing for both seeds against the [independently recorded identities](../../../verification/expectations/fen-comparison/identities.tsv) before sending any restored bytes to the readers. It still sends 29 batches of 3,000 commands per seed.

The cache key covers those identities, the verified generator and its inputs, the scripts that batch and write the generated commands, and the running Python version and build, platform, `random` implementation and installed `chess` source. The identities were recorded with CPython 3.12.15 and verified on hosted CPython 3.12.16. Each runtime has its own cache address.

The comparison generates commands directly when `--cache-dir` is omitted or the runtime metadata needed for a cache key is unavailable.

A missing, stale, damaged or inaccessible entry sends the run back to Python to generate the commands. Cache diagnostics go to stderr. The original stdout still reports agreement and digests or the first disagreement per seed. A changed committed input or a different fresh digest leaves the cache unwritten and the freshly generated commands go to the readers. Only a complete agreeing run with matching identities can save. For local storage, use a new directory or remove the affected entry if an existing entry is damaged. `--fresh` forces generation and can prime an empty directory.

In Actions, pushes to `main` generate fresh and prime the cache for pull requests. Pull requests try an exact restore. The workflow gives cache transfers their own time limits and the comparison proceeds with fresh generation after a restore error. On a branch, dispatch the workflow with `commands=cold` to generate and save, then with `commands=warm` on the same revision to try that entry. The dispatch key includes the revision so these runs can measure reuse before the change reaches `main`.

Run the command-cache tests with the same Python environment:

```sh
"$python" -B -m unittest discover -s scripts/checks/fen-comparison -v
```

## Replay a disagreement

When the readers disagree, the run prints the command as a JSON string and each reader's verdict, for example:

```text
Seed 1, command 4812 disagrees
Command (JSON): "position startpos moves e2e4+"
  fisher: no rejection
  transcript runner: reject "illegal move e2e4+"
  session checker: reject
```

It then sends that command alone to fresh processes, minimizes it and prints the minimized command in the same form under `Minimized disagreement, replayed in fresh processes`.

To replay a printed command, build the readers and pass the JSON string as printed, double quotes included, inside single quotes:

```sh
"$python" scripts/checks/fen-comparison/run.py "$out/binaries.json" --replay '"position startpos moves e2e4+"'
```

The replay prints the three verdicts and exits with status 1 if the readers disagree and 0 if they agree.

- **Build the revision the workflow built.** For a pull request that is GitHub's test merge commit of the head into its base (`refs/pull/<number>/merge`), not the head alone.
- **`--binary <path>`** replaces fisher with another binary and keeps the same runner and checker. Use it to try a fix or a build of another revision.
- **Commands are printed as JSON** because they can contain tabs, control characters and spaces outside ASCII.

Reading the verdicts:

| Verdict | Meaning |
|---|---|
| `no rejection` | fisher printed no `info string position rejected:` between the command and `readyok`. |
| `info string position rejected: <reason>` | fisher rejected the command. |
| `accept <FEN>` | The runner or the checker set up this position. |
| `reject` | The runner or the checker refused the command. The runner adds its reason. |
| `ignored` | The runner or the checker found no `position` command in the input. |

The output calls the pattern of verdicts a signature: whether fisher rejected, the runner's verdict, the checker's verdict, and whether their positions match. The minimizer keeps a changed command only if it gives the same signature when sent alone to fresh processes.

If the output says a command `produced a different signature in fresh processes`, the disagreement did not replay. In a full run each reader takes 3,000 commands in one process. A replay starts fresh processes for one command.

## Limits

- **fisher is judged by its rejections alone.** The comparison never sees the position fisher reaches, and it cannot tell a command fisher accepts from one fisher ignores. A fault that makes fisher reach a different position from a command no reader rejects goes unseen. The owner accepted this on 2026-11-30 so that `uci` exports nothing for the comparison (fisher-cke).
- **The runner and the checker are compared on four FEN fields:** piece placement, side to move, castling rights and the en passant square. The session checker keeps no halfmove clock or fullmove number, so a fault in either shows only if it changes a verdict.
- **No reader is searching** when it reads a command.
- **Agreement is not correctness.** Nothing outside the three readers judges a command. Stockfish is not consulted. The runner and the checker both hold their positions in shakmaty. Readers that are wrong in the same way agree.
- **Only seeds 1 and 2 run,** 174,000 commands in all. No command contains a line feed or a carriage return.
- **The commands are fixed only while their inputs are.** They depend on `generate.py`, Python's `random` module, python-chess and the positions listed under [Sources](#sources). The digest shows whether a change to any of them changed the commands.
- **A seed stops at its first disagreement,** so a run reports at most one per seed.
- **Minimization can produce a longer command.** For a `position fen` command the minimizer first tries a placement with only the two kings, which can be longer than the one it replaces: `7k/8/8/8/8/8/8/K7` can become `4k3/8/8/8/8/8/8/4K3`. It then removes words, characters and pieces. It tries up to 400 candidates.
- **A reader that fails names no command.** If a reader exits with an error, takes more than 60 seconds or prints something unexpected, the run ends with `FEN comparison could not complete: <reason>` and a failing status. It names neither the command nor a minimized form.

## Sources

- **The rule.** The owner chose reader disagreement as the only failure on 2026-11-30 (fisher-cke.1), and chose to judge fisher by its binary the same day (fisher-cke). fisher-t4d added the workflow.
- **The generator and the minimizer** come from the FEN pilot of 2026-11-28 (fisher-6bx), as rebuilt for the planted-fault trial (fisher-cke.1).
- **The seeds and the count** are those of the baseline recorded on fisher-cke.1: seeds 1 and 2, 87,000 commands each, no reader disagreement at `cddd8b6`. The baseline's commands have not been compared with the workflow's.
- **The positions.** The generator plays random legal moves from the starting position, the positions in [`verification/expectations/perft/perft.epd`](../../../verification/expectations/perft/perft.epd) and the accepted FENs in [`verification/expectations/fen-verdicts/verdicts.tsv`](../../../verification/expectations/fen-verdicts/verdicts.tsv) that python-chess can set up. It then makes one to three random edits to most commands and leaves the rest unchanged.
- **[python-chess 1.11.2](https://pypi.org/project/chess/1.11.2/)** plays those moves and judges nothing.

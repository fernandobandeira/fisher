# FEN fuzzing harness, rebuilt for the planted-fault trial (fisher-cke.1)

A rebuild of the fisher-6bx pilot harness (results comment "Pilot results,
2026-11-28", saved here as `ref/pilot-results.md`). It is a plain generator
with a differential runner over fisher's reader, the transcript runner, the
session checker and the fisher binary, screened by Stockfish 19. It is not
cargo-fuzz, and nothing in it is committed to fisher.

## Where the code came from

The pilot's scripts were lost with its scratchpad. Its session transcript
(`28bba7cb…`, found with `deja search "fen fuzzing pilot generate.py"`) still
held every `Write` and `Edit` of them, and the `sed` edits made later. 
`pilot-original/` holds the six scripts rebuilt from the `Write`/`Edit` calls
alone. The working copies here add the pilot's three later `sed` fixes and
the path changes listed under "Departures".

Check that seeds 1 and 2 mean what they meant: all 17 commands quoted from
`runs/inv-1.jsonl` and `runs/inv-2.jsonl` in the pilot's analysis output occur
in the regenerated streams. The long, unminimized ones are among them, for
example seed 1 batch 19 (`… d7c8R`) and seed 2 batch 8 (`… e8a8`). That needs
python-chess 1.11.2 and the CPython 3.9 `random` module (`.venv`). It also
needs the seed roots as they were at `bacc6e2`: `verdicts.tsv` has changed on
main since, so `roots/` holds `git show bacc6e2:` copies of
`expectations/perft.epd` and `expectations/fen-verdicts/verdicts.tsv`.

`earlier-attempt/` is an earlier rebuild from today. It is kept for the record
and is not used: its minimizer runs the bare-kings step twice, and it lacks
the pilot's `--test-threads=1` and `@@` parsing fixes.

## Files

| File | What it does |
|---|---|
| `apply_shims.py <tree> [--check \| --revert]` | Appends the uncommitted shims to a fisher source tree, or removes exactly what it appended. |
| `build.py <tree> <out>` | Builds the three shim test binaries and the release fisher binary, copies them to `<out>/bin`, and writes `<out>/binaries.json`. |
| `generate.py` | The pilot's generator: random legal games from the roots, cut into FEN plus moves, then 1–3 of 22 weighted mutation operators. |
| `readers.py` | Runs a batch through the three shims and the fisher binary, and through Stockfish (12 processes, with the sentinel). |
| `run.py <seed> [seconds]` | One invocation. Writes `inv-<seed>.jsonl` (every difference) and `inv-<seed>.summary.json` to `$FUZZ_OUT`. |
| `minimize.py`, `replay.py`, `analyze.py` | The pilot's minimizer (keeps the signature, fresh Stockfish per check), its fresh-process replay, and its grouping. |
| `differences.py <out.json> <jsonl>…` | Groups differences by signature and keeps the shortest command per group. |
| `minimize_groups.py <groups.json> <out.json>` | Minimizes each group's example in parallel and replays it in fresh processes. |
| `classify.py <groups.json> [<minimized.json>]` | Labels each group with a decided class, `UNDECIDED`, or `READER-DISAGREEMENT`. |
| `compare_baseline.py <baseline/runs> <new/runs> <out.json>` | Phase 2. Lists the signatures a new run has that the baseline does not, over the common prefix of each seed's stream. |
| `pr213_classes.py <out.json> [N]` | Finds the seed commands in the five PR #213 classes, runs them again, and counts reader disagreements per class. |
| `baseline/` | The clean run at `cddd8b6`. See `baseline/RESULTS.md`. |

## Running it on a tree

```sh
H=<this folder>; T=<fisher source tree>; OUT=$H/work/<label>
python3 $H/apply_shims.py $T                 # uncommitted; --revert removes them
python3 $H/build.py $T $OUT                  # copies the binaries into $OUT/bin
export FUZZ_MANIFEST=$OUT/binaries.json FUZZ_OUT=$OUT/runs
(for s in 1 2; do $H/.venv/bin/python -I $H/run.py $s 600 > $OUT/runs/inv-$s.log 2>&1 & done; wait)
$H/.venv/bin/python -I $H/differences.py $OUT/groups.json $OUT/runs/inv-1.jsonl $OUT/runs/inv-2.jsonl
$H/.venv/bin/python -I $H/compare_baseline.py $H/baseline/runs $OUT/runs $OUT/new.json
# minimize and replay only the new groups:
$H/.venv/bin/python -I $H/minimize_groups.py $OUT/new-groups.json $OUT/minimized.json
$H/.venv/bin/python -I $H/replay.py '"<minimized command as a JSON string>"'
```

`mkdir -p $OUT/runs` first. Python must be the venv's, with `-I`.

## The shims (`apply_shims.py`)

They only append code. They are the pilot's text, with one change: fisher's
`setup_position` now returns `(Position, Arc<[Position]>)`, so the fisher shim
takes the first element. Every other entry point kept its pilot-time signature
at `cddd8b6`, PR #213 included:

- **fisher** (`crates/uci/src/lib.rs`, `session.rs`, new `tests/fuzz_shim.rs`): a hidden
  `uci::fuzz_position(line)` calls `command::parse_command`, then `setup_position`.
  It returns `to_fen()` plus `|ep-legal` or `|ep-none`, meaning whether a pawn
  has a legal move to the en passant square. The comparison drops a square with
  no legal capture.
- **Transcript runner** (`crates/fisher/tests/transcripts.rs`): `command_tokens`, then
  `reference_command`, then `reference_position`, then `Tracked::fen()`. That is
  `track_line` with no search running.
- **Session checker** (`crates/uci/tests/support/session_rules.rs` and `session_rules.rs`):
  `command_tokens`, then `recognized_command`, then `position`, written with
  shakmaty `EnPassantMode::Legal`. That is `Model::command` with no search
  running. The checker keeps no clocks, so it is compared on four fields.
- **fisher binary**: sent `<command>\nisready\n`. An `info string position rejected` before
  `readyok` means a rejection.

The shim tests are run directly as `<binary> --ignored --exact <name> --nocapture`.
`threaded_session.rs` also includes `support/session_rules.rs`, and with the shim
it would fail on the dead-code lint. Only the `session_rules` target is built.
Never run `scripts/check` with the shims applied. Revert them first.

## Departures from the write-up

1. **Paths and binaries.** The pilot read binaries from its scratch clone. Here
   `build.py` copies them per run, and `readers.py` reads them from
   `$FUZZ_MANIFEST`. Output goes to `$FUZZ_OUT`.
2. **Roots pinned to `bacc6e2`.** Reading current `verdicts.tsv` would change what
   the seeds generate.
3. **Run length.** Each invocation runs 600 s, as in the pilot. The readers are
   faster now, so a run reaches more batches than the pilot's 23. The first
   69,000 commands of each seed are the pilot's. Phase 2 compares on the
   common prefix (see `compare_baseline.py`).
4. **Grouping, minimizing and classifying are scripted.** The pilot did these
   by hand with `analyze.py` and `minimize.py`. `differences.py`,
   `minimize_groups.py` and `classify.py` call the same signature and minimizer.
5. **Analysis imports without binaries.** `readers.py` accepts a missing
   manifest, so the analysis scripts run without one.

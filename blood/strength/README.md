# Local strength tests for the Blood port

Use a checkout containing the committed Blood candidate and the Rust control
at `8deb2807e876d4f432a8ace03ba0bf291c396149`. Put Blood 0.0.25,
Rust 1.99.1, Python 3.9 or later, and fastchess alpha 1.8.3
(`d7b47e8`) on your path. Install fastchess with the
[pinned installer](../../strength/tools/install-fastchess). The real-clock
match also needs `chess==1.11.2` from the [hash-pinned requirements](../../strength/tools/clock-match-requirements.txt)
and their [build requirements](../../strength/tools/clock-match-build-requirements.txt).

Both commands resolve the candidate to a full commit ID and build the engines
in fresh temporary directories. The Blood release build uses the candidate's
committed workspace and lock file and the control's verification assets.
Cargo builds the Rust control with its pinned toolchain and lock file.
Both builds use release defaults with compiler and profile overrides such as
`BLOOD_CPU`, `RUSTFLAGS` and `CARGO_PROFILE_RELEASE_*` removed from their
environment. Use a Cargo home and an evidence directory whose ancestors are
free of external Cargo configuration. The adapter refuses such configuration
before building either engine. Blood builds an executable named `fisher`, then
copies it into the evidence directory as `measured`.
Each build record keeps its commit, compiler version, executable SHA-256,
release settings and the names of ignored environment variables. Keep the
exact binaries with the recorded command and game artifacts.

## Clocked SPRT

```sh
control=8deb2807e876d4f432a8ace03ba0bf291c396149
candidate=$(git rev-parse HEAD)
blood/strength/clocked-sprt "$candidate" "$control" no-loss 1 20 /tmp/blood-sprt
blood/strength/clocked-sprt --pgn /tmp/blood-sprt/games.pgn \
  "$candidate" "$control" no-loss 1 20 /tmp/blood-sprt-replay
```

The [pinned SPRT procedure](../../strength/tools/clocked-sprt.md) applies.
The opening order is seeded by the two full commit IDs. Engine names in the
PGN carry those IDs. The no-loss test plays at `10+0.1` with bounds of
−10 and 0 Elo. Replay uses the same IDs and opening range and builds no
engines. The pinned command also accepts `gain`, `--concurrency`,
`--syzygy-path`, `--previous-pgn` and `--opponent-view`.

## Real-clock match

```sh
blood/strength/check-clock-match "$candidate" /tmp/blood-clock
```

The candidate plays as `fisher-a` and the control as `fisher-b`. The
[pinned match](../../strength/tools/check-clock-match) plays 1,000 games
at `10/1` and checks the logs and replays the PGN. To run one scheduled
half, supply `--part 1` or `--part 2` and use a fresh evidence directory
for each under the same parent.

```sh
mkdir /tmp/blood-clock-parts
blood/strength/check-clock-match --part 1 "$candidate" /tmp/blood-clock-parts/clock-match-1
blood/strength/check-clock-match --part 2 "$candidate" /tmp/blood-clock-parts/clock-match-2
blood/strength/check-clock-match --join /tmp/blood-clock-parts /tmp/blood-clock-joined
```

Keep `measured`, `opponent` and their JSON build records with each part's
PGN, log and `part.json`. The Blood join hashes both binaries in each part
and requires matching commits and SHA-256 hashes per seat across the two
parts. It writes the verified identities to `engines.json` and delegates
schedule, log and PGN validation to the pinned judge. The SPRT judges
strength and the real-clock match checks play and game records.

## Adapter checks

With the real-clock requirements installed, run
`python3 -B blood/strength/test_strength_match.py`. The existing
`strength/tests/test-clocked-sprt` and
`python3 -I strength/tests/run-clock-match-fixtures` exercise the
unchanged arithmetic, validators and replay fixtures.

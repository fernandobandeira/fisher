# Independent Blood checks

Run from the repository root with Blood 0.0.25, the pinned Rust toolchain,
and Git revision `8deb2807e876d4f432a8ace03ba0bf291c396149` available locally.

```sh
blood/oracles/check rules
blood/oracles/check search
```

`scores` and `mates` run the two search tests separately. Each invocation
copies the needed Blood packages into a temporary workspace, disables verdict
caching and runs native release tests. The launcher rejects changes to the
selected expectations before running and supplies the bytes read from the
pinned revision. It prints wall time for the witness generator and the Blood
test command.

## Rules

The witness generator uses shakmaty 0.30.3 and the six published starts in
[perft.epd](../../verification/expectations/perft/perft.epd). It reproduces the
game generator in [positions.rs](../../crates/rules/tests/positions.rs), with
seeds 1–21 from the starting position and 1–4 from each other start. The same
move enumeration and random sequence choose a move for up to 128 plies per
game. FEN includes the target after every double pawn advance. The 64-bit
position hash includes an en passant square only when the capture is legal.

The Blood driver compares the legal move set, FEN and hash after every legal
move at every visited position. It also checks check status and the parsed
and played position at each ply, carrying forward Blood's result from playing
the chosen move. Rust supplies the witness data. Blood evaluates each
comparison through the Blood rules package.

## Search

The driver reads the active
[staged root scores](../../verification/expectations/past-the-horizon/iteration-17/active/root-scores.tsv)
derived by the independent python-chess minimax with PeSTO evaluation. It
requests all variations at each of the 42 staged depths with selective
search off, no transposition table entries and no Syzygy. It checks the root
score and all 625 root move scores, including the empty variations at
checkmate and stalemate. Scores, including mate distances and signs, are
compared by root move. Tied move order and node counts are outside this check.

The mate check runs the exact search at depth 4 on the 100
[Lichess positions](../../verification/expectations/mate-in-two/mate-in-two.tsv).
Each expected result is a win by checkmate in three plies with the published
first move.

## Release timing

```sh
blood/oracles/pondering "$engine"
blood/oracles/tablebase-timing "$engine" target/verified-syzygy
```

Use a release Fisher executable and the verified KNNvKP pair from
[`fetch-syzygy`](../../scripts/maintenance/fetch-syzygy). Both scripts run a
temporary copy of the executable and print its SHA-256. They check releases
against the 250 ms limit. Before sending a release, they drain bytes already
readable from stdout and reject an early `bestmove`, including an unfinished
reply at the read boundary. Depth reports are allowed where the case expects
search progress.

The tablebase check uses the pinned download manifest and `random-5:1250`
position. It verifies the download sizes and SHA-256 hashes before staging
the pair in a temporary directory. To prove the search uses DTZ at that root,
it changes the first byte in a separate copy of `KNNvKP.rtbz`. Like the pinned
Rust engine, the executable must report bad magic for that file and exit
with status 1 while stdin is open. The timing trials use the intact staged
pair and require `bestmove g2f3` after both `stop` and `ponderhit`.
Each release is also timed at `random-5:1242`. Its best DTZ moves in
`syzygy/search/root-ranks.tsv` exclude the move selected by WDL alone.

## Negative controls

Set `BLOOD_ORACLE_SOURCE` to a temporary copy of the Blood packages. For
example, flip a bit in the hash after playing a move, then confirm the rules
check exits 1 and identifies a successor hash mismatch.

```sh
negative=$(mktemp -d)
cp -R blood/rules "$negative/rules"
python3 - "$negative/rules/legal_moves.blood" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
source = path.read_text()
original = "    hash_legal_en_passant(mut next)\n    .Some(next)"
broken = "    hash_legal_en_passant(mut next)\n    next.hash = next.hash ^ 1\n    .Some(next)"
assert source.count(original) == 1
path.write_text(source.replace(original, broken))
PY
BLOOD_ORACLE_SOURCE="$negative" blood/oracles/check rules
rm -rf "$negative"
```

For search, copy `rules`, `search` and `tablebase` into the temporary directory.
In the copied search package, change the reported second variation score to
`.Centipawns(0)` in `finish_root` and return the second move as `best_move` from
`minimax` when the variation contains at least two moves. Run
`BLOOD_ORACLE_SOURCE="$negative" blood/oracles/check search`. The staged test
reports the changed root move score and the mate test reports the changed
first move.

In an isolated checkout, replacing a depth-three root-score row with the
depth-one row for the same position must fail before the score test runs.
A UCI stand-in can put `readyok\n` at the end of an 8,192-byte stdout read
and include `bestmove` or its first bytes in the same write. The release
checks must reject this before sending the release command or closing stdin.
For the DTZ control, build a temporary Blood tree with `by_dtz` in
`rank_moves` set to `.None` so ranking uses WDL. It must fail the DTZ
dependency check even when it returns `g2f3` within the timing limit.

Run results and negative controls are recorded on `fisher-38nd.11` and
`fisher-38nd.15`.

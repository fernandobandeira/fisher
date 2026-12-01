# The seldepth allowance

Staged on 2026-12-01 by fisher-esh.3 for fisher-esh.6, under fisher-r6y D144
and D151. The author implements none of fisher-esh.5 or fisher-esh.6. Nothing
here is active: fisher-esh.6 activates it, as [Activation](#activation) says.
fisher-esh.5 does not.

| File | What it holds |
|---|---|
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output: the spelling and place of `seldepth`, its value below the depth, and its absence from `info depth 0`. |
| [`selective-depth.uci`](selective-depth.uci) | A session that states N where the reference gives it exactly, and leaves it open past a mate. |

## What Stockfish 19 sends

Probed with the Homebrew arm64 build of Stockfish 19 (sf_19, `edb0d9d`), on
2026-12-01 ([`probes.txt`](probes.txt)):

- **The place.** `seldepth N` comes right after `depth D` and before
  `multipv`, in every searched info line, as `src/uci.cpp` line 659 writes it:

      info depth 3 seldepth 5 multipv 1 score cp 22 nodes 1128 nps 141000 hashfull 0 tbhits 0 time 8 pv e2e4 g8f6 b1c3

- **Every variation.** With MultiPV 3, each line of a finished depth carries
  its own `seldepth` (`startpos-multipv-3-depth-2`: 3, 4 and 3 at depth 2).
- **Below the depth.** After a mate in one, `depth 3 seldepth 2`
  (`mate-in-one-depth-3`), as fisher-esh.2 probed (D151).
- **No terminal line.** A root with no legal move gets `info depth 0 score
  mate 0` or `info depth 0 score cp 0` with no `seldepth`
  (`checkmated-root`, `stalemated-root`).
- **The count.** Stockfish sets its selective depth to `ply + 1` at each node
  of a principal variation, counting the root as ply 0 (`src/search.cpp`
  lines 781 to 783 and 1689 to 1691), so after one move it reports 2: the
  starting position at depth 1 gives `seldepth 2`.

fisher's [`GLOSSARY.md`](../../../GLOSSARY.md) defines **Selective depth** as
the deepest ply a finished depth reached, past the horizon included. The
reference of fisher-esh.2 counts that way: the root move's own ply is 1
(`reference.py --past-the-horizon`, "deepest ply"; `selective_depth` in the
tests of `search`). Stockfish's number is one more than that for the same
node, and it counts only the nodes of principal variations. D144 says
"following Stockfish", D151 settles the exact count in fisher-esh.6 against
the reference. The staged session uses the reference's count. If fisher-esh.6
takes Stockfish's, each literal N in it rises by one, and that is the owner's
reading of the export (D144), not a value to fit.

## The allowance

The full spelling of a searched info line gains one slot, right after the
depth. Once fisher-esh.6 sends it, the pattern of
[`../../README.md`](../../README.md#searched-moves) becomes:

```text
< info depth 4 seldepth {seldepth} multipv 1 score {score} nodes {nodes} nps {nps} time {time} pv {pv}
```

```regex
^info depth [1-9][0-9]* seldepth [1-9][0-9]* multipv [1-9][0-9]* score (?:cp (?:0|-?[1-9][0-9]*)|mate -?[1-9][0-9]*) nodes (?:0|[1-9][0-9]*) nps (?:0|[1-9][0-9]*) time [1-9][0-9]* pv [a-h][1-8][a-h][1-8][qrbn]?(?: [a-h][1-8][a-h][1-8][qrbn]?)*$
```

- N is a whole number of at least 1, with no leading zero and no sign.
- N may be below D (D151): a variation can end in checkmate, stalemate or a
  draw by rule before the horizon.
- N is at least the number of moves in the line's principal variation: the
  search played each of them, so it reached that ply. The runner checks this.
- A record may state N, write `{seldepth}`, or leave the slot out. A record
  without the slot reads as `seldepth {seldepth}`, so no session in
  `../../uci/` needs a successor for it.
- `info depth 0` lines, the short spelling of the runner fixtures, and
  `info string` lines have no `seldepth`.
- The runner does not compare N across the lines of one finished depth: each
  Stockfish line carries its own, and fisher-esh.6 decides whether fisher's
  differ.

The runner already holds this, behind a switch:
`SEARCH_SENDS_SELDEPTH` in `crates/fisher/tests/transcripts.rs`, `false`
until fisher-esh.6. With it off, a line with `seldepth` matches no allowance,
and a record that states one does not load as a pattern. With it on, a
full-spelling line without `seldepth`, or with it after `multipv`, of 0, with
a leading zero, or below its variation's length, fails. Two tests of the
runner run with it on now: `seldepth_follows_depth_once_fisher_sends_it` and
`a_record_with_seldepth_loads_only_once_fisher_sends_it`.

## Where N is exact

The reference walks every move, so its deepest ply is the most a search with
cutoffs can reach over the same moves, not what it reaches. It is exact in two
cases, whatever the order of moves:

- **Nothing is played past the horizon.** No position at the horizon has a
  capture, a promotion to a queen or a check (D145), so every line that
  reaches the horizon stops there, and the first root move's line always
  reaches it: N is the depth.
- **Every variation ends before the horizon.** Each root move ends in
  checkmate, stalemate or a draw by rule (D151): N is the deepest ply at which
  one ends.

[`selective-depth.uci`](selective-depth.uci) states N in both cases: the
starting position at depth 1 (1), a king against a king at depths 1 to 3
(1 each time: every root move reaches insufficient material), and the
blocked pawns of `../uci/startpos-depth-2.uci` at depths 1 and 2 (1 and 2).
Past a mate found past the horizon it leaves N open, and the runner checks
it is at least 3, the length of the variation.

## Activation

fisher-esh.6, once fisher sends `seldepth`:

1. Sets `SEARCH_SENDS_SELDEPTH` to `true` in
   `crates/fisher/tests/transcripts.rs`.
2. Moves `selective-depth.uci` into `expectations/uci/` and registers it in
   `register_transcripts!`.
3. Replaces the pattern and the slot table in
   [`../../README.md`](../../README.md#searched-moves) and
   [Repeated searched info](../../README.md#repeated-searched-info) with the
   ones above, and the record table's full spelling with
   `info depth D seldepth {seldepth} multipv 1 ...`.

Nothing in fisher-esh.5 touches this directory.

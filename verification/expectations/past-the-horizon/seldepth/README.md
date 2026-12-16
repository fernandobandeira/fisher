# The seldepth allowance

Staged on 2026-12-01 by fisher-esh.3 for fisher-esh.6, under fisher-r6y D144
and D151. fisher-esh.6 activates the [session and allowance](#activation)
under D160.

| File | What it holds |
|---|---|
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output: the spelling and place of `seldepth`, its value below the depth, and its absence from `info depth 0`. |
| [`selective-depth.uci`](../sessions/selective-depth.uci) | A session that states N where the reference gives it exactly, and leaves it open past a mate. |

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

fisher's [`GLOSSARY.md`](../../../../GLOSSARY.md) defines **Selective depth** as
the deepest ply a finished depth reached, past the horizon included. The
reference of fisher-esh.2 counts that way: the root move's own ply is 1
(`reference.py --past-the-horizon`, "deepest ply"; `selective_depth` in the
tests of `search`). Stockfish's number is one more than that for the same
node, and it counts only the nodes of principal variations. D160 keeps the
glossary count and uses the reference without cutoffs as the upper bound.
The lower bound is the number of moves in the principal variation.

## The allowance

The full spelling of a searched info line gains one slot, right after the
depth. The pattern of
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
  `../../uci/sessions/` needs a successor for it.
- `info depth 0` lines, the short spelling of the runner fixtures, and
  `info string` lines have no `seldepth`.
- Fisher searches the requested variations together and reports the same
  selective depth on every line of the finished depth.

`SEARCH_SENDS_SELDEPTH` in `crates/fisher/tests/transcripts.rs` enables the
allowance. A full-spelling line fails if it lacks `seldepth` or puts it after
`multipv`. A selective depth of 0, with a leading zero, or below its
variation's length also fails. Two tests of the runner cover the allowance
`seldepth_follows_depth_once_fisher_sends_it` and
`a_record_with_seldepth_loads_only_once_fisher_sends_it`.

## Where N is exact

The reference walks every move, so its deepest ply bounds what a search with
cutoffs can reach over the same moves. D160 gives an exact count when this
upper bound and the principal variation's length agree.

- **No moves past the horizon.** N is at most the requested depth. It equals
  the requested depth if a searched line reaches the horizon. In the
  blocked-pawn test, every line reaches a draw by rule at ply 2, so N is 2
  at requested depth 3.
  [See the search test](../../../../crates/search/src/tests/past_the_horizon/moved.rs#L477).
- **Every root move ends the variation.** Every root move reaches checkmate,
  stalemate or a draw by rule at ply 1. Both bounds give N = 1 even when
  the horizon is deeper (D151).

[`selective-depth.uci`](../sessions/selective-depth.uci) states N in both cases: the
starting position at depth 1 (1), a king against a king at depths 1 to 3
(1 each time: every root move reaches insufficient material), and the
blocked pawns of [`startpos-depth-2.uci`](../../uci-depth-and-nodes/sessions/startpos-depth-2.uci)
at depths 1 and 2 (1 and 2).
Past a mate found past the horizon it leaves N open, and the runner checks
it is at least 3, the length of the variation.

## Activation

fisher-esh.6 activates the allowance in three steps.

1. Sets `SEARCH_SENDS_SELDEPTH` to `true` in
   `crates/fisher/tests/transcripts.rs`.
2. Moves `selective-depth.uci` into `verification/expectations/uci/sessions/` and registers it in
   `register_transcripts!`.
3. Updates the [searched moves pattern](../../README.md#searched-moves), the
   [repeated searched info slots](../../README.md#repeated-searched-info),
   and the full spelling in the record table.

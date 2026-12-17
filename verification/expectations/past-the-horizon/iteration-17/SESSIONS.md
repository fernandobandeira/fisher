# Literal and session audit

All 187 tracked `.uci` files at `9451cc00` stay byte-identical. The inventory
has 1,518 required `< info depth` records, 69 optional `<* info depth`
records and 357 `< bestmove` records. The required records contain 1,506
literal scores, 521 literal variations, 176 literal node counts and six
literal selective depths. The table partitions the required records.
It does not count comparisons of individual fields as separate records.

| Group | Records | Independent comparison on the two horizons |
|---|---:|---|
| Draws | 374 | All scores by rank, literal paths, and all root moves of the 13 depths with and without D121 |
| Syzygy search | 360 | 12 sessions and 688 root score records, including the robustness field |
| Syzygy options | 113 | 15 search sessions and 655 root score records, including the robustness field |
| Syzygy ranked options | 20 | Ten sessions with the best rank and the mate override checked |
| Syzygy explicit defaults | 23 | Six copies of independently reproduced search records with the explicit option commands |
| Other Syzygy | 7 | Five starting-position cp 36 counts of 20 and two forced h8g8 scores of cp -1022 |
| Syzygy with searchmoves | 32 | 23 searches on four roots, including seven literal counts |
| Remaining sessions | 589 | 554 scored nonterminal rows, 23 terminal rows and 12 open scores. Checked 200 literal paths and 164 literal node counts |
| Total | 1,518 | No new transcript literal identified |

## Reproduction

Work from `verification/expectations` in the two archives in
[DERIVATION.md](DERIVATION.md). Use the same Python and `-IB`.

* For each of the 13 groups in `past-the-horizon/draws-root-scores.tsv`,
  replay the moves on the start FEN. Repeat the D119 comparison with
  `piece-square-tables/restage.py` under `use_evaluation("tables")` and
  `best_first(root_moves(board, depth, second_occurrence=True))`. Compare
  every move, score and unique variation (otherwise `{pv}`) in order.
  For the session check compare the score at the requested place and
  membership of each literal variation among lines with that score.
  Both openings, the fifty-move rule and insufficient material agree.
  `second-occurrence.py` checks three replays prefix by prefix and eight
  verdicts. `fortress.py` agrees on all 11 roots, variation lengths and
  diagnostics for the broken draw rules.
* For Syzygy search, in scratch create `syzygy/search/uci` with an empty
  file for each basename of `syzygy/sessions/search/*.uci`. This makes
  the historical generator emit even sessions whose ordinary records
  would have matched. Run `syzygy/search/search.py sessions --past-the-horizon
  --evaluation=tables ../fixtures/syzygy`. Compare `syzygy/search/past-the-horizon/root-scores.tsv`
  byte for byte with `past-the-horizon/syzygy/root-scores.tsv`.
  Compare the generated `uci` bodies with active sessions, omitting
  blank and comment lines only.
* Build the separate fixture probe with `cargo build --locked --manifest-path
  syzygy/shakmaty-probe/Cargo.toml --target-dir "$work/probe"`. Pass
  `"$work/probe/debug/shakmaty-probe"` to `syzygy/options/options.py positions`
  and `searchmoves/syzygy-ranks.py`. The two witnesses agree on five roots
  and 99 moves for the options, and the `searchmoves/syzygy-reference.txt`
  account reproduces byte for byte. Keep D185 clipping and the distinction
  between ranked and unranked roots.
* Import `options` from `syzygy/options` with `options.reference.EVALUATION =
  "tables"`. `generate_sessions(True, lambda name: [])` returns every search
  body, its account and the root scores. Join the score lines with LF,
  including a final LF. Compare with `syzygy/options/past-the-horizon/root-scores.tsv`.
  Compare `records` of each body with its session. With
  `reference.PAST_THE_HORIZON = True` call `ranked_session(*row[:-1], [])`
  on each `RANKED_SESSIONS` row. For explicit defaults call
  `active_defaults_session` on the corresponding reproduced search
  session with its active header. Compare records as above.
* For the 589 remaining records, use the accepted position before each
  go, retaining the previous position on rejected commands. Replay the
  supplied moves with history. Account for the case and castling spellings
  accepted in the FEN pilot and the command following the unknown byte
  in the UCI examples. Intersect searchmoves with legal moves, retaining
  legal order and removing duplicates. Without a legal restriction search
  the full list. Group by starting FEN, moves to the root, eligible moves
  and reported depth. This gave 113 nonterminal search inputs with literal
  scores or counts. Check depth zero against legal moves and checkmate.
  For the others use `restage.Rules(len(board.move_stack))` at the root
  and, after each eligible move, negate `value(board, rules, depth-1, 1,
  -INFINITY, INFINITY)`. Compare the descending score at each reported
  place. For unrestricted best-score-only inputs at depth 4 or more with
  over ten moves and no fixed variation, `value` at the whole root suffices.
  Check each fixed first move at that score and each remaining path among
  `lines(board, rules, depth-1, 1, -score, 64)` after that move. Count
  one for each root play plus `node_count` below it. All these literal
  counts were at depth 1 or the second depth of a forced line, where the
  first depth adds one. The cap on lines sufficed for the paths compared.
  It cannot establish uniqueness of unspecified paths.

Only 29 of 187 inputs pass `restage.read`. The other 158 were refused,
including mate and node limits, ponder and infinite searches, searchmoves,
Syzygy settings, rejected or unusual input and other command sequences.
The comparisons above use the positions and settings of those inputs.
They do **not** validate parsing, callbacks, stop timing, actual selective
depth, retries, orders among tied lines, table state, optional output,
bestmove or ponder publication. Check all sessions and paired Rust
observations on the candidate. Preserve open fields and their separate
constraints, including `verification/fixtures/open-scores.txt`.

## Embedded observations and candidate obligations

For the following unpruned counts import `searchmoves/reference.py`,
set `EVALUATION = "tables"` and `PAST_THE_HORIZON = True`. Save
`drawn_by_rule` and extend it with `after_root > 1 and
board.copy(stack=after_root - 1).is_repetition(2)`, where `after_root`
is the number of plays since the root. Reset `DEEPEST[0]` at each depth.
Call `root(board, depth, set())` or pass a singleton move set for one
subtree. Each count is for one depth unless marked cumulative.

* D181, `go-mate/sessions/interrupted-depth.uci`, has 34 legal moves.
  At depth 1 the exhaustive count stays 40, cp 1306 on `c6b7 a8a7`.
  At depth 2 it changes from 1,442 to 1,348, with mate in two on
  `h7c7 a8a7 c7b7`. Each capture subtree at depth 2 still takes four
  unpruned nodes. If these two captures precede the 32 quiet moves with
  no extra work, 48 leaves at least eight nodes and at most fourteen
  for depth 2. This can score both captures but cannot finish all 34
  moves. Confirm the premise on the candidate. Keep `go mate 2 nodes 48`,
  just the depth-1 report and `bestmove c6b7`. In
  `the_d181_refusal_follows_the_mating_root_move` require the actual
  mating return on h7c7 before refusal, exactly one refusal on callback
  49 and no finished depth 2. Reject a missing mating return or publication
  of the partial mate. Keep the go-infinite mate stop checks too.
* Keep both 19/20 boundaries in `uci-depth-and-nodes/sessions/go-nodes.uci`.
  The start needs 20 plays to finish depth 1. The forced h8h7 line needs
  one then 19, cp -651 then -671, reply d3d8. Its mirror also takes
  1, 19, 64 and 1,027 over the first four depths. The h8g8 mate line
  has cumulative unpruned totals 1, 33, 85, 1,075 and 3,276.
  Recheck actual bounds, repeated searches and refusal, including zero,
  21 and 3,276, on the candidate.
* On `3r3k/6p1/8/1p4N1/N7/3P4/8/7K b - - 0 1` the fork gives
  b5a4 cp 337 in 15 plays, then d8d3 a4c5 cp 103. Depth 2 falls
  from 647 to 557 unpruned. Keep the existing lower bound of 30 and
  tighten the upper bound from 662 to 572 in both consumers. Update
  the adjacent explanations when activating. Preserve the old counts
  as historical observations. The same distinction applies to the
  search test comments quoting 53, 209 and 2,854 (now 46, 146 and 2,417).
* D143 still gives `a1b2 d5d4 b2d4` ending in checkmate at depth 1
  on `q6k/8/4Q1K1/p2p4/8/8/1p6/B7 w - - 0 1`. Its exhaustive count
  falls from 837 to 296 and deepest ply from 13 to eight. On
  `3R1b2/3P3k/8/6n1/8/8/8/2K5 w - - 0 1` the first four scores
  remain 443, 523, 523 and 723. d8f8 remains first and the reply
  from depth 2 is g5e6. Check actual ponderhit, stop, clock and
  interruption behavior directly.
* In `principal-variation-search` run `derive.py --check`,
  `first_replies.py --check` and `tablebase.py --check`. The checks reproduce
  all 170 data rows in `narrow-windows.tsv`, 261 in `nodes.tsv` and
  1,949 in `plays.tsv`. Keep all eight D197
  first-reply replacements active and unchanged. At `9451cc00`,
  `principal_variation_search/plays.rs` calls `first_replies::apply`
  and checks 97 searches, 41 named first replies and four quiet ones.
  Preserve the table bound and measured `budgets.tsv`.
  Exercise the real null windows, retries, interruption inside a second
  search and node budgets directly. Leave bench measurements to
  production and independent review.
* Keep exact agreement at zero slots, including D48 across MultiPV
  settings and D73 at the last requested place. With entries, require
  the actual reuse and different repetition histories for D117/D191 or
  D195. Compare zero slots and remembered moves with scores and bounds
  withheld. Keep mate proofs to the checkmated leaf. D190 and direct
  static exchange cases have separate evidence authors.
* For the ranking examples use `restage.root_moves` with D121 and inspect
  all tied scores and continuations before applying D73. The before and
  after comparisons of the leading places and named alternatives across
  14 depths agree. In `past_the_horizon/moved.rs`, `LOSES_PRIORITY`
  goes from d7c7 at 209 to b3b2 at 257. At depth 2 d7c8 precedes
  d7c7 at 172. In `table_positions.rs` repeat `TWO_CAPTURES` at
  depths 1 and 3, the g6g7 and b4c3 cases at 3, the d1f1 / d1d4
  case at 1 and 2, c1b1 at 3, `TIE_AFTER_THE_PREVIOUS_VARIATION`
  at 1–4 (h1g3 and h1f2 tie at 181 at depth 4) and the c8b8 case
  at 2. Test legal-order retention, MultiPV and actual remembered
  choices on the candidate.

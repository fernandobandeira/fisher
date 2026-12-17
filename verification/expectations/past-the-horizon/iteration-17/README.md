# Iteration 17 · literal and session evidence

**Dormant.** fisher-d4k.1.3 stages the effects of D198 against
`9451cc000d6624521a4839b251dd3fcc3e5ae15a`. No registration, active
expectation, verifier, guard or search changes here. The claims were recorded
on the ticket before deriving values. This evidence uses independent
python-chess walks, PeSTO, the D196 exchange reference and the fixture
tables. No search output from Fisher supplied an expected value.

See [reproduction](DERIVATION.md) for the exact scratch changes and
[session coverage](SESSIONS.md) for unchanged data and the checks that
still need a candidate.

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| All 42 rows and embedded changes have exact successors | Missing field, diagnostic or changed upper bound | Independent old and D198 walks | 35 fields, seven diagnostic strings and two bounds change | 9451cc00 |
| The selected source still decides the next window | Wrong retained move or full bounds on the new tie | Two minimax walks, origins, D73 and the window rule | Depth 4 keeps b2b1 by rule, depth 5 starts at −32 and 32 | 9451cc00 |
| Parent values stay intact | A digest fails or a check reads this directory | Parent tree and manifests | Additions here only | 9451cc00 |

Open until independently reproduced and reviewed. Candidate observations,
including D181 and the actual table probe, remain separate obligations.

## What changes

`root-fields.tsv` compares all 42 records of `../root-scores.tsv`, including
the terminal rows, across 625 legal root moves. **23 distinct rows** change.
All 23 change their exhaustive count, seven also change deepest ply and one
changes five move scores. The sum of independent per-depth counts goes from
100,910 to 61,107. No name, FEN, depth, root score, move or order changes.
At line 17 the five king moves g2g3, g2f3, g2f2, g2g1 and g2f1 change
from 43, 49, 40, 20 and 23 to 48, 54, 45, 26 and 28 respectively. The
other 620 move scores stand. The depth-1 unchosen d1d5 stays at cp −87.

The seven healthy exchange comparisons and hand checks pass on each horizon.
Each entry below has a unique best move. Counts include every play.

| Exchange in file order | Move | cp | Nodes before → after | Deepest ply before → after |
|---|---|---:|---:|---:|
| Defended pawn | d1g4 | 809 | 55 → 31 | 5 → 4 |
| En passant | e2d4 | −83 | 35 → 15 | 4 → 2 |
| Even exchange | e4c5 | 36 | 38 → 38 | 4 → 4 |
| Check | h1d5 | 541 | 54 → 50 | 6 → 6 |
| Promotion | d3c5 | 153 | 51 → 51 | 6 → 6 |
| Second ply | d4d5 | 718 | 9,566 → 8,355 | 11 → 11 |
| Stalemate | b5a6 | 935 | 53 → 46 | 4 → 4 |

`literals.tsv` keeps all four rows of seven `BROKEN` cells in
`exchanges.rs` by changing only `NoStandingPat` columns 1, 2, 6 and 7
(one-based). Columns 1, 2 and 7 now give the empty string. Column 6
reaches a wrong g1f2 score after passing the hand check. Keep the
unaffected failure in column 5 and the remaining 23 cells exactly,
including empty strings. Keep full-message equality and every healthy
check. The same file identifies two tightened node bounds and three
more changed first diagnostics, each spanning two physical lines.

* `staged.rs` still rejects stopping at the horizon. `NoStandingPat`
  first fails on perft position 3 at depth 2, b4a4 cp −226 against −9.
  Its three companion diagnostics stay unchanged.
* `cutoffs_inside.rs` still rejects bounding root moves at g1h3 twice.
  `StandingPatDroppedAtACutoff` now first fails at the same b4a4 on
  the small corpus. On the comparison corpus the starting position passes
  through depth 3. The first move of perft position 2 at depth 1,
  a1b1, scores cp −410 against −302. Keep the whole ordered corpus.

## Aspiration windows

The old four files reproduce byte for byte. With D198 the 25 original
roots give four changed depth records, all on `selected-origin`, and
eight changed run observations. Two description fields are updated too.
The 840 scores over 120 scored depths agree with the plain references.
All 32 retained origins read by later windows agree with `origins.py`.
Keep `variations.tsv`, `worked.tsv` and `supplemental/fail-high-seed.tsv`
byte-identical, including every branch of `ambiguous-draw-restricted`.

**Keep `selected-origin`.** The old input is still restricted to b2b5
and c1b1. Their D198 scores at depth 3 are −13 and −27, then −28 and
−26 at depth 4, all by evaluation. The unique best switches to c1b1.
At depth 5, [−58, 6] returns 0 and keeps c1b1 on the tie. This is a
regression for the changed values. The depth-4 tie has disappeared.

**Add `selected-origin-tie`.** The replacement root has the black king
on a8. Use the fixture Syzygy directory, zero slots, MultiPV 1, depths
1–5 and `searchmoves b2b1 c1b1`. The five-piece root is unranked. Each
of the 18 legal moves has a score and origin at each depth in
`tie-roots.tsv`. `tie-runs.tsv` supplies the restricted run.

| Depth | b2b1 | c1b1 | Kept | Bounds |
|---|---|---|---|---|
| 1 | 94/eval | 0/rule | b2b1 | full |
| 2 | 8/eval | 0/rule | b2b1 | full |
| 3 | 0/rule | 0/tb-exact | b2b1 | full |
| 4 | 0/rule | 0/tb-exact | b2b1 | full |
| 5 | 0/rule+tb-exact | 0/tb-exact | b2b1 | [−32, 32] |

The legal order places c1b1 second and b2b1 sixth. D73 keeps the previous
equal best b2b1. At depth 4 its four optimal lines end in insufficient
material. The alternative's unique optimal line `c1b1 a3b2` ends at an
exact table draw. The **selected** depth-4 source starts depth 5 narrow.
At depth 5 two b2b1 lines end by rule and five at exact table draws.
Keep both possible sources and check the path actually selected. There
is no depth 6, hence zero additional conditional records. `tie-paths.tsv`
gives depth, root move, source and complete path for both moves at depths
4 and 5. The path order is for reproduction only.

After deriving the new position I compared the independent finder's
90 move results, 15 run observations (normalizing the temporary run name)
and 13 paths. All agree. The finder's SHA-256 manifest was
`ee26a796fe7c1f79d06fa76a7d4946f4560a561fdf37a422279e4ecc63829656`.
Its all-move and control report had SHA-256
`0b269cf0bd4b1b7b3dd58f848e7189c5c4df3c5a4258360401a50348d778f2aa`.
Neither file is needed for reproduction.

## Activation by the verifier

1. Independently reproduce each side and review the differences. Keep
   the original evidence and provenance available. Apply only to the
   separately approved successor at activation. All coordinates are
   one-based physical lines and tab-separated fields at the parent
   revision. Skip the `#` header of each sparse file. Use LF and
   preserve every other byte, including trailing tabs on terminal rows.
2. For `root-fields.tsv` require the old field, then replace it with the
   fourth field. For `literals.tsv` require exactly one match for the
   third field on the given line, then replace it with the fourth field
   literally. Quotes, backslashes and commas are source bytes. Never
   interpret escapes. Keep the complete matrices and assertion strength.
3. For `aspiration-roots.tsv` and `aspiration-runs.tsv` discard only the
   leading line number and tab, then replace that whole record. Append
   `tie-roots.tsv` to the roots. Insert the first line of `tie-runs.tsv`
   after the last run header (parent line 47) and append its remaining
   lines after the last result. Verify `successors.sha256` from the
   assembled tree before any explanatory or verifier edits. The Rust
   hashes describe only the literal changes against the pinned base.
4. In `crates/search/src/tests/aspiration_windows.rs` retarget the
   depth-4 call of `check_tied_table_alternative` at line 721 to
   `selected-origin-tie` only. Keep zero slots and an actual successful
   exact probe at value 0 on the c1b1 alternative, reached by play.
   Check the path against `c1b1 a3b2`. A probe on another line cannot
   satisfy it. Keep independent replay of the selected b2b1 source and
   all D48 comparisons. Require both named runs.
5. Count 26 roots, 125 scored depths and 930 root scores, plus the
   five terminal depth rows. Require 40 runs, 232 attempts, 187 scored
   finishes, 12 ranked finishes, 198 places, 12 interruptions and one
   terminal call. Preserve the separate supplemental pair.
6. Prove each affected observation in both directions on the retained
   parent and candidate. Show the verifier rejecting substituted values,
   including a substituted source, a missing actual probe, the incorrect
   full window and an early refusal. Keep all registrations and historical
   digests. A new disagreement needs investigation before activation.

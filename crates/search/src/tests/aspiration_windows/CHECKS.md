# Aspiration window checks

The expected values live in [expectations/aspiration-windows](../../../../../expectations/aspiration-windows/README.md). They were derived on retained main `7227b198ffa057e2f643f428eb4549f217b141cd` and committed independently in `c925dbdac99d3f3891d01bb8094a96acae2a4410`, `330c285f61f1f75b4392484f8bd2fa45ea4dd427` and `9e4257d2127363bf3fa0636729d6682fce9e0830`.

## Run on retained search

```sh
cargo test --locked -p search --lib aspiration_windows
cargo test --locked -p search --lib aspiration_windows -- --ignored
```

The first command runs the active checks. The 39 runs cover 182 scored finishes, 12 D137 ranked finishes, 193 reported places pinned by D73, and one terminal root. The independent Rust D35 comparison covers 840 root move scores at 120 scored root depths. Its five unscored stalemate depths have no root moves. The separate terminal call checks the search result with no legal move. Deepening publishes one depth-0 report for that root.

The active checks replay every reported place. For scores produced by search, the replay checks legality, the score at the endpoint, and the plain minimax score at every prefix. The prefix reference keeps the same original root, repetition history and table settings. For the D137 lines that report the rank's table score, each prefix preserves the win according to the reference WDL table. The displayed rank score in those lines is a table result, whereas the other reported scores are checked by depth-limited plain minimax. Paired runs compare the complete first variation between settings of one and two. This includes a tie across the last requested place under searchmoves.

At depth 4 of `unrelated-probes`, the retained zero-slot search made one successful probe outside the selected evaluation line. At depth 4 of `selected-origin`, the selected b2b5 line ended in insufficient material. The tied c1b1 alternative had an exact table draw after a3b2. The selected line's verified source controls. Probe events record their own played paths, bounds, values and plies. A probe on another line does not establish the source of the selected score.

The conditional records in `variations.tsv` link an exact complete variation at a finished depth to the branch required at the following depth. Match every move, including promotions and moves past the horizon. An independently replayed draw by rule must end on an observed play. An exact table score must come from a successful probe ending the selected variation before the horizon. The file supplies three complete variations, two sources and two branches. At depth 4 of `ambiguous-draw-restricted` the retained search reported `g6g7 f1c4 g7g8q c4g8 g5f5`, which independently replays to insufficient material. A successful exact probe at the third ply of `g6g7 f1c4 g5f5` belongs to a separate variation. The natural matrix requires the earlier real search to select the branch before it judges the following attempts, so the retained full-bounds search fails at depth 5 against the required `(-32, 32)`. The standalone reference check replays all three supplied variations, including the rook promotion, tests both branches, and rejects a truncation or a surplus move.

The active interruption check refuses the second callback in retained depth 5 with zero slots and with slots. It checks the previous completed variation, write offer and actual slot after the interrupted call. A descendant can reach the same hash and legitimately leave an entry there. The observation records that write at its actual ply. In the retained `fail-high-restricted` depth-5 run a descendant left a depth-1 lower bound in the root slot while the root offered no write.

### Budgets

These are callback measurements used with the existing fourfold test budget. They are not expected node totals. Counts include the refused callbacks.

| Check | Calls | Callback asks | Largest call |
|---|---:|---:|---:|
| Natural matrix, including the isolated terminal call | 195 | 129,737 | 23,324 |
| Retained interruptions with and without slots | 20 | 1,986 | 567 |
| Matrix with all 12 interruption counterparts on retained search | 260 | 137,168 | 23,324 |
| D181 witness | 2 | 49 | 37 |

The interruption budget was measured with each named stop aimed at the retained full attempt of that depth, on its own original or retained table. The candidate registration aims at the actual named attempt. Its different counts must be recorded on the candidate. The worked controls and the D35 reference comparison make no interrupt callback.

### Deliberately broken copies

Apply one fault at a time in a disposable copy. For the matrix use `cargo test --locked -p search --lib every_finished_depth_matches_plain_minimax_and_replays_every_place`.

| Fault | Refusal |
|---|---|
| Increase the completed centipawn score by one | fail-high depth 1 disagrees with D35 |
| Increase the score of only the second reported place | fail-high-two-variations depth 1 place 2 disagrees |
| Discard the remembered tie preference on the three-move mates-next root | mates-next-restricted depth 5 place 1 fails D73 |
| Truncate the MultiPV first line at the comparison boundary | first variation differs from the setting of one |
| Truncate the reported line after its first move | fail-high depth 1 replays to 219 rather than 198 |
| Increase a prefix answer below the first move by one | fail-high depth 1 disagrees after e7f6 |
| Reverse the expected WDL at the D137 prefix boundary | the rank line fails with ply 1 |
| Report selected-origin depth 4's draw by rule as a table result at the replay boundary | selected-origin depth 4 rejects the substituted source |
| Load base Syzygy tables together with the independently staged cursed-win directory | the Rust D35 test disagrees at blessed-loss depth 4 f3f2, −1078 instead of −813 |
| Charge two nodes for a play or append a duplicate of the first root move | wrong charge at attempt exit or duplicate play |
| Reduce the reported selective depth by one | wrong selective depth at fail-high depth 1 |
| Count two hits for one successful table probe | wrong hit total at tablebase-loss-entry depth 3 |
| Offer an exact write at a restricted or ranked root | wrong exact offer at ply 0 |
| Skip the offer with no slots, or keep the offer but skip the actual write | missing offer at fail-high depth 1, or wrong actual slot at fail-high-empty depth 1 |
| Clear memory without installing the finished variation | wrong finished variation in memory |

For `cargo test --locked -p search --lib an_interruption_on_the_retained_search_keeps_only_the_finished_depth`, ignoring the refusal continues beyond the requested callback. Moving it to the first ask leaves zero accepted plays in the attempt. Clearing the table on the interrupted return loses the actual root slot in the run with slots.

The second command under “Run on retained search” runs four candidate registrations. On retained search the natural test finds full bounds instead of (142, 206) at fail-high depth 5. The interruption test cannot reach fail-high depth 5 attempt 2. The worked test rejects the full-bounds answer to equality at +128 and the bypass for the selected draw by rule. A disposable worked adapter choosing the first legal move instead of keeping the previously finished tied move also substitutes `a` and its table source for `b` and its draw by rule. The final registration shows that retained search has no qualifying failed mate or probe witness.

For conditional faults, use the same matrix command or replace its test name with `every_staged_complete_variation_selects_its_own_attempt_branch` for the comparison of the independent records. Apply each change to the Rust harness in its own disposable copy. The committed inputs agree with both checks intact.

| Fault | Check and refusal |
|---|---|
| Pass an empty slice of the input to the parser | Matrix reports “variations.tsv has no cases” |
| Verify the real selected variation then drop its branch before the next depth | Matrix reports that real search did not select the required branch at ambiguous-draw-restricted depth 5 |
| Look up the table branch for both sources | Reference check reports that source rule requires narrow and the linked branch starts full |
| Look up the draw-by-rule branch for both sources | Reference check reports that source tb-exact requires full and the linked branch starts narrow |
| Look up the branch one depth later | Reference check reports that the selected variation has no linked branch |
| Omit g5f5 from the actual reported variation before matching | Matrix reports no complete independent match at depth 4 |
| Compare only the shared prefix | Reference check rejects a matcher that accepts a truncated variation |
| Accept a supplied source without checking it against the complete variation | Reference check reports that the wrong source was accepted |
| Resolve g7g8r as g7g8q when replaying the inputs | Reference check reports the missing underpromotion |

The worked `variation` cases pass the available sources and the verified selected source to the candidate adapter. An explicit `unresolved` is an input of its own.

The D181 proofs also run on the retained revision. Returning the ranked moves accumulated before interruption in a disposable copy makes `cargo test --locked -p fisher --test transcripts go_mate_interrupted_depth` fail at line 45 by publishing depth 2, mate 2, h7c7 where it expects `bestmove c6b7`. Suppressing the observed −99997 reply search before refusal makes `cargo test --locked -p search --lib the_d181_refusal_follows_the_mating_root_move` fail because h7c7 did not score mate. In a separate copy, continuing after a finished mate makes `cargo test --locked -p deepening --lib go_infinite_mate_never_starts_depth_two` fail with “depth 2 started before stop.” Both intact mate regressions pass.

### Repository checks

- The commit hook runs `scripts/check` for the staged checks and the existing suite.
- `scripts/check-mutants --diff 7227b198ffa057e2f643f428eb4549f217b141cd` selected 12 mutants, caught 7 and classified 5 as unviable. That result covers the local diff.
- `scripts/check-mutants --check-proofs` verified 2 reviewed mutants and 3 proof dependencies against 2,587 workspace mutants.
- Run `scripts/check-guard-change --event pull_request 7227b198ffa057e2f643f428eb4549f217b141cd HEAD` on the commit range. The hook and CI also check protected paths.

## Activate on fisher-2a6.4

1. Record `sha256sum` or `shasum -a 256` for the independent inputs, including `variations.tsv`, and for [aspiration_windows.rs](../aspiration_windows.rs), [candidate.rs](candidate.rs), [data.rs](data.rs), [variations.rs](variations.rs), [worked.rs](worked.rs), the [observer](../observer.rs) and the [prefix reference](../plain_minimax/draws/past_the_horizon.rs) on this staging revision. Compare with the candidate using `cmp` and the digests. Record the before and after digests and the diff for the two bindings files, [adapter.rs](adapter.rs) and [candidate_registration.rs](candidate_registration.rs). Enable the four tests by removing only their ignore attributes from the registrations.
2. Replace the retained bindings in [adapter.rs](adapter.rs). Read the actual remembered score when a search returns. Feed the worked inputs into the real production start, outcome, widening, and selection decisions through `worked::check`. Supply both requested and clipped values. Exercise the actual policy with the supplied origins and previous depth. For the nine worked `variation` cases, give the policy the verified selected source of the depth-4 zero score for a depth-5 start. An explicit `unresolved` is a distinct input. The adapter and removal of the four ignore attributes are the planned changes to these test sources. Keep the assertions, independent inputs, and existing D190 and principal variation search tests byte for byte.
3. At the real root calls, bracket every actual attempt, including retries, with the existing private observation hooks. Pass the actual depth, bounds and bypass or retry reason. At exit pass the actual fail-soft score or interruption and whether the ranking has a variation. Record the actual previous finished score and variation, the slot, and the offered writes. An empty ranking following a fail-low at a legal root remains a failed attempt. The count uses actual plays and successful probes, with the maximum of the deepest ply over the attempts. D190 still rejects an uncharged or unjustified duplicate play.
4. Run the four activated checks on the candidate. Require a refused callback after an accepted play inside each named attempt, preserving the last finished result and legitimate writes by descendants. For the two signs of mate, verify separately whether a failed raw score would satisfy the corresponding `go mate` limit. Each side needs a real witness to support the live claim. At least one of the designated failed attempts must also contain a matched successful probe. The full-window retained search cannot show those events. Bring an absent witness, a changed expected value, or a D191 difference back for independent evidence. Re-run the deliberately broken copies and both D181 proofs on the candidate.

## Live publication

Use real fresh UCI sessions with the staging FENs and settings. The retained `go mate 4` reached depth 6 with `mate 4` and `bestmove e6e7`, while `go mate 3` reached depth 5 with `mate -3` and `bestmove d8c8`. The retained MultiPV 2 session gave two places per depth on fail-high and one place per depth after clipping on one-legal-move. These sessions establish the retained reporting behavior. No retries occurred in these sessions.

For the candidate, record the attempt returning a raw score that satisfies each mate limit, then show the engine continued through the exact finish. For an interrupted UCI go, count the one-based callback `k` inside the target attempt with a disposable instrumented build, using the exact UCI Hash setting, prior table contents, Syzygy settings, root and searchmoves. Repeat with `go nodes k-1` and confirm the refusal follows an accepted play of that same attempt. A zero-slot count supplies no live UCI budget. Gaps and a first call at depth 5 are search-only cases, because ordinary UCI deepening starts at depth 1 and advances in order.

Require one `info` line per reported place of each finished depth, with the reported score and full variation. Failed and interrupted attempts leave the final best move and all preceding reports intact. Demonstrate each live check's force with a disposable fault that publishes an unfinished result or stops on a proved qualifying failed mate return. Search observations alone establish the return boundary. The UCI sessions establish what was published.

## Staging digests

Paths are relative to the repository root. The three source files in `crates/search/src/` pin the observation sites on this revision. Follow the activation rules above for permitted changes to those sites and the bindings.

| File | SHA-256 |
|---|---|
| `expectations/aspiration-windows/README.md` | `fea7cea77a399c56bd171bef0bc6f03c560a0add8e105462c96293e046e88954` |
| `expectations/aspiration-windows/derive.py` | `babcaf2f30cd2bfeccf55beef4414c44b964e16e1c5f58f36a4fc0be8d10735f` |
| `expectations/aspiration-windows/legal_order.py` | `6df39c0fabc5ac83e33719e9aab58dbb550a5c6a70f059c218bd90daf37732bb` |
| `expectations/aspiration-windows/minimax.py` | `e15dc90496e5476b1189d8be3be71ed4b501c89f7615ace03c76deae137f206a` |
| `expectations/aspiration-windows/origins.py` | `63bf21133249a276d0b47bb1eb31ac1fd9f3ebb96800a8b6e61a2db08b2cebb6` |
| `expectations/aspiration-windows/roots.tsv` | `9524bd1567dcd70f4370fea627d7d1e3dcfa10238c6f3075c64a2ad6b18ed094` |
| `expectations/aspiration-windows/rule.py` | `c4a18f21911f29efcd8c29d951ad4fb1d0dce6f0e1933e279ebf6689dc7a63a5` |
| `expectations/aspiration-windows/runs.tsv` | `e84197b1aafd688406c6f889dfc24aeb975e09a3d10e4a988df0676556e90ac2` |
| `expectations/aspiration-windows/variations.tsv` | `6767a3716b3dfd8b00b00e0db84b38390f501df6e033c41449fb343fb0ce9620` |
| `expectations/aspiration-windows/worked.tsv` | `76a5c417f560b83dc73e0d9cdc7ac8eacf1b9c2fbe2242ae4a034430697c47a4` |
| `crates/search/src/tests/aspiration_windows/adapter.rs` | `c3b2c73df222d3b3cf2acf55d68e02c20320fb0717b2d8975b2045cc34c4b053` |
| `crates/search/src/tests/aspiration_windows/candidate.rs` | `471aec4dd52703d770da3c67de95f841cde139bcdbe776b0b1bdfa839c9c63fe` |
| `crates/search/src/tests/aspiration_windows/candidate_registration.rs` | `68e52bb949f7f6db8e42a89e8dbd17a5bfca779ead3c1919f04c0ec859624c92` |
| `crates/search/src/tests/aspiration_windows/data.rs` | `520a81382b2e9e36929716a919d0983e6e0cbcd87081abdb2262548817bf34e9` |
| `crates/search/src/tests/aspiration_windows/variations.rs` | `0eee4bfbada6fc7cbcb7d3b9b9e63a0f08c659efa29efa49a524d60aae4e2739` |
| `crates/search/src/tests/aspiration_windows/worked.rs` | `2c9fbaaf07274a863f3e571672b4fd2a687658b9ffd252ae71ce80261e4346ec` |
| `crates/search/src/tests/aspiration_windows.rs` | `5f180ecdcb16634eaa4bdfefd63d308ab8b92029627efefe3e2e548709fbef1b` |
| `crates/search/src/tests/observer.rs` | `9ba1a83ecca6d10691df3d5fbd00141d544b117c47f11d52367beff398782e25` |
| `crates/search/src/tests/plain_minimax.rs` | `38f3ceda7eb844514b52da0eb155ff150a343a7e07efe7b1c323d4ce6e67a206` |
| `crates/search/src/tests/plain_minimax/draws.rs` | `9f4680dd549e3eca1fed2d483c68502993cb59deafeb0a089cfa2d7145418be4` |
| `crates/search/src/tests/plain_minimax/draws/past_the_horizon.rs` | `f93c9d1602cb4007602fe26d0ef47e45de41c9f3dd8676771cee3ae9cec7080e` |
| `crates/search/src/lib.rs` | `2f61f7342f381258f6a71b34a63c6e4f9bb0140d70b4b5e30a9b6b9b2f482d5e` |
| `crates/search/src/tests.rs` | `a405c2cffe1236fcb46cc78527bafeb0af65e244461f92b833288110313da74b` |
| `crates/search/src/transposition_table.rs` | `2594d22ab23e7c25a4de8023911d6755f16560ba693f47921ad4b610c45d835e` |

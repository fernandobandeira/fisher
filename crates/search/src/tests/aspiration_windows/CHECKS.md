# Aspiration window checks

The expected values live in [verification/expectations/aspiration-windows](../../../../../verification/expectations/aspiration-windows/README.md). They were derived on retained main `7227b198ffa057e2f643f428eb4549f217b141cd` and committed independently in `c925dbdac99d3f3891d01bb8094a96acae2a4410`, `330c285f61f1f75b4392484f8bd2fa45ea4dd427` and `9e4257d2127363bf3fa0636729d6682fce9e0830`. The two supplemental runs were independently staged in `d6132535424fe18c749e146f02ed28713a3da90d` and activated in a later commit.

## Run on retained search

```sh
cargo test --locked -p search --lib aspiration_windows
cargo test --locked -p search --lib aspiration_windows -- --ignored
```

The first command runs the active checks. The 39 runs cover 182 scored finishes, 12 D137 ranked finishes, 193 reported places pinned by D73, and one terminal root. The independent Rust D35 comparison covers 840 root move scores at 120 scored root depths. Its five unscored stalemate depths have no root moves. The separate terminal call checks the search result with no legal move. Deepening publishes one depth-0 report for that root.

The active checks compare the variant and distance of each reported score and replay every reported place. Ranked results use the independent DTZ ranks and display scores in the committed Syzygy cases, with a D35 mate taking precedence when it fits the reporting depth. For scores produced by search, the replay checks legality, the score at the endpoint, and the plain minimax score at every prefix. The prefix reference keeps the same original root, repetition history and table settings. For the D137 lines that report the rank's table score, each prefix preserves the win according to the reference WDL table. The displayed rank score in those lines is a table result, whereas the other reported scores are checked by depth-limited plain minimax. Paired runs compare the complete first variation between settings of one and two. This includes a tie across the last requested place under searchmoves.

At depth 4 of `unrelated-probes`, the retained zero-slot search made one successful probe outside the selected evaluation line. At depth 4 of `selected-origin`, the selected b2b5 line ended in insufficient material. The tied c1b1 alternative had an exact table draw after a3b2. The selected line's verified source controls. Probe events come from the actual Syzygy call and record the searched path, bounds, values and plies. D128 and D137 determine whether each searched position should have reached that call. The table replay accounts for transposition cutoffs, and terminal positions require no call. A probe on another line does not establish the source of the selected score.

The conditional records in `variations.tsv` link an exact complete variation at a finished depth to the branch required at the following depth. Match every move, including promotions and moves past the horizon. An independently replayed draw by rule must end on an observed play. An exact table score must come from a successful probe ending the selected variation before the horizon. The file supplies three complete variations, two sources and two branches. At depth 4 of `ambiguous-draw-restricted` the retained search reported `g6g7 f1c4 g7g8q c4g8 g5f5`, which independently replays to insufficient material. A successful exact probe at the third ply of `g6g7 f1c4 g5f5` belongs to a separate variation. The natural matrix requires the earlier real search to select the branch before it judges the following attempts, so the retained full-bounds search fails at depth 5 against the required `(-32, 32)`. The standalone reference check replays all three supplied variations, including the rook promotion, tests both branches, and rejects a truncation or a surplus move.

The active interruption check refuses the second callback in retained depth 5 with zero slots and with slots. It checks the previous completed variation, write offer and actual slot after the interrupted call. A descendant can reach the same hash and legitimately leave an entry there. The check reconstructs the position, ply and remaining depth from the played path and compares them with each table access. It replays replacement, including collisions, and compares the offered entry and each actual slot at the write and the root slot at each attempt boundary. In the retained `fail-high-restricted` depth-5 run a descendant left a depth-1 lower bound in the root slot while the root offered no write.

### Fresh go on the preceding go's depth-four entry

[`supplemental/fail-high-seed.tsv`](../../../../../verification/expectations/aspiration-windows/supplemental/fail-high-seed.tsv) adds five scored depths and five ranked places. The first go starts with empty slots and finishes depths 1–4. The second begins at depth 5 with fresh memory and its own copy of the table. Before the call and at the attempt, the actual root slot must hold the exact score, depth and move from the first go's final staged finish and rank. The second go enters at full bounds and finishes in one attempt. The active check reads every attempt, finish and rank row of both runs. The candidate's natural matrix also checks the actual bypass reason and remembered score for these runs.

The proof required by [the independent staging note](../../../../../verification/expectations/aspiration-windows/supplemental/NOTE.md) is recorded before activation in Beads comment `44f6b75f`. On a disposable copy of the verifier at `85593f7c` with this activation, make the real root search at depth 5 seed from its actual table entry only when memory is fresh and the entry holds an exact score at d−1. Use that center and the staged widths, pass each actual window to both the root observer and the search, and retry on failure. Run:

```sh
cargo test --locked -p search --lib every_finished_depth_matches_plain_minimax_and_replays_every_place
cargo test --locked -p search --lib a_fresh_go_does_not_start_from_the_previous_gos_depth_four_entry
```

The first command passed all 39 original runs. The broken search at `fail-high-fresh-after-depth-4` searched (142, 206) and returned 265, then searched (46, 302) and returned 265. The second command rejected the first bounds, expected (−2147483647, 2147483647). In a separate copy, replace the actual slot before the fresh call with the same score, exact bound and move at depth 3. The test rejects the depth-4 slot precondition before the call. The second command passed with both changes reverted. From the supplemental folder, `python3 -I seed.py --check` reported unchanged and `python3 -I seed.py --controls` rejected the independent rule fault using Python 3.9.6 and chess 1.11.2.

### Budgets

These are callback measurements used with the existing fourfold test budget. They are not expected node totals. Counts include the refused callbacks.

| Check | Calls | Callback asks | Largest call |
|---|---:|---:|---:|
| Original matrix, including the isolated terminal call | 195 | 129,737 | 23,324 |
| Supplemental fresh-go pair | 5 | 611 | 353 |
| Candidate natural matrix on retained search | 200 | 130,348 | 23,324 |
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

### Recording a table probe write

`cargo test --locked -p search --lib records_probe_write_offers_and_slots_at_the_observed_root` exercises `remember_probe` while the observer is recording. It uses the existing D128 storage cases in [syzygy.rs](../syzygy.rs). A win at ply 3 and remaining depth 2 is offered without a move and stored as a +20,000 lower bound at depth 8. A matching hash at ply 3 is recorded at its actual ply. A write at ply 0 with a different hash stays visible with its key mismatch. A draw offered at ply 0 with zero slots records the exact score and the absence of a slot. The unrelated descendant's loss remains available through the table and is absent from the root write record. The full table observation checks the cap at stored depth 254 in both the offer and the occupied slot.

In separate disposable copies, omit the `remember_probe` observation, filter out a wrong key at ply 0, record unrelated descendants, make the probe observation always return an absent slot, or change the observed depth cap from `u8::MAX - 1` to `u8::MAX / 1`. The same test rejects each copy by comparing the actual sequence of offered writes and slot contents with the independently established rules.

### Review follow-up

The independent reviews at `c3303ab1` found escapes for retry equality, root moves and bounds, typed scores, mislabelled writes, missed and uncharged probes, plays after exact probes and full-bound reasons. Run the same matrix test in a disposable copy with each change below. The older `past_the_horizon::node_check` and `principal_variation_search` checks remain active.

| Change in the disposable copy | Rejection |
|---|---|
| In `search_move`, on a first reply of −1795 for full bounds (−1795, −1763), re-search with (−1796, −1763) | Extra retry at play 1618. Equality at the original cutoff is enough to stop. |
| Return the first narrow answer even inside its full bounds, or widen the lower bound of its retry by one | Missing retry at play 5, or wrong child window at play 5 attempt 7. |
| On the fail-high FEN with no previous variation at depth 5, omit e5f4, or start with alpha 250 while observing full bounds | Wrong eligible move at play 928, or the first reply was searched at (−2147483647, −250). |
| Change the depth-1 D137 report to centipawns 593. Separately return raw centipawns for positive and negative mates, or increase their reported distance by one | D137 rejects the reported rank score. D35 rejects the variant and distance for each sign in mate-entry and mated-entry. |
| After a restricted depth-5 root, call `remember` with the root hash, ply 1, depth 5 and score 123. Separately demote matching keys in slot replacement | The actual root path requires ply 0. The slot replay rejects replacing a different slot for a matching key. |
| Skip `Probing::probe` once 210 successes have been charged | The path check detects a play after an exact answer. Checking the independent probe audit first in the disposable copy also rejects the missing D128/D137 opportunity at attempt 3260. |
| At 210 charged successes call `Probing::probe` twenty extra times on the same successful position, without charging them | Duplicate call at the actual Syzygy boundary. |
| In `search`, prevent exact Syzygy answers from ending the search | D190 rejects play 15 after a D128 exact answer before the horizon. |
| Add one success to the reported total when the root has no legal moves | The isolated stalemate check rejects the invented hit. |

For the candidate predicate, use the actual retained `ranked` depth-1 record. Replace only the observed reason with each of `Ranked`, `DepthBelowFive` and `NoPreviousDepth`, then give two of them in either order. All pass `check_attempt`, including the true condition the staged reason did not list. An empty list, `PreviousMate`, a mixture of true and false conditions, and `Retained` each fail. Reporting a remembered score in the fresh go also fails. For the fail-high precondition, use the real retained depth-5 record after depths 1–4, substitute the staged fail-high bounds and its upper equality return, and set the exit play count equal to the entry count. The candidate predicate rejects the attempt with no work. The active matrix also requires a genuine cutoff from the particular move's independent D35 score.

For `worked::check_decision`, take the ranked start from `worked.tsv`. Reporting only `Ranked` passes. Reporting `DepthBelowFive` at depth 5, reporting an empty list, and reporting a narrow start each fail. The diagnostic prose and order of conditions are not prescribed.

### Recheck at `0762b3a8`

The recheck found that an incorrect horizon return could drive a retry, a later call could rank the root again without charging hits, and a valid collision could evict the last matching write. The matrix now compares every completed horizon return and narrow reply against the existing D35 prefix reference. The reference keeps the original root, the whole played variation, D121, the horizon and the applicable table rules. Each completed wider retry is checked against the same score and must respect the first return's proof that the move beat the parent's effective floor. A return within its window must be exact. Outside the window, a valid fail-soft bound suffices. Both finished and interrupted records verify the actual slot by replaying replacement through the return.

Use `cargo test --locked -p search --lib every_finished_depth_matches_plain_minimax_and_replays_every_place` with each change in a disposable copy. All three altered horizon returns and the repeated ranking passed at `0762b3a8`.

| Change in the disposable copy | Result with the recheck |
|---|---|
| In `search` at the horizon, change −66 to −147 at ply 5 in `8/4p3/4PP2/3K4/1k6/8/8/8 b - - 0 3` at (−147, −146). Keep the plays and the subsequent wider search. | D190 rejects the false upper bound against −66 at play 187. `cargo test --locked -p search --lib natural_runs_use_the_staged_root_attempts -- --ignored` rejects the same return in the candidate matrix. |
| At the horizon in `8/4P3/5K2/8/3k4/8/8/8 w - - 1 4`, change 1003 to 1006 at (1005, 1006) so the search omits the retry. In a separate copy change only the wider return from 1003 to 1002 at (−2147483647, 1006). | D190 rejects the false lower bound and the incorrect wider exact return at play 9, ply 6. |
| After ordinary preparation at depth 5, set an already ranked root back to `Unprobed`, call `prepare_tablebase` again and discard its hit count. Run once with zero slots and once with slots. | Both `ranked` and `ranked-empty` reject the extra preparation and its 20 root ranking plays. Use the same cases and refuse the second callback at depth 5 after finishing depths 1–4. The interrupted records reject the duplicate too. The intact interrupted calls pass. |
| Use four slots for `fail-high-restricted` in `table_for`. In another copy, reverse the replacement score for occupied nonmatching slots at that capacity. | The intact four-slot search passes. At depth 5 a later write evicts the last matching entry and leaves the root slot empty. Reversing eviction priority fails the independently reconstructed cluster. Refuse the first callback after the first eviction following a matching write in the completed trace. The interrupted search passes with the root slot absent and the last matching write still in the observations. The original table sizes also pass. |

The active `the_candidate_rejects_the_retained_placeholder_for_either_start` test uses staged full and narrow attempts with worked start inputs. In separate copies, make `check_attempt_reason` accept `Retained` on the full or narrow branch. The negative test fails at the corresponding start.

A disposable activation compiled with `RUSTFLAGS=-Dwarnings cargo test --locked -p search --lib --no-run` after replacing every retained construction in the search and adapter bindings and removing the four registration ignores. The observer and worked assertions stayed byte-identical, and the placeholder negative test passed. Dropping only that negative test in a separate copy reproduced the dead-code error for `Retained`. The adapter changes in this compile probe only replaced the placeholder. The worked policy itself is still an activation obligation.

The same disposable search tried the staged depth-5 windows for fail-low and fail-high with the preceding finished variation, carried history and killers, and legitimate table changes across attempts. Those retries and the staged lower-equality retry passed the verifier. The actual fail-low returned −348 at (−341, −277), with an empty ranking. The actual fail-high returned 265 at (142, 206). Separate copies clipping only the root return to −341 and 206 failed the respective raw-return checks. In lower-equality, the best observed upper bound was −1795, equal to the floor, and the verifier accepted it. The staged bound classification checks the outcome and the direction of a sound bound relative to the independent exact score. The search returns the cutoff move's raw score on fail-high and the best observed upper bound on fail-low. The failed-mate witness uses that raw return to establish the mate distance.

| Activation slot | SHA-256 before | SHA-256 in the disposable activation |
|---|---|---|
| Search call sites in `crates/search/src/lib.rs` | `c3f273e5b4d442f3a9784f94d52b085c8f3e44e5c21059bc6af1f910695af9ff` | `be32167a4aabe2fddaeabf835afff59cb180fde53aa1d7d6155b788f70e47056` |
| Test bindings in `adapter.rs` | `7e48b53aedd525350363091448390b5434e5399ab545721e90aeb25503054262` | `72aeae7c9b9837ccb8977eab3f856bbb5e7f24a105726ae24bf9ee9468bf6fc8` |
| Registration attributes in `candidate_registration.rs` | `68e52bb949f7f6db8e42a89e8dbd17a5bfca779ead3c1919f04c0ec859624c92` | `5e3928302ce8021e0bd425a86f980039407a615d2830d3a0a1ca4f3278b36a1f` |

In that comparison `observer.rs` remained `8ca20437b30540e313ca1b5c5158c677c92c3f550f2d72d11e1c516705590526` and `worked.rs` remained `49cef667b20cfc7cc40921770be93248f9770f42aeb1aae34a34a98ec27f1230`. The disposable bindings validate compilation and the two real retry traces. The actual candidate records its own activation hashes.

### Repository checks

- The commit hook runs `scripts/check` for the staged checks and the existing suite.
- `scripts/checks/check-mutants --diff 7227b198ffa057e2f643f428eb4549f217b141cd` selected 22 mutants, caught 13 and classified 9 as unviable.
- `scripts/checks/check-mutants --check-proofs` verified 2 reviewed mutants and 3 proof dependencies against 2,589 workspace mutants.
- With `CI=true`, `scripts/checks/check-coverage --self-test` and `scripts/checks/check-coverage --artifacts <dir>` passed. Search covered 2,035/2,035 regions on the combined verifier and supplemental activation. All eight crate floors passed.
- Run `scripts/check-guard-change --event pull_request 7227b198ffa057e2f643f428eb4549f217b141cd HEAD` on the commit range. The hook and CI also check protected paths.

## Activate on fisher-2a6.4

The root order, fail-soft returns and activation boundaries follow the choices recorded in fisher-2a6.4 comment `03b09e2f`.

1. Record `sha256sum` or `shasum -a 256` for the independent inputs, including `variations.tsv` and all three supplemental files, and for [aspiration_windows.rs](../aspiration_windows.rs), [audit.rs](audit.rs), [tree.rs](tree.rs), [decision.rs](decision.rs), [candidate.rs](candidate.rs), [data.rs](data.rs), [supplemental.rs](supplemental.rs), [variations.rs](variations.rs), [worked.rs](worked.rs), [syzygy.rs](../syzygy.rs), the [observer](../observer.rs) and the [prefix reference](../plain_minimax/draws/past_the_horizon.rs) on this staging revision. Compare with the candidate using `cmp` and the digests. Keep the staged inputs and verifier, including [observer.rs](../observer.rs), [worked.rs](worked.rs), and the retained-placeholder negative test, byte-identical. Record the before and after digests and diff for the changing [search call sites](../../lib.rs) and test bindings in [adapter.rs](adapter.rs). [candidate_registration.rs](candidate_registration.rs) is activation only. Record its digests and remove just the four ignore attributes.
2. Replace the retained bindings in [adapter.rs](adapter.rs). Set `HAS_REMEMBERED_SCORE` and read the actual remembered score when a search returns. The candidate checks memory regardless of the reported reason. Feed the worked inputs into the real production start, outcome, widening, and selection decisions through `worked::check`. Supply both requested and clipped values. Exercise the actual policy with the supplied origins and previous depth. For the nine worked `variation` cases, give the policy the verified selected source of the depth-4 zero score for a depth-5 start. An explicit `unresolved` is a distinct input. Use the actual production result of each decision, including the worked-only cases. Map the production decision to `RootReason` and applicable `Bypass` categories. One or more observed true conditions suffice independently of order. Preserve narrow and retry reasons, including which bound failed and whether it was the second failure. To prove this wiring, break the production decision for an unresolved or second-occurrence source and for the clipped MultiPV request, and show the worked registration fails. The actual policy and observation linkage live at the search call sites and in the adapter. Keep the assertions, independent inputs, and existing D190 and principal variation search tests byte for byte.
3. At the real root calls, bracket every actual attempt, including retries, with the existing private observation hooks. Recompute the root order on every attempt with the preceding finished variation, the carried history and killers, and the legitimate table changes of earlier attempts. Use the same preference and ranking rules as the retained search. History and table changes may change the move order on a retry. Pass the actual depth, bounds and typed bypass or retry reason from the decision the search took. Do not recreate the decision for the observer. Keep the table and Syzygy boundary hooks linked to the actual accesses. At exit pass the actual fail-soft score or interruption and whether the ranking has a variation. Keep the actual cutoff score for fail-high and the best observed upper bound for fail-low, even when every root move fails to enter the ranking. Publish only the completed exact result. Record the actual previous finished score and variation, the slot, and the offered writes. An empty ranking following a fail-low at a legal root remains a failed attempt. The count uses actual plays and successful probes, with the maximum of the deepest ply over the attempts. D190 still rejects an uncharged or unjustified duplicate play.
4. Run the four activated checks on the candidate. Require a refused callback after an accepted play inside each named attempt, preserving the last finished result and legitimate writes by descendants. For the two signs of mate, verify separately whether a failed raw score would satisfy the corresponding `go mate` limit. Each side needs a real witness to support the live claim. At least one of the designated failed attempts must also contain a matched successful probe. The full-window retained search cannot show those events. Bring an absent witness, a changed expected value, or a D191 difference back for independent evidence. Re-run the deliberately broken copies and both D181 proofs on the candidate.

## Live publication

Use real fresh UCI sessions with the staging FENs and settings. The retained `go mate 4` reached depth 6 with `mate 4` and `bestmove e6e7`, while `go mate 3` reached depth 5 with `mate -3` and `bestmove d8c8`. The retained MultiPV 2 session gave two places per depth on fail-high and one place per depth after clipping on one-legal-move. These sessions establish the retained reporting behavior. No retries occurred in these sessions.

For the candidate, record the attempt returning a raw score that satisfies each mate limit, then show the engine continued through the exact finish. For an interrupted UCI go, count the one-based callback `k` inside the target attempt with a disposable instrumented build, using the exact UCI Hash setting, prior table contents, Syzygy settings, root and searchmoves. Repeat with `go nodes k-1` and confirm the refusal follows an accepted play of that same attempt. A zero-slot count supplies no live UCI budget. Gaps and a first call at depth 5 are search-only cases, because ordinary UCI deepening starts at depth 1 and advances in order.

Require one `info` line per reported place of each finished depth, with the reported score and full variation. Failed and interrupted attempts leave the final best move and all preceding reports intact. Demonstrate each live check's force with a disposable fault that publishes an unfinished result or stops on a proved qualifying failed mate return. Search observations alone establish the return boundary. The UCI sessions establish what was published.

## Staging digests

These are the original staging digests at `fce56f93`. Each path is relative to
the repository root of that commit. Verify a row with
`git show fce56f93:<path> | shasum -a 256`. The source entries pin the
observation sites and move-order memory before activation. The activation
records below give the permitted changes.

| Original repository-root path | SHA-256 |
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
| `crates/search/src/tests/aspiration_windows/adapter.rs` | `7e48b53aedd525350363091448390b5434e5399ab545721e90aeb25503054262` |
| `crates/search/src/tests/aspiration_windows/candidate.rs` | `98c55ca216e01812e1f429322a43ff9922b6afe5f338cc2c42e62134532cc85d` |
| `crates/search/src/tests/aspiration_windows/candidate_registration.rs` | `68e52bb949f7f6db8e42a89e8dbd17a5bfca779ead3c1919f04c0ec859624c92` |
| `crates/search/src/tests/aspiration_windows/data.rs` | `4c1d05da2da0a100e69e7146326f809eaec330e1890cea5a2f4a5903bdbbbf65` |
| `crates/search/src/tests/aspiration_windows/variations.rs` | `0eee4bfbada6fc7cbcb7d3b9b9e63a0f08c659efa29efa49a524d60aae4e2739` |
| `crates/search/src/tests/aspiration_windows/worked.rs` | `49cef667b20cfc7cc40921770be93248f9770f42aeb1aae34a34a98ec27f1230` |
| `crates/search/src/tests/aspiration_windows.rs` | `0c647735da477453a07cd1038652c6a0447bf52dfad9830ba4f710d186aadcc1` |
| `crates/search/src/tests/observer.rs` | `8ca20437b30540e313ca1b5c5158c677c92c3f550f2d72d11e1c516705590526` |
| `crates/search/src/tests/plain_minimax.rs` | `38f3ceda7eb844514b52da0eb155ff150a343a7e07efe7b1c323d4ce6e67a206` |
| `crates/search/src/tests/plain_minimax/draws.rs` | `9f4680dd549e3eca1fed2d483c68502993cb59deafeb0a089cfa2d7145418be4` |
| `crates/search/src/tests/plain_minimax/draws/past_the_horizon.rs` | `f93c9d1602cb4007602fe26d0ef47e45de41c9f3dd8676771cee3ae9cec7080e` |
| `crates/search/src/tests/syzygy.rs` | `e690a701516893f5dddb1127587f1ead8187a5378db49277ad1e0c484856d817` |
| `crates/search/src/lib.rs` | `c3f273e5b4d442f3a9784f94d52b085c8f3e44e5c21059bc6af1f910695af9ff` |
| `crates/search/src/tests.rs` | `a405c2cffe1236fcb46cc78527bafeb0af65e244461f92b833288110313da74b` |
| `crates/search/src/transposition_table.rs` | `41fc5b73edcccf4bc681577886ba22c50ea96f67659a0625ca39fcbd2c458e36` |
| `crates/search/src/tests/aspiration_windows/audit.rs` | `2dee84f813cea5a358013f8778fe6d8a2f820c6dfef73ad83dc8799bb09c7c27` |
| `crates/search/src/tests/aspiration_windows/decision.rs` | `5823b691c321b566af596d8f5e27d1931f970921010633035164621a9b672a5c` |
| `crates/search/src/tests/aspiration_windows/tree.rs` | `ecf262d7cf2c82bf269794680112a75c20bd83513fcd89a7945995c50f4215de` |
| `crates/search/src/history.rs` | `cde711e209842b4d3f82faf7ccf56c75ae8dd7543c8d3feaa7fa59b623649452` |
| `crates/search/src/syzygy.rs` | `5bc4ce1bb6bfa4ed1c637c1c358c0acd8df2f31f29c04ea1664205652a1ad7fc` |
| `expectations/syzygy/search/root-ranks.tsv` | `c27d42b62cd4848fedadc435ffca91dddbbc543176e96c1ea37b0966848793fd` |
| `expectations/syzygy/search/root-moves.tsv` | `113ee87f89959dbb16fd612e2a58b038227a251d41e7949fcdfda64628cba41e` |
| `crates/search/src/move_order.rs` | `91775bea46eaa47309b0590928fea6e2a0731e8b0d2609c602d2565f208cea09` |
| `crates/search/src/tests/support/table_rules.rs` | `92ac151dc198d171b8099b171d003dbf5a8fe3b9af310b9545a929d3a5f671a1` |
| `crates/search/src/tests/support/draw_policy.rs` | `a9bedc4d6d31dd2ad149d3e99e3aec83eb578216aef994137cd4471ef05e7a93` |
| `crates/search/src/tests/aspiration_windows/supplemental.rs` | `14681589fd6668b27b81640ba2f587c0dbcd7df165be3e70bd77f4f9a3e8d069` |
| `expectations/aspiration-windows/supplemental/NOTE.md` | `d7233e1f8723e9bf500e78e5f83d3dee3f008799f70289371a50f9a97adc661b` |
| `expectations/aspiration-windows/supplemental/fail-high-seed.tsv` | `1b40e7132b3e7d9ca8cdcaa47af61d02ba80a8d261224f84259d3569adc0d165` |
| `expectations/aspiration-windows/supplemental/seed.py` | `5299e9571cffe5ccff40c8a39902cd4140a523771f67fb4af539a519f0a4b319` |

### Digests after relocation

This table lists the files whose bytes changed in the layout migration.
Staged-to-activated changes from before the migration remain in their
activation records below.

| Repository-root path | SHA-256 after relocation |
|---|---|
| `verification/expectations/aspiration-windows/README.md` | `4ca8baae050a970a73911e9b9e2c9b205432603260f0bc388fbb0074437198f5` |
| `verification/expectations/aspiration-windows/derive.py` | `0fe20f2cddcf88a3e889b2af97b0f220c1e04607f7d65ebe88adfefde08c1661` |
| `crates/search/src/tests/aspiration_windows/data.rs` | `1c52916c33dcf0026decc815012ff8ebcb3b6d4f01823cf8980c0fc57bbb83a1` |
| `crates/search/src/tests/aspiration_windows.rs` | `6a8e41c50c193ee0f92349b114f5b817b8099005014dc28c783f9640cec74d62` |
| `crates/search/src/tests/plain_minimax/draws.rs` | `f7edf891cdc4668e40439ef7edad1291c497ad9cf2cb57465a115ee902f3c61a` |
| `crates/search/src/tests/plain_minimax/draws/past_the_horizon.rs` | `168856b83e9151eb8b3ea7cb2d64e31bc7ec6143f4eac6014959b24a633e0ea0` |
| `crates/search/src/tests/syzygy.rs` | `4452e36ee6bc5d5604c21d2fb4a58df632373d81403414ff945f627b97eaf5bd` |
| `crates/search/src/tests/support/table_rules.rs` | `d9a849d7f7af5bebaa06b049b385937936d3029deeddd41631f47b2e3ed88c8c` |
| `crates/search/src/tests/support/draw_policy.rs` | `752cab804bfacfa83453cbac8c455f8e631761d215241c6eeb9522911b0e9e51` |
| `verification/expectations/aspiration-windows/supplemental/NOTE.md` | `11fe6afa78cc8fa43e88c144320ffa63d39609460c8ef68f66b08e90fb9c1fd8` |

## Candidate activation before implementation

The base is `fce56f93e109fe461489a14bb37e9f5d2626d103` (#340). Push Check 49345895876 and push Guard-Change 49345895874 passed. The prerequisite fisher-2a6.3 closed with `26260bd9`. Before editing the search, compare each of the 39 pinned working files with its Git blob at the base and hash its bytes with SHA-256. All 39 match.

On the clean base, `cargo test --locked -p search --lib aspiration_windows -- --ignored` completed with 0 passed, 4 failed. Remove the four `#[ignore]` lines from `candidate_registration.rs`. A byte comparison with the staged blob after deleting those lines matches. Its SHA-256 changed from `68e52bb949f7f6db8e42a89e8dbd17a5bfca779ead3c1919f04c0ec859624c92` to `5e3928302ce8021e0bd425a86f980039407a615d2830d3a0a1ca4f3278b36a1f`. The registration was the only changed source. With that change alone, `cargo test --locked -p search --lib candidate_registration` again completed with 0 passed, 4 failed.

| Registration | Retained and activated-before-implementation diagnostics |
|---|---|
| `natural_runs_use_the_staged_root_attempts` | Fail-high depth 5 searched `(-2147483647, 2147483647)`, expected `(142, 206)`. Full starts reported the retained placeholder. |
| `every_named_interruption_discards_the_unfinished_depth` | Fail-high depth 5 attempt 1 used full bounds. Its named attempt 2 never started. |
| `failed_attempts_really_return_both_mate_signs_and_probe_the_tables` | `positive witnesses on failed attempts: mate 4 false, mate -3 false, successful probe false`. |
| `worked_starts_and_equalities_follow_the_staged_rule` | Retained placeholder at eligible and bypass starts, including the selected draw by rule. For centre 0 and score 128 it returned one exact full attempt, where the staged rule requires both failures and the full attempt. |

The pre-commit hook requires `scripts/check` to pass. The activation is recorded here with the failing runs before production work and will be committed with the passing implementation.

### Candidate observations

The root uses the preceding finished depth's selected score and principal variation from this go. It recomputes move order on each attempt with the carried History, killer moves and table. Under `searchmoves` the same filtered root moves are eligible on each attempt. The private score origin follows the reply the search selects, including an evaluation reached in quiescence search, a draw by rule or an actual tablebase return. A transposition cutoff reports no verified origin. Only a completed depth can replace the remembered score and variation.

The width and start rule are from fisher-2a6.3 comment `80c773b8`, with the selected variation clarified by `3f90c89e` and `f60759f3`. Fisher follows the inclusive failures at both bounds in Stockfish 19 at `edb0d9db`. It keeps the previous finished score as centre, uses the fixed widths 32 and 128 followed by full bounds, keeps depth fixed, recomputes the existing move order, and publishes after the exact attempt. The widest finite endpoints are within ±12,879. [Stockfish 19 root loop](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp#L375-L440)

`cargo test --locked -p search --lib aspiration_windows` passed all 11 registrations, including the four activated checks. The independent D35 reference reproduced all 840 root scores at 120 scored root depths. The 39 natural runs checked reported places, full variations and their scores at every prefix, D73 ties and agreement of the first variation with MultiPV 1. The matrix includes zero slots, initially empty and retained transposition tables, ranked roots, and the conditionally staged draw by rule and table draw. The supplemental pair checked the fresh go's full bounds on the preceding go's exact depth-4 table entry.

The D190 verifier checked actual plays, successful probes, root offers and replacement of occupied slots across attempts. A disposable instrumented test run measured callback counts with the same existing budgets. The counts below are observations. The terminal call has no callback.

| Check | Calls asking for a move | Callback asks | Largest call |
|---|---:|---:|---:|
| Original matrix and positive witness registration | 194 each | 135,652 | 23,324 |
| Supplemental pair | 5 | 611 | 353 |
| Candidate natural matrix with supplement | 199 | 136,263 | 23,324 |
| The 20 interruption setup and refusal calls at the first attempt in each table mode | 20 | 2,198 | 759 |
| Matrix with all 12 named refusal counterparts | 259 | 148,920 | 23,324 |
| D181 witness | 2 | 49 | 37 |

Each private-search refusal was the second callback of its named attempt. The number below is the one-based callback since the start of that go, with its own staged table state. Each check observed one accepted play, the interruption, its prior finished result, and the descendant table work through the actual stopped boundary.

| Run | Depth | Attempt | Refused callback | Kept depth |
|---|---:|---:|---:|---:|
| fail-high | 5 | 1 | 275 | 4 |
| fail-high | 5 | 2 | 467 | 4 |
| fail-high | 6 | 2 | 1,701 | 5 |
| fail-high | 6 | 3 | 2,270 | 5 |
| fail-high-empty | 5 | 2 | 377 | 4 |
| fail-high-empty | 6 | 3 | 1,122 | 5 |
| fail-high-again | 5 | 2 | 428 | 4 |
| fail-high-again | 6 | 3 | 850 | 5 |
| fail-low | 5 | 2 | 898 | 4 |
| fail-low-twice | 5 | 3 | 1,073 | 4 |
| mate-entry | 6 | 3 | 3,359 | 5 |
| tablebase-loss-entry | 5 | 3 | 448 | 4 |

#### Live UCI publication

In a disposable build, log the real root attempt's entry bounds, entry and exit node and hit counts, exit reason and raw failed return. Log each callback ask immediately before the callback, each accepted root play and the actual transposition scores returned. Start a fresh release UCI process for each full run and each interrupted run, with Hash 16, MultiPV 1, and the root FEN in `roots.tsv`. Load `verification/fixtures/syzygy` only where that root uses Syzygy. For a retained test first run `go depth 6` on the same FEN in each process, send the FEN again, and retain the table. The candidate's uninstrumented release binary gave the same finished reports and best moves in the matched cases. Compare score, selective depth, nodes and complete PV of every published place, excluding the elapsed time and rate fields. Replay each variation with python-chess 1.11.2. The independent search matrix additionally checks scores along each variation.

| Fresh go | Failed raw scores | Exact finish |
|---|---|---|
| `mate-entry`, `go mate 4` | Depth 6 returned 99,993 at both (1232, 1296) and (1136, 1392), after 603 and 1 plays. Either return would satisfy the mate limit. | Third attempt, depth 6, mate 4, 3,883 cumulative nodes, PV `e6e7 d8c8 d6c6 c8b8 c6b6 d3d2 e7e8q`, bestmove e6e7. |
| `mated-entry`, `go mate 3` | Depth 5 returned −99,994 at both (−1296, −1232) and (−1392, −1136), after 559 and 2 plays. Either return would satisfy the mate limit. | Third attempt, depth 5, mate −3, 1,298 cumulative nodes, PV `d8c8 d6c6 c8b8 c6b6 d3d2 e7e8q`, bestmove d8c8. |
| `tablebase-win-entry`, `go depth 5` | Depth 5 returned 19,996 at (1111, 1175) with 2 successful probes, then 19,996 at (1015, 1271) with zero. | Third attempt, with 62 further successful probes. |
| `tablebase-loss-entry`, `go depth 5` | Depth 5 returned −19,996 at (−352, −288) with 8 successful probes, then −19,996 at (−448, −192) with zero. | Third attempt, with 5 further successful probes. |

Only the completed depths produced `info` reports. Fresh MultiPV 2 at depth 6 had 12 places on fail-high, and six on one-legal-move after clipping. The trace had full bounds at every depth in both. The staged candidate check independently matches each successful probe against the position, depth and bounds of its call. Matched plain and instrumented `searchmoves` runs also held the restricted depth-6 score 184 on e5d5, the three-way mating tie with b1c1 ahead of b1a1 at MultiPV 2, and selected-origin at cp 0 on b2b5.

For each live refusal, run the complete `go depth d`, take the second ask in the named attempt, and add the cumulative nodes of the preceding depth to its one-based local ask. Repeat with `go depth d nodes k-1` under the same settings and initial table. All 11 live counterparts below kept the earlier reports and bestmove with no output from the interrupted attempt or depth.

| Run | Depth | Attempt | k | `nodes` | Kept depth |
|---|---:|---:|---:|---:|---:|
| fail-high | 5 | 1 | 260 | 259 | 4 |
| fail-high | 5 | 2 | 377 | 376 | 4 |
| fail-high | 6 | 3 | 1,122 | 1,121 | 5 |
| fail-high-empty | 5 | 2 | 377 | 376 | 4 |
| fail-high-empty | 6 | 3 | 1,122 | 1,121 | 5 |
| fail-high-again | 5 | 2 | 428 | 427 | 4 |
| fail-high-again | 6 | 3 | 850 | 849 | 5 |
| fail-low | 5 | 2 | 769 | 768 | 4 |
| fail-low-twice | 5 | 3 | 589 | 588 | 4 |
| mate-entry | 6 | 3 | 2,485 | 2,484 | 5 |
| tablebase-loss-entry | 5 | 3 | 421 | 420 | 4 |

At Hash 1 and 16, fail-high depth 6 attempt 2 has a single callback. Attempt 1 offered a reply upper bound of −886 after `f5f6`, at ply 1, remaining depth 5 and reply bounds (−297, −233), hash `0589d191066904b7`. Attempt 2 played `f5f6` at depth-local callback 489, received that −886 at (−393, −137) and returned 886. The zero-slot staged counterpart above supplied a second callback. UCI's minimum Hash is 1.

A separate live run on `mated-entry` shows a refusal inside a second attempt that fails on the uninterrupted run. Fresh Hash 16, no Syzygy, same FEN. The second attempt starts at (−1392, −1136) after 559 plays of depth 5. The first ask is local 560 and plays `d8c8`. The reply uses the table's +99,994 at (1136, 1392). The second ask is local 561. The complete search accepts it, returns −99,994 and retries at full bounds. The interrupted run refuses ask 1,063 from the start of the go on `go mate 3 nodes 1062`. It reports only depths 1–4 and `bestmove d8c8 ponder e7e8q`.

To check publication on broken copies, treat the first failed mate score within eight plies as a finished depth. Both live mate checks then reject leaving after attempt 1. In a separate copy, return a depth report on interruption using the prior score and variation. The live refusal inside mated-entry attempt 2 detects the extra depth 5, score cp −1264, nodes 1062. Checking the clipped number instead of the requested number also makes the one-legal-move MultiPV 2 session search narrow. The live check rejects it.

#### Candidate broken copies and preserved checks

| Copy and command | Result |
|---|---|
| Have the actual start rule admit an unresolved score or a second occurrence. In separate copies compare against the clipped count. Run `cargo test --locked -p search --lib worked_starts_and_equalities_follow_the_staged_rule`. | The selected unknown and second-occurrence cases report Narrow where full bounds are due. The clipped request case reports Narrow on two requested places. |
| Clip the real root score at the upper bound or use the floor as the best returned upper bound. Run `cargo test --locked -p search --lib natural_runs_use_the_staged_root_attempts`. | The D190 replay rejects the upper clip as no genuine cutoff for that return, and the lower clip as a different value from the best observed bound. |
| Bypass the before-node callback in the wider attempt at depth 5. Run `cargo test --locked -p search --lib every_named_interruption_discards_the_unfinished_depth`. | Play 192 has no allowed ask immediately before it. |
| Replace −66 with −147 at (−147, −146) on the staged depth-5 horizon path from the D190 recheck. Run the natural matrix and the active matrix. | Both refuse the result at play 187, ply 5, against the independent −66. |
| Replace 1003 with 1006 at (1005, 1006), and separately replace 1003 by 1002 at (−2147483647, 1006), on the staged horizon path. Run `cargo test --locked -p search --lib every_finished_depth_matches_plain_minimax_and_replays_every_place`. | Both refuse the changed return at play 1245, ply 6, against the independent 1003. |
| Classify equality at one root bound as exact. Run the worked decision check. | The separate lower and upper copies reject the equality at width 32 and at width 128. |
| Discard the remembered variation when computing the retry order. Run the natural matrix. | Play 192 is out of the required eligible order. |
| Discard the remembered move in the D73 rank key. Run the active matrix. | At depth 5 of mates-next-restricted-two-variations, it rejects b1a1 in place of b1c1 at place 1. |
| Remove the root continuation or report raw centipawns for mate. Run the active matrix once per change. | The truncated line replays to 219 instead of 198. The mate-entry depth-6 report fails the typed D35 comparison. |
| Give fail-high-restricted four table slots, then reverse the replacement priority for occupied nonmatching slots. Run the active matrix. | The intact four-slot run passes. The reversed priority fails the independent slot reconstruction after a write. |
| Prepare a ranked root again at depth 5 and discard its hits. Run the active aspiration matrix. | It rejects the extra start and 20 ranking plays. |
| Charge two nodes for a play, lose one selective ply, or invent a hit on the terminal root. Run the active matrix. | It rejects the wrong charge, selective depth, and terminal hit, separately. |
| Offer an exact root write after searching a restricted root, or suppress the offer when the table has zero slots. Run the active matrix. | It rejects the ineligible root write and the missing offer, separately. |
| Clear the principal variation in memory after a finished search or continue past an exact Syzygy return. Run the active matrix. | It rejects the missing memory and notes that play 15 continued after D128 ended the search, respectively. |
| Accept the retained placeholder for a full start or for a narrow start. Run `cargo test --locked -p search --lib the_candidate_rejects_the_retained_placeholder_for_either_start`. | Each copy fails on its corresponding start. |
| Suppress the observed −99,997 reply return in D181. Run `cargo test --locked -p search --lib the_d181_refusal_follows_the_mating_root_move`. | The check says D181 did not score h7c7 as mate before refusing. The intact test observed the mating return at depth 2 before the refusal. |
| Finish the partial root ranking on refusal. Run `cargo test --locked -p fisher --test transcripts go_mate_interrupted_depth`. | Line 45 expected `bestmove c6b7`, got depth 2, mate 2, nodes 48, PV `h7c7 a8a7 c7b7`. |
| Continue after a finished mate at depth 1. Run `cargo test --locked -p deepening --lib go_infinite_mate_never_starts_depth_two`. | `depth 2 started before stop`. |

The intact candidate passed the D181 witness, transcript and infinite-mate checks. The unchanged transcript suite includes the cumulative 22 and 8 at depth 2 in `one-eligible-move.uci`. The old shallow and principal variation search checks and the D190 tests passed unchanged.

Under D191, the aspiration matrix agrees exactly with D35, including initially empty and retained table modes. A separate replay of the six prior D191 roots used the prior independent scores and prefix values, two gos on each root at Hash 16, and the original MultiPV setting and MultiPV 1. The 224 places on the parent and 224 on the candidate all replay legally and end on their reported scores. The same 11 inherited differences have identical moves, scores, complete variations and mismatching prefixes to the retained parent. The replay found no new score, rank or prefix divergence on those roots. Repeating the same 224 places per revision in each of two disposable table modes gave exact agreement in both, with zero allocated slots and with move hints kept while all table scores were withheld. This observation is limited to the staged and replayed positions.

#### Bench signature

Run `cargo build --locked --release -p fisher` and `target/release/fisher bench` on each revision. In separate fresh processes for each FEN in `verification/expectations/perft/perft.epd`, send `uci`, `position fen <FEN>` and `go depth 5`, waiting for `bestmove` before `quit`. The default table is fresh for each go. Each UCI depth-5 node count matched its bench line on both revisions. All 30 scores and complete variations and all six best moves were identical across the pair.

| Perft position | Retained fce56f93 | Candidate |
|---|---:|---:|
| 1 | 14,182 | 14,227 |
| 2 | 196,018 | 197,854 |
| 3 | 4,084 | 4,084 |
| 4 | 33,475 | 33,421 |
| 5 | 60,674 | 59,064 |
| 6 | 94,491 | 94,474 |
| Total | 402,924 | 403,124 |

The change in counted plays comes from narrower root bounds and same-depth retries. The bench signature describes these six positions. The D182 sample node and median-time decisions remain pending.

#### Pinned sources and local guards

The 36 unchanged files in the 39-entry staging table are byte-identical to the blobs at `fce56f93`. The only test binding changes are the adapter and deletion of the four ignore lines in the candidate registration. The diffs are available with `git diff fce56f93 -- crates/search/src/lib.rs crates/search/src/tests/aspiration_windows/adapter.rs crates/search/src/tests/aspiration_windows/candidate_registration.rs`.

| Activation file | Staged SHA-256 | Candidate SHA-256 |
|---|---|---|
| `lib.rs` | `c3f273e5b4d442f3a9784f94d52b085c8f3e44e5c21059bc6af1f910695af9ff` | `a7fa0e761a79060ee11dde771f90b6ccdcf94913c0a5660be10e7b22db9a833b` |
| `adapter.rs` | `7e48b53aedd525350363091448390b5434e5399ab545721e90aeb25503054262` | `37e75cc950be4829a59080daedfb6632227dde94e9b79861f31e4f928ec50caa` |
| `candidate_registration.rs` | `68e52bb949f7f6db8e42a89e8dbd17a5bfca779ead3c1919f04c0ec859624c92` | `5e3928302ce8021e0bd425a86f980039407a615d2830d3a0a1ca4f3278b36a1f` |

The first `scripts/checks/check-mutants --diff fce56f93e109fe461489a14bb37e9f5d2626d103` caught 63, classified 11 unviable and reported one survivor. Its change inverted only the observer's flag for a failed ranking. The verifier directly asserts the flag for exact nonterminal attempts. On failed attempts it verifies the ranking indirectly through the plays, score bounds, writes, memory and publication. The root now uses the same ranking to set the flag for every exit. With that change the diff run passed, with 63 caught, 11 unviable and zero survivors or timeouts.

`scripts/checks/check-mutants --check-proofs` first rejected the old digest for `search`, a dependency of the reviewed `BestReply::wins_tie` mutant. An independent Opus 5.5 review of tree `69c7dbdae1244294d8d24412e19a28ed5ff6d59b` reproduced the stale diagnostic and confirmed the proof. Each search call has its own best reply. Each legal index is distinct, and retrying a reply within principal variation search keeps it in that move's iteration. A root retry carries History and table work while using a new reply search. The candidate has the same reviewed `search` digest, `a08998d595c86fff1ebc9271d33238d34eb135a0adec52c9720f2189d700040d`. The coordinator authorized changing this one dependency digest with the proof text and all other pins intact. The guard then verified two reviewed mutants and three dependencies against 2,637 workspace mutants.

The published perft check passed at depths 6, 5, 7, 5, 5, 5, with counts 119,060,324, 193,690,690, 178,633,661, 15,833,292, 89,941,194 and 164,075,551. All 100 published mates passed. Run `FISHER_PERFT_DEPTHS=6,5,7,5,5,5 cargo test --locked --release -p rules --test positions -- --exact --ignored perft_at_selected_depths` and `cargo test --locked --release -p search --test search -- --exact --ignored all_published_mates_in_two`.

### Candidate proof before activating the independent terminal-root check

Independent staging commit `686979f9d036be4153aada6769dde1f95a97f2b8` and Beads comment `24156442`. The candidate with the staged check still ignored passes `cargo test --locked -p search --lib terminal_root_depths -- --ignored`.

In a disposable copy with the same staged test still ignored, change production to remember a finished depth only when the result has at least one variation, by replacing `Some(PreviousDepth { … })` in the finished-depth store with `(!result.variations.is_empty()).then_some(PreviousDepth { … })`. The same command fails at depth 5 with `false bypass reason NoPreviousDepth, true reasons are [NoPreviousVariation, OtherOrigin]`. Restoring the production store preserves the real adjacent depth and reports NoPreviousVariation. The staged check's SHA-256 is `0fd42f7f7e306c853ece5d3810a0396feb77af0cfe639868dea2774c8098c024`. Only the line with the ignore attribute may be removed on activation. The resulting SHA-256 is `df1386dba3123ac5d46c06bd8ba02720e11a71136c97c79cb758a6bd484cefd4`.

The coordinator ruled before activation that both NoPreviousVariation and OtherOrigin apply to a terminal-root stalemate at depth 5 after depth 4 finished, as recorded in `80c773b8`, `3f90c89e` and `03b09e2f`. Depth 4 has an exact, known nonordinary score of zero and an empty variation. The UCI terminal-root bypass does not change that score's origin. NoPreviousDepth and NoPreviousScore are false. The candidate reports NoPreviousVariation alone.

The preactivation proof is in fisher-2a6.4 comment `bc54aff9`. Fast-forwarding to `686979f9` kept the independent staging commit and authorship. The unmodified module registration has SHA-256 `833ccc9ccb4f4e219fcc489569a2e122927675045bf75b267c45d865cab7b585`. The test source matches the staged blob after only the single deletion above.

With the check active, `cargo test --locked -p search --lib terminal_root_depths` passed. `scripts/check` and `CI=true scripts/checks/check-coverage --artifacts <directory>` passed, with all eight crate floors met and 2,321 of 2,321 search regions covered.

### D187 activation of wider equality and selected score origins

The published draft was at `7ca0f9c8` and `origin/main` at `fce56f93` when this activation began. The independent staging commits `d7ba8224` and `01ff69b8` are preserved. The implementer activated them by deleting four and three ignore attributes, respectively. All other bytes of those test files and their registration match the staged tree. All 39 original pins agree with the published draft.

| File | Staged SHA-256 | SHA-256 after activation |
|---|---|---|
| `move_order_memory/real_root_attempts.rs` | `5a3446cb684fc4433b5cb6c0124e335946b5f8bbcbaac3feb1c71edd0e0d88e8` | `11a94100ff2e1695525f8fac5d3ae540d45ab9799068ba80ea6acf7640b9b1aa` |
| `move_order_memory/selected_origins.rs` | `49a6cb1eb146457979422d405f63e5bf73c7f99c9a1fa73482e248b33a247927` | `c2b603ac21f02139de30bab4e955e027a1bdb1b920d66d84f423a6f0dfe0cec7` |

The unpinned module registration `crates/search/src/tests/move_order_memory.rs` has SHA-256 `d2ddb272a3719c43e979ccb981f8bf1def4c00a12f5252d10e92b0a636310e89` after the two staging commits added their module declarations. This is the current registration digest following the earlier terminal-root registration recorded above.

#### Sources, roles and order

The owner's D192 decision accepted the overlap of roles on #335 once and requires separate roles on future tickets. Beads comment `8971ef08` records the coordinator's application of that decision and D187. For a D187 case, the independent stager may commit a self-contained ignored test, its expected values, local assertions and helpers, and the module declaration needed to compile it. The implementer owns production, shared verification and activation. Reviews are independent of both. This is the coordinator's application of the existing decisions.

An independent Opus session staged the two ignored commits, and Sol was the candidate implementer and ran the broken-copy proofs. The coordinator reports that an independent Astra rederived the first four cases before reading the stager's results, reproducing 22 depths and 45 optimal variations. A fresh Astra session derived the other three before reading the stager's results and exercised them, including the equal-score reply replacing the previous reply's Terminal source with DrawByRule. The coordinator reports that both reviewers reproduced the relevant faults before activation. The stager's derivations are in `0c1307eb`, and the implementer's two preactivation proof phases are collected in `bfb4f3d2`.

For the earlier terminal-root case in `686979f9`, Sol found the gap while reviewing coverage of uncommitted candidate work. An independent Opus session staged the ignored test. Sol recorded the candidate's failure on a broken copy before activating it in `7ca0f9c8`. Independent reviews followed activation. The Git commit order and the order of work are both recorded in `8971ef08`. That record leaves open whether the earlier implementer-found case qualifies under D187.

#### Claims and preactivation observations

The intact and restored `cargo test --locked -p search --lib move_order_memory -- --ignored` each passed all seven cases on `01ff69b8`. The following production faults were tried separately while the tests were still ignored. Each built, and only the named cases failed.

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Equality at either bound of the wider attempt sends the real search to full bounds. | An equality return finishes after two attempts. | D35 reference scores and the rule of `80c773b8` | Skipping the retry in the caller, leaving `Window::retry` intact, failed one case per copy. Depth 5 ended at a wider return of −157 or 934 without the required third attempt. | `d7ba8224`, `01ff69b8` |
| A second occurrence gives full bounds at the next depth. A third occurrence gives narrow bounds. | Misclassifying the selected result gives the opposite start. | Independent history replay under D119 and D121 and the rule of `80c773b8` | Labeling the played second occurrence a draw by rule failed its test at depth 6. Labeling a third occurrence a second occurrence, in the repetition detector or on the played-move path, failed both earlier-history cases at depth 6. | `d7ba8224`, `01ff69b8` |
| A selected variation ending in an interior stalemate gives full bounds. | An evaluated zero starts narrow at depth 5. | Independent stalemate replay and `3f90c89e` | Relabeling the terminal zero as evaluation in main search, or in both main and quiescence search, failed the test restricted by `searchmoves` to `f5f7`. The restricted move is the sole eligible move. Four legal moves in the unrestricted position produce stalemate. | `01ff69b8` |
| The reply that takes a tie also supplies its origin. | Keeping the earlier reply's source starts depth 5 at full bounds. | Independent move order and fifty-move-rule replay, with a primed move hint. | Updating the origin only on a strict score improvement failed the tie case. The equal-score replacement needs DrawByRule where the earlier reply supplied Terminal. | `01ff69b8` |

The tests distinguish starts and eligibility of the selected origin. Two source labels with the same eligibility can produce the same observations. The checks assert the finished scores, selected root moves and specified endings. They do not independently verify every reported variation at every depth. The move hint is installed directly in a private search test, which exercises the search with that hint without establishing how UCI would reach the same table state.

On an interrupted attempt, the observed `has_variation = false` describes the returned result. A partial local ranking can exist before the interruption and is discarded.

#### Gates on the activated suite

- `cargo test --locked -p search --lib move_order_memory` passed all nine tests, including the seven activated cases.
- `scripts/check` passed. `CI=true scripts/checks/check-coverage --artifacts <directory>` passed all eight crate floors, with 2,321/2,321 search regions covered.
- `scripts/checks/check-mutants --diff fce56f93e109fe461489a14bb37e9f5d2626d103` tested 74 mutations. It caught 63 and classified 11 as unviable, with zero survivors and zero timeouts. `scripts/checks/check-mutants --check-proofs` verified two reviewed mutants and three dependencies against 2,637 workspace mutants.
- `cargo build --locked --release -p fisher` and `target/release/fisher bench` reproduced 14,227, 197,854, 4,084, 33,421, 59,064 and 94,474 nodes, totaling 403,124. All six fresh UCI depth-5 counts matched. D182 remains pending.

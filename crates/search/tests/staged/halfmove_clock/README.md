# D200 halfmove-clock verifier

This is the dormant verifier for fisher-3awv.2, based on
`c5d4f31058a474da9d6855a95ef2ad0bace887bd`. Fisher-3awv.3 activates it and
supplies the observations described below. The expected values are the
unchanged fisher-3awv.1 files merged in `0c592de0`. The separate evidence
merged in `c5d4f310` belongs to fisher-18i8. Its same-clock case is outside
this verifier.

## Activate in a disposable worktree

Start with a clean disposable worktree and activate before editing any of its
files. Stop if the worktree or a pinned input has drifted. From the dormant
checkout, use Python 3.11 or newer.

```sh
stage="$PWD/crates/search/tests/staged/halfmove_clock"
scratch=$(mktemp -d)
git worktree add --detach "$scratch/active" c5d4f31058a474da9d6855a95ef2ad0bace887bd
python3 "$stage/activate.py" apply "$scratch/active"
```

The script checks the patch, its exact paths, the tracked index and the
inputs. It applies the test sources and registrations to the index and
worktree. No test values are copied into existing fixtures. The
`before.sha256` and `after.sha256` files describe every affected path.
A dash means that path is absent. `inputs.sha256` pins the independent
inputs, the probe fixtures and the proof registry. Every new in-source
test module starts with `#![cfg(test)]` and uses LF. Run `cargo xtask
glossary` and the other static gates on the activated tree. The glossary
check reads the Rust sources after activation.

To verify the inverse on the activated tree before editing it:

```sh
python3 "$stage/activate.py" reverse "$scratch/active"
git -C "$scratch/active" diff --exit-code HEAD
git -C "$scratch/active" status --porcelain
```

To run each disposable engine control, activate the tree and run
`python3 "$stage/controls.py" "$scratch/active" all`. The script
checks the exact named test and its diagnostic and restores the affected
bytes. These copies model individual failures or use the exact-clock
control. They do not supply any production implementation. In particular,
the exact-clock copy uses a marker in the real slot to test preservation
on a move-only refresh. Its marker is separate from the replayed plies.

## Strict sessions and the real table

`halfmove_clock::staged_halfmove_clocks_report_each_exact_rank` runs all 28
cases in `verification/expectations/halfmove-clock-reuse/cases.tsv` in every
specified form. The 140 processes use the default Hash and wait for
`bestmove` before advancing. The verifier uses Fisher's transcript I/O
and the independent chess replay. It requires legal moves and the staged
`bestmove`. At the requested depth of 2 it requires each rank exactly once
and compares its first move and exact score. Earlier searched lines, when
present, are replayed for legality and do not supply expected values.
A bound, missing depth or missing rank fails the test. The three ranked
moves in W1 at root clock 98 include the checkmate on the hundredth ply.

The observer followed the exact score in the real slot from the seed
write to the read which ended the later search. The windows below use
`-2147483647` as the lower edge in every row. Every read was at ply 1
with one ply remaining, and no reply was tried. W1, W2 and W3 wrote
from the seed root. W4 wrote at ply 1 with one ply remaining.

| Case | Full position hash at both sites | Clock at write → read | Score in slot → returned score | Remembered move | Root move | Upper edge |
|---|---|---|---|---|---|---|
| w1-97 | a3dc92cb5825f304 | 0 → 98 | 99997 → 99996 | c1b2 | d8d5 | 99996 |
| w1-97-mirrored | b87cb9a4294bebd9 | 0 → 98 | 99997 → 99996 | c8b7 | d1d4 | 99996 |
| w2-98 | 57d7643675521847 | 98 → 1 | 0 → 0 | c4d5 | f4h4 | 0 |
| w2-98-mirrored | 105c0a9119001d1b | 98 → 1 | 0 → 0 | c5d4 | f5h5 | 0 |
| w3-97 | 05fd7b0ff32fe7db | 97 → 1 | 0 → 0 | c3d4 | d5b5 | -178 |
| w3-97-mirrored | 386146355dec3588 | 97 → 1 | 0 → 0 | c6d5 | d4b4 | -178 |
| w3-98 | 05fd7b0ff32fe7db | 98 → 1 | 0 → 0 | c3d4 | d5b5 | -178 |
| w3-98-mirrored | 386146355dec3588 | 98 → 1 | 0 → 0 | c6d5 | d4b4 | -178 |
| w4-tables | ca852d8e5287df0b | 1 → 0 | 25 → 25 | f7c7 | a2a3 | 15 |
| w4-tables-mirrored | e8f8b439c2b49afd | 1 → 0 | 25 → 25 | f2c2 | a7a6 | 15 |

The retained build disagreed only in these ten MultiPV 1 searches.
The exact-clock control passed all 140 and kept all ten hints.
`retained_scores_are_refused_but_their_moves_are_kept` requires the
matching seed slot and the move returned by the real lookup. For
ordinary search it checks that this move is tried first. In W4 the
actual D128 probe ends the child search, with its move hint still
available. A separate fresh control proves that its clock-0, four-piece
child is probed with one ply remaining. W4 changes both the clock and
whether the search probes below the root. The seed root is ranked,
whereas the later root is outside the tables.

## Observe the actual candidate

The retained engine reports the slot that matched at every lookup. It
leaves the new return metadata, slot clock and plies, and ordinary
eligibility empty. Populate those fields directly at the following sites
in fisher-3awv.3. Keep the verifier's independent replay unchanged.

| Field | Source at activation |
|---|---|
| `Attempt::plies_before_reset` | Plies in the result of each actual search attempt, before its caller combines attempts. Include the horizon and a score or bound returned by the table. Record none on interruption or error. At the root record each attempt before merging other attempts at the same depth. |
| `Record::retried_move_plies` | In the order they return, the play index and the plies returned by `search_move` to its caller when both searches of the played position returned. Count from before the move. If the move is a capture or pawn move, it contributes zero. The verifier matches each unique play index and rejects missing, duplicate and unexpected records. A nested retry can return before its enclosing retry. |
| `Record::finished_plies_before_reset` | Plies in the actual finished root result across its attempts. Leave empty when no depth finishes. |
| `TableAccess::Read::matched` | The actual slot matched by the full position hash, before any eligibility or window check. Report it on a match even if a score is refused or cannot end the search. It includes the ordinary metadata once the repair supplies it. On a miss use none. |
| `TableEvent::ordinary_eligible` | The decision actually made for a matched ordinary score, before applying the bound to the window. Record both permissions and refusals. Use none for misses, moves alone, and scores from direct probes. The verifier derives the decision from the independently replayed slot and checks it separately from whether the score ends the search. |
| `TableSlot::clock_and_plies` | Read both fields from the actual ordinary score or bound in the slot. A probe's score and a slot holding only a move have no ordinary metadata. Read stored metadata after a move-only refresh too. |

The independent walk replays each legal edge with shakmaty and determines
from its move whether the halfmove clock resets. Attempt ranges give
each searched branch its own path, including rejected branches, repeated
searches of the same played position, quiet evasions past the horizon and
the edge where play ends. It reconstructs the plies behind remembered
scores through observed writes and reads in order. It then compares the
walk with the actual return values and actual physical slots. Refusing a
real callback leaves no finished root return or root write, while writes
from finished searches below it remain observable. The old aspiration
audit keeps its checks of scores, bounds, ranks, positions, geometry and
move hints. The old slot audit uses the same view of the pre-D200 fields before the
search and after each write. The new audit keeps the original snapshots
and checks independently replayed clock and plies for every occupied slot,
including those carried from an earlier depth or `go`. Its read check
judges the actual matching slot before the read, the remaining depth, the
window, the halfmove clocks, the replayed plies and the effective probe
limit. It compares the live matched slot with the replay of the
preceding writes and checks the matched clock and plies against the
legal replay. The actual eligibility and actual table answer are checked
separately, including when the window prevents a cutoff. The audit keeps
the existing rule for a score from a probe and requires any remembered
move when it refuses the score. D190 checks the matched slot on all reads
and uses the actual ordinary decision when supplied. It uses the
original D117 comparison on retained and populated-slot controls that
leave that decision empty. The D190 fixture for an empty Syzygy
directory runs with `None` for loaded tables and an effective limit of
zero. A drift or unexpected conflict during
activation must stop the change and be brought to the coordinator.

The controls for safe use require an actual table answer with zero
replies at the exact clock and at a different clock where the rule
allows it. Both zero-clock directions are checked inside the effective
probe limit with the real fixture and with a no-table control. The
positive-to-zero check keeps the same real tables at the write and read.
A zero-clock seed with those tables can receive a direct probe, so the
ordinary-score seed for the other direction searches without the tables.
The separate fresh W4 control verifies the direct clock-0 probe. Positive
clocks 1 and 2 share an ordinary score with the same tables and probing
context. The companion empty-directory case exercises the safe
zero-to-positive read with `None` for loaded tables and an effective
limit of zero. Separate checks read the real slot after a move-only refresh and assert the D117
boundary at 99 plus one ply and at `u64::MAX`. The D93 mate reader uses
the position's actual clock. Its existing assertions cover both signs,
plies 0 through 3 and both edges of the window, with additional checks at
a compatible different positive clock and at a clock which refuses reuse.

The focused candidate registrations use the real read and its actual
source and eligibility observations. W2-98 stores an ordinary upper
bound of 0 at depth 1 with window `(0, 1)`. Its two quiet plies reach
100, while the remaining depth and clock sum to 99. Reading back at 98
must reuse the bound. W1 keeps the committed four-piece tables on at
both searches. Its seven-piece position is above the effective limit.
The ordinary lower bound uses window `(-i32::MAX, CHECKMATE - 4)` and
replays two quiet plies. The score can end the search in both directions
between clocks 0 and 97. Its mate distance is checked both in the slot
and at the read. The W4 companion loads the same four-piece tables but
sets `SyzygyProbeLimit` to 3. Its four-piece position also permits the
ordinary read in both directions. The tests reuse the fixture positions
and compare the remembered hint when one exists. Each runs the same
matched read with a second window where eligibility is unchanged and a
cutoff is unavailable. A cutoff must return immediately, with zero
replies and no probe call.

The D117, D191 and D195 runs use the named receiving variations in
fisher-2a6.2 and fisher-6om1. These compare the retained table, zero
slots, and score withholding with remembered moves kept. A difference
must go away when the responsible reads are withheld. The real stored
score or bound is checked under its storing and receiving variations.
D119 alone must give the same result under both paths. The checked
place must agree with plain minimax when there is no score reuse. A
historical difference that no longer occurs receives no exception.

## Recheck on the production revision

Run the two crates' activated tests, including real slot and return
metadata, both successful and refused attempts, and all 140 sessions.
Repeat the deliberate faults against the production paths, especially
both principal variation search attempts, the failed aspiration attempts
that contribute to the finished depth, terminal edges, table returns and
the move-only refresh. Repeat the same-clock exception and the
mixed-clock faults with real candidate slot metadata. Check both
directions above the probe limit and the cases where a matched score is
eligible but the window prevents its use. The disposable observation
controls catch a
single missing contribution in a recorded search. They do not establish
that the future production paths propagate the value. Check the exact
candidate on the same observer and Syzygy fixtures. Retain both controls
of the repetition comparison. Run `test_layout_problems` and
`scripts/checks/test-heavy-checks` on the assembled tree. Run the full
`scripts/check`, the mutation proof check and diff mutation on the
production change, with no change to the staged expected values.

The coordinator owns the hosted identical games check (D80) for the
dormant branch. It covers all 100 openings under conditions 3, 200 games
against the exact parent. No claim of strength or speed depends on it.

## Disposable controls on the exact parent

Run the Rust controls after activation with
`cargo test --locked --release -p search --lib -- --exact <name> --nocapture`.
The UCI test uses `-p fisher --test transcripts`. `controls.py` runs one
named test per command and requires the intended diagnostic. It uses the
debug profile for overflow, where an unchecked sum must fail visibly.

| Control | Required observation on the disposable build |
|---|---|
| Retained search and one-ply margin | The specified ten retained differences and ten observed score returns must each report their intended diagnostic. Ten missing observer records are rejected. The margin alone still misses W3 at 97 and W4 in both colors. |
| Exact clock with moves kept | 140 forms and all ten move-hint traces pass. The safe-use test refuses this control at the allowed different clock. |
| Chosen variation alone | W3-97 still reports b6b5 178, where the staged first rank is d5b5 197. |
| Fifty-move draw ahead of checkmate | W1 at 98 loses the staged mate at MultiPV 3, in both retained and fresh forms and both colors. |
| Refuse the hint or suppress the probe | The first reports a missing seed hint. The second reports that the fresh clock-0 child received no D128 answer. |
| Unchecked sum or wrong mate distance | The sum overflows at `u64::MAX` in debug. The mate-distance copy fails the actual-clock D93 window edge. |
| Drop the clock or drop the plies during refresh | Each change fails against the intact metadata in the actual slot, even though its score and remaining depth survive. |
| Drop a search contribution | `tests::aspiration_windows::halfmove_clock::the_aspiration_audit_can_replay_the_observed_legal_moves_and_slots` catches the removal of a distinguishing branch from a fail high and from a fail low, and the loss of a single table return at its parent. It also exercises quiet evasions past the horizon and the full second attempt of principal variation search. The controls for the table return's own field and the finished root's field change the whole field and are separate from these branch omissions. |
| Wrong, omitted or duplicated nested return | `nested_principal_variation_retries_are_checked_by_play` derives the observations from actual Leave events and legally replayed move clocks with zero table slots. It never copies the expected retry vector. The intact return order passes and each single fault is rejected. |
| Populated table and occupied cluster | The `metadata` control populates real slots while leaving their reuse rule as on the parent. All existing D190 registrations pass. Altering a different occupied slot's depth fails the original D190 audit. |
| Probing within the limit | Restricting ordinary scores to the exact clock only when the loaded tables can probe breaks the W4 read from 1 to 2. The same control leaves the permitted zero-to-positive read intact when the empty-directory fixture supplies no tables. |
| Bounds across the rule | The real W1 lower bound is refused at clock 98 and the W2 upper bound is refused at clock 1. A separate W1 control derives each legal boundary from the searched moves and requires a return below 100 and refusal at 100. The unsafe-lower, unsafe-upper and one-ply-conservative read controls fail independently. |
| Same clock at the length boundary | `same-clock-length` removes just the same-clock exception. W2 loses its cutoff of 0 at clock 98. The healthy marker control passes the real read. |
| Loaded tables above the probe limit | `mixed-clock-with-tables` wrongly refuses W1 when tables are loaded. `loaded-limit` substitutes the loaded maximum for the effective configured limit and wrongly refuses W4. Both tests pass with the intact guard. |
| Actual read observations | The marker controls exercise the live read and report its decision before the window check. Omitting eligibility or reporting a different matched slot fails even in the open window. Reporting consistent wrong plies at the store and read still fails the legal replay. |
| Drop an earlier attempt | `tests::halfmove_clock::d139_puzzles_expose_the_loss_of_earlier_attempts` exercises fixture 000mr, where losing the narrow attempt also shortens its parent after b5a4. In 003aS the earlier attempts each reach six plies and the last reaches five. In 00IDw a single earlier attempt reaches six and the last reaches five. The test derives these differences by replay, with zero slots throughout. |
| Root write after aspiration retries | `four_real_slots_expose_an_earlier_aspiration_attempt_at_the_root_write` repeats 00IDw and 003aS with four real slots and verifies that each root's slot comes from a run with a longer earlier attempt. `a_real_root_slot_carries_the_plies_from_earlier_aspiration_attempts` reads the actual final slot and catches the marker control that changes only the stored plies. No root return is rewritten in that control. |
| Drop the edge at 100 | `the_search_counts_the_edge_to_a_fifty_move_draw` uses W3 in both colors. `the_search_counts_the_edge_to_checkmate_on_the_hundredth_ply` uses both W1 hundredth-ply positions and legally replays the checkmate. Each first exercises the edge contribution on an observation from the real search. |
| Repetition | Both repetition registrations pass with each selective read matched by variation and returned value. Only the proved reads are withheld. Case C's other receiving path and E's subsequently corrected bounds can keep their scores. The checks include both review cases, B through E, G and R1 through R3 at MultiPV 1, 2 and 3, and H and I in the 20-go prefix of a26cdca7. |

The new candidate registrations also ran on the retained search. Each
missing return or slot field was reported as an absent observation. The
two zero-clock directions reported the actual ordinary score of 25 where
reuse must be refused within the probe limit. Those failures are
repeatable and are separate from the structural and single-fault
controls which pass on the retained search.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| All staged clock sessions are checked strictly | A missing case or form, incorrect depth or rank, bound at depth 2, illegal move or differing best move | The merged fisher-3awv.1 cases | 140 forms, exact-clock control green. Only the recorded 10 differ on the retained build | c5d4f310 plus disposable activation |
| The selective checks distinguish wrong score reuse from move order and probing | A retained score is still used, a hint is lost, the required probe disappears, or safe reuse is blocked | D117, D128, D137, D200 and actual observed slots | All ten reads traced. The unsafe and overly restrictive guards fail independently, including the same-clock exception and the mixed-clock cases above the probe limit | c5d4f310 plus disposable controls |
| Plies are independently checked across branches, attempts and table returns | A legal path cannot be replayed, or a returned or stored length disagrees | Legal replay of the actual observer, including the D190 audit and D139 puzzle inputs | Structural replay and individual observation controls pass, including metadata and eligibility when the window prevents a cutoff. Reading actual production metadata is due in fisher-3awv.3 | c5d4f310 plus disposable activation |
| The stage activates and reverses mechanically | A pinned file differs, a test is missing or a path outside the manifest changes | Exact manifests and the existing coverage fixture | Apply, reverse and reapply verified. The active layout check and coverage self-test under the lock pass | c5d4f310 plus disposable activation |
| The retained build plays as before | The bench total, a literal session or a D80 game differs | Parent bench, literal tests and D80's 100 openings under conditions 3 | Both release benches give 275187. D80 and the independent reviews are pending with the coordinator | c5d4f310 and the dormant verifier |


### Corrections after review of d8f74f42

The first version compared the order of retries entered with the order of
retried moves returned. A later-entered retry nested inside an earlier one
can return first. The observations now match by the original play index,
with a separate legal replay of the actual return stream for the control.

The first D190 slot comparison omitted D200 fields only from the observed
cluster after a write. A populated starting slot therefore made four
existing registrations fail without any difference in their original
fields. Both sides of that comparison now use the D190 fields. The
separate D200 replay checks the original slot metadata at the start and
after writes. The populated-slot control keeps the parent lookup behavior
so it tests the comparison independently of the candidate's eligibility.

The read controls use real table writes from the staged W1 and W2
positions. The W1 lower and W2 upper answers used on the retained build
are 99996 and 0. They are reported as observations of the failure.
Eligibility and the safe boundary come from D200 and the legal replay,
not from either value. The root-write control likewise uses independently
replayed attempt lengths as the expected maximum. Its disposable slot
markers exercise the real field without claiming that the retained
search already returns or propagates D200 metadata.


### Safe reuse after review of f78b9013

The earlier entry checks did not depend on the same-clock exception at
the length boundary, or on permitting a zero-clock transition with
tables loaded when the position is above the probe limit. The three
focused registrations now exercise those cases at the real lookup.
Their disposable controls use markers in the actual slot and report the
guard that actually ran. Their expected lengths come from replaying the
seed search, including any legal quiet replies past its nominal depth.
The controls make no claim about how the retained search computes or
returns that length.


The activated glossary check also caught ten uses of the banned parser
identifier `row`. The two parsers now use `line` or `lines` for text and
`fields` for the split fields. Both the activated glossary check and
the remaining activated static gates pass.

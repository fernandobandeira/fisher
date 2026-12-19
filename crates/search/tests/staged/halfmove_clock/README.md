# D200 halfmove-clock verifier

This is the dormant verifier for fisher-3awv.2, based on
`c5d4f31058a474da9d6855a95ef2ad0bace887bd`. Fisher-3awv.3 activates it and
supplies the observations described below. The expected values are the
unchanged fisher-3awv.1 files merged in `0c592de0`. The separate evidence
merged in `c5d4f310` belongs to fisher-18i8. Its same-clock case is outside
this verifier.

## Activate in a disposable worktree

From the dormant checkout, using Python 3.11 or newer:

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
test module starts with `#![cfg(test)]` and uses LF.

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
rows of `verification/expectations/halfmove-clock-reuse/cases.tsv` in every
specified form. The 140 processes use the default Hash and wait for
`bestmove` before advancing. The verifier uses Fisher's transcript I/O
and the independent chess replay. It requires legal moves, exact scores,
the specified depths, each rank exactly once, and the staged `bestmove`.
At the final depth it compares only the first move of each variation.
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

The test-only fields added to the existing observer are empty on the
retained engine. Populate them directly at these sites in fisher-3awv.3.
Leave the verifier's independent replay unchanged.

| Field | Source at activation |
|---|---|
| `Attempt::plies_before_reset` | Plies in the result of each actual search attempt, before its caller combines attempts. Include the horizon and a score or bound returned by the table. Record none on interruption or error. At the root record each attempt before merging other attempts at the same depth. |
| `Record::retried_move_plies` | In the order they return, the play index and the plies returned by `search_move` to its caller when both searches of the played position returned. Count from before the move. If the move is a capture or pawn move, it contributes zero. Associate by the observer's play index, even where two moves reach the same position hash. |
| `Record::finished_plies_before_reset` | Plies in the actual finished root result across its attempts. Leave empty when no depth finishes. |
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
move hints. When adapting its read comparison, apply D200's ordinary
score rule to the source metadata checked by the new replay.

The controls for safe use require an actual table answer with zero
replies at the exact clock and at a different clock where the rule
allows it. Both zero-clock directions are checked inside the effective
probe limit with the real fixture and with a no-table control. Separate
checks read the real slot after a move-only refresh and assert the D117
boundary at 99 plus one ply and at `u64::MAX`. The D93 mate reader uses
the position's actual clock. Its existing assertions cover both signs,
plies 0 through 3 and both edges of the window, with additional fits and
refusals at positive clocks.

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
the move-only refresh. The disposable observation controls catch a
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
| Retained search and one-ply margin | 10 retained differences and 10 matching slot reads. The margin alone still misses W3 at 97 and W4 in both colors. |
| Exact clock with moves kept | 140 forms and all ten move-hint traces pass. The safe-use test refuses this control at the allowed different clock. |
| Chosen variation alone | W3-97 still reports b6b5 178, where the staged first rank is d5b5 197. |
| Fifty-move draw ahead of checkmate | W1 at 98 loses the staged mate at MultiPV 3, in both retained and fresh forms and both colors. |
| Refuse the hint or suppress the probe | The first reports a missing seed hint. The second reports that the fresh clock-0 child received no D128 answer. |
| Unchecked sum or wrong mate distance | The sum overflows at `u64::MAX` in debug. The mate-distance copy fails the actual-clock D93 window edge. |
| Drop the clock or drop the plies during refresh | Each change fails against the intact metadata in the actual slot, even though its score and remaining depth survive. |
| Drop a search contribution | `tests::aspiration_windows::halfmove_clock::the_aspiration_audit_can_replay_the_observed_legal_moves_and_slots` catches each of fail high, fail low, quiet evasions past the horizon, table returns, the full second attempt of principal variation search and the finished root. These faults each remove one observation on the replay of an actual search. |
| Drop an earlier attempt | `tests::halfmove_clock::d139_puzzles_expose_the_loss_of_earlier_attempts` exercises fixture 000mr, where losing the narrow attempt also shortens its parent after b5a4. In 003aS the earlier attempts each reach six plies and the last reaches five. In 00IDw a single earlier attempt reaches six and the last reaches five. The test derives these differences by replay, with zero slots throughout. |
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
| The selective checks distinguish wrong score reuse from move order and probing | A retained score is still used, a hint is lost, the required probe disappears, or safe reuse is blocked | D117, D128, D137, D200 and actual observed slots | All ten reads traced. The margin, exact-clock-only, no-hint and no-probe faults fail their respective checks | c5d4f310 plus disposable controls |
| Plies are independently checked across branches, attempts and table returns | A legal path cannot be replayed, or a returned or stored length disagrees | Legal replay of the actual observer, including the D190 audit and D139 puzzle inputs | Structural replay and individual observation controls pass. Reading the actual production metadata is due in fisher-3awv.3 | c5d4f310 plus disposable activation |
| The stage activates and reverses mechanically | A pinned file differs, a test is missing or a path outside the manifest changes | Exact manifests and the existing coverage fixture | Apply, reverse and reapply verified. The active layout check and coverage self-test under the lock pass | c5d4f310 plus disposable activation |
| The retained build plays as before | The bench total, a literal session or a D80 game differs | Parent bench, literal tests and D80's 100 openings under conditions 3 | Both release benches give 275187. D80 and the independent reviews are pending with the coordinator | c5d4f310 and the dormant verifier |

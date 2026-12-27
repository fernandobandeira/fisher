# Iteration 19 verifier

Fisher-d4k.3.2 stages tests for the late move reduction specified on
fisher-d4k.3. The verifier uses the already reviewed
[iteration 19 cases](../../../../../verification/expectations/iteration-19/README.md)
from #409. The parent is `5ae1e47c11cac46693b6417c553dfffadd711b33`, tree
`2e693af9da01df5ee24bf296063b31ed5d45430b`. The repaired search reference is
`caa096f4cfca4181bc4ec0f78470e12a92f50ecf`.

## What the tests read

| Evidence | Observation |
| --- | --- |
| `questions.tsv`, `moves.tsv`, `effects.tsv`, `below-null.tsv` | Each question uses its staged mode, earlier positions, bounds, and memory. The receiving test records each ordered move and the real position, ply, depth and bounds that its searches receive. It checks the returned score against beta, origin and band, and which result the parent kept. Completed effects compare every actual parent history credit in order with its color, move and value. Both physical killer slots at each stated ply must match, including empty slots. The parent cannot write a killer or offer an ordinary table score while its chosen move is unresolved. |
| `origin.tsv`, `origin-trace.tsv` | Cold and warm known tablebase returns of +1, −1 and 0 below beta, and the corresponding remembered returns with unresolved origin. The trace follows the actual receiving positions to the real table probe or remembered answer. The parent result must keep the last attempt’s score, origin and variation and the maximum length of both attempts. Parent credit requires a final cutoff and comes after the move returns. |
| `stops.tsv`, `unreadable.tsv` | Exact charges, both physical killer slots, actual writes and the parent entry, parent history credit, the attempt that stopped and restoration after interruption or a real table error. The physical table at exit must match the table at the refusal or reader failure, after any ordinary replacement. The damaged directory precedes the healthy directories. The ten stops after the last play are completed controls. The reader control independently opens all ten damaged-table positions and checks the whole tables again. |
| `delivery.tsv` | Search observes the refused move, actual ply and receiving depth. Deepening checks the total charged through interruption using the internal return. UCI checks the node count of the last finished depth and the best move and ponder delivered from its first variation. Both layers compare the interrupted result with a fresh search capped at that depth in the same mode. The instrumented UCI replay also checks the receiver at the interrupted depth. |
| `actual-roots.tsv`, `sessions.tsv`, `root-mates.tsv`, `claims.tsv` | Both modes use actual root searches. The selective mate sessions observe receiving reductions where the staged cases reach them. Every reported mate is judged against all defences, including every eligible root at a first-place loss. Legal replay requires checkmate at the stated distance and checks draws, including a second occurrence below root, as does the bounded mate proof. A displayed variation that reaches checkmate requires a mate score, even past the horizon. The shared UCI grammar and distance checks cover every wire score in the mate and delivery sessions. |

The receiving records are emitted at `search_position`, before horizon,
table and null-move handling. Each legal play has its own admission identity.
The receiver keeps that identity and its actual enclosing search. The
existing observer supplies the successful plays, actual table reads including
misses, writes, callback outcomes and raw returns. The verifier binds those
to the receiving search, so a total or a caller's description cannot replace
an attempt. It captures the last variation and the actual parent credit
before buffers or descendant history can obscure them.

For each positive `credited` value, the completed-effects check also reads
that move's retained history for the mover. The positive stop and
unreadable-table endings and actual origin cutoffs compare the retained
credit with their observed write where the staged case supplies no value.
An ending with no parent credit can still leave changes from descendants.

When legal replies complete a question, their best score in the mover's
sign must reach the parent answer and the actual ordinary table offer.
A real upper probe can cap the answer and a lower probe can raise the
score and the offer's alpha. Where a reply supplies a non-cutoff result,
the retained variation and origin must agree with a best-scoring reply.
The ordinary table entry must carry the same score in its distance
representation when the clock permits storage. The offer carries the
accepted cutoff move or the selected move above alpha. On a fail-low the
offer must omit the hint. The table can retain the matching entry's earlier
legal hint. The staged `no move` field requires physical absence.
For a scoreless entry the staged field supplies the remaining depth.
Any hint present there must be legal in the parent position.
Refusal and reader-error endings also check write timing, even if an
unwind restores the final memory slots.

`refused-by` documents each boundary. `below-null.tsv` stores the bounds
from the reply's side, as emitted by the staged derivation. The runtime
assertions use the issued depths, charges, effects and stopping observations.
Aggregate reduction counts in `actual-roots.tsv` and columns ending in
`by-the-model` select cases for observation and supply no literal runtime
counts. The actual-root check finds the earliest observed reduction by mover
ply, one before the receiving ply. It rules out reductions at the root, at
ply 1 and in exact search. The per-row `first-ply-that-reduces` value describes
the model's traversal, including a dash when the model did not reduce. The
failure message includes it for comparison. The wrong-form totals in
`faults.tsv` also describe the independent model.
The landed exact session names, default counterparts, 55 other default
sessions, option sessions, D200, active null-move tests and D204/D205 checks
continue to run as they were registered. The existing fallback transcripts
cover `go nodes 0` and `go nodes 19`. The ranked checks still use the real
Syzygy ranks and include the warmed, mirrored, cleared and fresh controls
for remembered mates.

The expected files and their source inventory check 39 and 232 digests on the
parent. For a source audit after a production trial changes the default
bench signature, use `crates/bench/tests/signature.rs` from the pinned
`caa096f4` reference. The exact search counts in deepening use the historical
`e2c3631b` bench signature. The ten separately registered iteration 18 option
sessions contribute four shallow or three-piece searches beyond the 186 live
inventory entries.

## Activate on a disposable export

Run from the root of a disposable export of the staging revision. Use the
repository's pinned Cargo toolchain. Keep the staging branch dormant.

```sh
S=crates/search/tests/staged/iteration_19
python3 -I "$S/activate.py" dormant
cargo test --locked --workspace -- --list > "$OUT/before"
cargo test --locked --workspace -- --ignored --list > "$OUT/before-ignored"
cargo build --locked --release -p fisher
shasum -a 256 target/release/fisher > "$OUT/before-binary"
target/release/fisher bench > "$OUT/before-bench"
python3 -I "$S/activate.py" activate
python3 -I "$S/activate.py" check
cargo fmt --all -- --check
cargo test --locked --workspace -- --list > "$OUT/active"
cargo test --locked --workspace -- --ignored --list > "$OUT/active-ignored"
cargo test --locked -p search -p deepening --test iteration_19_sources
cargo build --locked --release -p fisher
shasum -a 256 target/release/fisher > "$OUT/active-binary"
target/release/fisher bench > "$OUT/active-bench"
cargo test --locked -p search --lib tests::late_move_reduction::
cargo test --locked -p deepening --lib tests::limited_delivery::
cargo test --locked -p fisher --test transcripts scripted_transcripts::late_move_reduction::
python3 -I "$S/observe-mode.py" "$OUT/mode" --faults
python3 -I "$S/activate.py" reverse
cargo fmt --all -- --check
cargo test --locked --workspace -- --list > "$OUT/reversed"
cargo test --locked --workspace -- --ignored --list > "$OUT/reversed-ignored"
python3 -I "$S/activate.py" test-lists "$OUT/before" "$OUT/active" "$OUT/reversed"
cargo build --locked --release -p fisher
shasum -a 256 target/release/fisher > "$OUT/reversed-binary"
target/release/fisher bench > "$OUT/reversed-bench"
cmp "$OUT/before-binary" "$OUT/reversed-binary"
cmp "$OUT/before-bench" "$OUT/active-bench"
cmp "$OUT/before-bench" "$OUT/reversed-bench"
```

Compare the ignored lists by the lines ending in `: test`, keeping duplicates.
The added equality targets each contribute an empty ignored-test summary. The
normal lists also preserve multiplicity, including the two identical names
for the search-mode source checks. Run
`cargo test --locked -p search -p deepening --test iteration_18_sources`
before activation, during activation and after the inverse. The full
activated workspace on the retained search must fail only the eight checks
that need reductions. [Test names](test-names.txt)
records the full added set. [Before](before.sha256) and [after](after.sha256)
record each registration and copy and their digests. A dash records a path
absent before activation. [Staged](staged.sha256) identifies the exact Rust
sources. The search unit sources in `src/tests/` each have the 14-byte
`#![cfg(test)]` marker with one LF followed by the full staged source. The
deepening unit source is also copied with its marker. Search and deepening
each compile their own marker and byte comparison. Fisher's transcript module
is registered directly from the staged path. None of the added tests is ignored.

[The activation patch](activate.patch) adds registrations and test-only
observations. Search and deepening register from their `src/tests.rs` files.
The probe and play admission retain their ordinary calls and error propagation.
The test build wraps the real probe and the single admission call to capture
the table at failure, before the same error propagates.
On the retained parent release build, the active binary differs from the
dormant binary. It equals a separate control built with blank lines in place
of every insertion in `lib.rs`, `history.rs` and `move_order.rs`. That
control keeps the active source line positions of all ordinary code. The
inverse restores the dormant binary exactly. All three bench runs agree on
every position and total 268,661. Record the activation-only baseline
separately from the production trial's bench so that search changes are
measured against the activated parent.
Both previously registered `src/tests/search_mode.rs` sources retain their
exact bytes. The optional [mode observation](observe-mode.py) applies
[its own patch](observe-mode.patch) to the disposable export and reverses it
after use. The patch writes the actual flag and depth from the receiving
root search to standard error only in the instrumented build. It runs the
same 96 UCI mate sessions including MultiPV and mate limits, and the first
node-limited delivery case on retained main. The trace must cover every
completed depth and the next receiving call when a node limit interrupts.
The same disposable observation records each delivered mate's depth,
place and signed distance in plies before the UCI writer. The wire report
must match, even if a faulty writer both hides the mate and drops the
checkmating move. Legal replay and the independent mate proof still apply.
The faults invert the handoff for mate-limited searches and for MultiPV
greater than one, then force exact search and omit the trace separately
at the interrupted depth. The mode comparison adds no node counts.
`activate.py reverse` reverses the activation patch and removes only
the added copies after verifying their bytes. It compares each resulting path
against the parent digest. Perform the initial activation on the specified
parent before developing the trial. Preserve the observer links at each
actual call when production changes how the reply is searched. Carry the
active-to-staged source comparison onto the trial tree and record the actual
registration diff and inverse for that tree.

### Observe full delivery on the reviewed trial

From the repository that contains the exact reviewed **activated** trial
commit, use its full commit ID as `TRIAL`. Record the commit and tree and
derive the search-library digest from the committed blob. Use a fresh
directory for `SCRATCH` and keep `OUT` outside it.

```sh
git rev-parse "$TRIAL^{commit}" "$TRIAL^{tree}"
git cat-file blob "$TRIAL:crates/search/src/lib.rs" > "$OUT/reviewed-search.rs" &&
    shasum -a 256 "$OUT/reviewed-search.rs"
git archive "$TRIAL" | tar -xf - -C "$SCRATCH"
```

Use the printed SHA-256 as `TRIAL_SEARCH_SHA256`. Run from the resulting
disposable export with the reviewed staged files and active copies in place.

```sh
S=crates/search/tests/staged/iteration_19
python3 -I "$S/observe-mode.py" "$OUT/mode" --delivery all \
    --trial-search-sha256 "$TRIAL_SEARCH_SHA256"
```

The trial invocation checks the supplied search-library digest before
instrumentation and after reversal, including when a test fails. It checks
every other registration and both inventories against the released manifests
and verifies the active copies byte for byte. Derive the digest from the
reviewed commit before the scratch run. The parent activation, check and
inverse continue to use the released search-library digest.
The trial check enforces the reviewed `history.rs` and `move_order.rs` digests.
Raise any trial changes to those paths for disposition before proceeding.
The trial readings inspect the `lib.rs` observer calls at their actual
receiving sites. Supplying the independently derived trial digest verifies
the input identity.

### Historical manifests

The parent matches the measurements in fisher-d4k.3 comments `55937d35`
and `8b893857`. Each listed legacy pin stays at its original bytes.

| Manifest and line | Pinned digest | Parent digest with prior registration |
| --- | --- | --- |
| `iteration_18/wiring.after.sha256` line 6, `crates/fisher/tests/transcripts.rs` | `d1ce833d68e64661e14daf7a91d6ae3614b5eb5cce5cb3ec2be5aa50302f57f4` | `3b101cd690062eeb802f7a3b770a6a3873f6c0b689f760f84a56f45cd9eef6bd` |
| `iteration_18/SHA256SUMS` line 5, `crates/fisher/tests/staged/iteration_18/mod.rs` | `aaff7be3964a9bcdb6f01e56f635f87736c26e83859c2e4000613d43a937047c` | `ea4f2a8a7939f6fad1510572a4b4798703e25299ff519bdbcb427d9be31be146` |
| `probing_below_root/after.sha256` line 10, `crates/search/src/tests/syzygy.rs` | `60a9ea987e0c20a1804153650a8f0e6a583365fed771d6f41a7e744149adbef3` | `f4a5654bcd1b4c8d88b93e6e31350239f88176af58f5a9df275318fe72a027ef` |

Removing just the prior D207/D208 registration from each path in memory
restores its pinned digest. The #398 manifest passes 28/29 registered and
29/29 with the D208 registration reversed. The new activation touches three
paths referred to by historical manifests. The parent digests are
`382260cf2397e805a7c4f077b6884c801e5355fdb4e13db2ea5afc00382ddfe4` for
`crates/search/src/lib.rs`,
`ba5ca19c0865a35f45ed0ea1b2babe0a36281ded0dfd61bd386b6404ea9abbc2` for
`crates/search/src/tests.rs`, and
`193e3bb5109ef0bf7bd1ea7b4c12df2cfa76e6be4f8fb84cb2d8cfc3a51c5bba` for
`crates/deepening/src/tests.rs`. Each of the 16 historical entries for those
paths already differs at the parent and has the same mismatch status after
activation. This includes the iteration 17 source and successor inventories
under expectations. The parent and active digests are in the new manifests.
Both retained iteration 18 source checks pass during the new activation.

### Mutation proofs on the activated parent

The dormant and reversed parent pass
`python3.15 scripts/checks/check-mutants --check-proofs`. On the activated
parent, the same command reports one stale digest. The test observations in
`search_position` change that function's digest as a dependency of the
reviewed `BestReply::wins_tie` mutant. The other reviewed function and
dependency digests stay current. The released activation and its inverse
leave the proof registry at its parent bytes.

On the exact fisher-d4k.3.3 trial, use the D203 independent proof review to
establish whether each affected proof still applies before refreshing its
digest. A change to `.cargo/mutation-gate.json` requires its own
`Guard-Change:` line stating why. Run the proof check on the reviewed
trial and record the result there.

## Failures and handoff

On the retained parent export, the dormant and reversed test lists each
have 1,363 tests and 43 ignored. Activation adds exactly 18 names with the
same 43 ignored. The released binary and its dependency list are byte
identical before and after staging in the same export. The independent
inverse comparison checks every parent path. The activated source comparisons,
the direct search controls, the actual-root and exact-mode exclusions, the
checking move and damaged reader controls, the mate judge, and both UCI
mate suites pass. The other eight activated tests require the trial and
fail on the retained parent.

The retained parent is the missing-reduction control. The activated receiving
test observes remaining depth 2 instead of 1 on `control` move 4, `g1f1`.
The expected full retry is also absent in `equal-to-beta` and
`cursed-win-king cold`. The first delivery refusal is `b6a5` rather than the
staged `a3a4`. Through UCI and deepening the retained parent reports 7,250
nodes instead of 7,129 at the last completed depth for
`avoidable-knight-and-bishop-reduced-move-itself`. The healthy
`full-attempt-meets-the-error` question spends 10,747 rather than 6,123 with
the retained search. The unchanged expected answers name the trial.

On a scratch export of the activated retained parent,
`python3 -I "$S/faults.py" "$OUT/faults"` runs the local faults one at a
time (including with Python 3.9). It requires the named test to fail at
the intended observation and then pass after restoring the changed bytes.
The script verifies the strict activation manifests. Its replacements
target the retained parent. It can also run a named subset. Use
`--release` to run the faults with the release profile.
The retained `exact-search` question rejects a real early `g1f1` credit and
an illegal `e2e4` in its parent killer slots. The actual UCI writer’s
centipawn replacement at MultiPV place 10 or higher and past the horizon
fails both staged mate suites. The instrumented suites also reject removing
the last variation move together with that replacement. The retained
`beta-minus-12752` question rejects an early killer and a parent lower-bound
offer. That question and its mirror also reject rolling back the credited
history immediately after the cutoff, even though the credit event remains.
A separate pair of faults flips the sign only in the parent result or only
in its raw table offer. The `exact-search` fail-low rejects a negative mate
substitution in either channel while each still has an upper bound.
The same parent questions in both colors reject a physical key taken
from the opponent's legal replies. Each staged `no move` requires absence
in the ordinary table entry. The named retained hints and the scoreless
clock-boundary checks still use their respective staged fields.
The first refusal rejects a killer write even when
the faulty unwind restores both slots.
A table clear at the first refusal fails the comparison with the
table at the moment the play was refused. Refusal and delivery faults use the first corresponding
landed case, which the retained search can reach. The paired partial-result
rewrite changes the reported variation and its matching best move and
ponder together. Both layer checks must reject it against the fresh depth
control. The collision control owns the directory and sentinel it uses,
and verifies both survive a refused second creation. The source and registration controls exercise one-byte
drift in either crate, missing and extra paths, compiled test names, and the
restored parent. The deepening fault inserts one LF after the test marker.
Its compiled equality check must fail and pass after the byte is removed.

Under D192, the production author makes and runs isolated disposable wrong
copies of the exact fisher-d4k.3.3 trial using the independently specified
cases below. If an earlier row masks the intended failure, focus temporarily
on the named row. Restore both the faulty edit and any temporary focus,
then rerun the affected suite unfiltered and require it to pass. Record
the trial revision, case, isolated change, failing observation and green
restoration. Independent reviewers reproduce the evidence on the same
trial. Changes to the verifier stay with the verifier author. Preserve
the released inputs and check every earlier active suite in both modes.

- Omit a qualifying reduction and reduce an excluded move at each boundary.
  Include exact mode, actual and direct ply 0, direct ply 1, both beta edges,
  raised reply alpha inside a wide parent, earlier return gates and a legal
  reply below a null move. Use the direct order and receiving depth for the
  discovered and castling checks. Preserve the king defences `e5e4` and
  `e4e5` in the existing evaluation-below-beta controls.
- Omit equality, both band or origin retries and add one where the shorter
  attempt dismisses a stalemate. Cover the zero-score tablebase origin, both
  signs, remembered returns, the full retry at the wrong depth or bounds,
  and negation on the wrong side. A duplicated admission of the original
  move or a repeated draw decision between searches must fail even when an
  extra search charges no descendant. Use the staged second-occurrence
  controls for a missing or doubled reply on the shared path.
- Substitute the shorter score, origin or variation after retry. For known
  tablebase returns outside the bands (including `cursed-win-king cold` and
  the warm, negative and zero cases), restore the shorter score and
  `Tablebase` origin only after the real full retry and require the parent
  return comparison to fail. The full numeric score comes from that actual
  attempt. In `confirmed-at-beta` and its mirror, keep the correct full
  move return for `b1c3` and `b8c6`. Substitute the actual shorter mover
  score only in the final parent result, then in a separate fault substitute
  it only in the ordinary table offer. Require each fault to fail even
  though the score still reaches beta and the offer is a lower bound.
  In `mated-at-the-edge` and its mirror, keep the correct full move return
  for `g1f1` and `g8f8`. Substitute the actual shorter mate score only in
  the final parent result, then only in the ordinary table offer in a
  separate run. Require each fault to fail while the answer stays below
  beta and the table offer still carries an upper bound.
  On the same full retries, offer an opponent's reply as the parent hint
  only after the correct fail-low move return and require the physical
  absence check to fail in both colors. On `confirmed-at-beta` and its
  mirror, keep the correct full move return and substitute a different
  legal parent hint in the ordinary offer. Require the accepted move's
  key to stand. Check that a fail-low with a matching prior hint can
  retain it and that the clock-boundary rows keep their scoreless entries.
  Credit the parent before returning from a dismissed shorter
  `g1f1` in `control`, and separately copy a child's physical killer
  slots to the parent there. On `beta-minus-12751` and its mirror, credit
  `g1f1` and `g8f8` just before the full retry. Demonstrate a premature
  killer store and a premature lower-bound table offer separately, using
  the shorter result and the actual parent depth for the latter. After a
  correct full cutoff, also roll back the history credit for each move
  and require the retained history comparison to fail.
  On a real origin retry, credit the staged
  move after the shorter tablebase result and before the full attempt.
  Use the cold and warm `cursed-win-king` rows, the negative
  `blessed-loss-knight` rows and the zero `table-draw-rook` rows. Require
  the actual early event to fail even if the full result later cuts off,
  and restore each fault. Suppress each actual lookup
  including a miss, substitute a score for a remembered move, and write at
  the other depth or skip the first write. Lose descendant credit, a length
  in either order, a remembered length or a failed null move's longer
  length. Add a null ply, add both attempt lengths, or apply the reset
  twice. Use the existing D200, D204 and D205 tests as regression controls.
- Move the refusal within either attempt or incorrectly admit the parent
  twice before the retry. Swallow the real damaged-file error reached in
  either attempt and try the healthy retry after the error with the same
  memory. Leaking a path, publishing a partial depth or giving a different
  stopped position must fail independently of the total charged.
  Clear surviving table entries on interruption and after a real reader
  error in each reached attempt. Require failure at the comparison with the
  image before unwind and restore each fault.
  Run the receiving-mode observer across every node-limited delivery row
  and its fresh completed-depth control. Force exact search only at the
  interrupted depth and require the staged delivery replay to reject it.
- On the reduction-reaching root searches, report an unproved winning or
  losing mate, promote a lower-place loss to first, deliver an illegal
  variation, or stop on an unproved mate. Exercise the exact versus
  selective setting and the eligible root and ponder checks. Replay the
  three remembered mate families and the ranked Syzygy suite in both modes.

For each production-dependent demonstration record the failing test,
staged case, exact isolated change, failure and green restoration on the
same trial head. The missing required retry tracked by fisher-do79 is outside
these cases.

### D210 admission checks and the actual trial

For fisher-d4k.3.5, start with the direct question or actual root. The
verifier uses the open receiver and accepted-play observations to find
the enclosing position and ply of every request. It checks the whole
position, the next ply and move legality before deciding whether the
request was accepted. It also checks the selected move wherever the
existing order observation applies. The en passant comparison follows
the staged convention for targets without a legal capture.

Replay each accepted play and check its reached position and the
receiving search from it. A null receiver inherits the enclosing ply
and uses the position after the null move without adding an admission.
Quiescence can play from an accepted descendant even when no new
receiver or selection was observed. Use the current open play through
recursive quiescence. A refusal advances neither the board nor the
ply. Check that the refusal's actually open attempt belongs to the
named attempt, including its first request when specified. Keep the
landed delivery move and ply comparisons.

The retained fault runner lists the independent source edits used before
production. The first equal-to-beta refusal in both colors is reachable
on the retained parent at admission 36 and charge 35. The retained
unfiltered stop test still first needs a full retry at admission 37.
Consequently the mirrored retained fault is exercised in its focused
row. The unfiltered restoration must reach the same missing-retry
assertion. Actual-root controls use the landed starting boards for
accepted and refused play. The two-variation root control refuses the
first request with no charge. The focused `win-knight-and-rook`
recursive quiescence control refuses `c6a7` at charge 5, ply 3,
two plies past its last receiver. The unfiltered search reaches the
corresponding accepted play. Their altered boards, clocks and moves
are disposable controls.

After landing this dormant correction, apply the released activation
unchanged to the exact fisher-d4k.3.3 trial. Preserve the production
search blob `8e81cd915706984173044cd4f0d7af9a546b2bd2` specified in D210.
Use the trial procedure above for each
separate fault, checking the intended diagnostic both focused and
unfiltered and passing both after restoration.

- On `equal-to-beta`, keep charge 36 and the first refusal of the full
  retry of `g1f1` at admission 37. Give that request a different legal
  board with the same pending `a7a6`. As a separate fault, keep the
  board and request legal `a7a5` after selecting `a7a6`. Also change
  the stated next ply on the correct board. Repeat with the mirrored
  full retry and its actual ordered move.
- At the longer stop that refuses admission 49, repeat the wrong board
  on the earlier accepted request and use it consistently in the real
  descendant. Check separately that a deeper refused request fails
  with a wrong position or ancestry inside the named attempt. Change
  the halfmove clock before a pawn move resets it, keeping the board
  and selection. Cover the corresponding shorter-attempt and mirrored
  paths and both mover score signs where applicable.
- Exercise a wrong board on the first actual-root request, including
  the refusal before the move is accepted. In the delivery case at
  `go nodes 9265`, change the position before `b6b4` while keeping
  the charge, move and ply. At `go nodes 28948`, change the enclosing
  board of the refused play past the horizon. Use a separately
  restored copy for each fault.
- Keep `avoidable-knight-and-bishop-last-play-inside-shorter-attempt`
  green at its staged limit, including the refusal two plies beyond
  the last receiver. Run all 55 healthy direct refusals and all 20
  healthy delivery refusals, along with accepted plays below a null
  move. These rows supply no refusal under a null move.

Use the actual trial traces to choose the faulty request. Do not derive
an expected board from another search or a model run. Record the exact
trial revision, reached event, charge, focused and unfiltered
diagnostics, restoration and byte equality. Rerun the prior fault
controls and preserve their intended observations. The trial author
runs these wrong copies and independent reviewers reproduce the
evidence. Any change to the verifier returns to its author.

The actual-root and mate-session searches require a finished result
at every requested unlimited depth they enter. An unexpected
interruption checks its observed plays before failing. This preserves
the position diagnostic when a wrong request is followed by an
unexpected exit. A finite limit interruption must agree with the
refusing callback, the charge at that request and every preceding
accepted play. The two-variation zero-limit control requires exactly
one refused request at charge zero, no accepted play and no result.
Delivery and its one-node continuation must reach the depth under
test. Their existing location, result and completed-attempt checks
still apply.

On the retained parent, run the following on an activated export.

```sh
python3 -I "$S/faults.py" "$OUT/root-exits" \
  clock-before-first-root-move interrupted-unlimited-root \
  clock-and-interrupted-unlimited-root empty-zero-limit-refusal
```

The first three controls use selective depth one, one variation, on
`win-knight-and-rook`. They change the clock before the first `g6g4`
at charge zero, interrupt after that move returns with one charge,
and combine the edits, respectively. The clock diagnostic must still
appear in the combined fault. The last control exits before requesting
the first move in the two-variation zero-limit run. It must fail for
the absent callback refusal. The focused and unfiltered tests pass
again after each edit is restored.

A legal request made directly by the open receiving search with
positive remaining depth requires its choice to have been observed
before admission. At an actual root there is no receiving search
ordering that move. At the horizon and in recursive quiescence, a
request can reach a legal play without an ordinary receiver's choice.

Run `faults.py` with `request-before-selection` on an activated retained
export. In depth two of `win-knight-and-rook`, request legal `e4e3` before
recording the ordinary receiver's choice of `b4b3`, at admission seven
and depth-local charge six. The focused limit makes the early request
a real refusal. The unfiltered run admits the same early request. Both
must fail for the missing selection and pass after restoration.

On the actual trial, repeat the early-request fault on the later full
retry of `equal-to-beta`, refusal 49 at charge 48. Request legal
`h2h3` before the ordinary receiver selects `h2h4`. Repeat on
`equal-to-beta-mirrored` using the actual selected move and a legal
alternative at that refusal. For the shorter attempt use the later
refusal 63 of `confirmed-by-play` and `confirmed-by-play-mirrored`,
where the resolved shorter mover score reaches a positive beta.
For a negative shorter mover score, use `mated-at-the-edge` and its
mirror. Their shorter remembered mate ends without ordering. Exercise
an ordinary receiver on the full retry there. Observe the signed
returns on the restored trial and the real open receiver in each
wrong copy.

At the delivery limit of 28,948, state whether the diagnostic came
from the refused trace or from the one-node continuation in
`check_last_play`. Show the actual refused request separately in a
disposable focused run, for example by isolating the case or marking
the real callback refusal. Preserve the unfiltered failure and
restore both runs. Record any earlier fault whose assertion changes
on the actual trial.

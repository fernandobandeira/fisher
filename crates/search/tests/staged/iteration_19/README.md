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
| `questions.tsv`, `moves.tsv`, `effects.tsv`, `below-null.tsv` | Each question uses its staged mode, earlier positions, bounds, and memory. The receiving test records each ordered move and the real position, ply, depth and bounds that its searches receive. It checks the returned score against beta, origin and band, and checks which result the parent kept. |
| `origin.tsv`, `origin-trace.tsv` | Cold and warm known tablebase returns of +1, −1 and 0 below beta, and the corresponding remembered returns with unresolved origin. The trace follows the actual receiving positions to the real table probe or remembered answer. |
| `stops.tsv`, `unreadable.tsv` | Exact charges, the attempt that stopped, and restoration after interruption or a real table error. The damaged directory precedes the healthy directories. The ten stops after the last play are completed controls. The reader control independently opens all ten damaged-table positions and checks the whole tables again. |
| `delivery.tsv` | Search observes the refused move, actual ply and receiving depth. Deepening checks the total charged through interruption using the internal return. UCI checks the node count of the last finished depth and the best move and ponder delivered from its first variation. |
| `actual-roots.tsv`, `sessions.tsv`, `root-mates.tsv`, `claims.tsv` | Both modes use actual root searches. The selective mate sessions observe receiving reductions where the staged cases reach them. Every reported mate is judged against all defences, including every eligible root at a first-place loss. Legal replay also requires checkmate at the stated distance. The exact and selective UCI suites check every completed depth and place. |

The receiving records are emitted at `search_position`, before horizon,
table and null-move handling. Each legal play has its own admission identity.
The receiver keeps that identity and its actual enclosing search. The
existing observer supplies the successful plays, actual table reads including
misses, writes, callback outcomes and raw returns. The verifier binds those
to the receiving search, so a total or a caller's description cannot replace
an attempt. It captures the last variation and the actual parent credit
before buffers or descendant history can obscure them.

`refused-by` documents each boundary. `below-null.tsv` stores the bounds
from the reply's side, as emitted by the staged derivation. The runtime
assertions use the issued depths, charges, effects and stopping observations.
Aggregate reduction counts in `actual-roots.tsv` and columns ending in
`by-the-model` select cases for observation and supply no literal runtime
counts. The wrong-form totals in `faults.tsv` describe the independent model.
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
python3 -I "$S/activate.py" activate
python3 -I "$S/activate.py" check
cargo test --locked --workspace -- --list > "$OUT/active"
cargo test --locked --workspace -- --ignored --list > "$OUT/active-ignored"
cargo test --locked -p search --test iteration_19_sources
cargo test --locked -p search --lib iteration_19
cargo test --locked -p deepening --lib iteration_19
cargo test --locked -p fisher --test transcripts scripted_transcripts::iteration_19
python3 -I "$S/activate.py" reverse
cargo test --locked --workspace -- --list > "$OUT/reversed"
cargo test --locked --workspace -- --ignored --list > "$OUT/reversed-ignored"
python3 -I "$S/activate.py" test-lists "$OUT/before" "$OUT/active" "$OUT/reversed"
```

Compare the ignored lists by the lines ending in `: test`. The added equality
target contributes an empty ignored-test summary. [Test names](test-names.txt)
records the full added set. [Before](before.sha256) and [after](after.sha256)
record each registration and copy and their digests. A dash records a path
absent before activation. [Staged](staged.sha256) identifies the exact Rust
sources. The search unit sources in `src/tests/` each have the 14-byte
`#![cfg(test)]` marker with one LF followed by the full staged source. The
deepening unit source is also copied with its marker. Fisher's transcript
module is registered directly from the staged path. All named files are
unignored and none of the added tests is ignored.

[The activation patch](activate.patch) adds registrations and test-only
observations. It leaves the three historical registrations named below
untouched. `activate.py reverse` reverses that actual patch and removes only
the added copies after verifying their bytes. It compares each resulting path
against the parent digest. Perform the initial activation on the specified
parent before developing the trial. Preserve the observer links at each
actual call when production changes how the reply is searched. Carry the
active-to-staged source comparison onto the trial tree and record the actual
registration diff and inverse for that tree.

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
29/29 with the D208 registration reversed. Of the observation and registration
paths touched by activation, only `crates/search/src/lib.rs` occurs in a prior
manifest. It already differs from `probing_below_root/before.sha256` and
`after.sha256` line 3 at the retained parent. The new test-only observations
leave the historical mismatch set unchanged. The actual parent and active
digests for that path are in the new manifests.

## Failures and handoff

On the retained parent export, the dormant and reversed test lists each
have 1,363 tests and 43 ignored. Activation adds exactly 16 names with the
same 43 ignored. The released binary and its dependency list are byte
identical before and after staging in the same export. The independent
inverse comparison checks every parent path. The activated source comparison,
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

On an activated scratch export, `python3 -I "$S/faults.py" "$OUT/faults"`
runs the 18 local faults one at a time. It requires the named test to fail at the
intended observation and then pass after restoring the changed bytes. The
script lists the exact source replacements and test names. It can also run
a named subset. The source and registration controls exercise one-byte
drift, missing and extra paths, compiled test names, and the restored parent.

Before relying on the verifier on fisher-d4k.3.3, use the actual trial head
for the following additional failures and restorations. Preserve the released
inputs and check every earlier active suite in both modes.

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
- Substitute the shorter score, origin or variation after retry. Let the
  shorter score cut off or credit the parent. Suppress each actual lookup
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
- On the reduction-reaching root searches, report an unproved winning or
  losing mate, promote a lower-place loss to first, deliver an illegal
  variation, or stop on an unproved mate. Exercise the exact versus
  selective setting and the eligible root and ponder checks. Replay the
  three remembered mate families and the ranked Syzygy suite in both modes.

For each production-dependent demonstration record the failing test,
staged case, exact isolated change, failure and green restoration on the
same trial head. The missing required retry tracked by fisher-do79 is outside
these cases.

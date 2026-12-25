# Activate the ranked report verifier

The two modules are dormant. `activate.patch` registers them with the existing
search observer and the real-process UCI transcript runner. The patch adds
only the two test module declarations. It loads the unchanged corpus under
`verification/expectations/fisher-fbtr/`.

From the root of a checkout that contains the verifier:

```sh
patch=crates/search/tests/staged/fisher_fbtr/activate.patch
git apply --check "$patch"
git apply "$patch"
cargo test --locked -p search --lib ranked_reports
cargo test --locked -p fisher --test transcripts ranked_reports
```

Each command runs four tests. The search tests check all 206 rows in each
mode through the last staged depth. The UCI tests run fresh processes for
each of the 42 sessions in each mode and check the reports and the stopping
points separately. On the historical engine, the first report tests fail at
`parent-depth-2` and the stopping tests fail at `parent-mate-1`.

For a reversal rehearsal, save `git diff --binary` before applying the patch
and compare it byte for byte after `git apply --reverse "$patch"`. Use
`git apply --reverse --check "$patch"` to confirm the inverse applies.
Check both staged test modules and the seven expectation files against the
reviewed blobs before and after applying or reversing. The expectations tree
from #404 is `6db40804c857808136f4c195940b1cfd2b7ef1d2`.

## Repeat the comparison at production activation

Use the actual pre-fix parent of the production change, after fisher-wrmg.3.
Record its commit and tree and the tested production commit and tree. Run the
commands below in disposable checkouts of those revisions, with the same
toolchain, release profile and committed Syzygy fixtures. Both checkouts must
contain these exact verifier modules and expectation files. Apply the patch
in each checkout if the modules are still dormant there.

In the parent checkout, build the binary and write the search observer record
to an absolute path outside either checkout:

```sh
cargo build --locked --release -p fisher
FISHER_FBTR_ORDER="$order_before" cargo test --locked --release -p search --lib \
  record_ordering_against_the_parent -- --ignored
```

In the production checkout:

```sh
FISHER_FBTR_ORDER="$order_after" cargo test --locked --release -p search --lib \
  record_ordering_against_the_parent -- --ignored
cmp "$order_before" "$order_after"
FISHER_FBTR_PARENT="$parent_executable" cargo test --locked --release -p fisher \
  --test transcripts common_depth_nodes_match_the_parent -- --ignored
```

Set `parent_executable` to the absolute path to the release binary just built
in the parent checkout. The observer comparison records the ordered plays,
their source branches and the node count of every search depth, using the
staged last depth even when the historical UCI engine would end sooner. The
UCI comparison runs the actual staged commands in both binaries and checks
cumulative nodes at every common finished depth. Fixed-depth searches must
finish at the staged depth in both binaries. A mate-limited search may reach
further in the production binary. The active transcript tests check its
reported stopping point and why it ends.

Record the four commands and both revisions on the production ticket. Run
the active tests above and the repository gates on the production change.

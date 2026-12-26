# Remembered mate scores and warmed searches

These verifiers for fisher-wrmg.2 read the independent files from #403 in
`verification/expectations/fisher-wrmg/`. They stay dormant until the two
test modules are registered. The Rust files compile from their staged paths
so activation uses the same bytes. Their definitions live in the search
library's unit tests and in the fisher transcript integration test.

## Activate in a scratch checkout

From the repository root, with a clean checkout of the intended parent:

```sh
staged=crates/search/tests/staged/fisher_wrmg
(cd verification/expectations/fisher-wrmg && shasum -a 256 -c SHA256SUMS)
shasum -a 256 -c "$staged/SHA256SUMS"
git apply --check "$staged/activate.patch"
git apply "$staged/activate.patch"
git diff --check
git diff -- crates/search/src/tests.rs crates/fisher/tests/transcripts.rs
shasum -a 256 -c "$staged/SHA256SUMS"
cargo fmt --all -- --check
cargo clippy --locked -p search -p fisher --all-targets --all-features -- -D warnings
```

The ordinary checks use the committed Syzygy fixtures for table eligibility
and a real fisher process with the default hash size and no tables for the
UCI sessions.

```sh
cargo test --locked --release -p search --lib tests::remembered_mates:: -- --nocapture
cargo test --locked --release -p fisher --test transcripts remembered_mates:: -- --nocapture
```

The second command runs the staged adjudications decided by the root-move
table and the real warmed, cleared and fresh searches. A mate beyond the
table's reach invokes the staged bounded helper. For the six adjudications
that exercise this path explicitly, put a Python environment with
`chess==1.11.2` on `PATH` and run:

```sh
cargo test --locked --release -p fisher --test transcripts \
  remembered_mates::reported_mates_beyond_the_table_use_the_bounded_helper -- --exact --ignored
```

The helper's indeterminate verdict is an error with the root, move and mate
claim. This run takes longer than the ordinary transcript tests.

## Reverse

```sh
git apply --reverse --check "$staged/activate.patch"
git apply --reverse "$staged/activate.patch"
git diff --exit-code -- crates/search/src/tests.rs crates/fisher/tests/transcripts.rs
shasum -a 256 -c "$staged/SHA256SUMS"
git status --short
```

The patch changes registration only. If both this verifier and the ranked
reports verifier are present, apply this one first. The #405 patch at
`ace05166` applies to different files and can be reversed independently.

## Evidence

The search checks inspect the physical slot before and after each read. Each
sequence writes through SearchProgress with the writer's earlier positions
and uses the same slot for the three reads. The transcript checks replay the
supplied FEN and moves, verify the eligible root moves and every reported
variation, and judge the mate at each finished depth and place. The
fisher-wrmg.2 Beads record has the observed failures and passing controls.

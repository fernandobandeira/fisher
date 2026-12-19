# Iteration 17 verifier

This package is dormant on the retained engine. Activate it with
fisher-d4k.1.5. D192 separates the three evidence authors, this verifier and
the production implementation.

| Input | Revision |
|---|---|
| Retained search used for the order of actual plays | `9451cc000d6624521a4839b251dd3fcc3e5ae15a` |
| D190 variations and excluded paths, #382 | `96ec4460e1263baa9097410e90a6bd6bdeb977ee` |
| Eligible moves, omissions and scores, #384 | `3276a68c18d85a9c3e8848094c13056b89055d22` |
| Literals and supplemental aspiration tie, #383 | `22a6ddf256010b583c322ae79f59417e979735ec` |
| Verifier preimage tree | `d9bb639f919357936bcb3cec92b0b9d6640ba960` |

The 22 positions use the staged root, depth, restriction and path, an empty
history, zero table entries, MultiPV 1 and no tablebase. The move lists in
[retained-order.tsv](retained-order.tsv) are unmodified, unsorted plays. The
verifier removes exactly the staged omissions. It compares each remaining
sequence with the recorded search and checks its set against all 129 staged
moves. The independent observation for the additional sole capture `a8b7`
is on fisher-d4k.1.4. The original 22 positions and their evidence stay intact.

The Rust D196 calculation follows the legal recaptures on the destination square
on a shakmaty board. It chooses by the material value of the moving piece and
then the origin square, computes promotion and en passant gains, and lets each
player stop at each recapture. Both crates check their own calculation against
the same 93 published and chosen values and 12 capture observations from the
search cases. Fisher's transcript tests also check D198 membership directly
for the staged losing, equal and winning captures at `equal-winning-losing`.
Inside the depth, the plain minimax ordering uses the original Capture group.

## Reproduce the retained order

Run from the repository root. The archive has the unchanged engine and the
retained test observer. Copy the 22 staged inputs and attach only the
observation test.

```sh
stage=crates/search/tests/staged/iteration_17
order=$(mktemp -d)
git archive 9451cc000d6624521a4839b251dd3fcc3e5ae15a | tar -xf - -C "$order"
cp -R verification/expectations/losing-captures "$order/verification/expectations/"
cp "$stage/retained_order_observer.rs" \
  "$order/crates/search/src/tests/static_exchange_evaluation/retained_order_observer.rs"
printf '\nmod retained_order_observer;\n' >> "$order/crates/search/src/tests/static_exchange_evaluation.rs"
(cd "$order" && cargo test --locked -p search --lib record_retained_order -- --nocapture) \
  > "$order/order.log"
awk -F '\t' '$1 == "ORDER" {print $2 "\t" $4}' "$order/order.log" > "$order/order.tsv"
sed '/^#/d' "$stage/retained-order.tsv" > "$order/staged-order.tsv"
cmp "$order/order.tsv" "$order/staged-order.tsv"
```

For `b5h5 h4g4` the observer has the real full-bound attempt at ply 1 and
no second attempt. The first position is in check, and `h4g4` is its only
legal evasion. There is no standing pat or earlier evasion to raise the
lower bound. Negating and exchanging the parent bounds passes full bounds to
the recursive call. The test checks the actual path, all direct children and
a parent score strictly between its bounds.

## Activate the verifier

Use a clean worktree with this dormant package and the preimage files at the
revision above. The independent manifests refer to those original files.
Run these steps before changing any preimage file for the candidate.

```sh
stage=crates/search/tests/staged/iteration_17
literal=verification/expectations/past-the-horizon/iteration-17
active="$literal/active"
node=verification/expectations/past-the-horizon/node-check
work=$(mktemp -d)
before=$(git write-tree)

(cd "$stage" && shasum -a 256 -c SHA256SUMS)
python3 -I -B "$stage/assemble.py" --check-active absent
python3 -I -B "$stage/assemble.py" "$work/literals"
(cd "$node" && shasum -a 256 -c SHA256SUMS)
(cd "$node/iteration-17" && shasum -a 256 -c SHA256SUMS)
uv run --no-project --with chess==1.11.2 python -I -B "$node/iteration-17/derive.py" --check
python3 -I -B "$node/iteration-17/cross-check.py"
uv run --no-project --with chess==1.11.2 python -I -B "$node/iteration-17/reference-count.py"

git apply --index --check "$stage/activate.patch"
git apply --index "$stage/activate.patch"
mkdir "$active"
for file in root-scores.tsv aspiration-roots.tsv aspiration-runs.tsv retained-order.tsv; do
    cp "$work/literals/$active/$file" "$active/$file"
    git add -- "$active/$file"
done
python3 -I -B "$stage/assemble.py" --check-active present
shasum -a 256 -c "$stage/activated.sha256"
activated=$(git write-tree)
```

The assembler verifies the original source bytes and the three sparse literal
tables before applying the independent replacements in a temporary directory.
It verifies all eight entries of the evidence authors' successor manifest
before test wiring. `activate.patch` applies those literal changes to the
tests with the new wiring and updates the path cited for the fourteen
release checks. The three complete successor TSVs and an exact copy of
`retained-order.tsv` go into the new `active` directory. The four Rust test
inputs match `data.sha256` and each path matches `.githooks/protected-paths`.
The inventory check requires exactly those four additions and checks that
every pre-existing expectation path and its bytes match the pinned base.
Exact consumer bytes after wiring are in `activated.sha256`.
The two new D190 variation files and nine retained files are included from
their original locations, and the five trace and counter inputs stay active.
Use a standalone `Guard-Change: Activate the independently staged iteration 17 expectations and checks`
line in the activation commit body.

Check the inverse before proceeding with the candidate. In the same worktree
on the pristine activation, stop on the first failure.

```sh
shasum -a 256 -c "$stage/activated.sha256" &&
python3 -I -B "$stage/assemble.py" --check-active present &&
git apply --index --check -R "$stage/activate.patch" &&
git apply --index -R "$stage/activate.patch" &&
git rm -f -- "$active/root-scores.tsv" "$active/aspiration-roots.tsv" \
    "$active/aspiration-runs.tsv" "$active/retained-order.tsv" &&
python3 -I -B "$stage/assemble.py" --check-active absent &&
shasum -a 256 -c "$literal/sources.sha256" &&
test "$(git write-tree)" = "$before" &&
test -z "$(git status --porcelain --untracked-files=all)"
```

Apply the same sequence again and compare `git write-tree` with the saved
activation tree to verify reproducibility.

## What to verify on the candidate

Run `scripts/check` and the review and mutation proof requirements of
fisher-d4k.1.5 on the actual production changes. A disposable search check
cannot give a verdict about that revision. Repeat both directions of the
horizon comparison, the play controls, exact diagnostic arrays, the actual
`c1b1 a3b2` probe, all registered transcripts and D181's mating return before
callback 49. Repeat the 19/20-node and FORK controls. The historical Hash
handshake is separately compared with its active successor, whose full
transcript is replayed with the current option declarations.

Every cutoff comparison finishes the two real reference root lists before
checking their lengths, moves and scores, in that order. When both forms
have cutoffs past the horizon and the third form is broken, the quiescence
walk avoids translating quiet moves that cannot be captures or queen
promotions. A legal capture either has an occupied destination or uses the
en passant square. Queen promotions remain eligible for the independent
D198 check, and in-check moves bypass that filter. The walk computes the
original move-priority key once per move and sorts stably. Healthy
comparisons and the small-corpus pin against the exhaustive form still use
the ordinary walk. The root lists, draws, bounds, counted plays and replay
all come from the existing walks.

Run the root producer regressions on a disposable activation. Each fault
modifies the real list after the walk has scored its root moves. The
regression observes both complete answers supplied to the real pin and
compares them with the unoptimized full walks, including nodes, selective
depth, scores and variations. An omission takes precedence over an earlier
score difference in either list. The starting position controls also cover
an extra move, swapped moves, and altered scores on the first and third
moves against both slower forms. The comparison position covers the intact diagnostic and a missing
move on either side of its 48-move comparison.

```sh
python3 -I -B "$stage/cutoff-controls.py" starting_position
python3 -I -B "$stage/cutoff-controls.py" comparison_corpus_position
python3 -I -B "$stage/cutoff-controls.py" --self-test
```

Use `--previous-pin` on a scratch activation of draft head `30643c02` to
reproduce the escapes. The script restores all three sources on exit.
Each invocation selects the named tests exactly and requires one, three,
or four explicit passes depending on the corpus. The runner's self-test
checks that partial, empty, ignored and substituted results fail even when
libtest exits successfully.
To time the unoptimized comparison on the same activation, replace the
`answer` closure in `pin` with calls to `reference` for both forms. Run
the exact ignored `every_broken_cutoff_fails_against_each_slower_form` test in
release. The unoptimized D198 walk took 273.40 seconds in the original
disposable run. The corrected full pin with the cheaper quiescence move
preparation took 189.02 seconds. Neither version changes the corpus or
the hosted job limit.

Keep D197's eight first replies and all proof dependencies. The
`static_exchange_evaluation/quiescence.rs` experiment from #381 stays
dormant. The production candidate owns the bench signature and the
playing-strength decision.

## Replay the disposable controls

In a disposable activation, run `python3 -I -B "$stage/controls.py"` with the
reviewer's test engine or the real candidate. It runs the check on one altered
test observation, expected reply or session literal at a time, requires the
intended failure, and restores the original bytes. The existing Rust controls
also exercise wrong counters, unearned retries and a coherently charged but
ineligible capture. At the supplemental tie the observed stored depth and
origin must agree with the independently replayed and staged selected path.
The stored-source controls change only that memory after the real search
returns. The reported PV, scores, probes and root attempts remain the
ones the search produced. Repeat the intact checks after the faults.
Fisher's exchange controls alter stopping, attacker material order, the
origin-square tie rule and the eligibility threshold one at a time.

To cross the root-score inventories, build the retained and activated
release library tests with `cargo test --locked --release -p search --lib --no-run`.
Use their two executable paths for `$retained_test` and `$activated_test`.
From the retained worktree, after running the assembler above:

```sh
root_scores=verification/expectations/past-the-horizon/root-scores.tsv
python3 -I -B "$stage/compare-root-scores.py" \
  "$retained_test" "$root_scores" "$work/literals/$active/root-scores.tsv" retained
python3 -I -B "$stage/compare-root-scores.py" \
  "$activated_test" "$root_scores" "$work/literals/$active/root-scores.tsv" activated
```

Each executable matches all 42 rows on its own horizon. When crossed, both
directions differ at 23 node counts, seven deepest plies and five move scores.

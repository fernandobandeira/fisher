# Iteration 20 futility pruning verifier

This is the dormant verifier for fisher-d4k.4.2. The Rust sources are grouped by destination crate. The retained source is `0cc69ebdaa881b673c4df18caf71506a84c72dec` (#414), with tree `42c64ac0aee133f7e1cf2280db5bcda0f027fe36` and crates tree `70011b0160f955b0705dec94c1d79edf9768aee8`. The reviewed activation also accepts a descendant with the same crates tree and intact input manifests. #416 at `3e2230cf1a0a8b2bfff4e406ce01e24feb379a46` is such a descendant. Its tree is `7286e3c618041ba3e8fd274ca6441019ae040f4f`.

Settings, retained tests, test registrations, historical source copies, manifests and expected values on main remain byte-identical. Cargo has no input from this directory on main. Green CI on the dormant branch exercises the retained workspace only.

## Inputs and selection

[The independent values](../../../expectations/iteration-20/futility-pruning/README.md) landed in #414 before this code. The activation applies exactly the replacements in `successors.tsv` and appends the 48 new D220 node questions to the 42 retained ones. The 12 D220 window questions stay separate. The retained cutoff, longer repetition and switched-position controls stay registered and readable. No numbers came from running Fisher.

The [audit projection](audit-rows.tsv) names 971 distinct table positions and the affected fields. It comes from the two D218 audits on fisher-d4k.4 (`63e23d9c`, `968bf143`). The digests of those inventory inputs are `b35cfc9391ef3b2546e643e1567a4574ef972f6fae7504c8a7d08d75de4f4149` and `d8c941ba2466ab3e6d81deff5a17841915651e45d411edc25f0831bd2d5debfb`. The projection keeps only the scope. `activate.py` checks table, line, retained case identity and every retained cell before applying the 1,280 successor cells. The audit descriptions of what fails at an old limit are for human review. The exact successor assertions use the independent tables.

The [coverage map](../../../expectations/iteration-20/futility-pruning/coverage.tsv) supplies the 132 obligations for 68 items. Run its `coverage.py` with python-chess 1.11.2 for independent selection checks against 52 retained readers. The P1–P6 rows name the current refusal and reply selections. For example, the equal-to-beta request at old play 36 is now play 10, at charge 9, in each color. The first delivery limit is 7059. The confirmed-by-play request named by P5 is the ordered choice at play 52 in each color. The last request inside the mirrored shorter attempt is `g4e6` at ply 6, charge 23812. The next-limit check finishes that attempt after one more legal play. The retained scripts and model record keep the earlier identities.

The existing transcript judge checks rank, legal variations, best move, ponder and all defences to reported mates. The exact sessions and their literal expectations, the selective delivery controls and the 14 exact reference comparisons stay in the suite. The mate-first direct tests take both real plays, verify the second is mate, and check the two charges and absence of a later play in each color.

To print the current selection for each P1–P6 and R1 obligation, run
`python3 -B "$bundle/verify.py" replay-sites` with the same python-chess installation
as `coverage.py`. The output is checked against both sides of every selection,
including the two distinct P6 obligations for forwarding and Enter timing.

For the later live P1–P5 fault runs, use the positions, plays and charges from that
output. For P1, change only the refused board in each color, then change only the
refused ply. For P2, require both named refusals to be reached. For P3, deliver a
partial variation at the first limit in both deepening and UCI and compare it
with the fresh finished-depth control. For P4, lose the receiving observation
at that limit. For P5, change the refusal site separately from its node count,
including the first request of the full attempt, the later ordered choice,
and the request past the horizon. Keep the historical fault procedures in place.
These successor engine runs require the production rule. The parent fails on
the earlier traversal assertions at those limits.

## Disposable activation and inverse

From the dormant checkout on a machine with the project toolchain, Python 3.11 or later and the usual Fisher check dependencies:

```sh
bundle="$PWD/verification/staged/iteration_20/futility_pruning"
scratch=$(mktemp -d)
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2
python3 -B "$bundle/activate.py" export "$scratch/parent"
(
  cd "$scratch/parent"
  cargo nextest list --workspace --locked --ignore-default-filter --message-format json
) > "$scratch/before.json"
python3 -B "$bundle/activate.py" activate "$scratch/parent"
(
  cd "$scratch/parent"
  cargo nextest list --workspace --locked --ignore-default-filter --message-format json
) > "$scratch/after.json"
python3 -B "$bundle/verify.py" inventory "$scratch/before.json" "$scratch/after.json"
```

The export has its own Git metadata and index. It borrows objects read-only and leaves the original branch and index alone. The script verifies `sources.sha256` and the independent manifests, then uses `activate.patch` for wiring. It writes only the approved files in search, deepening and fisher. Test-only files in `src/tests` and the transcript get the test marker. The in-crate staged Rust copies must have the same Git blob as their reviewed originals. The registered source comparisons check the marked active bytes within each crate. All unaffected historical paths remain intact.

Use `--parent <commit>` to reproduce a later compatible parent. The script records parent, whole before tree and activation tree. The before tree includes the dormant bundle. Reversing the patch, restoring original active bytes from the pinned export parent and removing all added activation files must reproduce the exact before tree. Build outside the export. Ignored paths in the export make the script refuse to activate or reverse. To record the before and after of a preparatory landing, include the actual merge commit, crates tree and release byte comparison in Beads.

```sh
python3 -B "$bundle/activate.py" reverse "$scratch/parent"
```

The later frozen trial must be compared with a freshly reproduced activation tree on its actual frozen parent. D217 condition 5 and the single conditional glossary entry in D216 §8 govern that comparison. The present ticket does not create a trial commit.

## Check the activated parent

[Predicted failures](predicted-failures.tsv) identifies all red tests on the retained engine and the assertion each must reach. Compare the complete test list, including ignored status, against [the added tests](test-names.tsv). No existing test names or ignore status change.

```sh
(
  cd "$scratch/parent"
  scripts/check
)
(
  cd "$scratch/parent"
  cargo test --locked --workspace --no-fail-fast
) > "$scratch/workspace.log" 2>&1
python3 -B "$bundle/verify.py" failures "$scratch/workspace.log"
python3 -B "$bundle/verify.py" after-tests "$scratch/parent"
```

The first two invocations intentionally exit nonzero on the activated parent. The third distinguishes test assertions from compilation or unexpected execution failures. The last runs mutation test names, all 14 release reference comparisons, glossary, crate interfaces, thin binary, deferred work format, locked dependency fetch and dependency advisories. Source paths and Clippy must pass before the test failure in `scripts/check`.

```sh
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/copies" copies
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/engine" engine
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/extra" variation-and-depth
python3 -B "$bundle/play_calls.py" "$scratch/parent" --faults
```

Use the full failure log and the before, fault and restored logs per test. A syntax error or empty filter establishes nothing. The copy procedure changes one byte on each side of the active comparison in turn. The retained-engine procedure changes the actual mode clear, same-mode reuse, each trial killer read, and the history boundary with and without the switched position. The history controls keep the same clocks and positions. The two distinct killer faults run the four named questions. In the correct run the parent has a live previous variation without a seed and with each slot seeded. The Enter checks alter real observations, including the first accepted reply before interruption at the limited rows. The forwarded-variation wrong copy passes the actual parent variation down while keeping the Enter observation and timing in place. The depth wrong copy advances selective depth beyond its real play. The separate clock fault is exercised by the retained clock test.

The play call inventory checks the normal limit, charge and play path in search, the observed primitive wrapper, and the separate root tablebase ranking path. It finds both direct method calls and the associated-function spelling. Each deliberately added discarded call compiles and is rejected before restoration. This is a source inventory of the named APIs and enclosing source paths. The production review must also inspect the new prediction code and rerun the procedure because an alternate way to construct a position could escape the inventory. The receiving trace compares real asks, admissions, plays, positions and charges independently of the source inventory.

## Private test observations for production

In the activated search tests, `observe_predictor` receives the very predictor used by production before omission. The function takes a position and its legal move. It returns the resulting evaluation from the mover's view and whether the opponent will be in check. The verifier calls the function for every quiet, nonpromoting move in the staged generated positions, including both castles. It compares both fields with the frozen legal move data and with full evaluation and check after actual legal play. The retained parent supplies no such function. The checker itself has direct controls for omitted castling-rook movement and both directions of a wrong check prediction.

`observe_omission` records the actual position, move, ply of the position, evaluation, D200 length and cumulative charge when production uses the unplayed value. It belongs at the decision before any admission. Keep recording the move order at the existing choice site, and keep all real admission, play, draw and unwind observations. The verifier reconciles the omissions with the live order and admitted paths. At and below the limit it independently computes selective depth from the deepest actual play. These observations are private to the test build.

The production fault replay requires fisher-d4k.4.3. In particular the parent cannot run a wrong prediction implementation, actually omit the wrong move, retain a wrong bound from an omission, add a retry because of that bound, or report a wrong selective result on that path. The independent `case-faults.tsv`, `retained-faults.tsv`, `forms.tsv` and `repetitions.tsv` supply the current model examples and selectors. Run real faulty copies separately once the rule exists and require the intended assertion. The landed values identify two observability limits. A lower-beta gate fault is invisible in the staged case answers and charges, and an extra selective-depth update to an already reached ply is invisible in the final selective depth. Inspect those decision and update sites in the production source as well as checking the available behavior. The production-specific observations here are pending.

## Dormant checks and bench policy

Run `scripts/check`, `scripts/checks/check-mutants --check-proofs`, `scripts/checks/check-mutants --diff <merge-base>` and `scripts/checks/check-coverage` on the dormant branch. This is bench policy row one. The only diff is outside the release inputs. No bench report or D80 applies to this preparatory change. The separate technique trial is row three, with all six default counts and their total measured on both builds under the separate review. Its retained exact counts and bounds remain in force.

For the release comparison, make clean separate exports of the assessed parent `8deb2807e876d4f432a8ace03ba0bf291c396149` and the dormant candidate. In each export use `CARGO_BUILD_JOBS=2 cargo build --release --locked -p fisher`, with the normal release profile and no extra Rust flags. Run `cmp`, `wc -c` and `shasum -a 256` on the two binaries. On rustc 1.99.1 (`58cf8f9c3`), Cargo 1.99.1 and `aarch64-apple-darwin`, the comparison reproduced Landing 18's 1,116,688 bytes and SHA-256 `b2a56abbcc81f3114b21755008032a241d6c0e1dc89c68bd21ba5fa25b784cc4`. A matched preliminary build with path-remapping flags also compared equal and had a different digest. The build with no extra flags is the recorded comparison.

The D215 pair on fisher-d4k.4 `f89430c1` remains **Cannot place it / No** for D216 §6 alone. D215 step 8 applies if the rule or retained crates tree changes before freeze.

## Local reproduction results

- The activated workspace preserved 1,381 tests including 43 ignored tests, and
  added 21 active tests. The full run passed 1,346 tests, failed the 13 named
  assertions and ignored 43. The activated `scripts/check` reached Tests and
  stopped at the predicted deepening assertion. Every subsequent step ran
  separately, including all 14 release comparisons.
- The two mate-first cases each played the mating reply and continued to 18
  charges on the retained search. Their successor checks require exactly 2.
  The ordinary control admitted all 26 moves and its successor requires 1.
- All 12 one-byte changes to active or staged test copies failed the respective
  source comparison and passed after restoration. Each of the three discarded
  legal-play calls compiled and was refused.
- Each of the four mode faults failed its own comparison. Each killer-slot
  fault failed all four selected cases. Retaining history without the switched
  position failed four questions. Including the switched position failed
  the two long histories. The no-history controls and the two short questions
  that should still cut off passed. The restored runs were green.
- Reproduced the independent fault tables byte for byte, at three processes:
  41 rows for D216 and 59 retained rows. This is model evidence. It includes
  forms with the same result as the right search, as described in the values
  README.
- On the dormant workspace, the current mutation registry proved 2 equivalent
  mutants and 3 proof dependencies against the list of 3,035 candidates.
  Diff mutation selected zero. Region coverage passed in all eight crates,
  with search at 100% and fisher at 100%.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The dormant verifier leaves the retained release unchanged | Existing path or crates tree changes, or different release bytes | D217, retained Git objects, two locked release builds | Same crates tree and release bytes | 8deb2807 and 0cc69ebd with dormant bundle |
| Activation carries only approved successors and is reversible | Changed original, wrong marked body or blob, changed test selection, extra path or unmatched inverse tree | D218, fixed inputs, allowed paths and Git trees | See recorded trees and fault runs on fisher-d4k.4.2 | 0cc69ebd |
| The parent reaches the needed assertions | An unpredicted failure, a missing test or a listed test failing elsewhere | Predicted failures, full workspace test inventory and run | See the workspace reconciliation on fisher-d4k.4.2 | 0cc69ebd, activated |
| The new reply families and histories preserve the selected controls | Wrong request identity, charge, order, trial return, length or cutoff, or a wrong copy being accepted | D220–D221, 48 node questions, 12 windows and retained controls | Live retained-search evidence and deliberate faults, with production replay pending | 0cc69ebd, activated |
| The rule omits eligible moves only and uses the required exact values | Wrong omission decision, numerical prediction, admission, variation, origin, length or table behavior | D216, independent values, legal play and full evaluation | Retained parent shows absent-rule failures. Actual rule and its faults remain pending | fisher-d4k.4.3 |
| Mates and delivery retain their established evidence | Invalid variation, escaping defence, incorrect rank, shortened mate, unexpected stop or wrong report at a limit | Frozen sessions, actual legal replay, independent mate proof and successor limits | Retained controls and activated tests. Production-specific selective evidence remains pending | 0cc69ebd, activated |

Fresh independent Opus and Astra technical reproductions and the separate scoped readings remain due. The Beads record carries the exact tested trees, commands and outcomes.

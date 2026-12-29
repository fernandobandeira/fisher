# Iteration 20 futility pruning verifier

This is the dormant verifier for fisher-d4k.4.2. The Rust sources are grouped by destination crate. The retained source is `0cc69ebdaa881b673c4df18caf71506a84c72dec` (#414), with tree `42c64ac0aee133f7e1cf2280db5bcda0f027fe36` and crates tree `70011b0160f955b0705dec94c1d79edf9768aee8`. The reviewed activation also accepts a descendant with the same crates tree and intact input manifests. #416 at `3e2230cf1a0a8b2bfff4e406ce01e24feb379a46` is such a descendant. Its tree is `7286e3c618041ba3e8fd274ca6441019ae040f4f`.

Settings, retained tests, test registrations, historical source copies, manifests and expected values on main remain byte-identical. Cargo has no input from this directory on main. Green CI on the dormant branch exercises the retained workspace only.

## Inputs and selection

[The independent values](../../../expectations/iteration-20/futility-pruning/README.md) landed in #414 before this code. The activation applies exactly the replacements in `successors.tsv` and appends the 48 new D220 node questions to the 42 retained ones. The 12 D220 window questions stay separate. The retained cutoff, longer repetition and switched-position controls stay registered and readable. No numbers came from running Fisher.

The original D218 audit on fisher-d4k.4 (`63e23d9c`) independently binds
the 971 table, line and case keys in the [audit projection](audit-rows.tsv).
The `audit-field` descriptions of failures at old limits guide human review.
The field sets and 1,280 successor cells come from #414's `successors.tsv`,
and `successor-fields` mirrors its field sets. `activate.py` checks the
retained case identity and cell before applying each substitution. The
itemized inventory digests are
`b35cfc9391ef3b2546e643e1567a4574ef972f6fae7504c8a7d08d75de4f4149` and
`d8c941ba2466ab3e6d81deff5a17841915651e45d411edc25f0831bd2d5debfb`.

Each affected crate registers a byte comparison for its generated tables.
It rebuilds the eight copies across the three crates from protected
originals and #414 substitutions. The `nodes.tsv` comparison appends
exactly the 48 protected node questions. Search, deepening and fisher compare
their respective delivery copies independently. The comparison includes
headers, comments and fields the search assertions do not read.

The [coverage map](../../../expectations/iteration-20/futility-pruning/coverage.tsv)
maps the second audit (`968bf143`) and supplies the 132 obligations for 68
items. Run its `coverage.py` with python-chess 1.11.2 for independent
selection checks against 52 retained readers. The P1–P6 rows name the current refusal and reply selections. For example, the equal-to-beta request at old play 36 is now play 10, at charge 9, in each color. The first delivery limit is 7059. The confirmed-by-play request named by P5 is the ordered choice at play 52 in each color. The last request inside the mirrored shorter attempt is `g4e6` at ply 6, charge 23812. The next-limit check finishes that attempt after one more legal play. The retained scripts and model record keep the earlier identities.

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

The export has its own Git metadata and index. Every subprocess starts without
inherited Git variables. Only the private inventory supplies its own index.
The export borrows objects read-only and leaves the caller's worktree, metadata
and index alone. The script verifies `sources.sha256` and the independent
manifests, then uses `activate.patch` for wiring in search, deepening and
fisher. The nine in-crate staged Rust copies must have the Git blobs of
their reviewed originals. The registered source comparisons check the marked
active copies. The eight generated tables are derived from protected inputs
and have their own byte comparisons.

In search's test-only module tree, `pub(super) mod late_move_reduction`
makes the private predictor and omission observation hooks reachable from
search code compiled under test. In fisher, `scripted_transcripts.rs`
registers the marked `crates/fisher/tests/support/futility_pruning_transcripts.rs`
in the integration-test suite. The historical source copies remain intact.

Use `--parent <commit>` to reproduce a later compatible parent. The script records parent, whole before tree and activation tree. The before tree includes the dormant bundle. Reversing the patch, restoring original active bytes from the pinned export parent and removing all added activation files must reproduce the exact before tree. The preflight checks the complete directory and file list, including empty
directories, file modes and symlinks, before either direction writes. Build
outside the export. The clock match fixture can create a local
`target/clock-match-venv` or leave an empty local `target` even with an external
Cargo target. Inspect that export-owned output and move its local `target`
outside the export before reversing. Keep logs and build directories outside
the export. To record the before and after of a preparatory landing, include the actual merge commit, crates tree and release byte comparison in Beads.

```sh
python3 -B "$bundle/verify.py" activation-isolation
python3 -B "$bundle/activate.py" reverse "$scratch/parent"
```

The isolation fixture uses a disposable caller index and worktree. It tests
index-only and combined Git redirects, rejects an existing empty export
destination and extra empty directories before either direction writes, then
retries and compares the restored caller and export snapshots. Rejected
preflight and its retry use the same export path.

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
python3 -B "$bundle/verify.py" failure-attribution "$scratch/workspace.log"
python3 -B "$bundle/verify.py" after-tests "$scratch/parent"
```

The first two invocations intentionally exit nonzero on the activated parent. The reconciliation requires all test suites to finish and matches the actual
panic and operands of each predicted failure. The attribution control rejects
an unrelated panic that names `ten-replies`, a wrong operand and a truncated
report. The last runs mutation test names, all 14 release reference comparisons, glossary, crate interfaces, thin binary, deferred work format, locked dependency fetch and dependency advisories. Source paths and Clippy must pass before the test failure in `scripts/check`.

```sh
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/copies" copies
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/tables" tables
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/engine" engine
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/extra" variation-and-depth
python3 -B "$bundle/faults.py" "$scratch/parent" "$scratch/selectors" empty-e3
python3 -B "$bundle/play_calls.py" "$scratch/parent" --faults
```

Use the full failure log and the before, fault and restored logs per test. A syntax error or empty filter establishes nothing. The copy procedure changes one byte on each side of the active comparison in turn. The table procedure changes one byte in each of the eight local copies separately, including the unread `extra-node-shows-in` field in `nodes.tsv`. Each run requires the specific byte comparison to fail and the restored copy to pass. The retained-engine procedure changes the actual mode clear, same-mode reuse, each trial killer read, and the history boundary with and without the switched position. The history controls keep the same clocks and positions. The two distinct killer faults run the four named questions. The forwarding
fault independently runs the four positions with no seed, a killer at the
question ply and a killer one slot later. Every run begins with a live
nonempty parent variation. The wrong copy forwards it to the null trial, where
the requested assertion must fail. The same fault also exercises the
interrupted test. The interrupted test independently checks all twelve
position and seed choices at limit two, including the forwarded observation
and duplicate, missing and delayed Enter. The excess-depth fault also runs
the direct one-play accounting test. Its first null reply is charged on both
searches. The altered-clock control remains separate.

The six E3 selections require exactly 2, 2, 2, 2, 2 and 4 rows in their
respective tests. The empty-selector faults reach their own assertions. The
retained discovered-check move-charge mismatch is separately required before
and after those faults. The stop join requires 55 real refusals and 10
completions by protected identity, plus 20 separate delivery refusals. The
standalone check exercises both outcomes with real completed and interrupted
runs. A completion has no refused position to parse.

The 48 new D220 questions match all 290 actual requests to the protected
ordered choices, including refused requests. All 254 accepted reaches are
compared for position, halfmove clock, ply and charge. The focused test
changes each actual reached field separately and drops or mislinks each
selection, including on refused requests. It checks the intended rejection
and the original observation.

The manual play call inventory checks the normal limit, charge and play
path in search, the observed primitive wrapper and the separate root
tablebase ranking path. It finds both direct method calls and the
associated-function spelling. Each deliberately added discarded call compiles
and is rejected before restoration. For .4.3, rerun the manual procedure
against the actual production call sites and inspect alternate ways to
construct a position. Read the actual omission decision site to confirm it
uses both outputs of the registered predictor. The receiving trace compares
real asks, admissions, plays, positions and charges independently of the
source inventory.

## Private test observations for production

In the activated search tests, `observe_predictor` receives the very predictor used by production before omission. The function takes a position and its legal move. It returns the resulting evaluation from the mover's view and whether the opponent will be in check. The verifier calls the function for every quiet, nonpromoting move in the staged generated positions, including both castles. It compares both fields with the frozen legal move data and with full evaluation and check after actual legal play. The retained parent supplies no such function. The checker itself has direct controls for omitted castling-rook movement and both directions of a wrong check prediction.

`observe_omission` records the actual position, selected move, ply of the
position, evaluation from the mover's view, D200 length and cumulative charge
when production uses the unplayed value. Emit it at the decision before any
admission. Keep `receiving::chosen` at the existing selection site. Preserve
the real admission, play, draw and unwind observations.

Report each unplayed value through the existing private
`receiving::returned` hook at the same site. Supply the score in the child's
view, so a mover-view E uses `SearchValue.score = -E`. Supply the D200
length from before the move, evaluation origin and unchanged cumulative
charge. The hook takes the child continuation, which is empty for an
unplayed move. If that value supplies the parent's best variation, the
parent variation contains the selected move followed by that empty
continuation. Record the return before any parent table write. The return
is a value used by search. It creates no request, play, draw observation,
selective-depth update, killer write or history credit for the omitted move.

For the observed searches, the verifier pairs every omission in order with
one actual unadmitted choice, including nested receivers and interrupted
searches. It checks site, move, position and clock, ply, charge, return
convention and independent evaluation and length after legal play. A
separate accounting check pairs real asks, admissions, positions and plays
and requires one charge per play. It follows the recorded null transition
through the receiving positions, including a one-play limit, and still
rejects a stray play or missing admission. The historical charge check
remains in its original callers. Selective depth follows the deepest actual
play.

The checker controls record explicit choices from the protected played and
unplayed lists. They replay the accepted move legally and supply the protected
E for each unplayed move. The controls include each color, an actual null
transition, a legal move into a shorter receiving depth, and the nine pawn
omissions before the refused rook move of `clock-99-mirrored`. The live
one-play question also interrupts on that board with the retained search.
The fixture verifies the recorded omission identities and order separately
from the accounting of actual asks, charges and draws.

The accounting faults change the first admission to another **selection** at
the same receiver. The completed null fixture has a horizon child receiver
after its only admission. Both real `beta-less-12752` questions also finish at
one play with a child receiver. Both live `null-move-above` questions exercise
the same fault checks. The real interrupted `clock-99` pair has one accepted
and one refused request per color. Each shape exercises the missing-admission
check before receiver traversal. A separate damaged receiver with the
admissions intact must still fail the ancestry check. The live accounting
checks continue to read every recorded position and request.

The two `asked-again` checker controls use the real first return and the
protected unplayed list, which supplies independent values and moves. They
exercise the parent result and table offer, with a control that drops the
unplayed returns. The live warm-up and subsequent lookup continue to run
through the actual search. These constructed observations prove the checker
under the retained and post-omission shapes. Running the actual omission and
later lookup together requires .4.3.

The production fault replay requires fisher-d4k.4.3. In particular the parent cannot run a wrong prediction implementation, actually omit the wrong move, retain a wrong bound from an omission, add a retry because of that bound, or report a wrong selective result on that path. The independent `case-faults.tsv`, `retained-faults.tsv`, `forms.tsv` and `repetitions.tsv` supply the current model examples and selectors. Run real faulty copies separately once the rule exists and require the intended assertion. The landed values identify two observability limits. A lower-beta gate fault is invisible in the staged case answers and charges, and an extra selective-depth update to an already reached ply is invisible in the final selective depth. Inspect those decision and update sites in the production source as well as checking the available behavior. The production-specific observations here are pending.

## Dormant checks and bench policy

Run `scripts/check`, `scripts/checks/check-mutants --check-proofs`, `scripts/checks/check-mutants --diff <merge-base>` and `scripts/checks/check-coverage` on the dormant branch. This is bench policy row one. The only diff is outside the release inputs. No bench report or D80 applies to this preparatory change. The separate technique trial is row three, with all six default counts and their total measured on both builds under the separate review. Its retained exact counts and bounds remain in force.

For the release comparison, make clean separate exports of the assessed parent `8deb2807e876d4f432a8ace03ba0bf291c396149` and the dormant candidate. In each export use `CARGO_BUILD_JOBS=2 cargo build --release --locked -p fisher`, with the normal release profile and no extra Rust flags. Run `cmp`, `wc -c` and `shasum -a 256` on the two binaries. On rustc 1.99.1 (`58cf8f9c3`), Cargo 1.99.1 and `aarch64-apple-darwin`, the comparison reproduced Landing 18's 1,116,688 bytes and SHA-256 `b2a56abbcc81f3114b21755008032a241d6c0e1dc89c68bd21ba5fa25b784cc4`. A matched preliminary build with path-remapping flags also compared equal and had a different digest. The build with no extra flags is the recorded comparison.

The D215 pair on fisher-d4k.4 `f89430c1` remains **Cannot place it / No** for D216 §6 alone. D215 step 8 applies if the rule or retained crates tree changes before freeze.

## Local reproduction results

The verification commands above produce the workspace totals, path
inventories and inverse trees recorded in Beads. Both disposable parents
preserve the 1,381 retained tests and their 43 ignore flags, and add 41
active tests. The complete parent run is expected to report 1,366 passes,
43 ignored and the same 13 predicted failures. The retained ordinary
control admits all 26 moves. Both mate-first cases play the mating reply
and continue to 18 charges. The successor rows require one play in the
ordinary control and two in each mate-first case. These are rule-absent
assertions.

The standalone active checks exercise all 122 direct accounting questions
and the six actual null paths at a one-play limit irrespective of those
red checks. The recorded faults cover both Rust copies, all eight local
tables, completion versus refusal, E3 selection, D220 reaches and choice
links, uncharged calls, mode, reuse, trial history, killers, forwarding,
Enter, omission identity and excess selective depth. The predecessor
model faults cover 41 D216 rows and 59 retained rows. Those are separate
independent model results. Runtime faults specific to the production
rule remain for .4.3.

The dormant mutation proof registry covers two reviewed mutants and
three dependencies against 3,035 candidates. Diff mutation selects zero
for the scoped additions. Search and fisher have 100% region coverage
in the dormant workspace. The other six crates meet their reviewed floors.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The dormant verifier leaves the retained release unchanged | Existing path or crates tree changes, or different release bytes | D217, retained Git objects, two locked release builds | Same crates tree and release bytes | 8deb2807 and 0cc69ebd with dormant bundle |
| Activation carries only approved successors and is reversible | Changed original, wrong marked body or blob, changed test selection, extra path or unmatched inverse tree | D218, fixed inputs, allowed paths and Git trees | See recorded trees and fault runs on fisher-d4k.4.2 | 0cc69ebd |
| The eight generated copies agree exactly with the protected inputs | Any byte differing from the retained originals with the #414 substitutions and, for nodes, the 48 added questions | Protected retained tables and #414 | See table-fault reproduction | 0cc69ebd, activated |
| Every observed omission belongs to an unadmitted choice | An altered field, missing or extra event, play or admission for that choice, or an incorrect unplayed return | D200, D216, real choices, independent legal plays and protected lists and explicit legal replay | Focused observation controls and retained accounting. Live production omissions pending | 0cc69ebd, activated |
| Stop and reply checks validate actual receipts | Completion routed to FEN, empty E3 selection, wrong reached position, clock, ply, charge or request choice | D218, D220 and protected #414 rows | Focused positives and deliberate faults | 0cc69ebd, activated |
| The parent reaches the needed assertions | An unpredicted failure, a missing test or a listed test failing elsewhere | Predicted failures, full workspace test inventory and run | See the workspace reconciliation on fisher-d4k.4.2 | 0cc69ebd, activated |
| The new reply families and histories preserve the selected controls | Wrong request identity, charge, order, trial return, length or cutoff, or a wrong copy being accepted | D220–D221, 48 node questions, 12 windows and retained controls | Live retained-search evidence and deliberate faults, with production replay pending | 0cc69ebd, activated |
| The rule omits eligible moves only and uses the required exact values | Wrong omission decision, numerical prediction, admission, variation, origin, length or table behavior | D216, independent values, legal play and full evaluation | Retained parent shows absent-rule failures. Actual rule and its faults remain pending | fisher-d4k.4.3 |
| Mates and delivery retain their established evidence | Invalid variation, escaping defence, incorrect rank, shortened mate, unexpected stop or wrong report at a limit | Frozen sessions, actual legal replay, independent mate proof and successor limits | Retained controls and activated tests. Production-specific selective evidence remains pending | 0cc69ebd, activated |

Fresh independent Opus and Astra technical reproductions and the separate scoped readings remain due. The Beads record carries the exact tested trees, commands and outcomes.

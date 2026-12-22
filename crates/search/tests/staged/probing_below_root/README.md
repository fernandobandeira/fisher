# D200 verifier for probing below the root

This is the dormant verifier for fisher-18i8.2. The search parent is
`79253639f43c0d1089207c89e8e7c4e43159c49e`. The 30 session forms come from
fisher-18i8.1 as merged in `c5d4f310`. The ordinary bound after descendant
probes and the eligible WDL-only root moves come from the independent
commit `4af2a680b753bfc22195185c2693cbb3d1388187`. Neither input is rewritten.

## Activation

From a clean disposable checkout containing the dormant files, including
after the PR is squash-merged, run:

```sh
stage="$PWD/crates/search/tests/staged/probing_below_root"
python3 "$stage/activate.py" apply "$PWD"
cargo test --locked -p search --lib tests::syzygy::probing_below_root::
cargo test --locked -p fisher --test transcripts probing_below_root::
python3 "$stage/controls.py" "$PWD" /tmp/fisher-probing-controls
python3 "$stage/activate.py" reverse "$PWD"
git diff --exit-code HEAD
git status --porcelain
```

The two direct test commands report the known failures on the retained
engine. `controls.py` runs each named case in a temporary copy. It uses
test-only slot markers to exercise the checks and turns on one deliberate
fault per process. It also withholds just the named cuts in a disposable
UCI engine and introduces clear operations in the actual Game path. The
copy is discarded. The positive controls do not supply the fix or proof of
the future implementation.

The activation script verifies exact before, after and input hashes. It
requires an unchanged index and working tree before applying. Reversal
requires the exact activated index. Apply again to check the same bytes.
The patch touches only search and Fisher tests and the search observer's
test-only hooks. Divergence in a pinned input or patch path stops activation.
All new test sources begin with `#![cfg(test)]` and use LF.

## What the checks observe

- The existing transcript runner checks all 418 records in 30 processes.
  A separate assertion checks the first move even where the variation is
  open. Zero, positive and absent tbhits stay distinct. The retained engine
  fails exactly the five forms and 11 witness records described in the
  merged expectation folder. The stricter replay read each affected
  session to the end. The Rust runner reports each form's first mismatch.
- The observed table reads in the forward forms match the ordinary 139 and
  219 scores stored below a ranked root. The later search probes below its
  root and must find the exact draw after refusing those scores. The two
  reverse moves have separate physical probe slots. The direct probe
  offered Lower 19998 at ply 2, stored as 20000, and the retained read
  returned 19999 at ply 1 even with probing off. The reverse parent wrote
  its ordinary score after a non-ending probe. That score is distinct from
  the two direct probe slots even though its reported origin is Tablebase.
- Above the piece limit, the independent forward-all position is searched
  inside the tree at depth 2 and window (-1, 0). The bounds are checked by
  their side of the window. Separate copies establish permission and
  refusal in both directions. The Upper need not hold a move. The
  clock-1 interior example likewise proves Lower >= -882 off and Upper
  <= -883 on, in independent copies. The mixed read must refuse the
  ordinary score at the position and every incompatible descendant read
  it reaches. A single read still applying a descendant's direct probe
  score can place the result on the wrong side of the window.
- The WDL-only catalog copies the committed WDL files. The observer reads
  the actual rank work for all moves, c6c5 alone and c6c5 a2b3. It also
  reads the state below the root after ranking and compares actual probe
  calls. Root ranking and eligible moves determine the state even though
  the catalog never changes. The tests do not use the all-legal helper.
- Separate controls require compatible scoring across go in the real
  table, with and without tables. The UCI checks compare retention to
  `ucinewgame`, including repeated loaded seeds from reverse and C2. The
  retained run must search fewer nodes and the two cleared searches must
  agree. Node totals and hit counts are not new expected values. A Game
  clear conditional on tables being loaded still fails the loaded check
  and leaves the no-tables check intact.
- The library tests compare an effective limit of zero to no tables and
  read matched slots above the limit with different probing states.
  Game already clears when effective settings change. Those library
  contrasts establish no additional UCI path. Probe-call observations
  retain their former meaning at limit zero.
- A move-only write at clock 99 leaves the real stored score, depth,
  clock, plies and its probing state while replacing the move. The new
  move is demonstrably tried first after refusal. Without the hint another
  move is tried first. The old c4b3 hint is also tried first in a fresh
  search and would not prove this behavior.
- W4's inherited positive-to-zero baseline seeded with probing on and
  then read with tables off. It now requires refusal with the hint kept.
  The compatible off-to-off companion supplies its own seed and window.
  The zero-to-positive case skips the depth-one probe in the seed and
  reader with real tables and probe depth 2, so it can test the clock with
  probing on in both. The first part's `check_w4_skipped_probe` still
  checks both clock directions for all three bounds, with independent
  off-to-off controls.

## At production activation

Populate the observations with values read from the actual implementation.

| Observation | Source |
| --- | --- |
| `Record::probes_below_root` | The effective probing state after D137 and options. Already observed from the actual search. |
| `TableSlot::probes_below_root` | The real state carried by a stored ordinary score. A direct probe's origin stays in `from_probe`. A direct probe or a move alone supplies no ordinary state. Read the slot after a move-only write too. |
| `TableEvent::probing_fits` | The actual probing decision on a matched score, independent of clock, depth, and the window. Record both decisions even when a wide window leaves the position to search. A miss or move alone supplies no score decision. |
| `TableEvent::ordinary_eligible` | Continue reporting the existing clock and depth decision separately. |
| `Attempt::origin`, `TableAccess::Read` and probe calls | Keep the reported origin, matching slot, move looked up, score returned and actual probe calls. A search returning a table score still reports Unresolved at an ordinary remembered read. |

Repeat the intended failures and intact permits on the actual candidate.
Exercise a path-only decision, each missing direction, a direct probe
with probing off or a positive clock or too much remaining depth, a
dropped hint, a changed state on a move-only write, missing independent
eligibility, a descendant left unguarded, incorrect D137 selection and
a whole-table clear. `controls.py` lists the exact registrations and
diagnostics for the isolated preparation. Re-run the full activated suite
and the test layout and heavy-check self-tests on that candidate. Recheck
the existing clock, depth, origin and table audits on the same fixtures.
The candidate owes the full local checks, coverage, current mutation proof
and diff mutation, bench comparison, independent reviews and hosted gates.

The draft staging PR owes the same bench signature, plus D80 against its
exact parent. The coordinator runs conditions 3 for all 100 openings from
main before merge and records the disposition of any changed game.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
| --- | --- | --- | --- | --- |
| The session checks preserve the independently staged output | A missing form or an undiscovered reply departure, including the move at an open PV | `ranked-root-memory/sessions.tsv` and its derivation | 30 forms, 418 records. Five forms and 11 replies depart on the retained search. All pass when only the seven identified reads are withheld. | 79253639, disposable activation |
| The observer checks scores, permitted reuse, hints and both probing directions | A missing slot or a deliberate fault that passes the named check | D128, D137, D200 and both independent expectation folders | The retained search exposes the seven reads at four sites. The isolated faults and intact controls run through the live table and observer. The actual candidate still owes these results. | 79253639 and 4af2a680, disposable activation |
| Reuse survives a go, with or without tables | A clear introduced in Game passes the relevant UCI control, or an observed permitted score plays a reply | D83 and D200 | Unconditional clears fail both UCI controls. Clearing with tables loaded fails the loaded control and leaves the no-tables control passing. | 79253639, disposable activation |
| W4 continues to independently check the clock | The successor accepts a mixed-state score, loses its hint, or refuses the companion score | D200 parts one and two, existing W4 evidence | Activated retained search fails the mixed baseline as intended. Same-state clock checks and the marked successor pass. | 79253639, disposable activation |
| Dormant files activate and reverse mechanically | A pinned input differs, test layout changes illegally, or reversal changes the original index | Exact manifests and existing static and heavy-check fixtures | See the activation, reversal and gate record on fisher-18i8.2. | Dormant verifier head |
| Dormant staging preserves the bench | The six-position bench total for the staged head differs from its parent | Existing bench signature | Parent 275187. See the staged-head measurement and D80 status on fisher-18i8.2. | 79253639 and dormant verifier head |

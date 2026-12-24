# Iteration 18 verifier

Fisher-d4k.2.4 stages the verifier on `e2c3631be53924d6d840782f1d83fa1b24915719`.
Three merged directories supply the values. No program derives an expected
score from a run of fisher.

| Directory under `verification/expectations/` | Merged revision | What the verifier reads |
|---|---|---|
| `selective-search/` | `5edfb96635ef8d4e1cfa0ee2b22ed932995404fa` | Session paths, classes, original digests, two handshake successors and the inventory of other tests |
| `null-move/` | `b3cc4c7956c6b44b7acb5bfcb3519d08dd11dc58` | Positions before and after a null move and published endgame contrasts |
| `iteration-18/` | `e2c3631be53924d6d840782f1d83fa1b24915719` | The option documents, exact-search prefix and the eligibility, cutoff, node, endgame and mate rows |

## Apply and reverse

Use a clean disposable worktree on a revision containing the dormant
verifier. Use Python 3.11 or newer. The commands stage only the named test
changes. Apply the phases in order and reverse them in the opposite order.
The before and after manifests identify each edited file by its bytes.
`inputs.sha256` pins the original sessions, expected values and probe
fixtures. A changed input or activation path stops activation.

```sh
stage="$PWD/crates/search/tests/staged/iteration_18"
scratch=$(mktemp -d)
git worktree add --detach "$scratch/active" HEAD
python3 -I "$stage/activate.py" apply replay "$scratch/active"
(cd "$scratch/active" && cargo xtask interfaces)
python3 -I "$stage/controls.py" "$scratch/active"
python3 -I "$stage/activate.py" apply wiring "$scratch/active"
(cd "$scratch/active" && cargo xtask interfaces)
python3 -I "$stage/activate.py" apply trial "$scratch/active"
(cd "$scratch/active" && cargo xtask interfaces)
python3 -I "$stage/activate.py" reverse trial "$scratch/active"
python3 -I "$stage/activate.py" reverse wiring "$scratch/active"
python3 -I "$stage/activate.py" reverse replay "$scratch/active"
git -C "$scratch/active" diff --exit-code HEAD
git -C "$scratch/active" status --porcelain
```

- **Replay** can run with the retained engine. It adds default structural
  playback, retains the original literal registrations and generates exact
  documents from the staged prefix and the original bytes. The prefix is a
  send, a send and a reply in the document fed to the runner. It is ineffective
  until the option exists. The ten option documents are discovered only in
  their named directory and are registered as staged here. The frozen
  mate commands, move scores, endgame scores and eligibility cases are
  already runnable.
- **Wiring** is for fisher-d4k.2.5. It plays the two successors and the ten
  option sessions, augments the UCI session-rule check and adds mode delivery,
  isolation and the exact bench and node checks. Use the real option, the two
  approved operations in `deepening` and `search`, and the observations
  below. These checks can be exercised while the two modes search alike.
- **Trial** is for fisher-d4k.2.6. It attaches the tests that use
  `after_null_move` in `rules`, direct questions to the real search path,
  and the observations of the real trial, replies and returned value.
  The rules test is staged here as `rules.rs`. Trial creates
  `crates/rules/src/tests/null_move.rs` and registers it in the rules
  crate. The before manifest requires an absent file and reversal restores
  that state.

On a production branch apply the phases before changing the files they edit.
Review the activation diff against the manifests before building the
candidate. Check interfaces, glossary, deferred work format, the binary
boundary, source paths and format after each phase. Run Clippy and
`scripts/check` on the activating revision once it has its required
production interfaces. The inverse is for the activation itself, before any production
or test instrumentation edits. Apply wiring before editing the session test
support it registers. Apply trial before editing the rules test registry.
Keep the files changed by wiring byte-identical to its after manifest
until trial has been applied, including files that trial does not edit.
Candidate implementation files and the measured bench signature are
outside the phase manifests. On DROP the two branch layers stay unmerged.

## What runs in each mode

The original manifest names all 186 live documents, including nested
directories. The 131 exact paths run through their existing handlers with the
staged prefix. All 131 also play at the default with the same inputs. The
structural pass uses the existing command parsing and state tracking, retains
synchronization with searches that hold their move, checks the node limit on
every report, replays legal moves at every depth, and checks the first
variation, best move and ponder move. Every group must contain the current
MultiPV setting or the number of eligible moves if smaller. Depths must be
consecutive. A completed search must reach its depth cap or satisfy a
competing limit. The controls also cover a setting change, repeated
`searchmoves`, missing and extra variations, a skipped depth and premature
`bestmove`. It compares tablebase ranks from independent Syzygy probes,
including moves skipped above a reported rank. The DTZ repetition flag
comes from the reversible game through the root and is shared across the
candidate moves. A child's third occurrence is judged separately. A
disposable KRPvK control checks two equal ranks when only one proposed
child repeats. Every mate must pass a tree proof and have a variation
that reaches mate at the reported distance. A qualifying first-place
mate ends deepening after its complete variation group. A held search
keeps its move until the protocol releases it. The interrupted mate
session uses its staged last finished depth and best move in both modes.
The 53 default documents keep their literal
checks. The existing platform restriction on colon-separated paths applies
to both playbacks.

The two handshake originals stay on disk at
`verification/expectations/multipv/sessions/handshake.uci` and
`verification/expectations/pondering/sessions/option-line-after-value.uci`.
Their bytes are pinned in both the inventory and activation inputs. Each
successor is played from `verification/expectations/selective-search/` and
checked by deleting its one added line and comparing the remaining protocol
bytes with its original. Each document keeps its own leading source comments.
The active handshake still has to reduce to
`verification/expectations/hash/handshake.uci`. The historical restager
and its tests read the old document at its original path.

The exact-class session documents, the two D200 binary harnesses, the
played hash and new-game comparisons, the default-versus-direct comparisons
in `deepening`, and the tied-first-variation comparison in `deepening` use
exact search. The Rust tests for MultiPV whitespace and for a malformed
castling alias keep their depth-one literal scores in both modes. The
ranked fallback at depth zero and the mode-independent protocol checks
continue to use the default. The fallback makes no searched report.
`first_variation_matches_setting_one_when_root_moves_tie` also checks both
MultiPV settings at the default for finished depths, variation count,
best move and ponder move.
Search tests and release comparisons enter search directly, which stays exact.
The existing deepening and UCI default rule tests still run in their normal
entry points. Deepening also runs the terminal, finished-depth, explicit
depth and node, and zero-limit assertions in both modes. The new default runs check every frozen node command, mate
command and endgame score as its `holds-for` column and README allow.
`mate-scores.tsv` is compared by move and score, with ties allowed in either
order. The first losing variation requires proof across the eligible root
moves. A lower losing variation is proved under its own root move. The 22
deeper, single-variation `go mate` cases pin the requested stopping depth
and rule out an in-limit first-place mate. The verifier still proves any
longer mate the engine reports.

The inventory `other-tests.tsv` describes all Rust-driven cases. The
`direct` search rows keep the exact default. For `scripted` and `none`,
the same scripted or non-search action remains. In `uci` and `deepening`,
clock, limit, cancellation, table size and catalog, protocol and same-mode
relations keep exercising the default except for the explicit exact
comparisons listed above. The companion structural and node controls provide
default coverage for recorded literal searches. Historical reproducibility
scripts stay pinned to their stated revisions. Match and measurement tools
remain at the default for candidate measurement.

`bench_counts_match_go_depth_five` and the process-to-library bench
comparison stay at the default. The six retained counts and total 275187
are separately asserted through exact `deepening`. The default measured
counts in `crates/bench/tests/signature.rs` may be refreshed only by
fisher-d4k.2.6 after measurement if they change. Keep the independent bounds
and format checks. Only the six measured default counts and their total
may be refreshed under that rule. That file is outside this verifier and
the wiring layer. Exact search also keeps the six Syzygy session literals
and the empty-directory total 275187.

## Private observations at activation

Use the values at the point the real code acts. Recomputing the intended
decision in the instrumentation would let the relevant fault survive.

### Wiring on fisher-d4k.2.5

- In `search::minimax_variations_with_tablebase`, report
  `search_mode::Event::Search` using the mode the search actually
  consumes. In `TranspositionTable::clear`, report `Event::Clear` at the
  actual clear. The local test uses the existing table observer for the first
  reads of the poisoned child slots. It requires a same-mode remembered
  score and move, no cross-mode read and one physical clear per transition
  using fresh `MoveOrderMemory` values with one table.
- Run `a_mode_change_discards_entries_written_before_an_interrupt` in
  `search`. Interrupt after a real write, require the entry to survive
  the interruption, and check the next mode's real reads before it can
  replace that entry. Repeat in both directions. This checks that the
  mode is recorded when the search starts, including an interrupted search.
- Run `changing_a_game_mode_reaches_the_table_used_by_deepening` in the
  `deepening` crate. D91's retained warm-table witness uses the same position
  and depth. Both same-mode runs must show reuse. Changing mode before a
  search must restore
  the cold count even when the compared searches produce the same scores.
- Run the `uci` crate's own worker test. It sends UCI commands through the
  real session, searches with the received `Game`, and compares retained
  and cleared tables. The same-mode control must demonstrate reuse.
- In a disposable build, log `iteration-18 search true` or
  `iteration-18 search false` to standard error once at each actual entry to
  `minimax_variations_with_tablebase`, using the effective mode from that
  call. Run
  `python3 -I crates/fisher/tests/staged/iteration_18/delivery.py target/debug/fisher`.
  It drives a fresh process, explicit true and false, both transitions, the
  rejected busy write, a new game, a Hash replacement and the actual bench.
  The worker uses the `Game` in `uci::session::run_searches`.
  `deepening::try_run_search` passes that game's choice using the actual
  `MoveOrderMemory`. `uci::search_nodes_at_depth` uses the fresh-game
  default for the bench. Do not add a protocol option or a public accessor
  for the observation.
- Run the real node observations with `controls.py` in a disposable replay
  worktree. Its `node_trace` insertion prints `iteration-18 nodes N` at
  both returns of `deepening::try_run_search`. With
  `FISHER_ITERATION_18_NODES=1`, the default replay and
  `mate_commands_stop_at_the_first_qualifying_first_place` read one actual
  count per search, including all 54 frozen `go nodes` rows in each mode.
  The counter includes attempts made after the last reported depth.
  A node limit must be exhausted unless the session permits a competing
  time limit, observes stop or input closure, proves a qualifying
  first-place mate, or finishes the applicable depth cap. The interrupted
  mate search must use all 48 nodes before the mate exception is considered.
  Scripted replies with a legal partial mate at 48 or 47 nodes fail.
  The disposable search returning its actual partial ranking at 48 nodes
  fails, as does the shortened handoff with the correct depth. A scripted
  held mate also refuses a late report before readiness, while a complete
  MultiPV group and the held-move handshake pass. The disposable UCI fault
  drops the infinite search's mate limit and keeps stop from interrupting
  the second depth before the verifier can observe it. The mixed-depth checks include
  `go depth 1 nodes 497` in both orders and `go depth 2 nodes 20`. The
  disposable faults lower the actual limits of 48, 3276 and 5000 by one
  at the UCI handoff, replace depth 5 with 1, and ignore the depth cap
  paired with 497. The normal run retains the check on every printed count.
  In `go-parameters.uci`, an opponent's clock alone keeps the default
  four depths. The side to move's clock or a move time can end the search
  earlier or allow it to go deeper.
- On the trial layer, repeat with `--technique`. In the same disposable
  search-entry observation, ask `cutoff.tsv`'s `control` question through
  the real private search path using the mode that just arrived. Use a
  separate empty table and clean order state for this companion question,
  with no tablebase or invented history. Emit `iteration-18 control SCORE`
  immediately after the mode record. The end-to-end check uses both the real
  argument and the independently staged bound or clamped score.

### Trial on fisher-d4k.2.6

The test-only consumer is `null_move_trial`. Add private test adapters
on the candidate branch for these two calls. They are test code and require
no new export.

| Adapter | Real path it must call |
|---|---|
| `iteration_18_set_state(&mut SearchProgress, selective, below)` | Set the actual mode and earlier-null-move state. `search_question` supplies each question's table, clean ordering state, staged history, depth, window and node callback. This adapter supplies only the two private fields that the production ticket introduces. When the verifier supplies a history wholly below a trial, keep that real history eligible for repetition within the trial. |
| `iteration_18_reached(position, ply, progress, search)` | Call the actual shared reached-position decision used after a legal move. It must apply the real draw decision before calling the continuation, whose signature is `FnOnce(&Position, &mut SearchProgress<'_>) -> Result<SearchValue, DepthError>`. The direct composed questions have no charged edge. The verifier itself calls `search_played_move` for rows with a staged predecessor. |

Emit `Reached` with hash and legal ply before the actual reached-position
draw decision. At the played-move entry this is after node charge and legal
play, before adding the position to history. That call has no depth argument.
Emit `Interior` at `search_position` entry with the hash, legal ply and
remaining depth from its variation slice, before the horizon, table or
trial can return. A rule draw produces `Reached` without requiring
`Interior`. For a live root, the verifier requires this sequence through
normal root initialization and the recursive handoff, followed by a
positive trial only in selective mode. Use the six published bench
positions through depth five. The staged root rows enter through this same
normal root path. Keep the exclusion there if the root never calls the
interior gate. Before using a hypothetical position emit `Trial`
from the actual operands. If the check safeguard is before the operation,
observe that boundary. If the operation owns the refusal, record `Trial`
at its first use, after the refusal can take effect. The forbidden in-check
copy must be caught before scoring an illegal position. At recursive entry
emit `Enter` from the actual position, remaining depth, legal ply, node
counter and the previous variation passed to it. That variation must be
empty after a null move. Emit exactly one `Enter` between every `Trial`
and `Leave`, including an interruption before the first legal reply.
The actual reduced entry must be observed before any `Reply`. Its FEN
keeps the placement, castling rights and both counters, switches the side
to move and clears en passant. The verifier builds this FEN independently
from the recorded parent and compares the actual hash to a fresh parse.
Inspect both record sites on the candidate to confirm that they observe
the actual positions and entry order.
At completion or interruption emit `Leave` with the actual returned
score, provenance and D200 length and, if it cut off, the actual chosen
score and length. Include the caller's ordered earlier-position hashes
in `Trial` before the pass changes them and in `Leave` after restoration.
The test compares the two sequences on failure, cutoff and interruption.
Observe the earlier-null-move state at the same return boundary. Legal replies emit
`Reply` with the actual move after charging. The real move loop
at the original position emits `LegalSearch` so that rejecting a mate then
abandoning the real search fails.

Emit score reads, writes, history and killer writes and repetition from
their actual operations below the hypothetical position. Emit
`TableWriteScore` at a write that stores a scored entry, including a
replacement. Review every actual write path on the candidate and confirm
the fault emits the record from that path. The write check depends on
this observation. A search that starts with an empty earlier game for the
trial needs no artificial `RepetitionAcross` record. The staged negative
stream exercises that event, and the repetition windows also check behavior.
D202 permits a move-only lookup. Emit `TableReadScore` at any lookup that asks the table
for a score or bound. Emit it on a miss and when the caller would discard
the answer, as well as on a scored cutoff. A lookup below the pass may ask
for the remembered move alone. The separate seeded control puts an
exact score of -500 at ply 1 and remaining depth 1 on the frozen failed
trial and mirror's null position. Ordinary search must consume that seed.
The same fresh seed must fail to answer the actual trial. Keep the
unseeded questions on fresh tables. Emit `ProbeResult`
at the actual Syzygy search boundary for every successful probe, with its
hash, ply, score and whether the consumer accepts it as ordinary. The
verifier passes opened committed tables to the real `SearchProgress`
probe, with three previously staged positions producing 0, 1 and -1.
It checks precedence of a probe that ends the search and provenance above a trial and the
absence of successful probes beneath a prior trial. A test-supplied
score cannot substitute for that read. The independent KPvK draw control
also enters that boundary directly with a real table. These tests ask
whether probing is refused beneath a trial state, without claiming that
these particular positions can be reached there from a root. Emit
`MoveOrder` with the actual killer index, PVS threshold decision and
whether the search actually narrows the current move. There is no killer
lookup beneath a trial. Outside it the index is the legal ply. Use legal
ply plus remaining depth for the threshold, and record actual narrowing
after checking room in the window. The threshold can hold without any
narrowing. In `ten-replies` and its mirror, seed the legal ply and legal
ply plus one separately with the same later quiet reply. The order beneath
the trial must match the empty-killer run. On the ordinary search the
killer must move that reply forward. The seventh or lower reached
piece count is observed at the real gate even when the root score agrees.

The four clock-99 mate cases have no legal predecessor. Their composed
questions go straight to the shared reached-position decision. For the
clock-100 draw and mirror use the same real private draw decision as the
played-move path, with an empty prior history and no charged edge. The
third-occurrence cases use their actual last legal move and recorded
history. Replay them wholly beneath a trial as well to check that
repetition within that history still draws. The `repeated-across` cases
check old history held across a trial without pushing the switched position.
Replay both originals and both `repeated-across-long.tsv` games through
the real played-move path. The longer histories also catch retaining old
history while pushing the switched position. Pushing shifts the earlier
match beyond the shorter history's clock. These four histories have no
behavioral witness for retaining old positions, pushing nothing and
comparing only every second entry. The first four moves of each
`third-occurrence` case also supply a second occurrence
at legal ply 5. Search the real final move with three plies remaining both
inside and outside a trial. It must draw with D121's second-occurrence
provenance before searching any replies.
Keep D200's existing exact edge and length checks, including the earlier
aspiration attempts and fifty-move boundary. The trial itself adds no edge
to the length it carries. The completed node rows prove the length of the
trial return from the legal replies and whether they reset the clock.
They check the dependency in both the cutoff event and the value returned
to the caller. The four direct questions in `failed-trial.tsv` check that
a failed trial contributes to the maximum dependency while its score and
origin do not replace the result of legal search. Emit `LegalResult` from
the continuation's chosen legal score, its origin and the maximum length
from its own searched legal moves, before combining with the trial.
Compare the actual returns on the direct failed trials, including
`tried-and-failed-then-a-move` and its mirror where a legal move reaches
beta, and the continuation after refusing a trial mate. Require the
returned score and origin to match the legal result and the returned
length to equal the greater of the two observed lengths. Where D117
permits storing the score, probe the real entry at the same clock, depth
and window and check both score and length. The clock-99 mate cases
still check the return. Use the staged independent bounds for a narrow
window. `legal-dependency.tsv` exercises the other direction of the
maximum. On `less-3-not-4` and its mirror, the trial carries 0 or 1 and
the legal moves carry 4 or 5. In particular, `c4c5` and its mirror reset
the clock. Check the staged ranges and the actual maximum. The
`king-alone-to-face` rows carry trial length 1 and legal length 4 for
every order at beta 1009, which distinguishes replacement (1) and
addition (5) from 4. Both fixtures check the entry just stored at the
given clock, depth and window. The retained table checks cover the
reuse rules.

For a question reached by a staged last move, keep the real
`search_played_move` path. The verifier closure captures the value
returned by `search_position` at the asked position. That value supplies
the comparison to the legal and trial lengths and to the stored score.
The return to the preceding caller preserves the score and adds one
ply on a quiet move. A pawn move or capture makes that caller's length
zero. The reached question can still draw before the closure runs or
return an interruption through the existing path.

Both `restored-history.tsv` games take that played-move path. After the
failed trial the legal search has only the real earlier game. The third
occurrence is the only legal result that reaches beta. This exercises the
ordinary window checks and requires a failed trial with a score below
beta. Use the staged bounds and the actual observed lengths. Either
discarded history or a switched
position left in history loses the cutoff. Both faults give the same
bound. A scan extending past the halfmove clock can still find the draw
after the extra entry, so the behavior alone does not reject that
combination.

The five previously checked failed trials do not distinguish omission
of the trial dependency. The old pair at remaining depth seven was
outside that comparison. The legal-cutoff and rejected-mate controls
require the general rule on both paths. The staged length witnesses do
not establish that an omission, replacement or sum restricted to either
path changes an observed length. A score-raising fault can only be seen
when the rejected score is greater than the legal result. Record equal
outcomes as limits and name the actual operands for each live fault.
The mixed mate check takes every permissible return from
`mate-behind-a-null-move.tsv`. It rejects an unlisted ordinary result even
when that result would reach beta. The ten played predecessors use their
actual positions and history. The comparison uses legal en passant for
the staged FEN and preserves every other field.

The 39 contrast roots compare both modes at each finished depth, including
terminal roots. Each of the six named endgame roots also plays its staged
move and observes the named reached position at legal ply one with four
plies remaining. The direct `seven-pieces` windows and mirrors independently
require the piece-count exclusion even when no other search gate masks it.

The replay controls and the two trial judge controls exercise the verifier
before a candidate exists. The trial judge controls reject an unlisted
ordinary result and a wrong caller length with a valid cutoff event. The
real trial, reached-position, probe and handoff observations require the
candidate and the private observation sites described above.

## Required faults on the candidate

Use one disposable copy per fault or restore it before the next. In each
case run the named test on the intact build as well. Record the actual head,
paths, command, exact failing assertion and the intact pass on fisher-d4k.2.4
and the activating ticket.

| Fault | Required failing witness |
|---|---|
| UCI drops the accepted value | `selective_search::option_changes_clear_the_real_workers_table_and_same_mode_keeps_it` and `delivery.py`; repeat with `--technique` |
| Deepening drops the mode at handoff | `changing_a_game_mode_reaches_the_table_used_by_deepening` and `delivery.py` at the real search entry; repeat with `--technique` |
| Mode reset after table isolation, during progress initialization or recursive handoff | `an_initialized_root_search_reaches_a_selective_trial` must observe a trial on the intact build and refuse the copy all the way through the normal root entry. The companion question is a separate control. |
| Search ignores the mode | `a_shared_table_clears_once_per_change_and_never_reuses_the_other_modes_entries` and `delivery.py --technique` |
| Record a mode only after a finished search | `a_mode_change_discards_entries_written_before_an_interrupt` checks the new mode cannot read a real entry from the interrupted search. |
| Clear eagerly in the Game setter | `changing_away_and_back_without_search_keeps_the_warm_table` must retain the warm table when changing away and back without searching. |
| No clear on change, a clear without change, two clears, move alone crosses, score alone crosses | The same table test with the physical clear counts and seeded read controls. After Hash and new game also run the real worker and delivery tests |
| Root, horizon, remaining depth, piece count, only king and pawns, check, earlier trial, window, ordinary beta, evaluation, no legal move, draws or probe precedence, each removed separately | `real_windows_match_frozen_bounds_and_observed_trials` and the actual observations. Use `in-check` and its mirror with the eligible `control`; use the real root search and direct reached cases. The staged score cannot witness an attempt in check. A remaining depth of at least three already excludes the horizon, so a horizon fault has to enter the trial there and be observed. The controlled probe path also tests the probe boundary because the Syzygy limit and the entry piece safeguard are disjoint |
| Reduction by two or four, no trials, unclamped return | The same test on `less-3-not-2`, `less-3-not-2-refuted`, `less-3-not-4`, `control` or `control-lower-beta`, with an observed trial and its real return |
| Unlisted ordinary return, false mate from below, or legal continuation abandoned on rejection | `a_mate_from_a_trial_is_rejected_and_legal_search_continues` on the composed cases |
| Remove the refusal from the actual descendant probe | `tablebase_provenance_is_preserved_even_inside_the_ordinary_score_range` verifies a real hit for each of the committed controls outside a trial and no hits with the same tables beneath a trial. |
| Preserve the earlier-null-move state on return, or suppress every repetition beneath a trial | `real_windows_match_frozen_bounds_and_observed_trials`, the interrupted node cases, and `repetitions_wholly_below_a_trial_still_draw`. Check the real state after each kind of return. |
| Probe result allowed to feed the return, including an in-range tablebase score, or a table score written below the trial | `tablebase_provenance_is_preserved_even_inside_the_ordinary_score_range` and the real trial observation, with successful probes outside the speculative line as controls |
| Remove only the scored-read guard beneath a trial | `a_trial_refuses_a_matching_score_that_answers_an_ordinary_search` must observe normal use of the seed and reject any scored lookup during the real trial. Also run the fault with the scored answer discarded. Retain a move-only lookup as an intact control. |
| Suppress only D121 beneath a trial, or pass ply zero to repetition beneath it | Run each fault separately against `a_second_occurrence_after_root_keeps_its_legal_ply_below_a_trial`. Keep the third-occurrence and cross-boundary controls. |
| Skip every trial whenever Syzygy tables are configured | `loaded_tables_do_not_disable_a_trial_above_the_probe_limit` must observe the frozen cutoff of 145 with the tables open in both colors. Both reached positions are above the probe limit. |
| Read killers at either index beneath a trial, or forward the parent's previous variation | `a_trial_ignores_killers_in_both_relevant_slots` with a live ordering observation and a nonempty parent variation. Try each fault separately. |
| Omit, duplicate or delay `Enter` until after a reply | Alter the observed entry alone, including on the seeded killer path and on interruption. The trace must refuse each fault. Separately forward a nonempty previous variation with the trace intact. |
| Enter with the parent's turn or alter the clock against a lone king | Observe the actual reduced position before its first reply. Fault the entered position with the parent side retained or the halfmove clock changed, independently. Keep the frozen exact position comparisons. |
| Node charged, legal ply added, PVS threshold changed, history or killer written | `each_reply_counts_once_and_a_refused_reply_stops_the_trial` and `pvs_below_a_trial_uses_the_legal_ply_and_remaining_depth`. Check each observer diagnostic independently |
| Keep old history across the trial | Run `real_windows_match_frozen_bounds_and_observed_trials` on the original `repeated-across` and mirror with the actual earlier positions retained. |
| Keep old history and push the switched position | The same test uses both independently staged `repeated-across-long.tsv` histories and the same live cutoff. Isolate this fault from the one that keeps only the old history. |
| Drop the caller's earlier positions after a failed trial, or leave the switched position appended when legal search resumes | Run `legal_search_after_a_failed_trial_keeps_the_callers_history` on both `restored-history.tsv` rows. Try the faults separately and check the legal repetition and the frozen bound. Check the ordered history snapshots even when an interrupted trial or a cutoff ends the search. |
| Drop or double the preceding quiet edge, skip a pawn or capture reset, or change the score at the caller | Change the actual `search_played_move` return while leaving the reached-position observation intact. Use `zugzwang.002-reached` for a quiet predecessor, `pawn-root-reached` for a pawn move, and `a_played_capture_resets_the_callers_length` for a capture with a positive reached length. Probe at the reached position when D117 allows it. |
| Returned dependency differs from the cutoff event | `each_reply_counts_once_and_a_refused_reply_stops_the_trial` on the ten nonzeroing replies and their mirror. Change the actual caller return to zero and keep the event intact. |
| Drop the failed trial's dependency, count the null move as an edge, or treat it as a reset | `a_failed_trial_contributes_its_legal_plies_to_the_returned_and_stored_score` on all four composed rows. Run each fault separately, including a clock-zero-only reset. Check the actual search return and the real stored score, with the legal-only run and the real failed trial as controls. |
| Replace the legal dependency with the trial dependency | Run `a_failed_trial_keeps_the_longer_legal_dependency_in_the_return_and_table`. On both `king-alone-to-face` rows return 1 in place of 4 with the observations intact. Repeat for the stored score alone. Retain the composed cases where the trial length is greater. |
| Sum the legal and trial dependencies | Use the same `king-alone-to-face` rows and change the return to 5. Isolate the stored-score fault with the correct return and the same observations. |
| Raise the legal score with a rejected trial score or carry its origin | Check the actual legal result against the combined result. Exercise an ordinary failed trial, a legal cutoff after a failed trial, and a refused mate. A score-only fault with equal operands is indistinguishable on that run. |
| Limit ignored within the replies | `each_reply_counts_once_and_a_refused_reply_stops_the_trial` on every limit in `nodes.tsv`, including an interrupted reply and the same limit that exactly finishes another row |
| Mate stopping on a lower variation or overlong mate stopping early | `mate_commands_stop_at_the_first_qualifying_first_place`, including the mirrored lower-place reports and the rows capped beyond depth 3. Require an actual proved mate at a node limit |
| Reached seven-piece position tries a trial | `both_endgame_sets_reach_real_positions_where_a_trial_is_forbidden` and the staged capture which leaves seven pieces |

The report for the dormant change uses the first row of the bench table in
`docs/process.md`. Its actual diff consists of unregistered test sources,
patches, manifests and instructions. The production revisions record their own
bench and identical-games obligations on fisher-d4k.2.5 and fisher-d4k.2.6.

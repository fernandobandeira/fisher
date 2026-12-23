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
python3 -I "$stage/controls.py" "$scratch/active"
python3 -I "$stage/activate.py" apply wiring "$scratch/active"
python3 -I "$stage/activate.py" apply trial "$scratch/active"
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
  `after_null_move`, direct questions to the real search path, and the
  observations of the real trial, replies and returned value.

On a production branch apply the phases before changing the files they edit.
Review the activation diff against the manifests before building the
candidate. The inverse is for the activation itself, before any production
or test instrumentation edits. On DROP the two branch layers stay unmerged.

## What runs in each mode

The original manifest names all 186 live documents, including nested
directories. The 131 exact paths run through their existing handlers with the
staged prefix. All 131 also play at the default with the same inputs. The
structural pass uses the existing command parsing and state tracking, retains
synchronization with searches that hold their move, checks the node limit on
every report, replays legal moves at every depth, and checks the first
variation, best move and ponder move. It compares tablebase ranks from
independent Syzygy probes, including moves skipped above a reported rank. It
uses a tree proof for each mate and requires the variation to reach that
mate at its reported distance. The 53 default documents keep their literal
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

The two D200 binary harnesses, the literal variations and scores in the session
runner, the played hash and new-game comparisons, the default-versus-direct
comparisons in `deepening`, and the tied-first-variation comparison in
`deepening` use exact search. That last test also checks both settings at the
default for finished depths, variation count, best move and ponder move.
Search tests and release comparisons enter search directly, which stays exact.
The existing deepening and UCI default rule tests still run in their normal
entry points. The new default runs check every frozen node command, mate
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
and format checks. That file is outside this verifier and the wiring layer.

## Private observations at activation

Use the values at the point the real code acts. Recomputing the intended
decision in the instrumentation would let the relevant fault survive.

### Wiring on fisher-d4k.2.5

- In `search::minimax_variations_with_tablebase`, report
  `iteration_18_mode::Event::Search` using the mode the search actually
  consumes. In `TranspositionTable::clear`, report `Event::Clear` at the
  actual clear. The local test uses the existing table observer for the first
  reads of the poisoned child slots. It requires a same-mode remembered
  score and move, no cross-mode read and one physical clear per transition
  using fresh `MoveOrderMemory` values with one table.
- Run `changing_a_game_mode_reaches_the_table_used_by_deepening` in the
  `deepening` crate. D91's retained warm-table witness uses the same position
  and depth. Both same-mode runs must show reuse. Changing mode must restore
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
- The default structural test also accepts an observed node count for every
  completed go. In a disposable build use `controls.py`'s `node_trace`
  insertion at both returns of `deepening::try_run_search` to print
  `iteration-18 nodes N` on standard error. Run
  `FISHER_ITERATION_18_NODES=1 cargo test --locked -p fisher --test transcripts -- --exact transcript_documents::exact_documents_also_run_at_the_default`.
  The observed counter includes attempts after the last reported depth.
  A node-only search that completes with a legal move and without stop must
  use its full limit. Searches with another stopping condition still must
  stay within any node limit. The ordinary test run also checks the printed
  counts when the disposable instrumentation is absent.
- On the trial layer, repeat with `--technique`. In the same disposable
  search-entry observation, ask `cutoff.tsv`'s `control` question through
  the real private search path using the mode that just arrived. Use a
  separate empty table and clean order state for this companion question,
  with no tablebase or invented history. Emit `iteration-18 control SCORE`
  immediately after the mode record. The end-to-end check uses both the real
  argument and the independently staged bound or clamped score.

### Trial on fisher-d4k.2.6

The test-only consumer is `iteration_18_trial`. Add private test adapters
on the candidate branch for these two calls. They are test code and require
no new export.

| Adapter | Real path it must call |
|---|---|
| `iteration_18_set_state(&mut SearchProgress, selective, below)` | Set the actual mode and earlier-null-move state. `search_question` supplies each question's table, clean ordering state, staged history, depth, window and node callback. This adapter supplies only the two private fields that the production ticket introduces. |
| `iteration_18_reached(position, ply, progress, search)` | Call the actual shared reached-position decision used after a legal move. It must apply the real draw decision before calling the continuation, whose signature is `FnOnce(&Position, &mut SearchProgress<'_>) -> Result<SearchValue, DepthError>`. The direct composed questions have no charged edge. The verifier itself calls `search_played_move` for rows with a staged predecessor. |
| `iteration_18_probe(&Position, below, score) -> Option<(i32, ScoreOrigin)>` | Supply a successfully returned Syzygy result at the private probe boundary used by the real search, exercising the same eligibility and provenance decision. Do not supply an ordinary evaluation with the same number. Use D200's tablebase origin. Verify 0, 1 and -1 with an ordinary search and beneath a trial. A disposable branch which lets the result feed the trial return must fail. |

Emit `Reached` before the real reached-position gates and below the root
in real root searches. Before using a hypothetical position emit `Trial`
from the actual operands. If the check safeguard is before the operation,
observe that boundary. If the operation owns the refusal, record `Trial`
at its first use, after the refusal can take effect. The forbidden in-check
copy must be caught before scoring an illegal position. At recursive entry
emit `Enter` from the actual position, remaining depth, legal ply and node
counter. At completion or interruption emit `Leave` with the actual returned
score, provenance and D200 length and, if it cut off, the actual chosen
score and length. Legal replies emit `Reply` after charging. The real move loop
at the original position emits `LegalSearch` so that rejecting a mate then
abandoning the real search fails.

Emit score reads, writes, history and killer writes and repetition from
their actual operations below the hypothetical position. Report any
successful probe and whether its result was accepted as ordinary. Emit
`MoveOrder` where the actual killer index and the principal variation search
threshold are applied, before choosing whether to narrow the current move.
Use the independently observed legal ply for the event's ply and the
actual operands for the index and threshold. The seventh or lower reached
piece count is observed at the real gate even when the root score agrees.

The four clock-99 mate cases have no legal predecessor. Their composed
questions go straight to the shared reached-position decision. For the
clock-100 draw and mirror use the same real private draw decision as the
played-move path, with an empty prior history and no charged edge. The
third-occurrence row uses its actual last legal move and recorded history.
Keep D200's existing exact edge and length checks, including the earlier
aspiration attempts and fifty-move boundary. The trial itself adds no edge
to the length it carries. The completed node rows prove the length of the
trial return from the legal replies and whether they reset the clock.

## Required faults on the candidate

Use one disposable copy per fault or restore it before the next. In each
case run the named test on the intact build as well. Record the actual head,
paths, command, exact failing assertion and the intact pass on fisher-d4k.2.4
and the activating ticket.

| Fault | Required failing witness |
|---|---|
| UCI drops the accepted value | `iteration_18::option_changes_clear_the_real_workers_table_and_same_mode_keeps_it` and `delivery.py`; repeat with `--technique` |
| Deepening drops the mode at handoff | `changing_a_game_mode_reaches_the_table_used_by_deepening` and `delivery.py` at the real search entry; repeat with `--technique` |
| Search ignores the mode | `a_shared_table_clears_once_per_change_and_never_reuses_the_other_modes_entries` and `delivery.py --technique` |
| No clear on change, a clear without change, two clears, move alone crosses, score alone crosses | The same table test with the physical clear counts and seeded read controls. After Hash and new game also run the real worker and delivery tests |
| Root, horizon, remaining depth, piece count, only king and pawns, check, earlier trial, window, ordinary beta, evaluation, no legal move, draws or probe precedence, each removed separately | `real_windows_match_frozen_bounds_and_observed_trials` and the actual observations. Use `in-check` and its mirror with the eligible `control`; use the real root search and direct reached cases. The staged score cannot witness an attempt in check. A remaining depth of at least three already excludes the horizon, so a horizon fault has to enter the trial there and be observed. The controlled probe path also tests the probe boundary because the Syzygy limit and the entry piece safeguard are disjoint |
| Reduction by two or four, no trials, unclamped return | The same test on `less-3-not-2`, `less-3-not-2-refuted`, `less-3-not-4`, `control` or `control-lower-beta`, with an observed trial and its real return |
| False mate from below, or legal continuation abandoned on rejection | `a_mate_from_a_trial_is_rejected_and_legal_search_continues` on the composed cases |
| Probe result allowed to feed the return, including an in-range tablebase score, or table score read or written below the trial | `tablebase_provenance_is_preserved_even_inside_the_ordinary_score_range` and the real trial observation, with successful probes outside the speculative line as controls |
| Node charged, legal ply added, repetition reached across the trial, killer index changed, PVS threshold changed, history or killer written | `each_reply_counts_once_and_a_refused_reply_stops_the_trial`, `real_windows_match_frozen_bounds_and_observed_trials` on `repeated-across`, and `killer_and_principal_variation_decisions_use_the_legal_ply_below_a_trial`. Check each observer diagnostic independently |
| Limit ignored within the replies | `each_reply_counts_once_and_a_refused_reply_stops_the_trial` on every limit in `nodes.tsv`, including an interrupted reply and the same limit that exactly finishes another row |
| Mate stopping on a lower variation or overlong mate stopping early | `mate_commands_stop_at_the_first_qualifying_first_place`, including the mirrored lower-place reports and the rows capped beyond depth 3. Require an actual proved mate at a node limit |
| Reached seven-piece position tries a trial | `both_endgame_sets_reach_real_positions_where_a_trial_is_forbidden` and the staged capture which leaves seven pieces |

The report for the dormant change uses the first row of the bench table in
`docs/process.md`. Its actual diff consists of unregistered test sources,
patches, manifests and instructions. The production revisions record their own
bench and identical-games obligations on fisher-d4k.2.5 and fisher-d4k.2.6.

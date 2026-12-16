# Expected values for the other Syzygy options

Staged on 2026-12-03 for fisher-a2q.10 (`SyzygyProbeDepth`), fisher-a2q.11
(`Syzygy50MoveRule`) and fisher-a2q.12 (`SyzygyProbeLimit`), under
fisher-r6y D155 to D159, by an author who implements none of them (D159).
See [Producing the files again](#producing-the-files-again) to check the
active sessions. Nothing here comes from fisher's output.

| File | What it holds |
|---|---|
| [`options.py`](options.py) | The script that wrote every other file here but this README and the hand-written sessions. |
| [`positions.tsv`](positions.tsv) | The five chosen roots that use the committed KRBvKR pair (the cursed-win root also at a halfmove clock of 99), with both witnesses' results. |
| [`root-moves.tsv`](root-moves.tsv) | Every root move of those roots: the result after it from both witnesses, and for the roots the tables hold, its rank and D154 score in four cases: with the pair and with its WDL file alone, each with and without the fifty-move rule. |
| [`root-scores.tsv`](root-scores.tsv) | Every root move's exact score at every depth of every search outside a ranked root (the 12 search sessions, the second search of `limit-0`, and the search after stop of the three `during-search-` sessions), from `../search/reference.py` with the options: 655 root moves. |
| [`reference.txt`](reference.txt) | `options.py`'s readable account of every session: options in use, probes, tbhits and each root move's score, with the interval a remembered score could give. |
| [`../sessions/options/`](../sessions/options/) | The active sessions, including the six searches with explicit defaults in `defaults/`. |
| [`past-the-horizon/`](past-the-horizon/) | `root-scores.tsv` and `reference.txt` for the search past the horizon (fisher-esh.5). |

The tables are the committed 3 and 4 piece set and, for the cursed win and
the blessed loss, the 5-piece pair of
[`verification/fixtures/syzygy/cursed-win/`](../../../fixtures/syzygy/cursed-win/README.md)
(D158), which says why that pair was chosen and how it was checked. The
sessions whose names end in `-wdl-only` use its WDL file alone, from
[`verification/fixtures/syzygy/cursed-win-wdl/`](../../../fixtures/syzygy/cursed-win-wdl/README.md).

## The rules

Read in Stockfish 19 at tag `sf_19` (revision
`edb0d9db6731067ec50ce619ff372b463bc4dd5d`) on 2026-12-03:

| What | Stockfish 19 | fisher (D159) |
|---|---|---|
| The option lines | `Engine::Engine`, `src/engine.cpp` lines 124 to 133: `SyzygyProbeDepth` spin 1, 1 to 100; `Syzygy50MoveRule` check true; `SyzygyProbeLimit` spin 7, 0 to 7, after `SyzygyPath`. | D155's three lines, verbatim. |
| A bad value | `Option::operator=`, `src/ucioption.cpp`: ignored in silence. | Ends fisher with one info string (D156). |
| During a search | `UCIEngine::setoption` waits for the search to end. | `setoption rejected: waiting for stop` (D46). |
| The limit in use | `rank_root_moves`, `src/syzygy/tbprobe.cpp` lines 1916 to 1927: `cardinality` is `SyzygyProbeLimit`, lowered to the largest table loaded (`MaxCardinality`, the most pieces of any WDL file found). | The same. |
| The probe depth in use | Lines 1923 to 1927: `probeDepth` is `SyzygyProbeDepth`, or 0 when `SyzygyProbeLimit` exceeds the largest table. | The same. With the default limit of 7 and no 7-piece table, `SyzygyProbeDepth` changes nothing. |
| A probe inside the search | `src/search.cpp` lines 923 to 929: not the root, `cardinality` above 0, no more pieces than it, and `depth >= probeDepth` when the pieces equal it; a halfmove clock of 0 and no castling right. | The same, with fisher's remaining depth for `depth` (below). Nothing at the horizon (D128). |
| The root in the tables | Line 1929: `cardinality >= pieces` and no castling right, then `root_probe` or `root_probe_wdl`. With the limit below the root's pieces, or 0, the root is not ranked. | The same (D154, D137). |
| `Syzygy50MoveRule` false inside the search | Line 942: `drawScore` 0, so a cursed win (WDL 1) is above it: `VALUE_TB - ply`, a lower bound; a blessed loss its negation, an upper bound. | A cursed win scores as a win, `20000 - ply`, a lower bound; a blessed loss as a loss. |
| `Syzygy50MoveRule` false at the root | `root_probe` line 1805: the bound for a decisive `tbScore` is 1, so every rank above 0 shows a win and every rank below 0 a loss. Line 1819: a root move to a halfmove clock of 100 is a draw (rank 0) only with the rule; without it, it is probed by DTZ and ranked. `root_probe_wdl` line 1884: such a move is a draw either way; line 1896: a cursed win and a blessed loss take a win's and a loss's value. | The same, in each path. D154's scores follow: cp 20000 and cp -20000 where the rule gives 1 and -1. The ranks change with the option only where a root move reaches a halfmove clock of 100 and DTZ ranks the root. |
| The fifty-move draw by rule | `Position::is_draw` does not read the option (step 2 of `search`, line 787). | Unchanged (D119). |

**How fisher's depth maps onto Stockfish's.** At a position the search
reaches at `ply` plies from the root in a search to depth `d`, fisher's
remaining depth is `d - ply` plies. Stockfish's `search` takes `depth` in
plies too, and at the root of an iteration it is the iteration's depth; it
falls by one ply per move, less reductions, plus extensions. Its `qsearch`,
where that depth has run out, probes nothing. fisher has no reductions or
extensions, so `depth >= probeDepth` reads as `d - ply >= SyzygyProbeDepth`
in use, and a remaining depth of 0, the horizon, is `qsearch`: no probe,
as D128 already says. Both references, the runner's replay and the session
values use that reading.

**Two points the stager read in Stockfish, which D159 did not spell out.**

- **When the option changes a rank.** At a halfmove clock of 0 the option
  changes no rank: the cursed-win root move keeps its rank, below every win
  that converts in time, and is shown with a win's score. That is how
  "at the root they rank as wins and losses" (D159) is read. A root move
  that reaches a halfmove clock of 100 is the exception (review of #239).
  With the rule, `root_probe` takes it as a draw (line 1819, `(rule50 &&
  pos.is_draw(1)) || pos.is_repetition(1)`). Without it, `root_probe` probes
  DTZ after it. `root_probe_wdl` (line 1884) takes it as a draw either way.
  The cursed-win root at a halfmove clock of 99 shows all three: d2e3 ranks
  0 with the rule, 131072 - (116 + 99) = 130857 and cp 20000 without it,
  and 0 again without it when the DTZ file is missing
  (`cursed-root-clock-99*`).
- **Without DTZ, a cursed win keeps its rank.** `root_probe_wdl` ranks the
  cursed-win root move at MAX_DTZ - 101 whatever the option, and shows it as
  cp 1 with the rule and cp 20000 without it (`cursed-root-wdl-only*`).

## Bad values (D156)

The texts follow Hash's (`uci/hash/zero.uci`). The owner reads them before
merge:

| Option | Info string |
|---|---|
| `SyzygyProbeDepth` | `info string setoption failed: SyzygyProbeDepth requires an integer from 1 to 100; exiting` |
| `SyzygyProbeLimit` | `info string setoption failed: SyzygyProbeLimit requires an integer from 0 to 7; exiting` |
| `Syzygy50MoveRule` | `info string setoption failed: Syzygy50MoveRule requires true or false; exiting` |

Each is followed by a non-zero exit status and nothing else (`! fail`). The
sessions send each option a value below and above its range, a word, a
fraction, no value or an empty value, two values, and a lowercase name.
`Syzygy50MoveRule` takes `true` and `false` in any case, as `Ponder` does
(D110, from the specification's "The name and value of the option in id
should not be case sensitive"); Stockfish compares them exactly.
`accepted-values.uci` sends every bound, which must not end fisher. That an
accepted value is applied is shown where it changes a search. Two of those
searches use other cases: `cursed-root-rule-off.uci` sends `syzygy50moverule`
with `FALSE`, which turns cp 1 into cp 20000, and `limit-3.uci` sends
`SYZYGYPROBELIMIT`, which turns cp 19999 into cp 300.

That cp 300 is the score staged on 2026-12-03 for a search that stops at
the horizon and scores a position there by the material count. The session
for a search that looks past the horizon was staged with it at cp 400
(fisher-esh.5). Restaged under PeSTO's piece-square tables (fisher-b2e.3),
that one is the [active session](../sessions/options/limit-3.uci), at
cp 398.
[`../../piece-square-tables/uci/README.md`](../../piece-square-tables/uci/README.md)
lists each value the tables changed.

## The search sessions

Each is plain minimax with the draws by rule and the tables, under the
options, from `../search/reference.py` (which gained the options on
2026-12-03 and still writes every file of `../search/` and
`../../past-the-horizon/syzygy/` byte for byte with the defaults). The
reference in the tests of `search` (`table_rules::Settings`, probing through
shakmaty-syzygy) gives every row of both `root-scores.tsv` files: the
unit tests of `search` check every row of `root-scores.tsv` and the rows of
`past-the-horizon/root-scores.tsv` to depth 2, and `scripts/check` checks
every row of the latter once, in release
(`the_reference_past_the_horizon_gives_every_staged_root_score_under_the_options`,
ignored otherwise), because walking the 6-piece roots past the horizon at
depth 3 for every mutant pushed a mutation part past its limit. That test
is not wholly apart from fisher's code: the reference scores the horizon,
and stands pat past it, with the crate's own evaluation, so a mutant of
that evaluation changes the scores the reference computes. As staged on
2026-12-03 the evaluation was `search::material`, the material count.
Running the test once rested on the tests that stay per mutant catching
every such mutant (the stopping form on all 655 rows and the form past the
horizon to depth 2, both through `material`, and the crate's own tests of
it, such as the rook capture pinned to cp 500 in
`crates/search/tests/search.rs`), and on the mutation verdict of #239's
head, which the pull request records. The
literal score, variation, `bestmove` and `tbhits` follow the rules of
[`../search/README.md`](../search/README.md#the-sessions), with the count of
remembered scores widened to a position probed at one remaining depth and
not at another.

Since fisher-b2e.4 (#292, `21772ab9`, 2026-12-07) the crate has no
`material`. Its evaluation is `evaluate` in
`crates/search/src/evaluation.rs`, by PeSTO's piece-square tables, and the
reference scores the horizon and stands pat through it. The same tests stay
per mutant. `free_capture_scores_the_material_left_under_the_tables` in
`crates/search/tests/search.rs` pins the rook capture to cp 521. The
verdict of #239's head covered `material`. This README records no mutation
verdict that covers `evaluate`.

The table gives each session as staged on 2026-12-03, for a search that
stops at the horizon and scores there by the material count.

| Session | Root | Options | What it pins |
|---|---|---|---|
| `probe-depth-2` | won-capture | depth 2, limit 4 | Kxe5 leaves 4 pieces, the limit: probed from depth 3, not at depth 2 (cp 300, d4e3, where the default gives cp 19999). |
| `probe-depth-3-fewer-pieces` | won-capture-castling | depth 3, limit 4 | Rxh2 leaves 3 pieces, fewer than the limit: the probe depth does not apply, cp 19999 from depth 2. |
| `probe-depth-2-limit-above` | won-capture | depth 2 | The limit 7 exceeds the largest table: probe depth 0, every record of `won-capture.uci`. |
| `limit-3` | won-capture | limit 3, as `SYZYGYPROBELIMIT` | Kxe5 (4 pieces) is never probed: cp 300 at depth 2. Stops at depth 2 (tbhits is undecided at depth 3). |
| `limit-0` | won-capture | limit 0, sent before the path; then limit 7 | Nothing probed: tbhits 0 at every depth, the Found line still sent, every score that of no path. Then, in the same session, limit 7 without SyzygyPath sent again: the tables stayed loaded, and the same root scores cp 19999 at depth 2 with a positive tbhits. Hash 1 between the two empties the transposition table (D104), so no score the first search remembered can stand for a probe. |
| `limit-0-ranked-root` | random-3:320 | limit 0 | The root is not ranked: cp 100 by material, not D154's cp 20000. |
| `limit-3-ranked-root` | random-4:136 | limit 3 | A 4-piece root is not ranked, and Kxb4 (3 pieces) is probed: cp 19999, not D154's cp 20000. |
| `cursed-capture` | KRBvKR+N, White | defaults | Rxg5 enters a cursed win: cp 1 at depth 2; e3d3 at depth 3. |
| `cursed-capture-rule-off` | the same | rule false | cp 19999, and g7g5 at depth 3. |
| `blessed-capture` | KRBNvKR, Black | defaults | Rxf4 enters a blessed loss: cp -1, chosen. |
| `blessed-capture-rule-off` | the same | rule false | cp -19999 for it, and another move is chosen. |
| `fifty-moves-rule-off` | `uci/draws/fifty-moves.uci`'s | rule false | Every root move to a halfmove clock of 100 still scores 0. |
| `cursed-root` | the published cursed win | defaults | Ranked by DTZ: d2e3, cp 1 (D154). |
| `cursed-root-rule-off` | the same | rule false, as `syzygy50moverule` `FALSE` | d2e3, cp 20000. |
| `cursed-root-wdl-only` | the same, WDL only | defaults | Ranked by WDL: d2e3 at the cursed-win rank, cp 1. |
| `cursed-root-wdl-only-rule-off` | the same | rule false | d2e3, cp 20000. |
| `cursed-root-clock-99` | the same at a halfmove clock of 99 | defaults | Every root move is a draw by rule: every rank 0, cp 0, the move open. |
| `cursed-root-clock-99-rule-off` | the same | rule false | d2e3 ranked 130857 by DTZ: cp 20000. |
| `cursed-root-clock-99-wdl-only` | the same, WDL only | defaults | root_probe needs no DTZ here: every rank 0, cp 0. |
| `cursed-root-clock-99-wdl-only-rule-off` | the same | rule false | root_probe_wdl: every rank 0, cp 0. |
| `blessed-root` | after d2e3 | defaults | f4c4, cp -1. |
| `blessed-root-rule-off` | the same | rule false | f4c4, cp -20000. |

Each session in [`defaults/`](../sessions/options/defaults/) copies
its namesake in [`../sessions/search/`](../sessions/search/).
After the `Found` line it sends `SyzygyProbeDepth 1`, `Syzygy50MoveRule true`
and `SyzygyProbeLimit 7`. Every other record stays unchanged. The comments
give paths relative to `defaults/`.

## Values sent during a search

`during-search.uci` shows the busy rejection for each option, including 0
and 8, which would end fisher when idle. Each `during-search-` session then
shows that the rejected value changed nothing (review of #239). One option
is sent during a search with no table loaded. After `stop` the path is set,
and a search whose result tells the value kept from the one rejected
follows. Each option has its own session, so no option can hide another:

| Session | Sent during the search | The search after stop | Kept | Applied |
|---|---|---|---|---|
| `during-search-limit` | `SyzygyProbeLimit 0` | won-capture, depth 2 | cp 19999, tbhits positive | cp 300, tbhits 0 |
| `during-search-probe-depth` | `SyzygyProbeDepth 2`, with limit 4 set before | won-capture, depth 2 | cp 19999 | cp 300 |
| `during-search-rule` | `Syzygy50MoveRule false` | cursed-capture, depth 2 | cp 1 | cp 19999 |

`options.py` writes nothing when the two searches would give the same records.

The scores in this table are those staged on 2026-12-03 in `uci/`, for a
search that stops at the horizon and scores there by the material count.
For `during-search-limit` and `during-search-probe-depth` the comments of
that set gave the applied value cp 400 at depth 1 and cp 300 at depth 2.
A second set was staged the same day in `past-the-horizon/uci/`, for a
search that looks past the horizon. Its comments gave cp 300 at depth 1 and
cp 400 at depth 2.

The [active sessions](../sessions/options/) succeed the second set,
restaged under PeSTO's piece-square tables (fisher-b2e.3, active since
`21772ab9`). Their comments give cp 314 at depth 1 and cp 398 at depth 2.
The kept score of those two sessions is cp 19999 in all three. In
`during-search-rule` both sets of 2026-12-03 kept cp 1 at depth 2, the
active session keeps cp 33, and the applied score is cp 19999 in all
three.

## What the checks were seen to do

On 2026-12-03, at the revision this staging is based on (`32430ac`, which
ignores an undeclared option), every staged search session was played with
the transcript runner as it is in this change:

- Pass, as they must, because their records hold for the defaults:
  `cursed-capture`, `blessed-capture`, `cursed-root`, `blessed-root`,
  `cursed-root-wdl-only`, `cursed-root-clock-99`,
  `cursed-root-clock-99-wdl-only`, `fifty-moves-rule-off`,
  `probe-depth-2-limit-above`, `probe-depth-3-fewer-pieces`, and the six of
  `uci/defaults/`. So the committed pair, the D154 scores of a cursed-win
  root and both references agree with fisher's search as it is.
- `cursed-root-clock-99-wdl-only-rule-off` passes too: today's fisher
  ignores the option and gives cp 0 with the rule, which root_probe_wdl
  also gives without it. Its namesake with DTZ fails.
- Fail at the first record an option decides: `probe-depth-2`, `limit-3`
  and `limit-0` at depth 2 (cp 19999 where cp 300 is staged);
  `limit-0-ranked-root` and `limit-3-ranked-root` at depth 1 (cp 20000, the
  root ranked); `cursed-capture-rule-off` at depth 2 (cp 1 for cp 19999);
  `blessed-capture-rule-off` at depth 2 (cp -1 for cp -600);
  `cursed-root-rule-off`, `cursed-root-wdl-only-rule-off` and
  `blessed-root-rule-off` at depth 1 (cp 1 and cp -1 for cp 20000 and
  cp -20000); `cursed-root-clock-99-rule-off` at depth 1 (cp 0 for cp
  20000).
- The handshake, the four during-search sessions and the bad-value sessions
  fail (no lines, no rejection, no exit); `accepted-values.uci` passes, as
  an ignored option gives no response either.
- The searches after the first one were also played on their own, with
  today's fisher: `limit-0` without its limit and with the default first
  search, and each `during-search-` session without the rejection. All
  four pass: today's fisher gives what the value kept gives, after `Hash 1`
  and after `stop`.

The runner's replay was seen to fail on two broken copies of its root
ranking: one draw check for both of Stockfish's paths, which
`crates/search/src/syzygy/root_tablebase.rs` has today (`probe_moves`), and
the rule's draw check in the WDL path
(`the_fifty_move_rule_option_decides_each_root_probe_as_stockfish_does`).

`probe-depth-3-fewer-pieces` fails instead on a reference that applies the
probe depth to every piece count; the tests of `search` show that and four
other broken copies failing (`tests::syzygy::options`).

The sessions and the replay read the D154 score, not the rank (second
review of #239). A ranking that gives every rule-off move shown as a win the
full win rank, 262144, keeps every score, so it changes no record of the ten
ranked sessions. `tests::syzygy::options::ranks` reads the ranks of
`root-moves.tsv` instead. Stockfish's `rank_root_moves`, written again on
shakmaty-syzygy, gives all 70 root moves of the three ranked roots in all
four cases. Today's `rank_moves` gives the two cases with the rule. The
262144 copy fails with d2e3 of `cursed-root` (130956 with DTZ, 262043
without). With `staged.rs` declared, today's search fails the first case
without the rule (score 1 for 20000). The reference standing in for the
search passes, and the 262144 copy standing in fails.

## Activation

These were the steps for the original implementation (fisher-a2q.10 to
fisher-a2q.12). The sessions have since moved into place.

1. **Sessions.** `git mv` every `.uci` of `uci/` (and `uci/defaults/`) to
   `verification/expectations/syzygy/sessions/options/`, except `handshake.uci`, which
   replaces `verification/expectations/multipv/sessions/handshake.uci`, and
   `option-line-after-value.uci`, which replaces
   `verification/expectations/pondering/sessions/option-line-after-value.uci`. If fisher-esh.5
   has landed, first move each file of `past-the-horizon/uci/` over its
   namesake. Fix the relative paths in their comments. Register each one in
   `register_transcripts!` of `crates/fisher/tests/transcripts.rs` as
   `syzygy/sessions/options/<name>`:
   - under `play_colon_separated_transcript` the 15 sessions whose
     `SyzygyPath` names two directories with a literal `:`, which Windows
     reads as `;`: every `blessed-*`, `cursed-*` and `during-search-rule`;
   - under `play_transcript` every other session;
   - each session of `defaults/` under `compare_responses` with its active
     namesake (for example `"syzygy/sessions/search/won-capture" and
     "syzygy/sessions/options/defaults/won-capture"`), so that the explicit defaults
     change no node count either.

   The sessions ending in `-wdl-only` need
   `verification/fixtures/syzygy/cursed-win-wdl/`, which this layer commits.
2. **Checker.** Set `SYZYGY_OPTIONS_DECLARED` to `true` in
   `crates/uci/tests/support/session_rules.rs` in the commit that declares
   the options. `the_real_reply_to_uci_agrees_with_the_session_checker`
   fails with it on fisher today, and `the_syzygy_options_follow_syzygy_path`
   then runs the staged verdicts.
3. **The literal handshake.** `answers_the_handshake_and_quits_before_a_later_command`
   in `crates/uci/tests/session.rs`, which spells out the reply to `uci`, gains D155's three lines, as fisher-a2q.7
   did for `SyzygyPath`.
4. **The search.** Compare the exported search, given the options through
   D157's struct, with every row of `root-scores.tsv` (with a table of no
   entries) and the robust ones (with a table that remembers), as
   `the_search_gives_every_staged_score_under_the_default_options` in
   `crates/search/src/tests/syzygy/options.rs` does today for the defaults;
   its parser gives each row's directories and `Settings`.
5. **The ranks.** In `crates/search/src/tests/syzygy/options/ranks.rs`,
   write the body of `search_under` (the search's root ranking with
   `case.rule50` through D157's struct) and declare
   `#[path = "staged.rs"] mod staged;`. Its test then compares every rank
   (`Rank::order`) and D154 score of `root-moves.tsv` in all four cases. The
   D154 scores alone do not tell a wrong rank: a ranking that gives a
   rule-off win the full win rank, 262144, leaves every session's records
   and the replay unchanged, and fails this check
   (`a_ranking_that_gives_a_rule_off_win_the_full_win_rank_fails`).
6. **The root ranking.** `probe_moves` in
   `crates/search/src/syzygy/root_tablebase.rs` uses one draw check for
   both of Stockfish's paths. root_probe takes a root move to a halfmove
   clock of 100 as a draw only with the rule; root_probe_wdl takes it as a
   draw either way (The rules, above). `cursed-root-clock-99-rule-off.uci`
   fails until that is split.
7. **Glossary.** **Cursed win** and **Blessed loss** say "The search scores
   it as a draw a little better (worse) than 0"; with `Syzygy50MoveRule`
   false that no longer holds. The wording is the owner's to read.

The runner's replay already reads the three options a session sends
(`principal_variation::TableOptions`) and applies D159; nothing there waits.

## Producing the files again

### Active sessions

Of the 46 sessions in [`../sessions/options/`](../sessions/options/),
`options.py active-sessions OUTPUT` reproduces 31 byte for byte, including
comments and relative paths.

- **25 sessions** cover the 22 searches above and the three
  `during-search-*` cases. The script uses [`../search/reference.py`](../search/reference.py)
  and the committed Syzygy tables, applying the changes for search past the
  horizon and then for PeSTO's piece-square tables. All 15 sessions with
  a colon in `SyzygyPath` belong to these 25.
- **Six sessions in `defaults/`** come from the sessions with a path in
  [`../sessions/search/`](../sessions/search/).

The other 15 are hand-written (`accepted-values`, `during-search` and the
13 bad values). The two hand-written exceptions in [Activation](#activation)
live outside the 46, in [`multipv/handshake.uci`](../../multipv/sessions/handshake.uci)
and [`pondering/option-line-after-value.uci`](../../pondering/sessions/option-line-after-value.uci).

Run from this directory with the `chess==1.11.2` virtual environment in
[`../README.md`](../README.md#producing-the-files-again). Use a new or empty
output directory outside the checkout. Only the comparison reads the
active option sessions. It sets aside the hand-written files in a temporary
copy so that `diff` checks both the file list and every byte under each
relative path, including `defaults/`.

```sh
(
  set -e
  tmp=$(mktemp -d)
  /tmp/syzygy-venv/bin/python -IB options.py active-sessions "$tmp/generated"
  cp -R ../sessions/options "$tmp/expected"
  cd "$tmp/expected" || exit 1
  mv accepted-values.uci during-search.uci \
    limit-above-maximum.uci limit-empty-value.uci limit-negative.uci limit-two-values.uci \
    probe-depth-above-maximum.uci probe-depth-fraction.uci probe-depth-lowercase-name.uci \
    probe-depth-no-value.uci probe-depth-not-a-number.uci probe-depth-zero.uci \
    rule-no-value.uci rule-not-a-word.uci rule-number.uci ..
  diff -r . ../generated
)
```

Expect `31 active generated sessions` and no output from `diff`.

### Historical staging commands

These commands write into the staging tree. The paths in the session
comments are relative to the staging directories before activation.
Run them only in a disposable copy of `verification/expectations/` and `verification/fixtures/`: the
two `sessions` calls replace four committed files, `root-scores.tsv` and
`reference.txt` here and under `past-the-horizon/`.

From this directory, with the virtual environment and the shakmaty-syzygy
probe of [`../README.md`](../README.md#producing-the-files-again):

```sh
/tmp/syzygy-venv/bin/python -I options.py positions /tmp/syzygy-probe/release/shakmaty-probe
/tmp/syzygy-venv/bin/python -I options.py --evaluation=tables sessions
/tmp/syzygy-venv/bin/python -I options.py --evaluation=tables sessions --past-the-horizon
```

With `--evaluation=tables` the two `sessions` calls reproduce those four
files byte for byte. Run `sessions` before `sessions --past-the-horizon`,
which reads the sessions and the `reference.txt` that `sessions` wrote and
refuses another evaluation. Without the switch both use
`--evaluation=material`, the material count of the 2026-12-03 staging:
they write the cp 300 and cp 400 above, and the four files differ from the
committed ones.

Such a run writes those four files byte for byte as #239 staged them on
2026-12-03 (`ee1619ce`). It does not write that whole staging again, as a
run on 2026-12-15 at `9d67d99a` showed. Its 35 search sessions keep the
records of 2026-12-03, 25 of them with different comment lines. The six
sessions of `uci/defaults/` are copies of the active sessions in
[`../sessions/search/`](../sessions/search/), which have held
scores by PeSTO's tables since `21772ab9`. Five of the six differ in
records from those staged at `ee1619ce`, and `won-capture-castling` does
not. The three sessions of `past-the-horizon/uci/defaults/` are not
written at all, because activation moved the directory they were copied
from.

`sessions` takes about a second and `--past-the-horizon` about seven, and
both need only python-chess. The hand-written sessions (the handshake,
`accepted-values`, `during-search` and the bad values) are not written by
the script. Each command checks what it writes and writes nothing when a
check fails. If a staged value looks wrong, the implementer stops and says
why. Nobody edits these files to make a test pass.

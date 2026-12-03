# Expected values for the other Syzygy options

Staged on 2026-12-03 for fisher-a2q.10 (`SyzygyProbeDepth`), fisher-a2q.11
(`Syzygy50MoveRule`) and fisher-a2q.12 (`SyzygyProbeLimit`), under
fisher-r6y D155 to D159, by an author who implements none of them (D159).
No test plays the sessions here until those tickets move them as
[Activation](#activation) says. Nothing here comes from fisher's output.

| File | What it holds |
|---|---|
| [`options.py`](options.py) | The script that wrote every other file here but this README and the hand-written sessions. |
| [`positions.tsv`](positions.tsv) | The four chosen roots that use the committed KRBvKR pair, with both witnesses' results. |
| [`root-moves.tsv`](root-moves.tsv) | Every root move of those roots: the result after it from both witnesses, and for the two roots the tables hold, its rank and D154 score with and without the fifty-move rule. |
| [`root-scores.tsv`](root-scores.tsv) | Every root move's exact score at every depth of the 12 search sessions outside a ranked root, from `../search/reference.py` with the options: 535 root moves. |
| [`reference.txt`](reference.txt) | `options.py`'s readable account of every session: options in use, probes, tbhits and each root move's score, with the interval a remembered score could give. |
| [`uci/`](uci/) | The sessions: the handshake, accepted values, values during a search, 13 bad values, 16 searches, and in `uci/defaults/` the six searches with tables with the defaults sent. |
| [`past-the-horizon/`](past-the-horizon/) | The successors of every session that changes once the search looks past the horizon (fisher-esh.5), with their `root-scores.tsv` and `reference.txt`. |

The tables are the committed 3 and 4 piece set and, for the cursed win and
the blessed loss, the 5-piece pair of
[`test-data/syzygy/cursed-win/`](../../../test-data/syzygy/cursed-win/README.md)
(D158), which says why that pair was chosen and how it was checked.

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
| `Syzygy50MoveRule` false at the root | `root_probe` line 1805: the bound for a decisive `tbScore` is 1, so every rank above 0 shows a win and every rank below 0 a loss. The ranks themselves do not read the option. `root_probe_wdl` line 1896: a cursed win and a blessed loss take a win's and a loss's value. | D154's scores follow: cp 20000 and cp -20000 where the rule gives 1 and -1. The order of the root moves is unchanged. |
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

- With `Syzygy50MoveRule` false, `root_probe` (line 1819) takes a root move
  to a halfmove clock of 100 as a DTZ probe, not as a draw (`(rule50 &&
  pos.is_draw(1)) || pos.is_repetition(1)`), while `root_probe_wdl` (line
  1884) still takes it as a draw. Both references follow it; no session
  reaches it, because a root inside the tables at a halfmove clock of 99
  is needed. The pull request asks the owner about it.
- The ranks of the root moves do not change with the option, only the
  scores shown. "At the root they rank as wins and losses" (D159) is read as
  Stockfish has it: the cursed-win root move keeps its rank, below every
  win that converts in time, and is reported with a win's score.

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
`accepted-values.uci` sends every bound and both words in two cases.

## The search sessions

Each is plain minimax with the draws by rule and the tables, under the
options, from `../search/reference.py` (which gained the options on
2026-12-03 and still writes every file of `../search/` and
`../../past-the-horizon/syzygy/` byte for byte with the defaults). The
reference in the tests of `search` (`table_rules::Settings`, probing through
shakmaty-syzygy) gives every row of both `root-scores.tsv` files. The
literal score, variation, `bestmove` and `tbhits` follow the rules of
[`../search/README.md`](../search/README.md#the-sessions), with the count of
remembered scores widened to a position probed at one remaining depth and
not at another.

| Session | Root | Options | What it pins |
|---|---|---|---|
| `probe-depth-2` | won-capture | depth 2, limit 4 | Kxe5 leaves 4 pieces, the limit: probed from depth 3, not at depth 2 (cp 300, d4e3, where the default gives cp 19999). |
| `probe-depth-3-fewer-pieces` | won-capture-castling | depth 3, limit 4 | Rxh2 leaves 3 pieces, fewer than the limit: the probe depth does not apply, cp 19999 from depth 2. |
| `probe-depth-2-limit-above` | won-capture | depth 2 | The limit 7 exceeds the largest table: probe depth 0, every record of `won-capture.uci`. |
| `limit-3` | won-capture | limit 3 | Kxe5 (4 pieces) is never probed: cp 300, d4e3 at depth 2. Stops at depth 2 (tbhits is undecided at depth 3). |
| `limit-0` | won-capture | limit 0, sent before the path | Nothing probed: tbhits 0 at every depth, the Found line still sent, every score that of no path. |
| `limit-0-ranked-root` | random-3:320 | limit 0 | The root is not ranked: cp 100 by material, not D154's cp 20000. |
| `limit-3-ranked-root` | random-4:136 | limit 3 | A 4-piece root is not ranked, and Kxb4 (3 pieces) is probed: cp 19999, not D154's cp 20000. |
| `cursed-capture` | KRBvKR+N, White | defaults | Rxg5 enters a cursed win: cp 1 at depth 2; e3d3 at depth 3. |
| `cursed-capture-rule-off` | the same | rule false | cp 19999, and g7g5 at depth 3. |
| `blessed-capture` | KRBNvKR, Black | defaults | Rxf4 enters a blessed loss: cp -1, chosen. |
| `blessed-capture-rule-off` | the same | rule false | cp -19999 for it, and another move is chosen. |
| `fifty-moves-rule-off` | `uci/draws/fifty-moves.uci`'s | rule false | Every root move to a halfmove clock of 100 still scores 0. |
| `cursed-root` | the published cursed win | defaults | Ranked by DTZ: d2e3, cp 1 (D154). |
| `cursed-root-rule-off` | the same | rule false | d2e3, cp 20000. |
| `blessed-root` | after d2e3 | defaults | f4c4, cp -1. |
| `blessed-root-rule-off` | the same | rule false | f4c4, cp -20000. |

`uci/defaults/` holds each of the six active sessions of
[`../../uci/syzygy/search/`](../../uci/syzygy/search/) with a path, with
`SyzygyProbeDepth 1`, `Syzygy50MoveRule true` and `SyzygyProbeLimit 7` sent
after the path and every other record unchanged; `past-the-horizon/uci/defaults/`
does the same for the three successors of
[`../../past-the-horizon/syzygy/uci/`](../../past-the-horizon/syzygy/uci/).
Below their own header, the comments are those of the session copied, so
the paths in them are relative to where it lies.

## What the checks were seen to do

On 2026-12-03, at the revision this staging is based on (`32430ac`, which
ignores an undeclared option), every staged search session was played with
the transcript runner as it is in this change:

- Pass, as they must, because their records hold for the defaults:
  `cursed-capture`, `blessed-capture`, `cursed-root`, `blessed-root`,
  `fifty-moves-rule-off`, `probe-depth-2-limit-above`,
  `probe-depth-3-fewer-pieces`, and the six of `uci/defaults/`. So the
  committed pair, the D154 scores of a cursed-win root and both references
  agree with fisher's search as it is.
- Fail at the first record an option decides: `probe-depth-2`, `limit-3`
  and `limit-0` at depth 2 (cp 19999 where cp 300 is staged);
  `limit-0-ranked-root` and `limit-3-ranked-root` at depth 1 (cp 20000, the
  root ranked); `cursed-capture-rule-off` at depth 2 (cp 1 for cp 19999);
  `blessed-capture-rule-off` at depth 2 (cp -1 for cp -600);
  `cursed-root-rule-off` and `blessed-root-rule-off` at depth 1 (cp 1 and
  cp -1 for cp 20000 and cp -20000).
- The handshake, during-search and bad-value sessions fail (no lines, no
  rejection, no exit); `accepted-values.uci` passes, as an ignored option
  gives no response either.

`probe-depth-3-fewer-pieces` fails instead on a reference that applies the
probe depth to every piece count; the tests of `search` show that and four
other broken copies failing (`tests::syzygy::options`).

## Activation

For the implementation layer of the stack (fisher-a2q.10 to fisher-a2q.12):

1. **Sessions.** `git mv` every `.uci` of `uci/` (and `uci/defaults/`) to
   `expectations/uci/syzygy/options/`, except `handshake.uci`, which
   replaces `expectations/uci/multipv/handshake.uci`, and
   `option-line-after-value.uci`, which replaces
   `expectations/uci/pondering/option-line-after-value.uci`. If fisher-esh.5
   has landed, first move each file of `past-the-horizon/uci/` over its
   namesake. Fix the relative paths in their comments. Register each one in
   `register_transcripts!` of `crates/fisher/tests/transcripts.rs` as
   `syzygy/options/<name>` under `play_transcript`, and each session of
   `defaults/` under `compare_responses` with its active namesake (for
   example `"syzygy/search/won-capture" and
   "syzygy/options/defaults/won-capture"`), so that the explicit defaults
   change no node count either.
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
5. **Glossary.** **Cursed win** and **Blessed loss** say "The search scores
   it as a draw a little better (worse) than 0"; with `Syzygy50MoveRule`
   false that no longer holds. The wording is the owner's to read.

The runner's replay already reads the three options a session sends
(`principal_variation::TableOptions`) and applies D159; nothing there waits.

## Producing the files again

From this directory, with the virtual environment and the shakmaty-syzygy
probe of [`../README.md`](../README.md#producing-the-files-again):

```sh
/tmp/syzygy-venv/bin/python -I options.py positions /tmp/syzygy-probe/release/shakmaty-probe
/tmp/syzygy-venv/bin/python -I options.py sessions
/tmp/syzygy-venv/bin/python -I options.py sessions --past-the-horizon
```

`sessions` takes about a second and `--past-the-horizon` about seven, and
both need only python-chess. The hand-written sessions (the handshake,
`accepted-values`, `during-search` and the bad values) are not written by
the script. Each command checks what it writes and writes nothing when a
check fails. If a staged value looks wrong, the implementer stops and says
why. Nobody edits these files to make a test pass.

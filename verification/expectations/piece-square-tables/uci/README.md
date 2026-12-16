# Successors under the piece-square tables

Staged by fisher-b2e.3 on 2026-12-05, by an author who implements none of
fisher-b2e.4 (fisher-r6y D162, D163, D168). Each session here is the
successor of its namesake in [`../../uci/sessions/`](../../uci/sessions/): fisher-b2e.4 moves
it over that file in the change that makes the search evaluate by PeSTO's
tables. No test reads these files until then. None of their values came from
fisher.

## How they were made

[`../restage.py`](../restage.py) `--evaluation=tables --write` wrote every
record of these sessions from their namesakes, under the rules in
[Restaging sessions](../README.md#restaging-sessions-fisher-b2e3). It
accepted each of them in full. `draws/fifty-moves.uci` is the exception:
its header says `../../draws/draws.py sessions` writes it, so it is that
script's output under `--evaluation=tables`. `draws.py` uses reference.py
without cutoffs, and `restage.py` gives the same score on every record of
that file. `draws.py` also makes literal the variations of c1c2 at depths 2
and 3, which are now the only ones that reach its score. `restage.py` keeps
an allowance as it is, so it would have left them `{pv}`.

Run on the files here, `restage.py --evaluation=tables` changes no record:
every successor is its own fixed point. Each file starts with a note naming
this README, and a paragraph with the values that changed. The older
comments below the note are kept; any score they quote was counted by
material.

## A new search in `startpos-depth-2.uci`

Under the tables the moves of the blocked pawns `4k3/8/8/p7/P7/8/8/4K3 w` no
longer all score cp 0. A reply after the first root move then need not cut
off at once, so their depth-2 total of 19 depends on the order of the
replies (requirement 3 of the fisher-b2e.2 comments) and reads `{nodes}`.
Their depth-1 total, 5, stays.

The session gains a root with one legal move to keep an exact depth-2 total:
`7k/5K2/8/8/8/3R2P1/8/8 b - - 0 1`. A seeded search over small positions
found it, and the restager's own checks confirmed it.

- Black's only move is h8h7.
- No position within three plies has a capture, a promotion or a check.
- Depth 1 plays 1 node. Depth 2 plays the root move and all 18 replies,
  since the root bounds none of them: 20 nodes since the `go`, whatever the
  evaluation.
- `reference.py --past-the-horizon --evaluation=tables` gives cp -651 and
  cp -671, with the one variation h8h7 d3d8, so the ponder move is d3d8.
- Today's search reports 1 and 20 nodes there, and cp -600 (material).

## Sessions restaged from positions settled by hand

`../restage.py` refuses 15 sessions of `pondering/` (`go ponder`, `go infinite`,
`go nodes`, `ponderhit`, rejected commands, option spellings). For them
[`../plan.tsv`](../plan.tsv) gives, for each search, the lines of its records,
its position, its MultiPV and the depths its bestmove may come from, each
with the reason. `restage.py --plan` derives every value from there, the same
way as for an accepted session, and refuses a session that leaves a literal
outside every row. A bestmove judged at "any" depth (a clock or an infinite
search, whose last finished depth is not known) is literal only at a root
with one legal move, h8g8 here. Scored by material, the plan reproduces all
16 sessions as committed. `no-ponder-move.uci` changes nothing under the
tables (`mate 1` stands), and `terminal.uci` holds no value the evaluation
sets, so neither has a successor.

In those 15 sessions only scores change, 69 of them, at the promotion
position, h8g8, the starting position, and after 1.e4 e5 and 1.e4 c5. In
`limit-held.uci`, `go ponder nodes 10` still finishes depth 1 alone: its
10 legal moves leave no capture, promotion or check at the horizon (D145), so
depth 1 enters exactly 10 nodes whatever the evaluation, and depth 2 cannot
start.

## The other sessions restaged from positions settled by hand

[`../plan.tsv`](../plan.tsv) also covers the 28 sessions of `../../uci/sessions/`
outside `pondering/` and `syzygy/` that `restage.py` refuses and whose
records hold a value the evaluation sets: `castling-letters/kingside-h` and
`-kk` (castling letters), `fen-boards/` (rejected FENs),
`fen-pilot/` (FENs of two to seven fields, moves in uppercase),
`go-depth`, `go-nodes`, `go-infinite`, `go-movetime`,
`go-parameters`, `go-black-clock-exhausted`, `halfmove-clock`,
`hash/`, `multipv/option-values`, `setoption-during-search` and
`settings`, `rejected-position`, `rejected-position-opposite-check`,
`selective-depth`, `setoption-name/` and `stop-position-go`. Each row says
which position a search starts from and why: the position a rejected command
kept, the defaults of a short FEN, the case of a move, the word a setoption
consumed. Scored by material the plan reproduces all 28 as committed, except
the blocked pawns' depth-2 total of 19 in `go-nodes.uci` and
`selective-depth.uci`, which holds by material alone (requirement 3).
`go-black-clock-exhausted.uci` and `go-movetime.uci` change nothing under
the tables: their only literals are the bestmove of a root with one legal
move. The other terminal sessions (`go-clock-terminal`,
`go-infinite-terminal`, `quit-while-held`, `end-of-input-while-held`,
`position-fen-four-fields` and `-five-fields`,
`whitespace/no-break-space-in-fen`) hold no value the evaluation sets.

Where the material count cannot tell two positions apart, the material check
cannot either. In `go-infinite.uci` and `go-parameters.uci` the kept
position `7k/8/5K1Q/8/8/8/8/8 b` and its replacement
`7k/8/5K2/6Q1/8/8/8/8 b` both score cp -900, but cp -1022 and cp -1049 under
the tables. Their rows follow the sessions' own comments: `go-infinite.uci`
keeps the original position until the `position` of its line 90, and
requirement 2 of the fisher-b2e.2 comments names its lines 73 and 83 as
cp -1022. `go-parameters.uci` applies the position behind `\xff unknown` at
line 125 (the bestmove h8h7 at line 135 shows it), and the setoption of an
undeclared option at line 137 consumes the rest of its line.

Each terminal record (a depth-0 score and `bestmove 0000`) sits in a row
that establishes its checkmate or stalemate, as plan mode now requires
(second review of #276). The rows added for that are in
`castling-letters/kingside-h` and `-kk`, two in `go-depth`, one in
`go-nodes`, and two in `pondering/no-ponder-move` (layer 3). With only its
line 79 changed from `mate 0` to `cp 0`, `go-depth.uci` is written back with
`mate 0`, and refused when that row is missing: `test-restage.py` holds both.
With only its line 80 changed from `bestmove 0000` to `bestmove a1a2`, or to
`bestmove 0000 ponder e2e4`, it is refused under the whole plan, since a root
with no legal move answers `bestmove 0000` alone (third review of #276).

Four rule-level points:

- **Node limits.** A `go nodes` row is kept only where the limit decides
  whether a depth finishes whatever the evaluation. That holds at the
  starting position's 20 and 21, because depth 1 enters its 20 legal moves
  with no capture, promotion or check at its horizon. It holds at the forced
  position's 3276, the count without cutoffs through depth 5. It holds at
  the 10 of the promotion position. It does not hold at the blocked pawns'
  19, which needs every reply after the first root move to cut off at once.
  So `go-nodes.uci`'s boundary moves to `7k/5K2/8/8/8/3R2P1/8/8 b` (see
  `startpos-depth-2.uci` above), at 19 and 20 nodes. Today's search stops
  after depth 1 at 19 and finishes depth 2 with 20 nodes at 20. The block was
  written by hand. [`../plan-successors.tsv`](../plan-successors.tsv) holds
  rows for the successor's own lines, and with them `restage.py
  --evaluation=tables --plan=../plan-successors.tsv --sessions=. go-nodes.uci`
  changes no record of it, `--self-test` included. In both files the `go
  infinite nodes 1` search judges its bestmove at depth 1: one node, h8g8
  alone, finishes depth 1 and leaves none for depth 2 (values review of #276).
- **Seldepth.** In plan mode a literal seldepth stays only where the horizon
  is quiet and every leaf of the tree lies at that ply. Then no order of
  moves changes the deepest ply. That holds for all four literals of
  `selective-depth.uci`: the starting position at depth 1; kings alone at
  depth 3, where every move reaches insufficient material at ply 1; and the
  blocked pawns at depths 1 and 2.
- **`derive.py`.** The script in `../../fen-pilot/README.md` scores depth 1
  without looking past the horizon (it predates D141). Under the tables it
  agrees with these records at 21 of the 27 searches of the two `fen-pilot/`
  sessions. It differs at the six where a check or a capture follows a root
  move:
  - the four searches of `4k2r/8/8/8/8/8/8/4K2R` with White or Black to move,
    the kingside right, and the position kept after a rejected command (517
    against 483);
  - the same after e1g1 (15 against 9);
  - 1.e4 d5 (95 against 30).

  `reference.py` without the switch gives `derive.py`'s values, and with
  `--past-the-horizon` it gives these records. That was checked for the
  rook position and e1g1. 1.e4 d5 is too large for `reference.py` past the
  horizon (D152): its walk did not finish in ten minutes, even with the
  memory of `../../past-the-horizon/sessions.py`. Its values come from
  `restage.py`, as fisher-esh.3 took such positions from the form with
  cutoffs. The independent values review of #276 found the same values with a
  search of its own on shakmaty. (Corrected after that review: an earlier
  version of this paragraph said 24 agreed and 3 differed.) Scored by material, `restage.py`
  reproduces every literal of the large positions it reads (both
  `draws/opening-4-*` sessions, `position-moves.uci`, the starting position
  to depth 4).

`restage.py --self-test` agrees with `reference.py` under both evaluations
at every search of the 27 other sessions of this part.
`move-letter-case.uci` did not finish, for the position above.
- **Positions settled by the castling letters.** In `kingside-h` and
  `kingside-kk`, `H` and `KK` grant the kingside right (owner decision on
  fisher-4h7), so the search starts from `kingside-k.uci`'s position.

## The Syzygy sessions

The 34 successors under `syzygy/` come from the two generators of those
sessions, with the switch of fisher-b2e.2, and four by hand:

- **`syzygy/search/` (11).** `../../syzygy/search/search.py sessions
  --evaluation=tables`, then `sessions --past-the-horizon --evaluation=tables`,
  each with `verification/fixtures/syzygy`, as the committed ones were made. Its D137
  check expected c6c5 at cp 100, a material count; it now expects the value
  of the evaluation in use: cp 100 by material, cp 65 under the tables. That
  value comes from `../../searchmoves/reference.py` at depth 2 with
  `--evaluation=tables`, with and without `--past-the-horizon` (no capture or
  check is in reach, so both agree). Its four paragraphs that quote a
  material count have tables versions (`TABLES_HEADERS`). The comments are
  as the generator writes them, which is how fisher-esh.5 moved the committed
  ones. `won-capture-castling.uci` keeps every record, so it has no
  successor. On the six no-path sessions the restager, a search with
  cutoffs, gives the same 337 scores as `search.py`'s search without
  cutoffs, and the same variation wherever both write one literally.
- **`syzygy/options/` (14 and 5 defaults).** `../../syzygy/options/options.py
  sessions [--past-the-horizon] --evaluation=tables`.
  - Its stop under the tables is lifted. The defaults sessions now copy the
    search successors above where one exists, and the active session
    otherwise. A run past the horizon checks that the ordinary run it
    compares against used the same evaluation; `reference.txt` says
    `# Evaluation: tables` on its first line, and nothing is added under
    material.
  - Each successor is the committed session with the tables run's records
    in place of its own, a fisher-b2e.3 preface, and the sentences that
    quoted a material count rewritten. That keeps the comment links the
    committed sessions got when they moved into `uci/`. The builder asserts
    that every successor's records equal the generator's.
- **By hand (4).** `syzygy/during-search.uci`, `syzygy/tbhits.uci`,
  `syzygy/options/accepted-values.uci` and `syzygy/options/during-search.uci`
  search only the starting position at depth 1 (cp 36; nothing within depth
  1 has four pieces or fewer, so nothing is probed and `tbhits 0` stands)
  and `7k/8/5K1Q/8/8/8/8/8 b` at depth 1 (cp -1022). Plan mode refuses a
  `tbhits` record, so their scores were set by hand from `reference.py`.

Scored by material, both generators reproduce every record of the
committed sessions, and the four root-score tables, byte for byte.

**One weaker transcript.** In `syzygy/options/cursed-capture.uci`, g7g5
enters a cursed win (cp 1 from depth 2, D128). Under the tables d7f5 scores
cp 33, so the session's single best line no longer shows the cp 1. The
session still fails if the cursed win is scored as a win, since then g7g5 at
cp 19999 is best. It no longer fails if the cursed win is scored as a draw.
`../syzygy/options/past-the-horizon/root-scores.tsv` keeps g7g5 at cp 1 at
depths 2 and 3, so the tests of `search` still pin it.
`during-search-rule.uci` still tells the kept rule from the rejected one
(cp 33 by d7f5 against cp 19999 by g7g5).

**Which is right under the tables: both, and they agree.** The session
shows only the best line (MultiPV 1). Under the tables that line is d7f5 at
cp 33, above g7g5's cursed win at cp 1, so the session rightly shows no
cp 1. `root-scores.tsv` holds every root move, so it rightly keeps g7g5 at
cp 1 at depths 2 and 3. Neither is stale: both come from the same run of
`options.py --evaluation=tables`. GPT-6.2 Astra's second values review
recomputed both and found them right.

## The root-score tables

Staged at their paths under `../` (that is, under `verification/expectations/` once moved):

| Table | Rows | Changed | Written by |
|---|---|---|---|
| `syzygy/search/root-scores.tsv` | 688 | 598 | `search.py sessions --evaluation=tables` |
| `past-the-horizon/syzygy/root-scores.tsv` | 688 | 594 | `search.py sessions --past-the-horizon --evaluation=tables` |
| `syzygy/options/root-scores.tsv` | 655 | 534 | `options.py sessions --evaluation=tables` |
| `syzygy/options/past-the-horizon/root-scores.tsv` | 655 | 532 | `options.py sessions --past-the-horizon --evaluation=tables` |
| `draws/root-scores.tsv` | 374 | 303 | `draws.py sessions --evaluation=tables` |
| `past-the-horizon/draws-root-scores.tsv` | 374 | 301 | `draws-root-scores.py ../searchmoves - --evaluation=tables` |
| `past-the-horizon/root-scores.tsv` | 42 | 33 | `root-scores.py ../searchmoves --evaluation=tables` |

Each `reference.txt` beside a table is the same run's.
`draws-root-scores.py` scored its two openings (more than eight pieces)
with the Rust reference, which counts material until fisher-b2e.4. Under the
tables it now asks `../restage.py`'s search with cutoffs, with D119 alone,
as the other rows are written. To check that form against the Rust
reference, it was run under material on every row: it gives all 374
committed scores, including the 288 of the openings the Rust reference
wrote. Under the tables every row also holds with D121, as
`the_staged_root_scores_hold_with_the_second_occurrence` will require.

## Test data, and what is not restaged here

- **The tied-move witnesses (D73).** Under the tables none of the three
  positions of `verification/fixtures/tied-root-moves.txt` and
  `../../past-the-horizon/tied-root-moves.txt` ties at depth 2 any more.
  Both files now hold two new positions, found by a seeded search, whose tie
  comes from draws by insufficient material, which no evaluation changes:
  `8/8/4n3/8/1p6/1K6/4k3/8 w` (setting 2) and `8/2b5/3k4/8/6p1/6K1/8/8 w`
  (setting 255).
  - At depth 1 the pawn capture alone scores cp 0.
  - At depth 2 two king moves reach the same draw past the horizon, so three
    moves tie at cp 0, the depth-1 move last in fisher's legal order.
  - Every score is `../../searchmoves/reference.py --past-the-horizon` with
    either evaluation. The legal order is fisher's `Position::legal_moves`,
    printed by a scratch program on `rules`, as the tests play it.
  - The witnesses hold under the material count and the tables alike, so
    they replace the files in place, as fisher-qd7's "values that hold either
    way" did. `the_tied_positions_tie_past_the_horizon`,
    `ties_keep_the_previous_best_then_follow_legal_order_past_the_horizon`
    and `deepening`'s test of the file pass with them today. They also pass
    on a scratch build whose search evaluates by the tables, where the old
    witnesses fail.
- **`verification/fixtures/open-scores.txt`** lists positions where `{score}` may stand
  at depths 1 to 4. It needs no change: the successors keep their
  namesakes' positions, and the one new position
  (`7k/5K2/8/8/8/3R2P1/8/8 b`) carries literal scores. The search's
  comparison with plain minimax there follows the evaluation (D35).
- **`derive.py`** of `../../fen-pilot/README.md` is marked historical there.
  It predates D141, and the plan rows of `../plan.tsv` produce both
  sessions' successors.
- **Not restaged here, with the reason:**
  - **The staged `../../go-mate/` and `../../searchmoves/` sessions.** They
    were never restaged past the horizon (D141): `go-mate/stops-mating.uci`
    still expects cp 900 at depth 1 where today's search sees mate 1, and
    the depths where `go mate` stops change. Restaging them for the tables
    alone would give values for a search that no longer exists.
    fisher-ycgn, filed and assigned to the owner, restages them for both
    before fisher-6fu and fisher-7vo, which it blocks.
  - **The second-occurrence fortress** (`verification/fixtures/second-occurrence-fortress.tsv`,
    D121). Under the tables White's king walks to the centre instead of
    repeating, so the fortress no longer repeats, and its replay rows fail
    (`second-occurrence.py --evaluation=tables`: "ply 1: expected 0, got
    -206"). A replacement must keep a material imbalance that the weaker
    side holds by repetition under both evaluations. A search over blocked
    pawns found positions where D121 changes a score under the tables, but
    none of that kind, so the replacement was built by hand. It is staged
    with the fortress tests in
    [The second-occurrence fortress under the tables](#the-second-occurrence-fortress-under-the-tables),
    below, not by `restage.py`.
  - **Literal values in the tests of `search`, `deepening`, `uci` and fisher's
    runner fixtures.** A scratch build whose search evaluates by the tables
    (not committed; it only finds the tests) fails about 155 of them outside
    the transcripts:
    - node totals and depths at the blocked pawns, in `deepening`'s clock
      and movetime tests;
    - fixed scores in `search.rs`, `several_variations` and `table_positions`;
    - the fortress tests;
    - the runner fixtures that replay material scores.

    Each has a successor ignored until fisher-b2e.4, as fisher-qd7 made for
    the look past the horizon. The fortress tests are below. The others are
    in the README's sections on the successors in the tests of `search` and
    `deepening`, and in `../table-witnesses.md`, `../runner-fixtures.md` and
    `../inline-roots.md`. The [README's activation](../README.md#activation)
    schedules all of them.

## Staged successors in the tests of `search` and `deepening`

Each is ignored until fisher-b2e.4 (`#[ignore = "fisher-b2e.4 activates it:
..."]`, as `tests/evaluation.rs` does). It shares its body with the test it
replaces through a helper, so only the values differ. Run with `--ignored`,
each fails on today's search. On a scratch build whose search evaluates by
the tables (not committed), with the tables above moved over their
namesakes, each passes and the test it replaces fails.

These tests read a root-score table above, but also pin a value of their
own: the message a broken reference gives, or the count of robust rows.
Each broken reference is still caught under the tables; only its own score,
or the staged score it disagrees with, changes. No staged value changes.

| Successor (`search`, `tests::`) | Replaces | Expected under the tables | From |
|---|---|---|---|
| `syzygy::a_reference_that_probes_at_the_horizon_fails_under_the_tables` | `a_reference_that_probes_at_the_horizon_fails` | won-capture, depth 1: d4e5 cp 19999, not cp 373 (was cp 400) | `syzygy/search/root-scores.tsv` |
| `syzygy::a_reference_that_probes_at_any_halfmove_clock_fails_under_the_tables` | `a_reference_that_probes_at_any_halfmove_clock_fails` | won-capture-castling, depth 2: e1e2 cp 19999, not cp 225 (was e1f2, cp 400) | the same |
| `syzygy::a_reference_that_probes_despite_a_castling_right_fails_under_the_tables` | `a_reference_that_probes_despite_a_castling_right_fails` | castling-right-kept, depth 2: b3a2 cp -19999, not cp -258 (was cp -400) | the same |
| `syzygy::a_reference_that_ignores_a_drawn_table_fails_under_the_tables` | `a_reference_that_ignores_a_drawn_table_fails` | won-capture, depth 3: d4d5 cp 117, not cp 0 (was cp 100) | the same |
| `syzygy::options::a_reference_that_applies_the_probe_depth_below_the_limit_fails_under_the_tables` | `a_reference_that_applies_the_probe_depth_below_the_limit_fails` | probe-depth-3-fewer-pieces, depth 2: h1h2 cp 466, not cp 19999 (was cp 500) | `syzygy/options/root-scores.tsv` |
| `syzygy::options::a_reference_that_ignores_the_limit_fails_under_the_tables` | `a_reference_that_ignores_the_limit_fails` | limit-3, depth 2: d4e5 cp 19999, not cp 117 (was cp 100) | the same |
| `syzygy::options::a_reference_that_ignores_the_probe_depth_fails_under_the_tables` | `a_reference_that_ignores_the_probe_depth_fails` | probe-depth-2, depth 2: d4e5 cp 19999, not cp 117 (was cp 100) | the same |
| `syzygy::options::the_search_gives_the_robust_scores_with_remembered_entries_under_the_tables` | `the_search_gives_the_robust_scores_with_remembered_entries` | 647 robust rows (was 648) | `syzygy/options/past-the-horizon/root-scores.tsv`: f2d1 at depth 4 of probe-depth-2-limit-above scores cp 387 and is no longer robust |
| `syzygy::past_the_horizon::the_search_gives_the_317_robust_scores_with_remembered_entries_past_the_horizon_under_the_tables` | `the_search_gives_the_318_robust_scores_with_remembered_entries_past_the_horizon` | 317 robust rows checked (was 318) | `past-the-horizon/syzygy/root-scores.tsv`: f2d1 at depth 4 of won-capture, likewise |
| `draws::a_reference_that_ignores_earlier_positions_fails_the_opening_4_value_under_the_tables` | `a_reference_that_ignores_earlier_positions_fails_the_opening_4_value` | opening-4-moves, depth 1: a2b1 cp 1433, not cp 0 (was cp 1400) | `draws/root-scores.tsv` |
| `draws::staged::a_search_that_puts_the_variations_out_of_order_fails_under_the_tables` | `a_search_that_puts_the_variations_out_of_order_fails` | a2b1 at cp 0 before e8d8 at cp 1376 (was h8h7 at cp 1400); the first variation scores cp 1522 (was cp 1500) | the same |

In every row the broken reference's own score comes from the Rust reference
on the scratch build, and the staged score comes from the Python generator.
On that build the unbroken Rust reference gives every row of the three
tables (`the_reference_gives_every_staged_root_score` and its namesakes in
`options` and `draws` pass). The search with remembered entries meets every
robust row the two count tests read; only the count is pinned.

The three that the values review of #277 named pin a literal of their own,
which no staged table holds:

| Successor | Replaces | Expected under the tables | From |
|---|---|---|---|
| `search` `tests::syzygy::the_replay_follows_d137_below_a_root_in_the_tables_under_the_tables` | `the_replay_follows_d137_below_a_root_in_the_tables` | with DTZ, c6c5 e1e2 at cp 65 (was c6c5 e1d2 at cp 100) | `reference.py --past-the-horizon --evaluation=tables`, depth 2: the one variation |
| `search` `tests::syzygy::with_dtz_random_3_320_scores_c6c5_by_the_tables` | the last assertion of `with_dtz_a_root_in_the_tables_probes_nothing_below_it` | c6c5 cp 65 at depth 2 (was cp 100) | the same, and `search.py`'s D137 check |
| `deepening` `tests::syzygy::a_probe_limit_change_discards_scores_under_the_tables` | `changing_the_probe_limit_discards_scores_from_the_previous_limit` | 19999, 398, 19999 (was 19999, 400, 19999) | the staged successor of `syzygy/options/limit-0.uci` at depth 2 |

The fortress tests are below. The other tests of `search`, `deepening`,
`uci` and fisher that depend on the evaluation are staged in the pages the
[README's activation](../README.md#activation) schedules.

## The second-occurrence fortress under the tables

Under the tables the king-and-pawns fortress of
`verification/fixtures/second-occurrence-fortress.tsv` no longer repeats. White's king
walks to the centre for the endgame king table, so the file's replay rows
fail (`second-occurrence.py --evaluation=tables`: "ply 1: expected 0, got
-206"). Its successor,
[`../verification/fixtures/second-occurrence-fortress.tsv`](../../../fixtures/second-occurrence-fortress.tsv),
replaces the three replay rows with a perpetual check, built by hand:
`6k1/5pp1/8/5P2/8/8/rr6/3Q3K w - - 0 1`.

- **The position.** White has a queen against two rooks; PeSTO's tables
  score it cp -209 for White.
- **The checks.** Qd8+ leaves the king on g8 only h7, since f8 and h8 lie on
  the queen's rank. Qh4+ leaves h7 only g8, since the pawn on f5 covers g6
  and the queen holds the h-file. Neither rook can interpose or take.
- **The repetition.** The position after Qd8+ recurs four plies later.

| Row | Under the tables (D121 / D119 alone) | By material (D121 / D119 alone) |
|---|---|---|
| `fortress`, depth 5, line d1d8 g8h7 d8h4 h7g8 h4d8 | 0 / -142 | 0 / -200 |
| `fortress-with-history`, earlier d1d8 g8h7, depth 4 (the line returns to the root, which does not count) | -169 / -169 | -200 / -200 |
| `fortress-black-to-move`, earlier d1d8, depth 5 | 0 / 169 | 0 / 200 |

`second-occurrence.py --evaluation=tables --fixture=` on the successor
replays every row with the reference without cutoffs and D121 (4.5 minutes).
Its verdict rows are the old file's, which no evaluation changes. Under
material the same check fails at `fortress-with-history` (200, not 169), as
a successor staged for the tables should. The two checks that read the
fixture, `checks_the_staged_second_occurrence` in `search` and in fisher's
transcripts, pass with the successor on a scratch build that searches by the
tables, and fail with it on today's search.

### The fortress tests of `search` and `fisher`

The other 16 fortress tests work with the fortress of
`crates/search/src/tests/draws/second_occurrence.rs`, where only the kings
move. Under the tables White's advanced pawns outweigh Black's bishop, so
White is ahead there and no longer takes the draw. These tests now use a
second kings-only fortress that holds under the tables:
`k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1` (`FORTRESS_UNDER_THE_TABLES`).

- **What is added.** Black has a second bishop on f8 and a pawn on g7,
  blocked by White's pawn on g6. The bishop is shut in by its own pawns on
  e7 and g7, and it covers g7, as the bishop on d8 covers e7.
- **Why it still works.** Only the kings move, nothing can be captured, and
  Black's moves are forced as before. White is behind under the tables:
  cp -78 at the root (`../pesto.py`).
- **What changes.** The kings move as in the old fortress, so every draw
  falls where it fell, and every variation has the same lengths. Only the
  scores of lines that end without a draw change. They follow the kings'
  squares, so they differ by root move.

[`../fortress.py`](../fortress.py) gives every value:
- every root move's score and variation lengths at the eleven chosen roots;
- the errors of each broken draw rule.

It uses `../../searchmoves/reference.py` past the horizon, without cutoffs,
with `../../past-the-horizon/second-occurrence.py`'s D121.
- **On the old fortress, by material,** it gives `CHOSEN`,
  `WITHOUT_THE_SECOND_OCCURRENCE` and `COUNTING_BEFORE_THE_ROOT` exactly as
  they were worked out by hand.
- **On the new one, under the tables:**

| Root | Root moves: score, variation lengths |
|---|---|
| White to move, depth 4 | h1g1 cp -38, h1g2 cp -28, h1h2 cp -35; 4 plies |
| White to move, depths 5 and 6 | every move cp 0; 5 plies |
| Black to move, depth 4 | a8b8 cp 28; 4 plies |
| Black to move, depths 5 and 6 | a8b8 cp 0; 5 plies, or 5 or 6 at depth 6 |
| After two returns, depth 1 | g1f1 cp -77, g1f2 cp -59, g1g2 cp -65, g1h1 cp -100, g1h2 cp -76 |
| After two returns, depth 2 | g1h1 cp 0; g1f1 cp -55, g1f2 cp -38, g1g2 cp -44, g1h2 cp -55 |
| After two returns, depths 3 to 5 | every move cp 0; g1h1 2 plies, the others 3 (3 or 5 at depth 5) |

D119 alone gives these scores:
- at depth 5, h1g1 cp -22, h1g2 cp -19 and h1h2 cp -22, and a8b8 cp 49;
- at depth 6, cp -44, -41 and -44, and a8b8 cp 41.

Successors staged, each ignored until fisher-b2e.4 and sharing a helper
with the test it replaces. All 14 fail on today's search and pass on the
scratch build; the tests they replace fail there:

| Successor (`_under_the_tables`) of | File | Expected under the tables |
|---|---|---|
| `the_reference_gives_the_chosen_scores`, `the_cached_form_agrees_with_the_variations` | `draws/second_occurrence.rs` | `CHOSEN_UNDER_THE_TABLES`, the table above |
| `the_reference_without_the_second_occurrence_fails_only_where_it_matters` | the same | `WITHOUT_THE_SECOND_OCCURRENCE_UNDER_THE_TABLES` (D119 alone, above) |
| `a_reference_that_counts_a_second_occurrence_before_the_root_fails`, `a_reference_that_counts_the_root_as_after_it_fails` | the same | `COUNTING_BEFORE_THE_ROOT_UNDER_THE_TABLES` |
| `the_reference_passes_the_checks_of_the_chosen_roots`, `a_search_without_the_second_occurrence_fails`, `a_search_that_counts_a_second_occurrence_before_the_root_fails`, `a_search_that_scores_the_second_occurrence_only_at_the_horizon_fails` | `draws/second_occurrence/staged.rs` | the same tables, and D121 at the horizon only fails White to move at depth 6 (6 plies, not 5) |
| `the_carried_rankings_take_the_second_occurrence_at_the_fortress` | `past_the_horizon/moved.rs` | every move cp 0; by D119 alone cp -22, -19, -22 |
| `the_table_forms_with_the_second_occurrence_score_the_fortress_draw` | `past_the_horizon/witness.rs` | cp 0; the forms without D121 cp -19 |
| `below_the_root_the_position_entered_counts_for_the_second_occurrence` | `table_positions/with_table.rs` | cp 0 below the root; as the root at depth 4, cp -28 |
| `the_replay_past_the_horizon_ends_a_variation_at_a_second_occurrence` | `crates/search/tests/search.rs` | the draw at ply 5; back at the root, cp -78 |
| `a_second_occurrence_after_the_root_ends_a_variation_with_score_0` | `crates/fisher/tests/transcripts.rs` | the same lines; "ends with evaluation -78"; after g2f1 b8a8 f1g2, cp -44 |

Two hold under either evaluation, so they moved to the new fortress in
place, as the tie witnesses did: `a_search_that_scores_the_second_occurrence_by_material_fails_the_replay`
and `a_variation_that_goes_on_after_the_second_occurrence_fails_the_prefixes`.
On the new fortress the same line draws at ply 5 by material and under the
tables alike.

## Activation

This is step 8 of the [README's activation](../README.md#activation). Step 3
of the README moved every session, table and fixture staged here over its
namesake, and kept this page where it is: every moved session names it by
its path. Then fisher-b2e.4:

1. in `crates/search/src/tests/syzygy.rs`, deletes the last assertion of
   `with_dtz_a_root_in_the_tables_probes_nothing_below_it`, the one on c6c5
   at `random_3_320`, with the `let random_3_320` above it. It removes the
   `#[ignore …]` line of `with_dtz_random_3_320_scores_c6c5_by_the_tables`.
   The test keeps its other assertions;
2. leaves the other successors in the tables of [Staged successors in the
   tests of `search` and `deepening`](#staged-successors-in-the-tests-of-search-and-deepening)
   and [The fortress tests of `search` and `fisher`](#the-fortress-tests-of-search-and-fisher)
   to the rule for a successor, in step 9 of the README. Step 10 deletes
   what only the fortress tests they replace read.

## Every changed value, old and new

Line numbers are those of the namesake in `../../uci/sessions/`. In the sessions
outside `syzygy/` every change is a score, except the node totals that become
`{nodes}` for the reasons above (`startpos-depth-2.uci` line 53, and the
blocked pawns of `go-nodes.uci` and `selective-depth.uci`). No literal
variation, bestmove or ponder move of those sessions changes: where a session
had one, it is still the only one under the tables. The Syzygy sessions,
written afresh by their generators, also change literal variations and
bestmoves. In `syzygy/options/cursed-capture.uci` and
`syzygy/options/during-search-rule.uci`, for example, d7f5 (cp 33) replaces
g7g5 (cp 1) at depths 2 and 3, variation and bestmove alike. Their tables
below list each record.

#### `draws/fifty-moves.uci`

| Line | Change |
|---|---|
| 22 | score cp 1400 → cp 1385 (c1c2, depth 1) |
| 44 | score cp 1400 → cp 1375 (depth 2); pv `{pv}` → c1c2 e5f4 |
| 66 | score cp 1400 → cp 1448 (depth 3); pv `{pv}` → c1c2 e5f4 h1d5 |

#### `castling-letters/kingside-k.uci`

| Line | Change |
|---|---|
| 26 | score cp 500 → cp 522 |

#### `draws/insufficient-material.uci`

| Line | Change |
|---|---|
| 38 | score cp 200 → cp 86 |
| 39 | score cp 200 → cp 77 |
| 40 | score cp 200 → cp 76 |
| 41 | score cp 200 → cp 50 |
| 45 | score cp -100 → cp -240 |
| 46 | score cp -100 → cp -251 |
| 47 | score cp -100 → cp -269 |
| 48 | score cp 200 → cp 14 |
| 49 | score cp 200 → cp 5 |
| 50 | score cp 200 → cp 5 |
| 51 | score cp 200 → cp 0 |
| 54 | score cp 0 → cp -20 |
| 55 | score cp -100 → cp -240 |
| 56 | score cp -100 → cp -251 |
| 57 | score cp -100 → cp -269 |

#### `draws/opening-4-moves.uci`

<details><summary>The records</summary>

| Line | Change |
|---|---|
| 39 | score cp 1400 → cp 1443 |
| 40 | score cp 1400 → cp 1443 |
| 41 | score cp 1400 → cp 1439 |
| 42 | score cp 1400 → cp 1434 |
| 43 | score cp 1400 → cp 1433 |
| 44 | score cp 1400 → cp 1425 |
| 45 | score cp 1400 → cp 1420 |
| 46 | score cp 1400 → cp 1414 |
| 47 | score cp 1400 → cp 1411 |
| 48 | score cp 1400 → cp 1410 |
| 49 | score cp 1400 → cp 1410 |
| 50 | score cp 1400 → cp 1410 |
| 51 | score cp 1400 → cp 1405 |
| 52 | score cp 1400 → cp 1404 |
| 53 | score cp 1400 → cp 1404 |
| 54 | score cp 1400 → cp 1402 |
| 56 | score cp 1400 → cp 1398 |
| 57 | score cp 1400 → cp 1398 |
| 58 | score cp 1400 → cp 1394 |
| 59 | score cp 1400 → cp 1394 |
| 60 | score cp 1400 → cp 1389 |
| 61 | score cp 1400 → cp 1389 |
| 62 | score cp 1400 → cp 1388 |
| 63 | score cp 1400 → cp 1387 |
| 64 | score cp 1400 → cp 1386 |
| 65 | score cp 1400 → cp 1382 |
| 66 | score cp 1400 → cp 1376 |
| 67 | score cp 1300 → cp 1305 |
| 68 | score cp 1300 → cp 1304 |
| 69 | score cp 1300 → cp 1301 |
| 70 | score cp 1300 → cp 1296 |
| 71 | score cp 1300 → cp 1295 |
| 72 | score cp 1300 → cp 1295 |
| 73 | score cp 600 → cp 496 |
| 75 | score cp 1400 → cp 1438 |
| 76 | score cp 1400 → cp 1435 |
| 77 | score cp 1400 → cp 1426 |
| 78 | score cp 1400 → cp 1424 |
| 79 | score cp 1400 → cp 1417 |
| 80 | score cp 1400 → cp 1412 |
| 81 | score cp 1400 → cp 1410 |
| 82 | score cp 1400 → cp 1406 |
| 83 | score cp 1400 → cp 1403 |
| 84 | score cp 1400 → cp 1403 |
| 85 | score cp 1400 → cp 1402 |
| 86 | score cp 1400 → cp 1397 |
| 87 | score cp 1400 → cp 1396 |
| 88 | score cp 1400 → cp 1394 |
| 89 | score cp 1400 → cp 1392 |
| 90 | score cp 1400 → cp 1390 |
| 91 | score cp 1400 → cp 1390 |
| 92 | score cp 1400 → cp 1387 |
| 93 | score cp 1400 → cp 1386 |
| 94 | score cp 1400 → cp 1384 |
| 95 | score cp 1400 → cp 1384 |
| 96 | score cp 1400 → cp 1381 |
| 97 | score cp 1400 → cp 1381 |
| 98 | score cp 1400 → cp 1380 |
| 99 | score cp 1400 → cp 1377 |
| 100 | score cp 1400 → cp 1373 |
| 101 | score cp 1400 → cp 1372 |
| 102 | score cp 1400 → cp 1354 |
| 103 | score cp 1300 → cp 1305 |
| 104 | score cp 1300 → cp 1304 |
| 105 | score cp 1300 → cp 1301 |
| 106 | score cp 1300 → cp 1296 |
| 107 | score cp 1300 → cp 1295 |
| 108 | score cp 1300 → cp 1295 |
| 109 | score cp 600 → cp 496 |
| 111 | score cp 1400 → cp 1476 |
| 112 | score cp 1400 → cp 1458 |
| 113 | score cp 1400 → cp 1451 |
| 114 | score cp 1400 → cp 1444 |
| 115 | score cp 1400 → cp 1442 |
| 116 | score cp 1400 → cp 1438 |
| 117 | score cp 1400 → cp 1432 |
| 118 | score cp 1400 → cp 1428 |
| 119 | score cp 1400 → cp 1426 |
| 120 | score cp 1400 → cp 1426 |
| 121 | score cp 1400 → cp 1419 |
| 122 | score cp 1400 → cp 1413 |
| 123 | score cp 1400 → cp 1410 |
| 124 | score cp 1400 → cp 1409 |
| 125 | score cp 1400 → cp 1407 |
| 126 | score cp 1400 → cp 1401 |
| 127 | score cp 1400 → cp 1401 |
| 128 | score cp 1400 → cp 1398 |
| 129 | score cp 1400 → cp 1397 |
| 130 | score cp 1400 → cp 1395 |
| 131 | score cp 1400 → cp 1393 |
| 132 | score cp 1400 → cp 1393 |
| 133 | score cp 1400 → cp 1388 |
| 134 | score cp 1400 → cp 1388 |
| 135 | score cp 1400 → cp 1388 |
| 136 | score cp 1400 → cp 1385 |
| 137 | score cp 1400 → cp 1380 |
| 138 | score cp 1400 → cp 1376 |
| 139 | score cp 1300 → cp 1345 |
| 140 | score cp 1300 → cp 1342 |
| 141 | score cp 1300 → cp 1337 |
| 142 | score cp 1300 → cp 1337 |
| 143 | score cp 1300 → cp 1336 |
| 144 | score cp 1300 → cp 1330 |
| 145 | score cp 600 → cp 539 |
| 147 | score cp 1400 → cp 1459 |
| 148 | score cp 1400 → cp 1450 |
| 149 | score cp 1400 → cp 1450 |
| 150 | score cp 1400 → cp 1450 |
| 151 | score cp 1400 → cp 1431 |
| 152 | score cp 1400 → cp 1429 |
| 153 | score cp 1400 → cp 1424 |
| 154 | score cp 1400 → cp 1421 |
| 155 | score cp 1400 → cp 1420 |
| 156 | score cp 1400 → cp 1416 |
| 157 | score cp 1400 → cp 1414 |
| 158 | score cp 1400 → cp 1410 |
| 159 | score cp 1400 → cp 1405 |
| 160 | score cp 1400 → cp 1404 |
| 161 | score cp 1400 → cp 1401 |
| 162 | score cp 1400 → cp 1395 |
| 163 | score cp 1400 → cp 1393 |
| 164 | score cp 1400 → cp 1389 |
| 165 | score cp 1400 → cp 1389 |
| 166 | score cp 1400 → cp 1389 |
| 167 | score cp 1400 → cp 1384 |
| 168 | score cp 1400 → cp 1384 |
| 169 | score cp 1400 → cp 1380 |
| 170 | score cp 1400 → cp 1379 |
| 171 | score cp 1400 → cp 1379 |
| 172 | score cp 1400 → cp 1376 |
| 173 | score cp 1400 → cp 1373 |
| 174 | score cp 1400 → cp 1367 |
| 175 | score cp 1300 → cp 1343 |
| 176 | score cp 1300 → cp 1334 |
| 177 | score cp 1300 → cp 1332 |
| 178 | score cp 1300 → cp 1332 |
| 179 | score cp 1300 → cp 1327 |
| 180 | score cp 1300 → cp 1325 |
| 181 | score cp 600 → cp 518 |

</details>

#### `draws/opening-4-fen.uci`

<details><summary>The records</summary>

| Line | Change |
|---|---|
| 42 | score cp 1400 → cp 1443 |
| 43 | score cp 1400 → cp 1443 |
| 44 | score cp 1400 → cp 1439 |
| 45 | score cp 1400 → cp 1434 |
| 46 | score cp 1400 → cp 1433 |
| 47 | score cp 1400 → cp 1425 |
| 48 | score cp 1400 → cp 1420 |
| 49 | score cp 1400 → cp 1414 |
| 50 | score cp 1400 → cp 1411 |
| 51 | score cp 1400 → cp 1410 |
| 52 | score cp 1400 → cp 1410 |
| 53 | score cp 1400 → cp 1410 |
| 54 | score cp 1400 → cp 1405 |
| 55 | score cp 1400 → cp 1404 |
| 56 | score cp 1400 → cp 1404 |
| 57 | score cp 1400 → cp 1402 |
| 59 | score cp 1400 → cp 1398 |
| 60 | score cp 1400 → cp 1398 |
| 61 | score cp 1400 → cp 1394 |
| 62 | score cp 1400 → cp 1394 |
| 63 | score cp 1400 → cp 1389 |
| 64 | score cp 1400 → cp 1389 |
| 65 | score cp 1400 → cp 1388 |
| 66 | score cp 1400 → cp 1387 |
| 67 | score cp 1400 → cp 1386 |
| 68 | score cp 1400 → cp 1382 |
| 69 | score cp 1400 → cp 1376 |
| 70 | score cp 1300 → cp 1321 |
| 71 | score cp 1300 → cp 1305 |
| 72 | score cp 1300 → cp 1304 |
| 73 | score cp 1300 → cp 1301 |
| 74 | score cp 1300 → cp 1296 |
| 75 | score cp 1300 → cp 1295 |
| 76 | score cp 1300 → cp 1295 |
| 77 | score cp 600 → cp 496 |
| 78 | score cp 1400 → cp 1438 |
| 79 | score cp 1400 → cp 1435 |
| 80 | score cp 1400 → cp 1426 |
| 81 | score cp 1400 → cp 1424 |
| 82 | score cp 1400 → cp 1417 |
| 83 | score cp 1400 → cp 1412 |
| 84 | score cp 1400 → cp 1410 |
| 85 | score cp 1400 → cp 1406 |
| 86 | score cp 1400 → cp 1403 |
| 87 | score cp 1400 → cp 1403 |
| 88 | score cp 1400 → cp 1402 |
| 89 | score cp 1400 → cp 1397 |
| 90 | score cp 1400 → cp 1396 |
| 91 | score cp 1400 → cp 1394 |
| 92 | score cp 1400 → cp 1392 |
| 93 | score cp 1400 → cp 1390 |
| 94 | score cp 1400 → cp 1390 |
| 95 | score cp 1400 → cp 1387 |
| 96 | score cp 1400 → cp 1386 |
| 97 | score cp 1400 → cp 1384 |
| 98 | score cp 1400 → cp 1384 |
| 99 | score cp 1400 → cp 1381 |
| 100 | score cp 1400 → cp 1381 |
| 101 | score cp 1400 → cp 1380 |
| 102 | score cp 1400 → cp 1377 |
| 103 | score cp 1400 → cp 1373 |
| 104 | score cp 1400 → cp 1372 |
| 105 | score cp 1400 → cp 1354 |
| 106 | score cp 1300 → cp 1321 |
| 107 | score cp 1300 → cp 1305 |
| 108 | score cp 1300 → cp 1304 |
| 109 | score cp 1300 → cp 1301 |
| 110 | score cp 1300 → cp 1296 |
| 111 | score cp 1300 → cp 1295 |
| 112 | score cp 1300 → cp 1295 |
| 113 | score cp 600 → cp 496 |
| 114 | score cp 1400 → cp 1476 |
| 115 | score cp 1400 → cp 1458 |
| 116 | score cp 1400 → cp 1451 |
| 117 | score cp 1400 → cp 1444 |
| 118 | score cp 1400 → cp 1442 |
| 119 | score cp 1400 → cp 1438 |
| 120 | score cp 1400 → cp 1432 |
| 121 | score cp 1400 → cp 1428 |
| 122 | score cp 1400 → cp 1426 |
| 123 | score cp 1400 → cp 1426 |
| 124 | score cp 1400 → cp 1419 |
| 125 | score cp 1400 → cp 1413 |
| 126 | score cp 1400 → cp 1410 |
| 127 | score cp 1400 → cp 1409 |
| 128 | score cp 1400 → cp 1407 |
| 129 | score cp 1400 → cp 1401 |
| 130 | score cp 1400 → cp 1401 |
| 131 | score cp 1400 → cp 1398 |
| 132 | score cp 1400 → cp 1397 |
| 133 | score cp 1400 → cp 1395 |
| 134 | score cp 1400 → cp 1393 |
| 135 | score cp 1400 → cp 1393 |
| 136 | score cp 1400 → cp 1388 |
| 137 | score cp 1400 → cp 1388 |
| 138 | score cp 1400 → cp 1388 |
| 139 | score cp 1400 → cp 1385 |
| 140 | score cp 1400 → cp 1380 |
| 141 | score cp 1400 → cp 1376 |
| 142 | score cp 1300 → cp 1362 |
| 143 | score cp 1300 → cp 1345 |
| 144 | score cp 1300 → cp 1342 |
| 145 | score cp 1300 → cp 1337 |
| 146 | score cp 1300 → cp 1337 |
| 147 | score cp 1300 → cp 1336 |
| 148 | score cp 1300 → cp 1330 |
| 149 | score cp 600 → cp 539 |
| 150 | score cp 1400 → cp 1459 |
| 151 | score cp 1400 → cp 1450 |
| 152 | score cp 1400 → cp 1450 |
| 153 | score cp 1400 → cp 1450 |
| 154 | score cp 1400 → cp 1431 |
| 155 | score cp 1400 → cp 1429 |
| 156 | score cp 1400 → cp 1424 |
| 157 | score cp 1400 → cp 1421 |
| 158 | score cp 1400 → cp 1420 |
| 159 | score cp 1400 → cp 1416 |
| 160 | score cp 1400 → cp 1414 |
| 161 | score cp 1400 → cp 1410 |
| 162 | score cp 1400 → cp 1405 |
| 163 | score cp 1400 → cp 1404 |
| 164 | score cp 1400 → cp 1401 |
| 165 | score cp 1400 → cp 1395 |
| 166 | score cp 1400 → cp 1393 |
| 167 | score cp 1400 → cp 1389 |
| 168 | score cp 1400 → cp 1389 |
| 169 | score cp 1400 → cp 1389 |
| 170 | score cp 1400 → cp 1384 |
| 171 | score cp 1400 → cp 1384 |
| 172 | score cp 1400 → cp 1380 |
| 173 | score cp 1400 → cp 1379 |
| 174 | score cp 1400 → cp 1379 |
| 175 | score cp 1400 → cp 1376 |
| 176 | score cp 1400 → cp 1373 |
| 177 | score cp 1400 → cp 1367 |
| 178 | score cp 1300 → cp 1357 |
| 179 | score cp 1300 → cp 1343 |
| 180 | score cp 1300 → cp 1334 |
| 181 | score cp 1300 → cp 1332 |
| 182 | score cp 1300 → cp 1332 |
| 183 | score cp 1300 → cp 1327 |
| 184 | score cp 1300 → cp 1325 |
| 185 | score cp 600 → cp 518 |

</details>

#### `equal-scores.uci`

| Line | Change |
|---|---|
| 35 | score cp 0 → cp 36 |
| 37 | score cp 0 → cp 35 |

#### `multipv/finished-depths.uci`

| Line | Change |
|---|---|
| 33 | score cp 900 → cp 1070 |
| 34 | score cp 900 → cp 1059 |
| 36 | score cp 900 → cp 1049 |
| 37 | score cp 900 → cp 1041 |

#### `multipv/root-move-count.uci`

| Line | Change |
|---|---|
| 23 | score cp -900 → cp -1022 |
| 28 | score cp 0 → cp 36 |
| 29 | score cp 0 → cp 35 |
| 30 | score cp 0 → cp 33 |
| 31 | score cp 0 → cp 32 |
| 32 | score cp 0 → cp 18 |
| 33 | score cp 0 → cp 16 |
| 34 | score cp 0 → cp 15 |
| 35 | score cp 0 → cp 13 |
| 36 | score cp 0 → cp 10 |
| 37 | score cp 0 → cp 9 |
| 38 | score cp 0 → cp 8 |
| 39 | score cp 0 → cp 3 |
| 40 | score cp 0 → cp -1 |
| 41 | score cp 0 → cp -2 |
| 42 | score cp 0 → cp -3 |
| 43 | score cp 0 → cp -3 |
| 44 | score cp 0 → cp -5 |
| 45 | score cp 0 → cp -18 |
| 46 | score cp 0 → cp -21 |
| 47 | score cp 0 → cp -28 |

#### `multipv/retained-setting.uci`

| Line | Change |
|---|---|
| 31 | score cp 0 → cp 36 |
| 32 | score cp 0 → cp 35 |
| 33 | score cp 0 → cp 33 |
| 38 | score cp 0 → cp 30 |
| 39 | score cp 0 → cp 24 |
| 40 | score cp 0 → cp 12 |

#### `pondering/depths.uci`

| Line | Change |
|---|---|
| 45 | score cp 300 → cp 443 |
| 49 | score cp 300 → cp 443 |
| 50 | score cp 500 → cp 523 |
| 54 | score cp 300 → cp 443 |
| 55 | score cp 500 → cp 523 |
| 56 | score cp 500 → cp 523 |
| 59 | score cp 300 → cp 443 |
| 60 | score cp 500 → cp 523 |
| 61 | score cp 500 → cp 523 |
| 64 | score cp 600 → cp 723 |
| 70 | score cp -900 → cp -1022 |
| 74 | score cp -900 → cp -1022 |
| 81 | score cp -900 → cp -1022 |
| 88 | score cp -900 → cp -1022 |
| 98 | score cp 0 → cp 36 |

#### `new-game.uci`

| Line | Change |
|---|---|
| 45 | score cp -900 → cp -1022 |

#### `pondering/multipv.uci`

| Line | Change |
|---|---|
| 40 | score cp 300 → cp 443 |
| 41 | score cp 0 → cp 171 |
| 42 | score cp 500 → cp 523 |
| 43 | score cp 200 → cp 230 |
| 44 | score cp 500 → cp 523 |
| 45 | score cp 200 → cp 230 |
| 50 | score cp 300 → cp 443 |
| 51 | score cp 0 → cp 171 |
| 52 | score cp 0 → cp 169 |
| 53 | score cp 500 → cp 523 |
| 54 | score cp 200 → cp 230 |
| 55 | score cp 0 → cp 156 |

#### `pondering/scores-go.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 42 | score cp 600 → cp 723 |
| 46 | score cp -900 → cp -1022 |
| 53 | score cp 0 → cp 36 |
| 55 | score cp 0 → cp 35 |

#### `startpos.uci`

| Line | Change |
|---|---|
| 37 | score cp 0 → cp 36 |
| 39 | score cp 0 → cp 35 |
| 47 | score cp 0 → cp 36 |
| 49 | score cp 0 → cp 35 |

#### `startpos-depth-2.uci`

| Line | Change |
|---|---|
| 45 | score cp 0 → cp 36 |
| 52 | score cp 0 → cp 42 |
| 53 | nodes 19 → `{nodes}` (D145 or the order of cutoffs) |

#### `position-moves.uci`

| Line | Change |
|---|---|
| 55 | score cp -2500 → cp -2679 |
| 80 | score cp -1700 → cp -1716 |
| 102 | score cp 0 → cp -91 |
| 113 | score cp 0 → cp 36 |
| 115 | score cp 0 → cp 35 |
| 125 | score cp -900 → cp -1049 |
| 134 | score cp 0 → cp 36 |
| 136 | score cp 0 → cp 35 |

#### `pondering/during-search.uci`

| Line | Change |
|---|---|
| 18 | score cp -900 → cp -1022 |

#### `pondering/end-of-input-while-deepening.uci`

| Line | Change |
|---|---|
| 23 | score cp -900 → cp -1022 |

#### `pondering/end-of-input-while-held.uci`

| Line | Change |
|---|---|
| 33 | score cp 300 → cp 443 |
| 34 | score cp 500 → cp 523 |
| 35 | score cp 500 → cp 523 |
| 36 | score cp 600 → cp 723 |

#### `pondering/held-move.uci`

| Line | Change |
|---|---|
| 37 | score cp 300 → cp 443 |
| 38 | score cp 500 → cp 523 |
| 39 | score cp 500 → cp 523 |
| 52 | score cp -900 → cp -1022 |

#### `pondering/infinite.uci`

| Line | Change |
|---|---|
| 37 | score cp 300 → cp 443 |
| 38 | score cp 500 → cp 523 |
| 50 | score cp -900 → cp -1022 |

#### `pondering/limit-held.uci`

| Line | Change |
|---|---|
| 45 | score cp 300 → cp 443 |
| 46 | score cp 500 → cp 523 |
| 59 | score cp 300 → cp 443 |
| 74 | score cp 300 → cp 443 |
| 75 | score cp 500 → cp 523 |
| 85 | score cp 300 → cp 443 |
| 86 | score cp 500 → cp 523 |
| 94 | score cp 300 → cp 443 |
| 95 | score cp 500 → cp 523 |
| 96 | score cp 500 → cp 523 |
| 97 | score cp 600 → cp 723 |
| 117 | score cp -900 → cp -1022 |

#### `pondering/option-values.uci`

| Line | Change |
|---|---|
| 75 | score cp -900 → cp -1022 |

#### `pondering/ponderhit-ignored.uci`

| Line | Change |
|---|---|
| 50 | score cp 300 → cp 443 |
| 51 | score cp 500 → cp 523 |
| 59 | score cp 300 → cp 443 |
| 60 | score cp 500 → cp 523 |
| 76 | score cp -900 → cp -1022 |

#### `pondering/quit-while-deepening.uci`

| Line | Change |
|---|---|
| 23 | score cp -900 → cp -1022 |

#### `pondering/quit-while-held.uci`

| Line | Change |
|---|---|
| 33 | score cp 300 → cp 443 |
| 34 | score cp 500 → cp 523 |
| 35 | score cp 500 → cp 523 |
| 36 | score cp 600 → cp 723 |

#### `pondering/rejected.uci`

| Line | Change |
|---|---|
| 35 | score cp 300 → cp 443 |
| 36 | score cp 500 → cp 523 |
| 51 | score cp 300 → cp 443 |
| 56 | score cp 300 → cp 443 |

#### `pondering/scores-ponder.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 42 | score cp 600 → cp 723 |
| 49 | score cp -900 → cp -1022 |
| 59 | score cp 0 → cp 36 |
| 61 | score cp 0 → cp 35 |

#### `pondering/unchanged-false.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 48 | score cp 300 → cp 443 |
| 49 | score cp 500 → cp 523 |
| 56 | score cp 300 → cp 443 |
| 57 | score cp 0 → cp 171 |
| 58 | score cp 500 → cp 523 |
| 59 | score cp 200 → cp 230 |
| 64 | score cp -900 → cp -1022 |

#### `pondering/unchanged-true.uci`

| Line | Change |
|---|---|
| 39 | score cp 300 → cp 443 |
| 40 | score cp 500 → cp 523 |
| 41 | score cp 500 → cp 523 |
| 48 | score cp 300 → cp 443 |
| 49 | score cp 500 → cp 523 |
| 56 | score cp 300 → cp 443 |
| 57 | score cp 0 → cp 171 |
| 58 | score cp 500 → cp 523 |
| 59 | score cp 200 → cp 230 |
| 64 | score cp -900 → cp -1022 |

#### `pondering/wrong-guess.uci`

| Line | Change |
|---|---|
| 32 | score cp 0 → cp 36 |
| 40 | score cp 0 → cp 53 |

#### `castling-letters/kingside-h.uci`

| Line | Change |
|---|---|
| 26 | score cp 500 → cp 522 |

#### `castling-letters/kingside-kk.uci`

| Line | Change |
|---|---|
| 26 | score cp 500 → cp 522 |

#### `fen-boards/excess-material-black.uci`

| Line | Change |
|---|---|
| 40 | score cp -900 → cp -1022 |
| 58 | score cp 2200 → cp 2170 |

#### `fen-boards/excess-material-white.uci`

| Line | Change |
|---|---|
| 42 | score cp -900 → cp -1022 |
| 58 | score cp 2500 → cp 2546 |

#### `fen-boards/nine-pawns.uci`

| Line | Change |
|---|---|
| 30 | score cp -900 → cp -1022 |
| 46 | score cp 1300 → cp 1292 |

#### `fen-boards/promoted-marker.uci`

| Line | Change |
|---|---|
| 32 | score cp -900 → cp -1022 |

#### `fen-pilot/field-counts.uci`

| Line | Change |
|---|---|
| 39 | score cp -900 → cp -1022 |
| 49 | score cp 500 → cp 483 |
| 54 | score cp 500 → cp 483 |
| 61 | score cp 500 → cp 483 |
| 72 | score cp 500 → cp 483 |
| 78 | score cp 0 → cp 9 |
| 84 | score cp 0 → cp 63 |
| 89 | score cp 100 → cp 161 |
| 94 | score cp 100 → cp 150 |
| 99 | score cp 100 → cp 161 |
| 104 | score cp 100 → cp 150 |
| 112 | score cp 500 → cp 533 |
| 117 | score cp -500 → cp -499 |
| 129 | score cp -500 → cp -499 |
| 152 | score cp -500 → cp -499 |

#### `fen-pilot/move-letter-case.uci`

| Line | Change |
|---|---|
| 40 | score cp -900 → cp -1022 |
| 45 | score cp 0 → cp 4 |
| 52 | score cp 0 → cp 30 |
| 66 | score cp 0 → cp -12 |
| 75 | score cp -900 → cp -912 |
| 87 | score cp -900 → cp -912 |
| 103 | score cp -900 → cp -912 |
| 108 | score cp -500 → cp -468 |
| 117 | score cp -500 → cp -468 |
| 124 | score cp 900 → cp 938 |

#### `go-depth.uci`

| Line | Change |
|---|---|
| 31 | score cp -900 → cp -1022 |
| 40 | score cp -900 → cp -1022 |
| 48 | score cp 0 → cp 36 |
| 51 | score cp 0 → cp 36 |
| 62 | score cp 0 → cp 36 |
| 65 | score cp 0 → cp 36 |
| 70 | score cp 0 → cp 36 |
| 73 | score cp 0 → cp 36 |

#### `go-infinite.uci`

| Line | Change |
|---|---|
| 34 | score cp -900 → cp -1022 |
| 48 | score cp -900 → cp -1022 |
| 73 | score cp -900 → cp -1022 |
| 83 | score cp -900 → cp -1022 |
| 95 | score cp -900 → cp -1049 |
| 105 | score cp -900 → cp -1049 |

#### `go-nodes.uci`

Lines 83 to 97 (the blocked pawns at 18 and 19 nodes) are replaced by the
block at `7k/5K2/8/8/8/3R2P1/8/8 b` described above; the rows below for 89,
95 and 96 are what the restager gave for the old block before it was
replaced.


| Line | Change |
|---|---|
| 75 | score cp 0 → cp 36 |
| 80 | score cp 0 → cp 36 |
| 89 | score cp 0 → cp 42 |
| 95 | score cp 0 → cp 42 |
| 96 | nodes 19 → `{nodes}` (D145 or the order of cutoffs) |
| 109 | score cp -900 → cp -1022 |
| 119 | score cp -900 → cp -1022 |

#### `go-parameters.uci`

| Line | Change |
|---|---|
| 30 | score cp 0 → cp 36 |
| 36 | score cp 0 → cp 36 |
| 55 | score cp 0 → cp 36 |
| 57 | score cp 0 → cp 35 |
| 63 | score cp 0 → cp 36 |
| 65 | score cp 0 → cp 35 |
| 71 | score cp 0 → cp 36 |
| 73 | score cp 0 → cp 35 |
| 79 | score cp 0 → cp 36 |
| 81 | score cp 0 → cp 35 |
| 87 | score cp 0 → cp 36 |
| 89 | score cp 0 → cp 35 |
| 95 | score cp 0 → cp 36 |
| 97 | score cp 0 → cp 35 |
| 103 | score cp 0 → cp 36 |
| 105 | score cp 0 → cp 35 |
| 119 | score cp -900 → cp -1022 |
| 130 | score cp -900 → cp -1049 |
| 142 | score cp -900 → cp -1049 |
| 152 | score cp -900 → cp -1049 |

#### `halfmove-clock.uci`

| Line | Change |
|---|---|
| 41 | score cp -900 → cp -1049 |
| 54 | score cp -900 → cp -1022 |

#### `hash/accepted-values.uci`

| Line | Change |
|---|---|
| 20 | score cp 0 → cp 36 |

#### `hash/during-search.uci`

| Line | Change |
|---|---|
| 16 | score cp -900 → cp -1022 |

#### `multipv/option-values.uci`

| Line | Change |
|---|---|
| 25 | score cp 0 → cp 36 |
| 26 | score cp 0 → cp 35 |
| 27 | score cp 0 → cp 33 |
| 35 | score cp 0 → cp 36 |
| 36 | score cp 0 → cp 35 |
| 37 | score cp 0 → cp 33 |
| 45 | score cp 0 → cp 36 |
| 46 | score cp 0 → cp 35 |
| 47 | score cp 0 → cp 33 |
| 55 | score cp 0 → cp 36 |
| 56 | score cp 0 → cp 35 |
| 57 | score cp 0 → cp 33 |
| 65 | score cp 0 → cp 36 |
| 66 | score cp 0 → cp 35 |
| 67 | score cp 0 → cp 33 |
| 75 | score cp 0 → cp 36 |
| 76 | score cp 0 → cp 35 |
| 77 | score cp 0 → cp 33 |

#### `multipv/setoption-during-search.uci`

| Line | Change |
|---|---|
| 24 | score cp -900 → cp -1022 |
| 37 | score cp 0 → cp 36 |
| 38 | score cp 0 → cp 35 |
| 39 | score cp 0 → cp 33 |

#### `multipv/settings.uci`

| Line | Change |
|---|---|
| 15 | score cp 0 → cp 36 |
| 21 | score cp 0 → cp 36 |
| 22 | score cp 0 → cp 35 |
| 23 | score cp 0 → cp 33 |
| 28 | score cp 0 → cp 36 |

#### `rejected-position-opposite-check.uci`

| Line | Change |
|---|---|
| 49 | score cp -900 → cp -1022 |

#### `rejected-position.uci`

| Line | Change |
|---|---|
| 51 | score cp -900 → cp -1022 |
| 67 | score cp -900 → cp -1022 |
| 83 | score cp -900 → cp -1022 |
| 99 | score cp -900 → cp -1022 |
| 113 | score cp -900 → cp -1022 |
| 126 | score cp -900 → cp -1022 |
| 139 | score cp -900 → cp -1022 |

#### `selective-depth.uci`

| Line | Change |
|---|---|
| 23 | score cp 0 → cp 36 |
| 43 | score cp 0 → cp 42 |
| 44 | nodes 19 → `{nodes}` (D145 or the order of cutoffs) |

#### `setoption-name/any-word.uci`

| Line | Change |
|---|---|
| 24 | score cp 0 → cp 36 |
| 25 | score cp 0 → cp 35 |

#### `setoption-name/missing-name-word.uci`

| Line | Change |
|---|---|
| 26 | score cp 0 → cp 36 |

#### `setoption-name/no-break-space-name.uci`

| Line | Change |
|---|---|
| 26 | score cp 0 → cp 36 |
| 27 | score cp 0 → cp 35 |

#### `setoption-name/value-in-name-position.uci`

| Line | Change |
|---|---|
| 25 | score cp 0 → cp 36 |
| 26 | score cp 0 → cp 35 |

#### `stop-position-go.uci`

| Line | Change |
|---|---|
| 32 | score cp -900 → cp -1022 |
| 45 | score cp -900 → cp -1022 |
| 52 | score cp -900 → cp -1022 |
| 68 | score cp -900 → cp -1049 |

#### `syzygy/during-search.uci`

<details><summary>2 records</summary>

| Line | Old | New |
|---|---|---|
| 19 | `info depth 1 multipv 1 score cp -900 pv h8g8` | `info depth 1 multipv 1 score cp -1022 pv h8g8` |
| 37 | `info depth 1 multipv 1 score cp 0 nodes 20 nps {nps} pv {pv}` | `info depth 1 multipv 1 score cp 36 nodes 20 nps {nps} pv {pv}` |

</details>

#### `syzygy/options/accepted-values.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 29 | `info depth 1 multipv 1 score cp 0 nodes 20 nps {nps} pv {pv}` | `info depth 1 multipv 1 score cp 36 nodes 20 nps {nps} pv {pv}` |

</details>

#### `syzygy/options/blessed-capture-rule-off.uci`

<details><summary>4 records</summary>

| Line | Old | New |
|---|---|---|
| 35 | `info depth 1 multipv 1 score cp -300 tbhits 0 pv f3f4` | `info depth 1 multipv 1 score cp -283 tbhits 0 pv f3f4` |
| 36 | `info depth 2 multipv 1 score cp -600 tbhits {tbhits} pv {pv}` | `info depth 2 multipv 1 score cp -583 tbhits {tbhits} pv f1f2 f4d5` |
| 37 | `info depth 3 multipv 1 score cp -600 tbhits {tbhits} pv {pv}` | `info depth 3 multipv 1 score cp -572 tbhits {tbhits} pv f1f2 f4d5 f2g3` |
| 38 | `bestmove {legal}` | `bestmove f1f2` |

</details>

#### `syzygy/options/blessed-capture.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 31 | `info depth 1 multipv 1 score cp -300 tbhits 0 pv f3f4` | `info depth 1 multipv 1 score cp -283 tbhits 0 pv f3f4` |

</details>

#### `syzygy/options/cursed-capture-rule-off.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 34 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 289 tbhits 0 pv g7g5 g1f1` |

</details>

#### `syzygy/options/cursed-capture.uci`

<details><summary>4 records</summary>

| Line | Old | New |
|---|---|---|
| 35 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 289 tbhits 0 pv g7g5 g1f1` |
| 36 | `info depth 2 multipv 1 score cp 1 tbhits {tbhits} pv g7g5` | `info depth 2 multipv 1 score cp 33 tbhits {tbhits} pv d7f5 c4c3 e3d4` |
| 37 | `info depth 3 multipv 1 score cp 1 tbhits {tbhits} pv g7g5` | `info depth 3 multipv 1 score cp 33 tbhits {tbhits} pv d7f5 c4c3 e3d4` |
| 38 | `bestmove g7g5` | `bestmove d7f5` |

</details>

#### `syzygy/options/defaults/castling-right-kept.uci`

<details><summary>3 records</summary>

| Line | Old | New |
|---|---|---|
| 46 | `info depth 1 multipv 1 score cp -400 tbhits 0 pv b3a2` | `info depth 1 multipv 1 score cp -224 tbhits 0 pv b3a2` |
| 47 | `info depth 2 multipv 1 score cp -400 tbhits 0 pv {pv}` | `info depth 2 multipv 1 score cp -258 tbhits 0 pv b3a2 e1e2` |
| 48 | `info depth 3 multipv 1 score cp -400 tbhits 0 pv {pv}` | `info depth 3 multipv 1 score cp -224 tbhits 0 pv b3a2 e1e2 e8e7` |

</details>

#### `syzygy/options/defaults/drawn-capture.uci`

<details><summary>5 records</summary>

| Line | Old | New |
|---|---|---|
| 45 | `info depth 1 multipv 1 score cp 600 tbhits 0 pv d3e5` | `info depth 1 multipv 1 score cp 551 tbhits 0 pv d3e5` |
| 46 | `info depth 2 multipv 1 score cp 500 tbhits {tbhits} pv {pv}` | `info depth 2 multipv 1 score cp 448 tbhits {tbhits} pv {pv}` |
| 47 | `info depth 3 multipv 1 score cp 500 tbhits {tbhits} pv {pv}` | `info depth 3 multipv 1 score cp 486 tbhits {tbhits} pv d3c5 e2e3 a5c4 e3d4` |
| 48 | `info depth 4 multipv 1 score cp 500 tbhits {tbhits} pv {pv}` | `info depth 4 multipv 1 score cp 486 tbhits {tbhits} pv d3c5 e2e3 a5c4 e3d4` |
| 49 | `bestmove {legal}` | `bestmove d3c5` |

</details>

#### `syzygy/options/defaults/lost-capture.uci`

<details><summary>4 records</summary>

| Line | Old | New |
|---|---|---|
| 55 | `info depth 1 multipv 1 score cp -200 tbhits 0 pv c5c6` | `info depth 1 multipv 1 score cp -277 tbhits 0 pv c5c6` |
| 56 | `info depth 2 multipv 1 score cp -700 tbhits {tbhits} pv {pv}` | `info depth 2 multipv 1 score cp -851 tbhits {tbhits} pv c5d4 a6a7` |
| 57 | `info depth 3 multipv 1 score cp -1000 tbhits {tbhits} pv {pv}` | `info depth 3 multipv 1 score cp -1010 tbhits {tbhits} pv {pv}` |
| 58 | `info depth 4 multipv 1 score cp -1500 tbhits {tbhits} pv {pv}` | `info depth 4 multipv 1 score cp -1517 tbhits {tbhits} pv {pv}` |

</details>

#### `syzygy/options/defaults/won-capture-mate.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 57 | `info depth 1 multipv 1 score cp 1000 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 1062 tbhits 0 pv h5h7 a7b8` |

</details>

#### `syzygy/options/defaults/won-capture.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 56 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |

</details>

#### `syzygy/options/during-search-limit.uci`

<details><summary>2 records</summary>

| Line | Old | New |
|---|---|---|
| 36 | `info depth 1 multipv 1 score cp -900 pv h8g8` | `info depth 1 multipv 1 score cp -1022 pv h8g8` |
| 50 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |

</details>

#### `syzygy/options/during-search-probe-depth.uci`

<details><summary>2 records</summary>

| Line | Old | New |
|---|---|---|
| 37 | `info depth 1 multipv 1 score cp -900 pv h8g8` | `info depth 1 multipv 1 score cp -1022 pv h8g8` |
| 51 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |

</details>

#### `syzygy/options/during-search-rule.uci`

<details><summary>4 records</summary>

| Line | Old | New |
|---|---|---|
| 36 | `info depth 1 multipv 1 score cp -900 pv h8g8` | `info depth 1 multipv 1 score cp -1022 pv h8g8` |
| 50 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 289 tbhits 0 pv g7g5 g1f1` |
| 51 | `info depth 2 multipv 1 score cp 1 tbhits {tbhits} pv g7g5` | `info depth 2 multipv 1 score cp 33 tbhits {tbhits} pv d7f5 c4c3 e3d4` |
| 52 | `bestmove g7g5` | `bestmove d7f5` |

</details>

#### `syzygy/options/during-search.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 17 | `info depth 1 multipv 1 score cp -900 pv h8g8` | `info depth 1 multipv 1 score cp -1022 pv h8g8` |

</details>

#### `syzygy/options/fifty-moves-rule-off.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 33 | `info depth 1 multipv 1 score cp 1400 tbhits 0 pv c1c2` | `info depth 1 multipv 1 score cp 1385 tbhits 0 pv c1c2` |

</details>

#### `syzygy/options/limit-0-ranked-root.uci`

<details><summary>4 records</summary>

| Line | Old | New |
|---|---|---|
| 30 | `info depth 1 multipv 1 score cp 100 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 133 tbhits 0 pv {pv}` |
| 31 | `info depth 2 multipv 1 score cp 100 tbhits 0 pv {pv}` | `info depth 2 multipv 1 score cp 91 tbhits 0 pv {pv}` |
| 32 | `info depth 3 multipv 1 score cp 100 tbhits 0 pv {pv}` | `info depth 3 multipv 1 score cp 98 tbhits 0 pv a2b3 e1e2 b3c4` |
| 33 | `bestmove {legal}` | `bestmove a2b3` |

</details>

#### `syzygy/options/limit-0.uci`

<details><summary>6 records</summary>

| Line | Old | New |
|---|---|---|
| 35 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |
| 36 | `info depth 2 multipv 1 score cp 400 tbhits 0 pv {pv}` | `info depth 2 multipv 1 score cp 398 tbhits 0 pv {pv}` |
| 37 | `info depth 3 multipv 1 score cp 400 tbhits 0 pv {pv}` | `info depth 3 multipv 1 score cp 398 tbhits 0 pv {pv}` |
| 38 | `info depth 4 multipv 1 score cp 400 tbhits 0 pv {pv}` | `info depth 4 multipv 1 score cp 403 tbhits 0 pv {pv}` |
| 39 | `bestmove {legal}` | `bestmove f2e4` |
| 44 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |

</details>

#### `syzygy/options/limit-3-ranked-root.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 32 | `info depth 1 multipv 1 score cp 100 tbhits 0 pv c4b4` | `info depth 1 multipv 1 score cp 146 tbhits 0 pv c4b4` |

</details>

#### `syzygy/options/limit-3.uci`

<details><summary>2 records</summary>

| Line | Old | New |
|---|---|---|
| 36 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |
| 37 | `info depth 2 multipv 1 score cp 400 tbhits 0 pv {pv}` | `info depth 2 multipv 1 score cp 398 tbhits 0 pv {pv}` |

</details>

#### `syzygy/options/probe-depth-2-limit-above.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 36 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |

</details>

#### `syzygy/options/probe-depth-2.uci`

<details><summary>2 records</summary>

| Line | Old | New |
|---|---|---|
| 38 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |
| 39 | `info depth 2 multipv 1 score cp 400 tbhits 0 pv {pv}` | `info depth 2 multipv 1 score cp 398 tbhits 0 pv {pv}` |

</details>

#### `syzygy/search/castling-right-kept-no-path.uci`

<details><summary>21 records</summary>

| Line | Old | New |
|---|---|---|
| 38 | `info depth 1 multipv 1 score cp -400 pv b3a2` | `info depth 1 multipv 1 score cp -224 pv b3a2` |
| 39 | `info depth 1 multipv 2 score cp -500 pv b3b2` | `info depth 1 multipv 2 score cp -327 pv b3b2` |
| 40 | `info depth 1 multipv 3 score cp -600 pv {pv}` | `info depth 1 multipv 3 score cp -553 pv e8e7 a2b3` |
| 41 | `info depth 1 multipv 4 score cp -600 pv {pv}` | `info depth 1 multipv 4 score cp -556 pv e8d7 a2b3` |
| 42 | `info depth 1 multipv 5 score cp -600 pv {pv}` | `info depth 1 multipv 5 score cp -560 pv e8f7 a2b3` |
| 43 | `info depth 1 multipv 6 score cp -600 pv {pv}` | `info depth 1 multipv 6 score cp -577 pv {pv}` |
| 44 | `info depth 1 multipv 7 score cp -600 pv {pv}` | `info depth 1 multipv 7 score cp -577 pv {pv}` |
| 45 | `info depth 2 multipv 1 score cp -400 pv {pv}` | `info depth 2 multipv 1 score cp -258 pv b3a2 e1e2` |
| 46 | `info depth 2 multipv 2 score cp -500 pv {pv}` | `info depth 2 multipv 2 score cp -362 pv b3b2 e1e2` |
| 47 | `info depth 2 multipv 3 score cp -600 pv {pv}` | `info depth 2 multipv 3 score cp -560 pv e8f7 a2b3` |
| 48 | `info depth 2 multipv 4 score cp -600 pv {pv}` | `info depth 2 multipv 4 score cp -572 pv {pv}` |
| 49 | `info depth 2 multipv 5 score cp -600 pv {pv}` | `info depth 2 multipv 5 score cp -572 pv {pv}` |
| 50 | `info depth 2 multipv 6 score cp -600 pv {pv}` | `info depth 2 multipv 6 score cp -577 pv e8f8 a2b3` |
| 51 | `info depth 2 multipv 7 score cp -600 pv {pv}` | `info depth 2 multipv 7 score cp -582 pv e8d8 h1h8 d8e7 a2b3` |
| 52 | `info depth 3 multipv 1 score cp -400 pv {pv}` | `info depth 3 multipv 1 score cp -224 pv b3a2 e1e2 e8e7` |
| 53 | `info depth 3 multipv 2 score cp -500 pv {pv}` | `info depth 3 multipv 2 score cp -327 pv b3b2 e1e2 e8e7` |
| 54 | `info depth 3 multipv 3 score cp -600 pv {pv}` | `info depth 3 multipv 3 score cp -559 pv e8f7 e1g1 f7e6 a2b3` |
| 55 | `info depth 3 multipv 4 score cp -600 pv {pv}` | `info depth 3 multipv 4 score cp -567 pv e8f8 e1g1 f8e7 a2b3` |
| 56 | `info depth 3 multipv 5 score cp -600 pv {pv}` | `info depth 3 multipv 5 score cp -572 pv {pv}` |
| 57 | `info depth 3 multipv 6 score cp -600 pv {pv}` | `info depth 3 multipv 6 score cp -572 pv {pv}` |
| 58 | `info depth 3 multipv 7 score cp -600 pv {pv}` | `info depth 3 multipv 7 score cp -582 pv e8d8 h1h8 d8e7 a2b3` |

</details>

#### `syzygy/search/castling-right-kept.uci`

<details><summary>3 records</summary>

| Line | Old | New |
|---|---|---|
| 35 | `info depth 1 multipv 1 score cp -400 tbhits 0 pv b3a2` | `info depth 1 multipv 1 score cp -224 tbhits 0 pv b3a2` |
| 36 | `info depth 2 multipv 1 score cp -400 tbhits 0 pv {pv}` | `info depth 2 multipv 1 score cp -258 tbhits 0 pv b3a2 e1e2` |
| 37 | `info depth 3 multipv 1 score cp -400 tbhits 0 pv {pv}` | `info depth 3 multipv 1 score cp -224 tbhits 0 pv b3a2 e1e2 e8e7` |

</details>

#### `syzygy/search/drawn-capture-no-path.uci`

<details><summary>68 records</summary>

| Line | Old | New |
|---|---|---|
| 37 | `info depth 1 multipv 1 score cp 600 pv d3e5` | `info depth 1 multipv 1 score cp 551 pv d3e5` |
| 38 | `info depth 1 multipv 2 score cp 500 pv {pv}` | `info depth 1 multipv 2 score cp 456 pv d3c5` |
| 39 | `info depth 1 multipv 3 score cp 500 pv {pv}` | `info depth 1 multipv 3 score cp 448 pv d3f4 e2e3` |
| 40 | `info depth 1 multipv 4 score cp 500 pv {pv}` | `info depth 1 multipv 4 score cp 445 pv d3b4` |
| 41 | `info depth 1 multipv 5 score cp 500 pv {pv}` | `info depth 1 multipv 5 score cp 430 pv d3b2` |
| 42 | `info depth 1 multipv 6 score cp 500 pv {pv}` | `info depth 1 multipv 6 score cp 418 pv d3c1 e2e3` |
| 43 | `info depth 1 multipv 7 score cp 200 pv {pv}` | `info depth 1 multipv 7 score cp 189 pv d3e1 e2e1` |
| 44 | `info depth 1 multipv 8 score cp 200 pv {pv}` | `info depth 1 multipv 8 score cp 184 pv a5c4 e2d3` |
| 45 | `info depth 1 multipv 9 score cp 200 pv {pv}` | `info depth 1 multipv 9 score cp 162 pv {pv}` |
| 46 | `info depth 1 multipv 10 score cp 200 pv {pv}` | `info depth 1 multipv 10 score cp 162 pv {pv}` |
| 47 | `info depth 1 multipv 11 score cp 200 pv {pv}` | `info depth 1 multipv 11 score cp 160 pv {pv}` |
| 48 | `info depth 1 multipv 12 score cp 200 pv {pv}` | `info depth 1 multipv 12 score cp 160 pv {pv}` |
| 49 | `info depth 1 multipv 13 score cp 200 pv {pv}` | `info depth 1 multipv 13 score cp 150 pv h6g7 e2d3` |
| 50 | `info depth 1 multipv 14 score cp 200 pv {pv}` | `info depth 1 multipv 14 score cp 146 pv a5b3 e2d3` |
| 51 | `info depth 1 multipv 15 score cp 200 pv {pv}` | `info depth 1 multipv 15 score cp 142 pv h6h5 e2d3` |
| 52 | `info depth 1 multipv 16 score cp 200 pv {pv}` | `info depth 1 multipv 16 score cp 141 pv a5b7 e2d3` |
| 53 | `info depth 1 multipv 17 score cp 200 pv {pv}` | `info depth 1 multipv 17 score cp 138 pv h6h7 e2d3` |
| 54 | `info depth 2 multipv 1 score cp 600 pv {pv}` | `info depth 2 multipv 1 score cp 542 pv d3e5 e2e3` |
| 55 | `info depth 2 multipv 2 score cp 500 pv {pv}` | `info depth 2 multipv 2 score cp 448 pv {pv}` |
| 56 | `info depth 2 multipv 3 score cp 500 pv {pv}` | `info depth 2 multipv 3 score cp 448 pv {pv}` |
| 57 | `info depth 2 multipv 4 score cp 500 pv {pv}` | `info depth 2 multipv 4 score cp 418 pv d3c1 e2e3` |
| 58 | `info depth 2 multipv 5 score cp 500 pv {pv}` | `info depth 2 multipv 5 score cp 388 pv d3b4 e5e6` |
| 59 | `info depth 2 multipv 6 score cp 500 pv {pv}` | `info depth 2 multipv 6 score cp 373 pv d3b2 e5e6` |
| 60 | `info depth 2 multipv 7 score cp 200 pv {pv}` | `info depth 2 multipv 7 score cp 189 pv d3e1 e2e1` |
| 61 | `info depth 2 multipv 8 score cp 200 pv {pv}` | `info depth 2 multipv 8 score cp 184 pv a5c4 e2d3` |
| 62 | `info depth 2 multipv 9 score cp 200 pv {pv}` | `info depth 2 multipv 9 score cp 162 pv {pv}` |
| 63 | `info depth 2 multipv 10 score cp 200 pv {pv}` | `info depth 2 multipv 10 score cp 162 pv {pv}` |
| 64 | `info depth 2 multipv 11 score cp 200 pv {pv}` | `info depth 2 multipv 11 score cp 160 pv {pv}` |
| 65 | `info depth 2 multipv 12 score cp 200 pv {pv}` | `info depth 2 multipv 12 score cp 160 pv {pv}` |
| 66 | `info depth 2 multipv 13 score cp 200 pv {pv}` | `info depth 2 multipv 13 score cp 150 pv h6g7 e2d3` |
| 67 | `info depth 2 multipv 14 score cp 200 pv {pv}` | `info depth 2 multipv 14 score cp 146 pv a5b3 e2d3` |
| 68 | `info depth 2 multipv 15 score cp 200 pv {pv}` | `info depth 2 multipv 15 score cp 142 pv h6h5 e2d3` |
| 69 | `info depth 2 multipv 16 score cp 200 pv {pv}` | `info depth 2 multipv 16 score cp 141 pv a5b7 e2d3` |
| 70 | `info depth 2 multipv 17 score cp 200 pv {pv}` | `info depth 2 multipv 17 score cp 138 pv h6h7 e2d3` |
| 71 | `info depth 3 multipv 1 score cp 600 pv {pv}` | `info depth 3 multipv 1 score cp 578 pv d3e5 e2e3 a5c4 e3e4` |
| 72 | `info depth 3 multipv 2 score cp 500 pv {pv}` | `info depth 3 multipv 2 score cp 486 pv d3c5 e2e3 a5c4 e3d4` |
| 73 | `info depth 3 multipv 3 score cp 500 pv {pv}` | `info depth 3 multipv 3 score cp 464 pv d3f4 e2e3 h6g5` |
| 74 | `info depth 3 multipv 4 score cp 500 pv {pv}` | `info depth 3 multipv 4 score cp 427 pv d3b4 e5e6 a5c4` |
| 75 | `info depth 3 multipv 5 score cp 500 pv {pv}` | `info depth 3 multipv 5 score cp 422 pv d3c1 e2d2 a5b3 d2e3` |
| 76 | `info depth 3 multipv 6 score cp 500 pv {pv}` | `info depth 3 multipv 6 score cp 412 pv d3b2 e5e6 a5c4` |
| 77 | `info depth 3 multipv 7 score cp 200 pv {pv}` | `info depth 3 multipv 7 score cp 229 pv d3e1 e2e1 a5c4` |
| 78 | `info depth 3 multipv 8 score cp 200 pv {pv}` | `info depth 3 multipv 8 score cp 199 pv d3f2 e2f2 a5c4` |
| 79 | `info depth 3 multipv 9 score cp 200 pv {pv}` | `info depth 3 multipv 9 score cp 185 pv h6g5 e2d3 g5f4` |
| 80 | `info depth 3 multipv 10 score cp 200 pv {pv}` | `info depth 3 multipv 10 score cp 179 pv {pv}` |
| 81 | `info depth 3 multipv 11 score cp 200 pv {pv}` | `info depth 3 multipv 11 score cp 179 pv {pv}` |
| 82 | `info depth 3 multipv 12 score cp 200 pv {pv}` | `info depth 3 multipv 12 score cp 178 pv h6g6 e2d3 a5c6` |
| 83 | `info depth 3 multipv 13 score cp 200 pv {pv}` | `info depth 3 multipv 13 score cp 175 pv {pv}` |
| 84 | `info depth 3 multipv 14 score cp 200 pv {pv}` | `info depth 3 multipv 14 score cp 175 pv {pv}` |
| 85 | `info depth 3 multipv 15 score cp 200 pv {pv}` | `info depth 3 multipv 15 score cp 167 pv h6g7 e2d3 a5c6` |
| 86 | `info depth 3 multipv 16 score cp 200 pv {pv}` | `info depth 3 multipv 16 score cp 160 pv h6h7 e2d3 h7g6` |
| 87 | `info depth 3 multipv 17 score cp 200 pv {pv}` | `info depth 3 multipv 17 score cp 159 pv a5c4 e2d3 c4b6` |
| 88 | `info depth 4 multipv 1 score cp 600 pv {pv}` | `info depth 4 multipv 1 score cp 578 pv d3e5 e2e3 a5c4 e3e4` |
| 89 | `info depth 4 multipv 2 score cp 500 pv {pv}` | `info depth 4 multipv 2 score cp 486 pv d3c5 e2e3 a5c4 e3d4` |
| 90 | `info depth 4 multipv 3 score cp 500 pv {pv}` | `info depth 4 multipv 3 score cp 461 pv {pv}` |
| 91 | `info depth 4 multipv 4 score cp 500 pv {pv}` | `info depth 4 multipv 4 score cp 405 pv d3c1 e2f3 a5c4 e5e6` |
| 92 | `info depth 4 multipv 5 score cp 500 pv {pv}` | `info depth 4 multipv 5 score cp 402 pv d3b4 e5e6 b4d5 e2d3` |
| 93 | `info depth 4 multipv 6 score cp 500 pv {pv}` | `info depth 4 multipv 6 score cp 383 pv d3b2 e5e6 a5c6 e2e3` |
| 94 | `info depth 4 multipv 7 score cp 200 pv {pv}` | `info depth 4 multipv 7 score cp 175 pv {pv}` |
| 95 | `info depth 4 multipv 8 score cp 200 pv {pv}` | `info depth 4 multipv 8 score cp 175 pv {pv}` |
| 96 | `info depth 4 multipv 9 score cp 200 pv {pv}` | `info depth 4 multipv 9 score cp 172 pv d3e1 e2e1 a5c4 e5e6` |
| 97 | `info depth 4 multipv 10 score cp 200 pv {pv}` | `info depth 4 multipv 10 score cp 160 pv a5c6 e2d3 c6b4 d3e4` |
| 98 | `info depth 4 multipv 11 score cp 200 pv {pv}` | `info depth 4 multipv 11 score cp 147 pv a5c4 e2d3 c4b2 d3e4` |
| 99 | `info depth 4 multipv 12 score cp 200 pv {pv}` | `info depth 4 multipv 12 score cp 142 pv d3f2 e2f2 a5c4 e5e6` |
| 100 | `info depth 4 multipv 13 score cp 200 pv {pv}` | `info depth 4 multipv 13 score cp 128 pv h6g5 e2d3 g5f4 e5e6` |
| 101 | `info depth 4 multipv 14 score cp 200 pv {pv}` | `info depth 4 multipv 14 score cp 121 pv h6h5 e2d3 h5g4 e5e6` |
| 102 | `info depth 4 multipv 15 score cp 200 pv {pv}` | `info depth 4 multipv 15 score cp 120 pv h6g6 e2d3 a5c6 e5e6` |
| 103 | `info depth 4 multipv 16 score cp 200 pv {pv}` | `info depth 4 multipv 16 score cp 111 pv h6g7 e2d3 g7f7 e5e6 f7f6` |
| 104 | `info depth 4 multipv 17 score cp 200 pv {pv}` | `info depth 4 multipv 17 score cp 103 pv h6h7 e2d3 h7g6 e5e6` |

</details>

#### `syzygy/search/drawn-capture.uci`

<details><summary>5 records</summary>

| Line | Old | New |
|---|---|---|
| 34 | `info depth 1 multipv 1 score cp 600 tbhits 0 pv d3e5` | `info depth 1 multipv 1 score cp 551 tbhits 0 pv d3e5` |
| 35 | `info depth 2 multipv 1 score cp 500 tbhits {tbhits} pv {pv}` | `info depth 2 multipv 1 score cp 448 tbhits {tbhits} pv {pv}` |
| 36 | `info depth 3 multipv 1 score cp 500 tbhits {tbhits} pv {pv}` | `info depth 3 multipv 1 score cp 486 tbhits {tbhits} pv d3c5 e2e3 a5c4 e3d4` |
| 37 | `info depth 4 multipv 1 score cp 500 tbhits {tbhits} pv {pv}` | `info depth 4 multipv 1 score cp 486 tbhits {tbhits} pv d3c5 e2e3 a5c4 e3d4` |
| 38 | `bestmove {legal}` | `bestmove d3c5` |

</details>

#### `syzygy/search/lost-capture-no-path.uci`

<details><summary>20 records</summary>

| Line | Old | New |
|---|---|---|
| 38 | `info depth 1 multipv 1 score cp -200 pv c5c6` | `info depth 1 multipv 1 score cp -277 pv c5c6` |
| 39 | `info depth 1 multipv 2 score cp -700 pv {pv}` | `info depth 1 multipv 2 score cp -766 pv c5d4` |
| 40 | `info depth 1 multipv 3 score cp -700 pv {pv}` | `info depth 1 multipv 3 score cp -769 pv c5d5` |
| 41 | `info depth 1 multipv 4 score cp -700 pv {pv}` | `info depth 1 multipv 4 score cp -770 pv c5b4` |
| 42 | `info depth 1 multipv 5 score cp -700 pv {pv}` | `info depth 1 multipv 5 score cp -792 pv c5b5` |
| 43 | `info depth 2 multipv 1 score cp -200 pv {pv}` | `info depth 2 multipv 1 score cp -361 pv c5c6 a6a7` |
| 44 | `info depth 2 multipv 2 score cp -700 pv {pv}` | `info depth 2 multipv 2 score cp -851 pv c5d4 a6a7` |
| 45 | `info depth 2 multipv 3 score cp -700 pv {pv}` | `info depth 2 multipv 3 score cp -855 pv {pv}` |
| 46 | `info depth 2 multipv 4 score cp -700 pv {pv}` | `info depth 2 multipv 4 score cp -855 pv {pv}` |
| 47 | `info depth 2 multipv 5 score cp -700 pv {pv}` | `info depth 2 multipv 5 score cp -878 pv c5b5 a6a7` |
| 48 | `info depth 3 multipv 1 score cp -200 pv {pv}` | `info depth 3 multipv 1 score cp -383 pv c5c6 a6a7 c6b7` |
| 49 | `info depth 3 multipv 2 score cp -1000 pv {pv}` | `info depth 3 multipv 2 score cp -1010 pv {pv}` |
| 50 | `info depth 3 multipv 3 score cp -1000 pv {pv}` | `info depth 3 multipv 3 score cp -1010 pv {pv}` |
| 51 | `info depth 3 multipv 4 score cp -1500 pv {pv}` | `info depth 3 multipv 4 score cp -1517 pv {pv}` |
| 52 | `info depth 3 multipv 5 score cp -1500 pv {pv}` | `info depth 3 multipv 5 score cp -1524 pv c5d4 a6a7 d4e4 a7a8q` |
| 53 | `info depth 4 multipv 1 score cp -200 pv {pv}` | `info depth 4 multipv 1 score cp -434 pv c5c6 h5h6 c6d5 h6h7` |
| 54 | `info depth 4 multipv 2 score cp -1000 pv {pv}` | `info depth 4 multipv 2 score cp -1010 pv {pv}` |
| 55 | `info depth 4 multipv 3 score cp -1000 pv {pv}` | `info depth 4 multipv 3 score cp -1010 pv {pv}` |
| 56 | `info depth 4 multipv 4 score cp -1500 pv {pv}` | `info depth 4 multipv 4 score cp -1517 pv {pv}` |
| 57 | `info depth 4 multipv 5 score cp -1500 pv {pv}` | `info depth 4 multipv 5 score cp -1524 pv c5d4 a6a7 d4e4 a7a8q` |

</details>

#### `syzygy/search/lost-capture.uci`

<details><summary>4 records</summary>

| Line | Old | New |
|---|---|---|
| 44 | `info depth 1 multipv 1 score cp -200 tbhits 0 pv c5c6` | `info depth 1 multipv 1 score cp -277 tbhits 0 pv c5c6` |
| 45 | `info depth 2 multipv 1 score cp -700 tbhits {tbhits} pv {pv}` | `info depth 2 multipv 1 score cp -851 tbhits {tbhits} pv c5d4 a6a7` |
| 46 | `info depth 3 multipv 1 score cp -1000 tbhits {tbhits} pv {pv}` | `info depth 3 multipv 1 score cp -1010 tbhits {tbhits} pv {pv}` |
| 47 | `info depth 4 multipv 1 score cp -1500 tbhits {tbhits} pv {pv}` | `info depth 4 multipv 1 score cp -1517 tbhits {tbhits} pv {pv}` |

</details>

#### `syzygy/search/won-capture-castling-no-path.uci`

<details><summary>26 records</summary>

| Line | Old | New |
|---|---|---|
| 40 | `info depth 1 multipv 2 score cp 400 pv {pv}` | `info depth 1 multipv 2 score cp 259 pv e1e2` |
| 41 | `info depth 1 multipv 3 score cp 400 pv {pv}` | `info depth 1 multipv 3 score cp 256 pv e1d2` |
| 42 | `info depth 1 multipv 4 score cp 400 pv {pv}` | `info depth 1 multipv 4 score cp 252 pv e1f2` |
| 43 | `info depth 1 multipv 5 score cp 400 pv {pv}` | `info depth 1 multipv 5 score cp 235 pv e1d1` |
| 44 | `info depth 1 multipv 6 score cp 400 pv {pv}` | `info depth 1 multipv 6 score cp 234 pv {pv}` |
| 45 | `info depth 1 multipv 7 score cp 400 pv {pv}` | `info depth 1 multipv 7 score cp 234 pv {pv}` |
| 46 | `info depth 1 multipv 8 score cp -900 pv {pv}` | `info depth 1 multipv 8 score cp -939 pv h1g1 h2g1q e1e2` |
| 47 | `info depth 2 multipv 1 score cp 500 pv {pv}` | `info depth 2 multipv 1 score cp 500 pv e1e2 e8e7 h1h2` |
| 48 | `info depth 2 multipv 2 score cp 500 pv {pv}` | `info depth 2 multipv 2 score cp 497 pv e1d2 e8e7 h1h2` |
| 49 | `info depth 2 multipv 3 score cp 500 pv {pv}` | `info depth 2 multipv 3 score cp 493 pv e1f2 e8e7 h1h2` |
| 50 | `info depth 2 multipv 4 score cp 500 pv {pv}` | `info depth 2 multipv 4 score cp 476 pv {pv}` |
| 51 | `info depth 2 multipv 5 score cp 500 pv {pv}` | `info depth 2 multipv 5 score cp 476 pv {pv}` |
| 52 | `info depth 2 multipv 6 score cp 500 pv {pv}` | `info depth 2 multipv 6 score cp 466 pv h1h2 e8e7` |
| 53 | `info depth 2 multipv 7 score cp 400 pv {pv}` | `info depth 2 multipv 7 score cp 200 pv h1f1 e8e7` |
| 54 | `info depth 2 multipv 8 score cp -900 pv {pv}` | `info depth 2 multipv 8 score cp -939 pv h1g1 h2g1q e1e2` |
| 57 | `info depth 3 multipv 3 score cp 500 pv {pv}` | `info depth 3 multipv 3 score cp 497 pv e1d2 e8e7 h1h2` |
| 58 | `info depth 3 multipv 4 score cp 500 pv {pv}` | `info depth 3 multipv 4 score cp 493 pv e1f2 e8e7 h1h2` |
| 59 | `info depth 3 multipv 5 score cp 500 pv {pv}` | `info depth 3 multipv 5 score cp 476 pv {pv}` |
| 60 | `info depth 3 multipv 6 score cp 500 pv {pv}` | `info depth 3 multipv 6 score cp 476 pv {pv}` |
| 61 | `info depth 3 multipv 7 score cp 400 pv {pv}` | `info depth 3 multipv 7 score cp 234 pv h1f1 e8e7 e1e2` |
| 62 | `info depth 3 multipv 8 score cp -900 pv {pv}` | `info depth 3 multipv 8 score cp -939 pv h1g1 h2g1q e1e2` |
| 66 | `info depth 4 multipv 4 score cp 500 pv {pv}` | `info depth 4 multipv 4 score cp 492 pv {pv}` |
| 67 | `info depth 4 multipv 5 score cp 500 pv {pv}` | `info depth 4 multipv 5 score cp 492 pv {pv}` |
| 68 | `info depth 4 multipv 6 score cp 500 pv {pv}` | `info depth 4 multipv 6 score cp 492 pv {pv}` |
| 69 | `info depth 4 multipv 7 score cp 500 pv {pv}` | `info depth 4 multipv 7 score cp 454 pv {pv}` |
| 70 | `info depth 4 multipv 8 score cp -900 pv {pv}` | `info depth 4 multipv 8 score cp -966 pv h1g1 h2g1q e1e2 e8e7` |

</details>

#### `syzygy/search/won-capture-mate-no-path.uci`

<details><summary>138 records</summary>

| Line | Old | New |
|---|---|---|
| 40 | `info depth 1 multipv 1 score cp 1000 pv {pv}` | `info depth 1 multipv 1 score cp 1062 pv h5h7 a7b8` |
| 41 | `info depth 1 multipv 2 score cp 1000 pv {pv}` | `info depth 1 multipv 2 score cp 1053 pv f6f7 a7b6 h5h7` |
| 42 | `info depth 1 multipv 3 score cp 900 pv {pv}` | `info depth 1 multipv 3 score cp 982 pv h5c5` |
| 43 | `info depth 1 multipv 4 score cp 900 pv {pv}` | `info depth 1 multipv 4 score cp 976 pv h5f5` |
| 44 | `info depth 1 multipv 5 score cp 900 pv {pv}` | `info depth 1 multipv 5 score cp 975 pv {pv}` |
| 45 | `info depth 1 multipv 6 score cp 900 pv {pv}` | `info depth 1 multipv 6 score cp 975 pv {pv}` |
| 46 | `info depth 1 multipv 7 score cp 900 pv {pv}` | `info depth 1 multipv 7 score cp 975 pv {pv}` |
| 47 | `info depth 1 multipv 8 score cp 900 pv {pv}` | `info depth 1 multipv 8 score cp 973 pv {pv}` |
| 48 | `info depth 1 multipv 9 score cp 900 pv {pv}` | `info depth 1 multipv 9 score cp 973 pv {pv}` |
| 49 | `info depth 1 multipv 10 score cp 900 pv {pv}` | `info depth 1 multipv 10 score cp 973 pv {pv}` |
| 50 | `info depth 1 multipv 11 score cp 900 pv {pv}` | `info depth 1 multipv 11 score cp 973 pv {pv}` |
| 51 | `info depth 1 multipv 12 score cp 900 pv {pv}` | `info depth 1 multipv 12 score cp 970 pv {pv}` |
| 52 | `info depth 1 multipv 13 score cp 900 pv {pv}` | `info depth 1 multipv 13 score cp 970 pv {pv}` |
| 53 | `info depth 1 multipv 14 score cp 900 pv {pv}` | `info depth 1 multipv 14 score cp 970 pv {pv}` |
| 54 | `info depth 1 multipv 15 score cp 900 pv {pv}` | `info depth 1 multipv 15 score cp 970 pv {pv}` |
| 55 | `info depth 1 multipv 16 score cp 900 pv {pv}` | `info depth 1 multipv 16 score cp 969 pv {pv}` |
| 56 | `info depth 1 multipv 17 score cp 900 pv {pv}` | `info depth 1 multipv 17 score cp 969 pv {pv}` |
| 57 | `info depth 1 multipv 18 score cp 900 pv {pv}` | `info depth 1 multipv 18 score cp 968 pv h5g5` |
| 58 | `info depth 1 multipv 19 score cp 900 pv {pv}` | `info depth 1 multipv 19 score cp 965 pv c4d3` |
| 59 | `info depth 1 multipv 20 score cp 900 pv {pv}` | `info depth 1 multipv 20 score cp 963 pv f6h6` |
| 60 | `info depth 1 multipv 21 score cp 900 pv {pv}` | `info depth 1 multipv 21 score cp 961 pv c4c3` |
| 61 | `info depth 1 multipv 22 score cp 900 pv {pv}` | `info depth 1 multipv 22 score cp 957 pv {pv}` |
| 62 | `info depth 1 multipv 23 score cp 900 pv {pv}` | `info depth 1 multipv 23 score cp 957 pv {pv}` |
| 63 | `info depth 1 multipv 24 score cp 900 pv {pv}` | `info depth 1 multipv 24 score cp 957 pv {pv}` |
| 64 | `info depth 1 multipv 25 score cp 900 pv {pv}` | `info depth 1 multipv 25 score cp 955 pv {pv}` |
| 65 | `info depth 1 multipv 26 score cp 900 pv {pv}` | `info depth 1 multipv 26 score cp 955 pv {pv}` |
| 66 | `info depth 1 multipv 27 score cp 900 pv {pv}` | `info depth 1 multipv 27 score cp 953 pv {pv}` |
| 67 | `info depth 1 multipv 28 score cp 900 pv {pv}` | `info depth 1 multipv 28 score cp 953 pv {pv}` |
| 68 | `info depth 1 multipv 29 score cp 900 pv {pv}` | `info depth 1 multipv 29 score cp 952 pv c4b4` |
| 69 | `info depth 1 multipv 30 score cp 900 pv {pv}` | `info depth 1 multipv 30 score cp 951 pv h5h3` |
| 70 | `info depth 1 multipv 31 score cp 900 pv {pv}` | `info depth 1 multipv 31 score cp 950 pv c4b3` |
| 71 | `info depth 1 multipv 32 score cp 900 pv {pv}` | `info depth 1 multipv 32 score cp 949 pv h5h1` |
| 72 | `info depth 1 multipv 33 score cp 500 pv {pv}` | `info depth 1 multipv 33 score cp 551 pv f6a6 a7a6 h5h7` |
| 73 | `info depth 1 multipv 34 score cp 500 pv {pv}` | `info depth 1 multipv 34 score cp 536 pv f6b6 a7b6 h5h7` |
| 74 | `info depth 1 multipv 35 score cp 400 pv f6g6 h7g6` | `info depth 1 multipv 35 score cp 456 pv f6g6 h7g6` |
| 75 | `info depth 2 multipv 1 score cp 1000 pv {pv}` | `info depth 2 multipv 1 score cp 1062 pv h5h7 a7b8` |
| 76 | `info depth 2 multipv 2 score cp 1000 pv {pv}` | `info depth 2 multipv 2 score cp 1058 pv f6d6 h7h6 h5h6` |
| 77 | `info depth 2 multipv 3 score cp 1000 pv {pv}` | `info depth 2 multipv 3 score cp 1057 pv {pv}` |
| 78 | `info depth 2 multipv 4 score cp 1000 pv {pv}` | `info depth 2 multipv 4 score cp 1057 pv {pv}` |
| 79 | `info depth 2 multipv 5 score cp 1000 pv {pv}` | `info depth 2 multipv 5 score cp 1055 pv h5h6 a7b7 h6h7 b7c8` |
| 80 | `info depth 2 multipv 6 score cp 1000 pv {pv}` | `info depth 2 multipv 6 score cp 1054 pv {pv}` |
| 81 | `info depth 2 multipv 7 score cp 1000 pv {pv}` | `info depth 2 multipv 7 score cp 1054 pv {pv}` |
| 82 | `info depth 2 multipv 8 score cp 1000 pv {pv}` | `info depth 2 multipv 8 score cp 1053 pv {pv}` |
| 83 | `info depth 2 multipv 9 score cp 1000 pv {pv}` | `info depth 2 multipv 9 score cp 1053 pv {pv}` |
| 84 | `info depth 2 multipv 10 score cp 1000 pv {pv}` | `info depth 2 multipv 10 score cp 1051 pv {pv}` |
| 85 | `info depth 2 multipv 11 score cp 1000 pv {pv}` | `info depth 2 multipv 11 score cp 1051 pv {pv}` |
| 86 | `info depth 2 multipv 12 score cp 1000 pv {pv}` | `info depth 2 multipv 12 score cp 1051 pv {pv}` |
| 87 | `info depth 2 multipv 13 score cp 1000 pv {pv}` | `info depth 2 multipv 13 score cp 1051 pv {pv}` |
| 88 | `info depth 2 multipv 14 score cp 1000 pv {pv}` | `info depth 2 multipv 14 score cp 1049 pv c4d3 h7h6 h5h6` |
| 89 | `info depth 2 multipv 15 score cp 1000 pv {pv}` | `info depth 2 multipv 15 score cp 1045 pv c4c3 h7h6 h5h6` |
| 90 | `info depth 2 multipv 16 score cp 1000 pv {pv}` | `info depth 2 multipv 16 score cp 1041 pv f6f8 a7b7 h5h7 b7c6` |
| 91 | `info depth 2 multipv 17 score cp 1000 pv {pv}` | `info depth 2 multipv 17 score cp 1036 pv {pv}` |
| 92 | `info depth 2 multipv 18 score cp 1000 pv {pv}` | `info depth 2 multipv 18 score cp 1036 pv {pv}` |
| 93 | `info depth 2 multipv 19 score cp 1000 pv {pv}` | `info depth 2 multipv 19 score cp 1035 pv c4b3 h7h6 h5h6` |
| 94 | `info depth 2 multipv 20 score cp 1000 pv {pv}` | `info depth 2 multipv 20 score cp 1028 pv f6h6 a7b7 h6h7 b7c6` |
| 95 | `info depth 2 multipv 21 score cp 1000 pv {pv}` | `info depth 2 multipv 21 score cp 1024 pv f6f2 a7b7 h5h7 b7c6` |
| 96 | `info depth 2 multipv 22 score cp 1000 pv {pv}` | `info depth 2 multipv 22 score cp 1023 pv f6f4 a7b7 h5h7 b7c6` |
| 97 | `info depth 2 multipv 23 score cp 1000 pv {pv}` | `info depth 2 multipv 23 score cp 1020 pv f6f1 a7b7 h5h7 b7c6` |
| 98 | `info depth 2 multipv 24 score cp 1000 pv {pv}` | `info depth 2 multipv 24 score cp 1019 pv f6f3 a7b7 h5h7 b7c6` |
| 99 | `info depth 2 multipv 25 score cp 900 pv {pv}` | `info depth 2 multipv 25 score cp 995 pv h5b5 a7a8` |
| 100 | `info depth 2 multipv 26 score cp 900 pv {pv}` | `info depth 2 multipv 26 score cp 967 pv h5c5 a7b7` |
| 101 | `info depth 2 multipv 27 score cp 900 pv {pv}` | `info depth 2 multipv 27 score cp 962 pv h5f5 a7b7` |
| 102 | `info depth 2 multipv 28 score cp 900 pv {pv}` | `info depth 2 multipv 28 score cp 961 pv {pv}` |
| 103 | `info depth 2 multipv 29 score cp 900 pv {pv}` | `info depth 2 multipv 29 score cp 961 pv {pv}` |
| 104 | `info depth 2 multipv 30 score cp 900 pv {pv}` | `info depth 2 multipv 30 score cp 959 pv f6c6 a7b7` |
| 105 | `info depth 2 multipv 31 score cp 900 pv {pv}` | `info depth 2 multipv 31 score cp 955 pv h5a5 a7b7` |
| 106 | `info depth 2 multipv 32 score cp 900 pv {pv}` | `info depth 2 multipv 32 score cp 953 pv h5g5 a7b7` |
| 107 | `info depth 2 multipv 33 score cp 500 pv {pv}` | `info depth 2 multipv 33 score cp 551 pv f6a6 a7a6 h5h7` |
| 108 | `info depth 2 multipv 34 score cp 500 pv {pv}` | `info depth 2 multipv 34 score cp 536 pv f6b6 a7b6 h5h7` |
| 109 | `info depth 2 multipv 35 score cp 400 pv f6g6 h7g6` | `info depth 2 multipv 35 score cp 456 pv f6g6 h7g6` |
| 111 | `info depth 3 multipv 2 score cp 1000 pv {pv}` | `info depth 3 multipv 2 score cp 1071 pv f6f7 a7b8 h5h7` |
| 112 | `info depth 3 multipv 3 score cp 1000 pv {pv}` | `info depth 3 multipv 3 score cp 1066 pv c4c5 h7h6 f6f7 a7b8 h5h6` |
| 113 | `info depth 3 multipv 4 score cp 1000 pv {pv}` | `info depth 3 multipv 4 score cp 1063 pv c4b5 h7h6 f6f7 a7b8 h5h6` |
| 114 | `info depth 3 multipv 5 score cp 1000 pv {pv}` | `info depth 3 multipv 5 score cp 1062 pv h5h6 a7b8 h6h7` |
| 115 | `info depth 3 multipv 6 score cp 1000 pv {pv}` | `info depth 3 multipv 6 score cp 1060 pv f6d6 a7b7 h5h7 b7c8` |
| 116 | `info depth 3 multipv 7 score cp 1000 pv {pv}` | `info depth 3 multipv 7 score cp 1057 pv c4d5 h7h6 h5h6` |
| 117 | `info depth 3 multipv 8 score cp 1000 pv {pv}` | `info depth 3 multipv 8 score cp 1056 pv f6e6 a7b7 h5h7 b7c8` |
| 118 | `info depth 3 multipv 9 score cp 1000 pv {pv}` | `info depth 3 multipv 9 score cp 1053 pv c4d4 h7h6 h5h6` |
| 119 | `info depth 3 multipv 10 score cp 1000 pv {pv}` | `info depth 3 multipv 10 score cp 1051 pv {pv}` |
| 120 | `info depth 3 multipv 11 score cp 1000 pv {pv}` | `info depth 3 multipv 11 score cp 1051 pv {pv}` |
| 121 | `info depth 3 multipv 12 score cp 1000 pv {pv}` | `info depth 3 multipv 12 score cp 1051 pv {pv}` |
| 122 | `info depth 3 multipv 13 score cp 1000 pv {pv}` | `info depth 3 multipv 13 score cp 1051 pv {pv}` |
| 123 | `info depth 3 multipv 14 score cp 1000 pv {pv}` | `info depth 3 multipv 14 score cp 1049 pv c4d3 h7h6 h5h6` |
| 124 | `info depth 3 multipv 15 score cp 1000 pv {pv}` | `info depth 3 multipv 15 score cp 1048 pv h5b5 h7h6 f6h6` |
| 125 | `info depth 3 multipv 16 score cp 1000 pv {pv}` | `info depth 3 multipv 16 score cp 1045 pv c4c3 h7h6 h5h6` |
| 126 | `info depth 3 multipv 17 score cp 1000 pv {pv}` | `info depth 3 multipv 17 score cp 1043 pv {pv}` |
| 127 | `info depth 3 multipv 18 score cp 1000 pv {pv}` | `info depth 3 multipv 18 score cp 1043 pv {pv}` |
| 128 | `info depth 3 multipv 19 score cp 1000 pv {pv}` | `info depth 3 multipv 19 score cp 1043 pv {pv}` |
| 129 | `info depth 3 multipv 20 score cp 1000 pv {pv}` | `info depth 3 multipv 20 score cp 1043 pv {pv}` |
| 130 | `info depth 3 multipv 21 score cp 1000 pv {pv}` | `info depth 3 multipv 21 score cp 1043 pv {pv}` |
| 131 | `info depth 3 multipv 22 score cp 1000 pv {pv}` | `info depth 3 multipv 22 score cp 1043 pv {pv}` |
| 132 | `info depth 3 multipv 23 score cp 1000 pv {pv}` | `info depth 3 multipv 23 score cp 1039 pv c4b4 a7b7 h5h7 b7c8` |
| 133 | `info depth 3 multipv 24 score cp 1000 pv {pv}` | `info depth 3 multipv 24 score cp 1035 pv c4b3 h7h6 h5h6` |
| 134 | `info depth 3 multipv 25 score cp 1000 pv {pv}` | `info depth 3 multipv 25 score cp 1028 pv f6h6 a7b7 h6h7 b7c6` |
| 135 | `info depth 3 multipv 26 score cp 900 pv {pv}` | `info depth 3 multipv 26 score cp 990 pv h5c5 a7b8 f6f7` |
| 136 | `info depth 3 multipv 27 score cp 900 pv {pv}` | `info depth 3 multipv 27 score cp 989 pv h5d5 a7b8 d5d7` |
| 137 | `info depth 3 multipv 28 score cp 900 pv {pv}` | `info depth 3 multipv 28 score cp 985 pv h5f5 a7b8 f6f7` |
| 138 | `info depth 3 multipv 29 score cp 900 pv {pv}` | `info depth 3 multipv 29 score cp 984 pv h5e5 a7b8 f6f7` |
| 139 | `info depth 3 multipv 30 score cp 900 pv {pv}` | `info depth 3 multipv 30 score cp 982 pv h5g5 a7b8 g5c5` |
| 140 | `info depth 3 multipv 31 score cp 900 pv {pv}` | `info depth 3 multipv 31 score cp 973 pv f6c6 a7b7 h5c5` |
| 141 | `info depth 3 multipv 32 score cp 900 pv {pv}` | `info depth 3 multipv 32 score cp 967 pv h5a5 a7b7 a5c5` |
| 142 | `info depth 3 multipv 33 score cp 500 pv {pv}` | `info depth 3 multipv 33 score cp 551 pv f6a6 a7a6 h5h7` |
| 143 | `info depth 3 multipv 34 score cp 500 pv {pv}` | `info depth 3 multipv 34 score cp 536 pv f6b6 a7b6 h5h7` |
| 144 | `info depth 3 multipv 35 score cp 400 pv {pv}` | `info depth 3 multipv 35 score cp 468 pv f6g6 h7g6 h5c5` |
| 146 | `info depth 4 multipv 2 score cp 1000 pv {pv}` | `info depth 4 multipv 2 score cp 1069 pv {pv}` |
| 147 | `info depth 4 multipv 3 score cp 1000 pv {pv}` | `info depth 4 multipv 3 score cp 1067 pv f6f7 a7b8 f7d7 h7h6 h5h6` |
| 148 | `info depth 4 multipv 4 score cp 1000 pv {pv}` | `info depth 4 multipv 4 score cp 1064 pv h5h6 a7b8 f6f7 b8c8 h6h7` |
| 149 | `info depth 4 multipv 5 score cp 1000 pv {pv}` | `info depth 4 multipv 5 score cp 1063 pv c4b5 a7b8 f6f7 h7h6 h5h6` |
| 150 | `info depth 4 multipv 6 score cp 1000 pv {pv}` | `info depth 4 multipv 6 score cp 1060 pv f6d6 a7b7 h5h7 b7c8` |
| 151 | `info depth 4 multipv 7 score cp 1000 pv {pv}` | `info depth 4 multipv 7 score cp 1056 pv {pv}` |
| 152 | `info depth 4 multipv 8 score cp 1000 pv {pv}` | `info depth 4 multipv 8 score cp 1056 pv {pv}` |
| 153 | `info depth 4 multipv 9 score cp 1000 pv {pv}` | `info depth 4 multipv 9 score cp 1055 pv {pv}` |
| 154 | `info depth 4 multipv 10 score cp 1000 pv {pv}` | `info depth 4 multipv 10 score cp 1055 pv {pv}` |
| 155 | `info depth 4 multipv 11 score cp 1000 pv {pv}` | `info depth 4 multipv 11 score cp 1054 pv {pv}` |
| 156 | `info depth 4 multipv 12 score cp 1000 pv {pv}` | `info depth 4 multipv 12 score cp 1051 pv c4d4 h7h6 h5b5 h6h5 b5h5` |
| 157 | `info depth 4 multipv 13 score cp 1000 pv {pv}` | `info depth 4 multipv 13 score cp 1050 pv {pv}` |
| 158 | `info depth 4 multipv 14 score cp 1000 pv {pv}` | `info depth 4 multipv 14 score cp 1047 pv c4d3 h7h6 h5b5 h6h5 b5h5` |
| 159 | `info depth 4 multipv 15 score cp 1000 pv {pv}` | `info depth 4 multipv 15 score cp 1045 pv {pv}` |
| 160 | `info depth 4 multipv 16 score cp 1000 pv {pv}` | `info depth 4 multipv 16 score cp 1043 pv {pv}` |
| 161 | `info depth 4 multipv 17 score cp 1000 pv {pv}` | `info depth 4 multipv 17 score cp 1043 pv {pv}` |
| 162 | `info depth 4 multipv 18 score cp 1000 pv {pv}` | `info depth 4 multipv 18 score cp 1043 pv {pv}` |
| 163 | `info depth 4 multipv 19 score cp 1000 pv {pv}` | `info depth 4 multipv 19 score cp 1043 pv {pv}` |
| 164 | `info depth 4 multipv 20 score cp 1000 pv {pv}` | `info depth 4 multipv 20 score cp 1043 pv {pv}` |
| 165 | `info depth 4 multipv 21 score cp 1000 pv {pv}` | `info depth 4 multipv 21 score cp 1043 pv {pv}` |
| 166 | `info depth 4 multipv 22 score cp 1000 pv {pv}` | `info depth 4 multipv 22 score cp 1043 pv {pv}` |
| 167 | `info depth 4 multipv 23 score cp 1000 pv {pv}` | `info depth 4 multipv 23 score cp 1042 pv {pv}` |
| 168 | `info depth 4 multipv 24 score cp 1000 pv {pv}` | `info depth 4 multipv 24 score cp 1042 pv {pv}` |
| 169 | `info depth 4 multipv 25 score cp 1000 pv {pv}` | `info depth 4 multipv 25 score cp 1042 pv {pv}` |
| 170 | `info depth 4 multipv 26 score cp 1000 pv {pv}` | `info depth 4 multipv 26 score cp 1042 pv {pv}` |
| 171 | `info depth 4 multipv 27 score cp 1000 pv {pv}` | `info depth 4 multipv 27 score cp 1042 pv {pv}` |
| 172 | `info depth 4 multipv 28 score cp 1000 pv {pv}` | `info depth 4 multipv 28 score cp 1042 pv {pv}` |
| 173 | `info depth 4 multipv 29 score cp 1000 pv {pv}` | `info depth 4 multipv 29 score cp 1042 pv {pv}` |
| 174 | `info depth 4 multipv 30 score cp 1000 pv {pv}` | `info depth 4 multipv 30 score cp 1038 pv {pv}` |
| 175 | `info depth 4 multipv 31 score cp 1000 pv {pv}` | `info depth 4 multipv 31 score cp 1038 pv {pv}` |
| 176 | `info depth 4 multipv 32 score cp 1000 pv {pv}` | `info depth 4 multipv 32 score cp 1038 pv {pv}` |
| 177 | `info depth 4 multipv 33 score cp 500 pv {pv}` | `info depth 4 multipv 33 score cp 538 pv f6a6 a7a6 c4c5 h7h6 h5h6 a6b7` |
| 178 | `info depth 4 multipv 34 score cp 500 pv {pv}` | `info depth 4 multipv 34 score cp 527 pv f6b6 a7b6 c4d5 h7h6 h5h6 b6c7` |
| 179 | `info depth 4 multipv 35 score cp 500 pv {pv}` | `info depth 4 multipv 35 score cp 523 pv f6g6 h7g6 h5g5 a7b6 g5g6 b6c7` |

</details>

#### `syzygy/search/won-capture-mate.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 46 | `info depth 1 multipv 1 score cp 1000 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 1062 tbhits 0 pv h5h7 a7b8` |

</details>

#### `syzygy/search/won-capture-no-path.uci`

<details><summary>57 records</summary>

| Line | Old | New |
|---|---|---|
| 39 | `info depth 1 multipv 1 score cp 300 pv {pv}` | `info depth 1 multipv 1 score cp 314 pv f2d3` |
| 40 | `info depth 1 multipv 2 score cp 300 pv {pv}` | `info depth 1 multipv 2 score cp 311 pv f2e4 g3f4` |
| 41 | `info depth 1 multipv 3 score cp 300 pv {pv}` | `info depth 1 multipv 3 score cp 275 pv d4e3` |
| 42 | `info depth 1 multipv 4 score cp 300 pv {pv}` | `info depth 1 multipv 4 score cp 274 pv f2d1` |
| 43 | `info depth 1 multipv 5 score cp 300 pv {pv}` | `info depth 1 multipv 5 score cp 189 pv f2h1 g3f4` |
| 44 | `info depth 1 multipv 6 score cp 100 pv {pv}` | `info depth 1 multipv 6 score cp 130 pv f2h3 g3h3 d4e5` |
| 45 | `info depth 1 multipv 7 score cp 100 pv {pv}` | `info depth 1 multipv 7 score cp 117 pv {pv}` |
| 46 | `info depth 1 multipv 8 score cp 100 pv {pv}` | `info depth 1 multipv 8 score cp 117 pv {pv}` |
| 47 | `info depth 1 multipv 9 score cp 100 pv {pv}` | `info depth 1 multipv 9 score cp 117 pv {pv}` |
| 48 | `info depth 1 multipv 10 score cp 100 pv {pv}` | `info depth 1 multipv 10 score cp 112 pv f2g4 g3g4 d4e5` |
| 49 | `info depth 1 multipv 11 score cp 0 pv {pv}` | `info depth 1 multipv 11 score cp 22 pv d4c4 g3f2` |
| 50 | `info depth 1 multipv 12 score cp 0 pv {pv}` | `info depth 1 multipv 12 score cp 21 pv d4c3 g3f2` |
| 51 | `info depth 1 multipv 13 score cp 0 pv {pv}` | `info depth 1 multipv 13 score cp 19 pv d4c5 g3f2` |
| 52 | `info depth 1 multipv 14 score cp 0 pv {pv}` | `info depth 1 multipv 14 score cp 13 pv d4d3 g3f2` |
| 53 | `info depth 2 multipv 1 score cp 400 pv {pv}` | `info depth 2 multipv 1 score cp 398 pv {pv}` |
| 54 | `info depth 2 multipv 2 score cp 300 pv {pv}` | `info depth 2 multipv 2 score cp 311 pv f2e4 g3f4` |
| 55 | `info depth 2 multipv 3 score cp 300 pv {pv}` | `info depth 2 multipv 3 score cp 285 pv d4e3 g3g2` |
| 56 | `info depth 2 multipv 4 score cp 300 pv {pv}` | `info depth 2 multipv 4 score cp 260 pv f2d1 g3f4` |
| 57 | `info depth 2 multipv 5 score cp 300 pv {pv}` | `info depth 2 multipv 5 score cp 189 pv f2h1 g3f4` |
| 58 | `info depth 2 multipv 6 score cp 100 pv {pv}` | `info depth 2 multipv 6 score cp 130 pv f2h3 g3h3 d4e5` |
| 59 | `info depth 2 multipv 7 score cp 100 pv {pv}` | `info depth 2 multipv 7 score cp 117 pv {pv}` |
| 60 | `info depth 2 multipv 8 score cp 100 pv {pv}` | `info depth 2 multipv 8 score cp 117 pv {pv}` |
| 61 | `info depth 2 multipv 9 score cp 100 pv {pv}` | `info depth 2 multipv 9 score cp 117 pv {pv}` |
| 62 | `info depth 2 multipv 10 score cp 100 pv {pv}` | `info depth 2 multipv 10 score cp 112 pv f2g4 g3g4 d4e5` |
| 63 | `info depth 2 multipv 11 score cp 0 pv {pv}` | `info depth 2 multipv 11 score cp 22 pv d4c4 g3f2` |
| 64 | `info depth 2 multipv 12 score cp 0 pv {pv}` | `info depth 2 multipv 12 score cp 21 pv d4c3 g3f2` |
| 65 | `info depth 2 multipv 13 score cp 0 pv {pv}` | `info depth 2 multipv 13 score cp 19 pv d4c5 g3f2` |
| 66 | `info depth 2 multipv 14 score cp 0 pv {pv}` | `info depth 2 multipv 14 score cp 13 pv d4d3 g3f2` |
| 67 | `info depth 3 multipv 1 score cp 400 pv {pv}` | `info depth 3 multipv 1 score cp 398 pv {pv}` |
| 68 | `info depth 3 multipv 2 score cp 300 pv {pv}` | `info depth 3 multipv 2 score cp 329 pv d4e3 g3g2 f2e4` |
| 69 | `info depth 3 multipv 3 score cp 300 pv {pv}` | `info depth 3 multipv 3 score cp 308 pv f2e4 g3f4 d4d5` |
| 70 | `info depth 3 multipv 4 score cp 300 pv {pv}` | `info depth 3 multipv 4 score cp 300 pv f2d1 g3f4 d1c3` |
| 71 | `info depth 3 multipv 5 score cp 100 pv {pv}` | `info depth 3 multipv 5 score cp 164 pv {pv}` |
| 72 | `info depth 3 multipv 6 score cp 100 pv {pv}` | `info depth 3 multipv 6 score cp 130 pv f2h3 g3h3 d4e5` |
| 73 | `info depth 3 multipv 7 score cp 100 pv {pv}` | `info depth 3 multipv 7 score cp 123 pv d4e5 g3f2 e5f4` |
| 74 | `info depth 3 multipv 8 score cp 100 pv {pv}` | `info depth 3 multipv 8 score cp 117 pv {pv}` |
| 75 | `info depth 3 multipv 9 score cp 100 pv {pv}` | `info depth 3 multipv 9 score cp 117 pv {pv}` |
| 76 | `info depth 3 multipv 10 score cp 100 pv {pv}` | `info depth 3 multipv 10 score cp 112 pv f2g4 g3g4 d4e5` |
| 77 | `info depth 3 multipv 11 score cp 0 pv {pv}` | `info depth 3 multipv 11 score cp 25 pv {pv}` |
| 78 | `info depth 3 multipv 12 score cp 0 pv {pv}` | `info depth 3 multipv 12 score cp 25 pv {pv}` |
| 79 | `info depth 3 multipv 13 score cp 0 pv {pv}` | `info depth 3 multipv 13 score cp 25 pv {pv}` |
| 80 | `info depth 3 multipv 14 score cp 0 pv {pv}` | `info depth 3 multipv 14 score cp 25 pv {pv}` |
| 81 | `info depth 4 multipv 1 score cp 400 pv {pv}` | `info depth 4 multipv 1 score cp 403 pv {pv}` |
| 82 | `info depth 4 multipv 2 score cp 400 pv {pv}` | `info depth 4 multipv 2 score cp 393 pv {pv}` |
| 83 | `info depth 4 multipv 3 score cp 400 pv {pv}` | `info depth 4 multipv 3 score cp 387 pv {pv}` |
| 84 | `info depth 4 multipv 4 score cp 400 pv {pv}` | `info depth 4 multipv 4 score cp 347 pv {pv}` |
| 85 | `info depth 4 multipv 5 score cp 100 pv {pv}` | `info depth 4 multipv 5 score cp 164 pv {pv}` |
| 86 | `info depth 4 multipv 6 score cp 100 pv {pv}` | `info depth 4 multipv 6 score cp 113 pv d4e5 g3f2 e5f4 f2e2` |
| 87 | `info depth 4 multipv 7 score cp 100 pv {pv}` | `info depth 4 multipv 7 score cp 112 pv {pv}` |
| 88 | `info depth 4 multipv 8 score cp 100 pv {pv}` | `info depth 4 multipv 8 score cp 107 pv {pv}` |
| 89 | `info depth 4 multipv 9 score cp 100 pv {pv}` | `info depth 4 multipv 9 score cp 107 pv {pv}` |
| 90 | `info depth 4 multipv 10 score cp 100 pv {pv}` | `info depth 4 multipv 10 score cp 107 pv {pv}` |
| 91 | `info depth 4 multipv 11 score cp 100 pv {pv}` | `info depth 4 multipv 11 score cp 105 pv {pv}` |
| 92 | `info depth 4 multipv 12 score cp 100 pv {pv}` | `info depth 4 multipv 12 score cp 105 pv {pv}` |
| 93 | `info depth 4 multipv 13 score cp 100 pv {pv}` | `info depth 4 multipv 13 score cp 105 pv {pv}` |
| 94 | `info depth 4 multipv 14 score cp 100 pv {pv}` | `info depth 4 multipv 14 score cp 95 pv {pv}` |
| 95 | `bestmove {legal}` | `bestmove f2e4` |

</details>

#### `syzygy/search/won-capture.uci`

<details><summary>1 records</summary>

| Line | Old | New |
|---|---|---|
| 45 | `info depth 1 multipv 1 score cp 300 tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 314 tbhits 0 pv f2d3` |

</details>

#### `syzygy/tbhits.uci`

<details><summary>3 records</summary>

| Line | Old | New |
|---|---|---|
| 17 | `info depth 1 multipv 1 score cp 0 nodes 20 nps {nps} pv {pv}` | `info depth 1 multipv 1 score cp 36 nodes 20 nps {nps} pv {pv}` |
| 22 | `info depth 1 multipv 1 score cp 0 nodes 20 nps {nps} tbhits 0 pv {pv}` | `info depth 1 multipv 1 score cp 36 nodes 20 nps {nps} tbhits 0 pv {pv}` |
| 26 | `info depth 1 multipv 1 score cp 0 nodes 20 nps {nps} pv {pv}` | `info depth 1 multipv 1 score cp 36 nodes 20 nps {nps} pv {pv}` |

</details>


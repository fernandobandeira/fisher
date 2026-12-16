# Runner and transcript fixtures under PeSTO's tables

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4. The tests of the transcript runner (`crates/fisher/tests/`)
and four tests of `uci` hand-write engine output, or expect fisher's, with
scores the material count produces. Once the replays evaluate by PeSTO's
tables (`EVALUATE_BY_TABLES`) and the search does too, those scores change.
This page lists the successors and where each value came from. It is kept
apart from the README's sections so that it lands on its own. The 85
session tests of `transcript_documents` read the sessions that other parts
of fisher-b2e.3 restage, and are not here.

Every value is either the evaluation at the end of a hand-written variation,
from `pesto.py`, or the score of fisher's real search at depth 1 or 2, from
`../searchmoves/reference.py --past-the-horizon --evaluation=tables`. None
came from fisher. The material column below is the material count at the
end of each variation, from `material` in `../searchmoves/reference.py`, and
reproduces every literal of today.

| Position and variation | Material count | Tables |
|---|---|---|
| startpos e2e4 / d2d4 / g1f3 (depth 1) | 0 | 32 / 35 / 36 |
| startpos e2e4 e7e5, d2d4 d7d5 | 0 | 0 (each is its own mirror) |
| startpos e2e4 d7d5 | 0 | -3 |
| startpos e2e4 e7e5 g1f3; then b8c6 | 0; 0 | 36; 3 |
| startpos e2e4 d7d5 e4d5; d2d4 d7d5 g1f3 | 100; 0 | 95; 36 |
| opening 4 from its FEN, a2b1 | 1400 | 1433 |
| `8/8/8/4k3/8/8/2r5/2R1K2Q w - - 99 80` c1c2 | 1400 | 1385 |
| `7k/8/2p5/3p4/8/8/8/3Q3K w` d1d5 c6d5 | -100 | -87 |
| `r5k1/8/8/3p2p1/7n/8/8/1K5Q w` h1d5 g8h7 d5a8 | 500 | 555 |
| `8/8/2p5/8/8/8/k7/4K3 b` c6c5 | 100 | 107 |
| `8/k6p/5R2/7R/2K5/8/8/8 w` h5h7 a7b8 | 1000 | 1062 |
| `8/8/P1R5/2k4P/7K/8/8/8 b` c5b5 a6a7 b5c6 a7a8q c6b5 | -1000 | -1026 |
| `8/8/4p3/4P3/3k4/6K1/5n2/8 b` d4e5 g3f2; d4e5 at the horizon | 100; 400 | 117; 373 |
| fisher's search, startpos depth 1, MultiPV 2 | 0, 0 | g1f3 36, d2d4 35 |
| fisher's search, `7k/8/5K1Q/8/8/8/8/8 b` depth 1 | -900 | -1022 |
| fisher's search, the fork `3r3k/6p1/8/1p4N1/N7/3P4/8/7K b` | b5a4 300; d8d3 100, four replies | b5a4 337; d8d3 103, a4c5 alone |
| fisher's search, `8/8/4p3/4P3/3k4/6K1/5n2/8 b` limit 3, depth 2 | 400 | 398 |

## Successors

Each is named `<check>_under_the_tables`, except one: the successor of
`past_the_horizon::a_capture_taken_back_past_the_depth_ends_where_the_material_is_the_score`
is `…_ends_where_the_evaluation_is_the_score`. Each carries `#[ignore = "fisher-b2e.4
activates it: ..."]` and runs the body of the check it replaces with the
values above. Run with `--ignored`, all 26 fail on today's search. On a
scratch tree whose search and replays evaluate by the tables (not
committed), all 26 pass and the checks they replace fail.

- `crates/fisher/tests/transcripts.rs` (20):
  - the replays of hand-written variations (18): `a_record_with_seldepth_…`,
    `bestmove_comparison_…`, `checks_every_variation_…`,
    `rejects_variations_in_the_wrong_score_order`, `a_command_sent_during_…`,
    the three replays of `QUIET_VARIATION` (with
    `QUIET_VARIATION_SCORES_UNDER_THE_TABLES`), the third occurrence, the
    halfmove clock of 100, the four Syzygy replays, the root above the
    probe limit, and the three replays past the horizon;
  - fisher's real search (2): `multipv_setoption_uses_stockfish_whitespace`
    and the castling alias.

  Under the tables the starting position's e2e4 and d2d4 no longer tie, so
  `checks_every_variation_…` puts d2d4 (cp 35) first and e2e4 (cp 32)
  second. It keeps the tie that the check rests on, a bestmove naming the
  second of two equal variations, with b2b3 and h2h4, which both score cp
  -3.
- `crates/fisher/tests/support/scripted_transcripts.rs` (2): the fixture
  files staged in [`uci-runner/`](../uci-runner/). Every scripted line the
  runner replays scores its variation as the evaluation at its end, and each
  literal score of the transcripts follows it: e2e4 cp 32, d2d4 cp 35, e2e4
  e7e5 and d2d4 d7d5 cp 0, e2e4 d7d5 cp -3. In `ponder-move.json` that is
  every case with a variation (ten); in the two MultiPV cases the depth-1
  variations swap places, d2d4 first, since they no longer tie. In
  `repeated-searched-info.json` it is five cases; lines above depth 4 or
  without a variation are unchanged. Each rejected case of both files also
  names the error it must be rejected with (`error`), and the harness now
  checks it: a case that is rejected, but for another reason, fails. GPT-6.2
  Astra found six ponder cases that passed under the tables only because
  their first e2e4 line scored 0; with a scripted line of one of them put
  back at 0, the staged check fails. The errors were read from the runner's
  rejections on the scratch tree and each matches its case's `reason`.
- `crates/uci/tests/threaded_session.rs` (3): the fork at depths 1 and 2
  (`FORK_SCORES_UNDER_THE_TABLES`), as `deepening`'s successors of #280 have
  it.
- `crates/uci/src/session/tests/syzygy.rs` (1): with a probe limit of 3
  the four pieces are not probed, so depth 2 is the search's own score, cp
  398.

In all, 20 + 2 + 3 + 1 = 26 successors.

## Activation

This is step 6 of the [README's activation](README.md#activation). Step 3 of
the README moved `uci-runner/ponder-move.json` and
`uci-runner/repeated-searched-info.json` over their namesakes in
`verification/expectations/uci-runner/`. In
`crates/fisher/tests/support/scripted_transcripts.rs`, fisher-b2e.4 deletes:
- the staged wrappers `ponder_move_fixtures_under_the_tables` and
  `repeated_searched_info_fixtures_under_the_tables`;
- the constant `UNDER_THE_TABLES`.

The original wrappers `ponder_move_fixtures` and
`repeated_searched_info_fixtures` stay, and read the moved files.

The other 24 successors above follow the rule for a successor, in step 9 of
the README. Step 10 then deletes the values that only the checks they
replace read: `QUIET_VARIATION_SCORES` in `transcripts.rs` and `FORK_SCORES`
in `threaded_session.rs`.

## Not here

- `a_second_occurrence_after_the_root_ends_a_variation_with_score_0` and
  `checks_the_staged_second_occurrence` rest on the second-occurrence
  fortress, restaged in
  [uci/README.md](uci/README.md#the-fortress-tests-of-search-and-fisher).
- The 85 tests of `transcript_documents` read the sessions of
  `../uci/sessions/`, restaged in [uci/](uci/README.md) and moved by step 3 of the
  README.

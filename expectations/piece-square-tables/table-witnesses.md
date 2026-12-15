# Witnesses of the table checks under PeSTO's tables

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4. The checks of the transposition table in `search`
(`crates/search/src/tests/table_positions*`) and one check of carried
rankings (`past_the_horizon/moved.rs`) rest on positions that tie moves,
or whose scores they state. By the material count those positions hold. Under
PeSTO's tables (fisher-r6y D162 to D166) some ties go and the scores change.
This page lists what changed, where each new position and value came from,
and what fisher-b2e.4 does with them. It belongs with the section
"Successors in the tests of `search` and `deepening`" of [README.md](README.md),
in the stack that adds that section, and is kept apart so that it lands on
its own.

Every position was chosen with `../searchmoves/reference.py
--past-the-horizon --evaluation=tables` (python-chess 1.11.2, Python 3.9.6):
a seeded search over small positions for the property each check states,
and the values printed by the same reference. None came from fisher's
search. Each check then states its property with the references of the tests
of `search` (plain minimax past the horizon, D35), which is how the
successors are judged once the search evaluates by the tables.

## Holding under either evaluation (today's checks moved now)

| Constant or check | Before | Now | Why it holds either way |
|---|---|---|---|
| `TWO_CAPTURES` (and so `WINDOW_AT_THE_ROOT`, `BOUND_AT_ALPHA`) | `4k3/8/8/3p2p1/8/7N/8/3RK3 w`, d1d5 and h3g5 tie | `8/8/RN2P3/8/p3p1K1/8/8/5k2 w`: a6a4 and b6a4 alone tie at depth 1, the rook's first in legal order; places 2 and 3 tie at depth 3 behind e6e7; the first variation to three plies is three plies long | reference.py under each evaluation: cp 800 for both captures, then e6e7 cp 1500 and the captures cp 800 at depth 3, by the material count; cp 834, then cp 1542 and 858, under the tables |
| `WINDOW_BELOW_THE_ROOT` | the two captures and the free queen, whose quiet moves tied by the material count alone | `8/8/1P4P1/8/3P4/4k3/8/K7 w` (after g6g7, Black's quiet e3e4 and e3d3 tie with two plies left) and `8/6r1/8/K7/1B2k3/8/1P6/8 w` (after b4c3, g7g2 and g7g1 tie) | checked by `a_reported_variation_passes_through_two_tied_quiet_moves` on today's search and on the scratch tree that evaluates by the tables |
| `CLOCK_SET_BACK_LEVEL` (`with_scores/sequence.rs`) | `4k1r1/1p6/8/8/8/8/7P/R3K3 w - - 99 80`: holds 0 after a1a2 b7b6 by the material count, 4 under the tables | `B3k3/1p6/8/3P4/2r5/3b4/8/R3K3 w - - 99 80`: holds 0 there, at the horizon and past it, under each evaluation, and White has no capture | reference.py, both forms, both evaluations |
| the node budget of `an_interrupted_search_leaves_nothing_false_below_it_past_the_horizon` | measured: 309,841 in all, 133 in the largest search (×4) | measured by GPT-6.2 Astra in the review of #284: 1,272,360 in all under the tables, and the largest search kept at 133 (×4) | by the material count the check plays 309,841 nodes and at most 133 in one search; under the tables 1,272,360 and at most 278. The total grows past four times the material count's; the largest search stays within 532. The budget is a hang guard, not a value the check compares |

## Successors (ignored until fisher-b2e.4)

Each successor is named `<check>_under_the_tables`, carries `#[ignore =
"fisher-b2e.4 activates it: ..."]`, and runs the body of the check it
replaces with the constants below. Run with `--ignored`, every one fails on
today's search. On a scratch tree whose search evaluates by the tables (as
for the other parts of fisher-b2e.3; not committed), every one passes and
the check it replaces fails.

| Successor constant | Value under the tables | Checks that read it |
|---|---|---|
| `DEEPER_ENTRY_UNDER_THE_TABLES` (replaces `DEEPER_ENTRY_PAST_THE_HORIZON`) | the same position `7k/8/8/8/3p1n2/8/8/3R2K1 w`: to two plies d1f1 alone, cp 104, quiet, leaving Black no capture and no check; to one ply Rxd4 alone, cp 222, and d1f1 cp 109; Rxd4 cp 0 to two plies (a knight against a king) | `a_deeper_entry_scores_its_position_differently`, `table_move_cutoff`'s two checks, `table_entries::a_fail_low_keeps_the_move_of_an_existing_entry_past_the_horizon`, `with_table::the_table_move_is_tried_before_a_capture_past_the_horizon` |
| `LOSING_CAPTURE_BEST_UNDER_THE_TABLES` (replaces `LOSING_CAPTURE_BEST`) | Kc2 alone keeps the pawn best, cp -397, and Kb1 scores -402 (both tied at -400); after either Rxb2+ is still Black's only capture and scores 0, and Black's best reply is cp 397 after Kc2 and 402 after Kb1. `LOSING_CAPTURE_AFTER` keeps both moves, for the sequences of `with_scores` | `black_s_only_capture_loses_the_rook_after_the_moves_that_keep_the_pawn` |
| `TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES`, `KEPT_PREFIX_UNDER_THE_TABLES`, `EARLIER_TIED_REPLY_UNDER_THE_TABLES` | `8/3pk3/8/8/6K1/8/8/7N w`: D73 keeps h1f2 at depths 3 and 4 (h1f2 and h1g3 tie at cp 158 at depth 1, h1g3 alone at 150 at depth 2, h1f2 alone at 184 at depth 3, both at 181 at depth 4); after h1f2, e7e6 alone is best with two plies left; with three, the quiet e7d6 and e7e6 tie at cp -181 for Black and e7d6 comes first in legal order. By the material count every quiet king move ties there | `the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie`, and `after_the_root_move_an_earlier_quiet_reply_ties_the_previous_variation_s_reply_past_the_horizon` (its successor uses the reference without cutoffs, which finishes this endgame in every build) |
| `LOSES_PRIORITY_UNDER_THE_TABLES`, `LOSES_PRIORITY_RANKINGS_UNDER_THE_TABLES` (`moved.rs`) | `8/2Pk4/8/8/7K/1p6/8/8 b`: d7c7 alone best at depth 1 (cp 209, b3b2 second at 39); at depth 2 b3b2 alone (cp 257), and d7c8 and d7c7 tie at cp 172 with d7c8 first in legal order. The old witness's ranking no longer shows the rule | `a_previous_best_loses_priority_in_the_reference_s_ranking` |
| the expected message of `with_scores::sequence::a_variation_that_passes_through_a_draw_by_rule_is_checked_after_it` | after a1a2 b7b6 plain minimax holds 435 (e1e2 alone), not 400 | that check |

**Note of 2026-12-15, on the last row.** The name
`a_variation_that_passes_through_a_draw_by_rule_is_checked_after_it` and
the 435 record what was staged and activated.
[Pull request #342](https://github.com/fernandobandeira/fisher/pull/342)
(`7425eeb1`) replaced that check with the
[two clock tests](https://github.com/fernandobandeira/fisher/blob/7425eeb10b7755f957c4e77653806ad55d3feec8/crates/search/src/tests/table_positions/with_scores/sequence.rs#L806-L819)
of `with_scores/sequence.rs`:
`a_variation_stops_at_the_fifty_move_rule_before_a_pawn_move` and the same
name ending in `_with_level_material`. In both, a1a2 reaches the fifty-move
draw at ply 1, and the replay rejects the continuation b7b6 before it can
reset the halfmove clock. The check no longer reaches the score at ply 2.

The tie successor's node budget comes from the reference too: it plays 10,
97, 950 and 7,086 moves at depths 1 to 4 at the new position, so one `go`
plays at most 8,143 whatever its order of moves.

## Activation

This is step 4 of the [README's activation](README.md#activation). These
checks keep their names and take their successors' values; the rule for a
successor does not apply to them. In `crates/search/src/tests/`, fisher-b2e.4:

1. gives each constant the value of its successor, and keeps its name:

   | Constant | File | Takes the value of |
   |---|---|---|
   | `DEEPER_ENTRY_PAST_THE_HORIZON` | `table_positions.rs` | `DEEPER_ENTRY_UNDER_THE_TABLES` |
   | `LOSING_CAPTURE_BEST` | `table_positions.rs` | `LOSING_CAPTURE_BEST_UNDER_THE_TABLES` |
   | `TIE_AFTER_THE_PREVIOUS_VARIATION` | `table_positions.rs` | `TIE_AFTER_THE_PREVIOUS_VARIATION_UNDER_THE_TABLES` |
   | `KEPT_PREFIX` | `table_positions.rs` | `KEPT_PREFIX_UNDER_THE_TABLES` |
   | `EARLIER_TIED_REPLY` | `table_positions.rs` | `EARLIER_TIED_REPLY_UNDER_THE_TABLES` |
   | `LOSES_PRIORITY` | `past_the_horizon/moved.rs` | `LOSES_PRIORITY_UNDER_THE_TABLES` |
   | `LOSES_PRIORITY_RANKINGS` | `past_the_horizon/moved.rs` | `LOSES_PRIORITY_RANKINGS_UNDER_THE_TABLES` |

   `LOSING_CAPTURE_AFTER` and its upside-down copy stay as they are, with
   both moves;
2. in `table_positions.rs`, gives `the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie`
   its successor's budget: `release_budget(8_143)` in place of
   `measured_budget(202_537, 166_974)`, which was measured at the old
   witness;
3. in `table_positions/with_scores/sequence.rs`, makes
   `a_variation_that_passes_through_a_draw_by_rule_is_checked_after_it`
   pass 435, not 400;
4. deletes the ten successors:
   - in `table_positions.rs`: `a_deeper_entry_scores_its_position_differently_under_the_tables`,
     `black_s_only_capture_loses_the_rook_after_the_moves_that_keep_the_pawn_under_the_tables`,
     `after_the_root_move_an_earlier_quiet_reply_ties_the_previous_variation_s_reply_under_the_tables`
     and `the_table_move_that_follows_the_previous_variation_keeps_its_place_in_a_tie_under_the_tables`;
   - in `table_positions/table_entries.rs`: `a_fail_low_keeps_the_move_of_an_existing_entry_under_the_tables`;
   - in `table_positions/table_move_cutoff.rs`: `a_quiet_table_move_that_causes_a_cutoff_becomes_a_killer_move_under_the_tables`
     and `a_table_move_that_captures_does_not_become_a_killer_move_under_the_tables`;
   - in `table_positions/with_table.rs`: `the_table_move_is_tried_before_a_capture_under_the_tables`;
   - in `table_positions/with_scores/sequence.rs`: `a_variation_that_passes_through_a_draw_by_rule_is_checked_after_it_under_the_tables`;
   - in `past_the_horizon/moved.rs`: `a_previous_best_loses_priority_in_the_reference_s_ranking_under_the_tables`;
5. deletes the seven `_UNDER_THE_TABLES` constants of step 1;
6. removes `DEEPER_ENTRY_UNDER_THE_TABLES` from the `use super::{…}` of
   `table_positions/table_entries.rs`, `table_positions/table_move_cutoff.rs`
   and `table_positions/with_table.rs`.

The checks then read the new witnesses under their old names. The fortress
successors of `with_table.rs` and `moved.rs` are not among the ten: they
follow the rule for a successor (step 9 of the README). Rehearsed with the
whole activation on 2026-12-06 (the README has the counts): every check of
`table_positions` and `moved.rs` passes in debug, and so do the 14 release
checks that `scripts/check` names.

## Not here

- `with_table::below_the_root_the_position_entered_counts_for_the_second_occurrence`
  rests on the second-occurrence fortress, restaged in
  [uci/README.md](uci/README.md#the-fortress-tests-of-search-and-fisher).

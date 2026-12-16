# Roots written into the draws and Syzygy checks, under PeSTO's tables

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4. These checks of `search` hold their expected values inline, not
in a staged file. They read nothing the session stack (#272 to #279)
restages. Their scores are the material count's where the reference scores
a position by its evaluation. Every new value comes from
`../searchmoves/reference.py --evaluation=tables`, at the horizon or past it
as the check's reference is, or from `pesto.py`. None came from fisher.

## Successors (ignored until fisher-b2e.4)

| Check (successor: `_under_the_tables` added) | Material count | Tables | From |
|---|---|---|---|
| `draws::staged::the_reference_passes_the_checks_of_the_roots`, with `ROOTS_UNDER_THE_TABLES` | Ra8 at the horizon cp 500; Rxc2 cp 1400 at depths 1 and 2 | cp 585; cp 1385 at depth 1, cp 1375 at depth 2 (c1c2 e5f4), from the clock of 100 and from the third occurrence alike | pesto.py after a1a8; reference.py at the horizon |
| `draws::staged::a_search_that_draws_at_a_clock_of_100_before_checkmate_fails` | "…not cp 500" | "…not cp 585" | the same |
| `draws::staged::a_search_that_scores_the_root_as_a_draw_fails` | "…not cp 1400" four times | "…not cp 1385" at depth 1, "…not cp 1375" at depth 2 | the same |
| `syzygy::depth_zero_neither_ranks_nor_reads_the_tables`, `syzygy::past_the_horizon::kept_depth_zero` | cp 200 | cp 234 | pesto.py on `8/8/3R4/1n6/8/5K1k/8/8 w` |
| `syzygy::past_the_horizon::kept_unbeaten_table_win` | best searched cp 900 | cp 908 (h7h1), still below 19999 | reference.py `--past-the-horizon` |

The checkmates, the draws by rule (cp 0) and the variation counts of `ROOTS`
are the same under both.

## Moved now: holding under either evaluation

`syzygy::a_lower_rank_with_more_material_keeps_the_remembered_best_move` and
`syzygy::past_the_horizon::kept_lower_rank_with_more_material` remembered
Qh5 at `2kr4/8/8/3Q4/8/8/6K1/8 w`, best by the material count, where all 16
winning moves tie at cp 400. Under the tables Qh5 scores cp 490, and Qe5 and
Qg5 tie for best at cp 505. They now remember Qg5, which is best under both
(reference.py `--past-the-horizon`, each `--evaluation`, depth 1). It wins
in the same rank (python-chess's Syzygy probe of `verification/fixtures/syzygy`: DTZ 46
after Qg5, as after Qe5). Qe5 comes first in legal order, so under the tables
Qg5 keeps its place only by being remembered.

## How it was checked

Run with `--ignored`, the six successors fail on today's search. On a
scratch tree whose search and replays evaluate by the tables (not
committed), they pass and the checks they replace fail. The two moved checks
pass on both.

## Activation

This is step 5 of the [README's activation](README.md#activation). In
`crates/search/src/tests/draws/staged.rs`, fisher-b2e.4:

1. keeps the declaration `pub(in crate::tests) const ROOTS: [Root; 6]` and
   its name, gives it the array of `ROOTS_UNDER_THE_TABLES`, and adds the
   doc comment of `ROOTS_UNDER_THE_TABLES` below its own, after a `///`
   line. The small corpus of `past_the_horizon/staged.rs` imports `ROOTS`
   and reads only its positions and moves, which are the same.
   `ROOTS_UNDER_THE_TABLES` is private, so it cannot be imported in its
   place;
2. points the three draw successors at `&ROOTS`, in place of
   `&ROOTS_UNDER_THE_TABLES`;
3. deletes `ROOTS_UNDER_THE_TABLES`.

The six successors then follow the rule for a successor, in step 9 of the
README:
- three in `draws/staged.rs`;
- `depth_zero_neither_ranks_nor_reads_the_tables_under_the_tables` in
  `crates/search/src/tests/syzygy.rs`;
- `kept_unbeaten_table_win_under_the_tables` and
  `kept_depth_zero_under_the_tables` in
  `crates/search/src/tests/syzygy/past_the_horizon.rs`.

Rehearsed with the whole activation on 2026-12-06 (the README has the
counts). The tests compile without a warning, the six successors and both
Qg5 checks pass, and so does
`the_reference_passes_the_comparison_on_the_small_corpus`, which reads
`ROOTS`.

# Supplemental: a new go starting at depth 5 on another go's depth 4 entry

**Status: staged, not active.** No check reads this folder. The checks of
fisher-2a6.3 at `c3303ab1700d77ef069b4719b1808269cf499715` include only
`roots.tsv`, `runs.tsv`, `variations.tsv` and `worked.tsv` of the parent
folder, by name. These runs become part of a check only in a later,
separate commit, after the proof under "Activation". Nothing outside this
folder changed, and no file of the parent folder changed, the README
included.

Staged on 2026-12-14 for fisher-2a6.3 by its verification/expectations stager, who
implements neither the checks of fisher-2a6.3 nor fisher-2a6.4. No value
comes from fisher's search, a draft or a candidate.

## Why

An independent review of the checks at `c3303ab1` found a gap.
`fail-high-fresh-again` starts a new go at depth 5 on a table whose root
entry is at depth 6. A broken copy of the search could pass it: one that
seeds a window from a previous go's exact root entry only when that
entry's depth is d - 1. The rule of `80c773b8` asks for depth d - 1 to
have finished in the same go, so that copy is wrong, but no staged run
had a table entry at d - 1 from another go.

## The pair

[`fail-high-seed.tsv`](fail-high-seed.tsv) uses the syntax and columns
of `../runs.tsv`. Its runs are on the existing root `fail-high`, with
MultiPV 1 and no searchmoves:

| Run | Table | Depths | What happens |
|---|---|---|---|
| `fail-high-to-depth-4` | `empty`: slots, no entry | 1-4 | An ordinary go. Each depth has full bounds and finishes exact. Depth 4 finishes at 174, with f5f6 kept and the root entry offered as exact 174 at depth 4. |
| `fail-high-fresh-after-depth-4` | `after fail-high-to-depth-4`: its own copy of the table that go left | 5 | A new go with fresh memory, whose first depth is 5. Depth 5 has full bounds (`full: no finished depth d-1 in this go`) and finishes exact 265, with f5f6 kept and the root entry offered as exact 265 at depth 5. |

**Precondition.** Before its depth 5 call, the second go's copy of the
table must hold at the root the exact entry that the first go offered at
depth 4. A check must observe that the slot holds it. If it does not, the
pair shows nothing and the check must say so rather than pass. Which entry
a slot holds is the search's own business, so this file does not stage it.

**The distinguishing observation.** The second go's depth 5 has one
attempt with full bounds. The broken copy `seed-from-previous-go-at-d-1`
starts it at `(142, 206)` around the entry's 174 instead. That attempt
fails high at 265, and `(46, 302)` then finishes exact 265.

## Sources

The scores come from `../derive.py`'s `Scores`: `../minimax.py`,
checked on every root move at every depth against the existing plain
minimax of `../../searchmoves/reference.py`. The attempts come from
`../rule.py` (the rule of `80c773b8`), and the places from `../derive.py`'s
D73 ranking. [`seed.py`](seed.py) imports those files and changes none of
them. It adds the two runs only in memory and writes them here.

The pair also agrees with what `../runs.tsv` already stages, and `seed.py`
stops if it does not:

- the first go's depths 1 to 4 are the lines of `fail-high-empty`;
- the second go's depth 5 is the lines of `fail-high-fresh-again`, which
  also starts with full bounds, on a depth 6 entry.

## Commands

From this folder, with python-chess 1.11.2 on Python 3.9.6, about 11 seconds each:

```sh
python3 -I seed.py            # writes fail-high-seed.tsv
python3 -I seed.py --check    # exits 1 if fail-high-seed.tsv differs
python3 -I seed.py --controls # the broken copy changes a staged line
```

Output of `--controls` at this revision, after the two agreement lines
(tabs shown as spaces):

```text
fault seed-from-previous-go-at-d-1 (a go with no finished depth d-1 of its own starts a window on the table's exact root entry when that entry's depth is d-1): caught by fail-high-seed.tsv; first: attempt fail-high-fresh-after-depth-4 5 1 -2147483647 2147483647 exact 265  becomes  attempt fail-high-fresh-after-depth-4 5 1 142 206 fail-high 265
  the same fault on runs.tsv's fail-high-fresh-again: no change
rule fault from-depth-4: changes attempt fail-high-to-depth-4 4 1 -2147483647 2147483647 exact 174  becomes  attempt fail-high-to-depth-4 4 1 166 230 exact 174
rule fault from-depth-6: no change
(every other fault of ../rule.py: no change)
```

The second line reproduces the gap the review found: the broken copy
leaves `fail-high-fresh-again` unchanged. Of the faults of `../rule.py`,
only `from-depth-4` changes this pair; the staged runs already catch the
rest.

## Activation

Activate the pair in a later commit, separate from this one, and only
after all of the following:

1. A check observes the precondition on the search itself: before the
   depth 5 call, the copied table holds the exact root entry offered at
   depth 4.
2. A check reads both runs and holds the search to every `attempt`,
   `finish` and `rank` line, under the same rules as `../runs.tsv`.
3. The broken copy `seed-from-previous-go-at-d-1`, applied to the search,
   fails that check on the depth 5 attempt, and passes the checks of
   `../runs.tsv`. This is the review's finding, shown on the search rather
   than on the rule's arithmetic.
4. `python3 -I seed.py --check` reports `unchanged`, and the digests below
   still match.

## Limits

- The precondition is assumed here, not derived. A search that writes the
  root differently, or replaces entries differently, might not leave the
  entry. Item 1 makes the check prove it.
- The pair has one root and one score. It shows that a window is not
  seeded from another go. It does not show that a seed would be harmless
  if the rule allowed one.
- `seed.py` reads `../runs.tsv` for its agreement check. If those lines
  change, `seed.py` stops rather than write.

## Digests

These are the original SHA-256 digests at `fce56f93`. Verify a row from
the repository root with `git show fce56f93:<path> | shasum -a 256`.

| Original repository-root path | SHA-256 |
|---|---|
| `expectations/aspiration-windows/supplemental/seed.py` | `5299e9571cffe5ccff40c8a39902cd4140a523771f67fb4af539a519f0a4b319` |
| `expectations/aspiration-windows/supplemental/fail-high-seed.tsv` | `1b40e7132b3e7d9ca8cdcaa47af61d02ba80a8d261224f84259d3569adc0d165` |
| `expectations/aspiration-windows/derive.py` | `babcaf2f30cd2bfeccf55beef4414c44b964e16e1c5f58f36a4fc0be8d10735f` |
| `expectations/aspiration-windows/rule.py` | `c4a18f21911f29efcd8c29d951ad4fb1d0dce6f0e1933e279ebf6689dc7a63a5` |
| `expectations/aspiration-windows/minimax.py` | `e15dc90496e5476b1189d8be3be71ed4b501c89f7615ace03c76deae137f206a` |
| `expectations/aspiration-windows/legal_order.py` | `6df39c0fabc5ac83e33719e9aab58dbb550a5c6a70f059c218bd90daf37732bb` |
| `expectations/aspiration-windows/origins.py` | `63bf21133249a276d0b47bb1eb31ac1fd9f3ebb96800a8b6e61a2db08b2cebb6` |
| `expectations/aspiration-windows/runs.tsv` | `e84197b1aafd688406c6f889dfc24aeb975e09a3d10e4a988df0676556e90ac2` |

### Digests after relocation

The files below changed when paths were updated. Other rows retain their
original digests at the relocated paths.

| Repository-root path | SHA-256 after relocation |
|---|---|
| `verification/expectations/aspiration-windows/derive.py` | `0fe20f2cddcf88a3e889b2af97b0f220c1e04607f7d65ebe88adfefde08c1661` |

| File | SHA-256 |
|---|---|

The note does not digest itself.

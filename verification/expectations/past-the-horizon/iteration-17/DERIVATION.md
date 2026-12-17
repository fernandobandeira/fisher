# Reproducing the literal successors

Use the independent references from `9451cc000d6624521a4839b251dd3fcc3e5ae15a`.
The two Git trees at this revision are `1646fde94f1ee810e294929b714a9dd4031e7a37`
for `verification/expectations` and `798c98d510346c4181902e9025b096907957d165`
for `verification/fixtures`, including the Syzygy files. Check `sources.sha256`
from the repository root and `data.sha256` inside this directory. Keep all
generated material outside the checkout. The references need `chess==1.11.2`.
I used CPython 3.9.6 for the root and exchange records and 3.15.1 for the
other walks. Header dates and versions in earlier files belong to their
original derivations.

```sh
base=9451cc000d6624521a4839b251dd3fcc3e5ae15a
work=$(mktemp -d)
mkdir "$work/old" "$work/new"
git archive "$base" verification | tar -x -C "$work/old"
cp -R "$work/old/verification" "$work/new/"
python3 -m venv "$work/env"
py="$work/env/bin/python"
"$py" -m pip install chess==1.11.2
cd "$work/new/verification/expectations"
```

## Only change to the scratch references

Use these one-based lines in the archived files **before** adding imports.
Each names a list comprehension enumerating candidates outside check
at or past the horizon. Insert ` if not board.is_capture(m) or exchange.value(board, m) >= 0`
immediately before the closing `]`. Substitute the variable and module in
the table. A second comprehension filter preserves the grouping of the first.

| File | Lines | Variable | Module |
|---|---|---|---|
| `searchmoves/reference.py` | 141 | move | exchange |
| `syzygy/search/reference.py` | 320 | move | exchange |
| `piece-square-tables/broken-exchanges.py` | 204 | m | exchange |
| `piece-square-tables/broken-small-corpus.py` | 171 | m | B.exchange |
| `piece-square-tables/restage.py` | 251, 308, 375 | m | exchange |
| `aspiration-windows/minimax.py` | 161 | m | exchange |
| `aspiration-windows/origins.py` | 52, 117 | m | self.reference.exchange |
| `aspiration-windows/derive.py` | 948 | m | minimax.exchange |

Prepend these imports to each file whose module is `exchange`. Use
`parents[2]` in `syzygy/search/reference.py` because it is one level deeper.

```python
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "static-exchange-evaluation"))
import exchange
```

The last row keeps the
deliberately broken copy that adds checks isolated to that fault.

`exchange.value` plays the initial capture, then legal recaptures on its
square. It chooses the least valuable attacker, king last, ties by source
square, and queens for recapture promotions. Fold back from the last capture,
allowing either side to stop after the initial move. Include en passant and
promotion gains. A negative result excludes even a checking, mating or
promoting capture. Every evasion, quiet queen promotion and equal or winning
capture remains eligible. Keep the original order, standing pat, evaluation,
draws, mate distances, Syzygy and the whole search inside the depth. No #381.

## Root scores and diagnostic strings

Run in each archive. Compare stdout separately before any replacement.

```sh
for side in old new
do
  cd "$work/$side/verification/expectations/past-the-horizon"
  "$py" -IB root-scores.py ../searchmoves --evaluation=tables > "$work/$side.roots"
  "$py" -IB ../piece-square-tables/broken-exchanges.py --evaluation=tables exchanges.tsv > "$work/$side.broken"
  "$py" -IB ../piece-square-tables/broken-small-corpus.py --evaluation=tables > "$work/$side.small"
  "$py" -IB draws-root-scores.py ../searchmoves - --evaluation=tables > "$work/$side.draws"
  "$py" -IB second-occurrence.py --evaluation=tables > "$work/$side.second"
  "$py" -IB ../piece-square-tables/fortress.py --evaluation=tables \
    'k2b1b2/p1pPp1p1/P1P1P1P1/8/8/8/8/7K w - - 0 1' > "$work/$side.fort"
done
```

`root-scores.py` and `draws-root-scores.py` use D119 alone. The first
starts from each FEN with no earlier positions. The second replays the
given history and uses `restage.root_moves(..., second_occurrence=False)`
for the openings. The dash is unused under the tables. D121 also applies
in the exchange, small corpus, fortress and session comparisons. A second
occurrence must have its earlier occurrence strictly after the root.

For the healthy walk, load `piece-square-tables/broken-exchanges.py` as
`b` with `importlib.util.spec_from_file_location` as in `broken-small-corpus.py`.
Set `b.EVALUATION = "tables"`. For each `e` from `b.exchanges("exchanges.tsv")`
use `board = chess.Board(e[1])`, `depth = e[2]`. Require `None` from both
`b.check_exchange(e, None)` and `b.compare(board, depth, None)`. Read
`score`, all equally scoring `root_moves`, `nodes` and `deepest` from
`b.answer([], board, depth)`. For the broken copies decode every non-comment
stdout line with `ast.literal_eval`, including `''`. Compare in array order
after expanding the repeated empty strings and joining Rust line continuations.

## Aspiration windows

In `aspiration-windows` in each archive run `"$py" -IB derive.py --check`
against the unchanged four files. In the D198 archive expect differences in
`roots.tsv` and `runs.tsv`. For the values themselves use `derive.files(scores)`
with `scores = derive.all_scores()`, then `derive.verify_origins(scores)`.
Run `"$py" -IB derive.py --controls` and in `supplemental` run
`"$py" -IB seed.py --check` and `"$py" -IB seed.py --controls`. The same
`all_scores()` result can be retained for both modes with
`functools.lru_cache(None)` in one process. The controls create their own
broken copies. For a quick rendering only, the dictionary of `Scores(name,
cross_check=False)` for all `ROOTS` skips exhaustive corroboration.

The checked run compares every move at each scored depth of `minimax.py`
with the unpruned `searchmoves/reference.py` or `syzygy/search/reference.py`
as appropriate. `EXHAUSTIVE_LIMIT` is empty. Both references add D121 to
D119 here. Convert mate scores by ply distance. `origins.py` repeats the
selected score and all its sources without pruning. `legal_order.py`
reproduces 383 lists with 9,944 moves. Keep `rule.py`, `ranking`,
the closed bounds, equality failures and all worked examples intact.

To reproduce the supplemental position alone, run the following in the
adapted scratch `aspiration-windows` directory. It takes its inputs from the
new position and the restrictions, with no expected scores as input.
For another restricted root change `n`, `fen`, `moves` and the descriptions.

```sh
"$py" -IB - <<'PY'
import sys, os, chess
sys.path.insert(0, os.getcwd())
import derive as d
n = "selected-origin-tie"
fen = "k7/8/8/n7/8/p7/1R6/2K5 w - - 0 1"
moves = ("b2b1", "c1b1")
d.ROOTS = {n: (fen, 5, "syzygy",
    "depth 4 ties b2b1 and c1b1 under searchmoves. Only the kept move supplies the source for depth 5")}
d.RUNS = {n: (n, 1, moves, "none", "1-5", "settled",
    "D73 keeps b2b1 ahead of c1b1. A draw by rule starts depth 5 narrow despite the table draw on the other move")}
scores = {n: d.Scores(n)}
print(scores[n].order)
def dump(name, rows):
    with open(name, "w") as out:
        for row in rows:
            print(*row, sep="\t", file=out)
dump("tie-roots.tsv", d.roots_lines(scores))
dump("tie-runs.tsv", d.run_header_lines() + d.run_lines(n, scores))
for fault in ("union-origin", "no-retention"):
    print(fault, d.run_lines(n, scores, fault))
for depth in range(1, 6):
    for text in moves:
        d.SELECTED.add((n, depth, chess.Move.from_uci(text)))
print(d.verify_origins(scores))
dump("tie-paths.tsv", (
    (depth, text, source, " ".join(m.uci() for m in path))
    for depth in (4, 5) for text in moves
    for path, source in d.kept_variations(scores, n, depth, chess.Move.from_uci(text))))
PY
```

For the complete successor leave the original dictionaries in place and
append those two entries. Replace only the last tuple item for the original
`selected-origin` in each dictionary with the description from the
corresponding sparse file. Run `files` again. The new run header follows
the other run headers and its results follow the other results. In particular,
a mixed source at the **last** finished depth adds no new conditional start.
Repeat the controls on the combined set. Keep every previously required
failure, including the natural tie control.

## Independent checks and deliberate failures

`old.roots` reproduces the retained file byte for byte. `new.roots`
reproduces the assembled table. The digests are in `sources.sha256` and
`successors.sha256`. These are the SHA-256 sums of the other diagnostic
walks' stdout, including headings and LF.

| Walk | Parent | D198 |
|---|---|---|
| `broken-exchanges.py` | `fbc0efcc25d7104a048b7e9e9ffd65aebf3a32903f8e24feaacba07e06727c82` | `b024a7823f0b355489e3873061be6ef758483e503d5da756f239f9b0ce8afc9a` |
| `broken-small-corpus.py` | `036d407f25c1ccfea717eb544106471bff1467e240d3f4ccf80232e21c0294e1` | `1a7ce07a9c9a8e73a65063212bc79c2df7f3961f7e84eae3673fa897cd88b7ba` |

The last D198 cutoff failure can take a very long time to reproduce
with both complete root walks. I evaluated up to the first differing
score. Both forms enumerate the same 48 legal root moves in the same
order. Each root move starts with full bounds for this fault. The first,
a1b1, already differs. For a shorter reproduction, only at perft position
2 depth 1 for `StandingPatDroppedAtACutoff` against `LookPastWithCutoffs`,
enumerate both legal lists first. In `pin` use just the first move on the
root board object in each `root_moves` loop, retaining every child and
the original play order. The comparison returns on that first score
before testing variations. I also obtained the same pair by memoizing
the two walks including bounds, ply, draw history since the last zeroing
move and halfmove clock. This shortcut only establishes the diagnostic.
The Rust check must still use the full original corpus and move lists.

* Each of the eight assembled files rejects the parent's digest and each
  parent rejects the successor digest. As additional controls, in separate
  assembled copies change line 17 g2g3 to g2g4, its 48 to 49, line 7
  nodes 31 to 32, deepest 4 to 5, or insert a blank line before line 7.
  Each failed the byte comparison. Changing g1f2 430 to 431 or the new
  a1b1 −410 to −411 also failed. So did changing the old position's
  depth-5 lower bound from −58 to −57 or the new position's depth-4
  selected source from `rule` to `tb-exact`. These are data checks.
  Repeat with deliberate verifier faults before relying on activation.
* The D198 `--check` against original aspiration files exited 1 on
  roots and runs only. Starting with the old four-file rendering, compare
  each record after changing the rule. Render the combined set again
  and require the exact successor digests. The supplemental derivation
  checks both restricted moves' scores and sources at every depth.
  The same `SELECTED` expansion on `selected-origin` gives agreement
  for both alternatives before and after D198. I replayed each of
  the 13 supplemental paths, checking eligibility after the horizon.
* All 18 window faults, five reading faults and six minimax faults
  were caught. Compared with the parent guide's first diagnostics, only
  `union-origin` changes. Without the new run it loses its old
  `runs.tsv` witness and first changes `variations.tsv` from ten lines
  to five. Adding the new run restores an observable depth-5 attempt
  difference on `selected-origin-tie`, [−32, 32] becoming
  [−2147483647, 2147483647]. `no-retention` still first fails on
  `lower-equality` depth 3. On the new run it picks c1b1 at depths
  3–5 and also starts depth 5 full. Use the plain references' iteration
  order for first mismatches, including Syzygy's best-first order.
  The six minimax controls were checked against the exhaustive references
  for the original set and separately for the additional position.
* The supplemental seed pair still distinguishes starting fresh with
  full bounds from starting on the old 174 at [142, 206] and failing
  high at 265. The actual slot precondition still needs the candidate.

For the additional embedded aspiration cases, replay the root positions,
earlier moves and restrictions in the retained `real_root_attempts` and
`selected_origins` cases. Use `minimax.Minimax().root_moves(board, depth,
eligible=eligible, exact=False)`, `minimax.best` and `rule.depth_attempts`
with the preceding completed score and selected source, MultiPV 1 and
no rank. Preserve the whole pre-root history. The depth-5 wider equality
cases still require the second failure at −157 and 934 respectively.
The d1d8 repetition gives −156, −169, −142, −177, 0 and 0, the zeros by
second occurrence without earlier moves and by rule after the supplied
cycle. The h4 cycle starts at −142 and then agrees with the latter five.
The forced f5f7 stalemate still starts depth 5 full. The g8h8 fifty-move
tie still admits rule and stalemate sources, with f1e2 giving the rule
branch. Keep the observations of selected replies and changed sources.

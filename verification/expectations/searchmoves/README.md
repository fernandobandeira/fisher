# Expected sessions and values for go searchmoves

Staged on 2026-11-28 by fisher-cyj.1, by an author who implements none of
fisher-7vo. The transcript tests now read the sessions from
[`verification/expectations/searchmoves/sessions/`](sessions/). See [Activation](#activation).

Restaged on 2026-12-08 by fisher-ycgn, by an author who implements neither
fisher-7vo nor fisher-6fu, for the search on main: it looks past the horizon
(fisher-r6y D141 to D143) and evaluates by PeSTO's tables (D162, D163). The
owner's decision below, [`probes.txt`](probes.txt) and the claims did not
change. Every score and variation was re-derived, a depth-1 or depth-2 total
stays literal only where the horizon is quiet (D145), the promotion position
is new, and two cases moved to other moves of the starting position. See
[Restaged past the horizon under the tables](#restaged-past-the-horizon-under-the-tables-fisher-ycgn).

Two sessions were added on 2026-12-13 for fisher-7vo, by an author who
implements none of it: `syzygy-fallback.uci` and `syzygy-ranking.uci`, for a
root in the tablebase. Nothing staged before them changed. See
[With the tablebase](#with-the-tablebase-fisher-7vo). A third,
[`syzygy-partial-coverage.uci`](sessions/syzygy-partial-coverage.uci),
was staged the same day for a root where only some root moves have a
table. fisher-7vo [activated it in step 6](#activation). A fourth,
[`syzygy-excluded-broken-table.uci`](sessions/syzygy-excluded-broken-table.uci),
was staged the same day for a root where excluded moves need a broken
table. fisher-7vo [activated it in step 7](#activation).

The behaviour is the owner's decision on fisher-7vo (2026-11-28). In short:
`searchmoves` restricts the root moves only. Each listed move is resolved
against the position; a listed move that is not legal is skipped, and a
duplicate counts once. If no listed move is legal, every legal move is
searched. The restriction also holds for the move fisher answers with before
depth 1 finishes, and it ends at the next `go`. Alone, `searchmoves` keeps the
default depth of 4. MultiPV ranks only the eligible root moves. fisher ends
the list at the first word that is not a UCI move and obeys what follows.
GLOSSARY.md names the moves the GUI allows **eligible root moves**.

| File | What it holds |
|---|---|
| [`eligible-root-moves.uci`](sessions/eligible-root-moves.uci) | Depth-1 totals for duplicates, illegal listed moves, no legal listed move, and the next `go`; promotion moves that differ only in the piece kind. |
| [`one-eligible-move.uci`](sessions/one-eligible-move.uci) | The exact totals of `go depth 2` below one eligible root move: 22 for `searchmoves c2c3`, 8 for `searchmoves a7b8`. |
| [`restricted-best.uci`](sessions/restricted-best.uci) | Scores, principal variations and `bestmove` when the overall best root move is excluded. |
| [`multipv.uci`](sessions/multipv.uci) | MultiPV over eligible root moves: the number of variations, their order, their scores, a duplicate. |
| [`remembered-move.uci`](sessions/remembered-move.uci) | An excluded move the transposition table remembers from the `go` before, and the reverse. |
| [`searchmoves-first.uci`](sessions/searchmoves-first.uci) | `searchmoves` before other words (`depth 5`, `nodes 0`), and `searchmoves` alone at the default depth of 4. Not from Stockfish. |
| [`held-move.uci`](sessions/held-move.uci) | The answer before depth 1 finishes (`go nodes 0`) and the held move under `go infinite`. |
| [`tied-list-order.uci`](sessions/tied-list-order.uci) | Two tied eligible root moves listed in both orders. It fails on its own a search that ignores the restriction; the tie-breaking claim needs the runner assertions in [Activation](#activation). |
| [`syzygy-fallback.uci`](sessions/syzygy-fallback.uci) | At a root in the tablebase, the answer before depth 1 finishes (`go nodes 0`) when the root move of the best tablebase rank is not eligible. |
| [`syzygy-ranking.uci`](sessions/syzygy-ranking.uci) | At a root in the tablebase, the finished depths: scores, variations, `bestmove` and MultiPV over the eligible root moves, in the order of their tablebase ranks. |
| [`syzygy-partial-coverage.uci`](sessions/syzygy-partial-coverage.uci) | At a root where the witnesses give no result for 21 root moves, the one eligible root move, which has a table, is ranked: its table score, `tbhits 1`, and no move after it in the variation. |
| [`syzygy-excluded-broken-table.uci`](sessions/syzygy-excluded-broken-table.uci) | At a root where 17 root moves need a table with a bad magic number, fisher ranks the one eligible root move using its intact table and reports its table score, `nodes 1` and `tbhits 1`. |
| [`go-parameters-case.txt`](go-parameters-case.txt) | The successor of the ignored `searchmoves` case in [`uci/go-parameters.uci`](../uci/sessions/go-parameters.uci): one eligible root move, d2d4. |
| [`restaged.py`](restaged.py) | fisher-ycgn: runs `reference.py --past-the-horizon --evaluation=tables` on every search of the sessions, compares it with a search with cutoffs that also applies D121, and checks D145 for the node totals. |
| [`syzygy-ranks.py`](syzygy-ranks.py) | fisher-7vo: derives every record of the four tablebase sessions from the tablebase rank of each root move (python-chess and shakmaty-syzygy) and compares it with the session. |
| [`syzygy-reference.txt`](syzygy-reference.txt) | Its output, with the date the values were taken: every root move of the four roots with its rank and table score, or that it has no result or reads a broken table, and for each search the eligible root moves and the records derived. |
| [`syzygy-generator-lists.tsv`](syzygy-generator-lists.tsv) | fisher-7ehf: the lists `syzygy-ranks.py` derives at the root of `syzygy-partial-coverage.uci` and those it refuses. Input to the generator, not an expected record for fisher: see [The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses). |
| [`syzygy-generator-commands.tsv`](syzygy-generator-commands.tsv) | fisher-7ehf: the form of `go` command `syzygy-ranks.py` takes, and commands outside it that the script refuses as written. Input to the generator, not an expected record for fisher: see [The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses). |
| [`syzygy-generator-send-bytes.tsv`](syzygy-generator-send-bytes.tsv) | fisher-7ehf: the bytes of a send line `syzygy-ranks.py` takes, and those on which it stops before deriving a search. Input to the generator, not an expected record for fisher: see [The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses). |
| [`syzygy-generator-records.tsv`](syzygy-generator-records.tsv) | fisher-7ehf: the send records `syzygy-ranks.py` takes, and the order in which it checks them before deriving a search. Input to the generator, not an expected record for fisher: see [The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses). |
| [`check-syzygy-generator.py`](check-syzygy-generator.py) | fisher-7ehf: the check of `syzygy-ranks.py` itself. It is run by hand and is not part of `scripts/check`: see [Producing the files again](#producing-the-files-again). |
| [`syzygy-probes.txt`](syzygy-probes.txt) | Stockfish 19's raw input and output for the four tablebase sessions, with the committed tables. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for every Stockfish-order session, one fresh process per probe. |
| [`reference.py`](reference.py) | The plain minimax restricted at the root that gives the scores and principal variations. fisher-esh.2 added the switch `--past-the-horizon` for fisher-esh.3 ([`../past-the-horizon/`](../past-the-horizon/README.md)), and fisher-b2e.2 the switch `--evaluation=tables`; without them the output is unchanged. |
| [`reference.txt`](reference.txt) | Its output for every position, depth and list of moves used here: the first staging's, then fisher-ycgn's with both switches, the search for the new promotion position and the output of `restaged.py`. |

Every `.uci` file uses fisher's transcript format and allowances
([`verification/expectations/README.md`](../README.md#uci-transcripts)) and the searched
`info` spelling of fisher-r6y D41. Each file's header names the source of
every value in it, and a comment above each command gives the passage.

## Where the values come from

### The UCI specification

The [April 2006 specification](https://backscattering.de/chess/uci/), read
on 2026-11-28. Under [`go`](https://backscattering.de/chess/uci/#gui-go):
"There are a number of commands that can follow this command, all will be
sent in the same string." Under
[`searchmoves`](https://backscattering.de/chess/uci/#gui-go-searchmoves):
"restrict search to this moves only. Example: After `position startpos`
and `go infinite searchmoves e2e4 d2d4` the engine should only search the
two moves `e2e4` and `d2d4` in the initial position." Under `depth`:
"search x plies only." The specification gives no order to the words
after `go`, and a listed move has the move format (`e2e4`, `e7e8q`), so
`go searchmoves e2e4 depth 5` lists one move and asks for depth 5. It says
nothing about a listed move that is not legal, a duplicate, or a list with
no legal move; the owner's decision settles those.

### Stockfish 19

[Stockfish 19 (sf_19)](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19),
revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, the Homebrew arm64
bottle at `/opt/homebrew/bin/stockfish` (its first line of output is
`Stockfish 19 by the Stockfish developers (see AUTHORS file)`), as
fisher-qy2.1 probed it. `git ls-remote` gives that revision for the tag
`sf_19`. Probed on 2026-11-28; [`probes.txt`](probes.txt) holds each script
and its full output.

The code the probes exercise, at that revision:

- [`UCIEngine::parse_limits`](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/uci.cpp#L199-L204)
  reads every word after `searchmoves` into the list ("Needs to be the last
  command on the line").
- [`ThreadPool::start_thinking`](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/thread.cpp#L311-L321)
  keeps each listed move that is a legal move and searches every legal move
  when none is.
- [`Search::Worker::search`](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/search.cpp#L1131-L1135)
  plays each legal move of the root once, skipping the ones not listed.

The probes ran on the first staging's positions and are kept as they were:
what they supply does not depend on the position or on fisher's search. The
promotion position they name is no longer the sessions' one; on the new one
the same moves (`b7b8` without a piece kind, `b7b8r`, `b7b8b`) play the same
parts.

What the probes supply: which root moves are eligible (duplicates, illegal
listed moves, `b7b8` without a piece kind, no legal listed move), that the
restriction ends at the next `go`, that each `bestmove` and every variation
starts with an eligible root move, and that MultiPV reports one variation per
distinct eligible root move. Stockfish's node counts, scores and its choice
among eligible root moves come from its own search and evaluation and are not
used; on the promotion position its evaluation sees all three eligible moves
as about equal and its choice varies.

### The reference minimax

Since fisher-ycgn every value comes from `reference.py --past-the-horizon
--evaluation=tables`: past the horizon a position with no legal move is a
checkmate or a stalemate, in check every reply is tried, and otherwise the
side to move takes the best of standing pat and its captures and promotions
to a queen (D141, D142); every position it scored by material it scores by
PeSTO's tables (D162). [`restaged.py`](restaged.py) compares each eligible
root move's score and variations with `../piece-square-tables/restage.py`'s
search with cutoffs, which also scores the second occurrence after the root
(D121), as fisher's search on main does: every one agrees. From the
starting position past depth 2 the search without cutoffs is too slow
(D152), and those scores and variations come from `restage.py` alone, as
fisher-b2e.3 restaged the starting position. The rest of this section
describes the first staging.

[`reference.py`](reference.py) is a plain minimax written for this staging
from fisher-2aj rules 1 to 7 on python-chess 1.11.2, without reading
fisher's search: material at the horizon, checkmate and stalemate before
it, one node per move played. It restricts the root only and reports, for
each eligible root move, its exact score and the principal variations that
reach it. Before use it reproduced values already in `verification/expectations/`:

| Position | Reference | Already in `verification/expectations/` |
|---|---|---|
| Starting position, depths 1 to 3 | cp 0; 20, 400 and 8,902 nodes at each depth | Published perft in `perft.epd` |
| `7k/8/5KQ1/8/8/8/8/8 w`, depths 1 and 2 | cp 900, then mate 1 by g6g7 | `uci/mate-in-one.uci`, `uci/multipv/finished-depths.uci` |
| `7k/8/5K1Q/8/8/8/8/8 b`, depths 1 to 4 | cp -900, cp -900, mate -1, mate -1; totals 1, 23, 75, 857 | `uci/go-infinite.uci`, `uci-cutoff/README.md` |

Its output for every position here is in [`reference.txt`](reference.txt).
A literal score or principal variation in a session is the reference's. A
principal variation is literal only where exactly one reaches the score;
elsewhere it reads `{pv}`. The runner already requires `bestmove` to be the
first move of the last finished depth's first variation, so a literal
`bestmove` also pins that variation's root move. Every scored claim on the
promotion position uses depths 1 to 3, where the variations of the three
eligible root moves the sessions list (b7b8r, b7b8b and a7b8) are each
unique, plus depth 4 restricted to those three, where a7b8's is unique. The
uniqueness does not extend to the unrestricted root: at depth 3 two
variations reach b7b8q's cp 1186 (`b7b8q e1e2 b8e5 e2f3 e5b5` and
`b7b8q e1e2 b8b5 e2f3`), so `remembered-move.uci` reads `{pv}` there.

No session pins a choice between tied eligible root moves. Under the tables
fewer moves tie: e2e4 and d2d4 no longer do (cp 32 and cp 35 at depth 1), so
`eligible-root-moves.uci` uses the decision's own `e2e4 e2e4 d2d4`, and
`tied-list-order.uci` takes b2b3 and h2h4, which tie at cp -3. The rest of
this paragraph is the first staging's. D73 keeps them
in the order of the legal moves (`rules::Position::legal_moves`), and that
order has no source outside fisher: no document, ADR or published table
states it, and the expected sessions leave it open on purpose ("which nobody
chose", fisher-4yn). Pinning it from fisher's code would let the order fisher
happens to generate today choose an expected value. Where the decision
quotes a tie (`e2e4 e2e4 d2d4` and `e2e4 d2d4` on the starting position),
the sessions use an untied position or one eligible root move instead, and
[`tied-list-order.uci`](sessions/tied-list-order.uci) relies on the runner assertions
in [Activation](#activation). What would pin the order: the owner fixing an
order of moves among equal scores (the question parked from fisher-3k5 on
fisher-b2e), or `rules` stating the order of `legal_moves` as part of its
interface.

### fisher's node rule

A node is counted each time a move is played (fisher-2aj rule 7, fisher-r6y
D38), and a reported total adds every finished depth of the `go`. Only two
kinds of total are exact under cutoffs, as in
[`uci-cutoff/README.md`](../uci-cutoff/README.md):

- At depth 1 outside a ranked root, every eligible root move is played.
  At a ranked root with MultiPV 1, fisher plays only the eligible root
  moves in the best eligible rank. The [owner's depth-1 count](#the-owners-table-and-a-root-in-the-tablebase)
  gives the rule for literal totals.
- Below a root with one eligible root move, nothing bounds the replies at
  depth 2 either (owner decision on PR #74, 2026-11-25, for a root with one
  legal move): depth 2 plays the move and every reply. After `e2e4` Black has
  20 replies (published perft of the starting position, 400 = 20 × 20), so
  `go depth 2 searchmoves e2e4` reports 1, then 1 + 1 + 20 = 22. After
  `c5d5` on the first staging's promotion position Black has 19, so 1,
  then 21. Those were the first staging's cases; the next paragraph but one
  gives the restaged ones.

A remembered move or score changes neither: a node is counted when its move
is played, also when its search ends in the table (D93). Every other total
reads `{nodes}`, and so does every total at a MultiPV setting above 1, as in
`uci/multipv/`.

Past the horizon (fisher-ycgn) the two kinds stay exact only where no
position at the horizon of any depth up to the record's has a capture, a
promotion to a queen, a check or no legal move (D145): then nothing is
played past the horizon, whatever the cutoffs. That holds at depth 1 for the
starting position and for the new promotion position, and at depth 2 below
c2c3 and below a7b8; `restaged.py` checks each. After e2e4 and d7d5 White
can take on d5 at the horizon, so the depth-2 totals below e2e4 and d2d4
read `{nodes}`, and the claim's exact total moved to c2c3: 1, then
1 + 1 + 20 = 22, the same count. After a7b8 on the promotion position Black
has 6 replies: 1, then 1 + 1 + 6 = 8.

## The positions

The starting position carries the cases the owner's decision quotes and the
specification's example moves.

The promotion position `3N4/KP6/8/1p6/8/8/8/4k3 w - - 0 1` carries the
scored claims since fisher-ycgn. White's pawn on b7 can promote and White's
king on a7 can step to b8. It was found as the first one was, by a seeded
search (seed 3, now recorded in [`reference.txt`](reference.txt)), which kept
the first position in which, past the horizon and under the tables, at
depths 1 to 3:

- one root move is the unique overall best at every depth (b7b8q);
- three other root moves score strictly in the same order at every depth,
  all below it (b7b8r, b7b8b, a7b8);
- each of those three reaches its score by exactly one principal variation;
- a root move outside the four scores above all three at some depth;
- no position at the horizon of depth 1 has a capture, a promotion to a
  queen, a check or no legal move after any root move, nor at depth 2 below
  a7b8 (D145), so the depth-1 totals and the depth-2 total below a7b8 are
  exact.

| Root move | Depth 1 | Depth 2 | Depth 3 | Depth 4 |
|---|---|---|---|---|
| b7b8q (never eligible) | cp 1150 | cp 1186 | cp 1186 | |
| b7b8r | cp 688 | cp 726 | cp 726 | cp 762 |
| b7b8b | cp 444 | cp 395 | cp 437 | cp 414 |
| a7b8 | cp 397 | cp 348 | cp 393 | cp 1087 |

At depth 4 a7b8 overtakes the promotions: the king steps aside and the pawn
queens past the horizon (`pv a7b8 b5b4 b8c7 b4b3 b7b8q`), which
`searchmoves-first.uci` uses.

It catches the same three plausible slips as the first. A search that
drops only b7b8q from all 11 root moves picks d8e6 at depths 2 and 3
(cp 1150). A search that matches listed moves by their squares alone, without
the piece kind, lets b7b8q in. A search that takes the root move the table
remembers without checking it plays b7b8q in `remembered-move.uci`.

The first staging's promotion position, `8/1P6/1k6/2R3n1/5K2/2n5/8/8 w`, no
longer serves: past the horizon a capture of the rook stands at the horizon
after b7b8r, b7b8b, c5d5 and most other root moves, so none of its depth-1
totals is exact, and `eligible-root-moves.uci` rests on one (the slip of a
listed move matched to the wrong promotion shows only in the total). Its
values are in [`reference.txt`](reference.txt).

## The claims

The claims and their falsifiers are the owner's table on fisher-7vo.

| Claim | Proved wrong by | Expected value from | Sessions |
|---|---|---|---|
| Only eligible root moves are searched | A literal depth-1 total differs from the [owner's count](#the-owners-table-and-a-root-in-the-tablebase), `go nodes 0` returns an excluded move, or the next `go` stays restricted | UCI specification, Stockfish 19 probes, fisher's node rule, D145 and fisher-wkh.6 | `eligible-root-moves`, `held-move`, `searchmoves-first`, `go-parameters-case.txt`, `syzygy-ranking` |
| The score and best move are the reference's best among eligible moves | On a position whose overall best move is excluded, the score or `bestmove` differs from plain minimax restricted at the root | `reference.py` | `restricted-best`, `searchmoves-first`, `multipv`, `remembered-move` |
| From the starting position, `go depth 2 searchmoves c2c3` searches an exact total of 22 | The depth-2 total differs from 1 + 1 + 20 = 22 under the rule for a root with one move | fisher's node rule, the [published perft](../perft/perft.epd) for the 20 replies to c2c3, and D145 for the quiet horizon | `one-eligible-move` |
| MultiPV ranks eligible moves | The count of variations differs from min(MultiPV, eligible count), a root move repeats, a score differs, or `bestmove` differs from variation 1 | D12, D13, `reference.py` | `multipv`, `remembered-move` |
| Tied eligible root moves keep the order of the legal moves, not the listed order (decision, D73; not a row of the owner's table) | Two searches that differ only in the order of the listed moves answer different tied moves | The owner's decision | `tied-list-order`, with the runner assertions in [Activation](#activation) |
| After fisher-cba, an excluded remembered move is never played or reported | A transposition table best move outside the eligible moves appears in a variation or `bestmove` | The owner's decision | `remembered-move` |

The owner's 2026-12-11 decision pins the total below c2c3, which has a
quiet horizon through depth 2. The earlier wording named e2e4. After
e2e4 and d7d5, White can take on d5 at the horizon of depth 2, so that
total depends on the order of moves (D145). `searchmoves-first.uci` and
`held-move.uci` keep e2e4 with that total read as `{nodes}`. See
[Restaged past the horizon under the tables](#restaged-past-the-horizon-under-the-tables-fisher-ycgn).

The claims at a root in the tablebase are recorded in
[With the tablebase](#with-the-tablebase-fisher-7vo).

## Known differences from Stockfish

- **Words after the list.** Stockfish reads every word after `searchmoves`
  as a move to list. `go searchmoves e2e4 depth 5` makes it skip `depth` and
  `5` as illegal moves and search without a depth limit until `stop`
  (probe `token-order`: depth 20 after one second). fisher ends the list at
  `depth` and stops after depth 5, as the specification reads.
  `searchmoves-first.uci` holds those cases; every other session puts
  `searchmoves` last, where the two agree.
- **`go nodes 0`.** Stockfish reads a node limit of 0 as no limit. fisher
  answers at once (D20), with the first eligible root move under the
  decision. `held-move.uci` is therefore not from Stockfish.
- **A duplicate under MultiPV.** With MultiPV 3, on the first staging's
  promotion position, `go depth 1 searchmoves b7b8b b7b8b c5d5` made
  Stockfish print the two
  variations of depth 1 twice (probe `multipv`). On the starting position
  (`e2e4 e2e4 d2d4`) it printed them once. fisher reports each finished
  depth once, with one variation per distinct eligible root move (D13).
- **Scores, node counts and the choice among eligible moves**, where
  Stockfish's evaluation and search differ from fisher's by design.

## Runs against fisher at cd4b3a05 (fisher-ycgn)

On 2026-12-08, in a throwaway worktree of `origin/main` at `cd4b3a05`, the
current runner played copies of the eight restaged sessions, and a copy of
`uci/go-parameters.uci` with the restaged case in place, registered by a
throwaway change to `crates/fisher/tests/transcripts.rs`; nothing of it was
committed and no value came from it. fisher at `cd4b3a05` ignores
`searchmoves`. Every one failed at its first restricted search:

| Session | Failed at | fisher sent |
|---|---|---|
| `eligible-root-moves.uci` | line 31, `cp 35 nodes 2 ... pv d2d4` | `cp 36 nodes 20 ... pv g1f3` |
| `one-eligible-move.uci` | line 30, `cp 16 nodes 1 ... pv c2c3` | `cp 36 nodes 20 ... pv g1f3` |
| `restricted-best.uci` | line 35, `cp 688 nodes 3 ... pv b7b8r` | `cp 1150 nodes 11 ... pv b7b8q` |
| `multipv.uci` | line 29, `cp 688 ... pv b7b8r` | `cp 1150 nodes 11 ... pv b7b8q` |
| `remembered-move.uci` | line 40, `cp 688 nodes 3 ... pv b7b8r` | `cp 1150 nodes 11 ... pv b7b8q` |
| `searchmoves-first.uci` | line 39, `cp 32 nodes 1 ... pv e2e4` | `cp 36 nodes 20 ... pv g1f3` |
| `held-move.uci` | line 33, `bestmove g1f3` | `bestmove b1a3` |
| `tied-list-order.uci` | line 37, `cp -3 nodes 2 ... pv {pv}` | `cp 36 nodes 20 ... pv g1f3` |
| `go-parameters.uci` with the case | its depth-1 line, `cp 35 nodes 1 ... pv d2d4` | `cp 36 nodes 20 ... pv g1f3` |

Every session depends on its limit, and none passes. Each earlier record
(the unrestricted searches of `remembered-move.uci` among them) matched
fisher, a check of the transcripts' form only.

## Runs against fisher at 5a7d332 (the first staging)

Kept as the record; the positions, values and line numbers below are those
of the first staging. Both runs were made on 2026-11-28 and then removed. Neither supplied a value.

- **The sessions fail today.** Copies of the sessions in
  `uci/searchmoves/`, and `go-parameters.uci` with the staged case in place,
  were registered for a run of the current runner. Each loaded and failed at
  its first restricted search: fisher ignores `searchmoves` and reported
  `nodes 20 ... pv b1a3` or `cp 800 nodes 21 ... pv b7b8q`. `held-move.uci`
  failed at `bestmove g1f3` with `bestmove b1a3`, so g1f3 is not fisher's
  first legal move today. After the review of pull request #169 the run was
  repeated with all eight sessions: `eligible-root-moves.uci` now fails at
  its first case on `nodes 31` (its `pv e4d5` and `bestmove e4d5` are
  literal), and the `go-parameters` case fails on `nodes 20 ... pv b1a3`
  against `nodes 1 ... pv d2d4`. A reply of `nodes 2`, `pv b1a3` and
  `bestmove b1a3`, which passed the earlier versions of both cases, fails
  them now.
- **fisher's own search agrees with the reference.** Searching the position
  after each eligible root move gives the negated reference score of that
  move one depth deeper, and the same principal variation after it. For
  example, after b7b8r fisher reported cp 100, cp -200 and cp -200 at depths
  1 to 3 (pv `b6c5 f4g5` at depth 2), against the reference's cp -100,
  cp 200 and cp 200 for b7b8r at depths 2 to 4 (pv `b7b8r b6c5 f4g5` at
  depth 3). The same held for b7b8b, c5d5, the unrestricted search of the
  promotion position (cp 800, 300, 600), and e2e4 from the starting position
  (cp 0 at depths 2 to 4, cp 100 at depth 5).

## What the staging does not pin

- **Which tied eligible root move fisher answers** (D73). See
  [The reference minimax](#the-reference-minimax). `tied-list-order.uci`
  checks only that both lists give the same answer, and only with the runner
  assertions below.
- **Listed moves in capitals**, such as `E2E4`. Stockfish lowercases them;
  neither the specification nor the decision says what fisher does.
- **A word that looks like a move but cannot be one**, such as `0000` or
  `e2e9`, inside the list. The decision ends the list at the first word that
  is not a UCI move; no session sends one.
- **The node totals beyond the two exact kinds**, those of the two kinds
  where a position at the horizon has a capture, a promotion to a queen, a
  check or no legal move (D145), and every total at MultiPV above 1.
- **The table between `go` commands before fisher-cba.8.** Until the table
  survives from one `go` to the next, `remembered-move.uci` passes without
  testing the table. Within one restricted `go` the table can only remember
  eligible root moves for the root.

## Restaged past the horizon under the tables (fisher-ycgn)

fisher-cyj.1 staged these sessions for the search that stopped at the
horizon and counted material. fisher-esh.3, fisher-qd7 and fisher-b2e.3
restaged the active sessions for D141 to D143 and for the tables, but not
this directory. fisher-ycgn restaged it once for both by running
`reference.py --past-the-horizon --evaluation=tables` on each search
directly ([`restaged.py`](restaged.py), output in [`reference.txt`](reference.txt));
`../piece-square-tables/restage.py --plan` was not used, since its plan has
no column for a restricted root, but its search with cutoffs checks every
value under D121 and supplies the starting position past depth 2 (D152).
The owner's eligibility rules, the probes and the claims did not change.

| Session | Change | Why |
|---|---|---|
| `eligible-root-moves.uci` | The duplicate case is the decision's own `e2e4 e2e4 d2d4` on the starting position (`cp 35 nodes 2 pv d2d4`), in place of 1.e4 d5 with `e4d5 e4d5 d2d4`; scores of the starting position under the tables (`cp 36`, `pv g1f3` where no move is listed); the promotion case on the new position (`cp 688 nodes 2 pv b7b8r`, unrestricted `cp 1150 nodes 11 pv b7b8q`) | After 1.e4 d5 a capture stands at the horizon, so `nodes 2` there is no longer exact (D145); e2e4 and d2d4 no longer tie; the old promotion position has no exact depth-1 total |
| `one-eligible-move.uci` | `go depth 2 searchmoves c2c3`, 1 then 22, in place of e2e4; a7b8 on the new position, 1 then 8, in place of c5d5 | After e2e4 a capture can stand at the horizon of depth 2 (D145); c2c3 is quiet to depth 2 and gives the same 22 |
| `restricted-best.uci`, `multipv.uci`, `remembered-move.uci` | The new promotion position, with b7b8r, b7b8b and a7b8 in place of b7b8r, b7b8b and c5d5; every score and variation re-derived; b7b8q's depth-3 variation `{pv}` (two reach it) | The old position has no exact depth-1 total; the tables |
| `searchmoves-first.uci` | e2e4's scores under the tables (`cp 32`, `-4`, `29`, `-4`, `21`), variations literal at depths 2 to 4, depth-2 totals `{nodes}`; on the new position a7b8 best at depth 4 (`cp 1087`); `go searchmoves a7b8 nodes 0` | The tables; D145; the new position |
| `held-move.uci` | `go nodes 0 searchmoves a7b8` on the new position; e2e4 at `cp 32` and `cp -4`, depth-2 total `{nodes}` | As above |
| `tied-list-order.uci` | b2b3 and h2h4, tied at `cp -3`, in place of e2e4 and d2d4 | e2e4 and d2d4 no longer tie under the tables |
| `go-parameters-case.txt` | d2d4 at `cp 35`, `-1`, `35`, `0`, variations literal at depths 1 to 3, depth-2 total `{nodes}` | The tables; D145 |

## With the tablebase (fisher-7vo)

Staged on 2026-12-13 for fisher-7vo by an author who implements none of it,
for the evidence the owner asked for that the restriction also holds where
the Syzygy tables choose the move. fisher-7vo activated both sessions
([Activation](#activation)). The expected values come from independent
references and probes. A third session, staged the same day and not yet
active, is in
[A root where only some root moves have a table](#a-root-where-only-some-root-moves-have-a-table).

At a root in the tablebase fisher does not choose by its search alone
(fisher-wkh.6; fisher-r6y D128, D137 and D154). It gives each root move a
tablebase rank, as Stockfish 19's `rank_root_moves` does. It searches only
the root moves of the best rank. Under MultiPV it fills the variations rank
by rank, with the score ordering the root moves inside a rank. It reports
each root move's table score in place of the searched score. Before depth 1
finishes it answers with a root move of the best rank. Each of those steps
could look at a root move that is not eligible. The two sessions test that
none does:

| Claim | Proved wrong by | Expected value from | Session |
|---|---|---|---|
| Before depth 1 finishes, fisher answers with the eligible root move of the best tablebase rank among the eligible root moves | `go nodes 0 searchmoves ...` answers a root move that is not eligible, or an eligible root move of a worse rank | The owner's decision on fisher-7vo ("The restriction applies to the held move before depth 1 finishes"), fisher-wkh.6, and the ranks of `syzygy-ranks.py` | `syzygy-fallback` |
| At every finished depth each variation and `bestmove` starts with an eligible root move, and the variations rank only the eligible root moves, by tablebase rank and inside a rank by score | A variation or `bestmove` starts with a root move that is not eligible; the variations are not in the order of the ranks; their number differs from min(MultiPV, eligible root moves); a score is not the root move's table score | The owner's decision ("MultiPV ranks only the allowed moves"), D12, D13, D154, the ranks of `syzygy-ranks.py`, and `../syzygy/search/reference.py` inside a rank | `syzygy-ranking` |

### The two roots

Both roots have a halfmove clock of 0 and use the committed tables of
[`verification/fixtures/syzygy/`](../../fixtures/syzygy/README.md) alone, DTZ files
included, so `root_probe` ranks every root move (the ranking by DTZ) and
nothing is probed below the root (D137). In each, one root move has the
best rank alone, and every restricted list leaves it out. A search that
ignores the list therefore fails every restricted record. `syzygy-ranks.py`
checks, for every such list, that the root move left out ranks strictly
above every eligible root move.

**Three results:** `8/8/1p2K3/k7/8/6P1/8/8 b - - 0 1`, a king and a pawn
each, Black to move. One root move wins, one draws and three lose.

| Root move | Result after it | Tablebase rank | Table score (D154) | Score below it at depths 1 and 2 |
|---|---|---|---|---|
| b6b5 (never listed) | win | 262144 | cp 20000 | cp -28, cp -53 |
| a5a4 | draw | 0 | cp 0 | cp -20, cp -45 |
| a5b4 | loss | -262144 | cp -20000 | cp 10, cp -15 |
| a5b5 | loss | -262144 | cp -20000 | cp -16, cp -41 |
| a5a6 | loss | -262144 | cp -20000 | cp -31, cp -56 |

The score below a root move is what the search alone would say of it. It
puts a5b4, which loses, first at both depths and b6b5, the only win, fourth.
So this root also fails a search that obeys the list but then chooses by its
score: it answers a5b4 where the tablebase says a5a4.

**Ranks by DTZ:** `8/1k6/8/8/K7/8/R7/8 w - - 0 1`, king and rook against
king, White to move. Every root move wins. With three pieces and no pawn,
Stockfish 19 counts the DTZ in the rank (`rankDTZ`, set where `dtz_is_dtm`
holds), so a root move that wins sooner ranks higher.

| Root move | DTZ, counted from the root | Tablebase rank | Score below it at depths 1 and 2 |
|---|---|---|---|
| a4b5 (never listed) | 11 | 262133 | cp 527, cp 515 |
| a2c2 | 13 | 262131 | cp 496, cp 490 |
| a2d2 | 15 | 262129 | cp 499, cp 481 |
| a4b4 | 17 | 262127 | cp 505, cp 487 |
| a4b3, a4a3, a2a3, a2h2, a2g2, a2f2, a2e2, a2b2, a2a1 | 21 | 262123 | cp 505 to cp 473, cp 487 to cp 469 |
| a4a5 | 23 | 262121 | cp 500, cp 482 |

Every table score here is cp 20000, so only the root move of each variation
shows the order. At depth 1 the scores below a2c2, a2d2 and a4b4 run the
other way from their ranks (cp 496, cp 499, cp 505).

Both roots were found by a throwaway random search over the 3 and 4 piece
tables, which is not kept. It looked for one root move alone at the best
rank, a second alone at the next, and nothing played past the horizon after
the root moves the sessions list. `syzygy-ranks.py` checks each property a
record relies on and writes nothing when one fails.
[`syzygy-reference.txt`](syzygy-reference.txt) lists every root move of both
roots with the WDL and DTZ after it, and for each search its eligible root
moves, their ranks and the records derived.

### The lists

| Root | Listed after `searchmoves` | Eligible root moves | Expected |
|---|---|---|---|
| Three results | (no list) | all 5 | b6b5 |
| | `a5a6 a5b5 a5b4 a5a4` | every root move but b6b5 | a5a4 |
| | `a5a4 a5b4`, `a5b4 a5a6 a5a4`, `a5a6 a5a4` | as listed | a5a4 |
| | `e2e4 a5b4 a5b4 a5a4` (one not legal, one twice) | a5b4, a5a4 | a5a4 |
| | `e2e4` (none legal) | all 5 | b6b5 |
| | `a5a6 a5b4` (two losses, one rank) | as listed | a5b4, by its score |
| Ranks by DTZ | (no list) | all 14 | a4b5 |
| | the 13 root moves but a4b5 | as listed | a2c2; with MultiPV 2, a2c2 then a2d2 |
| | `a4b4 a2d2` | as listed | a2d2 |
| | `a4b3 a4b4`, `a4b4 a4a5` | as listed | a4b4 |
| | `a4b4 a2d2 a2c2` with MultiPV 3 | as listed | a2c2, a2d2, a4b4 |

### Where the values come from

- **The tablebase ranks.** Stockfish 19's `root_probe`
  (`src/syzygy/tbprobe.cpp` lines 1790 to 1863 at `sf_19`, `edb0d9d`), as
  [`../syzygy/search/README.md`](../syzygy/search/README.md#the-root-positions)
  describes it, applied by `rank_root_moves` of `../syzygy/search/search.py`
  to the WDL and DTZ after each root move. python-chess 1.11.2 and
  shakmaty-syzygy 0.28.1, the two witnesses of D131, give those and agree on
  every position; the script stops if they do not.
- **The table scores.** D154: cp 20000 for a win, cp 0 for a draw and
  cp -20000 for a loss, from the rank as `../syzygy/options/options.py`
  takes it (`root_probe`'s bound, line 1805).
- **The eligible root moves.** The owner's decision of 2026-11-28, as at
  the top of this README.
- **Before depth 1 finishes.** fisher-wkh.6 answers with a move of the best
  tablebase rank when no depth finished, and the owner's decision restricts
  that move to the eligible root moves. In every list of `syzygy-fallback`
  one eligible root move holds the best rank among them alone, so the
  expected move does not depend on the order of the legal moves (D73).
- **Finished depths.** The eligible root moves by rank, and inside a rank by
  the score below the root move, from `../syzygy/search/reference.py
  --past-the-horizon --evaluation=tables`. A principal variation is literal
  where that reference gives exactly one and it has no move beyond the
  depth, which is every variation here.
- **Node totals.** At a MultiPV setting of 1, a depth-1 total is the number
  of eligible root moves of the best rank among them: only those are
  searched (fisher-wkh.6), each is played once, and nothing is played past
  the horizon after any of them (D145). That gives 1 where one eligible
  root move holds the best rank and 2 for `a5a6 a5b4`. Every other total
  reads `{nodes}`.
- **Stockfish 19** with the same tables, in
  [`syzygy-probes.txt`](syzygy-probes.txt): for every list of both sessions
  it answers with the expected root move, starts every variation with an
  eligible root move, orders the ranks as expected under MultiPV and reports
  the same table scores. For the lists of `syzygy-fallback` it was asked
  `go depth 1`, since it reads `go nodes 0` as no limit. Its order of a5a6
  and a5b4, two root moves of one rank, is its own search's (a5a6 first) and
  is not used.

**The derivation was checked against fisher's search without a list.** The
order inside a rank and the variations rest on the reference standing for
fisher's search below a root in the tablebase. That was checked where main
can already be asked: with no list, MultiPV 5 on the first root and MultiPV 4
on the second, the records `syzygy-ranks.py` derives for `go depth 2` were
played by the runner against fisher at `ae08c0e2` and all matched (ranks in
order, a5b4 before a5b5 before a5a6 inside the losses, every variation). The
run supplied no value.

### What a wrong search gives

| Slip | What it sends | Fails at |
|---|---|---|
| Ignores the list | b6b5 and a4b5 | Every restricted record of both sessions |
| Obeys the list, but before depth 1 answers the first eligible legal move | a5b4 for `a5a6 a5b5 a5b4 a5a4`, and a2a1 for the 13 (fisher at `ae08c0e2`, with no `SyzygyPath`, answers `go nodes 0` on these roots with a5b4 and a2a1) | `syzygy-fallback`, both roots |
| Obeys the list, but before depth 1 answers the first listed move | a5a6, a5b4, a2a1, a4b4 or a4b3 | `syzygy-fallback`: the expected move is listed first in two lists only (`a5a4 a5b4` and `a4b4 a4a5`) |
| Obeys the list, but orders the eligible root moves by score, not by rank | a5b4 at cp 10 for `a5b4 a5a6 a5a4`; a4b4, a2d2, a2c2 at depth 1 | `syzygy-ranking`, both roots |
| Takes the best rank from every root move, not from the eligible ones | b6b5, or no variation at all, since no eligible root move has that rank | Every restricted record |
| Searches every eligible root move at a root in the tablebase | `nodes 3` at depth 1 for `a5b4 a5a6 a5a4` | `syzygy-ranking`, where `nodes 1` is expected |
| Counts MultiPV against the legal moves | Three variations for `a5a6 a5a4` | `syzygy-ranking` |
| Keeps the restriction, or the ranks of the eligible root moves, for the next `go` | a5a4 where no move is listed | The `go` with no list that follows a restricted one, in both sessions |

### Runs against fisher at ae08c0e2

On 2026-12-13, in a throwaway worktree of `origin/main` at `ae08c0e2`, the
current runner played copies of both sessions in
`verification/expectations/searchmoves/sessions/`, registered under `play_transcript` by a
throwaway change to `crates/fisher/tests/transcripts.rs`. Nothing of it was
committed and no value came from it. fisher at `ae08c0e2` ignores
`searchmoves`.

| Session | Failed at | fisher sent |
|---|---|---|
| `syzygy-fallback.uci` | line 40, `bestmove a5a4` | `bestmove b6b5` |
| `syzygy-ranking.uci` | line 49, `cp 0 nodes 1 ... pv a5a4` | `cp 20000 nodes 1 ... tbhits 5 ... pv b6b5` |

Each fails at its first restricted search, because fisher answers with the
root move the list leaves out. The records before it, where no move is
listed, matched. A copy of each session with only the searches that must
already hold (no list, and `searchmoves e2e4`, where no listed move is
legal) passed: seven searches, the `Found` line and the literal `nodes 1`
among them. So the two sessions wait on the restriction alone.

### What these two sessions do not pin

- **Several eligible root moves at the best rank, before depth 1.** fisher
  then answers the first of them in the order of the legal moves, which has
  no source outside fisher for these roots (D73). No list here has such a
  tie; `syzygy-ranks.py` refuses one.
- **`tbhits` as a number.** It reads `{tbhits}`, as in the other sessions at
  a root in the tablebase (`syzygy-partial-coverage` writes it as a number,
  for the reason given in its section). Stockfish 19 counts one hit per eligible root
  move it ranks (3 for `a5b4 a5a6 a5a4`, 13 for the 13), and counts a
  duplicate twice (3 for `e2e4 a5b4 a5b4 a5a4`). fisher at `ae08c0e2`
  counts every root move (5 and 14). Whether fisher's count follows the
  list is left to fisher-7vo under "do what Stockfish does".
- **`stop` before depth 1 under `go infinite`.** The sessions reach "before
  depth 1" with `go nodes 0` only, as `held-move.uci` does: a transcript
  cannot make a `stop` arrive before depth 1 finishes.
- **A root ranked by WDL**, where DTZ files are missing, and a cursed win
  or a blessed loss. Both roots use the committed tables with DTZ.
- **A tie in score inside a rank.** At depth 3 a5b5 and a5b4 tie; the
  sessions stop at depth 2.

### A root where only some root moves have a table

Staged on 2026-12-13 for fisher-7vo, after the two sessions above, by the
same author, who implements none of it.
[`syzygy-partial-coverage.uci`](sessions/syzygy-partial-coverage.uci)
is active under [Activation, step 6](#activation).

Stockfish 19 builds its root moves from the list before it ranks them
(`src/thread.cpp` lines 311 to 323 at `sf_19`, `edb0d9d`), so `root_probe`
asks the tables about the eligible root moves alone. And it ranks a root
only when every root move it asks about gives a result
(`src/syzygy/tbprobe.cpp` lines 1929 to 1943). Where only some tables are
loaded the two meet: a root move with no result keeps the root out of the
tablebase only if it is eligible. fisher-wkh.6 ranks as Stockfish does, and
the owner's decision makes `searchmoves` restrict the root moves.

*Note of 2026-12-15 (fisher-7ehf, fisher-8ro2).* The session shows "ranks as
Stockfish does" for a list whose eligible root moves have a table for the
pieces after them, as a5d8 has. After the five root moves that leave the
queen to be taken, Stockfish has a result and fisher's probe has none: see
[The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses).

| Claim | Proved wrong by | Expected value from | Session |
|---|---|---|---|
| At a root with partial table coverage, fisher ranks the root when every eligible root move has a table | `go depth 1 searchmoves a5d8` reports a score other than a5d8's table score, a `tbhits` other than 1, or a move after a5d8 in the variation | The owner's decision on fisher-7vo, fisher-wkh.6, D154, the results of python-chess 1.11.2 and shakmaty-syzygy 0.28.1 after every root move (`syzygy-ranks.py`), and Stockfish 19 with the same tables | `syzygy-partial-coverage` |

**The root:** `1b1r3k/8/8/Q7/8/8/6K1/8 w - - 0 1`, king and queen against
king, rook and bishop, White to move, with a halfmove clock of 0. The
session's `SyzygyPath` names two directories, `verification/fixtures/syzygy` and
`verification/fixtures/syzygy/five pieces`: 36 WDL and 36 DTZ files, the largest of 5
pieces, which is KPPPvK alone. The root has 5 pieces and no castling right,
so what decides is whether each root move asked about gives a result. The
two witnesses agree on all 27, on which give none too.

| Root moves | The position after | Both witnesses | Tablebase rank | Table score (D154) |
|---|---|---|---|---|
| a5d8, which takes the rook and gives check | King and queen against king and bishop, a table of `verification/fixtures/syzygy` | WDL -2, DTZ -2 for Black: White wins | 262144 | cp 20000 |
| a5c7, a5a7, a5e5, a5d5, a5d2, which leave the queen to be taken | 5 pieces, with no table for them (KRBvKQ; python-chess spells it KQvKRB) in either directory; the capture that wins decides the probe before that table is read | WDL 2, DTZ 1 for Black: White loses | -262144 | cp -20000 |
| The other 21: a5a8, a5b6, a5a6, a5h5, a5g5, a5f5, a5c5, a5b5, a5b4, a5a4, a5c3, a5a3, a5a2, a5e1, a5a1 and the six king moves | The same 5 pieces, with no table for them, and no capture decides the probe | no result | none | none |

So 26 root moves leave pieces with no table, and the witnesses give no
result for 21 of them. With every legal root move, `root_probe` fails on
the 21 and `root_probe_wdl` fails too: the root is not ranked.
`../syzygy/search/reference.py` decides the same (`probes_inside`), and the
script stops if it does not. With a5d8 the only eligible root move, every
root move asked about has a table: the root is ranked.

**The session** sends one search, `go depth 1 searchmoves a5d8`, and expects
`info depth 1 multipv 1 score cp 20000 nodes {nodes} nps {nps} tbhits 1 time {time} pv a5d8`
and `bestmove a5d8`.

| Value | Source |
|---|---|
| `score cp 20000` | a5d8's table score (D154), from its rank 262144, as in the two sessions above. Stockfish 19 reports cp 20000. |
| `tbhits 1` | One hit for each root move ranked (fisher-wkh.6; Stockfish 19 adds the number of its root moves while the root is in the tablebase, `src/search.cpp` line 2282), and a5d8 is the only root move ranked. At depth 1 nothing below the root is probed (D137; the position after a5d8 is at the horizon). Stockfish 19 reports `tbhits 1`. |
| `pv a5d8` | D154: at a root in the tablebase the variation has no move beyond the depth. The runner's replay (`verify_ranked_root`) holds it to that. |
| `nodes {nodes}` | a5d8 gives check, so the search plays on past the horizon (D145) and no total has a source outside fisher. Stockfish 19 counts 3, which is not used. |
| `bestmove a5d8` | The only eligible root move. |
| The `Found` line | [`../syzygy/sessions/two-directories.uci`](../syzygy/sessions/two-directories.uci) (D129), and Stockfish 19. |

`tbhits` is a number here because it records how many eligible root moves
were ranked. This session establishes that excluded moves with missing
tables do not prevent ranking. The
[excluded-broken-table session](#a-root-where-the-other-root-moves-read-a-broken-table)
checks that the engine skips probes for excluded moves.

**What a search that requires a result for every legal root move sends.**
It has no result for 21 root moves if it probes as the witnesses do, and
for 26 if its probe gives no result where the pieces have no table. Either
way it does not rank the root. It then searches
a5d8 as at any root and reports the score of its search. The reference
gives that record: at depth 1 a5d8 scores cp 969 with the variation
`a5d8 h8g7 d8b8`, and nothing is probed, since the position after a5d8 is
at the horizon. So it sends
`info depth 1 multipv 1 score cp 969 nodes {nodes} nps {nps} tbhits 0 time {time} pv a5d8 h8g7 d8b8`
and `bestmove a5d8`. The session fails it on the score, on `tbhits` and on
the variation. Its `bestmove` is the same, so the `info` record alone tells
the two apart. `syzygy-ranks.py` derives this record too and stops unless
the session's score differs from it.

**What counting a hit for every result does.** Take a search that probes
every legal root move, passes over those with no result and ranks the
eligible root moves alone, but counts a hit for every result. Its `tbhits`
depends on its probe. The witnesses give six results (a5d8 and the five
that lose the queen), so counting those gives `tbhits 6`, which fails on
`tbhits 1`. fisher's probe gives no result where the pieces have no WDL
table, before it looks at captures (D139 of fisher-r6y, on the table
catalog; `wdl_with_moves` in
[`crates/tablebase/src/probe.rs`](../../../crates/tablebase/src/probe.rs)).
After the five that lose the queen it has no result, so a fisher that
probed all 27 and counted every result would count a5d8 alone, send
`tbhits 1` and pass. fisher-lptr records a review of 2026-12-15 that tried
this on a scratch copy of fisher and got `score cp 20000` and `tbhits 1`.
No value here comes from it. So `tbhits 1` does not show that fisher counts
the eligible root moves alone.

**Stockfish 19** with the same two directories
([`syzygy-probes.txt`](syzygy-probes.txt), the third probe) answers
`go depth 1 searchmoves a5d8` with `score cp 20000`, `tbhits 1` and
`bestmove a5d8`, and `go depth 1` with no list with cp 593 from its own
search and `tbhits 0`: ranked for the list, not ranked without it. The
moves after a5d8 in its variation come from the DTZ tables and are not
used.

**Run against fisher at `ae08c0e2`.** On 2026-12-13, in a throwaway
worktree of `origin/main` at `ae08c0e2`, the current runner played a copy
of the session in `verification/expectations/searchmoves/sessions/`, registered under
`play_colon_separated_transcript` by a throwaway change to
`crates/fisher/tests/transcripts.rs`. Nothing of it was committed and no
value came from it.

| Session | Failed at | fisher sent |
|---|---|---|
| `syzygy-partial-coverage.uci` | line 44, `score cp 20000 ... tbhits 1 ... pv a5d8` | `score cp 969 nodes 39 ... tbhits 0 ... pv a5d8 h8g7 d8b8` |

fisher at `ae08c0e2` ignores `searchmoves`: it asks about all 27 root
moves, does not rank the root and searches them all (39 nodes). Its score
and variation are the ones the reference gives for a root that is not
ranked, so the reference stands for fisher's search at this root too. The
`Found` line before it matched.

**What this session does not pin:**

- **Depth 2 and beyond, and MultiPV, at such a root.** The script derives
  depth 1 only there, with one variation in the session.
- **A list where an eligible root move has no result.** The root is then not
  ranked for that list either, and the search probes below the root (D128).
  Nothing here stages it.
- **A list where an eligible root move has a result from the witnesses and
  no table for the pieces after it**: a5c7, a5a7, a5e5, a5d5 or a5d2. Added
  on 2026-12-15. For the lists tested, where every eligible root move has
  a result, Stockfish ranks the root, and D139 gives fisher's probe no
  result after these moves. No record is staged for such a list, and
  `syzygy-ranks.py` refuses it: see
  [The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses).
- **Windows**, where the separator of `SyzygyPath` is a semicolon (D129).

### The lists `syzygy-ranks.py` refuses

Added on 2026-12-15 for fisher-7ehf and fisher-8ro2, by an author who
implements none of it. It changes no session, record or decision.
[`syzygy-generator-lists.tsv`](syzygy-generator-lists.tsv) was staged first,
in a commit of its own, before the change to `syzygy-ranks.py` that meets
it.

**The boundary.** `syzygy-ranks.py` derives a record for a `go` only when,
for every eligible root move, every position reached from the position after
it by captures alone, that position among them, has pieces with a WDL table
in the directories loaded. Two kings need none. Otherwise it stops. After
this refusal, and after the refusal of a command outside the form below, no
account is written: `syzygy-reference.txt` stays as it was. The check of
the script confirms that on the file, once with no output file and once
with an earlier one, for the stops it runs the whole script on: a session
holding `go depth 1 searchmoves a5d8 a5c7`, one for each of the twelve
commands outside the form, and every refused case of the two files on send
lines and send records below. One stop it tests in memory only, at a list
holding a root move with no result (`a5d8 a5a8`): the stop is raised and
nothing is added to the account, and no file is involved. The eleven
refused lists are tested in memory in the same way. At the root of
`syzygy-partial-coverage.uci` the rule leaves
a5d8, the session's list. The staged file holds twelve lists: a5d8 alone is
derived, and a5c7, a5a7, a5e5, a5d5 and a5d2 are refused alone, each beside
a5d8, and all together with it. A refusal names the first listed move whose
pieces have no WDL table. That order holds among root moves with a result:
a list that also holds a root move with none, such as `a5c7 a5a8` or
`a5a8 a5c7`, stops for that instead, wherever the move stands, and names no
move (seen at `b8fffb7e`). At `0c920f1b`, before fisher-7ehf changed
the script, it derived a record for all twelve, so the eleven refusals
failed against it. The rows say what the generator takes as input. They are
not an expected record for fisher.

**The commands it takes.** Added on 2026-12-15 after a review of #372.
`syzygy-ranks.py` derives records for the forms of `go` the four sessions
send, and for no other spelling: `go depth N` or `go nodes 0`, then at most
one `searchmoves` clause, last, of lowercase UCI moves, with single spaces.
All 23 searches of the sessions have that form. The script checks every `go`
of every session against it before it derives anything, and stops on the
first outside it. [`syzygy-generator-commands.tsv`](syzygy-generator-commands.tsv)
holds the form and eighteen commands, staged before the change that meets
them: five it derives, one in the form that it refuses for a missing WDL
table, and twelve outside the form that it refuses as written.

At `7da4bde7`, before that change, the script ended the list at the first
word that was not a lowercase UCI move and dropped the rest without a word.
It derived `go depth 1 searchmoves a5d8 A5C7` and
`go depth 1 searchmoves a5d8 searchmoves a5c7` as a5d8 alone, in the written
account too, though it refused a5c7 written plainly. No source outside
fisher gives a5d8 alone for either. Stockfish at `edb0d9db` lowercases the
list and reads the rest of the line into it (`src/uci.cpp` lines 199 to
203), and sends `tbhits 2` for both. The decision on fisher-7vo ends the
list at the first word that is not a move and leaves capitals to the
implementer. The generator does not choose: it refuses what the sessions do
not send. It is not a second UCI parser, and the form says nothing about how
fisher reads a `go`.

**The bytes of a send line.** Added on 2026-12-15 after a second review of
#372. The form is a rule about text, and a session gives bytes. The runner
splits a session with Rust's `str::lines`, where a line ends at LF or at
CR LF and a CR alone ends none, and in a send record it decodes `\t`, `\r`,
`\\` and `\xNN`; a `>CR` record sends CR in place of LF
([UCI transcripts](../README.md#uci-transcripts)). So the script takes a
session's lines as the runner does, and stops on a CR that is not directly
before LF. It takes a send record only as `> ` followed by bytes 20 to 7e
other than a backslash: no `>CR` record, no escape and no TAB. It decodes
nothing, so a record whose escapes spell a command in the form is refused
too. All 41 send records of the four sessions are within these bounds, and
no session holds a CR. The script makes these checks on every session before
it derives a search, and a stop leaves `syzygy-reference.txt` as it was,
absent or present.

[`syzygy-generator-send-bytes.tsv`](syzygy-generator-send-bytes.tsv) holds
the rule and twelve replacements for the `go` line of
`syzygy-partial-coverage.uci`, each written as hexadecimal bytes and staged
before the change that meets them. Two derive: the line ending in LF, and
in CR LF. Ten are refused: a CR alone before and after a comment, a `>CR`
record with a list outside and inside the form, TAB after `go` and after
`>`, and the escapes `\t`, `\x67`, `\x38` and `\r`.

At `b8fffb7e`, before that change, the script read a session with Python's
universal newlines, where a CR alone ends a line. Two rows show it. In
`> go depth 1 searchmoves a5d8`, CR, `# a5c7` the script saw the staged
command and then a comment; the runner sends one command that ends in
`a5d8`, CR, `# a5c7`. In `# a5c7`, CR, `> go depth 1 searchmoves a5d8` the
script saw a comment and then the staged command; the runner sees one
comment and sends no `go`. The script derived both and wrote the output
over an earlier file. On five other rows the script stopped only at the record
itself, after deriving the 21 searches of the two sessions read first; it
left the output alone. It met the remaining five rows.

**The records it takes.** Added on 2026-12-15 after a third review of #372.
Under UCI an unknown word before a command is skipped:
[`go-infinite.uci`](../uci/sessions/go-infinite.uci) stages `> unknown go infinite`
as a search, and the runner takes the first known command word of a send,
wherever it stands. So `> unknown go depth 1 searchmoves a5d8` is a `go`
that does not begin with the word. The script does not look for it. It
takes a send record only when its text is `quit` or begins with `go`,
`position fen`, `setoption name SyzygyPath value` or
`setoption name MultiPV value` and a space, as all 41 send records of the
four sessions do, and it refuses any other as written. It checks every
record of every session before it derives a search: the sessions in the
order of `syzygy-reference.txt`, each from the top. It stops at the first
record that fails this rule, the form or the rule on bytes, and names it.
The checks that need the tables come after.

[`syzygy-generator-records.tsv`](syzygy-generator-records.tsv) holds the
rule and eight cases, staged before the change that meets them. One is the
sessions as committed and derives. Seven are refused: a `go` behind one
unknown word and behind two; `isready`, which holds no `go`; the prefixed
`go` in the third session together with `go nodes 1` in the fourth, where
the stop names the prefixed `go`; that `go nodes 1` alone, which is then
named; and two controls for the rule on bytes, a TAB in a `position` record
and a line ending in CR CR LF, whose first CR stays in the record.

At `6be7314a`, before that change, the script held a record to the form
only when its text began with `go`. It met the two prefixed commands and
`isready` as unexpected records while deriving, after 21 searches, and it
named `go nodes 1` ahead of the prefixed `go` before it. It left the output
alone each time. It met the two controls. A copy of it without the bounds
on bytes fails the first, and a copy that drops every CR at the end of a
line derives the second and writes the output; each copy meets all twelve
rows of `syzygy-generator-send-bytes.tsv`.

**Why those five.** The pieces after each (KRBvKQ) have no table in either
directory, and the readers do not agree on what a probe then gives:

| Reader | After a5c7, a5a7, a5e5, a5d5, a5d2 | After the other 21 with no table |
|---|---|---|
| python-chess 1.11.2 and shakmaty-syzygy 0.28.1, the two witnesses | WDL 2, DTZ 1 | no result |
| Fathom at `c9c6fef0dddc05d2e242c183acf5833149ab676d`, `probe_wdl` and `probe_dtz` | WDL 2 and DTZ 1, with `success` 2 | no result |
| Stockfish at `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, `Tablebases::probe_wdl` and `probe_dtz` | WDL 2 and DTZ 1, with `ZEROING_BEST_MOVE` | no result |
| fisher's probe, by D139 | no result | no result |

The first three rows are runs of 2026-12-15 with the session's two
directories at `0c920f1b`, each reader asked directly, with no search. The
last row is read from D139 and from `wdl_with_moves` in
[`crates/tablebase/src/probe.rs`](../../../crates/tablebase/src/probe.rs) at
`0c920f1b`; fisher was not run.

The readers of the first three rows try captures before the table of the
position's own pieces (python-chess 1.11.2, `chess/syzygy.py`, `probe_ab`;
Fathom `src/tbprobe.c` lines 1964 to 1999; Stockfish
`src/syzygy/tbprobe.cpp` lines 1456 to 1513; shakmaty-syzygy agrees with
python-chess on all 27). After each of the five, Black
takes the queen and is left with king, rook and bishop against king, a table
of `verification/fixtures/syzygy`, and a win. The probe ends there and never looks for
KRBvKQ. fisher's probe looks for the table of the position's own pieces
first and gives no result without it (D139, the table catalog). D139 names
Fathom and Stockfish as what it follows. That holds where no capture decides
the probe, as after the other 21, and not after these five. The decision
stands as written.

**A missing WDL table and a missing DTZ table.** The published KRBvKQ tables
were added to the two directories outside the repository: the WDL table
alone, the DTZ table alone, and both. Both pinned readers give WDL 2 and
DTZ 1 after the five in all four cases, so neither table is read there.
After a5a8, one of the 21, they give no result with no table or the DTZ
table alone, and WDL 0 and DTZ 0 once the WDL table is loaded.

**26 and 21.** 26 root moves leave pieces with no table. python-chess,
shakmaty-syzygy, Fathom and Stockfish each give a result after 5 of them and
none after 21, and each was asked directly about all 27 (fisher-8ro2 has the
four runs; shakmaty-syzygy's is of 2026-12-15T18:37Z). Where this README, a
session or `syzygy-probes.txt` says a root move has "no table" and counts
21, it counts the root moves with no probe result.

**Fathom's entry points.** The Fathom row uses the static `probe_wdl` and
`probe_dtz`, reached by compiling the unmodified `tbprobe.c` into the
probing program. Fathom's public `tb_probe_wdl` returns a failure whenever
the halfmove clock is not 0, and it is 1 after each of the five: that is a
condition on the caller, not on a table. With the clock set to 0 it returns
a win at all five. `tb_probe_root` at one of the five fails with the
session's directories, because it asks about every legal move there and the
others need KRBvKQ.

**Stockfish over UCI.** The same revision, built from source, with the
session's `SyzygyPath` and one fresh process for each list:

| `go depth 1 searchmoves` | Score | `tbhits` |
|---|---|---|
| `a5d8` | cp 20000 | 1 |
| each of `a5c7`, `a5a7`, `a5e5`, `a5d5`, `a5d2` alone | cp -20000 | 1 |
| `a5d8 a5c7` | cp 20000 | 2 |
| `a5c7 a5a7 a5e5 a5d5 a5d2` | cp -20000 | 5 |
| `a5d8 a5c7 a5a7 a5e5 a5d5 a5d2` | cp 20000 | 6 |
| `a5d8 a5a8` | cp 593 | 0 |

Stockfish ranks the root for each of the nine lists above, in which every
eligible root move has a result. It does not rank it for `a5d8 a5a8`, where
a5a8 has none. No other list was run. D128 ranks the root moves as
Stockfish's `rank_root_moves` does, and D139 gives fisher's probe no result
after the five: for the lists ranked above that hold one of them, the two
lead to different records. Neither decision is changed here and no record is
staged for either. The generator refuses those lists so that no record
follows the witnesses by default.

**Why the rule walks the captures.** The readers that try captures first
also differ among themselves on which tables a probe needs. With the tables
of 3 and 4 pieces less KQvKR, and KRBvKQ added, at
`1b5k/Q7/8/8/8/8/6K1/1r6 w - - 0 1` the capture a7b8 leaves the pieces of
KQvKR, where b1b8 wins. Fathom gives no result. Stockfish, python-chess and
shakmaty-syzygy give WDL 2 and DTZ 12.

The walk establishes one thing: every position reached by captures has a
WDL table loaded, so no WDL probe on that path meets a missing one. It does
not show that the readers agree, and it says nothing about DTZ. A DTZ probe
also plays pawn moves, promotions among them, into pieces the walk never
visits. At `7k/P7/8/8/8/8/1PP5/K7 w - - 0 1`, with the session's two
directories, no capture is legal and KPPPvK is loaded, so the walk passes.
python-chess gives WDL 2 and no DTZ there, for want of the WDL table of
KQPPvK; shakmaty-syzygy, Fathom and Stockfish give WDL 2 and DTZ 1 (runs of
2026-12-15). For the positions it asks about, the script's earlier checks
still apply: it stops where a witness gives one of WDL and DTZ alone, and
where the two witnesses differ.

For the three `SyzygyPath` values the script knows, the walk refuses the
same root moves as asking for the table after the root move
alone: every table of 3 and 4 pieces is committed.

**The `Found` line.** Each `Found` line this README and `syzygy-probes.txt`
give as Stockfish's comes from directories where every DTZ table has its WDL
table: 35 and 35, or 36 and 36. Where a DTZ table has no WDL table the
readers part again. With `KRBvKQ.rtbz` alone added to the session's two
directories, Stockfish at `edb0d9db` writes
`Found 36 WDL and 37 DTZ tablebase files (up to 5-man).`
(`src/syzygy/tbprobe.cpp` lines 580 to 595), and Fathom counts 36 and 36.
D139 does not count such a table and says that keeps fisher's line equal to
Stockfish's. No directory under `verification/fixtures/syzygy` holds such a table, so no
`Found` line here is affected, and fisher was not run on one.

The commands and a summary of each run are on fisher-8ro2 and fisher-7ehf.
The two probing programs and the raw output of the runs are not kept there
or in this repository.

### A root where the other root moves read a broken table

Staged on 2026-12-13 for fisher-7vo, after the three sessions above, by the
same author, who implements none of it.
[`syzygy-excluded-broken-table.uci`](sessions/syzygy-excluded-broken-table.uci)
is active under [Activation, step 7](#activation).

The sessions above cannot tell a fisher that asks the tables about the
eligible root moves alone from one that asks about every legal root move
and then drops the results it does not need: both send the same records.
A broken table tells them apart. A table with a bad magic number is
reported, never read as a result (fisher-r6y D135), and fisher ends with
one info string when it meets one (D130). So a fisher that asks about a
root move whose position is read from such a table ends, and one that
never asks plays on.

| Claim | Proved wrong by | Expected value from | Session |
|---|---|---|---|
| fisher asks the tables about the eligible root moves alone: a broken table that only root moves that are not eligible would read is never read | `go depth 1 searchmoves d5b5` ends fisher with `info string tablebase failed: ...`, or sends a score other than d5b5's table score, a node total other than 1, a `tbhits` other than 1, or a move after d5b5 | The owner's decision on fisher-7vo, fisher-wkh.6, D154, D145, D130 and D135, the results of python-chess 1.11.2 and shakmaty-syzygy 0.28.1 after every root move (`syzygy-ranks.py`), and Stockfish 19 with the same `SyzygyPath` | `syzygy-excluded-broken-table` |

**The tables.** The session's `SyzygyPath` is
`verification/fixtures/syzygy/broken/wdl-bad-magic:verification/fixtures/syzygy`. The first
directory holds a copy of `KRvKN.rtbw` whose first byte is changed, so its
first four bytes are `8e e8 23 5d` and not the WDL magic number
`71 e8 23 5d`, beside an intact `KRvKN.rtbz`
([`verification/fixtures/syzygy/README.md`](../../fixtures/syzygy/README.md#the-broken-copies)).
The second holds the 35 intact pairs, `KRvKN` among them. Two things about
a table that lies in two directories matter here, and both are Stockfish
19's:

- **It is counted once**, so the `Found` line is that of `verification/fixtures/syzygy`
  alone, 35 and 35 (`TBTables::add`, `src/syzygy/tbprobe.cpp` lines 572 to
  595; Stockfish 19 sends that line). `../syzygy/README.md` records the
  same choice and says no session of its own stages it.
- **The first one found is read** (`TBFile`, lines 253 to 262), so the
  broken copy stands in front of the intact one. The expected records do
  not depend on this. What a wrong search does with the session does: if
  fisher read the later copy, nothing here would be broken. fisher at
  `ae08c0e2` reads the first (the run below).

Both witnesses read the copy of the directory added last, so the script
hands them the two directories in the reverse order and checks, on the
position of `../syzygy/broken.tsv`, that each then gives its error for the
bad magic number.

**The root:** `8/8/8/1n1R4/8/5K1k/8/8 w - - 0 1`, king and rook against
king and knight, White to move, with a halfmove clock of 0: the position of
`broken.tsv` with the other color to move. It has 18 root moves.

| Root moves | The position after | Read from | With the intact tables alone |
|---|---|---|---|
| d5b5, which takes the knight | King and rook against king, Black to move | `verification/fixtures/syzygy/KRvK.rtbw`, intact: WDL -2, DTZ -4 for Black from both witnesses, the same with and without the broken copy in front | A win: rank 262144, cp 20000 |
| d5h5, which mates | All four pieces | `verification/fixtures/syzygy/broken/wdl-bad-magic/KRvKN.rtbw`: an error from both witnesses | A win: rank 262144, cp 20000 (the search alone finds mate 1) |
| d5d8, d5d7, d5e5, d5c5, d5d3, d5d2, d5d1, f3f4, f3e3, f3f2 | All four pieces | The same broken table: an error from both | Wins: rank 262144, cp 20000 |
| d5d6, d5g5, d5f5, d5d4, f3e4, f3e2 | All four pieces | The same broken table: an error from both | Draws: rank 0, cp 0 |

So 17 of the 18 root moves read the broken table, and d5b5 alone does not.
d5b5 is not the best root move: d5h5 mates. The list leaves d5h5 out.

**The session** sends one search, `go depth 1 searchmoves d5b5`, and expects
`info depth 1 multipv 1 score cp 20000 nodes 1 nps {nps} tbhits 1 time {time} pv d5b5`
and `bestmove d5b5`.

| Value | Source |
|---|---|
| `score cp 20000` | d5b5's table score (D154), from its rank 262144. Stockfish 19 reports cp 20000. |
| `nodes 1` | Only d5b5 is searched and it is played once (fisher-wkh.6). Nothing is played past the horizon after it (D145): Black is not in check, has a legal move and has no capture. Stockfish 19 also counts 1. |
| `tbhits 1` | One hit for each root move ranked (fisher-wkh.6; Stockfish 19, `src/search.cpp` line 2282), and d5b5 is the only root move ranked. At depth 1 nothing below the root is probed (D137). Stockfish 19 reports `tbhits 1`. |
| `pv d5b5` | D154: no move beyond the depth at a root in the tablebase. |
| `bestmove d5b5` | The only eligible root move. |
| The `Found` line | As above: each table counted once. |

**What a search that probes every legal root move does.** It asks about a
root move whose position is read from the broken `KRvKN.rtbw`. The order
does not matter: 17 of the 18 read it. Under D135 that table is reported
and gives no result, and under D130 fisher ends with one info string. The
text `../syzygy/README.md` proposes for it is
`info string tablebase failed: verification/fixtures/syzygy/broken/wdl-bad-magic/KRvKN.rtbw has a bad magic number; exiting`.
fisher then sends neither the `info` record of the search nor a
`bestmove`, and exits with a failure status. The session fails it at the
`info` record, whatever the wording of the text. This comes from the rules
and from Stockfish 19, not from a run of fisher-7vo's branch.

A search that probed every legal root move and took the error for a
missing table would break D135. What it then sent would depend on what it
does about a missing table. If it also required a table for every legal
root move, it would not rank the root and would send
`score cp 513 ... tbhits 0 ... pv d5b5`, the reference's score for d5b5,
and fail on the score and on `tbhits`. If it dropped the error without a
word and still ranked d5b5 and counted a hit for it alone, it would pass:
the session cannot see a probe that leaves no trace.

**Stockfish 19** with the same `SyzygyPath`
([`syzygy-probes.txt`](syzygy-probes.txt), the fourth probe) sends
`score cp 20000 nodes 1 ... tbhits 1` and `bestmove d5b5` for
`go depth 1 searchmoves d5b5`, twice in a row. For `go depth 1` with no
list, in the same process, it writes
`Corrupted table in file verification/fixtures/syzygy/broken/wdl-bad-magic/KRvKN.rtbw`
and ends with exit status 1 before any record of the search. With the
intact tables alone (the fifth probe) it sends the same record for the
list, and with no list ranks the root, counts 18 hits and mates with d5h5.

**Run against fisher at `ae08c0e2`.** On 2026-12-13, in a throwaway
worktree of `origin/main` at `ae08c0e2`, the current runner played a copy
of the session in `verification/expectations/searchmoves/sessions/`, registered under
`play_colon_separated_transcript` by a throwaway change to
`crates/fisher/tests/transcripts.rs`. Nothing of it was committed and no
value came from it.

| Session | Failed at | fisher sent |
|---|---|---|
| `syzygy-excluded-broken-table.uci` | line 51, `info depth 1 multipv 1 score cp 20000 nodes 1 ... tbhits 1 ... pv d5b5` | `info string tablebase failed: verification/fixtures/syzygy/broken/wdl-bad-magic/KRvKN.rtbw has a bad magic number; exiting` |

fisher at `ae08c0e2` ignores `searchmoves`, asks about every root move,
reads the broken table and ends, as derived. The `Found` line before it
matched, so main counts the table once and reads the first copy.

**What this session does not pin:**

- **A probe that leaves no trace**, as above.
- **The other five broken copies**, and a broken DTZ table. The session
  uses the bad WDL magic number alone, which fails every probe that reads
  the table.
- **The text fisher ends with.** The session never expects it.
- **Depth 2 and beyond, and MultiPV, at this root.** The script derives
  depth 1 only there.
- **Windows**, where the separator of `SyzygyPath` is a semicolon (D129).

### Producing the files again

From this directory, with python-chess 1.11.2 and the shakmaty-syzygy probe
of [`../syzygy/README.md`](../syzygy/README.md#producing-the-files-again)
(any path serves for the virtual environment and the probe):

```sh
python3 -m venv /tmp/syzygy-venv && /tmp/syzygy-venv/bin/pip install chess==1.11.2
cargo build --release --manifest-path ../syzygy/shakmaty-probe/Cargo.toml --target-dir /tmp/syzygy-probe
/tmp/syzygy-venv/bin/python -I syzygy-ranks.py /tmp/syzygy-probe/release/shakmaty-probe
```

It takes about a second and writes `syzygy-reference.txt` again, byte for
byte. It was seen to stop, and write nothing, on two broken copies of the
sessions: `bestmove b6b5` after `go nodes 0 searchmoves a5a6 a5b5 a5b4 a5a4`,
and a2d2 before a2c2 at depth 1 of `go depth 2 searchmoves a4b4 a2d2 a2c2`.
It also stopped on seven broken copies of `syzygy-partial-coverage.uci`:
`score cp 969`, `tbhits {tbhits}`, `pv a5d8 h8g7 d8b8` and `bestmove a5c7`
in place of the staged values, and the commands `go depth 1` (no list),
`go depth 1 searchmoves a5d8 a5a8` (a5a8 has no table) and
`go depth 2 searchmoves a5d8` (it derives depth 1 only at that root).
And on nine broken copies of `syzygy-excluded-broken-table.uci`:
`score cp 513`, `nodes {nodes}`, `tbhits {tbhits}`, `pv d5b5 h3h4` and
`bestmove d5h5` in place of the staged values, the commands `go depth 1`
(no list), `go depth 1 searchmoves d5b5 d5h5` (d5h5 reads the broken
table) and `go depth 2 searchmoves d5b5`, and the two directories of the
`SyzygyPath` in the other order.
[`syzygy-probes.txt`](syzygy-probes.txt) says how Stockfish 19 was run.

[`check-syzygy-generator.py`](check-syzygy-generator.py) checks the script
itself, with the same interpreter and probe:

```sh
/tmp/syzygy-venv/bin/python -I check-syzygy-generator.py /tmp/syzygy-probe/release/shakmaty-probe
```

It holds the script to each row of
[`syzygy-generator-lists.tsv`](syzygy-generator-lists.tsv) and
[`syzygy-generator-commands.tsv`](syzygy-generator-commands.tsv), confirms
that refusals for out-of-form commands or missing WDL tables leave
`syzygy-reference.txt` as it was, and derives the reference again in a
temporary directory to compare it byte for byte. It takes about a second,
prints `OK` and writes no file here.
For each row of
[`syzygy-generator-send-bytes.tsv`](syzygy-generator-send-bytes.tsv) it puts
the row's bytes in place of the `go` line in a copy of
`syzygy-partial-coverage.uci` and runs the whole script, once with no output
file and once with an earlier one.
For each case of
[`syzygy-generator-records.tsv`](syzygy-generator-records.tsv) it does the
same with the lines the case replaces, and holds a stop to the record the
case names.
Neither `scripts/check` nor any workflow runs it, so a change that breaks
the script fails no gate. Run it by hand after any change to
`syzygy-ranks.py`, to the four staged input files or to the four sessions.

### The owner's table and a root in the tablebase

The owner's decision on fisher-7vo (2026-12-13) says a literal depth-1 total
must match the number of distinct eligible root moves at a root the
tablebases do not rank. At a ranked root with MultiPV 1, the total counts
only the eligible root moves in the best eligible rank (fisher-wkh.6).
`go depth 2 searchmoves a5b4 a5a6 a5a4` reports `nodes 1` at depth 1 with
three eligible root moves because only a5a4 holds the best eligible rank.
A total is literal only when every position at the horizon is quiet
(D145). The side to move must have a legal move, be out of check, and have
no capture or promotion to a queen. Elsewhere it reads `{nodes}`.

## Activation

fisher-7vo, in the slice that makes `uci` obey `searchmoves`:

1. Move the ten `.uci` files unchanged into a new directory
   `verification/expectations/searchmoves/sessions/`, as `uci/multipv/` holds the MultiPV
   sessions: the eight of fisher-cyj.1 and fisher-ycgn, and
   `syzygy-fallback.uci` and `syzygy-ranking.uci`
   ([With the tablebase](#with-the-tablebase-fisher-7vo)).
2. Register each in `register_transcripts!` in
   `crates/fisher/tests/transcripts.rs` by its name relative to
   `verification/expectations/uci/sessions/`, for example
   `searchmoves_eligible_root_moves => "searchmoves/eligible-root-moves"`.
   The test `every_transcript_is_played_or_staged` then requires all ten.
   The two tablebase sessions go under `play_transcript`, as
   `syzygy/options/limit-0-ranked-root` does: their `SyzygyPath` names one
   directory, relative to the repository root.
3. Add two assertions to the runner in `crates/fisher/tests/transcripts.rs`,
   each shown failing once against a deliberately broken copy before it is
   relied on:
   - **Every reported root move is eligible.** For each `go` that carries
     `searchmoves`, resolve the eligible root moves as the decision says,
     against the runner's own reference position: the words after
     `searchmoves` up to the first word that is not a UCI move, each kept
     if it is a legal move there, duplicates once, and every legal move if
     none is kept. Fail if the first move of any variation of that search,
     or its `bestmove`, is not one of them. This applies wherever the
     transcript writes `{pv}` or `bestmove {legal}`: the `{pv}` lines below
     one eligible root move at depths 4 and 5, the repeated records in
     `held-move.uci`, and `tied-list-order.uci`. A copy of fisher that
     ignores `searchmoves` must fail `tied-list-order.uci` on this
     assertion if its answer is neither b2b3 nor h2h4 (since fisher-ycgn it
     already fails on the score: g1f3, unrestricted, scores cp 36). It
     applies to the two tablebase sessions as well, whose variations and
     `bestmove` records are all literal. With partial table coverage, the
     runner decides whether the root ranks using only the eligible root
     moves. At a ranked root, `verify_ranked_root` checks each reported
     score against that root move's table score, including moves below
     the best rank.
   - **The two tied searches agree.** In `tied-list-order.uci`, fail if the
     two `bestmove` replies differ, as the runner already compares the two
     runs of `uci/equal-scores.uci`. A copy that breaks ties by the listed
     order answers b2b3, then h2h4, and must fail.
4. Replace the `searchmoves` case in `verification/expectations/uci/sessions/go-parameters.uci`
   with the lines of [`go-parameters-case.txt`](go-parameters-case.txt)
   below its marker, and add a line to that session's header naming
   fisher-7vo. The case it replaces sends `go searchmoves e2e4 d2d4` and
   expects 20 nodes at depth 1; the successor sends `go searchmoves d2d4`,
   because under material any two eligible root moves tied there.
5. Leave `README.md`, `probes.txt`, `reference.py` and `reference.txt` here,
   with `syzygy-ranks.py`, `syzygy-reference.txt` and `syzygy-probes.txt`
   (`syzygy-ranks.py` then reads the two sessions in
   `sessions/`), update the links in this README, and add a
   section to
   [`verification/expectations/README.md`](../README.md) that points here, as for the
   other staged directories.

6. `syzygy-partial-coverage.uci`
   ([A root where only some root moves have a table](#a-root-where-only-some-root-moves-have-a-table)),
   staged after the ten were activated:
   - Move it unchanged into `verification/expectations/searchmoves/sessions/`, beside the
     other two tablebase sessions, and update its links in this README.
     `syzygy-ranks.py` then reads it there.
   - Register it in `register_transcripts!` under
     `play_colon_separated_transcript`, as
     `searchmoves_syzygy_partial_coverage => "searchmoves/syzygy-partial-coverage"`:
     its `SyzygyPath` names two directories with a literal colon, as
     `syzygy/two-directories` does.
   - The assertion of step 3 that every reported root move is eligible
     applies to it.
   - The runner's replay must take the root as ranked for this `go`. At
     `ae08c0e2`, `Tables::ranking` in
     `crates/fisher/tests/support/principal_variation.rs` asks about every
     legal root move. It would find no table for 21 of them, take the root
     as not ranked and replay the record as a search's, which cp 20000 with
     the variation a5d8 does not pass. It has to ask about the eligible
     root moves alone, resolved as in step 3. Show the changed replay
     failing once against a deliberately broken copy (for example
     `score cp 969`, or `pv a5d8 h8g7`) before it is relied on. That is a
     change to a guard, for the owner to read. This session checks which
     moves determine whether the root ranks. Step 7 checks which moves
     the engine probes.

     *Note of 2026-12-15 (fisher-8ro2).* The instruction above stands as
     written on 2026-12-13. Its "no table for 21 of them" counts the root
     moves with no probe result. The pieces after 26 root moves have no
     table. The replay reads the tables with shakmaty-syzygy 0.28.1, which
     gives a result after the other 5, where a capture that wins decides
     the probe before that table is looked for. See
     [The lists `syzygy-ranks.py` refuses](#the-lists-syzygy-rankspy-refuses).

7. `syzygy-excluded-broken-table.uci`
   ([A root where the other root moves read a broken table](#a-root-where-the-other-root-moves-read-a-broken-table)),
   staged after step 6:
   - Move it unchanged into `verification/expectations/searchmoves/sessions/`, beside the
     other three tablebase sessions, and update its links in this README.
     `syzygy-ranks.py` then reads it there.
   - Register it in `register_transcripts!` under
     `play_colon_separated_transcript`, as
     `searchmoves_syzygy_excluded_broken_table => "searchmoves/syzygy-excluded-broken-table"`:
     its `SyzygyPath` names two directories with a literal colon.
   - The assertion of step 3 that every reported root move is eligible
     applies to it.
   - The replay ranks the eligible root moves as in step 6. A probe of
     the position after excluded `d5d8` confirmed that the replay's
     shakmaty-syzygy 0.28.1 reader uses the last copy of `KRvKN.rtbw`,
     the intact one in this `SyzygyPath`. Reversing the directories made
     that reader report bad magic at the first probe. Fisher uses the
     first copy here, so the engine's response distinguishes the probe of
     an excluded move. The probe-all engine failed on line 51 with the
     bad-magic error after accepting `SyzygyPath`.
   - If fisher's reader comes to check a table's magic number when
     `SyzygyPath` is set, and not at the first probe that reads the table
     (the choice `../syzygy/README.md` left to fisher-wkh.3), fisher ends at
     the `setoption` of this session whatever it searches. The session then
     no longer tests the claim. Stop and say so; do not edit it.

If a staged value looks wrong, the implementer stops and says why; nobody
edits these files to make a test pass.

# Expected sessions and values for go searchmoves

Staged on 2026-11-28 by fisher-cyj.1, by an author who implements none of
fisher-7vo. No test reads this directory yet: the transcript tests read only
`expectations/uci/`. fisher-7vo activates it; see [Activation](#activation).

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
| [`eligible-root-moves.uci`](eligible-root-moves.uci) | Depth-1 totals for duplicates, illegal listed moves, no legal listed move, and the next `go`; promotion moves that differ only in the piece kind. |
| [`one-eligible-move.uci`](one-eligible-move.uci) | The exact totals of `go depth 2` below one eligible root move: 22 for `searchmoves e2e4`, 21 for `searchmoves c5d5`. |
| [`restricted-best.uci`](restricted-best.uci) | Scores, principal variations and `bestmove` when the overall best root move is excluded. |
| [`multipv.uci`](multipv.uci) | MultiPV over eligible root moves: the number of variations, their order, their scores, a duplicate. |
| [`remembered-move.uci`](remembered-move.uci) | An excluded move the transposition table remembers from the `go` before, and the reverse. |
| [`searchmoves-first.uci`](searchmoves-first.uci) | `searchmoves` before other words (`depth 5`, `nodes 0`), and `searchmoves` alone at the default depth of 4. Not from Stockfish. |
| [`held-move.uci`](held-move.uci) | The answer before depth 1 finishes (`go nodes 0`) and the held move under `go infinite`. |
| [`tied-list-order.uci`](tied-list-order.uci) | Two tied eligible root moves listed in both orders. It can fail only with the runner assertions in [Activation](#activation). |
| [`go-parameters-case.txt`](go-parameters-case.txt) | The successor of the ignored `searchmoves` case in [`uci/go-parameters.uci`](../uci/go-parameters.uci): one eligible root move, d2d4. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for every Stockfish-order session, one fresh process per probe. |
| [`reference.py`](reference.py) | The plain minimax restricted at the root that gives the scores and principal variations. fisher-esh.2 added the switch `--past-the-horizon` for fisher-esh.3 ([`../past-the-horizon/`](../past-the-horizon/README.md)); without it the output is unchanged. |
| [`reference.txt`](reference.txt) | Its output for every position, depth and list of moves used here. |

Every `.uci` file uses fisher's transcript format and allowances
([`expectations/README.md`](../README.md#uci-transcripts)) and the searched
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

What the probes supply: which root moves are eligible (duplicates, illegal
listed moves, `b7b8` without a piece kind, no legal listed move), that the
restriction ends at the next `go`, that each `bestmove` and every variation
starts with an eligible root move, and that MultiPV reports one variation per
distinct eligible root move. Stockfish's node counts, scores and its choice
among eligible root moves come from its own search and evaluation and are not
used; on the promotion position its evaluation sees all three eligible moves
as about equal and its choice varies.

### The reference minimax

[`reference.py`](reference.py) is a plain minimax written for this staging
from fisher-2aj rules 1 to 7 on python-chess 1.11.2, without reading
fisher's search: material at the horizon, checkmate and stalemate before
it, one node per move played. It restricts the root only and reports, for
each eligible root move, its exact score and the principal variations that
reach it. Before use it reproduced values already in `expectations/`:

| Position | Reference | Already in `expectations/` |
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
promotion position uses depths 1 to 3, where all its variations are unique,
plus one depth-4 score.

No session pins a choice between tied eligible root moves. D73 keeps them
in the order of the legal moves (`rules::Position::legal_moves`), and that
order has no source outside fisher: no document, ADR or published table
states it, and the expected sessions leave it open on purpose ("which nobody
chose", fisher-4yn). Pinning it from fisher's code would let the order fisher
happens to generate today choose an expected value. Where the decision
quotes a tie (`e2e4 e2e4 d2d4` and `e2e4 d2d4` on the starting position),
the sessions use an untied position or one eligible root move instead, and
[`tied-list-order.uci`](tied-list-order.uci) relies on the runner assertions
in [Activation](#activation). What would pin the order: the owner fixing an
order of moves among equal scores (the question parked from fisher-3k5 on
fisher-b2e), or `rules` stating the order of `legal_moves` as part of its
interface.

### fisher's node rule

A node is counted each time a move is played (fisher-2aj rule 7, fisher-r6y
D38), and a reported total adds every finished depth of the `go`. Only two
kinds of total are exact under cutoffs, as in
[`uci-cutoff/README.md`](../uci-cutoff/README.md):

- At depth 1, nothing bounds the root, so every eligible root move is played:
  the total is the number of distinct eligible root moves.
- Below a root with one eligible root move, nothing bounds the replies at
  depth 2 either (owner decision on PR #74, 2026-11-25, for a root with one
  legal move): depth 2 plays the move and every reply. After `e2e4` Black has
  20 replies (published perft of the starting position, 400 = 20 × 20), so
  `go depth 2 searchmoves e2e4` reports 1, then 1 + 1 + 20 = 22. After
  `c5d5` on the promotion position Black has 19, so 1, then 21.

A remembered move or score changes neither: a node is counted when its move
is played, also when its search ends in the table (D93). Every other total
reads `{nodes}`, and so does every total at a MultiPV setting above 1, as in
`uci/multipv/`.

## The positions

The starting position carries the cases the owner's decision quotes and the
specification's example moves.

The promotion position `8/1P6/1k6/2R3n1/5K2/2n5/8/8 w - - 0 1` carries the
scored claims. Black's king on b6 attacks White's rook on c5, and White's
pawn on b7 can promote. A throwaway sampling script (seed 3, not kept) drew
positions of two kings and four to six other pieces and kept the first in
which, at depths 1 to 3 of the reference:

- one root move is the unique overall best at every depth (b7b8q);
- three other root moves score strictly in the same order at every depth,
  all below it (b7b8r, b7b8b, c5d5);
- each of those three reaches its score by exactly one principal variation.

| Root move | Depth 1 | Depth 2 | Depth 3 | Depth 4 |
|---|---|---|---|---|
| b7b8q (never eligible) | cp 800 | cp 300 | cp 600 | |
| b7b8r | cp 400 | cp -100 | cp 200 | cp 200 |
| b7b8b | cp 200 | cp -300 | cp 0 | cp -300 |
| c5d5 | cp 0 | cp -500 | cp -200 | cp -500 |

It catches three plausible slips. A search that drops only b7b8q from all 21
root moves picks c5g5 or c5c3 at depth 2 (cp 200) and c5b5 at depth 3
(cp 300). A search that matches listed moves by their squares alone, without
the piece kind, lets b7b8q in. A search that takes the root move the table
remembers without checking it plays b7b8q in `remembered-move.uci`.

## The claims

The claims and their falsifiers are the owner's table on fisher-7vo.

| Claim | Proved wrong by | Expected value from | Sessions |
|---|---|---|---|
| Only eligible root moves are searched | At depth 1 the nodes differ from the number of distinct eligible moves; `go nodes 0` returns an excluded move; the next `go` stays restricted | UCI specification, Stockfish 19 probes, fisher's node rule | `eligible-root-moves`, `held-move`, `searchmoves-first`, `go-parameters-case.txt` |
| The score and best move are the reference's best among eligible moves | On a position whose overall best move is excluded, the score or `bestmove` differs from plain minimax restricted at the root | `reference.py` | `restricted-best`, `searchmoves-first`, `multipv`, `remembered-move` |
| `go depth 2 searchmoves e2e4` searches an exact total | The total differs from the count under the existing rule for a root with one move: 22 | Stockfish 19 probe for the move; fisher's node rule and published perft for the total | `one-eligible-move` (also `searchmoves-first`, `held-move`) |
| MultiPV ranks eligible moves | The count of variations differs from min(MultiPV, eligible count), a root move repeats, a score differs, or `bestmove` differs from variation 1 | D12, D13, `reference.py` | `multipv`, `remembered-move` |
| Tied eligible root moves keep the order of the legal moves, not the listed order (decision, D73; not a row of the owner's table) | Two searches that differ only in the order of the listed moves answer different tied moves | The owner's decision | `tied-list-order`, with the runner assertions in [Activation](#activation) |
| After fisher-cba, an excluded remembered move is never played or reported | A transposition table best move outside the eligible moves appears in a variation or `bestmove` | The owner's decision | `remembered-move` |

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
- **A duplicate under MultiPV.** With MultiPV 3,
  `go depth 1 searchmoves b7b8b b7b8b c5d5` made Stockfish print the two
  variations of depth 1 twice (probe `multipv`). On the starting position
  (`e2e4 e2e4 d2d4`) it printed them once. fisher reports each finished
  depth once, with one variation per distinct eligible root move (D13).
- **Scores, node counts and the choice among eligible moves**, where
  Stockfish's evaluation and search differ from fisher's by design.

## Runs against fisher at 5a7d332

Both runs were made on 2026-11-28 and then removed. Neither supplied a value.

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
- **The node totals beyond the two exact kinds**, and every total at MultiPV
  above 1.
- **The table between `go` commands before fisher-cba.8.** Until the table
  survives from one `go` to the next, `remembered-move.uci` passes without
  testing the table. Within one restricted `go` the table can only remember
  eligible root moves for the root.

## Activation

fisher-7vo, in the slice that makes `uci` obey `searchmoves`:

1. Move the eight `.uci` files unchanged into a new directory
   `expectations/uci/searchmoves/`, as `uci/multipv/` holds the MultiPV
   sessions.
2. Register each in `register_transcripts!` in
   `crates/fisher/tests/transcripts.rs` by its name relative to
   `expectations/uci/`, for example
   `searchmoves_eligible_root_moves => "searchmoves/eligible-root-moves"`.
   The test `every_transcript_is_played_or_staged` then requires all eight.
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
     one eligible root move at depths 2 and 3, the repeated records in
     `held-move.uci`, and `tied-list-order.uci`. A copy of fisher that
     ignores `searchmoves` must fail `tied-list-order.uci` on this
     assertion if its answer is neither e2e4 nor d2d4.
   - **The two tied searches agree.** In `tied-list-order.uci`, fail if the
     two `bestmove` replies differ, as the runner already compares the two
     runs of `uci/equal-scores.uci`. A copy that breaks ties by the listed
     order answers e2e4, then d2d4, and must fail.
4. Replace the `searchmoves` case in `expectations/uci/go-parameters.uci`
   with the lines of [`go-parameters-case.txt`](go-parameters-case.txt)
   below its marker, and add a line to that session's header naming
   fisher-7vo. The case it replaces sends `go searchmoves e2e4 d2d4` and
   expects 20 nodes at depth 1; the successor sends `go searchmoves d2d4`,
   because any two eligible root moves tie there.
5. Leave `README.md`, `probes.txt`, `reference.py` and `reference.txt` here,
   update the links in this README, and add a section to
   [`expectations/README.md`](../README.md) that points here, as for the
   other staged directories.

If a staged value looks wrong, the implementer stops and says why; nobody
edits these files to make a test pass.

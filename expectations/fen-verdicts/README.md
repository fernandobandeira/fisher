# FEN verdicts for excess material, checks and placement

Staged on 2026-11-28 by fisher-qy2.1, by an author who implements none of
fisher-qy2.2 to fisher-qy2.4. No test reads this directory yet. The
sessions sit outside `uci/`, so the check that every transcript is played
or staged does not see them (see [Activation](#activation)).

| File | What it holds |
|---|---|
| [`verdicts.tsv`](verdicts.tsv) | 52 FENs, each with the verdict `position fen` must give (accept or reject) and the rule it tests. The format is in the file's header. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for every row, one fresh process each, under the row's id. |
| [`excess-material-white.uci`](excess-material-white.uci) | A session that sends three white boards with excess material, then searches the earlier position, then an accepted control. |
| [`excess-material-black.uci`](excess-material-black.uci) | The same for three black boards. |

## Where the verdicts come from

Every verdict is Stockfish 19's, as the decision on fisher-qy2 (2026-11-28)
requires for board placement and checks. Each row was probed in a fresh
process with `position fen`, `d`, `go perft 1` and `quit`; `probes.txt`
holds the script and its output. A rejected FEN printed
`info string CRITICAL ERROR: ... Reason: ...` and exited with status 1. An
accepted FEN printed its board, its `Fen:` and `Checkers:` lines and a
perft count, and exited with status 0.

[Stockfish 19 (sf_19)](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19),
revision `edb0d9db6731067ec50ce619ff372b463bc4dd5d`, the Homebrew arm64
bottle at `/opt/homebrew/bin/stockfish`, as fisher-2ou probed it. Its first
line of output is `Stockfish 19 by the Stockfish developers (see AUTHORS file)`.
Probed on 2026-11-28.

`Position::set` in [`src/position.cpp`](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp)
holds every rule the rows test:

| Lines | Rule | Message |
|---|---|---|
| [219–268](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L219-L268) | Placement is read square by square. A character past the eighth file, other than `/` or a space, fails; so does a `/` after the first rank. | `Invalid file reached.`, `Invalid rank reached.` |
| [260–261](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L260-L261) | A 33rd piece fails. | `More than 32 pieces on the board.` |
| [279–290](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L279-L290) | For each color: more than eight pawns fail; then `max(knights − 2, 0) + max(bishops − 2, 0) + max(rooks − 2, 0) + max(queens − 1, 0) > 8 − pawns` fails. Bishops count together, whatever the color of their squares. | `Too many pieces for WHITE.` / `BLACK.` |
| [383–418](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L383-L418) | An en passant target that no pawn of the side to move can take is dropped, not rejected. | none |
| [437–439](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L437-L439) | The only check rule: the king of the color not to move must not be attacked. Nothing limits how the side to move is in check. | `King can be captured.` |

Lines 279–290 are what the glossary calls excess material.

## The rows

| Rule | Rows | Verdicts |
|---|---|---|
| `control` | The kings alone; the starting position. | Accept |
| `excess-material` | For each of queen, rook, knight and bishop, for White and for Black, with eight pawns and with seven: the board just inside the limit and the board one piece over it (32 rows). | Inside: accept. Over: reject, `Too many pieces for ...` |
| `excess-material` | A mixed sum for each color: six pawns with a second queen and a third knight (inside), and seven pawns with the same pieces (over). Each extra piece alone is within one missing pawn; the two together are not. | Inside: accept. Over: reject |
| `excess-material` | `thirty-three-pieces`, the starting position with a third white knight on a3. | Reject, `More than 32 pieces on the board.` It also has excess material, as the decision says. |
| `excess-material` | `two-bishops-one-square-color`, `B1B1`: two bishops on dark squares and eight pawns. | Accept |
| `excess-material` | `seven-queens-8-pawns-over`, `k7/8/8/8/8/8/PPPPPPPP/QQQQQQQK w - - 0 1`: the board the runner test `the_runner_sets_up_the_fens_fisher_accepts` (`crates/fisher/tests/transcripts.rs`) expects fisher to accept. | Reject, `Too many pieces for WHITE.` See [The runner's queens board](#the-runners-queens-board). |
| `checks` | Two knights giving check, two rooks giving check along one rank, three pieces giving check, and `4r2k/8/8/3p4/8/8/8/4K3 w - d6 0 1`, in check from before Black's last push. | Accept. Stockfish's `Checkers:` lists `a4 a6`, `a4 h4`, `d2 a4 h4` and `e8`. It drops d6: `Fen: 4r2k/8/8/3p4/8/8/8/4K3 w - - 0 1`. |
| `placement` | With `KINGS` = `4k3/8/8/8/8/8/8/4K3`: `KINGS[P]`, `KINGS/P`, `KINGS_`, `KINGS/`, `KINGS[]`, `KINGS/PPPPPPPP`, `KINGS[Qq]`. | Reject, `Invalid file reached.` (`[`, `_`) or `Invalid rank reached.` (`/`) |

The boards of a row type differ only in the pieces on the back rank, behind
a full or nearly full rank of pawns, so nothing else about them can be the
reason for a verdict. Each `inside` board has a perft count, so it is a
position Stockfish can play from. Every row matches the table in the
decision on fisher-qy2; no probe contradicted it.

The bishops of each `excess-material` row stand on squares of both colors
as evenly as the count allows. Only `two-bishops-one-square-color` puts
two on one color. So the bishop rows test Stockfish's count, and that one
row tests that a reader does not count bishops by the color of their
squares, as shakmaty does.

## Which rows each reader gets wrong today

Measured on 2026-11-28 at `f79e596` with a throwaway program, since
deleted, that called `rules::Position::from_fen` for the engine, copied
the session checker's `fen_position` from
`crates/uci/tests/support/search_history.rs`, and repeated the shakmaty
calls of the runner's `Tracked::from_fen`. `seven-queens-8-pawns-over`
was measured the same way at `8ba76f9`; the runner's verdict for it is the
`true` its own test asserts today. The runner's own text check
(`check_fen_text`) rejects the seven `placement` rows, which the decision's
table confirms.

| Reader | Rows that disagree with `verdicts.tsv` | Ticket |
|---|---|---|
| Engine | The 16 `over` rows, the 2 mixed `over` rows, `thirty-three-pieces` and `seven-queens-8-pawns-over`: 20 rows accepted that Stockfish rejects. | fisher-qy2.2 |
| Runner | The same 20 rows. | fisher-qy2.2 |
| Session checker | 12 rows. `two-bishops-one-square-color` and the 4 `checks` rows are rejected (shakmaty counts bishops by square color and rejects impossible checks). The 7 `placement` rows are accepted. It agrees on every other `excess-material` row. | fisher-qy2.3, fisher-qy2.4 |

So a test of the session checker that reads `verdicts.tsv` is red today on
those 12 rows, and a test of the engine or the runner is red on the 20.

The session checker is the UCI history checker under the name fisher-7wn
(pull request #143) gives it, with its files renamed to
`crates/uci/tests/session_rules.rs` and
`crates/uci/tests/support/session_rules.rs`. When this was staged #143 was
not yet on `main`, so the paths above are the old ones.

## The boundary rows catch a shared slip

A slip that the engine, the runner and the checker all make passes any
comparison among them. Only rows whose verdicts came from outside can catch
it. A throwaway script applied each slip below to the 39 `excess-material`
rows; each one disagrees with at least one row.

| Slip in the limit | Rows that disagree |
|---|---|
| No queen term | 7: the four queen `over` rows, the two mixed `over` rows and `seven-queens-8-pawns-over` |
| No rook term | 4: the four rook `over` rows |
| No knight term | 7: the four knight `over` rows, the two mixed `over` rows and `thirty-three-pieces` |
| No bishop term | 4: the four bishop `over` rows |
| `>=` in place of `>` | 19: every `inside` row and `two-bishops-one-square-color` |
| Each term checked alone, not their sum | 2: the two mixed `over` rows |
| White checked, Black not | 9: every black `over` row |
| Bishops counted by square color (shakmaty's rule) | 1: `two-bishops-one-square-color` |

## The sessions

Both start from `7k/8/5K1Q/8/8/8/8/8 b - - 0 1`, where Black's only legal
move is `h8g8`, as in `rejected-position.uci` and the
[`fen-boards`](../uci/fen-boards/README.md) sessions. Each rejected board
must get one `info string` diagnostic before `readyok`, under the owner
decision in [`rejected-position.uci`](../uci/rejected-position.uci). The
wording is open. `go depth 1` must then search the earlier position:
`cp -900`, `nodes 1`, `bestmove h8g8`. Each session ends with an accepted
control, a board just inside the limit, whose depth-1 line is exact: the
node total is Stockfish's `go perft 1` count, and the score is material
under rule 2 with no capture available.

| Session | Rejected boards | Control |
|---|---|---|
| `excess-material-white.uci` | `white-queen-8-pawns-over` (the decision's board), `white-mixed-7-pawns-over`, `thirty-three-pieces` | `white-queen-7-pawns-inside`: `nodes 18`, `cp 2500` |
| `excess-material-black.uci` | `black-rook-7-pawns-over`, `black-bishop-8-pawns-over`, `black-mixed-7-pawns-over` | `black-rook-7-pawns-inside`: `nodes 17`, `cp 2200` |

### Runs against fisher at f79e596

The current runner played copies of both sessions placed in
`uci/fen-boards/` through tests added for the run and then removed:

| Fisher | White session | Black session |
|---|---|---|
| `f79e596` unchanged | Failed at line 17: timed out waiting for the diagnostic (fisher accepts the board) | Failed at line 16, the same |
| `f79e596` unchanged, on copies holding only the control's records | Passed | Passed |
| `f79e596` with a throwaway excess-material check in `rules` and the runner's `ignore_too_much_material` removed | Passed | Passed |
| `f79e596` with the throwaway check in `rules` only | Failed at line 42: the runner's reference position had accepted `thirty-three-pieces`, so it called `h8g8` illegal | Failed at line 40, the same with `black-mixed-7-pawns-over` |

As for fisher-2ou, the runner needs its own change.

## What the staging does not show

- **Castling, en passant and clocks.** The decision keeps fisher stricter
  than Stockfish there (fisher-og6, fisher-2ou). Only the `d6` row touches
  en passant, and its verdict is about the check. Fisher keeps or drops d6
  by its own rule, which no row here pins.
- **The checks rows over UCI.** Fisher and the runner already accept them,
  so a session would pass on `main` and prove nothing. They live only in
  the table, for the session checker.
- **The `placement` rows over UCI.** Fisher and the runner already reject
  them. Only the session checker accepts them.
- **The diagnostic's wording**, which no outside source chose.
- **Boards with more than one rule broken**, other than
  `thirty-three-pieces`. The table does not say which message a reader
  should give when two rules fail.
- **Stockfish exiting.** Stockfish exits after a rejected FEN; fisher keeps
  running and keeps the earlier position, as the owner decided.

## The runner's queens board

fisher-4yn.4 (pull request #76) added
`k7/8/8/8/8/8/PPPPPPPP/QQQQQQQK w - - 0 1` to
`the_runner_sets_up_the_fens_fisher_accepts` as a board the runner must
accept, with the comment "Extra queens and an impossible check are
accepted by fisher". That verdict was chosen by the implementer, from what
fisher did. Stockfish 19 rejects the board: seven queens and eight pawns
give `max(7 − 1, 0) = 6 > 8 − 8 = 0`, and the probe printed
`Too many pieces for WHITE.` and exited with status 1.

`seven-queens-8-pawns-over` is that board, with that verdict. It replaces
the implementer-chosen acceptance: fisher-qy2.2 flips the case to `false`
and cites this row.

## Activation

- fisher-qy2.2 moves the two sessions, unchanged, into `uci/fen-boards/`
  and registers them as `fen-boards/excess-material-white` and
  `fen-boards/excess-material-black`. It makes the tests of the engine and
  the runner read the `control` and `excess-material` rows of
  `verdicts.tsv`, and flips `seven-queens-8-pawns-over` in the runner test
  (see [The runner's queens board](#the-runners-queens-board)).
- fisher-qy2.2 also makes the session checker's test read the `control`
  and `excess-material` rows, `two-bishops-one-square-color` aside: every
  `inside` and `over` boundary row of each piece and color, the mixed rows,
  `thirty-three-pieces` and `seven-queens-8-pawns-over`. The checker passes
  them today only because shakmaty rejects too much material. The test
  pins that, so a later change to shakmaty or to the checker's handling of
  its errors cannot silently admit a board over the limit.
- fisher-qy2.3 adds `two-bishops-one-square-color` and the four `checks`
  rows to the session checker's test, as its ticket says. It is the slice
  that makes the checker accept B1B1, which shakmaty rejects.
- fisher-qy2.4 adds the seven `placement` rows to the session checker's
  test. After it, the test reads every row of `verdicts.tsv`.
- `verdicts.tsv` stays where it is. Tests read it in place.

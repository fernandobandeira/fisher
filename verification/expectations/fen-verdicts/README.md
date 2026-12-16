# FEN verdicts for excess material, checks and placement

Staged on 2026-11-28 by fisher-qy2.1, by an author who implements none of
fisher-qy2.2 to fisher-qy2.4. [Pull request #160](https://github.com/fernandobandeira/fisher/pull/160)
(fisher-qy2.2) activated the excess-material rows and both sessions,
which moved unchanged into `uci/fen-boards/`. See [Activation](#activation).
fisher-qy2.5 added eight `placement` rows on 2026-11-28, by an author who
implements none of fisher-qy2.2 to fisher-qy2.4.

| File | What it holds |
|---|---|
| [`verdicts.tsv`](verdicts.tsv) | 60 FENs, each with the verdict `position fen` must give (accept or reject) and the rule it tests. The format is in the file's header. |
| [`probes.txt`](probes.txt) | Stockfish 19's raw input and output for every row, one fresh process each, under the row's id. |
| [`excess-material-white.uci`](../uci/sessions/fen-boards/excess-material-white.uci) | A session that sends three white boards with excess material, then searches the earlier position, then an accepted control. |
| [`excess-material-black.uci`](../uci/sessions/fen-boards/excess-material-black.uci) | The same for three black boards. |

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
| [219–268](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L219-L268) | Placement is read square by square, from a8 to h1, until a space. | none |
| [228–237](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L228-L237) | A digit skips that many squares. A digit outside 1–8 fails; so does a skip past the eighth file. Adjacent digits add up: `44` and `1111K3` each fill eight squares. | `Invalid number of squares to skip.`, `Invalid file reached.` |
| [238–249](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L238-L249) | A `/` before the end of a rank fails; so does a `/` after the first rank. | `Trying to end rank when not at the end of it.`, `Invalid rank reached.` |
| [252–253](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L252-L253) | Any other character past the eighth file fails. | `Invalid file reached.` |
| [260–261](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L260-L261) | A 33rd piece fails. | `More than 32 pieces on the board.` |
| [270–271](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/position.cpp#L270-L271) | Placement that ends anywhere but after the eighth file of the first rank fails. | `Board state encoding ended but cursor not at end.` |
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
| `excess-material` | `seven-queens-8-pawns-over`, `k7/8/8/8/8/8/PPPPPPPP/QQQQQQQK w - - 0 1`: the board the runner test `the_runner_sets_up_the_fens_fisher_accepts` (`crates/fisher/tests/transcripts.rs`) formerly expected fisher to accept. | Reject, `Too many pieces for WHITE.` See [The runner's queens board](#the-runners-queens-board). |
| `checks` | Two knights giving check, two rooks giving check along one rank, three pieces giving check, and `4r2k/8/8/3p4/8/8/8/4K3 w - d6 0 1`, in check from before Black's last push. | Accept. Stockfish's `Checkers:` lists `a4 a6`, `a4 h4`, `d2 a4 h4` and `e8`. It drops d6: `Fen: 4r2k/8/8/3p4/8/8/8/4K3 w - - 0 1`. |
| `placement` | With `KINGS` = `4k3/8/8/8/8/8/8/4K3`: `KINGS[P]`, `KINGS/P`, `KINGS_`, `KINGS/`, `KINGS[]`, `KINGS/PPPPPPPP`, `KINGS[Qq]`. | Reject, `Invalid file reached.` (`[`, `_`) or `Invalid rank reached.` (`/`) |
| `placement` | `adjacent-digits-44` (`4k3/44/8/8/8/8/8/4K3`) and `adjacent-digits-1111` (`4k3/8/8/8/8/8/8/1111K3`): ranks written with adjacent digits that add up to eight. | Accept. Stockfish's `Fen:` for both is `4k3/8/8/8/8/8/8/4K3 w - - 0 1`. |
| `placement` | One edit each to `KINGS`: `seven-ranks` drops a rank (`4k3/8/8/8/8/8/4K3`); `seven-square-rank` and `nine-square-rank` write rank 1 as `4K2` and `4K4`; `digit-zero` writes rank 5 as `08`; `digit-nine` writes rank 4 as `9`; `doubled-separator` writes `//` after rank 6, as if an empty rank stood between ranks 6 and 5 (`4k3/8/8//8/8/8/8/4K3`). | Reject: `Board state encoding ended but cursor not at end.` (seven ranks, `4K2`), `Invalid file reached.` (`4K4`), `Invalid number of squares to skip.` (`0`, `9`), `Trying to end rank when not at the end of it.` (`//`) |

The boards of a row type differ only in the pieces on the back rank, behind
a full or nearly full rank of pawns, so nothing else about them can be the
reason for a verdict. Each `inside` board has a perft count, so it is a
position Stockfish can play from. Every row of fisher-qy2.1 matches the
table in the decision on fisher-qy2, and every row of fisher-qy2.5 matches
the verdict its ticket names; no probe contradicted either.

Each rejected row of fisher-qy2.5 has both kings on their squares and
breaks placement in one place only. `digit-zero`'s rank still adds up to
eight, and `doubled-separator` still holds eight full ranks, so a reader
that sums digits without checking their range, or reads `//` as one
separator, accepts them.

The bishops of each `excess-material` row stand on squares of both colors
as evenly as the count allows. Only `two-bishops-one-square-color` puts
two on one color. So the bishop rows test Stockfish's count, and that one
row tests that a reader does not count bishops by the color of their
squares, as shakmaty does.

## Which rows each reader got wrong before activation

Measured on 2026-11-28 at `f79e596` with a throwaway program, since
deleted, that called `rules::Position::from_fen` for the engine, copied
the session checker's `fen_position` from
`crates/uci/tests/support/session_rules.rs`, and repeated the shakmaty
calls of the runner's `Tracked::from_fen`. `seven-queens-8-pawns-over`
was measured the same way at `8ba76f9`, when the runner's own test asserted
`true`. The runner's own text check
(`check_fen_text`) rejects the seven `placement` rows, which the decision's
table confirms.

| Reader | Rows that disagree with `verdicts.tsv` | Ticket |
|---|---|---|
| Engine | The 16 `over` rows, the 2 mixed `over` rows, `thirty-three-pieces` and `seven-queens-8-pawns-over`: 20 rows accepted that Stockfish rejects. | fisher-qy2.2 |
| Runner | The same 20 rows. | fisher-qy2.2 |
| Session checker | It rejected `two-bishops-one-square-color` and the 4 `checks` rows because of shakmaty's square-color bishop count and impossible-check rule. It accepted the 7 `placement` rows and agreed on every other `excess-material` row. | fisher-qy2.3, fisher-qy2.4 |

Before activation, a comparison with the full table would have failed on
those 12 rows for the session checker and on 20 for the engine or runner.
fisher-qy2.3 made the session checker accept
`two-bishops-one-square-color` and the four `checks` rows. fisher-qy2.4
made it reject the seven `placement` rows.

The session checker's test is `crates/uci/tests/session_rules.rs`.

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
[`fen-boards`](../uci/sessions/fen-boards/README.md) sessions. Each rejected board
must get one `info string` diagnostic before `readyok`, under the owner
decision in [`rejected-position.uci`](../uci/sessions/rejected-position.uci). The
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
- **No session files are staged for the `checks` and `placement` rows:**
  fisher and the runner already gave the staged verdicts before
  activation, so a session would prove nothing. The table covers them for
  all three readers.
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

- fisher-qy2.2 moved the two sessions unchanged into `uci/fen-boards/`
  and registered them as `fen-boards/excess-material-white` and
  `fen-boards/excess-material-black`. The engine and runner tests activated
  the `control` and `excess-material` rows of `verdicts.tsv`. The session
  checker activated those rows except for `two-bishops-one-square-color`.
  The runner switched `seven-queens-8-pawns-over` to rejection
  (see [The runner's queens board](#the-runners-queens-board)).
- fisher-qy2.3 activates `two-bishops-one-square-color` in the session
  checker and the four `checks` cases in all three readers' tests. The
  checker now applies Stockfish's material count and accepts B1B1.
- fisher-qy2.4 activates the seven `placement` rows in all three readers'
  tests. Each test now reads every row of `verdicts.tsv`.
- fisher-qy2.5 adds eight `placement` rows. Each reader's test reads every
  row, so they are active as staged. All three readers gave the staged
  verdict on each of them with no change to a reader. `f1e1ab7`
  identifies the reader code that was run; its `verdicts.tsv` holds the
  52 earlier rows, so reproducing the result for all 60 needs the
  `verdicts.tsv` that fisher-qy2.5 staged.
- `verdicts.tsv` stays where it is. Tests read it in place.

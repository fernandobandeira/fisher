# Expected values for the draws by rule

Staged on 2026-11-29 by fisher-01c.1, by an author who implements none of
fisher-01c.2, fisher-01c.4 or fisher-01c.5 (fisher-r6y D123). The four sessions run from
[`verification/expectations/draws/sessions/`](sessions/) after fisher-01c.5. See
[Activation](#activation).

fisher-01c makes fisher know the draws of the laws of chess: a position at
its third occurrence, a halfmove clock of 100 or more, and neither color
having the material to checkmate. These files hold what python-chess,
shakmaty and the laws say about those draws, over games fisher played and
positions chosen for each case, and the scores a search under D119 must
report.

| File | What it holds |
|---|---|
| [`games.tsv`](games.tsv) | 12 games: six fisher played in Actions run 45876884742 and six written for cases no recorded game reaches. Start FEN and moves. |
| [`verdicts.tsv`](verdicts.tsv) | For every position of every game, 309 in all: python-chess's third occurrence, fifty-move rule, checkmate and insufficient material. |
| [`insufficient-material.tsv`](insufficient-material.tsv) | 17 chosen positions: python-chess's and shakmaty's answer and the verdict of article 5.2.2. |
| [`opening-4-moves.uci`](sessions/opening-4-moves.uci) | The root before 26...Qb1 of opening 4, reached with its moves: a2b1 scores `cp 0` at depths 1 to 4 and is not chosen. |
| [`opening-4-fen.uci`](sessions/opening-4-fen.uci) | The same root from its FEN alone: every score as fisher gives it at 2e40154, the revision before. |
| [`fifty-moves.uci`](sessions/fifty-moves.uci) | A halfmove clock of 99: every root move but the capture scores `cp 0`. |
| [`insufficient-material.uci`](sessions/insufficient-material.uci) | A capture that leaves a king and bishop against a king scores `cp 0`, at the horizon too. |
| [`root-scores.tsv`](root-scores.tsv) | Every root move's exact score at every depth of the four sessions, for a search test given the earlier positions. |
| [`reference.py`](reference.py) | The plain minimax with the draws of D119 that gives every score. |
| [`reference.txt`](reference.txt) | Its output for the four sessions, with the two checks that make the scores safe for fisher's transposition table (below). |
| [`draws.py`](draws.py) | The script that wrote every file above except this README. |
| [`shakmaty-probe/`](shakmaty-probe/) | A program outside fisher's workspace that prints shakmaty's `is_insufficient_material` for each FEN. |

The sessions use the record format of
[`verification/expectations/README.md`](../README.md#uci-transcripts) and the full
searched spelling of D41. Each session's header names its sources.

## Where the values come from

### python-chess

[python-chess 1.11.2](https://pypi.org/project/chess/1.11.2/), the version
the other staged references use (`pip install chess==1.11.2`). It decides
every verdict:

- `board.is_repetition(3)`: the position has occurred at least three times
  in the game so far. Sameness is python-chess's own: the pieces on their
  squares, the side to move, the castling rights, and the en passant square
  only when an en passant capture is legal. That is article 9.2.3 and the
  position hash of D86.
- `board.is_fifty_moves()`: a halfmove clock of 100 or more with a legal
  move left, so a checkmate on the hundredth ply is not one.
- `board.is_checkmate()`.
- `board.is_insufficient_material()`: the cases of D120.

### shakmaty

[shakmaty 0.30.3](https://crates.io/crates/shakmaty/0.30.3), the version
in fisher's `Cargo.lock`, which D120 names. `shakmaty-probe/` is its own
Cargo workspace, so fisher's build never sees it. It reads FENs on standard
input and prints `Position::is_insufficient_material` for each.
`draws.py insufficient` stops if shakmaty and python-chess disagree on any
position; they agree on all 17.

### The FIDE Laws of Chess

The [Laws of Chess taking effect from 1 January 2023](https://handbook.fide.com/chapter/E012023),
read on 2026-11-29.

| Article | What it settles here |
|---|---|
| 5.1.1 | A checkmate ends the game at once. A checkmate on the hundredth ply of the halfmove clock stands. |
| 5.2.2 | The game is drawn in a dead position, "a position ... in which neither player can checkmate the opponent's king" by any series of legal moves. Insufficient material is the material part of this article. |
| 9.2, 9.2.1, 9.2.2 | A player may claim a draw when the same position is about to appear, or has just appeared, for at least the third time. |
| 9.2.3, 9.2.3.1, 9.2.3.2 | Positions are the same only if the same player has the move, the same pieces stand on the same squares and the possible moves are the same. They are not the same when a pawn could have been captured en passant, or when a castling right was lost. |
| 9.3, 9.3.1, 9.3.2 | A player may claim a draw when the last 50 moves of each player were made, or are about to be, without a pawn move or a capture. 9.3 is silent on a checkmate on the last of those moves; 5.1.1 settles it. |
| 9.6.1, 9.6.2 | Five occurrences and 75 moves draw without a claim. D119 needs no code for them, and no value here depends on them. |

D119 cites articles 9.2, 9.3 and 9.6. Insufficient material is article
5.2.2, not 9.6. Article 9.6 covers the five occurrences and the 75 moves.
The values do not change. Only the citation does, and the files here cite
5.2.2.

## The games

The recorded games are from
[Actions run 45876884742](https://github.com/fernandobandeira/fisher/actions/runs/45876884742),
conditions 3, d15ccc2 (measured) against 8b9c254 at 1,000,000 nodes per
move. These are the games of the replay comment on fisher-01c of
2026-11-28. Each artifact's `games.pgn` holds 200 games of the range in
order. The `Round` tag is the opening number, and the two games of an
opening swap colors.

| Game | Why it is here |
|---|---|
| `range-01-game-9` | Opening 4, fisher Black. 26...Qb1 (a2b1) makes the third occurrence at ply 46. |
| `range-01-game-13` | Opening 7, fisher White. Drawn by the third occurrence with a lead of 900. |
| `range-01-game-17` | Opening 8, fisher White. Drawn by the third occurrence with a lead of 1,000. |
| `range-01-game-1` | A castling right tells two positions apart. The pieces and the side to move of plies 18 and 19 recur at plies 22 and 23 and a third time at 26 and 27. Black's queenside castling right was lost in between, when the rook on a8 moved at ply 20, so neither 26 nor 27 is a third occurrence. Ply 28 is. |
| `range-05-game-72` | Ply 23 is a third occurrence, although its earlier occurrences' FENs differ in the en passant field: a two-square pawn move left an en passant square with no legal en passant capture. |
| `range-02-game-188` | Ends in checkmate. No draw by rule anywhere. |

A scan of all 4,000 games found no position with a halfmove clock above 38,
none with insufficient material, and no third occurrence that a legal en
passant capture prevents. Those cases are written games, each checked move
by move as legal by python-chess:

| Game | Why it is here |
|---|---|
| `written-en-passant` | After 1. e4 Nf6 2. e5 d5, exd6 is legal at ply 4. The knights then go out and back. The same pieces and side to move recur at plies 8, 12 and 16. Ply 12 is not a third occurrence, because ply 4 had an en passant capture; ply 16 is. |
| `written-fifty-moves` | From a halfmove clock of 94, a rook and king shuffle. The clock reaches 100 at ply 6 with legal moves left, then 101 and 102. |
| `written-fifty-moves-checkmate` | From a halfmove clock of 97. The hundredth ply, Ra8, is checkmate, so the fifty-move rule does not apply. |
| `written-insufficient-bishop` | A king and bishop against a king after ply 1, a king against a king after ply 2. |
| `written-insufficient-knight` | Two knights against a king after ply 1 (not insufficient), a king and knight against a king after ply 2, a king against a king after ply 4. |
| `written-insufficient-bishops-one-color` | Bishops on light squares only, one each, after ply 1. A king and bishop against a king after ply 3. |

A written game is a sequence of positions to give verdicts for, not a game
played to its end. Three of them continue past a dead position on purpose,
so that later positions with less material get a verdict too:
`written-insufficient-bishop` after b1c2 at ply 1,
`written-insufficient-knight` at ply 2 and
`written-insufficient-bishops-one-color` at ply 1. Article 5.2.2 ends
the game there. Each later verdict is right for its position on its own.

`games.tsv` records each recorded game's artifact, the first 16 hex digits
of its `games.pgn` SHA-256, the game's index, `Round` and `Result`. The
artifacts expire. `games.tsv` keeps the moves, so `verdicts.tsv` can be
produced from it at any time.

## The chosen positions

Every row of [`insufficient-material.tsv`](insufficient-material.tsv) is a
legal position (python-chess `Board.is_valid`). python-chess and shakmaty
answer `true` for king against king, a king and one knight or one bishop
against a king (each color), and bishops on squares of one color only
(one side or both). They answer `false` for bishops on both colors (one
side or both), a knight each, two knights against a king, a bishop against
a knight, a pawn of either color, and a rook.

Each row also gives article 5.2.2's verdict. The two agree on every row but
one. `pawns-locked` is a dead position under 5.2.2: its pawns are locked and
neither king can reach them. Both libraries answer `false`, and D120 leaves
such positions out. fisher's expected answer there is shakmaty's, `false`.

## The sessions

[`reference.py`](reference.py) is the plain minimax of
[`searchmoves/reference.py`](../searchmoves/reference.py) (fisher-2aj rules 1
to 7) with D119 added, written without reading fisher's search. At every
position but the root, before anything else:

1. A third occurrence, counting the earlier positions and the variation,
   scores 0. The earlier positions are the positions the moves of the
   `position` command pass through.
2. A halfmove clock of 100 or more scores 0, unless the side to move is
   checkmated.
3. Insufficient material scores 0.

The root is never scored as a draw. A variation ends at a draw by rule, so
its principal variation can be shorter than the depth.

All three rules also apply at the horizon. The ticket requires it for the
third occurrence ("a2b1 scores 0 at every depth of 1 or more") and D119 for
insufficient material. The halfmove clock follows Stockfish 19's
`Position::is_draw` (revision `edb0d9d`), which checks it at the horizon as
well.

One case is left to fisher's own rules: a checkmated position at a
halfmove clock of 100 or more, at the horizon. The laws say the checkmate
stands. But fisher scores the horizon by material without asking whether a
legal move exists (rule 3), so nothing settles what it scores there. The
reference follows Stockfish and does not call it a draw: such a position
gets material at the horizon and a mate before it. No staged value depends
on this. The reference counts every node that reaches the case, and
`reference.txt` shows 0 for every session.

### Each session

- **`opening-4-moves.uci`**: `position fen 1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/2qPPKPP/5BR1 b k - 1 22 moves c2b1 g1h1 b1a2 h1g1 a2b1 g1h1 b1a2 h1g1`,
  MultiPV 36 (every legal root move), `go depth 4`. After a2b1 the
  position occurs for the third time, so a2b1 scores `cp 0` with the
  principal variation `a2b1`. It is the only root move at `cp 0` and comes
  last at every depth. Every other root move keeps its score from the FEN
  alone. a2d2 (26...Qxd2) is the capture after which no claim exists: `cp 1500`
  at depth 1 and the top score there, then `cp 600`. The best scores are
  `cp 1500`, `cp 1300`, `cp 1600` (a2a1) and `cp 1300` at depths 1 to 4. The
  `bestmove` at depth 4 is one of 33 tied moves, so it reads `{legal}`. The
  runner already requires it to be variation 1's move, which scores `cp 1300`,
  so it cannot be a2b1.
- **`opening-4-fen.uci`**: the same root from
  `1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/q2PPKPP/5BR1 b k - 9 26` alone. Within
  four plies nothing there is a draw by rule, so the reference's scores are
  those without D119. They are also the scores fisher gives at 2e40154 (see
  [The revision before](#the-revision-before)). a2b1 scores `cp 1400`,
  `cp 1300`, `cp 1600` and `cp 1300`, and no root move scores `cp 0`.
- **`fifty-moves.uci`**: `8/8/8/4k3/8/8/2r5/2R1K2Q w - - 99 80`, MultiPV 22,
  `go depth 3`. White is a queen ahead. Each of the 21 moves that are
  neither a capture nor a pawn move makes the clock 100 with a legal move
  left and no checkmate, so it scores `cp 0` with a one-move principal
  variation. c1c2 (Rxc2) resets the clock and scores `cp 1400` at every
  depth, so `bestmove c1c2`.
- **`insufficient-material.uci`**: `8/8/8/4k3/8/2p5/3B4/4K3 w - - 0 1`,
  MultiPV 10, `go depth 2`. d2c3 (Bxc3) leaves a king and bishop against a
  king and scores `cp 0`, with the principal variation `d2c3`, at depth 1
  (the horizon) and depth 2. At depth 2, four bishop retreats (d2c1, d2e3,
  d2g5 and d2h6) keep `cp 200`, so `bestmove` is one of them, `{legal}`.
  The fifth, d2f4, allows e5f4 and scores `cp -100`. Without D119, d2c3 scores `cp 300`
  and is the best move. At depth 3, e1e2 and e1d1 reach `cp 0` as well, so
  the session stops at depth 2, where d2c3's line is unique.

A literal principal variation appears only where one root move holds the
score and one variation reaches it. Every other line reads `{pv}`. Node
totals read `{nodes}`, as they do above MultiPV 1 in `uci/multipv/`. Each
session runs in a fresh process.

### Safe with the transposition table

D117 lets fisher reuse a remembered score whatever the earlier positions
were. The table cannot be turned off over UCI: `Hash` has a minimum of 1
(see `hash/README.md`). So `draws.py sessions` walks each session's whole
tree to its depth, the way the reference searches it. In none of the four
trees is a position a draw by rule on one path and not on another
(`reference.txt`: "drawn on one path and not another: 0"). No remembered
score can therefore carry a draw into a path where there is none, or the
reverse, and every value holds with the table in use.

### The second occurrence

fisher-01c.6 and fisher-01c.7 (D121) may later score a second occurrence as
a draw when its earlier occurrence lies after the root (Stockfish's rule).
That cannot change any value here. Within four plies, a position after the
root can recur only at ply 5 or later, and returning to the root itself
does not count.

### The revision before

On 2026-11-29 the four sessions' sends were played against fisher built at
2e40154 (`cargo build --release -p fisher`), the head of `main` this
staging branched from. The replies were compared with the allowances
filled in.

- `opening-4-fen.uci`: all 145 replies match. fisher's own `bestmove` was
  `a2b1 ponder f3d4`, one of the 34 moves tied at `cp 1300`. With the
  moves, a2b1 falls to `cp 0` and 33 remain tied.
- `opening-4-moves.uci` fails at reply 36: `info depth 1 multipv 36 score cp 1400 ... pv h8h7`
  against `score cp 0 ... pv a2b1`. fisher at 2e40154 ignores the earlier
  positions. It gives both roots the same output and plays `bestmove a2b1`.
- `fifty-moves.uci` fails at reply 2: `score cp 900 ... pv c1b1` against
  `score cp 0`.
- `insufficient-material.uci` fails at reply 1: `score cp 300 ... pv d2c3`
  against `score cp 200`.

Those runs supplied no value. The values come from `reference.py`. The run
confirms the FEN-alone values are the revision before's, as claim 4 asks,
and shows that the other three sessions fail without the draw rules.

## The claims

The rows of fisher-01c's claims table that this staging supplies expected
values for:

| Claim | Proved wrong by | Expected value from | Files |
|---|---|---|---|
| fisher says a position is drawn by rule exactly when python-chess does | Over every position of the recorded games of fisher-01c.1, fisher's verdict for third occurrence, halfmove clock of 100 and insufficient material differs from python-chess's | Independent implementation (python-chess), staged in verification/expectations/ | `games.tsv`, `verdicts.tsv` |
| Insufficient material is what shakmaty says | On random reachable positions and the chosen ones, fisher's answer differs from shakmaty's | Independent implementation (shakmaty) | `insufficient-material.tsv` (the chosen ones) |
| Every finished depth keeps the reference score under the draw rules | With a table of no entries and earlier positions given, a score differs from plain minimax under the same draw rules | The reference, its draw rules written by an agent that does not implement | `root-scores.tsv`, `reference.py`, the four sessions |
| A claim is scored 0 where it can be made | At the root before 26...Qb1 of opening 4 reached with its moves, a2b1 does not score 0 or is chosen; from the FEN alone, the scores differ from today's | The laws (article 9.2), and the revision before | `opening-4-moves.uci`, `opening-4-fen.uci` (2e40154) |

## What the staging does not pin

- **Which tied root move fisher answers** (D48). Where the best score ties,
  `bestmove` reads `{legal}`.
- **A halfmove clock of 100 or more in a FEN at the root.** The 2026-11-29
  comment on fisher-01c leaves open what such a FEN means. No session sends
  one.
- **A checkmate at a halfmove clock of 100 or more at the horizon.** See
  [The sessions](#the-sessions). No value depends on it.
- **The second occurrence (D121)**, the five occurrences and the 75 moves.
- **A position made dead by blocked pawns.** D120 leaves it out.
  `pawns-locked` records shakmaty's `false`.
- **Node totals.**

## Activation

1. **fisher-01c.3, the runner's replay.** The replay of a principal
   variation in `crates/fisher/tests` must accept a variation that ends early
   at a draw by rule, with the score `cp 0`. It must replay with the moves of
   the `position` command, so that it sees the third occurrence after a2b1.
   The literal `pv a2b1` at depths 2 to 4, the one-move `{pv}` lines of
   `fifty-moves.uci` at depths 2 and 3, and `pv d2c3` at depth 2 of
   `insufficient-material.uci` rely on this. Today's replay rejects them as
   too short.
2. **fisher-01c.4, search.**
   - Check the halfmove clock and insufficient material over every position of
     `verdicts.tsv`, replaying each game of `games.tsv` from its start FEN.
   - Check the third occurrence the same way, with the earlier positions as
     search takes them (D118).
   - Check insufficient material over `insufficient-material.tsv` against its
     shakmaty column.
   - Compare every row of `root-scores.tsv` with a table of no entries, giving
     the moves as earlier positions.
3. **fisher-01c.5, the sessions.** Once the earlier positions cross from
   `uci` into search:
   - Move the four `.uci` files unchanged into a new directory
     `verification/expectations/draws/sessions/`.
   - Register each in `register_transcripts!` in
     `crates/fisher/tests/transcripts.rs` by its name relative to
     `verification/expectations/uci/sessions/`, for example `draws_opening_4_moves =>
     "draws/opening-4-moves"`.
   - Leave the rest of this directory here, and update the links in this
     README and in [`verification/expectations/README.md`](../README.md).

To regenerate the verdicts, scores and session drafts from this directory
(about 20 seconds for the sessions):

```sh
python3 -m venv /tmp/draws-venv && /tmp/draws-venv/bin/pip install chess==1.11.2
gh run download 45876884742 -R fernandobandeira/fisher -D /tmp/draws-artifacts  # while GitHub keeps them
cargo build --manifest-path shakmaty-probe/Cargo.toml --target-dir /tmp/draws-probe
/tmp/draws-venv/bin/python -I draws.py games /tmp/draws-artifacts
/tmp/draws-venv/bin/python -I draws.py verdicts
/tmp/draws-venv/bin/python -I draws.py insufficient /tmp/draws-probe/debug/shakmaty-probe
/tmp/draws-venv/bin/python -I draws.py sessions
```

The generator writes session drafts here. Compare them with the active
sessions in [`sessions/`](sessions/).

If a staged value looks wrong, the implementer stops and says why. Nobody
edits these files to make a test pass.

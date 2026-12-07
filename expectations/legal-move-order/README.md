# The order of the legal moves

fisher-8mk.1 staged these files on 2026-12-07, before iteration 13
(fisher-1ujn) changes how `rules` generates and plays moves, under D178 and
D179 in fisher-r6y. The staging agent implements neither fisher-8mk.2 nor
fisher-8mk.3.

D179 keeps the order of the legal moves exactly as it is, so that no
expected value downstream (bench signature, sessions, node counts) is
staged again. The comparison with shakmaty in
`crates/rules/tests/positions.rs` sorts both lists before comparing them,
so until now nothing witnessed the order. `moves.tsv` is that witness. It
also pins the position each move leads to, by its FEN and its position
hash, so that fisher-8mk.2, which stops carrying that position inside a
move, has to give the same one when the move is played.

| File | What it holds | Where its values come from |
|---|---|---|
| [`moves.tsv`](moves.tsv) | 335 positions, and for each its legal moves in the order `Position::legal_moves()` lists them, with the FEN and position hash each leads to: 9,453 moves | fisher at `09ee0854` for the order, the FENs and the hashes; shakmaty 0.30.3 agreed on the set of moves, every FEN and every hash |
| [`chosen.tsv`](chosen.tsv) | The 29 positions chosen by hand for the cases a new legality test can get wrong, each with its case | The rules of chess, checked by shakmaty 0.30.3 |
| [`refused.tsv`](refused.tsv) | 19 moves, each legal in one position and not legal in another, for fisher-8mk.2's check that playing a move refuses a move that is not legal there | The rules of chess, checked by shakmaty 0.30.3 and by fisher's `legal_move` at `09ee0854` |
| [`derive`](derive) | Derives `moves.tsv` again from a revision and writes it to standard output | Written for this ticket |
| [`derive.rs`](derive.rs) | The Rust test that `derive` runs in a throwaway worktree of that revision, which makes the checks with shakmaty | Written for this ticket |

## Where each position comes from

The positions are listed in this order in `moves.tsv`.

- **`sample-001` to `sample-300`:** the FEN column of
  [`strength/ordering-sample.tsv`](../../strength/ordering-sample.tsv), in
  the order of its data lines. These are the positions D178 judges by node
  count. Only the FENs are read: fisher-f1mu may change the depth column,
  which this file does not use. Among them, 14 have a legal castling, 5 an
  en passant target square in the FEN, and one a promotion.
- **`perft-1` to `perft-6`:** the FENs of
  [`perft.epd`](../perft.epd), the starting position and the five other
  published positions, in their published order. `perft-2` has both
  castlings legal, and `perft-5` the kingside castling and a promotion.
- **The 29 positions of [`chosen.tsv`](chosen.tsv),** by name. Each was set
  up from the rules of chess (FIDE Laws of Chess, Article 3) for one case:

| Case | Positions |
|---|---|
| A pinned piece along a file | `pin-file` (a rook that moves along the pin and may take the pinning rook), `pin-file-black` (a black pawn that may still advance), the knight of `pin-diagonal` (no move) |
| A pinned piece along a rank | `pin-rank` (a queen that moves along the pin), `pin-rank-bishop` (a bishop with no move) |
| A pinned piece along a diagonal | `pin-diagonal` (a bishop that moves along the pin and may take the queen), `pin-pawn-diagonal` (a pawn that may take the pinning bishop but not advance) |
| A check | `check` (the king steps aside, a knight takes the checking piece, a pawn blocks; castling out of check is not legal), `check-slider-behind` (the king may not step away along the line of the rook), `check-defended-checker` (the king may not take a defended piece), `promotion-out-of-check`, `en-passant-out-of-check` |
| A double check | `double-check` (only king moves, so the queen may not take a checking piece) |
| No legal move | `checkmate`, `stalemate` |
| An en passant capture that would uncover an attack along the rank | `en-passant-rank-white` (fifth rank), `en-passant-rank-black` (published position 3 after e2e4, fourth rank) |
| An en passant target in the FEN with no legal capture | `en-passant-rank-white`, `en-passant-rank-black` (the capture is not legal), `en-passant-no-capture` (no pawn could take) |
| A legal en passant capture | `en-passant-out-of-check` (it takes the checking pawn), `en-passant-both-sides` (two pawns can take) |
| Both castlings, the king's squares not attacked | `castling-free-white`, `castling-free-black` (both rooks attacked), `castling-rook-path-attacked` (b1, which only the rook crosses, is attacked) |
| Both castlings, the king's squares attacked | `castling-crossed-attacked-white`, `castling-crossed-attacked-black` (the square the king crosses), `castling-destination-attacked` (the square the king reaches) |
| Castling with the rook's path blocked | `castling-rook-path-blocked` |
| Promotions and underpromotions | `promotion-white`, `promotion-black` (each with and without a capture), `promotion-out-of-check` (only by capture), `equal-priority-pawns` |
| Several moves of equal ordering priority | `equal-priority-pawns` (four captures of a pawn by a pawn; two promotions to a queen on empty squares), `equal-priority-knights` (two knights can take the same rook), `en-passant-both-sides` (two en passant captures) |

The move order of `search` sorts by priority and keeps the order of
`legal_moves` among moves of equal priority, so the last three positions,
and every position's quiet moves, are where a change of order would reach
the search.

## How the values were derived and checked

`derive` builds the list of positions from this checkout, adds a throwaway
worktree of the revision named in `moves.tsv`, copies `derive.rs` into its
`crates/rules/tests/`, and runs it there in release. For each position,
before it writes anything, `derive.rs` checks with shakmaty 0.30.3:

- the position hash of the FEN (shakmaty's `Zobrist64` with the en passant
  file counted only when a legal capture exists, the hash D86 and D94
  define, with the Polyglot keys);
- that fisher lists the same set of legal moves (compared sorted; the order
  is fisher's alone);
- for each move, the FEN of the position it leads to (shakmaty writes the
  en passant square after every advance of two squares, as fisher's
  `to_fen` does) and its position hash.

It also checks every line of `refused.tsv`: the move is legal in the second
FEN and not legal in the first, for shakmaty and for fisher's
`Position::legal_move`. When any check disagrees, it names the position
and writes nothing. On 2026-12-07 at `09ee0854` every check agreed.
A planted error (a `refused.tsv` line whose first position was made one
where the move is legal) stopped it with
`king-into-attack: e1e2 at 4k3/8/8/8/8/8/8/4K3 w - - 0 1: staged legal false, shakmaty true, fisher true`.

### Derive it again

From the repository root, with Rust installed as `scripts/check` needs it
(about five seconds once built):

```sh
expectations/legal-move-order/derive > "${TMPDIR:-/tmp}/moves.tsv"
cmp expectations/legal-move-order/moves.tsv "${TMPDIR:-/tmp}/moves.tsv"
```

`derive <revision>` derives from another revision; the header then names
that revision, and every other line must still match.

## The moves refused where they are played

D177 makes playing a move on a position refuse a move that is not legal
there. [`refused.tsv`](refused.tsv) stages the cases fisher-8mk.2's test of
that needs, as data: each line names a position, a move given as two
squares and a promotion, and a second position where the same move is
legal, so the move is one a caller could really hold, such as a move
remembered in the transposition table or a killer move from another
position. Among them:

- `pinned-same-squares`: the knight's two squares are occupied exactly as
  in the second position, but a rook pins it here, so the move would leave
  the king in check;
- `castling-kingside-right-gone` and `castling-queenside-right-gone-black`:
  the same pieces on the same squares without the castling right;
- `en-passant-stale`: the same pieces on the same squares two moves later,
  when the en passant target is gone;
- the rest: a king stepping into an attack, a check left unanswered, a
  capture of a checking piece under a double check, an en passant capture
  uncovering an attack along the rank, castling through, into and out of
  check or past a piece, an empty square, a piece of the other color, a
  square held by the mover's own piece, a rook's path blocked, a pawn's
  advance of two squares blocked, a pawn reaching the last rank without a
  promotion, and a promotion asked of a rook.

The export that refuses a move does not exist yet, so no test plays these
moves. `crates/rules/tests/legal_move_order.rs` checks today that
`Position::legal_move` finds each move in its second position and not in
its first, so the data stays consistent until fisher-8mk.2 adds the check
that playing it is refused.

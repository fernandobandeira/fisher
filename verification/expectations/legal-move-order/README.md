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
| [`moves.tsv`](moves.tsv) | 380 positions, and for each its legal moves in the order `Position::legal_moves()` lists them, with the FEN and position hash each leads to: 9,883 moves | fisher at `09ee0854` for the order, the FENs and the hashes; shakmaty 0.30.3 agreed on each position's own FEN, the set of moves, every FEN and every hash |
| [`chosen.tsv`](chosen.tsv) | The 74 positions chosen by hand for the cases a new legality test can get wrong, each with its case | The rules of chess, checked by shakmaty 0.30.3 |
| [`refused.tsv`](refused.tsv) | 26 moves, each legal in one position and not legal in another, for fisher-8mk.2's check that playing a move refuses a move that is not legal there | The rules of chess, checked by shakmaty 0.30.3 and by fisher's `legal_move` at `09ee0854` |
| [`derive`](derive) | Derives `moves.tsv` again from a revision and writes it to standard output | Written for this ticket |
| [`derive.rs`](derive.rs) | The Rust test that `derive` runs in a throwaway worktree of that revision, which makes the checks with shakmaty | Written for this ticket |
| [`swapped-copy`](swapped-copy), [`swapped-copy.patch`](swapped-copy.patch) | The broken copy of `rules` that swaps two legal moves, and the script that runs the checks on it | Written for this ticket |

## Where each position comes from

The positions are listed in this order in `moves.tsv`.

- **`sample-001` to `sample-300`:** the FEN column of
  [`strength/records/ordering-sample.tsv`](../../../strength/records/ordering-sample.tsv), in
  the order of its data lines. These are the positions D178 judges by node
  count. Only the FENs are read: fisher-f1mu may change the depth column,
  which this file does not use. Among them, 14 have a legal castling, 5 an
  en passant target square in the FEN, and one a promotion.
- **`perft-1` to `perft-6`:** the FENs of
  [`perft.epd`](../perft/perft.epd), the starting position and the five other
  published positions, in their published order. `perft-2` has both
  castlings legal, and `perft-5` the kingside castling and a promotion.
- **The 74 positions of [`chosen.tsv`](chosen.tsv),** by name, in its
  order. Each was set up from the rules of chess (FIDE Laws of Chess,
  Article 3) for one case. Eight come from the en passant pairs of
  [`verification/expectations/position-hash/position-hash-pairs.tsv`](../position-hash/position-hash-pairs.tsv),
  whose first FENs they are, and ten are the positions before the advance
  of two squares that leads to an en passant position, so that its position
  hash is pinned when the advance is played and not only when a FEN is
  read. Independent reviews of the first staging (Astra, Fable) proposed
  most of the positions after the first 29, and Fable's re-check the last
  six.

| Case | Positions |
|---|---|
| A pinned piece along a file | `pin-file` (a rook that moves along the pin and may take the pinning rook), `pin-file-black` (a black pawn that may still advance), the knight of `pin-diagonal` (no move), `en-passant-pin-file-white`, `en-passant-pin-file-black`, `promotion-pinned-file-white`, `promotion-pinned-file-black` |
| A pinned piece along a rank | `pin-rank` (a queen that moves along the pin), `pin-rank-bishop` (a bishop with no move) |
| A pinned piece along a diagonal | `pin-diagonal` (a bishop that moves along the pin and may take the queen), `pin-pawn-diagonal` (a pawn that may take the pinning bishop but not advance), `en-passant-pin-diagonal-white`, `en-passant-pin-diagonal-black`, `en-passant-along-pin-white`, `en-passant-along-pin-black`, `promotion-pinned-diagonal-white`, `promotion-pinned-diagonal-black` |
| A check | `check` (the king steps aside, a knight takes the checking piece, a pawn blocks; castling out of check is not legal), `check-slider-behind` (the king may not step away along the rank of the rook), `check-file-behind` and `check-file-behind-black` (nor back along the file), `check-defended-checker` (the king may not take a defended piece), `promotion-out-of-check`, `promotion-blocks-check-white` and `promotion-blocks-check-black` (a promotion that blocks the check), `en-passant-out-of-check`, `en-passant-other-check-white` and `en-passant-other-check-black` (an en passant capture does not answer a check from another piece) |
| A double check | `double-check` (a rook and a bishop: only king moves, so the queen may not take a checking piece), `double-check-knight` (a knight and a rook, for Black: the queen may neither take nor block) |
| No legal move | `checkmate`, `stalemate` |
| An en passant capture that would uncover an attack along the rank | `en-passant-rank-white` (fifth rank), `en-passant-rank-black` (published position 3 after e2e4, fourth rank), `en-passant-rank-black-short` (the king and the rook on either side of the two pawns), `en-passant-rank-queen-white` and `en-passant-rank-queen-black` (a queen instead of a rook), `en-passant-rank-blocked-white` (a knight stands between the rook and the pawns, so the capture uncovers nothing and is legal) |
| An en passant target in the FEN with no legal capture | `en-passant-rank-white`, `en-passant-rank-black`, `en-passant-rank-black-short`, `en-passant-rank-queen-white`, `en-passant-rank-queen-black`, the pinned pawns of `en-passant-pin-file-black` and `en-passant-pin-diagonal-*`, `en-passant-other-check-*` (the capture is not legal), `en-passant-no-capture` and `en-passant-no-capturer-black` (no pawn could take) |
| Two pawns beside the pawn that advanced, exactly one capture legal | `en-passant-pin-file-white` (c5 pinned along the c-file), `en-passant-two-capturers-black` (d4 pinned along a diagonal) |
| A legal en passant capture | `en-passant-out-of-check` (it takes the checking pawn), `en-passant-both-sides` (two pawns can take), `en-passant-legal-white`, `en-passant-legal-black`, `en-passant-along-pin-white` and `en-passant-along-pin-black` (a pinned pawn takes along its pin), `en-passant-rank-blocked-white` (a piece blocks the rank), `en-passant-target-by-knight-white` and `en-passant-target-by-knight-black` |
| Another piece moving onto the en passant target square | `en-passant-target-by-knight-white` (Nc4-d6 beside e5xd6) and `en-passant-target-by-knight-black` (Nc5-d3 beside e4xd3): the knight's move to the target square takes nothing and leaves the pawn that advanced on the board |
| An en passant capture and an ordinary capture by the same pawn | `en-passant-and-capture-d6` and `en-passant-and-capture-f6` (White, the en passant capture on each hand), `en-passant-and-capture-d3` and `en-passant-and-capture-f3` (Black). fisher lists the capture towards the a-file first in all four, so a change that lists en passant apart from the pawn's other captures fails at one of each pair |
| The advance of two squares that leads to an en passant position | `advance-to-no-capturer-black`, `advance-to-pin-diagonal-black`, `advance-to-rank-black-short`, `advance-to-two-capturers-black`, `advance-to-legal-black` (e2e4), `advance-to-legal-white`, `advance-to-pin-diagonal-white`, `advance-to-other-check-white` (d7d5), `advance-to-rank-white` (f7f5), `advance-to-out-of-check` (d2d4, which gives check and leads to `en-passant-out-of-check`): each names the position its advance leads to, and the move line pins that position's FEN and hash, with the en passant file counted only when a capture is legal |
| Both castlings, the king's squares not attacked | `castling-free-white`, `castling-free-black` (both rooks attacked), `castling-rook-path-attacked` and `castling-rook-path-attacked-black` (b1 or b8, which only the rook crosses, is attacked) |
| Both castlings, the king's squares attacked | `castling-crossed-attacked-white`, `castling-crossed-attacked-black` (the square the king crosses), `castling-destination-attacked`, `castling-destination-attacked-black` (the square the king reaches) |
| Castling with the rook's path blocked | `castling-rook-path-blocked` |
| A capture that removes a castling right | `promotion-takes-castling-rook-white` and `promotion-takes-castling-rook-black` (a promotion that takes a rook on its first square) |
| Promotions and underpromotions | `promotion-white`, `promotion-black` (each with and without a capture), `promotion-out-of-check` (only by capture), `equal-priority-pawns`, the pinned pawns of `promotion-pinned-*` (no promotion along a file; along a diagonal only by taking the pinning bishop), `promotion-blocks-check-*` (only by advancing into the line of the check) |
| Several moves of equal ordering priority | `equal-priority-pawns` (four captures of a pawn by a pawn; two promotions to a queen on empty squares), `equal-priority-knights` (two knights can take the same rook), `en-passant-both-sides` (two en passant captures) |

The move order of `search` sorts by priority and keeps the order of
`legal_moves` among moves of equal priority, so the positions of the last
row, and every position's quiet moves, are where a change of order would
reach the search.

## How the values were derived and checked

`derive` builds the list of positions from this checkout, adds a throwaway
worktree of the revision named in `moves.tsv`, copies `derive.rs` into its
`crates/rules/tests/`, and runs it there in release. For each position,
before it writes anything, `derive.rs` checks with shakmaty 0.30.3:

- that fisher and shakmaty write the position's own FEN as the source gives
  it;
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
and writes nothing. On 2026-12-07 at `09ee0854` every check agreed, for
the first 335 positions and 19 refused moves, again for 374 and 25, and
again for all 380 and 26 after Fable's re-check.
A planted
error (a `refused.tsv` line whose first position was made one where the
move is legal) stopped it with
`king-into-attack: e1e2 at 4k3/8/8/8/8/8/8/4K3 w - - 0 1: staged legal false, shakmaty true, fisher true`,
and a planted `chosen.tsv` FEN with the halfmove clock written `00` stopped
it with `planted: read from 4k3/8/8/8/8/8/8/4K3 w - - 00 1, fisher writes 4k3/8/8/8/8/8/8/4K3 w - - 0 1 and shakmaty 4k3/8/8/8/8/8/8/4K3 w - - 0 1`.

### Derive it again

From the repository root, with Rust installed as `scripts/check` needs it
(about five seconds once built):

```sh
verification/expectations/legal-move-order/derive > "${TMPDIR:-/tmp}/moves.tsv"
cmp verification/expectations/legal-move-order/moves.tsv "${TMPDIR:-/tmp}/moves.tsv"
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
- moves that are wrong for the piece on the square, which a targeted
  legality test that trusts the move's squares could accept:
  `other-piece-kind` (a bishop asked to move as a knight), `pawn-backwards`,
  `pawn-advance-onto-piece`, `double-advance-off-home-rank` (a pawn on e3
  asked to advance two squares, which a rook on e3 may do);
- `king-back-along-check`, `king-takes-defended` and `en-passant-pinned`;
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

That check must play the move itself. For each line, fisher-8mk.2's test
takes the `Move` that `legal_move` gives in the second position, plays it on
the first position through the new operation, and asserts that the play is
refused and that the first position is unchanged (its FEN and position
hash). Asking `legal_move` about the first position, as the test does
today, would still pass if playing a move skipped the check.

## The test that reads it

`crates/rules/tests/legal_move_order.rs` reads `moves.tsv` and
`refused.tsv` on every commit:

- `legal_moves_keep_the_staged_order_and_positions` lists the legal moves
  of each staged position and fails, naming every position that differs,
  when the position's own hash, the number of moves, a move in its place,
  or the FEN or hash of the position a move leads to differs from the
  staged value;
- `played_positions_list_the_moves_of_their_fen` takes the second ply.
  For each of the 9,883 positions reached by playing a move from a staged
  position, it lists the legal moves of the played position (each move,
  and the FEN and position hash it leads to, in order) and of the same
  position read from its FEN, and fails when they or the two positions'
  hashes differ. It needs no expected value of its own: reading a FEN is
  the reference, and the staged values pin that. It catches a played
  position that keeps the wrong state beside its FEN, which the staged
  values alone miss because they play one move from a position read from
  a FEN. On 2026-12-07 a copy of `rules` whose played positions forget
  that they hashed an en passant target (`hashed_en_passant` left false
  after `hash_legal_en_passant` in `legal_moves.rs`) failed it at 84
  played positions, and passed the other four tests;
- `the_staged_positions_are_all_there` checks that the file stages
  exactly the positions of its three sources, in order: `sample-001` to
  `sample-300` by name, then the 6 of `perft.epd` and the 74 of
  `chosen.tsv` by name and FEN, as `derive` reads them, 380 in all, each
  name once. `scripts/checks/check-source-paths` keeps a test in `crates/` from
  reading `strength/`, so `strength/tests/test-ordering.py`, which
  `scripts/check` runs, checks that the FENs of `sample-001` to
  `sample-300` are those of the sample's 300 data lines, in order;
- `every_kind_of_difference_is_reported` plants each of those differences
  in a staged position and checks that each is reported;
- `each_refused_move_is_legal_only_in_its_second_position` is described
  above.

One line plays a move: `let after = movement.play();` in `played`,
marked with a comment. fisher-8mk.2 changes that line to play the move on
the position, and nothing else in `played`; it adds to the test of
refused moves the check described above. The test is a protected path
(`.githooks/protected-paths`), so each of those edits needs a
`Guard-Change:` line.

## The swapped copy

A check that has never been seen to fail is not evidence
([evidence rules](../../../docs/verification/evidence.md)). `swapped-copy.patch` lists
the promotion to a knight before the promotion to a bishop on the same
squares, which swaps two legal moves wherever a pawn can promote and
changes nothing else: the set of legal moves, and so every perft count,
stays the same. From the repository root:

    verification/expectations/legal-move-order/swapped-copy

It copies `HEAD` and the uncommitted changes to tracked files into a
throwaway worktree, applies the patch, builds into `target/swapped-copy`,
and runs on the copy the check of the staged order and two checks that
see only the set of moves: `shallow_perft_matches_published_counts` and
`legal_moves_and_resulting_positions_match_reference_games`, which
compares with shakmaty after sorting. It exits 0 only when the first fails
at a promotion in every position it names and the other two pass; 1 when
the check of the staged order passes or one of the other two fails; and 2,
with the cargo log, on anything else. If the patch no longer applies, swap
two legal moves by hand in `crates/rules/src/legal_moves.rs` and update
the patch.

Run on 2026-12-07 on the commit that added the test (after `5734d57b`, on
`main` at `09ee0854`), the check of the staged order failed at six
positions, four of them chosen by hand. Run again on the same day after the
positions the reviews proposed were added: the perft counts and the
comparison with shakmaty pass on the copy, and the check of the staged
order fails at twelve positions, ten of them chosen by hand. Run again
after Fable's re-check added six positions, none with a promotion: the
same twelve of 380, and perft and the comparison with shakmaty pass:

| Position | The copy's first difference |
|---|---|
| `sample-105` | move 3 of 29 is b2b1n, staged b2b1b |
| `perft-5` | move 43 of 44 is d7c8n, staged d7c8b |
| `promotion-white` | move 8 of 21 is a7a8n, staged a7a8b |
| `promotion-black` | move 3 of 21 is b2b1n, staged b2b1b |
| `promotion-out-of-check` | move 7 of 8 is e7d8n, staged e7d8b |
| `equal-priority-pawns` | move 14 of 19 is a7a8n, staged a7a8b |
| `promotion-pinned-diagonal-white` | move 7 of 8 is b7c8n, staged b7c8b |
| `promotion-pinned-diagonal-black` | move 3 of 8 is b2c1n, staged b2c1b |
| `promotion-blocks-check-white` | move 3 of 7 is e7e8n, staged e7e8b |
| `promotion-blocks-check-black` | move 6 of 7 is e2e1n, staged e2e1b |
| `promotion-takes-castling-rook-black` | move 3 of 42 is b2b1n, staged b2b1b |
| `promotion-takes-castling-rook-white` | move 29 of 42 is b7b8n, staged b7b8b |

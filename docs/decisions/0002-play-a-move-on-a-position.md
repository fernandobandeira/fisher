# Play a move on a position

A move holds two squares and an optional promotion. Playing it checks its
legality in the given position and returns a new position if it is legal.
The original position stays as it was. The rules crate owns both the check
and the copy (D176 and D177 in fisher-r6y).

## Consequences

- Listing legal moves preserves their order. A caller can hold a move and
  try it on another position. The piece, castling rights, en passant square
  and king safety are checked in the position where the move is played.
- Playing a move repeats the legality check for that move. The two layers
  of iteration 13 are judged together under D178. If the repeated check
  costs the gain, a list of legal moves bound to its position is the next
  option for the owner to consider.
- A copy keeps each position available to the search without requiring
  cutoffs, interruptions or errors to restore it.

## Alternatives considered

- Cozy Chess as a runtime dependency would need an adapter for fisher's
  move order, 64-bit FEN clocks and distinction between a FEN en passant
  target and a legal en passant capture. Fisher keeps its own rules, with
  shakmaty as an independent test reference (D176).
- Playing without a legality check could accept a remembered move that is
  illegal in the position where it is tried.
- Changing one position in place and restoring it would require each
  cutoff, interruption and error path to restore every part of the position.

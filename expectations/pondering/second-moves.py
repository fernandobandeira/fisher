"""Every second move of a principal variation, for the staged pondering sessions.

Written by fisher-2ha.1 on 2026-11-29. It reuses the plain minimax of
../searchmoves/reference.py (fisher-2aj rules 1 to 7 on python-chess 1.11.2,
written without reading fisher's search) and asks one more question of it:
for each root move, which replies start a principal variation that reaches
that root move's score. A ponder move (fisher-r6y D106) is the second move of
variation 1 of the last finished depth, so a session may name it literally
only where every principal variation of the best root move shares it. Usage:

    python3 -I second-moves.py '<fen>' <depth> [<depth>...]

The switch --past-the-horizon, added by fisher-esh.3 on 2026-12-01 by an
author who implements none of fisher-esh.5, turns on the same switch of
reference.py (fisher-r6y D141 to D143, D151 and the draws by rule of D119):

    python3 -I second-moves.py --past-the-horizon '<fen>' <depth> [<depth>...]

A reply then reaches the root move's score when the reference past the
horizon scores the position after it the same. Without the switch the output
is what it was before.

For each depth it prints each root move with its exact score, best first,
and the set of replies that reach that score below it. A root move whose
score ends the game at once (a reply set of "none") has a principal
variation of one move, so it carries no ponder move.

--evaluation=tables (fisher-b2e.2, 2026-12-05) is passed to ../searchmoves/reference.py: every
score then comes from PeSTO's evaluation where it came from material
(../piece-square-tables/README.md). It may stand anywhere among the
arguments. --evaluation=material, the default, changes nothing.
"""

import importlib.util
import pathlib
import sys

import chess

sys.dont_write_bytecode = True
REFERENCE = pathlib.Path(__file__).resolve().parent.parent / "searchmoves" / "reference.py"
spec = importlib.util.spec_from_file_location("reference", REFERENCE)
reference = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reference)


def replies_reaching(board, depth):
    """Each root move's score, and the replies below it that reach it."""
    rows = []
    for move in list(board.legal_moves):
        board.push(move)
        score, _, _ = reference.negamax(board, depth - 1, 1)
        score = -score
        replies = set()
        if depth >= 2 and any(True for _ in board.legal_moves):
            for reply in list(board.legal_moves):
                board.push(reply)
                below, _, _ = reference.negamax(board, depth - 2, 2)
                board.pop()
                # The reply's score for the side that played it is -below;
                # the root move's score is minus the best of those.
                if below == score:
                    replies.add(reply.uci())
        board.pop()
        rows.append((score, move.uci(), replies))
    rows.sort(key=lambda row: -row[0])
    return rows


def main():
    arguments = reference.evaluation_switch(sys.argv[1:])
    if arguments and arguments[0] == "--past-the-horizon":
        reference.PAST_THE_HORIZON = True
        arguments = arguments[1:]
    fen = arguments[0]
    print(f"fen {fen}")
    for depth in map(int, arguments[1:]):
        board = chess.Board(fen)
        rows = replies_reaching(board, depth)
        best = rows[0][0]
        print(f"depth {depth}: best {reference.uci_score(best)}")
        for score, move, replies in rows:
            marker = "*" if score == best else " "
            shown = " ".join(sorted(replies)) if replies else "none"
            print(f"  {marker} {move} {reference.uci_score(score)}: second moves {shown}")


if __name__ == "__main__":
    main()

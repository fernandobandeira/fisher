"""Plain minimax with the draws by rule, for the staged draw sessions.

Written by fisher-01c.1 on 2026-11-29, by an author who implements none of
fisher-01c.2, fisher-01c.4 or fisher-01c.5 (fisher-r6y D123), without reading
fisher's search. It starts from verification/expectations/searchmoves/reference.py
(fisher-2aj rules 1 to 7 on python-chess 1.11.2) and adds the draws of
fisher-r6y D119, each decided by python-chess:

- At every position except the root, checked before anything else:
  - a third occurrence, counting the earlier positions and the variation,
    scores 0 (board.is_repetition(3); FIDE Laws article 9.2);
  - a halfmove clock of 100 or more scores 0 unless the side to move is
    checkmated (articles 9.3 and 5.1.1). A checkmated position is then
    scored as the rules without draws score it: by material at the horizon
    (rule 3), as a checkmate before it (rule 4). This is Stockfish 19's
    Position::is_draw (src/position.cpp, revision edb0d9d), which reports no
    draw at a clock over 99 when the side to move is in check and has no
    legal move. No staged value depends on that last case: the scripts count
    every node that reaches it and print the count, and it is 0 for every
    value staged here;
  - neither color having the material to checkmate scores 0, at the horizon
    too (board.is_insufficient_material(); article 5.2.2, the cases of D120).
- The root is never scored as a draw; its root moves are.

The earlier positions are the positions the moves of a position command
pass through: they are pushed onto the python-chess board before the search,
so is_repetition(3) counts them.

Usage:

    python3 -I reference.py '<fen>' <depth> [moves...]

For each depth from 1 to <depth> it prints every root move with its exact
score, sorted best first, and the principal variation of each root move
when exactly one variation reaches its score ("{pv}" otherwise). It is a
module too: draws.py imports `root_scores`.

The switch --evaluation=tables, added by fisher-b2e.2 on 2026-12-05 by an
author who implements none of fisher-b2e.4 (fisher-r6y D162), scores the
horizon by PeSTO's evaluation for the side to move instead of its material.
It reads the tables through ../piece-square-tables/pesto.py
(verification/expectations/piece-square-tables/README.md). It may stand anywhere among the
arguments, and combines with the other switches. --evaluation=material, the
default, keeps the output what it was before, byte for byte. A script that
imports this module sets EVALUATION = "tables" instead.
"""

from pathlib import Path
import sys

import chess

VALUES = {
    chess.PAWN: 100,
    chess.KNIGHT: 300,
    chess.BISHOP: 300,
    chess.ROOK: 500,
    chess.QUEEN: 900,
    chess.KING: 0,
}
MATE = 1_000_000

# Nodes at a halfmove clock of 100 or more whose side to move is
# checkmated: the one case where the laws leave fisher's score to its own
# search rules. Reported by every caller; 0 for every staged value.
CHECKMATE_AT_CLOCK_100 = [0]


def material(board):
    """Rule 2: the side to move's material minus the other color's."""
    total = 0
    for piece in board.piece_map().values():
        value = VALUES[piece.piece_type]
        total += value if piece.color == board.turn else -value
    return total


# The switch --evaluation=tables (fisher-b2e.2, fisher-r6y D162) scores a
# position by PeSTO's tables wherever it was scored by its material.
EVALUATION = "material"


def evaluation(board):
    """The material count, or with --evaluation=tables PeSTO's evaluation
    (../piece-square-tables/pesto.py), for the side to move."""
    if EVALUATION == "tables":
        return _pesto().evaluate(board)
    return material(board)


def _pesto():
    directory = str(Path(__file__).resolve().parents[1] / "piece-square-tables")
    if directory not in sys.path:
        sys.path.insert(0, directory)
    import pesto
    return pesto


def evaluation_switch(arguments):
    """Applies and removes --evaluation=material or --evaluation=tables."""
    global EVALUATION
    rest = []
    for argument in arguments:
        if argument.startswith("--evaluation"):
            # Exactly --evaluation=material or --evaluation=tables: a bare
            # --evaluation, or one spelled otherwise, is never read as a path.
            name, _, value = argument.partition("=")
            if name != "--evaluation" or value not in ("material", "tables"):
                raise SystemExit(f"{argument!r}: use --evaluation=material or --evaluation=tables")
            EVALUATION = value
        else:
            rest.append(argument)
    return rest


def draw_by_rule(board):
    """D119 at a position other than the root: True when it scores 0."""
    if board.is_repetition(3):
        return True
    if board.halfmove_clock >= 100:
        if board.is_checkmate():
            CHECKMATE_AT_CLOCK_100[0] += 1
        else:
            return True
    return board.is_insufficient_material()


def negamax(board, remaining, ply):
    """Rules 2 to 5 with the draws. Returns (score, variations).

    variations is the list of principal variations reaching the score,
    capped at two: the caller only needs to know whether one is unique.
    """
    if draw_by_rule(board):
        return 0, [[]]
    if remaining == 0:
        return evaluation(board), [[]]
    moves = list(board.legal_moves)
    if not moves:
        return (-(MATE - ply) if board.is_check() else 0), [[]]
    best = None
    variations = []
    for move in moves:
        board.push(move)
        score, below = negamax(board, remaining - 1, ply + 1)
        board.pop()
        score = -score
        if best is None or score > best:
            best = score
            variations = []
        if score == best and len(variations) < 2:
            variations.extend([[move] + v for v in below][: 2 - len(variations)])
    return best, variations


def uci_score(score):
    """Rule 10 and the glossary's mate distance, in UCI moves."""
    if score > MATE - 1000:
        return f"mate {(MATE - score + 1) // 2}"
    if score < -(MATE - 1000):
        return f"mate -{(MATE + score) // 2}"
    return f"cp {score}"


def board_after(fen, moves):
    board = chess.Board(fen)
    for text in moves:
        move = chess.Move.from_uci(text)
        if move not in board.legal_moves:
            raise SystemExit(f"{text} is not a legal move in {board.fen()}")
        board.push(move)
    return board


def root_scores(board, depth):
    """Every root move at one depth: (score, move, unique variation or None)."""
    results = []
    for move in list(board.legal_moves):
        board.push(move)
        score, below = negamax(board, depth - 1, 1)
        board.pop()
        unique = [move] + below[0] if len(below) == 1 else None
        results.append((-score, move, unique))
    results.sort(key=lambda r: -r[0])
    return results


def main():
    arguments = evaluation_switch(sys.argv[1:])
    fen, depth, moves = arguments[0], int(arguments[1]), arguments[2:]
    board = board_after(fen, moves)
    print(f"python-chess {chess.__version__}")
    print(f"start {fen}")
    print(f"moves {' '.join(moves) if moves else '(none)'}")
    print(f"root {board.fen()}")
    print(f"legal root moves {board.legal_moves.count()}")
    for d in range(1, depth + 1):
        print(f"depth {d}")
        for score, move, unique in root_scores(board, d):
            pv = " ".join(m.uci() for m in unique) if unique else "{pv}"
            print(f"    {move.uci()} {uci_score(score)} pv {pv}")
    print(f"checkmated at a halfmove clock of 100 or more: {CHECKMATE_AT_CLOCK_100[0]} nodes")


if __name__ == "__main__":
    main()

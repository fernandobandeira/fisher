"""Plain minimax restricted at the root, for the staged searchmoves sessions.

Written by fisher-cyj.1 on 2026-11-28 from fisher-2aj rules 1 to 7 (rule 1's
depth made a parameter) on python-chess 1.11.2, without reading fisher's
search. It restricts the root only: each eligible root move is scored by
plain minimax below it. Usage:

    python3 -I reference.py '<fen>' <depth> [listed moves...]

For each depth from 1 to <depth> it prints every eligible root move with its
exact score, the best score, the root moves that reach it, the principal
variations that reach it (at most four, then "(and more)" when there are
four or more), and the exhaustive node count (rule 7, nothing pruned).

The switch --past-the-horizon, added by fisher-esh.2 on 2026-12-01 by an
author who implements none of fisher-esh.5, replaces rule 3 with the rule of
fisher-r6y D141 and D142, and adds the draws by rule of D119:

    python3 -I reference.py --past-the-horizon '<fen>' <depth> [listed moves...]

- A position at the horizon or past it with no legal move is checkmate (in
  check) or stalemate (0).
- Not in check, the side to move takes the best of standing pat on its
  material and every capture (en passant included) and promotion to a
  queen. In check it takes the best of every legal move and may not stand
  pat. Moves that give check are not tried for that reason alone.
- Every position but the root scores 0 at a third occurrence, a halfmove
  clock of 100 or more without checkmate, or insufficient material, before
  anything else, inside the depth and past it.
- Every move played is a node, past the horizon too. A tie keeps the first
  move in legal order; standing pat keeps a tie with every move. A
  checkmate past the horizon is a mate score at its distance. "deepest ply"
  is the deepest ply any move reached, the root move's ply 1 included.
- A root with no legal move prints its checkmate or stalemate score.

Without the switch the output is what it was before, byte for byte.

The switch --evaluation=tables, added by fisher-b2e.2 on 2026-12-05 by an
author who implements none of fisher-b2e.4 (fisher-r6y D162), scores every
position this script scored by its material by PeSTO's evaluation instead,
for the side to move: at the horizon and, past it, in standing pat. It reads
the tables through ../piece-square-tables/pesto.py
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
PV_CAP = 4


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


PAST_THE_HORIZON = False
DEEPEST = [0]


def drawn_by_rule(board):
    """D119 at a position other than the root."""
    return (
        board.is_repetition(3)
        or (board.halfmove_clock >= 100 and not board.is_checkmate())
        or board.is_insufficient_material()
    )


def in_capture_group(board, move):
    """A capture, en passant included, or a promotion to a queen."""
    return board.is_capture(move) or move.promotion == chess.QUEEN


def past_the_horizon(board, ply):
    """D141 and D142. Returns (score, principal variations, nodes)."""
    moves = list(board.legal_moves)
    if not moves:
        return (-(MATE - ply) if board.is_check() else 0), [[]], 0
    in_check = board.is_check()
    if in_check:
        best, pvs = None, []
    else:
        best, pvs = evaluation(board), [[]]
        moves = [move for move in moves if in_capture_group(board, move)]
    nodes = 0
    for move in moves:
        board.push(move)
        DEEPEST[0] = max(DEEPEST[0], ply + 1)
        if drawn_by_rule(board):
            score, child_pvs, child_nodes = 0, [[]], 0
        else:
            score, child_pvs, child_nodes = past_the_horizon(board, ply + 1)
        board.pop()
        score = -score
        nodes += 1 + child_nodes
        if best is None or score > best:
            best = score
            pvs = []
        if score == best and pvs != [[]] and len(pvs) < PV_CAP:
            pvs.extend([[move] + pv for pv in child_pvs][: PV_CAP - len(pvs)])
    return best, pvs, nodes


def negamax(board, remaining, ply):
    """Rules 2 to 5. Returns (score, principal variations, nodes)."""
    if PAST_THE_HORIZON and ply > 0 and drawn_by_rule(board):
        return 0, [[]], 0
    if PAST_THE_HORIZON and remaining == 0:
        return past_the_horizon(board, ply)
    if remaining == 0:
        # Rule 3: the horizon is scored by material, legal moves unasked.
        return evaluation(board), [[]], 0
    moves = list(board.legal_moves)
    if not moves:
        # Rule 4: checkmate is worse the sooner it comes; stalemate is 0.
        return (-(MATE - ply) if board.is_check() else 0), [[]], 0
    best = None
    pvs = []
    nodes = 0
    for move in moves:
        board.push(move)
        DEEPEST[0] = max(DEEPEST[0], ply + 1)
        score, child_pvs, child_nodes = negamax(board, remaining - 1, ply + 1)
        board.pop()
        score = -score
        nodes += 1 + child_nodes  # Rule 7: one node per move played.
        if best is None or score > best:
            best = score
            pvs = []
        if score == best and len(pvs) < PV_CAP:
            pvs.extend([[move] + pv for pv in child_pvs][: PV_CAP - len(pvs)])
    return best, pvs, nodes


def uci_score(score):
    """Rule 10 and the glossary's mate distance, in UCI moves."""
    if score > MATE - 1000:
        plies = MATE - score
        return f"mate {(plies + 1) // 2}"
    if score < -(MATE - 1000):
        plies = MATE + score
        return f"mate -{plies // 2}"
    return f"cp {score}"


def root(board, depth, eligible):
    """Restricted at the root only: each eligible move scored as minimax."""
    results = []
    nodes = 0
    for move in board.legal_moves:
        if eligible and move not in eligible:
            continue
        board.push(move)
        DEEPEST[0] = max(DEEPEST[0], 1)
        score, pvs, child_nodes = negamax(board, depth - 1, 1)
        board.pop()
        nodes += 1 + child_nodes
        results.append((-score, move, [[move] + pv for pv in pvs]))
    return results, nodes


def main():
    global PAST_THE_HORIZON
    arguments = evaluation_switch(sys.argv[1:])
    if arguments and arguments[0] == "--past-the-horizon":
        PAST_THE_HORIZON = True
        arguments = arguments[1:]
    fen, depth = arguments[0], int(arguments[1])
    board = chess.Board(fen)
    legal = list(board.legal_moves)
    listed = [chess.Move.from_uci(text) for text in arguments[2:]]
    eligible = {move for move in listed if move in legal}
    print(f"fen {board.fen()}")
    print(f"legal root moves {len(legal)}; eligible {len(eligible) or len(legal)}")
    for d in range(1, depth + 1):
        DEEPEST[0] = 0
        results, nodes = root(board, d, eligible)
        if not results:
            # A root with no legal move: checkmate or stalemate, at ply 0.
            terminal = -MATE if board.is_check() else 0
            print(f"depth {d}: no legal move; score {uci_score(terminal)}; exhaustive nodes 0")
            continue
        best = max(score for score, _, _ in results)
        best_moves = [m.uci() for s, m, _ in results if s == best]
        best_pvs = [pv for s, _, pvs in results if s == best for pv in pvs]
        deepest = f"; deepest ply {DEEPEST[0]}" if PAST_THE_HORIZON else ""
        print(f"depth {d}: best {uci_score(best)} by {best_moves}; exhaustive nodes {nodes}{deepest}")
        for score, move, _ in sorted(results, key=lambda r: -r[0]):
            print(f"    {move.uci()} {uci_score(score)}")
        shown = [" ".join(m.uci() for m in pv) for pv in best_pvs[:PV_CAP]]
        more = " (and more)" if len(best_pvs) >= PV_CAP else ""
        print(f"    principal variations reaching the best: {shown}{more}")


if __name__ == "__main__":
    main()

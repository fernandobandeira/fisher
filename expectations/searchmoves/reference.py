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
"""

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


def negamax(board, remaining, ply):
    """Rules 2 to 5. Returns (score, principal variations, nodes)."""
    if remaining == 0:
        # Rule 3: the horizon is scored by material, legal moves unasked.
        return material(board), [[]], 0
    moves = list(board.legal_moves)
    if not moves:
        # Rule 4: checkmate is worse the sooner it comes; stalemate is 0.
        return (-(MATE - ply) if board.is_check() else 0), [[]], 0
    best = None
    pvs = []
    nodes = 0
    for move in moves:
        board.push(move)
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
        score, pvs, child_nodes = negamax(board, depth - 1, 1)
        board.pop()
        nodes += 1 + child_nodes
        results.append((-score, move, [[move] + pv for pv in pvs]))
    return results, nodes


def main():
    fen, depth = sys.argv[1], int(sys.argv[2])
    board = chess.Board(fen)
    legal = list(board.legal_moves)
    listed = [chess.Move.from_uci(text) for text in sys.argv[3:]]
    eligible = {move for move in listed if move in legal}
    print(f"fen {board.fen()}")
    print(f"legal root moves {len(legal)}; eligible {len(eligible) or len(legal)}")
    for d in range(1, depth + 1):
        results, nodes = root(board, d, eligible)
        best = max(score for score, _, _ in results)
        best_moves = [m.uci() for s, m, _ in results if s == best]
        best_pvs = [pv for s, _, pvs in results if s == best for pv in pvs]
        print(f"depth {d}: best {uci_score(best)} by {best_moves}; exhaustive nodes {nodes}")
        for score, move, _ in sorted(results, key=lambda r: -r[0]):
            print(f"    {move.uci()} {uci_score(score)}")
        shown = [" ".join(m.uci() for m in pv) for pv in best_pvs[:PV_CAP]]
        more = " (and more)" if len(best_pvs) >= PV_CAP else ""
        print(f"    principal variations reaching the best: {shown}{more}")


if __name__ == "__main__":
    main()

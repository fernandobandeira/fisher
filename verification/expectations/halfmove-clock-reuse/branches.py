"""How each White reply to d8d5 gets its depth-2 value, for witness 1.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2, with minimax.py's rules. Nothing here
came from fisher.

    python3 -I branches.py > branches.txt

At depth 2, Black's position after White's reply (ply 2) is at the horizon.
For each reply it prints, for Black: a terminal position and why; otherwise,
out of check, the standing-pat value (PeSTO's evaluation) and each capture
tried (exchange value 0 or more) with its value; in check, no standing pat
and every evasion with its value. The node's value is the best of these. The
minimum over White's replies is d8d5's depth-2 score.
"""

import sys
from pathlib import Path

import chess

sys.path.insert(0, str(Path(__file__).resolve().parent))
import minimax  # noqa: E402

ROOT = "q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - {} 1"


def node(board):
    if board.is_checkmate():
        return minimax.uci(-(minimax.MATE - 2)), "checkmate"
    if minimax.drawn(board):
        return "cp 0", f"terminal draw (clock {board.halfmove_clock}, not checkmate)"
    legal = list(board.legal_moves)
    parts = []
    if board.is_check():
        tried = legal
        parts.append("in check: no standing pat")
    else:
        parts.append(f"standing pat cp {minimax.pesto.evaluate(board)}")
        tried = [m for m in legal
                 if (board.is_capture(m) and minimax.exchange.value(board, m) >= 0)
                 or (not board.is_capture(m) and m.promotion == chess.QUEEN)]
    for m in tried:
        board.push(m)
        v = 0 if minimax.drawn(board) else -minimax.quiet_end(board, 3)
        why = f" (clock {board.halfmove_clock}, draw)" if minimax.drawn(board) else ""
        board.pop()
        parts.append(f"{m.uci()} {minimax.uci(v)}{why}")
    value = minimax.quiet_end(board, 2)
    return minimax.uci(value), "; ".join(parts)


def main():
    print("# Witness 1: Black's value after each White reply to d8d5, at depth 2. Produced on 2026-12-19")
    print("# by branches.py (python-chess 1.11.2, minimax.py's rules). Nothing here came from fisher.")
    for clock in (97, 98, 99):
        b = chess.Board(ROOT.format(clock))
        b.push_uci("d8d5")
        print(f"root clock {clock}, d8d5 (clock {b.halfmove_clock}):")
        if minimax.drawn(b):
            print("    terminal draw at ply 1: no reply is played; d8d5 scores cp 0")
            continue
        values = []
        for r in list(b.legal_moves):
            b.push(r)
            value, why = node(b)
            values.append((int(value.split()[1]) if value.startswith("cp") else None, r.uci()))
            print(f"    {r.uci()}: {value} for Black; {why}")
            b.pop()
        low = min(v for v, _ in values if v is not None)
        print(f"    minimum over White's replies: cp {low}, reached by {[m for v, m in values if v == low]}")


if __name__ == "__main__":
    main()

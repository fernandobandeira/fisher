"""A second, separately written depth-limited minimax for the staged roots.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2, from the rules as the glossary and the
decisions state them, without importing reference.py or tables.py and without
reading fisher's search. Nothing here came from fisher. It shares only the
evaluation (../piece-square-tables/pesto.py), the exchange value
(../static-exchange-evaluation/exchange.py) and python-chess with them.

The rules, in centipawns for the side to move:

- Every position except the root is 0 at a halfmove clock of 100 or more
  unless it is checkmate, at a third occurrence, or with insufficient
  material (D119). A checkmate on the hundredth ply stands.
- With tables, a position inside the depth (remaining depth 1 or more) with a
  halfmove clock of 0, no castling right and no more pieces than the largest
  table is probed (D128): a draw is exactly 0, a cursed win 1, a blessed loss
  -1, a win a lower bound of 20000 - ply and a loss an upper bound of
  -(20000 - ply). Only roots with more pieces than the largest table are
  accepted, so D137 leaves probing on.
- At the horizon and past it, with no legal move: checkmate or stalemate. In
  check, the best legal move, no standing pat. Otherwise the best of standing
  pat on PeSTO's evaluation and every capture whose exchange value is 0 or
  more, and every promotion to a queen that takes nothing (D141, D142, D198).
- Inside the depth every legal move is played.
- A checkmate is -(1000000 - ply).

    python3 -I minimax.py '<fen>' <depth> [--tables <directory>] [listed moves...]

prints each eligible root move's score at that depth only, best first.
"""

from pathlib import Path
import sys

import chess
import chess.syzygy

EXPECTATIONS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(EXPECTATIONS / "piece-square-tables"))
sys.path.insert(0, str(EXPECTATIONS / "static-exchange-evaluation"))
import exchange  # noqa: E402
import pesto  # noqa: E402

MATE = 1_000_000
TB = 20_000


class Probe:
    def __init__(self, directory):
        self.base = chess.syzygy.Tablebase()
        self.base.add_directory(directory)
        self.largest = max(len(p.stem) - 1 for p in Path(directory).glob("*.rtbw"))

    def wdl(self, board):
        if board.halfmove_clock or board.castling_rights or len(board.piece_map()) > self.largest:
            return None
        try:
            return self.base.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            # Every probe these roots ask is answered by the pinned tables
            # (pinned.py). A missing one stops the derivation instead of
            # quietly searching on without it.
            raise SystemExit(f"no table answers {board.fen()}")


def drawn(board):
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return True
    return board.is_repetition(3) or board.is_insufficient_material()


def quiet_end(board, ply):
    legal = list(board.legal_moves)
    if not legal:
        return -(MATE - ply) if board.is_check() else 0
    if board.is_check():
        best, tried = -10 * MATE, legal
    else:
        best = pesto.evaluate(board)
        tried = [m for m in legal
                 if (board.is_capture(m) and exchange.value(board, m) >= 0)
                 or (not board.is_capture(m) and m.promotion == chess.QUEEN)]
    for m in tried:
        board.push(m)
        v = 0 if drawn(board) else -quiet_end(board, ply + 1)
        board.pop()
        best = max(best, v)
    return best


def search(board, remaining, ply, probe):
    if ply and drawn(board):
        return 0
    if remaining == 0:
        return quiet_end(board, ply)
    low = high = None
    if probe and ply:
        w = probe.wdl(board)
        if w is not None:
            if w == 0:
                return 0
            if w == 1:
                return 1
            if w == -1:
                return -1
            if w == 2:
                low = TB - ply
            else:
                high = -(TB - ply)
    legal = list(board.legal_moves)
    if not legal:
        v = -(MATE - ply) if board.is_check() else 0
    else:
        v = -10 * MATE
        for m in legal:
            board.push(m)
            v = max(v, -search(board, remaining - 1, ply + 1, probe))
            board.pop()
    if low is not None:
        v = max(v, low)
    if high is not None:
        v = min(v, high)
    return v


def uci(v):
    if v > MATE - 1000:
        return f"mate {(MATE - v + 1) // 2}"
    if v < -(MATE - 1000):
        return f"mate -{(MATE + v) // 2}"
    return f"cp {v}"


def root(fen, depth, directory=None, listed=()):
    board = chess.Board(fen)
    probe = Probe(directory) if directory else None
    if probe and len(board.piece_map()) <= probe.largest:
        raise SystemExit("a root in the tables needs D137; not covered here")
    rows = []
    for m in board.legal_moves:
        if listed and m.uci() not in listed:
            continue
        board.push(m)
        rows.append((-search(board, depth - 1, 1, probe), m.uci()))
        board.pop()
    rows.sort(key=lambda r: -r[0])
    return [(uci(v), m) for v, m in rows]


def main():
    args = sys.argv[1:]
    fen, depth, rest = args[0], int(args[1]), args[2:]
    directory = None
    if rest[:1] == ["--tables"]:
        directory, rest = rest[1], rest[2:]
    for score, move in root(fen, depth, directory, rest):
        print(f"{move} {score}")


if __name__ == "__main__":
    main()

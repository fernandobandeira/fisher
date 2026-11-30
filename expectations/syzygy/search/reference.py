"""Plain minimax with the draws by rule and the Syzygy tables of D128.

Written by fisher-wkh.4 on 2026-11-30, by an author who implements none of
fisher-wkh.5 or fisher-wkh.6 (fisher-r6y D134), without reading fisher's
search. It is expectations/draws/reference.py (fisher-2aj rules 1 to 7 and
the draws of D119, on python-chess 1.11.2) with the tables of fisher-r6y
D128 added, probed through python-chess's chess.syzygy. The numbers are
Stockfish 19's, read at tag sf_19 (edb0d9db6731067ec50ce619ff372b463bc4dd5d)
on 2026-11-30; README.md gives the lines.

At every position except the root, in this order:

1. A draw by rule scores 0 (D119, as in expectations/draws/reference.py).
2. At the horizon (a remaining depth of 0) the position is scored by
   material, and no table is probed.
3. The WDL table is probed when the position has no more pieces than the
   largest table loaded, a halfmove clock of 0 and no castling right
   (search.cpp lines 922 to 929). A table that is not loaded is no probe.
   - A draw scores 0, a cursed win 1 and a blessed loss -1, and the
     position is not searched (an exact bound returns at once).
   - A win is a lower bound of TB - ply and a loss an upper bound of
     -(TB - ply), where TB is 20000 and ply the distance from the root
     (search.cpp line 944, uci.cpp line 574). With no window, neither bound
     cuts, so both are kept as Stockfish keeps them at a PV node
     (search.cpp lines 964 to 970 and 1611 to 1612): the position is
     searched, a win scores the larger of its bound and the searched score,
     and a loss the smaller.
   - Where the bound decides the score, the variation ends at the table
     position: only a searched score beyond the bound (a checkmate inside
     the depth) carries a variation past it.
4. Otherwise the position is searched as without tables.

The root is never probed and never scored as a draw. With no table loaded,
step 3 never applies, and every score is that of
expectations/draws/reference.py.

Usage:

    python3 -I reference.py '<fen>' <depth> [DIRECTORY...]

For each depth from 1 to <depth> it prints every root move with its exact
score, best first, and the principal variation of each root move when
exactly one variation reaches its score ("{pv}" otherwise). With no
directory, no table is loaded. It is a module too: search.py imports it.
"""

from pathlib import Path
import sys

import chess
import chess.syzygy

VALUES = {
    chess.PAWN: 100,
    chess.KNIGHT: 300,
    chess.BISHOP: 300,
    chess.ROOK: 500,
    chess.QUEEN: 900,
    chess.KING: 0,
}
MATE = 1_000_000
# Stockfish 19's TB_CP (uci.cpp line 567): a win the table gives at ply p is
# written as cp 20000 - p.
TB = 20_000


class Tables:
    """The tables of some directories, and the largest number of pieces."""

    def __init__(self, directories):
        self.largest = 0
        self.probes = 0
        self.tablebase = chess.syzygy.Tablebase()
        for directory in directories:
            self.tablebase.add_directory(str(directory))
            for path in Path(directory).iterdir():
                if path.suffix == ".rtbw":
                    self.largest = max(self.largest, len(path.stem) - 1)

    def wdl(self, board):
        """The WDL of a position that meets the conditions, or None."""
        if len(board.piece_map()) > self.largest:
            return None
        if board.halfmove_clock != 0 or board.castling_rights:
            return None
        try:
            wdl = self.tablebase.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            return None
        self.probes += 1
        return wdl


NO_TABLES = Tables([])


def material(board):
    """Rule 2: the side to move's material minus the other color's."""
    total = 0
    for piece in board.piece_map().values():
        value = VALUES[piece.piece_type]
        total += value if piece.color == board.turn else -value
    return total


def draw_by_rule(board):
    """D119 at a position other than the root: True when it scores 0.

    expectations/draws/reference.py's rule, without its count of
    checkmates at a clock of 100: a checkmate there is scored as one.
    """
    if board.is_repetition(3):
        return True
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return True
    return board.is_insufficient_material()


def negamax(board, remaining, ply, tables):
    """Returns (score, variations) for the side to move.

    variations is the list of principal variations reaching the score,
    capped at two: the caller only needs to know whether one is unique.
    """
    if draw_by_rule(board):
        return 0, [[]]
    if remaining == 0:
        return material(board), [[]]
    lower = upper = None
    wdl = tables.wdl(board)
    if wdl is not None:
        if wdl == 2:
            lower = TB - ply
        elif wdl == -2:
            upper = -(TB - ply)
        else:
            # A draw, a cursed win or a blessed loss: 0, 1 or -1, exact.
            return wdl, [[]]
    moves = list(board.legal_moves)
    if not moves:
        score = -(MATE - ply) if board.is_check() else 0
        variations = [[]]
    else:
        score = None
        variations = []
        for move in moves:
            board.push(move)
            child, below = negamax(board, remaining - 1, ply + 1, tables)
            board.pop()
            child = -child
            if score is None or child > score:
                score = child
                variations = []
            if child == score and len(variations) < 2:
                variations.extend([[move] + v for v in below][: 2 - len(variations)])
    if lower is not None and score <= lower:
        return lower, [[]]
    if upper is not None and score >= upper:
        return upper, [[]]
    return score, variations


def uci_score(score):
    """Rule 10 and the glossary's mate distance, in UCI moves."""
    if score > MATE - 1000:
        return f"mate {(MATE - score + 1) // 2}"
    if score < -(MATE - 1000):
        return f"mate -{(MATE + score) // 2}"
    return f"cp {score}"


def root_scores(board, depth, tables=NO_TABLES):
    """Every root move at one depth: (score, move, unique variation or None),
    best first, keeping the legal order among equal scores."""
    results = []
    for move in list(board.legal_moves):
        board.push(move)
        score, below = negamax(board, depth - 1, 1, tables)
        board.pop()
        unique = [move] + below[0] if len(below) == 1 else None
        results.append((-score, move, unique))
    results.sort(key=lambda r: -r[0])
    return results


def main():
    fen, depth, directories = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
    board = chess.Board(fen)
    tables = Tables(directories)
    print(f"python-chess {chess.__version__}")
    print(f"root {board.fen()}")
    print(f"tables {' '.join(directories) if directories else '(none)'}, up to {tables.largest} pieces")
    for d in range(1, depth + 1):
        print(f"depth {d}")
        for score, move, unique in root_scores(board, d, tables):
            pv = " ".join(m.uci() for m in unique) if unique else "{pv}"
            print(f"    {move.uci()} {uci_score(score)} pv {pv}")
    print(f"probes {tables.probes}")


if __name__ == "__main__":
    main()

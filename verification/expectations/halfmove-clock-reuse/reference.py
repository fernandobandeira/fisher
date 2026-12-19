"""Exact depth-limited scores for the staged roots, with D198 applied.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2. Nothing here came from fisher.

It runs ../searchmoves/reference.py with --past-the-horizon and
--evaluation=tables, after the one scratch change that
../past-the-horizon/iteration-17/DERIVATION.md gives for that file (line 141:
leave out a capture whose ../static-exchange-evaluation/exchange.py value is
below zero, outside check, at or past the horizon). The archived file is read,
checked line by line, changed in memory and never written back.

    python3 -I reference.py '<fen>' <depth> [listed moves...]

prints, for each depth from 1, every eligible root move with its exact score,
best first, then each move's principal variations (at most four). Equal scores
keep legal order, as the reference does.
"""

from pathlib import Path
import sys
import types

import chess

HERE = Path(__file__).resolve().parent
EXPECTATIONS = HERE.parent
LINE_141 = "        moves = [move for move in moves if in_capture_group(board, move)]\n"
FILTER = " if not board.is_capture(move) or exchange.value(board, move) >= 0"


def load():
    """The searchmoves reference with the D198 filter, as a module."""
    sys.path.insert(0, str(EXPECTATIONS / "static-exchange-evaluation"))
    import exchange  # noqa: F401  (used by the changed line)

    lines = (EXPECTATIONS / "searchmoves" / "reference.py").read_text().splitlines(True)
    if lines[140] != LINE_141:
        raise SystemExit("searchmoves/reference.py line 141 is not the line DERIVATION.md names")
    lines[140] = LINE_141[:-2] + FILTER + "]\n"
    module = types.ModuleType("reference_d198")
    module.__file__ = str(EXPECTATIONS / "searchmoves" / "reference.py")
    module.__dict__["exchange"] = exchange
    exec(compile("".join(lines), module.__file__, "exec"), module.__dict__)
    module.PAST_THE_HORIZON = True
    module.EVALUATION = "tables"
    return module


REFERENCE = load()


def scores(fen, depth, listed=()):
    """[(uci score, move, principal variations)] best first, equal scores in
    legal order, for the eligible root moves at this depth."""
    board = chess.Board(fen)
    eligible = {chess.Move.from_uci(m) for m in listed} & set(board.legal_moves)
    results, _ = REFERENCE.root(board, depth, eligible)
    ordered = sorted(results, key=lambda r: -r[0])  # stable: legal order on equal scores
    return [
        (REFERENCE.uci_score(s), m.uci(), [" ".join(x.uci() for x in pv) for pv in pvs])
        for s, m, pvs in ordered
    ]


def main():
    fen, depth, listed = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
    for d in range(1, depth + 1):
        print(f"depth {d}")
        for score, move, pvs in scores(fen, d, listed):
            print(f"    {move} {score}  pv {pvs}")


if __name__ == "__main__":
    main()

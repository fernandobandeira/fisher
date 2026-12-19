"""Exact depth-limited scores with the Syzygy tables of D128, with D198 applied.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2. Nothing here came from fisher.

It runs ../syzygy/search/reference.py with --past-the-horizon and
--evaluation=tables, after the one scratch change that
../past-the-horizon/iteration-17/DERIVATION.md gives for that file (line 320:
leave out a capture whose ../static-exchange-evaluation/exchange.py value is
below zero, outside check, past the horizon). The archived file is read,
checked line by line, changed in memory and never written back.

    python3 -I tables.py '<fen>' <depth> <directory> [listed moves...]

prints, for each depth from 1, every eligible root move with its exact score,
best first, equal scores in legal order, and whether the search probes below
the root (D137). Listing moves restricts the root only: each root move's score
is the same with or without the list.
"""

from pathlib import Path
import sys
import types

import chess

HERE = Path(__file__).resolve().parent
EXPECTATIONS = HERE.parent
LINE_320 = "        moves = [move for move in moves if in_capture_group(board, move)]\n"
FILTER = " if not board.is_capture(move) or exchange.value(board, move) >= 0"


def load():
    """The Syzygy search reference with the D198 filter, as a module."""
    sys.path.insert(0, str(EXPECTATIONS / "static-exchange-evaluation"))
    import exchange

    path = EXPECTATIONS / "syzygy" / "search" / "reference.py"
    lines = path.read_text().splitlines(True)
    if lines[319] != LINE_320:
        raise SystemExit("syzygy/search/reference.py line 320 is not the line DERIVATION.md names")
    lines[319] = LINE_320[:-2] + FILTER + "]\n"
    module = types.ModuleType("syzygy_reference_d198")
    module.__file__ = str(path)
    module.__dict__["exchange"] = exchange
    exec(compile("".join(lines), module.__file__, "exec"), module.__dict__)
    module.PAST_THE_HORIZON = True
    module.EVALUATION = "tables"
    return module


REFERENCE = load()


def scores(fen, depth, directory, listed=()):
    """(probing below the root, [(uci score, move, unique variation or None)])."""
    board = chess.Board(fen)
    tables = REFERENCE.Tables([directory])
    inside = REFERENCE.probes_inside(board, tables)
    eligible = {chess.Move.from_uci(m) for m in listed} & set(board.legal_moves)
    rows = [
        (REFERENCE.uci_score(s), m.uci(), " ".join(x.uci() for x in pv) if pv else None)
        for s, m, pv in REFERENCE.root_scores(board, depth, tables)
        if not eligible or m in eligible
    ]
    return inside, rows


def main():
    fen, depth, directory, listed = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4:]
    for d in range(1, depth + 1):
        inside, rows = scores(fen, d, directory, listed)
        print(f"depth {d}; probing below the root: {'yes' if inside else 'no'}")
        for score, move, pv in rows:
            print(f"    {move} {score}  pv {pv or '{pv}'}")


if __name__ == "__main__":
    main()

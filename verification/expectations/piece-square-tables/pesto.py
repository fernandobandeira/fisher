"""PeSTO's evaluation of a position, read from pesto.tsv.

Written on 2026-12-05 by fisher-b2e.2, by an author who implements none of
fisher-b2e.4, on python-chess 1.11.2 and Python 3.9.6, from PeSTO's code as
the Chess Programming Wiki publishes it (pesto.c in this directory; README.md,
"How PeSTO computes the evaluation", cites its lines). Nothing here came from
fisher. Every Python reference under verification/expectations/ that scores a position by
its pieces imports this module behind its switch --evaluation=tables.

    python3 -I pesto.py '<fen>'           # the evaluation
    python3 -I pesto.py --count '<fen>'   # the count behind it

The evaluation is in centipawns, for the side to move:

1. Each piece adds its piece value plus its piece-square table entry to its
   color's opening sum, and likewise from the endgame values and tables to its
   color's endgame sum. The tables are laid out from a8: rank 8 first, file a
   first in each rank. A White piece reads the entry of its own square. A
   Black piece reads the entry of its square mirrored from rank to rank on the
   same file (rank 1 to rank 8, rank 2 to rank 7, and so on), so a Black piece
   on d7 reads the entry a White piece reads on d2.
2. The game phase is the sum of the phase weights of the pieces on the board
   (pawn 0, knight 1, bishop 1, rook 2, queen 4, king 0), and at most 24.
3. The opening score is the side to move's opening sum less the other
   color's, and the endgame score likewise.
4. The evaluation is (opening score * game phase + endgame score * (24 - game
   phase)) / 24, the division truncating toward zero, as C's does.

`evaluate(board, fault)` also runs the broken copies that stage.py shows the
staged values catch; `fault` is None for PeSTO's evaluation.
"""

from pathlib import Path
import sys

import chess

TABLES = Path(__file__).resolve().parent / "pesto.tsv"
KINDS = {
    "pawn": chess.PAWN,
    "knight": chess.KNIGHT,
    "bishop": chess.BISHOP,
    "rook": chess.ROOK,
    "queen": chess.QUEEN,
    "king": chess.KING,
}
PHASES = ("opening", "endgame")

# The broken copies of fisher-b2e.2's acceptance criteria, and one more.
FAULTS = {
    "black-rotated": "a Black piece reads the square turned half round the board (a1 reads h8), not mirrored rank to rank",
    "black-unflipped": "a Black piece reads the entry of its own square, as White does",
    "phase-uncapped": "the game phase is not capped at its maximum",
    "floored": "the division floors, as Python's // does, instead of truncating",
    "endgame-ignored": "the endgame values and tables are ignored: the evaluation is the opening score",
}


def load(path=TABLES):
    """Read pesto.tsv: piece values, tables (64 entries, a8 first), weights."""
    values, tables, weights, maximum = {}, {}, {}, None
    ranks = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if fields[0] == "value":
            values[fields[1], KINDS[fields[2]]] = int(fields[3])
        elif fields[0] == "table":
            ranks.setdefault((fields[1], KINDS[fields[2]]), {})[int(fields[3])] = [
                int(entry) for entry in fields[4:]
            ]
        elif fields[0] == "weight":
            weights[KINDS[fields[1]]] = int(fields[2])
        elif fields[0] == "maximum":
            maximum = int(fields[1])
        else:
            raise ValueError(f"{path}: unknown record {fields[0]!r}")
    for key, rows in ranks.items():
        if sorted(rows) != list(range(1, 9)) or any(len(row) != 8 for row in rows.values()):
            raise ValueError(f"{path}: table {key} is not eight ranks of eight entries")
        tables[key] = [entry for rank in range(8, 0, -1) for entry in rows[rank]]
    expected = {(phase, kind) for phase in PHASES for kind in KINDS.values()}
    if set(values) != expected or set(tables) != expected or set(weights) != set(KINDS.values()):
        raise ValueError(f"{path}: a value, table or weight is missing")
    if maximum is None:
        raise ValueError(f"{path}: the maximum game phase is missing")
    return values, tables, weights, maximum


VALUES, PIECE_SQUARE, WEIGHTS, MAXIMUM = load()


def entry_index(square, color, fault=None):
    """The index into a table laid out from a8 for a piece of `color` on
    `square` (python-chess numbers a1 as 0, so a8 is 56)."""
    from_a8 = chess.square_mirror(square)  # rank r becomes rank 9 - r: a1 is 56, a8 is 0
    if color == chess.WHITE:
        return from_a8
    if fault == "black-rotated":
        return 63 - from_a8
    if fault == "black-unflipped":
        return from_a8
    return square


def truncate(numerator, denominator):
    """C's division of int by positive int: toward zero."""
    quotient = abs(numerator) // denominator
    return quotient if numerator >= 0 else -quotient


def count(board, fault=None):
    """The sums, the game phase and the evaluation, as a dict."""
    sums = {(phase, color): 0 for phase in PHASES for color in chess.COLORS}
    pieces = []
    phase = 0
    for square, piece in sorted(board.piece_map().items(), key=lambda item: chess.square_mirror(item[0])):
        index = entry_index(square, piece.color, fault)
        added = {}
        for name in PHASES:
            added[name] = VALUES[name, piece.piece_type] + PIECE_SQUARE[name, piece.piece_type][index]
            sums[name, piece.color] += added[name]
        phase += WEIGHTS[piece.piece_type]
        pieces.append((square, piece, index, added))
    us, them = board.turn, not board.turn
    opening = sums["opening", us] - sums["opening", them]
    endgame = sums["endgame", us] - sums["endgame", them]
    if fault == "endgame-ignored":
        endgame = opening
    capped = phase if fault == "phase-uncapped" else min(phase, MAXIMUM)
    numerator = opening * capped + endgame * (MAXIMUM - capped)
    if fault == "floored":
        score = numerator // MAXIMUM
    else:
        score = truncate(numerator, MAXIMUM)
    return {
        "pieces": pieces,
        "sums": sums,
        "phase": phase,
        "capped": capped,
        "opening": opening,
        "endgame": endgame,
        "numerator": numerator,
        "evaluation": score,
    }


def evaluate(board, fault=None):
    """PeSTO's evaluation for the side to move, or a broken copy's."""
    if fault is not None and fault not in FAULTS:
        raise ValueError(f"unknown broken copy {fault!r}")
    return count(board, fault)["evaluation"]


def print_count(board):
    result = count(board)
    color_name = {chess.WHITE: "White", chess.BLACK: "Black"}
    for square, piece, index, added in result["pieces"]:
        rank, file = 8 - index // 8, "abcdefgh"[index % 8]
        print(
            f"{color_name[piece.color]} {chess.piece_name(piece.piece_type)} "
            f"{chess.square_name(square)}: entry of {file}{rank}; "
            f"opening {added['opening']}, endgame {added['endgame']}"
        )
    for color in chess.COLORS:
        print(
            f"{color_name[color]}: opening {result['sums']['opening', color]}, "
            f"endgame {result['sums']['endgame', color]}"
        )
    print(f"side to move {color_name[board.turn]}")
    print(f"opening score {result['opening']}, endgame score {result['endgame']}")
    print(f"game phase {result['phase']}, capped {result['capped']}")
    print(
        f"({result['opening']} * {result['capped']} + {result['endgame']} * "
        f"{MAXIMUM - result['capped']}) / {MAXIMUM} = {result['numerator']} / {MAXIMUM}"
    )
    print(f"evaluation {result['evaluation']}")


def main():
    # Exactly '<fen>' or --count '<fen>', before anything is scored.
    arguments = sys.argv[1:]
    if len(arguments) == 2 and arguments[0] == "--count":
        print_count(chess.Board(arguments[1]))
    elif len(arguments) == 1 and not arguments[0].startswith("--"):
        print(evaluate(chess.Board(arguments[0])))
    else:
        sys.exit(f"usage: python3 -I pesto.py [--count] '<fen>'; got {arguments!r}")


if __name__ == "__main__":
    main()

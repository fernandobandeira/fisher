"""Write root-scores.tsv: every root move's score past the horizon.

Written for fisher-esh.2 on 2026-12-01 by an author who implements none of
fisher-esh.5. It runs ../searchmoves/reference.py with --past-the-horizon
(plain minimax with the rule of fisher-r6y D141 and D142 and the draws of
D119, on python-chess 1.11.2) over the positions below, and writes, for each
position and depth, the root's score, the exhaustive node count, the deepest
ply reached, and every root move with its score in UCI form. A root with no
legal move scores its checkmate (`mate -0`) or stalemate (`cp 0`). The tests of search read it to
check the reference written in Rust, which shares no code with this one.

    python3 -m venv venv && venv/bin/pip install chess==1.11.2
    venv/bin/python -I root-scores.py ../searchmoves > root-scores.tsv

--evaluation=tables (fisher-b2e.2, 2026-12-05) is passed to the reference: every
score then comes from PeSTO's evaluation where it came from material
(../piece-square-tables/README.md). It may stand anywhere among the
arguments. --evaluation=material, the default, changes nothing.
"""

import sys

import chess

for _argument in sys.argv[1:]:
    # Exactly --evaluation=material or --evaluation=tables, checked before the
    # reference's directory is taken from the other arguments.
    if _argument.startswith("--evaluation") and (
            _argument.partition("=")[0] != "--evaluation"
            or _argument.partition("=")[2] not in ("material", "tables")):
        raise SystemExit(f"{_argument!r}: use --evaluation=material or --evaluation=tables")
# The reference's directory, wherever --evaluation= stands.
sys.path.insert(0, next(a for a in sys.argv[1:] if not a.startswith("--evaluation")))
import reference  # noqa: E402

# (name, FEN, depths): the staged exchanges, the hand-reasoned examples of
# the comparison corpus, perft position 3, and two mates past the horizon.
POSITIONS = [
    ("queen takes a defended pawn", "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1", [1, 2, 3]),
    ("en passant opens a file", "4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6 0 1", [1, 2]),
    ("an even exchange", "7k/6p1/5n2/2p5/4N3/3P4/8/6K1 w - - 0 1", [1, 2]),
    ("a capture that gives check", "r5k1/8/8/3p2p1/7n/8/8/1K5Q w - - 0 1", [1, 2]),
    ("a promotion to a queen taken at once", "7r/1P6/8/2p5/8/3N4/6K1/k7 w - - 0 1", [1, 2]),
    ("a capture at the second ply taken back", "1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w - - 0 1", [1, 2]),
    ("a free capture", "7k/q7/8/8/8/8/8/R6K w - - 0 1", [1, 2, 3]),
    ("a free capture with a reply", "7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1", [1, 2]),
    ("a capture that stalemates", "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1", [1, 2, 3]),
    ("checkmated", "k7/1Q6/2K5/8/8/8/8/8 b - - 0 1", [1, 2, 3]),
    ("checkmated", "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", [1, 2, 3]),
    ("stalemated", "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", [1, 2, 3]),
    ("mate in one", "k7/8/1QK5/8/8/8/8/8 w - - 0 1", [1, 2, 3]),
    ("perft position 3", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", [1, 2, 3]),
    ("rook mate in two", "8/8/5R2/k7/8/3K4/8/8 w - - 0 1", [1, 2, 3]),
    ("two captures", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", [1]),
    # No move past the horizon: the deepest ply is the root move's.
    ("a quiet position", "k7/p7/8/8/8/8/P7/K7 w - - 0 1", [1, 2]),
]


def main():
    reference.evaluation_switch(sys.argv[1:])
    reference.PAST_THE_HORIZON = True
    print("# Written by root-scores.py from ../searchmoves/reference.py --past-the-horizon,")
    print("# python-chess 1.11.2. Fields: name, FEN, depth, the root's score, exhaustive")
    print("# nodes, deepest ply, then every root move and its score, in python-chess's")
    print("# order, as 'move score'.")
    if reference.EVALUATION == "tables":
        print("# Restaged by fisher-b2e.3 on 2026-12-05 with root-scores.py ../searchmoves --evaluation=tables")
        print("# (PeSTO's tables, ../piece-square-tables/README.md).")
    for name, fen, depths in POSITIONS:
        board = chess.Board(fen)
        for depth in depths:
            reference.DEEPEST[0] = 0
            results, nodes = reference.root(board, depth, set())
            if results:
                best = max(score for score, _, _ in results)
            else:
                best = -reference.MATE if board.is_check() else 0
            moves = "\t".join(f"{move.uci()} {reference.uci_score(score)}"
                              for score, move, _ in results)
            print(f"{name}\t{board.fen()}\t{depth}\t{reference.uci_score(best)}\t{nodes}"
                  f"\t{reference.DEEPEST[0]}\t{moves}", flush=True)


if __name__ == "__main__":
    main()

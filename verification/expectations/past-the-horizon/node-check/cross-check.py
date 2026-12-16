"""Count the variations of cases.tsv again with the reference staged before.

Written on 2026-12-13 for fisher-3zv7 by the author of derive.py, who
implements neither principal variation search nor aspiration windows. It
shares no code with derive.py: the count and the deepest ply of each case
come from ../../searchmoves/reference.py --past-the-horizon (fisher-esh.2,
python-chess 1.11.2), with the second occurrence of D121 as
../second-occurrence.py decides it (fisher-esh.12). Nothing of fisher runs.

    uv run --no-project --with chess==1.11.2 python -I -B expectations/past-the-horizon/node-check/cross-check.py

The reference counts one node for every move it plays and plays every move
without a cutoff, so its node count is the number of variations. Its
evaluation is left at the default, material: no count depends on it.
"""

import importlib.util
import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "searchmoves"))
import reference  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "second_occurrence", HERE.parent / "second-occurrence.py")
second_occurrence = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(second_occurrence)

D119 = reference.drawn_by_rule


def count(fen, earlier, depth):
    """The reference's node count and deepest ply under D119 and D121."""
    board = chess.Board(fen)
    for move in [] if earlier == "-" else earlier.split():
        board.push_uci(move)
    root = len(board.move_stack)
    reference.PAST_THE_HORIZON = True
    reference.DEEPEST[0] = 0
    reference.drawn_by_rule = lambda position: (
        D119(position) or second_occurrence.second_occurrence(position, root))
    try:
        _, nodes = reference.root(board, depth, set())
    finally:
        reference.drawn_by_rule = D119
    return nodes, reference.DEEPEST[0]


def main():
    assert chess.__version__ == "1.11.2", chess.__version__
    failed = False
    for line in (HERE / "cases.tsv").read_text().splitlines():
        if line.startswith("#"):
            continue
        name, fen, earlier, depth, variations, deepest = line.split("\t")[:6]
        listed = sum(1 for row in (HERE / "variations" / f"{name}.tsv").read_text().splitlines()
                     if not row.startswith("#"))
        nodes, reached = count(fen, earlier, int(depth))
        same = (nodes, reached, listed) == (int(variations), int(deepest), int(variations))
        failed = failed or not same
        print(f"{'same' if same else 'DIFFERS'}\t{name}\treference {nodes} nodes, deepest ply"
              f" {reached}; cases.tsv {variations} and {deepest}; listed {listed}")
    if failed:
        raise SystemExit("the reference and cases.tsv differ")


if __name__ == "__main__":
    main()

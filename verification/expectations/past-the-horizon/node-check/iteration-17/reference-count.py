"""Count the successor variations with the reference staged before.

Written on 2026-12-17 for fisher-d4k.1.2 by the author of derive.py. The
count and the deepest ply come from ../cross-check.py, which asks
../../../searchmoves/reference.py under D119 and D121. The only change is the
group of moves that reference plays past the horizon out of check: a capture
whose value by ../../../static-exchange-evaluation/exchange.py is below 0 is
no longer in it (D198). Nothing of fisher runs.

    uv run --no-project --with chess==1.11.2 python -I -B verification/expectations/past-the-horizon/node-check/iteration-17/reference-count.py
"""

import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


above = module("above", HERE.parent / "cross-check.py")
exchange = module("exchange", HERE.parents[2] / "static-exchange-evaluation/exchange.py")
RETAINED = above.reference.in_capture_group


def in_the_group(board, move):
    return RETAINED(board, move) and not (
        board.is_capture(move) and exchange.value(board, move) < 0)


def main():
    above.reference.in_capture_group = in_the_group
    failed = False
    for line in (HERE / "cases.tsv").read_text().splitlines():
        if line.startswith("#"):
            continue
        name, fen, earlier, depth, variations, deepest = line.split("\t")[:6]
        counted = above.count(fen, earlier, int(depth))
        same = counted == (int(variations), int(deepest))
        failed = failed or not same
        print(f"{'same' if same else 'DIFFERS'}\t{name}\treference {counted[0]} nodes, deepest"
              f" ply {counted[1]}; cases.tsv {variations} and {deepest}")
    if failed:
        raise SystemExit("the reference and cases.tsv differ")


if __name__ == "__main__":
    main()

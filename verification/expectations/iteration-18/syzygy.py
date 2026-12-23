"""Reads the endgames that tables prove with a second prober, and compares.

    python3 -I -B syzygy.py <shakmaty-probe> <tables>    # writes syzygy.txt

<shakmaty-probe> is ../syzygy/shakmaty-probe built as it stands (shakmaty
0.30.3, shakmaty-syzygy 0.28.1). <tables> is the directory derive.py takes.
derive.py read the same tables with python-chess 1.11.2. Both answer for the
side to move of the position they are given, so the result of a root move is
the answer for the position after it with its sign changed. The DTZ of a move
is that of the position after it, with its sign changed.
"""

from pathlib import Path
import subprocess
import sys

import chess

HERE = Path(__file__).resolve().parent
RESULTS = {"2": "win", "1": "cursed-win", "0": "draw", "-1": "blessed-loss", "-2": "loss"}


def rows(name):
    lines = [line for line in (HERE / name).read_text().splitlines() if not line.startswith("#")]
    header = lines[0].split("\t")
    return [dict(zip(header, line.split("\t"))) for line in lines[1:]]


def main():
    roots = {row["id"]: row for row in rows("endgames.tsv") if row["proof"] == "tables"}
    asked = []  # (what, FEN, whether the sign changes, staged result, staged DTZ)
    for name, row in roots.items():
        asked.append((f"{name} root", row["fen"], False, row["root-result"], None))
        asked.append((f"{name} reached, must move", row["reached"], False, row["must-move"], None))
        fields = row["reached"].split()
        fields[1] = "b" if fields[1] == "w" else "w"
        asked.append((f"{name} reached, not moving", " ".join(fields), True, row["not-moving"], None))
    for row in rows("endgame-moves.tsv"):
        if row["id"] in roots:
            board = chess.Board(roots[row["id"]]["fen"])
            board.push_uci(row["move"])
            asked.append((f"{row['id']} {row['move']}", board.fen(), True, row["result"], row["dtz"]))
    fens = "".join(fen + "\n" for _, fen, _, _, _ in asked)
    tables = [str(HERE.parents[1] / "fixtures" / "syzygy"), sys.argv[2]]
    answers = subprocess.run([sys.argv[1], *tables], input=fens, stdout=subprocess.PIPE, text=True, check=True).stdout.splitlines()
    if len(answers) != len(asked):
        raise SystemExit(f"{len(answers)} answers to {len(asked)} positions")
    out, wrong = ["# shakmaty-syzygy 0.28.1 through ../syzygy/shakmaty-probe. Taken on 2026-12-23.", "asked\tfen\twdl\tdtz\tverdict"], 0
    for (what, fen, changes, result, staged_dtz), line in zip(asked, answers):
        said, wdl, dtz = line.split("\t")
        sign = -1 if changes else 1
        agrees = said == fen and RESULTS[str(sign * int(wdl))] == result and staged_dtz in (None, str(sign * int(dtz)))
        wrong += not agrees
        out.append("\t".join((what, fen, wdl, dtz, "agrees" if agrees else "DIFFERS")))
    out.append(f"# {len(asked)} answers, {wrong} differ")
    (HERE / "syzygy.txt").write_text("\n".join(out) + "\n")
    print(out[-1])
    raise SystemExit(1 if wrong else 0)


if __name__ == "__main__":
    main()

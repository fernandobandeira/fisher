"""Ask Stockfish 19 the same questions, as a second witness. Written for
fisher-wrmg.1 on 2026-12-25. It supplies no staged value.

    python3 -I stockfish.py /path/to/stockfish > stockfish.txt

1. Every root move of the eight roots in derive.py, searched alone to depth 26
   after the whole game, with an empty table. A mate shorter than the staged
   one, one within 9 plies where none is staged, or no mate where one is staged
   is a difference. A longer mate than the staged one is only reported: a
   selective search need not find the shortest, and derive.py settles it.
2. Its position key after every ply of every history. Two plies since the last
   reset must share a key exactly where histories.tsv says so. The key mixes in
   a halfmove clock of 14 or more, so a FEN is sent with a clock of 0.
"""

import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import derive  # noqa: E402
import histories as cases  # noqa: E402

DEPTH = 26


class Engine:
    def __init__(self, path):
        self.process = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.name = next(line for line in self.ask("uci", "uciok") if line.startswith("id name"))[8:]

    def ask(self, command, end):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()
        lines = []
        while not lines or not lines[-1].startswith(end):
            line = self.process.stdout.readline()
            if not line:
                sys.exit(f"Stockfish stopped after {command!r}: {lines}")
            lines.append(line.rstrip("\n"))
        return lines

    def score(self, fen, moves, move):
        self.ask("ucinewgame\nisready", "readyok")
        lines = self.ask(f"position fen {fen} moves {moves}\ngo depth {DEPTH} searchmoves {move}", "bestmove")
        words = [line for line in lines if " score " in line and "bound" not in line][-1].split()
        at = words.index("score")
        return words[at + 1], int(words[at + 2])

    def key(self, fen, moves):
        lines = self.ask(f"position fen {fen}{' moves ' + moves if moves else ''}\nd\nisready", "readyok")
        return next(line for line in lines if line.startswith("Key:"))


def main(path):
    engine, wrong = Engine(path), 0
    print(f"# Taken for fisher-wrmg.1 on 2026-12-25 by stockfish.py from {engine.name}, tag sf_19,")
    print("# edb0d9db6731067ec50ce619ff372b463bc4dd5d (https://github.com/official-stockfish/Stockfish/tree/sf_19).")
    print(f"# Depth {DEPTH}, one thread, table cleared before each move. A witness only: it supplies no staged value.")
    for name, moves, _ in derive.ROOTS + derive.EARLIER:
        table = derive.distances(derive.FEN, moves)
        same = none = longer = 0
        for move, staged in table.items():
            kind, value = engine.score(derive.FEN, moves, move)
            plies = (2 * value - 1 if value > 0 else -2 * value) if kind == "mate" else None
            if isinstance(staged, int) and plies is not None and (staged > 0) == (value > 0) and plies > abs(staged):
                good = True
                longer += 1
                print(f"{name}\t{move}\tmate {value}\tlonger than the staged mate {derive.uci(staged)}")
            elif plies is not None and plies <= derive.BOUND:
                good = isinstance(staged, int) and derive.uci(staged) == value
                same += good
            else:
                good = not isinstance(staged, int)
                none += good
            wrong += not good
            if not good or (name, move) in {("black", "a2b1"), ("white", "d3d2"), ("third", "d1e2"), ("third", "g1f1"),
                                            ("third", "a5a3"), ("third", "a5d8"), ("after-defence", "d2d3"), ("after-defence-short", "d2d3"), ("after-third-defence", "e2d3")}:
                print(f"{name}\t{move}\t{kind} {value}\t{'agrees' if good else 'DIFFERS from ' + str(staged)}")
        print(f"{name}\tall {len(table)} moves\t{same} with the staged mate, {longer} longer, {none} with none within {derive.BOUND} plies")
    for row in cases.HISTORIES:
        fields = row["fen"].split()
        fen, line = " ".join([*fields[:4], "0", fields[5]]), (row["game"] + " " + row["path"]).split()
        boards = derive.positions(row)
        places = {}
        for ply in range(derive.repeats(boards)[1], len(boards)):
            places.setdefault(engine.key(fen, " ".join(line[:ply])), []).append(ply)
        found = ",".join("=".join(map(str, plies)) for plies in places.values() if len(plies) > 1) or "-"
        good = found == row["pairs"]
        wrong += not good
        print(f"history\t{row['name']}\t{found}\t{'agrees' if good else 'DIFFERS from ' + row['pairs']}")
    engine.process.stdin.write("quit\n")
    engine.process.stdin.flush()
    print(f"# {wrong} differences")
    sys.exit(bool(wrong))


main(sys.argv[1])

"""Asks Stockfish 19 what it can witness of these files, and compares.

    python3 -I -B stockfish.py <stockfish binary>    # writes stockfish.txt

One thread, 64 MB, a fresh `ucinewgame` for each question. Stockfish reads the
rules and proves mates. It evaluates and searches differently, so it is no
witness for a centipawn score, a node count or a null-move cutoff.

- eligibility.tsv: the checkers it prints for the position, and the legal moves
  its perft 1 counts.
- mate-moves.tsv, and the Morphy rows of endgame-moves.tsv: a depth 18 search
  held to one root move. A mate must have the staged distance. Where the row
  says none, the search must report no mate that short.
- mates.tsv: the same search of the position after a null move, where the row
  names a mate there.
"""

from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
DEPTH = 18


def rows(name):
    lines = [line for line in (HERE / name).read_text().splitlines() if not line.startswith("#")]
    header = lines[0].split("\t")
    return [dict(zip(header, line.split("\t"))) for line in lines[1:]]


class Engine:
    def __init__(self, binary):
        self.process = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.name = next(line for line in self.ask("uci", "uciok") if line.startswith("id name"))
        self.send("setoption name Threads value 1")
        self.send("setoption name Hash value 64")

    def send(self, text):
        self.process.stdin.write(text + "\n")
        self.process.stdin.flush()

    def ask(self, text, until):
        self.send(text)
        lines = []
        while not lines or not lines[-1].startswith(until):
            lines.append(self.process.stdout.readline().rstrip("\n"))
        return lines

    def score(self, fen, move=None):
        self.send("ucinewgame")
        self.send(f"position fen {fen}")
        lines = self.ask(f"go depth {DEPTH}" + (f" searchmoves {move}" if move else ""), "bestmove")
        words = [line for line in lines if " score " in line][-1].split()
        at = words.index("score")
        return " ".join(words[at + 1 : at + 3])


def main():
    engine, wrong, out = Engine(sys.argv[1]), 0, []
    out.append(f"# {engine.name}; Threads 1, Hash 64, depth {DEPTH}. Taken on 2026-12-23.")

    def told(kind, name, asked, staged, found, agrees):
        nonlocal wrong
        wrong += not agrees
        out.append("\t".join((kind, name, asked, staged, found, "agrees" if agrees else "DIFFERS")))

    out.append("kind\tid\tasked\tstaged\tstockfish\tverdict")
    for row in rows("eligibility.tsv"):
        engine.send(f"position fen {row['fen']}")
        checkers = next(line for line in engine.ask("d", "Checkers:") if line.startswith("Checkers:")).split()[1:]
        moves = engine.ask("go perft 1", "Nodes searched")[-1].split()[-1]
        staged = f"check {row['in-check']}, {row['legal-moves']} moves"
        found = f"check {'yes' if checkers else 'no'}, {moves} moves"
        told("eligibility", row["id"], "checkers and perft 1", staged, found, staged == found)
    fens = {row["id"]: row["fen"] for row in rows("mates.tsv") + rows("endgames.tsv")}
    asked = [(row["id"], row["move"], row["report"], 3) for row in rows("mate-moves.tsv")]
    asked += [
        (row["id"], row["move"], "mate 2" if row["result"] == "mates in 3" else "none", 2)
        for row in rows("endgame-moves.tsv") if row["id"].startswith("morphy")
    ]
    for name, move, staged, most in asked:
        found = engine.score(fens[name], move)
        kind, value = found.split()
        # "none" covers `most` moves for the mating side and one fewer for the
        # side that is mated: 5 plies and 4, or 3 and 2.
        short = kind == "mate" and -most < int(value) <= most
        told("move", name, move, staged, found, found == staged if staged != "none" else not short)
    for row in rows("mates.tsv"):
        if row["null-move-would-claim"] != "-":
            found = engine.score(row["after-null-move"])
            told("after a null move", row["id"], row["after-null-move"], "mate -1", found, found == "mate -1")
    engine.send("quit")
    out.append(f"# {len(out) - 2} answers, {wrong} differ")
    (HERE / "stockfish.txt").write_text("\n".join(out) + "\n")
    print(out[0], out[-1], sep="\n")
    raise SystemExit(1 if wrong else 0)


if __name__ == "__main__":
    main()

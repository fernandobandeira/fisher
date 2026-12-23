"""Asks Stockfish 19 what it can witness of these files, and compares.

    python3 -I -B stockfish.py <stockfish binary>    # writes stockfish.txt

One thread, 64 MB, a fresh `ucinewgame` for each question. Stockfish reads the
rules and proves mates. It evaluates and searches differently, so it is no
witness for a centipawn score, a node count or a null-move cutoff.

- eligibility.tsv: the checkers it prints for the position, and the legal moves
  its perft 1 counts.
- mate-moves.tsv, and the Morphy rows of endgame-moves.tsv: a search held to
  one root move. Where the row has a mate, `go mate` with its distance, to depth
  40 at most, must report that mate. At a fixed depth Stockfish may stop at a
  longer one. Where the row says none, a depth 18 search must report no mate that
  short. A search that reports
  none is no proof that there is none: the exhaustive walk of derive.py is.
- mate-commands.tsv: the stopping rule alone. At MultiPV 3 a `go mate 1 depth 3`
  of mated-below-the-first-place, whose third place is a mate in reach, must
  still finish depth 3.
- mates.tsv: the same search of the position after a null move, where the row
  names a mate there.
"""

from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
DEPTH = 18
FAR = 40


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

    def score(self, fen, move=None, mate=None):
        self.send("ucinewgame")
        self.send(f"position fen {fen}")
        lines = self.ask((f"go mate {mate} depth {FAR}" if mate else f"go depth {DEPTH}") + (f" searchmoves {move}" if move else ""), "bestmove")
        words = [line for line in lines if " score " in line][-1].split()
        at = words.index("score")
        return " ".join(words[at + 1 : at + 3])


def main():
    engine, wrong, out = Engine(sys.argv[1]), 0, []
    out.append(f"# {engine.name}; Threads 1, Hash 64, depth {DEPTH}, or go mate to depth {FAR}. Taken on 2026-12-23.")

    def told(kind, name, asked, staged, found, agrees):
        nonlocal wrong
        wrong += not agrees
        out.append("\t".join((kind, name, asked, staged, found, "agrees" if agrees else "DIFFERS")))

    out.append("kind\tid\tasked\tstaged\tstockfish\tverdict")
    for row in rows("eligibility.tsv"):
        engine.send(f"position fen {row['fen']}")
        checkers = next(line for line in engine.ask("d", "Checkers:") if line.startswith("Checkers:")).split()[1:]
        moves = engine.ask("go perft 1", "Nodes searched")[-1].split()[-1]
        staged = f"check {row['in-check']}, {row['legal-moves']} moves, terminal {row['terminal']}"
        terminal = "no" if moves != "0" else "checkmate" if checkers else "stalemate"
        found = f"check {'yes' if checkers else 'no'}, {moves} moves, terminal {terminal}"
        told("eligibility", row["id"], "checkers and perft 1", staged, found, staged == found)
    fens = {row["id"]: row["fen"] for row in rows("mates.tsv") + rows("endgames.tsv")}
    asked = [(row["id"], row["move"], row["report"], int(row["plies-looked-at"])) for row in rows("mate-moves.tsv")]
    asked += [
        (row["id"], row["move"], "mate 2" if row["result"] == "mates in 3" else "none", 3)
        for row in rows("endgame-moves.tsv") if row["id"].startswith("morphy")
    ]
    for name, move, staged, most in asked:
        found = engine.score(fens[name], move, None if staged == "none" else abs(int(staged.split()[1])))
        kind, value = found.split()
        # "none" covers mates given and suffered at most `most` plies away.
        short = kind == "mate" and (2 * int(value) - 1 if int(value) > 0 else -2 * int(value)) <= most
        told("move", name, move, staged, found, found == staged if staged != "none" else not short)
    for row in rows("mates.tsv"):
        if row["null-move-would-claim"] != "-":
            found = engine.score(row["after-null-move"])
            told("after a null move", row["id"], row["after-null-move"], "mate -1", found, found == "mate -1")
    for row in rows("mate-commands.tsv"):
        if row["id"].startswith("mated-below") and row["command"] == "go mate 1 depth 3" and row["multipv"] == "3":
            engine.send("ucinewgame")
            engine.send("setoption name MultiPV value 3")
            engine.send(f"position fen {fens[row['id']]}")
            lines = [line.split() for line in engine.ask(row["command"], "bestmove") if " multipv " in line]
            engine.send("setoption name MultiPV value 1")
            lower = min(int(line[2]) for line in lines if line[line.index("multipv") + 1] == "3" and " mate -1 " in " ".join(line))
            found = f"mate -1 at place 3 from depth {lower}, last depth {lines[-1][2]}"
            staged = f"mate -1 at place 3 from depth {row['any-place-would-stop-at']}, last depth {row['last-depth']}"
            told("go mate", row["id"], row["command"] + ", MultiPV 3", staged, found, lines[-1][2] == row["last-depth"] and lower < int(lines[-1][2]))
    engine.send("quit")
    out.append(f"# {len(out) - 2} answers, {wrong} differ")
    (HERE / "stockfish.txt").write_text("\n".join(out) + "\n")
    print(out[0], out[-1], sep="\n")
    raise SystemExit(1 if wrong else 0)


if __name__ == "__main__":
    main()

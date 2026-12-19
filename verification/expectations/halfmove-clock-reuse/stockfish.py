"""The separate reference for the staged scores that the rules decide.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv. It asks Stockfish 19 (one thread, 64 MB, MultiPV set to the
number of listed moves, depth 18, a fresh `ucinewgame` per root) for the
listed root moves of each root below and prints its final lines.

    python3 -I stockfish.py <stockfish binary> > stockfish.txt

Stockfish searches far deeper than depth 2 and evaluates differently, so it
witnesses only what the rules decide: a mate distance, and a draw by the
fifty-move rule, by insufficient material or by the tables. It is no witness
for a depth-2 centipawn score, or for an order the rules do not decide: the
D73 order among equal mates, witness 2's order (a matching preference, not a
rule), witness 3's order (which it reverses), or witness 4's (both 0 to it).
"""

import subprocess
import sys
from pathlib import Path

SYZYGY = str(Path(__file__).resolve().parents[2] / "fixtures" / "syzygy")
ROOTS = [
    ("q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - 95 1", "a5a4 d8d5", False),
    ("q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - 96 1", "a5a4 d8d5", False),
    ("q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - 97 1", "a5a4 d8d5", False),
    ("q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - 98 1", "a5a4 d8d5 d8e8", False),
    ("q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - 99 1", "a5a4 d8d5", False),
    ("3K4/1k6/8/8/2B2r2/8/8/8 b - - 0 1", "f4f3 f4h4", False),
    ("1K6/8/1k6/3r4/8/2B5/8/8 b - - 0 1", "b6b5 d5b5", False),
    ("8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1", "g4g3 a2a3", True),
]


def main():
    binary = sys.argv[1]
    proc = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def send(t):
        proc.stdin.write(t + "\n")
        proc.stdin.flush()

    def until(prefix):
        out = []
        while True:
            line = proc.stdout.readline().rstrip("\n")
            out.append(line)
            if line.startswith(prefix):
                return out

    send("uci")
    name = [l for l in until("uciok") if l.startswith("id name")][0]
    print(f"# {name}; Threads 1, Hash 64, depth 18. Taken on 2026-12-19.")
    send("setoption name Threads value 1")
    send("setoption name Hash value 64")
    for fen, moves, tables in ROOTS:
        n = len(moves.split())
        send(f"setoption name MultiPV value {n}")
        send(f"setoption name SyzygyPath value {SYZYGY if tables else '<empty>'}")
        send("ucinewgame")
        send("isready")
        until("readyok")
        send(f"position fen {fen}")
        send(f"go depth 18 searchmoves {moves}")
        lines = until("bestmove")
        print(f"root {fen}; listed {moves}; tables {'verification/fixtures/syzygy' if tables else 'none'}")
        for line in lines:
            w = line.split()
            if line.startswith("info depth 18 ") and "multipv" in w:
                i = w.index("score")
                print(f"    multipv {w[w.index('multipv') + 1]}: {w[w.index('pv') + 1]} {w[i + 1]} {w[i + 2]}")
        print(f"    {lines[-1].split(' ponder')[0]}")
    send("quit")
    proc.wait(timeout=30)


if __name__ == "__main__":
    main()

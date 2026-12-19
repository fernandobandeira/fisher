"""Plays every case of cases.tsv in five forms against a fisher binary and
prints what it reported beside the staged values. Reproduction only: it is
registered with no check, and its output is never an expected value.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv.

    python3 -I reproduce.py <fisher binary> [case name...]

Forms, each a fresh process with the default Hash, waiting for bestmove after
every go:

- retained:   ucinewgame, seed position and go, root position and go
- retained-N: as retained, with MultiPV set to the number of listed moves
- cleared:    as retained, with ucinewgame between the two searches
- fresh:      ucinewgame, root position and go only
- fresh-N:    as fresh, with MultiPV set to the number of listed moves

A case with tables sets SyzygyPath to verification/fixtures/syzygy before the
first ucinewgame. Each row prints the bestmove and, at the last finished
depth, each variation's first move and score, in reported order, then
"agrees" or "DIFFERS" against cases.tsv (bestmove, and every reported move
with its score in the staged order).
"""

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def cases():
    rows = []
    lines = [l for l in (HERE / "cases.tsv").read_text().splitlines() if not l.startswith("#")]
    head = lines[0].split("\t")
    for line in lines[1:]:
        rows.append(dict(zip(head, line.split("\t"))))
    return rows


def run(binary, commands):
    """Sends the commands, waiting for bestmove after each go; returns the
    last search's final-depth variations and its bestmove."""
    proc = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, cwd=ROOT)

    def send(text):
        proc.stdin.write(text + "\n")
        proc.stdin.flush()

    def until(prefix):
        lines = []
        while True:
            line = proc.stdout.readline()
            if not line:
                raise SystemExit("fisher closed its output")
            line = line.rstrip("\n")
            lines.append(line)
            if line.startswith(prefix):
                return lines

    send("uci")
    until("uciok")
    result = None
    for command in commands:
        send(command)
        if command.startswith("go"):
            lines = until("bestmove")
            infos = [l.split() for l in lines if l.startswith("info depth") and " pv " in l]
            last = max(int(w[2]) for w in infos)
            final = {}
            for w in infos:
                if int(w[2]) == last:
                    place = int(w[w.index("multipv") + 1])
                    score = " ".join(w[w.index("score") + 1: w.index("score") + 3])
                    final[place] = (w[w.index("pv") + 1], score)
            result = ([final[k] for k in sorted(final)], lines[-1].split()[1])
        elif command.startswith(("setoption", "ucinewgame")):
            send("isready")
            until("readyok")
    send("quit")
    proc.wait(timeout=30)
    return result


def forms(case):
    n = len(case["root_go"].split()) - 4
    setup = []
    if case["syzygy"] != "-":
        setup.append(f"setoption name SyzygyPath value {case['syzygy']}")
    seed = [f"position fen {case['seed_fen']}", case["seed_go"]]
    root = [f"position fen {case['root_fen']}", case["root_go"]]
    multi = [f"setoption name MultiPV value {n}"]
    return {
        "retained": setup + ["ucinewgame"] + seed + root,
        f"retained-{n}": setup + multi + ["ucinewgame"] + seed + root,
        "cleared": setup + ["ucinewgame"] + seed + ["ucinewgame"] + root,
        "fresh": setup + ["ucinewgame"] + root,
        f"fresh-{n}": setup + multi + ["ucinewgame"] + root,
    }


def main():
    binary, names = sys.argv[1], set(sys.argv[2:])
    for case in cases():
        if names and case["name"] not in names:
            continue
        staged = [tuple(x.split(" ", 1)) for x in case["depth2_reported_order"].split(", ")]
        for form, commands in forms(case).items():
            variations, best = run(binary, commands)
            n = len(variations)
            ok = best == case["bestmove"] and variations == staged[:n]
            shown = ", ".join(f"{m} {s}" for m, s in variations)
            print(f"{case['name']}\t{form}\tbestmove {best}\t{shown}\t{'agrees' if ok else 'DIFFERS'}")


if __name__ == "__main__":
    main()

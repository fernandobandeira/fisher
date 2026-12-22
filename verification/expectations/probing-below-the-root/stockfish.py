"""Whether Stockfish 19 probes below random-3:320 for each list of root moves, read from its tbhits.

Written on 2026-12-22 for fisher-18i8.2. A cross-check of derive.py's decision, not its source. At a ranked
root Stockfish 19 adds one hit for each root move it may play (src/search.cpp line 2282), so any more are
probes below the root. All three searches use one directory: the WDL files of verification/fixtures/syzygy.

    python3 -I verification/expectations/probing-below-the-root/stockfish.py STOCKFISH
"""

from pathlib import Path
import subprocess
import sys
import tempfile

FIXTURE = Path(__file__).resolve().parents[2] / "fixtures" / "syzygy"
ROOT = "8/8/2p5/8/8/8/k7/4K3 b - - 0 1"
LISTS = (("all", 6), ("c6c5", 1), ("c6c5 a2b3", 2))


def search(engine, directory, listed):
    with subprocess.Popen([engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        moves = "" if listed == "all" else f" searchmoves {listed}"
        process.stdin.write(f"uci\nsetoption name SyzygyPath value {directory}\nucinewgame\n"
                            f"position fen {ROOT}\ngo depth 6{moves}\n")
        process.stdin.flush()
        said, hits = [], None
        for line in process.stdout:
            said.append(line.strip())
            if " tbhits " in line:
                hits = int(line.split(" tbhits ")[1].split()[0])
            if line.startswith("bestmove"):
                break
        process.stdin.write("quit\n")
    for text in ("id name Stockfish 19", "Found 35 WDL and 0 DTZ tablebase files (up to 4-man)."):
        if not any(text in line for line in said):
            raise SystemExit(f"{listed}: Stockfish did not say {text!r}")
    return hits


def main():
    with tempfile.TemporaryDirectory() as directory:
        for path in FIXTURE.glob("*.rtbw"):
            (Path(directory) / path.name).symlink_to(path)
        rows = [(listed, search(sys.argv[1], directory, listed), count) for listed, count in LISTS]
    print("# Stockfish 19 on 2026-12-22, by stockfish.py: go depth 6 from random-3:320 with the WDL files of\n"
          "# verification/fixtures/syzygy alone, one fresh process for each list. Root moves the search may play,\n"
          "# tbhits, root moves ranked. More hits than ranked moves means probing below the root.")
    for row in rows:
        print(*row, sep="\t")


main()

"""Replays inputs given as JSON strings: each reader, the fisher binary, fresh Stockfish."""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import readers  # noqa: E402
from minimize import reader  # noqa: E402


def binary_transcript(line):
    data = f"{line}\nisready\nquit\n".encode()
    p = subprocess.run([readers.FISHER_BIN], input=data, capture_output=True, timeout=20)
    return p.stdout.decode("utf-8", "replace").rstrip("\n"), p.returncode


def main():
    for arg in sys.argv[1:]:
        line = json.loads(arg)
        print("=" * 70)
        print("input (JSON):", json.dumps(line, ensure_ascii=True))
        for name in ("fisher", "runner", "checker"):
            print(f"  {name:8}", reader(name, line))
        out, code = binary_transcript(line)
        print("  binary   ", out.replace("\n", " | "), f"[exit {code}]")
        outcome, raw, status = readers.stockfish_fresh(line)
        lines = [l for l in raw.splitlines() if l.startswith(("Fen:", "info string", "Checkers:", "Unknown"))]
        print("  stockfish", outcome, f"[exit {status}]")
        for l in lines:
            print("            ", l)


if __name__ == "__main__":
    main()

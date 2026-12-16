#!/usr/bin/env python3
"""Select the D139 tactical puzzles from the Lichess puzzle export.

Run with the pinned python-chess from strength/tools/series-requirements.txt:

    python3 -I verification/expectations/tactical-puzzles/tactical-puzzles.py \
        lichess_db_puzzle.csv.zst 2026-11-11 2026-12-01 \
        > verification/expectations/tactical-puzzles/tactical-puzzles.tsv
"""

import argparse
import csv
from hashlib import sha256
import io
from pathlib import Path
import subprocess
import sys

PUZZLES = 1000
MATE_THEMES = frozenset({"mate", "mateIn1", "mateIn2", "mateIn3", "mateIn4", "mateIn5"})
CHESS_VERSION = "1.11.2"
EXPORT = "https://database.lichess.org/lichess_db_puzzle.csv.zst"


def digest(path):
    hasher = sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            hasher.update(block)
    return hasher.hexdigest()


def stage(chess, record):
    """Return the six-field FEN after the first published move and the second move."""
    moves = record["Moves"].split()
    if len(moves) < 2:
        raise ValueError(f"{record['PuzzleId']}: fewer than two published moves")
    position = chess.Board(record["FEN"])
    first, second = (chess.Move.from_uci(move) for move in moves[:2])
    if first not in position.legal_moves:
        raise ValueError(f"{record['PuzzleId']}: the first published move {first} is not legal")
    position.push(first)
    if second not in position.legal_moves:
        raise ValueError(f"{record['PuzzleId']}: the second published move {second} is not legal")
    return position.fen(en_passant="fen"), second.uci()


def select(chess, rows):
    selected = []
    for record in rows:
        if MATE_THEMES.isdisjoint(record["Themes"].split()):
            selected.append((record["PuzzleId"], *stage(chess, record)))
            if len(selected) == PUZZLES:
                return selected
    raise ValueError(f"the export holds only {len(selected)} puzzles without a mate theme")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("export", type=Path, help="the downloaded lichess_db_puzzle.csv.zst")
    parser.add_argument("updated", help="the update date the source page gives, YYYY-MM-DD")
    parser.add_argument("taken", help="the date the export was downloaded, YYYY-MM-DD")
    args = parser.parse_args()

    try:
        import chess
    except ImportError:
        sys.exit("Install python-chess as described in strength/README.md")
    if chess.__version__ != CHESS_VERSION:
        sys.exit(f"expected python-chess {CHESS_VERSION}, found {chess.__version__}")

    export_digest = digest(args.export)
    with subprocess.Popen(["zstd", "-dc", "--", args.export], stdout=subprocess.PIPE) as process:
        rows = csv.DictReader(io.TextIOWrapper(process.stdout, encoding="utf-8", newline=""))
        try:
            selected = select(chess, rows)
        finally:
            process.kill()

    # Keep the original generator path in the bytes hashed by the strength record.
    lines = [
        "# Source: https://database.lichess.org/#puzzles (CC0)",
        f"# Export: {EXPORT}",
        f"# Updated according to the source page: {args.updated}",
        f"# Taken: {args.taken}",
        f"# Export SHA-256: {export_digest}",
        f"# Selection (D139): the first {PUZZLES:,} puzzles in file order whose Themes include none of",
        "# mate, mateIn1, mateIn2, mateIn3, mateIn4 and mateIn5. There is no other filter.",
        f"# Made by: expectations/tactical-puzzles.py with python-chess {CHESS_VERSION}",
        "# The FEN is the position after the first published move, which the opponent plays.",
        "# Fields: puzzle ID, six-field FEN, published second move as a UCI move, separated by tabs",
    ]
    lines.extend("\t".join(row) for row in selected)
    sys.stdout.buffer.write(("\n".join(lines) + "\n").encode("ascii"))


if __name__ == "__main__":
    main()

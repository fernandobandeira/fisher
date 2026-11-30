"""Play an engine against itself from won table roots, and judge each game.

Written by fisher-wkh.4 on 2026-11-30 for fisher-wkh.6, by an author who
implements none of fisher-wkh.5 or fisher-wkh.6 (fisher-r6y D134). It is the
check of fisher-wkh's claim "From a won table position, fisher wins before
the fifty-move rule ends the game". python-chess 1.11.2 judges every game.

Usage, from the repository root:

    python3 -I expectations/syzygy/search/self-play.py ENGINE PATH LIMIT [ROOTS]

- ENGINE: the engine binary, run with the repository root as its working
  directory.
- PATH: the SyzygyPath value, as fisher reads it: test-data/syzygy for the
  committed set, or test-data/syzygy:DIRECTORY with the directory
  scripts/fetch-syzygy fills.
- LIMIT: depth=N or nodes=N, the fixed limit of every go.
- ROOTS: committed (the roots whose tables test-data/syzygy holds) or all
  (the default). With all, PATH must reach the 5-piece set.

The roots are the rows of won-roots.tsv: the side to move wins, and wins
under the fifty-move rule. One engine process plays both colors of every
game, with ucinewgame between games. Before the first game the engine must
answer SyzygyPath with Stockfish's "info string Found ..." line (D130), so an
engine that did not load the tables fails at once instead of playing without
them.

A game passes when the color that wins, the side to move at the root,
checkmates. It
fails, and the game stops, at the first of:

- a position where the other color is to move and can claim a draw under
  the fifty-move rule or by repetition (python-chess can_claim_draw, FIDE
  Laws articles 9.2 and 9.3, which count a claim on the move about to be
  made). The color that wins never claims;
- a stalemate, insufficient material, or the color that wins
  checkmated;
- an illegal or missing bestmove, or the engine ending;
- 500 plies, far beyond any staged DTZ.

It prints one line per game and a summary, and exits with status 1 if any
game fails.
"""

from pathlib import Path
import subprocess
import sys

import chess

HERE = Path(__file__).resolve().parent
MAX_PLIES = 500


class Engine:
    def __init__(self, binary):
        self.process = subprocess.Popen(
            [binary],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )

    def send(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def read_until(self, prefix):
        """Every line up to and including the first that starts with prefix."""
        lines = []
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise EOFError(f"the engine ended before {prefix!r}; read {lines[-3:]}")
            line = line.rstrip("\r\n")
            lines.append(line)
            if line.startswith(prefix):
                return lines

    def quit(self):
        try:
            self.send("quit")
        except BrokenPipeError:
            pass
        self.process.wait(timeout=30)


def read_roots(which):
    lines = [l.rstrip("\n").split("\t") for l in (HERE / "won-roots.tsv").open()
             if l.strip() and not l.startswith("#")]
    head, rows = lines[0], lines[1:]
    roots = [dict(zip(head, row)) for row in rows]
    if which == "committed":
        roots = [r for r in roots if r["tables"] == "committed"]
    return roots


def play(engine, root, limit):
    """Plays one game. Returns (passed, reason, plies, moves)."""
    board = chess.Board(root["fen"])
    winner = board.turn
    engine.send("ucinewgame")
    moves = []
    while True:
        if board.is_checkmate():
            if board.turn != winner:
                return True, "checkmate", len(moves), moves
            return False, "the color that wins was checkmated", len(moves), moves
        if board.turn != winner and board.can_claim_draw():
            rule = "fifty-move rule" if board.can_claim_fifty_moves() else "repetition"
            return False, f"the other color can claim a draw ({rule})", len(moves), moves
        if board.is_stalemate():
            return False, "stalemate", len(moves), moves
        if board.is_insufficient_material():
            return False, "insufficient material", len(moves), moves
        if len(moves) >= MAX_PLIES:
            return False, f"no checkmate in {MAX_PLIES} plies", len(moves), moves
        position = f"position fen {root['fen']}"
        if moves:
            position += " moves " + " ".join(moves)
        engine.send(position)
        engine.send(f"go {limit}")
        try:
            reply = engine.read_until("bestmove")[-1].split()
        except EOFError as error:
            return False, str(error), len(moves), moves
        text = reply[1] if len(reply) > 1 else ""
        try:
            move = chess.Move.from_uci(text)
        except ValueError:
            move = None
        if move is None or move not in board.legal_moves:
            return False, f"illegal bestmove {text!r}", len(moves), moves
        board.push(move)
        moves.append(text)


def main():
    if len(sys.argv) not in (4, 5):
        raise SystemExit(__doc__)
    binary, path, limit = sys.argv[1:4]
    which = sys.argv[4] if len(sys.argv) == 5 else "all"
    kind, _, value = limit.partition("=")
    if kind not in ("depth", "nodes") or not value.isdigit() or which not in ("committed", "all"):
        raise SystemExit(__doc__)
    limit = f"{kind} {value}"
    roots = read_roots(which)
    engine = Engine(binary)
    engine.send("uci")
    engine.read_until("uciok")
    engine.send(f"setoption name SyzygyPath value {path}")
    engine.send("isready")
    lines = engine.read_until("readyok")
    found = [l for l in lines if l.startswith("info string Found ")]
    if not found:
        engine.quit()
        raise SystemExit(f"the engine wrote no Found line for SyzygyPath {path}; read {lines}")
    print(found[-1])
    print(f"python-chess {chess.__version__}; go {limit}; {len(roots)} roots ({which})")
    failed = 0
    for root in roots:
        passed, reason, plies, moves = play(engine, root, limit)
        failed += not passed
        verdict = "pass" if passed else "FAIL"
        print(f"{verdict}\t{root['id']}\t{root['fen']}\tdtz {root['dtz']}\t{plies} plies\t{reason}")
        if not passed:
            print(f"\tmoves {' '.join(moves)}")
        sys.stdout.flush()
    engine.quit()
    print(f"{len(roots) - failed} of {len(roots)} games won")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

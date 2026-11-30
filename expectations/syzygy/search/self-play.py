"""Play an engine against itself from won table roots, and judge each game.

Written by fisher-wkh.4 on 2026-11-30 for fisher-wkh.6, by an author who
implements none of fisher-wkh.5 or fisher-wkh.6 (fisher-r6y D134). It is the
check of fisher-wkh's claim "From a won table position, fisher wins before
the fifty-move rule ends the game". python-chess 1.11.2 judges every game.

Usage, from the repository root:

    python3 -I expectations/syzygy/search/self-play.py ENGINE PATH LIMIT [ROOTS] [MODE]

- ENGINE: the engine binary, run with the repository root as its working
  directory.
- PATH: the SyzygyPath value, as fisher reads it: test-data/syzygy for the
  committed set, or test-data/syzygy:DIRECTORY with the directory
  scripts/fetch-syzygy fills.
- LIMIT: depth=N or nodes=N, the fixed limit of every go.
- ROOTS: committed (the roots whose tables test-data/syzygy holds) or all
  (the default). With all, PATH must reach the 5-piece set.
- MODE: tables (the default), the check; or control, the negative control
  with no table loaded, which shows the judge failing games.

The roots are the rows of won-roots.tsv: the side to move wins, and wins
under the fifty-move rule. One engine process plays both colors of every
game, with ucinewgame between games.

Before the first game the engine must answer SyzygyPath with Stockfish's
"info string Found <n> WDL and <m> DTZ tablebase files (up to <k>-man)."
(D130). In tables mode, n and m must each be at least the number of tables
of the complete set up to the largest root played (5 for 3 pieces, 35 for 4,
145 for 5) and k at least its pieces, and python-chess must find each root's
WDL and DTZ in PATH; otherwise nothing is played and the exit status is 1. So
an engine that loaded no table, or too few, fails at once instead of playing
without them. In control mode the line must say 0 WDL and 0 DTZ, and the run
succeeds when at least one game fails.

Every reply the script waits for has a deadline of HANG_TIMEOUT seconds, a
hang timeout and not an expected duration (CODING_STANDARDS.md, Flaky
tests): an engine that stays alive but stops replying fails the run, and the
message names the root and the ply.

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

It prints one line per game and a summary. In tables mode it exits with
status 1 if any game fails; in control mode, if none does.
"""

from pathlib import Path
import queue
import re
import subprocess
import sys
import threading

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
MAX_PLIES = 500
# The hang timeout of every reply, in seconds. A reply to go at the fixed
# limits this script is run with takes well under a second.
HANG_TIMEOUT = 120
# The number of tables (WDL files, and as many DTZ files) of the complete set
# up to each number of pieces.
COMPLETE_SET = {3: 5, 4: 35, 5: 145}
FOUND = re.compile(
    r"info string Found (\d+) WDL and (\d+) DTZ tablebase files \(up to (\d+)-man\)\.$"
)


class Hang(Exception):
    """The engine is alive but wrote no reply within HANG_TIMEOUT."""


class Engine:
    def __init__(self, binary, timeout=HANG_TIMEOUT):
        self.process = subprocess.Popen(
            [binary],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        self.timeout = timeout
        # A thread reads the engine's output, so that a wait for a line can
        # end at the deadline: readline() alone never returns from an engine
        # that stays alive and silent.
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.process.stdout:
            self.lines.put(line.rstrip("\r\n"))
        self.lines.put(None)

    def send(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def read_until(self, prefix, where):
        """Every line up to and including the first that starts with prefix.
        Raises EOFError if the engine ends first, and Hang if no line comes
        within the timeout; `where` names the wait in the message."""
        lines = []
        while True:
            try:
                line = self.lines.get(timeout=self.timeout)
            except queue.Empty:
                raise Hang(f"no reply within {self.timeout} s waiting for {prefix!r} {where}; "
                           f"read {lines[-3:]}") from None
            if line is None:
                raise EOFError(f"the engine ended before {prefix!r} {where}; read {lines[-3:]}")
            lines.append(line)
            if line.startswith(prefix):
                return lines

    def quit(self):
        try:
            self.send("quit")
        except BrokenPipeError:
            pass
        try:
            self.process.wait(timeout=self.timeout)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()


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
        where = f"at ply {len(moves)} of {root['id']}"
        try:
            reply = engine.read_until("bestmove", where)[-1].split()
        except (EOFError, Hang) as error:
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


def check_found(lines, path, roots, mode):
    """The Found line the engine wrote for SyzygyPath, checked as MODE asks.
    Returns the line, or raises SystemExit saying why nothing is played."""
    found = [l for l in lines if l.startswith("info string Found ")]
    if not found:
        raise SystemExit(f"the engine wrote no Found line for SyzygyPath {path}; read {lines}")
    match = FOUND.match(found[-1])
    if not match:
        raise SystemExit(f"the Found line is not Stockfish's: {found[-1]!r}")
    wdl, dtz, pieces = map(int, match.groups())
    if mode == "control":
        if (wdl, dtz) != (0, 0):
            raise SystemExit(f"control mode needs no table loaded: {found[-1]!r}")
        return found[-1]
    largest = max(int(root["pieces"]) for root in roots)
    needed = COMPLETE_SET[largest]
    if wdl < needed or dtz < needed or pieces < largest:
        raise SystemExit(
            f"{found[-1]!r}: the roots go up to {largest} pieces, which needs at least "
            f"{needed} WDL and {needed} DTZ tables up to {largest}-man; nothing played")
    # The roots' own tables, as python-chess finds them in PATH.
    tablebase = chess.syzygy.Tablebase()
    for directory in re.split(r"[:;]", path):
        tablebase.add_directory(directory)
    for root in roots:
        board = chess.Board(root["fen"])
        try:
            tablebase.probe_wdl(board)
            tablebase.probe_dtz(board)
        except chess.syzygy.MissingTableError as error:
            raise SystemExit(f"{root['id']}: {error} in SyzygyPath {path}; nothing played") from None
    return found[-1]


def main():
    arguments = sys.argv[1:]
    if len(arguments) not in (3, 4, 5):
        raise SystemExit(__doc__)
    binary, path, limit = arguments[:3]
    which = arguments[3] if len(arguments) > 3 else "all"
    mode = arguments[4] if len(arguments) > 4 else "tables"
    kind, _, value = limit.partition("=")
    if (kind not in ("depth", "nodes") or not value.isdigit()
            or which not in ("committed", "all") or mode not in ("tables", "control")):
        raise SystemExit(__doc__)
    limit = f"{kind} {value}"
    roots = read_roots(which)
    engine = Engine(binary, HANG_TIMEOUT)
    try:
        engine.send("uci")
        engine.read_until("uciok", "after uci")
        engine.send(f"setoption name SyzygyPath value {path}")
        engine.send("isready")
        lines = engine.read_until("readyok", "after SyzygyPath")
        print(check_found(lines, path, roots, mode))
    except (EOFError, Hang) as error:
        engine.quit()
        raise SystemExit(str(error)) from None
    except SystemExit:
        engine.quit()
        raise
    print(f"python-chess {chess.__version__}; go {limit}; {len(roots)} roots ({which}); mode {mode}")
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
    if mode == "control":
        print("control: " + ("the judge failed games, as it must" if failed else "no game failed: the judge is not seen to fail"))
        sys.exit(0 if failed else 1)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

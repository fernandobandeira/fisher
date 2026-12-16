"""Write draws-root-scores.tsv: ../draws/root-scores.tsv past the horizon.

Written by fisher-qd7 on 2026-12-01, by an author who implements none of
fisher-esh.5 (verification/expectations/past-the-horizon/README.md, "The staged root
scores of ../draws/"). Usage, from verification/expectations/past-the-horizon/, with
python-chess 1.11.2:

    venv/bin/python -I draws-root-scores.py ../searchmoves <script> > draws-root-scores.tsv

For every finished depth of ../draws/root-scores.tsv (a session, its start
FEN, the moves to the root and a depth) it writes every root move's exact
score past the horizon, with the draws by rule of D119 given the earlier
positions, in the same seven fields.

- A root with at most eight pieces is scored by ../searchmoves/reference.py
  with --past-the-horizon, which plays every move (D140), on a board that
  holds the moves to the root, so a repetition counts them. It keeps up to
  four variations per root move: the variation is written when exactly one
  reaches the score, and {pv} otherwise.
- A root with more pieces (the two openings) is too slow for a walk without
  cutoffs (D152). <script> asks the reference in the tests of search with
  cutoffs past the horizon, whose every root move's score is exact, as
  sessions.py --rust does: it is given the start FEN, the moves ("-" for
  none) and the depth, and prints the lines of
  tests::past_the_horizon::print::the_reference_for_a_root without the word
  PRINT. It gives one variation per root move, so the variation is written
  only where it is the root move alone and that move reaches a draw by rule,
  which ends every variation; {pv} otherwise.

Rows are best first, and equal scores keep python-chess's legal order, as
../draws/root-scores.tsv does.

--evaluation=tables (fisher-b2e.2, 2026-12-05), anywhere, is passed
to the reference: its scores then come from PeSTO's evaluation where they
came from material (../piece-square-tables/README.md). <script> asks the
Rust reference, which shares fisher's own evaluation (D35), the material
count until fisher-b2e.4. Under the tables (fisher-b2e.3, 2026-12-05) such a
root is scored by ../piece-square-tables/restage.py's search with cutoffs
instead, whose every root move's score is exact, with D119 alone; <script> is
then not run, and may be given as "-".
"""

import subprocess
import sys
from pathlib import Path

for _argument in sys.argv[1:]:
    # Exactly --evaluation=material or --evaluation=tables, checked before the
    # reference's directory is taken from the other arguments.
    if _argument.startswith("--evaluation") and (
            _argument.partition("=")[0] != "--evaluation"
            or _argument.partition("=")[2] not in ("material", "tables")):
        raise SystemExit(f"{_argument!r}: use --evaluation=material or --evaluation=tables")
# The reference's directory and the script, wherever --evaluation= stands.
ARGUMENTS = [a for a in sys.argv[1:] if not a.startswith("--evaluation")]
sys.path.insert(0, ARGUMENTS[0])
import chess  # noqa: E402
import reference as R  # noqa: E402

SCRIPT = ARGUMENTS[1]
R.evaluation_switch(sys.argv[1:])
SOURCE = "../draws/root-scores.tsv"

# The walk past the horizon remembers a position with its history since the
# last irreversible move and its ply, as sessions.py does; it returns what the
# walk would.
_ORIGINAL = R.past_the_horizon
_MEMO = {}


def _memo_past_the_horizon(board, ply):
    history = tuple(board.move_stack[-board.halfmove_clock:]) if board.halfmove_clock else ()
    key = (board.fen(), history, ply)
    if key not in _MEMO:
        before = R.DEEPEST[0]
        R.DEEPEST[0] = 0
        result = _ORIGINAL(board, ply)
        reached = R.DEEPEST[0]
        R.DEEPEST[0] = max(before, reached)
        _MEMO[key] = (result, reached)
        return result
    result, reached = _MEMO[key]
    R.DEEPEST[0] = max(R.DEEPEST[0], reached)
    return result


R.past_the_horizon = _memo_past_the_horizon
R.PAST_THE_HORIZON = True


def staged_depths():
    """(session, fen, moves, depth) of every finished depth, in file order."""
    seen = []
    with open(SOURCE) as source:
        for line in source:
            if line.startswith("#") or not line.strip():
                continue
            session, fen, moves, depth = line.rstrip("\n").split("\t")[:4]
            key = (session, fen, moves, int(depth))
            if key not in seen:
                seen.append(key)
    return seen


def board_after(fen, moves):
    board = chess.Board(fen)
    if moves != "-":
        for text in moves.split():
            board.push_uci(text)
    return board


def python_rows(board, depth):
    """(score text, move, variation or {pv}) for every root move."""
    results, _ = R.root(board, depth, set())
    rows = []
    for score, move, pvs in results:
        variation = " ".join(m.uci() for m in pvs[0]) if len(pvs) == 1 else "{pv}"
        rows.append((score, move, R.uci_score(score), variation))
    return rows


def restage_rows(board, depth):
    """Under --evaluation=tables (fisher-b2e.3), a root with more than eight
    pieces is scored by ../piece-square-tables/restage.py's search with
    cutoffs, every root move searched with a full window, so every root move's
    score is exact, as the Rust reference's is (D152); with D119 alone, as the
    other rows. It lists the variations that reach a score (up to four), so a
    variation is written where exactly one does, as python_rows writes it."""
    import importlib.util
    path = Path(__file__).resolve().parent.parent / "piece-square-tables" / "restage.py"
    spec = importlib.util.spec_from_file_location("restage", path)
    restage = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(restage)
    restage.use_evaluation(R.EVALUATION)
    rows = []
    for root in restage.root_moves(board, depth, second_occurrence=False):
        variation = " ".join(m.uci() for m in root.variations[0]) if len(root.variations) == 1 else "{pv}"
        rows.append((root.score, root.move, R.uci_score(root.score), variation))
    return rows


def rust_rows(fen, moves, board, depth):
    if R.EVALUATION != "material":
        return restage_rows(board, depth)
    out = subprocess.run([SCRIPT, fen, moves, str(depth)], capture_output=True, text=True,
                         check=True).stdout.splitlines()
    rows = []
    for line in out:
        if line.startswith("depth "):
            continue
        parts = line.split()
        move = chess.Move.from_uci(parts[0])
        value = int(parts[2])
        if parts[1] == "mate":
            value = (R.MATE - (2 * value - 1)) if value > 0 else -(R.MATE + 2 * value)
        variation = parts[4:]
        board.push(move)
        drawn = R.drawn_by_rule(board)
        board.pop()
        text = parts[0] if variation == [parts[0]] and drawn else "{pv}"
        rows.append((value, move, " ".join(parts[1:3]), text))
    if len(rows) != board.legal_moves.count():
        raise SystemExit(f"{fen} {moves} at depth {depth}: {len(rows)} root moves from the script")
    return rows


def main():
    print("# ../draws/root-scores.tsv past the horizon (fisher-r6y D141 to D143, D151), with the")
    print("# draws by rule of D119 given the earlier positions. Same fields: session, start FEN,")
    print("# moves (- for none), depth, root move, score as UCI writes it, and the principal")
    print("# variation when exactly one reaches the score ({pv} otherwise).")
    print("# Written by fisher-qd7 on 2026-12-01 with draws-root-scores.py; see the README.")
    if R.EVALUATION == "tables":
        print("# Restaged by fisher-b2e.3 on 2026-12-05 with draws-root-scores.py --evaluation=tables:")
        print("# scores from PeSTO's tables (../piece-square-tables/README.md); the two openings")
        print("# from ../piece-square-tables/restage.py's search with cutoffs (D152).")
    for session, fen, moves, depth in staged_depths():
        board = board_after(fen, moves)
        if len(board.piece_map()) <= 8:
            rows = python_rows(board, depth)
        else:
            rows = rust_rows(fen, moves, board, depth)
        order = {move: index for index, move in enumerate(board.legal_moves)}
        rows.sort(key=lambda row: (-row[0], order[row[1]]))
        for _, move, score, variation in rows:
            print("\t".join([session, fen, moves, str(depth), move.uci(), score, variation]))


if __name__ == "__main__":
    main()

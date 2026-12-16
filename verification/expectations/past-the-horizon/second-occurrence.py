"""Confirm the D161 replays and verdicts with python-chess 1.11.2.

    uv run --no-project --with chess==1.11.2 python -B verification/expectations/past-the-horizon/second-occurrence.py

Reuse the plain minimax on python-chess (D119 and looking past the horizon).
Add D121 by asking for a second occurrence on a copy whose move stack
only reaches back to the first position after the root. D119 still sees
the full history.

--evaluation=tables (fisher-b2e.2, 2026-12-05) is passed to ../searchmoves/reference.py: every
score then comes from PeSTO's evaluation where it came from material
(../piece-square-tables/README.md). It may stand anywhere among the
arguments. --evaluation=material, the default, changes nothing.

--fixture=<path> (fisher-b2e.3, 2026-12-05) checks another file of the same
form; the successor under the tables is
../piece-square-tables/test-data/second-occurrence-fortress.tsv:

    uv run --no-project --with chess==1.11.2 python -B verification/expectations/past-the-horizon/second-occurrence.py \
        --evaluation=tables --fixture=verification/expectations/piece-square-tables/test-data/second-occurrence-fortress.tsv
"""

from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "searchmoves"))
import reference  # noqa: E402

FIXTURE = HERE.parents[2] / "verification/fixtures" / "second-occurrence-fortress.tsv"


def second_occurrence(board, root):
    plies_after_root = len(board.move_stack) - root
    return plies_after_root > 1 and board.copy(stack=plies_after_root - 1).is_repetition(2)


def verify_replay(board, root, moves, depth, score):
    d119 = reference.drawn_by_rule

    def drawn(board):
        return d119(board) or second_occurrence(board, root)

    reference.drawn_by_rule = drawn
    reference.PAST_THE_HORIZON = True
    try:
        # Fix the listed root move, then check each prefix against best play.
        # The variation may be any optimal line after that move.
        assert len(moves) == depth
        for ply, move in enumerate(moves, 1):
            board.push_uci(move)
            score = -score
            actual, endings, _ = reference.negamax(board, depth - ply, ply)
            assert actual == score, f"ply {ply}: expected {score}, got {actual}"
            if ply == depth:
                assert [] in endings, "variation ends before its score is established"
            else:
                assert not drawn(board), f"variation continues after draw at ply {ply}"
    finally:
        reference.drawn_by_rule = d119


def main():
    arguments = reference.evaluation_switch(sys.argv[1:])
    fixture = FIXTURE
    for argument in arguments:
        # --fixture=<path> checks another file of the same form, such as the
        # successor fisher-b2e.3 staged under the tables (fisher-b2e.3).
        if argument.startswith("--fixture="):
            fixture = Path(argument[len("--fixture="):])
        else:
            raise SystemExit(f"{argument!r}: use --evaluation=material|tables and --fixture=<path>")
    for line in fixture.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        kind, name, fen, earlier, after, number, expected = line.split("\t")
        board = chess.Board(fen)
        assert board.is_valid(), name
        for move in earlier.split() if earlier != "-" else []:
            board.push_uci(move)
        root = len(board.move_stack)
        moves = after.split()
        if kind == "replay":
            try:
                verify_replay(board, root, moves, int(number), int(expected))
            except AssertionError as error:
                raise AssertionError(f"{name}: {error}") from error
        else:
            assert kind == "verdict" and int(number) == root and moves, name
            for move in moves:
                board.push_uci(move)
            actual = "yes" if second_occurrence(board, root) else "no"
            assert actual == expected, f"{name}: expected {expected}, got {actual}"
        print(f"{name}: {expected}")


if __name__ == "__main__":
    main()

"""Exercise the identical-games verdict through PGN replay and joined ranges."""

from contextlib import redirect_stdout
from importlib.util import find_spec
from io import StringIO
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch


SERIES = Path(__file__).resolve().parents[1] / "tools/series"
MEASURED = "a5dac711b6fae86886d54f04158f3f0a33109c72"
OPPONENT = "4fd30025a6974840b2a65a4427c819a89eefcd13"

# Openings 1 and 2 of the passing local conditions-3 demonstration recorded
# on fisher-58i (fastchess d7b47e8). Keep the FENs, UCI moves and results.
DRAW = """\
a1a2 d6d5 c3d5 c8e6 d1b3 e6d5 c4d5 d8c7 b3b5 e8d8 e1d1 c5c4
d1c2 c7b6 e2e3 c4c3 b2c3 b6c7 c1b2 g6g5 f1e2 a7a6 b5d3 a6a5
g1f3 g5g4 c3c4 g4f3 d5d6 c7d6 b2h8 f3e2 d3h7 g8f6 h7f7 f8g7
f7g7 f6e8 g7f7 d6c5 h1g1 c5d6 g1e1 d6h2 f7g8 b8d7 e1e2 h2h5
g2g4 h5c5 a2a1 c5b4 a1a2 b4c5 a2a1 c5b4 a1a2 b4c5
""".split()
MATE = """\
f1g2 b6b5 b1c3 b5b4 c3a4 b4b3 c1d2 b3a2 d1g4 c6e5 g4f5 d7d6
f5e4 c8d7 e4a8 e5d3 c2d3 d8a8 g2a8 d7a4 a1a2 a4c2 e1e2 c2b1
a2a7 b1c2 g1f3 c2b3 h1g1 b3c2 g1f1 c2b3 f1e1 b3c2 e1c1 c2b3
c1b1 b3c2 b1a1 c2b3 a1a3 b3c2 b2b3 c2b1 d2c3 b1c2 e2d2 c2b1
a3a1 b1d3 d2d3 e7e6 a8c6 e8d8 c3a5 d8c8 a7a8
""".split()
OPENINGS = {
    1: ("rnbqkbnr/pp2pp1p/3p2p1/2p5/P1P5/2N5/1P1PPPPP/R1BQKBNR w KQkq - 0 4", "1/2-1/2"),
    2: ("r1bqkbnr/p2ppppp/1pn5/2p5/8/3PP1P1/PPP2P1P/RNBQKBNR w KQkq - 0 4", "1-0"),
}


def game(opening, moves, measured_white=True, time_control="-"):
    fen, result = OPENINGS[opening]
    measured, opponent = f"measured-{MEASURED}", f"opponent-{OPPONENT}"
    white, black = (measured, opponent) if measured_white else (opponent, measured)
    return f"""\
[Event "Fastchess Tournament"]
[White "{white}"]
[Black "{black}"]
[Result "{result}"]
[SetUp "1"]
[FEN "{fen}"]
[PlyCount "{len(moves)}"]
[Termination "normal"]
[TimeControl "{time_control}"]

{' '.join(moves)} {result}

"""


class IdenticalGamesTest(unittest.TestCase):
    def setUp(self):
        self.games = [game(1, DRAW), game(1, DRAW, False), game(2, MATE), game(2, MATE, False)]

    def replay(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            pgn = root / "games.pgn"
            pgn.write_text("".join(self.games), encoding="utf-8")
            return subprocess.run(
                [
                    sys.executable, "-I", SERIES, "--identical-games", "--pgn", pgn,
                    "--", MEASURED, OPPONENT, "3", "1", "2", root / "result",
                ],
                capture_output=True, text=True,
            )

    def assert_rejected(self, message):
        result = self.replay()
        self.assertEqual(result.returncode, 1, result)
        self.assertIn(message, result.stderr)
        self.assertNotIn("PASS", result.stdout)

    def test_identical_games_pass(self):
        result = self.replay()
        self.assertEqual(result.returncode, 0, result)
        self.assertIn("Identical games: PASS (2 opening pairs, 4 games)", result.stdout)
        self.assertIn("move equality on the given PGN", result.stdout)
        self.assertIn("node budget unverified", result.stdout)

    def test_late_difference_in_last_opening(self):
        # The first 54 plies are recorded. White takes a different route to mate.
        alternate_mate = [*MATE[:54], "a7a8", "d8e7", "a8e8"]
        self.games[-1] = game(2, alternate_mate, False)
        self.assert_rejected(
            "Games differ at opening 2, ply 55 (White to move): "
            "the measured engine played c3a5, the opponent played a7a8"
        )

    def test_missing_game(self):
        self.games.pop()
        self.assert_rejected("Missing games: opening 2, measured as Black")

    def test_extra_move_after_common_prefix(self):
        # Continue the recorded rook and queen repetition by one ply.
        self.games[1] = game(1, [*DRAW, "a2a1"], False)
        self.assert_rejected(
            "Games differ at opening 1, ply 59 (White to move): "
            "the measured engine played <no move>, the opponent played a2a1"
        )

    def test_conflicting_time_control(self):
        # Keep the recorded game and change only the clock tag.
        self.games[-1] = game(2, MATE, False, time_control="10+0.1")
        self.assert_rejected(
            "TimeControl '10+0.1' conflicts with node-limited series conditions"
        )


class IdenticalGamesJoinTest(unittest.TestCase):
    def test_ranges_cover_exactly_the_first_hundred_openings(self):
        series = runpy.run_path(str(SERIES))
        items = series["ranges"](3, identical_games=True)
        openings = [
            number for item in items
            for number in range(item["first"], item["first"] + item["count"])
        ]
        self.assertEqual(openings, list(range(1, 101)))

    def test_joined_ranges(self):
        series = runpy.run_path(str(SERIES))
        main = series["main"]
        alternate_mate = [*MATE[:54], "a7a8", "d8e7", "a8e8"]
        cases = {
            "pass": (game(2, MATE, False), "success", None),
            "different": (game(2, alternate_mate, False), "success",
                          "Games differ at opening 2, ply 55"),
            "missing": ("", "success", "range-02: missing opening 2, measured as Black"),
            "failed job": (game(2, MATE, False), "failure",
                           "Playing jobs ended with status failure"),
        }
        for name, (last_game, play_result, error) in cases.items():
            with self.subTest(name=name), TemporaryDirectory() as directory:
                root = Path(directory)
                for number, games in enumerate(
                    (game(1, DRAW, False) + game(1, DRAW), game(2, MATE) + last_game), 1
                ):
                    artifact = root / f"series-range-{number:02}"
                    artifact.mkdir()
                    (artifact / "games.pgn").write_text(games, encoding="utf-8")
                output = root / "joined"
                command = [
                    str(SERIES), "join", "--identical-games", "--", MEASURED, OPPONENT,
                    "3", "2026-12-07", play_result, str(root), str(output),
                ]
                stdout = StringIO()
                with (
                    patch.dict(main.__globals__, IDENTICAL_OPENINGS=2, IDENTICAL_RANGE_COUNT=2),
                    patch.object(sys, "argv", command),
                    redirect_stdout(stdout),
                ):
                    if error is None:
                        main()
                    else:
                        with self.assertRaisesRegex(ValueError, error):
                            main()
                if error is None:
                    self.assertIn("Identical games: PASS (2 opening pairs, 4 games)", stdout.getvalue())
                else:
                    self.assertNotIn("PASS", stdout.getvalue())
                if name in ("pass", "different"):
                    self.assertEqual(len((output / "games.jsonl").read_text().splitlines()), 4)
                    self.assertEqual((output / "games.pgn").read_text().count("[Event "), 4)
                    self.assertFalse((output / "record.tsv").exists())


if __name__ == "__main__":
    if find_spec("chess") is None:
        # Reuse the clock match fixtures' cached, hash-pinned PGN library.
        setup = runpy.run_path(str(SERIES.parents[2] / "strength/tests/run-clock-match-fixtures"))
        with TemporaryDirectory(prefix="fisher-series-fixtures-") as snapshot:
            python = setup["fixture_python"](Path(snapshot))
        os.execv(python, [python, "-I", __file__, *sys.argv[1:]])
    unittest.main()

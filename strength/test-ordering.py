"""Exercise finished-depth parsing and the timing comparison."""

from contextlib import redirect_stdout
from fractions import Fraction
from io import StringIO
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

ordering = runpy.run_path(str(Path(__file__).with_name("ordering")))
compare = ordering["compare"]
finished_depth = ordering["FINISHED_DEPTH"]


class FinishedDepthTest(unittest.TestCase):
    def test_reads_finished_depth_and_nodes(self):
        # First sample position at 21772ab9, and the historical formats in
        # expectations/uci/rejected-position.uci and the pre-MultiPV sessions.
        current = (
            b"info depth 1 seldepth 7 multipv 1 score cp 57 nodes 271 "
            b"nps 135500 time 2 pv g8f6 d3e4 c6e4"
        )
        for line, expected in (
            (current, (b"1", b"271")),
            (current.replace(b" multipv 1", b""), (b"1", b"271")),
            (b"info depth 1 multipv 1 score cp -1022 nodes 1 nps 1000 time 1 pv h8g8",
             (b"1", b"1")),
            (b"info depth 1 score cp 0 nodes 20 nps 20000 time 1 pv e2e4", (b"1", b"20")),
            # The mate past the horizon from expectations/uci/selective-depth.uci.
            (b"info depth 1 seldepth 6 multipv 1 score mate 2 nodes 55 "
             b"nps 55000 time 1 pv a1b2 d5d4 b2d4", (b"1", b"55")),
        ):
            with self.subTest(line=line):
                match = finished_depth.match(line)
                self.assertIsNotNone(match)
                self.assertEqual(match.groups(), expected)

    def test_refuses_lines_without_a_finished_primary_variation(self):
        for line in (
            b"info depth 1 seldepth 7 multipv 1 score cp 57",
            b"info depth 1 seldepth x multipv 1 score cp 57 nodes 271 nps 135500",
            b"info depth 1 seldepth 1 multipv 2 score cp 8 nodes 30 nps 15000 time 2 pv d2d4",
        ):
            with self.subTest(line=line):
                self.assertIsNone(finished_depth.match(line))


class ComparisonTest(unittest.TestCase):
    def test_time_change_classification_uses_exact_gap(self):
        for measured_ns, expected_reading in (
            (980_000_000, "-2.0000% (clear gain)"),
            (980_000_400, "-2.0000% (marginal)"),
            (1_020_000_000, "+2.0000% (marginal)"),
            (1_020_000_400, "+2.0000% (clear fail)"),
        ):
            with self.subTest(measured_ns=measured_ns):
                durations = (1_000_000_000, measured_ns)

                def run_sample(binary, _):
                    return [79], durations[binary]

                output = StringIO()
                with patch.dict(compare.__globals__, run_sample=run_sample), redirect_stdout(output):
                    compare(("base", "measured"), (0, 1), [])

                self.assertIn(f"Measured time change: {expected_reading}\n", output.getvalue())

    def test_first_run_cost_affects_both_medians_equally(self):
        for durations, medians, expected_gap in (
            ((100, 100), (101, 101), Fraction(0)),
            ((100, 103), (101, 104), Fraction(300, 101)),
            ((103, 100), (104, 101), Fraction(-300, 104)),
        ):
            with self.subTest(durations=durations):
                order = []

                def run_sample(binary, _):
                    order.append(binary)
                    run_first = len(order) % 2 == 1
                    seconds = durations[binary] + 2 * run_first
                    return [79], seconds * 10**9

                output = StringIO()
                with patch.dict(compare.__globals__, run_sample=run_sample), redirect_stdout(output):
                    gap = compare(("base", "measured"), (0, 1), [])

                for label, median in zip(("Base base", "Measured measured"), medians):
                    self.assertIn(f"{label}: 79 nodes, {median:.6f} s median", output.getvalue())
                self.assertEqual(gap, expected_gap)
                self.assertEqual(order, [0, 1] + [0, 1, 1, 0] * 3)


if __name__ == "__main__":
    unittest.main()

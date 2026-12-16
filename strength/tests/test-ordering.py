"""Exercise finished-depth parsing, the timing comparison and the node comparison,
and check that the legal move order stages the sample's positions."""

from contextlib import redirect_stdout
from fractions import Fraction
from io import StringIO
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

ordering = runpy.run_path(str(Path(__file__).resolve().parents[1] / "tools/ordering"))
compare = ordering["compare"]
same_nodes = ordering["same_nodes"]
nodes = ordering["nodes"]
finished_depth = ordering["FINISHED_DEPTH"]


class FinishedDepthTest(unittest.TestCase):
    def test_reads_finished_depth_and_nodes(self):
        # Verbatim from Fisher at 21772ab9, first position in ordering-sample.tsv.
        current = (
            b"info depth 1 seldepth 7 multipv 1 score cp 57 nodes 271 "
            b"nps 135500 time 2 pv g8f6 d3e4 c6e4"
        )
        for line, expected in (
            (current, (b"1", b"271")),
            # Constructed by removing the MultiPV rank from the preceding line.
            (current.replace(b" multipv 1", b""), (b"1", b"271")),
            # Verbatim from Fisher at 9772649, depth 1 of the same FEN as mate -1 below.
            (b"info depth 1 multipv 1 score cp -900 nodes 1 nps 1000 time 1 pv h8g8",
             (b"1", b"1")),
            # Verbatim from Fisher at 21772ab9, using the FEN in selective-depth.uci.
            (b"info depth 1 seldepth 6 multipv 1 score mate 2 nodes 55 "
             b"nps 55000 time 1 pv a1b2 d5d4 b2d4", (b"1", b"55")),
            # Verbatim from Fisher at 21772ab9, 7k/8/5K1Q/8/8/8/8/8 b - - 0 1.
            (b"info depth 2 seldepth 3 multipv 1 score mate -1 nodes 30 "
             b"nps 30000 time 1 pv h8g8 h6g7", (b"2", b"30")),
        ):
            with self.subTest(line=line):
                match = finished_depth.match(line)
                self.assertIsNotNone(match)
                self.assertEqual(match.groups(), expected)

    def test_refuses_lines_without_a_finished_primary_variation(self):
        for line in (
            # Verbatim reply from verification/expectations/uci/sessions/terminal-positions.uci.
            b"info depth 0 score mate 0",
            # Constructed with a nonnumeric selective depth.
            b"info depth 1 seldepth x multipv 1 score cp 57 nodes 271 nps 135500",
            # Verbatim from crates/uci/tests/threaded_session.rs.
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


class SameNodesTest(unittest.TestCase):
    POSITIONS = [("fen-a", 5), ("fen-b", 5), ("fen-c", 6)]

    def same_nodes(self, base, measured):
        def run_sample(binary, positions):
            self.assertEqual(positions, self.POSITIONS)
            counts = (base, measured)[binary]
            if isinstance(counts, Exception):
                raise counts
            return counts, 0

        output = StringIO()
        error = None
        with patch.dict(same_nodes.__globals__, run_sample=run_sample), redirect_stdout(output):
            try:
                same_nodes(("base", "measured"), (0, 1), self.POSITIONS)
            except ValueError as raised:
                error = str(raised)
        return output.getvalue(), error

    def test_the_same_count_at_each_position_passes(self):
        output, error = self.same_nodes([10, 20, 30], [10, 20, 30])
        self.assertIsNone(error)
        self.assertIn("Same node count at each of the 3 positions\n", output)

    def test_a_difference_hidden_by_equal_totals_fails(self):
        # Planted: fen-b searches one node more and fen-c one fewer, so the
        # totals the timing comparison prints agree.
        output, error = self.same_nodes([10, 20, 30], [10, 21, 29])
        self.assertIn("Base base: 60 nodes\n", output)
        self.assertIn("Measured measured: 60 nodes\n", output)
        self.assertNotIn("fen-a", output)
        self.assertIn("Different node count at fen-b: 20 base, 21 measured\n", output)
        self.assertIn("Different node count at fen-c: 30 base, 29 measured\n", output)
        self.assertEqual(error, "2 of 3 positions searched a different number of nodes")

    def test_one_position_that_differs_fails(self):
        output, error = self.same_nodes([10, 20, 30], [10, 20, 31])
        self.assertIn("Different node count at fen-c: 30 base, 31 measured\n", output)
        self.assertEqual(error, "1 of 3 positions searched a different number of nodes")

    def test_a_shortened_list_fails(self):
        # Planted: the measured run stops one position short, so a
        # comparison that pairs the lists would see only equal counts.
        output, error = self.same_nodes([10, 20, 30], [10, 20])
        self.assertNotIn("Same node count", output)
        self.assertEqual(error, "Measured measured: 2 node counts for 3 positions")

    def test_lists_shorter_than_the_sample_fail(self):
        # Planted: both runs agree with each other but cover only two of the
        # three positions.
        output, error = self.same_nodes([10, 20], [10, 20])
        self.assertNotIn("Same node count", output)
        self.assertEqual(error, "Base base: 2 node counts for 3 positions")

    def test_a_run_that_errors_fails(self):
        # Planted: the measured build stops answering at a position.
        output, error = self.same_nodes(
            [10, 20, 30], ValueError("fen-b: no finished depth at depth 5"),
        )
        self.assertNotIn("Same node count", output)
        self.assertEqual(error, "fen-b: no finished depth at depth 5")


class LegalMoveOrderTest(unittest.TestCase):
    # crates/rules/tests/legal_move_order.rs checks the rest of moves.tsv's
    # positions against their sources; scripts/checks/check-source-paths keeps it
    # from reading strength/, so the sample's FENs are checked here.
    def test_the_legal_move_order_stages_the_sample_in_order(self):
        sample = [
            line.split("\t")[0]
            for line in ordering["SAMPLE"].read_text(encoding="ascii").splitlines()
            if not line.startswith("#")
        ]
        moves = ordering["ROOT"] / "verification/expectations/legal-move-order/moves.tsv"
        staged = [
            line.split("\t")[1:3]
            for line in moves.read_text(encoding="ascii").splitlines()
            if line.startswith("position\tsample-")
        ]
        self.assertEqual(len(sample), 300)
        self.assertEqual(staged, [[f"sample-{number:03}", fen] for number, fen in enumerate(sample, 1)])


class NodesTest(unittest.TestCase):
    def test_two_names_for_one_commit_are_refused(self):
        def build(*_):
            self.fail("nothing is built when the two revisions are one commit")

        stubs = {
            "read_sample": lambda: SameNodesTest.POSITIONS,
            "revision": lambda _: "0" * 40,
            "build": build,
        }
        with patch.dict(nodes.__globals__, stubs):
            with self.assertRaisesRegex(ValueError, "must resolve to different commits"):
                nodes("HEAD", "main", Path("unused"))


if __name__ == "__main__":
    unittest.main()

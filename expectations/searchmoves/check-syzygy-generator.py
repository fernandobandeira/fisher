"""Check the staged generator inputs without writing any fixture.

Run with python3 -I check-syzygy-generator.py PROBE, using the same
python-chess and shakmaty-syzygy probe as syzygy-ranks.py.
"""

import contextlib
import csv
import importlib.util
import io
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest.mock import patch

import chess

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("syzygy_ranks", HERE / "syzygy-ranks.py")
ranks = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ranks)

PARTIAL = "syzygy-partial-coverage.uci"
REJECTED_GO = "> go depth 1 searchmoves a5d8 a5c7"


class GeneratorCheck(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.session = ranks.session_path(PARTIAL).read_text()
        lines = cls.session.splitlines()
        fen = next(line.removeprefix("> position fen ") for line in lines
                   if line.startswith("> position fen "))
        cls.go = next(line for line in lines if line.startswith("> go "))
        first_record = lines.index(cls.go) + 1
        cls.records = [line for line in lines[first_record:] if line.startswith("< ")]
        value = next(line.removeprefix(ranks.PATH_OPTION) for line in lines
                     if line.startswith(ranks.PATH_OPTION))
        directories = [ranks.ROOT / name for name in ranks.PATHS[value][0]]
        witnesses = ranks.search.Witnesses(cls.probe, directories[::-1])
        cls.addClassCleanup(witnesses.tablebase.close)
        tables = ranks.reference.Tables(directories)
        cls.addClassCleanup(tables.tablebase.close)
        ranks.reference.PAST_THE_HORIZON = True
        ranks.reference.EVALUATION = "tables"
        cls.root = ranks.Root(fen, witnesses, tables, directories, witnesses)

    def test_staged_lists(self):
        with (HERE / "syzygy-generator-lists.tsv").open() as staged:
            rows = list(csv.DictReader(
                (line for line in staged if line.strip() and not line.startswith("#")),
                delimiter="\t"))
        self.assertEqual(len(rows), 12)
        self.assertEqual(sum(row["generator"] == "refuses" for row in rows), 11)
        for row in rows:
            command = "go depth 1 searchmoves " + row["list"]
            with self.subTest(command=command):
                account = ["earlier search"]
                if row["generator"] == "refuses":
                    with self.assertRaises(SystemExit) as refused:
                        ranks.expected(self.root, command, 1, account)
                    self.assertIn(command, str(refused.exception))
                    self.assertRegex(str(refused.exception),
                                     rf"eligible root move {re.escape(row['move'])}: "
                                     rf"missing WDL table {re.escape(row['table'])}\.rtbw\b")
                    self.assertEqual(account, ["earlier search"])
                else:
                    self.assertEqual(row["generator"], "derives")
                    self.assertEqual("> " + command, self.go)
                    self.assertEqual(ranks.expected(self.root, command, 1, account), self.records)

    def test_no_witness_result(self):
        account = []
        with self.assertRaisesRegex(SystemExit, "an eligible root move has no table, "
                                    "so the root is not ranked"):
            ranks.expected(self.root, "go depth 1 searchmoves a5d8 a5a8", 1, account)
        self.assertEqual(account, [])

    def test_capture_descendant_needs_wdl(self):
        # fisher-7ehf and fisher-8ro2: a7b8 leaves KQvKR, then b1b8 wins.
        # This check uses file names only. Neither tablebase reader opens them.
        board = chess.Board("1b5k/Q7/8/8/8/8/6K1/1r6 w - - 0 1")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            for table in (ranks.ROOT / ranks.TABLES).glob("*.rtbw"):
                if table.stem != "KQvKR":
                    (path / table.name).touch()
            (path / "KRBvKQ.rtbw").touch()
            missing = ((chess.Move.from_uci("a7b8"),), "KQvKR")
            self.assertEqual(ranks.missing_wdl(board, [path]), missing)
            (path / "KQvKR.rtbz").touch()
            self.assertEqual(ranks.missing_wdl(board, [path]), missing)
            (path / "KQvKR.rtbz").unlink()
            (path / "KQvKR.rtbw").touch()
            self.assertIsNone(ranks.missing_wdl(board, [path]))
        self.assertIsNone(ranks.missing_wdl(chess.Board("7k/8/8/8/8/8/8/K7 w - - 0 1"), []))

    def test_refusal_leaves_no_output(self):
        self.assertIn("> quit", self.session)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            output = path / "syzygy-reference.txt"
            session = path / PARTIAL
            session.write_text(self.session.replace("> quit", REJECTED_GO + "\n> quit"))
            sessions = {name: ranks.session_path(name) for name in ranks.SESSIONS}
            sessions[PARTIAL] = session
            with (patch.object(ranks, "HERE", path),
                  patch.object(ranks, "session_path", sessions.__getitem__),
                  patch.object(sys, "argv", [str(HERE / "syzygy-ranks.py"), self.probe])):
                for previous in (None, b"previous reference\n"):
                    with self.subTest(previous=previous):
                        if previous is not None:
                            output.write_bytes(previous)
                        with self.assertRaisesRegex(SystemExit,
                                                    "a5c7.*missing WDL table KRBvKQ"):
                            ranks.main()
                        self.assertEqual(output.read_bytes() if output.exists() else None,
                                         previous)

    def test_existing_reference(self):
        expected = (HERE / "syzygy-reference.txt").read_bytes()
        sessions = {name: ranks.session_path(name) for name in ranks.SESSIONS}
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            stdout = io.StringIO()
            with (patch.object(ranks, "HERE", path),
                  patch.object(ranks, "session_path", sessions.__getitem__),
                  patch.object(sys, "argv", [str(HERE / "syzygy-ranks.py"), self.probe]),
                  contextlib.redirect_stdout(stdout)):
                ranks.main()
            self.assertEqual(stdout.getvalue(),
                             "wrote syzygy-reference.txt: 4 roots, 23 searches\n")
            self.assertEqual((path / "syzygy-reference.txt").read_bytes(), expected)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    GeneratorCheck.probe = str(Path(sys.argv.pop(1)).resolve(strict=True))
    unittest.main()

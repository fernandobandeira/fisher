"""Check the staged generator inputs without writing any fixture.

Run with python3 -I check-syzygy-generator.py PROBE, using the same
python-chess and shakmaty-syzygy probe as syzygy-ranks.py.
"""

import contextlib
import csv
import importlib.util
import io
from itertools import permutations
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


def staged_rows(name):
    with (HERE / name).open() as staged:
        return list(csv.DictReader(
            (line for line in staged if line.strip() and not line.startswith("#")),
            delimiter="\t"))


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
        ranks.reference.PAST_THE_HORIZON = True
        ranks.reference.EVALUATION = "tables"
        cls.root = cls.make_root(value, fen)
        cls.commands = staged_rows("syzygy-generator-commands.tsv")
        cls.sessions = {name: ranks.session_path(name) for name in ranks.SESSIONS}
        cls.searches = {}
        cls.first_searches = {}
        for name, path in cls.sessions.items():
            transcript = [line for line in path.read_text().splitlines()
                          if line and not line.startswith("#")]
            value = transcript[0].removeprefix(ranks.PATH_OPTION)
            multipv = 1
            fen = None
            for index, line in enumerate(transcript):
                if line.startswith("> setoption name MultiPV value "):
                    multipv = int(line.rsplit(" ", 1)[1])
                elif line.startswith("> position fen "):
                    fen = line.removeprefix("> position fen ")
                elif line.startswith("> go "):
                    end = index + 1
                    while transcript[end].startswith("< "):
                        end += 1
                    context = (value, fen, multipv)
                    cls.searches[context, line[2:]] = transcript[index + 1:end]
                    cls.first_searches.setdefault(context, (name, transcript, end))

    @classmethod
    def make_root(cls, value, fen):
        directories = [ranks.ROOT / name for name in ranks.PATHS[value][0]]
        witnesses = ranks.search.Witnesses(cls.probe, directories[::-1])
        cls.addClassCleanup(witnesses.tablebase.close)
        tables = ranks.reference.Tables(directories)
        cls.addClassCleanup(tables.tablebase.close)
        return ranks.Root(fen, witnesses, tables, directories, witnesses)

    def test_staged_lists(self):
        rows = staged_rows("syzygy-generator-lists.tsv")
        self.assertEqual(len(rows), 12)
        self.assertEqual(sum(row["generator"] == "refuses" for row in rows), 11)
        for row in rows:
            command = "go depth 1 searchmoves " + row["list"]
            with self.subTest(command=command):
                if row["generator"] == "refuses":
                    self.assert_missing_wdl(command, row["move"], row["table"])
                else:
                    self.assertEqual(row["generator"], "derives")
                    self.assertEqual("> " + command, self.go)
                    self.assertEqual(ranks.expected(self.root, command, 1, []), self.records)

    def assert_missing_wdl(self, command, move, table):
        account = ["earlier search"]
        with self.assertRaises(SystemExit) as refused:
            ranks.expected(self.root, command, 1, account)
        self.assertIn(command, str(refused.exception))
        self.assertRegex(str(refused.exception), rf"eligible root move {re.escape(move)}: "
                         rf"missing WDL table {re.escape(table)}\.rtbw\b")
        self.assertEqual(account, ["earlier search"])

    def test_first_missing_wdl_follows_list_order(self):
        singletons = [row for row in staged_rows("syzygy-generator-lists.tsv")
                      if row["generator"] == "refuses" and row["list"] == row["move"]]
        self.assertEqual(len(singletons), 5)
        for first, second in permutations(singletons, 2):
            command = f"go depth 1 searchmoves {first['move']} {second['move']}"
            with self.subTest(command=command):
                self.assert_missing_wdl(command, first["move"], first["table"])

    def test_staged_commands(self):
        self.assertEqual(len(self.commands), 18)
        self.assertEqual([row["why"] for row in self.commands].count("syntax"), 12)
        roots = {}
        for row in self.commands:
            value, fen, multipv = row["SyzygyPath"], row["root"], int(row["MultiPV"])
            command = row["command"]
            with self.subTest(command=command):
                if (value, fen) not in roots:
                    roots[value, fen] = self.make_root(value, fen)
                root = roots[value, fen]
                account = ["earlier search"]
                if row["generator"] == "derives":
                    staged = self.searches[(value, fen, multipv), command]
                    self.assertEqual(ranks.expected(root, command, multipv, account), staged)
                else:
                    with self.assertRaisesRegex(SystemExit, self.refusal(row)):
                        ranks.expected(root, command, multipv, account)
                    self.assertEqual(account, ["earlier search"])

    def refusal(self, row):
        if row["why"] == "syntax":
            return re.escape(repr(row["command"])) + ": unsupported go syntax"
        self.assertEqual(row["why"], "wdl")
        # The same refusal is also staged in syzygy-generator-lists.tsv.
        return "eligible root move a5c7: missing WDL table KRBvKQ"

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
            # Keep an eligible move with a witness result and give its child
            # the independent control position and scratch WDL files.
            command = self.go[2:]
            move = chess.Move.from_uci(command.split()[-1])
            with (patch.dict(self.root.children, {move: board}),
                  patch.object(self.root, "directories", [path])):
                self.assert_missing_wdl(command, f"{move.uci()} after a7b8", "KQvKR")
            (path / "KQvKR.rtbz").touch()
            self.assertEqual(ranks.missing_wdl(board, [path]), missing)
            (path / "KQvKR.rtbz").unlink()
            (path / "KQvKR.rtbw").touch()
            self.assertIsNone(ranks.missing_wdl(board, [path]))
        self.assertIsNone(ranks.missing_wdl(chess.Board("7k/8/8/8/8/8/8/K7 w - - 0 1"), []))

    def test_refusal_leaves_no_output(self):
        for row in self.commands:
            if row["generator"] != "refuses":
                continue
            context = (row["SyzygyPath"], row["root"], int(row["MultiPV"]))
            name, transcript, end = self.first_searches[context]
            command = row["command"]
            with tempfile.TemporaryDirectory() as directory:
                path = Path(directory)
                output = path / "syzygy-reference.txt"
                session = path / name
                session.write_text("\n".join(
                    [*transcript[:end], "> " + command, *transcript[end:]]) + "\n")
                sessions = {**self.sessions, name: session}
                with (patch.object(ranks, "HERE", path),
                      patch.object(ranks, "session_path", sessions.__getitem__),
                      patch.object(sys, "argv", [str(HERE / "syzygy-ranks.py"), self.probe])):
                    for previous in (None, b"previous reference\n"):
                        with self.subTest(command=command, previous=previous):
                            if previous is not None:
                                output.write_bytes(previous)
                            with patch.object(ranks, "expected", wraps=ranks.expected) as derive:
                                with self.assertRaisesRegex(SystemExit, self.refusal(row)):
                                    ranks.main()
                            if row["why"] == "syntax":
                                derive.assert_not_called()
                            else:
                                self.assertGreater(derive.call_count, 1)
                            self.assertEqual(output.read_bytes() if output.exists() else None,
                                             previous)

    def test_existing_reference(self):
        expected = (HERE / "syzygy-reference.txt").read_bytes()
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            stdout = io.StringIO()
            with (patch.object(ranks, "HERE", path),
                  patch.object(ranks, "session_path", self.sessions.__getitem__),
                  patch.object(sys, "argv", [str(HERE / "syzygy-ranks.py"), self.probe]),
                  contextlib.redirect_stdout(stdout)):
                ranks.main()
            self.assertEqual(stdout.getvalue(),
                             "wrote syzygy-reference.txt: 4 roots, 23 searches\n")
            self.assertEqual((path / "syzygy-reference.txt").read_bytes(), expected)

    def test_staged_send_bytes(self):
        rows = staged_rows("syzygy-generator-send-bytes.tsv")
        self.assertEqual(len(rows), 12)
        self.assertEqual(sum(row["generator"] == "refuses" for row in rows), 10)
        source = self.sessions[PARTIAL].read_bytes()
        original = self.go.encode("ascii") + b"\n"
        self.assertEqual(source.count(b"\n" + original), 1)
        for row in rows:
            replacement = bytes.fromhex(row["bytes"])
            content = source.replace(b"\n" + original, b"\n" + replacement, 1)
            for previous in (None, b"previous reference\n"):
                with self.subTest(case=row["case"], previous=previous):
                    self.assert_session_bytes({PARTIAL: content}, previous, row["generator"])

    def test_staged_send_records(self):
        cases = {}
        for row in staged_rows("syzygy-generator-records.tsv"):
            cases.setdefault(row["case"], []).append(row)
        self.assertEqual(len(cases), 8)
        self.assertEqual(sum(rows[0]["generator"] == "refuses" for rows in cases.values()), 7)
        for case, rows in cases.items():
            outcome, named = rows[0]["generator"], rows[0]["names"]
            changes = {}
            later = []
            for row in rows:
                self.assertEqual((row["generator"], row["names"]), (outcome, named))
                name = row["session"]
                if name not in changes:
                    changes[name] = self.sessions[name].read_bytes().splitlines(keepends=True)
                lines = changes[name]
                original = row["line"].encode("utf-8") + b"\n"
                self.assertEqual(lines.count(original), 1)
                replacement = bytes.fromhex(row["bytes"])
                lines[lines.index(original)] = replacement
                if len(rows) > 1:
                    command = replacement.removeprefix(b"> ").removesuffix(b"\n").decode("ascii")
                    if command != named:
                        later.append(command)

            diagnostic = re.escape(named) if named != "-" else "nothing written"
            if case == "tab-in-position":
                # The send-command check would also reject this prefix.
                diagnostic = "unsupported send record"
            elif case == "cr-cr-lf":
                diagnostic = "lone CR"
            contents = {name: b"".join(lines) for name, lines in changes.items()}
            for previous in (None, b"previous reference\n"):
                with self.subTest(case=case, previous=previous):
                    self.assert_session_bytes(contents, previous, outcome, diagnostic, later)

    def test_lone_cr_at_end_of_session(self):
        source = self.sessions[PARTIAL].read_bytes()
        for content in (source.removesuffix(b"\n") + b"\r", source + b"# comment\r"):
            with self.subTest(line=content.split(b"\n")[-1]):
                self.assert_session_bytes({PARTIAL: content}, None, "refuses", "lone CR")

    def assert_session_bytes(self, contents, previous, outcome, diagnostic="nothing written",
                             later=()):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            sessions = dict(self.sessions)
            for name, content in contents.items():
                session = path / name
                session.write_bytes(content)
                sessions[name] = session
            output = path / "syzygy-reference.txt"
            if previous is not None:
                output.write_bytes(previous)
            stdout = io.StringIO()
            with (patch.object(ranks, "HERE", path),
                  patch.object(ranks, "session_path", sessions.__getitem__),
                  patch.object(sys, "argv", [str(HERE / "syzygy-ranks.py"), self.probe]),
                  patch.object(ranks, "expected", wraps=ranks.expected) as derive,
                  contextlib.redirect_stdout(stdout)):
                if outcome == "refuses":
                    with self.assertRaisesRegex(SystemExit, diagnostic) as refused:
                        ranks.main()
                    for command in later:
                        self.assertNotIn(command, str(refused.exception))
                    derive.assert_not_called()
                    self.assertEqual(output.read_bytes() if output.exists() else None, previous)
                else:
                    self.assertEqual(outcome, "derives")
                    ranks.main()
                    self.assertEqual(derive.call_count, 23)
                    self.assertEqual(stdout.getvalue(),
                                     "wrote syzygy-reference.txt: 4 roots, 23 searches\n")
                    self.assertEqual(output.read_bytes(), (HERE / output.name).read_bytes())


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    GeneratorCheck.probe = str(Path(sys.argv.pop(1)).resolve(strict=True))
    unittest.main()

"""sessions.py refuses --evaluation=tables wherever the switch stands.

Written by fisher-b2e.2 on 2026-12-05, after the final review of #271 found
that a switch after the first session path was read as a session: the run
wrote that session by material, then failed opening the switch as a file.
scripts/check runs this with the system Python, which has no python-chess:
sessions.py must refuse before it imports anything, so a refusal is the only
way to print the message these tests look for.

    python3 -I expectations/past-the-horizon/test-sessions.py
"""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
SESSIONS = HERE / "sessions.py"
UCI = HERE.parent / "uci"
REFUSAL = "restaging sessions with the tables is fisher-b2e.3's work"


class RefusesTheTables(unittest.TestCase):
    def run_sessions(self, arguments):
        with tempfile.TemporaryDirectory() as out:
            written = Path(out) / "written"
            command = [sys.executable, "-I", str(SESSIONS)]
            command += [a.replace("{out}", str(written)) for a in arguments]
            result = subprocess.run(command, cwd=UCI, capture_output=True, text=True)
            files = sorted(p for p in Path(out).rglob("*") if p.is_file())
        return result, files

    def assert_refused(self, arguments):
        result, files = self.run_sessions(arguments)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(REFUSAL, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertEqual(files, [], "a session was written before the refusal")

    def test_a_switch_after_the_sessions_is_refused_before_anything_is_written(self):
        self.assert_refused(["../searchmoves", "--write={out}",
                             "multipv/finished-depths.uci", "--evaluation=tables"])

    def test_a_switch_between_the_sessions_is_refused(self):
        self.assert_refused(["../searchmoves", "--write={out}", "mate-in-one.uci",
                             "--evaluation=tables", "multipv/finished-depths.uci"])

    def test_a_switch_before_the_reference_directory_is_refused(self):
        self.assert_refused(["--evaluation=tables", "../searchmoves", "--write={out}",
                             "multipv/finished-depths.uci"])

    def test_a_switch_before_the_sessions_is_refused(self):
        self.assert_refused(["../searchmoves", "--evaluation=tables", "--write={out}",
                             "multipv/finished-depths.uci"])

    def test_any_evaluation_other_than_material_is_refused(self):
        self.assert_refused(["../searchmoves", "multipv/finished-depths.uci",
                             "--evaluation=material", "--evaluation=pesto"])


if __name__ == "__main__":
    unittest.main()

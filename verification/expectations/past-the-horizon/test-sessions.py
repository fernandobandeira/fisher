"""sessions.py refuses --evaluation=tables wherever the switch stands.

Written by fisher-b2e.2 on 2026-12-05, after the final review of #271 found
that a switch after the first session path was read as a session: the run
wrote that session by material, then failed opening the switch as a file.
The review of 03152e1 found the same with `--evaluation tables` (a space,
not `=`), which also overwrote a session already written: every argument
that starts with --evaluation and is not exactly --evaluation=material is
refused.
scripts/check runs this with the system Python, which has no python-chess:
sessions.py must refuse before it imports anything, so a refusal is the only
way to print the message these tests look for.

    python3 -I verification/expectations/past-the-horizon/test-sessions.py
"""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
SESSIONS = HERE / "sessions.py"
UCI = HERE.parent / "uci/sessions"
REFUSAL = "restaging sessions with the tables is fisher-b2e.3's work"


class RefusesTheTables(unittest.TestCase):
    def run_sessions(self, arguments, existing=None):
        """Runs sessions.py from verification/expectations/uci/sessions/ with `{out}` standing for a
        fresh output directory, in which `existing` (a path and its bytes) is
        written first. Returns the result and every file left there, with its
        bytes."""
        with tempfile.TemporaryDirectory() as out:
            written = Path(out) / "written"
            if existing:
                path, data = existing
                (written / path).parent.mkdir(parents=True)
                (written / path).write_bytes(data)
            command = [sys.executable, "-I", str(SESSIONS)]
            command += [a.replace("{out}", str(written)) for a in arguments]
            result = subprocess.run(command, cwd=UCI, capture_output=True, text=True)
            files = {p.relative_to(written).as_posix(): p.read_bytes()
                     for p in Path(out).rglob("*") if p.is_file()}
        return result, files

    def assert_refused(self, arguments, existing=None):
        result, files = self.run_sessions(arguments, existing)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(REFUSAL, result.stderr)
        self.assertEqual(result.stdout, "")
        expected = {existing[0]: existing[1]} if existing else {}
        self.assertEqual(files, expected, "the output directory changed before the refusal")

    def test_a_switch_after_the_sessions_is_refused_before_anything_is_written(self):
        self.assert_refused(["../../searchmoves", "--write={out}",
                             "multipv/finished-depths.uci", "--evaluation=tables"])

    def test_a_switch_between_the_sessions_is_refused(self):
        self.assert_refused(["../../searchmoves", "--write={out}", "mate-in-one.uci",
                             "--evaluation=tables", "multipv/finished-depths.uci"])

    def test_a_switch_before_the_reference_directory_is_refused(self):
        self.assert_refused(["--evaluation=tables", "../../searchmoves", "--write={out}",
                             "multipv/finished-depths.uci"])

    def test_a_switch_before_the_sessions_is_refused(self):
        self.assert_refused(["../../searchmoves", "--evaluation=tables", "--write={out}",
                             "multipv/finished-depths.uci"])

    def test_a_bare_switch_with_its_value_apart_is_refused_and_leaves_a_written_session_alone(self):
        self.assert_refused(
            ["../../searchmoves", "--write={out}", "multipv/finished-depths.uci",
             "--evaluation", "tables"],
            existing=("multipv/finished-depths.uci", b"written before this run\n"))

    def test_a_bare_switch_alone_is_refused(self):
        self.assert_refused(["../../searchmoves", "--write={out}", "--evaluation",
                             "multipv/finished-depths.uci"])

    def test_a_bare_switch_before_the_reference_directory_is_refused(self):
        self.assert_refused(["--evaluation", "material", "../../searchmoves",
                             "multipv/finished-depths.uci"])

    def test_a_switch_spelled_otherwise_is_refused(self):
        self.assert_refused(["../../searchmoves", "multipv/finished-depths.uci",
                             "--evaluations=material"])

    def test_any_evaluation_other_than_material_is_refused(self):
        self.assert_refused(["../../searchmoves", "multipv/finished-depths.uci",
                             "--evaluation=material", "--evaluation=pesto"])


if __name__ == "__main__":
    unittest.main()

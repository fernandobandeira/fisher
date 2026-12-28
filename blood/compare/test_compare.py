"""Regression checks for the comparison runner. Run with python3 -B -m unittest discover."""

import json
import os
from pathlib import Path
from selectors import DefaultSelector, EVENT_READ
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

from capture_uci import Session
from common import CARGO, Evidence
from compare import bench_signature, check_bench, normalized_reply, require_equal, rules_cases
from development import check_test


class BenchTests(unittest.TestCase):
    def test_matching_totals_cannot_hide_different_positions(self):
        rust = bench_signature("Position 1: 20\nPosition 2: 30\nNodes searched  : 50\n", 2)
        blood = bench_signature("Position 1: 21\nPosition 2: 29\nNodes searched  : 50\n", 2)
        with self.assertRaisesRegex(ValueError, "position 1"):
            require_equal(rust, blood, "bench position")

    def test_malformed_reports_are_rejected(self):
        for output in (
            "Position 1: 20\nNodes searched  : 21\n",
            "Nodes searched  : 20\n",
            "Position 2: 20\nNodes searched  : 20\n",
            "Position 1: 20\nNodes searched  : 20\nNodes searched  : 20\n",
        ):
            with self.subTest(output=output), self.assertRaises(ValueError):
                bench_signature(output, 1)

    def test_stderr_only_counts_fail_and_both_streams_are_kept(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            engine = root / "candidate"
            counts = "Position 1: 20\nNodes searched  : 20\n"
            engine.write_text(f"#!/bin/sh\nprintf '%s' '{counts}' >&2\n", encoding="ascii")
            engine.chmod(0o700)
            evidence = Evidence(root / "evidence", "bench")
            with patch("compare.perft_cases", return_value=[("start", {})]):
                with self.assertRaisesRegex(ValueError, "candidate bench stdout"):
                    check_bench(evidence, root, {"candidate": engine}, 1)
            record = json.loads((evidence.directory / "commands.jsonl").read_text())
            self.assertEqual((evidence.directory / record["stdout"]).read_bytes(), b"")
            self.assertEqual((evidence.directory / record["stderr"]).read_text(), counts)

    def test_controlled_measurement_must_match_default_even_if_both_engines_agree(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            engine = root / "engine"
            engine.write_text("#!/bin/sh\nprintf 'Position 1: 21\\nNodes searched  : 21\\n'\n")
            engine.chmod(0o700)
            evidence = Evidence(root / "evidence", "check")
            evidence.manifest["bench"] = {"nodes_by_position": [20]}
            with patch("compare.perft_cases", return_value=[("start", {})]):
                with self.assertRaisesRegex(ValueError, "rust bench position 1"):
                    check_bench(evidence, root, {"rust": engine, "candidate": engine}, 1, controlled=True)
            self.assertNotIn("controlled_bench", evidence.manifest)


class EvidenceTests(unittest.TestCase):
    def test_build_overrides_are_removed_without_recording_ambient_values(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            variables = (
                "BLOOD_CPU", "RUSTFLAGS", "CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS",
                "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
            )
            with patch.dict(os.environ, dict.fromkeys(variables, "ambient-value")):
                evidence = Evidence(root / "evidence", "bench")
                self.assertEqual(evidence.environment["BLOOD_TOOLCHAIN_AUTO"], "0")
                self.assertEqual(evidence.environment["BLOOD_OFFLINE"], "1")
                for label, overrides in (("default", {}), ("controlled", {"BLOOD_CPU": "generic"})):
                    result = evidence.run(label, [
                        sys.executable, "-c",
                        "import json, os, sys; print(json.dumps({k: os.getenv(k) for k in sys.argv[1:]}))",
                        *variables,
                    ], root, overrides=overrides)
                    self.assertEqual(json.loads(result.stdout), {key: overrides.get(key) for key in variables})
            self.assertNotIn("ambient-value", (evidence.directory / "commands.jsonl").read_text())
            self.assertNotIn("ambient-value", (evidence.directory / "manifest.json").read_text())
            self.assertTrue(set(variables) <= set(evidence.manifest["ignored_environment_names"]))

    def test_external_cargo_config_is_rejected_before_cargo_runs(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            cargo_home = root / "cargo-home"
            cargo_home.mkdir()
            (cargo_home / "config.toml").write_text("[build]\nrustflags = ['config-value']\n")
            with patch.dict(os.environ, {"CARGO_HOME": str(cargo_home)}):
                evidence = Evidence(root / "evidence", "bench")
                with self.assertRaisesRegex(ValueError, "external Cargo config"):
                    evidence.run("cargo", [*CARGO, "--version"], root)
            self.assertFalse((evidence.directory / "commands.jsonl").exists())

    def test_timeout_kills_the_process_group(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            fifo = root / "worker"
            os.mkfifo(fifo)
            command = [
                "/bin/sh", "-c",
                '(printf w; exec /bin/sleep 5) > "$1" & wait', "worker-parent", str(fifo),
            ]
            reader = os.open(fifo, os.O_NONBLOCK | os.O_RDONLY)
            try:
                evidence = Evidence(root / "evidence", "timeout")
                with self.assertRaises(subprocess.TimeoutExpired):
                    evidence.run("hung-command", command, root, timeout=1)
                record = json.loads((evidence.directory / "commands.jsonl").read_text())
                self.assertEqual(record["outcome"], "timeout")
                self.assertEqual(record["status"], -signal.SIGKILL)
                self.assertEqual(os.read(reader, 1), b"w")
                deadline = time.monotonic() + 1
                while True:
                    try:
                        self.assertEqual(os.read(reader, 1), b"")
                        break
                    except BlockingIOError:
                        self.assertLess(time.monotonic(), deadline, "descendant still holds the pipe open")
                        time.sleep(0.01)
            finally:
                os.close(reader)


class RulesTests(unittest.TestCase):
    def test_reads_published_perft_and_staged_legal_move_order(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            perft = root / "verification/expectations/perft"
            perft.mkdir(parents=True)
            order = perft.parent / "legal-move-order"
            order.mkdir()
            fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
            child = "rnbqkbnr/pppppppp/8/8/8/N7/PPPPPPPP/R1BQKBNR b KQkq - 1 1"
            (perft / "perft.epd").write_text(f"# Chessprogramming Perft Results\n{fen} ; D1 20\n")
            (order / "moves.tsv").write_text(
                f"position\tstart\t{fen}\t463b96181691fc9c\t1\n"
                f"move\tb1a3\t{child}\t0\n"
            )
            cases = list(rules_cases(root, 1))
            self.assertEqual(cases[0], ("perft 1", ["1", fen], ["20"]))
            self.assertEqual(cases[1], (
                "start", ["moves", fen], [f"{fen}\t5060803636482931868", f"b1a3\t{child}\t0"],
            ))


class UciTests(unittest.TestCase):
    def test_timing_fields_vary_but_score_and_nodes_do_not(self):
        left = normalized_reply("info depth 1 multipv 1 score cp 36 nodes 20 nps 20000 time 1 pv g1f3")
        right = normalized_reply("info depth 1 multipv 1 score cp 36 nodes 20 nps 10000 time 2 pv g1f3")
        self.assertEqual(left, right)
        self.assertIn("score cp 36 nodes 20", right)
        self.assertEqual(normalized_reply("info string time 20"), "info string time 20")

    def test_extra_lines_at_readiness_boundaries_and_after_quit(self):
        script = r"""
import sys

for line in sys.stdin:
    if line == "isready\n":
        print("readyok", flush=True)
    elif line.startswith("go "):
        print("bestmove g1f3", flush=True)
        if sys.argv[1] != "quit":
            print("bestmove g1f3", flush=True)
    elif line == "quit\n":
        print("info string unsolicited", flush=True)
        break
"""
        for fault, boundary in (
            ("next search", "before starting position, nodes 1000"),
            ("final bestmove", "after the final bestmove"),
            ("quit", "after quit"),
        ):
            with self.subTest(fault=fault), subprocess.Popen(
                [sys.executable, "-c", script, fault],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            ) as process, DefaultSelector() as readable:
                try:
                    readable.register(process.stdout, EVENT_READ)
                    session = Session(process, readable)
                    session.search("starting position", "nodes 1000")
                    with self.assertRaisesRegex(ValueError, boundary):
                        if fault == "next search":
                            session.search("starting position", "nodes 1000")
                        else:
                            session.finish()
                finally:
                    if process.poll() is None:
                        process.kill()


class DevelopmentTests(unittest.TestCase):
    def test_cache_hit_is_not_forced_execution(self):
        report = json.dumps({
            "choices": [{
                "name": "compare.routine_edit", "cases": 1, "cached": True,
                "observation": {"ran": 1, "stop": "Complete"},
            }],
            "picked": 1, "omitted": 0, "skipped": 0, "refused": 0, "exit_code": 0,
            "passed": 1, "failed": 0, "cached": 1, "executed": 0,
        })
        self.assertEqual(check_test("blood", "default", 0, report, False), "cached verdict")
        with self.assertRaisesRegex(ValueError, "execution marker"):
            check_test("blood", "forced", 0, report, False)

    def test_compile_error_is_not_successful_fault_injection(self):
        with self.assertRaisesRegex(ValueError, "assertion"):
            check_test("rust", "forced", 101, "error: could not compile", True)


if __name__ == "__main__":
    unittest.main()

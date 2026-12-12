#!/usr/bin/env python3
"""Offline tests for live part provenance with the original runner log fixtures."""

from copy import deepcopy
import json
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

SCRIPTS = Path(__file__).resolve().parent
LIVE = runpy.run_path(str(SCRIPTS / "nightly-mutation-live"))
FIXTURE = runpy.run_path(str(SCRIPTS / "test-nightly-mutation-provenance.py"))
stamp = FIXTURE["stamp"]


class LiveParts(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.fixture = FIXTURE["Provenance"]()
        self.fixture.root = self.root
        self.fixture.source = self.root / "source"
        (self.fixture.source / "jobs").mkdir(parents=True)
        (self.fixture.source / "artifacts").mkdir()
        plan = self.fixture.plan = {
            "repository": FIXTURE["REPOSITORY"], "repository_id": 31, "head_branch": "main",
            "revision": FIXTURE["SHA"], "tree": "d" * 40, "run_id": FIXTURE["RUN"],
            "run_attempt": 1, "event": "push", "workflow_id": 21,
            "workflow_path": ".github/workflows/check.yml",
            "checkout_action": "b" * 40, "upload_action": "c" * 40,
            "step_numbers": {"checkout": 2, "execute": 5, "watchdog": 6, "upload": 7},
        }
        repository = {"id": 31, "full_name": plan["repository"]}
        self.fixture.attempt = {
            "id": plan["run_id"], "run_attempt": 1, "workflow_id": 21, "event": plan["event"],
            "path": plan["workflow_path"], "head_sha": plan["revision"], "head_branch": "main",
            "repository": repository, "head_repository": repository, "run_started_at": stamp(0),
            "status": "in_progress", "conclusion": None,
        }
        self.fixture.invocation = 0
        self.fixture.populate_parts(16)
        for job in self.fixture.jobs[3:]:
            job.update(status="queued", conclusion=None, started_at=None, completed_at=None, steps=[])
        for part in range(3, 16):
            (self.fixture.source / "jobs" / f"{101+part}.log").unlink()
            (self.fixture.source / "artifacts" / f"{201+part}.zip").unlink()
        self.fixture.artifacts = self.fixture.artifacts[:3]
        self.expected = deepcopy(self.fixture.plan)
        self.bounds = {"selected_at": "2026-12-01T00:59:59Z", "attempt_started_at": stamp(0),
                       "first_execution_at": stamp(10), "acquired_at": stamp(55),
                       "attempt_ended_at": None, "attempt_conclusion": None}

    def verify(self):
        args, output = self.fixture.prepare_invocation(job_pages=True)
        parts = LIVE["verify_parts"](*(Path(path) for path in args[1:]),
                                     expected_plan=self.expected, bounds=self.bounds)
        accepted = [p for p, record in parts.items() if not record["reasons"]]
        attested = json.loads((output / "attestation.json").read_bytes())
        evidence = json.loads((output / "evidence.json").read_bytes())
        self.assertEqual(attested["verified_parts"], accepted)
        self.assertEqual(evidence["parts"]["0"]["job_id"], 101)
        self.assertEqual({path.name for path in (output / "reports").iterdir()},
                         {f"mutation-part-{part}" for part in accepted})
        return parts, accepted

    def test_live_ignores_missing_or_stale_aggregate_clock(self):
        for updated in (None, stamp(5)):
            with self.subTest(updated_at=updated):
                if updated:
                    self.fixture.attempt["updated_at"] = updated
                parts, accepted = self.verify()
                self.assertEqual(accepted, [0, 1, 2])
                self.assertIn("Unexpected status", parts[3]["reasons"][0])
                args, output = self.fixture.prepare_invocation()
                original = subprocess.run([sys.executable, "-I", "-B", *args], capture_output=True)
                self.assertEqual(original.returncode, 2)
                self.assertIn(b"Unexpected status", original.stderr)
                self.assertFalse(output.exists())

    def test_job_window_and_step_conclusion_reject_only_affected_part(self):
        job = self.fixture.jobs[1]
        job["completed_at"] = stamp(56)
        parts, accepted = self.verify()
        self.assertEqual(accepted, [0, 2])
        self.assertIn("outside the selected attempt", parts[1]["reasons"][0])
        job["completed_at"] = stamp(50)
        for step in (1, 3):
            job["steps"][step]["conclusion"] = "failure"
            self.assertEqual(self.verify()[1], [0, 2])
            job["steps"][step]["conclusion"] = "success"

    def test_unverified_upload_and_malformed_watchdog_are_isolated(self):
        for payload in ('{"scenario":' + "[" * 1500 + "null" + "]" * 1500
                        + ',"executable":"witness","baseline":false}',
                        '{"scenario":null,"executable":"witness","baseline":' + "9" * 12000 + "}",
                        '{"scenario":null,"executable":'):
            report = dict(FIXTURE["REPORT"])
            report["memory-kills.log"] = (
                "Mutation watchdog killed witness (PID 1, memory 1 KiB) with SIGKILL. "
                "per-process limit 1 KiB, combined memory 1 KiB.\t" + payload + "\n"
            ).encode()
            self.fixture.write_zip(1, report.items())
            parts, accepted = self.verify()
            self.assertEqual(accepted, [0, 2])
            self.assertIn("malformed watchdog payload", parts[1]["reasons"][0])
        (self.fixture.source / "artifacts/202.zip").unlink()
        self.assertEqual(self.verify()[1], [0, 2])

    def test_watchdog_kill_requires_a_payload_with_or_without_newline(self):
        message = (b"Mutation watchdog killed witness (PID 1, memory 1 KiB) with SIGKILL. "
                   b"per-process limit 1 KiB, combined memory 1 KiB.")
        for suffix in (b"", b"\n", b"\t", b"\t\n"):
            with self.subTest(suffix=suffix):
                report = {**FIXTURE["REPORT"], "memory-kills.log": message + suffix}
                self.fixture.write_zip(1, report.items())
                parts, accepted = self.verify()
                self.assertEqual(accepted, [0, 2])
                self.assertIn("malformed watchdog payload", parts[1]["reasons"][0])

    def test_watchdog_log_must_exist_and_can_have_no_kill_records(self):
        report = dict(FIXTURE["REPORT"])
        for log in (b"", b"watchdog diagnostic\tno process attribution\n"):
            with self.subTest(log=log):
                report["memory-kills.log"] = log
                self.fixture.write_zip(1, report.items())
                self.assertEqual(self.verify()[1], [0, 1, 2])

        del report["memory-kills.log"]
        self.fixture.write_zip(1, report.items())
        parts, accepted = self.verify()
        self.assertEqual(accepted, [0, 2])
        self.assertIn("ZIP lacks required report files", parts[1]["reasons"][0])

    def test_selection_bounds_and_queued_job_completeness(self):
        def rejected(reason):
            args, output = self.fixture.prepare_invocation()
            with self.assertRaisesRegex(ValueError, reason):
                LIVE["verify_parts"](*(Path(path) for path in args[1:]),
                                     expected_plan=self.expected, bounds=self.bounds)
            self.assertFalse((output / "attestation.json").exists())

        self.fixture.plan["tree"] = "e" * 40
        rejected("independent selection")
        self.fixture.plan["tree"] = self.expected["tree"]
        self.bounds["first_execution_at"] = stamp(56)
        rejected("out of order")
        self.bounds["first_execution_at"] = stamp(10)
        self.fixture.jobs.pop(3)
        rejected("omit a planned job")

    def test_selection_can_follow_attempt_start_but_must_precede_execution(self):
        self.bounds["selected_at"] = stamp(1)
        self.assertEqual(self.verify()[1], [0, 1, 2])
        self.bounds["first_execution_at"] = None
        parts, accepted = self.verify()
        self.assertEqual(accepted, [])
        self.assertIn("independent first-execution bound", parts[0]["reasons"][0])

    def test_terminal_end_is_independently_bound(self):
        self.fixture.attempt.update(status="completed", conclusion="cancelled", updated_at=stamp(5))
        self.bounds.update(attempt_ended_at=stamp(51), attempt_conclusion="cancelled")
        self.assertEqual(self.verify()[1], [0, 1, 2])
        self.bounds["attempt_ended_at"] = stamp(49)
        self.assertEqual(self.verify()[1], [])


if __name__ == "__main__":
    unittest.main()

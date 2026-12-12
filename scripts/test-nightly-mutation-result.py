#!/usr/bin/env python3
"""Offline fixtures for the nightly mutation result."""

import argparse
from contextlib import ExitStack, nullcontext
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
from io import StringIO
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts/nightly-mutation-result"
REVISION = "a" * 40
TREE = "b" * 40
DIFF = "--- old\n+++ new\n@@ -1 +1 @@\n-old\n+new\n"


def load_script(name, path):
    loader = SourceFileLoader(name, str(path))
    module = module_from_spec(spec_from_loader(name, loader))
    loader.exec_module(module)
    return module


def write_json(path, value):
    path.write_text(json.dumps(value))


class NightlyResultTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.nightly = load_script("nightly_mutation_result", SCRIPT)
        cls.guard = cls.nightly.load_guard(ROOT)

    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.artifacts = self.root / "artifacts"
        self.artifacts.mkdir()
        self.attestation = self.root / "attempt.json"
        self.metadata = {
            "revision": REVISION,
            "run_id": 91,
            "run_attempt": 2,
            "part_count": 2,
            "verified_parts": [0, 1],
        }
        self.options = argparse.Namespace(
            revision=REVISION, run_id=91, run_attempt=2, checkout=self.root,
            artifacts=self.artifacts, attempt=self.attestation,
        )
        self.mutants = [
            {"name": name, "file": "crates/fixture/src/lib.rs", "package": "fixture",
             "replacement": replacement, "function": {
                 "function_name": "witness",
                 "span": {"start": {"line": 1, "column": 1}, "end": {"line": 1, "column": 16}},
             }, "diff": DIFF}
            for name, replacement in (("first mutant", "new"), ("second mutant", "other"))
        ]
        self.registry = []
        self.log = StringIO()
        source = self.root / self.mutants[0]["file"]
        source.parent.mkdir(parents=True)
        source.write_text("fn witness() {}\n")

    def part(self, number, summary="CaughtMutant", *, mutant=None):
        mutant = dict(self.mutants[number] if mutant is None else mutant)
        diff = mutant.pop("diff")
        path = self.artifacts / f"mutation-part-{number}"
        self.guard.write_test_part(path, mutant, summary)
        write_json(path / "mutants.json", [{**mutant, "diff": diff}])
        (path / "change.diff").write_text(diff)
        report_path = path / "outcomes.json"
        report = json.loads(report_path.read_text())
        report["outcomes"][0]["diff_path"] = None
        if summary == "Timeout":
            report["outcomes"][1]["phase_results"][-1]["process_status"] = "Timeout"
        write_json(report_path, report)
        return path

    def reviewed(self, number, *, stale=False):
        mutant = self.mutants[number]
        digest = self.guard.proof_digest("fn witness() {}", [])
        self.registry.append({
            "file": mutant["file"], "function": "witness", "replacement": mutant["replacement"],
            "site": self.guard.mutation_site(mutant["diff"]), "proof": "Reviewed fixture",
            "function_sha256": "0" * 64 if stale else digest,
        })

    def command(self, command, **_):
        if command[:2] == ["cargo", "mutants"] and "--list" in command:
            return json.dumps(self.mutants).encode()
        if command[:2] == ["cargo", "metadata"]:
            return json.dumps({
                "workspace_members": ["fixture"],
                "packages": [{"id": "fixture", "name": "fixture",
                              "manifest_path": str(self.root / "crates/fixture/Cargo.toml")}],
                "resolve": {"nodes": [{"id": "fixture", "deps": []}]},
            }).encode()
        raise AssertionError(command)

    def verdict(self, *, checkout=(REVISION, TREE), bindings_error=None):
        write_json(self.attestation, self.metadata)
        config = self.root / self.guard.CONFIG
        config.parent.mkdir(exist_ok=True)
        write_json(config, {"equivalent": self.registry})
        with ExitStack() as patches:
            patches.enter_context(patch.object(self.nightly, "checkout_identity", return_value=checkout))
            patches.enter_context(patch.object(self.guard, "ROOT", self.root))
            patches.enter_context(patch.object(self.guard, "check_version"))
            patches.enter_context(patch.object(self.guard, "heavy_check_lock", nullcontext))
            patches.enter_context(patch.object(self.guard, "check_output", side_effect=self.command))
            patches.enter_context(patch.object(
                self.guard, "file_bindings", side_effect=bindings_error,
                return_value={self.mutants[0]["file"]: []},
            ))
            return self.nightly.evaluate(self.options, self.guard, self.log)

    def assert_verdict(self, status, reason=None, **kwargs):
        result = self.verdict(**kwargs)
        self.assertEqual(result["status"], status, result)
        self.assertEqual(result["revision"], REVISION)
        self.assertEqual(result["run_id"], 91)
        self.assertEqual(result["run_attempt"], 2)
        if reason is not None:
            self.assertIn(reason, "\n".join(result["reasons"]))
        return result

    def test_full_pass_runs_original_reconciliation_and_watchdog_report(self):
        self.part(0)
        self.part(1, "MissedMutant")
        self.reviewed(1)
        result = self.assert_verdict("passed")
        self.assertEqual(result["tree"], TREE)
        self.assertEqual(result["verified_parts"], [0, 1])
        self.assertIn("Verified 2 mutants across 2 parts", self.log.getvalue())
        self.assertIn("1 equivalent", self.log.getvalue())
        self.assertIn("Mutation watchdog kills", self.log.getvalue())

    def test_surviving_mutant_in_valid_part_wins_over_missing_part(self):
        self.part(0, "MissedMutant")
        result = self.assert_verdict("failed", "first mutant survived")
        self.assertEqual(result["verified_parts"], [0])
        self.assertIn("mutation-part-1", "\n".join(result["reasons"]))

    def test_reviewed_mutant_caught_in_valid_part_wins_over_missing_part(self):
        self.part(0)
        self.reviewed(0)
        self.assert_verdict("failed", "no longer survives")

    def test_missing_part_does_not_claim_an_unrun_equivalent_disappeared(self):
        self.part(0)
        self.reviewed(1)
        result = self.assert_verdict("unknown", "mutation-part-1")
        self.assertNotIn("no longer exists", "\n".join(result["reasons"]))

    def test_full_verification_rejects_a_missing_reviewed_site(self):
        self.part(0)
        self.part(1)
        self.reviewed(1)
        self.registry[0]["replacement"] = "absent from inventory"
        self.assert_verdict("failed", "no longer exists")

    def test_stale_reviewed_survivor_is_a_guard_failure(self):
        self.part(0, "MissedMutant")
        self.reviewed(0, stale=True)
        self.assert_verdict("failed", "after its enclosing function or file bindings changed")
        self.part(1)
        self.assert_verdict("failed", "after its enclosing function or file bindings changed")

    def test_stale_dependency_fails_a_verified_reviewed_survivor(self):
        self.part(0, "MissedMutant")
        self.reviewed(0)
        self.registry[0]["dependencies"] = [{
            "file": self.mutants[0]["file"], "file_sha256": "0" * 64,
        }]
        self.assert_verdict("failed", "has a stale proof")

    def test_mutant_timeout_is_a_guard_failure(self):
        self.part(0, "Timeout")
        self.assert_verdict("failed", "first mutant timed out")

    def test_caller_must_attest_successful_execution_and_upload(self):
        self.part(0, "MissedMutant")
        self.metadata["verified_parts"] = [1]
        self.assert_verdict("unknown", "mutation-part-0")

    def test_rejects_wrong_revision_attempt_and_source(self):
        self.part(0, "MissedMutant")
        self.metadata["revision"] = "c" * 40
        self.assert_verdict("unknown", "attestation")
        self.metadata["revision"] = REVISION
        self.metadata["run_id"] = 18
        self.assert_verdict("unknown", "attestation")
        self.metadata["run_id"] = 91
        self.metadata["run_attempt"] = 1
        self.assert_verdict("unknown", "attestation")
        self.metadata["run_attempt"] = 2
        self.assert_verdict("unknown", "checkout", checkout=("c" * 40, TREE))

    def test_duplicate_attestation_does_not_verify_that_part(self):
        self.part(0, "MissedMutant")
        self.part(1)
        self.metadata["verified_parts"] = [0, 0, 1]
        self.assert_verdict("unknown", "mutation-part-0")

    def test_unrelated_part_and_changed_full_diff_are_unknown(self):
        self.part(0, "MissedMutant", mutant=self.mutants[1])
        self.assert_verdict("unknown", "unexpected mutants")
        self.part(0, "MissedMutant", mutant={**self.mutants[0], "diff": DIFF + "+different\n"})
        self.assert_verdict("unknown", "unexpected mutants")

    def test_part_infrastructure_does_not_become_survivor_evidence(self):
        path = self.part(0, "MissedMutant")
        report_path = path / "outcomes.json"
        report = json.loads(report_path.read_text())
        report["end_time"] = None
        write_json(report_path, report)
        self.assert_verdict("unknown", "report is incomplete")
        self.part(0, "MissedMutant")
        (path / "scenario.log").write_text("nextest setup failed\n")
        self.assert_verdict("unknown", "nextest test summary")
        self.part(0, "MissedMutant")
        (path / self.guard.KILL_LOG).unlink()
        self.assert_verdict("unknown", self.guard.KILL_LOG)

    def test_report_cannot_read_another_directory_for_its_logs(self):
        path = self.part(0, "MissedMutant")
        report_path = path / "outcomes.json"
        report = json.loads(report_path.read_text())
        (path / "scenario.log").rename(self.artifacts / "other.log")
        report["outcomes"][1]["log_path"] = "../other.log"
        write_json(report_path, report)
        self.assert_verdict("unknown", "outside its part directory")

    def test_separate_proof_infrastructure_preserves_confirmed_survivor(self):
        self.part(0, "MissedMutant")
        self.part(1, "MissedMutant")
        self.reviewed(1)
        unavailable = subprocess.CalledProcessError(1, ["cargo", "run"])
        self.assert_verdict("failed", "first mutant survived", bindings_error=unavailable)
        self.part(0)
        self.assert_verdict("unknown", "reconciliation", bindings_error=unavailable)


if __name__ == "__main__":
    unittest.main()

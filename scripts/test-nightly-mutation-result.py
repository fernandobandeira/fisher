#!/usr/bin/env python3
"""Offline fixtures for the nightly mutation result."""

import argparse
from contextlib import ExitStack, nullcontext, redirect_stdout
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

    def part(self, number, summary="CaughtMutant", *, mutants=None):
        mutants = self.mutants[number:number + 1] if mutants is None else mutants
        path = self.artifacts / f"mutation-part-{number}"
        first = {key: value for key, value in mutants[0].items() if key != "diff"}
        self.guard.write_test_part(path, first, summary)
        report_path = path / "outcomes.json"
        report = json.loads(report_path.read_text())
        baseline, scenario = report["outcomes"]
        baseline["diff_path"] = None
        if summary == "Timeout":
            scenario["phase_results"][-1]["process_status"] = "Timeout"
        report["outcomes"] = [baseline]
        scenario_log = (path / "scenario.log").read_text()
        for index, mutant in enumerate(mutants):
            record = dict(mutant)
            diff = record.pop("diff")
            suffix = f"-{index}" if index else ""
            diff_path = f"change{suffix}.diff"
            log_path = f"scenario{suffix}.log"
            (path / diff_path).write_text(diff)
            (path / log_path).write_text(scenario_log)
            report["outcomes"].append({
                **scenario, "scenario": {"Mutant": record}, "diff_path": diff_path, "log_path": log_path,
            })
        write_json(path / "mutants.json", mutants)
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

    def verdict(self, *, checkout=(REVISION, TREE), checkout_after=None, bindings_error=None,
                attestation_text=None):
        if attestation_text is None:
            write_json(self.attestation, self.metadata)
        else:
            self.attestation.write_text(attestation_text)
        config = self.root / self.guard.CONFIG
        config.parent.mkdir(exist_ok=True)
        write_json(config, {"equivalent": self.registry})
        with ExitStack() as patches:
            patches.enter_context(patch.object(
                self.nightly, "checkout_identity", side_effect=[checkout, checkout_after or checkout],
            ))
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
        self.part(0, "MissedMutant", mutants=[self.mutants[1]])
        self.assert_verdict("unknown", "unexpected mutants")
        self.part(0, "MissedMutant", mutants=[{**self.mutants[0], "diff": DIFF + "+different\n"}])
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

    def test_round_robin_assignment_rejects_contiguous_and_swapped_parts(self):
        self.mutants.extend([
            {**self.mutants[0], "name": "third mutant", "replacement": "third"},
            {**self.mutants[1], "name": "fourth mutant", "replacement": "fourth"},
        ])
        first, second, third, fourth = self.mutants
        for zero, one, status, reason in (
            ([first, third], [second, fourth], "passed", "full reconciliation"),
            ([first, second], [third, fourth], "unknown", "unexpected mutants"),
            ([second, fourth], [first, third], "unknown", "unexpected mutants"),
        ):
            with self.subTest(zero=[mutant["name"] for mutant in zero]):
                self.part(0, mutants=zero)
                self.part(1, mutants=one)
                result = self.assert_verdict(status, reason)
                self.assertEqual(result["verified_parts"], [0, 1] if status == "passed" else [])

    def test_duplicate_inventory_cannot_verify_any_part(self):
        self.part(0, "MissedMutant")
        self.part(1)
        self.mutants.append(self.mutants[0])
        result = self.assert_verdict("unknown", "duplicate mutants")
        self.assertEqual(result["verified_parts"], [])

    def test_changed_checkout_invalidates_previously_verified_outcomes(self):
        self.part(0, "MissedMutant")
        result = self.assert_verdict("unknown", "checkout changed", checkout_after=(REVISION, "c" * 40))
        self.assertEqual(result["verified_parts"], [])

    def test_reviewed_collision_survives_missing_part_and_unavailable_proof_tooling(self):
        first, missing = self.mutants
        self.mutants[:] = [first, {
            **first, "name": "another mutant at the same reviewed site",
            "diff": DIFF.replace("@@ -1 +1 @@", "@@ -2 +2 @@"),
        }, missing]
        self.metadata["part_count"] = 3
        self.reviewed(0)
        self.reviewed(2)
        self.part(0, "MissedMutant")
        unavailable = subprocess.CalledProcessError(1, ["cargo", "run"])
        for outcome in ("CaughtMutant", "MissedMutant"):
            self.part(1, outcome)
            for error in (None, unavailable):
                with self.subTest(outcome=outcome, bindings_error=error):
                    result = self.assert_verdict(
                        "failed", "Ambiguous equivalent mutant", bindings_error=error,
                    )
                    self.assertEqual(result["verified_parts"], [0, 1])
                    self.assertNotIn("no longer exists", "\n".join(result["reasons"]))

    def test_deep_outcomes_leave_a_valid_sibling_violation(self):
        path = self.part(0)
        depth = sys.getrecursionlimit() * 2
        (path / "outcomes.json").write_text('{"outcomes":' + "[" * depth + "]" * depth + "}")
        self.part(1, "MissedMutant")
        result = self.assert_verdict("failed", "second mutant survived")
        self.assertEqual(result["verified_parts"], [1])
        self.assertIn("Invalid mutation-part-0", "\n".join(result["reasons"]))

    def test_cyclic_scenario_log_leaves_a_valid_sibling_violation(self):
        path = self.part(0)
        log = path / "scenario.log"
        log.unlink()
        log.symlink_to(log.name)
        self.part(1, "MissedMutant")
        result = self.assert_verdict("failed", "second mutant survived")
        self.assertEqual(result["verified_parts"], [1])
        self.assertIn("Invalid mutation-part-0", "\n".join(result["reasons"]))

    def test_deep_attestation_is_unknown_even_with_a_survivor(self):
        self.part(0, "MissedMutant")
        depth = sys.getrecursionlimit() * 2
        result = self.assert_verdict(
            "unknown", "Could not verify nightly mutation evidence",
            attestation_text='{"verified_parts":' + "[" * depth + "]" * depth + "}",
        )
        self.assertEqual(result["verified_parts"], [])

    def test_cli_publishes_only_statuses_with_a_defined_exit(self):
        arguments = [
            str(SCRIPT), "--revision", REVISION, "--run-id", "91", "--run-attempt", "2",
            "--checkout", str(self.root), "--artifacts", str(self.artifacts),
            "--attempt", str(self.attestation),
        ]
        with patch.object(sys, "argv", arguments), patch.dict(self.nightly.os.environ):
            for status, exit_code in (("passed", 0), ("failed", 1), ("unknown", 2)):
                output = StringIO()
                with redirect_stdout(output), patch.object(self.nightly, "evaluate", return_value={"status": status}):
                    self.assertEqual(self.nightly.main(), exit_code)
                    self.assertEqual(json.loads(output.getvalue())["status"], status)
            output = StringIO()
            with redirect_stdout(output), patch.object(self.nightly, "evaluate", return_value={"status": "unexpected"}):
                with self.assertRaises(KeyError):
                    self.nightly.main()
            self.assertEqual(output.getvalue(), "")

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

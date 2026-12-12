#!/usr/bin/env python3
"""Offline fixtures for the nightly mutation result."""

import argparse
from contextlib import ExitStack, nullcontext, redirect_stdout
from hashlib import sha256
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


def repeated_members(key, value, alternate):
    member = f"{json.dumps(key)}: {json.dumps(value)}"
    other = f"{json.dumps(key)}: {json.dumps(alternate)}"
    return [(member, f"{first}, {second}") for first, second in (
        (member, other), (other, member), (member, member),
    )]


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
        (path / self.guard.KILL_LOG).write_text("")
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

    def sibling_outcomes(self):
        for summary, reason in (
            ("MissedMutant", "second mutant survived"),
            ("CaughtMutant", "no longer survives"),
            ("Timeout", "second mutant timed out"),
        ):
            # A fixture may already have a reviewed entry for the first mutant.
            self.registry[:] = [entry for entry in self.registry
                                if entry["replacement"] != self.mutants[1]["replacement"]]
            if summary == "CaughtMutant":
                self.reviewed(1)
            self.part(1, summary)
            yield reason
        self.part(1)

    def result_from_output(self, raw, returncode, *, attestation_text=None, tree=TREE, captured=None):
        self.attestation.write_text(
            json.dumps(self.metadata) if attestation_text is None else attestation_text,
        )
        # Other validation fixtures model the subprocess having emitted the
        # exact malformed payload. An edited copy uses a different capture.
        digest = sha256((raw if captured is None else captured).encode()).hexdigest()
        return self.nightly.validate_result(
            self.options, tree, raw.encode(), returncode, expected_stdout_sha256=digest,
        )

    def assert_rejected_output(self, raw, returncode, **kwargs):
        result = self.result_from_output(raw, returncode, **kwargs)
        self.assertEqual(result["status"], "unknown", result)
        self.assertEqual(result["verified_parts"], [], result)
        return result

    def test_duplicate_attempt_keys_supply_no_trusted_parts(self):
        self.mutants.extend({**self.mutants[0], "name": f"mutant {part}", "replacement": f"change {part}"}
                            for part in range(2, 16))
        all_parts = list(range(16))
        self.metadata.update(part_count=16, verified_parts=all_parts)
        for part in all_parts:
            self.part(part)
        self.assert_verdict("passed")
        clean = json.dumps(self.metadata)
        replacements = (
            *repeated_members("run_attempt", 2, 1),
            *repeated_members("verified_parts", all_parts, all_parts[:-1]),
            ('"run_attempt": 2', r'"run_\u0061ttempt": 2, "run_attempt": 2'),
        )
        for old, new in replacements:
            with self.subTest(new=new):
                self.part(0)
                ambiguous = clean.replace(old, new)
                result = self.assert_verdict("unknown", "Duplicate JSON key", attestation_text=ambiguous)
                self.assertEqual(result["verified_parts"], [])

                self.part(0, "MissedMutant")
                result = self.assert_verdict("unknown", "Duplicate JSON key", attestation_text=ambiguous)
                self.assertEqual(result["verified_parts"], [])
                for reason in self.sibling_outcomes():
                    # A separate, valid attestation authenticates only the sibling.
                    attested_sibling = json.dumps({**self.metadata, "verified_parts": [1]})
                    verified = self.assert_verdict("failed", reason, attestation_text=attested_sibling)
                    self.assertEqual(verified["verified_parts"], [1])
                    result = self.assert_verdict("unknown", "Duplicate JSON key", attestation_text=ambiguous)
                    self.assertEqual(result["verified_parts"], [])

    def test_duplicate_output_cannot_supply_a_verdict_or_replace_verified_evidence(self):
        self.part(0)
        self.part(1)
        passed = self.assert_verdict("passed")
        self.part(0, "MissedMutant")
        failed = self.assert_verdict("failed", "first mutant survived")
        for clean, code, alternate in ((passed, 0, "failed"), (failed, 1, "passed")):
            raw = json.dumps(clean)
            replacements = (
                *repeated_members("status", clean["status"], alternate),
                *repeated_members("run_attempt", 2, 1),
                *repeated_members("verified_parts", [0, 1], [0]),
                ('"reasons": [', '"detail": {"nested": [{"key": 1, "key": 1}]}, "reasons": ['),
            )
            for old, new in replacements:
                with self.subTest(new=new, code=code):
                    ambiguous = raw.replace(old, new)
                    rejected = self.assert_rejected_output(ambiguous, code)
                    self.assertIn("Duplicate JSON key", rejected["reasons"][0])
                    self.part(0)
                    for reason in self.sibling_outcomes():
                        attested_sibling = json.dumps({**self.metadata, "verified_parts": [1]})
                        sibling = self.assert_verdict("failed", reason, attestation_text=attested_sibling)
                        accepted = self.result_from_output(
                            json.dumps(sibling), 1, attestation_text=attested_sibling,
                        )
                        self.assert_rejected_output(ambiguous, code)
                        self.assertEqual(accepted, sibling)
                        self.assertEqual(accepted["verified_parts"], [1])

    def test_result_is_bound_to_identity_process_status_and_attested_parts(self):
        self.part(0)
        self.part(1)
        passed = self.assert_verdict("passed")
        self.assertEqual(self.result_from_output(json.dumps(passed), 0), passed)
        for changes, code in (
            ({"revision": "c" * 40}, 0), ({"tree": "c" * 40}, 0), ({"tree": None}, 0),
            ({"run_id": 92}, 0), ({"run_attempt": 1}, 0), ({"run_attempt": 2.0}, 0),
            ({"verified_parts": [0]}, 0), ({"verified_parts": [0, 0, 1]}, 0),
            ({"verified_parts": [0, True]}, 0), ({"verified_parts": [0, 2]}, 0),
            ({"verified_parts": [], "status": "failed"}, 1),
            ({"reasons": []}, 0), ({"reasons": ["valid", {"extra": 1}]}, 0),
            ({}, 1), ({}, 2), ({}, False), ({}, 0.0), ({}, -9),
            ({"status": "unexpected"}, 0),
        ):
            with self.subTest(changes=changes, code=code):
                self.assert_rejected_output(json.dumps({**passed, **changes}), code)
        self.assert_rejected_output(json.dumps(passed), 0, tree=None)
        self.assert_rejected_output(json.dumps(passed) * 2, 0)
        self.assert_rejected_output("", 0)
        self.assert_rejected_output(json.dumps(passed), 0, attestation_text='{"run_attempt": 2, "run_attempt": 2}')

        self.part(0, "MissedMutant")
        self.metadata["verified_parts"] = [0]
        failed = self.assert_verdict("failed", "first mutant survived")
        self.assertEqual(self.result_from_output(json.dumps(failed), 1), failed)
        self.assert_rejected_output(json.dumps({**failed, "verified_parts": [0, 1]}), 1)
        self.assert_rejected_output(json.dumps(failed), 1, attestation_text=json.dumps({
            **self.metadata, "run_attempt": 1,
        }))
        self.assert_rejected_output(json.dumps(failed), 1, attestation_text=json.dumps({
            **self.metadata, "verified_parts": [0, 0],
        }))
        self.part(0)
        partial = self.assert_verdict("unknown", "mutation-part-1")
        self.assertEqual(self.result_from_output(json.dumps(partial), 2), partial)

    def test_edited_result_cannot_transfer_or_drop_confirmed_failure_evidence(self):
        self.part(0, "MissedMutant")
        path = self.part(1) / "outcomes.json"
        clean = path.read_text()
        path.write_text(clean.replace('"Failure": 100', '"Failure": 100, "Failure": 100'))
        failed = self.assert_verdict("failed", "first mutant survived")
        self.assertEqual(failed["verified_parts"], [0])
        self.assertIn("Invalid mutation-part-1", failed["reasons"][1])
        original = json.dumps(failed)
        self.assertEqual(self.result_from_output(original, 1), failed)
        for changed in (
            {**failed, "verified_parts": [1]},
            {**failed, "verified_parts": [0, 1]},
            {**failed, "reasons": ["second mutant survived"]},
            {**failed, "reasons": failed["reasons"][1:]},
            {**failed, "status": "unknown"},
            {key: value for key, value in failed.items() if key != "verified_parts"},
            {key: value for key, value in failed.items() if key != "reasons"},
        ):
            with self.subTest(changed=changed):
                rejected = self.assert_rejected_output(json.dumps(changed), 1, captured=original)
                self.assertIn("trusted stdout capture", rejected["reasons"][0])
        with self.subTest(changed="whitespace only"):
            self.assert_rejected_output(original + "\n", 1, captured=original)
        self.assertEqual(self.result_from_output(original, 1), failed)

        path.write_text(clean)
        failed = self.assert_verdict("failed", "first mutant survived")
        self.assertEqual(failed["verified_parts"], [0, 1])
        self.assert_rejected_output(
            json.dumps({**failed, "verified_parts": [0]}), 1, captured=json.dumps(failed),
        )

    def test_caller_must_supply_a_trusted_capture_digest_and_raw_bytes(self):
        self.part(0, "MissedMutant")
        self.part(1)
        raw = json.dumps(self.assert_verdict("failed", "first mutant survived")).encode()
        for stdout, capture in (
            (raw, {}),
            (raw, {"expected_stdout_sha256": "0" * 64}),
            (raw, {"expected_stdout_sha256": sha256(raw).digest()}),
            (raw.decode(), {"expected_stdout_sha256": sha256(raw).hexdigest()}),
        ):
            with self.subTest(stdout_type=type(stdout), capture=capture):
                result = self.nightly.validate_result(self.options, TREE, stdout, 1, **capture)
                self.assertEqual(result["status"], "unknown", result)
                self.assertEqual(result["verified_parts"], [], result)
                self.assertIn("trusted stdout capture", result["reasons"][0])

    def test_invalid_caller_options_yield_unknown(self):
        self.part(0, "MissedMutant")
        self.part(1)
        self.metadata["run_attempt"] = self.options.run_attempt = 1
        failed = self.verdict()
        self.assertEqual(failed["status"], "failed", failed)
        raw = json.dumps(failed)
        settings = vars(self.options)
        for invalid in (
            {**settings, "run_attempt": True},
            {**settings, "run_id": 91.0},
            {**settings, "attempt": str(self.attestation)},
            {key: value for key, value in settings.items() if key != "attempt"},
            {key: value for key, value in settings.items() if key != "revision"},
            {},
        ):
            with self.subTest(invalid=invalid), patch.object(self, "options", argparse.Namespace(**invalid)):
                self.assert_rejected_output(raw, 1)
                result = self.verdict()
                self.assertEqual(result["status"], "unknown", result)
                self.assertEqual(result["verified_parts"], [], result)

    def add_compiler_error(self, path, *, log_path="scenario.log"):
        mutant = self.mutants[0]
        report_path = path / "outcomes.json"
        report = json.loads(report_path.read_text())
        report["outcomes"][1]["phase_results"] = [{"phase": "Build", "process_status": {"Failure": 101}}]
        report["outcomes"][1]["log_path"] = log_path
        write_json(report_path, report)
        (path / log_path).write_text(json.dumps({
            "reason": "compiler-message", "package_id": "path+file:///fixture#fixture@0.1.0",
            "message": {"level": "error", "message": "Fixture source error",
                        "spans": [{"file_name": mutant["file"], "is_primary": True}]},
        }) + "\n")

    def add_watchdog_record(self, path, *, scenario="scenario.log", baseline=False,
                            executable="/target/fixture-abc"):
        with (path / self.guard.KILL_LOG).open("a") as stream:
            stream.write(
                f"Mutation watchdog killed {Path(executable).name} (PID 42, memory 30 KiB) with SIGKILL. "
                "per-process limit 20 KiB, combined memory 30 KiB.\t"
                + json.dumps({"baseline": baseline, "scenario": scenario, "executable": executable}) + "\n",
            )
        with (path / scenario).open("a") as stream:
            stream.write(json.dumps({
                "reason": "compiler-artifact", "package_id": "path+file:///fixture#fixture@0.1.0",
                "executable": executable, "profile": {"test": True},
                "target": {"kind": ["lib"], "name": "fixture"},
            }) + "\n")

    def test_duplicate_uploaded_keys_invalidate_only_their_part(self):
        for name, summary, key, value, alternate, prepare in (
            ("mutants.json", "MissedMutant", "line", 1, 99, None),
            ("outcomes.json", "MissedMutant", "line", 1, 99, None),
            ("outcomes.json", "CaughtMutant", "Failure", 100, 101, None),
            ("scenario.log", "Unviable", "is_primary", True, False, self.add_compiler_error),
            (self.guard.KILL_LOG, "CaughtMutant", "baseline", False, True, self.add_watchdog_record),
            ("scenario.log", "CaughtMutant", "test", True, False, self.add_watchdog_record),
        ):
            self.registry.clear()
            path = self.part(0, summary)
            self.part(1)
            if prepare:
                prepare(path)
            # Each unambiguous fixture can pass with matching review evidence.
            if summary == "MissedMutant":
                self.reviewed(0)
            self.assert_verdict("passed")
            self.registry.clear()
            if summary != "MissedMutant":
                self.reviewed(0)
            self.assert_verdict("failed")
            target = path / name
            clean = target.read_text()
            for old, new in repeated_members(key, value, alternate):
                with self.subTest(name=name, key=key, new=new):
                    self.assertIn(old, clean)
                    target.write_text(clean.replace(old, new, 1))
                    result = self.assert_verdict("unknown", "Duplicate JSON key")
                    self.assertEqual(result["verified_parts"], [1])
                    for reason in self.sibling_outcomes():
                        result = self.assert_verdict("failed", reason)
                        self.assertEqual(result["verified_parts"], [1])
                        self.assertIn("Duplicate JSON key", "\n".join(result["reasons"]))

    def test_non_finite_numbers_are_rejected_at_each_json_boundary(self):
        path = self.part(0, "MissedMutant")
        self.add_watchdog_record(path)
        self.part(1)
        for number in ("NaN", "Infinity", "-Infinity", "1e400", "-1e400"):
            with self.subTest(number=number):
                evidence = f'{{"detail": [{{"duration": {number}}}], '
                attestation = evidence + json.dumps(self.metadata)[1:]
                self.assert_verdict("unknown", "Non-finite JSON number", attestation_text=attestation)
                failed = self.assert_verdict("failed", "first mutant survived")
                rejected = self.assert_rejected_output(evidence + json.dumps(failed)[1:], 1)
                self.assertIn("Non-finite JSON number", rejected["reasons"][0])
                for filename in ("outcomes.json", "mutants.json", "scenario.log", self.guard.KILL_LOG):
                    target = path / filename
                    original = target.read_text()
                    target.write_text(original.replace("{", evidence, 1))
                    rejected = self.assert_verdict("unknown", "Non-finite JSON number")
                    self.assertEqual(rejected["verified_parts"], [1])
                    target.write_text(original)

    def test_log_checks_preserve_text_and_unconsumed_files(self):
        path = self.part(0)
        self.add_watchdog_record(path)
        with (path / "scenario.log").open("a") as stream:
            stream.write('{test output in braces}\n')
            stream.write('{"key": 1, "key": 1} shown in test output\n')
        with (path / self.guard.KILL_LOG).open("a") as stream:
            stream.write("A text-only watchdog line\n")
        (path / "lock.json").write_text('{"key": 1, "key": 1}')
        self.part(1)
        self.assert_verdict("passed")
        self.assertIn("Charged to mutants: 1", self.log.getvalue())

    def test_complete_unrelated_json_in_baseline_and_scenario_preserves_evidence(self):
        self.part(1)
        text = ('{"user":1,"user":2}\n'
                '{"reason":"custom","reason":"output","nested":{"reason":"compiler-message"}}\n')
        for summary, status in (("CaughtMutant", "passed"), ("MissedMutant", "failed")):
            with self.subTest(status=status):
                path = self.part(0, summary)
                self.add_watchdog_record(path)
                for name in ("baseline.log", "scenario.log"):
                    target = path / name
                    target.write_text(text + target.read_text())
                result = self.assert_verdict(status)
                self.assertEqual(result["verified_parts"], [0, 1])
        self.metadata["verified_parts"] = [0]
        result = self.assert_verdict("failed", "first mutant survived")
        self.assertEqual(result["verified_parts"], [0])

    def test_logs_without_cargo_consumers_preserve_each_verified_failure(self):
        deep = '{"test-output":' + "[" * 1600 + "]" * 1600 + "}\n"
        cargo_shaped = ('{"reason":"compiler-message","reason":"test-output","data":NaN}\n'
                        '{"reason":"test-output","reason":"compiler-artifact","data":1e400}\n')
        for summary, reason in (
            ("MissedMutant", "first mutant survived"),
            ("CaughtMutant", "no longer survives"),
            ("Timeout", "first mutant timed out"),
        ):
            self.registry.clear()
            if summary == "CaughtMutant":
                self.reviewed(0)
            for name in ("baseline.log", "scenario.log"):
                for output in (deep, cargo_shaped):
                    with self.subTest(summary=summary, log=name, kind=output[:30]):
                        path = self.part(0, summary)
                        sibling = self.part(1)
                        self.assertEqual(self.assert_verdict("failed", reason)["verified_parts"], [0, 1])
                        target = path / name
                        target.write_text(target.read_text() + output)
                        self.assertEqual(self.assert_verdict("failed", reason)["verified_parts"], [0, 1])
                        (sibling / "outcomes.json").write_text('{"outcomes":[],"outcomes":[]}')
                        result = self.assert_verdict("failed", reason)
                        self.assertEqual(result["verified_parts"], [0])
                        self.assertIn("Invalid mutation-part-1: Duplicate JSON key", "\n".join(result["reasons"]))

    def test_watchdog_does_not_make_baseline_or_unmatched_logs_cargo_evidence(self):
        self.part(1)
        for scenario, baseline in (("baseline.log", False), ("scenario.log", True), ("other.log", False)):
            with self.subTest(scenario=scenario, baseline=baseline):
                path = self.part(0, "MissedMutant")
                self.add_watchdog_record(path, scenario=scenario, baseline=baseline)
                for name in ("baseline.log", "scenario.log"):
                    with (path / name).open("a") as stream:
                        stream.write('{"reason":"compiler-artifact","profile":{"test":true,"test":false}}\n')
                result = self.assert_verdict("failed", "first mutant survived")
                self.assertEqual(result["verified_parts"], [0, 1])

    def test_watched_log_output_preserves_each_verified_failure(self):
        outputs = {
            "deep": '{"test-output":' + "[" * 1600 + "]" * 1600 + "}\n",
            "beyond parser limit": '{"test-output":' + "[" * 200000 + "]" * 200000 + "}\n",
            "non-finite artifact": '{"reason":"compiler-artifact","data":NaN}\n',
        }
        for summary, reason in (
            ("MissedMutant", "first mutant survived"),
            ("CaughtMutant", "no longer survives"),
            ("Timeout", "first mutant timed out"),
        ):
            self.registry.clear()
            if summary == "CaughtMutant":
                self.reviewed(0)
            for kind, output in outputs.items():
                for before in (False, True):
                    for valid_sibling in (True, False):
                        with self.subTest(summary=summary, kind=kind, before=before,
                                          valid_sibling=valid_sibling):
                            path = self.part(0, summary)
                            self.add_watchdog_record(path)
                            sibling = self.part(1)
                            if not valid_sibling:
                                (sibling / "outcomes.json").write_text('{"outcomes":[],"outcomes":[]}')
                            target = path / "scenario.log"
                            clean = target.read_text()
                            target.write_text(output + clean if before else clean + output)
                            self.log.seek(0)
                            self.log.truncate(0)
                            if kind == "non-finite artifact" and before:
                                result = self.assert_verdict("unknown", "Non-finite JSON number")
                                self.assertEqual(result["verified_parts"], [1] if valid_sibling else [])
                            else:
                                result = self.assert_verdict("failed", reason)
                                self.assertEqual(result["verified_parts"], [0, 1] if valid_sibling else [0])
                                reasons = "\n".join(result["reasons"])
                                if kind == "beyond parser limit" and before and valid_sibling:
                                    self.assertIn("Could not complete full mutation reconciliation", reasons)
                                if not before and valid_sibling:
                                    self.assertIn("Charged to mutants: 1", self.log.getvalue())

    def test_watchdog_checks_ambiguous_artifacts_before_the_match(self):
        self.part(1)
        path = self.part(0)
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        complete = target.read_text()
        for members, error in (
            (r'"re\u0061son":"compiler-artifact","reason":"output"', "Duplicate JSON key 'reason'"),
            (r'"reason":"output","re\u0061son":"co\u006dpiler-artifact"', "Duplicate JSON key 'reason'"),
            ('"reason":"compiler-artifact","data":1e400', "Non-finite JSON number"),
        ):
            with self.subTest(members=members):
                target.write_text("{" + members + "}\n" + complete)
                result = self.assert_verdict("unknown", error)
                self.assertEqual(result["verified_parts"], [1])

    def test_watchdog_strictness_survives_parser_boundary_and_caller_depth(self):
        def verdict_at_depth(depth):
            if depth:
                return verdict_at_depth(depth - 1)
            return self.verdict()

        self.part(1)
        path = self.part(0, "MissedMutant")
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        original = target.read_text()
        duplicate = original.replace('"test": true', r'"te\u0073t": false, "test": true')
        limit = sys.getrecursionlimit()
        for caller_depth in (0, 8, 24):
            for nesting in (*range(limit - 64, limit + 1), 2 * limit):
                with self.subTest(caller_depth=caller_depth, nesting=nesting):
                    prefix = '{"unrelated":' + "[" * nesting + "0" + "]" * nesting + "}\n"
                    target.write_text(prefix + duplicate)
                    result = verdict_at_depth(caller_depth)
                    self.assertEqual(result["status"], "unknown", result)
                    self.assertEqual(result["verified_parts"], [1])
                    self.assertIn("Duplicate JSON key 'test'", "\n".join(result["reasons"]))

                    nested = "[" * nesting + "{}" + "]" * nesting
                    target.write_text(original.replace('{"reason"', '{"extra":' + nested + ',"reason"'))
                    result = verdict_at_depth(caller_depth)
                    self.assertEqual(result["status"], "failed", result)
                    self.assertEqual(result["verified_parts"], [0, 1])
                    self.assertIn("first mutant survived", "\n".join(result["reasons"]))

    def test_valid_cargo_extras_preserve_each_verified_failure(self):
        integer_limit = getattr(sys, "get_int_max_str_digits", lambda: 0)()
        nesting = 2 * sys.getrecursionlimit()
        extras = {
            "nested": "[" * nesting + "{}" + "]" * nesting,
            "integer": "1" * (max(integer_limit, 4300) + 1),
        }
        for summary, reason in (
            ("MissedMutant", "first mutant survived"),
            ("CaughtMutant", "no longer survives"),
            ("Timeout", "first mutant timed out"),
        ):
            self.registry.clear()
            if summary == "CaughtMutant":
                self.reviewed(0)
            path = self.part(0, summary)
            self.add_watchdog_record(path)
            target = path / "scenario.log"
            original = target.read_text()
            for valid_sibling in (True, False):
                sibling = self.part(1)
                if not valid_sibling:
                    (sibling / "outcomes.json").write_text('{"outcomes":[],"outcomes":[]}')
                for name, extra in extras.items():
                    with self.subTest(summary=summary, extra=name, valid_sibling=valid_sibling):
                        target.write_text(original.replace('{"reason"', '{"extra":' + extra + ',"reason"'))
                        result = self.assert_verdict("failed", reason)
                        self.assertEqual(result["verified_parts"], [0, 1] if valid_sibling else [0])

    def test_watchdog_report_abort_preserves_independent_lookup_and_outcome_checks(self):
        path = self.part(0)
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        first = target.read_text()
        broken = first.replace('"profile": {"test": true}', '"profile": {}')
        target.write_text(broken)
        sibling = self.part(1)
        self.add_watchdog_record(sibling)
        other_log = sibling / "scenario.log"
        other = other_log.read_text()
        result = self.assert_verdict("unknown", "Could not build the mutation watchdog kill report")
        self.assertEqual(result["verified_parts"], [0, 1])
        self.assertIn("Could not build the mutation watchdog kill report: 'test'", self.log.getvalue())

        duplicate = other.replace('"test": true', '"test": false, "test": true')
        other_log.write_text(duplicate)
        result = self.assert_verdict("unknown", "Invalid mutation-part-1: scenario.log:")
        self.assertEqual(result["verified_parts"], [0])

        self.add_watchdog_record(path, executable="/target/fixture-other")
        target.write_text(target.read_text().replace(
            '"executable": "/target/fixture-other"', '"executable": "/wrong", "executable": "/target/fixture-other"',
        ))
        other_log.write_text(other)
        result = self.assert_verdict("unknown", "Duplicate JSON key 'executable'")
        self.assertEqual(result["verified_parts"], [1])

        failed = self.part(1, "MissedMutant")
        self.add_watchdog_record(failed)
        target.write_text(broken)
        result = self.assert_verdict("failed", "second mutant survived")
        self.assertEqual(result["verified_parts"], [0, 1])

    def test_unrelated_integer_limit_cannot_turn_incomplete_watchdog_report_into_pass(self):
        integer_limit = getattr(sys, "get_int_max_str_digits", lambda: 0)()
        self.part(1)
        path = self.part(0)
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        original = target.read_text()
        huge = '{"output":' + "1" * (max(integer_limit, 4300) + 1) + "}\n"
        target.write_text(original + huge)
        self.assertEqual(self.assert_verdict("passed")["verified_parts"], [0, 1])
        target.write_text(huge + original)
        if integer_limit:
            result = self.assert_verdict("unknown", "Could not build the mutation watchdog kill report")
        else:
            result = self.assert_verdict("passed")
        self.assertEqual(result["verified_parts"], [0, 1])

    def test_cargo_validation_requires_complete_records_and_checks_large_number_neighbors(self):
        self.part(1)
        path = self.part(0)
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        original = target.read_text()
        prefix = r'{"re\u0061son":"co\u006dpiler-artifact","extra":['
        duplicate = '{"x": 0, "x": 1}'
        for malformed in (prefix + duplicate + ",]}", prefix + duplicate + "]} extra"):
            with self.subTest(malformed=malformed):
                target.write_text(malformed + "\n" + original)
                result = self.assert_verdict("passed")
                self.assertEqual(result["verified_parts"], [0, 1])

        integer = "1" * 5000
        for sibling, reason in ((duplicate, "Duplicate JSON key 'x'"), ("1e400", "Non-finite JSON number")):
            with self.subTest(sibling=sibling):
                target.write_text(prefix + integer + "," + sibling + "]}\n" + original)
                result = self.assert_verdict("unknown", reason)
                self.assertEqual(result["verified_parts"], [1])

    def test_watchdog_selector_resource_failure_cannot_supply_a_pass(self):
        self.part(1)
        path = self.part(0)
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        original = target.read_text()
        deep = '{"test-output":' + "[" * 200000 + "]" * 200000 + "}\n"
        with self.assertRaises(RecursionError):
            self.guard.test_artifact("/target/fixture-abc", (deep,))
        target.write_text(original + deep)
        result = self.assert_verdict("passed")
        self.assertEqual(result["verified_parts"], [0, 1])
        self.assertIn("Charged to mutants: 1", self.log.getvalue())
        target.write_text(deep + original)
        result = self.assert_verdict("unknown", "Could not complete full mutation reconciliation")
        self.assertEqual(result["verified_parts"], [0, 1])

    def test_watchdog_checks_each_executable_through_its_first_match(self):
        self.part(1)
        path = self.part(0)
        self.add_watchdog_record(path)
        target = path / "scenario.log"
        with_first_match = target.read_text()
        self.add_watchdog_record(path, executable="/target/fixture-other")
        with_both_matches = target.read_text()
        deep = '{"test-output":' + "[" * 200000 + "]" * 200000 + "}\n"
        target.write_text(with_both_matches + deep)
        result = self.assert_verdict("passed")
        self.assertEqual(result["verified_parts"], [0, 1])
        self.assertIn("Charged to mutants: 2", self.log.getvalue())

        second_match = with_both_matches[len(with_first_match):]
        duplicate = second_match.replace('"test": true', r'"te\u0073t": false, "test": true')
        target.write_text(with_first_match + duplicate + deep)
        result = self.assert_verdict("unknown", "Duplicate JSON key 'test'")
        self.assertEqual(result["verified_parts"], [1])

        target.write_text(with_first_match + second_match.replace("fixture-other", "fixture-abc"))
        self.log.truncate(0)
        self.log.seek(0)
        self.assert_verdict("passed")
        self.assertIn("Charged to mutants: 1", self.log.getvalue())
        self.assertIn("Not attributable: 1", self.log.getvalue())
        target.write_text(with_first_match + duplicate.replace("fixture-other", "fixture-abc"))
        result = self.assert_verdict("unknown", "Duplicate JSON key 'test'")
        self.assertEqual(result["verified_parts"], [1])

    def test_watchdog_match_does_not_stop_compiler_diagnostics(self):
        self.part(1)
        path = self.part(0, "Unviable")
        self.add_compiler_error(path)
        target = path / "scenario.log"
        diagnostic = target.read_text()
        self.add_watchdog_record(path)
        watched = target.read_text()
        target.write_text(watched + diagnostic)
        self.assertEqual(self.assert_verdict("passed")["verified_parts"], [0, 1])
        self.assertIn("Charged to mutants: 1", self.log.getvalue())
        target.write_text(watched + diagnostic.replace('"level": "error"', '"level": "error", "level": "warning"'))
        result = self.assert_verdict("unknown", "Duplicate JSON key 'level'")
        self.assertEqual(result["verified_parts"], [1])

    def test_only_cargo_record_kinds_read_by_each_guard_are_strict(self):
        self.part(1)
        path = self.part(0, "Unviable")
        self.add_compiler_error(path)
        with (path / "scenario.log").open("a") as stream:
            stream.write('{"reason":"compiler-artifact","profile":{"test":true,"test":false}}\n')
        self.assertEqual(self.assert_verdict("passed")["verified_parts"], [0, 1])

        path = self.part(0, "MissedMutant")
        self.add_watchdog_record(path)
        with (path / "scenario.log").open("a") as stream:
            stream.write('{"reason":"compiler-message","message":{"level":"error","level":"warning"}}\n')
        result = self.assert_verdict("failed", "first mutant survived")
        self.assertEqual(result["verified_parts"], [0, 1])
        self.assertIn("Charged to mutants: 1", self.log.getvalue())

    def test_watchdog_artifacts_use_the_reported_path_for_every_mutant_outcome(self):
        self.part(1)
        name = "scenario.output"
        for summary, verdict, reason in (
            ("Unviable", "passed", None),
            ("CaughtMutant", "failed", "no longer survives"),
            ("MissedMutant", "failed", "first mutant survived"),
            ("Timeout", "failed", "first mutant timed out"),
        ):
            self.registry.clear()
            if summary == "CaughtMutant":
                self.reviewed(0)
            path = self.part(0, summary)
            report_path = path / "outcomes.json"
            report = json.loads(report_path.read_text())
            report["outcomes"][1]["log_path"] = name
            write_json(report_path, report)
            (path / "scenario.log").rename(path / name)
            if summary == "Unviable":
                self.add_compiler_error(path, log_path=name)
            self.add_watchdog_record(path, scenario=name)
            self.log.truncate(0)
            self.log.seek(0)
            self.assertEqual(self.assert_verdict(verdict, reason)["verified_parts"], [0, 1])
            self.assertIn("Charged to mutants: 1", self.log.getvalue())
            target = path / name
            clean = target.read_text()
            for profile, diagnostic in (
                (r'"te\u0073t": true, "test": false', "Duplicate JSON key 'test'"),
                (r'"test": false, "te\u0073t": true', "Duplicate JSON key 'test'"),
                ('"test": true, "duration": 1e400', "Non-finite JSON number"),
            ):
                with self.subTest(summary=summary, profile=profile):
                    target.write_text(clean.replace('"test": true', profile))
                    result = self.assert_verdict("unknown", f"{name}:")
                    self.assertEqual(result["verified_parts"], [1])
                    self.assertIn(diagnostic, "\n".join(result["reasons"]))
                    for violation in self.sibling_outcomes():
                        result = self.assert_verdict("failed", violation)
                        self.assertEqual(result["verified_parts"], [1])

    def test_duplicate_cargo_reason_cannot_disguise_log_evidence(self):
        for reason, summary, prepare in (
            ("compiler-message", "Unviable", self.add_compiler_error),
            ("compiler-artifact", "CaughtMutant", self.add_watchdog_record),
        ):
            self.registry.clear()
            path = self.part(0, summary)
            self.part(1)
            prepare(path)
            self.assert_verdict("passed")
            target = path / "scenario.log"
            clean = target.read_text()
            member = f'"reason": "{reason}"'
            disguised = r'"re\u0061son": "co\u006dpiler-' + reason.split("-")[1] + '"'
            for old, new in (
                *repeated_members("reason", reason, "test-output"),
                (member, disguised + ', "reason": "test-output"'),
                (member, '"reason": "test-output", ' + disguised),
            ):
                with self.subTest(reason=reason, new=new):
                    target.write_text(clean.replace(old, new, 1))
                    result = self.assert_verdict("unknown", "Duplicate JSON key 'reason'")
                    self.assertEqual(result["verified_parts"], [1])
                    for violation in self.sibling_outcomes():
                        result = self.assert_verdict("failed", violation)
                        self.assertEqual(result["verified_parts"], [1])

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

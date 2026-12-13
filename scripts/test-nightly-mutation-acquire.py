#!/usr/bin/env python3
"""Standalone acquisition controls using Fisher's synthetic runner and result fixtures."""

from contextlib import ExitStack, nullcontext
from dataclasses import replace
from pathlib import Path
import json
import os
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from zipfile import ZipFile, ZipInfo


HERE = Path(__file__).resolve().parent
SCRIPT = HERE / "nightly-mutation-acquire"
ACQUIRE = SimpleNamespace(**runpy.run_path(str(SCRIPT)))
PART_COUNT = 16
IDENTITY = ("revision", "tree", "run_id", "run_attempt")


def encode(value):
    return (json.dumps(value, sort_keys=True, allow_nan=False) + "\n").encode()


def read(path):
    return RESULT.strict_json(path.read_bytes())


class Fixture:
    """Produce responses and pins outside the acquisition or verification call."""

    def __init__(self, plan, bounds):
        self.api = f"https://api.github.com/repos/{plan['repository']}/actions"
        self.run = f"{self.api}/runs/{plan['run_id']}"
        self.attempt = f"{self.run}/attempts/{plan['run_attempt']}"
        self.responses = {}
        self.pin = {"plan": plan, "bounds": bounds, "logs": {}, "zips": {}}

    def record(self, url, body, *, status=200, next_url=None):
        acquired_at = self.pin["bounds"]["acquired_at"]
        self.responses[url] = ACQUIRE.Response(url, acquired_at, status, next_url, body)
        return {"url": url, "status": status, "next_url": next_url, "sha256": ACQUIRE.digest(body)}

    def pages(self, name, bodies):
        base = f"{self.attempt}/jobs" if name == "jobs" else f"{self.run}/artifacts"
        urls = [f"{base}?page={i}" for i in range(1, len(bodies) + 1)]
        self.pin[name] = [self.record(url, raw, next_url=after)
                          for url, raw, after in zip(urls, bodies, [*urls[1:], None])]

    def seal(self, root):
        root.mkdir()
        pin = root / "pin.json"
        raw = encode(self.pin)
        pin.write_bytes(raw)
        transport = root / "transport"
        transport.mkdir()
        index = {}
        for number, (url, response) in enumerate(sorted(self.responses.items())):
            name = f"{number}.bin"
            (transport / name).write_bytes(response.body)
            index[url] = {**{key: getattr(response, key) for key in ACQUIRE.RESPONSE_FIELDS}, "file": name}
        (transport / "responses.json").write_bytes(encode(index))
        return pin, ACQUIRE.digest(raw), transport

    def collect(self, output, transport=None):
        pinned = encode(self.pin)
        expected = ACQUIRE.digest(pinned)
        fetch = (lambda url: self.responses[url]) if transport is None else transport
        return ACQUIRE.acquire(pinned, expected, fetch, output, scripts=SCRIPTS)


def result_worker(workspace, revision, tree, run_id, run_attempt, reports, attestation):
    """Run the pinned result entry point with the fixture's external IO."""
    guard = RESULT.load_guard(SCRIPTS.parent)
    inventory = (workspace / "inventory.json").read_bytes()
    example = RESULT.strict_json(inventory)[0]["file"]

    def check_output(command, **_):
        if command == [*guard.mutation_command(1), "--list", "--json"]:
            return inventory
        if command == ["cargo", "metadata", "--locked", "--format-version", "1", "--all-features"]:
            manifest = str((workspace / example).parent.parent / "Cargo.toml")
            return encode({"workspace_members": ["fixture"],
                           "packages": [{"id": "fixture", "name": "fixture", "manifest_path": manifest}],
                           "resolve": {"nodes": [{"id": "fixture", "deps": []}]}})
        raise AssertionError(f"Unexpected external fixture command: {command}")

    def run(command, **_):
        if command == ["cargo", "mutants", "--version"]:
            return SimpleNamespace(returncode=0, stdout=f"cargo-mutants {guard.VERSION}\n")
        raise AssertionError(f"Unexpected external fixture command: {command}")

    with ExitStack() as patches:
        for name, value in {"ROOT": workspace, "check_output": check_output, "run": run,
                            "heavy_check_lock": nullcontext,
                            "file_bindings": lambda files, *, target=None: {example: []}}.items():
            patches.enter_context(patch.object(guard, name, value))
        patches.enter_context(patch.object(RESULT, "load_guard", return_value=guard))
        patches.enter_context(patch.object(RESULT, "checkout_identity", return_value=(revision, tree)))
        args = [str(SCRIPTS / "nightly-mutation-result"), "--revision", revision, "--run-id", run_id,
                "--run-attempt", run_attempt, "--checkout", str(workspace),
                "--artifacts", reports, "--attempt", attestation]
        patches.enter_context(patch.object(sys, "argv", args))
        return RESULT.main()


def run_result(options, selection, workspace):
    return subprocess.run(
        [sys.executable, "-IB", __file__, str(SCRIPTS), "worker", str(workspace),
         *[str(selection[k]) for k in IDENTITY], str(options.artifacts), str(options.attempt)],
        env={**os.environ, "PATH": "/nonexistent"}, capture_output=True, check=False,
    )


class Acquisition(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.provenance = runpy.run_path(str(SCRIPTS / "test-nightly-mutation-provenance.py"))
        cls.result_fixtures = runpy.run_path(str(SCRIPTS / "test-nightly-mutation-result.py"))
        cls.result_fixtures["NightlyResultTest"].setUpClass()

    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.invocation = 0

    def output(self):
        self.invocation += 1
        return self.root / f"output-{self.invocation}"

    def fixture(self, outcomes, *, terminal=None, aggregate=None, run_id=41, missing=()):
        provenance = self.provenance["Provenance"]()
        reports = self.result_fixtures["NightlyResultTest"]()
        for interface in (provenance, reports):
            self.addCleanup(interface.doCleanups)
            interface.setUp()
        provenance.populate_parts(PART_COUNT)
        reports.mutants = [{**reports.mutants[0], "name": f"fixture mutant {i}",
                            "replacement": f"change-{i}",
                            "diff": reports.mutants[0]["diff"].replace("+new", f"+change-{i}")}
                           for i in range(PART_COUNT)]
        reports.reviewed(4)
        (reports.root / "inventory.json").write_bytes(encode(reports.mutants))
        config = reports.root / reports.guard.CONFIG
        config.parent.mkdir()
        config.write_bytes(encode({"equivalent": reports.registry}))

        plan = provenance.plan
        plan.update(tree="d" * 40, run_id=run_id)
        provenance.attempt.update(id=run_id, status="completed" if terminal else "in_progress",
                                  conclusion=terminal)
        provenance.attempt.pop("updated_at")
        if aggregate is not None:
            provenance.attempt["updated_at"] = aggregate

        stamp = self.provenance["stamp"]
        fixture = Fixture(plan, {"selected_at": "2026-12-01T00:59:59Z", "attempt_started_at": stamp(0),
                                 "first_execution_at": stamp(10), "acquired_at": stamp(59),
                                 "attempt_ended_at": stamp(54) if terminal else None,
                                 "attempt_conclusion": terminal})
        fixture.workspace = reports.root
        fixture.pin["attempt"] = fixture.record(fixture.attempt, encode(provenance.attempt))
        artifacts = []
        for part, job in enumerate(provenance.jobs):
            job["run_id"] = run_id
            if run_id != 41:
                job["id"] += 1000
                job["url"] = f"{fixture.api}/jobs/{job['id']}"
                plan["parts"][part]["job_id"] = job["id"]
            if part not in outcomes:
                job.update(status="completed" if terminal else "queued",
                           conclusion="cancelled" if terminal else None, started_at=None,
                           completed_at=stamp(54) if terminal else None, steps=[])
                continue
            report = reports.part(part, outcomes[part])
            artifact = provenance.artifacts[part]
            artifact["workflow_run"]["id"] = run_id
            if run_id != 41:
                artifact["id"] += 1000
                artifact["url"] = f"{fixture.api}/artifacts/{artifact['id']}"
            archive = provenance.source / "artifacts" / f"{artifact['id']}.zip"
            with ZipFile(archive, "w") as output:
                for path in sorted(report.iterdir()):
                    output.writestr(ZipInfo(path.name, (2026, 12, 1, 0, 0, 0)), path.read_bytes())
            body = archive.read_bytes()
            provenance.write_receipt(part, body)
            log = (provenance.source / "jobs" / f"{101 + part}.log").read_bytes()
            fixture.pin["logs"][str(job["id"])] = fixture.record(f"{job['url']}/logs", log)
            status, raw = (404, b'{"message":"fixture upload unavailable"}') if part in missing else (200, body)
            fixture.pin["zips"][str(artifact["id"])] = fixture.record(f"{artifact['url']}/zip", raw, status=status)
            artifacts.append(artifact)
        fixture.pages("jobs", self.pages("jobs", provenance.jobs))
        fixture.pages("artifacts", self.pages("artifacts", artifacts))
        return fixture

    @staticmethod
    def pages(key, records):
        midpoint = max(1, len(records) // 2)
        chunks = (records[:midpoint], records[midpoint:]) if len(records) > 1 else (records,)
        return [encode({"total_count": len(records), key: chunk}) for chunk in chunks]

    def classify(self, fixture, acquired, pin):
        output = self.output()
        result_pin = ACQUIRE.classify(acquired, pin, output, lambda options, selection: run_result(
            options, selection, fixture.workspace), scripts=SCRIPTS)
        return ACQUIRE.open_receipt(output, result_pin, RESULT, "classification"), output, result_pin

    def observe(self, fixture, transport=None):
        acquired = self.output()
        pin = fixture.collect(acquired, transport=transport)
        result, _, _ = self.classify(fixture, acquired, pin)
        return acquired, pin, result

    def control(self, fixture, error, transport=None):
        output = self.output()
        with self.assertRaisesRegex(ValueError, error):
            fixture.collect(output, transport=transport)
        self.assertFalse((output / "receipt.json").exists())
        self.assertFalse((output / "attested/attestation.json").exists())

    def test_exact_url_and_bytes_before_verifier(self):
        fixture = self.fixture({0: "CaughtMutant", 1: "MissedMutant"})
        job_pages = [page["url"] for page in fixture.pin["jobs"]]
        first, second = map(fixture.responses.__getitem__, job_pages)
        for swap, reason in ((second, "resource or pagination"),
                             (replace(first, body=second.body), "original-byte pin"),
                             (replace(first, acquired_at="2026-12-01T01:00:58Z"), "acquisition time")):
            with self.subTest(reason=reason):
                self.control(fixture, reason, lambda url: swap if url == first.url else fixture.responses[url])
        with self.assertRaisesRegex(ValueError, "independently supplied pin"):
            ACQUIRE.acquire(encode(fixture.pin), "0" * 64, self.fail, self.output(), scripts=SCRIPTS)

    def test_pages_must_follow_complete_chain(self):
        for key in ("jobs", "artifacts"):
            fixture = self.fixture({0: "CaughtMutant", 1: "MissedMutant"})
            first, second = fixture.pin[key]
            fixture.pin[key] = [first]
            self.control(fixture, "pagination order")
            fixture.pin[key] = [self.repin(fixture, first, next_url=None)]
            self.control(fixture, "total_count")
            fixture.pin[key] = [first, second]
            response = fixture.responses[first["url"]]
            fixture.responses[first["url"]] = replace(response, next_url=second["url"] + "&wrong=1")
            self.control(fixture, "pagination metadata")
            fixture.responses[first["url"]] = replace(response, next_url=second["url"])
            fixture.pin[key] = [second, first]
            self.control(fixture, "pagination order")

    def repin(self, fixture, pin, **changes):
        response = fixture.responses[pin["url"]]
        return fixture.record(response.url, changes.get("body", response.body), status=response.status,
                              next_url=changes.get("next_url", response.next_url))

    def test_wrong_attempt_workflow_and_repository(self):
        for key, wrong, reason in (("run_attempt", 2, "Unexpected run_attempt"),
                                   ("workflow_id", 99, "Unexpected workflow_id"),
                                   ("path", ".github/workflows/foreign.yml", "Unexpected path"),
                                   ("repository", {"id": 999, "full_name": "fixture/fisher"}, "Unexpected id")):
            fixture = self.fixture({1: "MissedMutant"})
            attempt = RESULT.strict_json(fixture.responses[fixture.attempt].body)
            attempt[key] = wrong
            fixture.pin["attempt"] = fixture.record(fixture.attempt, encode(attempt))
            self.control(fixture, reason)
        fixture = self.fixture({1: "MissedMutant"})
        attempt = fixture.responses[fixture.attempt].body.strip()
        for raw in (b'{"workflow_id":99,' + attempt[1:],
                    attempt[:-1] + b',"workflow_id":99}',
                    attempt[:-1] + b',"workflow_id":21}'):
            with self.subTest(raw=raw[-30:]):
                fixture.pin["attempt"] = fixture.record(fixture.attempt, raw)
                self.control(fixture, "Duplicate JSON key 'workflow_id'")
        fixture.pin["attempt"] = {**fixture.pin["attempt"], "url": fixture.attempt[:-1] + "2"}
        self.control(fixture, "Pinned resource")

    def test_aggregate_time_never_supplies_live_bound(self):
        for variant, finding in (("MissedMutant", "fixture mutant 1 survived"),
                                 ("Timeout", "fixture mutant 1 timed out"),
                                 ("CaughtMutant", "no longer survives")):
            part = 4 if variant == "CaughtMutant" else 1
            for clock in (None, "2026-12-01T01:00:01Z", "2026-12-02T01:00:00Z"):
                with self.subTest(variant=variant, aggregate=clock):
                    fixture = self.fixture({0: "CaughtMutant", part: variant}, aggregate=clock)
                    acquired, _, verdict = self.observe(fixture)
                    self.assertEqual((verdict["status"], verdict["helper_exit"]), ("failed", 1))
                    self.assertEqual(verdict["verified_parts"], [0, part])
                    self.assertIn(finding, verdict["reasons"][0])
                    raw = read(acquired / "source/jobs.json")["jobs"] + read(acquired / "source/jobs.2.json")["jobs"]
                    self.assertEqual(raw[2]["status"], "queued")
        fixture.pin["bounds"].pop("acquired_at")
        self.control(fixture, "Incomplete trusted attempt bounds")
        fixture = self.fixture({1: "MissedMutant"})
        fixture.pin["bounds"]["acquired_at"] = "2026-12-01T01:00:49Z"
        fixture.responses = {url: replace(row, acquired_at=fixture.pin["bounds"]["acquired_at"])
                             for url, row in fixture.responses.items()}
        _, _, verdict = self.observe(fixture)
        self.assertEqual((verdict["status"], verdict["verified_parts"]), ("unknown", []))

    def test_swapped_download_is_local_and_independent_timeout_survives(self):
        fixture = self.fixture({0: "CaughtMutant", 1: "MissedMutant", 3: "Timeout"})
        for bad, replacement in (("zips", ("202", "201")), ("logs", ("102", "101"))):
            target, other = [fixture.pin[bad][key]["url"] for key in replacement]
            original = fixture.responses[target]
            for response in (fixture.responses[other], replace(original, body=fixture.responses[other].body)):
                with self.subTest(download=bad, source=response.url):
                    acquired, pin, verdict = self.observe(fixture, lambda url: response if url == target
                                                         else fixture.responses[url])
                    self.assertEqual((verdict["status"], verdict["verified_parts"]), ("failed", [0, 3]))
                    self.assertIn("fixture mutant 3 timed out", verdict["reasons"][0])
                    acquisition = ACQUIRE.open_receipt(acquired, pin, RESULT, "acquisition")
                    row = next(row for row in acquisition["requests"] if row["url"] == target)
                    self.assertTrue(row["error"])
                    self.assertIsNone(row["path"])
        fixture = self.fixture({0: "CaughtMutant", 1: "MissedMutant"})
        target = fixture.pin["zips"]["202"]["url"]
        acquired, _, verdict = self.observe(fixture, lambda url: replace(fixture.responses[url], body=b"corrupt")
                                            if url == target else fixture.responses[url])
        self.assertEqual((verdict["status"], verdict["verified_parts"]), ("unknown", [0]))
        self.assertFalse((acquired / "source/artifacts/202.zip").exists())
        fixture.responses.pop(target)
        _, _, verdict = self.observe(fixture)
        self.assertEqual((verdict["status"], verdict["verified_parts"]), ("unknown", [0]))

        fixture = self.fixture({0: "CaughtMutant", 1: "MissedMutant", 3: "Timeout"})
        old_pin = fixture.pin["zips"]["202"]
        other = fixture.pin["zips"]["201"]["url"]
        fixture.pin["zips"]["202"] = self.repin(fixture, old_pin, body=fixture.responses[other].body)
        acquired, _, verdict = self.observe(fixture)
        self.assertEqual((verdict["status"], verdict["verified_parts"]), ("failed", [0, 3]))
        reasons = read(acquired / "attested/evidence.json")["parts"]["1"]["reasons"]
        self.assertIn("differs from the finalized upload", reasons[0])

    def test_complete_clean_reports_require_successful_attempt(self):
        parts = list(range(PART_COUNT))
        outcomes = {part: "MissedMutant" if part == 4 else "CaughtMutant" for part in parts}
        live = self.fixture(outcomes)
        report_pins = live.pin["zips"]
        self.assertEqual(len(report_pins), PART_COUNT)
        for conclusion, status in ((None, "unknown"), ("cancelled", "unknown"), ("failure", "unknown"),
                                   ("timed_out", "unknown"), ("success", "passed")):
            with self.subTest(attempt=conclusion or "in_progress"):
                fixture = live if conclusion is None else self.fixture(outcomes, terminal=conclusion)
                self.assertEqual(fixture.pin["zips"], report_pins)
                acquired = self.output()
                pin = fixture.collect(acquired)
                receipt, output, _ = self.classify(fixture, acquired, pin)
                self.assertEqual(receipt["bounds"]["attempt_conclusion"], conclusion)
                self.assertEqual(receipt["verified_parts"], parts)
                self.assertEqual(receipt["helper_exit"], 0)
                raw = read(output / "stdout.json")
                self.assertEqual(raw["verified_parts"], parts)
                self.assertEqual(raw["status"], "passed")
                self.assertEqual(receipt["status"], status)

    def test_cancel_lost_upload_unrelated_green_and_fresh_handoff(self):
        live = self.fixture({0: "CaughtMutant"})
        _, _, clean = self.observe(live)
        self.assertEqual((clean["status"], clean["verified_parts"]), ("unknown", [0]))
        live = self.fixture({0: "CaughtMutant", 1: "MissedMutant"})
        pinfile, expected, transport = live.seal(self.output())
        acquired = self.output()
        proc = self.cli("acquire", pinfile, expected, transport, acquired)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        pin = proc.stdout.decode().strip()
        failure, recorded, result_pin = self.classify(live, acquired, pin)
        self.assertEqual((failure["status"], failure["helper_exit"]), ("failed", 1))
        cancelled = self.fixture({0: "CaughtMutant", 1: "MissedMutant"}, terminal="cancelled", missing=(1,))
        cancelled_dir, cancelled_pin, lost = self.observe(cancelled)
        self.assertEqual((lost["status"], lost["verified_parts"]), ("unknown", [0]))
        receipt = ACQUIRE.open_receipt(cancelled_dir, cancelled_pin, RESULT, "acquisition")
        unavailable = next(row for row in receipt["requests"] if row["status"] == 404)
        self.assertEqual(unavailable["path"], "unavailable/artifacts/202.zip")
        self.assertNotIn("source/artifacts/202.zip", receipt["files"])
        green = self.fixture({i: "MissedMutant" if i == 4 else "CaughtMutant" for i in range(16)},
                             terminal="success", run_id=42)
        _, _, passed = self.observe(green)
        self.assertEqual((passed["status"], passed["helper_exit"]), ("passed", 0), passed["reasons"])
        self.assertNotEqual(passed["selection"]["run_id"], failure["selection"]["run_id"])
        inspect = self.cli("inspect", acquired, pin)
        self.assertEqual(inspect.returncode, 0, inspect.stderr)
        before = RESULT.strict_json(inspect.stdout)
        self.assertTrue(before["files"]["source/jobs/102.log"])
        self.assertTrue(before["files"]["source/artifacts/202.zip"])
        inspect = self.cli("inspect", recorded, result_pin, "--kind", "classification")
        self.assertEqual(inspect.returncode, 0, inspect.stderr)
        self.assertEqual(RESULT.strict_json(inspect.stdout), failure)
        again, _, _ = self.classify(live, acquired, pin)
        self.assertEqual(again, failure)
        (acquired / "source/artifacts/202.zip").write_bytes(b"tampered")
        inspect = self.cli("inspect", acquired, pin)
        self.assertEqual(inspect.returncode, 2, inspect.stderr)
        self.assertIn(b"Retained evidence files differ", inspect.stderr)

    def cli(self, *args):
        return subprocess.run([sys.executable, "-IB", str(SCRIPT), "--scripts", str(SCRIPTS), *map(str, args)],
                              capture_output=True, env={**os.environ, "PATH": "/nonexistent"})


if __name__ == "__main__":
    os.umask(0o077)
    parser_args = sys.argv[1:]
    SCRIPTS = Path(parser_args.pop(0)).resolve() if parser_args and not parser_args[0].startswith("-") else HERE
    RESULT = ACQUIRE.load_script(SCRIPTS / "nightly-mutation-result")
    if parser_args and parser_args[0] == "worker":
        sys.exit(result_worker(Path(parser_args[1]), *parser_args[2:]))
    unittest.main(argv=[sys.argv[0], *parser_args])

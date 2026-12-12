#!/usr/bin/env python3
"""Standalone fixtures for the offline attempt attestation."""

from contextlib import ExitStack, contextmanager, redirect_stderr
from datetime import datetime, timedelta
from errno import EACCES, EEXIST, EILSEQ, EIO, ENAMETOOLONG, ENOSPC, ENOTDIR
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import stat
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import warnings
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo


VERIFIER = Path(__file__).with_name("nightly-mutation-provenance")
SHA = "a" * 40
REPOSITORY = "fixture/fisher"
API = f"https://api.github.com/repos/{REPOSITORY}/actions"
RUN = 41
CHECKOUT = "Run actions/checkout@" + "b" * 40
UPLOAD = "Run actions/upload-artifact@" + "c" * 40
EXECUTE = 'scripts/check-mutants --jobs 4 --scope "$MUTATION_SCOPE" --shard "$PART/$MUTATION_PARTS" --output target/mutation-part'
WATCHDOG = "mkdir -p target/mutation-part/mutants.out"
COPY = "cp target/mutation-part/memory-kills.log target/mutation-part/mutants.out/"
DONE = "This part of the mutation check gives no verdict. Run scripts/check-mutants without arguments for a verdict."
REPORT = {"memory-kills.log": b"", "outcomes.json": b"{}", "mutants.json": b"[]"}
INVALID_UTC = (
    ("2023-02-28", "2023-03-01", "2023-02-29T00:00:00"),
    ("2024-02-29", "2024-03-01", "2024-02-30T00:00:00"),
    ("2024-02-29", "2024-03-01", "2024-02-29T24:00:00"),
    ("2024-02-29", "2024-03-01", "2024-02-29T23:60:00"),
    ("2024-02-29", "2024-03-01", "2024-02-29T23:59:60"),
)


def stamp(second):
    return f"2026-12-01T01:00:{second:02}Z"


def spanning_times(first, last, split):
    return {
        stamp(second): f"{first if second <= split else last}T01:00:{second:02}Z"
        for second in range(60)
    }


def completed(conclusion="success"):
    return {"status": "completed", "conclusion": conclusion}


class Provenance(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.source = self.root / "source"
        (self.source / "jobs").mkdir(parents=True)
        (self.source / "artifacts").mkdir()
        self.plan = {
            "repository": REPOSITORY, "repository_id": 31, "head_branch": "main",
            "revision": SHA, "run_id": RUN, "run_attempt": 1, "event": "push",
            "workflow_id": 21, "workflow_path": ".github/workflows/check.yml",
            "checkout_action": "b" * 40, "upload_action": "c" * 40,
            "step_numbers": {"checkout": 2, "execute": 5, "watchdog": 6, "upload": 7},
        }
        repository = {"id": 31, "full_name": REPOSITORY}
        self.attempt = {
            **completed(), "id": RUN, "run_attempt": 1, "event": "push", "head_sha": SHA,
            "head_branch": "main", "workflow_id": 21, "path": self.plan["workflow_path"],
            "repository": repository, "head_repository": repository,
            "run_started_at": stamp(0), "updated_at": stamp(59),
        }
        self.invocation = 0
        self.populate_parts(2)

    def populate_parts(self, count):
        self.plan["part_count"] = count
        self.plan["parts"] = [{"part": i, "job_id": 101 + i, "job_name": f"part ({i})"} for i in range(count)]
        self.jobs = [self.job(i) for i in range(count)]
        self.artifacts = []
        for part in range(count):
            self.artifacts.append({"id": 201 + part, "name": f"mutation-part-{part}", "expired": False,
                                   "url": f"{API}/artifacts/{201 + part}", "created_at": stamp(45),
                                   "workflow_run": {"id": RUN, "repository_id": 31,
                                                    "head_repository_id": 31, "head_branch": "main",
                                                    "head_sha": SHA}})
            self.write_zip(part, REPORT.items())

    def job(self, part):
        return {
            **completed(), "id": 101 + part, "run_id": RUN, "run_attempt": 1, "head_sha": SHA,
            "head_branch": "main", "name": f"part ({part})", "url": f"{API}/jobs/{101 + part}",
            "started_at": stamp(1), "completed_at": stamp(50),
            "steps": [
                {**completed(), "number": number, "name": name,
                 "started_at": stamp(first), "completed_at": stamp(last)}
                for number, name, first, last in [
                    (2, CHECKOUT, 2, 8), (5, "Run " + EXECUTE, 10, 30),
                    (6, "Include the watchdog kill log in the part report", 31, 32),
                    (7, UPLOAD, 33, 46),
                ]
            ],
        }

    def write_zip(self, part, files):
        artifact = self.artifacts[part]
        path = self.source / "artifacts" / f"{artifact['id']}.zip"
        with ZipFile(path, "w") as archive:
            for name, body in files:
                archive.writestr(name, body)
        self.write_receipt(part, path.read_bytes())

    def write_receipt(self, part, raw):
        artifact = self.artifacts[part]
        digest = hashlib.sha256(raw).hexdigest()
        artifact.update(size_in_bytes=len(raw), digest="sha256:" + digest)
        log = self.source / "jobs" / f"{101 + part}.log"
        groups = {
            1: [f"Complete job name: part ({part})"],
            2: [f"##[group]{CHECKOUT}", "with:", f"  ref: {SHA}",
                f"  repository: {REPOSITORY}", "env:", "##[endgroup]"],
            7: [f"[command]/usr/bin/git checkout --progress --force {SHA}",
                "[command]/usr/bin/git log -1 --format=%H", SHA],
            10: [f"##[group]Run {EXECUTE}", EXECUTE, "shell: /usr/bin/bash -e {0}", "env:",
                 f"  MUTATION_PARTS: {self.plan['part_count']}", f"  PART: {part}", "  MUTATION_SCOPE: full",
                 "##[endgroup]"],
            11: ["Mutation scope: whole workspace"],
            30: [DONE],
            31: [f"##[group]Run {WATCHDOG}", WATCHDOG, COPY, "shell: /usr/bin/bash -e {0}",
                 "env:", "##[endgroup]"],
            33: [f"##[group]{UPLOAD}", "with:", f"  name: mutation-part-{part}",
                 "  path: target/mutation-part/mutants.out/", "env:", "##[endgroup]"],
            44: [f"SHA256 digest of uploaded artifact zip is {digest}"],
            45: [f"Artifact mutation-part-{part}.zip successfully finalized. Artifact ID {artifact['id']}",
                 f"Artifact mutation-part-{part} has been successfully uploaded! Final size is {len(raw)} bytes. "
                 f"Artifact ID is {artifact['id']}"],
            46: ["Post job cleanup."],
        }
        log.write_text("".join(f"{stamp(sec)[:-1]}.1234567Z {line}\n"
                               for sec, lines in groups.items() for line in lines))

    def retime_part(self, part, times):
        job = self.jobs[part]
        for record in (job, *job["steps"]):
            for key in ("started_at", "completed_at"):
                record[key] = times[record[key]]
        artifact = self.artifacts[part]
        artifact["created_at"] = times[artifact["created_at"]]
        log = self.source / "jobs" / f"{job['id']}.log"
        log.write_text("".join(times[line[:19] + "Z"][:-1] + line[19:]
                               for line in log.read_text().splitlines(keepends=True)))
        return log

    def prepare_invocation(self, duplicates=None, job_pages=False):
        self.invocation += 1
        plan = self.root / "plan.json"
        inputs = {plan: self.plan, self.source / "attempt.json": self.attempt,
                  self.source / "jobs.json": {"total_count": len(self.jobs), "jobs": self.jobs},
                  self.source / "artifacts.json": {"total_count": len(self.artifacts), "artifacts": self.artifacts}}
        if job_pages:
            inputs[self.source / "jobs.json"]["jobs"] = self.jobs[:1]
            inputs[self.source / "jobs.2.json"] = {"total_count": len(self.jobs), "jobs": self.jobs[1:]}
        for path, value in inputs.items():
            raw = json.dumps(value)
            if duplicates and path.name == duplicates[0]:
                old, new = duplicates[1:]
                self.assertIn(old, raw)
                raw = raw.replace(old, new, 1)
            path.write_text(raw)
        output = self.root / f"output-{self.invocation}"
        return [str(VERIFIER), str(plan), str(self.source), str(output)], output

    def run_verifier(self, verified, bad_input=None, duplicates=None, job_pages=False):
        args, output = self.prepare_invocation(duplicates, job_pages)
        result = subprocess.run([sys.executable, "-I", *args],
                                capture_output=True, text=True)
        if bad_input:
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn(bad_input, result.stderr)
            self.assertFalse((output / "attestation.json").exists())
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        return self.check_output(output, verified)

    def check_output(self, output, verified):
        self.assertEqual({path.name for path in output.iterdir()},
                         {"attestation.json", "evidence.json", "reports"})
        self.assertEqual(json.loads((output / "attestation.json").read_text()), {
            "revision": SHA, "run_id": RUN, "run_attempt": self.plan["run_attempt"],
            "part_count": self.plan["part_count"], "verified_parts": verified,
        })
        evidence = json.loads((output / "evidence.json").read_text())
        parts = evidence["parts"]
        self.assertEqual(list(parts), [str(part) for part in range(self.plan["part_count"])])
        self.assertEqual(set(path.name for path in (output / "reports").iterdir()),
                         {f"mutation-part-{part}" for part in verified})
        for index in range(self.plan["part_count"]):
            record = parts[str(index)]
            self.assertEqual(record["job_id"], 101 + index)
            if index in verified:
                artifact = next(row for row in self.artifacts if row["id"] == 201 + index)
                self.assertEqual(record["artifact_id"], artifact["id"])
                self.assertEqual(record["artifact_digest"], artifact["digest"])
                self.assertEqual(record["reasons"], [])
                report_dir = output / "reports" / f"mutation-part-{index}"
                self.assertEqual(record["report_files"], {
                    path.relative_to(report_dir).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
                    for path in report_dir.rglob("*") if path.is_file()
                })
            else:
                self.assertTrue(record["reasons"])
        return parts

    def run_main(self, main, args):
        errors = io.StringIO()
        with patch.object(sys, "argv", args), redirect_stderr(errors):
            status = main()
        return status, errors.getvalue()

    def test_verified_and_cancelled_sibling(self):
        self.run_verifier([0, 1])
        self.attempt["conclusion"] = "cancelled"
        self.jobs[0]["conclusion"] = "cancelled"
        self.run_verifier([1])

    def test_attempt_selection(self):
        for key, wrong in [("run_attempt", True), ("event", "schedule"), ("workflow_id", 99),
                           ("path", ".github/workflows/other.yml"), ("head_sha", "e" * 40),
                           ("status", "in_progress"), ("head_repository", {"id": 91})]:
            with self.subTest(key=key):
                correct = self.attempt[key]
                self.attempt[key] = wrong
                self.run_verifier([], bad_input="attempt")
                self.attempt[key] = correct

    def test_invalid_attempt_timestamps(self):
        for first, last, invalid in INVALID_UTC:
            for start, end in ((invalid, last + "T01:00:00"), (first + "T01:00:00", invalid)):
                with self.subTest(start=start, end=end):
                    self.attempt.update(run_started_at=start + "Z", updated_at=end + "Z")
                    self.run_verifier([], bad_input="attempt")

    def test_invalid_part_api_timestamps(self):
        self.attempt["run_started_at"] = "2023-01-01T00:00:00Z"
        for part in (0, 1):
            for first, last, invalid in INVALID_UTC:
                for target, key, split, stage in (
                    ("job", "started_at", 0, "job:"),
                    ("job", "completed_at", 49, "job:"),
                    ("checkout", "started_at", 1, "job: checkout:"),
                    ("execute", "completed_at", 30, "job: execute:"),
                    ("artifact", "created_at", 44, "artifact:"),
                ):
                    with self.subTest(part=part, invalid=invalid, target=target, key=key):
                        self.populate_parts(2)
                        self.retime_part(part, spanning_times(first, last, split))
                        job = self.jobs[part]
                        records = {"job": job, "checkout": job["steps"][0], "execute": job["steps"][1],
                                   "artifact": self.artifacts[part]}
                        records[target][key] = invalid + "Z"
                        parts = self.run_verifier([1 - part])
                        self.assertTrue(parts[str(part)]["reasons"][0].startswith(stage), parts)

    def test_invalid_log_timestamps(self):
        self.attempt["run_started_at"] = "2023-01-01T00:00:00Z"
        for part in (0, 1):
            for first, last, invalid in INVALID_UTC:
                for split, location in ((0, "before the job name"), (2, "inside checkout"),
                                        (59, "after cleanup")):
                    with self.subTest(part=part, invalid=invalid, location=location):
                        self.populate_parts(2)
                        log = self.retime_part(part, spanning_times(first, last, split))
                        raw = log.read_text()
                        if location == "inside checkout":
                            offset = raw.rindex("\n", 0, raw.index("[command]")) + 1
                        else:
                            offset = 0 if location == "before the job name" else len(raw)
                        log.write_text(raw[:offset] + f"{invalid}.123456789Z Runner message\n" + raw[offset:])
                        parts = self.run_verifier([1 - part])
                        self.assertTrue(parts[str(part)]["reasons"][0].startswith("job log:"), parts)

    def test_valid_leap_day_and_midnight(self):
        for start in (datetime(2024, 2, 29, 1), datetime(2024, 2, 29, 23, 59, 30)):
            with self.subTest(start=start):
                self.populate_parts(2)
                times = {stamp(second): (start + timedelta(seconds=second)).isoformat() + "Z"
                         for second in range(60)}
                self.attempt.update(run_started_at=times[stamp(0)], updated_at=times[stamp(59)])
                for part in (0, 1):
                    self.retime_part(part, times)
                self.run_verifier([0, 1])

    def test_plan_has_unique_job_bindings(self):
        self.plan["parts"][1]["job_id"] = 101
        self.run_verifier([], bad_input="plan")

    def test_in_progress_attempt_with_queued_sibling(self):
        self.attempt.update(status="in_progress", conclusion=None)
        self.jobs[1].update(status="queued", conclusion=None)
        self.run_verifier([], bad_input="attempt")

    def test_failed_step_with_successful_upload(self):
        self.jobs[0]["steps"][1]["conclusion"] = "failure"
        self.run_verifier([1])

    def test_mixed_attempt_missing_job_and_duplicate_rows(self):
        self.jobs[0]["run_attempt"] = 2
        self.run_verifier([1])
        self.jobs[0] = self.job(0)
        self.jobs[0].pop("id")
        self.run_verifier([1])
        self.jobs[0] = self.job(0)
        self.jobs.insert(0, self.job(0))
        self.run_verifier([1])
        self.jobs = self.jobs[2:]
        self.run_verifier([1])

    def test_raw_pages(self):
        self.run_verifier([0, 1], job_pages=True)
        self.run_verifier([0], duplicates=("jobs.2.json", '"id": 102', '"id": 102, "id": 102'),
                          job_pages=True)
        self.jobs.append(self.job(0))
        self.run_verifier([1], job_pages=True)
        self.run_verifier([], bad_input="jobs", job_pages=True,
                          duplicates=("jobs.2.json", '"total_count": 3', '"total_count": 4'))

    def test_log_binding(self):
        first, second = (self.source / "jobs" / f"{i}.log" for i in (101, 102))
        correct = first.read_text()
        first.write_bytes(second.read_bytes())
        self.run_verifier([1])
        for old, new in [("PART: 0", "PART: 1"), ("MUTATION_PARTS: 2", "MUTATION_PARTS: 16"),
                         ("MUTATION_SCOPE: full", "MUTATION_SCOPE: none"),
                         ("Mutation scope: whole workspace", "Mutation scope: selected crates"),
                         (SHA + "\n", "e" * 40 + "\n"),
                         (COPY, "echo omitted"), (DONE, "Process completed with exit code 1."),
                         (DONE, "##[error]Process completed with exit code 1." + "\n"
                          + f"{stamp(30)} {DONE}"),
                         ("2026-12-01T", "2026-11-30T"),
                         ("01:00:45.1234567Z", "01:00:51.1234567Z")]:
            with self.subTest(old=old):
                first.write_text(correct.replace(old, new))
                self.run_verifier([1])
        first.unlink()
        self.run_verifier([1])

    def test_contradictory_log_markers_between_windows(self):
        self.jobs[0]["steps"][2]["started_at"] = stamp(32)
        log = self.source / "jobs/101.log"
        gap = stamp(31)[:-1] + ".1234567Z "
        next_step = stamp(32)[:-1] + ".1234567Z "
        raw = log.read_text().replace(gap, next_step)
        for marker in ("Waiting for watchdog", "##[error]Process completed with exit code 1.",
                       "##[error]The operation was canceled.", "The operation was canceled.",
                       "Mutation scope: selected crates", "Mutation scope: whole workspace"):
            with self.subTest(marker=marker):
                log.write_text(raw.replace(next_step + "##[group]",
                                           gap + marker + "\n" + next_step + "##[group]"))
                self.run_verifier([0, 1] if marker == "Waiting for watchdog" else [1])
        moved_scope = raw.replace(stamp(11)[:-1] + ".1234567Z Mutation scope: whole workspace\n", "")
        log.write_text(moved_scope.replace(next_step + "##[group]", gap + "Mutation scope: whole workspace\n"
                                           + next_step + "##[group]"))
        self.run_verifier([1])

    def test_checkout_evidence_between_steps(self):
        selected = f"[command]/usr/bin/git checkout --progress --force {SHA}"
        head = "[command]/usr/bin/git log -1 --format=%H"
        other = "e" * 40
        for part in (0, 1):
            log = self.source / f"jobs/{101 + part}.log"
            raw = log.read_text()
            execute_at = raw.index(stamp(10)[:-1])
            for lines, valid in [
                (["Waiting for toolchain"], True),
                ([head, SHA], True),
                (["[command]/usr/bin/git rev-parse --verify HEAD", SHA], True),
                (["[command]/usr/bin/git -c protocol.version=2 log -1 --format=%H", SHA], True),
                ([f"HEAD is now at {SHA[:7]} selected revision"], True),
                ([selected], False),
                ([selected.replace(SHA, other), head, other], False),
                ([head, other], False),
                (["[command]/usr/bin/git rev-parse HEAD", other], False),
                ([f"HEAD is now at {other[:7]} another revision"], False),
                ([f"##[group]{CHECKOUT[:-40]}{other}"], False),
                (["[command]/usr/bin/git switch --detach " + other], False),
                (["[command]/usr/bin/git -c protocol.version=2 checkout --force " + other], False),
                (["[command]/usr/bin/git -C /home/runner/work checkout " + other], False),
                (["git -C /home/runner/work checkout " + other], False),
                ([f"##[group]Run git checkout {other}", f"git checkout {other}", "##[endgroup]"], False),
                (["##[group]Run /usr/bin/git checkout " + other], False),
                (["[command]/usr/bin/git -c protocol.version=2 log -1 --format=%H", other], False),
                (["[command]/usr/bin/git -c protocol.version=2 rev-parse --verify HEAD", other], False),
                (["[command]/usr/bin/git -C /home/runner/work rev-parse HEAD", other], False),
                (["[command]/usr/bin/git -C /home/runner/work rev-parse HEAD", SHA], False),
                (["[command]/usr/bin/git config --local core.worktree /home/runner/work/other"], False),
                ([f"[command]/usr/bin/git -c protocol.version=2 fetch --no-tags --prune "
                  f"--no-recurse-submodules --depth=1 origin {SHA}"], False),
                (["[command]/usr/bin/git merge FETCH_HEAD"], False),
                (["git merge FETCH_HEAD"], False),
                *[
                    (["[command]/usr/bin/git " + operation], False)
                    for operation in ("pull", "rebase HEAD~1", "stash pop", f"cherry-pick {other}",
                                      "am patch", "restore --source=HEAD~1 .")
                ],
            ]:
                with self.subTest(part=part, lines=lines):
                    inserted = "".join(f"{stamp(9)[:-1]}.1234567Z {line}\n" for line in lines)
                    log.write_text(raw[:execute_at] + inserted + raw[execute_at:])
                    records = self.run_verifier([0, 1] if valid else [1 - part])
                    if not valid:
                        self.assertTrue(records[str(part)]["reasons"][0].startswith("job log:"))
            log.write_text(raw)

    def test_checkout_setup_records(self):
        log = self.source / "jobs/101.log"
        raw = log.read_text()
        checkout_at = raw.index(stamp(7)[:-1])
        head_at = raw.index(f"{stamp(7)[:-1]}.1234567Z [command]/usr/bin/git log -1 --format=%H")
        setup = [
            "[command]/usr/bin/git version",
            "git version 2.56.1",
            f"[command]/usr/bin/git remote add origin https://github.com/{REPOSITORY}",
            "[command]/usr/bin/git -c protocol.version=2 fetch --no-tags --prune "
            f"--no-recurse-submodules --depth=1 origin {SHA}",
            f"[command]/usr/bin/git rev-parse --verify --quiet {SHA}^{{object}}",
            "[command]/usr/bin/git sparse-checkout disable",
        ]
        advice = [f"{stamp(7)[:-1]}.1234567Z {line}\n" for line in (
            "  git switch -c <new-branch-name>", "  git switch -",
        )]
        for lines, verified in (
            (setup, [0, 1]),
            (setup + [setup[3].replace(SHA, "e" * 40)], [1]),
            (setup + ["[command]/usr/bin/git config --local core.worktree /home/runner/work/other"], [1]),
        ):
            with self.subTest(lines=lines):
                inserted = "".join(f"{stamp(6)[:-1]}.1234567Z {line}\n" for line in lines)
                log.write_text(raw[:checkout_at] + inserted + raw[checkout_at:head_at]
                               + "".join(advice) + raw[head_at:])
                self.run_verifier(verified)

    def test_upload_receipt_log_time_order(self):
        log = self.source / "jobs/101.log"
        raw = log.read_text().replace("45.1234567Z Artifact mutation-part-0.zip",
                                      "45.12345671Z Artifact mutation-part-0.zip")
        log.write_text(raw.replace("45.1234567Z Artifact mutation-part-0 has",
                                   "45.123456711Z Artifact mutation-part-0 has"))
        self.run_verifier([0, 1])
        log.write_text(raw)
        self.run_verifier([1])

    def test_log_fraction_precision(self):
        for part in (0, 1):
            for end, verified in (("123456791", [0, 1]), ("123456789", [1 - part])):
                with self.subTest(part=part, end=end):
                    self.populate_parts(2)
                    log = self.source / "jobs" / f"{101 + part}.log"
                    first = stamp(1)[:-1]
                    raw = log.read_text().replace(first + ".1234567Z", first + "Z")
                    # The final upload records differ by one nanosecond.
                    raw = raw.replace("45.1234567Z Artifact", "45.12345679Z Artifact", 1)
                    raw = raw.replace("45.1234567Z Artifact", f"45.{end}Z Artifact", 1)
                    log.write_text(f"{first}Z Runner start\n{first}.0Z Runner ready\n" + raw)
                    self.run_verifier(verified)

    def test_extra_upload_receipt_for_another_label(self):
        log = self.source / "jobs/101.log"
        raw = log.read_text()
        for marker in ("mutation-part-9.zip successfully finalized. Artifact ID 209",
                       "mutation-part-9 has been successfully uploaded! Final size is 2 bytes. Artifact ID is 209"):
            extra = stamp(45)[:-1] + ".1234567Z Artifact " + marker + "\n"
            first = raw.index(stamp(45)[:-1])
            last = raw.index(stamp(46)[:-1])
            for offset in (first, last):
                with self.subTest(marker=marker, before_expected=offset == first):
                    log.write_text(raw[:offset] + extra + raw[offset:])
                    self.run_verifier([1])

    def test_two_receipts_for_one_artifact(self):
        for owner, claimant in [(0, 1), (1, 0)]:
            with self.subTest(metadata_for=owner):
                self.populate_parts(3)
                identity = self.artifacts[owner]["id"]
                raw = (self.source / f"artifacts/{identity}.zip").read_bytes()
                self.artifacts[claimant]["id"] = identity
                self.write_receipt(claimant, raw)
                self.artifacts.pop(claimant)
                parts = self.run_verifier([2])
                for part in ("0", "1"):
                    self.assertIn(f"artifact: Finalized artifact ID {identity}", parts[part]["reasons"][0])

    def test_upload_metadata_and_replacement(self):
        first = self.artifacts[0]
        for key, wrong in [("name", "mutation-part-1"), ("expired", True), ("size_in_bytes", 123),
                           ("digest", "sha256:" + "e" * 64), ("created_at", stamp(9)),
                           ("workflow_run", None),
                           ("workflow_run", {**first["workflow_run"], "id": RUN + 1}),
                           ("workflow_run", {**first["workflow_run"], "head_repository_id": 99}),
                           ("workflow_run", {**first["workflow_run"], "head_sha": "e" * 40})]:
            with self.subTest(key=key):
                correct = first[key]
                first[key] = wrong
                self.run_verifier([1])
                first[key] = correct
        self.artifacts.append(dict(first))
        self.run_verifier([1])
        self.artifacts.pop()
        copy = {**first, "id": 203, "url": f"{API}/artifacts/203"}
        self.artifacts.append(copy)
        self.run_verifier([0, 1])
        self.artifacts[0] = self.artifacts.pop()
        self.run_verifier([1])

    def test_upload_bytes_and_report_root(self):
        path = self.source / "artifacts/201.zip"
        raw = path.read_bytes()
        path.write_bytes(raw[:-1] + b"1")
        self.run_verifier([1])
        path.unlink()
        self.run_verifier([1])
        broken = b"The uploaded bytes do not contain a ZIP."
        path.write_bytes(broken)
        self.write_receipt(0, broken)
        self.run_verifier([1])
        symlink = ZipInfo("log/alias.log")
        symlink.create_system = 3
        symlink.external_attr = (stat.S_IFLNK | 0o777) << 16
        for files in [[*(REPORT.items()), ("../escape", b"x")],
                      [*(REPORT.items()), ("outcomes.json", b"duplicate")],
                      [*(REPORT.items()), ("log/a.log", b"a"), ("Log/b.log", b"b")],
                      [*(REPORT.items()), (symlink, b"../outcomes.json")],
                      [("outcomes.json", b"{}"), ("mutants.json", b"[]")]]:
            with self.subTest(files=files):
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", UserWarning)
                    self.write_zip(0, files)
                self.run_verifier([1])
        self.assertFalse((self.root / "escape").exists())

    def test_zip_file_and_directory_conflict(self):
        pair = [("log", b"a"), ("log/nested.log", b"b")]
        for entries in (pair, pair[::-1]):
            with self.subTest(entries=entries):
                self.write_zip(0, [*REPORT.items(), *entries])
                parts = self.run_verifier([1])
                self.assertIn("both a file and a directory", parts["0"]["reasons"][0])

    def test_corrupt_zip_member_is_part_local(self):
        for part in (0, 1):
            self.populate_parts(2)
            path = self.source / f"artifacts/{201 + part}.zip"
            original = path.read_bytes()
            # Only the central-directory uncompressed size changes. The CRC is still correct.
            size = original.rindex(b"PK\x01\x02") + 24
            bad_size = original[:size] + struct.pack("<I", 3) + original[size + 4:]
            with ZipFile(path, "a") as archive:
                offset = ZipInfo("log.txt")
                offset.extra = struct.pack("<HHQ", 1, 8, 2**64 - 1)
                archive.writestr(offset, b"log")
            raw = path.read_bytes()
            offset = raw.rindex(b"PK\x01\x02") + 42
            bad_offset = raw[:offset] + b"\xff" * 4 + raw[offset + 4:]
            for kind, data in [("size", bad_size), ("ZIP64 offset", bad_offset),
                               ("CRC", original.replace(b"{}", b"{!")), ("valid", original)]:
                with self.subTest(part=part, kind=kind):
                    path.write_bytes(data)
                    self.write_receipt(part, data)
                    parts = self.run_verifier([0, 1] if kind == "valid" else [1 - part])
                    if kind != "valid":
                        self.assertTrue(parts[str(part)]["reasons"][0].startswith("report ZIP:"))

    def test_underdeclared_zip_member_preserves_sibling(self):
        files = {**REPORT, "memory-kills.log": b"watchdog killed a process\n"}
        for part in (0, 1):
            path = self.source / f"artifacts/{201 + part}.zip"
            for method in (ZIP_STORED, ZIP_DEFLATED):
                with ZipFile(path, "w", compression=method) as archive:
                    for name, body in files.items():
                        archive.writestr(name, body)
                original = path.read_bytes()
                self.write_receipt(part, original)
                records = self.run_verifier([0, 1])
                self.assertEqual(records[str(part)]["report_files"]["memory-kills.log"],
                                 hashlib.sha256(files["memory-kills.log"]).hexdigest())
                central = original.index(b"PK\x01\x02")
                for local in (False, True):
                    with self.subTest(part=part, method=method, local=local):
                        malformed = bytearray(original)
                        for offset in [central + 16, 14] if local else [central + 16]:
                            struct.pack_into("<I", malformed, offset, 0)  # CRC
                            struct.pack_into("<I", malformed, offset + 8, 0)  # Uncompressed size
                        path.write_bytes(malformed)
                        self.write_receipt(part, malformed)
                        records = self.run_verifier([1 - part])
                        self.assertTrue(records[str(part)]["reasons"][0].startswith("report ZIP:"))
            self.write_zip(part, REPORT.items())

    def test_deflate_stream_boundaries(self):
        target = self.source / "artifacts/201.zip"
        files = {**REPORT, "memory-kills.log": b"watchdog record\n"}
        with ZipFile(target, "w", compression=ZIP_DEFLATED) as archive:
            for name, body in files.items():
                archive.writestr(name, body)
            compressed_size = archive.getinfo("memory-kills.log").compress_size
        raw = target.read_bytes()
        start = 30 + len("memory-kills.log")
        for reason, offset, replacement in [
            ("did not end", start, bytes([raw[start] & ~1])),
            ("trailing bytes", start, b"\x03\x00" + bytes(compressed_size - 2)),
            ("local header", 8, struct.pack("<H", ZIP_STORED)),
        ]:
            with self.subTest(reason=reason):
                malformed = raw[:offset] + replacement + raw[offset + len(replacement):]
                target.write_bytes(malformed)
                self.write_receipt(0, malformed)
                records = self.run_verifier([1])
                self.assertIn(reason, records["0"]["reasons"][0])

    def test_zip_data_descriptors_and_large_member(self):
        class Stream(io.BytesIO):
            def seek(self, *args):
                raise io.UnsupportedOperation("append-only ZIP stream")

        files = {**REPORT, "memory-kills.log": b"watchdog record\n" * 150_000}
        path = self.source / "artifacts/201.zip"
        for method in (ZIP_STORED, ZIP_DEFLATED):
            for zip64 in (False, True):
                with self.subTest(method=method, zip64=zip64):
                    stream = Stream()
                    with ZipFile(stream, "w", compression=method) as archive:
                        for name, body in files.items():
                            with archive.open(name, "w", force_zip64=zip64) as member:
                                member.write(body)
                    raw = stream.getvalue()
                    path.write_bytes(raw)
                    self.write_receipt(0, raw)
                    records = self.run_verifier([0, 1])
                    self.assertEqual(records["0"]["report_files"]["memory-kills.log"],
                                     hashlib.sha256(files["memory-kills.log"]).hexdigest())
                    descriptor = raw.index(b"PK\x07\x08")
                    malformed = bytearray(raw)
                    malformed[descriptor + 4] ^= 1
                    path.write_bytes(malformed)
                    self.write_receipt(0, malformed)
                    records = self.run_verifier([1])
                    self.assertTrue(records["0"]["reasons"][0].startswith("report ZIP:"))

    def test_unsupported_zip_path_is_part_local(self):
        for part in (0, 1):
            self.populate_parts(2)
            for name in ["x" * 256, "logs/" + "x" * 300, "logs/" + "é" * 128,
                         "/".join(["d" * 200] * 30 + ["f"]), "d/" * 1500 + "f"]:
                with self.subTest(part=part, length=len(name), segments=name.count("/")):
                    self.write_zip(part, [*REPORT.items(), (name, b"a")])
                    parts = self.run_verifier([1 - part])
                    self.assertIn("path", parts[str(part)]["reasons"][0])
            self.write_zip(part, [*REPORT.items(), ("logs/" + "é" * 100 + ".log", b"a")])
            self.run_verifier([0, 1])

    def test_local_filesystem_rejects_unassigned_zip_name(self):
        try:
            (self.root / "\u0378").mkdir()
        except OSError as error:
            self.assertEqual(error.errno, EILSEQ, error)
        else:
            self.skipTest("The local filesystem accepts U+0378.")
        for part in (0, 1):
            self.populate_parts(2)
            for name in ("log/\u0378.log", "log/\u0378/nested.log"):
                with self.subTest(part=part, name=name):
                    self.write_zip(part, [*REPORT.items(), (name, b"a")])
                    records = self.run_verifier([1 - part])
                    self.assertIn("unsupported by the extraction filesystem", records[str(part)]["reasons"][0])

    def test_member_name_errors_are_part_local(self):
        main = runpy.run_path(str(VERIFIER))["main"]
        for method, name in [("lstat", "unsupported"), ("mkdir", "unsupported/nested.log"),
                             ("open", "unsupported")]:
            original = getattr(Path, method)

            def create(path, *args, **kwargs):
                if path.name == "unsupported":
                    raise OSError(code, "Unsupported member name")
                return original(path, *args, **kwargs)

            for part in (0, 1):
                self.populate_parts(2)
                self.write_zip(part, [*REPORT.items(), (name, b"a")])
                for code in (EILSEQ, ENAMETOOLONG):
                    with self.subTest(method=method, part=part, code=code):
                        args, output = self.prepare_invocation()
                        with patch.object(Path, method, create):
                            status, errors = self.run_main(main, args)
                        self.assertEqual(status, 0, errors)
                        records = self.check_output(output, [1 - part])
                        self.assertIn("unsupported by the extraction filesystem", records[str(part)]["reasons"][0])

    def check_member_aliases(self, first, second, verify):
        for part in (0, 1):
            self.populate_parts(2)
            for left, right in (("", ""), ("/first.log", "/second.log"), ("", "/child"), ("/child", "")):
                with self.subTest(part=part, left=left, right=right):
                    self.write_zip(part, [*REPORT.items(), (first + left, b"a"), (second + right, b"b")])
                    records = verify(part)
                    self.assertIn("Aliased ZIP member path", records[str(part)]["reasons"][0])

    def test_local_filesystem_member_aliases(self):
        # These spellings have different NFC-then-casefold keys, but APFS
        # case-insensitive lookup can resolve both to the same entry.
        first, second = "\u0390", "\u03aa\u0301"
        (self.root / first).mkdir()
        try:
            alias = (self.root / second).samefile(self.root / first)
        except FileNotFoundError:
            alias = False
        if not alias:
            self.skipTest("The local filesystem distinguishes the two Greek spellings.")
        for part, name in enumerate((first, second)):
            self.write_zip(part, [*REPORT.items(), (f"{name}/first.log", b"a"), (f"{name}/second.log", b"b")])
        self.run_verifier([0, 1])
        self.check_member_aliases(first, second, lambda part: self.run_verifier([1 - part]))

    def test_simulated_filesystem_member_aliases_and_rewrites(self):
        main = runpy.run_path(str(VERIFIER))["main"]

        def redirect(method):
            def call(path, *args, **kwargs):
                local = Path(*("stored" if segment == "alias" else segment for segment in path.parts))
                return method(local, *args, **kwargs)
            return call

        def verify(part):
            args, output = self.prepare_invocation()
            with ExitStack() as patches:
                for method in ("lstat", "mkdir", "open"):
                    patches.enter_context(patch.object(Path, method, redirect(getattr(Path, method))))
                status, errors = self.run_main(main, args)
            self.assertEqual(status, 0, errors)
            return self.check_output(output, [1 - part])

        self.check_member_aliases("stored", "alias", verify)
        self.populate_parts(2)
        for part, name in [(0, "alias"), (1, "alias/nested.log")]:
            with self.subTest(part=part, name=name):
                self.write_zip(part, [*REPORT.items(), (name, b"a")])
                records = verify(part)
                self.assertIn("spellings differ", records[str(part)]["reasons"][0])
                self.write_zip(part, REPORT.items())

    def test_report_output_failures_are_fatal(self):
        main = runpy.run_path(str(VERIFIER))["main"]
        self.write_zip(0, [*REPORT.items(), ("log/nested.log", b"a")])

        def fail_at(method, name, error):
            original = getattr(Path, method)

            def call(path, *args, **kwargs):
                if path.name == name:
                    raise error
                return original(path, *args, **kwargs)

            return patch.object(Path, method, call)

        def fail_write(error):
            open_path = Path.open

            @contextmanager
            def write(output):
                with output, patch.object(output, "write", side_effect=error):
                    yield output

            def call(path, mode="r", *args, **kwargs):
                output = open_path(path, mode, *args, **kwargs)
                return write(output) if mode == "xb" else output

            return patch.object(Path, "open", call)

        path_faults = [
            ("mkdir", "mutation-part-0", EILSEQ),
            ("mkdir", "log", EACCES),
            ("mkdir", "log", EEXIST),
            ("open", "nested.log", EEXIST),
            ("open", "nested.log", ENOTDIR),
            ("open", "nested.log", EIO),
            ("lstat", "log", EIO),
        ]
        failures = []
        for method, name, code in path_faults:
            error = OSError(code, "injected output failure")
            failures.append((f"{method} {name}", fail_at(method, name, error), error))
        io_error = OSError(EIO, "IO Error")
        encoding_error = OSError(EILSEQ, "Illegal byte sequence")
        disk_full = OSError(ENOSPC, "Disk full")
        failures.extend([
            ("listdir", patch.object(os, "listdir", side_effect=encoding_error), encoding_error),
            ("write", fail_write(disk_full), disk_full),
            ("write", fail_write(encoding_error), encoding_error),
            ("rename", patch.object(Path, "rename", side_effect=io_error), io_error),
            ("cleanup", patch.object(tempfile.TemporaryDirectory, "cleanup", side_effect=io_error), io_error),
        ])
        for method, failure, error in failures:
            with self.subTest(method=method, code=error.errno):
                args, output = self.prepare_invocation()
                with failure:
                    status, errors = self.run_main(main, args)
                self.assertEqual(status, 2, errors)
                self.assertIn(f"Cannot attest output: {error}", errors)
                self.assertFalse((output / "attestation.json").exists())

    def test_attestation_is_published_only_after_close(self):
        main = runpy.run_path(str(VERIFIER))["main"]
        original_open, original_rename = Path.open, Path.rename

        @contextmanager
        def faulty_file(stream):
            with stream:
                if failure == "write":
                    stream.write("{")
                    raise OSError(ENOSPC, "partial write")
                yield stream
            if failure == "close":
                raise OSError(EIO, "delayed close error")

        def open_file(path, *args, **kwargs):
            stream = original_open(path, *args, **kwargs)
            if path.parent == output and path.name != "evidence.json":
                return faulty_file(stream)
            return stream

        def rename(path, target):
            if failure == "rename" and target == attestation:
                raise OSError(EIO, "failed rename")
            return original_rename(path, target)

        for failure in ("write", "close", "rename"):
            with self.subTest(failure=failure):
                args, output = self.prepare_invocation()
                attestation = output / "attestation.json"
                with patch.object(Path, "open", open_file), patch.object(Path, "rename", rename):
                    status, errors = self.run_main(main, args)
                self.assertEqual(status, 2, errors)
                self.assertIn("Cannot attest output:", errors)
                self.assertFalse(attestation.exists())

    def test_no_payload_interpretation(self):
        self.write_zip(0, {**REPORT, "outcomes.json": b'{"duplicate":1,"duplicate":2}'}.items())
        self.run_verifier([0, 1])

    def test_duplicate_json_fields(self):
        for file, old, alternative, site, scope in [
            ("plan.json", '"job_id": 101', '"job_id": 102', "plan", []),
            ("attempt.json", '"event": "push"', '"event": "schedule"', "attempt", []),
            ("attempt.json", '"full_name": "fixture/fisher"', '"full_name": "other/fisher"', "attempt", []),
            ("jobs.json", '"total_count": 2', '"total_count": 3', "jobs", []),
            ("jobs.json", '"run_attempt": 1', '"run_attempt": 2', None, [1]),
            ("jobs.json", '"number": 2', '"number": 5', None, [1]),
            ("artifacts.json", '"total_count": 2', '"total_count": 3', "artifacts", []),
            ("artifacts.json", '"name": "mutation-part-0"', '"name": "mutation-part-1"', None, [1]),
            ("artifacts.json", '"repository_id": 31', '"repository_id": 32', None, [1]),
        ]:
            for left, right in [(old, alternative), (alternative, old), (old, old)]:
                with self.subTest(file=file, left=left, right=right):
                    self.run_verifier(scope, site, (file, old, f"{left}, {right}"))
        for file, base in [("jobs.json", 101), ("artifacts.json", 201)]:
            old, new = f'"id": {base}', f'"id": {base + 1}'
            for left, right, verified in [(old, new, []), (new, old, []), (old, old, [1])]:
                with self.subTest(file=file, left=left, right=right):
                    self.run_verifier(verified, duplicates=(file, old, f"{left}, {right}"))


if __name__ == "__main__":
    unittest.main()

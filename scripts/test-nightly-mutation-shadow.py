#!/usr/bin/env python3
"""Standalone controls for the inactive nightly template and its offline authority."""

from copy import deepcopy
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Barrier
from types import SimpleNamespace
import unittest

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
import nightly_mutation_schedule as schedule
import nightly_mutation_shadow as shadow

TEMPLATE = SCRIPTS.parent / "docs/guardrails/nightly-mutation-shadow.yml"
FIXTURE = runpy.run_path(str(SCRIPTS / "test-nightly-mutation-provenance.py"))
NIGHT = "2026-12-14"
NEXT = "2026-12-15"
REVISION = FIXTURE["SHA"]
TREE = "d" * 40
PART_STEP_NUMBERS = {"checkout": 3, "execute": 7, "watchdog": 8, "upload": 9}
FIRST_CHECKOUT_EXECUTION = "01:23:09"
WORKFLOW = schedule.Workflow(31, FIXTURE["REPOSITORY"], 21, schedule.WORKFLOW_PATH,
                             sha256(TEMPLATE.read_bytes()).hexdigest())


def stamp(clock, night=NIGHT):
    return f"{night}T{clock}Z"


def event(run_id, slot=0, **changes):
    run = schedule.Run(WORKFLOW, run_id, 1, "schedule", schedule.CRONS[slot], REVISION)
    return replace(run, **changes)


def attempt(run, night, slot, *, ended=False, selection=None, result=None, execution=None):
    return {"run_id": run.run_id, "run_attempt": run.run_attempt, "night": night, "slot": slot,
            "ended": ended, "selection": selection, "result": result, "first_execution_at": execution}


def part_template_steps():
    part = TEMPLATE.read_text().split("  shadow-part:\n", 1)[1].split("\n  shadow-verdict:", 1)[0]
    return ["Set up job", *re.split(r"^      - ", part, flags=re.M)[1:]]


class Admission(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name) / "authority.sqlite"
        schedule.initialize(self.path, NIGHT, WORKFLOW)

    def admit(self, run, clock, *, night=NIGHT, slot=0, attributed=True, rows=(), clear=True,
              main=REVISION, now_night=NIGHT):
        occurrence = schedule.Occurrence(night, slot, run) if attributed else None
        snap = schedule.Snapshot(stamp(clock, now_night), occurrence, main, TREE, list(rows), clear)
        return schedule.admit(self.path, run, lambda: snap)

    def test_dated_occurrence_must_be_authenticated(self):
        run = event(14)
        self.assertEqual(self.admit(run, "01:47:00", attributed=False, now_night=NEXT),
                         ("unknown-night", None))
        self.assertEqual(self.admit(run, "01:47:00", now_night=NEXT), ("expired-or-not-due", None))
        reason, receipt = self.admit(run, "01:47:00", night=NEXT, now_night=NEXT)
        self.assertEqual(reason, "selected")
        self.assertEqual(receipt.occurrence.night, NEXT)
        with self.assertRaisesRegex(ValueError, "Cron differs"):
            self.admit(event(15, 0), "03:41:00", slot=1, now_night=NEXT, night=NEXT)

    def test_replaced_pending_runs_and_wholly_missed_trigger(self):
        for _ in ("observer", "coordinator"):
            report = schedule.observe(NIGHT, stamp("02:53:00"), [])
            night = report["nights"][0]
            self.assertEqual(night["status"], "unknown")
            self.assertEqual(night["slots"][0]["status"], "no-record")
            self.assertEqual(report["failures"], [])
        # The first two pending contenders never ran. The last can reconcile
        # and select without manufacturing rows for its replaced predecessors.
        last = event(13, 2)
        self.assertEqual(self.admit(last, "06:02:00", slot=2)[0], "selected")
        overdue = schedule.observe(NIGHT, stamp("01:23:00", NEXT), [])["nights"][0]
        self.assertEqual([slot["status"] for slot in overdue["slots"]], ["no-record"] * 3)
        self.assertEqual(overdue["status"], "unknown")

    def test_calendar_requires_selection_before_first_checkout_execution(self):
        run = event(41)
        occurrence = schedule.Occurrence(NIGHT, 0, run)
        # These calendar rows exercise the ordering rule independently of the upload fixture.
        for selected, execution, status, expected, reasons in (
            ("01:23:08", FIRST_CHECKOUT_EXECUTION, "passed", "passed", []),
            ("01:23:09", FIRST_CHECKOUT_EXECUTION, "passed", "pending", ["selection-not-before-execution"]),
            ("01:23:09", "01:23:10", "passed", "passed", []),
            ("01:23:09", FIRST_CHECKOUT_EXECUTION, "failed", "failed", []),
            ("01:23:09", "01:23:10", "failed", "failed", []),
        ):
            with self.subTest(selected=selected, execution=execution, result=status):
                selection = schedule.Admission(occurrence, stamp(selected), REVISION, TREE).calendar_selection()
                checkout = {key: selection[key] for key in ("revision", "tree", "run_id", "run_attempt")}
                row = attempt(run, NIGHT, 0, ended=True, selection=selection,
                              result={**checkout, "status": status}, execution=stamp(execution))
                report = schedule.observe(NIGHT, stamp("02:00:00"), [row])
                night = report["nights"][0]
                self.assertEqual(night["status"], expected)
                self.assertEqual(night["reasons"], reasons)
                self.assertEqual(len(night["passes"]), int(expected == "passed"))
                self.assertEqual(len(report["failures"]), int(status == "failed"))

    def test_expired_slot_and_backward_snapshot(self):
        self.assertEqual(self.admit(event(11), "03:50:00"), ("expired-or-not-due", None))
        self.assertEqual(self.admit(event(12, 1), "03:49:59", slot=1), ("stale-observation", None))
        self.assertEqual(self.admit(event(13, 2), "01:23:00", slot=2, now_night=NEXT),
                         ("expired-or-not-due", None))

    def test_boundary_observation_survives_process_handoff(self):
        reader = """
import runpy
import sys
from pathlib import Path

suite, journal = sys.argv[1:]
fixture = runpy.run_path(suite)
schedule = fixture["schedule"]
run = fixture["event"](11)
occurrence = schedule.Occurrence(fixture["NIGHT"], 0, run)
snapshot = schedule.Snapshot(fixture["stamp"]("03:40:59"), occurrence,
                             fixture["REVISION"], fixture["TREE"], [], True)
print(schedule.admit(Path(journal), run, lambda: snapshot)[0])
"""
        for clear, expected in ((False, "reconciliation-hold"), (True, "expired-or-not-due")):
            with self.subTest(clear=clear):
                self.path = self.path.with_name(f"authority-{clear}.sqlite")
                schedule.initialize(self.path, NIGHT, WORKFLOW)
                run = event(11)
                # A trusted time can arrive with unusable main and attempt data.
                payload = {} if clear else {"main": "unavailable", "rows": [{"incomplete": True}]}
                self.assertEqual(self.admit(run, "03:41:00", clear=clear, **payload), (expected, None))
                with self.assertRaisesRegex(ValueError, "No committed admission"):
                    schedule.read_admission(self.path, run)
                process = subprocess.run(
                    [sys.executable, "-IB", "-c", reader, str(Path(__file__).resolve()), str(self.path)],
                    check=True, capture_output=True, text=True,
                )
                self.assertEqual(process.stdout.strip(), "stale-observation")
                self.assertEqual(self.admit(run, "03:41:00"), ("expired-or-not-due", None))
                self.assertEqual(self.admit(event(12, 1), "03:41:00", slot=1)[0], "selected")

    def test_held_clock_rejects_stale_reads_within_a_slot(self):
        run = event(12, 1)
        self.assertEqual(self.admit(run, "03:45:00", slot=1, clear=False), ("reconciliation-hold", None))
        self.assertEqual(self.admit(run, "03:43:00", slot=1, clear=False), ("stale-observation", None))
        self.assertEqual(self.admit(run, "03:44:59", slot=1), ("stale-observation", None))
        self.assertEqual(self.admit(run, "03:45:01", slot=1)[0], "selected")

    def test_invalid_or_foreign_input_does_not_advance_clock(self):
        run = event(11)
        self.assertEqual(self.admit(run, "01:24:00", clear=False), ("reconciliation-hold", None))
        foreign = replace(run, workflow=replace(WORKFLOW, sha256="e" * 64))
        self.assertEqual(schedule.admit(self.path, foreign, lambda: self.fail("Read a foreign workflow.")),
                         ("workflow-drift", None))
        snapshot = schedule.Snapshot(stamp("03:41:00"), schedule.Occurrence(NIGHT, 0, event(99)),
                                     REVISION, TREE, [], False)
        with self.assertRaisesRegex(ValueError, "Occurrence belongs to another run or attempt"):
            schedule.admit(self.path, run, lambda: snapshot)
        with self.assertRaisesRegex(ValueError, "Cron differs"):
            self.admit(run, "03:41:00", slot=1, clear=False)
        with self.assertRaisesRegex(ValueError, "observation"):
            self.admit(run, "99:00:00", clear=False)
        with self.assertRaisesRegex(ValueError, "Invalid fresh main observation"):
            self.admit(run, "02:15:00", main="unavailable")
        with self.assertRaises(ValueError):
            self.admit(run, "02:16:00", rows=[{"incomplete": True}])
        self.assertEqual(self.admit(run, "01:24:01")[0], "selected")

    def test_current_candidate_is_not_its_own_hold(self):
        run = event(21)
        self.assertEqual(self.admit(run, "01:24:00", rows=[attempt(run, NIGHT, 0)])[0], "selected")
        self.assertEqual(schedule.read_admission(self.path, run).main_revision, REVISION)

    def test_parallel_contenders_commit_one_selection(self):
        arrival = Barrier(2)

        def contend(run):
            arrival.wait(timeout=5)
            return self.admit(run, "01:24:00")[0]

        with ThreadPoolExecutor(max_workers=2) as pool:
            statuses = list(pool.map(contend, [event(21), event(22)]))
        self.assertCountEqual(statuses, ["selected", "slot-or-run-used"])

    def test_committed_use_survives_a_restart_and_a_missing_observation(self):
        first, second = event(21), event(22)
        reason, receipt = self.admit(first, "01:24:00")
        self.assertEqual(reason, "selected")
        self.assertEqual(self.admit(second, "01:25:00"), ("slot-or-run-used", None))
        retry = event(23, 1)
        self.assertEqual(self.admit(retry, "03:41:00", slot=1), ("unreconciled-admission", None))
        row = attempt(first, NIGHT, 0, selection=receipt.calendar_selection())
        self.assertEqual(self.admit(retry, "03:41:01", slot=1, rows=[row]),
                         ("prior-attempt-unsettled", None))
        self.assertEqual(self.admit(retry, "03:41:02", slot=1, rows=[dict(row, ended=True)])[0],
                         "selected")
        self.assertEqual(schedule.read_admission(self.path, first), receipt)

    def test_external_use_and_conclusive_prior_reconciliation(self):
        run, retry = event(30), event(31, 1)
        self.assertEqual(self.admit(run, "01:24:00", clear=False), ("reconciliation-hold", None))
        unrelated = attempt(event(99), None, None)
        self.assertEqual(self.admit(run, "01:24:00", rows=[unrelated]),
                         ("prior-attempt-unsettled", None))
        self.assertEqual(self.admit(run, "01:24:00", rows=[attempt(event(98), NIGHT, 0, ended=True)]),
                         ("slot-used", None))
        _, receipt = self.admit(run, "01:25:00")
        selection = receipt.calendar_selection()
        outcome = {key: selection[key] for key in ("revision", "tree", "run_id", "run_attempt")}
        for status in ("passed", "failed"):
            row = attempt(run, NIGHT, 0, ended=True, selection=selection,
                          result={**outcome, "status": status}, execution=stamp("01:25:01"))
            self.assertEqual(self.admit(retry, "03:41:00", slot=1, rows=[row]),
                             ("night-conclusive", None))

    def test_preselection_main_drift_leaves_only_next_slot(self):
        first = event(41)
        reason, receipt = self.admit(first, "01:24:00", main="e" * 40)
        self.assertEqual(reason, "main-drift")
        self.assertEqual(receipt.status, "unknown")
        self.assertIsNone(receipt.calendar_selection())
        with self.assertRaisesRegex(ValueError, "No selected checkout"):
            schedule.read_admission(self.path, first)
        self.assertEqual(self.admit(event(42), "01:30:00"), ("slot-or-run-used", None))
        row = attempt(first, NIGHT, 0, ended=True)
        self.assertEqual(schedule.observe(NIGHT, stamp("02:53:00"), [row])["nights"][0]["status"],
                         "unknown")
        retry = event(43, 1, revision="e" * 40)
        self.assertEqual(self.admit(retry, "03:41:00", slot=1, rows=[row], main="e" * 40)[0],
                         "selected")

    def test_each_consumer_rejects_rerun_with_cached_identity(self):
        run = event(41)
        _, receipt = self.admit(run, "01:24:00")
        rerun = replace(run, run_attempt=2)
        for target in ("all jobs", "part only", "verdict only"):
            with self.subTest(target=target):
                self.assertEqual(self.admit(rerun, "01:25:00"), ("rerun-or-event", None))
                with self.assertRaisesRegex(ValueError, "another run or attempt"):
                    schedule.check_consumer(rerun, receipt)
                with self.assertRaisesRegex(ValueError, "another run or attempt"):
                    schedule.read_admission(self.path, rerun)
        changed = replace(run, workflow=replace(WORKFLOW, sha256="e" * 64))
        self.assertEqual(self.admit(changed, "01:25:00"), ("workflow-drift", None))
        self.assertEqual(schedule.check_consumer(run, receipt), (REVISION, TREE))


class Uploads(unittest.TestCase):
    def setUp(self):
        fixture = self.fixture = FIXTURE["Provenance"]()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.source = fixture.source
        self.run = event(FIXTURE["RUN"])
        occurrence = schedule.Occurrence(NIGHT, 0, self.run)
        self.receipt = schedule.Admission(occurrence, stamp("01:23:01"), REVISION, TREE)
        fixture.populate_parts(16)
        fixture.plan.update(event="schedule", workflow_path=WORKFLOW.path, tree=TREE,
                            step_numbers=dict(PART_STEP_NUMBERS))
        fixture.attempt.update(path=WORKFLOW.path, event="schedule", run_started_at=stamp("01:23:00"),
                               status="in_progress", conclusion=None)
        fixture.attempt.pop("updated_at")
        for part, job in enumerate(fixture.jobs):
            name = fixture.plan["parts"][part]["job_name"] = f"Shadow nightly part {part}"
            job["name"] = name
            if part < 3:
                self.shadow_log(part)
                checkout, execute, watchdog, upload = job["steps"]
                job["steps"] = [
                    self.finished_step("Set up job", 1, 1),
                    self.finished_step("Verify the admission for this part and current attempt", 1, 2),
                    checkout,
                    self.finished_step("Verify the pinned checkout", 8, 9),
                    self.finished_step("Install the pinned Rust toolchain", 9, 9),
                    self.finished_step("Run taiki-e/install-action@073e1fd0bc889c9aee68dbaaa927cde1b5653a83", 9, 10),
                    execute, watchdog, upload,
                ]
                job["started_at"] = stamp("01:23:01")
                job["completed_at"] = stamp("01:23:50")
                for number, step in enumerate(job["steps"], start=1):
                    step["number"] = number
                    for key in ("started_at", "completed_at"):
                        step[key] = stamp(f"01:23:{step[key][17:19]}")
                fixture.artifacts[part].update(created_at=stamp("01:23:45"),
                                               name=schedule.physical_name(self.run, part))
            else:
                job.update(status="queued", conclusion=None, started_at=None, completed_at=None, steps=[])
                (self.source / "jobs" / f"{101 + part}.log").unlink()
                (self.source / "artifacts" / f"{201 + part}.zip").unlink()
        fixture.artifacts = fixture.artifacts[:3]
        self.expected = deepcopy(fixture.plan)
        self.bounds = {"selected_at": self.receipt.at, "attempt_started_at": stamp("01:23:00"),
                       "first_execution_at": stamp(FIRST_CHECKOUT_EXECUTION), "acquired_at": stamp("01:23:55"),
                       "attempt_ended_at": None, "attempt_conclusion": None}

    @staticmethod
    def finished_step(name, first, last):
        return {**FIXTURE["completed"](), "name": name,
                "started_at": FIXTURE["stamp"](first), "completed_at": FIXTURE["stamp"](last)}

    def shadow_log(self, part):
        log = self.source / "jobs" / f"{101 + part}.log"
        log.write_text(log.read_text().replace(f"mutation-part-{part}", schedule.physical_name(self.run, part))
                       .replace(f"Complete job name: part ({part})", f"Complete job name: Shadow nightly part {part}")
                       .replace("2026-12-01T01:00:", f"{NIGHT}T01:23:"))

    def assert_first_checkout_execution(self):
        commands = {}
        for number, body in enumerate(part_template_steps(), start=1):
            command = re.search(r"^        run: (scripts/[^\n]+)$", body, re.M)
            if command:
                commands[number] = command[1]
        self.assertEqual(commands, {5: "scripts/install-rust-toolchain", 7: FIXTURE["EXECUTE"]})
        names = {5: "Install the pinned Rust toolchain", 7: "Run " + FIXTURE["EXECUTE"]}
        starts = []
        for job in self.fixture.jobs:
            for step in job["steps"]:
                if step["number"] in commands and step["started_at"] is not None:
                    self.assertEqual(step["name"], names[step["number"]])
                    starts.append(step["started_at"])
        self.assertEqual(self.bounds["first_execution_at"], min(starts))

    def verify(self, current=None):
        args, output = self.fixture.prepare_invocation(job_pages=True)
        before = {p: sha256(p.read_bytes()).hexdigest() for p in self.source.rglob("*") if p.is_file()}
        records = shadow.verify_parts(current or self.run, self.receipt, Path(args[1]), self.source, output,
                                      expected_plan=self.expected, bounds=self.bounds)
        self.assertEqual(before, {p: sha256(p.read_bytes()).hexdigest()
                                  for p in self.source.rglob("*") if p.is_file()})
        attestation = json.loads((output / "attestation.json").read_bytes())
        accepted = attestation["verified_parts"]
        self.assertEqual({path.name for path in (output / "reports").iterdir()},
                         {f"mutation-part-{part}" for part in accepted})
        self.assertEqual(accepted, [part for part, data in records.items() if not data["reasons"]])
        return records, accepted

    def test_raw_shadow_receipts_map_only_verified_parts(self):
        self.assert_first_checkout_execution()
        records, accepted = self.verify()
        self.assertEqual(accepted, [0, 1, 2])
        self.assertEqual(records[1]["physical_name"], f"nightly-mutation-{self.run.run_id}-1-part-1")
        self.assertEqual(records[1]["artifact_id"], 202)
        self.assertIn("outcomes.json", records[1]["report_files"])
        self.assertIn("Unexpected status", records[3]["reasons"][0])
        args, output = self.fixture.prepare_invocation(job_pages=True)
        records = shadow.LIVE["verify_parts"](*(Path(path) for path in args[1:]),
                                              expected_plan=self.expected, bounds=self.bounds)
        self.assertEqual([part for part in records if not records[part]["reasons"]], [])
        self.assertTrue((output / "attestation.json").is_file())

    def test_first_checkout_execution_can_come_from_a_part_with_no_upload(self):
        steps = deepcopy(self.fixture.jobs[0]["steps"][:5])
        steps[-2]["completed_at"] = stamp("01:23:08")
        steps[-1].update(started_at=stamp("01:23:08"), conclusion="failure")
        self.fixture.jobs[3].update(status="completed", conclusion="failure", steps=steps,
                                    started_at=stamp("01:23:01"), completed_at=stamp("01:23:09"))
        self.bounds["first_execution_at"] = stamp("01:23:08")
        self.assert_first_checkout_execution()
        records, accepted = self.verify()
        self.assertEqual(accepted, [0, 1, 2])
        self.assertIn("Unexpected conclusion", records[3]["reasons"][0])
        (self.source / "jobs" / "103.log").unlink()
        self.assertEqual(self.verify()[1], [0, 1])

    def test_missing_and_shifted_observed_steps_are_rejected(self):
        self.fixture.jobs[0]["steps"].pop()
        steps = self.fixture.jobs[1]["steps"]
        # Shift the observed numbers as if enumeration omitted runner setup.
        steps.pop(0)
        for step in steps:
            step["number"] -= 1
        records, accepted = self.verify()
        self.assertEqual(accepted, [2])
        self.assertIn("Missing upload step.", records[0]["reasons"][0])
        self.assertIn("checkout: Unexpected name.", records[1]["reasons"][0])

    def test_plan_with_old_step_numbers_rejects_correct_observations(self):
        old_numbers = {"checkout": 2, "execute": 6, "watchdog": 7, "upload": 8}
        self.fixture.plan["step_numbers"] = old_numbers
        self.expected["step_numbers"] = dict(old_numbers)
        records, accepted = self.verify()
        self.assertEqual(accepted, [])
        for part in range(3):
            self.assertIn("checkout: Unexpected name.", records[part]["reasons"][0])

    def test_rerun_verdict_and_swapped_job_plan(self):
        with self.assertRaisesRegex(ValueError, "another run or attempt"):
            self.verify(replace(self.run, run_attempt=2))
        args, output = self.fixture.prepare_invocation(job_pages=True)
        with self.assertRaisesRegex(ValueError, "another run or attempt"):
            shadow.classify(replace(self.run, run_attempt=2), self.receipt, Path(args[1]),
                            self.source, output, expected_plan=self.expected, bounds=self.bounds,
                            run_result=lambda *_: self.fail("Rerun entered the result helper."))
        self.fixture.plan["parts"][0]["job_id"], self.fixture.plan["parts"][1]["job_id"] = 102, 101
        with self.assertRaisesRegex(ValueError, "independent selection or job mapping"):
            self.verify()
        self.assertNotEqual(schedule.physical_name(self.run, 1),
                            schedule.physical_name(replace(self.run, run_attempt=2), 1))

    def test_swapped_revision_and_job_attempt(self):
        job = self.fixture.jobs[0]
        job["run_attempt"] = 2
        self.assertEqual(self.verify()[1], [1, 2])
        job.update(run_attempt=1, head_sha="e" * 40)
        self.assertEqual(self.verify()[1], [1, 2])
        self.fixture.attempt["head_sha"] = "e" * 40
        with self.assertRaisesRegex(ValueError, "Unexpected head_sha"):
            self.verify()

    def test_swapped_or_stale_log(self):
        first, second = (self.source / "jobs" / f"{job}.log" for job in (101, 102))
        original = first.read_bytes()
        first.write_bytes(second.read_bytes())
        self.assertEqual(self.verify()[1], [1, 2])
        name = schedule.physical_name(self.run, 0).encode()
        stale = schedule.physical_name(replace(self.run, run_attempt=2), 0).encode()
        first.write_bytes(original.replace(name, stale))
        self.assertEqual(self.verify()[1], [1, 2])

    def test_duplicate_id_and_name_hold_the_affected_parts(self):
        first = self.source / "jobs" / "101.log"
        first.write_bytes(first.read_bytes().replace(b"Artifact ID 201", b"Artifact ID 202")
                          .replace(b"Artifact ID is 201", b"Artifact ID is 202"))
        self.assertEqual(self.verify()[1], [2])
        first.write_bytes(first.read_bytes().replace(b"Artifact ID 202", b"Artifact ID 201")
                          .replace(b"Artifact ID is 202", b"Artifact ID is 201"))
        self.fixture.artifacts.append(dict(self.fixture.artifacts[0], id=None))
        self.assertEqual(self.verify()[1], [1, 2])

    def test_failed_upload_and_mismatched_metadata_or_bytes(self):
        artifact = self.fixture.artifacts[0]
        for key, value in (("digest", "sha256:" + "0" * 64), ("size_in_bytes", 42),
                           ("name", schedule.physical_name(self.run, 1)), ("run_attempt", 2),
                           ("created_at", stamp("01:23:48"))):
            with self.subTest(key=key):
                original = dict(artifact)
                artifact[key] = value
                expected = [2] if key == "name" else [1, 2]
                self.assertEqual(self.verify()[1], expected)
                artifact.clear()
                artifact.update(original)
        archive = self.source / "artifacts" / "201.zip"
        raw = bytearray(archive.read_bytes())
        raw[-1] ^= 1
        archive.write_bytes(raw)
        self.assertEqual(self.verify()[1], [1, 2])
        self.fixture.jobs[1]["steps"][-1]["conclusion"] = "failure"
        self.assertEqual(self.verify()[1], [2])

    def test_missing_queued_job_or_invalid_execution_bound(self):
        self.bounds["first_execution_at"] = stamp("01:23:11")
        self.assertEqual(self.verify()[1], [])
        self.fixture.jobs.pop()
        with self.assertRaisesRegex(ValueError, "omit a planned job"):
            self.verify()

    def test_result_runner_cannot_change_the_verified_handoff(self):
        args, output = self.fixture.prepare_invocation(job_pages=True)

        def altered(options, _tree):
            options.attempt.write_text("{}")
            return SimpleNamespace(stdout=b"{}", stderr=b"", returncode=0)

        with self.assertRaisesRegex(ValueError, "Verified report handoff changed"):
            shadow.classify(self.run, self.receipt, Path(args[1]), self.source, output,
                            expected_plan=self.expected, bounds=self.bounds, run_result=altered)
        self.assertFalse((output / "verdict.json").exists())


class Template(unittest.TestCase):
    def test_inactive_topology_and_names(self):
        source = TEMPLATE.read_text()
        self.assertEqual(re.findall(r"^    - cron: '([^']+)'$", source, re.M), list(schedule.CRONS))
        self.assertIn("concurrency:\n  group: fisher-nightly-mutation-shadow\n  cancel-in-progress: false", source)
        names = re.findall(r"^    name: (.*)$", source, re.M)
        self.assertEqual(names, ["Shadow nightly admission", "Shadow nightly part ${{ matrix.part }}",
                                 "Shadow nightly evidence"])
        self.assertIn("timeout-minutes: 60", source)
        self.assertIn("fail-fast: false", source)
        self.assertIn("part: [" + ", ".join(map(str, range(16))) + "]", source)
        self.assertIn("overwrite: false", source)
        self.assertIn("name: nightly-mutation-${{ github.run_id }}-${{ github.run_attempt }}-part-${{ matrix.part }}",
                      source)
        self.assertIn("if: ${{ always() }}", source)

    def test_part_step_numbers_include_runner_setup(self):
        steps = part_template_steps()
        selectors = {
            "checkout": "uses: actions/checkout@",
            "execute": "id: execute",
            "watchdog": "name: Include the watchdog kill log in the part report",
            "upload": "uses: actions/upload-artifact@",
        }
        actual = {role: [number for number, step in enumerate(steps, start=1) if step.startswith(selector)]
                  for role, selector in selectors.items()}
        self.assertEqual(actual, {role: [number] for role, number in PART_STEP_NUMBERS.items()})

    def test_executables_fail_closed_with_no_adapters(self):
        source = TEMPLATE.read_text()
        scripts = [re.sub(r"^          ", "", body, flags=re.M)
                   for body in re.findall(r"^        run: \|\n((?:^          .+\n)+)", source, re.M)]
        with TemporaryDirectory() as directory:
            output = Path(directory) / "admission"
            env = {"GITHUB_OUTPUT": str(output), "ADMISSION_STATUS": "selected",
                   "GITHUB_RUN_ID": "41", "ADMISSION_RUN": "41",
                   "GITHUB_RUN_ATTEMPT": "1", "ADMISSION_ATTEMPT": "1"}
            for script in (scripts[0], scripts[1], scripts[-1]):
                process = subprocess.run(["bash", "-e", "-c", script], env=env, capture_output=True)
                self.assertEqual(process.returncode, 1)
                self.assertIn(b"unavailable", process.stderr)
            self.assertEqual(output.read_text(), "status=unknown\n")
            env["GITHUB_RUN_ATTEMPT"] = "2"
            for script in (scripts[1], scripts[-1]):
                process = subprocess.run(["bash", "-e", "-c", script], env=env, capture_output=True)
                self.assertEqual(process.returncode, 1)
                self.assertEqual(process.stderr, b"")


if __name__ == "__main__":
    unittest.main()

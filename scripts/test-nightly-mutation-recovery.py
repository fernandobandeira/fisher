"""Offline controls for Q8 and the current landing procedure."""

import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("nightly-mutation-recovery")
READER = os.environ.get("FISHER_RECOVERY_READER", sys.executable)
A = {"revision": "a" * 40, "tree": "1" * 40}
D = {"revision": "d" * 40, "tree": "2" * 40}
E = {"revision": "e" * 40, "tree": "3" * 40}
F = {"revision": "f" * 40, "tree": "4" * 40}
HEAD = "b" * 40
FINDING = {"parts": [3], "violation": "unreviewed survivor in crate", "evidence": "verified-part-3"}


def time(second):
    return f"2026-12-12T20:00:{second:02}Z"


def run_ref(run_id, run_attempt=1):
    return {"run_id": run_id, "run_attempt": run_attempt}


def attempt(kind, tip, run_id, status, observed, *, number=1, created=None, start=None,
            end=None, findings=()):
    return {
        "kind": kind, "at": time(observed), **tip, **run_ref(run_id, number),
        "status": status, "created_at": time(observed - 2 if created is None else created),
        "started_at": None if start is None else time(start),
        "completed_at": None if end is None else time(end),
        "findings": list(findings),
    }


def finding_id(record, finding=FINDING):
    identity = {key: record[key] for key in ("kind", "revision", "tree", "run_id", "run_attempt")}
    identity.update(parts=finding["parts"], violation=finding["violation"])
    return hashlib.sha256(json.dumps(identity, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def snapshot(history, tip=D, push=run_ref(22), nightly="passed"):
    return {
        "version": 1, "history": list(history),
        "main": {**tip, "push_check": push},
        "candidate": {"head": HEAD, "reviewed_head": HEAD, "base": "main",
                      "checks_passed": True, "main_fix": None},
        "nightly_status": nightly,
    }


def failed_attempt(tip=A, run_id=10, observed=4):
    return attempt("nightly", tip, run_id, "pending", observed, start=observed - 1, findings=[FINDING])


def repair_records(ids, tip=D, run_id=21, at=10, repair_id="repair-1"):
    review = {"kind": "review", "at": time(at), **tip,
              "repair_id": repair_id, "incident_ids": ids}
    full = attempt("full-mutation", tip, run_id, "passed", at + 5, start=at + 3, end=at + 4)
    push = attempt("push-check", tip, run_id + 1, "passed", at + 7, start=at + 5, end=at + 6)
    resolution = {"kind": "resolution", "at": time(at + 8), **tip, "repair_id": repair_id,
                  "mutation": run_ref(run_id), "push_check": run_ref(run_id + 1)}
    return [review, full, push, resolution]


class Recovery(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.initial = self.directory / "initial.json"
        self.current = self.directory / "current.json"
        self.failure = failed_attempt()
        self.incident = finding_id(self.failure)
        self.records = [self.failure, *repair_records([self.incident])]
        self.repaired = snapshot(self.records)

    def write(self, path, value):
        path.write_text(json.dumps(value), encoding="utf-8")

    def cli(self, command, *paths, code=0, reader=READER):
        result = subprocess.run([reader, "-I", "-B", str(SCRIPT), command, *map(str, paths)],
                                text=True, capture_output=True)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return json.loads(result.stdout)

    def read(self, value, *, code=0, reader=READER):
        self.write(self.initial, value)
        return self.cli("check", self.initial, code=code, reader=reader)

    def assert_hold(self, decision, ids):
        self.assertEqual(decision["outstanding_incident_ids"], sorted(ids))
        self.assertFalse(decision["ordinary_work_allowed"])
        self.assertEqual(decision["landing"], "hold")

    def test_prior_finding_survives_cancellation_unknown_green_and_duplicate(self):
        cancelled = attempt("nightly", A, 10, "cancelled", 6, created=2, start=3, end=5)
        lost = attempt("nightly", A, 10, "unknown", 7, created=2, start=3)
        green = attempt("nightly", A, 10, "passed", 9, number=2, created=2, start=7, end=8)
        push = attempt("push-check", A, 22, "passed", 8, start=6, end=7)
        value = snapshot([self.failure, cancelled, lost, push, green, self.failure], A, nightly="unknown")
        first = self.read(value, reader=sys.executable)
        self.assert_hold(first, [self.incident])
        self.assertEqual(self.cli("check", self.initial), first)
        self.assertEqual(first["incidents"][0]["observations"], [
            {"at": self.failure["at"], "evidence": FINDING["evidence"]}])

    def test_only_both_exact_fresh_receipts_resolve(self):
        for case in ("missing_review", "missing_mutation", "missing_push", "wrong_attempt",
                     "wrong_base", "wrong_tree", "wrong_tip", "same_tree", "same_revision",
                     "stale", "old_run", "unrelated_nightly", "run_reused", "missing_resolution"):
            records = copy.deepcopy(self.records)
            _, review, full, push, resolution = records
            with self.subTest(case=case):
                if case == "missing_review":
                    records.remove(review)
                elif case == "missing_mutation":
                    records.remove(full)
                elif case == "missing_push":
                    records.remove(push)
                elif case == "wrong_attempt":
                    resolution["mutation"]["run_attempt"] = 2
                elif case == "wrong_base":
                    resolution.update(A)
                elif case == "wrong_tree":
                    full["tree"] = A["tree"]
                elif case == "wrong_tip":
                    push["revision"] = A["revision"]
                elif case in ("same_tree", "same_revision"):
                    field = "tree" if case == "same_tree" else "revision"
                    for record in records[1:]:
                        record[field] = A[field]
                elif case == "stale":
                    full.update(created_at=time(8), started_at=time(9))
                elif case == "old_run":
                    full["created_at"] = time(8)
                elif case == "unrelated_nightly":
                    full["kind"] = "nightly"
                elif case == "run_reused":
                    push.update(run_id=21, run_attempt=2)
                    resolution["push_check"] = run_ref(21, 2)
                else:
                    records.remove(resolution)
                self.assert_hold(self.read(snapshot(records)), [self.incident])

        cleared = self.read(self.repaired)
        self.assertEqual(cleared["outstanding_incident_ids"], [])
        self.assertEqual(cleared["landing"], "ordinary")
        self.assertEqual(cleared["verified_resolutions"][0]["incident_ids"], [self.incident])
        self.assertEqual(cleared["verified_resolutions"][0]["mutation"], run_ref(21))
        self.assertEqual(cleared["verified_resolutions"][0]["push_check"], run_ref(22))

    def test_resolution_replays_at_later_tips(self):
        first = self.read(self.repaired, reader=sys.executable)
        duplicate = [*self.records, *self.records]
        self.assertEqual(self.read(snapshot(duplicate)), first)
        at_e = attempt("push-check", E, 30, "passed", 25, start=23, end=24)
        at_f = attempt("push-check", F, 31, "passed", 30, start=28, end=29)
        for tip, runs, ref in [(E, [at_e], run_ref(30)), (F, [at_e, at_f], run_ref(31))]:
            moved = self.read(snapshot([*duplicate, *runs], tip, ref), reader=sys.executable)
            self.assertEqual(self.cli("check", self.initial), moved)
            self.assertEqual(moved["landing"], "ordinary")
            self.assertEqual(moved["verified_resolutions"], first["verified_resolutions"])
            self.assertEqual(moved["incidents"], first["incidents"])

    def test_resolution_names_only_prior_findings(self):
        other = failed_attempt(A, 11, 6)
        other_id = finding_id(other)
        for covered, outstanding in (([self.incident], [other_id]),
                                     (sorted([self.incident, other_id]), [])):
            value = snapshot([self.failure, other, *repair_records(covered)])
            result = self.read(value)
            self.assertEqual(result["outstanding_incident_ids"], outstanding)
            self.assertEqual(result["landing"], "hold" if outstanding else "ordinary")

        late = failed_attempt(A, 11, 16)
        value = snapshot([*self.records[:3], late, *self.records[3:]])
        decision = self.read(value)
        self.assert_hold(decision, [finding_id(late)])
        self.assertEqual(decision["verified_resolutions"][0]["incident_ids"], [self.incident])
        too_early = copy.deepcopy(value)
        too_early["history"][1]["incident_ids"] = sorted([self.incident, finding_id(late)])
        self.assert_hold(self.read(too_early), [self.incident, finding_id(late)])

    def test_later_nightly_failure_on_repaired_tip_is_separate(self):
        late = failed_attempt(D, 40, 25)
        result = self.read(snapshot([*self.records, late], nightly="failed"))
        self.assert_hold(result, [finding_id(late)])
        self.assertEqual(result["verified_resolutions"][0]["incident_ids"], [self.incident])
        self.assertEqual(len(result["incidents"]), 2)

    def test_later_failed_attempt_or_run_allows_only_reviewed_main_fix(self):
        for failed in (attempt("push-check", D, 22, "failed", 25,
                               number=2, created=15, start=22, end=24),
                       attempt("push-check", D, 42, "failed", 25, start=23, end=24)):
            with self.subTest(failed=failed):
                ref = run_ref(failed["run_id"], failed["run_attempt"])
                value = snapshot([*self.records, failed], push=ref)
                decision = self.read(value)
                self.assert_hold(decision, [])
                self.assertEqual(decision["push_status"], "failed")
                self.assertEqual(len(decision["verified_resolutions"]), 1)
                value["candidate"]["main_fix"] = {
                    "repair_id": "fix-the-push", "incident_ids": [], "push_check": ref}
                self.assertEqual(self.read(value)["landing"], "main-fix")
                value["candidate"]["main_fix"]["push_check"] = run_ref(22)
                self.assertEqual(self.read(value)["landing"], "hold")
                value["main"]["push_check"] = run_ref(22)
                self.assertEqual(self.read(value)["landing"], "hold")

    def test_outstanding_incident_allows_only_named_isolated_main_fix(self):
        push = attempt("push-check", A, 22, "passed", 8, start=6, end=7)
        value = snapshot([self.failure, push], A)
        self.assert_hold(self.read(value), [self.incident])
        value["candidate"]["main_fix"] = {
            "repair_id": "fix-the-guard", "incident_ids": [self.incident], "push_check": None}
        self.assertEqual(self.read(value)["landing"], "main-fix")
        value["candidate"]["checks_passed"] = False
        self.assertEqual(self.read(value)["landing"], "hold")

    def test_missing_pending_or_cancelled_push_holds_previous_green(self):
        statuses = [
            (None, "missing"),
            (attempt("push-check", D, 42, "pending", 25), "pending"),
            (attempt("push-check", D, 42, "cancelled", 25, start=23, end=24), "cancelled"),
        ]
        for push, status in statuses:
            with self.subTest(status=status):
                value = (snapshot(self.records, push=None) if push is None
                         else snapshot([*self.records, push], push=run_ref(42)))
                result = self.read(value)
                self.assertEqual(result["push_status"], status)
                self.assertEqual(result["landing"], "hold")
                self.assertEqual(len(result["verified_resolutions"]), 1)

    def test_missing_night_leaves_green_main_eligible(self):
        result = self.read(snapshot(self.records, nightly="unknown"))
        self.assertEqual(result["nightly_status"], "unknown")
        self.assertTrue(result["ordinary_work_allowed"])
        self.assertEqual(result["landing"], "ordinary")
        self.assertNotIn("retry", result)

    def test_submission_rereads_both_inputs_and_pins_the_reviewed_head(self):
        initial = self.read(self.repaired, reader=sys.executable)
        self.assertEqual(initial, self.cli("check", self.initial))
        self.write(self.current, self.repaired)
        for reader in (sys.executable, READER):
            submitted = self.cli("simulate", self.initial, self.current, reader=reader)
            self.assertEqual(submitted["simulated_submission"], {"head": HEAD, "landing": "ordinary"})

        updated = attempt("push-check", E, 42, "passed", 25, start=23, end=24)
        late = failed_attempt(D, 40, 25)
        changed_head = copy.deepcopy(self.repaired)
        changed_head["candidate"].update(head="c" * 40, reviewed_head="c" * 40)
        for value in (snapshot([*self.records, updated], E, run_ref(42)), snapshot(self.records, E),
                      snapshot(self.records, push=None), snapshot([*self.records, late]),
                      changed_head, snapshot([self.records[3]])):
            with self.subTest(value=value):
                self.write(self.current, value)
                for reader in (sys.executable, READER):
                    result = self.cli("simulate", self.initial, self.current, code=1, reader=reader)
                    self.assertIsNone(result["simulated_submission"])

    def test_same_attempt_contradiction_reopens_affected_incidents(self):
        stopped = attempt("full-mutation", D, 21, "unknown", 25, created=13, start=13,
                          findings=[FINDING])
        first = self.read(snapshot([*self.records, stopped]))
        self.assert_hold(first, [self.incident, finding_id(stopped)])
        self.assertEqual(first["verified_resolutions"], [])
        self.assertEqual(self.cli("check", self.initial), first)

    def test_conflicting_review_or_push_receipt_cannot_release_an_incident(self):
        review = {**self.records[1], "at": time(22), "tree": E["tree"]}
        push = attempt("push-check", D, 22, "failed", 25, created=15, start=15, end=16)
        for conflict in (review, push):
            with self.subTest(conflict=conflict):
                result = self.read(snapshot([*self.records, conflict]))
                self.assert_hold(result, [self.incident])
                self.assertEqual(result["verified_resolutions"], [])

    def test_strict_utc_handoff_controls_and_edition_rejection(self):
        another = failed_attempt(A, 11, 6)
        ids = sorted([self.incident, finding_id(another)])
        records = [self.failure, another, *repair_records(ids)]
        self.assertEqual(self.read(snapshot(records))["landing"], "ordinary")
        for index, observed in ((2, 8), (3, 12), (4, 16), (6, 19)):
            with self.subTest(index=index):
                conflict = attempt("full-mutation", D, 21, "pending", observed, created=7)
                conflict["started_at"] = "2026-12-11T24:00:00Z"
                history = [*records[:index], conflict]
                first = self.read(snapshot(history), code=2, reader=sys.executable)
                second = self.cli("check", self.initial, code=2)
                self.assertEqual(first, second)
                self.assertEqual(second["landing"], "hold")
                self.assertFalse(second["ordinary_work_allowed"])
                self.assertNotIn("outstanding_incident_ids", second)
                self.assertIn("UTC", second["reason"])
                self.write(self.current, snapshot(records))
                self.assertIsNone(self.cli("simulate", self.initial, self.current, code=2)
                                  ["simulated_submission"])

        for edition in (0, 2, True, "1"):
            value = {**self.repaired, "version": edition}
            self.assertIn("version", self.read(value, code=2)["reason"])
        self.initial.write_text('{"version":1,"version":1}', encoding="utf-8")
        self.assertIn("duplicate", self.cli("check", self.initial, code=2)["reason"])
        self.initial.write_text('{"version":1,"number":1e1000}', encoding="utf-8")
        self.assertEqual(self.cli("check", self.initial, code=2)["landing"], "hold")


if __name__ == "__main__":
    unittest.main()

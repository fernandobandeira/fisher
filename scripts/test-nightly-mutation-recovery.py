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


def failure_identity(record):
    return {key: record[key] for key in ("run_id", "run_attempt", "revision", "tree")}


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
        self.retained = failed_attempt()
        self.failure = copy.deepcopy(self.retained)
        self.incident = finding_id(self.failure)
        self.records = [self.failure, *repair_records([self.incident])]
        self.repaired = self.snapshot(self.records)

    def snapshot(self, history, tip=D, push=run_ref(22), nightly="passed", *, retained=None, failures=()):
        return {
            "version": 1, "history": list(history),
            "main": {**tip, "push_check": push},
            "candidate": {"head": HEAD, "reviewed_head": HEAD, "base": "main",
                          "checks_passed": True, "main_fix": None},
            "nightly_status": nightly,
            "failure_evidence": {
                "observed_at": time(59), "failures": [failure_identity(row) for row in failures],
                "events": copy.deepcopy([self.retained] if retained is None else retained),
            },
        }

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

    def assert_invalid(self, value):
        invalid = self.read(value, code=2)
        self.assertFalse(invalid["valid"])
        self.assertFalse(invalid["ordinary_work_allowed"])
        self.assertEqual(invalid["landing"], "hold")
        self.assertIsNone(invalid["simulated_submission"])
        for key in ("incidents", "outstanding_incident_ids", "verified_resolutions", "failure_bindings"):
            self.assertNotIn(key, invalid)
        self.write(self.current, self.repaired)
        for paths in ((self.initial, self.current), (self.current, self.initial)):
            self.assertEqual(self.cli("simulate", *paths, code=2), invalid)
        return invalid

    def test_green_push_and_candidate_require_bound_failed_summary(self):
        push = attempt("push-check", A, 22, "passed", 8, start=6, end=7)
        value = self.snapshot([push], A, nightly="failed", retained=[])
        legacy = copy.deepcopy(value)
        del legacy["failure_evidence"]
        self.assert_invalid(legacy)
        self.assertIn("failed nightly summary", self.assert_invalid(value)["reason"])

        value["failure_evidence"]["failures"] = [failure_identity(self.retained)]
        self.assertIn("lacks verified retained evidence", self.assert_invalid(value)["reason"])

        unknown = self.snapshot([push], A, nightly="unknown", retained=[])
        cleared = self.read(unknown)
        self.assertTrue(cleared["ordinary_work_allowed"])
        self.assertEqual(cleared["failure_bindings"], {"observed_at": time(59), "failures": []})
        self.write(self.current, unknown)
        self.assertEqual(self.cli("simulate", self.initial, self.current)["simulated_submission"],
                         {"head": HEAD, "landing": "ordinary"})

    def test_complete_retained_sightings_are_required_even_outside_calendar(self):
        other = {"parts": [7], "violation": "mutant timeout", "evidence": "verified-part-7"}
        capture = {**self.retained, "findings": [FINDING, other]}
        late = {**self.retained, "at": time(25), "status": "cancelled", "completed_at": time(23),
                "findings": [{**other, "evidence": "retained-after-cancellation"}]}
        value = self.snapshot([copy.deepcopy(capture), *self.records[1:], copy.deepcopy(late)],
                              nightly="unknown", retained=[capture, late])
        self.assert_hold(self.read(value), [finding_id(capture, other)])

        for field, wrong in (("run_id", 99), ("run_attempt", 2), ("revision", D["revision"]),
                             ("tree", "e" * 40), ("at", time(26)), ("completed_at", time(24)),
                             ("parts", [9]), ("violation", "different violation"), ("evidence", "different reference")):
            with self.subTest(field=field):
                altered = copy.deepcopy(value)
                event = altered["history"][-1]
                target = event if field in event else event["findings"][0]
                target[field] = wrong
                self.assertIn("complete verified retained sightings", self.assert_invalid(altered)["reason"])

        for index, finding in ((0, 1), (-1, 0)):
            with self.subTest(index=index):
                omitted = copy.deepcopy(value)
                omitted["history"][index]["findings"].pop(finding)
                self.assert_invalid(omitted)
        stale = copy.deepcopy(value)
        stale["failure_evidence"]["observed_at"] = time(24)
        self.assertIn("follows the failure evidence read", self.assert_invalid(stale)["reason"])

    def test_failure_evidence_schema_and_exact_calendar_identity(self):
        value = self.snapshot(self.records, nightly="failed", failures=[self.retained])
        for field, wrong in (("run_id", True), ("run_attempt", 2), ("revision", D["revision"]), ("tree", D["tree"])):
            with self.subTest(field=field):
                bad = copy.deepcopy(value)
                bad["failure_evidence"]["failures"][0][field] = wrong
                self.assert_invalid(bad)

        future = {**self.retained, "at": "2026-12-12T20:01:00Z"}
        for field, wrong in (("observed_at", "2026-12-12T24:00:00Z"), ("failures", None),
                             ("events", {}), ("events", [future]), ("events", [self.records[3]])):
            with self.subTest(field=field, wrong=wrong):
                bad = copy.deepcopy(value)
                bad["failure_evidence"][field] = wrong
                self.assert_invalid(bad)

    def test_calendar_bindings_include_all_findings_and_only_verified_resolutions(self):
        extra = {"parts": [7], "violation": "mutant timeout", "evidence": "verified-part-7"}
        capture = {**self.retained, "findings": [FINDING, extra]}
        extra_id = finding_id(capture, extra)
        repeat = {**self.retained, "at": time(25),
                  "findings": [{**FINDING, "evidence": "later-verified-part-3"}]}
        new_night = failed_attempt(D, 23, 28)
        for resolved in ([], [self.incident], [self.incident, extra_id]):
            records = [capture, *repair_records(resolved)] if resolved else [capture, self.records[3]]
            value = self.snapshot([*records, repeat, new_night, capture],
                                  nightly="failed", retained=[new_night, repeat, capture, self.retained],
                                  failures=[new_night, capture, capture])
            result = self.read(value)
            self.assert_hold(result, {self.incident, extra_id, finding_id(new_night)} - set(resolved))
            self.assertEqual(result["failure_bindings"], {"observed_at": time(59), "failures": [
                {**failure_identity(capture), "incident_ids": sorted([self.incident, extra_id]),
                 "resolved_incident_ids": sorted(resolved)},
                {**failure_identity(new_night), "incident_ids": [finding_id(new_night)],
                 "resolved_incident_ids": []},
            ]})
            original = next(incident for incident in result["incidents"] if incident["incident_id"] == self.incident)
            self.assertEqual(original["observations"], [
                {"at": capture["at"], "evidence": FINDING["evidence"]},
                {"at": repeat["at"], "evidence": repeat["findings"][0]["evidence"]},
            ])

    def test_later_independent_finding_from_same_attempt_holds_after_repair(self):
        repeat = {**self.retained, "at": time(24)}
        value = self.snapshot([*self.records, copy.deepcopy(repeat)], nightly="failed",
                              retained=[self.retained, repeat], failures=[self.retained])
        repaired = self.read(value)
        self.assertEqual(repaired["landing"], "ordinary")
        original, = repaired["incidents"]
        self.assertEqual(original["observations"], [
            {"at": time(4), "evidence": FINDING["evidence"]},
            {"at": time(24), "evidence": FINDING["evidence"]},
        ])

        other = {**FINDING, "parts": [4]}
        late = {**self.retained, "at": time(25), "findings": [other]}
        current = self.snapshot([*self.records, copy.deepcopy(late)], nightly="failed",
                                retained=[self.retained, late], failures=[self.retained])
        late_id = finding_id(late, other)
        result = self.read(current)
        self.assert_hold(result, [late_id])
        self.assertEqual(result["failure_bindings"]["failures"][0]["resolved_incident_ids"], [self.incident])
        self.write(self.current, current)
        self.assertIsNone(self.cli("simulate", self.initial, self.current, code=1)["simulated_submission"])
        current["history"].pop()
        self.assert_invalid(current)

    def test_prior_finding_survives_cancellation_unknown_green_and_duplicate(self):
        cancelled = attempt("nightly", A, 10, "cancelled", 6, created=2, start=3, end=5)
        lost = attempt("nightly", A, 10, "unknown", 7, created=2, start=3)
        green = attempt("nightly", A, 10, "passed", 9, number=2, created=2, start=7, end=8)
        push = attempt("push-check", A, 22, "passed", 8, start=6, end=7)
        value = self.snapshot([self.failure, cancelled, lost, push, green, self.failure], A, nightly="unknown")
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
                decision = self.read(self.snapshot(records, failures=[self.retained]))
                self.assert_hold(decision, [self.incident])
                self.assertEqual(decision["failure_bindings"]["failures"][0]["resolved_incident_ids"], [])

        cleared = self.read(self.repaired)
        self.assertEqual(cleared["outstanding_incident_ids"], [])
        self.assertEqual(cleared["landing"], "ordinary")
        self.assertEqual(cleared["verified_resolutions"][0]["incident_ids"], [self.incident])
        self.assertEqual(cleared["verified_resolutions"][0]["mutation"], run_ref(21))
        self.assertEqual(cleared["verified_resolutions"][0]["push_check"], run_ref(22))

    def test_resolution_replays_at_later_tips(self):
        first = self.read(self.repaired, reader=sys.executable)
        duplicate = [*self.records, *self.records]
        self.assertEqual(self.read(self.snapshot(duplicate)), first)
        at_e = attempt("push-check", E, 30, "passed", 25, start=23, end=24)
        at_f = attempt("push-check", F, 31, "passed", 30, start=28, end=29)
        for tip, runs, ref in [(E, [at_e], run_ref(30)), (F, [at_e, at_f], run_ref(31))]:
            moved = self.read(self.snapshot([*duplicate, *runs], tip, ref), reader=sys.executable)
            self.assertEqual(self.cli("check", self.initial), moved)
            self.assertEqual(moved["landing"], "ordinary")
            self.assertEqual(moved["verified_resolutions"], first["verified_resolutions"])
            self.assertEqual(moved["incidents"], first["incidents"])

    def test_resolution_names_only_prior_findings(self):
        other = failed_attempt(A, 11, 6)
        other_id = finding_id(other)
        for covered, outstanding in (([self.incident], [other_id]),
                                     (sorted([self.incident, other_id]), [])):
            value = self.snapshot([self.failure, other, *repair_records(covered)], retained=[self.retained, other])
            result = self.read(value)
            self.assertEqual(result["outstanding_incident_ids"], outstanding)
            self.assertEqual(result["landing"], "hold" if outstanding else "ordinary")

        late = failed_attempt(A, 11, 16)
        value = self.snapshot([*self.records[:3], late, *self.records[3:]], retained=[self.retained, late])
        decision = self.read(value)
        self.assert_hold(decision, [finding_id(late)])
        self.assertEqual(decision["verified_resolutions"][0]["incident_ids"], [self.incident])
        too_early = copy.deepcopy(value)
        too_early["history"][1]["incident_ids"] = sorted([self.incident, finding_id(late)])
        self.assert_hold(self.read(too_early), [self.incident, finding_id(late)])

    def test_later_nightly_failure_on_repaired_tip_is_separate(self):
        late = failed_attempt(D, 40, 25)
        result = self.read(self.snapshot([*self.records, late], nightly="failed",
                                         retained=[self.retained, late], failures=[late]))
        self.assert_hold(result, [finding_id(late)])
        self.assertEqual(result["verified_resolutions"][0]["incident_ids"], [self.incident])
        self.assertEqual(len(result["incidents"]), 2)

    def test_later_failed_attempt_or_run_allows_only_reviewed_main_fix(self):
        for failed in (attempt("push-check", D, 22, "failed", 25,
                               number=2, created=15, start=22, end=24),
                       attempt("push-check", D, 42, "failed", 25, start=23, end=24)):
            with self.subTest(failed=failed):
                ref = run_ref(failed["run_id"], failed["run_attempt"])
                value = self.snapshot([*self.records, failed], push=ref)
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
        value = self.snapshot([self.failure, push], A)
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
                value = (self.snapshot(self.records, push=None) if push is None
                         else self.snapshot([*self.records, push], push=run_ref(42)))
                result = self.read(value)
                self.assertEqual(result["push_status"], status)
                self.assertEqual(result["landing"], "hold")
                self.assertEqual(len(result["verified_resolutions"]), 1)

    def test_missing_night_leaves_green_main_eligible(self):
        result = self.read(self.snapshot(self.records, nightly="unknown"))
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
        for value in (self.snapshot([*self.records, updated], E, run_ref(42)), self.snapshot(self.records, E),
                      self.snapshot(self.records, push=None),
                      self.snapshot([*self.records, late], retained=[self.retained, late]),
                      changed_head, self.snapshot([self.records[3]], retained=[])):
            with self.subTest(value=value):
                self.write(self.current, value)
                for reader in (sys.executable, READER):
                    result = self.cli("simulate", self.initial, self.current, code=1, reader=reader)
                    self.assertIsNone(result["simulated_submission"])

    def test_same_attempt_contradiction_reopens_affected_incidents(self):
        stopped = attempt("full-mutation", D, 21, "unknown", 25, created=13, start=13,
                          findings=[FINDING])
        first = self.read(self.snapshot([*self.records, stopped], retained=[self.retained, stopped]))
        self.assert_hold(first, [self.incident, finding_id(stopped)])
        self.assertEqual(first["verified_resolutions"], [])
        self.assertEqual(self.cli("check", self.initial), first)

    def test_new_nonterminal_read_conflicts_with_same_terminal_receipt(self):
        for index in (2, 3):
            receipt = self.records[index]
            for status in ("pending", "unknown"):
                with self.subTest(kind=receipt["kind"], status=status):
                    earlier = {**receipt, "at": receipt["completed_at"], "status": status, "completed_at": None}
                    records = [*self.records[:index], earlier, *self.records[index:], earlier]
                    self.assertEqual(self.read(self.snapshot(records))["landing"], "ordinary")
                    for conflict_at in (18, 25):
                        resolution = {**self.records[-1], "at": time(19)}
                        conflict = {**earlier, "at": time(conflict_at)}
                        bad = sorted([*records[:-2], resolution, conflict], key=lambda row: row["at"])
                        current = self.snapshot([*bad, earlier])
                        result = self.read(current)
                        self.assert_hold(result, [self.incident])
                        self.assertEqual(result["verified_resolutions"], [])
                        self.assertEqual(result["push_status"], "unknown" if index == 3 else "passed")
                        self.write(self.current, current)
                        self.assertIsNone(self.cli("simulate", self.initial, self.current, code=1)
                                          ["simulated_submission"])

                    # Each new receipt is independent of the conflicting attempts.
                    fresh = repair_records([self.incident], run_id=41, at=26)[1:]
                    recovered = self.read(self.snapshot([*bad, *fresh], push=run_ref(42)))
                    self.assertEqual(recovered["landing"], "ordinary")
                    self.assertEqual(recovered["verified_resolutions"][0]["mutation"], run_ref(41))

        red_push = {**self.records[3], "status": "failed"}
        pending = {**red_push, "at": time(26), "status": "pending", "completed_at": None}
        self.assert_hold(self.read(self.snapshot([red_push, pending], retained=[])), [])

    def test_verified_full_mutation_failure_allows_only_an_isolated_fix(self):
        failed = {**self.records[2], "status": "failed", "findings": [FINDING]}
        value = self.snapshot([*self.records[:2], copy.deepcopy(failed), *self.records[3:]],
                              nightly="failed", retained=[self.retained, failed], failures=[self.retained])
        ids = [self.incident, finding_id(failed)]
        result = self.read(value)
        self.assert_hold(result, ids)
        self.assertEqual(result["failure_bindings"]["failures"][0]["incident_ids"], [self.incident])
        self.assertEqual(result["verified_resolutions"], [])
        value["candidate"]["main_fix"] = {"repair_id": "fix-mutation", "incident_ids": ids, "push_check": None}
        fix = self.read(value)
        self.assertFalse(fix["ordinary_work_allowed"])
        self.assertEqual(fix["landing"], "main-fix")
        self.write(self.current, value)
        self.assertEqual(self.cli("simulate", self.initial, self.current)["simulated_submission"],
                         {"head": HEAD, "landing": "main-fix"})

        value["failure_evidence"]["failures"] = [failure_identity(failed)]
        self.assertIn("lacks verified retained evidence", self.assert_invalid(value)["reason"])

    def test_conflicting_review_or_push_receipt_cannot_release_an_incident(self):
        review = {**self.records[1], "at": time(22), "tree": E["tree"]}
        push = attempt("push-check", D, 22, "failed", 25, created=15, start=15, end=16)
        for conflict in (review, push):
            with self.subTest(conflict=conflict):
                result = self.read(self.snapshot([*self.records, conflict]))
                self.assert_hold(result, [self.incident])
                self.assertEqual(result["verified_resolutions"], [])

    def test_strict_utc_handoff_controls_and_edition_rejection(self):
        another = failed_attempt(A, 11, 6)
        ids = sorted([self.incident, finding_id(another)])
        records = [self.failure, another, *repair_records(ids)]
        retained = [self.retained, another]
        self.assertEqual(self.read(self.snapshot(records, retained=retained))["landing"], "ordinary")
        for index, observed in ((2, 8), (3, 12), (4, 16), (6, 19)):
            with self.subTest(index=index):
                conflict = attempt("full-mutation", D, 21, "pending", observed, created=7)
                conflict["started_at"] = "2026-12-11T24:00:00Z"
                history = [*records[:index], conflict]
                first = self.read(self.snapshot(history, retained=retained), code=2, reader=sys.executable)
                second = self.cli("check", self.initial, code=2)
                self.assertEqual(first, second)
                self.assertEqual(second["landing"], "hold")
                self.assertFalse(second["ordinary_work_allowed"])
                self.assertNotIn("outstanding_incident_ids", second)
                self.assertIn("UTC", second["reason"])
                self.write(self.current, self.snapshot(records, retained=retained))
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

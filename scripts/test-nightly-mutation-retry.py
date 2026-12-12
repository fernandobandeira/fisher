#!/usr/bin/env python3
"""Offline ticket fixtures for the retry and notification component."""

from pathlib import Path
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
NIGHT = "2026-12-14"
NEXT = "2026-12-15"
POLICY = {"first_night": NIGHT, "selection_time": "01:23", "deadline_minutes": 90,
          "retry_offsets_minutes": [138, 246]}
INCIDENT = "R101-attempt1-part1"


def at(clock, night=NIGHT):
    return f"{night}T{clock}Z"


def attempt(run=101, night=NIGHT, slot=0, clock="01:23:00", execution="01:23:01",
            revision="A", ended=False, result="unknown", run_attempt=1):
    ids = {"run_id": run, "run_attempt": run_attempt}
    checkout = dict(ids, revision=revision, tree="t" + revision)
    return dict(ids, night=night, slot=slot,
                selection=dict(checkout, at=at(clock, night), main_tip_verified=True),
                first_execution_at=at(execution, night), ended=ended,
                result=dict(checkout, status=result) if result is not None else None)


def observation(clock, records=(), *, night=NIGHT, incidents=(), receipts=(), policy=POLICY):
    now = at(clock, night)
    return {
        "calendar": {"now": now, "policy": policy, "attempts": list(records)},
        "outstanding_incident_ids": list(incidents),
        "reconciliation": {"acquired_at": now, "complete": True, "reservations": list(receipts),
                           "attempts": [{key: row[key] for key in ("run_id", "run_attempt", "ended")}
                                        for row in records]},
    }


def receipt(token, *, run=102, night=NIGHT, slot=1, used="03:41:00", run_attempt=1):
    return {"reservation_id": token, "night": night, "slot": slot, "run_id": run,
            "run_attempt": run_attempt, "used_at": at(used, night)}


def handoff_trace():
    partial = attempt()
    failed = dict(partial, result=dict(partial["result"], status="failed"))
    cancelled = dict(partial, ended=True, result=None)
    green = attempt(run=201, night=NEXT, ended=True, revision="B", result="passed")
    return [
        observation("02:52:58", [partial]),
        observation("02:52:59", [failed], incidents=[INCIDENT]),
        observation("03:41:00", [cancelled], incidents=[INCIDENT]),
        observation("02:53:00", [green], night=NEXT, incidents=[INCIDENT]),
        observation("03:41:00", [green], night=NEXT, incidents=[INCIDENT]),
    ]


class Retry(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.state = Path(self.directory.name) / "retry.sqlite"

    def command(self):
        return [sys.executable, "-IB", str(HERE / "nightly-mutation-retry"), str(self.state)]

    def run_read(self, read):
        proc = subprocess.run(self.command(), input=json.dumps(read).encode(), capture_output=True)
        self.assertEqual(proc.returncode, 0, proc.stderr.decode())
        return json.loads(proc.stdout)

    def test_deadline_missing_and_duplicate(self):
        first = self.run_read(observation("02:52:59"))
        self.assertEqual(first["calendar"]["nights"][0]["status"], "pending")
        self.assertEqual(first["alerts"], [])
        due = observation("02:53:00")
        second = self.run_read(due)
        self.assertEqual(second["calendar"]["attempts"], [])
        self.assertEqual(second["calendar"]["nights"][0]["status"], "unknown")
        self.assertFalse(second["confirmed_stop"])
        self.assertEqual(second["alerts"], [{"kind": "unknown-night", "night": NIGHT,
                                             "proposed_at": at("02:53:00")}])
        replay = self.run_read(due)
        self.assertEqual(replay["unknown_nights"], [NIGHT])
        self.assertEqual(replay["alerts"], [])
        self.assertEqual(replay["alert_history"], second["alerts"])
        self.assertEqual(replay["retry"]["status"], "none")
        self.assertEqual(self.run_read(observation("03:41:00"))["retry"]["status"], "reserved")

    def test_live_failure_at_each_boundary(self):
        for seen in ("02:52:59", "02:53:00", "02:54:00"):
            with self.subTest(seen=seen):
                self.state = self.state.with_name(seen.replace(":", "") + ".sqlite")
                partial = attempt()
                if seen == "02:54:00":
                    self.assertEqual(len(self.run_read(observation("02:53:00", [partial]))["alerts"]), 1)
                partial["result"]["status"] = "failed"
                result = self.run_read(observation(seen, [partial]))
                self.assertEqual(result["calendar"]["nights"][0]["status"], "failed")
                self.assertFalse(result["calendar"]["failures"][0]["record"]["ended"])
                self.assertTrue(result["confirmed_stop"])
                self.assertIn("confirmed-stop", result["retry"]["reasons"])

    def test_shared_trace(self):
        actual = [self.run_read(read) for read in handoff_trace()]
        self.assertEqual([row["calendar"]["nights"][0]["status"] for row in actual],
                         ["pending", "failed", "unknown", "unknown", "unknown"])
        self.assertEqual([row["confirmed_stop"] for row in actual], [False, True, True, True, True])
        self.assertEqual([row["retry"]["status"] for row in actual], ["held"] * 5)
        self.assertEqual([len(row["alerts"]) for row in actual], [0, 0, 1, 0, 0])
        self.assertEqual(actual[3]["calendar"]["nights"][1]["status"], "passed")
        self.assertEqual(actual[4]["attempt_history"][0]["selection"]["revision"], "A")
        self.assertEqual(actual[4]["outstanding_incident_ids"], [INCIDENT])

    def test_queued_holds_and_authentication(self):
        partial = attempt()
        for reason, read in [
            ("live-attempt", observation("03:41:00", [partial])),
            ("live-attempt", observation("03:41:00")),
            ("fresh-reconciliation-required", observation("03:41:00", [dict(partial, ended=True)])),
        ]:
            if reason == "fresh-reconciliation-required":
                read["reconciliation"]["acquired_at"] = at("03:40:59")
            result = self.run_read(read)
            self.assertFalse(result["confirmed_stop"])
            self.assertIn(reason, result["retry"]["reasons"])
        ended = dict(partial, ended=True, result=None)
        self.assertEqual(self.run_read(observation("03:42:00", [ended]))["retry"]["status"], "reserved")

    def test_changed_main_retry_preserves_original(self):
        original = attempt(ended=True)
        first = self.run_read(observation("03:41:00", [original]))
        reservation = first["retry"]["reservation"]
        retried = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03", revision="B",
                          ended=True, result="passed")
        result = self.run_read(observation("03:52:00", [retried],
                                          receipts=[receipt(reservation["reservation_id"])]))
        self.assertEqual(result["calendar"]["nights"][0]["passes"][0]["revision"], "B")
        self.assertEqual([row["selection"]["revision"] for row in result["attempt_history"]], ["A", "B"])
        self.assertFalse(result["attempt_history"][0]["passed"])
        self.assertEqual(self.run_read(observation("05:29:00"))["retry"]["status"], "none")

    def test_same_night_pass_with_open_incident(self):
        good = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03", revision="B",
                       ended=True, result="passed")
        result = self.run_read(observation("04:41:00", [good], incidents=[INCIDENT]))
        self.assertEqual(result["calendar"]["nights"][0]["status"], "passed")
        self.assertTrue(result["confirmed_stop"])
        self.assertIn("confirmed-stop", result["retry"]["reasons"])

    def test_attempt_cannot_be_reattributed_by_receipt(self):
        original = attempt(run=102, ended=True)
        self.run_read(observation("02:53:00", [original]))
        shifted = dict(original, slot=1, selection=None, first_execution_at=None)
        output = self.run_read(observation("03:42:00", [shifted], receipts=[receipt("historic")]))
        self.assertEqual(output["attempt_history"][0]["slot"], 0)
        self.assertIn("ambiguous-reservation", output["retry"]["reasons"])
        self.assertIn("ambiguous-attempt", output["retry"]["reasons"])

    def test_absent_null_and_delayed_consumption(self):
        for absent in (True, False):
            with self.subTest(absent=absent):
                self.state = self.state.with_name(f"ambiguous-{absent}.sqlite")
                claimed = self.run_read(observation("03:41:00"))["retry"]["reservation"]
                verified = receipt(claimed["reservation_id"])
                ambiguous = dict(verified, night=None)
                if absent:
                    del ambiguous["night"]
                running = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03")
                bad = self.run_read(observation("03:42:00", [running], receipts=[ambiguous]))
                self.assertIn("ambiguous-reservation", bad["retry"]["reasons"])
                self.assertIn("reservation-unreconciled", bad["retry"]["reasons"])
                good = self.run_read(observation("03:43:00", [running], receipts=[verified, verified]))
                self.assertEqual(good["retry"], {"status": "held", "reasons": ["live-attempt"]})
                ended = dict(running, ended=True)
                later = self.run_read(observation("03:44:00", [ended]))
                self.assertEqual(later["retry"]["status"], "none")
                self.assertEqual(self.run_read(observation("05:29:00"))["retry"]["reservation"]["slot"], 2)

    def test_consumption_survives_live_exit(self):
        granted = self.run_read(observation("03:41:00"))["retry"]["reservation"]
        running = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03")
        live = self.run_read(observation("03:42:00", [running],
                                        receipts=[receipt(granted["reservation_id"])]))
        self.assertEqual(live["retry"]["status"], "held")
        self.assertIn("live-attempt", live["retry"]["reasons"])
        ended = self.run_read(observation("03:43:00", [dict(running, ended=True)]))
        self.assertEqual(ended["retry"]["status"], "none")
        later = self.run_read(observation("05:29:00"))
        self.assertEqual(later["retry"]["status"], "reserved")
        self.assertEqual(later["retry"]["reservation"]["slot"], 2)

    def test_reservation_ambiguity_survives_missing_snapshot(self):
        bad = dict(receipt("independent"), night=None)
        result = self.run_read(observation("03:41:00", receipts=[bad]))
        self.assertEqual(result["retry"]["status"], "held")
        self.assertIn("ambiguous-reservation", result["retry"]["reasons"])
        result = self.run_read(observation("05:29:00"))
        self.assertIn("ambiguous-reservation", result["retry"]["reasons"])

    def test_receipt_requires_exact_identity_and_time(self):
        running = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03", ended=True)
        expected = self.run_read(observation("03:41:00"))["retry"]["reservation"]
        verified = receipt(expected["reservation_id"])
        for index, bad in enumerate([dict(verified, run_attempt=2),
                                     dict(verified, used_at=at("03:44:00")),
                                     dict(verified, used_at=at("03:40:59")),
                                     dict(verified, used_at=at("03:41:03"))]):
            result = self.run_read(observation(f"03:42:0{index}", [running], receipts=[bad]))
            self.assertIn("reservation-unreconciled", result["retry"]["reasons"])
        valid = self.run_read(observation("03:43:00", [running], receipts=[verified]))
        self.assertEqual(valid["retry"]["status"], "none")

    def test_two_nights_same_slot(self):
        prev = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03", ended=True)
        used = receipt("historic")
        for data in [
            observation("03:42:00", [prev], receipts=[used]),
            observation("03:41:00", night=NEXT, receipts=[used]),
        ]:
            result = self.run_read(data)
        self.assertEqual(result["retry"]["status"], "reserved")
        self.assertEqual(result["retry"]["reservation"]["night"], NEXT)
        self.assertEqual(result["retry"]["reservation"]["slot"], 1)
        self.assertEqual(result["unknown_nights"], [NIGHT, NEXT])

    def test_competing_processes_and_restart(self):
        read = observation("03:41:00")
        raw = json.dumps(read).encode()
        processes = [subprocess.Popen(self.command(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                      stderr=subprocess.PIPE) for _ in range(4)]
        for proc in processes:
            proc.stdin.write(raw)
            proc.stdin.close()
            proc.stdin = None
        results = []
        for proc in processes:
            stdout, stderr = proc.communicate(timeout=20)
            self.assertEqual(proc.returncode, 0, stderr.decode())
            results.append(json.loads(stdout))
        self.assertEqual(sorted(row["retry"]["status"] for row in results),
                         ["held", "held", "held", "reserved"])
        self.assertEqual(sum(len(row["alerts"]) for row in results), 1)
        restarted = self.run_read(observation("05:29:00"))
        self.assertEqual(restarted["retry"], {"status": "held", "reasons": ["reservation-unreconciled"]})

    def test_tied_and_stale_windows(self):
        policy = dict(POLICY, retry_offsets_minutes=[1440])
        tied = self.run_read(observation("01:23:00", night=NEXT, policy=policy))
        self.assertEqual(tied["retry"]["reasons"], ["ambiguous-slot-window"])
        stale = self.run_read(observation("03:41:00", policy=policy))
        self.assertEqual(stale["retry"]["reasons"], ["policy-or-observation-conflict"])

    def test_bad_input_cannot_update_state(self):
        read = observation("03:41:00")
        raw = json.dumps(read).replace('"outstanding_incident_ids": []',
                                       '"outstanding_incident_ids": [], "outstanding_incident_ids": []')
        proc = subprocess.run(self.command(), input=raw.encode(), capture_output=True)
        self.assertEqual(proc.returncode, 2)
        self.assertEqual(proc.stdout, b"")
        self.assertFalse(self.state.exists())

    def test_missing_incident_list_blocks_due_retry(self):
        read = observation("03:41:00")
        del read["outstanding_incident_ids"]
        proc = subprocess.run(self.command(), input=json.dumps(read).encode(), capture_output=True)
        self.assertEqual(proc.returncode, 2, proc.stderr.decode())
        self.assertEqual(proc.stdout, b"")
        self.assertIn(b"outstanding_incident_ids", proc.stderr)
        self.assertFalse(self.state.exists())
        read["outstanding_incident_ids"] = []
        self.assertEqual(self.run_read(read)["retry"]["status"], "reserved")

    def test_conflicting_receipts_do_not_depend_on_order(self):
        row = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03", ended=True)
        good = receipt("historic")
        bad = dict(good, night=None)
        for index, receipts in enumerate(([good, bad], [bad, good])):
            self.state = self.state.with_name(f"conflict{index}.sqlite")
            result = self.run_read(observation("03:42:00", [row], receipts=receipts))
            self.assertIn("ambiguous-reservation", result["retry"]["reasons"])
            with sqlite3.connect(self.state) as db:
                state = json.loads(db.execute("SELECT data FROM retry_state").fetchone()[0])
            self.assertEqual(state["reservations"], {})


CONTROLS = [
    ('if night not in state["notices"]:', "if True:", "test_deadline_missing_and_duplicate"),
    ('bool(incidents or report["failures"])', 'bool(report["failures"])', "test_shared_trace"),
    ('bool(incidents or report["failures"])', 'bool(incidents)', "test_live_failure_at_each_boundary"),
    ('if fresh:\n        reconcile_receipts', 'if fresh and "live-attempt" not in holds:\n        reconcile_receipts',
     "test_consumption_survives_live_exit"),
    ('unresolved.add(token)\n        else:', 'pass\n        else:', "test_reservation_ambiguity_survives_missing_snapshot"),
    ('or known[key]["conflict"] or', "or", "test_attempt_cannot_be_reattributed_by_receipt"),
    ('if any(row["receipt"] is None for row in state["reservations"].values()):',
     'if False:', "test_competing_processes_and_restart"),
    ('occupied.update(scope(row) for row in state["reservations"].values())',
     'occupied.update(key for key in slots if any(key[1] == row["slot"] for row in state["reservations"].values()))',
     "test_two_nights_same_slot"),
    ('    if not fields(observation, "calendar outstanding_incident_ids reconciliation"):',
     '    observation.setdefault("outstanding_incident_ids", [])\n'
     '    if not fields(observation, "calendar outstanding_incident_ids reconciliation"):',
     "test_missing_incident_list_blocks_due_retry"),
]


def check_controls():
    implementation = (HERE / "nightly-mutation-retry").read_text()
    for old, new, test in CONTROLS:
        if implementation.count(old) != 1:
            raise RuntimeError(f"Control target is absent or ambiguous in {test}")
        with tempfile.TemporaryDirectory() as directory:
            broken_copy = Path(directory)
            for path in (Path(__file__).resolve(), HERE / "nightly-mutation-calendar"):
                shutil.copyfile(path, broken_copy / path.name)
            (broken_copy / "nightly-mutation-retry").write_text(implementation.replace(old, new))
            proc = subprocess.run([sys.executable, "-IB", str(broken_copy / Path(__file__).name),
                                   f"Retry.{test}"], capture_output=True, text=True)
            if proc.returncode != 1 or "AssertionError" not in proc.stderr:
                raise RuntimeError(f"Control did not fail its assertion in {test}\n{proc.stderr}")
            print(f"Detected broken control in {test}")


if __name__ == "__main__":
    if sys.argv[1:] == ["--controls"]:
        check_controls()
    else:
        unittest.main()

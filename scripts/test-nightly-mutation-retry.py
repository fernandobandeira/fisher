#!/usr/bin/env python3
"""Offline ticket fixtures for the retry and notification component."""

from contextlib import closing
import json
from pathlib import Path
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
FIRST_FINDING = "a" * 64
SECOND_FINDING = "b" * 64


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


def failure_binding(record, ids=(FIRST_FINDING,), resolved=(FIRST_FINDING,)):
    return {key: record["result"][key] for key in ("run_id", "run_attempt", "revision", "tree")} | {
        "incident_ids": list(ids), "resolved_incident_ids": list(resolved),
    }


def bind_failures(read, *bindings):
    return dict(read, failure_bindings={"observed_at": read["calendar"]["now"],
                                        "failures": list(bindings)})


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

    def command(self, *flags):
        return [sys.executable, "-IB", str(HERE / "nightly-mutation-retry"), *flags, str(self.state)]

    def run_read(self, read):
        proc = subprocess.run(self.command(), input=json.dumps(read).encode(), capture_output=True)
        self.assertEqual(proc.returncode, 0, proc.stderr.decode())
        return json.loads(proc.stdout)

    def assert_unavailable(self, proc):
        self.assertEqual(proc.returncode, 2, proc.stderr.decode())
        self.assertEqual(proc.stdout, b"")
        self.assertTrue(proc.stderr.strip())

    def crash_after_commit(self, read):
        proc = subprocess.run(
            [sys.executable, "-IB", "-c",
             "import json, os, runpy, sys; "
             "runpy.run_path(sys.argv[1])['decide'](json.load(sys.stdin), sys.argv[2]); os._exit(76)",
             str(HERE / "nightly-mutation-retry"), str(self.state)],
            input=json.dumps(read).encode(), capture_output=True,
        )
        self.assertEqual(proc.returncode, 76, proc.stderr.decode())
        self.assertEqual(proc.stdout, b"")

    def test_resolved_history_preserves_calendar_and_requires_fresh_reconciliation(self):
        historical = attempt(ended=True, result="failed")
        read = observation("03:41:00", [historical], night=NEXT)
        legacy = self.run_read(read)
        self.assertTrue(legacy["confirmed_stop"])
        self.assertEqual(legacy["retry"]["reasons"], ["confirmed-stop"])

        repaired = bind_failures(read, failure_binding(historical))
        stale = dict(repaired, reconciliation=dict(repaired["reconciliation"], acquired_at=at("03:40:59", NEXT)))
        held = self.run_read(stale)
        self.assertFalse(held["confirmed_stop"])
        self.assertEqual(held["retry"]["reasons"], ["fresh-reconciliation-required"])
        current = self.run_read(repaired)
        self.assertEqual(current["calendar"], legacy["calendar"])
        self.assertEqual([night["status"] for night in current["calendar"]["nights"]], ["failed", "unknown"])
        self.assertEqual(current["unknown_nights"], [NEXT])
        self.assertFalse(current["confirmed_stop"])
        self.assertEqual(current["retry"]["status"], "reserved")
        self.assertEqual(current["retry"]["reservation"]["night"], NEXT)
        self.assertEqual(current["retry"]["reservation"]["slot"], 1)

    def test_all_findings_on_one_attempt_must_be_resolved(self):
        historical = attempt(ended=True, result="failed")
        ids = (FIRST_FINDING, SECOND_FINDING)
        binding = failure_binding(historical, ids)
        read = observation("03:41:00", [historical], night=NEXT, incidents=[SECOND_FINDING])
        held = self.run_read(bind_failures(read, binding))
        self.assertTrue(held["confirmed_stop"])
        self.assertEqual(held["retry"]["reasons"], ["confirmed-stop"])
        released = dict(read, outstanding_incident_ids=[])
        # A missing outstanding ID cannot make an incompletely resolved row clear.
        proc = subprocess.run(self.command(), input=json.dumps(bind_failures(released, binding)).encode(),
                              capture_output=True)
        self.assert_unavailable(proc)
        current = self.run_read(bind_failures(released, failure_binding(historical, ids, ids)))
        self.assertFalse(current["confirmed_stop"])
        self.assertEqual(current["retry"]["status"], "reserved")

    def test_new_or_unattributed_failure_is_not_covered_by_historical_repair(self):
        historical = attempt(ended=True, result="failed")
        current = dict(attempt(run=201, night=NEXT, ended=True, result="failed"), night=None)
        binding = failure_binding(historical)
        read = observation("03:41:00", [historical, current], night=NEXT)
        missing = self.run_read(bind_failures(read, binding))
        self.assertTrue(missing["confirmed_stop"])
        self.assertEqual(missing["retry"]["status"], "held")
        read["outstanding_incident_ids"] = [SECOND_FINDING]
        unresolved = self.run_read(bind_failures(read, binding, failure_binding(current, (SECOND_FINDING,), ())))
        self.assertTrue(unresolved["confirmed_stop"])
        self.assertEqual(len(unresolved["calendar"]["failures"]), 2)
        self.assertEqual(unresolved["calendar"]["unattributed"][0]["record"], current)
        read["outstanding_incident_ids"] = []
        resolved = self.run_read(bind_failures(read, binding, failure_binding(current, (SECOND_FINDING,),
                                                                               (SECOND_FINDING,))))
        self.assertFalse(resolved["confirmed_stop"])
        self.assertEqual(resolved["retry"]["reasons"], ["ambiguous-attempt"])

    def test_invalid_bindings_cannot_update_state(self):
        historical = attempt(run=1, ended=True, result="failed")
        second = attempt(run=2, ended=True, result="failed")
        read = observation("03:41:00", [historical, second], night=NEXT)
        binding = failure_binding(historical)
        other = failure_binding(second, (SECOND_FINDING,), (SECOND_FINDING,))
        for invalid in (
            None, True, {"observed_at": at("03:40:59", NEXT), "failures": [binding, other]},
            {"observed_at": at("03:41:01", NEXT), "failures": [binding, other]},
            {"observed_at": read["calendar"]["now"], "failures": {}},
            *(bind_failures(read, bad, other)["failure_bindings"] for bad in (
                dict(binding, run_id=True), dict(binding, run_attempt=2), dict(binding, revision="B"),
                dict(binding, tree="tB"), dict(binding, tree=[]), dict(binding, resolved=True),
                dict(binding, incident_ids=[]), dict(binding, incident_ids=[FIRST_FINDING] * 2),
                dict(binding, incident_ids=[FIRST_FINDING.upper()]),
                dict(binding, incident_ids=[{}]),
                dict(binding, resolved_incident_ids=[FIRST_FINDING] * 2),
                dict(binding, resolved_incident_ids=[SECOND_FINDING]),
            )),
            bind_failures(read, binding, binding, other)["failure_bindings"],
            bind_failures(read, binding, failure_binding(second))["failure_bindings"],
        ):
            with self.subTest(binding=invalid):
                payload = dict(read, failure_bindings=invalid)
                self.assert_unavailable(subprocess.run(self.command(), input=json.dumps(payload).encode(),
                                                       capture_output=True))
                self.assertFalse(self.state.exists())
        payload = bind_failures(dict(read, outstanding_incident_ids=[FIRST_FINDING]), binding, other)
        self.assert_unavailable(subprocess.run(self.command(), input=json.dumps(payload).encode(),
                                               capture_output=True))
        self.assertFalse(self.state.exists())

    def test_alert_read_recovers_commit_before_acknowledgement(self):
        self.state = self.state.with_name("retry ?#%.sqlite")
        self.crash_after_commit(observation("02:53:00"))
        first = {"kind": "unknown-night", "night": NIGHT, "proposed_at": at("02:53:00")}
        second = {"kind": "unknown-night", "night": NEXT, "proposed_at": at("02:53:00", NEXT)}
        for expected in ([first], [first, second]):
            before = self.state.read_bytes(), self.state.stat().st_mtime_ns, set(self.state.parent.iterdir())
            for _ in range(2):
                alerts = subprocess.run(self.command("--alerts"), input=b"unused", capture_output=True)
                self.assertEqual(alerts.returncode, 0, alerts.stderr.decode())
                self.assertEqual(json.loads(alerts.stdout), expected)
                self.assertEqual(
                    (self.state.read_bytes(), self.state.stat().st_mtime_ns, set(self.state.parent.iterdir())),
                    before,
                )
            if expected == [first]:
                followup = self.run_read(observation("02:53:00", night=NEXT))
                self.assertEqual(followup["alerts"], [second])
                self.assertEqual(followup["retry"]["status"], "none")
        self.assertEqual(self.run_read(observation("03:41:00", night=NEXT))["retry"]["status"], "reserved")

    def test_readback_distinguishes_empty_from_unavailable(self):
        flags = ("--alerts", "--pending")
        for flag in flags:
            self.assert_unavailable(subprocess.run(self.command(flag), input=b"", capture_output=True))
        self.assertFalse(self.state.exists())
        self.run_read(observation("02:52:59"))
        for flag in flags:
            empty = subprocess.run(self.command(flag), input=b"", capture_output=True)
            self.assertEqual(empty.returncode, 0, empty.stderr.decode())
            self.assertEqual(json.loads(empty.stdout), [])
        original = self.state.read_bytes()
        for sql in ("PRAGMA user_version = 0", "PRAGMA user_version = 2", "DELETE FROM retry_state",
                    "UPDATE retry_state SET data = '{}'", "UPDATE retry_state SET data = 'invalid JSON'",
                    "PRAGMA journal_mode = WAL"):
            with self.subTest(sql=sql):
                self.state.write_bytes(original)
                with closing(sqlite3.connect(self.state)) as db, db:
                    db.execute(sql).fetchall()
                before = self.state.read_bytes(), set(self.state.parent.iterdir())
                for flag in flags:
                    self.assert_unavailable(subprocess.run(self.command(flag), input=b"", capture_output=True))
                self.assertEqual((self.state.read_bytes(), set(self.state.parent.iterdir())), before)
        self.state.write_bytes(b"not a SQLite journal")
        for flag in flags:
            self.assert_unavailable(subprocess.run(self.command(flag), input=b"", capture_output=True))

    def test_pending_read_recovers_commit_before_response(self):
        self.crash_after_commit(observation("03:41:00"))
        before = self.state.read_bytes(), self.state.stat().st_mtime_ns, set(self.state.parent.iterdir())
        pending = subprocess.run(self.command("--pending"), input=b"", capture_output=True)
        self.assertEqual(pending.returncode, 0, pending.stderr.decode())
        reservations = json.loads(pending.stdout)
        self.assertEqual(len(reservations), 1)
        grant = reservations[0]
        self.assertEqual(grant, {"night": NIGHT, "slot": 1, "reserved_at": at("03:41:00"),
                                 "reservation_id": grant["reservation_id"]})
        self.assertTrue(grant["reservation_id"])
        repeated = subprocess.run(self.command("--pending"), input=b"", capture_output=True)
        self.assertEqual(repeated.stdout, pending.stdout)
        self.assertEqual((self.state.read_bytes(), self.state.stat().st_mtime_ns, set(self.state.parent.iterdir())),
                         before)
        held = self.run_read(observation("03:42:00"))
        self.assertEqual(held["retry"]["reasons"], ["reservation-unreconciled"])
        running = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03")
        exact = receipt(grant["reservation_id"])
        reconciled = self.run_read(observation("03:43:00", [running], receipts=[exact]))
        self.assertEqual(reconciled["retry"]["reasons"], ["live-attempt"])
        ended = dict(running, ended=True)
        replay = self.run_read(observation("03:44:00", [ended], receipts=[exact]))
        self.assertEqual(replay["retry"]["status"], "none")
        pending = subprocess.run(self.command("--pending"), input=b"", capture_output=True)
        self.assertEqual(pending.returncode, 0, pending.stderr.decode())
        self.assertEqual(json.loads(pending.stdout), [])

    def test_receipt_rejects_hour_24(self):
        granted = self.run_read(observation("03:41:00"))["retry"]["reservation"]
        row = attempt(run=102, slot=1, ended=True)
        row.update(selection=None, first_execution_at=None, result=None)
        bad = receipt(granted["reservation_id"], used="24:00:00")
        output = self.run_read(observation("03:41:00", [row], night=NEXT, receipts=[bad]))
        self.assertEqual(output["retry"]["status"], "held")
        self.assertEqual(output["retry"]["reasons"], ["ambiguous-reservation", "reservation-unreconciled"])

    def test_numeric_alias_receipts_hold_in_both_orders(self):
        row = attempt(run=1, slot=1, clock="03:41:02", execution="03:41:03", ended=True)
        for key in ("slot", "run_id", "run_attempt"):
            for alias in (True, 1.0):
                for bad_first in (True, False):
                    with self.subTest(key=key, alias=alias, bad_first=bad_first):
                        self.state = self.state.with_name(f"{key}-{alias}-{bad_first}.sqlite")
                        grant = self.run_read(observation("03:41:00"))["retry"]["reservation"]
                        good = receipt(grant["reservation_id"], run=1)
                        bad = dict(good, **{key: alias})
                        receipts = [bad, good] if bad_first else [good, bad]
                        output = self.run_read(observation("05:29:00", [row], receipts=receipts))
                        self.assertEqual(output["retry"]["status"], "held")
                        self.assertEqual(output["retry"]["reasons"],
                                         ["ambiguous-reservation", "reservation-unreconciled"])
                        corrected = self.run_read(observation("05:30:00", [row], receipts=[good, good]))
                        self.assertEqual(corrected["retry"]["status"], "reserved")

    def test_receipt_respects_retained_selection_and_execution(self):
        for selection, execution in ((True, False), (False, True), (True, True)):
            with self.subTest(selection=selection, execution=execution):
                self.state = self.state.with_name(f"{selection}-{execution}.sqlite")
                grant = self.run_read(observation("03:41:00"))["retry"]["reservation"]
                row = attempt(run=102, slot=1, clock="03:41:02", execution="03:41:03", result=None)
                if not selection:
                    row["selection"] = None
                if not execution:
                    row["first_execution_at"] = None
                self.run_read(observation("03:42:00", [row]))
                terminal = dict(row, selection=None, first_execution_at=None, ended=True)
                late = receipt(grant["reservation_id"], used="03:43:00")
                held = self.run_read(observation("05:29:00", [terminal], receipts=[late]))
                self.assertEqual(held["retry"]["status"], "held")
                self.assertEqual(held["retry"]["reasons"],
                                 ["ambiguous-reservation", "reservation-unreconciled"])
                correct = receipt(grant["reservation_id"])
                output = self.run_read(observation("05:30:00", [terminal], receipts=[correct]))
                self.assertEqual(output["retry"]["reservation"]["slot"], 2)

    def reserve_for_unselected_attempt(self, *, execution=None):
        grant = self.run_read(observation("03:41:00"))["retry"]["reservation"]
        self.assertEqual(grant["slot"], 1)
        live = dict(attempt(run=79, slot=1, result=None), selection=None, first_execution_at=execution)
        used = receipt(grant["reservation_id"], run=79, used="03:41:05")
        return live, used

    def accept_receipt_before_attempt_bounds(self, *, execution=None):
        live, used = self.reserve_for_unselected_attempt(execution=execution)
        accepted = self.run_read(observation("03:42:00", [live], receipts=[used]))
        self.assertEqual(accepted["retry"], {"status": "held", "reasons": ["live-attempt"]})
        return live, used

    def test_retained_receipt_conflicts_with_late_attempt_bounds(self):
        held = {"status": "held", "reasons": ["ambiguous-reservation"]}
        selected = attempt(run=79, slot=1, clock="03:41:02")["selection"]
        executed = at("03:41:03")
        for selection, execution in ((selected, None), (None, executed), (selected, executed)):
            for repeat in (False, True):
                with self.subTest(selection=selection, execution=execution, repeat=repeat):
                    name = f"{selection is not None}-{execution is not None}-{repeat}.sqlite"
                    self.state = self.state.with_name(name)
                    live, used = self.accept_receipt_before_attempt_bounds()
                    terminal = dict(live, selection=selection, first_execution_at=execution, ended=True)
                    # Each command opens the same journal in a fresh process.
                    reread = self.run_read(observation("05:29:00", [terminal], receipts=[used] if repeat else []))
                    self.assertEqual(reread["retry"], held)
                    self.assertEqual(reread["calendar"]["attempts"][0]["record"], terminal)
                    missing_bounds = dict(live, ended=True)
                    self.assertEqual(self.run_read(observation("05:30:00", [missing_bounds]))["retry"], held)
                    self.assertEqual(self.run_read(observation("05:31:00", receipts=[used]))["retry"], held)
                    later = self.run_read(observation("03:41:00", night=NEXT))
                    self.assertEqual(later["retry"], held)
                    self.assertEqual(later["attempt_history"][0]["selection"], selection)
                    self.assertEqual(later["attempt_history"][0]["first_execution_at"], execution)
                    self.assertEqual([row["night"] for row in later["alert_history"]], [NIGHT, NEXT])
                    self.assertEqual([row["night"] for row in later["alerts"]], [NEXT])
                    self.assertFalse(later["confirmed_stop"])
                    pending = subprocess.run(self.command("--pending"), capture_output=True, check=True)
                    self.assertEqual(json.loads(pending.stdout), [])
                    with closing(sqlite3.connect(self.state)) as db:
                        raw, = db.execute("SELECT data FROM retry_state").fetchone()
                    saved = json.loads(raw)["reservations"]
                    self.assertEqual(list(saved), [used["reservation_id"]])
                    self.assertEqual(saved[used["reservation_id"]]["receipt"], used)

    def test_bad_current_timing_holds_receipt_until_fresh_resubmission(self):
        selected = dict(attempt(run=79, slot=1, clock="03:41:02")["selection"], main_tip_verified=False)
        cases = {"unverified-selection": {"selection": selected},
                 "future-execution": {"first_execution_at": at("03:44:00")}}
        for kind, timing in cases.items():
            for mode in ("first", "omitted", "repeated", "stale-omitted", "stale-repeated"):
                with self.subTest(kind=kind, mode=mode):
                    self.state = self.state.with_name(f"current-{kind}-{mode}.sqlite")
                    if mode == "first":
                        live, used = self.reserve_for_unselected_attempt()
                    else:
                        live, used = self.accept_receipt_before_attempt_bounds()
                    supplied = [used] if mode in ("first", "repeated", "stale-repeated") else []
                    read = observation("03:43:00", [dict(live, **timing)], receipts=supplied)
                    if mode.startswith("stale-"):
                        read["reconciliation"]["acquired_at"] = at("03:42:59")
                    blocked = self.run_read(read)
                    self.assertIn("ambiguous-reservation", blocked["retry"]["reasons"])
                    saved, = blocked["attempt_history"]
                    self.assertIsNone(saved["selection"])
                    self.assertIsNone(saved["first_execution_at"])

                    terminal = dict(live, ended=True)
                    final = self.run_read(observation("05:29:00", [terminal]))
                    reasons = ["ambiguous-reservation"]
                    if mode == "first":
                        reasons.append("reservation-unreconciled")
                    self.assertEqual(final["retry"], {"status": "held", "reasons": reasons})
                    corrected = self.run_read(observation("05:29:01", [terminal], receipts=[used]))
                    self.assertEqual(corrected["retry"]["reservation"]["slot"], 2)
                    self.assertEqual(self.run_read(observation("05:29:01", receipts=[used]))["retry"]["reasons"],
                                     ["reservation-unreconciled"])

    def test_equal_current_timing_permits_receipt(self):
        selected = dict(attempt(run=79, slot=1, clock="03:41:05")["selection"], main_tip_verified=False)
        cases = {"equal-selection": {"selection": selected},
                 "equal-execution": {"first_execution_at": at("03:41:05")}}
        for kind, timing in cases.items():
            for accept_first in (False, True):
                with self.subTest(kind=kind, accept_first=accept_first):
                    self.state = self.state.with_name(f"{kind}-{accept_first}.sqlite")
                    if accept_first:
                        live, used = self.accept_receipt_before_attempt_bounds()
                    else:
                        live, used = self.reserve_for_unselected_attempt()
                    read = self.run_read(observation("03:43:00", [dict(live, **timing)], receipts=[used]))
                    self.assertEqual(read["retry"]["reasons"], ["live-attempt"])
                    final = self.run_read(observation("05:29:00", [dict(live, ended=True)]))
                    self.assertEqual(final["retry"]["reservation"]["slot"], 2)

    def test_backward_raw_timing_cannot_hold_accepted_receipt(self):
        selected = dict(attempt(run=79, slot=1, clock="03:41:02")["selection"], main_tip_verified=False)
        cases = {"unverified-selection": {"selection": selected},
                 "future-execution": {"first_execution_at": at("03:44:00")}}
        for kind, timing in cases.items():
            with self.subTest(kind=kind):
                self.state = self.state.with_name(f"backward-{kind}.sqlite")
                live, used = self.accept_receipt_before_attempt_bounds()
                self.run_read(observation("03:43:01", [live]))
                backward = self.run_read(observation("03:43:00", [dict(live, **timing)], receipts=[used]))
                self.assertEqual(backward["retry"], {"status": "held", "reasons": ["policy-or-observation-conflict"]})
                saved, = backward["attempt_history"]
                self.assertIsNone(saved["selection"])
                self.assertIsNone(saved["first_execution_at"])
                terminal = self.run_read(observation("05:29:00", [dict(live, ended=True)]))
                self.assertEqual(terminal["retry"]["status"], "reserved")
                self.assertEqual(terminal["retry"]["reservation"]["slot"], 2)

    def test_receipt_timing_is_independent_of_observation_arrival_order(self):
        for order in ("chronological", "delayed"):
            for accept_first in (True, False):
                for repeat in (False, True):
                    for kind in ("selection", "execution", "both", "compatible"):
                        with self.subTest(order=order, accept_first=accept_first, repeat=repeat, kind=kind):
                            self.state = self.state.with_name(f"{order}-{accept_first}-{repeat}-{kind}.sqlite")
                            self.check_receipt_arrival_order(order, accept_first, repeat, kind)

    def check_receipt_arrival_order(self, order, accept_first, repeat, kind):
        if accept_first:
            live, used = self.accept_receipt_before_attempt_bounds()
        else:
            grant = self.run_read(observation("03:41:00"))["retry"]["reservation"]
            live = dict(attempt(run=79, slot=1, result=None), selection=None, first_execution_at=None)
            used = receipt(grant["reservation_id"], run=79, used="03:41:05")
        selected = "03:41:05" if kind == "compatible" else "03:41:02"
        selection = (attempt(run=79, slot=1, clock=selected)["selection"]
                     if kind != "execution" else None)
        execution = at("03:41:06" if kind == "compatible" else "03:41:03") if kind != "selection" else None
        bounded = dict(live, selection=selection, first_execution_at=execution)
        reads = [observation("03:43:00", [bounded]),
                 observation("03:43:01", [live] if accept_first else [])]
        if order == "delayed":
            reads.reverse()
        for read in reads:
            self.crash_after_commit(read)

        if not accept_first:
            accepted = self.run_read(observation("03:44:00", [live], receipts=[used]))["retry"]
            expected = ["live-attempt"]
            if kind != "compatible":
                expected = ["ambiguous-reservation", *expected, "reservation-unreconciled"]
            self.assertEqual(accepted, {"status": "held", "reasons": expected})

        terminal = dict(live, ended=True)
        final = self.run_read(observation("05:29:00", [terminal], receipts=[used] if repeat else []))
        saved, = final["attempt_history"]
        self.assertEqual((saved["selection"], saved["first_execution_at"]), (selection, execution))
        if kind == "compatible":
            self.assertEqual(final["retry"]["reservation"]["slot"], 2)
            self.assertEqual(self.run_read(observation("05:30:00"))["retry"]["reasons"],
                             ["reservation-unreconciled"])
        else:
            expected = ["ambiguous-reservation"]
            if not accept_first:
                expected.append("reservation-unreconciled")
            held = {"status": "held", "reasons": expected}
            self.assertEqual(final["retry"], held)
            self.assertEqual(self.run_read(observation("05:30:00"))["retry"], held)

    def test_conflicting_verified_selections_retain_earliest_bound(self):
        for delayed in (False, True):
            with self.subTest(delayed=delayed):
                self.state = self.state.with_name(f"conflicting-{delayed}.sqlite")
                live, used = self.accept_receipt_before_attempt_bounds()
                early = attempt(run=79, slot=1, clock="03:41:02")["selection"]
                late = attempt(run=79, slot=1, clock="03:41:06")["selection"]
                reads = [observation("03:43:00", [dict(live, selection=early)]),
                         observation("03:43:01", [dict(live, selection=late, ended=True)])]
                for read in reversed(reads) if delayed else reads:
                    self.run_read(read)
                later = self.run_read(observation("05:29:00"))
                saved, = later["attempt_history"]
                self.assertEqual((saved["selection"], saved["ended"], saved["conflict"]), (early, True, True))
                self.assertEqual(later["retry"], {"status": "held", "reasons": [
                    "ambiguous-attempt", "ambiguous-reservation",
                ]})
                self.assertEqual(later["alerts"], [])
                pending = subprocess.run(self.command("--pending"), capture_output=True, check=True)
                self.assertEqual(json.loads(pending.stdout), [])
                with closing(sqlite3.connect(self.state)) as db:
                    raw, = db.execute("SELECT data FROM retry_state").fetchone()
                self.assertEqual(json.loads(raw)["reservations"][used["reservation_id"]]["receipt"], used)

    def test_conflicting_delayed_only_selections_hold_retries(self):
        first = attempt(run=79, clock="01:23:00", execution="01:23:04", ended=True, result=None)
        selection = first["selection"]
        variants = {
            "single": None,
            "identical": selection,
            "later-selection": dict(selection, at=at("01:23:01")),
            "different-revision": dict(selection, revision="B"),
            "different-tree": dict(selection, tree="tB"),
        }
        for case, second in variants.items():
            conflict = second is not None and second != selection
            for same_observation_time in (False, True):
                for reverse in (False, True):
                    with self.subTest(case=case, same_observation_time=same_observation_time, reverse=reverse):
                        self.state = self.state.with_name(f"{case}-{same_observation_time}-{reverse}.sqlite")
                        self.run_read(observation("02:50:00"))
                        records = [first]
                        if second is not None:
                            records.append(dict(first, selection=second))
                        if reverse:
                            records.reverse()
                        second_observed_at = "02:40:00" if same_observation_time else "02:40:01"
                        for clock, row in zip(("02:40:00", second_observed_at), records):
                            delayed = self.run_read(observation(clock, [row]))
                            self.assertEqual(delayed["retry"], {
                                "status": "held", "reasons": ["policy-or-observation-conflict"],
                            })

                        current = self.run_read(observation("03:41:00"))
                        saved, = current["attempt_history"]
                        self.assertTrue(saved["timing_only"])
                        self.assertIsNone(saved["night"])
                        self.assertIsNone(saved["slot"])
                        self.assertIsNone(saved["ended"])
                        self.assertFalse(saved["passed"])
                        self.assertEqual(saved["conflict"], conflict)
                        self.assertEqual(saved["selection"], selection)
                        self.assertEqual(saved["first_execution_at"], at("01:23:04"))
                        if conflict:
                            self.assertEqual(current["retry"], {"status": "held", "reasons": ["ambiguous-attempt"]})
                            later = self.run_read(observation("05:29:00"))
                            self.assertEqual(later["retry"], current["retry"])
                            self.assertEqual(later["attempt_history"], [saved])
                        else:
                            self.assertEqual(current["retry"]["reservation"]["slot"], 1)
                            replay = self.run_read(observation("03:41:00"))
                            self.assertEqual(replay["retry"]["reasons"], ["reservation-unreconciled"])
                            self.assertEqual(replay["attempt_history"], [saved])

    def test_backward_read_only_retains_trusted_timing(self):
        live, used = self.accept_receipt_before_attempt_bounds()
        terminal = dict(live, ended=True, first_execution_at=at("05:28:59"))
        self.run_read(observation("05:28:59", [terminal], incidents=[INCIDENT]))
        self.run_read(observation("05:28:58", [live]))
        current = self.run_read(observation("05:29:00", [terminal], incidents=[INCIDENT]))
        self.assertEqual(current["retry"]["reasons"], ["confirmed-stop"])
        rejected = self.run_read(observation("05:29:01", [terminal], receipts=[dict(used, night=None)]))
        self.assertIn("ambiguous-reservation", rejected["retry"]["reasons"])
        other_policy = dict(POLICY, deadline_minutes=89)
        selection = attempt(run=79, slot=1, clock="03:41:02")["selection"]
        cross_policy = observation("05:29:00", [dict(live, selection=selection)], policy=other_policy)
        unseen = attempt(run=88, slot=1, clock="03:41:02", execution="03:41:03", result=None)
        for read in (cross_policy, observation("05:29:00", [
            dict(live, selection=dict(selection, main_tip_verified=False)),
        ]), observation("05:29:00", [
            dict(live, selection=dict(selection, at=at("05:29:01"))),
        ]), observation("05:29:00", [
            dict(live, selection=dict(selection, run_attempt=2), first_execution_at=at("05:29:01")),
            unseen,
        ], receipts=[used])):
            older = self.run_read(read)
            self.assertEqual(older["retry"], {"status": "held", "reasons": ["policy-or-observation-conflict"]})
            self.assertEqual(older["alerts"], [])
        read = self.run_read(observation("05:29:00", [terminal]))
        self.assertEqual(read["retry"], {"status": "held", "reasons": ["policy-or-observation-conflict"]})
        held = self.run_read(observation("05:29:02"))
        self.assertEqual(held["retry"], {"status": "held", "reasons": ["ambiguous-reservation"]})
        self.assertEqual(held["alert_history"], rejected["alert_history"])
        corrected = self.run_read(observation("05:29:03", [terminal], receipts=[used]))
        self.assertEqual(corrected["retry"]["reservation"]["slot"], 2)

    def test_backward_read_cannot_consume_pending_receipt_or_propose_notice(self):
        grant = self.run_read(observation("03:41:00"))["retry"]["reservation"]
        used = receipt(grant["reservation_id"], run=79, used="03:41:05")
        self.run_read(observation("03:43:01"))
        row = dict(attempt(run=79, slot=1, result=None), selection=None, first_execution_at=at("03:41:06"))
        delayed = self.run_read(observation("03:43:00", [row], receipts=[used]))
        self.assertEqual(delayed["retry"], {"status": "held", "reasons": ["policy-or-observation-conflict"]})
        pending = subprocess.run(self.command("--pending"), capture_output=True, check=True)
        self.assertEqual(json.loads(pending.stdout), [grant])

        # A newer full pass did not propose a notice for that night. An older
        # missing-night view must not insert one after the fact.
        green = attempt(run=201, night=NEXT, ended=True, result="passed")
        self.run_read(observation("03:43:01", [green], night=NEXT))
        missed = self.run_read(observation("03:43:00", night=NEXT))
        self.assertEqual(missed["alerts"], [])
        alerts = subprocess.run(self.command("--alerts"), capture_output=True, check=True)
        self.assertEqual([row["night"] for row in json.loads(alerts.stdout)], [NIGHT])

    def test_earlier_execution_in_stale_reconciliation_remains_binding(self):
        live, _ = self.accept_receipt_before_attempt_bounds(execution=at("03:41:08"))
        earlier = dict(live, first_execution_at=at("03:41:03"), ended=True)
        stale = observation("05:28:00", [earlier])
        stale["reconciliation"]["acquired_at"] = at("05:27:59")
        held = self.run_read(stale)
        self.assertEqual(held["retry"], {"status": "held", "reasons": [
            "ambiguous-reservation", "fresh-reconciliation-required", "live-attempt",
        ]})
        # Lose the response after committing the fresh terminal status. The
        # next process still cannot grant slot 2 with the observation omitted.
        terminal = dict(live, first_execution_at=None, ended=True)
        self.crash_after_commit(observation("05:29:00", [terminal]))
        later = self.run_read(observation("05:30:00"))
        self.assertEqual(later["retry"], {"status": "held", "reasons": ["ambiguous-reservation"]})
        self.assertEqual(later["attempt_history"][0]["first_execution_at"], earlier["first_execution_at"])

    def test_retained_receipt_accepts_compatible_late_bounds(self):
        for selected, executed in (("03:41:06", "03:41:07"), ("03:41:05", "03:41:06"),
                                   (None, "03:41:05")):
            for repeat in (False, True):
                with self.subTest(selected=selected, executed=executed, repeat=repeat):
                    name = f"compatible-{selected}-{executed}-{repeat}.sqlite".replace(":", "")
                    self.state = self.state.with_name(name)
                    live, used = self.accept_receipt_before_attempt_bounds()
                    selection = attempt(run=79, slot=1, clock=selected)["selection"] if selected else None
                    terminal = dict(live, selection=selection, first_execution_at=at(executed), ended=True)
                    output = self.run_read(observation("05:29:00", [terminal], receipts=[used] if repeat else []))
                    self.assertEqual(output["retry"]["status"], "reserved")
                    self.assertEqual(output["retry"]["reservation"]["slot"], 2)

    def test_retained_receipt_does_not_correct_an_unresolved_receipt(self):
        live, used = self.accept_receipt_before_attempt_bounds()
        malformed = dict(used, night=None)
        rejected = self.run_read(observation("03:43:00", [live], receipts=[malformed]))
        self.assertIn("ambiguous-reservation", rejected["retry"]["reasons"])
        terminal = dict(live, first_execution_at=at("03:41:06"), ended=True)
        held = self.run_read(observation("05:29:00", [terminal]))
        self.assertEqual(held["retry"], {"status": "held", "reasons": ["ambiguous-reservation"]})
        corrected = self.run_read(observation("05:30:00", [terminal], receipts=[used]))
        self.assertEqual(corrected["retry"]["reservation"]["slot"], 2)

    def test_legacy_attempt_execution_requires_fresh_bound(self):
        grant = self.run_read(observation("03:41:00"))["retry"]["reservation"]
        row = dict(attempt(run=102, slot=1, execution="03:41:03", result=None), selection=None)
        self.run_read(observation("03:42:00", [row]))
        with closing(sqlite3.connect(self.state)) as db, db:
            raw, = db.execute("SELECT data FROM retry_state").fetchone()
            state = json.loads(raw)
            state["attempts"][0].pop("first_execution_at", None)
            db.execute("UPDATE retry_state SET data = ?", (json.dumps(state),))
        verified = receipt(grant["reservation_id"])
        terminal = dict(row, first_execution_at=None, ended=True)
        held = self.run_read(observation("05:29:00", [terminal], receipts=[verified]))
        self.assertEqual(held["retry"]["status"], "held")
        self.assertIn("reservation-unreconciled", held["retry"]["reasons"])
        updated = self.run_read(observation("05:30:00", [dict(row, ended=True)], receipts=[verified]))
        self.assertEqual(updated["retry"]["reservation"]["slot"], 2)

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
        original = dict(attempt(run=102, ended=True), selection=None, first_execution_at=None, result=None)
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
    ('bool(incidents or open_failures)', 'bool(open_failures)', "test_shared_trace"),
    ('bool(incidents or open_failures)', 'bool(incidents)', "test_live_failure_at_each_boundary"),
    ('rows = snapshot["reservations"] if fresh else ()',
     'rows = snapshot["reservations"] if fresh and "live-attempt" not in holds else ()',
     "test_consumption_survives_live_exit"),
    ('else:\n            invalid.add(token)', 'else:\n            pass',
     "test_reservation_ambiguity_survives_missing_snapshot"),
    ('and not saved["conflict"]\n            and entry["attribution_reason"]',
     'and entry["attribution_reason"]',
     "test_attempt_cannot_be_reattributed_by_receipt"),
    ('if any(row["receipt"] is None for row in state["reservations"].values()):',
     'if False:', "test_competing_processes_and_restart"),
    ('occupied.update(scope(row) for row in state["reservations"].values())',
     'occupied.update(key for key in slots if any(key[1] == row["slot"] for row in state["reservations"].values()))',
     "test_two_nights_same_slot"),
    ('    if not (fields(observation, REQUIRED_INPUT) or fields(observation, REQUIRED_INPUT + " failure_bindings")):',
     '    observation.setdefault("outstanding_incident_ids", [])\n'
     '    if not (fields(observation, REQUIRED_INPUT) or fields(observation, REQUIRED_INPUT + " failure_bindings")):',
     "test_missing_incident_list_blocks_due_retry"),
    ("return bool(confirmed - resolved_failures)", "return bool(confirmed)",
     "test_resolved_history_preserves_calendar_and_requires_fresh_reconciliation"),
    ("or ids & outstanding != ids - resolved", "or False",
     "test_all_findings_on_one_attempt_must_be_resolved"),
    ('elif valid_receipt(row, entries, known, slots, reservations, now):',
     'elif by_id[token] or valid_receipt(row, entries, known, slots, reservations, now):',
     "test_numeric_alias_receipts_hold_in_both_orders"),
    ('return precedes_attempt(used_at, saved, now) and precedes_attempt(used_at, current, now)',
     'return precedes_attempt(used_at, current, now)',
     "test_receipt_respects_retained_selection_and_execution"),
    ('if not receipt_precedes_attempt(row, entry, known.get(key), now):',
     'if not receipt_precedes_attempt(row, entry, None, now):',
     "test_retained_receipt_conflicts_with_late_attempt_bounds"),
    ('if not receipt_precedes_attempt(row, entry, known.get(key), now):',
     'if not receipt_precedes_attempt(row, None, known.get(key), now):',
     "test_bad_current_timing_holds_receipt_until_fresh_resubmission"),
    ('entry = None if backward else entries.get(key)', 'entry = entries.get(key)',
     "test_backward_raw_timing_cannot_hold_accepted_receipt"),
    ('and (earliest is None or executed < earliest):', 'and earliest is None:',
     "test_earlier_execution_in_stale_reconciliation_remains_binding"),
    ('    for row in rows:\n        token = row.get("reservation_id")',
     '    for row in [*rows, *(reservation["receipt"] for reservation in reservations.values()\n'
     '                         if reservation["receipt"] is not None)]:\n'
     '        token = row.get("reservation_id")',
     "test_retained_receipt_does_not_correct_an_unresolved_receipt"),
    ('and "first_execution_at" in saved and not saved["conflict"]', 'and not saved["conflict"]',
     "test_legacy_attempt_execution_requires_fresh_bound"),
    ('holds = retain_attempts(known, entries, fresh, now, backward=backward)',
     'holds = retain_attempts(known, {} if backward else entries, fresh, now, backward=backward)',
     "test_receipt_timing_is_independent_of_observation_arrival_order"),
    ('if backward and selection is None and executed is None:',
     'if backward:', "test_receipt_timing_is_independent_of_observation_arrival_order"),
    ('selection = min(previous, selection,\n'
     '                                key=lambda bound: (bound["at"], bound["revision"], bound["tree"]))',
     'selection = previous', "test_conflicting_verified_selections_retain_earliest_bound"),
    ('any(row["conflict"] for row in known.values())', 'any(row["conflict"] for row in tracked)',
     "test_conflicting_delayed_only_selections_hold_retries"),
    ('last_at if backward else now, backward=backward)', 'now, backward=backward)',
     "test_backward_read_only_retains_trusted_timing"),
    ('fresh = not backward and fresh_snapshot(snapshot, now, entries)',
     'fresh = fresh_snapshot(snapshot, now, entries)',
     "test_backward_read_cannot_consume_pending_receipt_or_propose_notice"),
    ('return list(state["notices"].values())', 'return []', "test_alert_read_recovers_commit_before_acknowledgement"),
    ('return pending', 'return []', "test_pending_read_recovers_commit_before_response"),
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

"""Standalone checks for one observation of the nightly mutation calendar."""

from copy import deepcopy
from datetime import date, datetime, timedelta
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
from io import BytesIO, StringIO
from itertools import count, islice
import json
from pathlib import Path
import random
import subprocess
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

# Load the separately authored reference without writing bytecode, including
# when the tests are run with -I.
sys.dont_write_bytecode = True
SCRIPTS = Path(__file__).resolve().parent


def load(name, path):
    loader = SourceFileLoader(name, str(path))
    module = module_from_spec(spec_from_loader(name, loader))
    loader.exec_module(module)
    return module


reference = load("nightly_calendar_reference", SCRIPTS / "nightly_calendar_reference.py")
REPORTER = SCRIPTS / "nightly-mutation-calendar"
reporter = load("nightly_mutation_calendar", REPORTER)
SEED = 0xC41E2D
REPORT_KEYS = {
    "observed_at", "nights", "attempts", "unattributed", "failures", "unconfirmed", "live",
}


def instant(value, seconds=0):
    return (datetime.fromisoformat(value[:-1]) + timedelta(seconds=seconds)).isoformat() + "Z"


def policy(first="2024-02-28", selection="23:50", retries=(5, 15), deadline=30):
    return {
        "first_night": first, "selection_time": selection,
        "retry_offsets_minutes": list(retries), "deadline_minutes": deadline,
    }


def observe(now, attempts=(), calendar_policy=None):
    return {"policy": calendar_policy or policy(), "now": now, "attempts": list(attempts)}


def record(run_id, night, slot, at, status="passed", ended=True, revision="a", run_attempt=1):
    identity = {"run_id": run_id, "run_attempt": run_attempt}
    checkout = {"revision": revision, "tree": "tree-" + revision}
    return {
        **identity, "night": night, "slot": slot,
        "selection": {**identity, **checkout, "at": at, "main_tip_verified": True},
        "first_execution_at": instant(at, 1),
        "ended": ended,
        "result": {**identity, **checkout, "status": status},
    }


def identity(record):
    return record["run_id"], record["run_attempt"]


def by_identity(entries):
    return {identity(entry["record"]): entry for entry in entries}


def calendar(report):
    return [
        {"night": row["night"], "due": [slot["due"] for slot in row["slots"]],
         "deadline": row["deadline"]}
        for row in report["nights"]
    ]


def generated_observations():
    rng = random.Random(SEED)
    for index in range(48):
        start = date(2000, 1, 1) + timedelta(days=rng.randrange(9000))
        hour, minute = 23, rng.randrange(45, 56)
        early = rng.randrange(1, 4)
        late = 60 - minute + rng.randrange(1, 10)
        p = policy(start.isoformat(), f"{hour:02d}:{minute}", (early, late), late + 50)
        initial = f"{start}T{p['selection_time']}:00Z"
        now = instant(initial, (late + 40) * 60)
        dates = reference.expected_nights(p, now)
        night = dates[0]["night"]
        due = dates[0]["due"]
        revision = f"sha-{rng.getrandbits(32):08x}"
        if index % 2:
            lone = record(9, night, 0, due[0], revision=revision)
        else:
            lone = record(9, night, 2, due[2], revision=revision)
        at_execution = record(53, night, 1, due[1])
        at_execution["first_execution_at"] = due[1]
        after_execution = record(54, night, 2, instant(due[2], 2))
        after_execution["first_execution_at"] = due[2]
        cases = [
            (lone, "passed"),
            (record(9, night, 0, due[0], "failed", ended=False, run_attempt=2), "failed"),
            (record(17, night, 1, due[1], "failed", ended=False), "failed"),
            (record(22, night, 1, instant(due[1], -1)), "unconfirmed"),
            (record(36, night, 2, due[2], revision=revision), "passed"),
            (record(40, night, 1, due[1], revision=revision + "-new"), "passed"),
            (record(42, night, 0, instant(due[2], 4), revision=revision), "passed"),
            (record(45, None, None, due[0], "failed", ended=False), "failed"),
            (at_execution, "unconfirmed"),
            (after_execution, "unconfirmed"),
            (record(63, night, 1, due[1], "unknown"), None),
            (record(65, night, 0, due[0], revision=revision), "passed"),
        ]
        if index % 2:
            next_night = (start + timedelta(days=1)).isoformat()
            cases.append((record(67, next_night, 0, due[0]), "unconfirmed"))
            now = instant(initial, 86_400)
        # Preserve both before-deadline failures and inputs with another night.
        rng.shuffle(cases)
        yield observe(now, (attempt for attempt, _ in cases), p), lone, dates[0]["deadline"], cases


def single_pass_breaks(attempt):
    yield {"night": None}
    yield {"slot": None}
    yield {"ended": False}
    yield {"selection": None}
    yield {"selection": {**attempt["selection"], "main_tip_verified": False}}
    yield {"result": None}
    yield {"result": {**attempt["result"], "status": "unknown"}}
    yield {"selection": {**attempt["selection"], "at": instant(attempt["selection"]["at"], -1)}}
    yield {"first_execution_at": None}
    yield {"first_execution_at": attempt["selection"]["at"]}


IDENTITY_BREAKS = [
    ("selection", None),
    ("selection", "main_tip_verified"),
    *((section, field) for section in ("selection", "result")
      for field in ("run_id", "run_attempt", "revision", "tree")),
]


def break_identity(attempt, section, field):
    if field is None:
        return {"selection": None}
    original = attempt[section][field]
    if field == "main_tip_verified":
        changed = False
    elif type(original) is int:
        changed = original + 1000
    else:
        changed = original + "-different"
    return {section: {**attempt[section], field: changed}}


def generated_verdict_cases(night, slot, due, revision, earlier_due):
    attempts = count(1)

    def fresh(**fields):
        return record(9, night, slot, due, revision=revision, run_attempt=next(attempts), **fields)

    yield "full pass", fresh(), "passed"
    for ended in (False, True):
        for execution in (None, instant(due, -1), due, instant(due, 1)):
            attempt = fresh(status="failed", ended=ended)
            attempt["first_execution_at"] = execution
            yield ("confirmed failure", ended, execution), attempt, "failed"

    for status in ("passed", "failed"):
        for section, field in IDENTITY_BREAKS:
            attempt = fresh(status=status)
            change = break_identity(attempt, section, field)
            yield (status, section, field), {**attempt, **change}, "unconfirmed"

    for label, change, verdict in (
        ("night missing", {"night": None}, "unconfirmed"),
        ("slot missing", {"slot": None}, "unconfirmed"),
        ("slot outside calendar", {"slot": -1}, "unconfirmed"),
        ("still live", {"ended": False}, "unconfirmed"),
        ("no result", {"result": None}, None),
        ("no execution", {"first_execution_at": None}, "unconfirmed"),
        ("selection at execution", {"first_execution_at": due}, "unconfirmed"),
        ("selection after execution", {"first_execution_at": instant(due, -1)}, "unconfirmed"),
    ):
        yield label, {**fresh(), **change}, verdict
    yield "unknown result", fresh(status="unknown"), None
    for label, at in (
        ("one second before due", instant(due, -1)),
        ("selection from earlier night", earlier_due),
    ):
        if at is not None:
            attempt = fresh()
            attempt["selection"]["at"] = at
            yield label, attempt, "unconfirmed"


class ReportTests(unittest.TestCase):
    def invoke(self, payload):
        if not isinstance(payload, bytes):
            payload = json.dumps(payload).encode()
        stdout, stderr = StringIO(), StringIO()
        with patch.object(sys, "stdin", SimpleNamespace(buffer=BytesIO(payload))), \
             patch.object(sys, "stdout", stdout), patch.object(sys, "stderr", stderr), \
             patch.object(sys, "argv", [str(REPORTER)]):
            status = reporter.main()
        return status, stdout.getvalue(), stderr.getvalue()

    def report(self, payload):
        status, output, error = self.invoke(payload)
        self.assertEqual(status, 0, error)
        self.assertEqual(error, "")
        return json.loads(output)

    def invalid(self, payload):
        status, output, error = self.invoke(payload)
        self.assertEqual((status, output), (2, ""))
        self.assertTrue(error)

    def assert_verdicts(self, payload, observed, cases):
        cases = sorted(cases, key=lambda case: order(case[0]))
        entries = by_identity(observed["attempts"] + observed["unattributed"])
        self.assertEqual(set(entries), {identity(record) for record, _ in cases})
        for record, verdict in cases:
            entry = entries[identity(record)]
            self.assertEqual(entry["record"], record)
            self.assertEqual(entry["full_pass"], verdict == "passed")
            self.assertEqual(entry["confirmed_failure"], verdict == "failed")
        for section, verdict in (("failures", "failed"), ("unconfirmed", "unconfirmed")):
            self.assertEqual([entry["record"] for entry in observed[section]],
                             [record for record, expected in cases if expected == verdict])

        self.assertEqual(calendar(observed),
                         reference.expected_nights(payload["policy"], payload["now"]))
        for night in observed["nights"]:
            attributed = [
                (record, verdict) for record, verdict in cases
                if record["night"] == night["night"] and record["slot"] is not None
                and 0 <= record["slot"] < len(night["slots"])
            ]
            passes = [
                {"run_id": record["run_id"], "run_attempt": record["run_attempt"],
                 "revision": record["selection"]["revision"], "tree": record["selection"]["tree"]}
                for record, verdict in attributed if verdict == "passed"
            ]
            status = "pending" if payload["now"] < night["deadline"] else "unknown"
            if any(verdict == "failed" for _, verdict in attributed):
                status = "failed"
            elif passes:
                status = "passed"
            self.assertEqual((night["status"], night["passes"]), (status, passes), night["night"])

    def test_calendar_reference_and_prefix(self):
        rng = random.Random(SEED)
        anchors = [
            date(1, 1, 1), date(1900, 2, 28), date(2000, 2, 28),
            date(2024, 2, 28), date(2024, 4, 30), date(2024, 12, 31), date(9999, 12, 23),
        ]
        anchors += [date(1800, 1, 1) + timedelta(days=rng.randrange(115_000)) for _ in range(80)]
        comparisons = 0
        for anchor in anchors:
            p = policy(anchor.isoformat(), rng.choice(("00:00", "19:00", "23:58")),
                       rng.choice(((), (1, 4), (2, 1441))), rng.randrange(1, 2700))
            # Use independently computed scheduled instants as observation anchors.
            sample_end = f"{anchor + timedelta(days=1)}T23:59:59Z"
            expected = reference.expected_nights(p, sample_end)
            moments = {instant(t, delta)
                       for row in expected for t in [*row["due"], row["deadline"]]
                       for delta in (-1, 0, 1)
                       if not (t == "0001-01-01T00:00:00Z" and delta == -1)}
            previous = []
            for now in sorted(moments):
                with self.subTest(policy=p, now=now):
                    actual = calendar(self.report(observe(now, calendar_policy=p)))
                    self.assertEqual(previous, actual[:len(previous)])  # P4
                    self.assertEqual(actual, reference.expected_nights(p, now))
                    previous = actual
                    comparisons += 1
        self.assertGreater(comparisons, 1000)

    def test_p1_p2_p3_p11_observation_and_identity_order(self):
        rng = random.Random(SEED)
        for payload, _, _, _ in generated_observations():
            original = self.report(payload)
            self.assertEqual(set(original), REPORT_KEYS)
            self.assertEqual(original["observed_at"], payload["now"])
            permuted = deepcopy(payload)
            rng.shuffle(permuted["attempts"])
            self.assertEqual(self.invoke(payload), self.invoke(permuted))
            empty = self.report({**payload, "attempts": []})
            self.assertEqual(calendar(original), calendar(empty))

            old_ids = sorted({a["run_id"] for a in payload["attempts"]})
            names = dict(zip(old_ids, (1000 - i for i in old_ids)))
            renamed = deepcopy(payload)
            for attempt in renamed["attempts"]:
                for section in (attempt, attempt["selection"], attempt["result"]):
                    section["run_id"] = names[section["run_id"]]
            observed = self.report(renamed)
            records = {identity(a): a for a in renamed["attempts"]}

            def rename_and_sort(value):
                if isinstance(value, dict):
                    return {k: names[v] if k == "run_id" else rename_and_sort(v)
                            for k, v in value.items()}
                if isinstance(value, list):
                    items = [rename_and_sort(v) for v in value]
                    if items and isinstance(items[0], dict) and "run_id" in items[0]:
                        return sorted(items, key=lambda item: order(records[identity(item)]))
                    if items and isinstance(items[0], dict) and "record" in items[0]:
                        return sorted(items, key=lambda entry: order(entry["record"]))
                    return items
                return value

            self.assertEqual(observed, rename_and_sort(original))
            for key in ("attempts", "unattributed", "failures", "unconfirmed", "live"):
                orders = [order(entry["record"]) for entry in observed[key]]
                self.assertEqual(orders, sorted(orders))

    def test_p5_p6_p10_records_are_independent_and_failures_take_precedence(self):
        coverage = set()
        for payload, lone, deadline, cases in generated_observations():
            report = self.report(payload)
            self.assert_verdicts(payload, report, cases)
            rows = {row["night"]: row for row in report["nights"]}
            complete = {key: by_identity(report[key])
                        for key in ("attempts", "unattributed", "failures", "unconfirmed", "live")}
            for record, verdict in cases:
                key = identity(record)
                single_payload = {**payload, "attempts": [record]}
                single = self.report(single_payload)
                self.assert_verdicts(single_payload, single, [(record, verdict)])
                for section in ("attempts", "unattributed", "failures", "unconfirmed"):
                    self.assertEqual(by_identity(single[section]).get(key), complete[section].get(key))
                entry = (complete["attempts"] | complete["unattributed"])[key]
                self.assertEqual(entry["record"], record)
                self.assertEqual(key in complete["live"], not record["ended"])
                result = record["result"]
                if result["status"] == "failed":
                    self.assertIn(key, complete["failures"])
                    self.assertTrue(entry["confirmed_failure"])
                    if record["night"] in rows:
                        self.assertEqual(rows[record["night"]]["status"], "failed")
                        if not record["ended"] and payload["now"] < deadline:
                            coverage.add(record["slot"])
                    else:
                        coverage.add("unattributed")
            night = rows[lone["night"]]
            self.assertEqual(night["status"], "failed")
            # The slot lists remain complete even when one record already decides the status.
            for slot in night["slots"]:
                matching = [identity(r) for r in payload["attempts"]
                            if r["night"] == lone["night"] and r["slot"] == slot["slot"]]
                self.assertEqual([identity(r) for r in slot["records"]], sorted(matching))
        self.assertEqual(coverage, {0, 1, "unattributed"})

    def test_confirmed_failure_before_due_and_beside_same_night_skew(self):
        night = "2024-02-28"
        now = "2024-02-28T23:51:00Z"
        # The first slot was due at 23:50. The retry is not due until 23:55.
        for slot, selected in ((0, "23:49:59"), (1, "23:50:30")):
            with self.subTest(slot=slot):
                failure = record(1, night, slot, f"{night}T{selected}Z", "failed", ended=False)
                alone = observe(now, [failure])
                self.assert_verdicts(alone, self.report(alone), [(failure, "failed")])

        confirmed = record(2, night, 0, f"{night}T23:50:00Z", "failed", ended=False)
        skewed = record(3, night, 1, instant(now, 1))
        together = observe(now, [confirmed, skewed])
        self.assert_verdicts(together, self.report(together),
                             [(confirmed, "failed"), (skewed, "unconfirmed")])

    def test_p7_break_only_a_matching_identity_or_verified_selection(self):
        for payload, lone, _, _ in generated_observations():
            p = payload["policy"]
            now = payload["now"]
            neighbor = record(99, None, None, lone["selection"]["at"], "failed")
            for status in ("passed", "failed"):
                attempt = deepcopy(lone)
                attempt["result"]["status"] = status
                original = self.report(observe(now, [attempt, neighbor], p))
                self.assertEqual(original["nights"][0]["status"], status)
                for section, field in IDENTITY_BREAKS:
                    change = break_identity(attempt, section, field)
                    broken = {**attempt, **change}
                    with self.subTest(status=status, change=change):
                        observed = self.report(observe(now, [broken, neighbor], p))
                        self.assertEqual(observed["failures"], [
                            entry for entry in original["failures"]
                            if identity(entry["record"]) != identity(attempt)
                        ])
                        self.assertNotEqual(observed["nights"][0]["status"], "passed")
                        self.assertEqual(len(observed["unconfirmed"]), 1)
                        self.assertEqual(observed["unconfirmed"][0]["record"], broken)
                        self.assertEqual(observed["unattributed"], original["unattributed"])

    def test_p8_p9_only_full_passes_count_and_deadline_is_inclusive(self):
        for payload, lone, deadline, _ in generated_observations():
            p = payload["policy"]
            for delta in (-1, 0, 1):
                now = instant(deadline, delta)
                clean = self.report(observe(now, [lone], p))
                self.assertEqual(clean["nights"][0]["status"], "passed")
                self.assertEqual(clean["nights"][0]["passes"], [{
                    "run_id": lone["run_id"], "run_attempt": lone["run_attempt"],
                    "revision": lone["selection"]["revision"], "tree": lone["selection"]["tree"],
                }])
                for change in single_pass_breaks(lone):
                    with self.subTest(change=change, delta=delta):
                        row = self.report(observe(now, [{**lone, **change}], p))["nights"][0]
                        self.assertEqual(row["status"], "pending" if delta < 0 else "unknown")
                self.assertEqual(self.report(observe(now, [], p))["nights"][0]["reasons"],
                                 ["no-record"])
            if len(reference.expected_nights(p, payload["now"])) == 2:
                both = self.report(observe(payload["now"], [lone], p))
                self.assertEqual([n["status"] for n in both["nights"]], ["passed", "pending"])

    def test_p6_p9_generated_verdicts_in_isolation_and_together(self):
        for payload, lone, _, _ in islice(generated_observations(), 12):
            p = payload["policy"]
            tomorrow = instant(lone["selection"]["at"], 86_400)
            earlier, later = reference.expected_nights(p, tomorrow)
            revision = lone["selection"]["revision"]
            for night in (earlier, later):
                for slot, due in enumerate(night["due"]):
                    on_later_night = night == later
                    earlier_due = earlier["due"][slot] if on_later_night else None
                    cases = list(generated_verdict_cases(night["night"], slot, due, revision,
                                                        earlier_due))
                    peers = [(record(9, night["night"], slot, due, revision=revision + "-peer",
                                     run_attempt=500), "passed")]
                    if on_later_night:
                        # The earlier night retains a pass selected once this night was due.
                        peers.append((record(19, earlier["night"], slot, later["due"][0]), "passed"))
                    for delta in (-1, 0, 1):
                        now = instant(night["deadline"], delta)
                        peer_payload = observe(now, [peer for peer, _ in peers], p)
                        peer_entries = by_identity(self.report(peer_payload)["attempts"])
                        for label, attempt, verdict in cases:
                            with self.subTest(night=night["night"], slot=slot, delta=delta, case=label):
                                alone = observe(now, [attempt], p)
                                self.assert_verdicts(alone, self.report(alone), [(attempt, verdict)])
                                paired = observe(now, [*peer_payload["attempts"], attempt], p)
                                report = self.report(paired)
                                self.assert_verdicts(paired, report, [*peers, (attempt, verdict)])
                                entries = by_identity(report["attempts"])
                                self.assertEqual({key: entries[key] for key in peer_entries},
                                                 peer_entries)
                        with self.subTest(night=night["night"], slot=slot, delta=delta, case="combined"):
                            combined_cases = peers + [(attempt, verdict)
                                                      for _, attempt, verdict in cases]
                            combined = observe(now, [attempt for attempt, _ in combined_cases], p)
                            self.assert_verdicts(combined, self.report(combined), combined_cases)

    def test_generator_coverage_and_late_or_duplicate_pass_facts(self):
        covered = set()
        for payload, lone, _, _ in generated_observations():
            attempts = payload["attempts"]
            first_night = lone["night"]
            due = {row["night"]: row["due"] for row in
                   reference.expected_nights(payload["policy"], payload["now"])}
            report = self.report(payload)
            first = report["nights"][0]
            passes = {identity(row) for row in first["passes"]}
            entries = by_identity(report["attempts"])
            earlier = next(a["selection"] for a in attempts if a["run_id"] == 65)
            for attempt in attempts:
                night, slot = attempt["night"], attempt["slot"]
                if night is None:
                    continue
                at = attempt["selection"]["at"]
                execution = attempt["first_execution_at"]
                entry = entries[identity(attempt)]
                if at == due[night][slot]:
                    covered.add("at due")
                if instant(at, 1) == due[night][slot]:
                    covered.add("one second early")
                    self.assertEqual(entry["selection_delay_seconds"], -1)
                if at == execution:
                    covered.add("at execution")
                if at > execution:
                    covered.add("after execution")
                if at[:10] > night:
                    covered.add("next date selection")
                if at[:10] < night:
                    covered.add("earlier night selection")
                if due[night][slot][:10] > night:
                    covered.add("next date retry")
                if night == first_night and slot > 0 and at == due[night][slot]:
                    revision = attempt["selection"]["revision"]
                    if identity(attempt) in passes and at > earlier["at"]:
                        if revision == earlier["revision"]:
                            covered.add("same revision")
                        elif revision == earlier["revision"] + "-new":
                            covered.add("newer revision")
                if night == first_night and at > due[night][-1] and at < execution:
                    self.assertIn(identity(attempt), passes)
                    self.assertEqual(entry["latest_due_slot"], {
                        "night": night, "slot": len(due[night]) - 1, "due": due[night][-1],
                    })
                if any(len(slot["records"]) > 1 for slot in first["slots"]):
                    covered.add("duplicate slot")
        self.assertEqual(covered, {
            "at due", "one second early", "at execution", "after execution", "next date selection",
            "next date retry", "earlier night selection", "same revision", "newer revision",
            "duplicate slot",
        })

    def test_reason_facts_and_future_expected_slots(self):
        now = "2024-02-28T23:53:00Z"
        night = "2024-02-28"
        at = "2024-02-28T23:50:00Z"
        combined = record(1, night, 1, at, "unknown", ended=False)
        combined["selection"].update(main_tip_verified=False, run_id=10)
        combined["result"].update(run_attempt=3, revision="elsewhere")
        combined["first_execution_at"] = at
        missing = record(2, night, 0, at)
        missing.update(selection=None, result=None, first_execution_at=None)
        unattributed = [
            record(3, None, 0, at, "failed"),
            record(4, night, None, at, "failed"),
            record(5, "2024-02-27", 0, at, "failed"),
            record(6, "2024-02-29", 0, at, "failed"),
            record(7, night, -1, at, "failed"),
            record(8, night, 3, at, "failed"),
        ]
        observed = self.report(observe(now, [combined, missing, *unattributed]))
        reasons = {
            "tip-not-verified", "selection-other-attempt", "result-other-attempt",
            "result-other-revision", "result-unknown", "not-ended", "selection-before-due",
            "selection-not-before-execution",
        }
        missing_reasons = {"no-selection", "no-result", "no-first-execution"}
        entries = by_identity(observed["attempts"])
        self.assertEqual(set(entries[1, 1]["reasons"]), reasons)
        self.assertEqual(set(entries[2, 1]["reasons"]), missing_reasons)
        row = observed["nights"][0]
        self.assertEqual(row["status"], "pending")
        self.assertEqual(set(row["reasons"]), reasons | missing_reasons)
        self.assertEqual([s["status"] for s in row["slots"]], ["recorded", "recorded", "not-due"])
        self.assertEqual([s["status"] for s in self.report(observe(now))["nights"][0]["slots"]],
                         ["no-record", "not-due", "not-due"])
        self.assertEqual(entries[1, 1]["selection_delay_seconds"], -300)
        self.assertEqual(entries[1, 1]["latest_due_slot"], {"night": night, "slot": 0, "due": at})
        self.assertEqual({entry["record"]["run_id"]: entry["attribution_reason"]
                          for entry in observed["unattributed"]}, {
            3: "no-night", 4: "no-slot", 5: "night-before-first", 6: "night-not-due",
            7: "slot-out-of-range", 8: "slot-out-of-range",
        })
        self.assertEqual(by_identity(observed["failures"]), by_identity(observed["unattributed"]))
        self.assertEqual(observed["unconfirmed"], [])

    def test_unconfirmed_or_unattributed_failures_leave_every_pass_visible(self):
        night = "2024-02-28"
        at = "2024-02-28T23:50:00Z"
        after_retry = "2024-02-29T00:06:00Z"
        first = record(1, night, 0, at)
        second = record(2, night, 0, after_retry, revision="new")
        mismatched = record(3, night, 0, at, "failed", ended=False)
        mismatched["result"]["tree"] = "other-tree"
        unattributed = record(4, None, 0, at, "failed")
        observed = self.report(observe("2024-02-29T00:25:00Z",
                                       [second, mismatched, first, unattributed]))
        row = observed["nights"][0]
        self.assertEqual(row["status"], "passed")
        self.assertEqual([identity(p) for p in row["passes"]], [(1, 1), (2, 1)])
        self.assertEqual(row["passes"][1]["tree"], second["selection"]["tree"])
        self.assertEqual(set(by_identity(observed["unconfirmed"])), {(3, 1)})
        self.assertEqual(set(by_identity(observed["failures"])), {(4, 1)})

    def test_latest_due_slot_across_nights_uses_due_instant_and_tie_order(self):
        p = policy(retries=(1440, 1445))
        night = "2024-02-28"
        now = "2024-02-29T23:57:00Z"
        before_retry = record(1, night, 0, "2024-02-29T23:50:00Z")
        after_retry = record(2, night, 0, "2024-02-29T23:56:00Z")
        before_calendar = record(3, night, 0, "2024-02-28T23:49:59Z")
        report = self.report(observe(now, [before_retry, after_retry, before_calendar], p))
        entries = by_identity(report["attempts"])
        self.assertEqual(entries[1, 1]["latest_due_slot"],
                         {"night": "2024-02-29", "slot": 0, "due": "2024-02-29T23:50:00Z"})
        self.assertEqual(entries[2, 1]["latest_due_slot"],
                         {"night": night, "slot": 2, "due": "2024-02-29T23:55:00Z"})
        self.assertIsNone(entries[3, 1]["latest_due_slot"])

    def test_future_selection_uses_its_own_calendar_without_adding_observed_nights(self):
        night = "2026-01-01"
        now = "2026-01-01T03:00:00Z"
        for retries in ((), (60,), (1440, 1445)):
            p = policy(night, "02:00", retries)
            for at in ("2026-01-04T01:59:59Z", "2026-01-04T02:00:00Z", "2026-01-04T05:00:00Z"):
                with self.subTest(retries=retries, at=at):
                    due, day, slot = max(
                        (due, row["night"], slot)
                        for row in reference.expected_nights(p, at)
                        for slot, due in enumerate(row["due"]) if due <= at
                    )
                    report = self.report(observe(now, [record(1, night, 0, at)], p))
                    self.assertEqual([row["night"] for row in report["nights"]], [night])
                    entry, = report["unconfirmed"]
                    self.assertIn("selection-after-observation", entry["reasons"])
                    self.assertEqual(entry["latest_due_slot"], {"night": day, "slot": slot, "due": due})

    def test_strict_single_json_and_schema(self):
        valid = observe("2024-02-29T00:20:00Z",
                        [record(1, "2024-02-28", 0, "2024-02-28T23:50:00Z")])
        raw = json.dumps(valid).encode()
        for bad in (
            raw.replace(b'"now": ', b'"now": null, "now": ', 1),
            raw.replace(b'"slot": 0', b'"slot": 1, "sl\\u006ft": 0', 1),
            raw.replace(b'"main_tip_verified": true', b'"main_tip_verified": false, "main_tip_verified": true', 1),
            b"", b"[]", b"null", b"{} {}", b"{} extra", b"\xff", b"\xef\xbb\xbf{}",
            b'{"now":null,"now":null}', b'{"inside":{"slot":0,"sl\\u006ft":1}}',
            b'{"inside":{"inside":{"run_id":1,"run_id":2}}}',
            b'{"policy":{"deadline_minutes":NaN}}', b'{"now":Infinity}',
        ):
            with self.subTest(raw=bad):
                self.invalid(bad)
        locations = [
            (),
            ("policy",),
            ("attempts", 0),
            ("attempts", 0, "selection"),
            ("attempts", 0, "result"),
        ]
        for location in locations:
            for change in ("missing", "extra", "wrong shape"):
                bad = deepcopy(valid)
                parent = None
                target = bad
                for key in location:
                    parent, target = target, target[key]
                if change == "missing":
                    for key in target:
                        item = deepcopy(bad)
                        at = item
                        for part in location:
                            at = at[part]
                        del at[key]
                        self.invalid(item)
                    continue
                if change == "extra":
                    target["extra"] = True
                elif parent is None:
                    bad = 45
                else:
                    parent[location[-1]] = []
                self.invalid(bad)
        for section, field, values in (
            ((), "attempts", ({}, True)),
            ((), "now", (1, "2024-02-29T00:20:00+00:00", "2024-02-29T00:20:60Z",
                         "2024-02-29T00:20:00Z\n", "2024-02-29T00:20:00.0Z",
                         "2024-02-29T24:00:00Z", "0000-01-01T00:00:00Z")),
            (("policy",), "first_night", (2, None, "1900-02-29", "2024-2-28", "10000-01-01")),
            (("policy",), "selection_time", (2, "24:00", "00:60", "0:30", "１２:００")),
            (("policy",), "deadline_minutes", (0, -1, True, 1.0, "2")),
            (("policy",), "retry_offsets_minutes", (None, [1, 1], [2, 1], [0], [True], [1.0])),
            (("attempts", 0), "ended", (0, "true", None)),
            (("attempts", 0), "run_id", (0, -1, True, 1.0)),
            (("attempts", 0), "run_attempt", (0, -1, True, 1.0)),
            (("attempts", 0), "night", (1, "", "2024-02-30")),
            (("attempts", 0), "slot", (True, 1.0, "0")),
            (("attempts", 0), "first_execution_at", ("10000-01-01T00:00:00Z", 1, False)),
            (("attempts", 0, "selection"), "at", ("10000-01-01T00:00:00Z", 1, False)),
            (("attempts", 0, "selection"), "main_tip_verified", (1, None)),
            (("attempts", 0, "selection"), "revision", (1, None)),
            (("attempts", 0, "selection"), "tree", ({}, None)),
            (("attempts", 0, "selection"), "run_id", (0, True)),
            (("attempts", 0, "selection"), "run_attempt", (0, True)),
            (("attempts", 0, "result"), "status", ("green", False)),
            (("attempts", 0, "result"), "revision", (1, None)),
            (("attempts", 0, "result"), "tree", ({}, None)),
            (("attempts", 0, "result"), "run_id", (0, True)),
            (("attempts", 0, "result"), "run_attempt", (0, True)),
        ):
            for value in values:
                with self.subTest(section=section, field=field, value=value):
                    bad = deepcopy(valid)
                    target = bad
                    for key in section:
                        target = target[key]
                    target[field] = value
                    self.invalid(bad)
        self.invalid({**valid, "attempts": valid["attempts"] * 2})
        self.assertEqual(len(self.report(valid)["attempts"]), 1)

    def test_four_digit_boundaries(self):
        final_now = "9999-12-31T23:59:59Z"
        last = policy("9999-12-31", "23:58", (), 1)
        result = self.report(observe(final_now, calendar_policy=last))
        self.assertEqual(result["nights"][0]["deadline"], "9999-12-31T23:59:00Z")
        for p in (
            {**last, "deadline_minutes": 2},
            {**last, "retry_offsets_minutes": [2]},
            {**last, "retry_offsets_minutes": [10**50]},
            {**last, "deadline_minutes": 10**50},
            {**last, "first_night": "9999-12-30", "deadline_minutes": 2},
        ):
            self.invalid(observe(final_now, calendar_policy=p))
        # A representable retry and deadline may lie after the observation.
        last["retry_offsets_minutes"] = [1]
        report = self.report(observe("9999-12-31T23:58:00Z", calendar_policy=last))
        self.assertEqual(report["nights"][0]["slots"][1]["status"], "not-due")
        self.assertEqual(report["nights"][0]["deadline"], "9999-12-31T23:59:00Z")

    def test_clock_skew_is_local_to_the_reported_attempt(self):
        p = policy("2024-02-26", "23:30", (15,), 30)
        failure = record(1, "2024-02-26", 0, "2024-02-26T23:30:00Z", "failed", ended=False)
        passed = record(2, "2024-02-27", 0, "2024-02-27T23:30:00Z")
        peers = [(failure, "failed"), (passed, "passed")]
        target = "2024-02-28"
        for delta in (-1, 0, 1):
            now = instant("2024-02-29T00:00:00Z", delta)
            before, after = instant(now, -1), instant(now, 1)
            baseline = self.report(observe(now, [failure, passed], p))
            for status in ("passed", "failed"):
                for at, executed, verdict, reasons in (
                    (after, now, "unconfirmed",
                     ["selection-after-observation", "selection-not-before-execution"]),
                    (after, instant(now, 2), "unconfirmed",
                     ["selection-after-observation", "first-execution-after-observation"]),
                    (before, after, "unconfirmed" if status == "passed" else "failed",
                     ["first-execution-after-observation"]),
                    (before, now, status, []),
                    (now, now, "unconfirmed" if status == "passed" else "failed",
                     ["selection-not-before-execution"] if status == "passed" else []),
                ):
                    with self.subTest(now=now, status=status, at=at, executed=executed):
                        candidate = record(3, target, 1, at, status)
                        candidate["first_execution_at"] = executed
                        solo = observe(now, [candidate], p)
                        solo_report = self.report(solo)
                        self.assert_verdicts(solo, solo_report, [(candidate, verdict)])
                        self.assertEqual(solo_report["attempts"][0]["reasons"], reasons)
                        if verdict == "unconfirmed":
                            self.assertEqual(solo_report["nights"][2]["reasons"], sorted(reasons))

                        observation = observe(now, [candidate, failure, passed], p)
                        report = self.report(observation)
                        self.assert_verdicts(observation, report, [*peers, (candidate, verdict)])
                        self.assertEqual(report["nights"][:2], baseline["nights"][:2])
                        self.assertEqual(report["attempts"][:2], baseline["attempts"])
                        self.assertEqual(report["attempts"][2], solo_report["attempts"][0])
                        self.assertEqual(report["failures"][:1], baseline["failures"])
                        self.assertEqual(report["live"], baseline["live"])

            # Unattributed skew with no selection or result still leaves the live failure visible.
            unrelated = record(4, None, None, now, ended=False)
            unrelated.update(selection=None, result=None)
            observation = observe(now, [unrelated, failure, passed], p)
            report = self.report(observation)
            self.assert_verdicts(observation, report, [*peers, (unrelated, None)])
            self.assertEqual(report["nights"], baseline["nights"])
            self.assertEqual(report["failures"], baseline["failures"])
            self.assertEqual(report["unattributed"][0]["reasons"],
                             ["no-selection", "no-result", "not-ended",
                              "first-execution-after-observation"])

            skewed_failure = {**failure, "first_execution_at": after}
            observation = observe(now, [passed, skewed_failure], p)
            report = self.report(observation)
            self.assert_verdicts(observation, report, [(skewed_failure, "failed"), (passed, "passed")])
            self.assertEqual(report["nights"], baseline["nights"])
            self.assertEqual(report["attempts"][1], baseline["attempts"][1])
            self.assertEqual(report["live"], report["failures"])
            self.assertEqual(report["failures"][0]["reasons"], ["first-execution-after-observation"])

    def test_cli_preserves_large_integer_identity(self):
        night = "2024-02-28"
        at = "2024-02-28T23:50:00Z"
        attempt = record(123456, night, 0, at, "failed", ended=False)
        identifier = "9" * 5000
        raw = json.dumps(observe(at, [{**attempt, "first_execution_at": at}]))
        result = subprocess.run(
            [sys.executable, "-I", str(REPORTER)], input=raw.replace("123456", identifier),
            text=True, capture_output=True,
        )
        self.assertEqual((result.returncode, result.stderr), (0, ""))
        # The observed record is echoed under attempts, failures and live.
        self.assertEqual(result.stdout.count(identifier), 10)

    def test_cli_exit_status_and_exact_top_level_keys(self):
        for payload, lone, deadline, _ in islice(generated_observations(), 3):
            p = payload["policy"]
            for observation in (payload, observe(deadline, [], p),
                                observe(instant(deadline, -1), [], p),
                                observe(deadline, [lone], p)):
                valid = subprocess.run(
                    [sys.executable, "-I", str(REPORTER)], input=json.dumps(observation),
                    text=True, capture_output=True, cwd="/",
                )
                self.assertEqual((valid.returncode, valid.stderr), (0, ""))
                self.assertEqual(set(json.loads(valid.stdout)), REPORT_KEYS)
        invalid = subprocess.run(
            [sys.executable, "-I", str(REPORTER)], input="{}{}", text=True, capture_output=True,
        )
        self.assertEqual((invalid.returncode, invalid.stdout), (2, ""))
        self.assertTrue(invalid.stderr)


def order(record):
    return (record["night"] is None, record["night"], record["slot"] is None, record["slot"],
            *identity(record))


if __name__ == "__main__":
    unittest.main()

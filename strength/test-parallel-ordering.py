#!/usr/bin/env python3
"""Check the parallel ordering experiment against its staged observations."""

from contextlib import nullcontext, redirect_stdout
import csv
from copy import deepcopy
from dataclasses import replace
from fractions import Fraction
from io import StringIO
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, call, patch

ROOT = Path(__file__).resolve().parents[1]
EXPECTATIONS = ROOT / "expectations/parallel-ordering"
parallel = runpy.run_path(str(ROOT / "strength/parallel-ordering"))
CONTEXT = {"run_id": "42", "attempt": "1", "workflow_sha": "a" * 40}
NS = 10**9
BASE = "7e282d9125a1b1f20e6c7afa0f68e46417f0dae0"
OLDER = "71271d6d95932e902325605eaab2aba706b7269a"
OLDER_SAMPLE = "f43c47ab2038129df0afdea0ce350ad1d7276380c0075407e7bb8c1e092605f6"


def staged(name):
    with (EXPECTATIONS / name).open() as stream:
        return list(csv.DictReader((line for line in stream if not line.startswith("#")), delimiter="\t"))


def pass_record(rows, nodes, elapsed, delay=0):
    # Expand each staged total into positive counts over its 30 rows.
    share, remainder = divmod(nodes, len(rows))
    return {
        "elapsed_ns": elapsed,
        "search_ns": elapsed - delay,
        "rows": [[row, depth, share + (index < remainder)]
                 for index, (row, depth) in enumerate(rows)],
    }


def redistribute(pass_, count):
    with_nodes = pass_record([row[:2] for row in pass_["rows"]], count, pass_["elapsed_ns"])
    pass_["rows"] = with_nodes["rows"]


class Observations(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.identity = parallel["PROFILES"]["identity"]
        cls.sample = parallel["load_sample"](cls.identity)

    def observation(self, name="synthetic", control=None):
        profile = parallel["PROFILES"].get(name)
        if profile is None:
            profile = replace(self.identity, name=name, measured=OLDER,
                              base_nodes=20_000_000, measured_nodes=20_000_000)
        elif control:
            profile = replace(profile, base_nodes=20_000_000, measured_nodes=20_000_000)
        records = []
        nodes = staged("nodes.tsv")
        rounds = staged("rounds.tsv")
        c_times = {(row["runner"], row["round"]): row["C_seconds"]
                   for row in staged("controls.tsv") if row["control"] == control}

        for runner in range(10):
            rows = [(position.row, position.depth)
                    for position in self.sample[runner::10]]
            totals = {label: int(nodes[runner][f"{label}_nodes"]) for label in "ABC"}
            if name != "synthetic":
                totals["C"] = totals["A"]
                if name == "identity" and runner == 9:
                    totals = {label: total + profile.base_nodes - 20_000_000
                              for label, total in totals.items()}
            record = dict(CONTEXT, runner=runner, runner_name=f"runner {runner}",
                          cpu_model=f"CPU {runner % 2}", profile=profile.name,
                          revisions={"A": profile.base, "B": profile.base, "C": profile.measured},
                          sample_sha256=profile.sample_sha256,
                          warmup={label: pass_record(rows, total, NS) for label, total in totals.items()},
                          rounds=[])
            for reading in rounds:
                if int(reading["runner"]) != runner:
                    continue
                passes = {}
                for label in "ABC":
                    seconds = reading[f"{label}_seconds"]
                    if label == "C" and c_times:
                        seconds = c_times[reading["runner"], reading["round"]]
                    # Split the synthetic C observation into search and delay.
                    # The staged total remains the elapsed reading used in aggregation.
                    elapsed = int(Fraction(seconds) * NS)
                    delay = elapsed // 20 if label == "C" and c_times else 0
                    passes[label] = pass_record(rows, totals[label], elapsed, delay)
                record["rounds"].append({"order": reading["order"], "passes": passes})
            records.append(record)
        return profile, records

    def summarize(self, profile, records):
        results = parallel["validate_records"](records, CONTEXT, profile, self.sample)
        return results, parallel["aggregate"](results)

    def test_exact_medians_ratios_and_base_node_weights(self):
        results, (weights, ratios, weighted) = self.summarize(*self.observation())
        expected = [
            (1, 100, "100.5", 95, "1.005", ".95"),
            (1, 200, 199, 210, ".995", "1.05"),
            (1, 80, 80, 84, "1", "1.05"),
            (2, 120, "121.2", 114, "1.01", ".95"),
            (2, 150, 150, 153, "1", "1.02"),
            (2, 90, "89.1", 90, ".99", "1"),
            (2, 110, 110, "107.8", "1", ".98"),
            (3, 100, 100, 99, "1", ".99"),
            (3, 160, "161.6", 160, "1.01", "1"),
            (3, 140, "139.3", "141.4", ".995", "1.01"),
        ]
        for runner, (share, a, b, c, b_ratio, c_ratio) in enumerate(expected):
            self.assertEqual(weights[runner], Fraction(share, 20))
            self.assertEqual(results[runner].medians,
                             {label: Fraction(seconds) * NS for label, seconds in zip("ABC", (a, b, c))})
            self.assertEqual(ratios[runner], {"B": Fraction(b_ratio), "C": Fraction(c_ratio)})
        self.assertEqual(weighted, {"B": Fraction(4003, 4000), "C": Fraction(399, 400)})
        self.assertEqual(results[0].spans["A"], 2_400_000_000)
        profile, records = self.observation()
        report = parallel["report"](records, CONTEXT, profile, self.sample)
        self.assertIn("+0.0750% weighted change (exact ratio `4003/4000`", report)
        self.assertIn("-0.2500% weighted change (exact ratio `399/400`", report)
        self.assertIn("runner changes -5.0000% to +5.0000%", report)

    def test_exact_planted_changes(self):
        for control, expected in (("one-percent", Fraction(101, 100)),
                                  ("two-and-a-half-percent", Fraction(41, 40))):
            with self.subTest(control=control):
                _, (_, _, weighted) = self.summarize(*self.observation(control, control))
                self.assertEqual(weighted["C"], expected)

    def test_all_staged_invalid_observations(self):
        def reading(records, runner, label="C", round_=1):
            return records[runner]["rounds"][round_ - 1]["passes"][label]

        def wrong_total(records):
            for pass_ in [*records[9]["warmup"].values(),
                          *(p for r in records[9]["rounds"] for p in r["passes"].values())]:
                pass_["rows"][0][2] -= 1

        def wrong_base_nodes(records):
            for pass_ in [records[6]["warmup"]["B"], *(reading(records, 6, "B", i) for i in range(1, 7))]:
                redistribute(pass_, 2_000_001)

        def repeat_order(records):
            rounds = records[3]["rounds"]
            rounds[:] = sorted(rounds, key=lambda round_: round_["order"])
            # ABC in rounds 1 and 4 with CBA absent.
            rounds[3]["order"] = "ABC"
            rounds[5]["order"] = "BCA"

        def use_other_row(records, runner, row):
            reading(records, runner)["rows"][0][0] = row

        cases = {
            "missing-runner": (lambda r: r.pop(9), "runner.*9"),
            "duplicate-runner": (lambda r: r.append(deepcopy(r[3])), "runner.*3"),
            "unknown-runner": (lambda r: r[9].update(runner=10), "runner.*10"),
            "mixed-run": (lambda r: r[5].update(run_id="43"), "runner 5.*run_id"),
            "mixed-attempt": (lambda r: r[5].update(attempt="2"), "runner 5.*attempt"),
            "base-revision": (lambda r: r[2]["revisions"].update(A=OLDER), "runner 2.*revision A"),
            "second-base-revision": (lambda r: r[2]["revisions"].update(B=OLDER), "runner 2.*revision B"),
            "measured-revision": (lambda r: r[8]["revisions"].update(C=OLDER), "runner 8.*revision C"),
            "short-revision": (lambda r: r[2]["revisions"].update(A=BASE[:8]), "runner 2.*revision A"),
            "sample-digest": (lambda r: r[4].update(sample_sha256=OLDER_SAMPLE), "runner 4.*sample_sha256"),
            "position-repeated": (lambda r: reading(r, 0)["rows"][2].__setitem__(0, 10), "runner 0.*row"),
            "position-short": (lambda r: reading(r, 7)["rows"].pop(), "runner 7.*rows"),
            "position-other-runner": (lambda r: use_other_row(r, 1, 2), "runner 1.*row"),
            "depth-changed": (lambda r: reading(r, 6)["rows"][0].__setitem__(1, 1), "runner 6.*depth"),
            "base-nodes-differ": (wrong_base_nodes, "runner 6.*node"),
            "nodes-not-repeated": (lambda r: reading(r, 8, round_=5)["rows"][0].__setitem__(2, 1),
                                   "runner 8.*node"),
            "node-total": (wrong_total, "node total.*163882835"),
            "permutation-repeated": (repeat_order, "runner 3.*order"),
            "not-a-permutation": (lambda r: r[3]["rounds"][0].update(order="ABA"), "runner 3.*order"),
            "five-rounds": (lambda r: r[4]["rounds"].pop(), "runner 4.*round"),
            "seven-rounds": (lambda r: r[4]["rounds"].append(deepcopy(r[4]["rounds"][0])), "runner 4.*round"),
            "missing-warm-up": (lambda r: r[2]["warmup"].pop("B"), "runner 2.*warmup"),
            "missing-build": (lambda r: r[1]["rounds"][0]["passes"].pop("C"), "runner 1.*build"),
        }
        cases.update({
            "malformed-time": (None, "runner 0.*elapsed_ns"),
            "malformed-nodes": (None, "runner 0.*nodes"),
        })
        fixtures = staged("invalid.tsv")
        self.assertEqual(set(cases), {fixture["case"] for fixture in fixtures})
        for fixture in fixtures:
            name = fixture["case"]
            change, diagnostic = cases[name]
            if name == "malformed-time":
                changes = [lambda r, value=value: reading(r, 0).update(elapsed_ns=value)
                           for value in (float("nan"), float("inf"), "", 0, -1, "12.3s", True)]
            elif name == "malformed-nodes":
                changes = [lambda r, value=value: reading(r, 0)["rows"][0].__setitem__(2, value)
                           for value in ("", -1, 0, "1e6", 2000000.5, True)]
            else:
                changes = [change]
            for variant, mutate in enumerate(changes):
                with self.subTest(case=name, variant=variant):
                    profile, records = self.observation("identity" if name in ("node-total", "measured-revision")
                                                        else "synthetic")
                    mutate(records)
                    output = StringIO()
                    with redirect_stdout(output), self.assertRaisesRegex(ValueError, diagnostic):
                        print(parallel["report"](records, CONTEXT, profile, self.sample))
                    self.assertEqual(output.getvalue(), "")

    def test_equal_totals_cannot_hide_changed_nodes_at_two_positions(self):
        profile, records = self.observation()
        for pass_ in [records[6]["warmup"]["B"],
                      *(r["passes"]["B"] for r in records[6]["rounds"])]:
            pass_["rows"][0][2] += 1
            pass_["rows"][1][2] -= 1
        with self.assertRaisesRegex(ValueError, "runner 6.*node"):
            self.summarize(profile, records)

    def test_additional_artifact_evidence(self):
        for field, value in (("workflow_sha", "b" * 40), ("profile", "identity"),
                             ("runner_name", ""), ("cpu_model", "")):
            with self.subTest(field=field):
                profile, records = self.observation()
                records[2][field] = value
                with self.assertRaisesRegex(ValueError, f"runner 2.*{field}"):
                    self.summarize(profile, records)
        profile, records = self.observation("one-percent", "one-percent")
        passes = records[0]["rounds"][0]["passes"]
        passes["C"]["search_ns"] = passes["C"]["elapsed_ns"]
        with self.assertRaisesRegex(ValueError, "runner 0.*delay"):
            self.summarize(profile, records)

    def test_artifact_slots_and_duplicate_json_keys(self):
        _, records = self.observation()
        with TemporaryDirectory() as directory:
            root = Path(directory)
            for runner, record in enumerate(records):
                artifact = root / f"parallel-ordering-42-1-{runner}" / "runner.json"
                artifact.parent.mkdir()
                artifact.write_text(json.dumps(record))
            self.assertEqual(parallel["read_records"](root, CONTEXT), records)
            last = artifact.read_text()
            artifact.write_text(last.replace('"runner": 9', '"runner": 9, "runner": 9'))
            with self.assertRaisesRegex(ValueError, "runner 9.*duplicate"):
                parallel["read_records"](root, CONTEXT)
            artifact.write_text(last.replace('"runner": 9', '"runner": 8'))
            with self.assertRaisesRegex(ValueError, "runner 9"):
                parallel["read_records"](root, CONTEXT)
            artifact.write_text(last)
            artifact.parent.rename(root / "parallel-ordering-42-2-9")
            with self.assertRaisesRegex(ValueError, "runner.*9"):
                parallel["read_records"](root, CONTEXT)


class HistoricalProfiles(unittest.TestCase):
    def test_pins_and_partitions(self):
        profiles = parallel["PROFILES"]
        historical = {row["profile"]: row for row in staged("historical.tsv")}
        self.assertEqual(set(profiles), set(historical) | {"one-percent", "two-and-a-half-percent"})
        for name, profile in profiles.items():
            with self.subTest(profile=name):
                source = historical.get(name, historical["identity"])
                for field in ("base", "measured", "sample_sha256"):
                    self.assertEqual(getattr(profile, field), source[field])
                for field in ("base_nodes", "measured_nodes"):
                    self.assertEqual(getattr(profile, field), int(source[field]))
                sample = parallel["load_sample"](profile)
                for expected in staged("partitions.tsv"):
                    if expected["sample_sha256"] != profile.sample_sha256:
                        continue
                    runner = int(expected["runner"])
                    part = sample[runner::10]
                    actual = (len(part), sum(p.depth for p in part), part[0].game, part[0].ply,
                              part[-1].game, part[-1].ply)
                    self.assertEqual(actual, tuple(int(expected[key]) for key in
                                     ("positions", "depth_sum", "first_game", "first_ply",
                                      "last_game", "last_ply")))
        self.assertEqual(profiles["one-percent"].delay, Fraction(1, 100))
        self.assertEqual(profiles["two-and-a-half-percent"].delay, Fraction(1, 40))

    def test_wrong_digest_and_unreachable_pin_are_refused(self):
        load_sample = parallel["load_sample"]
        profile = parallel["PROFILES"]["identity"]
        with self.assertRaisesRegex(ValueError, "sample.*digest"):
            load_sample(replace(profile, sample_sha256="0" * 64))
        verify_pins = parallel["verify_pins"]
        def refs(*args):
            return b"" if "0" * 40 in args[1] else b"refs/remotes/origin/main\n"

        with patch.dict(verify_pins.__globals__, PROFILES={"identity": replace(profile, measured="0" * 40)},
                        git=refs), self.assertRaisesRegex(ValueError, "revision.*not reachable"):
            verify_pins()


class Measurement(unittest.TestCase):
    def test_three_builds_and_warmups_then_six_rotated_orders(self):
        collect = parallel["collect"]
        profile = parallel["PROFILES"]["one-percent"]
        sample = parallel["load_sample"](profile)
        run_pass = self.record_pass(sample[3::10])
        with TemporaryDirectory() as temp, \
                patch.dict(collect.__globals__, runner_name=lambda: "runner", run_pass=run_pass), \
                patch.dict(collect.__globals__["ORDERING"], cpu_model=lambda: "CPU", build=self.build):
            record = collect(profile, sample, CONTEXT, 3, Path(temp))
        self.assertEqual(self.builds, [("A", profile.base), ("B", profile.base), ("C", profile.measured)])
        self.assertEqual(self.passes, [("A", 0), ("B", 0), ("C", 0)] + [
            (label, Fraction(1, 100) if label == "C" else 0)
            for order in ("BCA", "CAB", "CBA", "ABC", "ACB", "BAC") for label in order
        ])
        self.assertEqual([round_["order"] for round_ in record["rounds"]],
                         ["BCA", "CAB", "CBA", "ABC", "ACB", "BAC"])

    def build(self, revision, source):
        self.builds.append((source.name, revision))
        return source.name

    def record_pass(self, expected_positions):
        self.builds = []
        self.passes = []

        def record(binary, positions, delay):
            self.assertEqual(positions, expected_positions)
            self.passes.append((binary, delay))
            return pass_record([(p.row, p.depth) for p in positions], 30, NS, NS // 20 if delay else 0)

        return record

    def test_control_requests_real_sleep_inside_the_measured_interval(self):
        run_pass = parallel["run_pass"]
        sample = parallel["load_sample"](parallel["PROFILES"]["identity"])
        engine = Mock()
        engine.search.return_value = (sample[0].depth, 79)
        with patch.dict(run_pass.__globals__["ORDERING"], engine=lambda _: nullcontext(engine)), \
                patch.dict(run_pass.__globals__, perf_counter_ns=Mock(side_effect=[100, 100_000_100, 101_200_100]),
                           sleep=Mock()) as namespace:
            reading = run_pass("binary", [sample[0]], Fraction(1, 100))
            self.assertEqual(namespace["sleep"].call_args_list, [call(0.001)])
        self.assertEqual(engine.search.call_args_list, [call(sample[0].fen, f"depth {sample[0].depth}")])
        self.assertEqual(reading, {"search_ns": 100_000_000, "elapsed_ns": 101_200_000,
                                   "rows": [[0, sample[0].depth, 79]]})


if __name__ == "__main__":
    unittest.main()

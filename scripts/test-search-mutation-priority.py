#!/usr/bin/env python3
"""Tests for the isolated search mutation priority experiment."""

from pathlib import Path
import re
import runpy
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
import search_mutation_priority as experiment
from mutation_order import CaughtTests


QUICK = ("search", "tests::quick")
SLOW = ("search", "tests::slow")
LATE = ("search", "tests::late")
NEW = ("search", "tests::new")
OTHER = ("uci", "tests::other")
OVERFLOW_WITNESS = (
    "search",
    "tests::transposition_table::table_size::a_table_of_n_mib_reserves_its_whole_clusters",
)


class WorkflowTests(unittest.TestCase):
    def test_part_timeout_matches_ready_pull_request(self):
        check = runpy.run_path(str(SCRIPTS / "test-check-prose"))
        timeout = check["job_expression"]("mutation-part", "timeout-minutes")
        ready = {"event_name": "pull_request", "event": {"pull_request": {"draft": False}}}
        expected = check["evaluate"](timeout, github=ready)

        template = SCRIPTS.parent / "docs/guardrails/search-priority-experiment.yml"
        part_timeout = re.search(
            r"(?m)^  part:\n(?:    [^\n]*\n)*?    timeout-minutes: (\d+)$",
            template.read_text(encoding="utf-8"),
        )
        self.assertIsNotNone(part_timeout, "The experiment part job needs a timeout")
        self.assertEqual(int(part_timeout[1]), expected)


class ReplayTests(unittest.TestCase):
    def test_alternatives_and_columns_on_one_line_share_a_fold(self):
        first = "crates/search/src/lib.rs:41:3: replace * with / in search"
        second = "crates/search/src/lib.rs:41:6: replace + with - in search"
        self.assertEqual(experiment.source_line(first), ("crates/search/src/lib.rs", 41))
        self.assertEqual(experiment.fold_of(first), experiment.fold_of(second))

    def test_ranking_charges_for_passing_tests_and_keeps_all_tests(self):
        times = {QUICK: 2, SLOW: 100, LATE: 10, NEW: 10}
        cases = [
            CaughtTests({SLOW, QUICK}, times),
            CaughtTests({SLOW, LATE}, times),
            CaughtTests({SLOW, LATE}, times),
        ]
        ranked = experiment.rank(cases, times, 2)
        self.assertEqual(ranked, [QUICK, LATE])
        priorities = experiment.promote({SLOW: 100, NEW: 99, OTHER: 100}, ranked)
        order = experiment.test_order(times, priorities)
        self.assertEqual(order, [QUICK, LATE, NEW, SLOW])
        self.assertEqual(sum(map(experiment.search_test, priorities)), 2)
        self.assertEqual(priorities[OTHER], 100)

    def test_training_cost_can_keep_the_existing_order(self):
        times = {QUICK: 6, SLOW: 5, LATE: 4}
        cases = [
            CaughtTests({SLOW}, {QUICK: 7, SLOW: 6, LATE: 4}),
            CaughtTests({SLOW}, {QUICK: 1, SLOW: 2, LATE: 3}),
            CaughtTests({QUICK}, {QUICK: 7, SLOW: 7, LATE: 8}),
        ]
        existing = {QUICK: 100, SLOW: 99}
        self.assertEqual(experiment.rank(cases, times, 1), [SLOW])
        self.assertEqual(experiment.modeled_time(existing, times, cases), 23)
        self.assertEqual(experiment.modeled_time(experiment.promote(existing, [SLOW]), times, cases), 30)
        self.assertEqual(experiment.choose(cases, times, existing, 1), existing)

    def test_overflow_witness_displaces_only_the_last_ranked_test(self):
        ranked = [("search", f"tests::rank_{i}") for i in range(48)]
        times = dict.fromkeys([OVERFLOW_WITNESS, *ranked, NEW], 1)
        constrained = experiment.constrain_forty_eight(ranked, times)
        self.assertEqual(constrained, [OVERFLOW_WITNESS, *ranked[:47]])
        self.assertEqual(experiment.constrain_forty_eight(ranked[:47], times), constrained)
        priorities = experiment.promote({OTHER: 83}, constrained)
        self.assertEqual(priorities[OTHER], 83)
        self.assertEqual(experiment.test_order(times, priorities)[:48], constrained)
        self.assertEqual(set(experiment.test_order(times, priorities)[48:]), {NEW, ranked[-1]})

    def test_overflow_witness_already_ranked_counts_once_without_displacement(self):
        others = [("search", f"tests::rank_{i}") for i in range(47)]
        times = dict.fromkeys([OVERFLOW_WITNESS, *others], 1)
        for position in (0, 17, 47):
            ranked = [*others[:position], OVERFLOW_WITNESS, *others[position:]]
            with self.subTest(position=position):
                self.assertEqual(experiment.constrain_forty_eight(ranked, times), [OVERFLOW_WITNESS, *others])
        self.assertEqual(experiment.constrain_forty_eight([], times), [OVERFLOW_WITNESS])

    def test_missing_overflow_witness_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "overflow witness"):
            experiment.constrain_forty_eight([QUICK], {QUICK: 1})

    def test_overflow_constraint_is_applied_before_training_fallback(self):
        existing = {SLOW: 100}
        for witness_time in (2, 3, 4):
            times = {QUICK: 1, SLOW: 3, OVERFLOW_WITNESS: witness_time}
            cases = [CaughtTests({QUICK}, times)]
            orders = experiment.training_orders(existing, times, cases)
            with self.subTest(witness_time=witness_time):
                self.assertEqual(orders["original forty-eight"], {QUICK: 100})
                expected = {OVERFLOW_WITNESS: 100, QUICK: 99} if witness_time == 2 else existing
                self.assertEqual(orders["forty-eight"], expected)

    def test_prepare_rejects_a_full_training_fallback_or_a_changed_repeat(self):
        existing = {SLOW: 100, OTHER: 81}
        inventory = [QUICK, SLOW, OVERFLOW_WITNESS]
        for witness_time, eight, message in (
            (2, {QUICK: 100}, "eight-slot repeat"),
            (3, existing, "constrained 48-slot order"),
        ):
            times = {QUICK: 1, SLOW: 3, OVERFLOW_WITNESS: witness_time}
            cases = [("crates/search/src/lib.rs:41:3: replace * with / in search", CaughtTests({QUICK}, times))]
            orders = experiment.training_orders(existing, times, [case for _, case in cases])
            orders["eight"] = eight
            with self.subTest(witness_time=witness_time), TemporaryDirectory() as temporary:
                root = Path(temporary)
                root_patch = patch.object(experiment, "ROOT", root)
                priorities_patch = patch.object(experiment.order, "read_priorities", return_value=existing)
                sample_patch = patch.object(experiment, "read_sample", return_value=(times, cases, 0))
                model_patch = patch.object(experiment, "report_model", return_value=orders)
                with root_patch, priorities_patch, sample_patch, model_patch:
                    with self.assertRaisesRegex(ValueError, message):
                        experiment.prepare(root / "orders", inventory)
                self.assertFalse((root / "orders").exists())


class ComparisonTests(unittest.TestCase):
    def test_report_times_with_nanosecond_precision(self):
        first = experiment.report_time("2026-12-09T12:28:54.056769037Z")
        second = experiment.report_time("2026-12-09T12:28:55.000000000Z")
        self.assertEqual((second - first).total_seconds(), 0.943231)

    def test_fail_fast_requires_the_actual_prefix_and_full_suite_denominator(self):
        passed = ("PASS", "0.001", "1", "3", *QUICK)
        failed = ("FAIL", "0.010", "2", "3", *SLOW)
        expected = [QUICK, SLOW, LATE]
        experiment.check_test_sequence(expected, [passed, failed], caught=True)
        for altered in (
            [passed, ("FAIL", "0.010", "2", "2", *SLOW)],
            [passed, ("FAIL", "0.010", "2", "3", *LATE)],
            [passed],
        ):
            with self.subTest(altered=altered), self.assertRaises(ValueError):
                experiment.check_test_sequence(expected, altered, caught=True)

    def test_equal_counts_with_swapped_verdicts_fail(self):
        one, two, three = (experiment.verdict_key({"name": name}) for name in ("one", "two", "three"))
        baseline = {one: "caught", two: "unviable"}
        for altered in (
            {one: "unviable", two: "caught"},
            {one: "caught"},
            {**baseline, three: "caught"},
        ):
            with self.subTest(altered=altered), self.assertRaises(ValueError):
                experiment.require_equal_verdicts(baseline, altered)

    def test_test_inventory_rejects_an_omission_and_a_duplicate(self):
        expected = [QUICK, SLOW]
        experiment.require_same_inventory(expected, [SLOW, QUICK])
        for altered in ([QUICK], [QUICK, QUICK]):
            with self.subTest(altered=altered), self.assertRaises(ValueError):
                experiment.require_same_inventory(expected, altered)


if __name__ == "__main__":
    unittest.main()

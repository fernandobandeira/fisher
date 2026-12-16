#!/usr/bin/env python3
"""Generate or check the exact-test priority overrides for mutation runs."""

import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from functools import cached_property
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
CONFIG = Path(".config/nextest.toml")
OVERRIDE = "[[profile.default.overrides]]"
BINARY = r"[\w-]+(?:::[\w/-]+)?"
TEST = r"[\w]+(?:::[\w]+)*"
SELECTOR = re.compile(r"filter = 'binary_id\(=(" + BINARY + r")\) & test\(=(" + TEST + r")\)'", re.ASCII)
PASS = re.compile(r"^\s+PASS \[\s*(\d+\.\d+)s\] \(\s*\d+/\d+\) (\S+) (\S+)$")
NEXTEST_RESULT = re.compile(
    r"^\s+(PASS|LEAK|FAIL|SIG[A-Z0-9]+) \[\s*(\d+\.\d+)s\] \(\s*\d+/\d+\) (\S+) (\S+)$"
)
NEXTEST_SLOW = re.compile(r"^\s+SLOW \[[^\]]+\] \([^)]*\) (\S+) (\S+)$")
NEXTEST_SUMMARY = re.compile(
    r"^     Summary \[[^\]]+\] (\d+) tests? run: (\d+) passed"
    r"(?: \(\d+ (?:slow|leaky)(?:, \d+ (?:slow|leaky))*\))?"
    r"(?:, (\d+) failed(?: \(\d+ slow\))?)?, \d+ skipped$"
)
FAILED = re.compile(r"^test (\S+) \.\.\. FAILED$")
RERUN = re.compile(r"^error: test failed, to rerun pass `-p ([\w-]+)(?:@[^ ]+)? --(lib|test|bin)(?: ([\w-]+))?`$")
MAX_PER_CRATE = 8
HOSTED_PARTS = 16
TIMING_FLOOR_MS = 50
LONG_TEST_SECONDS = 20
TIMINGS_HEADER = "binary\ttest\tmilliseconds"
FAILURE_SOURCES = {
    "libtest-first-binary": "libtest, all tests in the first failing binary only",
    "libtest-all-binaries": "libtest, all test binaries with Cargo fail-fast disabled",
    "nextest-all-tests": "nextest, fail-fast disabled",
}


@dataclass(frozen=True)
class TimeoutTests:
    completed: set
    failures: set
    suspects: set
    milliseconds: dict = field(default_factory=dict)
    slow_failures: set = field(default_factory=set)


@dataclass(frozen=True)
class CaughtTests:
    failures: set
    milliseconds: dict

    def cost(self, test, baseline):
        return self.milliseconds.get(test, baseline[test])


def tests_by_package(tests):
    packages = defaultdict(list)
    for test in sorted(tests):
        packages[test[0].split("::", 1)[0]].append(test)
    return packages


def read_priorities(path):
    if not path.exists() and not path.is_symlink():
        return {}
    # Accept only the rendered subset of TOML. This also lets scripts/check
    # validate the file on Python 3.9, without a separate parser dependency.
    if path.is_symlink() or path.parent.is_symlink():
        raise ValueError(f"Use a regular workspace file for {path}.")
    text = path.read_bytes().decode("utf-8").replace("\r\n", "\n")
    if re.search(r"[^\t\n -~]", text):
        raise ValueError(f"{path} must use ASCII text and LF or CRLF line endings.")
    lines = [line.strip() for line in text.split("\n")
             if line.strip() and not line.lstrip().startswith("#")]
    priorities = {}
    for index in range(0, len(lines), 3):
        block = lines[index:index + 3]
        match = SELECTOR.fullmatch(block[1]) if len(block) == 3 else None
        priority = re.fullmatch(r"priority = ([1-9][0-9]?|100)", block[2]) if match else None
        if not priority or block[0] != OVERRIDE:
            raise ValueError(f"{path} may contain only exact-test priority overrides.")
        key = match.groups()
        if key in priorities:
            raise ValueError(f"{path} repeats {key[0]} {key[1]}.")
        priorities[key] = int(priority[1])
    return priorities


def binary_id(package, kind, target=""):
    if kind in {"lib", "proc-macro"}:
        return package
    if kind == "test":
        return f"{package}::{target}"
    return f"{package}::{kind}/{target}"


def check_inventory(priorities, tests, *, current=None):
    for binary, test in sorted(set(priorities) - tests):
        if current is not None:
            raise ValueError(f"{current} names an unavailable test: {binary} {test}. "
                             f"For a deleted test, rerun with --omit-test {binary} {test}.")
        raise ValueError(f"{CONFIG} names an unavailable test: {binary} {test}. Regenerate the mutation order.")


def check_workspace():
    priorities = read_priorities(ROOT / CONFIG)
    if not priorities:
        return
    selected = {binary for binary, _ in priorities}
    tests = set()
    artifacts = subprocess.check_output(
        ["cargo", "test", "--workspace", "--tests", "--locked", "--no-run", "--message-format=json"],
        cwd=ROOT, text=True,
    )
    for line in artifacts.splitlines():
        record = json.loads(line)
        if record["reason"] != "compiler-artifact" or not record["profile"]["test"] or not record["executable"]:
            continue
        manifest = Path(record["manifest_path"])
        fragment = record["package_id"].rsplit("#", 1)[-1]
        package = fragment.split("@", 1)[0] if "@" in fragment else manifest.parent.name
        target = record["target"]
        binary = binary_id(package, target["kind"][0], target["name"])
        if binary in selected:
            listing = subprocess.check_output(
                [record["executable"], "--list", "--format", "terse"],
                cwd=manifest.parent, text=True,
            )
            tests.update((binary, line.removesuffix(": test")) for line in listing.splitlines()
                         if line.endswith(": test"))
    check_inventory(priorities, tests)


def baseline_times(path):
    times = {}
    totals = []
    lines = path.read_text().splitlines()
    if lines and lines[0] == TIMINGS_HEADER:
        for line in lines[1:]:
            binary, test, duration = line.split("\t")
            key = (binary, test)
            if key in times:
                raise ValueError(f"Duplicate timing in {path}: {binary} {test}.")
            if not re.fullmatch(r"[0-9]+", duration):
                raise ValueError(f"Invalid timing in {path}: {binary} {test}.")
            times[key] = int(duration)
        if not times:
            raise ValueError(f"No test timings in {path}.")
        return times

    for line in lines:
        if match := PASS.fullmatch(line):
            duration, binary, test = match.groups()
            key = (binary, test)
            if key in times:
                raise ValueError(f"Duplicate test in {path}: {binary} {test}.")
            times[key] = round(float(duration) * 1000)
        if match := re.match(r"^     Summary \[[^\]]+\] (\d+) tests? run: (\d+) passed\b", line):
            totals.append(tuple(map(int, match.groups())))
    if not times or totals != [(len(times), len(times))]:
        raise ValueError(f"{path} must contain one complete nextest baseline with --status-level=pass.")
    return times


def failed_tests(log, package, source):
    if source == "libtest-all-binaries":
        # Identify each libtest process by its Cargo artifact rather than the
        # rerun hint, which is omitted when more than one binary fails.
        binaries = {}
        binary = None
        failures = set()
        for line in log:
            if line.startswith("{"):
                try:
                    artifact = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if (artifact.get("reason") == "compiler-artifact" and artifact["executable"]
                        and artifact["profile"]["test"]):
                    target = artifact["target"]
                    binaries[artifact["executable"]] = binary_id(package, target["kind"][0], target["name"])
            elif match := re.fullmatch(r"\s+Running `(.+)`", line):
                binary = binaries.get(shlex.split(match[1])[0])
            elif binary and (match := FAILED.fullmatch(line)):
                failures.add((binary, match[1]))
        return failures

    # libtest/Cargo reports the failing binary through the rerun hint. Cargo
    # stops after that binary, so there is one failing binary per scenario.
    if source == "libtest-first-binary":
        hints = [match.groups() for line in log if (match := RERUN.fullmatch(line))]
        if len(hints) == 1 and hints[0][0] == package:
            binary = binary_id(*hints[0])
            return {(binary, match[1]) for line in log if (match := FAILED.fullmatch(line))}
    return set()


def complete_nextest_tests(log, path):
    tests = {}
    failures = set()
    summaries = []
    for line in log:
        if match := NEXTEST_RESULT.fullmatch(line):
            result, seconds, binary, test = match.groups()
            if (binary, test) in tests:
                raise ValueError(f"Repeated nextest result for {binary} {test}. Inspect {path}.")
            tests[binary, test] = round(float(seconds) * 1000)
            if result not in {"PASS", "LEAK"}:
                failures.add((binary, test))
        elif line.startswith("     Summary ["):
            summaries.append(NEXTEST_SUMMARY.fullmatch(line))
    passed = len(tests) - len(failures)
    if (len(summaries) != 1 or not summaries[0] or not tests
            or tuple(int(count or 0) for count in summaries[0].groups()) != (len(tests), passed, len(failures))):
        raise ValueError(f"Expected a complete nextest test summary and matching test results. Inspect {path}.")
    return tests, failures


def timeout_tests(log):
    completed, failures, suspects = set(), set(), set()
    milliseconds = {}
    for line in log:
        if match := NEXTEST_SLOW.fullmatch(line):
            suspects.add(match.groups())
        if match := NEXTEST_RESULT.fullmatch(line):
            result, seconds, binary, test = match.groups()
            key = (binary, test)
            if result not in {"SIGTERM", "SIGKILL", "SIGINT"}:
                milliseconds[key] = round(float(seconds) * 1000)
                if result not in {"PASS", "LEAK"}:
                    failures.add(key)
            if float(seconds) >= LONG_TEST_SECONDS or result in {"SIGTERM", "SIGKILL", "SIGINT"}:
                suspects.add(key)
                continue
            completed.add(key)
    return TimeoutTests(completed - suspects, failures - suspects, suspects, milliseconds, failures & suspects)


def failure_source(phase, part):
    args = phase["argv"][1:]
    separator = args.index("--") if "--" in args else len(args)
    options = args[:separator]
    if phase["phase"] == "Test" and args[:1] == ["test"]:
        if "--fail-fast" in args[separator + 1:]:
            raise ValueError(f"{part} used libtest --fail-fast after -- and stopped inside a test binary.")
        return "libtest-all-binaries" if "--no-fail-fast" in options else "libtest-first-binary"
    fast_options = {"--fail-fast", "--ff", "--max-fail"}
    if (phase["phase"] == "Test" and args[:2] == ["nextest", "run"] and "--no-fail-fast" in options
            and not any(arg.split("=", 1)[0] in fast_options for arg in options)):
        return "nextest-all-tests"
    raise ValueError(
        f"{part} must record cargo test or explicit nextest --no-fail-fast. "
        "First-failure reports bias the ranking toward the existing order."
    )


def mutant_counts(mutants):
    return Counter(json.dumps(mutant, sort_keys=True) for mutant in mutants)


def require_exact_mutants(planned, actual, label):
    missing = sorted(json.loads(key)["name"] for key in planned - actual)
    extra = sorted(json.loads(key)["name"] for key in actual - planned)
    duplicates = sorted(json.loads(key)["name"] for key, count in actual.items() if count > 1)
    if missing or extra or duplicates:
        raise ValueError(f"{label}: missing mutants {missing}, unexpected mutants {extra}, duplicate mutants {duplicates}.")


def extract_failures(directory, whole_list):
    parts = [directory / f"mutation-part-{number}" / "outcomes.json" for number in range(HOSTED_PARTS)]
    missing = [part.parent.name for part in parts if not part.is_file()]
    if missing:
        raise ValueError(f"Missing part reports in {directory}: {', '.join(missing)}.")
    extra = set(directory.glob("mutation-part-*/outcomes.json")) - set(parts)
    if extra:
        raise ValueError(f"Unexpected part reports in {directory}: {', '.join(sorted(p.parent.name for p in extra))}.")
    all_planned = Counter()
    catches = []
    timeouts = []
    sources = set()
    for part in parts:
        report = json.loads(part.read_text())
        if not report["end_time"]:
            raise ValueError(f"Incomplete report: {part}.")
        planned = mutant_counts(json.loads((part.parent / "mutants.json").read_text()))
        actual = mutant_counts(
            {**item["scenario"]["Mutant"], "diff": (part.parent / item["diff_path"]).read_text()}
            for item in report["outcomes"] if item["scenario"] != "Baseline"
        )
        require_exact_mutants(planned, actual, part.parent.name)
        all_planned.update(planned)
        baselines = defaultdict(set)
        for item in report["outcomes"]:
            summary = item["summary"]
            baseline = item["scenario"] == "Baseline"
            if not baseline and summary == "Unviable":
                if any(phase["phase"] == "Build" and phase["process_status"] == "Success"
                       for phase in item["phase_results"]):
                    mutant = item["scenario"]["Mutant"]
                    raise ValueError(f"{mutant['name']} has an Unviable verdict with a successful build. Inspect {part}.")
                continue
            phase = item["phase_results"][-1]
            if phase["phase"] == "Test":
                source = failure_source(phase, part)
                sources.add(source)
            else:
                source = None
            if not baseline and summary == "Timeout":
                mutant = item["scenario"]["Mutant"]
                if phase["process_status"] != "Timeout":
                    raise ValueError(f"{mutant['name']} has a Timeout verdict with {phase['phase']} process status "
                                     f"{phase['process_status']!r}. Inspect {part}.")
                details = (mutant["package"], mutant["name"], phase["phase"])
                if source == "nextest-all-tests":
                    path = part.parent / item["log_path"]
                    evidence = timeout_tests(path.read_text(errors="replace").splitlines())
                    timeouts.append((*details, evidence))
                else:
                    timeouts.append(details)
                continue
            if (baseline and summary != "Success") or not source:
                raise ValueError(f"Expected a successful baseline or completed test phase. Inspect {part}.")
            if not baseline and summary not in {"CaughtMutant", "MissedMutant"}:
                raise ValueError(f"Unexpected mutation outcome {summary}. Inspect {part}.")

            tests = {}
            if source == "nextest-all-tests":
                path = part.parent / item["log_path"]
                tests, failures = complete_nextest_tests(path.read_text(errors="replace").splitlines(), path)
                expected_status = {"Failure": 100} if summary == "CaughtMutant" else "Success"
                if phase["process_status"] != expected_status or bool(failures) != (summary == "CaughtMutant"):
                    raise ValueError(f"Nextest test failures disagree with the report outcome. Inspect {path}.")
                if baseline:
                    for binary, test in tests:
                        baselines[binary.split("::", 1)[0]].add((binary, test))
                    continue
                mutant = item["scenario"]["Mutant"]
                package = mutant["package"]
                if tests.keys() != baselines[package]:
                    raise ValueError(f"{mutant['name']} did not run the same tests as its baseline. Inspect {path}.")
            elif summary == "CaughtMutant":
                mutant = item["scenario"]["Mutant"]
                package = mutant["package"]
                log = (part.parent / item["log_path"]).read_text(errors="replace").splitlines()
                failures = failed_tests(log, package, source)
            if summary == "CaughtMutant":
                catches.append((package, mutant["name"], sorted(failures), tests))
    require_exact_mutants(mutant_counts(json.loads(whole_list.read_text())), all_planned, "Whole run")
    if len(sources) != 1:
        raise ValueError("Expected one test execution mode across all part reports.")
    test_ids = {test for _, _, failures, timings in catches for test in (*failures, *timings)}
    for _, _, _, *evidence in timeouts:
        if evidence:
            details = evidence[0]
            test_ids.update(details.completed | details.suspects)
    tests = sorted(test_ids)
    index = {test: number for number, test in enumerate(tests)}
    package_tests = tests_by_package(tests)
    source = sources.pop()
    print(f"Failure sample: {FAILURE_SOURCES[source]}.", file=sys.stderr)
    for _, name, phase, *_ in sorted(timeouts):
        print(f"{name} timed out in {phase}. Excluded from catch counts.", file=sys.stderr)
    # Store the test names once, with one auditable row for each caught mutant.
    print(f'{{\n  "source": {json.dumps(source)},\n  "tests": [')
    print(",\n".join(f"    {json.dumps(test)}" for test in tests))
    print('  ],\n  "catches": [')
    entries = []
    for package, name, failures, timings in sorted(catches):
        entry = [package, name, [index[test] for test in failures]]
        if timings:
            entry.append([timings.get(test) for test in package_tests[package]])
        entries.append("    " + json.dumps(entry, separators=(",", ":") if timings else None))
    print(",\n".join(entries))
    if timeouts:
        print('  ],\n  "timeouts": [')
        entries = []
        for package, name, phase, *details in sorted(timeouts):
            entry = [package, name, phase]
            if details:
                evidence = details[0]
                entry.extend(sorted(index[test] for test in results) for results in (
                    evidence.completed, evidence.failures, evidence.suspects,
                ))
                entry.append([evidence.milliseconds.get(test) for test in package_tests[package]])
                entry.append(sorted(index[test] for test in evidence.slow_failures))
            entries.append(f"    {json.dumps(entry)}")
        print(",\n".join(entries))
    print("  ]\n}")


def read_durations(name, tests, vector):
    if len(vector) != len(tests):
        raise ValueError(f"Wrong number of test durations for {name}. Re-extract the part reports.")
    return {test: duration for test, duration in zip(tests, vector) if duration is not None}


def observations(failure_data, times):
    data = json.loads(failure_data.read_text())
    print(f"Failure sample: {FAILURE_SOURCES[data['source']]}.", file=sys.stderr)
    tests = [tuple(test) for test in data["tests"]]
    package_tests = tests_by_package(tests)
    observed = defaultdict(list)
    unmatched = Counter()
    for package, name, indices, *timings in data["catches"]:
        failures = {tests[index] for index in indices} & times.keys()
        if failures:
            durations = {}
            if timings:
                durations = read_durations(name, package_tests[package], timings[0])
            elif data["source"] == "nextest-all-tests":
                raise ValueError(f"Missing mutant test timings for {name}. Re-extract the part reports.")
            observed[package].append(CaughtTests(failures, durations))
        else:
            unmatched[package] += 1
    timeouts = defaultdict(dict)
    for package, name, phase, *details in data.get("timeouts", []):
        if len(details) == 5:
            completed, failures, suspects, durations, slow_failures = details
            timeouts[package][name] = TimeoutTests(
                {tests[index] for index in completed}, {tests[index] for index in failures},
                {tests[index] for index in suspects}, read_durations(name, package_tests[package], durations),
                {tests[index] for index in slow_failures},
            )
        elif phase == "Test" and data["source"] == "nextest-all-tests":
            raise ValueError(f"Missing timeout test evidence for {name}. Re-extract the part reports.")
    return observed, unmatched, timeouts


def greedy(catches, times, timeouts):
    coverage = defaultdict(set)
    for index, case in enumerate(catches):
        for test in case.failures:
            coverage[test].add(index)
    remaining = set(range(len(catches)))
    ranked = []
    pending = list(timeouts.values())
    suspects = {test for evidence in pending for test in evidence.suspects}
    candidates = set(coverage) | {test for evidence in pending for test in evidence.failures if test in times}
    candidates -= suspects
    for _ in range(MAX_PER_CRATE):
        eligible = {test for test in candidates if all(test in evidence.completed for evidence in pending)}
        if not eligible:
            break

        def rank(test):
            timeout_catches = sum(test in evidence.failures for evidence in pending)
            timeout_cost = sum(evidence.milliseconds.get(test, times[test]) for evidence in pending)
            caught = len(coverage[test] & remaining)
            cost = sum(catches[index].cost(test, times) for index in remaining)
            return (-catch_rate(timeout_catches, timeout_cost), -catch_rate(caught, cost), test)

        test = min(eligible, key=rank)
        additional = coverage[test] & remaining
        still_pending = [evidence for evidence in pending if test not in evidence.failures]
        if not additional and still_pending == pending:
            break
        ranked.append((test, len(additional), len(coverage[test])))
        remaining -= additional
        pending = still_pending
        candidates.remove(test)
    return ranked


def catch_rate(catches, cost):
    if not catches:
        return 0
    return catches / cost if cost else float("inf")


def unverified_timeouts(order, timeouts):
    unverified = []
    for name, evidence in timeouts.items():
        first = next((test for test in order if test in evidence.failures or test not in evidence.completed), None)
        if first not in evidence.failures:
            unverified.append(name)
    return unverified


def prefix_milliseconds(order, times, catches):
    total = 0
    for case in catches:
        for test in order:
            total += case.cost(test, times)
            if test in case.failures:
                break
    return total


def timeout_cost_cases(timeouts, times):
    cases = []
    for case in timeouts.values():
        failures = (case.failures | case.slow_failures) & times.keys()
        if failures:
            cases.append(CaughtTests(failures, case.milliseconds))
    return cases


class OrderSample:
    """Timing and ranking evidence shared by orders generated from one sample."""

    def __init__(self, failures, baseline):
        self.failures = failures
        self.measured = baseline_times(baseline)
        # A few milliseconds of process startup jitter should not rank fast tests.
        self.times = {test: max(TIMING_FLOOR_MS, duration) for test, duration in self.measured.items()}
        self.workspace_tests = tests_by_package(self.times)

    @cached_property
    def observations(self):
        return observations(self.failures, self.times)

    @cached_property
    def rankings(self):
        observed, _, timeouts = self.observations
        # Omissions filter the ranked tests after this step. Neither the
        # current priorities nor the requested omissions affect the ranking.
        return {
            package: greedy(observed.get(package, []), self.times, timeouts.get(package, {}))
            for package in sorted(self.workspace_tests.keys() | timeouts.keys())
        }


def generate(failures, baseline, current_priorities, save_timings=None, omit_tests=(), *, current_path=CONFIG):
    generate_from_sample(OrderSample(failures, baseline), current_priorities, save_timings, omit_tests,
                         current_path=current_path)


def generate_from_sample(sample, current_priorities, save_timings=None, omit_tests=(), *, current_path=CONFIG):
    measured = sample.measured
    requested_omissions = set(omit_tests)
    ranked_omissions = set()
    unmatched_omissions = requested_omissions - current_priorities.keys()
    # An explicitly removed test may still be named in the reference file.
    current_priorities = {test: priority for test, priority in current_priorities.items()
                          if test in measured or test not in requested_omissions}
    check_inventory(current_priorities, measured.keys(), current=current_path)
    times = sample.times
    observed, unmatched, timeouts = sample.observations
    unmatched = unmatched.copy()
    for group in timeouts.values():
        for name, evidence in group.items():
            for binary, test in sorted(evidence.suspects):
                print(f"Hang suspect for {name}: {binary} {test}. Kept at default priority.", file=sys.stderr)
    if save_timings is not None:
        rows = [f"{binary}\t{test}\t{duration}" for (binary, test), duration in sorted(measured.items())]
        save_timings.write_text("\n".join([TIMINGS_HEADER, *rows]) + "\n")
    print("| Test binary | Test | Priority | Baseline seconds |", file=sys.stderr)
    print("|---|---|---:|---:|", file=sys.stderr)
    summaries = []
    selected_priorities = {}
    for package, ranked in sample.rankings.items():
        default = sample.workspace_tests.get(package, [])
        catches = observed.get(package, [])
        crate_timeouts = timeouts.get(package, {})
        cost_cases = catches + timeout_cost_cases(crate_timeouts, times)
        ranked_omissions.update(test for test, _, _ in ranked if test in requested_omissions)
        priorities = {test: 100-index for index, (test, _, _) in enumerate(ranked) if test not in requested_omissions}
        order = sorted(default, key=lambda test: -priorities.get(test, 0))
        estimate = prefix_milliseconds(order, times, cost_cases)
        before = prefix_milliseconds(default, times, cost_cases)
        decision = "new priorities"
        if estimate >= before and not unverified_timeouts(default, crate_timeouts):
            priorities, order, estimate = {}, default, before
            decision = "default order"
        current_order = sorted(default, key=lambda test: -current_priorities.get(test, 0))
        current_cost = prefix_milliseconds(current_order, times, cost_cases)
        unverified = unverified_timeouts(order, crate_timeouts)
        selected = estimate
        if estimate >= current_cost:
            current_unverified = unverified_timeouts(current_order, crate_timeouts)
            if current_unverified and not unverified:
                print(f"{package}: skipped current order without a verified catch for: "
                      f"{', '.join(current_unverified)}.", file=sys.stderr)
            else:
                priorities = {test: current_priorities[test] for test in current_order if test in current_priorities}
                unverified = current_unverified
                selected = current_cost
                decision = "kept current priorities"
        suspects = {test for evidence in crate_timeouts.values() for test in evidence.suspects}
        if promoted_suspects := priorities.keys() & suspects:
            raise ValueError(f"Selected priorities promote hang suspects: {sorted(promoted_suspects)}.")
        if unverified:
            raise ValueError(f"No verified catch before a slow or unobserved test for: {', '.join(unverified)}.")
        for (binary, test), priority in sorted(priorities.items(), key=lambda item: (-item[1], item[0])):
            selected_priorities[binary, test] = priority
            print(f"| {binary} | `{test}` | {priority} | {measured[binary, test]/1000:.3f} |", file=sys.stderr)
        summaries.append(f"{package}: {len(catches)} mapped catches, {unmatched.pop(package, 0)} unmapped; "
                         f"modeled test seconds default {before/1000:.3f}, current {current_cost/1000:.3f}, "
                         f"candidate {estimate/1000:.3f}, selected {selected/1000:.3f} ({decision})")
    print(file=sys.stderr)
    for summary in summaries:
        print(summary, file=sys.stderr)
    for package, count in sorted(unmatched.items()):
        print(f"{package}: {count} unmapped catches", file=sys.stderr)
    if restored := selected_priorities.keys() & requested_omissions:
        steps = [f"Delete those overrides from {current_path} and rerun."]
        for binary, test in sorted(restored):
            action = "Keep" if (binary, test) in ranked_omissions else "Remove"
            steps.append(f"{action} --omit-test {binary} {test}.")
        raise ValueError(f"Selected order retains requested omissions: {sorted(restored)}. " + " ".join(steps))
    if unmatched := unmatched_omissions - ranked_omissions:
        flags = ", ".join(f"--omit-test {binary} {test}" for binary, test in sorted(unmatched))
        raise ValueError(f"No generated overrides for requested omissions: {sorted(unmatched)}. "
                         f"Remove {flags} and rerun with the same --current file ({current_path}).")
    print("# Generated with scripts/checks/mutation_order.py. Only test priorities may be set here.")
    for (binary, test), priority in selected_priorities.items():
        print(f"\n{OVERRIDE}\nfilter = 'binary_id(={binary}) & test(={test})'\npriority = {priority}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--reports", type=Path)
    parser.add_argument("--mutants", type=Path, help="Unsplit cargo-mutants list for the source run")
    parser.add_argument("--failures", type=Path, help="Reduced failure data from --reports and --mutants")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--current", type=Path, help="Priority file from the main revision this order replaces")
    parser.add_argument("--save-timings", type=Path)
    parser.add_argument("--omit-test", action="append", nargs=2, metavar=("BINARY", "TEST"), default=[],
                        help="omit a removed test's override while keeping the remaining priorities")
    args = parser.parse_args()
    try:
        if args.check and not any((args.reports, args.mutants, args.failures, args.baseline, args.save_timings,
                                   args.omit_test, args.current)):
            check_workspace()
        elif args.reports and args.mutants and not any((args.check, args.failures, args.baseline, args.save_timings,
                                                        args.omit_test, args.current)):
            extract_failures(args.reports, args.mutants)
        elif args.failures and args.baseline and args.current and not any((args.check, args.reports, args.mutants)):
            if not args.current.is_file():
                raise ValueError(f"Missing current priority file {args.current}.")
            generate(args.failures, args.baseline, read_priorities(args.current), args.save_timings,
                     map(tuple, args.omit_test), current_path=args.current)
        else:
            parser.error("use --check, --reports with --mutants, or --failures with --baseline and --current")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Could not check mutation test order: {error}\n")


if __name__ == "__main__":
    main()

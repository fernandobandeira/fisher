#!/usr/bin/env python3
"""Generate or check the exact-test priority overrides for mutation runs."""

import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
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


def check_inventory(priorities, tests):
    for binary, test in sorted(set(priorities) - tests):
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
    summaries = []
    for line in log:
        if match := NEXTEST_RESULT.fullmatch(line):
            result, _, binary, test = match.groups()
            if (binary, test) in tests:
                raise ValueError(f"Repeated nextest result for {binary} {test}. Inspect {path}.")
            tests[binary, test] = result
        elif line.startswith("     Summary ["):
            summaries.append(NEXTEST_SUMMARY.fullmatch(line))
    failures = {test for test, result in tests.items() if result not in {"PASS", "LEAK"}}
    passed = len(tests) - len(failures)
    if (len(summaries) != 1 or not summaries[0] or not tests
            or tuple(int(count or 0) for count in summaries[0].groups()) != (len(tests), passed, len(failures))):
        raise ValueError(f"Expected a complete nextest test summary and matching test results. Inspect {path}.")
    return tests.keys(), failures


def timeout_tests(log):
    completed, failures, suspects = set(), set(), set()
    for line in log:
        if match := NEXTEST_SLOW.fullmatch(line):
            suspects.add(match.groups())
        if match := NEXTEST_RESULT.fullmatch(line):
            result, seconds, binary, test = match.groups()
            key = (binary, test)
            if float(seconds) >= LONG_TEST_SECONDS or result in {"SIGTERM", "SIGKILL", "SIGINT"}:
                suspects.add(key)
                continue
            completed.add(key)
            if result not in {"PASS", "LEAK"}:
                failures.add(key)
    return TimeoutTests(completed - suspects, failures - suspects, suspects)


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
                continue
            phase = item["phase_results"][-1]
            if phase["phase"] == "Test":
                source = failure_source(phase, part)
                sources.add(source)
            else:
                source = None
            if not baseline and summary == "Timeout":
                mutant = item["scenario"]["Mutant"]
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
                if tests != baselines[package]:
                    raise ValueError(f"{mutant['name']} did not run the same tests as its baseline. Inspect {path}.")
            elif summary == "CaughtMutant":
                mutant = item["scenario"]["Mutant"]
                package = mutant["package"]
                log = (part.parent / item["log_path"]).read_text(errors="replace").splitlines()
                failures = failed_tests(log, package, source)
            if summary == "CaughtMutant":
                catches.append((package, mutant["name"], sorted(failures)))
    require_exact_mutants(mutant_counts(json.loads(whole_list.read_text())), all_planned, "Whole run")
    if len(sources) != 1:
        raise ValueError("Expected one test execution mode across all part reports.")
    test_ids = {test for _, _, failures in catches for test in failures}
    for _, _, _, *evidence in timeouts:
        if evidence:
            details = evidence[0]
            test_ids.update(details.completed | details.suspects)
    tests = sorted(test_ids)
    index = {test: number for number, test in enumerate(tests)}
    source = sources.pop()
    print(f"Failure sample: {FAILURE_SOURCES[source]}.", file=sys.stderr)
    for _, name, phase, *_ in sorted(timeouts):
        print(f"{name} timed out in {phase}. Excluded from catch counts.", file=sys.stderr)
    # Store the test names once, with one auditable row for each caught mutant.
    print(f'{{\n  "source": {json.dumps(source)},\n  "tests": [')
    print(",\n".join(f"    {json.dumps(test)}" for test in tests))
    print('  ],\n  "catches": [')
    print(",\n".join(
        f"    {json.dumps((package, name, [index[test] for test in failures]))}"
        for package, name, failures in sorted(catches)
    ))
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
            entries.append(f"    {json.dumps(entry)}")
        print(",\n".join(entries))
    print("  ]\n}")


def observations(failure_data, times):
    data = json.loads(failure_data.read_text())
    print(f"Failure sample: {FAILURE_SOURCES[data['source']]}.", file=sys.stderr)
    tests = [tuple(test) for test in data["tests"]]
    observed = defaultdict(list)
    unmatched = Counter()
    for package, _, indices in data["catches"]:
        failures = {tests[index] for index in indices} & times.keys()
        if failures:
            observed[package].append(failures)
        else:
            unmatched[package] += 1
    timeouts = defaultdict(dict)
    for package, name, phase, *details in data.get("timeouts", []):
        if details:
            timeouts[package][name] = TimeoutTests(*({tests[index] for index in indices} for indices in details))
        elif phase == "Test" and data["source"] == "nextest-all-tests":
            raise ValueError(f"Missing timeout test evidence for {name}. Re-extract the part reports.")
    return observed, unmatched, timeouts


def greedy(catches, times, timeouts):
    coverage = defaultdict(set)
    for index, failures in enumerate(catches):
        for test in failures:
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
            return (-timeout_catches, -len(coverage[test] & remaining) / times[test], test)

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


def unverified_timeouts(order, timeouts):
    unverified = []
    for name, evidence in timeouts.items():
        first = next((test for test in order if test in evidence.failures or test not in evidence.completed), None)
        if first not in evidence.failures:
            unverified.append(name)
    return unverified


def prefix_seconds(order, times, catches):
    elapsed = 0
    prefix = {}
    for test in order:
        elapsed += times[test]
        prefix[test] = elapsed
    return sum(min(prefix[test] for test in failures) for failures in catches)


def generate(failures, baseline, save_timings=None, omit_tests=()):
    measured = baseline_times(baseline)
    # A few milliseconds of process startup jitter should not rank fast tests.
    times = {test: max(TIMING_FLOOR_MS, duration) for test, duration in measured.items()}
    observed, unmatched, timeouts = observations(failures, times)
    for group in timeouts.values():
        for name, evidence in group.items():
            for binary, test in sorted(evidence.suspects):
                print(f"Hang suspect for {name}: {binary} {test}. Kept at default priority.", file=sys.stderr)
    omitted = set(omit_tests)
    if omitted:
        print("Rankings and modeled times use the full sample before omitting overrides.", file=sys.stderr)
    if save_timings is not None:
        rows = [f"{binary}\t{test}\t{duration}" for (binary, test), duration in sorted(measured.items())]
        save_timings.write_text("\n".join([TIMINGS_HEADER, *rows]) + "\n")
    print("# Generated with scripts/mutation_order.py. Only test priorities may be set here.")
    print("| Test binary | Test | Additional mutants | Total mutants | Baseline seconds | Cost seconds |", file=sys.stderr)
    print("|---|---|---:|---:|---:|---:|", file=sys.stderr)
    summaries = []
    for package in sorted(observed.keys() | timeouts.keys()):
        catches = observed.get(package, [])
        crate_timeouts = timeouts.get(package, {})
        ranked = greedy(catches, times, crate_timeouts)
        promoted = [test for test, _, _ in ranked if test not in omitted]
        default = sorted(test for test in times if test[0].split("::", 1)[0] == package)
        order = promoted + [t for t in default if t not in promoted]
        estimate = prefix_seconds(order, times, catches)
        before = prefix_seconds(default, times, catches)
        if estimate >= before and not unverified_timeouts(default, crate_timeouts):
            ranked = []
            order = default
        if unverified := unverified_timeouts(order, crate_timeouts):
            raise ValueError(f"No verified catch before a slow or unobserved test for: {', '.join(unverified)}.")
        for index, ((binary, test), additional, total) in enumerate(ranked):
            if (binary, test) in omitted:
                omitted.remove((binary, test))
                print(f"Omitting override for {binary} {test}.", file=sys.stderr)
            else:
                print(f"\n{OVERRIDE}\nfilter = 'binary_id(={binary}) & test(={test})'\npriority = {100-index}")
            print(f"| {binary} | `{test}` | {additional} | {total} | "
                  f"{measured[binary, test]/1000:.3f} | {times[binary, test]/1000:.3f} |", file=sys.stderr)
        decision = "retained" if ranked else "omitted, no modeled gain"
        summaries.append(f"{package}: {len(catches)} mapped catches, {unmatched.pop(package, 0)} unmapped; "
                         f"modeled test seconds {before/1000:.3f} -> {estimate/1000:.3f} ({decision})")
    print(file=sys.stderr)
    for summary in summaries:
        print(summary, file=sys.stderr)
    for package, count in sorted(unmatched.items()):
        print(f"{package}: {count} unmapped catches", file=sys.stderr)
    if omitted:
        raise ValueError(f"No generated overrides for requested omissions: {sorted(omitted)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--reports", type=Path)
    parser.add_argument("--mutants", type=Path, help="Unsplit cargo-mutants list for the source run")
    parser.add_argument("--failures", type=Path, help="Reduced failure data from --reports and --mutants")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--save-timings", type=Path)
    parser.add_argument("--omit-test", action="append", nargs=2, metavar=("BINARY", "TEST"), default=[],
                        help="omit a removed test's override while keeping the remaining priorities")
    args = parser.parse_args()
    try:
        if args.check and not any((args.reports, args.mutants, args.failures, args.baseline, args.save_timings,
                                   args.omit_test)):
            check_workspace()
        elif args.reports and args.mutants and not any((args.check, args.failures, args.baseline, args.save_timings,
                                                        args.omit_test)):
            extract_failures(args.reports, args.mutants)
        elif args.failures and args.baseline and not any((args.check, args.reports, args.mutants)):
            generate(args.failures, args.baseline, args.save_timings, map(tuple, args.omit_test))
        else:
            parser.error("use --check, --reports with --mutants, or --failures with --baseline")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Could not check mutation test order: {error}\n")


if __name__ == "__main__":
    main()

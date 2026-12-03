#!/usr/bin/env python3
"""Generate or check the exact-test priority overrides for mutation runs."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
CONFIG = Path(".config/nextest.toml")
OVERRIDE = "[[profile.default.overrides]]"
BINARY = r"[\w-]+(?:::[\w/-]+)?"
TEST = r"[\w]+(?:::[\w]+)*"
SELECTOR = re.compile(r"filter = 'binary_id\(=(" + BINARY + r")\) & test\(=(" + TEST + r")\)'", re.ASCII)
PASS = re.compile(r"^\s+PASS \[\s*(\d+\.\d+)s\] \(\s*\d+/\d+\) (\S+) (\S+)$")
FAILED = re.compile(r"^test (\S+) \.\.\. FAILED$")
RERUN = re.compile(r"^error: test failed, to rerun pass `-p ([\w-]+)(?:@[^ ]+)? --(lib|test|bin)(?: ([\w-]+))?`$")
MAX_PER_CRATE = 8


def read_priorities(path):
    if not path.exists() and not path.is_symlink():
        return {}
    # Accept only the rendered subset of TOML. This also lets scripts/check
    # validate the file on Python 3.9, without a separate parser dependency.
    if path.is_symlink() or path.parent.is_symlink():
        raise ValueError(f"Use a regular workspace file for {path}.")
    lines = [line.strip() for line in path.read_text().split("\n")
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
    for line in path.read_text().splitlines():
        if match := PASS.fullmatch(line):
            duration, binary, test = match.groups()
            key = (binary, test)
            if key in times:
                raise ValueError(f"Duplicate test in {path}: {binary} {test}.")
            # The reporter rounds to milliseconds. Treat a displayed zero as one millisecond.
            times[key] = max(0.001, float(duration))
        if match := re.match(r"^     Summary \[[^\]]+\] (\d+) tests? run: (\d+) passed\b", line):
            totals.append(tuple(map(int, match.groups())))
    if not times or totals != [(len(times), len(times))]:
        raise ValueError(f"{path} must contain one complete nextest baseline with --status-level=pass.")
    return times


def failed_tests(log, package):
    # libtest/Cargo reports the failing binary through the rerun hint. Cargo
    # stops after that binary, so there is one failing binary per scenario.
    hints = [match.groups() for line in log if (match := RERUN.fullmatch(line))]
    if len(hints) == 1 and hints[0][0] == package:
        binary = binary_id(*hints[0])
        return {(binary, match[1]) for line in log if (match := FAILED.fullmatch(line))}
    # Nextest reports the failing binary ID and test on the status line.
    return {(match[1], match[2]) for line in log
            if (match := re.match(r"^\s+(?:FAIL|SIG[A-Z0-9]+) \[[^\]]+\] \(\s*\d+/\d+\) (\S+) (\S+)$", line))
            and match[1].split("::", 1)[0] == package}


def observations(directory, times):
    parts = sorted(directory.glob("mutation-part-*/outcomes.json"))
    if not parts:
        raise ValueError(f"No mutation-part reports in {directory}.")
    observed = defaultdict(list)
    unmatched = Counter()
    seen = set()
    for part in parts:
        report = json.loads(part.read_text())
        if not report["end_time"]:
            raise ValueError(f"Incomplete report: {part}.")
        for item in report["outcomes"]:
            if item["summary"] != "CaughtMutant":
                continue
            mutant = item["scenario"]["Mutant"]
            identity = json.dumps(mutant, sort_keys=True)
            if identity in seen:
                raise ValueError(f"Duplicate mutant in the reports: {mutant['name']}.")
            seen.add(identity)
            package = mutant["package"]
            log = (part.parent / item["log_path"]).read_text(errors="replace").splitlines()
            failures = failed_tests(log, package) & times.keys()
            if failures:
                observed[package].append(failures)
            else:
                unmatched[package] += 1
    return observed, unmatched


def greedy(catches, times):
    coverage = defaultdict(set)
    for index, failures in enumerate(catches):
        for test in failures:
            coverage[test].add(index)
    remaining = set(range(len(catches)))
    ranked = []
    for _ in range(MAX_PER_CRATE):
        if not remaining:
            break
        test = min(coverage, key=lambda test: (-len(coverage[test] & remaining) / times[test], test))
        additional = coverage[test] & remaining
        if not additional:
            break
        ranked.append((test, len(additional), len(coverage[test])))
        remaining -= additional
    return ranked


def prefix_seconds(order, times, catches):
    elapsed = 0
    prefix = {}
    for test in order:
        elapsed += times[test]
        prefix[test] = elapsed
    return sum(min(prefix[test] for test in failures) for failures in catches)


def generate(reports, baseline):
    times = baseline_times(baseline)
    observed, unmatched = observations(reports, times)
    print("# Generated with scripts/mutation_order.py. Only test priorities may be set here.")
    print("| Test binary | Test | Additional mutants | Total mutants | Seconds |", file=sys.stderr)
    print("|---|---|---:|---:|---:|", file=sys.stderr)
    summaries = []
    for package, catches in sorted(observed.items()):
        ranked = greedy(catches, times)
        promoted = [test for test, _, _ in ranked]
        default = sorted(test for test in times if test[0].split("::", 1)[0] == package)
        for index, ((binary, test), additional, total) in enumerate(ranked):
            print(f"\n{OVERRIDE}\nfilter = 'binary_id(={binary}) & test(={test})'\npriority = {100-index}")
            print(f"| {binary} | `{test}` | {additional} | {total} | {times[binary, test]:.3f} |", file=sys.stderr)
        estimate = prefix_seconds(promoted + [t for t in default if t not in promoted], times, catches)
        before = prefix_seconds(default, times, catches)
        summaries.append(f"{package}: {len(catches)} mapped catches, {unmatched.pop(package, 0)} unmapped; "
                         f"modeled test seconds {before:.1f} -> {estimate:.1f}")
    print(file=sys.stderr)
    for summary in summaries:
        print(summary, file=sys.stderr)
    for package, count in sorted(unmatched.items()):
        print(f"{package}: {count} unmapped catches", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--reports", type=Path)
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    try:
        if args.check and args.reports is None and args.baseline is None:
            check_workspace()
        elif not args.check and args.reports is not None and args.baseline is not None:
            generate(args.reports, args.baseline)
        else:
            parser.error("use --check or supply --reports and --baseline")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Could not check mutation test order: {error}\n")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Replay and compare bounded search test priorities outside the Check workflow."""

import argparse
from collections import Counter
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import mutation_order as order

ROOT = order.ROOT
PARTS = order.HOSTED_PARTS
ARMS = {"baseline": 0, "eight": 8, "forty-eight": 48}
FOLDS = 5
WITNESS = "replace * with / in TranspositionTable::cluster_start"
OVERFLOW_WITNESS = (
    "search",
    "tests::transposition_table::table_size::a_table_of_n_mib_reserves_its_whole_clusters",
)
ORIGINAL_FORTY_EIGHT = "original forty-eight"
RESULT = re.compile(r"^\s+(PASS|LEAK|FAIL|SIG[A-Z0-9]+) \[\s*(\d+\.\d+)s\] "
                    r"\(\s*(\d+)/(\d+)\) (\S+) (\S+)$")


def json_from(path):
    return json.loads(path.read_text())


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True)


def search_test(test):
    return test[0].split("::", 1)[0] == "search"


def source_line(name):
    match = re.match(r"^(crates/search/[^:]+):(\d+):\d+: ", name)
    if not match:
        raise ValueError(f"Expected a search mutant coordinate: {name}")
    return match[1], int(match[2])


def fold_of(name):
    file, line = source_line(name)
    digest = sha256(f"{file}:{line}".encode()).digest()
    return int.from_bytes(digest, "big") % FOLDS


def test_order(tests, priorities):
    return sorted(tests, key=lambda test: (-priorities.get(test, 0), test))


def rank(cases, times, budget):
    pending = list(cases)
    ranked = []
    for _ in range(budget):
        counts = Counter(test for case in pending for test in case.failures)
        if not counts:
            break
        scores = {}
        for test, catches in counts.items():
            cost = sum(case.cost(test, times) for case in pending)
            scores[test] = (cost != 0, -Fraction(catches, cost or 1), test)
        chosen = min(counts, key=scores.__getitem__)
        ranked.append(chosen)
        pending = [case for case in pending if chosen not in case.failures]
    return ranked


def promote(existing, ranked):
    priorities = {test: priority for test, priority in existing.items() if not search_test(test)}
    priorities.update({test: 100 - i for i, test in enumerate(ranked)})
    return priorities


def modeled_time(priorities, times, cases):
    return order.prefix_milliseconds(test_order(times, priorities), times, cases)


def choose(cases, times, existing, budget):
    return keep_training_win(existing, rank(cases, times, budget), times, cases)


def keep_training_win(existing, ranked, times, cases):
    candidate = promote(existing, ranked)
    if modeled_time(candidate, times, cases) < modeled_time(existing, times, cases):
        return candidate
    return existing


def constrain_forty_eight(ranked, times):
    if OVERFLOW_WITNESS not in times:
        raise ValueError("The mapped timing sample is missing the overflow witness.")
    constrained = [OVERFLOW_WITNESS, *(test for test in ranked if test != OVERFLOW_WITNESS)]
    return constrained[:ARMS["forty-eight"]]


def training_orders(existing, times, cases):
    ranked = rank(cases, times, ARMS["forty-eight"])
    constrained = constrain_forty_eight(ranked, times)
    return {
        "baseline": existing,
        "eight": choose(cases, times, existing, ARMS["eight"]),
        ORIGINAL_FORTY_EIGHT: keep_training_win(existing, ranked, times, cases),
        "forty-eight": keep_training_win(existing, constrained, times, cases),
    }


def read_sample(failures, timings, inventory=None):
    data = json_from(failures)
    if data["source"] != "nextest-all-tests" or any(row[0] == "search" for row in data.get("timeouts", [])):
        raise ValueError("Replay requires a complete nextest sample with no search timeouts.")
    tests = [tuple(test) for test in data["tests"]]
    search = [test for test in tests if search_test(test)]
    available = set(search) if inventory is None else set(inventory)
    measured = order.baseline_times(timings)
    times = {test: max(order.TIMING_FLOOR_MS, measured[test]) for test in search if test in available}
    cases = []
    censored = 0
    for package, name, indices, vector in data["catches"]:
        if package != "search":
            continue
        durations = order.read_durations(name, search, vector)
        failures = {tests[i] for i in indices}
        if set(durations) != set(search) or not failures or failures - durations.keys():
            raise ValueError(f"Incomplete search test results for {name}.")
        matched = failures & times.keys()
        if matched:
            cases.append((name, order.CaughtTests(matched, durations)))
        else:
            censored += 1
    if not cases or (inventory is None and censored):
        raise ValueError("No complete search catches for replay.")
    return times, cases, censored


def report_model(existing, times, cases):
    print(f"{len(cases)} complete catches across {len({source_line(name) for name, _ in cases})} source lines")
    print("Fold  Catches     Baseline(s)        Eight(s)  Original 48(s)  Constrained 48(s)")
    totals = Counter()
    for fold in range(FOLDS):
        training = [case for name, case in cases if fold_of(name) != fold]
        held_out = [case for name, case in cases if fold_of(name) == fold]
        orders = training_orders(existing, times, training)
        costs = {arm: modeled_time(priorities, times, held_out) for arm, priorities in orders.items()}
        totals.update(costs)
        fallback = "  (constrained 48 fell back in training)" if orders["forty-eight"] == existing else ""
        print(f"{fold:>4}  {len(held_out):>7}   " + "  ".join(f"{cost/1000:>14,.3f}" for cost in costs.values())
              + fallback)
    print(" All            " + "  ".join(f"{cost/1000:>14,.3f}" for cost in totals.values()))
    training = [case for _, case in cases]
    orders = training_orders(existing, times, training)
    costs = [modeled_time(priorities, times, training) for priorities in orders.values()]
    print("Full training   " + "  ".join(f"{cost/1000:>14,.3f}" for cost in costs))
    return orders


def require_same_inventory(expected, actual):
    if not expected or Counter(actual) != Counter(expected) or len(set(actual)) != len(actual):
        raise ValueError("Report test inventory differs from the complete search test list.")


def require_equal_verdicts(baseline, candidate):
    changed = sorted(key for key in baseline.keys() | candidate.keys() if baseline.get(key) != candidate.get(key))
    if changed:
        first = [f"{json.loads(key)['name']}: {baseline.get(key)} vs {candidate.get(key)}" for key in changed[:3]]
        raise ValueError(f"{len(changed)} mutant verdicts differ. " + "; ".join(first))


def listed_tests():
    raw = command("cargo", "nextest", "list", "--package", "search", "--locked", "--tests",
                  "--cargo-profile", "mutation", "--ignore-default-filter", "--user-config-file=none",
                  "--message-format", "json")
    return sorted(
        (binary, test) for binary, suite in json.loads(raw)["rust-suites"].items()
        for test, info in suite["testcases"].items() if not info["ignored"]
    )


def render(priorities):
    return "# Search mutation priority experiment\n" + "".join(
        f"\n{order.OVERRIDE}\nfilter = 'binary_id(={binary}) & test(={test})'\npriority = {priority}\n"
        for (binary, test), priority in sorted(priorities.items())
    )


def revision():
    return command("git", "rev-parse", "HEAD").strip()


def prepare(destination, inventory):
    if set(inventory) != set(filter(search_test, inventory)):
        raise ValueError("The inventory may include only search tests.")
    require_same_inventory(inventory, inventory)
    config = ROOT / order.CONFIG
    existing = order.read_priorities(config)
    order.check_inventory({test: priority for test, priority in existing.items() if search_test(test)}, set(inventory))
    times, cases, censored = read_sample(ROOT / ".config/nextest-failures.json",
                                         ROOT / ".config/nextest-timings.tsv", inventory)
    print(f"{len(inventory)} current tests, {len(times)} timed in the sample, {censored} catches without a current test")
    orders = report_model(existing, times, cases)
    if orders["eight"] != existing:
        raise ValueError("Training selected a different eight-slot repeat. Requalify before preparing a trial.")
    if orders["forty-eight"] == existing:
        raise ValueError("The constrained 48-slot order did not win in full training.")
    destination.mkdir(parents=True, exist_ok=False)
    (destination / "inventory.json").write_text(json.dumps(inventory, indent=2) + "\n")
    reference = config.read_bytes()
    for arm, priorities in orders.items():
        content = reference if priorities == existing else render(priorities).encode()
        (destination / f"{arm.replace(' ', '-')}.toml").write_bytes(content)
    (destination / "revision").write_text(revision() + "\n")


def load_guard():
    loader = SourceFileLoader("experiment_guard", str(ROOT / "scripts/check-mutants"))
    spec = spec_from_loader(loader.name, loader)
    guard = module_from_spec(spec)
    loader.exec_module(guard)
    return guard


def run_part(prepared, arm, part, destination):
    require_revision(prepared)
    config = ROOT / order.CONFIG
    original = (prepared / "baseline.toml").read_bytes()
    if config.read_bytes() != original:
        raise ValueError("The checkout and preparation have different baseline priorities.")
    selected = prepared / f"{arm}.toml"
    reference = order.read_priorities(config)
    candidate = order.read_priorities(selected)
    if {test: priority for test, priority in reference.items() if not search_test(test)} != {
            test: priority for test, priority in candidate.items() if not search_test(test)}:
        raise ValueError("The experiment may only change search priorities.")
    inventory = [tuple(test) for test in json_from(prepared / "inventory.json")]
    order.check_inventory({test: priority for test, priority in candidate.items() if search_test(test)}, set(inventory))
    image = os.environ["ImageVersion"]
    destination.mkdir(parents=True, exist_ok=False)
    report = destination / "mutants.out"
    try:
        config.write_bytes(selected.read_bytes())
        subprocess.run([str(ROOT / "scripts/check-mutants"), "--jobs", "4", "--scope", "search",
                        "--shard", f"{part}/{PARTS}", "--output", str(destination.resolve())],
                       cwd=ROOT, check=True)
    finally:
        config.write_bytes(original)
        kill_log = destination / "memory-kills.log"
        if kill_log.exists():
            report.mkdir(exist_ok=True)
            (report / kill_log.name).write_bytes(kill_log.read_bytes())
    (report / "experiment.json").write_text(json.dumps({
        "revision": revision(), "arm": arm, "part": part, "parts": PARTS,
        "priorities": sha256(selected.read_bytes()).hexdigest(),
        "runner_image": image,
    }) + "\n")


def require_revision(prepared):
    if (prepared / "revision").read_text().strip() != revision():
        raise ValueError("The preparations and current checkout must have the same revision.")


def recorded_tests(path, item):
    lines = (path / item["log_path"]).read_text(errors="replace").splitlines()
    return [match.groups() for line in lines if (match := RESULT.fullmatch(line))]


def check_test_sequence(expected, results, *, caught):
    tests = [(binary, test) for _, _, _, _, binary, test in results]
    positions = [(int(index), int(total)) for _, _, index, total, _, _ in results]
    if not caught:
        require_same_inventory(expected, tests)
    if tests != expected[:len(tests)] or positions != [(index, len(expected)) for index in range(1, len(tests) + 1)]:
        raise ValueError("Reported tests do not follow the requested complete search order.")
    failures = [index for index, result in enumerate(results) if result[0] not in {"PASS", "LEAK"}]
    if failures != ([len(tests) - 1] if caught else []):
        raise ValueError("Expected one final test failure for a caught mutant and no other failures.")


def verdict_key(mutant):
    return json.dumps(mutant, sort_keys=True)


def report_time(value):
    whole, _, fraction = value.removesuffix("Z").partition(".")
    return datetime.fromisoformat(f"{whole}.{fraction[:6]:0<6}+00:00")


def summarize_arm(guard, directory, prepared, arm, expected_mutants):
    config = prepared / f"{arm}.toml"
    priorities = order.read_priorities(config)
    inventory = [tuple(test) for test in json_from(prepared / "inventory.json")]
    tests = test_order(inventory, priorities)
    mutant_results = guard.merge_parts(directory, PARTS, expected_mutants, ("search",))
    verdicts = {verdict_key(mutant): verdict for mutant, verdict in mutant_results}
    seconds = Counter()
    wall = []
    images = []
    assignments = []
    witness = []
    head = revision()
    priorities_digest = sha256(config.read_bytes()).hexdigest()
    for part in range(PARTS):
        path = directory / f"mutation-part-{part}"
        manifest = json_from(path / "experiment.json")
        image = manifest.pop("runner_image")
        if not image or manifest != {"revision": head, "arm": arm, "part": part, "parts": PARTS,
                                     "priorities": priorities_digest}:
            raise ValueError(f"Wrong experiment revision, arm, part or priorities in {path}.")
        images.append(image)
        assignments.append({verdict_key(mutant) for mutant in json_from(path / "mutants.json")})
        if (path / guard.KILL_LOG).stat().st_size:
            raise ValueError(f"The watchdog recorded a kill in {path / guard.KILL_LOG}.")
        report = json_from(path / "outcomes.json")
        wall.append((report_time(report["end_time"]) - report_time(report["start_time"])).total_seconds())
        for item in report["outcomes"]:
            if item["summary"] == "Timeout":
                raise ValueError(f"Mutant timed out in {path / item['log_path']}.")
            if item["scenario"] == "Baseline":
                check_test_sequence(tests, recorded_tests(path, item), caught=False)
                continue
            for phase in item["phase_results"]:
                seconds[phase["phase"]] += phase["duration"]
            if item["summary"] in {"CaughtMutant", "MissedMutant"}:
                records = recorded_tests(path, item)
                check_test_sequence(tests, records, caught=item["summary"] == "CaughtMutant")
                if WITNESS in item["scenario"]["Mutant"]["name"]:
                    witness.append((part, records[-1][2], records[-1][3], records[-1][-1],
                                    item["phase_results"][-1]["duration"]))
    print(f"{arm}: {len(verdicts)} verdicts, {seconds['Test']:.3f}s test, "
          f"{seconds['Build']:.3f}s build, {max(wall):.3f}s slowest cargo-mutants part")
    for part, ordinal, total, name, elapsed in witness:
        print(f"{arm}: cluster_start witness on part {part}, {ordinal}/{total} {name}, {elapsed:.3f}s test phase")
    return verdicts, images, assignments


def compare(prepared, baseline_reports, candidate_reports, candidate):
    require_revision(prepared)
    guard = load_guard()
    guard.check_version()
    expected = json.loads(command(*guard.mutation_command(4, ("search",)), "--list", "--json"))
    if not expected:
        raise ValueError("The unsplit search mutant list is empty.")
    baseline, baseline_images, baseline_parts = summarize_arm(guard, baseline_reports, prepared, "baseline", expected)
    changed, candidate_images, candidate_parts = summarize_arm(guard, candidate_reports, prepared, candidate, expected)
    require_equal_verdicts(baseline, changed)
    if baseline_parts != candidate_parts:
        raise ValueError("The same mutants must be assigned to each paired part.")
    if baseline_images != candidate_images:
        raise ValueError("Runner images differ between paired parts. Repeat the timing comparison.")
    print(f"Exact verdict equality for {len(baseline)} search mutants.")


def explain_witness(prepared, statuses):
    sample = json_from(ROOT / ".config/nextest-failures.json")
    names = [tuple(test) for test in sample["tests"]]
    (archived,) = [{names[index] for index in row[2]} for row in sample["catches"] if WITNESS in row[1]]
    inventory = [tuple(test) for test in json_from(prepared / "inventory.json")]
    for arm in ARMS:
        priorities = order.read_priorities(prepared / f"{arm}.toml")
        planned = list(enumerate(test_order(inventory, priorities), start=1))
        (current, known), = [(index, test) for index, test in planned if statuses.get(test) == "FAIL"]
        print(f"{arm}: current witnessed failure is priority position {current} ({known[1]})", file=sys.stderr)
        for index, test in planned[:current - 1]:
            if test in archived:
                observed = statuses.get(test, "unobserved")
                print(f"{arm}: historical failure at position {index}, {observed} in current report ({test[1]})",
                      file=sys.stderr)


def recent(directory, prepared):
    inventory = []
    witnesses = []
    for part in range(PARTS):
        path = directory / f"mutation-part-{part}"
        report = json_from(path / "outcomes.json")
        if not report["end_time"]:
            raise ValueError(f"Incomplete report in {path}.")
        (baseline,) = [item for item in report["outcomes"] if item["scenario"] == "Baseline"
                       and item["summary"] == "Success"]
        current = [(binary, test) for _, _, _, _, binary, test in recorded_tests(path, baseline)
                   if search_test((binary, test))]
        require_same_inventory(inventory or current, current)
        inventory = current
        witnesses.extend((path, item) for item in report["outcomes"] if item["scenario"] != "Baseline"
                         and WITNESS in item["scenario"]["Mutant"]["name"])
    ((path, item),) = witnesses
    records = recorded_tests(path, item)
    (failure,) = [record for record in records if record[0] == "FAIL" and item["summary"] == "CaughtMutant"]
    _, duration, index, total, _, test = failure
    print(f"{path.name}: {index}/{total}, {duration}s {test}, "
          f"{item['phase_results'][-1]['duration']:.3f}s test phase", file=sys.stderr)
    if prepared:
        require_same_inventory(inventory, [tuple(test) for test in json_from(prepared / "inventory.json")])
        explain_witness(prepared, {(binary, name): status for status, _, _, _, binary, name in records})
    print(json.dumps(sorted(inventory)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    replay = modes.add_parser("replay")
    replay.add_argument("historical_priorities", type=Path)
    prep = modes.add_parser("prepare")
    prep.add_argument("destination", type=Path)
    prep.add_argument("--inventory", type=Path, help="Use recorded inventory for offline modeling")
    part = modes.add_parser("part")
    part.add_argument("prepared", type=Path)
    part.add_argument("arm", choices=ARMS)
    part.add_argument("part", type=int, choices=range(PARTS))
    part.add_argument("output", type=Path)
    check = modes.add_parser("compare")
    check.add_argument("prepared", type=Path)
    check.add_argument("baseline", type=Path)
    check.add_argument("candidate", type=Path)
    check.add_argument("arm", choices=("eight", "forty-eight"))
    witness = modes.add_parser("recent")
    witness.add_argument("reports", type=Path)
    witness.add_argument("--prepared", type=Path, help="Report candidate positions for the recorded witness")
    args = parser.parse_args()
    try:
        if args.mode == "replay":
            times, cases, _ = read_sample(ROOT / ".config/nextest-failures.json", ROOT / ".config/nextest-timings.tsv")
            report_model(order.read_priorities(args.historical_priorities), times, cases)
        elif args.mode == "prepare":
            inventory = listed_tests() if args.inventory is None else [tuple(test) for test in json_from(args.inventory)]
            prepare(args.destination, inventory)
        elif args.mode == "part":
            run_part(args.prepared, args.arm, args.part, args.output)
        elif args.mode == "compare":
            compare(args.prepared, args.baseline, args.candidate, args.arm)
        else:
            recent(args.reports, args.prepared)
    except (KeyError, OSError, subprocess.CalledProcessError, ValueError) as error:
        print(f"Search priority experiment: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

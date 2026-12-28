#!/usr/bin/env python3
"""Reconcile activated test names and run steps following the expected test failure."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from activate import BUNDLE, cells, exported, regular, require


def tests(path):
    suites = json.loads(regular(path))["rust-suites"]
    return {
        (suite, name, test["ignored"])
        for suite, value in suites.items()
        for name, test in value["testcases"].items()
    }


def inventory(bundle, before, after):
    old = tests(before)
    new = tests(after)
    added = {
        (row["binary"], row["test"], row["ignored"] == "yes")
        for row in cells(regular(bundle / "test-names.tsv"))
    }
    require(old and new and added, "empty test inventory")
    require(not old - new, f"tests lost or ignore status changed: {sorted(old - new)}")
    require(new - old == added, f"unexpected test inventory: {sorted((new - old) ^ added)}")
    print(f"Preserved {len(old)} tests including {sum(x[2] for x in old)} ignored. "
          f"Added {len(added)} tests, none ignored.")


def failures(bundle, log):
    predicted = list(cells(regular(bundle / "predicted-failures.tsv")))
    expected = {row["test"] for row in predicted}
    content = regular(log).decode()
    observed = set(re.findall(r"^test (\S+) \.\.\. FAILED$", content, re.MULTILINE))
    require(observed == expected, f"unreconciled tests: {sorted(observed ^ expected)}")
    require(not re.search(r"^error(?:\[|: (?!test failed|\d+ targets? failed))", content, re.MULTILINE),
            "compilation or execution did not finish")
    for row in predicted:
        section = content.split(f"---- {row['test']} stdout ----\n", 1)[1].split("\n---- ", 1)[0]
        require(row["assertion"] in section, f"the named check failed for another reason: {row['test']}")
    print(f"All {len(observed)} named failures reached the predicted assertions")


def replay_sites(bundle):
    values = bundle.parents[2] / "expectations/iteration-20/futility-pruning"
    sys.path.insert(0, str(values))
    import coverage as landed

    obligations = [entry for entry in landed.table("coverage.tsv").values()
                   if entry["item"] in {f"P{i}" for i in range(1, 7)} | {"R1"}]
    require(len(obligations) == 19, "missing historical fault procedures")
    for entry in obligations:
        table, old = landed.selected(entry["reads"])
        source, current = landed.shown_by(entry, table, old)
        require(len(old) == int(entry["rows"]) and len(current) == int(entry["rows-now"]),
                f"wrong procedure selection: {entry['item']} {entry['obligation']}")
        require(old and current, f"empty procedure selection: {entry['item']} {entry['obligation']}")
        print(f"{entry['item']} {entry['obligation']}: {source}")
        for index in current:
            evidence = landed.table(source)[index]
            if source == "refusals.tsv":
                print("\t", *(evidence[key] for key in
                      ("row", "play", "charged", "position", "move", "ply", "remaining", "place")))
            elif source == "iteration-19/delivery.tsv":
                changed = {item["field"]: item["successor"]
                           for item in landed.table("successors.tsv").values()
                           if item["file"] == source and int(item["line"]) == index}
                print("\t", evidence["name"], changed["go"])
            else:
                print("\t", " ".join(evidence[name] for name in landed.KEYS.get(source, tuple(evidence)[:1])))


def checked(root, *command):
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=root, check=True)


def after_tests(root):
    exported(root)
    checked(root, "scripts/checks/mutation_order.py", "--check")
    script = regular(root / "scripts/check").decode()
    names = script.split("reference_past_the_horizon_tests='", 1)[1].split("'", 1)[0].splitlines()
    require(len(names) == len(set(names)) == 14, "14 distinct release reference comparisons")
    command = ("cargo", "test", "--locked", "--release", "-p", "search", "--lib", "--", "--exact", "--ignored")
    print("+", " ".join((*command, *names)), flush=True)
    result = subprocess.run([*command, *names], cwd=root, check=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    print(result.stdout, end="", flush=True)
    require(re.search(r"^test result: ok\. 14 passed; 0 failed;", result.stdout, re.MULTILINE),
            "a release comparison was missing")
    for name in ("glossary", "interfaces", "thin-binary", "todos"):
        checked(root, "cargo", "xtask", name)
    checked(root, "cargo", "fetch", "--locked")
    refresh = "failure"
    if os.environ.get("CARGO_NET_OFFLINE") != "true":
        result = subprocess.run(["scripts/checks/check-advisory-db", "refresh"], cwd=root)
        if result.returncode == 0:
            refresh = "success"
    checked(root, "scripts/checks/check-advisory-db", refresh)
    checked(root, "cargo", "deny", "--locked", "--offline", "check", "-D", "warnings", "advisories", "sources")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    names = sub.add_parser("inventory")
    names.add_argument("before", type=Path)
    names.add_argument("after", type=Path)
    sub.add_parser("failures").add_argument("log", type=Path)
    sub.add_parser("after-tests").add_argument("export", type=Path)
    sub.add_parser("replay-sites")
    args = parser.parse_args()
    bundle = Path(__file__).resolve().parent
    require(bundle.as_posix().endswith(BUNDLE.as_posix()), "use the reviewed verifier bundle")
    if args.command == "inventory":
        inventory(bundle, args.before, args.after)
    elif args.command == "failures":
        failures(bundle, args.log)
    elif args.command == "replay-sites":
        replay_sites(bundle)
    else:
        after_tests(args.export.resolve())


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, IndexError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

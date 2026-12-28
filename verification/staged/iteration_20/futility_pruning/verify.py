#!/usr/bin/env python3
"""Reconcile activated test names and run steps following the expected test failure."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from activate import BUNDLE, STAGE, cells, child_environment, export_snapshot, exported, git, regular, require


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


TEST_RESULT = re.compile(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
    r"0 measured; 0 filtered out; finished in .+$", re.MULTILINE
)


def panic_lines(content, test, *, single=True):
    section = re.search(rf"^---- {re.escape(test)} stdout ----\n(.*?)(?=^---- |^failures:|\Z)",
                        content, re.MULTILINE | re.DOTALL)
    require(section is not None, f"missing failure output: {test}")
    panics = re.findall(r"^thread '([^']+)' (?:\(\d+\) )?panicked at [^\n]+:\n"
                        r"([^\n]+)(?:\n  left: ([^\n]+)\n right: ([^\n]+))?",
                        section[1], re.MULTILINE)
    require(panics and (len(panics) == 1 or not single) and panics[-1][0] == test,
            f"missing or ambiguous panic: {test}")
    return tuple(value or "-" for value in panics[-1][1:])


def check_failures(bundle, content):
    predicted = list(cells(regular(bundle / "predicted-failures.tsv")))
    expected = {row["test"] for row in predicted}
    observed = re.findall(r"^test (\S+) \.\.\. FAILED$", content, re.MULTILINE)
    require(set(observed) == expected and len(observed) == len(expected),
            f"unreconciled tests: {sorted(set(observed) ^ expected)}")
    require(not re.search(r"^error(?:\[|: (?!test failed|\d+ targets? failed))", content, re.MULTILINE),
            "compilation or execution did not finish")
    targets = {
        "-p deepening --lib",
        "-p fisher --test transcripts",
        "-p search --lib",
    }
    completion = re.search(r"^error: (\d+) targets failed:\n((?:    `[^`\n]+`\n)+)\Z", content, re.MULTILINE)
    require(completion is not None and int(completion[1]) == len(targets)
            and set(re.findall(r"`([^`]+)`", completion[2])) == targets,
            "missing completed workspace failure report")
    totals = (0, 0, 0)
    runs = re.findall(r"^running (\d+) tests?$", content, re.MULTILINE)
    results = TEST_RESULT.findall(content)
    require(len(runs) == len(results) and len(runs) > len(targets), "unfinished test suites")
    for run, (_, passed, failed, ignored) in zip(runs, results):
        counts = tuple(map(int, (passed, failed, ignored)))
        require(sum(counts) == int(run), "incomplete test suite")
        totals = tuple(old + count for old, count in zip(totals, counts))
    inventory = 1381 + len(list(cells(regular(bundle / "test-names.tsv"))))
    require(sum(totals) == inventory and totals[1:] == (len(expected), 43),
            f"wrong workspace test totals: {totals}")
    for row in predicted:
        signature = tuple(row[key] for key in ("assertion", "left", "right"))
        require(panic_lines(content, row["test"]) == signature,
                f"the named check failed for another reason: {row['test']}")
    return len(observed)


def failures(bundle, log):
    seen = check_failures(bundle, regular(log).decode())
    print(f"All {seen} named failures reached the predicted assertions and operands")


def failure_attribution(bundle, log):
    content = regular(log).decode()
    check_failures(bundle, content)
    row = next(row for row in cells(regular(bundle / "predicted-failures.tsv"))
               if row["test"].endswith("each_reply_counts_once_and_a_refused_reply_stops_the_trial"))
    signature = f"{row['assertion']}\n  left: {row['left']}\n right: {row['right']}"
    require(content.count(signature) == 1, "one real designated assertion")
    for changed in (
        content.replace(signature, 'unrelated failure in {"id": "ten-replies"}'),
        content.replace(signature, signature.replace("left: 10", "left: 11")),
        content[:content.index("error: 3 targets failed:")],
    ):
        try:
            check_failures(bundle, changed)
        except ValueError as error:
            require(str(error).startswith(("the named check failed for another reason:", "missing completed workspace")),
                    f"unexpected altered-log rejection: {error}")
        else:
            require(False, "altered workspace evidence accepted")
    check_failures(bundle, content)
    print("Rejected unrelated panic with the same case ID, wrong operand, and a truncated workspace report")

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


def activation_isolation(bundle):
    """Exercise poisoned subprocesses using only caller state in a temporary directory."""
    with tempfile.TemporaryDirectory(prefix="fisher-activation-") as temporary:
        root = Path(temporary)
        caller = root / "caller"
        caller.mkdir()
        git(caller, "init", "-q")
        (caller / "sentinel").write_text("the caller owns this file\n")
        git(caller, "add", "sentinel")
        original_caller = export_snapshot(caller, include_git=True)
        index = str(caller / ".git/index")
        index_only = {"GIT_INDEX_FILE": index}
        redirected = {
            **index_only,
            "GIT_DIR": str(caller / ".git"),
            "GIT_COMMON_DIR": str(caller / ".git"),
            "GIT_WORK_TREE": str(caller),
            "GIT_OBJECT_DIRECTORY": str(caller / ".git/objects"),
            "GIT_ALTERNATE_OBJECT_DIRECTORIES": str(caller / ".git/objects"),
            "GIT_CONFIG": str(caller / ".git/config"),
            "GIT_CONFIG_COUNT": "1",
            "GIT_CONFIG_KEY_0": "core.bare",
            "GIT_CONFIG_VALUE_0": "true",
        }

        def child(operation, destination, redirects, rejection=None):
            before = export_snapshot(destination, include_git=True) if rejection else None
            # These Git variables deliberately point only at the disposable caller.
            env = {**child_environment(), **redirects}
            result = subprocess.run(
                [sys.executable, "-B", str(bundle / "activate.py"), operation, str(destination)],
                env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            )
            require(export_snapshot(caller, include_git=True) == original_caller,
                    f"{operation} modified the caller's worktree or Git metadata")
            if rejection:
                require(result.returncode == 1 and rejection in result.stdout, result.stdout)
                require(export_snapshot(destination, include_git=True) == before,
                        f"{operation} wrote files before rejecting the export")
                print(f"{operation}: refused {rejection} before writing")
            else:
                require(result.returncode == 0, result.stdout)
                print(result.stdout, end="")

        destination = root / "already-exists"
        destination.mkdir()
        child("export", destination, index_only, "export destination must be new")
        destination.rmdir()
        child("export", destination, index_only)
        require(git(destination, "ls-files") != b"sentinel\n", "export used the caller index")
        child("export", root / "second-export", redirected)

        empty = destination / f"crates/search/{STAGE}"
        empty.mkdir()
        child("activate", destination, redirected, "original export differs")
        empty.rmdir()
        extra = destination / "extra-empty"
        extra.mkdir()
        child("activate", destination, redirected, "original export differs")
        extra.rmdir()
        child("activate", destination, redirected)
        extra.mkdir()
        child("reverse", destination, redirected, "activated export differs")
        extra.rmdir()
        child("reverse", destination, redirected)
        print("Caller worktree, index and Git metadata stayed byte-identical")


def checked(root, *command):
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=root, check=True, env=child_environment())


def after_tests(root):
    exported(root)
    checked(root, "scripts/checks/mutation_order.py", "--check")
    script = regular(root / "scripts/check").decode()
    names = script.split("reference_past_the_horizon_tests='", 1)[1].split("'", 1)[0].splitlines()
    require(len(names) == len(set(names)) == 14, "14 distinct release reference comparisons")
    command = ("cargo", "test", "--locked", "--release", "-p", "search", "--lib", "--", "--exact", "--ignored")
    print("+", " ".join((*command, *names)), flush=True)
    result = subprocess.run([*command, *names], cwd=root, check=True, env=child_environment(),
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    print(result.stdout, end="", flush=True)
    require(re.search(r"^test result: ok\. 14 passed; 0 failed;", result.stdout, re.MULTILINE),
            "a release comparison was missing")
    for name in ("glossary", "interfaces", "thin-binary", "todos"):
        checked(root, "cargo", "xtask", name)
    checked(root, "cargo", "fetch", "--locked")
    refresh = "failure"
    if os.environ.get("CARGO_NET_OFFLINE") != "true":
        result = subprocess.run(["scripts/checks/check-advisory-db", "refresh"], cwd=root,
                                env=child_environment())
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
    sub.add_parser("failure-attribution").add_argument("log", type=Path)
    sub.add_parser("after-tests").add_argument("export", type=Path)
    sub.add_parser("replay-sites")
    sub.add_parser("activation-isolation")
    args = parser.parse_args()
    bundle = Path(__file__).resolve().parent
    require(bundle.as_posix().endswith(BUNDLE.as_posix()), "use the reviewed verifier bundle")
    if args.command == "inventory":
        inventory(bundle, args.before, args.after)
    elif args.command == "failures":
        failures(bundle, args.log)
    elif args.command == "failure-attribution":
        failure_attribution(bundle, args.log)
    elif args.command == "replay-sites":
        replay_sites(bundle)
    elif args.command == "activation-isolation":
        activation_isolation(bundle)
    else:
        after_tests(args.export.resolve())


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, IndexError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

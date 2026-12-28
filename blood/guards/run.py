"""Run Blood checks and record test execution from the compiler's JSON report."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

from source import ALLOWED, VERSION, check_workspace

ROOT = Path(__file__).resolve().parents[1]
GLOSSARY = ROOT.parent / "GLOSSARY.md"
CONTROL = "8deb2807e876d4f432a8ace03ba0bf291c396149"


class CheckFailure(Exception):
    pass


def require(condition, message):
    if not condition:
        raise CheckFailure(message)


def elapsed(start):
    return f"{perf_counter() - start:.2f}s"


def load_required_tests():
    inventory = json.loads((ROOT / "guards/required-tests.json").read_text())
    require(isinstance(inventory, dict) and inventory.keys() == ALLOWED.keys(),
            "required test inventory must list every workspace package")
    for owner, names in inventory.items():
        require(isinstance(names, list) and names and all(isinstance(name, str) and name for name in names)
                and len(set(names)) == len(names), f"{owner}: expected distinct, nonempty required test names")
    return inventory


class Blood:
    def __init__(self, cwd, store, *, required_tests=None):
        self.cwd = cwd
        self.store = store
        self.required_tests = load_required_tests() if required_tests is None else required_tests
        self.environment = {
            **os.environ,
            "BLOOD_TOOLCHAIN_AUTO": "0",
            "BLOOD_OFFLINE": "1",
            "BLOOD_NO_VERDICT_CACHE": "1",
        }

    def verify_version(self):
        output = subprocess.check_output(
            ["blood", "--version"], cwd=self.cwd, env=self.environment, text=True,
        ).strip()
        require(re.match(rf"^blood {re.escape(VERSION)}(?:\s|$)", output), f"expected Blood {VERSION}, got {output}")
        print(output, flush=True)

    def command(self, *args, report=False, allow_failure=False):
        command = ["blood", "--frozen", "--no-color", "--db", str(self.store)]
        if report:
            command.append("--json")
        command.extend(args)
        result = subprocess.run(
            command, cwd=self.cwd, env=self.environment, text=True,
            stdout=subprocess.PIPE if report else None, timeout=300, check=False,
        )
        if not report:
            require(result.returncode == 0, f"Blood {' '.join(args)} exited {result.returncode}")
            return None
        try:
            data = json.loads(result.stdout)
        except ValueError as error:
            raise CheckFailure(f"Blood produced no JSON report (exit {result.returncode}): {result.stdout}") from error
        require(isinstance(data, dict), "Blood produced an unexpected JSON report")
        require(result.returncode == data.get("exit_code"), "Blood exit status disagrees with its report")
        if not allow_failure:
            require(result.returncode == 0, failure_details(data))
        return data

    def tests(self, owner, *flags, allow_failure=False):
        report = self.command("test", "--engine", "native", *flags, owner, report=True, allow_failure=allow_failure)
        required = {f"{owner}.{name}" for name in self.required_tests[owner]}
        missing = required - {choice["name"] for choice in report.get("choices", [])}
        require(not missing, f"{owner}: missing required tests: {', '.join(sorted(missing))}")
        return report


def failure_details(report):
    lines = [
        f"picked={report.get('picked')} executed={report.get('executed')} cached={report.get('cached')} "
        f"failed={report.get('failed')} refused={report.get('refused')}",
    ]
    for choice in report.get("choices", []):
        observation = choice.get("observation") or {}
        if observation.get("detail") or choice.get("refusal"):
            lines.append(f"{choice.get('name')}: {observation.get('detail') or choice.get('refusal')}")
    lines.extend(str(item) for item in report.get("refusals", []))
    return "\n".join(lines)


def executed_tests(report, owner, allow_failure=False):
    """Return named observations after checking the runner actually exercised the package."""
    choices = report.get("choices", [])
    names = {choice["name"] for choice in choices}
    require(choices and len(names) == len(choices), f"{owner}: expected distinct, nonempty tests")
    require(all(name.startswith(f"{owner}.") for name in names), f"{owner}: another package supplied a test")
    require(report.get("cached") == 0 and all(choice.get("cached") is False for choice in choices),
            f"{owner}: cached verdict in Blood report")
    require(all(report.get(field) == 0 for field in ("skipped", "refused", "omitted")),
            f"{owner}: skipped, refused or omitted tests")
    require(not report.get("listing") and report.get("picked") == len(choices) == report.get("executed"),
            f"{owner}: Blood did not execute every selected test")
    require(report["passed"] + report["failed"] == len(choices)
            and report["ok"] == (report["failed"] == 0),
            f"{owner}: inconsistent test verdict counts")
    ran = {}
    for choice in choices:
        observation = choice.get("observation") or {}
        # Blood reports the guarded native lane as a separate engine.
        engine = choice.get("engine")
        require(engine in {"native", "guarded"} and observation.get("engine") == engine,
                f"{choice['name']}: expected native test execution")
        require(observation.get("ran", 0) > 0, f"{choice['name']}: no executed test cases")
        if observation.get("stop") == "Complete":
            require(observation["ran"] == choice["cases"], f"{choice['name']}: stopped before all cases")
        elif not allow_failure:
            raise CheckFailure(f"{choice['name']}: {observation.get('stop')}")
        ran[choice["name"]] = observation
    return ran


def test_package(blood, owner, *flags):
    start = perf_counter()
    observations = executed_tests(blood.tests(owner, *flags), owner)
    cases = sum(observation["ran"] for observation in observations.values())
    print(f"{owner}: {len(observations)} tests, {cases} cases, 0 cached ({elapsed(start)})", flush=True)
    return observations


def source_check():
    subprocess.run(
        ["git", "diff", "--exit-code", "--name-only", "--no-ext-diff", "--no-textconv", CONTROL, "--",
         "Cargo.lock", "Cargo.toml", "GLOSSARY.md", "crates", "rust-toolchain.toml",
         "scripts/check", "scripts/checks", "verification"],
        cwd=ROOT.parent, check=True,
    )
    problems = check_workspace(ROOT, GLOSSARY)
    require(not problems, "\n".join(problems))
    print("Blood workspace, boundaries, glossary and narrowing passed.", flush=True)


def smoke_binary(executable):
    # See verification/expectations/uci/sessions/whitespace/tab-command.uci
    # for the pinned ready reply and clean quit requirement.
    result = subprocess.run(
        [str(executable)], input="isready\nquit\n", capture_output=True, text=True, timeout=10, check=False,
    )
    require(
        result.returncode == 0 and result.stdout == "readyok\n",
        f"release UCI smoke check expected readyok and exit 0, got exit {result.returncode}, "
        f"stdout {result.stdout!r} and stderr {result.stderr!r}",
    )
    print("Release UCI smoke check passed.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "mode", nargs="?", default="check",
        choices=("check", "source", "self-test", "coverage", "mutation"),
    )
    parser.add_argument("--limit-per-package", type=int, default=None, help="measurement probes per package (0 = all)")
    args = parser.parse_args()
    if args.limit_per_package is not None and (args.mode not in {"coverage", "mutation"} or args.limit_per_package < 0):
        parser.error("--limit-per-package requires coverage or mutation and a nonnegative value")

    if args.mode == "source":
        source_check()
        return
    if args.mode == "self-test":
        from self_test import self_test
        self_test()
        return

    source_check()
    with TemporaryDirectory(prefix="fisher-blood-") as temporary:
        work = Path(temporary)
        blood = Blood(ROOT, work / "store")
        blood.verify_version()
        if args.mode == "check":
            start = perf_counter()
            blood.command("check")
            blood.command("lint")
            for owner in ALLOWED:
                test_package(blood, owner)
            executable = work / "fisher"
            blood.command("build", "fisher.main", "--release", "-o", str(executable))
            smoke_binary(executable)
            print(f"Blood check passed ({elapsed(start)}).", flush=True)
        else:
            from measure import measure
            measure(args.mode, work, args.limit_per_package)


if __name__ == "__main__":
    try:
        main()
    except (CheckFailure, OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(str(error))

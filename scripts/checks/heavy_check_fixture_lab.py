"""Run the combined memory fixture without loading the test suite or watchdog."""

from contextlib import ExitStack
import json
import os
from pathlib import Path
from selectors import DefaultSelector, EVENT_READ
from shutil import copyfile
import signal
import subprocess
import sys


HANG_TIMEOUT = 8
TEST_BINARY = Path("target/mutation/deps/fixture-0123456789abcdef")


def wait_for_line(pipe):
    with DefaultSelector() as selector:
        selector.register(pipe, EVENT_READ)
        if not selector.select(HANG_TIMEOUT):
            raise AssertionError("Fixture did not signal readiness")
    return pipe.readline().decode().strip()


def stop(child):
    try:
        child.communicate(timeout=HANG_TIMEOUT)
    except subprocess.TimeoutExpired:
        child.kill()
        child.communicate()


def prepare_report(output, *, baseline_succeeded):
    report = output / "mutants.out"
    report.mkdir(exist_ok=True)
    baseline = {"scenario": "Baseline", "summary": "Success", "log_path": "baseline.log"}
    (report / "baseline.log").write_text(
        "        PASS [   0.003s] (1/1) fixture witness\n"
        "     Summary [   0.005s] 1 test run: 1 passed, 0 skipped\n"
    )
    if baseline_succeeded:
        (report / "outcomes.json").write_text(json.dumps({"outcomes": [baseline]}))
    return report, baseline


def copy_lab_binary(output, report):
    # Imitate a cargo-mutants source copy in the supervisor's private TMPDIR.
    copied = Path(os.environ["TMPDIR"]) / "fixture-source" / TEST_BINARY
    copied.parent.mkdir(parents=True)
    copyfile(output / TEST_BINARY, copied)
    copied.chmod(0o700)
    logs = report / "log"
    logs.mkdir()
    (logs / "scenario.log").write_text(json.dumps({
        "reason": "compiler-artifact", "profile": {"test": True}, "executable": str(copied),
    }) + "\n")
    return copied


def start_allocator(stack, executable, size, extra=0, *, stdin=subprocess.PIPE, detached=False):
    environment = dict(os.environ)
    if detached:
        environment["FIXTURE_DETACH"] = "1"
    child = subprocess.Popen(
        [executable, str(size), str(extra)],
        stdin=stdin, stdout=subprocess.PIPE, env=environment,
        preexec_fn=None if detached else os.setpgrp,
    )
    stack.callback(stop, child)
    return child


def wait_for_killed_allocator(victim):
    victim.wait(timeout=HANG_TIMEOUT)
    assert victim.returncode == -signal.SIGKILL, "Allocator did not receive SIGKILL"


def combined_lab(output):
    report, _ = prepare_report(output, baseline_succeeded=True)
    test_binary = copy_lab_binary(output, report)
    with ExitStack() as stack:
        # During the second fork the lab's memory can briefly count twice.
        # A small sibling leaves room for the victim to grow past the lab.
        victim = start_allocator(stack, test_binary, 4, 76)
        (output / "victim").write_text(str(victim.pid))
        other = start_allocator(stack, test_binary, 1)
        assert wait_for_line(victim.stdout) == "ready"
        assert wait_for_line(other.stdout) == "ready"
        victim.stdin.write(b"g")
        victim.stdin.flush()
        wait_for_killed_allocator(victim)
        assert other.poll() is None, "Watchdog killed a smaller allocator"
        other.terminate()


if __name__ == "__main__":
    _, mode, output, case = sys.argv
    if (mode, case) != ("--fixture-lab", "combined"):
        sys.exit("Expected --fixture-lab OUTPUT combined")
    combined_lab(Path(output))

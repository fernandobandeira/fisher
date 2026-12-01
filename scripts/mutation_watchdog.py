"""Keep the mutation workload guarded until every process in its session exits."""

import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
from time import monotonic, sleep

from process_memory import SessionProcesses


MEMORY_POLL_SECONDS = 0.1
STOP_SIGNALS = (signal.SIGHUP, signal.SIGTERM, signal.SIGINT)


def over_memory_limit(processes, process_limit, total_limit):
    oversized = [(process, "per-process", process_limit) for process in processes
                 if process.memory_kib > process_limit]
    if sum(process.memory_kib for process in processes) > total_limit:
        largest = max(processes, key=lambda process: process.memory_kib)
        if largest.memory_kib <= process_limit:
            oversized.append((largest, "combined", total_limit))
    return oversized


def baseline_succeeded(report, previous_report):
    try:
        with report.open() as stream:
            stat = os.fstat(stream.fileno())
            if (stat.st_dev, stat.st_ino) == previous_report:
                return False
            outcomes = json.load(stream)["outcomes"]
    except (FileNotFoundError, json.JSONDecodeError):
        # The runner rotates old output and rewrites this file as scenarios finish.
        return False
    return any(item["scenario"] == "Baseline" and item["summary"] == "Success"
               for item in outcomes)


def is_test_binary(executable):
    # Cargo puts its unit and integration test executables in the profile's deps
    # directory. Build scripts use build/, and tools run outside the profile.
    path = Path(executable)
    return (path.parent.name == "deps" and path.parent.parent.name == "mutation"
            and re.fullmatch(r"[\w-]+-[0-9a-f]{16}", path.name) is not None)


def enforce_limits(processes, sampler, limits, report, previous_report, log):
    combined = sum(process.memory_kib for process in processes)
    for process, cap, limit in over_memory_limit(processes, *limits):
        executable = sampler.platform.executable(process.pid)
        try:
            os.kill(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            continue
        name = Path(executable).name or "unknown executable"
        message = (
            f"Mutation watchdog killed {name} (PID {process.pid}, "
            f"memory {process.memory_kib} KiB) with SIGKILL. "
            f"{cap} limit {limit} KiB, combined memory {combined} KiB."
        )
        print(message, file=sys.stderr, flush=True)
        with log.open("a") as stream:
            print(message, file=stream)
        if not baseline_succeeded(report, previous_report):
            raise ValueError(f"Mutation watchdog killed a process before baseline success. See {log}.")
        if not is_test_binary(executable):
            raise ValueError(f"Mutation watchdog killed a non-test process. See {log}.")


def drain(child, sampler):
    # Cargo-mutants creates a new process group for each Cargo invocation.
    # Re-scan the session after each kill to catch workers forked during cleanup.
    groups = {child.pid} if child.poll() is None else {
        group for _, group in sampler.members(child.pid)
    }
    while groups:
        for group in groups:
            try:
                os.killpg(group, signal.SIGKILL)
            except ProcessLookupError:
                pass
        child.poll()
        sleep(MEMORY_POLL_SECONDS)
        groups = {group for _, group in sampler.members(child.pid)}


def watch(command, output, limits, owner):
    stop_signal = None

    def interrupted(signum, _frame):
        nonlocal stop_signal
        stop_signal = signum

    for signum in STOP_SIGNALS:
        signal.signal(signum, interrupted)
    sampler = SessionProcesses()
    report = output / "mutants.out/outcomes.json"
    try:
        stat = report.stat()
        previous_report = (stat.st_dev, stat.st_ino)
    except FileNotFoundError:
        previous_report = None
    log = output / "memory-kills.log"
    log.unlink(missing_ok=True)

    def check_owner():
        if stop_signal is not None:
            raise InterruptedError(f"Mutation watchdog interrupted by signal {stop_signal}.")
        if os.getppid() != owner:
            raise InterruptedError("Mutation watchdog lost its wrapper.")

    check_owner()
    child = subprocess.Popen(command, start_new_session=True)
    try:
        while child.poll() is None:
            started = monotonic()
            check_owner()
            processes = list(sampler.sample(child.pid))
            enforce_limits(processes, sampler, limits, report, previous_report, log)
            sleep(max(0, started + MEMORY_POLL_SECONDS - monotonic()))
    finally:
        drain(child, sampler)
    return child.wait()


def supervise(command, cwd, output, process_limit, total_limit, lock_fd):
    # The supervisor retains a copy of the locked open file description even if
    # the wrapper is SIGKILLed. Tools and cache daemons do not inherit it.
    supervisor = None
    stop_signal = None

    def forward(signum, _frame):
        nonlocal stop_signal
        stop_signal = signum
        if supervisor is not None:
            supervisor.send_signal(signum)

    handlers = {signum: signal.signal(signum, forward) for signum in STOP_SIGNALS}
    try:
        supervisor = subprocess.Popen(
            [sys.executable, "-B", __file__, str(os.getpid()), str(output),
             str(process_limit), str(total_limit), *command],
            cwd=cwd, start_new_session=True, pass_fds=(lock_fd,),
        )
        if stop_signal is not None:
            supervisor.send_signal(stop_signal)
        return supervisor.wait()
    finally:
        for signum, handler in handlers.items():
            signal.signal(signum, handler)


if __name__ == "__main__":
    owner, output, per_process, total, *command = sys.argv[1:]
    try:
        status = watch(command, Path(output), (int(per_process), int(total)), int(owner))
    except (OSError, ValueError, KeyError) as error:
        print(error, file=sys.stderr)
        status = 1
    sys.exit(status if status >= 0 else 128 - status)

"""Keep the mutation workload guarded until its processes exit."""

import json
import os
from pathlib import Path
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from heavy_check import (
    WAIT_SECONDS, adopt_workload_children, close_process, combine_errors, drain,
    preserve_cleanup, reap_adopted_children, stop_signals,
)
from mutation_order import CONFIG as NEXTEST_CONFIG, read_priorities
from process_memory import WorkloadProcesses


MEMORY_POLL_SECONDS = 0.1
KILL_LOG = "memory-kills.log"
REPORT_STATUSES = frozenset({0, 2, 3})


def cargo_runner_variable(key):
    return key.startswith("CARGO_TARGET_") and key.endswith("_RUNNER")


def cargo_home(cwd, environment):
    return (cwd / environment.get("CARGO_HOME", str(Path.home() / ".cargo"))).resolve()


def require_direct_test_launch(root, temporary_root, environment):
    for key in environment:
        if cargo_runner_variable(key):
            raise ValueError(f"Unset {key} before running the mutation guard.")

    read_priorities(root / NEXTEST_CONFIG)
    try:
        import tomllib
    except ImportError as error:
        raise ValueError("Run scripts/checks/check-mutants with Python 3.11 or newer to check Cargo configuration.") from error

    directories = {
        *(path / ".cargo" for location in (root.resolve(), temporary_root.resolve())
          for path in (location, *location.parents)),
        cargo_home(root, environment),
    }
    pending = [directory / ("config" if (directory / "config").exists() else "config.toml")
               for directory in sorted(directories)]
    seen = set()
    while pending:
        path = pending.pop()
        if path in seen or not path.exists():
            continue
        seen.add(path)
        try:
            with path.open("rb") as stream:
                config = tomllib.load(stream)
        except ValueError:
            raise ValueError(f"Could not parse Cargo configuration {path}.") from None
        if (any("runner" in target for target in config.get("target", {}).values())
                or any(cargo_runner_variable(key) for key in config.get("env", {}))):
            raise ValueError(f"Remove the Cargo target runner in {path} before running the mutation guard.")
        for entry in config.get("include", []):
            pending.append((path.parent / (entry if isinstance(entry, str) else entry["path"])).resolve())


def mutation_environment(cwd, copies, environment):
    return {
        **{key: value for key, value in environment.items()
           if not key.startswith("NEXTEST_") and not cargo_runner_variable(key)},
        "TMPDIR": str(copies),
        "CARGO_HOME": str(cargo_home(cwd, environment)),
        "CARGO_TARGET_DIR": "target",
        "CARGO_BUILD_BUILD_DIR": "target",
        "NEXTEST_DOUBLE_SPAWN": "0",
    }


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


def test_artifact(executable, lines):
    for line in lines:
        if not line.startswith("{"):
            continue
        try:
            artifact = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (artifact.get("reason") == "compiler-artifact"
                and artifact.get("executable") == executable
                and artifact["profile"]["test"] is True):
            return artifact
    return None


def test_binary_log(executable, logs):
    # Nextest forwards Cargo's artifacts to the scenario log before testing.
    if not executable:
        return None
    # A worker can reuse the executable path in successive scenarios. Only
    # that worker emits this absolute path, so prefer its newest matching log.
    for path in sorted(logs.glob("*.log"), key=lambda path: path.stat().st_mtime_ns, reverse=True):
        with path.open(errors="replace") as stream:
            if test_artifact(executable, stream) is not None:
                return path.relative_to(logs.parent).as_posix()
    return None


def enforce_limits(processes, limits, report, previous_report, log):
    combined = sum(process.memory_kib for process in processes)
    for process, cap, limit in over_memory_limit(processes, *limits):
        executable = process.executable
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
        scenario = test_binary_log(executable, report.parent / "log")
        passed_baseline = baseline_succeeded(report, previous_report)
        record = {"scenario": scenario, "executable": executable, "baseline": not passed_baseline}
        message += "\t" + json.dumps(record, sort_keys=True)
        print(message, file=sys.stderr, flush=True)
        with log.open("a") as stream:
            print(message, file=stream)
        if not passed_baseline:
            raise ValueError(f"Mutation watchdog killed a process before baseline success. See {log}.")
        if scenario is None:
            raise ValueError(f"Mutation watchdog killed a non-test process. See {log}.")


def watch(command, output, limits, owner, lock_fd, *, adopter=None):
    observed_status = None

    def failure():
        if observed_status is not None and observed_status not in REPORT_STATUSES:
            return subprocess.CalledProcessError(observed_status, command)
        return None

    with stop_signals(failure=failure) as stop:
        sampler = WorkloadProcesses(adopter_pid=adopter)
        report = output / "mutants.out/outcomes.json"
        try:
            stat = report.stat()
            previous_report = (stat.st_dev, stat.st_ino)
        except FileNotFoundError:
            previous_report = None
        log = output / KILL_LOG
        try:
            log.unlink(missing_ok=True)
            log.open("x").close()
        except OSError as error:
            raise ValueError(f"Could not create a fresh watchdog kill log in {output}: {error}") from error

        def check_owner():
            stop.check()
            if os.getppid() != owner:
                raise InterruptedError("Mutation watchdog lost its wrapper.")
            stop.check()

        temporary = TemporaryDirectory(prefix="fisher-mutation-")
        with preserve_cleanup(temporary.cleanup):
            copies = Path(temporary.name).resolve()

            def targets():
                return [directory / "target" for directory in copies.iterdir() if directory.is_dir()]

            # Each nextest binary starts directly from its private target.
            environment = mutation_environment(Path.cwd(), copies, os.environ)
            check_owner()
            child = subprocess.Popen(
                command, start_new_session=True, pass_fds=(lock_fd,), env=environment,
            )

            def cleanup():
                drain(child, sampler, targets)
                if adopter is not None:
                    reap_adopted_children(child)

            with preserve_cleanup(lambda: close_process(child)):
                try:
                    with preserve_cleanup(cleanup):
                        while True:
                            if stop.signum is not None:
                                stop.check()
                            observed_status = child.poll()
                            if observed_status is not None:
                                break
                            started = monotonic()
                            check_owner()
                            if adopter is not None:
                                reap_adopted_children(child)
                            processes = list(sampler.sample(child.pid, targets()))
                            stop.check()
                            enforce_limits(processes, limits, report, previous_report, log)
                            sleep(max(0, started + MEMORY_POLL_SECONDS - monotonic()))
                except Exception as error:
                    raise combine_errors(error, failure()) from None
                return child.wait()


def supervise(command, cwd, output, process_limit, total_limit, lock_fd):
    # The supervisor keeps the inherited lock even if the wrapper dies.
    status = None

    def failure():
        if status is not None and status > 3:
            return subprocess.CalledProcessError(status, command)
        return None

    with stop_signals(failure=failure) as stop:
        arguments = [
            sys.executable, "-B", __file__, str(os.getpid()), str(lock_fd), str(output),
            str(process_limit), str(total_limit), *command,
        ]
        stop.check()
        supervisor = subprocess.Popen(arguments, cwd=cwd, start_new_session=True, pass_fds=(lock_fd,))
        forwarded = False
        while True:
            if stop.signum is not None and not forwarded:
                if supervisor.poll() is None:
                    supervisor.send_signal(stop.signum)
                forwarded = True
            try:
                status = supervisor.wait(timeout=WAIT_SECONDS)
                break
            except subprocess.TimeoutExpired:
                continue
        if status < 0:
            raise OSError(f"Mutation supervisor exited {status} with cleanup unconfirmed.")
        if status == 1:
            # The supervisor also uses 1 for its own errors, which it prints.
            raise OSError("Mutation supervisor reported a failure. See the diagnostic above.")
        return status


if __name__ == "__main__":
    owner, lock_fd, output, per_process, total, *command = sys.argv[1:]
    try:
        adopter = adopt_workload_children() if sys.platform == "linux" else None
        status = watch(command, Path(output), (int(per_process), int(total)), int(owner), int(lock_fd),
                       adopter=adopter)
    except (OSError, ValueError, KeyError) as error:
        print(error, file=sys.stderr)
        status = 1
    else:
        if status == 1:
            print("cargo-mutants exited 1.", file=sys.stderr)
    sys.exit(status if status >= 0 else 128 - status)

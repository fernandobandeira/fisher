"""Serialize mutation and coverage runs across worktrees of the same user."""

from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
import fcntl
import os
from pathlib import Path
import signal
import subprocess
import sys
from time import sleep

from process_memory import WorkloadProcesses


# Use a fixed system temp location so different TMPDIR settings still share the lock.
LOCK_PATH = Path("/tmp") / f"fisher-heavy-check-{os.getuid()}.lock"
CURRENT_LOCK = ContextVar("heavy_check_lock", default=None)
STOP_SIGNALS = (signal.SIGHUP, signal.SIGTERM, signal.SIGINT)


@dataclass
class Lock:
    fd: int
    undrained_workloads: int = 0


@contextmanager
def heavy_check_lock():
    owner = os.getpid()
    fd = os.open(LOCK_PATH, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    try:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print(f"Waiting for the current Fisher mutation or coverage run ({LOCK_PATH}).",
                  file=sys.stderr, flush=True)
            fcntl.flock(fd, fcntl.LOCK_EX)
        os.set_inheritable(fd, True)
        lock = Lock(fd)
        token = CURRENT_LOCK.set(lock)
        try:
            yield fd
            # Coverage can catch a failed drain and return an error status.
            # Mutation raises if its supervisor fails to drain. On either failure
            # or abrupt owner death, inherited descriptors keep the lock held.
            if lock.undrained_workloads == 0 and os.getpid() == owner:
                fcntl.flock(fd, fcntl.LOCK_UN)
        finally:
            CURRENT_LOCK.reset(token)
    finally:
        # Keep the inode in place so that every waiter locks the same file.
        os.close(fd)


def drain(child, sampler, targets):
    # The group survives its launcher. Also find tests that detached from
    # the group but still run from one of this workload's target directories.
    while True:
        root_pid = child.pid if child.poll() is None else None
        members = list(sampler.members(root_pid, targets()))
        group_alive = sampler.group_alive(child.pid)
        if not members and root_pid is None and not group_alive:
            return
        if group_alive:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            except PermissionError:
                # On macOS a group that has just exited can still have zombies.
                if sampler.group_alive(child.pid):
                    raise
        for pid, _ in members:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        sleep(0.025)


@contextmanager
def workload(command, *, targets=(), **kwargs):
    """Keep the lock in the child and drain its workload on handled signals."""
    lock = CURRENT_LOCK.get()
    if lock is None:
        with subprocess.Popen(command, **kwargs) as child:
            yield child
        return

    child = None
    stop_signal = None
    cleaning_up = False

    def interrupted(signum, _frame):
        nonlocal stop_signal
        stop_signal = signum
        if child is not None and not cleaning_up:
            raise InterruptedError(f"Heavy check interrupted by signal {signum}.")

    handlers = {signum: signal.signal(signum, interrupted) for signum in STOP_SIGNALS}
    try:
        sampler = WorkloadProcesses()
        with subprocess.Popen(command, start_new_session=True, pass_fds=(lock.fd,), **kwargs) as process:
            lock.undrained_workloads += 1
            try:
                child = process
                if stop_signal is not None:
                    interrupted(stop_signal, None)
                yield child
            finally:
                cleaning_up = True
                drain(process, sampler, lambda: targets)
                lock.undrained_workloads -= 1
                if stop_signal is not None:
                    raise InterruptedError(f"Heavy check interrupted by signal {stop_signal}.")
    finally:
        for signum, handler in handlers.items():
            signal.signal(signum, handler)


def run(command, *, check=False, capture_output=False, **kwargs):
    if CURRENT_LOCK.get() is None:
        return subprocess.run(command, check=check, capture_output=capture_output, **kwargs)
    if capture_output:
        kwargs.update(stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    with workload(command, **kwargs) as child:
        stdout, stderr = child.communicate()
        result = subprocess.CompletedProcess(command, child.returncode, stdout, stderr)
        if check:
            result.check_returncode()
        return result


def check_output(command, **kwargs):
    return run(command, check=True, stdout=subprocess.PIPE, **kwargs).stdout

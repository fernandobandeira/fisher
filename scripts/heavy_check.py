"""Serialize mutation and coverage runs across worktrees of the same user."""

from contextlib import ExitStack, contextmanager
from contextvars import ContextVar
import ctypes
from dataclasses import dataclass
import fcntl
import os
from pathlib import Path
import signal
import subprocess
import sys
from time import sleep

from process_memory import DarwinExecutableLookupError, WorkloadProcesses


# Use a fixed system temp location so different TMPDIR settings still share the lock.
LOCK_PATH = Path("/tmp") / f"fisher-heavy-check-{os.getuid()}.lock"
CURRENT_LOCK = ContextVar("heavy_check_lock", default=None)
STOP_SIGNALS = (signal.SIGHUP, signal.SIGTERM, signal.SIGINT)


class WorkloadInterrupted(InterruptedError):
    """A stop signal with any earlier executable lookup error from cleanup."""

    def __init__(self, signum, lookup_error=None):
        self.signum = signum
        self.reason = f"Heavy check interrupted by signal {signum}."
        self.lookup_error = lookup_error
        super().__init__(*(lookup_error.args if lookup_error is not None else (self.reason,)))


@dataclass
class Lock:
    fd: int
    undrained_workloads: int = 0
    preserve_inherited_lock: bool = False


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
            # Inherited descriptors keep the lock held on exceptional exit,
            # including when coverage returns a launcher signal as its status.
            if os.getpid() == owner and not lock.undrained_workloads and not lock.preserve_inherited_lock:
                fcntl.flock(fd, fcntl.LOCK_UN)
        finally:
            CURRENT_LOCK.reset(token)
    finally:
        # Keep the inode in place so that every waiter locks the same file.
        os.close(fd)


def drain(child, sampler, targets, *, lookup_error=None):
    def record_lookup_error(error):
        nonlocal lookup_error
        if lookup_error is None:
            lookup_error = error

    # The group survives its launcher. Also find tests that detached from
    # the group but still run from one of this workload's target directories.
    # A failed path lookup leaves ownership uncertain for that PID alone.
    while True:
        root_pid = child.pid if child.poll() is None else None
        members = list(sampler.members(root_pid, targets(), on_lookup_error=record_lookup_error))
        group_alive = sampler.group_alive(child.pid)
        if not members and root_pid is None and not group_alive:
            if lookup_error is not None:
                raise lookup_error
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


def adopt_workload_children():
    prctl = ctypes.CDLL(None, use_errno=True).prctl
    prctl.argtypes = [ctypes.c_int] + [ctypes.c_ulong] * 4
    if prctl(36, 1, 0, 0, 0) != 0:  # PR_SET_CHILD_SUBREAPER
        error = ctypes.get_errno()
        raise OSError(error, f"Could not adopt workload children: {os.strerror(error)}")
    return os.getpid()


def reap_adopted_children(child):
    # Only the dedicated Linux supervisor can consume these statuses. Peek
    # first so Popen alone consumes the direct launcher's status.
    try:
        while True:
            exited = os.waitid(os.P_ALL, 0, os.WEXITED | os.WNOHANG | os.WNOWAIT)
            if exited is None or exited.si_pid == child.pid:
                return
            os.waitpid(exited.si_pid, os.WNOHANG)
    except ChildProcessError:
        pass


def supervise_linux_workload(fd, drained_fd, targets, command):
    stopped = False

    def stop(_signum, _frame):
        nonlocal stopped
        stopped = True

    for signum in STOP_SIGNALS:
        signal.signal(signum, stop)
    sampler = WorkloadProcesses(adopter_pid=adopt_workload_children())
    child = subprocess.Popen(command, start_new_session=True, pass_fds=(fd,))
    try:
        while not stopped and child.poll() is None:
            reap_adopted_children(child)
            sleep(0.025)
    finally:
        drain(child, sampler, lambda: targets)
        reap_adopted_children(child)
    try:
        os.write(drained_fd, b"1")
    except BrokenPipeError:
        # The coverage owner died. Finish cleanup and close our inherited lock.
        pass
    status = child.returncode
    if status < 0:
        if -status != signal.SIGKILL:
            signal.signal(-status, signal.SIG_DFL)
        os.kill(os.getpid(), -status)
    return status


@contextmanager
def workload(command, *, targets=(), **kwargs):
    """Keep the lock in the child and drain its workload on handled signals."""
    lock = CURRENT_LOCK.get()
    if lock is None:
        with subprocess.Popen(command, **kwargs) as child:
            yield child
        return

    child = None
    interruption = None
    cleaning_up = False

    def interrupted(signum, _frame):
        nonlocal interruption
        if interruption is None:
            interruption = WorkloadInterrupted(signum)
        if child is not None and not cleaning_up:
            raise interruption

    handlers = {signum: signal.signal(signum, interrupted) for signum in STOP_SIGNALS}
    try:
        with ExitStack() as stack:
            confirmation = None
            if sys.platform == "linux" and targets:
                # A separate reaper for every coverage workload keeps overlapping
                # invocations isolated even after their own launchers exit.
                # Its exit status belongs to the workload. The pipe confirms drain.
                read_fd, write_fd = os.pipe()
                confirmation = stack.enter_context(os.fdopen(read_fd, "rb"))
                with os.fdopen(write_fd, "wb"):
                    wrapper = [
                        sys.executable, "-B", __file__, str(lock.fd), str(write_fd), str(len(targets)),
                        *(str(target) for target in targets), *command,
                    ]
                    process = stack.enter_context(subprocess.Popen(
                        wrapper, start_new_session=True, pass_fds=(lock.fd, write_fd), **kwargs,
                    ))
                process.args = command
            else:
                sampler = WorkloadProcesses()
                process = stack.enter_context(subprocess.Popen(
                    command, start_new_session=True, pass_fds=(lock.fd,), **kwargs,
                ))
            lock.undrained_workloads += 1
            try:
                child = process
                if interruption is not None:
                    raise interruption
                yield child
            except WorkloadInterrupted as error:
                # A nested workload can receive the signal while this one is running.
                interruption = error
            finally:
                cleaning_up = True
                if confirmation is None:
                    lookup_error = interruption.lookup_error if interruption is not None else None
                    try:
                        drain(process, sampler, lambda: targets, lookup_error=lookup_error)
                    except DarwinExecutableLookupError as error:
                        if interruption is not None:
                            raise WorkloadInterrupted(interruption.signum, error) from error
                        raise
                else:
                    if process.poll() is None:
                        process.terminate()
                    process.wait()
                    if not confirmation.read(1):
                        if interruption is not None:
                            raise interruption
                        raise OSError("Linux workload supervisor did not finish cleanup.")
                if process.returncode < 0:
                    # A compiler in a separate group can outlive its launcher.
                    # It retains the lock through its inherited descriptor.
                    lock.preserve_inherited_lock = True
                lock.undrained_workloads -= 1
                if interruption is not None:
                    raise interruption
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


if __name__ == "__main__":
    fd, drained_fd, target_count, *arguments = sys.argv[1:]
    target_count = int(target_count)
    targets = tuple(Path(path) for path in arguments[:target_count])
    sys.exit(supervise_linux_workload(int(fd), int(drained_fd), targets, arguments[target_count:]))

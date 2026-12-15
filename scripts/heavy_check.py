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
from time import monotonic, sleep

from process_memory import DarwinProcessStateError, DarwinProcesses, WorkloadProcesses


# Use a fixed system temp location so different TMPDIR settings still share the lock.
LOCK_PATH = Path("/tmp") / f"fisher-heavy-check-{os.getuid()}.lock"
CURRENT_LOCK = ContextVar("heavy_check_lock", default=None)
CURRENT_STOP = ContextVar("heavy_check_stop", default=None)
STOP_SIGNALS = (signal.SIGHUP, signal.SIGTERM, signal.SIGINT)
STOP_POLL_SECONDS = 0.025
POPEN = subprocess.Popen


class DrainFailure(OSError):
    """Cleanup errors and any command failure observed before cleanup."""

    def __init__(self, failures):
        self.failures = tuple(
            cause for error in failures
            for cause in (error.failures if isinstance(error, DrainFailure) else (error,))
        )
        super().__init__(*self.failures[0].args)

    def __str__(self):
        return " ".join(map(str, self.failures))


class WorkloadInterrupted(InterruptedError):
    """A stop signal and any failure reported while handling it."""

    def __init__(self, signum, failures=(), *, runner="Heavy check"):
        self.signum = signum
        self.runner = runner
        self.reason = f"{runner} interrupted by signal {signum}."
        self.failures = failures
        super().__init__(*(failures[0].args if failures else (self.reason,)))

    def __str__(self):
        messages = dict.fromkeys(str(error) for error in self.failures)
        return " ".join([self.reason, *messages])

    def with_failure(self, error):
        same_stop = isinstance(error, WorkloadInterrupted) and error.signum == self.signum
        failures = error.failures if same_stop or isinstance(error, DrainFailure) else (error,)
        return WorkloadInterrupted(self.signum, (*self.failures, *failures), runner=self.runner)


@contextmanager
def stop_handlers(handler):
    with ExitStack() as restore:
        for signum in reversed(STOP_SIGNALS):
            restore.callback(signal.signal, signum, signal.getsignal(signum))
        for signum in STOP_SIGNALS:
            signal.signal(signum, handler)
        yield


@contextmanager
def track_stop(*, runner="Heavy check"):
    signum = None
    interruption = None

    def remember(received, _frame):
        nonlocal signum
        if signum is None:
            signum = received

    def pending():
        nonlocal interruption
        if signum is not None and interruption is None:
            interruption = WorkloadInterrupted(signum, runner=runner)
        return interruption

    try:
        with stop_handlers(remember):
            yield pending
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        if (stop := pending()) is not None and error is not stop:
            raise stop.with_failure(error) from error
        raise
    if stop := pending():
        raise stop


def check_workload_stop():
    if (pending := CURRENT_STOP.get()) is not None and (stop := pending()) is not None:
        raise stop


def wait_cancellably(wait, timeout=None):
    """Check for cancellation outside subprocess's locks and pipe selectors."""
    deadline = None if timeout is None else monotonic() + timeout
    while True:
        check_workload_stop()
        remaining = STOP_POLL_SECONDS if deadline is None else max(0, deadline - monotonic())
        try:
            result = wait(timeout=min(STOP_POLL_SECONDS, remaining))
        except subprocess.TimeoutExpired as error:
            check_workload_stop()
            if deadline is not None and monotonic() >= deadline:
                error.timeout = timeout
                raise
        else:
            check_workload_stop()
            return result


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
    lookup_errors = {}
    unknown_state = set()
    darwin = isinstance(sampler.platform, DarwinProcesses)

    def record_lookup_error(error):
        lookup_errors.setdefault((type(error), error.pid, error.errno), error)
        if isinstance(error, DarwinProcessStateError):
            unknown_state.add(error.pid)

    def raise_drain_errors(*terminal_errors):
        errors = (*lookup_errors.values(), *terminal_errors)
        if len(errors) > 1:
            raise DrainFailure(errors)
        if errors:
            raise errors[0]

    def denied_darwin_group_exited():
        incomplete = False

        def record_group_error(error):
            nonlocal incomplete
            incomplete = True
            record_lookup_error(error)

        # A group can disappear just before Popen can reap its launcher.
        # Allow one cleanup poll for confirmation of that transition.
        for retry in (True, False):
            incomplete = False
            if sampler.group_alive(child.pid, on_lookup_error=record_group_error, include_unknown=False):
                return False
            if child.poll() is not None and not incomplete:
                return True
            if retry:
                sleep(STOP_POLL_SECONDS)
        return False

    if lookup_error is not None:
        record_lookup_error(lookup_error)

    # The group survives its launcher. Also find tests that detached from
    # the group but still run from one of this workload's target directories.
    # A failed lookup cannot erase the group of an unreaped child or other
    # positive evidence of ownership. Do not wait on uncertain liveness
    # indefinitely after sending SIGKILL.
    signalled = set()
    signalled_reaped_group = False
    while True:
        root_pid = child.pid if child.poll() is None else None
        unknown_state.clear()
        known_group = root_pid is not None and darwin
        members = [pid for pid, _ in sampler.members(root_pid, targets(), on_lookup_error=record_lookup_error)
                   if not (known_group and pid == root_pid) and (pid not in unknown_state or pid not in signalled)]
        group_alive = known_group or sampler.group_alive(
            child.pid, on_lookup_error=record_lookup_error, include_unknown=not signalled_reaped_group,
        )
        if not members and root_pid is None and not group_alive:
            raise_drain_errors()
            return
        denied = []
        if group_alive:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            except PermissionError as error:
                if darwin:
                    exited = denied_darwin_group_exited()
                else:
                    exited = child.poll() is not None and not sampler.group_alive(
                        child.pid, on_lookup_error=record_lookup_error,
                    )
                if not exited:
                    if not darwin:
                        raise_drain_errors(error)
                    denied.append(error)
            if root_pid is None:
                signalled_reaped_group = True
        for pid in members:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            except PermissionError as error:
                if not darwin:
                    raise
                denied.append(PermissionError(error.errno, f"Could not signal workload PID {pid}: {error.strerror}"))
            if pid in unknown_state:
                signalled.add(pid)
        if denied:
            # Finish this list of confirmed members, then stop with cleanup unconfirmed.
            raise_drain_errors(*denied)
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

    try:
        with track_stop() as pending:
            with guarded_workload(lock, pending, command, targets, kwargs) as child:
                yield child
    except WorkloadInterrupted:
        lock.preserve_inherited_lock = True
        raise


def own_workload_process(stack, process):
    if not isinstance(process, POPEN):
        return stack.enter_context(process)
    # Drain owns waiting. If it fails, close the pipes and reap only if the
    # launcher has exited. Popen.__exit__ would wait for a live launcher.
    stack.callback(process.poll)
    for stream in (process.stdin, process.stderr, process.stdout):
        if stream is not None:
            stack.callback(stream.close)
    return process


@contextmanager
def guarded_workload(lock, pending, command, targets, kwargs):
    enclosing = CURRENT_STOP.get()

    def current_stop():
        return pending() or (enclosing() if enclosing is not None else None)

    token = CURRENT_STOP.set(current_stop)
    try:
        check_workload_stop()
        with ExitStack() as stack:
            confirmation = None
            if sys.platform == "linux" and targets:
                # A separate reaper for every coverage workload keeps overlapping
                # invocations isolated even after their own launchers exit.
                # The pipe confirms cleanup and that the supervisor's status
                # can be attributed to the workload.
                read_fd, write_fd = os.pipe()
                confirmation = stack.enter_context(os.fdopen(read_fd, "rb"))
                with os.fdopen(write_fd, "wb"):
                    wrapper = [
                        sys.executable, "-B", __file__, str(lock.fd), str(write_fd), str(len(targets)),
                        *(str(target) for target in targets), *command,
                    ]
                    process = own_workload_process(stack, subprocess.Popen(
                        wrapper, start_new_session=True, pass_fds=(lock.fd, write_fd), **kwargs,
                    ))
                process.args = command
            else:
                sampler = WorkloadProcesses()
                process = own_workload_process(stack, subprocess.Popen(
                    command, start_new_session=True, pass_fds=(lock.fd,), **kwargs,
                ))
            process.workload_exit_confirmed = confirmation is None
            lock.undrained_workloads += 1
            interruption = None
            wait = process.wait
            # Use the unmodified wait once cleanup takes responsibility for
            # stopping the child and confirming its exit.
            if isinstance(process, POPEN):
                process.wait = lambda timeout=None: wait_cancellably(wait, timeout)
            try:
                check_workload_stop()
                yield process
            except WorkloadInterrupted as error:
                # A nested workload can receive the signal while this one is running.
                interruption = error
            finally:
                process.wait = wait
                try:
                    if confirmation is None:
                        drain(process, sampler, lambda: targets)
                    else:
                        if process.poll() is None:
                            process.terminate()
                        process.wait()
                        if not confirmation.read(1):
                            raise OSError("Linux workload supervisor did not finish cleanup.")
                        process.workload_exit_confirmed = True
                except OSError as error:
                    if interruption is not None and interruption is not pending():
                        raise interruption.with_failure(error) from error
                    raise
                if process.returncode < 0:
                    # A compiler in a separate group can outlive its launcher.
                    # It retains the lock through its inherited descriptor.
                    lock.preserve_inherited_lock = True
                lock.undrained_workloads -= 1
                if interruption is not None:
                    raise interruption
    finally:
        CURRENT_STOP.reset(token)


def run(command, *, check=False, capture_output=False, **kwargs):
    if CURRENT_LOCK.get() is None:
        return subprocess.run(command, check=check, capture_output=capture_output, **kwargs)
    if capture_output:
        kwargs.update(stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    result = None
    try:
        with workload(command, **kwargs) as child:
            stdout, stderr = wait_cancellably(child.communicate)
            result = subprocess.CompletedProcess(command, child.returncode, stdout, stderr)
    except OSError as error:
        if result is None or not result.returncode or not child.workload_exit_confirmed:
            raise
        failure = subprocess.CalledProcessError(result.returncode, result.args, result.stdout, result.stderr)
        if isinstance(error, WorkloadInterrupted):
            raise error.with_failure(failure) from error
        raise DrainFailure((error, failure)) from error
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

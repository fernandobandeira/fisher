"""Serialize mutation and coverage runs across worktrees of the same user."""

from contextlib import ExitStack, contextmanager
from contextvars import ContextVar
import codecs
import ctypes
import io
from dataclasses import dataclass
import fcntl
import json
import os
import selectors
from pathlib import Path
import signal
import subprocess
import sys
from time import monotonic, sleep

from process_memory import WorkloadProcesses


# Use a fixed system temp location so different TMPDIR settings still share the lock.
LOCK_PATH = Path("/tmp") / f"fisher-heavy-check-{os.getuid()}.lock"
CURRENT_LOCK = ContextVar("heavy_check_lock", default=None)
STOP_SIGNALS = (signal.SIGHUP, signal.SIGTERM, signal.SIGINT)
CURRENT_STOP = ContextVar("heavy_check_stop", default=None)
WAIT_SECONDS = 0.1


class GuardFailure(OSError):
    def __init__(self, errors):
        self.errors = tuple(errors)
        captured = next((error for error in self.errors
                         if isinstance(error, subprocess.CalledProcessError)), None)
        self.output = captured.output if captured is not None else None
        self.stderr = captured.stderr if captured is not None else None
        super().__init__("\n".join(str(error) for error in self.errors))


class WorkloadInterrupted(InterruptedError):
    def __init__(self, signum, errors=()):
        self.signum = signum
        self.reason = f"Heavy check interrupted by signal {signum}."
        self.errors = tuple(errors)
        captured = next((error for error in self.errors
                         if isinstance(error, subprocess.CalledProcessError)), None)
        self.output = captured.output if captured is not None else None
        self.stderr = captured.stderr if captured is not None else None
        super().__init__("\n".join([self.reason, *(str(error) for error in self.errors)]))
        self.errno = next((error.errno for error in self.errors
                           if isinstance(error, OSError) and error.errno is not None), None)


def combine_errors(*errors):
    """Keep the first stop and each distinct command or cleanup failure."""
    signum = None
    failures = {}
    for error in errors:
        if error is None:
            continue
        if isinstance(error, WorkloadInterrupted) and signum is None:
            signum = error.signum
        items = error.errors if isinstance(error, (GuardFailure, WorkloadInterrupted)) else (error,)
        for item in items:
            failures.setdefault((type(item), str(item)), item)
    items = tuple(failures.values())
    if signum is not None:
        return WorkloadInterrupted(signum, items)
    if len(items) < 2:
        return items[0] if items else None
    return GuardFailure(items)


@contextmanager
def preserve_cleanup(cleanup):
    """Run cleanup without displacing an earlier failure."""
    error = None
    try:
        yield
    except Exception as caught:
        error = caught
        raise
    finally:
        try:
            cleanup()
        except Exception as caught:
            raise combine_errors(error, caught) from None


class Stop:
    signum = None
    reported = False

    def record(self, signum):
        if self.signum is None:
            self.signum = signum

    def check(self):
        if self.signum is not None:
            raise WorkloadInterrupted(self.signum)


@contextmanager
def stop_signals(*, report=True, failure=None):
    """Share an accepted stop across overlapping workloads and finish restoration."""
    stop = CURRENT_STOP.get() or Stop()
    token = CURRENT_STOP.set(stop)

    def accept(signum, _frame):
        stop.record(signum)

    handlers = {}
    error = None
    try:
        for signum in STOP_SIGNALS:
            handlers[signum] = signal.signal(signum, accept)
        yield stop
    except Exception as caught:
        error = caught
        raise
    finally:
        try:
            for signum, handler in handlers.items():
                signal.signal(signum, handler)
        finally:
            CURRENT_STOP.reset(token)
        if report and stop.signum is not None:
            command_error = failure() if failure is not None else None
            raise combine_errors(WorkloadInterrupted(stop.signum), error, command_error) from None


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


def drain(child, sampler, targets):
    """Stop the owned group and identified members, retaining cleanup diagnostics."""
    errors = []
    speculative_group_stopped = False
    incomplete_scans = 0
    while True:
        root_pid = child.pid if child.poll() is None else None
        try:
            members = list(sampler.members(root_pid, targets(), on_lookup_error=errors.append))
            listed = True
        except OSError as error:
            errors.append(error)
            members, listed = [], False
        try:
            group_alive = sampler.group_alive(child.pid)
        except OSError as error:
            errors.append(error)
            group_alive = None

        if listed and group_alive is not None:
            incomplete_scans = 0
        else:
            incomplete_scans += 1
        if not members and root_pid is None and group_alive is False and listed:
            break

        denied = False
        # A Darwin state lookup can skip even the launcher. The unreaped
        # Popen child still identifies the group we started for it.
        known_darwin_group = (
            not speculative_group_stopped and sys.platform == "darwin" and group_alive is False
            and root_pid is not None and child.poll() is None
        )
        if group_alive or known_darwin_group or (group_alive is None and not speculative_group_stopped):
            if not group_alive:
                speculative_group_stopped = True
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            except PermissionError as error:
                try:
                    empty = not sampler.group_alive(child.pid)
                except OSError as confirmation:
                    errors.extend((signal_denial("group", child.pid, error), confirmation))
                    denied = True
                else:
                    if not empty or child.poll() is None:
                        errors.append(signal_denial("group", child.pid, error))
                        denied = True
        for pid, _ in members:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            except PermissionError as error:
                errors.append(signal_denial("member", pid, error))
                denied = True
        if denied or incomplete_scans >= 2:
            break
        sleep(0.025)
    error = combine_errors(*errors)
    if error is not None:
        raise error


def signal_denial(kind, pid, error):
    return PermissionError(error.errno, f"Could not signal {kind} PID {pid}: {error.strerror or error}")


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


def cleanup_requested(fd):
    try:
        # An owner that closes the pipe without requesting cleanup leaves
        # the supervisor running with its inherited lock.
        return os.read(fd, 1) == b"1"
    except BlockingIOError:
        return False


def supervise_linux_workload(fd, drained_fd, request_fd, targets, command):
    child = None
    observed_status = None
    confirmed = False
    stop = None
    try:
        with stop_signals(report=False) as stop:
            sampler = WorkloadProcesses(adopter_pid=adopt_workload_children())
            os.set_blocking(request_fd, False)
            requested = cleanup_requested(request_fd)
            if requested or stop.signum is not None:
                confirmed = True
                return
            child = subprocess.Popen(command, start_new_session=True, pass_fds=(fd,))
            try:
                while stop.signum is None and child.poll() is None and not cleanup_requested(request_fd):
                    reap_adopted_children(child)
                    sleep(0.025)
            finally:
                # Record Cargo's result before any guard-initiated termination.
                observed_status = child.poll()
                drain(child, sampler, lambda: targets)
                reap_adopted_children(child)
                confirmed = True
    finally:
        if stop is not None:
            completion = [
                child is not None, confirmed, observed_status if confirmed else None, stop.signum,
                child is not None and child.returncode is not None and child.returncode < 0,
            ]
            try:
                os.write(drained_fd, json.dumps(completion).encode("ascii") + b"\n")
            except BrokenPipeError:
                # The coverage owner died. Our inherited lock closes at exit.
                pass
    # Preserve the process-wait result for callers of the raw handle. The
    # owner uses the private record, never this result, to diagnose Cargo.
    if observed_status is not None and observed_status < 0:
        number = -observed_status
        if number != signal.SIGKILL:
            signal.signal(number, signal.SIG_DFL)
        os.kill(os.getpid(), number)
    return observed_status


class ActiveWorkload:
    def __init__(self, child, stop, confirmation):
        self.child = child
        self.stop = stop
        self.direct = self.confirmed = confirmation is None
        self.requested_result = False
        self.status = None
        self.output = self.error_output = None

    def __getattr__(self, name):
        return getattr(self.child, name)

    @property
    def returncode(self):
        return self.child.returncode if self.direct else self.status

    def wait(self, timeout=None):
        deadline = monotonic() + timeout if timeout is not None else None
        while True:
            remaining = WAIT_SECONDS if deadline is None else max(0, min(WAIT_SECONDS, deadline - monotonic()))
            try:
                status = self.child.wait(timeout=remaining)
                self.requested_result = True
                if self.direct:
                    self.status = status
                return status
            except subprocess.TimeoutExpired:
                self.stop.check()
                if deadline is not None and monotonic() >= deadline:
                    raise

    def communicate(self):
        while True:
            try:
                self.output, self.error_output = self.child.communicate(timeout=WAIT_SECONDS)
                self.requested_result = True
                if self.direct:
                    self.status = self.child.returncode
                return self.output, self.error_output
            except subprocess.TimeoutExpired:
                self.stop.check()

    def failure(self):
        if self.confirmed and self.status and (self.direct or self.requested_result or self.stop.signum is not None):
            return subprocess.CalledProcessError(self.status, self.args, self.output, self.error_output)
        return None

    def stderr_lines(self):
        """Read available pipe bytes without waiting for a whole line."""
        stream = self.child.stderr
        if stream is None:
            return
        decoder = io.IncrementalNewlineDecoder(
            codecs.getincrementaldecoder(stream.encoding)(errors=stream.errors), translate=True,
        )
        pending = ""
        with selectors.DefaultSelector() as ready:
            ready.register(stream, selectors.EVENT_READ)
            while True:
                self.stop.check()
                if not ready.select(WAIT_SECONDS):
                    continue
                self.stop.check()
                data = os.read(stream.fileno(), 65536)
                pending += decoder.decode(data, final=not data)
                while "\n" in pending:
                    line, pending = pending.split("\n", 1)
                    yield line + "\n"
                if not data:
                    if pending:
                        yield pending
                    return


def close_process(process):
    # Popen's context manager waits even after an error. A failed drain can
    # leave an unconfirmed launcher alive, so only reap an available exit.
    for stream in (process.stdin, process.stdout, process.stderr):
        if stream is not None:
            stream.close()
    process.poll()


def read_completion(confirmation):
    # The supervisor has been reaped. Even with an unexpectedly open writer,
    # a partial record must fail confirmation and leave the inherited lock.
    os.set_blocking(confirmation.fileno(), False)
    try:
        data = confirmation.read(256)
        if not data or not data.endswith(b"\n"):
            return None
        started, confirmed, status, signum, preserve_lock = json.loads(data)
    except (BlockingIOError, TypeError, ValueError):
        return None
    if (type(started) is not bool or type(confirmed) is not bool or type(preserve_lock) is not bool
            or status is not None and (type(status) is not int or not started or not confirmed)
            or signum is not None and (type(signum) is not int or signum not in STOP_SIGNALS)):
        return None
    return confirmed, status, signum, preserve_lock


def confirm_workload(process, confirmation, request, stop):
    if process.poll() is None:
        try:
            os.write(request.fileno(), b"1")
        except BrokenPipeError:
            pass
    process.wait()
    completion = read_completion(confirmation)
    if completion is not None:
        confirmed, status, signum, preserve_lock = completion
        if signum is not None:
            stop.record(signum)
        if confirmed:
            return status, preserve_lock
    command = process.args
    if "--package" in command:
        package = command[command.index("--package") + 1]
        raise OSError(f"Linux workload supervisor for {package} did not finish cleanup.")
    raise OSError("Linux workload supervisor did not finish cleanup.")


@contextmanager
def workload(command, *, targets=(), **kwargs):
    """Keep the lock in the launcher and report a stop after cleanup and restoration."""
    lock = CURRENT_LOCK.get()
    if lock is None:
        with subprocess.Popen(command, **kwargs) as child:
            yield child
        return

    active = None
    with stop_signals(failure=lambda: active.failure() if active else None) as stop, ExitStack() as stack:
        confirmation = None
        if sys.platform == "linux" and targets:
            read_fd, write_fd = os.pipe()
            confirmation = stack.enter_context(os.fdopen(read_fd, "rb"))
            with os.fdopen(write_fd, "wb"):
                request_fd, send_fd = os.pipe()
                request = stack.enter_context(os.fdopen(send_fd, "wb"))
                with os.fdopen(request_fd, "rb"):
                    wrapper = [
                        sys.executable, "-B", __file__, str(lock.fd), str(write_fd), str(request_fd),
                        str(len(targets)), *(str(target) for target in targets), *command,
                    ]
                    stop.check()
                    process = subprocess.Popen(
                        wrapper, start_new_session=True, pass_fds=(lock.fd, write_fd, request_fd), **kwargs,
                    )
            process.args = command
        else:
            sampler = WorkloadProcesses()
            stop.check()
            process = subprocess.Popen(command, start_new_session=True, pass_fds=(lock.fd,), **kwargs)

        active = ActiveWorkload(process, stop, confirmation)
        lock.undrained_workloads += 1

        def cleanup():
            preserve_lock = False
            if confirmation is None:
                drain(process, sampler, lambda: targets)
            else:
                active.status, preserve_lock = confirm_workload(process, confirmation, request, stop)
                active.confirmed = True
            if preserve_lock or (process.returncode is not None and process.returncode < 0):
                # A separate compiler can still hold its inherited descriptor.
                lock.preserve_inherited_lock = True
            lock.undrained_workloads -= 1

        with preserve_cleanup(lambda: close_process(process)):
            try:
                with preserve_cleanup(cleanup):
                    stop.check()
                    yield active
            except Exception as error:
                raise combine_errors(error, active.failure()) from None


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
    fd, drained_fd, request_fd, target_count, *arguments = sys.argv[1:]
    target_count = int(target_count)
    targets = tuple(Path(path) for path in arguments[:target_count])
    sys.exit(supervise_linux_workload(int(fd), int(drained_fd), int(request_fd), targets, arguments[target_count:]))

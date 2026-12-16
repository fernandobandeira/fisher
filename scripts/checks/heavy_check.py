"""Serialize mutation and coverage runs across worktrees of the same user."""

from array import array
from contextlib import ExitStack, contextmanager
from contextvars import ContextVar
import codecs
import ctypes
import io
from dataclasses import dataclass, field
import fcntl
import json
import os
import selectors
from pathlib import Path
import signal
import subprocess
import sys
import termios
from tempfile import TemporaryFile
from time import monotonic, sleep
from typing import NamedTuple, Optional, Union

from process_memory import WorkloadProcesses


# Use a fixed system temp location so different TMPDIR settings still share the lock.
LOCK_PATH = Path("/tmp") / f"fisher-heavy-check-{os.getuid()}.lock"
CURRENT_LOCK = ContextVar("heavy_check_lock", default=None)
STOP_SIGNALS = (signal.SIGHUP, signal.SIGTERM, signal.SIGINT)
CURRENT_STOP = ContextVar("heavy_check_stop", default=None)
WAIT_SECONDS = 0.1
COMPLETION_BYTES = 4096
STDERR_CHUNK = 65536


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
    completions: list = field(default_factory=list)

    def check_stop(self, stop):
        for completion in self.completions:
            completion.record_stop(stop)
        stop.check()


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
    except OSError as error:
        raise OSError(error.errno, "Could not reap adopted workload children: "
                      + (error.strerror or str(error))) from error


def cleanup_requested(fd):
    try:
        # An owner that closes the pipe without requesting cleanup leaves
        # the supervisor running with its inherited lock.
        return os.read(fd, 1) == b"1"
    except BlockingIOError:
        return False


def write_completion(fd, details_fd, completion, failure):
    def frame(detail):
        return json.dumps([*completion, detail], ensure_ascii=False).encode("utf-8", "replace") + b"\n"

    data = frame(failure)
    if len(data) > COMPLETION_BYTES:
        try:
            if details_fd is None:
                raise OSError("missing diagnostic file")
            detail = failure.encode("utf-8", "replace")
            with os.fdopen(details_fd, "wb", closefd=False) as stream:
                stream.write(detail)
            data = frame(len(detail))
        except OSError as error:
            detail = "Could not store complete supervisor diagnostics"
            if error.errno is not None:
                detail += f" (errno {error.errno})"
            first_line = failure.partition("\n")[0][:256]
            data = frame(detail + ". " + first_line)
    try:
        os.write(fd, data)
    except BrokenPipeError:
        # The owner left. Its stderr pipe may have no reader for diagnostics.
        pass


def supervise_linux_workload(fd, drained_fd, request_fd, targets, command, *, details_fd=None, stderr=None):
    child = None
    observed_status = None
    confirmed = False
    stop = None
    failure = None
    try:
        with stop_signals(report=False) as stop:
            sampler = WorkloadProcesses(adopter_pid=adopt_workload_children())
            os.set_blocking(request_fd, False)
            requested = cleanup_requested(request_fd)
            if requested or stop.signum is not None:
                confirmed = True
                return
            child = subprocess.Popen(command, start_new_session=True, pass_fds=(fd,), stderr=stderr)

            def cleanup():
                nonlocal confirmed, observed_status
                # Record Cargo's result before any guard-initiated termination.
                with preserve_cleanup(lambda: reap_adopted_children(child)):
                    observed_status = child.poll()
                    drain(child, sampler, lambda: targets)
                confirmed = True

            with preserve_cleanup(cleanup):
                while stop.signum is None and child.poll() is None and not cleanup_requested(request_fd):
                    reap_adopted_children(child)
                    sleep(0.025)
    except (OSError, ValueError) as error:
        failure = str(error) or type(error).__name__
    finally:
        if stop is not None:
            completion = [
                child is not None, confirmed, observed_status if confirmed else None, stop.signum,
                child is not None and child.returncode is not None and child.returncode < 0,
            ]
            write_completion(drained_fd, details_fd, completion, failure)
    if failure is not None:
        return 1
    # Preserve the process-wait result for callers of the raw handle. The
    # owner uses the private record, never this result, to diagnose Cargo.
    if observed_status is not None and observed_status < 0:
        number = -observed_status
        if number != signal.SIGKILL:
            signal.signal(number, signal.SIG_DFL)
        os.kill(os.getpid(), number)
    return observed_status


class FinishWorkloadIO(Exception):
    """Let finalization report a terminal supervisor failure despite a held pipe."""


class StderrFragment(str):
    """Text from a terminal read that may end inside a compiler command."""


def available_stderr(fd):
    """Read at most the bytes currently queued, even if a writer keeps writing."""
    os.set_blocking(fd, False)
    count = array("i", [0])
    try:
        fcntl.ioctl(fd, termios.FIONREAD, count, True)
    except OSError:
        # Preserve a ready chunk even when the descriptor cannot report a count.
        count[0] = STDERR_CHUNK
    remaining = count[0]
    while remaining > 0:
        try:
            data = os.read(fd, min(remaining, STDERR_CHUNK))
        except BlockingIOError:
            return
        if not data:
            return
        remaining -= len(data)
        yield data


class ActiveWorkload:
    def __init__(self, child, lock, stop, completion):
        self.child = child
        self.lock = lock
        self.stop = stop
        self.completion = completion
        self.direct = self.confirmed = completion is None
        self.requested_result = False
        self.status = None
        self.output = self.error_output = None

    def __getattr__(self, name):
        return getattr(self.child, name)

    @property
    def returncode(self):
        return self.child.returncode if self.direct else self.status

    def check_io(self):
        self.lock.check_stop(self.stop)
        completion = self.completion
        if completion is None:
            return
        result = completion.result
        if result is None and self.child.poll() is not None:
            # Read again after observing exit in case publication raced the scan.
            result = completion.record_stop(self.stop)
            self.stop.check()
            if result is None:
                completion.invalid = True
                raise FinishWorkloadIO
        if result is not None and not result.confirmed:
            raise FinishWorkloadIO

    def wait(self, timeout=None):
        deadline = monotonic() + timeout if timeout is not None else None
        while True:
            self.check_io()
            remaining = WAIT_SECONDS if deadline is None else max(0, min(WAIT_SECONDS, deadline - monotonic()))
            try:
                status = self.child.wait(timeout=remaining)
            except subprocess.TimeoutExpired:
                if deadline is not None and monotonic() >= deadline:
                    self.check_io()
                    raise
                continue
            self.requested_result = True
            if self.direct:
                self.status = status
            self.lock.check_stop(self.stop)
            return status

    def communicate(self):
        while True:
            self.check_io()
            try:
                self.output, self.error_output = self.child.communicate(timeout=WAIT_SECONDS)
            except subprocess.TimeoutExpired as error:
                self.output, self.error_output = error.output, error.stderr
                continue
            self.requested_result = True
            if self.direct:
                self.status = self.child.returncode
            self.lock.check_stop(self.stop)
            return self.output, self.error_output

    def failure(self):
        if self.direct or self.requested_result or self.stop.signum is not None:
            return self.observed_failure()
        return None

    def observed_failure(self):
        if self.confirmed and self.status:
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
        fd = stream.fileno()
        pending = ""

        def lines(data):
            nonlocal pending
            *complete, pending = (pending + decoder.decode(data, final=not data)).split("\n")
            for line in complete:
                yield line + "\n"

        with selectors.DefaultSelector() as ready:
            ready.register(stream, selectors.EVENT_READ)
            try:
                while True:
                    self.check_io()
                    if not ready.select(WAIT_SECONDS):
                        continue
                    self.check_io()
                    data = os.read(fd, STDERR_CHUNK)
                    yield from lines(data)
                    if not data:
                        if pending:
                            yield pending
                        return
            except (FinishWorkloadIO, WorkloadInterrupted):
                if self.completion is not None:
                    for data in available_stderr(fd):
                        yield from lines(data)
                    yield from lines(b"")
                    if pending:
                        yield StderrFragment(pending)
                raise


def close_process(process):
    # Popen's context manager waits even after an error. A failed drain can
    # leave an unconfirmed launcher alive, so only reap an available exit.
    for stream in (process.stdin, process.stdout, process.stderr):
        if stream is not None:
            stream.close()
    process.poll()


class SupervisorResult(NamedTuple):
    confirmed: bool
    status: Optional[int]
    signum: Optional[int]
    preserve_lock: bool
    failure: Optional[Union[str, int]]


class SupervisorCompletion:
    """Cache a private report shared by launch checkpoints and final cleanup."""

    def __init__(self, pipe, details=None):
        self.pipe = pipe
        self.details = details
        self.partial = bytearray()
        self.result = None
        self.invalid = False
        self.read_error = None
        os.set_blocking(pipe.fileno(), False)

    def read(self):
        if self.result is not None or self.invalid:
            return self.result
        try:
            data = self.pipe.read(COMPLETION_BYTES + 1 - len(self.partial))
        except BlockingIOError:
            return None
        except OSError as error:
            self.read_error = error
            self.invalid = True
            return None
        if not data:
            return None
        self.partial.extend(data)
        if len(self.partial) > COMPLETION_BYTES:
            self.invalid = True
        elif b"\n" in self.partial:
            self.result = self.parse()
            self.invalid = self.result is None
        return self.result

    def parse(self):
        try:
            if not self.partial.endswith(b"\n") or self.partial.count(b"\n") != 1:
                return None
            started, confirmed, status, signum, preserve_lock, failure = json.loads(self.partial)
        except (TypeError, ValueError):
            return None
        if (type(started) is not bool or type(confirmed) is not bool or type(preserve_lock) is not bool
                or status is not None and (type(status) is not int or not started or not confirmed)
                or signum is not None and (type(signum) is not int or signum not in STOP_SIGNALS)
                or failure is not None and not (
                    isinstance(failure, str) and failure or type(failure) is int and failure > 0
                )):
            return None
        return SupervisorResult(confirmed, status, signum, preserve_lock, failure)

    def record_stop(self, stop):
        result = self.read()
        if result is not None and result.signum is not None:
            stop.record(result.signum)
        return result

    def failure_text(self, failure):
        if type(failure) is not int:
            return failure
        try:
            if self.details is None or os.fstat(self.details.fileno()).st_size != failure:
                raise OSError("incomplete diagnostic file")
            self.details.seek(0)
            data = self.details.read(failure)
            if len(data) != failure:
                raise OSError("incomplete diagnostic file")
            return data.decode("utf-8")
        except (OSError, UnicodeError) as error:
            return f"Could not read complete supervisor diagnostics: {error}"


def confirm_workload(process, completion, request, stop):
    if process.poll() is None:
        try:
            os.write(request.fileno(), b"1")
        except BrokenPipeError:
            pass
    raw_status = process.wait()
    command = process.args
    supervisor = "Linux workload supervisor"
    if "--package" in command:
        supervisor += " for " + command[command.index("--package") + 1]
    result = completion.record_stop(stop)
    failure = None
    if result is not None:
        if result.failure is not None:
            failure = OSError(f"{supervisor} failed: {completion.failure_text(result.failure)}")
        elif result.confirmed and raw_status != (result.status if result.status is not None else 0):
            failure = OSError(f"{supervisor} exited unexpectedly with status {raw_status}.")
        if result.confirmed:
            return result.status, result.preserve_lock, failure
    raise combine_errors(failure, completion.read_error, OSError(f"{supervisor} did not finish cleanup."))


@contextmanager
def workload(command, *, targets=(), observe=None, supervisor_stderr=None, **kwargs):
    """Keep the lock in the launcher and report a stop after cleanup and restoration."""
    lock = CURRENT_LOCK.get()
    if lock is None:
        with subprocess.Popen(command, **kwargs) as child:
            yield child
        return

    active = None
    with stop_signals(failure=lambda: active.failure() if active else None) as stop, ExitStack() as stack:
        completion = None
        if sys.platform == "linux" and targets:
            read_fd, write_fd = os.pipe()
            confirmation = stack.enter_context(os.fdopen(read_fd, "rb"))
            with os.fdopen(write_fd, "wb"):
                details = stack.enter_context(TemporaryFile())
                completion = SupervisorCompletion(confirmation, details)
                request_fd, send_fd = os.pipe()
                request = stack.enter_context(os.fdopen(send_fd, "wb"))
                with os.fdopen(request_fd, "rb"):
                    stderr_fd = supervisor_stderr.fileno() if supervisor_stderr is not None else -1
                    descriptors = (lock.fd, write_fd, request_fd, details.fileno())
                    if stderr_fd >= 0:
                        descriptors += (stderr_fd,)
                    wrapper = [
                        sys.executable, "-B", __file__, str(lock.fd), str(write_fd), str(request_fd),
                        str(details.fileno()), str(stderr_fd), str(len(targets)),
                        *(str(target) for target in targets), *command,
                    ]
                    lock.check_stop(stop)
                    process = subprocess.Popen(
                        wrapper, start_new_session=True,
                        pass_fds=descriptors, **kwargs,
                    )
            process.args = command
            lock.completions.append(completion)
            stack.callback(lock.completions.remove, completion)
        else:
            sampler = WorkloadProcesses()
            lock.check_stop(stop)
            process = subprocess.Popen(command, start_new_session=True, pass_fds=(lock.fd,), **kwargs)

        active = ActiveWorkload(process, lock, stop, completion)
        lock.undrained_workloads += 1

        def cleanup():
            preserve_lock = False
            failure = None
            try:
                if completion is None:
                    drain(process, sampler, lambda: targets)
                else:
                    active.status, preserve_lock, failure = confirm_workload(process, completion, request, stop)
                    active.confirmed = True
                if preserve_lock or (process.returncode is not None and process.returncode < 0):
                    # A separate compiler can still hold its inherited descriptor.
                    lock.preserve_inherited_lock = True
                lock.undrained_workloads -= 1
                if failure is not None:
                    raise failure
            except OSError as error:
                if observe is not None:
                    observe(error, defer=True)
                raise
            finally:
                if observe is not None:
                    observe(active.observed_failure())

        with preserve_cleanup(lambda: close_process(process)):
            try:
                with preserve_cleanup(cleanup):
                    # Piped Linux coverage starts with stderr_lines, which checks
                    # the stop and replays the finite bytes already queued.
                    if completion is None or supervisor_stderr is None or process.stderr is None:
                        stop.check()
                    try:
                        yield active
                    except FinishWorkloadIO:
                        # Finalization owns status attribution and cleanup diagnostics.
                        pass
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


def linux_workload_entry(fd, drained_fd, request_fd, details_fd, stderr_fd, targets, command):
    with ExitStack() as stack:
        launcher_stderr = None
        if stderr_fd >= 0:
            # A traceback can follow the private report. Keep the helper's stderr
            # independent of any full or held launcher pipe during the owner's reap.
            try:
                launcher_stderr = os.dup(2)
                stack.callback(os.close, launcher_stderr)
                os.dup2(stderr_fd, 2)
            finally:
                os.close(stderr_fd)
        return supervise_linux_workload(
            fd, drained_fd, request_fd, targets, command, details_fd=details_fd, stderr=launcher_stderr,
        )


if __name__ == "__main__":
    fd, drained_fd, request_fd, details_fd, stderr_fd, target_count, *arguments = sys.argv[1:]
    target_count = int(target_count)
    targets = tuple(Path(path) for path in arguments[:target_count])
    sys.exit(linux_workload_entry(
        int(fd), int(drained_fd), int(request_fd), int(details_fd), int(stderr_fd), targets, arguments[target_count:],
    ))

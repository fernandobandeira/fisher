"""Process-free subprocess, signal, and libproc fixtures for the guard check."""

from array import array
from collections import Counter
from dataclasses import replace
from contextlib import ExitStack, contextmanager, redirect_stderr, redirect_stdout
import ctypes
import errno
import fcntl
from functools import partial
import importlib.machinery
import importlib.util
import json
from io import StringIO, TextIOBase
import os
from pathlib import Path
import select
import selectors
import signal
import subprocess
import sys
import termios
import traceback
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import Mock, patch

TERM = signal.SIGTERM
LOG_LINES = ("fixture search first", "fixture search middle", "fixture search last")
OUTPUT = ("fixture captured stdout", "fixture captured stderr")
TERMINATING = {signal.SIGTERM, signal.SIGKILL, signal.SIGINT, signal.SIGHUP}
PUBLISHED = {"published", "published-between"}
REQUESTS = {"caller-drain", "request-live", "request-pending"}
OUTER = {"outer-stop", "outer-peer", "floor", "floor-stop"}
BOTH_EXITS = {"both-exits", "both-unwind", "both-late"}
QUOTE_PEER = {"quote-cleanup", "quote-late"}
QUOTE_SEARCH = {"quote-search", "quote-search-exit"}
LOOKUP_ORDER = {"lookup-order", "lookup-outer"}
DENIAL_CLUSTER = {"denials", "denials-stop"}
ACTIVE_SEARCH = {"active-search", "active-search-failure"}
ACTIVE_OVERLAP = {"overlap-success", "overlap-failure"}
ACTIVE_DENIED = {"active-denied", "terminal-denied"}
ACTIVE_ROWS = ACTIVE_SEARCH | ACTIVE_OVERLAP | ACTIVE_DENIED
STDERR_TRACE = {"stderr-trace", "stderr-trace-stop"}
STDERR_ROWS = {"stderr-ready", "stderr-partial"} | STDERR_TRACE
STDERR_COMPILER = ("error[E0308]: mismatched types", "expected u8, found bool")
PIPE_SELECT = select.select
POSTLAUNCH_ROWS = {"postlaunch-missing", "postlaunch-error", "postlaunch-confirmed", "first-read-confirmed"}
OUTER.update(STDERR_ROWS | POSTLAUNCH_ROWS)
MEMBER_DENIAL = DENIAL_CLUSTER | ACTIVE_DENIED
SUPERVISOR_ERRORS = DENIAL_CLUSTER | {"final-reap", "read-error", "raw-mismatch"}
WATCH_DIAGNOSTICS = {"watch-one", "watch-killed"}
DIAGNOSTIC_COVERAGE = BOTH_EXITS | QUOTE_PEER | QUOTE_SEARCH | LOOKUP_ORDER | SUPERVISOR_ERRORS
OUTER.update(DIAGNOSTIC_COVERAGE)
MONITORED_LINUX = PUBLISHED | REQUESTS | MEMBER_DENIAL | ACTIVE_ROWS | {"reap-error", "final-reap"}
LIST_CAPTURE = {"command-list", "command-list-stop", "cancelled-list"}
PEER_SETUP = {"prepare-peer", "between-peers"}


class FixtureError(Exception):
    pass


class BlockedOperation(Exception):
    """An operation required an event that the fixture deliberately withholds."""


class SimulationLimit(Exception):
    """The schedule ran out of virtual time without an observed outcome."""


class VirtualClock:
    # A fixture horizon, never a guard deadline or a passing threshold.
    HORIZON = 10.0

    def __init__(self, world):
        self.world = world
        self.now = 0.0

    def sleep(self, seconds):
        self.now += max(0.001, seconds)
        if self.now >= self.HORIZON:
            if self.world.forced_unwind is None:
                self.world.forced_unwind = "virtual clock exhausted"
                self.world.trace.append("budget-exhausted")
            raise SimulationLimit(self.world.forced_unwind)


@contextmanager
def guard_budget(world):
    """Bound Python guard execution without an elapsed-time requirement."""
    targets = {str(Path(mod.__file__).resolve()) for mod in (world.g.h, world.g.c, world.g.w, world.g.m, world.g.pm)}
    remaining = 200_000
    previous = sys.gettrace()

    def count(frame, event, _arg):
        nonlocal remaining
        if event == "line":
            remaining -= 1
            if remaining == 0:
                world.forced_unwind = world.forced_unwind or "guard Python execution budget exhausted"
                raise SimulationLimit(world.forced_unwind)
        return count

    def enter(frame, event, _arg):
        if event == "call" and frame.f_code.co_filename in targets:
            return count
        return None

    try:
        sys.settrace(enter)
        yield
    finally:
        sys.settrace(previous)


def load_guard(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    loader.exec_module(module)
    return module


class Guards:
    def __init__(self, scripts):
        for module, name in (("pm", "process_memory.py"), ("h", "heavy_check.py"),
                             ("order", "mutation_order.py"), ("w", "mutation_watchdog.py"),
                             ("c", "check-coverage"), ("m", "check-mutants")):
            setattr(self, module, load_guard(Path(name).stem.replace("-", "_"), scripts / name))
        self.linux_reap = self.h.reap_adopted_children
        self.heavy_drain = self.h.drain
        self.watch_drain = self.w.drain


class SignalTable:
    def __init__(self, world):
        self.world = world
        self.default = {number: partial(self.old_handler) for number in (signal.SIGHUP, TERM, signal.SIGINT)}
        self.handlers = dict(self.default)
        self.history = {number: [] for number in self.default}
        self.previous_calls = 0
        self.in_handler = False
        self.raised = []
        self.last_escape = None
        self.reentered = []

    def __getattr__(self, name):
        return getattr(signal, name)

    def old_handler(self, _number, _frame):
        self.previous_calls += 1

    def signal(self, number, callback):
        old = self.handlers[number]
        world = self.world
        history = self.history[number]
        restoring = bool(history) and callback == history[-1]
        if restoring:
            if world.case.stop == "outer-restore" and old != self.default[number] and callback == self.default[number]:
                world.deliver("outer-restore", phase={"next": number.name, "depth": self.depths()})
            if world.children and world.restore_matches():
                depths = self.depths()
                if world.case.stop == "restore":
                    world.deliver("restore", phase={
                        "next": number.name, "depth": depths,
                        "children": [(child.label, child.returncode, child.reaped) for child in world.children],
                    })
            history.pop()
        else:
            history.append(old)
        self.handlers[number] = callback
        if restoring and number == signal.SIGHUP and world.children and world.restore_matches():
            world.deliver("partial", phase={"last": number.name, "depth": self.depths()})
        if number == TERM and not restoring and callback != self.default[TERM]:
            world.deliver("handler-install")
        return old

    def depths(self):
        return {number.name: len(self.history[number]) for number in self.default}

    def dispatch(self):
        if self.world.kind != "inner":
            self.world.owner_signal_calls.append(int(TERM))
        self.in_handler = True
        try:
            self.handlers[TERM](TERM, None)
        except BaseException as error:
            self.last_escape = error
            self.raised.append(type(error).__name__ + ": " + str(error))
            raise
        finally:
            self.in_handler = False

    def api_called(self, operation):
        if self.in_handler:
            self.reentered.append(operation)


class Facade:
    def __init__(self, base, **overrides):
        self.base = base
        self.__dict__.update(overrides)

    def __getattr__(self, name):
        return getattr(self.base, name)


class Child:
    def __init__(self, world, label, argv, pid, status, initial, kwargs):
        self.world = world
        self.label = label
        self.args = argv
        self.pid = pid
        self.status = status
        self._returncode = status if initial else None
        self.pending_exit = None
        self.ack = None
        self.ack_fd = None
        self.request_fd = None
        self.details_fd = None
        self.supervisor_stderr_fd = None
        self.requested_cleanup = False
        self.cleanup_started = False
        self.partial_writer = None
        self.unbounded_cleanup_waits = []
        self.reaped = False
        self.poisoned = False
        self.wait_lock = False
        self.forwarded = []
        self.text = bool(kwargs.get("text") or kwargs.get("encoding") or kwargs.get("universal_newlines"))
        self.capture_wait_pending = False
        self.stdin = StringIO() if kwargs.get("stdin") == subprocess.PIPE else None
        self.stdout = StringIO(OUTPUT[0]) if kwargs.get("stdout") == subprocess.PIPE else None
        self.stderr = StringIO(OUTPUT[1]) if kwargs.get("stderr") == subprocess.PIPE else None

    @property
    def streams_closed(self):
        return all(stream is None or stream.closed for stream in (self.stdin, self.stdout, self.stderr))

    @property
    def returncode(self):
        return self._returncode

    @returncode.setter
    def returncode(self, status):
        self._returncode = status
        if status is not None:
            self.finish_confirmation()

    @property
    def exited(self):
        return self.returncode is not None or self.pending_exit is not None

    def offer_exit(self, status):
        if not self.exited:
            self.pending_exit = status

    def reap_if_available(self):
        if self.pending_exit is not None:
            status, self.pending_exit = self.pending_exit, None
            self.returncode = status
        if self.returncode is not None:
            self.reaped = True
        return self.returncode

    def finish_confirmation(self):
        if self.ack_fd is None:
            return
        fd, self.ack_fd = self.ack_fd, None
        try:
            if self.world.case.name == "partial-confirm":
                data = b"[true,true,67,null,false,null]"
                os.write(fd, data)
                if self.world.case.input == "incomplete67-open":
                    self.partial_writer = os.dup(fd)
                self.world.partial_event = (self.label, self.returncode, data.hex(), self.partial_writer is not None)
                return
            if self.ack:
                try:
                    status = None if self.requested_cleanup else self.status
                    message = [True, True, status, None, self.returncode < 0, None]
                    os.write(fd, json.dumps(message).encode("ascii") + b"\n")
                except BrokenPipeError:
                    pass
            self.world.confirmation_events.append((self.label, "closed", self.ack, self.returncode))
        finally:
            os.close(fd)
            if self.request_fd is not None:
                os.close(self.request_fd)
                self.request_fd = None

    def __enter__(self):
        self.world.active_children.append(self)
        return self

    def __exit__(self, *_exc):
        try:
            for stream in (self.stdin, self.stdout, self.stderr):
                if stream is not None:
                    stream.close()
            self.wait()
        finally:
            if self in self.world.active_children:
                self.world.active_children.remove(self)

    def poll(self):
        self.world.tick("poll:" + self.label)
        if self.label in self.world.pending_review_inner and self.world.case.name not in REQUESTS | PUBLISHED | ACTIVE_ROWS:
            self.world.run_review_supervisor(self)
        self.world.polling = self.label
        if self.world.case.name == "forward" and self.label == "supervisor" and not self.exited:
            self.world.deliver("active", self.label, phase={"boundary": "poll", "supervisor_live": True})
        if self.world.drain_context is not None:
            child, watchdog = self.world.drain_context
            if child is self:
                if watchdog:
                    self.world.deliver_watchdog_drain()
                else:
                    self.world.cleanup_point()
        if self.poisoned:
            return None
        return self.reap_if_available()

    def wait(self, timeout=None):
        w = self.world
        w.tick("wait:" + self.label)
        if (w.kind != "inner" and self.label in w.pending_review_inner and self.label == w.active_peer
                and w.case.name in ACTIVE_SEARCH | ACTIVE_OVERLAP):
            if timeout is None:
                w.block("untimed wait on an active peer without a cleanup request")
            if w.case.name in ACTIVE_OVERLAP and w.ordinary_wait_expired:
                w.run_review_supervisor(self)
                w.trace.append("natural-peer-exit:" + self.label)
            else:
                w.publish_active(self, "timed wait")
                w.ordinary_wait_expired = w.case.name in ACTIVE_OVERLAP
                w.clock.sleep(timeout)
                raise subprocess.TimeoutExpired(self.args, timeout)
        if self.label in w.pending_review_inner:
            if w.case.name in REQUESTS:
                w.block("owner waited on live search without requesting cleanup")
            w.run_review_supervisor(self)
        point = w.case.stop
        if self.capture_wait_pending:
            self.capture_wait_pending = False
            w.deliver("wait-recorded", phase={"boundary": "final wait", "status": self.returncode,
                                               "captured": self.read_capture})
        if w.case.name == "forward" and self.label == "supervisor" and not self.exited:
            w.deliver("active", self.label, phase={
                "boundary": "wait" if timeout is None else "timed wait", "supervisor_live": True,
            })
        if point in {"wait-before-lock", "wait-with-lock"} and not w.delivered:
            self.wait_lock = point == "wait-with-lock"
            try:
                w.deliver(point)
            except BaseException:
                self.poisoned = self.wait_lock
                raise
            finally:
                self.wait_lock = False
        if self.label == "supervisor" and w.case.name == "path":
            if timeout is not None and not w.delivered:
                w.deliver("active", self.label)
                w.clock.sleep(timeout)
                raise subprocess.TimeoutExpired(self.args, timeout)
            return w.run_mock_supervisor(self)
        if point in {"active", "active-and-replay"} and not w.delivered and w.kind in {"coverage", "loss", "wrapper"}:
            w.deliver("active", self.label)
        if not self.poisoned:
            self.reap_if_available()
        if self.poisoned or (not self.exited and w.holds_wait(self)):
            if timeout is not None:
                w.clock.sleep(timeout)
                raise subprocess.TimeoutExpired(self.args, timeout)
            if self.returncode is None and (self.cleanup_started or w.accepted_at is not None):
                self.unbounded_cleanup_waits.append(self.label)
            w.block("blocking wait for " + self.label)
        if self.returncode is None:
            self.returncode = self.status
        self.reaped = True
        if timeout is None and self.ack is not None and w.case.name == "peer-lost":
            w.cleanup_point(self.label)
        return self.returncode

    def communicate(self, input=None, timeout=None):
        w = self.world
        w.tick("communicate:" + self.label)
        if w.case.name in ACTIVE_DENIED and w.kind == "capture":
            w.publish_active(self, "timed capture")
            if timeout is None:
                w.block("untimed capture waiting for the surviving writer")
            w.clock.sleep(timeout)
            raise subprocess.TimeoutExpired(self.args, timeout)
        if w.case.stop == "reading" and not self.exited:
            try:
                w.deliver("reading", phase={"boundary": "communicate", "status_before_stop": self.returncode})
            except InterruptedError:
                # A two-pipe selector can consume an InterruptedError as a wakeup.
                if self.stdout is None or self.stderr is None:
                    raise
                w.trace.append("selector swallowed InterruptedError")
            if timeout is not None:
                w.clock.sleep(timeout)
                raise subprocess.TimeoutExpired(self.args, timeout)
            w.block("capture awaited withheld pipe completion")
        stdout = self.stdout.read() if self.stdout else None
        stderr = self.stderr.read() if self.stderr else None
        self.offer_exit(self.status)
        self.reap_if_available()
        w.trace.append("capture read streams and recorded " + str(self.returncode))
        if w.case.stop == "wait-recorded":
            self.read_capture = [value is not None for value in (stdout, stderr)]
            self.capture_wait_pending = True
            self.wait(timeout=timeout)
        if self.text:
            return stdout, stderr
        return (stdout.encode() if stdout is not None else None,
                stderr.encode() if stderr is not None else None)

    def send_signal(self, number):
        w = self.world
        w.tick("forward:" + self.label)
        live = not self.exited
        if not w.note_signal("child", self.pid, number, w.current_child()):
            return
        if number == 0:
            return
        if number not in TERMINATING:
            return
        self.forwarded.append(int(number))
        if w.case.name == "forward" and self.label == "supervisor":
            w.forward_events.append({"signal": int(number), "in_handler": w.signals.in_handler, "live": live})
            if number == TERM and live and not w.signals.in_handler:
                # The cooperative supervisor exits normally after draining.
                self.offer_exit(0)
            return
        if live and (self.label != "supervisor" or (self.status != -9 and w.case.name != "path")):
            self.returncode = -int(number)

    def terminate(self):
        self.send_signal(TERM)

    def kill(self):
        self.send_signal(signal.SIGKILL)


class DarwinTable:
    """Fake libproc and process groups. All IDs belong to the fixture."""
    def __init__(self, world):
        self.world = world
        self.list_faults = 0
        self.operations = []
        self.group_denied = set()
        self.denials = []
        self.lookup_failures = []
        self.identified = {}
        self.lib = SimpleNamespace(
            proc_listpids=Mock(side_effect=self.list_pids),
            proc_pidinfo=Mock(side_effect=self.pid_info),
            proc_pidpath=Mock(side_effect=self.pid_path),
            proc_pid_rusage=Mock(return_value=0),
        )

    def row(self, pid):
        if pid in (41, 42):
            return (1, 0, "/external/unrelated")
        for child in self.world.children:
            root = child.pid
            if pid == root and not child.exited:
                return (1, root, "/external/launcher")
            worker_ids = (root + 1, root + 2, root + 3) if self.world.case.name == "denied-member" else (root + 1, root + 2)
            if pid in worker_ids and pid not in self.world.dead:
                target = self.world.targets[child.label]
                detached = pid >= root + 2
                return (1 if detached else root, 0 if detached else root, str(target / "worker"))
        return None

    def list_pids(self, _selector, _uid, buffer, size):
        w = self.world
        self.operations.append(("list", None, buffer is None))
        w.tick("list")
        if w.kind == "watch" and w.case.stop == "active":
            if w.forward_from is not None and not w.delivered:
                parent, proxy = w.forward_from
                parent.deliver("active", proxy.label)
                if TERM in proxy.forwarded:
                    w.deliver("active")
            elif w.forward_from is None:
                w.deliver("active")
        # The ambiguous-denial row fails listing at confirmation, after
        # the group signal was denied. Persistent scan cases fail from
        # the first enumeration instead.
        persistent_listing_fault = ("list-EIO-always" in w.case.events
                                    and (w.case.name != "unclear-list" or bool(self.group_denied)))
        listing_fault = persistent_listing_fault or (
            "list-EIO-once" in w.case.events and not self.list_faults
            and (w.case.name not in LIST_CAPTURE or w.group_query is not None)
        )
        if buffer is None and listing_fault:
            self.list_faults += 1
            self.lookup_failures.append(("list", None, "EIO"))
            if w.case.name in LIST_CAPTURE:
                child = w.children[0]
                w.list_fault_events.append({"group": w.group_query, "launcher": child.pid,
                                            "status": child.returncode, "reaped": child.reaped,
                                            "stop_delivered": bool(w.delivered)})
                w.trace.append("list-EIO:group-check")
            ctypes.set_errno(errno.EIO)
            return 0
        ids = [41, 42]
        if not w.children:
            # Prepare's stop must be delivered during sampler construction.
            raise FixtureError("a sample began without a mock process")
        for child in w.children:
            ids.extend(pid for pid in range(child.pid, child.pid + 4) if self.row(pid))
        if buffer is not None:
            for index, pid in enumerate(ids):
                buffer[index] = pid
        return 4 * len(ids)

    def pid_info(self, pid, _flavor, _argument, info, size):
        self.operations.append(("state", pid, None))
        w = self.world
        fault = w.state_fault(pid)
        if fault or self.row(pid) is None:
            if fault:
                self.lookup_failures.append(("state", pid, errno.errorcode[fault]))
            ctypes.set_errno(fault or errno.ESRCH)
            return 0
        info[1], _, _ = self.row(pid)
        owner = w.current_child()
        if owner is not None and info[1] == owner.pid:
            self.identified.setdefault(owner.pid, set()).add(pid)
        info[3] = 2
        return size

    def pid_path(self, pid, buffer, _length):
        self.operations.append(("path", pid, None))
        fault = self.world.path_fault(pid)
        if fault or self.row(pid) is None:
            ctypes.set_errno(fault or errno.ESRCH)
            return 0
        path = self.row(pid)[2]
        owner = self.world.current_child()
        if owner is not None and self.world.targets[owner.label] in Path(path).parents:
            self.identified.setdefault(owner.pid, set()).add(pid)
        buffer.value = os.fsencode(path)
        return len(buffer.value)

    def getpgid(self, pid):
        row = self.row(pid)
        if row is None:
            raise ProcessLookupError(pid)
        owner = self.world.current_child()
        if owner is not None and row[1] == owner.pid:
            self.identified.setdefault(owner.pid, set()).add(pid)
        return row[1]

    def record_denial(self, action, child, pid, number):
        self.denials.append({
            "action": action, "pid": pid, "signal": int(number),
            "action_index": len(self.world.actions) - 1,
            "live_launcher": not child.exited, "reaped_launcher": child.reaped,
        })
        self.operations.append(("denial" if action == "group" else "member-denial", pid, int(number)))

    def killpg(self, pid, number):
        w = self.world
        w.tick("group:" + str(pid))
        w.deliver_watchdog_drain()
        child = w.current_child()
        if not w.note_signal("group", pid, number, child):
            return
        if child.exited and pid + 1 in w.dead:
            raise ProcessLookupError(errno.ESRCH, os.strerror(errno.ESRCH))
        if any(event.startswith("group-EPERM") for event in w.case.events):
            self.group_denied.add(pid)
            self.record_denial("group", child, pid, number)
            if number in TERMINATING and w.case.input == "group-EPERM-then-empty":
                self.finish_group(child, concurrent_exit=True)
            raise PermissionError(errno.EPERM, os.strerror(errno.EPERM))
        if number in TERMINATING:
            self.finish_group(child)

    def finish_group(self, child, concurrent_exit=False):
        if not child.exited:
            if concurrent_exit:
                child.offer_exit(child.status)
            else:
                child.returncode = child.status
        self.world.dead.add(child.pid + 1)

    def kill(self, pid, number):
        w = self.world
        if w.kind == "wrapper" and any(child.pid == pid and child.label == "supervisor" for child in w.children):
            next(child for child in w.children if child.pid == pid).send_signal(number)
            return
        w.tick("member:" + str(pid))
        child = w.current_child()
        if not w.note_signal("member", pid, number, child):
            return
        if self.row(pid) is None:
            raise ProcessLookupError(errno.ESRCH, os.strerror(errno.ESRCH))
        if "member-EPERM" in w.case.events and pid == child.pid + 2:
            self.record_denial("member", child, pid, number)
            raise PermissionError(errno.EPERM, os.strerror(errno.EPERM))
        if number not in TERMINATING:
            return
        if (w.case.name == "repeat" and pid == child.pid + 2
                and sum(item["action"] == "member" and item["pid"] == pid
                        and item["signal"] in TERMINATING for item in w.actions) == 1):
            return
        if child.pid == pid:
            if self.world.case.name == "denied-live":
                return  # A successful member action still cannot make exit available.
            child.returncode = child.status
        w.dead.add(pid)


class HeldStderr(TextIOBase):
    """Fixture for a pipe with one ready line and a writer that stays open."""

    def __init__(self, world, child):
        super().__init__()
        self.world = world
        self.child = child
        self.read_fd, self.write_fd = os.pipe()
        self.content = bytearray(("fixture " + child.label + " diagnostics\n").encode())
        self.nonblocking = False

    @property
    def encoding(self):
        return "utf-8"

    @property
    def errors(self):
        return "replace"

    def fileno(self):
        return self.read_fd

    def ready(self):
        return bool(self.content) or self.write_fd is None

    def on_held_read(self, boundary):
        w = self.world
        w.tick("held-stderr-read:" + self.child.label if boundary == "stderr.readline"
               else "held-stderr-readiness:" + self.child.label)
        if w.case.name in ACTIVE_ROWS:
            w.publish_active(self.child, boundary)
            if w.case.name in ACTIVE_OVERLAP:
                if w.active_samples == 3:
                    self.content.extend(b"fixture peer resumed\n")
                    self.finish()
            return
        search = next(child for child in w.children if child.label == "search")
        w.deliver("reading", self.child.label, phase={
            "boundary": boundary, "writer_open": self.write_fd is not None,
            "search_live": not search.exited, "peer_live": not self.child.exited,
        })

    def raw_read(self, size, boundary="stderr.raw-read"):
        if not self.ready() and size:
            self.on_held_read(boundary)
            if self.nonblocking:
                raise BlockingIOError(errno.EAGAIN, os.strerror(errno.EAGAIN))
            self.world.block("peer stderr still requires a line or EOF")
        data = bytes(self.content[:size])
        del self.content[:size]
        if size and not data and self.write_fd is None:
            self.world.stderr_eofs.add(self.child.label)
        if size and self.world.case.name in ACTIVE_SEARCH and self.world.case.stop == "ready-stderr":
            self.world.publish_active(self.child, "ready stderr")
            self.content.extend(b"fixture peer kept writing\n")
            self.world.clock.sleep(0.1)
        return data

    def readline(self, size=-1):
        line = self.content.find(b"\n") + 1
        count = line or len(self.content) or 1
        return self.raw_read(count if size < 0 else min(count, size), "stderr.readline").decode()

    def finish(self):
        if self.write_fd is not None:
            os.close(self.write_fd)
            self.write_fd = None
            self.world.trace.append("stderr-writer-close:" + self.child.label)

    def close(self):
        if not self.closed:
            self.finish()
            os.close(self.read_fd)
            super().close()


class OutputSink(StringIO):
    def __init__(self, world):
        super().__init__()
        self.world = world

    def write(self, text):
        if "fixture coverage verdict" in text:
            self.world.trace.append("ordinary-verdict:" + ",".join(self.world.delivered))
        return super().write(text)


class ReplaySink(StringIO):
    def __init__(self, world):
        super().__init__()
        self.world = world

    def write(self, text):
        count = super().write(text)
        if "Returning coverage failure for" in text:
            self.world.trace.append("ordinary-return:" + ",".join(self.world.delivered))
        if LOG_LINES[0] in text and self.world.case.stop in {"replay", "active-and-replay"}:
            self.world.deliver("replay", phase={"boundary": "first replay line", "line": LOG_LINES[0]})
        return count


class World:
    def __init__(self, guard, case, kind, root):
        self.g = guard
        self.case = case
        self.kind = kind
        self.root = root
        self.children = []
        self.active_children = []
        self.nested_children = []
        self.forward_from = None
        self.targets = {}
        self.private_target_labels = set()
        self.dead = set()
        self.actions = []
        self.trace = []
        self.calls = Counter()
        self.path_reads = Counter()
        self.paths_seen = set()
        self.delivered = []
        self.delivery_phases = {}
        self.confirmation_events = []
        self.confirmation_pipes = {}
        self.pipe_reads = {}
        self.pipe_writers = {}
        self.requests = {}
        self.forward_events = []
        self.group_query = None
        self.list_fault_events = []
        self.launches = []
        self.clock = VirtualClock(self)
        self.guard_exit = {}
        self.supervisor_result = []
        self.handler_scopes = []
        self.partial_event = None
        self.confirmation_reads = []
        self.active_site = None
        self.active_samples = 0
        self.stderr_eofs = set()
        self.active_peer = ("metadata" if kind == "capture" else case.scope.split("+")[0])
        if self.active_peer == "linux-supervisor":
            self.active_peer = "bench"
        self.ordinary_wait_expired = False
        self.owner_signal_calls = []
        self.active_private_cleanup = False
        self.diagnostic_lookups = []
        self.diagnostic_read_errors = []
        self.confirmed_results = []
        self.entry_calls = 0
        self.blocking_config = {}
        self.review_faults = []
        self.pending_review_inner = set()
        self.drain_context = None
        self.accepted_at = None
        self.lock_fd = None
        self.inherited = None
        self.lock_phases = []
        self.error = None
        self.code = None
        self.verdict = False
        self.blocked = None
        self.forced_unwind = None
        self.polling = None
        self.preparing_crate = None
        self.bench_handlers_restored = None
        self.stderr = ReplaySink(self)
        self.stdout = OutputSink(self)
        self.signals = SignalTable(self)
        self.darwin = DarwinTable(self)
        self.linux = (
            kind in {"inner", "loss"} or case.scope.startswith("linux-")
            or "search-no-confirm-9" in case.events or case.stop == "linux-pipe"
            or case.name in MONITORED_LINUX | BOTH_EXITS | ACTIVE_ROWS
        )

    def handlers_snapshot(self):
        return {number.name: self.signals.handlers[number] is old
                for number, old in self.signals.default.items()}

    def current_child(self):
        if self.drain_context is not None:
            return self.drain_context[0]
        if self.active_children:
            return self.active_children[-1]
        if len(self.children) == 1:
            return self.children[0]
        return None

    def note_signal(self, action, pid, number, owner):
        valid = owner is not None and pid > 0
        if action == "group":
            valid = valid and owner.label != "supervisor" and pid == owner.pid
        elif action == "member":
            valid = valid and owner.label != "supervisor" and (
                pid == owner.pid or pid in self.darwin.identified.get(owner.pid, ())
            )
        else:
            valid = valid and pid == owner.pid
        supported = number == 0 or number in TERMINATING
        self.actions.append({"action": action, "pid": pid, "signal": int(number),
                             "owner": owner.label if owner else None, "owned": bool(valid),
                             "supported": supported})
        return valid and supported

    def held_pipe(self, file):
        fd = file if isinstance(file, int) else file.fileno()
        return next((child.stderr for child in self.children
                     if isinstance(child.stderr, HeldStderr) and not child.stderr.closed
                     and child.stderr.fileno() == fd), None)

    def fd_read(self, fd, size):
        held = self.held_pipe(fd)
        if held is not None:
            return held.raw_read(size)
        child = self.confirmation_pipes.get(fd)
        if child is not None:
            self.tick("confirmation-read")
            self.cleanup_point(child.label)
            try:
                data = os.read(fd, size)
            except BlockingIOError:
                self.block("confirmation read requires live supervisor exit")
            self.confirmation_events.append((child.label, "read", data == b"1", child.returncode))
            return data
        return os.read(fd, size)

    def set_blocking(self, fd, enabled):
        if fd in self.pipe_writers:
            self.blocking_config[fd] = enabled
        held = self.held_pipe(fd)
        if held is not None:
            held.nonblocking = not enabled
        else:
            os.set_blocking(fd, enabled)

    def select_ready(self, readers, writers, errors, timeout=None):
        if writers or errors:
            raise FixtureError("only readable peer pipes are modeled")
        streams = [(file, self.held_pipe(file)) for file in readers]
        if not streams or any(stream is None for _, stream in streams):
            raise FixtureError("readiness was requested for an unsupported descriptor")
        ready = [file for file, stream in streams if stream.ready()]
        if not ready:
            for _, stream in streams:
                stream.on_held_read("stderr.readiness")
            if timeout is None:
                self.block("peer stderr still requires a line or EOF")
            self.clock.sleep(timeout)
        return ready, [], []

    def selector(self):
        world = self

        class Selector:
            def __init__(self):
                self.keys = {}

            def __enter__(self):
                return self

            def __exit__(self, *_exc):
                self.close()

            def close(self):
                self.keys.clear()

            def register(self, file, events, data=None):
                if events != selectors.EVENT_READ:
                    raise FixtureError("only readable peer pipes are modeled")
                fd = file if isinstance(file, int) else file.fileno()
                key = selectors.SelectorKey(file, fd, events, data)
                self.keys[fd] = key
                return key

            def unregister(self, file):
                return self.keys.pop(file if isinstance(file, int) else file.fileno())

            def select(self, timeout=None):
                ready, _, _ = world.select_ready(self.keys, [], [], timeout)
                return [(self.keys[fd], selectors.EVENT_READ) for fd in ready]

            def get_map(self):
                return self.keys

        return Selector()

    def fake_waitpid(self, pid, options):
        child = next((child for child in self.children if child.pid == pid), None)
        if child is None:
            raise ChildProcessError(errno.ECHILD, os.strerror(errno.ECHILD))
        if options & os.WNOHANG:
            status = child.poll()
            if status is None:
                return 0, 0
        else:
            status = child.wait()
        return pid, status << 8 if status >= 0 else -status

    def tick(self, operation):
        self.signals.api_called(operation)
        self.trace.append(operation)
        self.calls[operation] += 1

    def block(self, reason):
        if self.forced_unwind is None:
            self.forced_unwind = reason
        raise BlockedOperation(reason)

    def deliver(self, point, label=None, *, phase=None):
        if point in self.delivered or (self.case.stop != point
                                      and not (self.case.stop == "active-and-replay" and point in {"active", "replay"})):
            return
        if point == "active" and label is not None:
            if self.kind in {"coverage", "loss"} and self.case.scope in {"bench", "xtask"}:
                if label != self.case.scope:
                    return
        self.delivered.append(point)
        if phase is not None:
            self.delivery_phases[point] = phase
        self.trace.append("stop:" + point)
        if self.signals.handlers[TERM] != self.signals.default[TERM] and self.accepted_at is None:
            self.accepted_at = len(self.children)
        self.signals.dispatch()

    def restore_matches(self):
        if self.case.name in {"peer-stop", "peer-lost", "missing-stop", "confirmed-stop", "ordinary-stop"}:
            return self.polling == self.case.scope or (
                self.case.scope.startswith("linux-") and self.polling in {"bench", "metadata"})
        return True

    def holds_wait(self, child):
        held_survivor = (
            (self.case.name == "lost-search" and child.label == self.case.scope)
            or (self.case.name == "lost-peer" and child.label == "search")
        )
        return ((self.case.name == "forward" and child.label == "supervisor") or held_survivor
                or self.case.name in {"launcher", "launcher-permission"} or
                self.case.input == "held-child" or (
            (child.cleanup_started or self.accepted_at is not None)
            and self.case.name in {"live", "unclear-list", "unclear-state", "denied-group", "denied-live"}
            and self.case.input != "group-EPERM-then-empty"
        ))

    def state_fault(self, pid):
        first = self.children[0].pid if self.children else 0
        if pid == first and "launcher-state-EIO" in self.case.events:
            if self.case.name != "unclear-state" or pid in self.darwin.group_denied:
                return errno.EIO
        if pid == first and self.case.name == "launcher-permission":
            return errno.EPERM
        if pid == first + 2 and "worker-state-EACCES" in self.case.events:
            return errno.EACCES
        if pid == first + 2 and "worker-state-EIO" in self.case.events:
            return errno.EIO
        if pid != 41 or (self.case.name == "distinct" and self.paths_seen != {41, 42}):
            return None
        for event in self.case.events:
            if event.startswith("state41-"):
                return getattr(errno, event.split("-")[1])
        return None

    def path_fault(self, pid):
        base = self.children[0].pid if self.children else 0
        if pid == 41 and self.case.name in {"late-lookup", "replay-lookup", "repeat-lookup"}:
            child = self.current_child()
            if child is None or self.drain_context is None or child.label not in {"xtask", "search"}:
                return None
            if any(event[0] == child.label and event[1] == "path41" for event in self.review_faults):
                return None
            fault = errno.EIO if child.label == "xtask" or self.case.name == "repeat-lookup" else errno.EBUSY
            self.review_faults.append((child.label, "path41", errno.errorcode[fault]))
            return fault
        if pid == base + 2 and "detached-path-EIO" in self.case.events:
            return errno.EIO
        faults = [part for part in self.case.events if part.startswith(f"path{pid}-")]
        if not faults:
            return None
        self.paths_seen.add(pid)
        index = self.path_reads[pid]
        self.path_reads[pid] += 1
        return getattr(errno, faults[min(index, len(faults) - 1)].split("-")[1])

    def mock_workload(self, adopter_pid=None):
        self.tick("sampler")
        if self.kind == "inner":
            self.deliver("sampler", phase={"boundary": "supervisor sampler setup", "children": len(self.children)})
            return SimpleNamespace(members=lambda *_a, **_k: (), group_alive=lambda _p: False)
        if self.case.name == "prepare-peer":
            self.peer_setup_stop("mac-sampler")
        elif self.kind == "coverage" and not self.children:
            self.deliver("mac-sampler")
        sampler = self.g.pm.WorkloadProcesses(adopter_pid=adopter_pid)
        if self.case.name in {"command", "command-stop"}:
            members = sampler.members

            def faulting_members(*args, on_lookup_error=None):
                # Captured commands pass no target. Inject the lookup failure
                # at the sampler's diagnostic API even after the launcher exits.
                error = self.g.pm.DarwinExecutableLookupError(
                    errno.EIO, "libproc could not read executable path for PID 41: " + os.strerror(errno.EIO),
                )
                if on_lookup_error is None:
                    raise error
                on_lookup_error(error)
                yield from members(*args, on_lookup_error=on_lookup_error)

            sampler.members = faulting_members
        return sampler

    def peer_setup_stop(self, point):
        if self.case.stop != point:
            return
        peer = "xtask" if self.case.name == "between-peers" else self.case.scope
        if point != "between-peers" and self.preparing_crate != peer:
            return
        search = next((child for child in self.children if child.label == "search"), None)
        bench = next((child for child in self.children if child.label == "bench"), None)
        self.deliver(point, phase={
            "boundary": point, "peer": peer,
            "search_live": search is not None and not search.exited,
            "launches_before_stop": [child.label for child in self.children],
            "bench_status": bench.returncode if bench is not None else None,
            "bench_reaped": bench.reaped if bench is not None else False,
            "bench_handlers_restored": self.bench_handlers_restored,
        })

    def mock_pipe(self):
        self.tick("pipe")
        if self.case.name == "prepare-peer":
            self.peer_setup_stop("linux-pipe")
        else:
            self.deliver("linux-pipe")
        read_fd, write_fd = os.pipe()
        self.pipe_reads[write_fd] = read_fd
        self.pipe_writers[read_fd] = write_fd
        return read_fd, write_fd

    @contextmanager
    def confirmation(self, fd):
        stream = os.fdopen(fd, "rb")
        try:
            os.set_blocking(fd, False)
            yield stream
        finally:
            stream.close()

    def open_confirmation(self, fd, mode, **options):
        if mode != "rb":
            return os.fdopen(fd, mode, **options)
        world = self

        class Confirmation:
            def __enter__(self):
                self.context = world.confirmation(fd)
                self.stream = self.context.__enter__()
                return self

            def __exit__(self, *exc):
                world.confirmation_pipes.pop(fd, None)
                return self.context.__exit__(*exc)

            def fileno(self):
                return fd

            def read(self, size):
                child = world.confirmation_pipes.get(fd)
                if child is None:
                    raise FixtureError("confirmation pipe has no simulated supervisor")
                world.tick("confirmation-read")
                if child.exited and world.case.name == "read-error":
                    status = child.returncode if child.returncode is not None else child.pending_exit
                    world.diagnostic_read_errors.append((child.label, status, "EIO"))
                    raise OSError(errno.EIO, os.strerror(errno.EIO))
                if child.reaped:
                    world.cleanup_point(child.label)
                if child.partial_writer is not None and world.blocking_config.get(fd, True):
                    world.block("blocking confirmation read with writer open")
                try:
                    data = self.stream.read(size)
                except BlockingIOError:
                    data = None
                if not data and not child.reaped:
                    return data
                completion = json.loads(data) if data and data.endswith(b"\n") else None
                ack = bool(completion and completion[1])
                status = completion[2] if ack else None
                world.confirmation_reads.append((child.label, data.hex() if data else "", child.reaped))
                world.confirmation_events.append((child.label, "read", ack, status))
                return data

        return Confirmation()

    def fd_write(self, fd, data):
        child = self.requests.get(fd)
        if child is None:
            return os.write(fd, data)
        if data != b"1":
            raise FixtureError("invalid private cleanup request")
        self.tick("owner-request:" + child.label)
        written = os.write(fd, data)
        child.requested_cleanup = True
        if child.label in self.pending_review_inner:
            self.run_review_supervisor(child, owner_request=True)
        else:
            child.offer_exit(-int(TERM))
        return written

    def cleanup_point(self, label=None):
        label = label if label is not None else self.polling
        if self.case.stop == "drain" and self.kind in {"coverage", "capture"}:
            if label == self.case.scope or self.kind == "capture":
                self.deliver("drain")
        if self.case.stop == "unwind" and label == "search":
            self.deliver("unwind", phase={"boundary": "search cleanup", "label": label})

    def deliver_watchdog_drain(self):
        if self.drain_context is not None and self.drain_context[1]:
            child = self.drain_context[0]
            self.deliver("drain", phase={"boundary": "inside mutation_watchdog.drain", "status": child.returncode})

    def fake_cdll(self, _name, **_kwargs):
        return self.darwin.lib

    def instrument(self, stack):
        g = self.g

        def unexpected(*_args, **_kwargs):
            raise FixtureError("an unmodelled subprocess or OS process API was called")

        system = Facade(sys, platform="linux" if self.linux else "darwin")
        process_api = Facade(subprocess, Popen=self.launch, run=unexpected, check_output=unexpected,
                             check_call=unexpected, call=unexpected)
        process_os = Facade(os, pipe=self.mock_pipe, fdopen=self.open_confirmation,
                            kill=self.darwin.kill, killpg=self.darwin.killpg, getpgid=self.darwin.getpgid,
                            read=self.fd_read, write=self.fd_write, set_blocking=self.set_blocking,
                            waitid=unexpected, waitpid=self.fake_waitpid)
        for mod in (g.h, g.w, g.c, g.m, g.pm):
            for attr, value in (("signal", self.signals), ("os", process_os), ("sys", system),
                                ("subprocess", process_api)):
                if hasattr(mod, attr):
                    stack.enter_context(patch.object(mod, attr, value))
        stack.enter_context(patch.object(select, "select", self.select_ready))
        stack.enter_context(patch.object(selectors, "DefaultSelector", self.selector))
        actual_workload = g.h.workload

        @contextmanager
        def record_workload(*args, **kwargs):
            added = None
            try:
                with actual_workload(*args, **kwargs) as process:
                    child = process if isinstance(process, Child) else process.child
                    if child not in self.active_children:
                        self.active_children.append(child)
                        added = child
                    yield process
            finally:
                if added is not None:
                    self.active_children.remove(added)

        stack.enter_context(patch.object(g.h, "workload", record_workload))
        stack.enter_context(patch.object(g.c, "workload", record_workload))
        stack.enter_context(patch.object(g.pm, "ctypes", Facade(ctypes, CDLL=self.fake_cdll)))
        stack.enter_context(patch.object(g.h, "LOCK_PATH", self.root / "private.lock"))
        group_alive = g.pm.WorkloadProcesses.group_alive

        def trace_group(sampler, group):
            self.deliver_watchdog_drain()
            self.darwin.operations.append(("group-query", group, None))
            self.group_query = group
            try:
                return group_alive(sampler, group)
            finally:
                self.group_query = None

        stack.enter_context(patch.object(g.pm.WorkloadProcesses, "group_alive", trace_group))
        stack.enter_context(patch.object(g.h, "WorkloadProcesses", self.mock_workload))
        stack.enter_context(patch.object(g.w, "WorkloadProcesses", self.mock_workload))
        stack.enter_context(patch.object(g.h, "adopt_workload_children", lambda: 12345))
        stack.enter_context(patch.object(g.h, "reap_adopted_children", lambda _child: None))
        stack.enter_context(patch.object(g.h, "sleep", self.drain_cycle))
        stack.enter_context(patch.object(g.w, "sleep", self.watchdog_cycle))
        stack.enter_context(patch.object(g.w, "monotonic", lambda: self.clock.now))
        stack.enter_context(patch.object(g.h, "monotonic", lambda: self.clock.now))

        def track_drain(actual_drain, *, watchdog=False):
            def drain(child, sampler, targets, **options):
                child.cleanup_started = True
                self.trace.append("drain-enter:" + child.label)
                if isinstance(child.stderr, HeldStderr):
                    child.stderr.finish()
                previous = self.drain_context
                self.drain_context = (child, watchdog)
                try:
                    return actual_drain(child, sampler, targets, **options)
                finally:
                    self.drain_context = previous
                    self.trace.append("drain-exit:" + child.label)
            return drain

        stack.enter_context(patch.object(g.h, "drain", track_drain(g.heavy_drain)))
        stack.enter_context(patch.object(g.w, "drain", track_drain(g.watch_drain, watchdog=True)))
        stack.enter_context(redirect_stdout(self.stdout))
        stack.enter_context(redirect_stderr(self.stderr))

    def drain_cycle(self, delay):
        self.tick("drain retry")
        # A callback that escaped with the wait lock held makes polling
        # incapable of reaping this fixture child even after it has exited.
        child = next((child for child in self.children if child.label == self.polling), None)
        if child is not None and child.poisoned and child.returncode is not None:
            self.block("cleanup requires a wait lock held by the interrupted call")
        self.clock.sleep(delay)

    def watchdog_cycle(self, delay):
        self.tick("watchdog cycle")
        self.clock.sleep(delay)
        if self.case.name == "forward":
            return
        child = self.children[0]
        child.returncode = child.status
        self.deliver("after-last-sample", phase={"boundary": "watchdog.sleep"})

    def run_mock_supervisor(self, proxy):
        if proxy.returncode is not None:
            return proxy.returncode
        nested_root = self.root / "mock-supervisor"
        nested_root.mkdir()
        inner = World(self.g, replace(self.case, scope="watchdog"), "watch", nested_root)
        inner.forward_from = (self, proxy)
        inner.lock_fd, inner.inherited = self.lock_fd, self.inherited
        with ExitStack() as stack:
            if hasattr(self.g.h, "CURRENT_STOP"):
                token = self.g.h.CURRENT_STOP.set(None)
                stack.callback(self.g.h.CURRENT_STOP.reset, token)
            inner.instrument(stack)
            try:
                proxy.returncode = watchdog(inner, stack)
            except BlockedOperation as error:
                proxy.returncode = 1
                self.block(str(error))
            except (OSError, ValueError, KeyError) as error:
                print(error, file=inner.stderr)
                proxy.returncode = 1
            finally:
                self.handler_scopes.append(("nested-watchdog", inner.handlers_snapshot()))
        self.stderr.write(inner.stderr.getvalue())
        self.nested_children.extend(inner.children)
        self.launches.extend(inner.launches)
        self.actions.extend(inner.actions)
        self.darwin.operations.extend(inner.darwin.operations)
        self.darwin.denials.extend(inner.darwin.denials)
        self.dead.update(inner.dead)
        self.trace.extend("supervisor/" + entry for entry in inner.trace)
        return proxy.returncode

    def publish_active(self, peer, boundary):
        self.active_samples += 1
        if self.active_site is not None:
            return
        supervisor = peer if self.case.name in ACTIVE_DENIED else next(
            child for child in self.children if child.label == "search"
        )
        if (peer.label != self.active_peer or peer.exited or supervisor.exited
                or supervisor.label not in self.pending_review_inner):
            raise FixtureError("publication missed the live owner operation")
        stream = peer.stderr
        self.active_site = {
            "operation": boundary, "active": peer.label, "publisher": supervisor.label,
            "pipe_open": isinstance(stream, HeldStderr) and stream.write_fd is not None,
            "capture_open": self.kind == "capture" and peer.stdout is not None and not peer.stdout.closed,
            "eof_seen": peer.label in self.stderr_eofs,
            "launches": [child.label for child in self.children],
        }
        self.run_review_supervisor(supervisor)
        if not supervisor.exited:
            raise FixtureError("the publishing helper did not make a terminal result available")
        self.trace.append("published-active:" + supervisor.label)
        if self.case.name in ACTIVE_SEARCH:
            self.delivered.append(self.case.stop)
            self.delivery_phases[self.case.stop] = self.active_site
            self.accepted_at = len(self.children)

    def run_review_supervisor(self, proxy, owner_request=False):
        """Run the fetched Linux helper behind the caller's simulated Popen."""
        self.pending_review_inner.remove(proxy.label)
        fd, proxy.ack_fd = proxy.ack_fd, None
        request_fd, proxy.request_fd = proxy.request_fd, None
        details_fd, proxy.details_fd = proxy.details_fd, None
        if self.case.name == "inner-death":
            # Death before Python installs handlers. An outside lock duplicate
            # is already present. Closing the writer provides EOF and no record.
            self.supervisor_result.append({"label": proxy.label, "death_before_handlers": -9})
            os.close(fd)
            os.close(request_fd)
            os.close(details_fd)
            proxy.offer_exit(-9)
            return
        inner_root = self.root / ("linux-inner-" + proxy.label)
        inner_root.mkdir()
        published = self.case.name in PUBLISHED or (
            self.case.name in ACTIVE_SEARCH and proxy.label == "search"
        )
        if published:
            point = "sampler" if self.case.input == "search-sampler" else "restore"
        else:
            point = "-" if owner_request else self.case.stop
        inner_case = replace(self.case, scope="linux-supervisor", stop=point)
        inner = World(self.g, inner_case, "inner", inner_root)
        inner.lock_fd = self.lock_fd
        inner.forward_from = (self, proxy)
        inner.active_private_cleanup = owner_request and self.case.name in ACTIVE_ROWS
        original_sampler = inner.mock_workload
        monitored = self.case.name in MONITORED_LINUX
        pending = self.case.name == "request-pending"
        reaps = []
        orphan_reaped = False
        orphan = 410

        def waitid(_scope, _pid, _flags):
            child = inner.children[0]
            reaps.append(("waitid", child.pid, child.returncode, child.reaped,
                          tuple(inner.trace[-3:])))
            if self.case.name == "final-reap":
                if child.reaped and any(event.startswith("drain-exit:") for event in inner.trace):
                    reaps.append(("injected-final-EIO", child.returncode, child.reaped))
                    raise OSError(errno.EIO, os.strerror(errno.EIO))
                return None
            if self.case.name in MEMBER_DENIAL | {"reap-error"} and len(reaps) == 1:
                if "exit0" in self.case.events:
                    child.offer_exit(0)
                reaps.append(("injected-EIO", child.exited, child.pending_exit))
                raise OSError(errno.EIO, os.strerror(errno.EIO))
            if child.reaped and not orphan_reaped:
                return SimpleNamespace(si_pid=orphan)
            return None

        def waitpid(pid, options):
            nonlocal orphan_reaped
            if pid != orphan or options != os.WNOHANG or orphan_reaped:
                raise FixtureError("unexpected adopted child reap")
            orphan_reaped = True
            reaps.append(("waitpid", pid, options))
            return pid, 0

        def sampler(adopter_pid=None):
            result = original_sampler(adopter_pid)
            if owner_request or self.case.name in MEMBER_DENIAL | {"reap-error"}:
                def group_alive(pid):
                    return any(child.pid == pid and not child.exited for child in inner.children)

                result.group_alive = group_alive
            if self.case.name in MEMBER_DENIAL:
                sampler = self.g.pm.WorkloadProcesses(adopter_pid=adopter_pid)
                pids = [*range(1000, 1012), 42]
                sampler.platform.pids = lambda: iter(pids)
                sampler.platform.parent_and_liveness = lambda pid: (
                    1 if pid == 42 else inner.children[0].pid, True,
                )
                sampler.platform.executable = lambda _pid: str(self.targets[proxy.label] / "worker")

                def members(*args, **kwargs):
                    for pid, executable in sampler.members(*args, **kwargs):
                        inner.darwin.identified.setdefault(inner.children[0].pid, set()).add(pid)
                        yield pid, executable

                result.members = members
            return result

        inner.mock_workload = sampler

        def only_inherited_lock(descriptors):
            if descriptors != (self.lock_fd,):
                raise FixtureError("Linux launcher did not inherit exactly the lock descriptor")

        inner.link_holder = only_inherited_lock
        written = []
        request_reads = []

        def request_read(descriptor, size):
            if descriptor == request_fd and owner_request and not pending and not inner.children:
                # The nested call models an already running helper. Delay
                # request readiness until after its actual launch boundary.
                request_reads.append("before launch: no request ready")
                raise BlockingIOError(errno.EAGAIN, os.strerror(errno.EAGAIN))
            data = inner.fd_read(descriptor, size)
            if descriptor == request_fd:
                request_reads.append((len(inner.children), data.hex()))
            return data

        def record_write(descriptor, data):
            if descriptor != fd:
                raise FixtureError("Linux supervisor wrote to the wrong descriptor")
            written.append({"bytes": data.hex(), "accepted": list(inner.delivered),
                            "handler_depths": inner.signals.depths()})
            return os.write(descriptor, data)

        try:
            with ExitStack() as stack:
                token = self.g.h.CURRENT_STOP.set(None)
                stack.callback(self.g.h.CURRENT_STOP.reset, token)
                inner.instrument(stack)
                stack.enter_context(patch.object(self.g.h.os, "write", record_write))
                stack.enter_context(patch.object(self.g.h.os, "read", request_read))
                if monitored:
                    stack.enter_context(patch.object(self.g.h, "reap_adopted_children", self.g.linux_reap))
                    # Use Linux flags from the modeled API on a macOS host.
                    for key, value in {"P_ALL": 0, "WEXITED": 4, "WNOWAIT": 0x01000000,
                                       "waitid": waitid, "waitpid": waitpid}.items():
                        stack.enter_context(patch.object(self.g.h.os, key, value, create=True))
                if self.case.name in MEMBER_DENIAL:
                    def deny_member(pid, number):
                        inner.tick("member:" + str(pid))
                        owner = inner.current_child()
                        if not inner.note_signal("member", pid, number, owner):
                            return
                        inner.darwin.record_denial("member", owner, pid, number)
                        inner.deliver("member", phase={"pid": pid, "operation": "member signal",
                                                       "attempt": len(inner.darwin.denials)})
                        raise PermissionError(errno.EPERM, os.strerror(errno.EPERM))

                    stack.enter_context(patch.object(self.g.h.os, "kill", deny_member))
                try:
                    raw = self.g.h.supervise_linux_workload(self.lock_fd, fd, request_fd,
                                                          (self.targets[proxy.label],), proxy.args,
                                                          details_fd=details_fd)
                finally:
                    self.handler_scopes.append(("nested-linux:" + proxy.label, inner.handlers_snapshot()))
        finally:
            os.close(fd)
            os.close(request_fd)
            os.close(details_fd)
        proxy.offer_exit(raw if raw is not None else 0)
        # The caller consumes its own pipe after reaping this helper.
        self.supervisor_result.append({
            "label": proxy.label, "raw": raw, "writes": written, "owner_request": owner_request,
            "request_reads": request_reads,
            "delivered": inner.delivered, "sites": inner.delivery_phases,
            "setup_launches": inner.launches, "restored": inner.signals.handlers == inner.signals.default,
            "child_statuses": [(x.label, x.returncode, x.reaped) for x in inner.children],
            "reaps": reaps, "orphan_reaped": orphan_reaped, "actions": inner.actions,
            "denials": inner.darwin.denials,
                        "helper_stderr": inner.stderr.getvalue(), "pid": inner.children[0].pid if inner.children else None,
        })
        if not published:
            self.delivered.extend(inner.delivered)
            self.delivery_phases.update(inner.delivery_phases)
        self.nested_children.extend(inner.children)
        self.launches.extend(inner.launches)
        self.actions.extend(inner.actions)
        self.trace.extend("supervisor/" + entry for entry in inner.trace)
        self.dead.update(inner.dead)
        self.stderr.write(inner.stderr.getvalue())
        if inner.forced_unwind:
            self.forced_unwind = inner.forced_unwind

    def link_holder(self, descriptors):
        if self.lock_fd is None or self.lock_fd not in descriptors:
            raise FixtureError("workload did not receive the private lock descriptor")
        if self.case.lock in {"held", "released"} and self.inherited is None:
            # Model a separate inherited holder outside all sampled targets.
            self.inherited = os.dup(self.lock_fd)

    def launch(self, argv, **kwargs):
        command = list(argv)
        fds = kwargs.get("pass_fds", ())
        linux_wrapper = len(command) > 3 and Path(command[2]).name == "heavy_check.py"
        if linux_wrapper:
            supervisor_stderr_fd = int(command[7])
            count = int(command[8])
            command = command[9 + count:]
        is_supervisor = len(command) > 3 and Path(command[2]).name == "mutation_watchdog.py"
        if is_supervisor:
            label = "supervisor"
        elif "--package" in command:
            label = command[command.index("--package") + 1]
        elif "metadata" in command:
            label = "metadata"
        elif "--version" in command:
            label = command[1] + "-version"
        else:
            label = "fixture"
        self.tick("launch:" + label)
        self.link_holder(fds)
        real_inner = linux_wrapper and (
            self.case.name in MEMBER_DENIAL | ACTIVE_ROWS | {"inner-stop", "inner-restore", "inner-failure", "inner-death",
                                                 "reap-error", "final-reap"}
            or (self.case.name in PUBLISHED | REQUESTS and label == "search"))
        if real_inner:
            ack, status = None, 0
        elif linux_wrapper:
            if self.case.name in BOTH_EXITS:
                ack, status = True, 68 if label == "search" else 67
            elif self.case.name == "read-error":
                ack, status = True, 67
            elif self.case.name == "raw-mismatch":
                ack, status = True, 0
            else:
                ack, status = ((False, 67) if self.case.name == "partial-confirm"
                               else self.case.linux_completion(label))
        else:
            ack, status = None, self.status_for(label)
        role = ("linux-coverage-supervisor" if linux_wrapper else
                "mutation-supervisor" if is_supervisor else
                "linux-inner-launcher" if self.kind == "inner" else
                "watchdog-launcher" if self.kind == "watch" else "direct-workload")
        self.launches.append((role, label, kwargs.get("start_new_session") is True))
        initial = self.initial_exit(label) and not real_inner
        offset = 200 if self.kind == "inner" and self.forward_from else 110 if self.forward_from else 100
        if self.kind == "inner" and self.forward_from and self.case.name in ACTIVE_ROWS:
            offset = 500 + self.forward_from[1].pid * 2
        child = Child(self, label, command, offset + len(self.children) * 10, status, initial, kwargs)
        self.children.append(child)
        environment = kwargs.get("env", {})
        self.targets[label] = Path(environment.get("CARGO_TARGET_DIR", self.root / label))
        if "CARGO_TARGET_DIR" in environment or self.kind == "watch":
            self.private_target_labels.add(label)
        if self.kind == "watch":
            copy = Path(environment["TMPDIR"]) / "worker-copy"
            copy.mkdir()
            self.targets[label] = copy / "target"
        if linux_wrapper:
            confirmation_fd, request_fd, details_fd = fds[1:4]
            if supervisor_stderr_fd >= 0:
                if supervisor_stderr_fd not in fds[4:]:
                    raise FixtureError("the helper diagnostics descriptor was not passed to the helper")
                child.supervisor_stderr_fd = os.dup(supervisor_stderr_fd)
            child.ack, child.ack_fd = ack, os.dup(confirmation_fd)
            child.request_fd = os.dup(request_fd)
            self.confirmation_pipes[self.pipe_reads.pop(confirmation_fd)] = child
            self.requests[self.pipe_writers[request_fd]] = child
            self.confirmation_events.append((label, "planned", ack, status))
            if real_inner:
                child.details_fd = os.dup(details_fd)
                self.pending_review_inner.add(label)
            elif child.returncode is not None:
                child.finish_confirmation()
                if self.case.name == "raw-mismatch":
                    child._returncode = 1
        if (self.case.name == "launcher-permission" or self.active_private_cleanup
                or self.kind == "inner" and self.case.name in REQUESTS | {"reap-error"}):
            self.dead.update((child.pid + 1, child.pid + 2))
        if label in {"search", "bench", "xtask"} and self.kind != "inner":
            self.coverage_streams(child, kwargs)
        return child

    def status_for(self, label):
        events = self.case.events
        if "supervisor-9" in events and label == "supervisor":
            return -9
        if label == "supervisor":
            if "supervisor1" in events:
                return 1
            forwarded = next((event for event in events if event.startswith("forwarded")), None)
            if forwarded:
                return int(forwarded.removeprefix("forwarded"))
        if self.kind == "watch" and self.case.name in WATCH_DIAGNOSTICS | {"watch-result", "watch-failure"}:
            return int(self.case.input.removeprefix("cargo-mutants"))
        if self.kind == "inner" and (self.case.name == "request-live" or
                                    self.case.name == "reap-error" and "live" in events):
            return -9
        if self.kind == "inner" and (self.case.name in MEMBER_DENIAL or self.active_private_cleanup):
            return -9
        if self.kind == "inner" and self.case.name in ACTIVE_SEARCH | ACTIVE_OVERLAP and label == "search":
            for status in (67, 68):
                if any(str(status) in event for event in events):
                    return status
            return 0
        if self.kind == "inner" and self.case.name == "final-reap":
            return 67 if "exit67" in events else 0
        if self.kind == "inner" and self.case.name == "inner-failure":
            return 67
        if "peer67" in events and label == self.case.scope:
            return 67
        if "search67" in events and label == "search":
            return 67
        if "exit101" in events:
            return 101
        if "drain-only" in events:
            return 67  # Observable only if cleanup reaps the command.
        return 0

    def initial_exit(self, label):
        if self.kind == "inner":
            if self.case.name == "request-pending":
                return True
            if self.case.name in MEMBER_DENIAL | {"request-live", "reap-error"} or self.active_private_cleanup:
                return False
            if self.case.name in ACTIVE_SEARCH | ACTIVE_OVERLAP:
                return True
            if self.case.name in PUBLISHED:
                return True
        if (self.kind == "watch" or self.case.name == "forward"
                or self.case.stop in {"wait-before-lock", "wait-with-lock", "reading", "wait-recorded"}):
            return False
        if label == "search" and self.case.name in {"lost-peer", "peer", "peer-stop"} | PEER_SETUP | REQUESTS:
            return False
        return not (self.case.name in {"gone", "live", "denied-live", "launcher-permission"} or self.case.input == "group-EPERM-live"
                    or self.case.name in {"unclear-list", "unclear-state", "denied-group", "denied-member"}
                    or (self.case.name == "path" and label == "supervisor")
                    or (self.case.stop in {"active", "active-and-replay"} and not self.linux
                        and label != "supervisor") or (
                            self.case.name == "lost-search" and label != "search"))

    def coverage_streams(self, child, kwargs):
        label = child.label
        report = b'{"data":[{"files":[]}]}'
        if label == "search":
            if self.case.input == "invalid-json":
                report = b"broken json"
            elif self.case.input == "missing-data":
                report = b"{}"
            elif self.case.input == "missing-link-dead-code":
                report = b'{"data":[{"files":[{"filename":"crates/search/src/lib.rs"}]}]}'
        kwargs["stdout"].write(report)
        if child.stderr is not None:
            child.stderr.close()
            child.stderr = HeldStderr(self, child)
            if (self.case.name != "peer-read" and
                    (self.case.name not in ACTIVE_ROWS or self.case.stop == "timed-wait"
                     or child.label != self.active_peer)):
                child.stderr.finish()
        else:
            kwargs["stderr"].write("\n".join(LOG_LINES) + "\n")

    def wait_probe(self):
        with (self.root / "private.lock").open("r+b") as waiter:
            try:
                fcntl.flock(waiter, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return False
            fcntl.flock(waiter, fcntl.LOCK_UN)
            return True

    def check_lock_after_exit(self):
        if self.kind == "inner":
            return
        inherited = self.inherited
        try:
            self.lock_phases.append(self.wait_probe())
        finally:
            if inherited is not None:
                os.close(inherited)
        self.lock_phases.append(self.wait_probe())

    def entry(self, operation, patched):
        self.instrument(patched)
        try:
            if self.case.name in OUTER or (self.case.name in ACTIVE_ROWS and self.kind == "coverage"):
                real_lock = self.g.h.heavy_check_lock

                @contextmanager
                def lock():
                    with real_lock() as fd:
                        self.lock_fd = fd
                        yield fd

                patched.enter_context(patch.object(self.g.c, "heavy_check_lock", lock))
                self.code = operation(self, patched)
            else:
                with self.g.h.heavy_check_lock() as fd:
                    self.lock_fd = fd
                    self.code = operation(self, patched)
        except (BlockedOperation, SimulationLimit) as error:
            self.blocked = str(error)
        except (OSError, subprocess.CalledProcessError, ValueError, KeyError) as error:
            origin = traceback.extract_tb(error.__traceback__)[-1]
            if isinstance(error, (ValueError, KeyError)) and Path(origin.filename).resolve() == Path(__file__).resolve():
                raise FixtureError("the fixture raised " + repr(error)) from error
            self.error = error
        except BaseException as error:
            if error is not self.signals.last_escape:
                raise
            self.error = error
        finally:
            self.handler_scopes.append((self.kind, self.handlers_snapshot()))
            for child in self.children + self.nested_children:
                self.guard_exit[child.pid] = {
                    "label": child.label, "status": child.returncode, "available_exit": child.exited,
                    "reaped": child.reaped, "blocking_waits": list(child.unbounded_cleanup_waits),
                    "streams": {name: getattr(child, name) is None or getattr(child, name).closed
                                for name in ("stdin", "stdout", "stderr")},
                }
            for child in self.children + self.nested_children:
                if isinstance(child.stderr, HeldStderr) and not child.stderr.closed:
                    child.stderr.close()
                if child.ack_fd is not None:
                    os.close(child.ack_fd)
                    child.ack_fd = None
                if child.request_fd is not None:
                    os.close(child.request_fd)
                    child.request_fd = None
                if child.details_fd is not None:
                    os.close(child.details_fd)
                    child.details_fd = None
                if child.supervisor_stderr_fd is not None:
                    os.close(child.supervisor_stderr_fd)
                    child.supervisor_stderr_fd = None
                if child.partial_writer is not None:
                    os.close(child.partial_writer)
                    child.partial_writer = None
            if self.lock_fd is not None:
                self.check_lock_after_exit()


class ReviewStderrPipe(HeldStderr):
    """An actual private pipe with finite fixture writes and a nonblocking reader."""

    def __init__(self, world, child):
        super().__init__(world, child)
        self.content.clear()
        os.set_blocking(self.read_fd, False)
        os.set_blocking(self.write_fd, False)

    def write_bytes(self, data):
        if os.write(self.write_fd, data) != len(data):
            raise FixtureError("the private stderr pipe did not accept the finite sample")

    def ready(self):
        self.world.advance_stderr(self.child, "readiness")
        return bool(PIPE_SELECT([self.read_fd], [], [], 0)[0])

    def on_held_read(self, _boundary):
        self.world.tick("stderr writer remains silent")

    def raw_read(self, size, boundary="stderr.raw-read"):
        try:
            data = os.read(self.read_fd, size)
        except BlockingIOError:
            if self.nonblocking:
                raise
            self.world.block("read requires bytes from the silent stderr writer")
        self.world.stderr_reads.append((boundary, self.child.exited, data))
        return data

    def readline(self, size=-1):
        # A blocking readline is detectable without allowing the fixture to block.
        line = bytearray()
        while size < 0 or len(line) < size:
            data = self.raw_read(1, "stderr.readline")
            line.extend(data)
            if data in {b"", b"\n"}:
                break
        return line.decode("utf-8")


class StderrReview(World):
    def __init__(self, *args):
        super().__init__(*args)
        self.stderr_reads = []
        self.stderr_events = []
        self.helper_trace = b""
        self.trace_data = None
        self.trace_fd = None
        self.partial_output_at_exit = None
        self.outside_stderr_writer = None
        self.writer_retained_at_exit = False

    def entry(self, operation, patched):
        try:
            super().entry(operation, patched)
        finally:
            if self.trace_fd is not None:
                os.close(self.trace_fd)
            if self.outside_stderr_writer is not None:
                os.fstat(self.outside_stderr_writer)
                self.writer_retained_at_exit = True
                os.close(self.outside_stderr_writer)

    def initial_exit(self, _label):
        return False  # The schedules make the exited child independently observable.

    def coverage_streams(self, child, _kwargs):
        if child.label != "bench" or child.stderr is None:
            raise FixtureError("the real bench owner must request stderr")
        child.stderr.close()
        child.stderr = ReviewStderrPipe(self, child)

    def launch(self, argv, **kwargs):
        child = super().launch(argv, **kwargs)
        if child.label != "bench" or child.ack_fd is None:
            raise FixtureError("the stderr schedule requires the actual Linux bench helper")
        child.ack = False
        original_poll, original_wait = child.poll, child.wait

        def poll():
            self.advance_stderr(child, "poll")
            return original_poll()

        def wait(timeout=None):
            self.advance_stderr(child, "wait")
            if not child.exited:
                if timeout is None:
                    self.block("wait requires a ready stderr or confirmation observation")
                self.clock.sleep(timeout)
                raise subprocess.TimeoutExpired(child.args, timeout)
            return original_wait(timeout)

        child.poll, child.wait = poll, wait
        if self.case.name in STDERR_TRACE:
            self.start_failed_helper(child)
            if "trace-ready" in self.case.events:
                self.finish_trace(child)
        else:
            compiler = "\n".join(STDERR_COMPILER)
            if self.case.name == "stderr-ready":
                child.stderr.write_bytes((compiler + "\n").encode())
                self.end_without_report(child)
            else:
                child.stderr.write_bytes(compiler.encode())
        return child

    def open_confirmation(self, fd, mode, **options):
        stream = super().open_confirmation(fd, mode, **options)
        if mode == "rb" and fd in self.pipe_writers:
            original_read = stream.read

            def read(size):
                data = original_read(size)
                if data and ("owner-report",) not in self.stderr_events:
                    self.stderr_events.append(("owner-report",))
                return data

            stream.read = read
        return stream

    def end_without_report(self, child):
        if self.case.input.endswith("-open"):
            self.outside_stderr_writer = os.dup(child.stderr.write_fd)
        child.stderr.finish()
        self.stderr_events.append(("exit", -9, self.outside_stderr_writer is not None))
        child.offer_exit(-9)

    def advance_stderr(self, child, _operation):
        if child.exited:
            return
        if self.case.name == "stderr-partial" and self.stderr_reads:
            self.partial_output_at_exit = self.stderr.getvalue()
            self.end_without_report(child)
        if self.trace_data is not None and ("owner-report",) in self.stderr_events:
            self.finish_trace(child)

    def start_failed_helper(self, child):
        inner = World(self.g, self.case, "inner", self.root)
        fault = RuntimeError("sample fault 804")

        def fail_sampler(adopter_pid=None):
            if adopter_pid != 12345:
                raise FixtureError("Linux helper did not reach sampler setup")
            inner.deliver("sampler", phase={"boundary": "sampler setup", "children": len(inner.children)})
            raise fault

        def record_write(fd, data):
            if fd != child.ack_fd:
                raise FixtureError("helper used the wrong private publication fd")
            self.stderr_events.append(("publication", json.loads(data), len(inner.children)))
            return os.write(fd, data)

        def duplicate(fd):
            if fd != 2:
                raise FixtureError("the helper did not duplicate its original stderr")
            return os.dup(child.stderr.write_fd)

        def redirect(fd, destination):
            if destination != 2 or self.trace_fd is not None:
                raise FixtureError("the helper did not redirect stderr to its private file")
            self.trace_fd = os.dup(fd)

        inner.mock_workload = fail_sampler
        helper_stderr_fd, child.supervisor_stderr_fd = child.supervisor_stderr_fd, None
        try:
            with ExitStack() as stack:
                token = self.g.h.CURRENT_STOP.set(None)
                stack.callback(self.g.h.CURRENT_STOP.reset, token)
                inner.instrument(stack)
                stack.enter_context(patch.object(self.g.h.os, "write", record_write))
                stack.enter_context(patch.object(self.g.h.os, "dup", duplicate))
                stack.enter_context(patch.object(self.g.h.os, "dup2", redirect))
                try:
                    self.g.h.linux_workload_entry(
                        self.lock_fd, child.ack_fd, child.request_fd,
                        child.details_fd, helper_stderr_fd if helper_stderr_fd is not None else -1,
                        (self.targets[child.label],), child.args,
                    )
                except RuntimeError as error:
                    if error is not fault:
                        raise
                    self.trace_data = traceback.format_exc().encode()
                else:
                    raise FixtureError("expected the real helper sampler exception to escape")
        finally:
            self.handler_scopes.append(("stderr-linux-helper", inner.handlers_snapshot()))
            self.delivered.extend(inner.delivered)
            self.delivery_phases.update(inner.delivery_phases)
            self.signals.raised.extend(inner.signals.raised)
            self.signals.reentered.extend(inner.signals.reentered)
            self.nested_children.extend(inner.children)
            self.launches.extend(inner.launches)
            self.actions.extend(inner.actions)
            # The simulated interpreter closes the private publication pipe on exit.
            os.close(child.ack_fd)
            child.ack_fd = None

    def finish_trace(self, child):
        self.helper_trace, self.trace_data = self.trace_data, None
        if self.trace_fd is None:
            child.stderr.write_bytes(self.helper_trace)
        else:
            if os.write(self.trace_fd, self.helper_trace) != len(self.helper_trace):
                raise FixtureError("the private helper file lost traceback bytes")
            os.close(self.trace_fd)
            self.trace_fd = None
        self.stderr_events.append(("traceback", len(self.helper_trace)))
        child.stderr.finish()
        self.stderr_events.append(("exit", 1, False))
        child.offer_exit(1)

class PostLaunchReview(StderrReview):
    """Deliver one owner stop on either side of the handoff to bench stderr."""

    def __init__(self, *args):
        super().__init__(*args)
        self.reader_entered = False
        self.published_report = None

    def launch(self, argv, **kwargs):
        child = World.launch(self, argv, **kwargs)
        if child.label != "bench" or child.ack_fd is None:
            raise FixtureError("expected the Linux bench supervisor and its private report pipe")
        child.stderr.write_bytes(("\n".join(STDERR_COMPILER) + "\n").encode())
        if self.case.input.endswith("-open"):
            self.outside_stderr_writer = os.dup(child.stderr.write_fd)
        child.stderr.finish()
        if "confirmed67" in self.case.events:
            self.published_report = [True, True, 67, None, False, None]
        elif "unconfirmed-EIO" in self.case.events:
            error = OSError(errno.EIO, os.strerror(errno.EIO))
            self.published_report = [True, False, None, None, False, str(error)]
        if self.published_report is not None:
            os.write(child.ack_fd, json.dumps(self.published_report).encode() + b"\n")
        for attr in ("ack_fd", "request_fd"):
            os.close(getattr(child, attr))
            setattr(child, attr, None)
        child.offer_exit(child.status)
        return child

    def instrument(self, stack):
        super().instrument(stack)
        active_class = self.g.h.ActiveWorkload
        initialize, stderr_lines = active_class.__init__, active_class.stderr_lines

        def launched(active, *args):
            initialize(active, *args)
            if self.case.stop == "post-launch":
                self.accept_owner_stop(active)

        def reading(active):
            self.reader_entered = True
            if self.case.stop == "first-read":
                self.accept_owner_stop(active)
            yield from stderr_lines(active)

        stack.enter_context(patch.object(active_class, "__init__", launched))
        stack.enter_context(patch.object(active_class, "stderr_lines", reading))

    def accept_owner_stop(self, active):
        stop = self.g.h.CURRENT_STOP.get()
        if self.children != [active.child] or stop is None or stop.signum is not None:
            raise FixtureError("the owner stop missed its post-Popen boundary")
        available = array("i", [0])
        fcntl.ioctl(active.stderr.fileno(), termios.FIONREAD, available, True)
        phase = {
            "child_handle": active.pid, "reader_entered": self.reader_entered,
            "exited": active.child.exited, "queued_bytes": available[0], "reads": len(self.stderr_reads),
        }
        self.deliver(self.case.stop, phase=phase)
        phase["accepted"] = stop.signum

def watchdog(w, stack):
    def environment(*args):
        w.deliver("environment")
        return original_environment(*args)

    original_environment = w.g.w.mutation_environment
    stack.enter_context(patch.object(w.g.w, "mutation_environment", environment))
    if w.case.name == "remove-mutation":
        original = w.g.w.TemporaryDirectory

        class RemoveError(original):
            def cleanup(self):
                super().cleanup()
                raise OSError(errno.EIO, "fixture directory removal failed")

        stack.enter_context(patch.object(w.g.w, "TemporaryDirectory", RemoveError))
    owner = os.getppid()
    if w.case.name == "owner-check":
        def getppid():
            w.deliver("getppid", phase={"boundary": "getppid", "owner": owner})
            return owner

        stack.enter_context(patch.object(w.g.w.os, "getppid", getppid, create=True))
    command = ["cargo", "mutants"] if w.case.name in WATCH_DIAGNOSTICS | {"watch-result", "watch-failure"} else ["fixture"]
    return w.g.w.watch(command, w.root, (1000, 10000), owner, w.lock_fd)

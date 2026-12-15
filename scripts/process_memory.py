"""Sample the live processes in a workload on macOS and Linux."""

import ctypes
import errno
import os
from pathlib import Path
import sys
from typing import NamedTuple


class Process(NamedTuple):
    pid: int
    executable: str
    memory_kib: int


class DarwinProcessLookupError(OSError):
    """An unexpected libproc failure, with enough context to identify the lookup."""

    def __init__(self, error, message, pid=None):
        super().__init__(error, message)
        self.pid = pid


class DarwinExecutableLookupError(DarwinProcessLookupError):
    """An unexpected failure reading a Darwin process's executable path."""


class DarwinProcessListError(DarwinProcessLookupError):
    """An unexpected failure listing the user's processes."""


class DarwinProcessStateError(DarwinProcessLookupError):
    """An unexpected failure reading a Darwin process's state."""


class RusageInfoV0(ctypes.Structure):
    # Darwin's struct rusage_info_v0, from <sys/resource.h>.
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [
        (field, ctypes.c_uint64) for field in (
            "user_time", "system_time", "pkg_idle_wkups", "interrupt_wkups", "pageins",
            "wired_size", "resident_size", "phys_footprint", "proc_start_abstime", "proc_exit_abstime",
        )
    ]


class DarwinProcesses:
    def __init__(self):
        self.libproc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
        self.libproc.proc_listpids.argtypes = [
            ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_int,
        ]
        self.libproc.proc_pid_rusage.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p]
        self.libproc.proc_pidpath.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32]
        self.libproc.proc_pidinfo.argtypes = [
            ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int,
        ]

    def pids(self):
        # PROC_RUID_ONLY from <sys/proc_info.h>. Allow for processes born while listing.
        selector, uid = 5, os.getuid()
        ctypes.set_errno(0)
        size = self.libproc.proc_listpids(selector, uid, None, 0)
        while size > 0:
            buffer = (ctypes.c_int * (size // ctypes.sizeof(ctypes.c_int) + 32))()
            ctypes.set_errno(0)
            used = self.libproc.proc_listpids(selector, uid, buffer, ctypes.sizeof(buffer))
            if 0 < used < ctypes.sizeof(buffer):
                return (pid for pid in buffer[:used // ctypes.sizeof(ctypes.c_int)] if pid > 0)
            if used <= 0:
                break
            size = used
        error = ctypes.get_errno()
        raise DarwinProcessListError(error, "libproc could not list workload processes (proc_listpids)")

    def live_parent(self, pid):
        # PROC_PIDT_SHORTBSDINFO. The fourth uint32_t is pbsi_status.
        info = (ctypes.c_uint32 * 32)()
        ctypes.set_errno(0)
        size = self.libproc.proc_pidinfo(pid, 13, 0, info, ctypes.sizeof(info))
        if size >= 4 * ctypes.sizeof(ctypes.c_uint32):
            return info[1] if info[3] != 5 else None  # SZOMB
        error = ctypes.get_errno()
        if error in (errno.ESRCH, errno.ENOENT, errno.EPERM):
            return None
        raise DarwinProcessStateError(error, f"libproc could not read process state for PID {pid} (proc_pidinfo)", pid)

    def memory_kib(self, pid):
        usage = RusageInfoV0()
        if self.libproc.proc_pid_rusage(pid, 0, ctypes.byref(usage)) == 0:
            return usage.phys_footprint // 1024
        if ctypes.get_errno() in (errno.ESRCH, errno.ENOENT):
            raise ProcessLookupError(pid)
        raise OSError(f"libproc could not read physical footprint for PID {pid}")

    def executable(self, pid):
        path = ctypes.create_string_buffer(4096)  # PROC_PIDPATHINFO_MAXSIZE
        ctypes.set_errno(0)
        if self.libproc.proc_pidpath(pid, path, ctypes.sizeof(path)) > 0:
            return os.fsdecode(path.value)
        error = ctypes.get_errno()
        if error in (errno.ESRCH, errno.ENOENT, errno.EPERM, errno.EACCES):
            return ""
        raise DarwinExecutableLookupError(
            error, f"libproc could not read executable path for PID {pid}: {os.strerror(error)}", pid,
        )


class LinuxProcesses:
    def __init__(self, proc=Path("/proc")):
        self.proc = proc

    def pids(self):
        return (int(entry.name) for entry in self.proc.iterdir() if entry.name.isdecimal())

    def status(self, pid):
        return dict(line.split(":", 1) for line in (self.proc / str(pid) / "status").read_text(errors="surrogateescape").splitlines())

    def parent_and_liveness(self, pid):
        status = self.status(pid)
        return int(status["PPid"]), status["State"].split()[0] not in {"Z", "X"}

    def live_parent(self, pid):
        parent, live = self.parent_and_liveness(pid)
        if live:
            return parent

    def memory_kib(self, pid):
        status = self.status(pid)
        return sum(int(status.get(field, "0").split()[0]) for field in ("VmRSS", "VmSwap"))

    def executable(self, pid):
        try:
            return os.readlink(self.proc / str(pid) / "exe").removesuffix(" (deleted)")
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            return ""


class WorkloadProcesses:
    adopter_pid = None

    def __init__(self, adopter_pid=None):
        self.adopter_pid = adopter_pid
        if sys.platform == "darwin":
            self.platform = DarwinProcesses()
        elif sys.platform == "linux":
            self.platform = LinuxProcesses()
        else:
            raise ValueError(f"Workload sampling is unavailable on {sys.platform}")

    def pids(self, on_lookup_error):
        # A recovery scan can survive a transient census failure. A failed
        # retry leaves detached processes unconfirmed and the lock inherited.
        for _ in range(2):
            try:
                return self.platform.pids()
            except DarwinProcessListError as error:
                if on_lookup_error is None:
                    raise
                on_lookup_error(error)
        return ()

    def group_alive(self, group, *, on_lookup_error=None, include_unknown=True):
        for pid in self.pids(on_lookup_error):
            try:
                if os.getpgid(pid) == group and self.platform.live_parent(pid) is not None:
                    return True
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                continue
            except DarwinProcessStateError as error:
                if on_lookup_error is None:
                    raise
                on_lookup_error(error)
                if include_unknown:
                    return True
        return False

    def members(self, root_pid, targets, *, on_lookup_error=None):
        if root_pid is None and not targets:
            return
        parents = {}
        live_pids = []
        for pid in self.pids(on_lookup_error):
            try:
                if isinstance(self.platform, LinuxProcesses):
                    # An exited thread-group leader can still be the parent
                    # shown for a child of one of its surviving threads.
                    parent, live = self.platform.parent_and_liveness(pid)
                else:
                    parent = self.platform.live_parent(pid)
                    live = parent is not None
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                continue
            except DarwinProcessStateError as error:
                if on_lookup_error is None:
                    raise
                on_lookup_error(error)
                # The executable can still establish membership in a private
                # target. There is no parent link to follow for this PID.
                parent, live = None, True
            if parent is not None:
                parents[pid] = parent
            if live:
                live_pids.append(pid)

        for pid in live_pids:
            # Cargo, rustc and other tools can run outside the target directory.
            ancestor = pid
            while ancestor and ancestor not in (root_pid, self.adopter_pid):
                ancestor = parents.get(ancestor)
            descendant = root_pid is not None and ancestor == root_pid
            adopted = self.adopter_pid is not None and ancestor == self.adopter_pid and pid != self.adopter_pid
            if not (descendant or adopted or isinstance(self.platform, DarwinProcesses)):
                continue
            try:
                executable = self.platform.executable(pid)
            except DarwinExecutableLookupError as error:
                if on_lookup_error is None:
                    raise
                on_lookup_error(error)
                executable = ""
            if descendant or (executable and any(target in Path(executable).parents for target in targets)):
                yield pid, executable

    def sample(self, root_pid, targets):
        for pid, executable in self.members(root_pid, targets):
            try:
                yield Process(pid, executable, self.platform.memory_kib(pid))
            except (FileNotFoundError, ProcessLookupError):
                continue

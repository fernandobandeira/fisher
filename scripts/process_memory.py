"""Sample the live processes in a workload's session on macOS and Linux."""

import ctypes
import errno
import os
from pathlib import Path
import sys
from typing import NamedTuple


class Process(NamedTuple):
    pid: int
    group: int
    memory_kib: int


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
        size = self.libproc.proc_listpids(selector, uid, None, 0)
        while size > 0:
            buffer = (ctypes.c_int * (size // ctypes.sizeof(ctypes.c_int) + 32))()
            used = self.libproc.proc_listpids(selector, uid, buffer, ctypes.sizeof(buffer))
            if 0 < used < ctypes.sizeof(buffer):
                return (pid for pid in buffer[:used // ctypes.sizeof(ctypes.c_int)] if pid > 0)
            if used <= 0:
                break
            size = used
        raise OSError("libproc could not list mutation workload processes")

    def alive(self, pid):
        # PROC_PIDT_SHORTBSDINFO. The fourth uint32_t is pbsi_status.
        info = (ctypes.c_uint32 * 32)()
        size = self.libproc.proc_pidinfo(pid, 13, 0, info, ctypes.sizeof(info))
        if size >= 4 * ctypes.sizeof(ctypes.c_uint32):
            return info[3] != 5  # SZOMB
        if ctypes.get_errno() in (errno.ESRCH, errno.ENOENT):
            return False
        raise OSError(f"libproc could not read process state for PID {pid}")

    def memory_kib(self, pid):
        usage = RusageInfoV0()
        if self.libproc.proc_pid_rusage(pid, 0, ctypes.byref(usage)) == 0:
            return usage.phys_footprint // 1024
        if ctypes.get_errno() in (errno.ESRCH, errno.ENOENT):
            raise ProcessLookupError(pid)
        raise OSError(f"libproc could not read physical footprint for PID {pid}")

    def executable(self, pid):
        path = ctypes.create_string_buffer(4096)  # PROC_PIDPATHINFO_MAXSIZE
        if self.libproc.proc_pidpath(pid, path, ctypes.sizeof(path)) > 0:
            return os.fsdecode(path.value)
        return ""


class LinuxProcesses:
    def __init__(self, proc=Path("/proc")):
        self.proc = proc

    def pids(self):
        return (int(entry.name) for entry in self.proc.iterdir() if entry.name.isdecimal())

    def status(self, pid):
        return dict(line.split(":", 1) for line in (self.proc / str(pid) / "status").read_text(errors="surrogateescape").splitlines())

    def alive(self, pid):
        return self.status(pid)["State"].split()[0] not in {"Z", "X"}

    def memory_kib(self, pid):
        status = self.status(pid)
        return sum(int(status.get(field, "0").split()[0]) for field in ("VmRSS", "VmSwap"))

    def executable(self, pid):
        try:
            return os.readlink(self.proc / str(pid) / "exe")
        except FileNotFoundError:
            return ""


class SessionProcesses:
    def __init__(self):
        if sys.platform == "darwin":
            self.platform = DarwinProcesses()
        elif sys.platform == "linux":
            self.platform = LinuxProcesses()
        else:
            raise ValueError(f"Mutation memory sampling is unavailable on {sys.platform}")

    def members(self, session):
        for pid in self.platform.pids():
            try:
                if os.getsid(pid) == session and self.platform.alive(pid):
                    yield pid, os.getpgid(pid)
            except (FileNotFoundError, ProcessLookupError):
                # A process can exit between listing and either query.
                continue

    def sample(self, session):
        for pid, group in self.members(session):
            try:
                yield Process(pid, group, self.platform.memory_kib(pid))
            except (FileNotFoundError, ProcessLookupError):
                continue

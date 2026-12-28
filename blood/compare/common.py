"""Isolated inputs, builds and command records for the Blood comparison."""

import hashlib
import json
import os
from pathlib import Path
import platform
import re
import select
import shutil
import signal
import subprocess
from threading import Lock, Timer
import time
from typing import NamedTuple

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CONTROL = "8deb2807e876d4f432a8ace03ba0bf291c396149"
RUST = "1.99.1"
BLOOD = "0.0.25"
CARGO = ["rustup", "run", RUST, "cargo"]
CONTROLLED_CPU = "generic"
IGNORED = shutil.ignore_patterns(".blood", ".git", "target", "__pycache__")
BUILD_ENV_PREFIXES = ("BLOOD_", "CARGO_BUILD_", "CARGO_PROFILE_", "CARGO_TARGET_", "RUSTC_")
BUILD_ENV_KEYS = {"RUSTC", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_INCREMENTAL"}


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def check_cargo_config(cwd, environment):
    # Cargo also merges config files from ancestors and its home directory.
    cargo_home = cwd / environment.get("CARGO_HOME", str(Path.home() / ".cargo"))
    for directory in (cargo_home, *(parent / ".cargo" for parent in cwd.resolve().parents)):
        if any((directory / name).is_file() for name in ("config", "config.toml")):
            raise ValueError(
                "external Cargo config can override comparison settings. "
                "Use an output directory and Cargo home without external config"
            )


class CommandResult(NamedTuple):
    stdout: str
    stderr: str
    seconds: float
    status: int


def kill_process_group(process):
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


def wait_for_exit(process, timeout):
    # Keep the child unreaped until the watchdog has stopped. Its process
    # group ID must not be recycled while we can still signal it.
    if hasattr(select, "kqueue"):
        queue = select.kqueue()
        try:
            watch = select.kevent(
                process.pid, filter=select.KQ_FILTER_PROC,
                flags=select.KQ_EV_ADD | select.KQ_EV_ONESHOT, fflags=select.KQ_NOTE_EXIT,
            )
            try:
                exited = bool(queue.control([watch], 1, timeout))
            except ProcessLookupError:
                # The child can exit before the watch is registered.
                exited = True
        finally:
            queue.close()
    else:
        lock = Lock()
        finished = False
        exited = True

        def expire():
            nonlocal exited
            with lock:
                if not finished:
                    exited = False
                    kill_process_group(process)

        watchdog = Timer(timeout, expire)
        watchdog.start()
        try:
            os.waitid(os.P_PID, process.pid, os.WEXITED | os.WNOWAIT)
        finally:
            with lock:
                finished = True
            watchdog.cancel()
            watchdog.join()

    if not exited:
        raise subprocess.TimeoutExpired(process.args, timeout)


class Evidence:
    def __init__(self, directory, mode):
        self.directory = directory.resolve()
        if self.directory == ROOT or ROOT in self.directory.parents:
            raise ValueError("use a new evidence directory outside the checkout")
        self.directory.mkdir()
        self.attempts = 0
        ignored = sorted(key for key in os.environ if key in BUILD_ENV_KEYS or key.startswith(BUILD_ENV_PREFIXES))
        self.environment = {key: value for key, value in os.environ.items() if key not in ignored}
        toolchain = {"BLOOD_TOOLCHAIN_AUTO": "0", "BLOOD_OFFLINE": "1"}
        self.environment.update(toolchain)
        self.manifest = {
            "toolchain_environment": toolchain,
            "mode": mode,
            "control_revision": CONTROL,
            "system": platform.platform(),
            "machine": platform.machine(),
            "python": platform.python_version(),
            "ignored_environment_names": ignored,
        }
        self.save_manifest()

    def save_manifest(self):
        write_json(self.directory / "manifest.json", self.manifest)

    def record_build(self, name, **settings):
        self.manifest.setdefault("builds", {}).setdefault(name, {}).update(settings)
        self.save_manifest()

    def run(self, label, command, cwd, *, overrides=None, timeout=300, check=True):
        self.attempts += 1
        prefix = f"{self.attempts:04d}-{label}"
        stdout = self.directory / f"{prefix}.stdout.log"
        stderr = self.directory / f"{prefix}.stderr.log"
        command = [str(arg) for arg in command]
        environment = {**self.environment, **(overrides or {})}
        if command[:len(CARGO)] == CARGO:
            check_cargo_config(cwd, environment)
        start = time.perf_counter()
        status = None
        outcome = "spawn failed"
        with stdout.open("wb") as output, stderr.open("wb") as errors:
            try:
                with subprocess.Popen(
                    command, cwd=cwd, env=environment, stdin=subprocess.DEVNULL,
                    stdout=output, stderr=errors, start_new_session=True,
                ) as process:
                    try:
                        wait_for_exit(process, timeout)
                    except BaseException as error:
                        if isinstance(error, subprocess.TimeoutExpired):
                            outcome = "timeout"
                        elif isinstance(error, KeyboardInterrupt):
                            outcome = "interrupted"
                        else:
                            outcome = "wait failed"
                        kill_process_group(process)
                        status = process.wait()
                        raise
                    status = process.wait()
                    outcome = "exited"
            finally:
                elapsed = time.perf_counter() - start
                with (self.directory / "commands.jsonl").open("a", encoding="utf-8") as records:
                    records.write(json.dumps({
                        "command": command, "directory": str(cwd), "environment": overrides or {},
                        "status": status, "outcome": outcome, "seconds": elapsed,
                        "stdout": stdout.name, "stderr": stderr.name,
                    }) + "\n")
        if check and status:
            raise ValueError(f"{label} exited {status}. See {stdout} and {stderr}")
        return CommandResult(
            stdout.read_text(encoding="utf-8", errors="replace"),
            stderr.read_text(encoding="utf-8", errors="replace"),
            elapsed,
            status,
        )


def archive_control(evidence):
    source = evidence.directory / "rust"
    source.mkdir()
    archive = evidence.directory / "source.tar"
    evidence.run("archive-control", ["git", "archive", "-o", archive, CONTROL], ROOT)
    evidence.manifest["control_archive_sha256"] = sha256(archive)
    evidence.run("extract-control", ["tar", "-xf", archive], source)
    evidence.manifest["cargo_lock_sha256"] = sha256(source / "Cargo.lock")
    archive.unlink()
    evidence.save_manifest()
    return source


def rust_version(evidence, source):
    result = evidence.run(
        "rustc-version", ["rustup", "run", RUST, "rustc", "--version", "--verbose"], source,
    )
    evidence.manifest["rustc"] = result.stdout.strip()
    evidence.save_manifest()


def build_control(evidence, source, *, controlled=False):
    if not controlled:
        rust_version(evidence, source)
    target = source / "target"
    command = [*CARGO, "build", "--locked", "--release", "-p", "fisher"]
    overrides = {}
    name = "rust_default"
    if controlled:
        target = evidence.directory / "rust-controlled-target"
        command += ["--target-dir", target, "--config", "profile.release.overflow-checks=true"]
        overrides["RUSTFLAGS"] = f"-C target-cpu={CONTROLLED_CPU}"
        name = "rust_controlled"
    evidence.record_build(name, profile="release", opt_level=3, overflow_checks=controlled,
                          target_cpu=CONTROLLED_CPU if controlled else "rustc target default")
    evidence.run(f"build-{name}", command, source, overrides=overrides)
    engine = target / "release/fisher"
    digest = sha256(engine)
    if not controlled:
        evidence.manifest["control_binary_sha256"] = digest
    evidence.record_build(name, binary_sha256=digest)
    return engine


def blood_version(evidence, source):
    version = evidence.run("blood-version", ["blood", "--version"], source).stdout
    if not re.match(rf"^blood {re.escape(BLOOD)}(?:\s|$)", version):
        raise ValueError(f"expected Blood {BLOOD}, received {version.strip()!r}")
    evidence.manifest["blood_compiler"] = version.strip()
    evidence.save_manifest()


def snapshot(evidence, source, destination, key):
    shutil.copytree(source, destination, ignore=IGNORED)
    evidence.manifest[key] = {
        file.relative_to(destination).as_posix(): sha256(file)
        for file in sorted(destination.rglob("*")) if file.is_file()
    }
    evidence.save_manifest()

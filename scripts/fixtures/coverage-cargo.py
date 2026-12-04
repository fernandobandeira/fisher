"""Stand in for Cargo in the overlapping coverage fixtures."""

import fcntl
import json
import os
from pathlib import Path
import signal
import sys
from time import sleep


def wait_for(path):
    while not path.exists():
        sleep(0.01)


def record_pid(root, name):
    pending = root / f"{name}.pending"
    pending.write_text(str(os.getpid()))
    pending.replace(root / f"{name}.pid")


def measure(root, package, case):
    target = root / "artifacts" / package
    for variable in ("CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR",
                     "CARGO_LLVM_COV_TARGET_DIR", "CARGO_LLVM_COV_BUILD_DIR"):
        assert Path(os.environ[variable]) == target, f"{package} has the wrong {variable}"

    # Record a launch only after taking the lock that marks its exit.
    with (root / f"{package}.exited").open("w") as exited:
        fcntl.flock(exited, fcntl.LOCK_EX)
        diagnose(f"test {package} started")
        record_pid(root, package)
        sibling = "xtask" if package == "search" else "search"
        wait_for(root / f"{sibling}.pid")

        if case == "interrupt" or (case == "sibling-fails" and package == "search"):
            signal.pause()
        if package == "search" and case == "launcher-killed":
            if os.fork() == 0:
                record_pid(root, "compiler")
                signal.pause()
                os._exit(2)
            wait_for(root / "compiler.pid")
            os.kill(os.getpid(), signal.SIGKILL)

        if package == "xtask" and case in ("both-fail", "sibling-fails"):
            if case == "both-fail":
                with (root / "search.exited").open() as search:
                    fcntl.flock(search, fcntl.LOCK_EX)
            diagnose("xtask failed")
            return 68

        if package == "search" and case == "late-log":
            with (root / "xtask.exited").open() as xtask:
                fcntl.flock(xtask, fcntl.LOCK_EX)
            sleep(0.3)

        path = f"crates/{package}/src/lib.rs"
        flag = "" if case == "flags" and package == "search" else "-Clink-dead-code"
        diagnose(f"     Running `rustc --crate-name {package} {path} {flag}`")
        covered = 7 if case == "floor" and package == "search" else 8 if package == "search" else 9
        print(json.dumps({"data": [{"files": [
            {"filename": str(root / path), "summary": {"regions": {"covered": covered, "count": 10}}},
        ]}]}))
        diagnose(f"test {package} finished")
        if package == "search" and case in ("search-fails", "both-fail"):
            sys.stdout.flush()
            os._exit(67)
    return 0


def diagnose(line):
    print(line, file=sys.stderr, flush=True)


if __name__ == "__main__":
    root = Path.cwd()
    if "--version" in sys.argv:
        print("cargo-llvm-cov 0.9.2")
    elif sys.argv[1] == "metadata":
        # Reverse the serial summary order to distinguish it from Cargo's order.
        names = ["xtask", "search"]
        print(json.dumps({
            "workspace_members": names,
            "packages": [
                {"id": name, "name": name, "manifest_path": str(root / "crates" / name / "Cargo.toml")}
                for name in names
            ],
        }))
    else:
        sys.exit(measure(root, sys.argv[sys.argv.index("--package") + 1], os.environ["FIXTURE_CASE"]))

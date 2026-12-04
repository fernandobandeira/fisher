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


def wait_for_exit(root, package):
    with (root / f"{package}.exited").open() as exited:
        fcntl.flock(exited, fcntl.LOCK_EX)
    # The exit could have released its flock before the guard reaped it.
    pid = int((root / f"{package}.pid").read_text())
    while True:
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return
        sleep(0.01)


def measure(root, package, case):
    other = "bench" if case.startswith("earlier-") else "xtask"
    target = root / "artifacts" / package
    if package == "search":
        assert sys.argv[-2:] == ["--", "--test-threads=1"], "search must use one test thread"
    for variable in ("CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR",
                     "CARGO_LLVM_COV_TARGET_DIR", "CARGO_LLVM_COV_BUILD_DIR"):
        assert Path(os.environ[variable]) == target, f"{package} has the wrong {variable}"

    # Record a launch only after taking the lock that marks its exit.
    with (root / f"{package}.exited").open("w") as exited:
        fcntl.flock(exited, fcntl.LOCK_EX)
        diagnose(f"test {package} started")
        record_pid(root, package)
        sibling = other if package == "search" else "search"
        wait_for(root / f"{sibling}.pid")

        earlier_fails = case in ("earlier-fails", "earlier-fails-malformed")
        if case in ("interrupt", "earlier-interrupt") or (earlier_fails and package == "search"):
            if case == "earlier-fails-malformed":
                diagnose("     Running `rustc --crate-name search 'unclosed`")
            diagnose("search incomplete" if package == "search" else "other incomplete", end="")
            if earlier_fails:
                (root / "search-partial").touch()
            signal.pause()
        if case == "interrupt-after-search-failed" and package != "search":
            with (root / "search.exited").open() as search_exit:
                fcntl.flock(search_exit, fcntl.LOCK_EX)
            record_pid(root, "interrupt-ready")
            signal.pause()
        if case == "replay-signal" and package == "search":
            diagnose("SEARCH-REPLAY-START")
            diagnose(("x" * 1000 + "\n") * 1000, end="")
            diagnose("SEARCH-REPLAY-END")
        if case in ("malformed-fails", "malformed-passes") and package == "search":
            diagnose("     Running `rustc --crate-name search 'unclosed`")
        if case in ("later-fails-search-fails", "later-fails-search-passes") and package == "search":
            if case.endswith("search-fails"):
                diagnose("test search::case ... FAILED")
            wait_for_exit(root, other)
        if package == "search" and case == "launcher-killed":
            if os.fork() == 0:
                record_pid(root, "compiler")
                signal.pause()
                os._exit(2)
            wait_for(root / "compiler.pid")
            os.kill(os.getpid(), signal.SIGKILL)

        if package == other and case in (
            "both-fail", "earlier-fails", "earlier-fails-second", "earlier-fails-malformed",
            "later-fails-search-fails", "later-fails-search-passes",
        ):
            if case in ("both-fail", "earlier-fails-second"):
                with (root / "search.exited").open() as search_exit:
                    fcntl.flock(search_exit, fcntl.LOCK_EX)
            if earlier_fails:
                wait_for(root / "search-partial")
            diagnose(f"{package} panic", end="" if case == "earlier-fails" else "\n")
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
        ], "functions": [{"filenames": [str(root / path)],
                          "regions": [[12, 5, 14, 6, 0, 0, 0, 0]]}]}]}))
        diagnose(f"test {package} finished", end="" if case == "unterminated" else "\n")
        if package == "search" and case in (
            "search-fails", "both-fail", "earlier-fails-second", "malformed-fails",
            "later-fails-search-fails", "interrupt-after-search-failed",
        ):
            diagnose("search panic: retained assertion text")
            sys.stdout.flush()
            os._exit(67)
    return 0


def diagnose(line, end="\n"):
    print(line, end=end, file=sys.stderr, flush=True)


if __name__ == "__main__":
    root = Path.cwd()
    if "--version" in sys.argv:
        print("cargo-llvm-cov 0.9.2")
    elif sys.argv[1] == "metadata":
        # Reverse the serial summary order to distinguish it from Cargo's order.
        names = ["bench" if os.environ["FIXTURE_CASE"].startswith("earlier-") else "xtask", "search"]
        print(json.dumps({
            "workspace_members": names,
            "packages": [
                {"id": name, "name": name, "manifest_path": str(root / "crates" / name / "Cargo.toml")}
                for name in names
            ],
        }))
    else:
        sys.exit(measure(root, sys.argv[sys.argv.index("--package") + 1], os.environ["FIXTURE_CASE"]))

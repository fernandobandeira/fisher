"""Observe the receiving SelectiveSearch value in a disposable UCI build."""

import argparse
import runpy
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
replace = runpy.run_path(str(HERE / "faults.py"))["replace"]
ROOT = HERE.parents[4]
PATCH = HERE / "observe-mode.patch"
COMMAND = (
    "cargo", "test", "--locked", "-p", "fisher", "--test", "transcripts",
    "transcripts_prove_mates_and_deliver", "--", "--nocapture",
)


def run(log):
    environment = dict(os.environ, FISHER_ITERATION_19_MODE_TRACE="1")
    result = subprocess.run(
        COMMAND, env=environment, cwd=ROOT, text=True, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    log.write_text(result.stdout)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path)
    parser.add_argument("--faults", action="store_true")
    args = parser.parse_args()
    args.logs.mkdir(parents=True, exist_ok=True)

    def check():
        subprocess.run([sys.executable, str(HERE / "activate.py"), "check"], cwd=ROOT, check=True)

    def patch(*flags):
        subprocess.run(["git", "apply", *flags, str(PATCH)], cwd=ROOT, check=True)

    check()
    patch("--check")
    patch()
    try:
        control = run(args.logs / "mode-control.log")
        if control.returncode or "2 passed; 0 failed" not in control.stdout:
            raise ValueError("the 96 observed mate sessions did not pass (see logs)")
        if args.faults:
            faults = {
                "mate-limits": "request.limits.mate.is_some()",
                "several-variations": "request.requested_variations.get() > 1",
            }
            for name, condition in faults.items():
                with replace(
                    "crates/deepening/src/lib.rs",
                    ".with_selective_search(game.selective_search);",
                    f".with_selective_search(game.selective_search ^ ({condition}));",
                ):
                    faulty = run(args.logs / f"mode-{name}-fault.log")
                if not faulty.returncode or "2 failed" not in faulty.stdout or "actual receiving SelectiveSearch" not in faulty.stdout:
                    raise ValueError(f"{name}: wrong mode did not reach its intended failure (see logs)")
                restored = run(args.logs / f"mode-{name}-restored.log")
                if restored.returncode or "2 passed; 0 failed" not in restored.stdout:
                    raise ValueError(f"{name}: restored mode test failed (see logs)")
                print(f"{name}: both receiving modes failed as intended, then passed after restoration")
    finally:
        patch("--reverse")
        check()
    print("verified each requested mode in the 96 mate sessions")


if __name__ == "__main__":
    main()

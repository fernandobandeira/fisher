"""Observe the receiving SelectiveSearch value in a disposable UCI build."""

import argparse
from contextlib import nullcontext
import runpy
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
replace = runpy.run_path(str(HERE / "faults.py"))["replace"]
ROOT = HERE.parents[4]
PATCH = HERE / "observe-mode.patch"
SESSION = ROOT / "crates/uci/src/session.rs"
COMMAND = (
    "cargo", "test", "--locked", "-p", "fisher", "--test", "transcripts",
)
MATES = "transcripts_prove_mates_and_deliver"
DELIVERY = "selective_node_limits_report_only_the_completed_depth_and_ponder"
DELIVERY_CASES = 'for case in cases(corpus!("delivery")) {'
RECEIVER = "        let (result, hits) = minimax_variations_with_tablebase("
MODE_TRACE = '    if option_env!("FISHER_ITERATION_19_MODE_TRACE").is_some() {'


def run(test, log):
    environment = dict(os.environ, FISHER_ITERATION_19_MODE_TRACE="1")
    result = subprocess.run(
        (*COMMAND, test, "--", "--nocapture"),
        env=environment, cwd=ROOT, text=True, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    log.write_text(result.stdout)
    return result


def observe_delivery(logs, delivery, faults):
    focus = nullcontext()
    if delivery == "first":
        focus = replace(
            "crates/fisher/tests/staged/iteration_19/transcripts.rs",
            DELIVERY_CASES, DELIVERY_CASES.replace(")) {", ")).into_iter().take(1) {"),
        )
    with focus:
        control = run(DELIVERY, logs / "mode-delivery-control.log")
        if control.returncode or "1 passed; 0 failed" not in control.stdout:
            raise ValueError("the observed node-limited delivery did not pass (see logs)")
        if faults:
            controls = (
                (
                    "exact-interrupted-depth", "crates/deepening/src/lib.rs", RECEIVER,
                    """        if limits.node_limit.is_some() && depth == 6 {
            memory = memory.with_selective_search(false);
        }
""" + RECEIVER,
                    "actual receiving SelectiveSearch at depth 6",
                ),
                (
                    "missing-interrupted-receiver", "crates/search/src/lib.rs", MODE_TRACE,
                    MODE_TRACE.replace(".is_some() {", ".is_some() && root.depth != 6 {"),
                    "go nodes 9263, MultiPV 1: trace does not cover each requested receiving depth",
                ),
            )
            for name, path, old, wrong, expected in controls:
                with replace(path, old, wrong):
                    faulty = run(DELIVERY, logs / f"mode-{name}-fault.log")
                if not faulty.returncode or expected not in faulty.stdout:
                    raise ValueError(f"{name}: wrong delivery did not reach its intended failure")
                restored = run(DELIVERY, logs / f"mode-{name}-restored.log")
                if restored.returncode or "1 passed; 0 failed" not in restored.stdout:
                    raise ValueError(f"{name}: restored delivery mode test failed (see logs)")
                print(f"{name}: receiving mode trace failed as intended, then passed after restoration")
    print(f"verified each receiving depth of node-limited delivery ({delivery})")


def observe_hidden_mate(logs):
    writer = "crates/uci/src/lib.rs"
    with replace(
        writer, '                write!(output, "{score}")?;',
        """                let hide_mate = multipv.is_some_and(|place| place >= 10)
                    && pv.len() > usize::from(*depth)
                    && matches!(score, SearchScore::Mate { .. });
                if hide_mate {
                    output.write_str("cp 0")?;
                } else {
                    write!(output, "{score}")?;
                }""",
    ), replace(
        writer, "                    for movement in *pv {",
        "                    for movement in pv.iter().take(pv.len() - usize::from(hide_mate)) {",
    ):
        faulty = run(MATES, logs / "mode-hidden-mate-fault.log")
    if not faulty.returncode or "2 failed" not in faulty.stdout or "mate reports differ from actual search results" not in faulty.stdout:
        raise ValueError("the paired score and line fault missed its intended failure")
    restored = run(MATES, logs / "mode-hidden-mate-restored.log")
    if restored.returncode or "2 passed; 0 failed" not in restored.stdout:
        raise ValueError("the restored mate reports did not pass (see logs)")
    print("both receiving modes rejected the paired score and line fault and passed after restoration")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path)
    parser.add_argument("--faults", action="store_true")
    parser.add_argument("--delivery", choices=("first", "all"), default="first")
    parser.add_argument("--trial-search-sha256", help="search library digest from the reviewed trial")
    args = parser.parse_args()
    if args.trial_search_sha256 is not None and args.delivery != "all":
        parser.error("--trial-search-sha256 requires --delivery all")
    args.logs.mkdir(parents=True, exist_ok=True)

    def check():
        if args.trial_search_sha256 is None:
            subprocess.run([sys.executable, str(HERE / "activate.py"), "check"], cwd=ROOT, check=True)
        else:
            activation = runpy.run_path(str(HERE / "activate.py"))
            activation["check_trial"](args.trial_search_sha256)

    def patch(*flags):
        subprocess.run(["git", "apply", *flags, str(PATCH)], cwd=ROOT, check=True)

    check()
    session_before = SESSION.read_bytes()
    patch("--check")
    patch()
    try:
        control = run(MATES, args.logs / "mode-control.log")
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
                    faulty = run(MATES, args.logs / f"mode-{name}-fault.log")
                if not faulty.returncode or "2 failed" not in faulty.stdout or "actual receiving SelectiveSearch" not in faulty.stdout:
                    raise ValueError(f"{name}: wrong mode did not reach its intended failure (see logs)")
                restored = run(MATES, args.logs / f"mode-{name}-restored.log")
                if restored.returncode or "2 passed; 0 failed" not in restored.stdout:
                    raise ValueError(f"{name}: restored mode test failed (see logs)")
                print(f"{name}: both receiving modes failed as intended, then passed after restoration")
            observe_hidden_mate(args.logs)
        observe_delivery(args.logs, args.delivery, args.faults)
    finally:
        patch("--reverse")
        if SESSION.read_bytes() != session_before:
            raise ValueError("the UCI report source changed during the observation")
        check()
    print("verified each requested mode in the 96 mate sessions")


if __name__ == "__main__":
    main()

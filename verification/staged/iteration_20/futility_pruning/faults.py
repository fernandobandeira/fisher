#!/usr/bin/env python3
"""Run live retained-search faults or source-copy faults in an activated export."""

import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import re
import subprocess
import sys

from activate import BUNDLE, exported, inventory, regular, require


SEARCH = "crates/search/src/lib.rs"
TABLE = "crates/search/src/transposition_table.rs"
DRAW = "crates/search/src/draws.rs"
TRIAL = "tests::null_move_trial::"
MODE = "tests::search_mode::changing_a_game_mode_reaches_the_table_used_by_deepening"
KILLERS = [TRIAL + name for name in (
    "eight_king_replies_ignore_both_killer_slots",
    "mirrored_eight_king_replies_ignore_both_killer_slots",
    "ten_quiet_replies_ignore_both_killer_slots",
    "mirrored_ten_quiet_replies_ignore_both_killer_slots",
)]
SHORT = [TRIAL + name for name in (
    "short_history_ends_at_the_null_move",
    "mirrored_short_history_ends_at_the_null_move",
)]
LONG = [TRIAL + name for name in (
    "long_history_ends_at_the_null_move",
    "mirrored_long_history_ends_at_the_null_move",
)]
CONTROLS = [TRIAL + "the_four_history_controls_keep_their_own_cutoffs"]


@contextmanager
def replaced(root, changes):
    originals = {}
    try:
        for file, old, new in changes:
            path = root / file
            data = regular(path)
            originals.setdefault(path, data)
            require(data.count(old) == 1, f"one fault anchor required in {file}: {old!r}")
            path.write_bytes(data.replace(old, new))
        yield
    finally:
        for path, data in originals.items():
            path.write_bytes(data)


def fault_test(root, logs, name, target, tested, changes, failures, message):
    env = os.environ.copy()
    env.setdefault("CARGO_BUILD_JOBS", "2")
    env.setdefault("RUST_TEST_THREADS", "2")
    command = ["cargo", "test", "--locked", *target, "--", "--exact", *tested]
    def run(label, expected, reason):
        result = subprocess.run(command, cwd=root, env=env, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        (logs / f"{name}-{label}.log").write_text(result.stdout)
        require(re.search(rf"^running {len(tested)} tests?$", result.stdout, re.MULTILINE),
                f"{name}: did not run all named tests ({label})")
        seen = dict(re.findall(r"^test (\S+) \.\.\. (ok|FAILED)$", result.stdout, re.MULTILINE))
        require(seen == {test: "FAILED" if test in expected else "ok" for test in tested},
                f"{name}: unexpected test outcomes ({label}): {seen}")
        require(result.returncode == (101 if expected else 0),
                f"{name}: unexpected Cargo exit ({label}): {result.returncode}")
        if expected:
            for test in expected:
                section = result.stdout.split(f"---- {test} stdout ----\n", 1)[1].split("\n---- ", 1)[0]
                require(reason in section, f"{name}: {test} failed for another reason")
    run("before", [], "")
    with replaced(root, changes):
        run("fault", failures, message)
    run("restored", [], "")
    print(f"{name}: {len(failures)} selected assertions rejected the fault; all {len(tested)} restored",
          flush=True)


def copy_faults(root, logs):
    groups = (
        ("search", "iteration_18_sources", "null_move_trial.rs",
         "active_null_move_trial_matches_the_staged_source", "the active null move trial differs"),
        ("search", "iteration_19_sources", "late_move_reduction.rs",
         "active_iteration_19_sources_match_the_staged_sources_after_the_test_marker",
         "expected the test marker followed by the staged bytes"),
        ("search", "iteration_19_sources", "futility_pruning.rs",
         "active_iteration_19_sources_match_the_staged_sources_after_the_test_marker",
         "expected the test marker followed by the staged bytes"),
        ("deepening", "iteration_18_sources", "search_mode.rs",
         "active_search_mode_matches_the_staged_source", "the active deepening search mode tests differ"),
        ("deepening", "iteration_19_sources", "limited_delivery.rs",
         "active_limited_delivery_matches_the_staged_source_after_the_test_marker",
         "expected the test marker followed by the staged bytes"),
        ("fisher", "iteration_20_sources", "transcripts.rs",
         "active_transcripts_match_the_staged_source_after_the_test_marker",
         "the active transcripts differ"),
    )
    for crate, target, filename, test, reason in groups:
        active = f"crates/{crate}/src/tests/{filename}"
        if crate == "fisher":
            active = f"crates/{crate}/tests/support/futility_pruning_transcripts.rs"
        dormant = f"crates/{crate}/tests/staged/iteration_20_futility/{filename}"
        for side, path in (("active", active), ("staged", dormant)):
            data = regular(root / path)
            changes = [(path, data, data + b" ")]
            fault_test(root, logs, f"{crate}-{filename}-{side}", ["-p", crate, "--test", target],
                       [test], changes, [test], reason)


def engine_faults(root, logs):
    for name, expression, message in (
        ("no-clear-to-exact", "previous != selective && selective", "selective to exact must clear"),
        ("no-clear-to-selective", "previous != selective && !selective", "exact to selective must clear"),
        ("no-exact-reuse", "previous != selective || !selective", "exact reuse control"),
        ("no-selective-reuse", "previous != selective || selective", "selective reuse control"),
    ):
        old = b".is_some_and(|previous| previous != selective)"
        new = f".is_some_and(|previous| {expression})".encode()
        fault_test(root, logs, name, ["-p", "deepening", "--lib"], [MODE],
                   [(TABLE, old, new)], [MODE], message)
    for extra in (0, 1):
        old = b"    let killers = killer_index\n        .and_then"
        new = (
            f"    let killers = killer_index\n"
            f"        .or_else(|| progress.below_null_move.then_some(ply_index + {extra}))\n"
            f"        .and_then"
        ).encode()
        # Keep the nominal trace index. The wrong copy reads a killer in
        # addition to what that trace says, so real order must expose it.
        fault_test(root, logs, f"read-killer-plus-{extra}", ["-p", "search", "--lib"], KILLERS,
                   [(SEARCH, old, new)], KILLERS, "reply order")
    for switched in (False, True):
        old = b"    let earlier = std::mem::take(&mut progress.earlier);\n"
        new = b"    let earlier = progress.earlier.clone();\n"
        changes = [
            (DRAW, b"#[derive(Default)]\npub(super) struct EarlierPositions",
             b"#[derive(Clone, Default)]\npub(super) struct EarlierPositions"),
            (SEARCH, old, new),
        ]
        if not switched:
            changes.append((SEARCH, b"    progress.earlier.push(&switched);\n", b""))
        fault_test(root, logs, f"retain-history-switched-{switched}", ["-p", "search", "--lib"],
                   SHORT + LONG + CONTROLS, changes, LONG + (SHORT if not switched else []),
                   "null move score")


def variation_and_depth_faults(root, logs):
    call = b"""    let trial_length = match try_null_move(
        position,
        (ply, remaining_depth),
        window,
        progress,
        replies,
        before_node,"""
    definition = b"fn try_null_move(\n    position: &Position,"
    no_previous = b"    let previous: &[Move] = &[];"
    changes = [
        (SEARCH, call, call.replace(b"        position,", b"        previous,\n        position,")),
        (SEARCH, definition, definition.replace(b"    position:", b"    inherited: &[Move],\n    position:")),
        (SEARCH, no_previous, b"    let previous: &[Move] = inherited;"),
    ]
    fault_test(root, logs, "forwarded-previous-variation", ["-p", "search", "--lib"],
               KILLERS, changes, KILLERS, "previous variation crossed the trial")
    regular_depth = b"    progress.selective_depth = progress.selective_depth.max(ply);"
    wrong_depth = b"    progress.selective_depth = progress.selective_depth.max(ply.saturating_add(1));"
    tested = ["tests::late_move_reduction::real_table_origin_and_remembered_returns_have_distinct_retries"]
    fault_test(root, logs, "depth-beyond-any-play", ["-p", "search", "--lib"], tested,
               [(SEARCH, regular_depth, wrong_depth)], tested, "selective depth follows actual plays")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("logs", type=Path)
    parser.add_argument("faults", choices=("copies", "engine", "variation-and-depth"))
    args = parser.parse_args()
    root, logs = args.root.resolve(), args.logs.resolve()
    exported(root)
    require(not logs.is_relative_to(root), "fault logs must be outside the disposable export")
    require((root / BUNDLE / "faults.py").is_file(), "missing reviewed fault procedure")
    trees = regular(root / ".git/futility-trees").decode().splitlines()
    require(inventory(root) == trees[1], "start on the recorded activation tree")
    logs.mkdir(parents=True, exist_ok=True)
    runs = {"copies": copy_faults, "engine": engine_faults, "variation-and-depth": variation_and_depth_faults}
    runs[args.faults](root, logs)
    require(inventory(root) == trees[1], "fault procedure did not restore the activation tree")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

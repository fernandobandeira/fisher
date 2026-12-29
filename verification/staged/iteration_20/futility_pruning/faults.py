#!/usr/bin/env python3
"""Run retained-search, source-copy and derived-table faults in an activated export."""

import argparse
from contextlib import contextmanager
from pathlib import Path
import re
import subprocess
import sys

from activate import BUNDLE, STAGE, TABLES, child_environment, exported, inventory, regular, require
from verify import panic_lines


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


def fault_test(root, logs, name, target, tested, changes, failures, message, baseline=None):
    env = child_environment()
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
                assertion, _, _ = panic_lines(result.stdout, test, single=False)
                require(reason in assertion, f"{name}: {test} failed for another reason")
    old_failures, old_reason = baseline or ([], "")
    run("before", old_failures, old_reason)
    with replaced(root, changes):
        run("fault", failures, message)
    run("restored", old_failures, old_reason)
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


def wrong_table_bytes(name, data):
    if name == "nodes.tsv":
        # Search uses the observed reply counts, not the model-fault column.
        lines = data.splitlines(keepends=True)
        headings = next(index for index, line in enumerate(lines) if not line.startswith(b"#"))
        column = lines[headings].rstrip(b"\n").split(b"\t").index(b"extra-node-shows-in")
        values = lines[headings + 1].split(b"\t")
        cell = values[column]
        require(cell and cell[:1] != b"x", "need an editable node field")
        values[column] = b"x" + cell[1:]
        lines[headings + 1] = b"\t".join(values)
        return b"".join(lines)
    require(data.startswith(b"# "), "need an editable table comment")
    return data[:1] + b"X" + data[2:]


def table_faults(root, logs):
    tested = ["derived_tables_match_protected_inputs"]
    for original, (_, crates) in TABLES.items():
        name = Path(original).name
        for crate in crates:
            path = f"crates/{crate}/{STAGE}/{name}"
            data = regular(root / path)
            changed = wrong_table_bytes(name, data)
            require(len(changed) == len(data) and sum(a != b for a, b in zip(data, changed)) == 1,
                    f"{path}: the fault must change exactly one byte")
            fault_test(root, logs, f"{crate}-{name}", ["-p", crate, "--test", "iteration_20_tables"],
                       tested, [(path, data, changed)], tested,
                       f"{original}: active table differs from the protected inputs at byte")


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
    targeted = [
        TRIAL + f"forwarding_{position}_{seed}"
        for position in ("eight_king_replies", "eight_king_replies_mirrored",
                         "ten_quiet_replies", "ten_quiet_replies_mirrored")
        for seed in ("without_killer", "killer_at_ply", "killer_after_ply")
    ]
    targeted.append(TRIAL + "interrupted_trials_keep_one_enter_before_any_reply")
    fault_test(root, logs, "forwarded-previous-variation", ["-p", "search", "--lib"],
               targeted, changes, targeted, "previous variation crossed the trial")
    regular_depth = b"    progress.selective_depth = progress.selective_depth.max(ply);"
    wrong_depth = b"    progress.selective_depth = progress.selective_depth.max(ply.saturating_add(1));"
    tested = [
        "tests::late_move_reduction::real_table_origin_and_remembered_returns_have_distinct_retries",
        "tests::late_move_reduction::futility_pruning::direct_accounting_refuses_bad_plays_and_admissions",
    ]
    fault_test(root, logs, "depth-beyond-any-play", ["-p", "search", "--lib"], tested,
               [(SEARCH, regular_depth, wrong_depth)], tested, "selective depth follows actual plays")

def empty_e3_faults(root, logs):
    null = "crates/search/src/tests/null_move_trial.rs"
    receiving = "crates/search/src/tests/late_move_reduction.rs"
    discovered = "tests::late_move_reduction::discovered_and_castling_checks_receive_the_ordinary_depth"
    selectors = {
        "a_played_capture_resets_the_callers_length": b'starts_with("capture-leaves-seven")',
        "loaded_tables_do_not_disable_a_trial_above_the_probe_limit": b'"control" | "control-mirrored"',
        "repetitions_wholly_below_a_trial_still_draw": b'starts_with("third-occurrence")',
        "a_second_occurrence_after_root_keeps_its_legal_ply_below_a_trial": b'starts_with("third-occurrence")',
        "a_trial_refuses_a_matching_score_that_answers_an_ordinary_search": b'starts_with("control-tried-and-failed")',
    }
    changes = []
    for test, selector in selectors.items():
        scope = regular(root / null).split(f"fn {test}() {{".encode(), 1)[1].split(b"    .collect();", 1)[0]
        if b".collect();" in scope:
            scope = scope.split(b".collect();", 1)[0]
        before = f"fn {test}() {{".encode() + scope
        require(before.count(selector) == 1, f"{test}: one checked selector")
        changes.append((null, before, before.replace(selector, selector.replace(b'"', b'"absent-', 1))))
    # The two-name selector must empty both sides.
    file, old, new = changes[1]
    changes[1] = (file, old, new.replace(b'"control-mirrored"', b'"absent-control-mirrored"'))
    for selector in (b'.starts_with("discovered-check")', b'.starts_with("castling-that-checks")'):
        changes.append((receiving, selector, selector.replace(b'"', b'"absent-', 1)))
    tested = [TRIAL + name for name in selectors] + [discovered]
    fault_test(root, logs, "empty-e3-selections", ["-p", "search", "--lib"], tested,
               changes, tested, "E3 selection", ([discovered], "complete move charge"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("logs", type=Path)
    parser.add_argument("faults", choices=("copies", "tables", "engine", "variation-and-depth", "empty-e3"))
    args = parser.parse_args()
    root, logs = args.root.resolve(), args.logs.resolve()
    exported(root)
    require(not logs.is_relative_to(root), "fault logs must be outside the disposable export")
    require((root / BUNDLE / "faults.py").is_file(), "missing reviewed fault procedure")
    trees = regular(root / ".git/futility-trees").decode().splitlines()
    require(inventory(root) == trees[1], "start on the recorded activation tree")
    logs.mkdir(parents=True, exist_ok=True)
    runs = {
        "copies": copy_faults,
        "tables": table_faults,
        "engine": engine_faults,
        "variation-and-depth": variation_and_depth_faults,
        "empty-e3": empty_e3_faults,
    }
    runs[args.faults](root, logs)
    require(inventory(root) == trees[1], "fault procedure did not restore the activation tree")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

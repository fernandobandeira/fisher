#!/usr/bin/env python3
"""Single-fault controls for a disposable tree with the verifier activated."""

import argparse
from contextlib import contextmanager
from pathlib import Path
import subprocess
import sys

TABLE = Path("crates/search/src/transposition_table.rs")
SEARCH = Path("crates/search/src/lib.rs")
DRAWS = Path("crates/search/src/draws.rs")
SYZYGY = Path("crates/search/src/syzygy.rs")
BASE = "c5d4f31058a474da9d6855a95ef2ad0bace887bd"
WITNESS = "tests::halfmove_clock::"
TRANSCRIPT = "halfmove_clock::staged_halfmove_clocks_report_each_exact_rank"
ENTRIES = WITNESS + "entries::"
TRACES = WITNESS + "retained_scores_are_refused_but_their_moves_are_kept"
ZERO_PROBE = WITNESS + "the_clock_zero_child_can_probe_without_a_seed"
REFRESH = ENTRIES + "a_move_alone_refresh_keeps_the_actual_stored_clock_and_plies"


def change(text, old, new, count=1):
    if text.count(old) != count:
        raise ValueError(f"wanted {count} occurrence(s) of {old!r}")
    return text.replace(old, new)


def exact_clock(text):
    text = change(text, "from_probe: bool,\n}", "from_probe: bool,\n    clock: u64,\n    plies: Option<u64>,\n}")
    text = change(text, "from_probe: false,", "from_probe: false,\n            clock: 0,\n            plies: None,")
    text = change(text, "from_probe: true,", "from_probe: true,\n                clock: 0,\n                plies: None,")
    text = change(
        text,
        ".then(|| StoredScore::from_search(score, window, ply));",
        ".then(|| StoredScore { clock: halfmove_clock, plies: Some(1), ..StoredScore::from_search(score, window, ply) });",
    )
    text = change(text, "entry.remaining_depth == remaining_depth", "score.plies.is_some() && score.clock == halfmove_clock && entry.remaining_depth == remaining_depth")
    return change(
        text, "clock_and_plies: None,",
        "clock_and_plies: self.score.filter(|score| !score.from_probe).and_then(|score| Some((score.clock, usize::try_from(score.plies?).ok()?))),",
    )


def variations_only(table, search):
    table = change(
        table, "(score, window): (i32, (i32, i32)),",
        "(score, window): (i32, (i32, i32)),\n        plies: Option<u64>,",
    )
    table = change(table, "clock: halfmove_clock, plies: Some(1),", "clock: halfmove_clock, plies,")
    table = change(
        table, "score.plies.is_some() && score.clock == halfmove_clock &&",
        """(score.clock == halfmove_clock || score.plies.is_some_and(|plies| {
                    score.clock.max(halfmove_clock).saturating_add(plies) < FIFTY_MOVE_PLIES
                })) &&""",
    )
    search = change(search, "(best.score, (alpha, beta)),", "(best.score, (alpha, beta)),\n        None,")
    search = change(
        search, "(best.score, (-i32::MAX, i32::MAX)),",
        """(best.score, (-i32::MAX, i32::MAX)),
            Some(best.moves.iter().scan(*position, |current, &movement| {
                *current = current.play(movement)?;
                (current.halfmove_clock() != 0).then_some(())
            }).count().try_into().unwrap_or(u64::MAX)),""",
    )
    return table, search


def patch(mode, original):
    if mode in ("margin", "overflow", "mate-distance"):
        replacement = {
            "margin": ("< FIFTY_MOVE_PLIES", "< FIFTY_MOVE_PLIES - 1"),
            "overflow": ("halfmove_clock.saturating_add(u64::from(remaining_depth))",
                         "(halfmove_clock + u64::from(remaining_depth))"),
            "mate-distance": ("Self::shift_distance(value, i32::from(ply))",
                              "Self::shift_distance(value, i32::from(ply) + i32::from(ply == 0))"),
        }[mode]
        return {TABLE: change(original[TABLE], *replacement)}

    table = exact_clock(original[TABLE])
    if mode == "variation-only":
        table, search = variations_only(table, original[SEARCH])
        return {TABLE: table, SEARCH: search}
    if mode == "draw-first":
        draws = change(original[DRAWS], "\n        && (!position.is_in_check() || !position.legal_moves().is_empty())", "")
        return {TABLE: table, DRAWS: draws}
    if mode == "no-probe":
        syzygy = change(original[SYZYGY], "position.halfmove_clock() != 0 {",
                        "position.halfmove_clock() != 0 || (ply, remaining_depth) == (1, 1) {")
        return {TABLE: table, SYZYGY: syzygy}
    if mode == "no-hint":
        table = change(table, "        #[cfg(test)]\n        Self::observe_read(",
                       "        let movement = entry.movement().filter(|_| !entry.score.is_some_and(|score| score.clock != halfmove_clock));\n        #[cfg(test)]\n        Self::observe_read(")
        table = change(table, "(entry.movement(), cutoff)", "(movement, cutoff)", 2)
    if mode in ("refresh-clock", "refresh-plies"):
        field = "clock: 99" if mode == "refresh-clock" else "plies: Some(0)"
        table = change(table, "                    ..entry", f"                    score: entry.score.map(|score| StoredScore {{ {field}, ..score }}),\n                    ..entry")
    return {TABLE: table}


@contextmanager
def disposable(root, mode):
    paths = (TABLE, SEARCH, DRAWS, SYZYGY)
    original = {name: (root / name).read_bytes() for name in paths}
    modifications = patch(mode, {name: data.decode("utf-8") for name, data in original.items()})
    try:
        for name, text in modifications.items():
            (root / name).write_bytes(text.encode("utf-8"))
        yield
    finally:
        for name in modifications:
            (root / name).write_bytes(original[name])


def test(root, name, diagnostic=None, release=True):
    test_target = ["-p", "fisher", "--test", "transcripts"] if name == TRANSCRIPT else ["-p", "search", "--lib"]
    profile = ["--release"] if release else []
    command = ["cargo", "test", "--locked", *profile, *test_target, "--", "--exact", name, "--nocapture"]
    result = subprocess.run(command, cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    print(result.stdout, end="")
    success = f"test {name} ... ok"
    failure = f"test {name} ... FAILED"
    if diagnostic is None:
        if result.returncode or result.stdout.count(success) != 1:
            raise ValueError(f"expected exactly one intact pass: {name}")
    elif not result.returncode or result.stdout.count(failure) != 1 or diagnostic not in result.stdout:
        raise ValueError(f"expected one failure of {name} with {diagnostic!r}")


def run(root, mode):
    if mode == "retained":
        test(root, TRANSCRIPT, "10 differences:")
        test(root, TRACES, "10 incompatible reads:")
        return
    with disposable(root, mode):
        if mode == "exact":
            test(root, TRANSCRIPT)
            test(root, TRACES)
            test(root, REFRESH)
            test(root, ENTRIES + "a_safe_different_clock_and_the_exact_clock_can_end_search", "safe reuse at halfmove clock 1")
        elif mode == "margin":
            test(root, TRANSCRIPT, "w3-97 Retained")
        elif mode == "variation-only":
            test(root, TRANSCRIPT, "w3-97 Retained")
        elif mode == "draw-first":
            test(root, TRANSCRIPT, "w1-98-hundredth-ply RetainedRanked")
        elif mode == "no-hint":
            test(root, TRACES, "seed hint missing")
        elif mode == "no-probe":
            test(root, ZERO_PROBE, "expected one successful D128 probe")
        elif mode == "overflow":
            test(root, ENTRIES + "a_write_or_read_at_the_fifty_move_guard_keeps_only_the_hint", "attempt to add with overflow", release=False)
        elif mode == "mate-distance":
            test(root, "tests::table_positions::table_entries::root_mate_distances_at_a_positive_clock_and_a_refused_clock", "root's entry does not answer alpha")
        elif mode in ("refresh-clock", "refresh-plies"):
            test(root, REFRESH, "the score's clock or plies changed")
        else:
            raise ValueError(f"unknown control: {mode}")


def main():
    modes = ("retained", "exact", "margin", "variation-only", "draw-first", "no-hint", "no-probe",
             "overflow", "mate-distance", "refresh-clock", "refresh-plies")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("modes", nargs="*", choices=(*modes, "all"))
    args = parser.parse_args()
    root = args.root.resolve()
    head = subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip()
    if head != BASE:
        raise ValueError("the disposable worktree must be detached at the verifier's exact parent")
    for mode in modes if not args.modes or args.modes == ["all"] else args.modes:
        print(f"\n{mode}", flush=True)
        run(root, mode)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)

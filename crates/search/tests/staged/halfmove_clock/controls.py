#!/usr/bin/env python3
"""Single-fault controls for a disposable tree with the verifier activated."""

import argparse
import json
import re
from contextlib import contextmanager
from pathlib import Path
import subprocess
import sys

TABLE = Path("crates/search/src/transposition_table.rs")
SEARCH = Path("crates/search/src/lib.rs")
DRAWS = Path("crates/search/src/draws.rs")
SYZYGY = Path("crates/search/src/syzygy.rs")
OBSERVER = Path("crates/search/src/tests/observer.rs")
W4_TEST = Path("crates/search/src/tests/halfmove_clock/entries.rs")
BASE = "c5d4f31058a474da9d6855a95ef2ad0bace887bd"
WITNESS = "tests::halfmove_clock::"
TRANSCRIPT = "halfmove_clock::staged_halfmove_clocks_report_each_exact_rank"
ENTRIES = WITNESS + "entries::"
TRACES = WITNESS + "retained_scores_are_refused_but_their_moves_are_kept"
ZERO_PROBE = WITNESS + "the_clock_zero_child_can_probe_without_a_seed"
REFRESH = ENTRIES + "a_move_alone_refresh_keeps_the_actual_stored_clock_and_plies"

PERMITTED = ENTRIES + "permitted::"
SAME_CLOCK = PERMITTED + "a_same_clock_upper_bound_can_end_search_at_the_length_boundary"
ABOVE_LOADED = PERMITTED + "a_zero_clock_and_a_positive_clock_can_share_a_bound_above_the_loaded_limit"
ABOVE_CONFIGURED = PERMITTED + "a_zero_clock_and_a_positive_clock_can_share_a_score_above_the_configured_limit"

ROOT_SLOT = WITNESS + "a_real_root_slot_carries_the_plies_from_earlier_aspiration_attempts"
LOWER = ENTRIES + "the_lower_bound_from_w1_cannot_cross_the_fifty_move_rule"
UPPER = ENTRIES + "the_upper_bound_from_w2_cannot_cross_the_fifty_move_rule"
BOUNDARY = ENTRIES + "ordinary_scores_and_bounds_still_answer_just_below_the_fifty_move_rule"
D190 = "tests::aspiration_windows::candidate_registration::natural_runs_use_the_staged_root_attempts"
INCOMPATIBLE = {
    case + suffix
    for case in ("w1-97", "w2-98", "w3-97", "w3-98", "w4-tables")
    for suffix in ("", "-mirrored")
}
EXACT = "score.plies.is_some() && score.clock == halfmove_clock && "
BOUND_CONTROLS = ("clock-boundary", "unsafe-lower", "unsafe-upper", "conservative")
PERMITTED_CONTROLS = ("permitted", "same-clock-length", "mixed-clock-with-tables",
                      "loaded-limit", "no-open-window-eligibility", "wrong-open-window-source",
                      "wrong-carried-plies")
SLOT_CONTROLS = ("metadata", "occupied-cluster", "root-slot-intact", "root-slot-short")


def verify_retained(output, diagnostic, traces=False):
    if traces:
        errors = re.findall(r"^Error: (.+)$", output, flags=re.MULTILINE)
        if len(errors) != 1:
            raise ValueError("expected one native error containing the ten table observations")
        summary, *rows = json.loads(errors[0]).splitlines()
        pattern = r"(\S+): incompatible seed score ended the search at hash [0-9a-f]{16}, clock \d+, bounds \(-?\d+, -?\d+\), returned -?\d+; seed ply \d+, clock \d+, slot Some\(\(-?\d+, Exact\)\), hint [a-h][1-8][a-h][1-8]; receiving root move [a-h][1-8][a-h][1-8]"
        if summary != diagnostic:
            raise ValueError(f"wrong retained trace summary: {summary}")
    else:
        lines = output.splitlines()
        indices = [idx for idx, line in enumerate(lines) if line == diagnostic]
        if len(indices) != 1:
            raise ValueError("expected one exact retained UCI failure summary")
        rows = []
        for line in lines[indices[0] + 1:]:
            if line.startswith("note:") or not line:
                break
            rows.append(line)
        pattern = r"(\S+) Retained: depth 2 \[.+\], bestmove \S+; expected \[.+\], bestmove \S+"
    matched = [re.fullmatch(pattern, row) for row in rows]
    if len(rows) != len(INCOMPATIBLE) or any(match is None for match in matched):
        raise ValueError("retained output did not contain the intended ten observations")
    if {match.group(1) for match in matched} != INCOMPATIBLE:
        raise ValueError("retained failures name the wrong cases")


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


def permitted_reads(mode, table, entries):
    # The slots hold fixed markers on these disposable copies. The verifier
    # gets its lengths from the moves that each seed search actually played.
    table = change(table, "use std::mem::size_of;", """use std::mem::size_of;

std::thread_local! {
    pub(super) static CLOCK_CONTROL_CONTEXT: std::cell::Cell<(usize, usize, usize)> =
        const { std::cell::Cell::new((0, 0, 0)) };
}""")
    marker = 3 if mode == "wrong-carried-plies" else 2
    table = change(table, "clock: halfmove_clock, plies: Some(1),",
                   f"clock: halfmove_clock, plies: Some({marker}),")
    same_clock = "" if mode == "same-clock-length" else "score.clock == halfmove_clock || "
    within_limit = {"mixed-clock-with-tables": "_loaded > 0",
                    "loaded-limit": "_pieces <= _loaded"}.get(mode, "_pieces <= _effective")
    table = change(
        table,
        """        let cutoff = entry
            .score
            .filter(|score| {
                if score.from_probe {
                    halfmove_clock == 0 && entry.remaining_depth >= remaining_depth
                } else {
                    """ + EXACT + """entry.remaining_depth == remaining_depth
                        && score_can_be_reused(halfmove_clock, remaining_depth)
                }
            })""",
        f"""        let ordinary_eligible = entry.score.filter(|score| !score.from_probe).map(|score| {{
            let (_pieces, _loaded, _effective) = CLOCK_CONTROL_CONTEXT.get();
            let within_limit = {within_limit};
            entry.remaining_depth == remaining_depth
                && score_can_be_reused(halfmove_clock, remaining_depth)
                && ({same_clock}(!(within_limit && (score.clock == 0 || halfmove_clock == 0))
                    && score.plies.is_some_and(|plies| score.clock.max(halfmove_clock).saturating_add(plies) < FIFTY_MOVE_PLIES)))
        }});
        let cutoff = entry
            .score
            .filter(|score| {{
                if score.from_probe {{
                    halfmove_clock == 0 && entry.remaining_depth >= remaining_depth
                }} else {{
                    ordinary_eligible == Some(true)
                }}
            }})""",
    )
    observed_eligibility = ("ordinary_eligible.filter(|_| cutoff.is_some())"
                            if mode == "no-open-window-eligibility" else "ordinary_eligible")
    table = change(table, "(Some(entry), entry.movement(), cutoff),\n            None,",
                   f"(Some(entry), entry.movement(), cutoff),\n            {observed_eligibility},")
    if mode == "wrong-open-window-source":
        table = change(table, "matched: matched.map(Entry::observed_slot),", """matched: matched.map(|entry| {
                    let mut slot = entry.observed_slot();
                    if cutoff.is_none() {
                        slot.clock_and_plies = slot.clock_and_plies.map(|(clock, plies)| (clock + 1, plies));
                    }
                    slot
                }),""")
    entries = change(
        entries,
        "    progress.tablebase = probing.map(|(tables, options)| Probing::new(tables, options));",
        """    progress.tablebase = probing.map(|(tables, options)| Probing::new(tables, options));
    crate::transposition_table::CLOCK_CONTROL_CONTEXT.set((
        crate::syzygy::pieces(position).count(),
        probing.map_or(0, |(tables, _)| tables.largest_piece_count()),
        effective_limit(probing),
    ));""",
    )
    return {TABLE: table, W4_TEST: entries}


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

    if mode == "missing-observer":
        observer = change(original[OBSERVER], "    with_recorder(|recorder| {\n        if recorder.observe_root {\n            recorder.record.table.push",
                          "    with_recorder(|recorder| {\n        if recorder.observe_root && !std::hint::black_box(true) {\n            recorder.record.table.push")
        return {OBSERVER: observer}
    table = exact_clock(original[TABLE])
    if mode in PERMITTED_CONTROLS:
        return permitted_reads(mode, table, original[W4_TEST])
    if mode == "exact-while-probing":
        table = change(table, "use std::mem::size_of;", """use std::mem::size_of;

std::thread_local! {
    pub(super) static PROBING_FOR_CLOCK_CONTROL: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}""")
        table = change(table, EXACT, "(score.clock == halfmove_clock || !PROBING_FOR_CLOCK_CONTROL.get()) && ")
        entries = change(
            original[W4_TEST],
            "    progress.tablebase = probing.map(|(tables, options)| Probing::new(tables, options));",
            """    progress.tablebase = probing.map(|(tables, options)| Probing::new(tables, options));
    crate::transposition_table::PROBING_FOR_CLOCK_CONTROL.set(effective_limit(probing) > 0);""",
        )
        return {TABLE: table, W4_TEST: entries}
    if mode in SLOT_CONTROLS:
        table = change(table, EXACT, "score.plies.is_some() && ")
        if mode == "occupied-cluster":
            table = change(table, ".map(|entry| entry.map(Entry::observed_slot))", """
                .map(|entry| entry.map(|entry| {
                    let mut slot = entry.observed_slot();
                    if slot.hash != hash {
                        slot.entry.depth ^= 1;
                    }
                    slot
                }))""")
        if mode.startswith("root-slot-"):
            marker = 6 if mode == "root-slot-intact" else 5
            table = change(table, "clock: halfmove_clock, plies: Some(1),",
                           f"clock: halfmove_clock, plies: Some(if ply == 0 && remaining_depth == 5 {{ {marker} }} else {{ 1 }}),")
        return {TABLE: table}
    if mode in BOUND_CONTROLS:
        # This marker is used only by the separately replayed W1 and W2
        # inside-search controls, which each store two plies.
        table = change(table, "clock: halfmove_clock, plies: Some(1),", "clock: halfmove_clock, plies: Some(2),")
        edge = 99 if mode == "conservative" else 100
        bypass = {"unsafe-lower": "score.bound == Bound::Lower || ",
                  "unsafe-upper": "score.bound == Bound::Upper || "}.get(mode, "")
        return {TABLE: change(table, EXACT, f"""({bypass}score.clock == halfmove_clock ||
                    score.plies.is_some_and(|plies| score.clock.max(halfmove_clock).saturating_add(plies) < {edge})) && """)}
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
        table = change(table, "(Some(entry), entry.movement(), cutoff)", "(Some(entry), movement, cutoff)")
        table = change(table, "(entry.movement(), cutoff)", "(movement, cutoff)")
    if mode in ("refresh-clock", "refresh-plies"):
        field = "clock: 99" if mode == "refresh-clock" else "plies: Some(0)"
        table = change(table, "                    ..entry", f"                    score: entry.score.map(|score| StoredScore {{ {field}, ..score }}),\n                    ..entry")
    return {TABLE: table}


@contextmanager
def disposable(root, mode):
    paths = (TABLE, SEARCH, DRAWS, SYZYGY, OBSERVER, W4_TEST)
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
    else:
        required = (diagnostic,) if isinstance(diagnostic, str) else diagnostic
        if not result.returncode or result.stdout.count(failure) != 1 or not all(
            phrase in result.stdout for phrase in required
        ):
            raise ValueError(f"expected one failure of {name} with {diagnostic!r}")
    return result.stdout


def run(root, mode):
    if mode == "retained":
        verify_retained(test(root, TRANSCRIPT, "10 differences:"), "10 differences:")
        verify_retained(test(root, TRACES, "10 incompatible reads:"), "10 incompatible reads:", traces=True)
        return
    with disposable(root, mode):
        if mode == "missing-observer":
            output = test(root, TRACES, "seed made no ordinary score write")
            try:
                verify_retained(output, "10 incompatible reads:", traces=True)
            except ValueError as error:
                if str(error) != "retained output did not contain the intended ten observations":
                    raise
                print("Missing observer correctly rejected by retained trace validation")
            else:
                raise ValueError("the retained judge accepted missing table observations")
        elif mode == "metadata":
            command = [
                "cargo", "test", "--locked", "--release", "-p", "search", "--lib", "--",
                "aspiration_windows::", "--skip", "each_aspiration_attempt_and_actual_table_slot_carries_the_replayed_plies",
            ]
            result = subprocess.run(command, cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            print(result.stdout, end="")
            if result.returncode or "test result: ok. 16 passed; 0 failed;" not in result.stdout:
                raise ValueError("populated slots broke an existing aspiration registration")
        elif mode == "occupied-cluster":
            test(root, D190, "wrong transposition slot after write")
        elif mode == "root-slot-intact":
            test(root, ROOT_SLOT)
        elif mode == "root-slot-short":
            test(root, ROOT_SLOT, "actual root slot at depth five lost an earlier aspiration attempt")
        elif mode == "exact-while-probing":
            test(root, ENTRIES + "no_loaded_tables_allow_a_safe_zero_clock_transition")
            test(root, ENTRIES + "positive_clocks_can_share_an_ordinary_score_with_probing_enabled",
                 "safe W4 table answer from clock 1 to 2")
        elif mode == "permitted":
            for name in (SAME_CLOCK, ABOVE_LOADED, ABOVE_CONFIGURED, LOWER, UPPER):
                test(root, name)
        elif mode == "same-clock-length":
            test(root, SAME_CLOCK, "cutoff None, expected Some(0); hint matches true")
            test(root, ABOVE_LOADED)
        elif mode == "mixed-clock-with-tables":
            test(root, ABOVE_LOADED, "cutoff None, expected Some(99996); hint matches true")
            test(root, SAME_CLOCK)
        elif mode == "loaded-limit":
            test(root, ABOVE_CONFIGURED, ("W4 above the configured limit from clock 0 to 1, cutoff:",
                                          "cutoff None, expected Some(", "; hint matches true"))
            test(root, ABOVE_LOADED)
        elif mode == "no-open-window-eligibility":
            test(root, SAME_CLOCK, "open window: table read 0 ordinary eligibility None, expected Some(true)")
        elif mode == "wrong-open-window-source":
            test(root, SAME_CLOCK, "open window: table read 0 matched source")
        elif mode == "wrong-carried-plies":
            test(root, SAME_CLOCK, "cutoff: table read 0 source clock and plies Some((98, 3)), expected Some((98, 2))")
        elif mode == "clock-boundary":
            for name in (BOUNDARY, LOWER, UPPER):
                test(root, name)
        elif mode == "unsafe-lower":
            test(root, LOWER, "cutoff Some(99996), expected None; hint matches true")
            test(root, UPPER)
        elif mode == "unsafe-upper":
            test(root, UPPER, "cutoff Some(0), expected None; hint matches true")
            test(root, LOWER)
        elif mode == "conservative":
            test(root, BOUNDARY, "cutoff None, expected Some(99996); hint matches true")
        elif mode == "exact":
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
             "overflow", "mate-distance", "refresh-clock", "refresh-plies",
             "missing-observer", "exact-while-probing", *SLOT_CONTROLS, *BOUND_CONTROLS, *PERMITTED_CONTROLS)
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

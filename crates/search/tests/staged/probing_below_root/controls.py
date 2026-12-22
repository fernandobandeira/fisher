#!/usr/bin/env python3
"""Exercise one deliberate failure at a time in a disposable activated copy."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def replace(root, name, old, new, count=1):
    path = root / name
    content = path.read_text()
    if content.count(old) != count:
        raise ValueError(f"{name}: diagnostic change no longer matches {old!r}")
    path.write_text(content.replace(old, new))


SEARCH = "crates/search/src/"
TABLE = SEARCH + "transposition_table.rs"
OBS = SEARCH + "tests/observer.rs"
LIB = SEARCH + "lib.rs"
INSIDE = SEARCH + "tests/syzygy/probing_below_root.rs"
GAME = "crates/deepening/src/lib.rs"


def mark_slots(root):
    """Exercise real reads and writes with test-only markers and decisions."""
    replace(root, OBS, "pub(crate) fn probing_below_root(active: bool) {", """
thread_local! {
    pub(crate) static CONTROL_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static CONTROL_PATH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn control_is(name: &str) -> bool {
    std::env::var("FISHER_STAGED_FAULT").is_ok_and(|value| value == name)
}

pub(crate) fn control_state() -> bool {
    if control_is("path") {
        CONTROL_PATH.get()
    } else {
        CONTROL_ON.get()
    }
}

pub(crate) fn probing_below_root(active: bool) {
    CONTROL_ON.set(active);""")
    replace(root, OBS, "    RECORDER.with(|recorder| {\n        let mut recorder = recorder.borrow_mut();",
            """    CONTROL_ON.set(false);
    CONTROL_PATH.set(false);
    RECORDER.with(|recorder| {
        let mut recorder = recorder.borrow_mut();""")
    replace(root, LIB, "    progress.observe_probing();",
            """    {
        tests::observer::CONTROL_PATH.set(tables.is_some());
        if tests::observer::control_is("ranked-path") && progress.root_ranks.is_some() {
            progress.tablebase = probing;
        }
        progress.observe_probing();
    }""")
    replace(root, INSIDE, "        progress.observe_probing();",
            """        observer::CONTROL_PATH.set(probing.is_some());
        progress.observe_probing();""")
    replace(root, TABLE, "    from_probe: bool,", """    from_probe: bool,
    #[cfg(test)]
    control_on: Option<bool>,""")
    replace(root, TABLE, "            probes_below_root: None,", """            probes_below_root: self.score.and_then(|score| score.control_on),""")
    replace(root, TABLE, "            from_probe: false,", """            from_probe: false,
            #[cfg(test)]
            control_on: Some(crate::tests::observer::control_state()),""")
    replace(root, TABLE, "                from_probe: true,", """                from_probe: true,
                #[cfg(test)]
                control_on: None,""")
    replace(root, TABLE, "                (None, None, None),\n                None,",
            "                (None, None, None),\n                (None, None),")
    replace(root, TABLE, "        let cutoff = entry\n", """        #[cfg(test)]
        let probing_fits = entry.score.map(|score| {
            use crate::tests::observer::{control_is, control_state};
            let on = control_state();
            if score.from_probe {
                on || control_is("direct-off") || (ply > 1 && control_is("descendant"))
            } else {
                score.control_on == Some(on)
                    || (on && control_is("off-to-on"))
                    || (!on && control_is("on-to-off"))
                    || (ply > 1 && control_is("descendant"))
            }
        });
        #[cfg(test)]
        let movement = if probing_fits == Some(false) && crate::tests::observer::control_is("hint") {
            None
        } else {
            entry.movement()
        };
        #[cfg(not(test))]
        let movement = entry.movement();
        let cutoff = entry
""")
    replace(root, TABLE,
            "                    halfmove_clock == 0 && entry.remaining_depth >= remaining_depth",
            """                    #[cfg(not(test))]
                    let allowed = halfmove_clock == 0 && entry.remaining_depth >= remaining_depth;
                    #[cfg(test)]
                    let allowed = (halfmove_clock == 0 || crate::tests::observer::control_is("direct-clock"))
                        && (entry.remaining_depth >= remaining_depth || crate::tests::observer::control_is("direct-depth"));
                    allowed""")
    replace(root, TABLE, "        let cutoff = cutoff.filter(|value| !crate::tests::observer::withholds_score(value.score));",
            """        let cutoff = cutoff.filter(|value| {
            probing_fits == Some(true) && !crate::tests::observer::withholds_score(value.score)
        });""")
    replace(root, TABLE, """                entry.movement(),
                cutoff.map(|value| value.score),
            ),
            ordinary_eligible,""", """                movement,
                cutoff.map(|value| value.score),
            ),
            (ordinary_eligible, probing_fits.filter(|_| !crate::tests::observer::control_is("unreported"))),""")
    replace(root, TABLE, "        (entry.movement(), cutoff)", "        (movement, cutoff)")
    replace(root, TABLE, """        ordinary_eligible: Option<bool>,
    ) {
        use crate::tests::observer::{TableAccess, TableSite, table_access};""", """        eligibility: (Option<bool>, Option<bool>),
    ) {
        use crate::tests::observer::{TableAccess, TableSite, table_access};""")
    replace(root, TABLE, "(ordinary_eligible, None),\n            ||", "eligibility,\n            ||")
    replace(root, TABLE, """                    generation,
                    ..entry
                });""", """                    generation,
                    #[cfg(test)]
                    score: entry.score.map(|mut score| {
                        if crate::tests::observer::control_is("refresh") {
                            score.control_on = Some(crate::tests::observer::control_state());
                        }
                        score
                    }),
                    ..entry
                });""")


def instrument_sessions(root):
    """Withhold only named reads in the real engine during the staged sessions."""
    replace(root, LIB, """    if let Some(score) = cutoff {
        return Ok(progress.scored(score, ScoreOrigin::Unresolved));
    }""", """    if let Some(score) = cutoff {
        let withhold = ply == 1 && remaining_depth == 1
            && match (position.to_fen().as_str(), score.score, progress.tablebase.is_some()) {
                ("8/8/4K3/k7/8/1p6/2P5/8 w - - 0 2", 139, true)
                | ("8/8/1K6/2n5/5k2/5P2/8/8 b - - 0 1", 219, true)
                | ("8/8/3kp3/5Q2/8/8/8/2K5 w - - 0 2", 19999, false) => true,
                ("8/8/3k4/4pQ2/8/8/8/2K5 w - e6 0 2", 19999, false) =>
                    std::env::var("FISHER_STAGED_SESSIONS").is_ok_and(|mode| mode == "four"),
                _ => false,
            }
            && std::env::var_os("FISHER_STAGED_SESSIONS").is_some();
        if !withhold {
            return Ok(progress.scored(score, ScoreOrigin::Unresolved));
        }
    }""")
    replace(root, GAME, "    game.table.next_go();", """    if std::env::var("FISHER_STAGED_CLEAR").is_ok_and(|mode| {
        mode == "every-go" || (mode == "loaded" && game.tablebase.is_some())
    }) {
        game.table.clear();
    }
    game.table.next_go();""")


def test(root, log, name, *, uci=False, setting=None, expected=None):
    command = ["cargo", "test", "--locked"]
    command += ["-p", "fisher", "--test", "transcripts"] if uci else ["-p", "search", "--lib"]
    command += [name, "--", "--exact", "--nocapture"]
    variables = {**os.environ, **(setting or {})}
    result = subprocess.run(command, cwd=root, env=variables, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, check=False)
    log.write_text(result.stdout)
    if expected is None:
        good = result.returncode == 0 and "1 passed; 0 failed" in result.stdout
    else:
        good = result.returncode == 101 and "0 passed; 1 failed" in result.stdout and expected in result.stdout
    if not good:
        raise RuntimeError(f"{name}: unexpected status or diagnostic in {log}")
    print(f"{log.stem}: {name}: {expected or 'passed'}", flush=True)


def run(root, results):
    mark_slots(root)
    instrument_sessions(root)
    prefix = "tests::syzygy::probing_below_root::"
    names = [
        "a_score_from_the_ranked_forward_seed_cannot_end_the_search_that_probes",
        "a_score_from_the_ranked_forward_all_seed_cannot_end_the_search_that_probes",
        "a_score_from_the_ranked_c2_seed_cannot_end_the_search_that_probes",
        "reverse_e7e6_refuses_its_direct_probe_score",
        "reverse_e7e5_refuses_its_direct_probe_score",
        "a_direct_probe_score_still_requires_a_zero_clock_and_sufficient_depth",
        "a_same_state_score_ends_a_later_go_with_the_move_preserved",
        "an_effective_limit_of_zero_and_no_tables_both_allow_reuse",
        "a_probing_score_is_refused_above_the_limit_with_probing_off",
        "a_score_from_searching_without_probes_is_refused_above_the_limit_with_probing_on",
        "an_ordinary_upper_after_descendant_probes_is_refused_with_probing_off",
        "an_ordinary_lower_is_refused_when_descendants_can_probe",
        "wdl_ranking_decides_probing_from_the_eligible_moves",
        "a_move_only_write_keeps_the_state_of_the_score_it_leaves_in_place",
        "probing_fit_is_observed_independently_of_the_clock_depth_and_window",
        "a_later_go_with_tables_uses_a_matching_probe_score",
    ]
    for index, name in enumerate(names):
        test(root, results / f"search-{index}.log", prefix + name)
    for index, direction in enumerate((
        "a_clock_zero_score_cannot_end_a_positive_clock_search_within_the_probe_limit",
        "a_positive_clock_score_cannot_end_a_clock_zero_search_within_the_probe_limit",
    )):
        test(root, results / f"w4-{index}.log", "tests::halfmove_clock::entries::" + direction)
    faults = [
        ("path", 0, "forward-retained: remembered score"),
        ("off-to-on", 9, "above-limit off to on: remembered score"),
        ("on-to-off", 8, "above-limit on to off: remembered score"),
        ("direct-off", 3, "reverse e7e6, reverse-retained: remembered score"),
        ("direct-off", 4, "reverse e7e5, reverse-retained: remembered score"),
        ("hint", 13, "refreshed open window: remembered move"),
        ("refresh", 13, "refresh changed the score's state"),
        ("unreported", 14, "probing verdict at open window"),
        ("direct-clock", 5, "direct probe clock, depth or window"),
        ("direct-depth", 5, "direct probe clock, depth or window"),
        ("descendant", 10, "descendant on to off: accepted an incompatible descendant score"),
        ("ranked-path", 12, "c6c5: effective D137 probing"),
    ]
    for index, (mode, name, message) in enumerate(faults):
        test(root, results / f"fault-{index}-{mode}.log", prefix + names[name],
             setting={"FISHER_STAGED_FAULT": mode}, expected=message)
    prefix = "probing_below_root::"
    sessions = prefix + "the_ranked_root_memory_sessions_match_every_record_and_open_move"
    loaded = prefix + "a_go_keeps_compatible_scores_when_tables_are_loaded"
    disabled = prefix + "a_go_keeps_compatible_scores_when_tables_are_disabled"
    for mode in ("four", "three"):
        test(root, results / f"uci-{mode}.log", sessions, uci=True,
             setting={"FISHER_STAGED_SESSIONS": mode})
    for mode in ("every-go", "loaded"):
        test(root, results / f"uci-{mode}-loaded.log", loaded, uci=True,
             setting={"FISHER_STAGED_CLEAR": mode}, expected="loaded-table retention")
    test(root, results / "uci-every-go-disabled.log", disabled, uci=True,
         setting={"FISHER_STAGED_CLEAR": "every-go"}, expected="no-tables retention")
    test(root, results / "uci-loaded-disabled.log", disabled, uci=True,
         setting={"FISHER_STAGED_CLEAR": "loaded"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("activated", type=Path)
    parser.add_argument("results", type=Path)
    args = parser.parse_args()
    results = args.results.resolve()
    results.mkdir()
    with tempfile.TemporaryDirectory(prefix="fisher-probing-checks-") as directory:
        copy = Path(directory) / "copy"
        shutil.copytree(args.activated.resolve(), copy, ignore=shutil.ignore_patterns(".git", "target"))
        run(copy, results)


if __name__ == "__main__":
    main()

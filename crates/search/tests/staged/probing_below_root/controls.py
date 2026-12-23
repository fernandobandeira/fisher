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
    pub(crate) static CONTROL_ZERO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static CONTROL_RANKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static CONTROL_DIRECT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static CONTROL_UPPER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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

pub(crate) fn control_write_state(ply: u8) -> bool {
    let mut state = control_state();
    if (control_is("root-write-off") && ply == 0)
        || (control_is("ranked-table-write-off") && CONTROL_RANKED.get())
    {
        state = false;
    }
    if control_is("local-probe-write-off") {
        with_recorder(|recorder| {
            if let Some(attempt) = recorder.open.last().copied()
                && recorder.record.probe_calls.iter().any(|call| {
                    call.attempt == Some(attempt) && call.answered.is_some()
                })
            {
                state = false;
            }
        });
    }
    state
}

pub(crate) fn probing_below_root(active: bool) {
    CONTROL_ON.set(active);""")
    replace(root, OBS, "    RECORDER.with(|recorder| {\n        let mut recorder = recorder.borrow_mut();",
            """    CONTROL_ON.set(false);
    CONTROL_PATH.set(false);
    CONTROL_ZERO.set(false);
    CONTROL_RANKED.set(false);
    RECORDER.with(|recorder| {
        let mut recorder = recorder.borrow_mut();""")
    replace(root, LIB, "    progress.observe_probing();",
            """    {
        tests::observer::CONTROL_PATH.set(tables.is_some());
        tests::observer::CONTROL_RANKED.set(progress.root_ranks.is_some());
        if tests::observer::control_is("ranked-path") && progress.root_ranks.is_some() {
            progress.tablebase = probing;
        }
        progress.observe_probing();
    }""")
    replace(root, INSIDE, "        progress.observe_probing();",
            """        observer::CONTROL_PATH.set(probing.is_some());
        observer::CONTROL_ZERO.set(probing.is_some_and(|(tables, options)| {
            options.syzygy_probe_limit.min(tables.largest_piece_count()) == 0
        }));
        progress.observe_probing();""")
    replace(root, TABLE, "    from_probe: bool,", """    from_probe: bool,
    #[cfg(test)]
    control_on: Option<bool>,
    #[cfg(test)]
    control_limit_zero: bool,""")
    replace(root, TABLE, "            probes_below_root: None,", """            probes_below_root: self.score.and_then(|score| {
                use crate::tests::observer::control_is;
                if (control_is("unreported-positive-store") && !score.from_probe && score.clock != 0)
                    || (control_is("unreported-off-store") && score.control_on == Some(false))
                {
                    None
                } else {
                    score.control_on
                }
            }),""")
    replace(root, TABLE, "            from_probe: false,", """            from_probe: false,
            #[cfg(test)]
            control_on: Some(crate::tests::observer::control_write_state(ply)),
            #[cfg(test)]
            control_limit_zero: crate::tests::observer::CONTROL_ZERO.get(),""")
    replace(root, TABLE, "                from_probe: true,", """                from_probe: true,
                #[cfg(test)]
                control_on: None,
                #[cfg(test)]
                control_limit_zero: false,""")
    replace(root, TABLE, "                (None, None, None),\n                None,",
            "                (None, None, None),\n                (None, crate::tests::observer::control_is(\"report-miss\").then_some(false)),")
    replace(root, TABLE, "        let cutoff = entry\n", """        #[cfg(test)]
        let probing_fits = entry.score.map(|score| {
            use crate::tests::observer::{control_is, control_state};
            let on = control_state()
                && !(control_is("ranked-table-read-off") && crate::tests::observer::CONTROL_RANKED.get());
            if score.from_probe {
                let on = on && !(control_is("ranked-direct-wrong-fit")
                    && crate::tests::observer::CONTROL_RANKED.get()
                    && entry.generation != self.generation);
                on || control_is("direct-off") || (ply > 1 && control_is("descendant"))
                    || (control_is("direct-upper-off") && matches!(score.bound, Bound::Upper))
                    || (control_is("direct-at-zero-limit") && crate::tests::observer::CONTROL_ZERO.get())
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
            use crate::tests::observer::{CONTROL_ON, CONTROL_PATH, CONTROL_RANKED, CONTROL_ZERO, control_is, withholds_score};
            let denied = entry.generation != self.generation && entry.score.is_some_and(|score| {
                (score.from_probe && (control_is("deny-fitting-probe")
                    || (control_is("ranked-direct-deny") && CONTROL_RANKED.get() && CONTROL_ON.get())))
                    || (!score.from_probe && CONTROL_RANKED.get()
                        && ((CONTROL_ON.get() && control_is("deny-fitting-ranked-on"))
                            || (!CONTROL_ON.get() && control_is("deny-fitting-ranked-off"))))
                    || (!score.from_probe && control_is("deny-fitting-ordinary")
                        && !CONTROL_PATH.get() && !score.control_limit_zero)
                    || (!score.from_probe && control_is("deny-fitting-to-zero-limit")
                        && CONTROL_ZERO.get() && !score.control_limit_zero)
                    || (!score.from_probe && control_is("deny-fitting-from-zero-limit")
                        && !CONTROL_PATH.get() && score.control_limit_zero)
            });
            probing_fits == Some(true) && !denied && !withholds_score(value.score)
        });""")
    replace(root, TABLE, """                entry.movement(),
                cutoff.map(|value| value.score),
            ),
            ordinary_eligible,""", """                movement,
                cutoff.map(|value| value.score),
            ),
            {
                use crate::tests::observer::{CONTROL_ON, CONTROL_RANKED, control_is};
                let reported = probing_fits.filter(|_| {
                    let direct = entry.score.is_some_and(|score| score.from_probe);
                    !(control_is("unreported")
                        || (direct && control_is("unreported-direct"))
                        || (direct && CONTROL_RANKED.get() && control_is("unreported-ranked-direct"))
                        || (direct && CONTROL_RANKED.get() && CONTROL_ON.get()
                            && entry.generation != self.generation && control_is("ranked-direct-unreported"))
                        || (direct && cutoff.is_some() && control_is("unreported-cutting-direct"))
                        || (!direct && cutoff.is_some()
                            && ((!CONTROL_ON.get() && control_is("unreported-off-cut"))
                                || (CONTROL_ON.get() && control_is("unreported-on-cut"))))
                        || (!direct && control_is("unreported-ordinary"))
                        || (control_is("unreported-clock") && halfmove_clock == 99)
                        || (control_is("unreported-depth") && !direct && entry.remaining_depth != remaining_depth)
                        || (control_is("unreported-direct-clock") && direct && halfmove_clock != 0)
                        || (control_is("unreported-direct-depth") && direct && entry.remaining_depth < remaining_depth))
                });
                let reported = if control_is("report-move-only") && entry.score.is_none() {
                    Some(false)
                } else {
                    reported
                };
                (ordinary_eligible, reported)
            },""")
    replace(root, TABLE, "        let Some(entry) = self.entry(hash) else {", """        #[cfg(test)]
        {
            crate::tests::observer::CONTROL_DIRECT.set(false);
            crate::tests::observer::CONTROL_UPPER.set(false);
        }
        let Some(entry) = self.entry(hash) else {""")
    replace(root, TABLE, "        (entry.movement(), cutoff)", """        #[cfg(test)]
        let movement = {
            use crate::tests::observer::{CONTROL_DIRECT, CONTROL_ON, CONTROL_UPPER, control_is};
            let direct = entry.score.is_some_and(|score| score.from_probe);
            CONTROL_DIRECT.set(direct);
            CONTROL_UPPER.set(entry.score.is_some_and(|score| matches!(score.bound, Bound::Upper)));
            let lost = match CONTROL_ON.get() {
                true => (probing_fits == Some(false) && control_is("drop-hint-on"))
                    || (direct && control_is("drop-direct-hint-on")),
                false => (probing_fits == Some(false) && control_is("drop-hint-off"))
                    || (direct && control_is("drop-direct-hint-off")),
            };
            movement.filter(|_| !lost)
        };
        (movement, cutoff)""")
    replace(root, LIB,
            "    let probe = progress.probe_tablebase(position, (ply, remaining_depth))?;",
            """    #[cfg(test)]
    {
        use crate::tests::observer::{CONTROL_ON, CONTROL_UPPER, control_is};
        if control_is("upper-without-play")
            && CONTROL_ON.get()
            && CONTROL_UPPER.get()
            && beta.saturating_sub(window.0) == 1
            && let Some(movement) = moves.iter().copied().find(|movement| {
                Some(MoveKey::from(movement)) == table_move
                    && move_order::piece_taken(position, *movement).is_some()
            })
        {
            eprintln!("staged early return before playing {movement:?}");
            return Ok(progress.scored(SearchValue::at_position(beta), ScoreOrigin::Unresolved));
        }
    }

    let probe = progress.probe_tablebase(position, (ply, remaining_depth))?;""")
    replace(root, LIB, """    let ordered = ordered_moves(
        position,
        &moves,
        previous,
        killers,
        table_move,
        move_order::MoveOrder::Inside(progress.history),
    );""", """    #[cfg(test)]
    let table_move = {
        use crate::tests::observer::{CONTROL_DIRECT, CONTROL_ON, control_is};
        let ignored = match CONTROL_ON.get() {
            true => control_is("ignore-hint-on")
                || (CONTROL_DIRECT.get() && control_is("ignore-direct-hint-on")),
            false => control_is("ignore-hint-off")
                || (CONTROL_DIRECT.get() && control_is("ignore-direct-hint-off")),
        };
        table_move.filter(|_| !ignored)
    };
    let ordered = ordered_moves(
        position,
        &moves,
        previous,
        killers,
        table_move,
        move_order::MoveOrder::Inside(progress.history),
    );""")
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
                        use crate::tests::observer::{control_is, control_state};
                        if control_is("refresh")
                            || (control_is("refresh-to-on") && !score.from_probe && control_state())
                        {
                            score.control_on = Some(control_state());
                        }
                        if score.from_probe && (control_is("refresh-direct-as-ordinary")
                            || (control_is("refresh-direct-writer-on") && control_state()))
                        {
                            score.from_probe = false;
                            score.control_on = Some(control_state());
                        }
                        score
                    }),
                    ..entry
                });""")

    table_source = (root / TABLE).read_text()
    if "fn probe_with_probing(" in table_source:
        count = 2 if "fn remember_with_probing(" in table_source else 1
        replace(root, TABLE, "_probes_below_root: bool", "probes_below_root: bool", count=count)
        replace(root, TABLE,
                "        let (movement, cutoff) = self.probe_value(hash, depth, clock, window, || false);",
                """        use crate::tests::observer::{CONTROL_ON, control_is};
        let previous = CONTROL_ON.replace(probes_below_root && !control_is("legacy-probing-off"));
        let (movement, cutoff) = self.probe_value(hash, depth, clock, window, || false);
        CONTROL_ON.set(previous);""")

    if "fn remember_with_probing(" in table_source:
        replace(root, TABLE, """        self.remember_value(
            hash,
            movement,
            depth,
            clock,
            (SearchValue::at_position(score), window),
        );""", """        use crate::tests::observer::CONTROL_ON;
        let previous = CONTROL_ON.replace(probes_below_root);
        self.remember_value(
            hash,
            movement,
            depth,
            clock,
            (SearchValue::at_position(score), window),
        );
        CONTROL_ON.set(previous);""")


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

    replace(root, GAME, "    tablebase_probing: TablebaseProbing,",
            "    tablebase_probing: TablebaseProbing,\n    control_previous_ranked: Option<bool>,")
    replace(root, GAME, "    pub fn new_game(&mut self) {",
            "    pub fn new_game(&mut self) {\n        self.control_previous_ranked = None;")
    replace(root, GAME, "        self.tablebase = tablebase;",
            "        self.tablebase = tablebase;\n        self.control_previous_ranked = None;")
    replace(root, GAME, "    let (mut best_move, mut tablebase_hits) = ranked.unwrap_or((fallback, 0));",
            """    let current = ranked.is_some();
    let previous = game.control_previous_ranked.replace(current);
    if let Some(previous) = previous
        && previous != current
        && std::env::var("FISHER_STAGED_CLEAR").is_ok_and(|mode| {
            mode == "ranked-transition"
                || (mode == "ranked-to-unranked" && previous)
                || (mode == "unranked-to-ranked" && current)
        })
    {
        game.table.clear();
    }
    let (mut best_move, mut tablebase_hits) = ranked.unwrap_or((fallback, 0));""")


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
    if (setting or {}).get("FISHER_STAGED_FAULT") == "upper-without-play":
        good = good and result.stdout.count("staged early return before playing") == 1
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
        "an_ordinary_write_after_a_non_ending_probe_keeps_its_state",
        "an_unrestricted_root_write_keeps_its_state_for_an_interior_read",
        "a_miss_and_a_move_only_slot_have_no_probing_verdict",
        "ranked_reads::a_later_ranked_go_with_probing_off_uses_a_matching_ordinary_score",
        "a_move_only_write_with_probing_on_keeps_an_ordinary_score_from_probing_off",
        "a_move_only_write_keeps_a_direct_probe_score",
        "a_direct_upper_requires_probing_on_at_the_same_decisive_window",
        "ranked_reads::a_later_ranked_go_with_probing_on_uses_a_matching_direct_score",
        "a_move_only_write_with_probing_on_keeps_a_direct_probe_score",
    ]
    for index, name in enumerate(names):
        test(root, results / f"search-{index}.log", prefix + name)
    for index, direction in enumerate((
        "a_clock_zero_score_cannot_end_a_positive_clock_search_within_the_probe_limit",
        "a_positive_clock_score_cannot_end_a_clock_zero_search_within_the_probe_limit",
    )):
        test(root, results / f"w4-{index}.log", "tests::halfmove_clock::entries::" + direction)
    faults = [
        ("path", 0, "ordinary write below a ranked seed: stored probing state"),
        ("deny-fitting-ranked-on", 12, "all to all: ranked ordinary score: remembered score"),
        ("deny-fitting-ranked-off", 19, "ranked go with probing off: remembered score"),
        ("unreported-off-cut", 6, "retained compatible score: probing verdict"),
        ("unreported-on-cut", 12, "all to all: ranked ordinary score: probing verdict"),
        ("unreported-ranked-direct", 3, "reverse e7e6, reverse-retained: probing verdict"),
        ("unreported-cutting-direct", 15, "later go with tables: probing verdict"),
        ("unreported-positive-store", 10, "ordinary seed write: stored probing state"),
        ("unreported-off-store", 6, "retained compatible score: stored probing state"),
        ("off-to-on", 1, "forward-all-retained: remembered score"),
        ("off-to-on", 2, "c2-retained: remembered score"),
        ("direct-at-zero-limit", 5, "direct probe at effective limit zero: remembered score"),
        ("deny-fitting-ordinary", 6, "retained compatible score: remembered score"),
        ("deny-fitting-to-zero-limit", 7, "no tables to limit zero: remembered score"),
        ("deny-fitting-from-zero-limit", 7, "limit zero to no tables: remembered score"),
        ("off-to-on", 11, "descendant off to on: remembered score"),
        ("deny-fitting-probe", 15, "later go did not use the matching probe score"),
        ("off-to-on", 9, "above-limit off to on: remembered score"),
        ("on-to-off", 8, "above-limit on to off: remembered score"),
        ("direct-off", 3, "reverse e7e6, reverse-retained: remembered score"),
        ("direct-off", 4, "reverse e7e5, reverse-retained: remembered score"),
        ("direct-upper-off", 22, "D128 Loss: remembered score with probing false"),
        ("hint", 13, "refreshed open window: remembered move"),
        ("refresh", 13, "refresh changed the score's state"),
        ("refresh-to-on", 20, "refresh changed the score's state"),
        ("refresh-direct-as-ordinary", 21, "refresh changed the score's kind"),
        ("unreported", 14, "open window: probing verdict"),
        ("unreported-ordinary", 14, "open window: probing verdict"),
        ("unreported-direct", 5, "matching direct probe: probing verdict"),
        ("unreported-clock", 14, "ordinary score at clock 99: probing verdict"),
        ("unreported-depth", 14, "ordinary score at different depth: probing verdict"),
        ("unreported-direct-clock", 5, "direct probe at positive clock: probing verdict"),
        ("unreported-direct-depth", 5, "direct probe beyond stored depth: probing verdict"),
        ("report-miss", 18, "read without a score: probing verdict"),
        ("report-move-only", 18, "read without a score: probing verdict"),
        ("local-probe-write-off", 16, "reverse parent stored probing state"),
        ("root-write-off", 17, "unrestricted root stored probing state"),
        ("ranked-table-write-off", 12, "all: c6c5 stored probing state"),
        ("ranked-table-read-off", 12, "all to all: ranked c6c5 read: probing verdict"),
        ("direct-clock", 5, "direct probe at positive clock: remembered score"),
        ("direct-depth", 5, "direct probe beyond stored depth: remembered score"),
        ("descendant", 10, "descendant on to off: accepted an incompatible descendant score"),
        ("drop-hint-on", 11, "descendant off to on: remembered move was not tried first"),
        ("ignore-hint-on", 11, "descendant off to on: remembered move was not tried first"),
        ("drop-hint-on", 20, "off score after on refresh: incompatible read: remembered move was not tried first"),
        ("ignore-hint-on", 20, "off score after on refresh: incompatible read: remembered move was not tried first"),
        ("drop-hint-off", 13, "refreshed open window: remembered move was not tried first"),
        ("ignore-hint-off", 13, "refreshed open window: remembered move was not tried first"),
        ("drop-direct-hint-off", 21, "refreshed direct hint with probing off: remembered move was not tried first"),
        ("ignore-direct-hint-off", 21, "refreshed direct hint with probing off: remembered move was not tried first"),
        ("drop-direct-hint-on", 21, "refreshed direct hint with probing on: remembered move was not tried first"),
        ("ignore-direct-hint-on", 21, "refreshed direct hint with probing on: remembered move was not tried first"),
        ("ranked-direct-wrong-fit", 23, "ranked direct score with probing on: probing verdict"),
        ("ranked-direct-deny", 23, "ranked direct score with probing on: remembered score"),
        ("ranked-direct-unreported", 23, "ranked direct score with probing on: probing verdict"),
        ("refresh-direct-writer-on", 24, "refresh changed the score's kind"),
        ("upper-without-play", 20, "clock-98 refreshed hint was not tried first"),
        ("ranked-path", 12, "c6c5: receiving search state"),
    ]
    if {name for _, name, _ in faults} != set(range(len(names))):
        raise ValueError("every probing registration needs a named fault")
    for index, (mode, name, message) in enumerate(faults):
        test(root, results / f"fault-{index}-{mode}.log", prefix + names[name],
             setting={"FISHER_STAGED_FAULT": mode}, expected=message)
    prefix = "probing_below_root::"
    sessions = prefix + "the_ranked_root_memory_sessions_match_every_record_and_open_move"
    loaded = prefix + "a_go_keeps_compatible_scores_when_tables_are_loaded"
    disabled = prefix + "a_go_keeps_compatible_scores_when_tables_are_disabled"
    test(root, results / "uci-retained-failures.log", sessions, uci=True,
         expected="forward-retained.uci:14")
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

    for index, direction in enumerate(("unranked_ranked_unranked", "ranked_unranked_ranked")):
        name = prefix + "retains_scores_after_an_" + direction + "_sequence"
        if index == 1:
            name = prefix + "retains_scores_after_a_" + direction + "_sequence"
        test(root, results / f"uci-transition-{index}.log", name, uci=True)
        for mode in ("ranked-transition", "ranked-to-unranked", "unranked-to-ranked"):
            test(root, results / f"uci-transition-{index}-{mode}.log", name, uci=True,
                 setting={"FISHER_STAGED_CLEAR": mode}, expected="ranked-root transition retention")
    for index, name in enumerate((
        "tablebase_bounds_are_recalled_at_the_new_ply_and_keep_their_kind",
        "exact_tablebase_scores_keep_their_value_across_plies",
        "records_probe_write_offers_and_slots_at_the_observed_root",
        "an_unbeaten_non_cutting_table_win_is_remembered_as_an_upper_bound",
    )):
        full_name = "tests::syzygy::" + name
        test(root, results / f"legacy-{index}.log", full_name)
        test(root, results / f"legacy-off-{index}.log", full_name,
             setting={"FISHER_STAGED_FAULT": "legacy-probing-off"}, expected="left: None")
    prefix = "tests::transposition_table::"
    for index, name in enumerate((
        "the_fifty_move_rule_limits_table_scores_but_keeps_move_hints",
        "a_move_hint_without_a_score_keeps_the_matching_score_at_its_original_depth",
    )):
        test(root, results / f"legacy-no-tables-{index}.log", prefix + name)
    test(root, results / "w4-clock-only.log",
         "tests::halfmove_clock::entries::ordinary_bounds_yield_to_a_clock_zero_probe_within_the_limit")


def reproduce_original_gaps(root, results):
    """Show what the original activated draft allowed with the same faults."""
    mark_slots(root)
    instrument_sessions(root)
    prefix = "tests::syzygy::probing_below_root::"
    for mode, name in (
        ("local-probe-write-off", "reverse_e7e6_refuses_its_direct_probe_score"),
        ("root-write-off", "a_later_go_with_tables_uses_a_matching_probe_score"),
        ("unreported-direct", "a_direct_probe_score_still_requires_a_zero_clock_and_sufficient_depth"),
        ("unreported-ordinary", "an_effective_limit_of_zero_and_no_tables_both_allow_reuse"),
        ("ranked-table-write-off", "wdl_ranking_decides_probing_from_the_eligible_moves"),
        ("ranked-table-read-off", "wdl_ranking_decides_probing_from_the_eligible_moves"),
    ):
        test(root, results / f"original-{mode}.log", prefix + name, setting={"FISHER_STAGED_FAULT": mode})
    for name in (
        "a_go_keeps_compatible_scores_when_tables_are_loaded",
        "a_go_keeps_compatible_scores_when_tables_are_disabled",
        "the_ranked_root_memory_sessions_match_every_record_and_open_move",
    ):
        test(root, results / f"original-{name}.log", "probing_below_root::" + name, uci=True,
             setting={"FISHER_STAGED_CLEAR": "ranked-transition", "FISHER_STAGED_SESSIONS": "four"})



def check_previous_suite(root, results, faults):
    mark_slots(root)
    suite = "tests::syzygy::probing_below_root::"
    for mode, passed, failed in faults:
        log = results / f"original-{mode}.log"
        command = ["cargo", "test", "--locked", "-p", "search", "--lib", suite]
        if mode == "upper-without-play":
            command.extend(("--", "--nocapture"))
        result = subprocess.run(
            command, cwd=root, env={**os.environ, "FISHER_STAGED_FAULT": mode},
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False,
        )
        log.write_text(result.stdout)
        verdict = f"{passed} passed; {failed} failed"
        if result.returncode != (101 if failed else 0) or verdict not in result.stdout:
            raise RuntimeError(f"{mode}: unexpected original suite result in {log}")
        if mode == "upper-without-play" and result.stdout.count("staged early return before playing") != 1:
            raise RuntimeError(f"{mode}: expected one early return in {log}")
        print(f"{mode}: {verdict}", flush=True)


def reproduce_review_gaps(root, results):
    """Run the review faults against activated d7154264."""
    check_previous_suite(root, results, (
        ("deny-fitting-ranked-on", 19, 0),
        ("deny-fitting-ranked-off", 19, 0),
        ("unreported-off-cut", 19, 0),
        ("unreported-ranked-direct", 19, 0),
        ("unreported-positive-store", 19, 0),
        ("refresh-to-on", 19, 0),
        ("refresh-direct-as-ordinary", 19, 0),
        ("direct-upper-off", 19, 0),
        ("unreported-on-cut", 15, 4),
        ("unreported-cutting-direct", 18, 1),
        ("unreported-off-store", 17, 2),
    ))


def reproduce_latest_gaps(root, results):
    """Run the latest review faults against activated 4b24c272."""
    check_previous_suite(root, results, (
        ("drop-hint-on", 23, 0),
        ("ignore-hint-on", 23, 0),
        ("drop-hint-off", 22, 1),
        ("ignore-hint-off", 22, 1),
        ("drop-direct-hint-on", 23, 0),
        ("ignore-direct-hint-on", 23, 0),
        ("drop-direct-hint-off", 23, 0),
        ("ignore-direct-hint-off", 23, 0),
        ("ranked-direct-wrong-fit", 23, 0),
        ("ranked-direct-deny", 23, 0),
        ("ranked-direct-unreported", 23, 0),
        ("refresh-direct-writer-on", 23, 0),
    ))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("activated", type=Path)
    parser.add_argument("results", type=Path)
    original = parser.add_mutually_exclusive_group()
    original.add_argument("--original-gaps", action="store_true")
    original.add_argument("--review-gaps", action="store_true")
    original.add_argument("--hint-and-direct-gaps", action="store_true")
    original.add_argument("--first-play-gap", action="store_true")
    args = parser.parse_args()
    results = args.results.resolve()
    results.mkdir()
    with tempfile.TemporaryDirectory(prefix="fisher-probing-checks-") as directory:
        copy = Path(directory) / "copy"
        shutil.copytree(args.activated.resolve(), copy, ignore=shutil.ignore_patterns(".git", "target"))
        if args.original_gaps:
            reproduce_original_gaps(copy, results)
        elif args.review_gaps:
            reproduce_review_gaps(copy, results)
        elif args.hint_and_direct_gaps:
            reproduce_latest_gaps(copy, results)
        elif args.first_play_gap:
            check_previous_suite(copy, results, (("upper-without-play", 25, 0),))
        else:
            run(copy, results)


if __name__ == "__main__":
    main()

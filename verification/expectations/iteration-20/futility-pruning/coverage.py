"""Checks coverage.tsv, the map from the audited observations to the rows that show them.

    python3 coverage.py

What a test reads is worked out from its own source, at the revision these files
were staged against: the tables that it and the functions it calls name, and the
rows its filter keeps, by READERS below. What each row of the map has to read and
to show is in obligations.py, by the names, limits, forms and plays. The map says
the same in selections. The rows are compared one by one and each has to come
once, so another row in the place of one is refused though the number is right.

`observation`, `refuses`, `run-here` and `left-to` are words for a reader. They
are compared with nothing, except the wrong forms of forms.tsv and repetitions.tsv
and the words that obligations.py quotes from a reader's source.

A selection is a table and conditions on its columns, `*` and `?` as in a file
name, `|` between two patterns, `!=` for the rows that none of them finds and
`@` for a value that another table has in the same column. `reduces` stands for
a column that iteration-19's tables of direct questions do not have. A table
with a folder is one of ../../'s, or of the repository when that folder is
crates. Any other is one of this folder. Before a selection, `same-rows` keeps
the rows that name a line, or a case, of the retained selection.
"""

from collections import Counter
from fnmatch import fnmatchcase
from functools import cache
from posixpath import dirname, normpath
import re
import subprocess
import sys

from futility import HERE, RETAINED
from obligations import CUTOFF, DELIVERY, KEPT, KEYS, NODES, OBLIGATIONS, SAME, SAME_NAMES, WHOLE
import tables

REVISION = "8deb2807e876d4f432a8ace03ba0bf291c396149"
ROOT = RETAINED.parents[2]
STAGED = "verification/expectations/"
SEARCH, DEEPENING = "crates/search/src/tests/", "crates/deepening/src/tests/"
REDUCTION, TRIAL = SEARCH + "late_move_reduction.rs", SEARCH + "null_move_trial.rs"
TRANSCRIPTS = "crates/fisher/tests/staged/iteration_19/transcripts.rs"
PROCEDURES = "crates/search/tests/staged/"
DIRECT = ("questions", "moves", "effects", "below-null")
# The questions of iteration 19 that reduce nothing, themselves or below, each with its mirror. Listed by hand.
REDUCES_NOTHING = set("""exact-search direct-ply-0 below-a-null-move seven-pieces king-and-pawns remaining-2 window-2 in-check
beta-12752 beta-minus-12752 below-a-null-move-after-a-reply remaining-2-window-1-beta-12751 remaining-2-window-1-beta-12752
remaining-2-window-2-beta-12751 remaining-2-window-2-beta-12752 remaining-3-window-1-beta-12752 remaining-3-window-2-beta-12751
remaining-3-window-2-beta-12752 remaining-2-window-1-beta-minus-12751 remaining-2-window-1-beta-minus-12752 table-return checkmate
stalemate probe-return null-move-return""".split())


# The tables -------------------------------------------------------------------
@cache
def table(name):
    """{line: row}. A line of successors.tsv is a cell, so there the line is that of the row it changes."""
    path = (ROOT if name.startswith("crates/") else RETAINED.parent if "/" in name else HERE) / name
    lines = [(number, line) for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1)
             if line.strip() and not line.startswith("#")]
    if path.suffix == ".epd":
        return {number: {"position": str(place)} for place, (number, _) in enumerate(lines, 1)}
    return dict(zip([number for number, _ in lines[1:]], tables.rows(path), strict=True))


@cache
def changed(name):
    """{line: the fields that successors.tsv changes}."""
    found = {}
    for cell in table("successors.tsv").values():
        if cell["file"] == name:
            found.setdefault(int(cell["line"]), set()).add(cell["field"])
    return found


def base(name):
    return name.replace("-mirrored", "")


def keys(name, lines):
    """How often each row comes, by what names it."""
    rows = table(name)
    return Counter(" ".join(rows[line][field] for field in KEYS.get(name, tuple(rows[line])[:1])) for line in lines)


def named(name, line):
    """What a row is about: its case, with the color in the name."""
    row = table(name)[line]
    return row["root"] if name.endswith(("sessions.tsv", "root-mates.tsv")) else next(iter(row.values()))


def meets(row, condition):
    field, sign, patterns = re.fullmatch(r"([\w-]+)(!=|=|@)(.+)", condition).groups()
    if sign == "@":
        return row[field] in {other[field] for other in table(patterns).values()}
    value = ("no" if base(row["id"]) in REDUCES_NOTHING else "yes") if field == "reduces" else row[field]
    return any(fnmatchcase(value, pattern) for pattern in patterns.split("|")) == (sign == "=")


def selected(selection):
    """(the table, the lines found)."""
    name, *conditions = selection.split()
    return name, [line for line, row in table(name).items() if all(meets(row, condition) for condition in conditions)]


def shown_by(entry, name, lines, selected=selected):
    """The same for the other side of a row of the map."""
    if entry["now"] in ("unchanged", "laid-over"):
        return name, lines
    joined = entry["now"].startswith("same-rows ")
    found, there = selected(entry["now"].removeprefix("same-rows "))
    if joined and "line" in next(iter(table(found).values())):
        there = [line for line in there if table(found)[line]["file"] == name and int(table(found)[line]["line"]) in lines]
    elif joined:
        names = {named(name, each) for each in lines}
        there = [line for line in there if named(found, line) in names]
    return found, there


# What the tests read ----------------------------------------------------------
@cache
def source(path):
    return subprocess.run(["git", "-C", str(ROOT), "show", f"{REVISION}:{path}"], capture_output=True, text=True, check=True).stdout


@cache
def functions(path):
    return {found[2]: found[0] for found in
            re.finditer(r"^( *)(?:pub(?:\(\w+\))? )?fn (\w+).*?\n\1\}", source(path), re.MULTILINE | re.DOTALL)}


@cache
def body(path, function):
    """The text of a function and of every function of its file that it reaches."""
    there, todo, seen = functions(path), [function], {}
    while todo:
        name = todo.pop()
        if name not in seen:
            seen[name] = there[name]
            todo += [call for call in re.findall(r"\b(\w+)(?:::<[^>]*>)?\(", there[name]) if call in there]
    return "\n".join(seen.values())


def included(path, text):
    """The files that a text includes, by name and path."""
    for name, inside in re.findall(r"(?:const (\w+): &str =\s*)?include_str!\(((?:concat!\(.*?\)|[^()]*?),?\s*)\)", text, re.DOTALL):
        parts = "".join(re.findall(r'"([^"]*)"', inside.replace('"CARGO_MANIFEST_DIR"', "")))
        start = re.match(r"crates/\w+", path)[0] if "CARGO_MANIFEST_DIR" in inside else dirname(path)
        yield name, normpath(f"{start}/{parts}").removeprefix(STAGED)


@cache
def reads(path, function):
    """Every table the test names, itself or through what it calls."""
    text = body(path, function)
    known = {name: file for each in ([SEARCH + "predicate.rs"] if path.startswith(SEARCH) else []) + [path]
             for name, file in included(each, source(each)) if name}
    return {f"iteration-19/{name}.tsv" for name in re.findall(r'corpus!\("([\w-]+)"\)', text)} | \
        {file for name, file in known.items() if re.search(rf"\b{name}\b", text)} | {file for _, file in included(path, text)}


def every(_):
    return True


def starts(*names):
    return lambda row: row["id"].startswith(names)


def reducing(wanted):
    """`reduces` in direct_questions."""
    found = {row["id"] for row in table("iteration-19/moves.tsv").values() if row["attempts"].startswith("shorter")} | \
        {row["id"] for row in table("iteration-19/effects.tsv").values() if row["shorter-attempts-below"] != "0"}
    return lambda row: (row["id"] in found) == wanted


def within(name, column):
    """The rows that a loop over another table looks up."""
    found = {row[column] for row in table(name).values()}
    return lambda row: row[column] in found


def direct(wanted):
    return {f"iteration-19/{name}.tsv": reducing(wanted) for name in DIRECT}, (
        'entry["attempts"].starts_with("shorter")', '|| effect["shorter-attempts-below"] != "0"', "if reduces != expect_reductions",
        f"direct_questions({str(wanted).lower()})", 'filter(|entry| entry["id"] == id)')


# For each test the rows it keeps of each table, and the words of its source that say so.
READERS = {
    f"{REDUCTION}::direct_controls_retain_their_attempts_and_effects": direct(False),
    f"{REDUCTION}::direct_reductions_receive_the_staged_attempts_and_effects": direct(True),
    f"{REDUCTION}::discovered_and_castling_checks_receive_the_ordinary_depth": (
        {"iteration-19/questions.tsv": starts("discovered-check", "castling-that-checks"),
         "iteration-19/moves.tsv": lambda row: starts("discovered-check", "castling-that-checks")(row) and row["place"] == "4"},
        ('starts_with("discovered-check")', 'starts_with("castling-that-checks")', 'entry["place"] == "4"')),
    f"{REDUCTION}::refusals_interrupt_the_named_attempt_and_restore_the_position": (
        {"iteration-19/stops.tsv": every, "iteration-19/questions.tsv": within("iteration-19/stops.tsv", "id"),
         "iteration-19/origin.tsv": lambda row: row["memory"] == "cold" and within("iteration-19/stops.tsv", "id")(row)},
        ('case["memory"] == "cold"', 'questions.get(case.field("id"))', 'origin.get(case.field("id"))')),
    f"{REDUCTION}::unreadable_table_errors_unwind_the_attempt_and_allow_a_healthy_repeat": (
        {"iteration-19/unreadable.tsv": every}, ('if case.field("ends") == "finishes"', "healthy/missing table control")),
    f"{REDUCTION}::the_node_limit_refuses_the_staged_play_in_an_actual_search": (
        {DELIVERY: every}, ('case.field("last-finished-depth")) + 1', "charged through refusal")),
    f"{DEEPENING}limited_delivery.rs::node_limits_return_the_total_and_deliver_only_the_last_finished_depth": (
        {DELIVERY: every}, ("missing delivery cases",)),
    f"{TRANSCRIPTS}::selective_node_limits_report_only_the_completed_depth_and_ponder": (
        {DELIVERY: every, "iteration-19/root-mates.tsv": within(DELIVERY, "root")},
        ('proof.field("root") == case.field("root")', "interrupted bestmove or ponder differs")),
    f"{TRIAL}::each_reply_counts_once_and_a_refused_reply_stops_the_trial": ({NODES: every}, ("for case in cases(NODES) {",)),
    f"{TRIAL}::a_trial_ignores_killers_in_both_relevant_slots": (
        {NODES: lambda row: row["id"] in ("ten-replies", "ten-replies-mirrored") and row["node-limit"] == "none"},
        ('"ten-replies" | "ten-replies-mirrored"', 'case.required("node-limit") == "none"', "trial_reply_order(&case, &question, None)",
         "[legal_index, legal_index + 1]", "The real parent receives a previous variation on every run.",
         ".push(request.position.legal_moves().into_iter().next().unwrap())", "previous variation crossed the trial")),
    f"{TRIAL}::a_valid_cutoff_event_does_not_excuse_a_wrong_caller_length": (
        {NODES: lambda row: starts("ten-replies")(row) and row["node-limit"] == "none"},
        ('starts_with("ten-replies")', 'entry.required("node-limit") == "none"', "SearchValue::at_position(score)")),
    f"{DEEPENING}search_mode.rs::changing_a_game_mode_reaches_the_table_used_by_deepening": (
        {}, ("AFTER_NF3", "selective reuse control", "selective to exact must clear", "exact reuse control",
             "exact to selective must clear")),
    "crates/bench/tests/signature.rs::reports_the_depth_five_signature_within_the_published_bounds": ({}, ("5_288_577", "49_141_469")),
    f"{TRIAL}::a_played_capture_resets_the_callers_length": (
        {CUTOFF: starts("capture-leaves-seven")}, ('starts_with("capture-leaves-seven")',)),
    f"{TRIAL}::loaded_tables_do_not_disable_a_trial_above_the_probe_limit": (
        {CUTOFF: lambda row: row["id"] in ("control", "control-mirrored")}, ('"control" | "control-mirrored"',)),
    f"{TRIAL}::repetitions_wholly_below_a_trial_still_draw": ({CUTOFF: starts("third-occurrence")}, ('starts_with("third-occurrence")',)),
    f"{TRIAL}::a_second_occurrence_after_root_keeps_its_legal_ply_below_a_trial": (
        {CUTOFF: starts("third-occurrence")}, ('starts_with("third-occurrence")',)),
    f"{TRIAL}::a_trial_refuses_a_matching_score_that_answers_an_ordinary_search": (
        {CUTOFF: starts("control-tried-and-failed")}, ('starts_with("control-tried-and-failed")', "trial used the seeded score")),
    f"{SEARCH}null_move_window.rs::the_reduced_search_receives_both_staged_window_bounds": (
        {"crates/search/tests/staged/search_mode/null-window.tsv": every,
         CUTOFF: within("crates/search/tests/staged/search_mode/null-window.tsv", "id")},
        ('find(|case| case.required("id") == id)', "for case in cases(WINDOWS)")),
    f"{SEARCH}null_move_trial_repetition.rs::the_original_trial_counts_a_return_to_its_switched_position": (
        {"crates/search/tests/staged/search_mode/trial-repetition.tsv": every}, ("expected six distinct staged cases",)),
    f"{TRIAL}::an_initialized_root_search_reaches_a_selective_trial": (
        {"perft/perft.epd": every}, ("for selective in [false, true]", "for depth in 1..=5")),
    f"{TRIAL}::a_trial_that_consults_earlier_positions_across_the_pass_fails": (
        {CUTOFF: lambda row: row["id"] == "control-tried-and-failed"}, ("Event::RepetitionAcross", '"control-tried-and-failed"')),
    f"{TRIAL}::a_trial_that_alters_the_clock_against_a_lone_king_fails": (
        {SEARCH + "legal-dependency.tsv": lambda row: row["id"] == "king-alone-to-face"},
        ('case.required("id") == "king-alone-to-face"', 'switched.replace(" 0 1", " 1 1")', "the actual trial position differs")),
    f"{REDUCTION}::real_table_origin_and_remembered_returns_have_distinct_retries": (
        {"iteration-19/origin.tsv": every, "iteration-19/origin-trace.tsv": within("iteration-19/origin.tsv", "id")}, ()),
    f"{REDUCTION}::the_actual_root_never_reduces_and_the_exact_mode_never_reduces_below_it": (
        {"iteration-19/actual-roots.tsv": every}, ("for selective in [false, true]", "selective && ply >= 2", "requested, 0)")),
    f"{REDUCTION}::selective_mate_sessions_reach_reductions": (
        {"iteration-19/sessions.tsv": lambda row: row["reductions-by-the-model"] != "0"}, ('case["reductions-by-the-model"] != "0"',)),
    f"{TRIAL}::real_windows_match_frozen_bounds_and_observed_trials": (
        {CUTOFF: every, SEARCH + "repeated-across-long.tsv": every},
        ("cases(CUTOFF).chain(cases(REPEATED_ACROSS_LONG))", "for selective in [false, true]", "check_staged_root")),
    f"{TRIAL}::legal_search_after_a_failed_trial_keeps_the_callers_history": (
        {SEARCH + "restored-history.tsv": every}, ("for selective in [false, true]", "the staged failed trial reached beta")),
    f"{TRIAL}::a_failed_trial_contributes_its_legal_plies_to_the_returned_and_stored_score": (
        {SEARCH + "failed-trial.tsv": every}, ("for selective in [false, true]",)),
    f"{TRIAL}::a_failed_trial_keeps_the_longer_legal_dependency_in_the_return_and_table": (
        {SEARCH + "legal-dependency.tsv": every}, ()),
    f"{TRIAL}::a_mate_from_a_trial_is_rejected_and_legal_search_continues": (
        {"iteration-18/mate-behind-a-null-move.tsv": every}, ('seen.insert(case.required("id"))', 'entry.required("id") == id')),
    f"{TRIAL}::pvs_below_a_trial_uses_the_legal_ply_and_remaining_depth": (
        {CUTOFF: lambda row: row["id"] in ("less-3-not-2", "no-second-null-move-after-a-reply")},
        ('("less-3-not-2", false)', '("no-second-null-move-after-a-reply", true)')),
    f"{SEARCH}search_mode.rs::a_mode_change_discards_entries_written_before_an_interrupt": (
        {}, ("Position::starting()", "0..128", "for selective in [false, true]")),
    f"{DEEPENING}search_mode.rs::staged_node_limits_are_charged_exactly_in_both_modes": (
        {"iteration-18/mates.tsv": within("iteration-18/mate-commands.tsv", "id"),
         "iteration-18/mate-commands.tsv": lambda row: row["command"].startswith("go nodes ")},
        ('command.strip_prefix("go nodes ")', "for selective in [false, true]")),
    f"{DEEPENING}search_mode.rs::changing_away_and_back_without_search_keeps_the_warm_table": (
        {}, ("AFTER_NF3", "a mode round trip without a search must keep the warm table")),
    "crates/deepening/tests/game.rs::a_new_game_searches_as_a_fresh_game": ({}, ("AFTER_NF3, 3", "game.new_game()")),
    "crates/deepening/tests/table_age.rs::advances_table_age_once_per_go": (
        {"perft/perft.epd": lambda row: row["position"] == "3"}, (".nth(2)", "game.set_selective_search(false)")),
    "crates/deepening/src/tests.rs::reports_totals_from_the_start_of_go_under_the_tables": (
        {}, ("one_reply(Color::White)", "8/8/3r2p1/8/8/8/5k2/7K w - - 0 1", "ONE_REPLY_TOTALS")),
    "crates/deepening/src/tests.rs::the_fork_keeps_the_last_finished_depth_under_the_tables": (
        {}, ("fork_to_depth_two(Some(20))", "fork_to_depth_two(None)")),
    f"{DEEPENING}syzygy.rs::changing_syzygy_options_clears_the_table_only_when_the_settings_in_use_change": (
        {}, ("Position::starting().to_fen(), 3", "syzygy_probe_limit = 4", "fifty_move_rule = false")),
    f"{DEEPENING}movetime.rs::expiry_after_a_root_move_does_not_report_an_unfinished_depth_under_the_tables": (
        {}, ("Position::starting()", "NonZeroU8::new(3)", "checks == 42")),
    "crates/fisher/tests/transcripts.rs::bench_counts_match_go_depth_five": ({"perft/perft.epd": every}, ("depth_five_nodes(fen)",)),
    "crates/fisher/tests/bench.rs::bench_argument_reports_the_library_signature_and_exits": ({}, ('.arg("bench")',)),
    f"{TRANSCRIPTS}::selective_transcripts_prove_mates_and_deliver_legal_variations": (
        {"iteration-19/sessions.tsv": every, "iteration-19/root-mates.tsv": within("iteration-19/sessions.tsv", "root")},
        ("check_mate_sessions(true)", 'case["root"] == session.field("root")')),
    "crates/uci/tests/staged/iteration_18/mod.rs::option_changes_clear_the_real_workers_table_and_same_mode_keeps_it": (
        {}, ("changing from default to exact", "repeating exact mode should keep the table",
             "the actual change after Hash clears the warm table")),
    "crates/uci/tests/threaded_session.rs::the_same_go_after_ucinewgame_reports_the_same_best_move_and_nodes": (
        {}, ("position startpos moves e2e4", "go depth 4", "ucinewgame")),
    "crates/uci/tests/threaded_session.rs::bare_go_matches_go_depth_four_with_the_same_elapsed_time": (
        {}, ("session.command(A)", 'replies("go")?, replies("go depth 4")?')),
    "crates/search/tests/iteration_18_sources.rs::active_null_move_trial_matches_the_staged_source": (
        {}, ("../src/tests/null_move_trial.rs", "staged/iteration_18/trial.rs")),
    "crates/deepening/tests/iteration_18_sources.rs::active_search_mode_matches_the_staged_source": (
        {}, ("../src/tests/search_mode.rs", "staged/iteration_18/mod.rs")),
    "crates/search/tests/iteration_19_sources.rs::active_iteration_19_sources_match_the_staged_sources_after_the_test_marker": (
        {}, ("../src/tests/late_move_reduction.rs", "staged/iteration_19/search.rs", "staged/iteration_19/receiving.rs")),
    "crates/deepening/tests/iteration_19_sources.rs::active_limited_delivery_matches_the_staged_source_after_the_test_marker": (
        {}, ("../src/tests/limited_delivery.rs", "staged/iteration_19/delivery.rs")),
    "crates/search/tests/iteration_18_sources.rs::active_repeated_across_long_matches_the_staged_source": (
        {}, ("../src/tests/repeated-across-long.tsv", "staged/iteration_18/repeated-across-long.tsv")),
}
# Files that are no test, and the words the map relies on.
OTHERS = {
    PROCEDURES + "iteration_19/faults.py": ("progress.nodes == 35", '!= "36"', "Some(9263)", ".take(1)"),
    PROCEDURES + "iteration_19/observe-mode.py": ("go nodes 9263, MultiPV 1", "root.depth != 6"),
    PROCEDURES + "iteration_19/README.md": (
        "`g1f1` at admission 37", "refusal 49 at charge 48", "`confirmed-by-play` and `confirmed-by-play-mirrored`", "`go nodes 9265`",
        "`go nodes 28948`"),
    PROCEDURES + "iteration_18/README.md": (
        "Keep old history across the trial", "Keep old history and push the switched position", "Read killers at either index beneath a trial",
        "or forward the parent's previous variation", "with a live ordering observation and a nonempty parent variation",
        "Omit, duplicate or delay `Enter` until after a reply", "including on the seeded killer path",
        "Separately forward a nonempty previous variation with the trace intact",
        "Returned dependency differs from the cutoff event", "Limit ignored within the replies"),
    PROCEDURES + "iteration_19/activate.py": ('rglob("*.rs")', "staged sources differ"),
    "crates/fisher/tests/support/scripted_transcripts.rs": ('#[path = "../staged/iteration_19/transcripts.rs"]',),
}


def problems(entries, selected=selected):
    """What is wrong with the map, one line each. `selected` can be another one, to see it refused."""
    there = Counter((entry["item"], entry["obligation"]) for entry in entries)
    found = [f"{', '.join(name)}: {there[name]} rows" for name in {*there, *OBLIGATIONS} if there[name] != 1 or name not in OBLIGATIONS]
    said = Counter((entry["item"], entry["observation"]) for entry in entries)
    found += [f"{', '.join(words)}: said {count} times" for words, count in said.items() if count > 1]
    whole, marked = {}, {}
    for entry in entries:
        found += [f"{entry['item']}, {entry['obligation']}: {text}" for text in judged(entry, selected, whole, marked)]
    for reader, (kept, words) in READERS.items():
        path, function = reader.split("::")
        if not re.search(rf"#\[test\]\s+(?:#\[.*\]\s+)*fn {function}\(", source(path)):
            found.append(f"{reader}: no such test")
            continue
        found += [f"{reader}: does not say {word}" for word in words if squeezed(word) not in squeezed(body(path, function))]
        if reads(path, function) != set(kept) or not {(reader, name) for name in kept or ("none:",)} <= set(whole):
            found.append(f"{reader}: reads {sorted(reads(path, function))}, and the map has {[name for who, name in whole if who == reader]}")
    found += [f"{path}: does not say {word}" for path, words in OTHERS.items() for word in words if squeezed(word) not in squeezed(source(path))]
    # Tests 1 and 2 share no question, and with 4, 5, 6 and 9 they read every line that changes once.
    lines = Counter(line for item in (1, 2, 4, 5, 6, 9) for line in marked.get(f"test {item}", ()))
    every_line = {(cell["file"], int(cell["line"])) for cell in table("successors.tsv").values()}
    if set(lines) != every_line or set(lines.values()) != {1}:
        found.append(f"tests 1, 2, 4, 5, 6 and 9 read {len(lines)} of the {len(every_line)} changed lines, one of them {max(lines.values(), default=0)} times")
    return found


def squeezed(text):
    return " ".join(text.split())


def short(reader):
    """A reader as obligations.py names it."""
    return reader if reader.startswith("none: ") else reader.rpartition("::")[2].removeprefix(PROCEDURES)


def text(reader):
    path, _, function = reader.partition("::")
    return squeezed(body(path, function) if function else source(path))


def judged(entry, selected, whole, marked):
    """One row of the map, against its obligation and the rows its reader keeps."""
    wanted, reader = OBLIGATIONS.get((entry["item"], entry["obligation"])), entry["reader"]
    if not wanted:
        return
    if short(reader) != wanted.reader or not (reader in READERS or reader in OTHERS or reader.startswith("none: ")):
        yield f"{reader} is not its reader"
        return
    keeps, name, lines, count = READERS.get(reader, ({}, ()))[0], "none:", [], 0
    if wanted.retained:
        name, lines = selected(entry["reads"])
        right = [line for line, row in table(name).items() if name in keeps and keeps[name](row)]
        table_wanted, rows_wanted = wanted.retained
        if rows_wanted in (KEPT, WHOLE):
            exact = Counter(lines) == Counter(right if rows_wanted == KEPT else list(table(name)))
        else:
            exact = keys(name, lines) == Counter(rows_wanted)
        if name != table_wanted or not exact:
            yield f"{entry['reads']} is not what it reads"
        if entry["scope"] != ("all" if rows_wanted == KEPT else "part" if reader in READERS else "named") or \
                entry["scope"] == "part" and not set(lines) < set(right):
            yield f"scope {entry['scope']}"
        fields = set().union(*(changed(name).get(line, set()) for line in lines))
        count = sum(line in changed(name) for line in lines)
        facts = {"rows": str(len(lines)), "changed": f"{count}: {' '.join(sorted(fields))}" if count else "0",
                 "names": told({named(name, line) for line in lines})}
        yield from (f"{entry['reads']} has {field} {value}, not {entry[field]}" for field, value in facts.items() if entry[field] != value)
        if entry["scope"] == "all":
            marked.setdefault(entry["item"], []).extend((name, line) for line in lines if line in changed(name))
    elif not entry["reads"].startswith("none: ") or {entry[field] for field in ("scope", "rows", "changed", "names")} != {"-"} or keeps:
        yield "it reads a table"
    said = entry["observation" if wanted.retained else "reads"]
    if wanted.words and (f"`{wanted.words}`" not in said or squeezed(wanted.words) not in text(reader)):
        yield f"{said} does not say {wanted.words}"
    if entry["scope"] in ("all", "-"):
        whole.setdefault((reader, name), entry)
    sides = [{named(name, line) for line in lines}]
    if not wanted.now:
        if not entry["now"].startswith("none: ") or entry["rows-now"] != "-":
            yield f"{entry['now']}, and nothing is staged"
    elif entry["now"].startswith("none: "):
        yield "it shows no rows"
    else:
        there, found = shown_by(entry, name, lines, selected)
        if entry["rows-now"] != str(len(found)):
            yield f"{entry['now']} finds {len(found)}, not {entry['rows-now']}"
        if wanted.now == SAME:
            if entry["now"] != ("laid-over" if count else "unchanged"):
                yield f"{entry['now']}, and {count} rows change"
        else:
            table_wanted, rows_wanted = wanted.now
            if there != table_wanted or keys(there, found) != (keys(name, lines) if rows_wanted == SAME_NAMES else Counter(rows_wanted)):
                yield f"{entry['now']} is not what shows it"
            wrong_forms = {table(there)[line].get("form", table(there)[line].get("search")) for line in found} - {None}
            if wrong_forms and wrong_forms != set(entry["refuses"].split(", ")):
                yield f"{entry['now']} shows {sorted(wrong_forms)}"
            sides.append({named(there, line) for line in found} if there != "refusals.tsv" else set())
    pairs = [{base(each) for each in side if each != base(each)} == {each for each in side if each == base(each)} for side in sides if side]
    if entry["colors"] != ("-" if not pairs or name.endswith(".epd") else "both" if all(pairs) else "one"):
        yield f"colors {entry['colors']}"


def told(names):
    bases = sorted({base(name) for name in names})
    return ", ".join(bases) if len(bases) < 7 else f"{len(bases)} names"


if __name__ == "__main__":
    entries = tables.rows(HERE / "coverage.tsv")
    wrong = problems(entries)
    if wrong:
        sys.exit("\n".join(wrong))
    print(f"{len(entries)} rows of the map for {len({item for item, _ in OBLIGATIONS})} items, and {len(READERS)} tests whose own source reads what the map says")

"""Sorts the tracked UCI sessions for the SelectiveSearch option and checks
the files staged beside this script.

Written for fisher-d4k.2.1 on 2026-12-23 by an author who writes no
verifier, test or production code for fisher-d4k.2 (fisher-r6y D192). It
needs git, the history up to BASE and Python 3.9 or newer, and nothing else.
It never starts fisher.
Every input is read from the commit BASE through git, so later changes to
the working files do not change the result. No check or test runs it.

    python3 -I derive.py sessions    # print sessions.tsv
    python3 -I derive.py check       # check every staged file against BASE
    python3 -I derive.py self-test   # broken copies must fail the check

The rule for the sessions is in README.md, under "How a session is sorted".
The other suites and tests were sorted by reading them. For those, `check`
shows that nothing the rules in this file name is left out. It cannot show
that a row says the right thing about its test. A "test" there is a #[test]
declaration in the source, which a macro can turn into many Cargo tests.
"""

from collections import Counter
from hashlib import sha256
from pathlib import Path
import re
import subprocess
import sys

BASE = "984e3b24dfb5cd1bca746cb51f2ef4951d375468"
HERE = Path(__file__).resolve().parent
EXPECTATIONS = "verification/expectations/"
RUNNER = "crates/fisher/tests/transcripts.rs"
HISTORICAL = EXPECTATIONS + "hash/handshake.uci"

# D201's option line, and the line it follows.
OPTION = "< option name SelectiveSearch type check default true"
AFTER = "< option name SyzygyProbeLimit type spin default 7 min 0 max 7"
SUCCESSORS = {
    "handshake.uci": EXPECTATIONS + "multipv/sessions/handshake.uci",
    "option-line-after-value.uci":
        EXPECTATIONS + "pondering/sessions/option-line-after-value.uci",
}

# A searched info record at a positive depth. {depth} is the open depth.
SEARCHED = re.compile(r"< info depth (?:0*[1-9][0-9]*|\{depth\}) ")
# The escapes of a sent record (../README.md, "UCI transcripts").
ESCAPE = re.compile(r"\\(t|r|\\|x[0-9a-fA-F]{2})")
ESCAPED = {"t": "\t", "r": "\r", "\\": "\\"}
# UCI commands. An unknown word before one of them is skipped (April 2006
# UCI, "The engine should ignore everything unknown").
COMMANDS = {
    "uci", "debug", "isready", "setoption", "register", "ucinewgame",
    "position", "go", "stop", "ponderhit", "quit",
}

SESSIONS_HEADER = """\
# Every .uci file tracked under verification/expectations/ at 984e3b24, sorted
# for the SelectiveSearch option of fisher-r6y D201. An inventory: it approves
# and migrates nothing. Taken on 2026-12-23 for fisher-d4k.2.1 by
# `python3 -I derive.py sessions` from the files alone; nothing comes from
# fisher's output. README.md defines the columns and the rule.
"""
SESSIONS_COLUMNS = "class\tcause\tdepth_1_only\tsearched\trepeated\tsha256\tpath"
SUITES_COLUMNS = "group\tsearch\texpects\tlisted\ttests\tsha256\tpath\tnote"
TESTS_COLUMNS = "search\texpects\tpath\ttest\tnote"
GROUPS = {"d200", "binary", "option-list", "uci-library", "game", "tool", "reader", "other"}
SEARCHES = ("default", "direct", "scripted", "none")
EXPECTS = ("literal", "relation", "list", "none")

# The name a Rust test is declared with, past the attributes and comments
# between it and #[test]. In a macro's body that is a parameter: $test.
TEST = re.compile(
    r"#\[test\]\n(?:[ \t]*(?:#\[|//|reason|\)\]|clippy).*\n)*[ \t]*(?:pub )?fn (\$?\w+)"
)

# What must be listed, found without reading either table. These rules check
# that a row is there. None of them reads what a test means.
#
# 1. Every test declared in these crates.
WHOLE_CRATES = ("crates/bench/", "crates/deepening/", "crates/fisher/", "crates/uci/")
# 2. D200: every test of a file that its two commits add, every test that the
#    controls beside its staged files name one by one, and every test that they
#    select together, by its module.
D200_COMMITS = (
    "79253639f43c0d1089207c89e8e7c4e43159c49e",
    "e55e9c0cd635cf1eb114a3c29fd03fe29b3cf298",
)
D200_CONTROLS = (
    "crates/search/tests/staged/halfmove_clock/controls.py",
    "crates/search/tests/staged/probing_below_root/controls.py",
)
# The module filters of those controls, with what they skip and how many tests
# they require to pass, which BASE must still declare. Cargo runs each test
# whose path holds the filter.
SEARCH_SOURCES = "crates/search/src/"
D200_MODULES = (
    (D200_CONTROLS[0], "aspiration_windows::",
     "each_aspiration_attempt_and_actual_table_slot_carries_the_replayed_plies", 16),
    (D200_CONTROLS[1], "tests::syzygy::probing_below_root::", None, 25),
)
# 3. Every program under verification/ that starts a process.
STARTS = re.compile(rb"\bsubprocess\.(?:run|Popen)\(")
# 4. The tests and tools that reviews of this inventory found missing or
#    wrongly sorted. Each sort was read from the code again and is pinned
#    here, so that a later edit cannot quietly undo it.
UCI, DEEPENING, SEARCH = "crates/uci/", "crates/deepening/", "crates/search/src/tests/"
REVIEWED = {
    (UCI + "tests/session.rs", "reports_a_flush_failure_on_each_protocol_response"):
        ("default", "literal,list"),
    (DEEPENING + "src/tests.rs", "reports_the_selective_depth_of_each_finished_depth"):
        ("default,direct", "literal,relation"),
    (DEEPENING + "tests/table_age.rs", "advances_table_age_once_per_go"):
        ("default,direct", "relation"),
    # Its depths, number of variations, bestmove and ponder move are judged on
    # their own. Only the equal first variation compares two searches.
    (DEEPENING + "tests/search.rs", "first_variation_matches_setting_one_when_root_moves_tie"):
        ("default", "literal,relation"),
    (DEEPENING + "src/tests/syzygy.rs",
     "catalog_replacement_preserves_the_current_tables_on_error_and_clears_scores_on_success"):
        ("default", "literal,relation"),
    (DEEPENING + "src/tests/syzygy.rs", "a_probe_limit_change_discards_scores_under_the_tables"):
        ("default", "literal,relation"),
    (DEEPENING + "src/tests/syzygy.rs",
     "changing_syzygy_options_clears_the_table_only_when_the_settings_in_use_change"):
        ("default", "relation"),
    (UCI + "src/session/tests/syzygy.rs", "new_game_reports_the_loaded_tables_after_a_held_move"):
        ("none", "literal"),
    (UCI + "src/session/tests/syzygy.rs",
     "broken_tables_report_their_read_errors_with_input_still_open"): ("none", "none"),
    (UCI + "src/session/tests/syzygy.rs",
     "tablebase_counts_follow_each_accepted_path_and_game_reset"): ("none", "none"),
    (UCI + "src/session/tests/syzygy.rs",
     "a_missing_directory_or_path_without_tables_reports_one_reason_and_ends_the_session"):
        ("none", "none"),
    (UCI + "src/session/tests/syzygy.rs", "syzygy_path_skips_empty_directory_pieces"):
        ("none", "none"),
    ("crates/fisher/tests/transcripts.rs", "draws_opening_4_fen_replaces_earlier_positions"):
        ("default", "literal,relation"),
    (SEARCH + "table_positions/table_entries.rs",
     "root_mate_distances_at_a_positive_clock_and_a_refused_clock"): ("direct", "literal"),
    (SEARCH + "syzygy.rs", "tablebase_bounds_are_recalled_at_the_new_ply_and_keep_their_kind"):
        ("none", "none"),
    (SEARCH + "syzygy.rs", "exact_tablebase_scores_keep_their_value_across_plies"):
        ("none", "none"),
    (SEARCH + "syzygy.rs", "records_probe_write_offers_and_slots_at_the_observed_root"):
        ("none", "none"),
    (SEARCH + "syzygy.rs", "an_unbeaten_non_cutting_table_win_is_remembered_as_an_upper_bound"):
        ("direct", "literal"),
}
REVIEWED_TOOLS = {
    "strength/tools/outside_match.py": ("default", "literal,relation"),
    "strength/tools/check-clock-match": ("default", "literal"),
    "strength/tools/check-ponder-match": ("default", "literal,list"),
    # It becomes the tool above, except with --fixtures.
    "strength/tools/run-ponder-match": ("default", "literal,list"),
}

# The generated session tests that play one session and compare two of its
# searches. A review found them missing from this inventory's notes. Both
# sessions say `bestmove {legal}`, so plain playback would keep each path and
# lose the comparison.
COMPARED_ALONE = (
    ("compare_best_moves", "uci/sessions/equal-scores"),
    ("compare_tied_searchmoves", "searchmoves/sessions/tied-list-order"),
)
# What such a handler asserts: something of `first` equals the same of `second`.
COMPARES = re.compile(r"assert_eq!\(\s*(?:\w+\()?first\)?\??,\s*(?:\w+\()?second\b")

# 5. Code that can start fisher, enter its session or its game, or read a
#    session file. Each match must have a row in other-suites.tsv.
DRIVER = re.compile(
    rb"CARGO_BIN_EXE|release/fisher|Engine::start\b|run_session\(|sessions/"
    rb"|deepening::(?:try_)?search\b|search_nodes_at_depth|Game::(?:default|new)\b"
    rb"|option name (?:Syzygy|MultiPV)"
)
DRIVER_ROOTS = ("crates/", "scripts/", "strength/tools/", "strength/tests/", ".github/")
DRIVER_SUFFIXES = (".md", ".patch", ".toml", ".sha256", "SHA256SUMS")


class Wrong(Exception):
    """A staged file differs from what BASE and the rule give."""


def require(condition, message):
    if not condition:
        raise Wrong(message)


def git(*arguments, stdin=None):
    return subprocess.run(
        ["git", *arguments], cwd=HERE, input=stdin, check=True, stdout=subprocess.PIPE
    ).stdout


def tracked():
    names = git("ls-tree", "-r", "-z", "--full-tree", "--name-only", BASE)
    return names.decode().rstrip("\0").split("\0")


def contents(paths):
    """The bytes of each path at BASE."""
    out = git("cat-file", "--batch", stdin="".join(f"{BASE}:{p}\n" for p in paths).encode())
    found, at = {}, 0
    for path in paths:
        end = out.index(b"\n", at)
        kind, size = out[at:end].split()[1:]
        require(kind == b"blob", f"{path} is no file at BASE")
        found[path] = out[end + 1:end + 1 + int(size)]
        at = end + 1 + int(size) + 1
    return found


def records(text):
    """The lines that are neither blank nor comments."""
    return [line for line in text.split("\n") if line and not line.startswith("#")]


def command(record):
    """The words of a sent record from its first UCI command on, or []."""
    for prefix in (">CR ", "> "):
        if record.startswith(prefix):
            text = ESCAPE.sub(lambda found: ESCAPED.get(found[1]) or chr(int(found[1][1:], 16)),
                              record[len(prefix):])
            words = [word for word in re.split(r"[ \t\n\v\f\r]+", text) if word]
            while words and words[0] not in COMMANDS:
                words.pop(0)
            return words
    return []


def classify(path, text):
    """(class, cause, depth_1_only, searched records, repeated records)."""
    lines = records(text)
    searched = sum(bool(SEARCHED.match(line)) for line in lines)
    repeated = sum(line.startswith("<* ") for line in lines)
    goes = [words for words in map(command, lines) if words[:1] == ["go"]]
    replies = [line for line in lines if line.startswith("< bestmove ")]
    depth_1_only = bool(goes) and all(
        "depth" in words and words[words.index("depth") + 1] == "1" for words in goes
    )
    if path == HISTORICAL:
        sort, cause = "historical", "outside-sessions"
    elif AFTER in lines:
        require(not searched and not repeated, f"{path} lists the options and searches")
        sort, cause = "option-list", "option-list"
    elif searched or repeated:
        sort, cause = "exact", "searched" if searched else "repeated"
    elif not goes:
        sort, cause = "default", "no-go"
    elif replies and all(line == "< bestmove 0000" for line in replies):
        sort, cause = "default", "no-legal-move"
    else:
        sort, cause = "default", "no-finished-depth"
    return sort, cause, "yes" if sort == "exact" and depth_1_only else "no", searched, repeated


def registrations(source):
    """(handler, sessions) of each Cargo test that register_transcripts! generates."""
    block = source.split("    register_transcripts! {\n", 1)[1].split("\n    }\n", 1)[0]
    found, handler = [], None
    for line in block.split("\n"):
        if opened := re.fullmatch(r" *(\w+) \{", line):
            handler = opened[1]
        elif "=>" in line:
            found.append((handler, tuple(re.findall(r'"([^"]+)"', line.split("=>", 1)[1]))))
    return found


def compares(source, handler):
    """Whether the body of a handler asserts that two results are equal."""
    body = source.split(f"\n    fn {handler}(", 1)[1].split("\n    }\n", 1)[0]
    return bool(COMPARES.search(body))


def registered(source):
    """The sessions register_transcripts! names, once for each time."""
    return [name for _, names in registrations(source) for name in names]


def macro_note(source):
    """What the row of $test says of the Cargo tests behind that declaration."""
    tests = registrations(source)
    comparing = {handler for handler, _ in tests if compares(source, handler)}
    compared = [test for test in tests if test[0] in comparing]
    for handler, name in COMPARED_ALONE:
        require((handler, (name,)) in compared, f"{name} is not compared by {handler}")
    alone = [test for test in compared if len(test[1]) == 1]
    require(len(alone) == len(COMPARED_ALONE), f"other sessions are compared alone: {alone}")
    pairs = Counter(handler for handler, names in tests if len(names) == 2)
    require(set(pairs) <= comparing, "a pair of sessions is not compared")
    require(len(alone) + sum(pairs.values()) == len(compared), "a test plays over two sessions")
    first, second = COMPARED_ALONE
    return (
        "one declaration in the register_transcripts! macro, not a Cargo test name: it "
        f"generates {len(tests)} Cargo tests, which play the {len(registered(source))} live "
        f"sessions of sessions.tsv; {len(compared)} of them also compare results: {first[0]} "
        f"the bestmoves of two processes that play {first[1]}, {second[0]} the two bestmoves "
        f"of {second[1]}, and {sum(pairs.values())} the sessions of a pair ("
        + ", ".join(f"{handler} {count}" for handler, count in sorted(pairs.items()))
        + f"); the other {len(tests) - len(compared)} play one session and compare no results"
    )


def sessions():
    """The rows of sessions.tsv."""
    paths = [
        path for path in tracked()
        if path.startswith(EXPECTATIONS) and path.endswith(".uci")
    ]
    found = contents(paths + [RUNNER])
    live = [path for path in paths if "/sessions/" in path]
    require(set(paths) - set(live) == {HISTORICAL}, "another .uci file is outside sessions/")
    played = Counter(EXPECTATIONS + name + ".uci" for name in registered(found[RUNNER].decode()))
    require(played == Counter(live), "the runner does not register every live session once")
    rows = []
    for path in sorted(paths):
        text = found[path].decode()
        require("SelectiveSearch" not in text, f"{path} already names SelectiveSearch")
        rows.append((*map(str, classify(path, text)), sha256(found[path]).hexdigest(), path))
    return rows


def table(text, columns, name):
    """The rows of a staged table."""
    lines = [line for line in text.split("\n") if line and not line.startswith("#")]
    require(text.startswith("# "), f"{name} does not start with its source")
    require(lines[:1] == [columns], f"{name} has other columns")
    rows = [tuple(line.split("\t")) for line in lines[1:]]
    for row in rows:
        require(len(row) == len(columns.split("\t")), f"{name} has a row of another width: {row}")
    return rows


def check_sessions(text):
    staged = table(text, SESSIONS_COLUMNS, "sessions.tsv")
    expected = {row[-1]: row for row in sessions()}
    counts = Counter(row[-1] for row in staged)
    for path in expected:
        require(counts[path] == 1, f"sessions.tsv lists {path} {counts[path]} times")
    for row in staged:
        require(row[-1] in expected, f"sessions.tsv lists {row[-1]}, which BASE does not track")
        require(row == expected[row[-1]], f"sessions.tsv has {row}, not {expected[row[-1]]}")
    require(text == sessions_file(), "sessions.tsv has another order or header")
    classes = Counter(row[0] for row in staged)
    return (
        f"sessions.tsv: {len(staged)} files, {len(staged) - classes['historical']} live: "
        + ", ".join(f"{name} {count}" for name, count in sorted(classes.items()))
    )


def sessions_file():
    rows = [SESSIONS_COLUMNS] + ["\t".join(row) for row in sessions()]
    return SESSIONS_HEADER + "\n".join(rows) + "\n"


def body(text):
    """Every line outside comments, the leading blank one and the last included."""
    return [line for line in text.split("\n") if not line.startswith("#")]


def check_successor(name, text):
    path = SUCCESSORS[name]
    original = contents([path])[path]
    expected = body(original.decode())
    require(expected.count(AFTER) == 1, f"{path} has no single SyzygyProbeLimit line")
    expected.insert(expected.index(AFTER) + 1, OPTION)
    require(body(text) == expected, f"{name} is not {path} plus the option line")
    comments = "\n".join(line for line in text.split("\n") if line.startswith("#"))
    for named in (path, sha256(original).hexdigest(), "D201"):
        require(named in comments, f"{name} does not name {named}")
    return f"{name}: {path} plus one line"


def rust_tests(path, source):
    """The names of the tests a Rust file declares, in order."""
    found = TEST.findall(source)
    require(len(found) == source.count("#[test]"), f"cannot read every test of {path}")
    require(len(set(found)) == len(found), f"{path} has two tests of one name")
    return found


def words(cell, known, where):
    """The words of a cell, which stand in the order of the known ones."""
    held = cell.split(",")
    require(held == [word for word in known if word in held], f"unknown words {cell} in {where}")
    return set(held)


def union(cells, known):
    """The words of several cells as one. none stays only when alone."""
    held = {word for cell in cells for word in cell.split(",")}
    if known is EXPECTS and len(held) > 1:
        held.discard("none")
    return ",".join(word for word in known if word in held)


def selected(crates, module, skipped):
    """The declared tests of `search` that a module filter runs, as Cargo names them."""
    for path in crates:
        if path.startswith(SEARCH_SOURCES):
            inside = path[len(SEARCH_SOURCES):-len(".rs")].replace("/", "::")
            for test in crates[path]:
                name = f"{inside}::{test}"
                if module in name and not (skipped and skipped in name):
                    yield path, test


def check_required(suites, tests, names):
    """The rules above that need no table: what is listed, not what it means.
    check_agreement asks the rest. `suites` holds (search, expects, listed) for
    each file."""
    for key, sort in REVIEWED.items():
        require(key in tests, f"a reviewed test is missing: {key[1]} of {key[0]}")
        require(tests[key] == sort, f"{key[1]} of {key[0]} is {tests[key]}, not {sort}")
    for path, sort in REVIEWED_TOOLS.items():
        require(path in suites, f"a reviewed tool is missing: {path}")
        require(suites[path][:2] == sort, f"{path} is {suites[path][:2]}, not {sort}")

    sources = contents([
        path for path in names
        if (path.startswith("crates/") and path.endswith(".rs"))
        or path in D200_CONTROLS
        or (path.startswith("verification/")
            and (path.endswith(".py") or "." not in path.rsplit("/", 1)[1]))
    ])
    crates = {
        path: TEST.findall(source.decode()) for path, source in sources.items()
        if path.startswith("crates/") and path.endswith(".rs")
    }
    whole = {path for path in crates if crates[path] and path.startswith(WHOLE_CRATES)}
    for commit in D200_COMMITS:
        added = git("diff-tree", "-r", "--full-index", "--no-commit-id", "--name-only",
                    "--diff-filter=A", commit, "--", ":/crates").decode().split("\n")
        whole |= {path for path in added if crates.get(path)}
    for path in sorted(whole):
        require(path in suites and suites[path][2] == "all", f"does not list every test of {path}")

    for control in D200_CONTROLS:
        named = set(re.findall(r"\w+", sources[control].decode()))
        for path in crates:
            if path.startswith(("crates/search/", "crates/fisher/")):
                for test in named & set(crates[path]):
                    require((path, test) in tests, f"{control} names {test} of {path}, not listed")
    for control, module, skipped, count in D200_MODULES:
        text = sources[control].decode()
        for used in filter(None, (module, skipped)):
            require(f'"{used}"' in text, f"{control} does not use {used}")
        found = list(selected(crates, module, skipped))
        require(len(found) == count, f"{module} selects {len(found)} tests, not {count}")
        for path, test in found:
            require((path, test) in tests,
                    f"{control} selects {test} of {path} by {module}, not listed")

    for path, source in sources.items():
        if path.startswith("verification/") and STARTS.search(source):
            require(path in suites, f"other-suites.tsv leaves out {path}, which starts a process")

    candidates = [
        path for path in names
        if path.startswith(DRIVER_ROOTS) and not path.endswith(DRIVER_SUFFIXES)
    ]
    found = contents(candidates)
    missing = [path for path in candidates if DRIVER.search(found[path]) and path not in suites]
    require(not missing, f"other-suites.tsv leaves out {missing}")


def check_agreement(suites_text, tests_text, runner=None):
    """The rows of other-suites.tsv and the sorts of other-tests.tsv, once the
    two agree with each other and with the files they name. It does not ask
    whether a file or a test is missing from both: check_required does.
    `runner` stands in for the session runner's source."""
    suites = table(suites_text, SUITES_COLUMNS, "other-suites.tsv")
    tests = table(tests_text, TESTS_COLUMNS, "other-tests.tsv")
    names = tracked()
    paths = [row[6] for row in suites]
    require(set(paths) <= set(names), f"not tracked at BASE: {set(paths) - set(names)}")
    for path, count in Counter(paths).items():
        require(count == 1, f"{path} is listed twice")
    listed = {}
    for search, expects, path, test, note in tests:
        words(search, SEARCHES, test)
        words(expects, EXPECTS, test)
        require(note, f"{test} has an empty note")
        require((path, test) not in listed, f"{path} {test} is listed twice")
        listed[path, test] = search, expects
    require({path for path, _ in listed} <= set(paths), "a test's file has no row")

    found = contents(paths)
    generated = [row[2:] for row in tests if row[3].startswith("$")]
    note = macro_note(runner or found[RUNNER].decode())
    require(generated == [(RUNNER, "$test", note)], f"$test needs one row, with the note: {note}")
    for group, search, expects, kind, count, digest, path, note in suites:
        require(group in GROUPS and kind in ("all", "named", "no") and note,
                f"unknown word in {path}'s row")
        words(search, SEARCHES, path)
        words(expects, EXPECTS, path)
        require(sha256(found[path]).hexdigest() == digest, f"other digest: {path}")
        rows = [test for file, test in listed if file == path]
        require(int(count) == len(rows), f"{path} has {len(rows)} listed tests, not {count}")
        require(bool(rows) == (kind != "no"), f"{path} is marked {kind} with {len(rows)} tests")
        if not rows:
            continue
        real = rust_tests(path, found[path].decode())
        for test in rows:
            require(test in real, f"no test {test} in {path}")
        if kind == "all":
            left = [test for test in real if test not in rows]
            require(not left, f"other-tests.tsv leaves out {left} of {path}")
        sorts = [listed[path, test] for test in rows]
        both = (union([sort[0] for sort in sorts], SEARCHES),
                union([sort[1] for sort in sorts], EXPECTS))
        require((search, expects) == both, f"{path} is {(search, expects)}, its tests are {both}")
    return suites, listed


def check_others(suites_text, tests_text, runner=None):
    """The summary lines of other-suites.tsv and other-tests.tsv."""
    suites, listed = check_agreement(suites_text, tests_text, runner)
    check_required({row[6]: row[1:4] for row in suites}, listed, tracked())
    groups = Counter(row[0] for row in suites)
    kinds = Counter(word for sort in listed.values() for word in sort[0].split(","))
    return (
        f"other-suites.tsv: {len(suites)} files: "
        + ", ".join(f"{name} {count}" for name, count in sorted(groups.items())),
        f"other-tests.tsv: {len(listed)} test declarations of "
        f"{len({path for path, _ in listed})} files: "
        + ", ".join(f"{name} {kinds[name]}" for name in SEARCHES),
    )


CHECKS = {
    "sessions.tsv": check_sessions,
    "handshake.uci": lambda text: check_successor("handshake.uci", text),
    "option-line-after-value.uci":
        lambda text: check_successor("option-line-after-value.uci", text),
    "other-suites.tsv": lambda text: check_others(text, staged("other-tests.tsv"))[0],
    "other-tests.tsv": lambda text: check_others(staged("other-suites.tsv"), text)[1],
}


def staged(name):
    """The text of a staged file, or of the session runner at BASE."""
    if name == RUNNER:
        return contents([RUNNER])[RUNNER].decode()
    return (HERE / name).read_bytes().decode()


def others(copies):
    """What check_others takes, with the given texts in place of their own."""
    names = "other-suites.tsv", "other-tests.tsv", RUNNER
    return [copies.get(name) or staged(name) for name in names]


def replaced(text, old, new):
    require(text.count(old) >= 1, f"the broken copy needs {old!r}")
    return text.replace(old, new, 1)


def judge(copies):
    """Checks staged files with the given texts in place of their own."""
    if set(copies) & {"other-suites.tsv", "other-tests.tsv", RUNNER}:
        check_others(*others(copies))
    else:
        for name, text in copies.items():
            CHECKS[name](text)


def broken_copies():
    """(name, {file: broken text}, words the refusal must hold)."""
    text = staged("sessions.tsv")
    rows = text.split("\n")
    first = next(i for i, row in enumerate(rows) if row.startswith("exact\t"))
    path = rows[first].split("\t")[-1]
    name = "sessions.tsv"
    yield "a session left out", {name: "\n".join(rows[:first] + rows[first + 1:])}, \
        f"lists {path} 0 times"
    yield "a session listed twice", {name: "\n".join(rows[:first + 1] + rows[first:])}, \
        f"lists {path} 2 times"
    yield "another class", {name: replaced(text, "\nexact\t", "\ndefault\t")}, "has ('default'"
    digest = rows[first].split("\t")[-2]
    yield "another digest", {name: replaced(text, digest, digest[::-1])}, "has ('exact'"
    yield "a path BASE does not track", {name: text + rows[first] + "x\n"}, \
        "which BASE does not track"
    yield "the historical handshake counted as live", \
        {name: replaced(text, "historical\toutside-sessions", "option-list\toption-list")}, \
        "has ('option-list'"
    for name in SUCCESSORS:
        text = staged(name)
        original = sha256(contents([SUCCESSORS[name]])[SUCCESSORS[name]]).hexdigest()
        for case, copy in (
            ("no added line", replaced(text, OPTION + "\n", "")),
            ("the line before SyzygyProbeLimit",
             replaced(text, f"{AFTER}\n{OPTION}", f"{OPTION}\n{AFTER}")),
            ("the line added twice", replaced(text, OPTION, f"{OPTION}\n{OPTION}")),
            ("default false", replaced(text, OPTION, OPTION[:-4] + "false")),
            ("another record changed", replaced(text, "min 1 max 255", "min 1 max 256")),
            ("a record added at the end", text + "> isready\n"),
            ("the leading blank line lost", replaced(text, "\n\n", "\n")),
            ("a second leading blank line", replaced(text, "\n\n", "\n\n\n")),
            ("the last newline lost", text[:-1]),
        ):
            yield f"{name}, {case}", {name: copy}, "plus the option line"
        yield f"{name}, another original digest", \
            {name: replaced(text, original, original[::-1])}, "does not name"
    yield from broken_suites()


# The thirteen tests that a D200 control selects by module, that none names and
# that no D200 commit adds.
ASPIRATION = {
    "aspiration_windows.rs": (
        "every_finished_depth_matches_plain_minimax_and_replays_every_place",
        "rust_plain_minimax_reproduces_every_staged_root_move_score",
        "an_interruption_on_the_retained_search_keeps_only_the_finished_depth",
        "the_d181_refusal_follows_the_mating_root_move",
        "replayed_plays_apply_the_horizon_rule_after_the_root",
    ),
    "aspiration_windows/candidate_registration.rs": (
        "every_named_interruption_discards_the_unfinished_depth",
        "failed_attempts_really_return_both_mate_signs_and_probe_the_tables",
        "worked_starts_and_equalities_follow_the_staged_rule",
    ),
    "aspiration_windows/data.rs": (
        "every_staged_aspiration_root_record_is_present",
        "every_staged_aspiration_run_record_is_present",
    ),
    "aspiration_windows/supplemental.rs": (
        "a_fresh_go_does_not_start_from_the_previous_gos_depth_four_entry",
    ),
    "aspiration_windows/variations.rs": (
        "every_staged_complete_variation_selects_its_own_attempt_branch",
    ),
    "aspiration_windows/worked.rs": (
        "the_candidate_rejects_the_retained_placeholder_for_either_start",
    ),
}


def without(path, test=None):
    """Both tables without a file, or without one test. The file's row is then
    derived again from the tests left, so that both tables still agree. With
    none left it is marked no, and keeps its sort as the file's own."""
    suites, tests = staged("other-suites.tsv"), staged("other-tests.tsv")
    row = next(line for line in suites.split("\n") if f"\t{path}\t" in line)
    if test is None:
        left = "\n".join(line for line in tests.split("\n") if f"\t{path}\t" not in line)
        copies = {"other-suites.tsv": suites.replace(row + "\n", ""), "other-tests.tsv": left}
        return {name: text for name, text in copies.items() if text != tests}
    gone = next(line for line in tests.split("\n") if f"\t{path}\t{test}\t" in line)
    cells = row.split("\t")
    tests = tests.replace(gone + "\n", "")
    left = [line.split("\t") for line in tests.split("\n") if f"\t{path}\t" in line]
    cells[3:5] = "named" if left else "no", str(len(left))
    if left:
        cells[1:3] = (union([test[0] for test in left], SEARCHES),
                      union([test[1] for test in left], EXPECTS))
    return {"other-suites.tsv": suites.replace(row, "\t".join(cells)), "other-tests.tsv": tests}


def played_plainly(handler, name):
    """The session runner with a session moved from its handler to plain
    playback, which keeps every path and loses the comparison."""
    source = staged(RUNNER)
    block = re.search(rf"        {handler} \{{\n(.*{re.escape(name)}.*\n)        \}}\n", source)
    plain = "        play_transcript {\n"
    copy = replaced(source.replace(block[0], ""), plain, plain + block[1])
    require(sorted(registered(copy)) == sorted(registered(source)), "the copy lost a session")
    return copy


def without_comparison(handler):
    """The session runner without the comparison that a handler asserts."""
    source = staged(RUNNER)
    at = source.index(f"\n    fn {handler}(")
    return source[:at] + COMPARES.sub("assert!(true", source[at:], count=1)


def broken_suites():
    suites, tests = staged("other-suites.tsv"), staged("other-tests.tsv")

    def suite(old, new):
        return {"other-suites.tsv": replaced(suites, old, new)}

    def test(old, new):
        return {"other-tests.tsv": replaced(tests, old, new)}

    bench = "bench_counts_match_go_depth_five"
    cell = f"\t{bench}\t"
    row = next(line for line in tests.split("\n") if cell in line)
    for case, name in (
        ("a regular expression for a test's name", "bench_counts_match_go_depth_.*"),
        ("a test that does not exist", "bench_counts_match_go_depth_six"),
        ("part of a test's name", "bench_counts"),
    ):
        yield case, test(cell, f"\t{name}\t"), f"no test {name} in {RUNNER}"
    yield "a test listed twice", test(row, f"{row}\n{row}"), f"{bench} is listed twice"
    other = "nothing_after_quit_is_read"
    yield "a test in place of another", test(cell, f"\t{other}\t"), f"{other} is listed twice"
    yield "a test left out", test(row + "\n", ""), f"{RUNNER} has 86 listed tests, not 87"
    fewer = suite("\tall\t87\t", "\tall\t86\t")
    yield "a test left out and the count with it", {**test(row + "\n", ""), **fewer}, \
        f"leaves out ['{bench}']"
    yield "a test left out and its file marked named", without(RUNNER, bench), \
        f"does not list every test of {RUNNER}"
    old, new = (f"binary\t{search}\trelation\tall\t2\t" for search in ("default", "none"))
    yield "a file's sort that its tests do not give", suite(old, new), "its tests are"
    yield "an unknown sort", test("scripted\tnone\t", "script\tnone\t"), "unknown words script"
    digest = sha256(contents([RUNNER])[RUNNER]).hexdigest()
    yield "another file digest", suite(digest, digest[::-1]), f"other digest: {RUNNER}"
    yield "$test counted as one Cargo test for each session", \
        test("generates 178 Cargo tests", "generates 186 Cargo tests"), "$test needs one row"
    row = next(line for line in suites.split("\n") if f"\t{RUNNER}\t" in line)
    yield "a file listed twice", suite(row, f"{row}\n{row}"), f"{RUNNER} is listed twice"

    yield "$test without the two sessions compared alone", \
        test(tests[tests.index("compare_best_moves the "):tests.index("and 8 the sessions")], ""), \
        "$test needs one row"
    for handler, name in COMPARED_ALONE:
        yield f"{name} played plainly", {RUNNER: played_plainly(handler, name)}, \
            f"{name} is not compared by {handler}"
        yield f"{handler} without its comparison", {RUNNER: without_comparison(handler)}, \
            f"{name} is not compared by {handler}"


def isolated_copies():
    """Broken copies in which both tables still agree, so that only a rule of
    check_required can object. The self-test shows both halves of that."""
    suites, tests = staged("other-suites.tsv"), staged("other-tests.tsv")

    def suite(old, new):
        return {"other-suites.tsv": replaced(suites, old, new)}

    def test(old, new):
        return {"other-tests.tsv": replaced(tests, old, new)}

    for path, name in REVIEWED:
        yield f"without {name}", without(path, name), f"a reviewed test is missing: {name}"
    flush = f"\t{UCI}tests/session.rs\treports_a_flush_failure_on_each_protocol_response\t"
    yield "the flush test sorted with the handshake", \
        test("default\tliteral,list" + flush, "none\tlist" + flush), "not ('default', 'literal,list')"
    tie = f"\t{DEEPENING}tests/search.rs\tfirst_variation_matches_setting_one_when_root_moves_tie\t"
    yield "the tie test sorted by its relation alone", \
        test("literal,relation" + tie, "relation" + tie), "not ('default', 'literal,relation')"
    for path, old in (
        ("strength/tools/outside_match.py", "relation"),
        ("strength/tools/check-clock-match", "none"),
        ("strength/tools/check-ponder-match", "none"),
        ("strength/tools/run-ponder-match", "none"),
    ):
        row = next(line for line in suites.split("\n") if f"\t{path}\t" in line)
        cells = row.split("\t")
        cells[2] = old
        yield f"{path} without its own judgements", suite(row, "\t".join(cells)), \
            f"{path} is ('default', '{old}'), not"
    # The tests that only the module filter of a D200 control finds.
    for name, test_names in ASPIRATION.items():
        path = SEARCH + name
        for one in test_names:
            yield f"without {one}", without(path, one if len(test_names) > 1 else None), \
                f"selects {one} of {path} by aspiration_windows::, not listed"
    for path in (
        "crates/uci/tests/threaded_session/clocks.rs",
        "crates/uci/tests/threaded_session/movetime.rs",
        "crates/uci/tests/threaded_session/pondering_model.rs",
        "crates/uci/tests/threaded_session/pondering_schedules.rs",
        "crates/search/src/tests/halfmove_clock/repetition.rs",
    ):
        yield f"without {path}", without(path), f"does not list every test of {path}"
    path = "crates/search/src/tests/transposition_table.rs"
    yield f"without {path}", without(path), "controls.py names "
    path = "verification/expectations/syzygy/search/self-play.py"
    yield f"without {path}", without(path), f"leaves out {path}, which starts a process"
    path = "strength/tools/puzzles"
    yield f"without {path}", without(path), f"leaves out ['{path}']"


def refuse(case, copies, wanted):
    """The check must refuse a broken copy, in the wanted words."""
    for name, text in copies.items():
        require(text != staged(name), f"{case}: the copy of {name} is not broken")
    try:
        judge(copies)
    except Wrong as refusal:
        require(wanted in str(refusal), f"{case}: another refusal: {refusal}")
    else:
        raise Wrong(f"{case}: the check passed")


def self_test():
    """How many broken copies the check refuses, and how many of them only
    check_required can refuse."""
    broken, isolated = list(broken_copies()), list(isolated_copies())
    for case, copies, _ in isolated:
        try:
            check_agreement(*others(copies))
        except Wrong as error:
            raise Wrong(f"{case}: refused without check_required: {error}") from error
    for copy in broken + isolated:
        refuse(*copy)
    return len(broken) + len(isolated), len(isolated)


def main():
    if sys.argv[1:] == ["sessions"]:
        sys.stdout.write(sessions_file())
    elif sys.argv[1:] == ["check"]:
        for name, check in CHECKS.items():
            print(check(staged(name)))
    elif sys.argv[1:] == ["self-test"]:
        for name, check in CHECKS.items():
            check(staged(name))
        count, isolated = self_test()
        print(f"{count} broken copies refused; {isolated} of them pass every check but the "
              "rules for what must be listed")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    try:
        main()
    except Wrong as error:
        sys.exit(f"derive.py: {error}")

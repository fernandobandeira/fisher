"""Sorts the tracked UCI sessions for the SelectiveSearch option and checks
the files staged beside this script.

Written for fisher-d4k.2.1 on 2026-12-23 by an author who writes no
verifier, test or production code for fisher-d4k.2 (fisher-r6y D192). It
needs git and Python 3.9 or newer and nothing else. It never starts fisher.
Every input is read from the commit BASE through git, so later changes to
the working files do not change the result. No check or test runs it.

    python3 -I derive.py sessions    # print sessions.tsv
    python3 -I derive.py check       # check every staged file against BASE
    python3 -I derive.py self-test   # broken copies must fail the check

The rule is in README.md, under "How a session is sorted".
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
SUITES_COLUMNS = "group\tsearch\texpects\ttests\tentries\tsha256\tpath\tnote"
GROUPS = {"d200", "binary", "option-list", "uci-library", "game", "tool", "reader", "other"}
SEARCHES = {"default", "direct", "none"}

# Code that can start fisher, enter its session or its game, or read a
# session file. Each match must have a row in other-suites.tsv.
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


def registered(source):
    """The sessions register_transcripts! names, once for each time."""
    block = source.split("    register_transcripts! {\n", 1)[1].split("\n    }\n", 1)[0]
    names = []
    for line in block.split("\n"):
        if "=>" in line:
            names += re.findall(r'"([^"]+)"', line.split("=>", 1)[1])
    return names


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
    """The lines outside comments, blank lines included, from the first record on."""
    lines = [line for line in text.split("\n") if not line.startswith("#")]
    while lines and not lines[0]:
        lines.pop(0)
    return lines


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


def check_suites(text):
    rows = table(text, SUITES_COLUMNS, "other-suites.tsv")
    names = tracked()
    paths = list(dict.fromkeys(row[6] for row in rows))
    require(set(paths) <= set(names), f"not tracked at BASE: {set(paths) - set(names)}")
    candidates = [
        path for path in names
        if path.startswith(DRIVER_ROOTS) and not path.endswith(DRIVER_SUFFIXES)
    ]
    found = contents(list(dict.fromkeys(paths + candidates)))
    seen = set()
    for group, search, _, tests, entries, digest, path, note in rows:
        require(group in GROUPS and search in SEARCHES and note, f"unknown word in {path}'s row")
        require(sha256(found[path]).hexdigest() == digest, f"other digest: {path}")
        source = found[path].decode()
        if entries == "*":
            count = source.count("#[test]") if path.endswith(".rs") else 0
            require(int(tests) == count, f"{path} has {count} tests, not {tests}")
            listed = ["*"]
        else:
            listed = entries.split(",")
            require(int(tests) == len(listed), f"{path}: {len(listed)} entries, not {tests}")
            for entry in listed:
                attributes = r"#\[test\]\n(?:[ ]*(?:#\[|///?).*\n)*[ ]*fn "
                require(re.search(attributes + entry + r"\(", source), f"no test {entry} in {path}")
        for entry in listed:
            require((path, entry) not in seen, f"{path} {entry} is listed twice")
            seen.add((path, entry))
    missing = [path for path in candidates if DRIVER.search(found[path]) and path not in paths]
    require(not missing, f"other-suites.tsv leaves out {missing}")
    groups = Counter(row[0] for row in rows)
    return f"other-suites.tsv: {len(rows)} rows, {len(paths)} files: " + ", ".join(
        f"{name} {count}" for name, count in sorted(groups.items())
    )


CHECKS = {
    "sessions.tsv": check_sessions,
    "handshake.uci": lambda text: check_successor("handshake.uci", text),
    "option-line-after-value.uci":
        lambda text: check_successor("option-line-after-value.uci", text),
    "other-suites.tsv": check_suites,
}


def staged(name):
    return (HERE / name).read_bytes().decode()


def replaced(text, old, new):
    require(text.count(old) >= 1, f"the broken copy needs {old!r}")
    return text.replace(old, new, 1)


def broken_copies():
    """(name, file, broken text, words the refusal must hold)."""
    text = staged("sessions.tsv")
    rows = text.split("\n")
    first = next(i for i, row in enumerate(rows) if row.startswith("exact\t"))
    path = rows[first].split("\t")[-1]
    yield "a session left out", "sessions.tsv", "\n".join(rows[:first] + rows[first + 1:]), \
        f"lists {path} 0 times"
    yield "a session listed twice", "sessions.tsv", "\n".join(rows[:first] + rows[first:first + 1] + rows[first:]), \
        f"lists {path} 2 times"
    yield "another class", "sessions.tsv", replaced(text, "\nexact\t", "\ndefault\t"), "has ('default'"
    digest = rows[first].split("\t")[-2]
    yield "another digest", "sessions.tsv", replaced(text, digest, digest[::-1]), "has ('exact'"
    yield "a path BASE does not track", "sessions.tsv", text + rows[first] + "x\n", \
        "which BASE does not track"
    yield "the historical handshake counted as live", "sessions.tsv", \
        replaced(text, "historical\toutside-sessions", "option-list\toption-list"), "has ('option-list'"
    for name in SUCCESSORS:
        text = staged(name)
        refusal = "plus the option line"
        yield "no added line", name, replaced(text, OPTION + "\n", ""), refusal
        yield "the line before SyzygyProbeLimit", name, \
            replaced(text, f"{AFTER}\n{OPTION}", f"{OPTION}\n{AFTER}"), refusal
        yield "the line added twice", name, replaced(text, OPTION, f"{OPTION}\n{OPTION}"), refusal
        yield "default false", name, replaced(text, OPTION, OPTION[:-4] + "false"), refusal
        yield "another record changed", name, replaced(text, "min 1 max 255", "min 1 max 256"), refusal
        yield "a record added at the end", name, text + "> isready\n", refusal
        original = sha256(contents([SUCCESSORS[name]])[SUCCESSORS[name]]).hexdigest()
        yield "another original digest", name, replaced(text, original, original[::-1]), "does not name"
    text = staged("other-suites.tsv")
    rows = text.split("\n")
    first = next(i for i, row in enumerate(rows) if "\tcrates/fisher/tests/bench.rs\t" in row)
    yield "a driver left out", "other-suites.tsv", "\n".join(rows[:first] + rows[first + 1:]), "leaves out"
    yield "a suite listed twice", "other-suites.tsv", "\n".join(rows[:first] + rows[first:first + 1] + rows[first:]), \
        "is listed twice"
    yield "a test that does not exist", "other-suites.tsv", \
        replaced(text, "bench_counts_match_go_depth_five", "bench_counts_match_go_depth_six"), "no test"


def main():
    if sys.argv[1:] == ["sessions"]:
        sys.stdout.write(sessions_file())
    elif sys.argv[1:] == ["check"]:
        for name, check in CHECKS.items():
            print(check(staged(name)))
    elif sys.argv[1:] == ["self-test"]:
        for name, check in CHECKS.items():
            check(staged(name))
        count = 0
        for case, name, text, words in broken_copies():
            require(text != staged(name), f"{name}, {case}: the copy is not broken")
            try:
                CHECKS[name](text)
            except Wrong as refusal:
                require(words in str(refusal), f"{name}, {case}: another refusal: {refusal}")
                count += 1
            else:
                raise Wrong(f"{name}, {case}: the check passed")
        print(f"{count} broken copies refused")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    try:
        main()
    except Wrong as error:
        sys.exit(f"derive.py: {error}")

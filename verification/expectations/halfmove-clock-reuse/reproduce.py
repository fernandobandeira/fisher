"""Plays every case of cases.tsv in five forms against a fisher binary and
compares the root search with the staged values. Reproduction only: it is
registered with no check, and its output is never an expected value.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv.

    python3 -I reproduce.py run <revision> <fisher binary>   # one block of reproduction.txt
    python3 -I reproduce.py summarize <file>                 # recount and check a record
    python3 -I reproduce.py self-test                         # the checks reject bad input

Forms, each a fresh process with the default Hash, waiting for bestmove after
every go:

- retained:   ucinewgame, seed position and go, root position and go
- retained-N: as retained, with MultiPV set to N, the number of listed moves
- cleared:    as retained, with ucinewgame between the two searches
- fresh:      ucinewgame, root position and go only
- fresh-N:    as fresh, with MultiPV set to N

A case with tables sets SyzygyPath to verification/fixtures/syzygy before the
first ucinewgame.

The root search is judged strictly (judge below), on two kinds of line
only. A searched info line is an info line that carries score or pv; every
other info line (a currmove line, say, or info string) is ignored and is
never a finished depth. Every searched info line must parse: known fields
only, none repeated, each number in plain decimal (an optional minus sign
and ASCII digits), a score of cp or mate, and a non-empty variation of
moves. This is no general UCI validator. The deepest depth among them must
be the requested depth 2, and that depth must report
exactly the ranks 1 to K, each once, where K is 1 at MultiPV 1 and N at
MultiPV N, each with an exact score: a lowerbound or upperbound there is a
difference. Each rank must name the staged root move with its staged score,
in the staged order. The transcript must end in exactly one bestmove line,
"bestmove <move>" with at most "ponder <move>" after it, and its move must be
the staged best move. Anything
missing, repeated, malformed or extra is "DIFFERS" with the reason. The seed
search is not judged. The tbhits count is fisher's own output and is
recorded, never compared.

Each row of a record holds the case, the form, the bestmove ("bestmove
<move>" without any ponder move, "malformed" for a bestmove line that does
not parse, or "-" for none), the observation (the deepest depth and, in
fisher's order, each well-formed searched line at that depth as rank, move,
score, any bound and tbhits, and each searched line at any depth that does
not parse or lacks depth, multipv, score or pv as "malformed") and the
verdict. summarize reads those two columns
strictly (a header of exactly "depth <n>" or "depth -", no empty item, a
canonical bestmove), rebuilds a transcript from them, judges it again with
the same judge, and rejects any row whose verdict label disagrees. Its limits:
the reason text after DIFFERS is not checked, only the label; the lines below
the deepest depth are not recorded, so the recount cannot see them; a row
whose DIFFERS rests on something the columns do not hold would be rejected
as inconsistent (none in reproduction.txt does); and play stops reading at
the first bestmove line, so a second one is checked by judge on transcripts
alone and can never reach a record.
"""

import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DEPTH = 2
MOVE = re.compile(r"[a-h][1-8][a-h][1-8][qrbn]?")
INTEGER_FIELDS = {"depth", "seldepth", "time", "nodes", "multipv", "hashfull", "nps", "tbhits", "sbhits",
                  "cpuload", "currmovenumber"}
NEEDED = ("depth", "multipv", "score", "pv")

# The revisions of reproduction.txt and the runs that differed at each: the
# retained form at MultiPV 1 of these cases and their mirrors. A block for any
# other revision (a fixed binary, say) is checked for structure and for its
# labels only, never held to these differences.
DIFFERED = sorted((f"{name}{suffix}", "retained") for name in ("w1-97", "w2-98", "w3-97", "w3-98", "w4-tables")
                  for suffix in ("", "-mirrored"))
ARCHIVED = {
    "2f507150316536277c01e3fe6514d5bb8dd2738b": DIFFERED,
    "783650bb2eadcc04ae3305e6cbe5c266b3c80fd1": DIFFERED,
}


def cases():
    lines = [l for l in (HERE / "cases.tsv").read_text().splitlines() if not l.startswith("#")]
    head = lines[0].split("\t")
    return [dict(zip(head, line.split("\t"))) for line in lines[1:]]


def staged(case):
    return [tuple(x.split(" ", 1)) for x in case["depth2_reported_order"].split(", ")]


def number(text):
    """A decimal integer as fisher writes one (an optional minus sign and
    ASCII digits), or ValueError. Python's int alone also takes '0_0', '+1'
    and other digits."""
    if not re.fullmatch(r"-?[0-9]+", text):
        raise ValueError(text)
    return int(text)


def is_variation(line):
    w = line.split()
    return bool(w) and w[0] == "info" and w[1:2] != ["string"] and ("pv" in w or "score" in w)


def parse_info(line):
    """(fields, None) for a well-formed info line, or (None, reason)."""
    w = line.split()
    if not w or w[0] != "info":
        return None, "not an info line"
    fields = {}
    i = 1
    while i < len(w):
        key = w[i]
        if key in fields:
            return None, f"field {key} repeated"
        if key == "string":
            break
        if key == "pv":
            moves = w[i + 1:]
            if not moves:
                return None, "empty pv"
            if not all(MOVE.fullmatch(m) for m in moves):
                return None, "malformed pv"
            fields["pv"] = moves
            break
        try:
            if key == "score":
                kind, value = w[i + 1], number(w[i + 2])
                if kind not in ("cp", "mate"):
                    return None, f"score kind {kind}"
                i += 3
                bound = None
                if i < len(w) and w[i] in ("lowerbound", "upperbound"):
                    bound = w[i]
                    i += 1
                fields["score"] = (kind, value, bound)
                continue
            if key == "wdl":
                fields["wdl"] = tuple(number(x) for x in w[i + 1:i + 4])
                if len(fields["wdl"]) != 3:
                    return None, "malformed wdl"
                i += 4
                continue
            if key == "currmove":
                if not MOVE.fullmatch(w[i + 1]):
                    return None, "malformed currmove"
                fields[key] = w[i + 1]
                i += 2
                continue
            if key in INTEGER_FIELDS:
                fields[key] = number(w[i + 1])
                i += 2
                continue
        except (ValueError, IndexError):
            return None, f"malformed {key}"
        return None, f"unknown field {key}"
    return fields, None


def best_of(line):
    """The move of a well-formed bestmove line ("bestmove <move>", optionally
    "ponder <move>" after it, nothing else), or None."""
    w = line.split()
    if len(w) in (2, 4) and w[0] == "bestmove" and MOVE.fullmatch(w[1]) \
            and (len(w) == 2 or (w[2] == "ponder" and MOVE.fullmatch(w[3]))):
        return w[1]
    return None


def judge(lines, case, ranks):
    """None if the root search's transcript `lines` (everything after its go,
    up to and including bestmove) meets the staged values with `ranks`
    variations; otherwise the reason it does not."""
    if not lines or not lines[-1].startswith("bestmove "):
        return "no bestmove line"
    if sum(l.startswith("bestmove") for l in lines) != 1:
        return "more than one bestmove line"
    if best_of(lines[-1]) is None:
        return f"malformed bestmove line: {lines[-1]}"
    searched = []
    for line in lines[:-1]:
        if not is_variation(line):
            continue
        fields, error = parse_info(line)
        if error:
            return f"malformed info line ({error}): {line}"
        missing = [k for k in NEEDED if k not in fields]
        if missing:
            return f"info line without {', '.join(missing)}: {line}"
        searched.append(fields)
    if not searched:
        return "no searched info line"
    deepest = max(f["depth"] for f in searched)
    if deepest != DEPTH:
        return f"deepest finished depth {deepest}, requested {DEPTH}"
    final = [f for f in searched if f["depth"] == DEPTH]
    bounded = [f"rank {f['multipv']} {f['score'][2]}" for f in final if f["score"][2]]
    if bounded:
        return f"a bound, not an exact score, at depth {DEPTH}: {', '.join(bounded)}"
    counts = Counter(f["multipv"] for f in final)
    repeated = sorted(r for r, c in counts.items() if c > 1)
    if repeated:
        return f"rank repeated at depth {DEPTH}: {repeated}"
    if sorted(counts) != list(range(1, ranks + 1)):
        return f"ranks {sorted(counts)} at depth {DEPTH}, expected 1 to {ranks}"
    reported = [(f["pv"][0], f"{f['score'][0]} {f['score'][1]}") for f in sorted(final, key=lambda f: f["multipv"])]
    if reported != staged(case)[:ranks]:
        return f"reported {reported}, staged {staged(case)[:ranks]}"
    if best_of(lines[-1]) != case["bestmove"]:
        return f"bestmove {best_of(lines[-1])}, staged {case['bestmove']}"
    return None


def forms(case):
    n = len(case["root_go"].split()) - 4
    setup = []
    if case["syzygy"] != "-":
        setup.append(f"setoption name SyzygyPath value {case['syzygy']}")
    seed = [f"position fen {case['seed_fen']}", case["seed_go"]]
    root = [f"position fen {case['root_fen']}", case["root_go"]]
    multi = [f"setoption name MultiPV value {n}"]
    return {
        "retained": (setup + ["ucinewgame"] + seed + root, 1),
        f"retained-{n}": (setup + multi + ["ucinewgame"] + seed + root, n),
        "cleared": (setup + ["ucinewgame"] + seed + ["ucinewgame"] + root, 1),
        "fresh": (setup + ["ucinewgame"] + root, 1),
        f"fresh-{n}": (setup + multi + ["ucinewgame"] + root, n),
    }


def play(binary, commands):
    """The lines fisher wrote after the last go, through its bestmove."""
    proc = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, cwd=ROOT)

    def send(text):
        proc.stdin.write(text + "\n")
        proc.stdin.flush()

    def until(prefix):
        lines = []
        while True:
            line = proc.stdout.readline()
            if not line:
                raise SystemExit("fisher closed its output")
            lines.append(line.rstrip("\n"))
            if lines[-1].startswith(prefix):
                return lines

    send("uci")
    until("uciok")
    last = None
    for command in commands:
        send(command)
        if command.startswith("go"):
            last = until("bestmove")
        elif command.startswith(("setoption", "ucinewgame")):
            send("isready")
            until("readyok")
    send("quit")
    proc.wait(timeout=30)
    return last


def recorded_best(lines):
    """The bestmove column: "bestmove <move>" for a well-formed bestmove line
    (its ponder move dropped), "malformed" for any other bestmove line, or -
    when the transcript does not end in one."""
    if not lines or not lines[-1].startswith("bestmove"):
        return "-"
    move = best_of(lines[-1])
    return f"bestmove {move}" if move else "malformed"


def observed(lines):
    """The observation column, total over any input: never raises. Every
    searched info line that does not parse, and every well-formed one at the
    deepest depth, in fisher's order."""
    read = []
    for line in lines or []:
        if not is_variation(line):
            continue
        fields, error = parse_info(line)
        read.append(None if error or any(k not in fields for k in NEEDED) else fields)
    deepest = max((f["depth"] for f in read if f), default=None)
    items = []
    for f in read:
        if f is None:
            items.append("malformed")
        elif f["depth"] == deepest:
            kind, value, bound = f["score"]
            text = f"{f['multipv']} {f['pv'][0]} {kind} {value}" + (f" {bound}" if bound else "")
            if "tbhits" in f:
                text += f" tbhits {f['tbhits']}"
            items.append(text)
    return f"depth {deepest if deepest is not None else '-'}: {', '.join(items)}"


def rebuilt(best, observation):
    """A transcript with the content of a row's bestmove and observation
    columns, for judge. Raises ValueError on a column it cannot read."""
    head, _, body = observation.partition(": ")
    if not _ or not re.fullmatch(r"depth (-|[1-9][0-9]*)", head):
        raise ValueError(f"observation header {head!r}")
    depth = head.split()[1]
    items = body.split(", ") if body else []
    if any(not item.strip() or item != item.strip() for item in items):
        raise ValueError(f"an empty or padded item in {observation!r}")
    if depth != "-" and not items:
        raise ValueError(f"no item after a depth in {observation!r}")
    lines = []
    for item in items:
        w = item.split()
        if w == ["malformed"]:
            lines.append(f"info depth {depth} score")  # does not parse
            continue
        if len(w) < 4 or depth == "-":
            raise ValueError(f"item {item!r}")
        rank, move, kind, value, rest = w[0], w[1], w[2], w[3], w[4:]
        bound = rest.pop(0) if rest[:1] in (["lowerbound"], ["upperbound"]) else ""
        hits = ""
        if rest[:1] == ["tbhits"] and len(rest) == 2:
            hits, rest = f" tbhits {rest[1]}", []
        if rest:
            raise ValueError(f"item {item!r}")
        lines.append(f"info depth {depth} multipv {rank} score {kind} {value}{' ' + bound if bound else ''}"
                     f"{hits} pv {move}")
    if best == "malformed":
        lines.append("bestmove")  # does not parse
    elif best != "-":
        if not re.fullmatch(r"bestmove [a-h][1-8][a-h][1-8][qrbn]?", best):
            raise ValueError(f"bestmove column {best!r}")
        lines.append(best)
    return lines


def verdict_of(reason):
    return "agrees" if reason is None else f"DIFFERS: {reason}"


def run(revision, binary):
    print(f"revision {revision}")
    total = differ = 0
    for case in cases():
        for form, (commands, ranks) in forms(case).items():
            lines = play(binary, commands)
            reason = judge(lines, case, ranks)
            total += 1
            differ += reason is not None
            print(f"{case['name']}\t{form}\t{recorded_best(lines)}\t{observed(lines)}\t{verdict_of(reason)}")
    print(f"summary {revision}: {differ} of {total} runs differ")


def summarize(path):
    """Checks a record and prints its counts. Fails unless:

    - every row sits in a block opened by `revision <sha>` and closed by that
      revision's one summary line; no revision has two blocks;
    - each block holds every case of cases.tsv in each of its five forms
      exactly once, and nothing else;
    - each row's label is the verdict judge gives the transcript rebuilt from
      its bestmove and observation;
    - each summary line states the block's own counts;
    - a block for an archived revision differs on exactly the runs ARCHIVED
      names. Other revisions are held to nothing about which runs differ."""
    expected = Counter()
    by_name = {c["name"]: c for c in cases()}
    for case in by_name.values():
        for form, (_, ranks) in forms(case).items():
            expected[(case["name"], form)] += 1
    blocks, order, current = {}, [], None
    for number, line in enumerate(Path(path).read_text().splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        if line.startswith("revision "):
            if current is not None:
                raise SystemExit(f"line {number}: revision {current} has no summary line")
            current = line.split()[1]
            if current in blocks:
                raise SystemExit(f"line {number}: a second block for {current}")
            blocks[current] = {"rows": [], "summary": None}
            order.append(current)
        elif line.startswith("summary "):
            w = line.split()
            if current is None or w[1] != f"{current}:":
                raise SystemExit(f"line {number}: a summary outside its own block: {line}")
            if len(w) != 7 or w[3] != "of" or w[5:] != ["runs", "differ"] \
                    or not (re.fullmatch(r"[0-9]+", w[2]) and re.fullmatch(r"[0-9]+", w[4])):
                raise SystemExit(f"line {number}: malformed summary: {line}")
            blocks[current]["summary"] = (int(w[2]), int(w[4]))
            current = None
        else:
            if current is None:
                raise SystemExit(f"line {number}: a row outside any block")
            columns = line.split("\t")
            if len(columns) != 5:
                raise SystemExit(f"line {number}: {len(columns)} columns, expected 5")
            name, form, best, observation, verdict = columns
            if name not in by_name:
                raise SystemExit(f"line {number}: unknown case {name}")
            case = by_name[name]
            if form not in forms(case):
                raise SystemExit(f"line {number}: unknown form {form} for {name}")
            try:
                again = judge(rebuilt(best, observation), case, forms(case)[form][1])
            except ValueError as e:
                raise SystemExit(f"line {number}: unreadable row: {e}")
            if verdict.startswith("DIFFERS: ") and verdict != "DIFFERS: ":
                label = "DIFFERS"
            elif verdict == "agrees":
                label = "agrees"
            else:
                raise SystemExit(f"line {number}: unknown verdict {verdict!r}")
            if label != ("agrees" if again is None else "DIFFERS"):
                raise SystemExit(f"line {number}: labelled {label}, but the recorded columns give "
                                 f"{verdict_of(again)}")
            blocks[current]["rows"].append((name, form, label == "DIFFERS"))
    if current is not None:
        raise SystemExit(f"revision {current} has no summary line")
    if not blocks:
        raise SystemExit("no block")
    for revision in order:
        rows = blocks[revision]["rows"]
        got = Counter((n, f) for n, f, _ in rows)
        if got != expected:
            extra = sorted((got - expected).elements())
            short = sorted((expected - got).elements())
            raise SystemExit(f"{revision}: runs not exactly once each; extra {extra}, missing {short}")
        differ = sorted((n, f) for n, f, d in rows if d)
        if blocks[revision]["summary"] != (len(differ), len(rows)):
            raise SystemExit(f"{revision}: summary {blocks[revision]['summary']} but rows give "
                             f"{(len(differ), len(rows))}")
        if revision in ARCHIVED and differ != ARCHIVED[revision]:
            raise SystemExit(f"{revision}: differs on {differ}, archived as {ARCHIVED[revision]}")
        print(f"{revision}: {len(differ)} of {len(rows)} runs differ"
              + (f": {', '.join(f'{n} {f}' for n, f in differ)}" if differ else "")
              + (" (as archived)" if revision in ARCHIVED else ""))
    return order


def self_test():
    """The judge, the observation column and summarize each reject bad input."""
    failures = []
    case = {"name": "t", "bestmove": "d8d5", "depth2_reported_order": "d8d5 cp 0, a5a4 mate -2"}

    def info(depth, rank, move, score):
        return f"info depth {depth} seldepth 5 multipv {rank} score {score} nodes 9 nps 9 tbhits 0 time 1 pv {move}"

    good = [info(1, 1, "a5a4", "cp 185"), info(1, 2, "d8d5", "cp 163"),
            info(2, 1, "d8d5", "cp 0"), info(2, 2, "a5a4", "mate -2"), "bestmove d8d5"]
    one = [info(1, 1, "a5a4", "cp 185"), info(2, 1, "d8d5", "cp 0"), "bestmove d8d5"]
    head = good[:2]
    broken = {
        "truncated ranks": (good[:3] + ["bestmove d8d5"], 2),
        "repeated rank": (good[:3] + [info(2, 1, "d8d5", "cp 0"), "bestmove d8d5"], 2),
        "extra rank": (good[:4] + [info(2, 3, "d8e8", "mate -1"), "bestmove d8d5"], 2),
        "depth 1 only": (head + ["bestmove d8d5"], 2),
        "deeper than requested": (good[:4] + [info(3, 1, "d8d5", "cp 0"), info(3, 2, "a5a4", "mate -2"), "bestmove d8d5"], 2),
        "wrong order": (head + [info(2, 1, "a5a4", "mate -2"), info(2, 2, "d8d5", "cp 0"), "bestmove d8d5"], 2),
        "wrong score": (head + [info(2, 1, "d8d5", "cp 1"), info(2, 2, "a5a4", "mate -2"), "bestmove d8d5"], 2),
        "wrong bestmove": (good[:4] + ["bestmove a5a4"], 2),
        "no bestmove": (good[:4], 2),
        "two bestmoves": (good[:4] + ["bestmove d8d5", "bestmove d8d5"], 2),
        "malformed score": (head + ["info depth 2 multipv 1 score cp x pv d8d5", good[3], "bestmove d8d5"], 2),
        "missing multipv": (head + ["info depth 2 score cp 0 pv d8d5", good[3], "bestmove d8d5"], 2),
        "MultiPV 1 with two ranks": (good, 1),
        "MultiPV 1 wrong move": ([info(1, 1, "a5a4", "cp 185"), info(2, 1, "a5a4", "mate -2"), "bestmove a5a4"], 1),
        "lowerbound on the exact score": (head + [info(2, 1, "d8d5", "cp 0 lowerbound"), good[3], "bestmove d8d5"], 2),
        "upperbound on the exact score": (head + [good[2], info(2, 2, "a5a4", "mate -2 upperbound"), "bestmove d8d5"], 2),
        "score field repeated": (head + ["info depth 2 multipv 1 score cp 0 score cp 5 pv d8d5", good[3], "bestmove d8d5"], 2),
        "multipv field repeated": (head + ["info depth 2 multipv 1 multipv 2 score cp 0 pv d8d5", good[3], "bestmove d8d5"], 2),
        "depth field repeated": (head + ["info depth 2 depth 3 multipv 1 score cp 0 pv d8d5", good[3], "bestmove d8d5"], 2),
        "missing score": (head + ["info depth 2 multipv 1 pv d8d5", good[3], "bestmove d8d5"], 2),
        "empty pv": (head + ["info depth 2 multipv 1 score cp 0 pv", good[3], "bestmove d8d5"], 2),
        "missing pv": (head + ["info depth 2 multipv 1 score cp 0", good[3], "bestmove d8d5"], 2),
        "unknown field": (head + ["info depth 2 multipv 1 score cp 0 bogus 1 pv d8d5", good[3], "bestmove d8d5"], 2),
        "a bound word twice": (head + ["info depth 2 multipv 1 score cp 0 lowerbound lowerbound pv d8d5", good[3], "bestmove d8d5"], 2),
        "two moves on one bestmove line": (good[:4] + ["bestmove d8d5 bestmove a5a4"], 2),
        "a field after the bestmove": (good[:4] + ["bestmove d8d5 extra"], 2),
        "ponder without a move": (good[:4] + ["bestmove d8d5 ponder"], 2),
        "ponder with a malformed move": (good[:4] + ["bestmove d8d5 ponder x9"], 2),
        "ponder with junk after its move": (good[:4] + ["bestmove d8d5 ponder c1b2 junk"], 2),
        "a score spelled with an underscore": (head + [info(2, 1, "d8d5", "cp 0_0"), good[3], "bestmove d8d5"], 2),
        "a rank spelled with a plus sign": (head + ["info depth 2 multipv +1 score cp 0 pv d8d5", good[3], "bestmove d8d5"], 2),
        "a depth in other digits": (head + ["info depth \u0662 multipv 1 score cp 0 pv d8d5", good[3], "bestmove d8d5"], 2),
    }
    # play stops reading at the first bestmove line, so a transcript run
    # records never holds two; this one is a check of judge alone.
    transcript_only = {"two bestmoves"}
    pondering = good[:4] + ["bestmove d8d5 ponder c1b2"]
    # A line without score or pv is not a searched variation: ignored, even
    # at a deeper depth.
    currmove = good[:4] + ["info depth 3 currmove d8d5 currmovenumber 1", "bestmove d8d5"]
    for name, (lines, ranks) in [("correct MultiPV 2", (good, 2)), ("correct MultiPV 1", (one, 1)),
                                 ("correct with a ponder move", (pondering, 2)),
                                 ("correct with a currmove-only line", (currmove, 2))]:
        reason = judge(lines, case, ranks)
        again = judge(rebuilt(recorded_best(lines), observed(lines)), case, ranks)
        if reason is not None or again is not None:
            failures.append(f"{name} transcript rejected: {reason} / rebuilt: {again}")
    recorded_differences = 0
    for name, (lines, ranks) in broken.items():
        reason = judge(lines, case, ranks)
        # The record of the same transcript, as run writes it, must never
        # raise and must judge as a difference too.
        try:
            again = judge(rebuilt(recorded_best(lines), observed(lines)), case, ranks)
        except Exception as e:  # noqa: BLE001 - any failure here is a failed control
            again = None
            failures.append(f"{name}: the record raised {e!r}")
        print(f"{name}: {'rejected: ' + reason if reason else 'ACCEPTED'}; record: "
              f"{recorded_best(lines)} | {observed(lines)} | {'DIFFERS' if again else 'AGREES'}")
        if reason is None:
            failures.append(name)
        recorded_differences += again is not None
        if again is None and name not in transcript_only:
            failures.append(f"{name} (record)")

    recorded = (HERE / "reproduction.txt").read_text().splitlines()
    if summarize_quietly(recorded) != list(ARCHIVED):
        failures.append("reproduction.txt does not hold exactly the archived revisions, in order")
    first_block_end = next(i for i, l in enumerate(recorded) if l.startswith("summary "))

    def row_index(name, form, start=0):
        return next(i for i, l in enumerate(recorded) if i >= start and l.startswith(f"{name}\t{form}\t"))

    def replaced(index, line):
        return recorded[:index] + [line] + recorded[index + 1:]

    def with_columns(index, **columns):
        names = ["name", "form", "best", "observation", "verdict"]
        values = dict(zip(names, recorded[index].split("\t")))
        values.update(columns)
        return "\t".join(values[n] for n in names)

    first_differs = next(i for i, l in enumerate(recorded) if "\tDIFFERS" in l)
    first_agrees = next(i for i, l in enumerate(recorded) if l.endswith("\tagrees"))
    first_summary = first_block_end
    pv2 = row_index("w1-97", "retained-2")
    cleared = row_index("w1-97", "cleared")
    w1_retained = row_index("w1-97-mirrored", "retained")
    w1_99_retained = row_index("w1-99", "retained")
    summary_line = recorded[first_summary]

    # Every archived difference turned into agreement, summaries edited to match.
    zeroed = list(recorded)
    by_name = {c["name"]: c for c in cases()}
    for i, l in enumerate(zeroed):
        if "\tDIFFERS" in l:
            name = l.split("\t")[0]
            c = by_name[name]
            items = ", ".join(f"{r} {m} {s}" for r, (m, s) in enumerate(staged(c)[:1], 1))
            zeroed[i] = "\t".join([name, "retained", f"bestmove {c['bestmove']}", f"depth 2: {items}", "agrees"])
        elif l.startswith("summary "):
            zeroed[i] = l.replace(": 10 of", ": 0 of")

    # One difference moved to another run, labels and summary consistent.
    moved = replaced(w1_retained, with_columns(
        w1_retained, best=f"bestmove {by_name['w1-97-mirrored']['bestmove']}",
        observation=f"depth 2: 1 {by_name['w1-97-mirrored']['bestmove']} cp 0", verdict="agrees"))
    moved = moved[:w1_99_retained] + [with_columns(
        w1_99_retained, best="bestmove a5a4", observation="depth 2: 1 a5a4 mate -2",
        verdict="DIFFERS: reported [('a5a4', 'mate -2')], staged [('d8d5', 'cp 0')]")] + moved[w1_99_retained + 1:]

    tampered = {
        "summary count changed": replaced(first_summary, summary_line.replace(": 10 of", ": 20 of")),
        "a difference labelled as agreeing": replaced(first_differs, recorded[first_differs].split("\tDIFFERS")[0] + "\tagrees"),
        "an agreement labelled as a difference": replaced(first_agrees, recorded[first_agrees][: -len("agrees")] + "DIFFERS: x"),
        "a run dropped": recorded[:first_agrees] + recorded[first_agrees + 1:],
        "w1-97 retained-2 reversed but still agreeing": replaced(pv2, with_columns(
            pv2, best="bestmove a5a4", observation="depth 2: 1 a5a4 mate -2, 2 d8d5 cp 0")),
        "an unknown case name": replaced(cleared, with_columns(cleared, name="w1-97-unknown")),
        "a cleared row standing in for retained-2": replaced(pv2, recorded[cleared]),
        "a row repeated": recorded[:cleared + 1] + [recorded[cleared]] + recorded[cleared + 1:],
        "a block repeated": recorded + recorded[recorded.index(next(l for l in recorded if l.startswith("revision "))):first_block_end + 1],
        "a summary line repeated": recorded[:first_summary + 1] + [summary_line] + recorded[first_summary + 1:],
        "a summary for another revision": replaced(first_summary, summary_line.replace(summary_line.split()[1], "783650bb2eadcc04ae3305e6cbe5c266b3c80fd1:")),
        "a row outside any block": recorded[:first_summary + 1] + [recorded[cleared]] + recorded[first_summary + 1:],
        "an unreadable observation": replaced(cleared, with_columns(cleared, observation="d8d5 cp 0")),
        "a repeated depth in the header": replaced(cleared, with_columns(cleared, observation="depth 2 depth 3: 1 d8d5 cp 0")),
        "a trailing empty item": replaced(cleared, with_columns(cleared, observation="depth 2: 1 d8d5 cp 0, ")),
        "an empty item between items": replaced(pv2, with_columns(pv2, observation="depth 2: 1 d8d5 cp 0, , 2 a5a4 mate -2")),
        "a depth with no item": replaced(cleared, with_columns(cleared, observation="depth 2: ")),
        "two moves in the bestmove column": replaced(cleared, with_columns(cleared, best="bestmove d8d5 bestmove a5a4")),
        "a ponder move in the bestmove column": replaced(cleared, with_columns(cleared, best="bestmove d8d5 ponder c1b2")),
        "a recorded score with an underscore": replaced(cleared, with_columns(cleared, observation="depth 2: 1 d8d5 cp 0_0")),
        "zero differences, summaries and labels edited": zeroed,
        "a difference moved to another run": moved,
    }
    for name, text in tampered.items():
        try:
            summarize_quietly(text)
            print(f"{name}: ACCEPTED")
            failures.append(name)
        except SystemExit as e:
            print(f"{name}: rejected by summarize: {e}")

    # A future revision whose every run agrees is accepted: the archived
    # differences are not imposed on it.
    future = ["revision future"]
    for c in cases():
        for form, (_, ranks) in forms(c).items():
            items = ", ".join(f"{r} {m} {s}" for r, (m, s) in enumerate(staged(c)[:ranks], 1))
            future.append("\t".join([c["name"], form, f"bestmove {c['bestmove']}", f"depth 2: {items}", "agrees"]))
    future.append(f"summary future: 0 of {len(future) - 1} runs differ")
    try:
        summarize_quietly(future)
        print("a future revision with no difference: accepted")
    except SystemExit as e:
        failures.append(f"a future revision with no difference rejected: {e}")

    round_trip = len(broken) - len(transcript_only)
    order = observed([good[2], "info depth 2 multipv 2 score cp x pv a5a4", "bestmove d8d5"])
    if order != "depth 2: 1 d8d5 cp 0 tbhits 0, malformed":
        failures.append(f"the observation does not keep fisher's order: {order}")
    if failures:
        raise SystemExit(f"self-test failed: {failures}")
    print(f"self-test passed: 4 correct transcripts and their records accepted; {len(broken)} broken "
          f"transcripts rejected by judge; the records of {recorded_differences} of them judged as differences, "
          f"all {round_trip} that a record can hold (not {', '.join(sorted(transcript_only))}, which play cannot "
          f"record); {len(tampered)} tampered records rejected; a future revision with no difference accepted")


def summarize_quietly(lines):
    import contextlib
    import io
    import tempfile
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "record.txt"
        path.write_text("\n".join(lines) + "\n")
        with contextlib.redirect_stdout(io.StringIO()):
            return summarize(path)


def main():
    command = sys.argv[1] if len(sys.argv) > 1 else ""
    if command == "run" and len(sys.argv) == 4:
        run(sys.argv[2], sys.argv[3])
    elif command == "summarize" and len(sys.argv) == 3:
        summarize(sys.argv[2])
    elif command == "self-test":
        self_test()
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

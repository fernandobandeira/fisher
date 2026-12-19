"""Plays every case of cases.tsv in five forms against a fisher binary and
compares the root search with the staged values. Reproduction only: it is
registered with no check, and its output is never an expected value.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv.

    python3 -I reproduce.py run <revision> <fisher binary>   # one block of reproduction.txt
    python3 -I reproduce.py summarize <reproduction.txt>     # recount and check the recorded file
    python3 -I reproduce.py self-test                         # the comparison rejects bad transcripts

Forms, each a fresh process with the default Hash, waiting for bestmove after
every go:

- retained:   ucinewgame, seed position and go, root position and go
- retained-N: as retained, with MultiPV set to N, the number of listed moves
- cleared:    as retained, with ucinewgame between the two searches
- fresh:      ucinewgame, root position and go only
- fresh-N:    as fresh, with MultiPV set to N

A case with tables sets SyzygyPath to verification/fixtures/syzygy before the
first ucinewgame.

The root search is judged strictly (judge below). Its deepest finished depth
must be the requested depth 2, and that depth must report exactly the ranks
1 to K, each once, where K is 1 at MultiPV 1 and N at MultiPV N. Each rank
must name the staged root move with its staged score, in the staged order.
The bestmove must be the staged best move. Anything missing, repeated,
malformed or extra is "DIFFERS" with the reason. The seed search is not
judged. The tbhits count shown beside a variation is fisher's own output and
is recorded, never compared.
"""

import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DEPTH = 2


def cases():
    lines = [l for l in (HERE / "cases.tsv").read_text().splitlines() if not l.startswith("#")]
    head = lines[0].split("\t")
    return [dict(zip(head, line.split("\t"))) for line in lines[1:]]


def staged(case):
    return [tuple(x.split(" ", 1)) for x in case["depth2_reported_order"].split(", ")]


def judge(lines, case, ranks):
    """None if the root search's transcript `lines` (everything after its go,
    up to and including bestmove) meets the staged values with `ranks`
    variations; otherwise the reason it does not."""
    if not lines or not lines[-1].startswith("bestmove "):
        return "no bestmove line"
    if sum(l.startswith("bestmove") for l in lines) != 1:
        return "more than one bestmove line"
    searched = []
    for line in lines[:-1]:
        if not line.startswith("info depth "):
            continue
        w = line.split()
        if "pv" not in w and "score" not in w:
            continue  # an info line that is not a searched variation
        try:
            depth = int(w[2])
            rank = int(w[w.index("multipv") + 1])
            i = w.index("score")
            if w[i + 1] not in ("cp", "mate"):
                return f"malformed score: {line}"
            score = f"{w[i + 1]} {int(w[i + 2])}"
            move = w[w.index("pv") + 1]
        except (ValueError, IndexError):
            return f"malformed info line: {line}"
        searched.append((depth, rank, move, score))
    if not searched:
        return "no searched info line"
    deepest = max(d for d, _, _, _ in searched)
    if deepest != DEPTH:
        return f"deepest finished depth {deepest}, requested {DEPTH}"
    final = [(r, m, s) for d, r, m, s in searched if d == DEPTH]
    counts = Counter(r for r, _, _ in final)
    repeated = sorted(r for r, c in counts.items() if c > 1)
    if repeated:
        return f"rank repeated at depth {DEPTH}: {repeated}"
    if sorted(counts) != list(range(1, ranks + 1)):
        return f"ranks {sorted(counts)} at depth {DEPTH}, expected 1 to {ranks}"
    reported = [(m, s) for _, m, s in sorted(final)]
    if reported != staged(case)[:ranks]:
        return f"reported {reported}, staged {staged(case)[:ranks]}"
    best = lines[-1].split()
    if len(best) < 2 or best[1] != case["bestmove"]:
        return f"bestmove {' '.join(best[1:2])}, staged {case['bestmove']}"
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


def shown(lines):
    final = []
    for l in lines:
        w = l.split()
        if l.startswith(f"info depth {DEPTH} ") and "pv" in w and "multipv" in w:
            i = w.index("score")
            hits = f" tbhits {w[w.index('tbhits') + 1]}" if "tbhits" in w else ""
            final.append(f"{w[w.index('pv') + 1]} {w[i + 1]} {w[i + 2]}{hits}")
    return ", ".join(final)


def run(revision, binary):
    print(f"revision {revision}")
    total = differ = 0
    for case in cases():
        for form, (commands, ranks) in forms(case).items():
            lines = play(binary, commands)
            reason = judge(lines, case, ranks)
            total += 1
            differ += reason is not None
            verdict = "agrees" if reason is None else f"DIFFERS: {reason}"
            print(f"{case['name']}\t{form}\t{lines[-1].split(' ponder')[0]}\t{shown(lines)}\t{verdict}")
    print(f"summary {revision}: {differ} of {total} runs differ")


def summarize(path):
    """Recounts reproduction.txt and fails unless every block has 140 runs,
    its summary line matches its rows, every difference is a retained run at
    MultiPV 1, and all blocks differ on the same cases and forms."""
    blocks, current = {}, None
    stated = {}
    for line in Path(path).read_text().splitlines():
        if line.startswith("revision "):
            current = line.split()[1]
            blocks[current] = []
        elif line.startswith("summary "):
            w = line.split()
            stated[w[1].rstrip(":")] = (int(w[2]), int(w[4]))
        elif current and line and not line.startswith("#"):
            name, form, _, _, verdict = line.split("\t")
            blocks[current].append((name, form, verdict.startswith("DIFFERS")))
    expected_runs = 5 * len(cases())
    sets = []
    for revision, rows in blocks.items():
        differ = sorted((n, f) for n, f, d in rows if d)
        if len(rows) != expected_runs:
            raise SystemExit(f"{revision}: {len(rows)} runs, expected {expected_runs}")
        if stated.get(revision) != (len(differ), len(rows)):
            raise SystemExit(f"{revision}: summary {stated.get(revision)} but rows give {(len(differ), len(rows))}")
        if any(f != "retained" for _, f in differ):
            raise SystemExit(f"{revision}: a difference outside the retained form at MultiPV 1")
        sets.append(differ)
        print(f"{revision}: {len(differ)} of {len(rows)} runs differ: {', '.join(n for n, _ in differ)}")
    if len(blocks) < 2 or any(s != sets[0] for s in sets):
        raise SystemExit("the revisions do not differ on the same cases and forms")
    print(f"all {len(blocks)} revisions differ on the same {len(sets[0])} runs")


def self_test():
    """The comparison accepts a correct transcript and rejects each broken one."""
    case = {"name": "t", "bestmove": "d8d5", "depth2_reported_order": "d8d5 cp 0, a5a4 mate -2"}

    def info(depth, rank, move, score):
        return f"info depth {depth} seldepth 5 multipv {rank} score {score} nodes 9 nps 9 time 1 pv {move}"

    good = [info(1, 1, "a5a4", "cp 185"), info(1, 2, "d8d5", "cp 163"),
            info(2, 1, "d8d5", "cp 0"), info(2, 2, "a5a4", "mate -2"), "bestmove d8d5"]
    broken = {
        "truncated ranks": (good[:3] + ["bestmove d8d5"], 2),
        "repeated rank": (good[:3] + [info(2, 1, "d8d5", "cp 0"), "bestmove d8d5"], 2),
        "extra rank": (good[:4] + [info(2, 3, "d8e8", "mate -1"), "bestmove d8d5"], 2),
        "depth 1 only": (good[:2] + ["bestmove d8d5"], 2),
        "deeper than requested": (good[:4] + [info(3, 1, "d8d5", "cp 0"), info(3, 2, "a5a4", "mate -2"), "bestmove d8d5"], 2),
        "wrong order": (good[:2] + [info(2, 1, "a5a4", "mate -2"), info(2, 2, "d8d5", "cp 0"), "bestmove d8d5"], 2),
        "wrong score": (good[:2] + [info(2, 1, "d8d5", "cp 1"), info(2, 2, "a5a4", "mate -2"), "bestmove d8d5"], 2),
        "wrong bestmove": (good[:4] + ["bestmove a5a4"], 2),
        "no bestmove": (good[:4], 2),
        "two bestmoves": (good[:4] + ["bestmove d8d5", "bestmove d8d5"], 2),
        "malformed score": (good[:2] + ["info depth 2 multipv 1 score cp x pv d8d5", good[3], "bestmove d8d5"], 2),
        "missing multipv": (good[:2] + ["info depth 2 score cp 0 pv d8d5", good[3], "bestmove d8d5"], 2),
        "MultiPV 1 with two ranks": (good, 1),
        "MultiPV 1 wrong move": ([info(1, 1, "a5a4", "cp 185"), info(2, 1, "a5a4", "mate -2"), "bestmove a5a4"], 1),
    }
    failures = []
    if judge(good, case, 2) is not None:
        failures.append(f"correct MultiPV 2 transcript rejected: {judge(good, case, 2)}")
    one = [info(1, 1, "a5a4", "cp 185"), info(2, 1, "d8d5", "cp 0"), "bestmove d8d5"]
    if judge(one, case, 1) is not None:
        failures.append(f"correct MultiPV 1 transcript rejected: {judge(one, case, 1)}")
    for name, (lines, ranks) in broken.items():
        reason = judge(lines, case, ranks)
        print(f"{name}: {'rejected: ' + reason if reason else 'ACCEPTED'}")
        if reason is None:
            failures.append(name)
    recorded = (HERE / "reproduction.txt").read_text()
    lines = recorded.splitlines()
    first_differs = next(i for i, l in enumerate(lines) if "\tDIFFERS" in l)
    first_agrees = next(i for i, l in enumerate(lines) if l.endswith("\tagrees"))
    first_summary = next(i for i, l in enumerate(lines) if l.startswith("summary "))
    tampered = {
        "summary count changed": lines[:first_summary] + [lines[first_summary].replace(": 10 of", ": 20 of")] + lines[first_summary + 1:],
        "a difference recorded as agreeing": lines[:first_differs] + [lines[first_differs].split("\tDIFFERS")[0] + "\tagrees"] + lines[first_differs + 1:],
        "an extra difference": lines[:first_agrees] + [lines[first_agrees][: -len("agrees")] + "DIFFERS: x"] + lines[first_agrees + 1:],
        "a run dropped": lines[:first_agrees] + lines[first_agrees + 1:],
    }
    import tempfile
    with tempfile.TemporaryDirectory() as directory:
        for name, text in tampered.items():
            path = Path(directory) / "reproduction.txt"
            path.write_text("\n".join(text) + "\n")
            try:
                import contextlib, io
                with contextlib.redirect_stdout(io.StringIO()):
                    summarize(path)
                print(f"{name}: ACCEPTED")
                failures.append(name)
            except SystemExit as e:
                print(f"{name}: rejected by summarize: {e}")
    if failures:
        raise SystemExit(f"self-test failed: {failures}")
    print(f"self-test passed: 2 correct transcripts accepted, {len(broken)} broken ones and "
          f"{len(tampered)} tampered records rejected")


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

"""Writes a supplemental pair of runs for aspiration windows (fisher-2a6.3).

Staged on 2026-12-14 by the stager of fisher-2a6.3, who implements neither
the checks of fisher-2a6.3 nor fisher-2a6.4, on python-chess 1.11.2 and
Python 3.9.6, before these runs are part of any check. No value comes from
fisher's search or from any candidate. See NOTE.md.

    python3 -I seed.py            # writes fail-high-seed.tsv
    python3 -I seed.py --check    # exits 1 if fail-high-seed.tsv differs from what it writes
    python3 -I seed.py --controls # the broken copy changes a staged line here, not in runs.tsv

The pair is an ordinary go of depths 1 to 4 on the root fail-high with
empty slots, then a separate go with fresh memory whose first depth is 5,
on its own copy of the table the first go left. Under the rule of
80c773b8 depth 5 has no finished depth 4 in its own go, so it starts with
full bounds, whatever entry the table holds. A copy of the rule that seeds
from the other go's exact root entry when that entry's depth is d - 1
starts a window instead. The existing run fail-high-fresh-again cannot
show it: the entry it starts on is at depth 6, not 4.

Every score comes from derive.py's Scores (minimax.py, checked against the
existing reference on every root move at every depth), every attempt from
rule.py, every place from derive.py's D73 ranking. This file changes none
of them; it only names two more runs and writes them to their own file.
"""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
PARENT = HERE.parent
sys.path.insert(0, str(PARENT))
import derive  # noqa: E402
import rule  # noqa: E402

OUTPUT = "fail-high-seed.tsv"

FIRST = "fail-high-to-depth-4"
SECOND = "fail-high-fresh-after-depth-4"

RUNS = {
    FIRST: ("fail-high", 1, (), "empty", "1-4", "settled",
            "an ordinary go of depths 1 to 4 with empty slots; it offers an exact root entry at depth 4"),
    SECOND: ("fail-high", 1, (), f"after {FIRST}", "5", "settled",
             "a new go with fresh memory whose first depth is 5, on its own copy of the table the go "
             f"{FIRST} left; requires that copy's root slot to hold, before the depth 5 call, the exact "
             "entry that go offered at depth 4: full bounds, the entry's depth is d-1 but it is not this go's"),
}

FAULTS = {
    "seed-from-previous-go-at-d-1": "a go with no finished depth d-1 of its own starts a window on the table's "
                                    "exact root entry when that entry's depth is d-1",
}

HEADER = [
    "# Supplemental runs for fisher-2a6.3 (aspiration windows): STAGED, NOT ACTIVE. See supplemental/NOTE.md.",
    "# Written by supplemental/seed.py from derive.py's scores and rule.py; runs.tsv's syntax and columns.",
    "# run  name  root  multipv  searchmoves  table  depths  standing  what",
    "# attempt  run  depth  number  low  high  outcome  exact-score-of-the-depth  reason",
    "# finish  run  depth  score  best-moves  root-entry",
    "# rank  run  depth  place  move  score  origin-of-this-move  why   (D73, fisher's legal order; place 1 is kept)",
    "# The root entry is the exact write the search offers for the root, not what a slot holds.",
    f"# Precondition of {SECOND}: before its depth 5 call, its copy of the table holds at the root the exact entry",
    f"# that {FIRST} offered at its last depth (its last finish line). If it does not, the case shows nothing.",
]


def entry_left_by(lines, run):
    """The exact root entry a run offered at its last finished depth, as
    (score, depth, origin of the kept move): what its table holds at the
    root when its go ends, under the precondition above."""
    finishes = [line for line in lines if line[0] == "finish" and line[1] == run]
    last = finishes[-1]
    _, _, depth, score, _, entry = last
    if entry != f"exact {score} at depth {depth}":
        raise SystemExit(f"{run} offers no exact root entry at depth {depth}: {entry}")
    kept = [line for line in lines if line[0] == "rank" and line[1] == run and line[2] == depth and line[3] == "1"][0]
    return int(score), int(depth), frozenset(kept[6].split("+"))


def seeded(lines, run, source_lines, source, fault):
    """`lines` of `run` with its first depth's attempts as the broken copy
    gives them: a window on the entry `source` left, when the entry's depth
    is one less than that depth."""
    if fault != "seed-from-previous-go-at-d-1":
        return lines
    score, depth, origin = entry_left_by(source_lines, source)
    first = derive.depths_of(derive.RUNS[run][4])[0]
    if depth != first - 1:
        return lines
    top = int(next(line for line in lines if line[0] == "finish" and line[2] == str(first))[3])
    previous = {"depth": depth, "score": score, "tags": origin, "pv": True}
    attempts = rule.depth_attempts(first, 1, 1, False, previous, top)
    out, placed = [], False
    for line in lines:
        if line[0] == "attempt" and line[2] == str(first):
            if not placed:
                out.extend(("attempt", run, str(first), str(number), str(low), str(high), outcome, str(top),
                            f"{reason} (seeded from {source}'s entry)")
                           for number, (low, high, outcome, reason) in enumerate(attempts, 1))
                placed = True
            continue
        out.append(line)
    return out


def written(scores, fault=None):
    derive.RUNS.update(RUNS)
    lines = [("run", name, root, str(requested), ",".join(searchmoves) or "-", table, depths, standing, what)
             for name, (root, requested, searchmoves, table, depths, standing, what) in RUNS.items()]
    first = derive.run_lines(FIRST, scores)
    second = seeded(derive.run_lines(SECOND, scores), SECOND, first, FIRST, fault)
    lines.extend(first + second)
    return "\n".join(HEADER + ["\t".join(line) for line in lines]) + "\n"


def consistent(scores, text):
    """The pair agrees with what runs.tsv already stages for the same go:
    the first go's depths 1 to 4 are fail-high-empty's, and the second go's
    depth 5 is fail-high-fresh-again's (also full, on another entry)."""
    staged = (PARENT / "runs.tsv").read_text().splitlines()

    def body(lines, run, depths):
        return ["\t".join(line.split("\t")[2:]) for line in lines
                if line.split("\t")[0] in ("attempt", "finish", "rank") and line.split("\t")[1] == run
                and line.split("\t")[2] in depths]

    mine = text.splitlines()
    pairs = [(FIRST, "fail-high-empty", ("1", "2", "3", "4")), (SECOND, "fail-high-fresh-again", ("5",))]
    for run, other, depths in pairs:
        if body(mine, run, depths) != body(staged, other, depths):
            raise SystemExit(f"{run} differs from runs.tsv's {other} at depths {','.join(depths)}")
        print(f"{run} agrees with runs.tsv's {other} at depths {','.join(depths)}", file=sys.stderr, flush=True)


def fail_high_fresh_again_under(fault):
    """runs.tsv's fail-high-fresh-again under the broken copy, from the
    staged lines of runs.tsv: whether the copy changes it."""
    staged = [tuple(line.split("\t")) for line in (PARENT / "runs.tsv").read_text().splitlines()
              if not line.startswith("#")]
    run = [line for line in staged if line[0] != "run" and line[1] == "fail-high-fresh-again"]
    broken = seeded(run, "fail-high-fresh-again", staged, "fail-high-empty", fault)
    return derive.first_difference(derive.decisive("runs.tsv", "\n".join("\t".join(l) for l in run)),
                                   derive.decisive("runs.tsv", "\n".join("\t".join(l) for l in broken)))


def controls(scores):
    staged = written(scores)
    failed = 0
    for fault, what in FAULTS.items():
        here = derive.first_difference(derive.decisive("runs.tsv", staged),
                                       derive.decisive("runs.tsv", written(scores, fault)))
        there = fail_high_fresh_again_under(fault)
        if here is None:
            failed += 1
        print(f"fault {fault} ({what}): {'caught by ' + OUTPUT if here else 'NOT CAUGHT'}; first: {here}",
              flush=True)
        print(f"  the same fault on runs.tsv's fail-high-fresh-again: {'changes ' + there if there else 'no change'}",
              flush=True)
    for fault, what in rule.FAULTS.items():
        here = derive.first_difference(derive.decisive("runs.tsv", staged),
                                       derive.decisive("runs.tsv", written_rule(scores, fault)))
        print(f"rule fault {fault}: {'changes ' + here if here else 'no change'}", flush=True)
    return 1 if failed else 0


def written_rule(scores, fault):
    derive.RUNS.update(RUNS)
    lines = derive.run_lines(FIRST, scores, fault) + derive.run_lines(SECOND, scores, fault)
    head = [("run", name, root, str(requested), ",".join(searchmoves) or "-", table, depths, standing, what)
            for name, (root, requested, searchmoves, table, depths, standing, what) in RUNS.items()]
    return "\n".join(HEADER + ["\t".join(line) for line in head + lines]) + "\n"


def main():
    arguments = sys.argv[1:]
    if arguments not in ([], ["--check"], ["--controls"]):
        raise SystemExit("usage: seed.py [--check | --controls]")
    scores = {"fail-high": derive.Scores("fail-high")}
    text = written(scores)
    consistent(scores, text)
    if arguments == ["--controls"]:
        return controls(scores)
    if arguments == ["--check"]:
        same = (HERE / OUTPUT).read_text() == text
        print("unchanged" if same else f"{OUTPUT} differs from what seed.py writes")
        return 0 if same else 1
    (HERE / OUTPUT).write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())

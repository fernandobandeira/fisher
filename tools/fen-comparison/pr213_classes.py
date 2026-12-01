#!/usr/bin/env python3
"""Counts the commands of the five PR #213 classes in seeds 1 and 2 (first N commands each),
runs them through the readers and Stockfish again, and reports agreement per class.

    FUZZ_MANIFEST=... python pr213_classes.py <out.json> [N=87000]
"""
import collections, json, os, random, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import generate, readers
from run import command_tokens, compare, compare_sf, outcome

CASTLE_ROOK = {"e1h1", "e1a1", "e8h8", "e8a8"}


def classes(line):
    out = []
    toks = command_tokens(line)
    if "position" not in toks:
        return out
    rest = toks[toks.index("position") + 1:]
    if rest[:1] == ["fen"]:
        fields = []
        for t in rest[1:]:
            if t == "moves":
                break
            fields.append(t)
        if len(fields) in (2, 3) or len(fields) > 6:
            out.append("aii field count / tokens after six")
        if any("_" in f for f in fields[:6]) and re.search(r"[^\s_]_[^\s_]", " ".join(fields)):
            out.append("bdh _ between fields")
        if len(fields) >= 5 and fields[4].isdigit() and int(fields[4]) > 32767 or \
           len(fields) >= 6 and fields[5].isdigit() and int(fields[5]) > 100000:
            out.append("ec3 large counters")
    if "moves" in rest:
        mv = rest[rest.index("moves") + 1:]
        if any(m != m.lower() for m in mv):
            out.append("vue uppercase in a move")
        if any(m.lower() in CASTLE_ROOK for m in mv):
            out.append("3mg king onto rook")
    return out


def main():
    out, n = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 87000
    picked = []
    for seed in (1, 2):
        rng = random.Random(seed)
        i = 0
        while i < n:
            for line, ops in generate.generate(rng, 3000):
                cs = classes(line)
                if cs:
                    picked.append((seed, line, ops, cs))
                i += 1
    lines = [p[1] for p in picked]
    res = readers.run_all_readers(lines)
    sf = readers.run_stockfish(lines)
    table = collections.defaultdict(collections.Counter)
    disagreements = []
    for k, (seed, line, ops, cs) in enumerate(picked):
        r = {name: res[name][k] for name in ("fisher", "runner", "checker", "binary")}
        if r["fisher"][0] == "I":
            r["binary"] = None
        kinds = compare(line, ops, r)
        sfk = compare_sf(line, r, sf[k])
        for c in cs:
            t = table[c]
            t["commands"] += 1
            t["fisher " + outcome(r["fisher"], line)] += 1
            t["reader disagreement"] += bool(kinds)
            t["stockfish difference"] += bool(sfk)
        if kinds:
            disagreements.append({"seed": seed, "line": line, "classes": cs, "res": r, "kinds": kinds})
    json.dump({"table": table, "disagreements": disagreements}, open(out, "w"), indent=1, ensure_ascii=False)
    for c, t in sorted(table.items()):
        print(c, dict(t))
    print("reader disagreements:", len(disagreements))


if __name__ == "__main__":
    main()

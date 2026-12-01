#!/usr/bin/env python3
"""Groups the logged differences of one or more invocations by signature.

    python differences.py <out.json> runs/inv-1.jsonl runs/inv-2.jsonl

Rebuild addition (the pilot grouped with analyze.py and minimized by hand).
The signature is minimize.signature() applied to the batch results: each
reader's verdict letter, Stockfish's verdict letter, fisher's normalized message,
Stockfish's message without its detail, and which FENs differ. A row is a
reader disagreement when run.compare() found a kind other than a Stockfish one,
that is fisher, the runner and the session checker (or the fisher binary
against the fisher shim) differ in verdict or position.

Each group keeps its count per seed, the difference kinds, the mutation operators
and its shortest command as the example to minimize.
"""
import collections
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from run import fisher_fen, norm_message  # noqa: E402


def batch_signature(row):
    """minimize.signature() over the batch results (Stockfish ran with the sentinel)."""
    res = row["res"]
    f, r, c, s = res["fisher"], res["runner"], res["checker"], row["sf"]
    sig = [f[0], r[0], c[0], (s or "-")[0]]
    if f[0] == "R":
        sig.append(norm_message(f[2:]))
    if s and s[0] == "R":
        sig.append(re.sub(r":.*", "", s[2:]))
    if f[0] == "A" and r[0] == "A":
        sig.append("F=R" if fisher_fen(f)[0] == r[2:] else "F!=R")
    if f[0] == "A" and c[0] == "A":
        sig.append("F=C" if fisher_fen(f)[0].split()[:4] == c[2:].split()[:4] else "F!=C")
    if f[0] == "A" and s and s[0] == "A":
        sig.append("F=S" if fisher_fen(f)[0] == s[2:] else "F!=S")
    return tuple(sig)


def signature_text(sig):
    return " | ".join(sig)


def load(paths):
    rows = []
    for path in paths:
        seed = re.search(r"inv-(\d+)", os.path.basename(path)).group(1)
        for line in open(path):
            row = json.loads(line)
            row["seed"] = seed
            rows.append(row)
    return rows


def group(rows):
    groups = collections.OrderedDict()
    for row in rows:
        key = signature_text(batch_signature(row))
        g = groups.setdefault(key, {
            "signature": key, "count": 0, "seeds": collections.Counter(),
            "reader_disagreement": 0, "kinds": collections.Counter(), "sfk": collections.Counter(),
            "ops": collections.Counter(), "example": None, "example_res": None,
        })
        g["count"] += 1
        g["seeds"][row["seed"]] += 1
        if row["kinds"]:
            g["reader_disagreement"] += 1
        for k in row["kinds"]:
            g["kinds"][k] += 1
        if row["sfk"]:
            g["sfk"][row["sfk"]] += 1
        for o in row["ops"]:
            g["ops"][o] += 1
        if g["example"] is None or len(row["line"]) < len(g["example"]):
            g["example"] = row["line"]
            g["example_res"] = {**row["res"], "sf": row["sf"]}
    out = sorted(groups.values(), key=lambda g: (-g["reader_disagreement"], -g["count"]))
    for g in out:
        for k in ("seeds", "kinds", "sfk", "ops"):
            g[k] = dict(g[k].most_common())
    return out


def main():
    out, paths = sys.argv[1], sys.argv[2:]
    groups = group(load(paths))
    json.dump(groups, open(out, "w"), indent=1, ensure_ascii=False)
    for g in groups:
        flag = "READERS" if g["reader_disagreement"] else "sf-only"
        print(f"{g['count']:6} {flag:7} {g['signature'][:150]}")
        print(f"{'':14} e.g. {json.dumps(g['example'], ensure_ascii=True)[:150]}")


if __name__ == "__main__":
    main()

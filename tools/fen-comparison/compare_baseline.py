#!/usr/bin/env python3
"""Reports the differences of a new run that the baseline does not have.

    python compare_baseline.py <baseline_runs_dir> <new_runs_dir> <out.json>

Both directories hold inv-<seed>.jsonl and inv-<seed>.summary.json from run.py.
A run lasts ten minutes, so two runs can reach different batch counts. Generation
is deterministic per seed, so each logged command is placed at its index in the
seed's stream, and the comparison is made over the commands both runs generated
(the common prefix). Groups beyond the prefix are listed separately.

A group is new when its signature (differences.batch_signature) does not occur in
the baseline's common prefix. A group whose count changed in the common prefix
is listed too: the stream is identical, so on unchanged code every count matches.
"""
import collections
import json
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import differences  # noqa: E402
import generate  # noqa: E402


def stream_index(seed, n):
    rng = random.Random(int(seed))
    index = {}
    i = 0
    while i < n:
        for line, _ in generate.generate(rng, 3000):
            index.setdefault(line, i)
            i += 1
    return index


def load(runs_dir):
    rows, totals = {}, {}
    for name in sorted(os.listdir(runs_dir)):
        if name.endswith(".summary.json"):
            seed = name.split("-")[1].split(".")[0]
            totals[seed] = json.load(open(os.path.join(runs_dir, name)))["totals"]["generated"]
    for seed in totals:
        rows[seed] = differences.load([os.path.join(runs_dir, f"inv-{seed}.jsonl")])
    return rows, totals


def main():
    base_dir, new_dir, out = sys.argv[1:4]
    base_rows, base_totals = load(base_dir)
    new_rows, new_totals = load(new_dir)
    report = {"seeds": {}, "new_in_prefix": [], "changed_counts_in_prefix": [], "beyond_prefix_new": []}
    base_prefix, new_prefix, new_beyond = [], [], []
    for seed in sorted(set(base_totals) & set(new_totals)):
        n = min(base_totals[seed], new_totals[seed])
        index = stream_index(seed, max(base_totals[seed], new_totals[seed]))
        report["seeds"][seed] = {"baseline_generated": base_totals[seed], "new_generated": new_totals[seed],
                                 "common_prefix": n}
        base_prefix += [r for r in base_rows[seed] if index[r["line"]] < n]
        for r in new_rows[seed]:
            (new_prefix if index[r["line"]] < n else new_beyond).append(r)
    base_groups = {g["signature"]: g for g in differences.group(base_prefix)}
    base_all = {g["signature"] for seed in base_rows for g in differences.group(base_rows[seed])}
    for g in differences.group(new_prefix):
        b = base_groups.get(g["signature"])
        if b is None:
            report["new_in_prefix"].append(g)
        elif b["count"] != g["count"]:
            report["changed_counts_in_prefix"].append({"signature": g["signature"], "baseline": b["count"],
                                                       "new": g["count"], "example": g["example"]})
    for g in differences.group(new_beyond):
        if g["signature"] not in base_all and g["signature"] not in {x["signature"] for x in report["new_in_prefix"]}:
            report["beyond_prefix_new"].append(g)
    json.dump(report, open(out, "w"), indent=1, ensure_ascii=False)
    print(json.dumps(report["seeds"]))
    for title, key in (("NEW signatures (common prefix)", "new_in_prefix"),
                       ("NEW signatures (beyond the prefix only)", "beyond_prefix_new")):
        print(f"\n## {title}: {len(report[key])}")
        for g in report[key]:
            flag = "READERS" if g["reader_disagreement"] else "sf-only"
            print(f"{g['count']:6} {flag} {g['signature'][:160]}")
            print(f"       e.g. {json.dumps(g['example'], ensure_ascii=True)[:160]}")
    print(f"\n## Changed counts (common prefix): {len(report['changed_counts_in_prefix'])}")
    for c in report["changed_counts_in_prefix"]:
        print(f"{c['baseline']:6} -> {c['new']:6} {c['signature'][:150]}")


if __name__ == "__main__":
    main()

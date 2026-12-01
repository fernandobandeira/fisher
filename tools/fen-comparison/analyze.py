"""Groups the differences of the given invocations and prints one example per group.

python analyze.py runs/inv-1.jsonl [...]
"""
import collections
import json
import re
import sys

import os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from run import norm_message


def group_key(r):
    f, ru, c = r["res"]["fisher"], r["res"]["runner"], r["res"]["checker"]
    sf = r["sf"] or "-"
    return (
        tuple(r["kinds"]),
        r["sfk"],
        f[0], norm_message(f[2:]) if f[0] == "R" else "",
        ru[0], c[0],
        sf[0], re.sub(r":.*", "", sf[2:]) if sf[0] == "R" else "",
    )


def main():
    rows = []
    for path in sys.argv[1:]:
        rows += [json.loads(l) for l in open(path)]
    groups = collections.defaultdict(list)
    for r in rows:
        groups[group_key(r)].append(r)
    for key, members in sorted(groups.items(), key=lambda kv: -len(kv[1])):
        ex = min(members, key=lambda r: len(r["line"]))
        print(f"### {len(members)}  {key}")
        print("   ", repr(ex["line"])[:220])
        ops = collections.Counter(o for m in members for o in m["ops"])
        print("    ops:", dict(ops.most_common(5)))
        print("    F:", ex["res"]["fisher"][:100])
        print("    R:", ex["res"]["runner"][:100])
        print("    C:", ex["res"]["checker"][:100])
        print("    S:", (ex["sf"] or "")[:100])


if __name__ == "__main__":
    main()

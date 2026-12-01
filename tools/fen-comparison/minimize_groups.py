#!/usr/bin/env python3
"""Minimizes the example of each difference group and replays the result in fresh processes.

    python minimize_groups.py <groups.json> <out.json> [--workers N] [--only SIG_SUBSTRING]

For each group from differences.py, minimize.minimize() shrinks the shortest
command while keeping its signature (every check runs Stockfish in a fresh
process). The minimized command is then replayed by replay.py in fresh processes
(new shim servers, a new fisher binary, a new Stockfish) and the replay output is
stored next to it. A group whose minimized command no longer shows a difference
on replay is marked so.
"""
import argparse
import json
import multiprocessing
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def work(group):
    import minimize  # imported per worker: each worker owns its shim servers
    line = group["example"]
    small = minimize.minimize(line)
    fresh = minimize.observe(small)
    sig = minimize.signature(fresh)
    replay = subprocess.run([sys.executable, "-I", os.path.join(HERE, "replay.py"), json.dumps(small)],
                            capture_output=True, text=True, env=os.environ, timeout=300)
    return {
        "signature": group["signature"],
        "minimized": small,
        "fresh_signature": " | ".join(sig),
        "fresh": fresh,
        "replay": replay.stdout + replay.stderr,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("groups")
    parser.add_argument("out")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--only")
    args = parser.parse_args()
    groups = json.load(open(args.groups))
    if args.only:
        groups = [g for g in groups if args.only in g["signature"]]
    with multiprocessing.get_context("spawn").Pool(args.workers) as pool:
        results = pool.map(work, groups, chunksize=1)
    json.dump(results, open(args.out, "w"), indent=1, ensure_ascii=False)
    for r in results:
        print(json.dumps(r["minimized"], ensure_ascii=True), "=>", r["fresh_signature"][:120])


if __name__ == "__main__":
    main()

"""One ten-minute invocation: python run.py <seed> [seconds]."""
import collections
import json
import os
import random
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import generate  # noqa: E402
import readers  # noqa: E402

OUT = os.environ.get("FUZZ_OUT") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "runs")
ASCII_WS = re.compile(r"[\t\n\x0b\x0c\r ]+")


def command_tokens(line):
    return [t for t in ASCII_WS.split(line) if t]


def input_fen(line):
    """The FEN fields the line sends, completed as UCI completes them, or None."""
    toks = command_tokens(line)
    if "position" not in toks:
        return None, False
    rest = toks[toks.index("position") + 1:]
    if not rest or rest[0] != "fen":
        return None, "moves" in rest
    fields = []
    for t in rest[1:]:
        if t == "moves":
            break
        fields.append(t)
    has_moves = "moves" in rest[1:] and rest[1:].index("moves") < len(rest) - 2
    if len(fields) == 4:
        fields += ["0", "1"]
    elif len(fields) == 5:
        fields += ["1"]
    return " ".join(fields), has_moves


def fisher_fen(result):
    fen, ep = result[2:].rsplit("|", 1)
    f = fen.split(" ")
    if ep == "ep-none":
        f[3] = "-"
    return " ".join(f), fen


def outcome(result, line):
    """Maps a reader result to accept / normalize / reject / panic / signal / timeout / ignored."""
    v = result[0]
    if v == "A":
        given, has_moves = input_fen(line)
        fen = result[2:].rsplit("|", 1)[0] if "|" in result else result[2:]
        if has_moves or given is None:
            return "accept"
        return "accept" if fen.split(" ")[:4] == given.split(" ")[:4] and \
            (len(fen.split(" ")) < 6 or fen.split(" ")[4:6] == given.split(" ")[4:6]) else "normalize"
    return {"R": "reject", "P": "panic", "S": "signal", "T": "timeout", "I": "ignored", "X": "other"}.get(v, "other")


def norm_message(msg):
    msg = re.sub(r'"[^"]*"', '"…"', msg)
    msg = re.sub(r"(move) \S+", r"\1 …", msg)
    return msg[:90]


def compare(line, ops, res):
    """Returns a list of difference kinds among the readers."""
    f, r, c, b = res["fisher"], res["runner"], res["checker"], res["binary"]
    kinds = []
    vf, vr, vc = f[0], r[0], c[0]
    if b is not None and (b[0] != vf and not (b[0] == "A" and vf == "A")):
        kinds.append("binary-vs-shim")
    if vf != vr:
        kinds.append(f"verdict F{vf}/R{vr}")
    elif vf == "A" and fisher_fen(f)[0] != r[2:]:
        kinds.append("fen fisher/runner")
    if vf != vc:
        kinds.append(f"verdict F{vf}/C{vc}")
    elif vf == "A" and fisher_fen(f)[0].split(" ")[:4] != c[2:].split(" ")[:4]:
        kinds.append("fen fisher/checker")
    for name in ("fisher", "runner", "checker"):
        if res[name][0] in "PST":
            kinds.append(f"{name} {res[name]}")
    return kinds


def compare_sf(line, res, sf):
    f = res["fisher"]
    vf, vs = f[0], sf[0]
    if vs == "I" and vf == "R":
        return None  # both keep the earlier position
    if vs in "PSTX":
        return f"stockfish {sf}"
    if vf != vs:
        return f"verdict F{vf}/SF{vs}"
    if vf == "A" and fisher_fen(f)[0] != sf[2:]:
        return "fen fisher/stockfish"
    return None


def main():
    seed = int(sys.argv[1])
    seconds = float(sys.argv[2]) if len(sys.argv) > 2 else 600.0
    rng = random.Random(seed)
    os.makedirs(OUT, exist_ok=True)
    log = open(os.path.join(OUT, f"inv-{seed}.jsonl"), "w")
    counts = {name: collections.Counter() for name in ("fisher", "binary", "runner", "checker", "stockfish")}
    totals = collections.Counter()
    diff_kinds = collections.Counter()
    sf_kinds = collections.Counter()
    start = time.time()
    batch = 0
    while time.time() - start < seconds:
        batch += 1
        items = generate.generate(rng, 3000)
        lines = [l for l, _ in items]
        res = readers.run_all_readers(lines)
        # binary was fed every line; drop its result where fisher ignores the line.
        sf_pick = []
        buckets = collections.Counter()
        rows = []
        for i, (line, ops) in enumerate(items):
            r = {k: res[k][i] for k in ("fisher", "runner", "checker", "binary")}
            if r["fisher"][0] == "I":
                r["binary"] = None
            rows.append(r)
            kinds = compare(line, ops, r)
            pick = False
            if kinds or r["fisher"][0] == "A":
                pick = True
            else:
                key = (r["fisher"][0], norm_message(r["fisher"][2:]), tuple(ops))
                key2 = (r["fisher"][0], norm_message(r["fisher"][2:]))
                if buckets[key] < 2 or buckets[key2] < 6:
                    pick = True
                buckets[key] += 1
                buckets[key2] += 1
            if pick:
                sf_pick.append(i)
        sf_res = readers.run_stockfish([lines[i] for i in sf_pick])
        sf_map = dict(zip(sf_pick, sf_res))
        for i, (line, ops) in enumerate(items):
            r = rows[i]
            totals["generated"] += 1
            for name in ("fisher", "runner", "checker"):
                counts[name][outcome(r[name], line)] += 1
            if r["binary"] is not None:
                counts["binary"][outcome(r["binary"], line) if r["binary"][0] != "A" else "accept"] += 1
            kinds = compare(line, ops, r)
            sf = sf_map.get(i)
            sfk = None
            if sf is not None:
                totals["stockfish-screened"] += 1
                counts["stockfish"][outcome(sf, line)] += 1
                sfk = compare_sf(line, r, sf)
            for k in kinds:
                diff_kinds[k] += 1
            if sfk:
                sf_kinds[sfk] += 1
            if kinds or sfk:
                log.write(json.dumps({"line": line, "ops": ops, "res": r, "sf": sf, "kinds": kinds, "sfk": sfk},
                                     ensure_ascii=False) + "\n")
        log.flush()
        print(f"batch {batch} t={time.time()-start:.0f}s generated={totals['generated']} screened={totals['stockfish-screened']}",
              flush=True)
    summary = {"seed": seed, "seconds": time.time() - start, "batches": batch, "totals": totals,
               "counts": {k: dict(v) for k, v in counts.items()},
               "reader_differences": dict(diff_kinds), "stockfish_differences": dict(sf_kinds)}
    json.dump(summary, open(os.path.join(OUT, f"inv-{seed}.summary.json"), "w"), indent=1, default=dict)
    print(json.dumps(summary, indent=1, default=dict))


if __name__ == "__main__":
    main()

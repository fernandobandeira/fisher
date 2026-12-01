"""Minimizes a difference while keeping its signature.

The signature is each reader's verdict letter, Stockfish's verdict letter (fresh
process per test), fisher's and Stockfish's normalized messages, and which FENs
disagree.
"""
import functools
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import readers  # noqa: E402
from run import fisher_fen, norm_message  # noqa: E402


class Server:
    def __init__(self, name):
        binary, test = readers.SHIMS[name]
        self.proc = subprocess.Popen([binary, "--ignored", "--exact", test, "--nocapture"],
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

    def ask(self, line):
        self.proc.stdin.write((line + "\n").encode())
        self.proc.stdin.flush()
        while True:
            out = self.proc.stdout.readline().decode("utf-8", "replace")
            if not out:
                raise RuntimeError("shim died")
            if "@@ " in out:
                return out[out.index("@@ ") + 3:].rstrip("\n")


SERVERS = {}


def reader(name, line):
    if name not in SERVERS:
        SERVERS[name] = Server(name)
    return SERVERS[name].ask(line)


@functools.lru_cache(maxsize=None)
def observe(line, with_sf=True):
    res = {n: reader(n, line) for n in ("fisher", "runner", "checker")}
    res["sf"] = readers.stockfish_fresh(line)[0] if with_sf else None
    return res


def signature(res):
    f, r, c, s = res["fisher"], res["runner"], res["checker"], res["sf"]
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
        sig.append("F=S" if fisher_fen(f)[0] == s[2:].replace("A? ", "") else "F!=S")
    return tuple(sig)


def split(line):
    """Tokens and the separators before each token (separator[0] is the lead)."""
    parts = re.split(r"( +)", line)
    toks, seps = [], []
    sep = ""
    for p in parts:
        if p.startswith(" ") and p.strip() == "":
            sep += p
        elif p:
            toks.append(p)
            seps.append(sep)
            sep = ""
    return toks, seps, sep


def join(toks, seps, trail=""):
    return "".join(s + t for s, t in zip(seps, toks)) + trail


def ddmin(items, test):
    n = 2
    while len(items) >= 2:
        chunk = max(1, len(items) // n)
        reduced = False
        for i in range(0, len(items), chunk):
            cand = items[:i] + items[i + chunk:]
            if cand and test(cand):
                items = cand
                n = max(n - 1, 2)
                reduced = True
                break
        if not reduced:
            if n >= len(items):
                break
            n = min(len(items), n * 2)
    return items


def minimize(line, with_sf=True, budget=400):
    target = signature(observe(line, with_sf))
    calls = [0]

    def keeps(cand):
        if calls[0] >= budget or "\n" in cand:
            return False
        calls[0] += 1
        return signature(observe(cand, with_sf)) == target

    # 0. the bare kings board, if the difference does not depend on the pieces
    toks, seps, trail = split(line)
    if len(toks) > 2 and toks[1] == "fen":
        for board in ("4k3/8/8/8/8/8/8/4K3", "7k/8/8/8/8/8/8/K7"):
            tt = list(toks)
            tt[2] = board
            if tt != toks and keeps(join(tt, seps, trail)):
                line = join(tt, seps, trail)
                break
    # 1. tokens (whole words split at ASCII spaces)
    toks, seps, trail = split(line)
    idx = list(range(len(toks)))
    idx = ddmin(idx, lambda ids: keeps(join([toks[i] for i in ids], [seps[i] if k else seps[ids[0]] for k, i in enumerate(ids)], trail)))
    toks = [toks[i] for i in idx]
    seps = [seps[i] for i in idx]
    line = join(toks, seps, trail)
    # 2. separators to one space, trail and lead removed
    for cand in (join(toks, [""] + [" "] * (len(toks) - 1)),):
        if cand != line and keeps(cand):
            line = cand
    # 3. characters within each token
    toks, seps, trail = split(line)
    for k in range(len(toks)):
        chars = list(toks[k])
        def t(cs, k=k):
            tt = list(toks)
            tt[k] = "".join(cs)
            return keeps(join(tt, seps, trail))
        if len(chars) > 1:
            chars = ddmin(chars, t)
            toks[k] = "".join(chars)
    line = join(toks, seps, trail)
    # 4. empty squares for pieces in the placement field, then merged digits
    toks, seps, trail = split(line)
    if len(toks) > 2 and toks[1] == "fen":
        p = toks[2]
        for i in range(len(p)):
            if p[i] in "pnbrqPNBRQ":
                cand = p[:i] + "1" + p[i + 1:]
                cand = merge_digits(cand)
                tt = list(toks)
                tt[2] = cand
                if keeps(join(tt, seps, trail)):
                    toks = tt
                    p = None
                    return minimize(join(toks, seps, trail), with_sf, budget - calls[0])
    return line


def merge_digits(placement):
    out, run = "", 0
    for ch in placement:
        if ch.isdigit() and ch != "0" and ch != "9":
            run += int(ch)
        else:
            if run:
                out += str(run)
                run = 0
            out += ch
    if run:
        out += str(run)
    return out


if __name__ == "__main__":
    line = sys.argv[1]
    small = minimize(line)
    print(repr(small))
    print(observe(small))

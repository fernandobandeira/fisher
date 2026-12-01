"""Runs one batch of command lines through every reader and Stockfish.

Readers:
  fisher  - shim calling uci::command::parse_command + session::setup_position
  binary  - the fisher release binary, `position ...` then `isready`
  runner  - shim calling transcripts.rs reference_command + reference_position
  checker - shim calling session_rules.rs recognized_command + position
  sf      - Stockfish 19, `position ...`, `d`, `isready`, with a sentinel position
Outcomes: I ignored, A accepted, R rejected, P panic, S signal, T timeout.
"""
import os
import re
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

import json

HERE = os.path.dirname(os.path.abspath(__file__))
# Rebuild: build.py writes a manifest of copied binaries for one source tree.
MANIFEST = os.environ.get("FUZZ_MANIFEST") or os.path.join(HERE, "work", "binaries.json")
# Analysis scripts import this module without running a reader, so a missing manifest is allowed here.
BINS = json.load(open(MANIFEST)) if os.path.exists(MANIFEST) else {}
SHIMS = {
    "fisher": (BINS.get("fisher"), "fuzz_fisher_reader"),
    "checker": (BINS.get("checker"), "fuzz_checker_reader"),
    "runner": (BINS.get("runner"), "fuzz_runner_reader"),
}
FISHER_BIN = BINS.get("binary")
STOCKFISH = "/opt/homebrew/bin/stockfish"
SENTINEL = "position fen 7k/8/8/8/8/8/8/K7 b - - 77 777"
SENTINEL_FEN = "7k/8/8/8/8/8/8/K7 b - - 77 777"


def _run_shim_chunk(binary, test, lines, timeout):
    """Returns (results, status) where results may be short on crash or timeout."""
    data = "".join(line + "\n" for line in lines).encode()
    proc = subprocess.Popen(
        [binary, "--ignored", "--exact", test, "--nocapture"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    )
    try:
        out, _ = proc.communicate(data, timeout=timeout)
        status = proc.returncode
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
        status = "timeout"
    results = [l[l.index("@@ ") + 3:] for l in out.decode("utf-8", "replace").split("\n") if "@@ " in l]
    return results[: len(lines)], status


def run_shim(name, lines, per_line_timeout=5.0):
    binary, test = SHIMS[name]
    results = []
    start = 0
    while start < len(lines):
        chunk = lines[start:]
        got, status = _run_shim_chunk(binary, test, chunk, timeout=max(30.0, len(chunk) * 0.002) + per_line_timeout)
        results.extend(got)
        start += len(got)
        if start < len(lines):
            if status == "timeout":
                results.append("T timeout")
            elif isinstance(status, int) and status < 0:
                results.append(f"S signal {-status}")
            else:
                results.append(f"S exit {status}")
            start += 1
    return results


def run_binary(lines, per_line_timeout=5.0):
    """Feeds each line then isready to one fisher process; restarts after a crash."""
    results = []
    start = 0
    while start < len(lines):
        chunk = lines[start:]
        data = "".join(line + "\nisready\n" for line in chunk) + "quit\n"
        proc = subprocess.Popen([FISHER_BIN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        try:
            out, _ = proc.communicate(data.encode(), timeout=max(30.0, len(chunk) * 0.002) + per_line_timeout)
            status = proc.returncode
        except subprocess.TimeoutExpired:
            proc.kill()
            out, _ = proc.communicate()
            status = "timeout"
        text = out.decode("utf-8", "replace")
        segments = text.split("readyok\n")
        complete = segments[:-1][: len(chunk)]
        for seg in complete:
            if "position rejected" in seg:
                results.append("R " + seg.strip().splitlines()[-1])
            elif seg.strip():
                results.append("X " + seg.strip().replace("\n", " | "))
            else:
                results.append("A")
        start += len(complete)
        if start < len(lines):
            if status == "timeout":
                results.append("T timeout")
            elif isinstance(status, int) and status < 0:
                results.append(f"S signal {-status}")
            else:
                results.append(f"S exit {status}")
            start += 1
    return results


def _sf_chunk(lines, per_line_timeout):
    """One Stockfish process over lines until it exits. Returns per-line results."""
    data = "".join(f"{SENTINEL}\n{line}\nd\nisready\n" for line in lines) + "quit\n"
    proc = subprocess.Popen([STOCKFISH], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        out, _ = proc.communicate(data.encode("utf-8", "surrogateescape"), timeout=per_line_timeout + len(lines) * 0.01)
        status = proc.returncode
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
        status = "timeout"
    text = out.decode("utf-8", "replace")
    segments = text.split("readyok\n")
    results = []
    for seg in segments[:-1][: len(lines)]:
        results.append(_sf_classify(seg))
    if len(results) < len(lines):
        tail = segments[-1] if len(segments) > len(results) else ""
        if "CRITICAL ERROR" in tail:
            m = re.search(r"Reason: (.*)", tail)
            results.append("R " + (m.group(1).strip() if m else "critical error"))
        elif status == "timeout":
            results.append("T timeout")
        elif isinstance(status, int) and status < 0:
            results.append(f"S signal {-status}")
        else:
            results.append(f"S exit {status} " + tail.strip().replace("\n", " | ")[-200:])
    return results


def _sf_classify(seg):
    if "Unknown command" in seg:
        return "I unknown command"
    m = re.search(r"^Fen: (.*)$", seg, re.M)
    if not m:
        return "X " + seg.strip().replace("\n", " | ")[-200:]
    fen = m.group(1).strip()
    if fen == SENTINEL_FEN:
        return "I unchanged"
    return "A " + fen


def run_stockfish_list(lines, per_line_timeout=10.0):
    results = []
    start = 0
    while start < len(lines):
        got = _sf_chunk(lines[start:], per_line_timeout)
        results.extend(got)
        start += len(got)
        if not got:
            results.append("S no output")
            start += 1
    return results


def run_stockfish(lines, workers=12):
    if not lines:
        return []
    n = max(1, min(workers, len(lines) // 50 + 1))
    parts = [lines[i::n] for i in range(n)]
    with ThreadPoolExecutor(n) as pool:
        outs = list(pool.map(run_stockfish_list, parts))
    results = [None] * len(lines)
    for i, out in enumerate(outs):
        for j, r in enumerate(out):
            results[i + j * n] = r
    return results


def stockfish_fresh(line, timeout=20.0):
    """One fresh Stockfish process: position, d, quit. Returns (outcome, raw, exit)."""
    data = f"{line}\nd\nquit\n".encode("utf-8", "surrogateescape")
    proc = subprocess.Popen([STOCKFISH], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        out, _ = proc.communicate(data, timeout=timeout)
        status = proc.returncode
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
        return "T timeout", out.decode("utf-8", "replace"), "timeout"
    raw = out.decode("utf-8", "replace")
    if isinstance(status, int) and status < 0:
        return f"S signal {-status}", raw, status
    if "CRITICAL ERROR" in raw:
        m = re.search(r"Reason: (.*)", raw)
        return "R " + (m.group(1).strip() if m else "critical"), raw, status
    if "Unknown command" in raw:
        return "I unknown command", raw, status
    m = re.search(r"^Fen: (.*)$", raw, re.M)
    if m and m.group(1).strip() != "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1":
        return "A " + m.group(1).strip(), raw, status
    if m:
        # Either ignored, or the input really was the starting position.
        return "A? " + m.group(1).strip(), raw, status
    return "X", raw, status


def run_all_readers(lines):
    with ThreadPoolExecutor(4) as pool:
        futs = {name: pool.submit(run_shim, name, lines) for name in SHIMS}
        futs["binary"] = pool.submit(run_binary, lines)
        return {name: f.result() for name, f in futs.items()}

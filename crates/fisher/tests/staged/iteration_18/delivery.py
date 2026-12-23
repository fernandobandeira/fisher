#!/usr/bin/env python3
"""Judge the search mode observed at the private search entry in a disposable build."""

import argparse
import queue
import subprocess
import threading
from pathlib import Path

TIMEOUT = 30
ROOT = Path(__file__).resolve().parents[5]

# D202 decides the default, both mode changes and persistence. A single depth
# is used here so one new search yields one mode observation.
STEPS = [
    ((), True),
    (("setoption name SelectiveSearch value false",), False),
    (("setoption name SelectiveSearch value FALSE",), False),
    (("ucinewgame",), False),
    (("setoption name Hash value 1",), False),
    (("setoption name SelectiveSearch value tRuE",), True),
    (("setoption name SelectiveSearch value true",), True),
    (("setoption name SelectiveSearch value false",), False),
]


class Engine:
    def __init__(self, binary):
        self.process = subprocess.Popen(
            [binary], cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True,
        )
        self.output = queue.Queue()
        self.observations = queue.Queue()
        for stream, destination in [
            (self.process.stdout, self.output), (self.process.stderr, self.observations)
        ]:
            threading.Thread(target=self.read, args=(stream, destination), daemon=True).start()

    @staticmethod
    def read(stream, destination):
        for line in stream:
            destination.put(line.rstrip("\n"))
        destination.put(None)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        try:
            self.send("quit")
            assert self.process.wait(timeout=TIMEOUT) == 0
        finally:
            if self.process.poll() is None:
                self.process.kill()
                self.process.wait(timeout=TIMEOUT)

    def send(self, *commands):
        self.process.stdin.write("".join(f"{command}\n" for command in commands))
        self.process.stdin.flush()

    def until(self, predicate):
        while True:
            line = self.output.get(timeout=TIMEOUT)
            assert line is not None, "engine exited before the required reply"
            if predicate(line):
                return line

    def verify_mode(self, expected, description, technique=False):
        line = self.observations.get(timeout=TIMEOUT)
        assert line == f"iteration-18 search {str(expected).lower()}", (description, line)
        if technique:
            line = self.observations.get(timeout=TIMEOUT)
            # cutoff.tsv, control: beta 145, exact below and selective at beta.
            kind, score = line.rsplit(" ", 1)
            assert kind == "iteration-18 control", (description, line)
            score = int(score)
            assert (score == 145 if expected else score < 145), (description, score)

    def go(self, expected, description, technique):
        self.send("position startpos", "go depth 1")
        self.until(lambda line: line.startswith("bestmove "))
        self.verify_mode(expected, description, technique)


def run(binary, technique):
    with Engine(binary) as engine:
        for commands, expected in STEPS:
            engine.send(*commands)
            engine.go(expected, commands or "fresh session", technique)
        engine.send("go infinite depth 1")
        engine.until(lambda line: line.startswith("info depth 1 "))
        engine.send("setoption name SelectiveSearch value true")
        engine.until(lambda line: line == "info string setoption rejected: waiting for stop")
        engine.send("stop")
        engine.until(lambda line: line.startswith("bestmove "))
        engine.verify_mode(False, "busy search", technique)
        engine.go(False, "next search after rejected setoption", technique)
    # Both a fresh process and explicit true were observed in the sequence.
    # The bench uses deepening too. Each position runs to five depths.
    result = subprocess.run([binary, "bench"], cwd=ROOT, text=True,
                            capture_output=True, timeout=300, check=True)
    expected = ["iteration-18 search true"]
    if technique:
        expected.append("iteration-18 control 145")
    assert result.stderr.splitlines() == expected * 30, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--technique", action="store_true")
    args = parser.parse_args()
    run(args.binary.resolve(), args.technique)


if __name__ == "__main__":
    main()

"""Capture deterministic UCI searches and check the response boundaries."""

import argparse
import json
import os
from pathlib import Path
from selectors import DefaultSelector, EVENT_READ
import subprocess
import sys
from time import monotonic

from compare import perft_cases

REPLY_SECONDS = 120


class Session:
    def __init__(self, process, readable):
        self.process = process
        self.readable = readable
        self.pending = b""

    def send(self, commands):
        self.process.stdin.write(commands.encode("ascii"))
        self.process.stdin.flush()

    def line(self, deadline):
        while True:
            line, newline, rest = self.pending.partition(b"\n")
            if newline:
                self.pending = rest
                return line.removesuffix(b"\r").decode("ascii")
            remaining = deadline - monotonic()
            if remaining <= 0 or not self.readable.select(remaining):
                raise ValueError("timed out waiting for a UCI reply")
            chunk = os.read(self.process.stdout.fileno(), 8192)
            if not chunk:
                if self.pending:
                    raise ValueError(f"EOF in a partial UCI reply: {self.pending!r}")
                return None
            self.pending += chunk

    def expect(self, expected, boundary, deadline):
        received = self.line(deadline)
        if received != expected:
            raise ValueError(f"{boundary}: expected {expected!r}, received {received!r}")

    def handshake(self):
        self.send("uci\n")
        deadline = monotonic() + REPLY_SECONDS
        identification = []
        while (line := self.line(deadline)) != "uciok":
            if line is None or not line.startswith(("id name ", "id author ", "option name ")):
                raise ValueError(f"UCI handshake: expected an ID, option or 'uciok', received {line!r}")
            identification.append(line)
        return identification

    def search(self, fen, limit):
        boundary = f"{fen}, {limit}"
        self.send("ucinewgame\nisready\n")
        self.expect("readyok", f"before {boundary}", monotonic() + REPLY_SECONDS)
        self.send(f"position fen {fen}\ngo {limit}\n")
        deadline = monotonic() + REPLY_SECONDS
        replies = []
        while True:
            reply = self.line(deadline)
            if reply is not None and reply.startswith("bestmove "):
                replies.append(reply)
                break
            if reply is None or not reply.startswith("info depth "):
                raise ValueError(f"{boundary}: unexpected search reply {reply!r}")
            replies.append(reply)
        if limit == "depth 5" and not any(line.startswith("info depth 5 ") for line in replies[:-1]):
            raise ValueError(f"{boundary}: missing depth-5 report")
        return {"fen": fen, "limit": limit, "replies": replies}

    def finish(self):
        self.send("isready\n")
        self.expect("readyok", "after the final bestmove", monotonic() + REPLY_SECONDS)
        self.send("quit\n")
        deadline = monotonic() + REPLY_SECONDS
        self.expect(None, "after quit (EOF)", deadline)
        status = self.process.wait(timeout=max(0, deadline - monotonic()))
        if status:
            raise ValueError(f"engine exited with status {status}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    try:
        with subprocess.Popen(
            [args.binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        ) as process, DefaultSelector() as readable:
            try:
                readable.register(process.stdout, EVENT_READ)
                session = Session(process, readable)
                print(json.dumps({"handshake": session.handshake()}), flush=True)
                for fen, _ in perft_cases(args.source):
                    for limit in ("depth 5", "nodes 1000"):
                        print(json.dumps(session.search(fen, limit)), flush=True)
                session.finish()
            finally:
                if process.poll() is None:
                    process.kill()
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"{args.binary}: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Reductions under an actual root. Writes actual-roots.tsv, where a finished
go reduces, and delivery.tsv: node limits that fall at a reduced move itself,
inside each of its two attempts and between them, in a depth that then does not
finish.

    python3 delivery.py [--check]
"""

from collections import Counter
import sys

import chess

import model
from audit import HASH_16
from mates import roots
from model import HERE
from questions import FORK, KNIGHTS, Question, mirrored
from tables import write

COLUMNS = "name root fen go refused-play where ply remaining last-finished-depth nodes".split()
CHOSEN = ("loss-to-queen-and-rook", "avoidable-knight-and-bishop")
LAST = 6
COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by delivery.py on python-chess 1.11.2, never from fisher.
README.md gives the sources and says what each column means."""


class Plays:
    """Every play of a go, and the innermost reduction it falls in."""

    def __init__(self):
        self.nodes, self.stack, self.depth, self.retries, self.now = 0, [], 0, [], None

    def __call__(self, kind, facts):
        if kind == "order" and facts["ply"] == 0:
            self.depth = facts["remaining"]
        elif kind == "play":
            self.nodes += 1
            for held in self.stack:
                held["last"] = self.nodes
                held.setdefault("first", self.nodes)
            self.now = self.nodes
        elif kind == "ask":
            self.stack.append(dict(attempt=facts["attempt"], play=self.now, ply=facts["ply"], depth=self.depth,
                                   remaining=facts["remaining"]))
        elif kind == "answer":
            ended = self.stack.pop()
            if ended["attempt"] == "shorter":
                self.shorter = ended
            elif ended["attempt"] == "full":
                self.retries.append((self.shorter_of.pop(), ended))
        elif kind == "verdict" and facts["why"]:
            self.__dict__.setdefault("shorter_of", []).append(self.shorter)


def derive():
    for name, _, fen in roots():
        if name.removesuffix("-mirrored") not in CHOSEN:
            continue
        board = chess.Board(fen)
        go, plays = model.Go(board, table=model.Table(HASH_16)), Plays()
        go.watch = plays
        go.run(LAST)
        shorter, full = next((shorter, full) for shorter, full in plays.retries if "first" in shorter and "first" in full)
        for where, refused in (("the reduced move itself", shorter["play"]),
                               ("the first play inside the shorter attempt", shorter["first"]),
                               ("the last play inside the shorter attempt", shorter["last"]),
                               ("the first play inside the full attempt", full["first"]),
                               ("the last play inside the full attempt", full["last"])):
            stopped = model.Go(board, table=model.Table(HASH_16), allowance=refused - 1)
            finished = stopped.run(LAST)
            if finished[-1].depth != full["depth"] - 1 or stopped.nodes != refused - 1:
                raise ValueError(f"{name}: play {refused} ends after depth {finished[-1].depth}")
            yield dict(zip(COLUMNS, map(str, (
                f"{name}-{where.replace('the ', '').replace(' ', '-')}", name, fen, f"go nodes {refused - 1}", refused,
                where, shorter["ply"], full["remaining"] + 1, finished[-1].depth, stopped.nodes))))


ACTUAL = ("root fen go root-moves-played root-moves-reduced reductions-at-ply-1 reductions-deeper "
          "first-ply-that-reduces reductions-in-the-exact-search").split()


def actual():
    """Where one finished go reduces. The root itself never does."""
    places = [(name, fen) for name, _, fen in roots()]
    for name, fen in (("knights", KNIGHTS), ("fork", FORK)):
        places += [(name, fen), (name + "-mirrored", mirrored(Question(name, "", fen)).start)]
    for name, fen in places:
        found = {}
        for selective in (True, False):
            counted, played = Counter(), Counter()

            def watch(kind, facts):
                if kind == "move":
                    played[facts["ply"] - 1] += 1
                    counted[facts["ply"] - 1] += facts["reduced"]

            go = model.Go(chess.Board(fen), table=model.Table(HASH_16), selective=selective)
            go.watch = watch
            go.run(LAST)
            found[selective] = played, counted
        played, counted = found[True]
        if counted[0] or sum(found[False][1].values()):
            raise ValueError(f"{name}: {counted}")
        yield dict(zip(ACTUAL, map(str, (
            name, fen, f"go depth {LAST}", played[0], counted[0], counted[1], sum(counted.values()) - counted[1],
            min((ply for ply, count in counted.items() if count), default="-"), sum(found[False][1].values())))))


if __name__ == "__main__":
    write(HERE, "actual-roots.tsv", ACTUAL, list(actual()), COMMENT, "--check" in sys.argv)
    write(HERE, "delivery.tsv", COLUMNS, list(derive()), COMMENT, "--check" in sys.argv)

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

# The reducing position is the parent: its ply, its own R, the line to it and the
# move it searches shorter. The reply is one ply further. The refused play is
# the reduced move itself or a play further down, with a ply of its own.
COLUMNS = ("name root fen go refused-play where reducing-line reducing-position reducing-ply reducing-remaining reduced-move "
           "reply-ply shorter-remaining full-remaining refused-move refused-ply last-finished-depth "
           "last-reported-nodes nodes").split()
CHOSEN = ("loss-to-queen-and-rook", "avoidable-knight-and-bishop")
LAST = 6
COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by delivery.py on python-chess 1.11.2, never from fisher.
README.md gives the sources and says what each column means."""


class Plays:
    """Every play of a go, and the innermost reduction it falls in."""

    def __init__(self):
        self.nodes, self.stack, self.depth, self.retries, self.now = 0, [], 0, [], None
        self.played = {}

    def __call__(self, kind, facts):
        if kind == "order" and facts["ply"] == 0:
            self.depth = facts["remaining"]
        elif kind == "play":
            self.nodes += 1
            for held in self.stack:
                held["last"] = self.nodes
                held.setdefault("first", self.nodes)
            self.now = self.nodes
            self.played[self.nodes] = facts["move"].uci(), facts["ply"]
        elif kind == "ask":
            # The reply is on the board now, so the line ends with the move.
            self.stack.append(dict(attempt=facts["attempt"], play=self.now, ply=facts["ply"], depth=self.depth,
                                   remaining=facts["remaining"], below_null=facts["below_null"],
                                   line=[move.uci() for move in facts["board"].move_stack]))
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
        parent = reducing(name, board, plays, shorter, full)
        for where, refused in (("the reduced move itself", shorter["play"]),
                               ("the first play inside the shorter attempt", shorter["first"]),
                               ("the last play inside the shorter attempt", shorter["last"]),
                               ("the first play inside the full attempt", full["first"]),
                               ("the last play inside the full attempt", full["last"])):
            stopped = model.Go(board, table=model.Table(HASH_16), allowance=refused - 1)
            finished = stopped.run(LAST)
            if finished[-1].depth != full["depth"] - 1 or stopped.nodes != refused - 1:
                raise ValueError(f"{name}: play {refused} ends after depth {finished[-1].depth}")
            if sum(depth.nodes for depth in finished) >= shorter["play"]:
                raise ValueError(f"{name}: play {refused} is not in the unfinished depth")
            move, ply = plays.played[refused]
            itself = refused == shorter["play"]
            if itself != ((move, ply) == (parent["reduced-move"], parent["reply-ply"])) or not itself and ply <= parent["reply-ply"]:
                raise ValueError(f"{name}: play {refused} is {move} at ply {ply}")
            told = dict(parent, name=f"{name}-{where.replace('the ', '').replace(' ', '-')}", root=name, fen=fen,
                        go=f"go nodes {refused - 1}", where=where, nodes=stopped.nodes)
            told |= {"refused-play": refused, "refused-move": move, "refused-ply": ply,
                     "last-finished-depth": finished[-1].depth, "last-reported-nodes": sum(depth.nodes for depth in finished)}
            yield {column: str(told[column]) for column in COLUMNS}


def reducing(name, board, plays, shorter, full):
    """The position that reduces, told from its two attempts. Every number is
    checked against the others and against the line, played again from the root."""
    line, move = shorter["line"][:-1], shorter["line"][-1]
    found = {"reducing-line": " ".join(line), "reducing-ply": len(line), "reducing-remaining": shorter["depth"] - len(line),
             "reduced-move": move, "reply-ply": shorter["ply"], "shorter-remaining": shorter["remaining"],
             "full-remaining": full["remaining"]}
    again = board.copy()
    for step in line:
        again.push_uci(step)
    found["reducing-position"] = again.fen()
    remaining = found["reducing-remaining"]
    allowed = (chess.popcount(again.occupied) > 7 and not again.is_check() and not again.gives_check(chess.Move.from_uci(move))
               and not again.is_capture(chess.Move.from_uci(move)) and remaining >= 3 and len(line) >= 1)
    if (not allowed or shorter["below_null"] or full["line"] != shorter["line"] or full["ply"] != shorter["ply"]
            or full["play"] != shorter["last"] or plays.played[shorter["play"]] != (move, len(line) + 1)
            or found["reply-ply"] != len(line) + 1 or shorter["remaining"] != remaining - 2
            or full["remaining"] != remaining - 1):
        raise ValueError(f"{name}: {found} do not belong together")
    return found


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

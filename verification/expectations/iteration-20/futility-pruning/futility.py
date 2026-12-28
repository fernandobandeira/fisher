"""D216 section 6, futility pruning, on the retained iteration 19 model.

Written for fisher-d4k.4.1 on 2026-12-28, from the decision record, by an author
who writes no verifier, test or production code in iteration 20 (D192). No value
came from fisher, from a measurement or from the audit's own model.

../../iteration-19/model.py stays as it is and is imported. This file adds the
one thing D216 changes: at a position with one ply of remaining depth, a move that
qualifies is answered by the evaluation of the position it reaches and is not
played. `faults` names deliberate departures from that rule, as in the model.
"""

from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
RETAINED = HERE.parents[1] / "iteration-19"
sys.path.insert(0, str(RETAINED))
import model  # noqa: E402

sys.path.insert(0, str(RETAINED))  # model puts other folders first, and some hold a derive.py too.

FEWEST_PIECES = 8
LAST_CLOCK = 98  # At 99 a move that is no pawn move could meet the fifty-move rule.


def after(board, move):
    """The position a move reaches."""
    reached = board.copy(stack=False)
    reached.push(move)
    return reached


def resulting(board, move):
    """E: the evaluation of the position the move reaches, for the mover."""
    return -model.evaluate(after(board, move))


class Search(model.Search):
    """The retained search with D216's rule. `prune=False` is the retained one."""

    def __init__(self, *arguments, prune=True, **settings):
        super().__init__(*arguments, **settings)
        self.prune, self.windows, self.bests = prune, [], []

    def position(self, board, ply, remaining, alpha, beta, previous=()):
        self.windows.append((alpha, beta))
        self.bests.append(-model.INFINITE)  # Read by one wrong form alone, and never before the first move is answered.
        try:
            return super().position(board, ply, remaining, alpha, beta, previous)
        finally:
            self.windows.pop()
            self.bests.pop()

    def position_keeps(self, board, ply, remaining, alpha, beta):
        """Every condition on the position that keeps all its moves played."""
        others = board.occupied_co[board.turn] & ~(board.kings | board.pawns)
        found = [
            ("exact-search", not self.selective),
            ("root", ply == 0),
            ("remaining-depth", remaining != 1 and not (remaining == 2 and "at-remaining-2" in self.faults)),
            ("window", beta - alpha != 1),
            ("beta", abs(beta) > model.ORDINARY - ("beta-12750" in self.faults) or beta < -1000 and "beta-less-1000" in self.faults),
            ("in-check", board.is_check()),
            ("seven-or-fewer", chess.popcount(board.occupied) < FEWEST_PIECES + ("nine-pieces" in self.faults)),
            ("king-and-pawns", not others),
            ("below-a-null-move", self.below_null and "not-below-a-null-move" in self.faults),
            ("shorter-attempt", self.within_shorter and "not-in-a-shorter-attempt" in self.faults),
        ]
        return [name for name, keeps in found if keeps and "futile-no-" + name not in self.faults]

    def move_keeps(self, board, place, entry, alpha, ply):
        """Every condition on the move that keeps it played. `ply` is the reply's."""
        move, faults = entry.move, self.faults
        pawn = board.piece_type_at(move.from_square) == chess.PAWN
        worth, floor = resulting(board, move), alpha
        floor += ("margin-one" in faults) - ("strictly-below" in faults)
        checks = board.gives_check(move)
        if "direct-checks-only" in faults:
            reached = after(board, move)
            checks = bool(reached.attacks(move.to_square) & reached.pieces_mask(chess.KING, reached.turn))
        if "every-castling-checks" in faults:
            checks = checks or board.is_castling(move)
        clock = board.halfmove_clock + ("clock-limit-98" in faults) - ("clock-limit-100" in faults)
        found = [
            ("first", place == 1),
            ("capture", board.is_capture(move)),
            ("promotion", bool(move.promotion)),
            ("gives-check", checks),
            ("clock", clock > LAST_CLOCK and (not pawn or "clock-holds-pawns" in faults)),
            ("evaluation", worth > floor),
            ("killer", "killers-played" in faults and entry.group in (model.KILLER, model.OLDER_KILLER)),
            ("history", "history-played" in faults and entry.group == model.HISTORY),
            ("previous", "previous-played" in faults and entry.previous),
            ("castling", "castling-played" in faults and board.is_castling(move)),
            ("second-occurrence", "second-occurrence-played" in faults and self.draw(after(board, move), ply) == model.SECOND),
            ("losing-by-mate", "played-while-losing-by-mate" in faults and self.bests[-1] < 0 and model.in_mate_band(self.bests[-1])),
            ("third-occurrence", "third-occurrence-played" in faults and self.draw(after(board, move), ply) == model.DRAW),
        ]
        return [name for name, keeps in found if keeps and "futile-no-" + name not in faults], worth

    within_shorter = False

    def move(self, *arguments, **named):
        value, replies = self.answered(*arguments, **named)
        if self.bests:
            self.bests[-1] = max(self.bests[-1], -value.score)
        return value, replies

    def answered(self, board, entry, ply, remaining, floor, beta, narrow, reduced, previous, refused, place=0):
        """`ply` and `remaining` are the reply's: the position in hand is one
        ply sooner and has one more."""
        alpha, high = self.windows[-1] if self.windows else (floor, beta)
        kept = self.position_keeps(board, ply - 1, remaining + 1, alpha, high) if self.prune else ["not-asked"]
        why, worth = (kept, None) if kept else self.move_keeps(board, place, entry, alpha, ply)
        self.tell("kept" if why else "omitted", board=board, move=entry.move, ply=ply, place=place, group=entry.group, why=why,
                  worth=worth, remaining=remaining + 1, window=(alpha, high), below_null=self.below_null,
                  within_shorter=self.within_shorter)
        if why:
            return super().move(board, entry, ply, remaining, floor, beta, narrow, reduced, previous, refused, place)
        if "omission-charged" in self.faults:
            self.nodes += 1
        if "omission-deepens" in self.faults:
            self.deepest = max(self.deepest, ply)
        pawn = board.piece_type_at(entry.move.from_square) == chess.PAWN
        length = 0 if pawn or "omission-without-length" in self.faults else 1
        if "pawn-omission-counts" in self.faults:
            length = 1
        score = alpha if "omission-scores-alpha" in self.faults else worth
        if "omission-ignored" in self.faults:
            score = -model.INFINITE
        origin = model.UNRESOLVED if "omission-without-origin" in self.faults else model.EVALUATION
        return model.Value(-score, length, origin), []

    def tell(self, kind, **facts):
        # A shorter attempt of a late move reduction may hold the position in hand.
        if kind == "ask":
            self.shorter = getattr(self, "shorter", []) + [facts["attempt"] == "shorter"]
            self.within_shorter = any(self.shorter)
        elif kind == "answer":
            self.shorter = self.shorter[:-1]
            self.within_shorter = any(self.shorter)
        super().tell(kind, **facts)


def installed():
    """Puts the rule in place of the retained search in every module of
    ../../iteration-19 that asks model.Search for one."""
    model.Search = Search
    return model


def laid_over(name, read):
    """The rows of a retained table with the cells of successors.tsv laid over
    them. Stops at a cell whose retained value is not the one it replaces."""
    path, there = RETAINED.parent / name, {}
    lines = path.read_text(encoding="utf-8").splitlines()
    numbers = [number for number, line in enumerate(lines, 1) if line.strip() and not line.startswith("#")][1:]
    for cell in read(HERE / "successors.tsv"):
        if cell["file"] == name:
            there.setdefault(int(cell["line"]), []).append(cell)
    if not set(there) <= set(numbers):
        raise ValueError(f"{name} has no row at {set(there) - set(numbers)}")
    found = read(path)
    for number, row in zip(numbers, found, strict=True):
        for cell in there.get(number, ()):
            if row[cell["field"]] != cell["retained"]:
                raise ValueError(f"{name}:{number}: {cell['field']} is {row[cell['field']]}, not {cell['retained']}")
            row[cell["field"]] = cell["successor"]
    return found

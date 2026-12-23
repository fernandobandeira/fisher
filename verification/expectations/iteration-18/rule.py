"""The null-move rule of D202 on python-chess, for the rows of this directory.

Written for fisher-d4k.2.3 on 2026-12-23, from the decisions quoted in
README.md, the glossary and the staged references it names, on python-chess
1.11.2. Nothing here came from fisher, whose search the author did not read
for it. It is an expectation's derivation, not a model of fisher's move order
or windows.

Two questions are asked of a position, always from its side to move's view:

- `score(board, remaining)`: plain minimax to a finite depth. Nothing is pruned
  but by bounds, which cannot change the answer. This is exact search. It is not
  the game's result.
- `Selective.reaches(board, remaining, beta)`: in the window (beta - 1, beta),
  is the answer beta or more when null moves are tried by the rule?

The second question has one answer for every order of the moves only while no
null move is in doubt. One is in doubt when the search after it fails high for
the mover both by a mate, which the rule refuses, and by an ordinary score, which
it takes: the first move tried that is good enough decides which comes back.
`_kinds` finds what can come back. `answer` asks twice, with every doubt settled
for one color and then for the other. A cutoff for a color can only raise its
own answers, so when the two agree every order gives that answer. When they do
not, it says so.

All of this assumes that a search returns the best score it found, and that no
score comes from the transposition table, which may hold one from another depth
or path.

The positions scored are at ply 1 or deeper of a search. A mate score is
MATE less the plies from the position itself, so it is a distance, not a UCI
number.
"""

from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
for folder in ("piece-square-tables", "static-exchange-evaluation"):
    sys.path.insert(0, str(HERE.parent / folder))
import exchange  # noqa: E402
import pesto  # noqa: E402

MATE = 1_000_000
MATES = MATE - 1_000  # a magnitude above this is a mate score
ORDINARY = 12_751  # D202: the greatest magnitude of an ordinary beta
REDUCTION = 3  # D202: "at the remaining depth less 3 in total"
LEAST_REMAINING = 3
MOST_PIECES_FORBIDDEN = 7  # D202, Q3


def in_capture_group(board, move):
    """D142 with D198: a capture whose exchange value is not below zero, or a
    promotion to a queen that takes nothing."""
    if board.is_capture(move):
        return exchange.value(board, move) >= 0
    return move.promotion == chess.QUEEN


def drawn(board, second_after):
    """D119 at a position below the root, and with `second_after` D121: a
    second occurrence when both lie within the last `second_after` plies. D121
    counts only an earlier one after the root, so the plies run from ply 1."""
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return True
    if board.is_insufficient_material() or board.is_repetition(3):
        return True
    return second_after > 3 and board.copy(stack=second_after).is_repetition(2)


def switched(board):
    """The position after a null move, with no earlier position: the other
    color to move, no en passant square, the counters as they were. None in
    check."""
    if board.is_check():
        return None
    after = board.copy(stack=False)
    after.turn = not after.turn
    after.ep_square = None
    return after


def facts(board):
    """What the owner's safeguards read."""
    others = board.occupied_co[board.turn] & ~(board.kings | board.pawns)
    return {
        "pieces": chess.popcount(board.occupied),
        "piece": bool(others),
        "check": board.is_check(),
        "legal": sum(1 for _ in board.legal_moves),
    }


def safeguards(board, below_null=False):
    """The owner's safeguards that forbid a null move here, by name."""
    seen = facts(board)
    names = []
    if seen["pieces"] <= MOST_PIECES_FORBIDDEN:
        names.append("seven-or-fewer")
    if not seen["piece"]:
        names.append("king-and-pawns")
    if seen["check"]:
        names.append("in-check")
    if below_null:
        names.append("below-a-null-move")
    return names


def farther(found):
    """A mate seen from one ply above is one ply farther away."""
    return found - 1 if found > MATES else found + 1 if found < -MATES else found


def nearer(bound):
    """The bound one ply below that `farther` turns back into this one."""
    return bound + 1 if bound > MATES else bound - 1 if bound < -MATES else bound


def play(board, move, low, high, since, second, search):
    """The score of `move`, from the view of the color that plays it."""
    board.push(move)
    if drawn(board, since + 1 if second else 0):
        found = 0
    else:
        found = -farther(search(board, -nearer(high), -nearer(low), since + 1, second))
    board.pop()
    return found


def quiescence(board, low=-MATE - 1, high=MATE + 1, since=0, second=True):
    """D141, D142, D151 and D198: the position at or past the horizon."""
    moves = list(board.legal_moves)
    check = board.is_check()
    if not moves:
        return -MATE if check else 0
    if check:
        best = None
    else:
        best = pesto.evaluate(board)
        if best >= high:
            return best
        moves = [move for move in moves if in_capture_group(board, move)]
    for move in moves:
        floor = low if best is None else max(low, best)
        found = play(board, move, floor, high, since, second, quiescence)
        best = found if best is None else max(best, found)
        if best >= high:
            break
    return best


def answer(board, remaining, alpha, beta, ply=1, below_null=False, second=True):
    """Selective search's answer: "beta" when a null move cuts off, otherwise
    "at least" or "below" beta, or the exact score in a wider window. "either"
    when the order of moves decides."""
    if ply and drawn(board, 0):
        return "at least" if beta <= 0 else "below"
    if beta - alpha != 1:
        if remaining > LEAST_REMAINING:
            raise ValueError("a wider window is asked only where no reply can try a null move")
        found = score(board, remaining)
        return str(found) if alpha < found < beta else "at least" if found >= beta else "below"
    answers = set()
    for favored in chess.COLORS:
        search = Selective(favored, second)
        if not refusals(board, remaining, alpha, beta, ply, below_null) and search.null_cuts(board, remaining, beta):
            answers.add("beta")
        else:
            answers.add("at least" if search.reaches(board, remaining, beta, 0, below_null, ply) else "below")
    return answers.pop() if len(answers) == 1 else "either"


def score(board, remaining, low=-MATE - 1, high=MATE + 1, since=0, second=True):
    """Plain minimax of `board`, a position at ply 1, by exact search. `since`
    counts the plies since it. The draws by rule apply below it, with `second`
    D121 among them."""
    if remaining == 0:
        return quiescence(board, low, high, since, second)
    best = None
    for move in ordered(board):
        floor = low if best is None else max(low, best)
        found = play(board, move, floor, high, since, second, lambda *rest: score(rest[0], remaining - 1, *rest[1:]))
        best = found if best is None else max(best, found)
        if best >= high:
            break
    if best is None:
        return -MATE if board.is_check() else 0
    return best


def ordered(board):
    """Captures first, to finish sooner. No answer depends on it."""
    return sorted(board.legal_moves, key=lambda move: not board.is_capture(move))


def refusals(board, remaining, alpha, beta, ply=1, below_null=False):
    """Every condition of D202 that forbids a null move here. None forbids it
    when the list is empty. The draws by rule are met before this is asked."""
    found = [
        ("root", ply == 0),
        ("remaining-depth", remaining < LEAST_REMAINING),
        ("no-legal-move", not any(board.legal_moves)),
        ("window", beta - alpha != 1),
        ("beta", abs(beta) > ORDINARY),
        ("evaluation", pesto.evaluate(board) < beta),
    ]
    return [name for name, forbids in found if forbids] + safeguards(board, below_null)


def null_score(board, remaining):
    """What a null move leaves its side by exact search: minus the score of the
    position after it at the remaining depth less 3. That position is below the
    root, so the draws by rule come first there too."""
    if board.is_check():
        return None
    after = switched(board)
    return 0 if drawn(after, 0) else -score(after, max(0, remaining - REDUCTION))


ORDINARY_SCORE, MATE_SCORE = "ordinary", "mate"


class Selective:
    """`reaches` with null moves, for one-centipawn windows. A null move in doubt
    cuts off for the color `favored` and not for the other."""

    def __init__(self, favored, second=True):
        self.favored, self.second = favored, second
        self.known = {}

    def reaches(self, board, remaining, beta, since=0, below_null=False, ply=1):
        """Is the answer in the window (beta - 1, beta) beta or more?"""
        if remaining <= 0:
            return quiescence(board, beta - 1, beta, since, self.second) >= beta
        key = None
        if not self.second and board.halfmove_clock + remaining < 90:
            key = (board._transposition_key(), remaining, beta, below_null)
            if key in self.known:
                return self.known[key]
        answer = self._search(board, remaining, beta, since, below_null, ply)
        if key:
            self.known[key] = answer
        return answer

    def _search(self, board, remaining, beta, since, below_null, ply):
        if not refusals(board, remaining, beta - 1, beta, ply, below_null) and self.null_cuts(board, remaining, beta):
            return True
        moves = ordered(board)
        for move in moves:
            if self._move_reaches(board, move, remaining, beta, since, below_null, ply):
                return True
        if moves:
            return False
        return (-MATE if board.is_check() else 0) >= beta

    def _move_reaches(self, board, move, remaining, beta, since, below_null, ply):
        board.push(move)
        if drawn(board, since + 1 if self.second else 0):
            reached = 0 >= beta
        else:
            reached = not self.reaches(board, remaining - 1, nearer(1 - beta), since + 1, below_null, ply + 1)
        board.pop()
        return reached

    def null_cuts(self, board, remaining, beta):
        """Does a null move cut off? Only an ordinary fail high counts."""
        kinds = self.null_kinds(board, remaining, beta)
        return ORDINARY_SCORE in kinds and (len(kinds) == 1 or board.turn == self.favored)

    def null_kinds(self, board, remaining, beta):
        """The kinds of score of beta or more a null move can bring back, or
        none when it brings back less."""
        after, left = switched(board), remaining - REDUCTION
        if drawn(after, 0):
            return {ORDINARY_SCORE} if 0 >= beta else set()
        if self.reaches(after, left, 1 - beta, 0, True):
            return set()
        return self._kinds(after, left, 1 - beta, 0, False)

    def _kinds(self, board, remaining, beta, since, reached):
        """Whether the best score a search returns here can be a mate, an
        ordinary score or either, given that it does or does not reach beta. No
        null move is tried here, below one."""
        moves = list(board.legal_moves)
        if not moves:
            return {MATE_SCORE if board.is_check() else ORDINARY_SCORE}
        if remaining <= 0 and not board.is_check():
            # Standing pat comes first. It cuts off, or is a floor under the rest.
            if not reached or pesto.evaluate(board) >= beta:
                return {ORDINARY_SCORE}
            moves = [move for move in moves if in_capture_group(board, move)]
        found = []
        for move in moves:
            if reached and not self._move_reaches(board, move, remaining, beta, since, True, 1):
                continue
            board.push(move)
            if drawn(board, since + 1 if self.second else 0):
                found.append({ORDINARY_SCORE})
            else:
                found.append(self._kinds(board, remaining - 1, nearer(1 - beta), since + 1, not reached))
            board.pop()
        if reached:  # the first good enough move tried decides
            return set().union(*found)
        # Every move is tried and the best is kept. Being mated is the worst.
        kinds = {ORDINARY_SCORE} if any(ORDINARY_SCORE in one for one in found) else set()
        return kinds | ({MATE_SCORE} if all(MATE_SCORE in one for one in found) else set())

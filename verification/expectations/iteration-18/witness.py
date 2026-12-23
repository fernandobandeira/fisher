"""A second derivation of the rows in cutoff.tsv, mate-behind-a-null-move.tsv,
nodes.tsv, eligibility.tsv, mate-scores.tsv, mate-commands.tsv and
endgame-scores.tsv, written apart from rule.py and derive.py.

    python3 -I -B witness.py           # exit 1 at the first disagreement

It shares with them python-chess, the PeSTO tables and the exchange values, and
nothing else. It reads positions as text, so a null move here is a change of
the FEN's side to move and en passant field. Exact scores are those of
../halfmove-clock-reuse/reference.py, which prunes nothing, and are compared
where the remaining depth is at most 3 (4 with few moves). Deeper ones are
bracketed: the answer is at least S and not at least S + 1.

Below a null move `returned` gives every score a search can bring back, for all
orders of the moves at once. A null move whose scores are all ordinary cuts off,
one whose scores are all mates does not, and one that has both is in doubt: the
answer is then the set of both, and no row of cutoff.tsv may rest on such a set.

The node rows are counted by a walk that yields each node as it enters it, so a
limit stops the walk itself.
"""

from pathlib import Path
from itertools import islice
import random
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "halfmove-clock-reuse"))
import reference as staged  # noqa: E402

REFERENCE = staged.REFERENCE
MATE = REFERENCE.MATE
YES, NO, EITHER = frozenset({True}), frozenset({False}), frozenset({True, False})


def rows(name):
    lines = [line for line in (HERE / name).read_text().splitlines() if not line.startswith("#")]
    header = lines[0].split("\t")
    return [dict(zip(header, line.split("\t"))) for line in lines[1:]]


def counted(fen):
    """Pieces on the board, and whether the side to move has one that is
    neither king nor pawn, from the FEN's text."""
    placement, side = fen.split()[:2]
    letters = [letter for letter in placement if letter.isalpha()]
    own = [letter for letter in letters if letter.isupper() == (side == "w")]
    return len(letters), any(letter.lower() in "nbrq" for letter in own)


def after_null_move(fen):
    fields = fen.split()
    fields[1] = "b" if fields[1] == "w" else "w"
    fields[3] = "-"
    return " ".join(fields)


def number(text):
    """A score column's number: MATE less the plies for a mate."""
    if text.startswith("mate"):
        kind, _, plies, _ = text.split("-")
        return MATE - int(plies) if kind == "mates" else int(plies) - MATE
    return int(text)


class Answers:
    """Which answers "at least beta" can have, for one-centipawn windows. Mate
    scores count plies from the position asked about, along the path."""

    def __init__(self, selective, sooner=4, takes_mates=False):
        # `takes_mates` is the wrong rule that mate_alone() asks about.
        self.takes_mates = takes_mates
        # Answers are kept for a position whose halfmove clock is under
        # `sooner`. With 1, nothing before it can repeat. With 4, only a third
        # occurrence that needs five more reversible plies could, and derive.py,
        # which keeps nothing that depends on the path, agrees on every row.
        self.selective, self.sooner, self.known = selective, sooner, {}

    def at(self, board, remaining, beta, ply=0, below=False, asked=True, tries=True):
        if not asked and REFERENCE.drawn_by_rule(board):
            return YES if 0 >= beta else NO
        if remaining == 0:
            return YES if REFERENCE.past_the_horizon(board, ply)[0] >= beta else NO
        key = (board.fen(), remaining, beta, ply, below, tries)
        if board.halfmove_clock < self.sooner and key in self.known:
            return self.known[key]
        found = self.search(board, remaining, beta, ply, below, tries)
        if board.halfmove_clock < self.sooner:
            self.known[key] = found
        return found

    def search(self, board, remaining, beta, ply, below, tries):
        moves = list(board.legal_moves)
        if not moves:
            return YES if (ply - MATE if board.is_check() else 0) >= beta else NO
        possible = NO
        if self.selective and tries and not below and remaining >= 3 and -12_751 <= beta <= 12_751 and not board.is_check():
            pieces, has_piece = counted(board.fen())
            if pieces >= 8 and has_piece and REFERENCE.evaluation(board) >= beta:
                other = chess.Board(after_null_move(board.fen()))
                scores = {-score for score in returned(other, remaining - 3, 1 - beta, ply)}
                if max(scores) >= beta:
                    ordinary = {score <= 12_751 or self.takes_mates for score in scores}
                    if ordinary == {True}:
                        return YES
                    if len(ordinary) == 2:
                        possible = EITHER
        for move in moves:
            board.push(move)
            reply = self.at(board, remaining - 1, 1 - beta, ply + 1, below, False)
            board.pop()
            if reply == NO:
                return YES
            if reply == EITHER:
                possible = EITHER
        return possible


RETURNED = {}


def returned(board, remaining, beta, ply, below_root=True):
    """Every score that a search of the window (beta - 1, beta), which keeps the
    best score found and stops at beta, can return for some order of the moves.
    Exact search, with the draws of D119."""
    if below_root and REFERENCE.drawn_by_rule(board):
        return {0}
    key = (board.fen(), remaining, beta, ply)
    if board.halfmove_clock < 4 and key in RETURNED:
        return RETURNED[key]
    found = _returned(board, remaining, beta, ply)
    if board.halfmove_clock < 4:
        RETURNED[key] = found
    return found


def _returned(board, remaining, beta, ply):
    check, moves = board.is_check(), list(board.legal_moves)
    if not moves:
        return {ply - MATE if check else 0}
    floor = None
    if remaining == 0 and not check:
        floor = REFERENCE.evaluation(board)
        if floor >= beta:
            return {floor}
        moves = [
            move for move in moves if REFERENCE.in_capture_group(board, move)
            and (not board.is_capture(move) or REFERENCE.exchange.value(board, move) >= 0)
        ]
    low, high = [] if floor is None else [{floor}], set()
    for move in moves:
        board.push(move)
        scores = {-score for score in returned(board, max(0, remaining - 1), 1 - beta, ply + 1)}
        board.pop()
        if min(scores) >= beta:
            high |= scores
        elif max(scores) < beta:
            low.append(scores)
        else:
            raise SystemExit(f"{board.fen()}: {move} is on both sides of {beta}")
    if high:  # the first of them tried comes back
        return high
    return {top for top in set().union(*low) if all(min(scores) <= top for scores in low)}


def cutoffs():
    asked = 0
    for row in rows("cutoff.tsv"):
        if row["start"] == "-":
            board = chess.Board(row["fen"])
        else:
            board = chess.Board(row["start"])
            for move in row["earlier-moves"].split():
                board.push_uci(move)
        remaining, alpha, beta, ply = int(row["remaining"]), number(row["alpha"]), number(row["beta"]), int(row["ply"])
        same(row, "fen", board.fen())
        same(row, "pieces", str(counted(row["fen"])[0]))
        same(row, "evaluation", str(REFERENCE.evaluation(board)))
        same(row, "after-null-move", "none" if board.is_check() else after_null_move(row["fen"]))
        plain = Answers(False)
        by_rule = ply > 0 and REFERENCE.drawn_by_rule(board)
        exact = number(row["exact-score"])
        if by_rule:
            same(row, "exact-score", "0")
        else:
            within(row, plain, board, remaining, exact)
        if not board.is_check():
            other = chess.Board(after_null_move(row["fen"]))
            if REFERENCE.drawn_by_rule(other):
                same(row, "null-move-score", "0")
            else:
                within(row, plain, other, max(0, remaining - 3), -number(row["null-move-score"]))
        expected = str(exact) if alpha < exact < beta else "at least" if exact >= beta else "below"
        same(row, "exact-search", expected)
        if beta - alpha == 1:
            found = Answers(True).at(board, remaining, beta, 0, row["below-a-null-move"] == "yes", not by_rule, tries=ply > 0)
            same(row, "selective-search", {YES: "at least", NO: "below"}.get(found, "either"))
        else:
            # No null move here, and none below: the replies have a remaining
            # depth under 3.
            if remaining > 3:
                raise SystemExit(f"{row['id']}: not covered")
            same(row, "selective-search", expected)
        same(row, "cutoff-score", row["beta"] if row["null-move"] == "cuts off" else "-")
        asked += 1
    return asked


def hidden_mates():
    """Every answer after the only reply, and what can come back."""
    asked, wrong = 0, set()
    for row in rows("mate-behind-a-null-move.tsv"):
        board, beta = chess.Board(row["fen"]), int(row["beta"])
        same(row, "evaluation", str(REFERENCE.evaluation(board)))
        same(row, "after-null-move", after_null_move(row["fen"]))
        after = chess.Board(row["after-null-move"])
        same(row, "only-reply", " ".join(move.uci() for move in after.legal_moves))
        after.push_uci(row["only-reply"])
        listed = {other["answer"] for other in rows("mate-behind-a-null-move.tsv") if other["fen"] == row["fen"]}
        if listed != {move.uci() for move in after.legal_moves}:
            raise SystemExit(f"{row['id']}: the answers are {listed}")
        after.push_uci(row["answer"])
        score = -REFERENCE.negamax(after, 0, 2)[0]
        same(row, "score", str(score) if abs(score) <= 12_751 else f"mates-in-{MATE - score}-plies")
        same(row, "reaches-beta", "yes" if score >= beta else "no")
        within(row, Answers(False), board, 5, int(row["exact-score"]))
        scores = {-found for found in returned(chess.Board(row["after-null-move"]), 2, 1 - beta, 0)}
        same(row, "comes-back", ",".join(sorted({"ordinary" if found <= 12_751 else "mate" for found in scores})))
        found = Answers(True).at(board, 5, beta)
        same(row, "selective-search", {YES: "at least", NO: "below"}.get(found, "either"))
        if row["selective-search"] == "below" and Answers(True, takes_mates=True).at(board, 5, beta) == YES:
            wrong.add(row["id"])
        asked += 1
    return asked, wrong


def within(row, plain, board, remaining, score):
    """The exact score, by plain minimax or between two answers."""
    if remaining <= 3 or (remaining == 4 and board.legal_moves.count() < 7):
        found = REFERENCE.negamax(board, remaining, 0)[0]
        if found != score:
            raise SystemExit(f"{row['id']}: {board.fen()} at {remaining} scores {found}, not {score}")
    elif (plain.at(board, remaining, score), plain.at(board, remaining, score + 1)) != (YES, NO):
        raise SystemExit(f"{row['id']}: {board.fen()} at {remaining} does not score {score}")


def same(row, column, found):
    if row[column] != found:
        raise SystemExit(f"{row['id']}: {column} is {row[column]}, and {found} here")


def eligibility():
    asked = 0
    for row in rows("eligibility.tsv"):
        if row["start"] != "-":
            board = chess.Board(row["start"])
            for move in row["earlier-moves"].split():
                board.push_uci(move)
            same(row, "fen", board.fen())
        terminal = {"yes": "checkmate", "no": "stalemate"}[row["in-check"]] if row["legal-moves"] == "0" else "no"
        same(row, "terminal", terminal)
        pieces, has_piece = counted(row["fen"])
        same(row, "side", row["fen"].split()[1])
        same(row, "pieces", str(pieces))
        same(row, "piece-besides-king-and-pawns", "yes" if has_piece else "no")
        forbids = [name for name, on in (
            ("seven-or-fewer", pieces < 8), ("king-and-pawns", not has_piece), ("in-check", row["in-check"] == "yes"),
        ) if on]
        same(row, "forbidden-by", ",".join(forbids) or "none")
        asked += 1
    return asked


def entered(board, remaining, beta, ply, shuffled):
    """Yields the ply of each node as it is entered, and returns whether the
    score is at least beta."""
    quiet = remaining == 0 and not board.is_check()
    if quiet and REFERENCE.evaluation(board) >= beta:
        return True
    moves = [move for move in board.legal_moves if not quiet or REFERENCE.in_capture_group(board, move)]
    shuffled.shuffle(moves)
    for move in moves:
        yield ply + 1
        board.push(move)
        reached = yield from entered(board, max(0, remaining - 1), 1 - beta, ply + 1, shuffled)
        board.pop()
        if not reached:
            return True
    return False


def nodes():
    """Walks the replies in 50 shuffled orders for each limit and each way to
    count the null move, and stops the walk at the limit."""
    asked, shuffled = 0, random.Random(18)
    kinds = {"": (0, 0), "extra-ply-": (0, 1), "extra-node-": (1, 0), "as-a-move-": (1, 1)}

    def walk(row, limit, node, ply):
        def steps():
            if node:
                yield ply
            board = chess.Board(row["after-null-move"])
            if (yield from entered(board, int(row["remaining"]) - 3, 1 - int(row["beta"]), ply, shuffled)):
                raise SystemExit(f"{row['id']}: a reply refutes the null move")

        going = steps()
        plies = list(islice(going, limit))
        # With the limit spent, one more node is asked for and refused.
        finishes = next(going, None) is None
        return str(len(plies)), "yes" if finishes else "no", f"+{max(plies, default=0)}"

    limits = {}
    for row in rows("nodes.tsv"):
        same(row, "after-null-move", after_null_move(row["fen"]))
        limit = None if row["node-limit"] == "none" else int(row["node-limit"])
        limits.setdefault((row["id"], int(row["replies"])), []).append(limit)
        found = {}
        for kind, (node, ply) in kinds.items():
            seen = {walk(row, limit, node, ply) for _ in range(50)}
            if len(seen) != 1:
                raise SystemExit(f"{row['id']}: the orders give {seen}")
            found[kind] = seen.pop()
            for column, value in zip(("nodes", "finishes", "deepest-ply"), found[kind]):
                same(row, kind + column, value)
            if kind:
                shows = [column for column, right, wrong in zip(("nodes", "finishes", "deepest-ply"), found[""], found[kind]) if right != wrong]
                same(row, kind + "shows-in", ",".join(shows) or "-")
        if limit is None:
            same(row, "replies", found[""][0])
        asked += 1
    for (name, replies), given in limits.items():
        if given != [None, *range(replies + 2)]:
            raise SystemExit(f"{name}: the limits are {given}")
    return asked


def mate_scores(deepest):
    """Every root move at the depths up to `deepest`, by plain minimax."""
    fens, asked = {row["id"]: row["fen"] for row in rows("mates.tsv")}, 0
    wanted = {}
    for row in rows("mate-scores.tsv"):
        wanted.setdefault((row["id"], int(row["depth"])), {})[row["move"]] = row["score"]
    for (name, depth), expected in wanted.items():
        if depth <= deepest:
            found = {move: score for score, move, _ in staged.scores(fens[name], depth)}
            if found != expected:
                raise SystemExit(f"{name} at depth {depth}: {found}")
            asked += len(found)
    return asked


def mate_commands():
    """Every go mate row from the scores of mate-scores.tsv: a search ends after
    the first finished depth whose first variation has a mate within the limit."""
    scores, asked, sooner = {}, 0, set()
    for row in rows("mate-scores.tsv"):
        scores.setdefault(row["id"], {}).setdefault(int(row["depth"]), []).append((row["move"], row["score"]))
    for row in rows("mate-commands.tsv"):
        words = row["command"].split()
        if words[1] != "mate":
            continue
        limit, last = int(words[2]), int(words[4]) if "depth" in words else 99
        within = {
            depth: [score for _, score in listed if score.startswith("mate") and abs(int(score.split()[1])) <= limit]
            for depth, listed in scores[row["id"]].items() if depth <= last
        }
        first = [depth for depth in within if scores[row["id"]][depth][0][1] in within[depth]]
        same(row, "last-depth", str(first[0] if first else last))
        same(row, "report", scores[row["id"]][first[0]][0][1] if first else "-")
        if row["multipv"] != "1":
            same(row, "multipv", str(len(scores[row["id"]][1])))
            at_any = next(depth for depth in within if within[depth])
            same(row, "any-place-would-stop-at", str(at_any))
            listed = [f"{move} {score}" for move, score in scores[row["id"]][at_any] if score in within[at_any]]
            same(row, "lower-mate", ",".join(listed))
            if at_any >= int(row["last-depth"]):
                raise SystemExit(f"{row['id']}: a lower place stops no sooner")
            sooner.add(row["id"])
        asked += 1
    return asked, len(sooner)


def second_occurrences(ask):
    """Runs `ask` with the second occurrence after the root scored as a draw
    (D121), which the reference leaves out. Returns its result and how many
    repeated positions were met."""
    by_rule, repeated = REFERENCE.drawn_by_rule, []

    def drawn(board):
        if by_rule(board):
            return True
        # The position after the root move is the first that counts.
        name, earlier = " ".join(board.fen().split()[:4]), board.copy()
        while len(earlier.move_stack) > 1:
            earlier.pop()
            if " ".join(earlier.fen().split()[:4]) == name:
                repeated.append(name)
                return True
        return False

    REFERENCE.drawn_by_rule = drawn
    try:
        return ask(), len(repeated)
    finally:
        REFERENCE.drawn_by_rule = by_rule


def at_least(plain, fen, move, depth, value):
    """Is the exact score of a root move `value` or more? The reply's side to
    move is asked, one ply below the root."""
    board = chess.Board(fen)
    board.push_uci(move)
    return plain.at(board, depth - 1, 1 - value, 1, False, False) == NO


def deeper_mate_scores(deepest):
    """The rest, each between two answers."""
    fens, asked = {row["id"]: row["fen"] for row in rows("mates.tsv")}, 0
    for row in rows("mate-scores.tsv"):
        depth = int(row["depth"])
        if depth <= deepest:
            continue
        kind, value = row["score"].split()
        plain, value = Answers(False, sooner=1), int(value)
        if kind == "mate":
            value = MATE - (2 * value - 1) if value > 0 else -MATE - 2 * value
        if [at_least(plain, fens[row["id"]], row["move"], depth, value + more) for more in (0, 1)] != [True, False]:
            raise SystemExit(f"{row['id']}: {row['move']} at depth {depth} is not {row['score']}")
        asked += 1
    return asked


def endgame_scores():
    """The best move's score, and the best of the others, between answers.
    With the draws of D119 alone, so that D121 is seen to change none."""
    fens, asked = {row["id"]: row["fen"] for row in rows("endgames.tsv")}, 0
    for row in rows("endgame-scores.tsv"):
        fen, depth, plain = fens[row["id"]], int(row["depth"]), Answers(False)
        best, others = number(row["score"]), number(row["next-best-score"])
        moves = [move.uci() for move in chess.Board(fen).legal_moves if move.uci() != row["best-move"]]
        reached = [at_least(plain, fen, move, depth, others) for move in moves]
        above = [at_least(plain, fen, move, depth, others + 1) for move in moves]
        first = [at_least(plain, fen, row["best-move"], depth, best + more) for more in (0, 1)]
        if best <= others or first != [True, False] or not any(reached) or any(above):
            raise SystemExit(f"{row['id']}: not so at depth {depth}")
        asked += 1
    return asked


if __name__ == "__main__":
    print(f"python-chess {chess.__version__}, Python {sys.version.split()[0]}")
    print(f"eligibility.tsv: {eligibility()} rows agree")
    print(f"nodes.tsv: {nodes()} rows agree, each in 50 orders")
    asked, wrong = hidden_mates()
    print(f"mate-behind-a-null-move.tsv: {asked} rows agree. Taking the mate changes {', '.join(sorted(wrong))}")
    print(f"cutoff.tsv: {cutoffs()} rows agree", flush=True)
    print(f"mate-scores.tsv: {mate_scores(3)} rows agree, at depths 1 to 3", flush=True)
    asked, repeated = second_occurrences(lambda: deeper_mate_scores(3))
    print(f"mate-scores.tsv: {asked} deeper rows agree, with {repeated} repeated positions met", flush=True)
    print("mate-commands.tsv: {} go mate rows agree, and at {} roots a lower place would stop sooner".format(*mate_commands()), flush=True)
    print(f"endgame-scores.tsv: {endgame_scores()} rows agree")

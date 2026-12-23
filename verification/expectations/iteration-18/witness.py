"""A second derivation of the rows in cutoff.tsv, nodes.tsv, eligibility.tsv
and mate-scores.tsv, written apart from rule.py and derive.py.

    python3 -I -B witness.py           # exit 1 at the first disagreement

It shares with them python-chess, the PeSTO tables and the exchange values, and
nothing else. It reads positions as text, so a null move here is a change of
the FEN's side to move and en passant field. Exact scores are those of
../halfmove-clock-reuse/reference.py, which prunes nothing, and are compared
where the remaining depth is at most 3 (4 with few moves). Deeper ones are
bracketed: the answer is at least S and not at least S + 1.

An answer here is the set of answers the rule allows. The rule takes only an
ordinary fail high from a null move, and whether a search below one returns the
ordinary bound or the mate behind it depends on the order it tries moves in.
Where it could be either, the set has both. No row may rest on such a set.
"""

from pathlib import Path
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

    def __init__(self, selective, sooner=4):
        # A position whose halfmove clock is under `sooner` cannot rest on the
        # moves before it, so its answers are kept.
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
                replies = self.at(other, remaining - 3, 1 - beta, ply, True)
                if replies == NO:
                    # Below a null move no other is tried, so this is exact.
                    behind = -(REFERENCE.past_the_horizon(other, ply)[0] if remaining == 3 else self.exact(other, remaining - 3, ply))
                    if behind <= 12_751:
                        return YES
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

    def exact(self, board, remaining, ply):
        """The exact score, by halving the range the answers leave."""
        low, high = -MATE, MATE
        while low < high:
            middle = (low + high + 1) // 2
            if self.at(board, remaining, middle, ply, True, True) == YES:
                low = middle
            else:
                high = middle - 1
        return low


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
            within(row, plain, chess.Board(after_null_move(row["fen"])), max(0, remaining - 3), -number(row["null-move-score"]))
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


def nodes():
    """Plays the replies in 200 shuffled orders and counts what is entered."""
    asked, shuffled = 0, random.Random(18)

    def enter(board, remaining, beta, ply):
        """(at least beta, nodes, deepest ply) of a search that stops at beta."""
        if remaining == 0 and not board.is_check() and REFERENCE.evaluation(board) >= beta:
            return True, 0, ply
        moves = list(board.legal_moves)
        if remaining == 0 and not board.is_check():
            moves = [move for move in moves if REFERENCE.in_capture_group(board, move)]
        shuffled.shuffle(moves)
        count, deepest = 0, ply
        for move in moves:
            board.push(move)
            reached, below, deep = enter(board, max(0, remaining - 1), 1 - beta, ply + 1)
            board.pop()
            count, deepest = count + 1 + below, max(deepest, deep)
            if not reached:
                return True, count, deepest
        return False, count, deepest

    for row in rows("nodes.tsv"):
        remaining, beta = int(row["remaining"]), int(row["beta"])
        same(row, "after-null-move", after_null_move(row["fen"]))
        seen = {enter(chess.Board(row["after-null-move"]), remaining - 3, 1 - beta, 0) for _ in range(200)}
        if len(seen) != 1:
            raise SystemExit(f"{row['id']}: the orders give {seen}")
        reached, count, deepest = seen.pop()
        if reached:
            raise SystemExit(f"{row['id']}: a reply refutes the null move")
        limit = None if row["node-limit"] == "none" else int(row["node-limit"])
        for columns, all_nodes, extra in (
            (("nodes", "finishes", "deepest-ply"), count, 0),
            (("null-move-charged-nodes", "null-move-charged-finishes", "null-move-counted-deepest-ply"), count + 1, 1),
        ):
            same(row, columns[0], str(all_nodes if limit is None or limit > all_nodes else limit))
            same(row, columns[1], "no" if limit is not None and limit < all_nodes else "yes")
            same(row, columns[2], f"+{deepest + extra}")
        same(row, "replies", str(count))
        asked += 1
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


def deeper_mate_scores(deepest):
    """The rest, each between two answers, with the second occurrence after the
    root scored as a draw (D121), which the reference leaves out."""
    fens, asked = {row["id"]: row["fen"] for row in rows("mates.tsv")}, 0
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
        for row in rows("mate-scores.tsv"):
            depth = int(row["depth"])
            if depth <= deepest:
                continue
            board = chess.Board(fens[row["id"]])
            board.push_uci(row["move"])
            kind, value = row["score"].split()
            plain, value = Answers(False, sooner=1), int(value)
            if kind == "mate":
                value = MATE - (2 * value - 1) if value > 0 else -MATE - 2 * value
            # The reply's side to move asks, one ply below the root.
            if (plain.at(board, depth - 1, -value, 1, False, False), plain.at(board, depth - 1, 1 - value, 1, False, False)) != (YES, NO):
                raise SystemExit(f"{row['id']}: {row['move']} at depth {depth} is not {row['score']}")
            asked += 1
    finally:
        REFERENCE.drawn_by_rule = by_rule
    return asked, len(repeated)


if __name__ == "__main__":
    print(f"python-chess {chess.__version__}, Python {sys.version.split()[0]}")
    print(f"eligibility.tsv: {eligibility()} rows agree")
    print(f"nodes.tsv: {nodes()} rows agree, each in 200 orders")
    print(f"cutoff.tsv: {cutoffs()} rows agree", flush=True)
    print(f"mate-scores.tsv: {mate_scores(3)} rows agree, at depths 1 to 3", flush=True)
    print("mate-scores.tsv: {} deeper rows agree, with {} repeated positions met".format(*deeper_mate_scores(3)))

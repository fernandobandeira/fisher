"""A second derivation of every value of this directory, with no chess library.

Written for fisher-d4k.1.1 on 2026-12-17. It imports nothing but the Python
standard library and reads no other script here: its own board, legal moves,
evaluation, exchange value and minimax, from the rules of chess, README.md and
the numbers of ../piece-square-tables/pesto.tsv. derive.py compares its
answers with python-chess, ../static-exchange-evaluation/exchange.py and
../searchmoves/reference.py. Nothing here came from fisher.

    python3 -I witness.py '<fen>' <depth>     # every root move and its score

It does not castle, so it refuses a position with castling rights.

A square is a number: a1 is 0, b1 is 1, a2 is 8 and h8 is 63. White pieces are
the letters PNBRQK and Black pieces pnbrqk.
"""

from pathlib import Path
import sys

TABLES = Path(__file__).resolve().parent.parent / "piece-square-tables" / "pesto.tsv"
CHECKMATE = 1_000_000
EXCHANGE = {"p": 100, "n": 300, "b": 300, "r": 500, "q": 900, "k": 0}
DIAGONALS = ((1, 1), (1, -1), (-1, 1), (-1, -1))
STRAIGHTS = ((1, 0), (-1, 0), (0, 1), (0, -1))
JUMPS = ((1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1))
LINES = {"b": DIAGONALS, "r": STRAIGHTS, "q": DIAGONALS + STRAIGHTS}


def steps(square, directions, reach):
    """For each direction, the squares from `square` on, at most `reach`."""
    for file_step, rank_step in directions:
        line = []
        file, rank = square % 8 + file_step, square // 8 + rank_step
        while 0 <= file < 8 and 0 <= rank < 8 and len(line) < reach:
            line.append(rank * 8 + file)
            file, rank = file + file_step, rank + rank_step
        yield line


def name(square):
    return "abcdefgh"[square % 8] + str(square // 8 + 1)


def text(move):
    origin, target, promotion = move
    return name(origin) + name(target) + promotion


class Position:
    def __init__(self, squares, white, passed):
        self.squares = squares  # 64 letters, "." for an empty square
        self.white = white  # whether White moves
        self.passed = passed  # the square a pawn just passed over, or None

    @classmethod
    def read(cls, fen):
        board, color, castling, passed = fen.split()[:4]
        if castling != "-":
            raise SystemExit(f"{fen}: castling rights are not handled")
        ranks = []
        for rank in board.split("/"):
            ranks.append("".join("." * int(c) if c.isdigit() else c for c in rank))
        squares = list("".join(reversed(ranks)))
        target = None if passed == "-" else "abcdefgh".index(passed[0]) + 8 * (int(passed[1]) - 1)
        return cls(squares, color == "w", target)

    def mine(self, piece, white=None):
        white = self.white if white is None else white
        return piece != "." and piece.isupper() == white

    def attacked(self, square, by_white):
        """Whether a piece of that color attacks `square`, pinned or not."""
        def holds(target, kinds):
            piece = self.squares[target]
            return self.mine(piece, by_white) and piece.lower() in kinds
        behind = -1 if by_white else 1  # A pawn attacks from the rank behind.
        if any(holds(t, "p") for line in steps(square, ((-1, behind), (1, behind)), 1) for t in line):
            return True
        if any(holds(t, "n") for line in steps(square, JUMPS, 1) for t in line):
            return True
        if any(holds(t, "k") for line in steps(square, DIAGONALS + STRAIGHTS, 1) for t in line):
            return True
        for directions, kinds in ((DIAGONALS, "bq"), (STRAIGHTS, "rq")):
            for line in steps(square, directions, 7):
                first = next((t for t in line if self.squares[t] != "."), None)
                if first is not None and holds(first, kinds):
                    return True
        return False

    def in_check(self, white=None):
        white = self.white if white is None else white
        return self.attacked(self.squares.index("K" if white else "k"), not white)

    def play(self, move):
        origin, target, promotion = move
        squares = list(self.squares)
        piece = squares[origin]
        squares[origin] = "."
        if piece in "Pp" and target == self.passed:
            squares[target - 8 if self.white else target + 8] = "."
        squares[target] = piece
        if promotion:
            squares[target] = promotion.upper() if self.white else promotion
        passed = (origin + target) // 2 if piece in "Pp" and abs(origin - target) == 16 else None
        return Position(squares, not self.white, passed)

    def reaches(self):
        """Every move that is legal but for leaving the king attacked."""
        for origin, piece in enumerate(self.squares):
            if not self.mine(piece):
                continue
            kind = piece.lower()
            if kind == "p":
                yield from self.pawn_moves(origin)
                continue
            if kind == "n":
                lines = steps(origin, JUMPS, 1)
            elif kind == "k":
                lines = steps(origin, DIAGONALS + STRAIGHTS, 1)
            else:
                lines = steps(origin, LINES[kind], 7)
            for line in lines:
                for target in line:
                    if self.squares[target] == ".":
                        yield origin, target, ""
                        continue
                    if not self.mine(self.squares[target]):
                        yield origin, target, ""
                    break

    def pawn_moves(self, origin):
        forward = 1 if self.white else -1
        targets = []
        one = origin + 8 * forward
        if self.squares[one] == ".":
            targets.append(one)
            if origin // 8 == (1 if self.white else 6) and self.squares[one + 8 * forward] == ".":
                targets.append(one + 8 * forward)
        for line in steps(origin, ((-1, forward), (1, forward)), 1):
            for target in line:
                piece = self.squares[target]
                if target == self.passed or (piece != "." and not self.mine(piece)):
                    targets.append(target)
        for target in targets:
            for promotion in "qrbn" if target // 8 in (0, 7) else ("",):
                yield origin, target, promotion

    def legal(self):
        return [move for move in self.reaches() if not self.play(move).in_check(self.white)]

    def takes(self, move):
        origin, target, _ = move
        return self.squares[target] != "." or (self.squares[origin] in "Pp" and target == self.passed)

    def too_little_material(self):
        """Neither color can checkmate: kings alone, kings and one minor
        piece, or kings and bishops that all stand on one color of square."""
        rest = [(piece.lower(), (square % 8 + square // 8) % 2)
                for square, piece in enumerate(self.squares) if piece not in ".Kk"]
        return (not rest or (len(rest) == 1 and rest[0][0] in "nb")
                or all(kind == "b" for kind, _ in rest) and len({shade for _, shade in rest}) == 1)

    def key(self):
        return "".join(self.squares), self.white, self.passed


def read_tables():
    """(opening and endgame worth of each piece on each square, weights, cap)"""
    base, entries, weights, cap = {}, {}, {}, None
    letters = {"pawn": "p", "knight": "n", "bishop": "b", "rook": "r", "queen": "q", "king": "k"}
    for line in TABLES.read_text().splitlines():
        fields = line.split("\t")
        if fields[0] == "value":
            base[fields[1], letters[fields[2]]] = int(fields[3])
        elif fields[0] == "table":
            for file, entry in enumerate(fields[4:]):
                entries[fields[1], letters[fields[2]], (int(fields[3]) - 1) * 8 + file] = int(entry)
        elif fields[0] == "weight":
            weights[letters[fields[1]]] = int(fields[2])
        elif fields[0] == "maximum":
            cap = int(fields[1])
    worth = {key: base[key[:2]] + entry for key, entry in entries.items()}
    return worth, weights, cap


WORTH, WEIGHTS, CAP = read_tables()


def evaluation(position):
    """PeSTO's evaluation for the side to move."""
    totals = {"opening": 0, "endgame": 0}
    phase = 0
    for square, piece in enumerate(position.squares):
        if piece == ".":
            continue
        kind, white = piece.lower(), piece.isupper()
        seen = square if white else (7 - square // 8) * 8 + square % 8
        for part in totals:
            worth = WORTH[part, kind, seen]
            totals[part] += worth if white == position.white else -worth
        phase += WEIGHTS[kind]
    phase = min(phase, CAP)
    mixed = totals["opening"] * phase + totals["endgame"] * (CAP - phase)
    return mixed // CAP if mixed >= 0 else -(-mixed // CAP)


def exchange_value(position, move):
    """The material the capture `move` wins or loses on its square, as a
    recursion over who takes next, not a list of captures."""
    origin, target, promotion = move
    taken = position.squares[target].lower()
    won = EXCHANGE["p"] if taken == "." else EXCHANGE[taken]
    if promotion:
        won += EXCHANGE[promotion] - EXCHANGE["p"]
    after = position.play(move)
    answers = [m for m in after.legal() if m[1] == target and m[2] in ("", "q")]
    if not answers:
        return won
    cheapest = min(answers, key=lambda m: (EXCHANGE[after.squares[m[0]].lower()] or 10_000, m[0]))
    return won - max(0, exchange_value(after, cheapest))


def tried(position, remaining):
    """The moves the rule of README.md keeps at `position`, in no order, and
    the captures it leaves out."""
    legal = position.legal()
    if remaining > 0 or position.in_check():
        return legal, []
    kept, left_out = [], []
    for move in legal:
        if position.takes(move):
            (left_out if exchange_value(position, move) < 0 else kept).append(move)
        elif move[2] == "q":
            kept.append(move)
    return kept, left_out


def score(position, remaining, ply, reached, also=None, without=None):
    """Plain minimax for the side to move at `position`, `ply` plies below the
    root, nothing cut off. `reached` holds every position from the root on.
    `also` and `without` are (path, move): one more move tried, or one move
    not tried, at the position that path leads to."""
    path = tuple(reached[1])
    keys = reached[0]
    if ply > 0:
        if position.too_little_material() or keys.count(position.key()) >= 2:
            return 0
    legal = position.legal()
    if not legal:
        return -(CHECKMATE - ply) if position.in_check() else 0
    moves, _ = tried(position, remaining)
    if also and also[0] == path:
        moves = moves + [also[1]]
    if without and without[0] == path:
        moves = [move for move in moves if move != without[1]]
    scores = [] if remaining > 0 or position.in_check() else [evaluation(position)]
    for move in moves:
        after = position.play(move)
        below = ([*keys, after.key()], [*path, move])
        scores.append(-score(after, max(remaining - 1, 0), ply + 1, below, also, without))
    # With its only evasion taken out by `without`, a position in check is lost.
    return max(scores, default=-(CHECKMATE - ply))


def root_score(fen, depth, only=None, also=None, without=None):
    """The root's score, or with `only` the score of that one root move."""
    position = Position.read(fen)
    if only is None:
        return score(position, depth, 0, ([position.key()], []), also, without)
    after = position.play(only)
    return -score(after, depth - 1, 1, ([position.key(), after.key()], [only]), also, without)


def root_moves(fen, depth):
    """{move: score} for every legal root move."""
    position = Position.read(fen)
    found = {}
    for move in position.legal():
        after = position.play(move)
        found[text(move)] = -score(after, depth - 1, 1, ([position.key(), after.key()], [move]))
    return found


def uci(value):
    if abs(value) > CHECKMATE - 1_000:
        plies = CHECKMATE - abs(value)
        return f"mate {(plies + 1) // 2}" if value > 0 else f"mate -{plies // 2}"
    return f"cp {value}"


if __name__ == "__main__":
    for found, worth in sorted(root_moves(sys.argv[1], int(sys.argv[2])).items(), key=lambda row: -row[1]):
        print(found, uci(worth))

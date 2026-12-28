"""D216 section 6 read a second time, without python-chess, rule.py or model.py.

A position is the text of its FEN. Attacks, checks, piece counts and PeSTO's
evaluation are worked out here from the board letters and the published numbers in
../../piece-square-tables/pesto.tsv. cases.py, corpus.py, replies.py, successors.py
and selfcheck.py judge moves with it.
"""

from pathlib import Path

TABLES = Path(__file__).resolve().parents[2] / "piece-square-tables" / "pesto.tsv"
LETTERS = {"pawn": "p", "knight": "n", "bishop": "b", "rook": "r", "queen": "q", "king": "k"}
STEPS = {"n": [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)],
         "b": [(1, 1), (1, -1), (-1, -1), (-1, 1)], "r": [(1, 0), (0, 1), (-1, 0), (0, -1)]}
STEPS["q"] = STEPS["k"] = STEPS["b"] + STEPS["r"]


def _published():
    worth, places, weights, most = {}, {}, {}, 0
    for line in TABLES.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        kind, *rest = line.split("\t")
        if kind == "value":
            worth[rest[0], LETTERS[rest[1]]] = int(rest[2])
        elif kind == "table":
            places[rest[0], LETTERS[rest[1]], int(rest[2])] = [int(number) for number in rest[3:]]
        elif kind == "weight":
            weights[LETTERS[rest[0]]] = int(rest[1])
        elif kind == "maximum":
            most = int(rest[0])
    return worth, places, weights, most


WORTH, PLACES, WEIGHTS, MOST = _published()


def read(fen):
    """({(file, rank): letter}, side, en passant square or None, halfmove clock)."""
    placement, side, _, passant, clock, *_ = fen.split()
    board = {}
    for number, row in enumerate(placement.split("/")):
        file = 1
        for letter in row:
            if letter.isdigit():
                file += int(letter)
            else:
                board[file, 8 - number] = letter
                file += 1
    return board, side, square(passant) if passant != "-" else None, int(clock)


def square(text):
    return "abcdefgh".index(text[0]) + 1, int(text[1])


def own(letter, side):
    return letter.isupper() == (side == "w")


def other(side):
    return "b" if side == "w" else "w"


def moved(board, side, passant, move):
    """The letters after a move, and what it took."""
    start, end = square(move[:2]), square(move[2:4])
    after = dict(board)
    piece = after.pop(start)
    taken = after.pop(end, None)
    if piece in "Pp" and end == passant and start[0] != end[0]:
        taken = after.pop((end[0], start[1]))
    if piece in "Kk" and abs(start[0] - end[0]) == 2:
        rook, beside = ((8, start[1]), (6, start[1])) if end[0] == 7 else ((1, start[1]), (4, start[1]))
        after[beside] = after.pop(rook)
    if len(move) == 5:
        piece = move[4].upper() if side == "w" else move[4]
    after[end] = piece
    return after, taken


def attacked(board, target, by):
    """Whether the side `by` attacks a square."""
    behind = -1 if by == "w" else 1
    if any(board.get((target[0] + aside, target[1] + behind)) == ("P" if by == "w" else "p") for aside in (-1, 1)):
        return True
    for kind, steps in STEPS.items():
        for file, rank in steps:
            here = target[0] + file, target[1] + rank
            while 1 <= here[0] <= 8 and 1 <= here[1] <= 8:
                letter = board.get(here)
                if letter:
                    if own(letter, by) and letter.lower() == kind:
                        return True
                    break
                if kind in "nk":
                    break
                here = here[0] + file, here[1] + rank
    return False


def checked(board, side):
    """Whether the king of `side` is attacked."""
    king = next(place for place, letter in board.items() if letter == ("K" if side == "w" else "k"))
    return attacked(board, king, other(side))


def evaluation(board, side):
    """PeSTO's evaluation in the view of `side`, truncated toward zero."""
    sums, phase = {"opening": 0, "endgame": 0}, 0
    for (file, rank), letter in board.items():
        kind = letter.lower()
        row = rank if letter.isupper() else 9 - rank
        for part in sums:
            entry = WORTH[part, kind] + PLACES[part, kind, row][file - 1]
            sums[part] += entry if own(letter, side) else -entry
        phase += WEIGHTS[kind]
    phase = min(phase, MOST)
    total = sums["opening"] * phase + sums["endgame"] * (MOST - phase)
    return abs(total) // MOST * (1 if total >= 0 else -1)


def predicted(fen, move):
    """(E, whether the move gives check) for a legal move."""
    board, side, passant, _ = read(fen)
    after, _ = moved(board, side, passant, move)
    return evaluation(after, side), checked(after, other(side))


def omits(fen, move, first, selective, ply, remaining, alpha, beta):
    """Whether D216 leaves this legal move unplayed. `ply` and `remaining` are
    those of the position in hand."""
    if not selective or ply < 1 or remaining != 1 or beta - alpha != 1 or not -12751 <= beta <= 12751:
        return False
    board, side, passant, clock = read(fen)
    if len(board) <= 7 or not any(letter.lower() in "nbrq" and own(letter, side) for letter in board.values()):
        return False
    if first or len(move) == 5 or checked(board, side):
        return False
    after, taken = moved(board, side, passant, move)
    if taken or checked(after, other(side)):
        return False
    if clock >= 99 and board[square(move[:2])] not in "Pp":
        return False
    return evaluation(after, side) <= alpha

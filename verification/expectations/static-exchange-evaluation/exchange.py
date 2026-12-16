"""Static exchange evaluation by the rule of README.md, on python-chess 1.11.2.

Written for fisher-qda.1 on 2026-12-16, from the definition in that ticket, by
an author who implements nothing in iteration 16. Nothing here came from
fisher.

    python3 -I exchange.py '<fen>' <capture>

prints the value, its class and the captures. This script plays each capture
on a python-chess board and asks for the legal moves again, so pins, checks and
revealed pieces follow from the rules of chess. That is how the expected value
is found, not how the search has to find it.
"""

import sys

import chess

VALUES = {
    chess.PAWN: 100,
    chess.KNIGHT: 300,
    chess.BISHOP: 300,
    chess.ROOK: 500,
    chess.QUEEN: 900,
}
KING_LAST = 1_000_000  # Orders the king after every other piece. Never counted.


def gain(board, move):
    """The piece taken, and what a promotion adds to the pawn."""
    if board.is_en_passant(move):
        taken = VALUES[chess.PAWN]
    else:
        taken = VALUES[board.piece_type_at(move.to_square)]
    if move.promotion:
        taken += VALUES[move.promotion] - VALUES[chess.PAWN]
    return taken


def recapture(board, square):
    """The least valuable piece that can legally take on `square`, or None.
    python-chess numbers a1 as 0, b1 as 1, a2 as 8 and h8 as 63."""
    candidates = [
        move
        for move in board.legal_moves
        if move.to_square == square and move.promotion in (None, chess.QUEEN)
    ]
    return min(
        candidates,
        key=lambda move: (
            VALUES.get(board.piece_type_at(move.from_square), KING_LAST),
            move.from_square,
        ),
        default=None,
    )


def captures(board, first):
    """Every capture and its gain, when neither color stops."""
    if first not in board.legal_moves or not board.is_capture(first):
        raise ValueError(f"{first.uci()} is not a legal capture in {board.fen()}")
    board = board.copy(stack=False)
    played = []
    move = first
    while move is not None:
        played.append((move, gain(board, move)))
        board.push(move)
        move = recapture(board, first.to_square)
    return played


def value(board, first):
    """What `first` wins or loses, from the last capture back to it."""
    (_, gained), *recaptures = captures(board, first)
    reply = 0
    for _, taken in reversed(recaptures):
        reply = max(0, taken - reply)  # The color to move next may stop.
    return gained - reply  # The first capture is made.


def class_of(worth):
    return "winning" if worth > 0 else "losing" if worth < 0 else "equal"


def main():
    board, first = chess.Board(sys.argv[1]), chess.Move.from_uci(sys.argv[2])
    worth = value(board, first)
    print(worth, class_of(worth), " ".join(f"{move.uci()}:{taken}" for move, taken in captures(board, first)))


if __name__ == "__main__":
    main()

"""Generated positions for D216's two exact predictions (D218, third answer).
Writes corpus.tsv.

    python3 corpus.py [--check]

Before a move is left unplayed a search has to say what the evaluation will be
once it is played, and whether it will give check. Both have to be right for
every legal move that takes and promotes nothing. The positions come from random
games with a fixed seed and are kept for what their moves show, then each is
given with the colors exchanged too. Every number is worked out twice, by
python-chess with ../../piece-square-tables/pesto.py and by plain.py.
"""

from collections import Counter
import random
import sys

import chess

import futility
from futility import HERE, model
import plain
from tables import write

SEED, GAMES, PLIES = 20, 260, 160
SPARSE = 0.3  # The share of positions with a clear board, where checks and castling are common.
KEPT = 60  # Positions kept, before the colors are exchanged.
MOST = 3  # Positions kept for one kind of move.
COMMENT = """\
Derived for fisher-d4k.4.1 on 2026-12-28 by corpus.py on python-chess 1.11.2, never from fisher.
README.md says what each column means."""
COLUMNS = "id fen halfmove-clock moves".split()
WITH_CASTLING = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"


def quiet(board):
    return [move for move in board.legal_moves if not board.is_capture(move) and not move.promotion]


def kind(board, move):
    """The piece that moves and how it gives check: itself, by uncovering
    another, both, by the castling rook, or not at all."""
    piece = chess.piece_name(board.piece_type_at(move.from_square))
    if board.is_castling(move):
        return piece, "castling check" if board.gives_check(move) else "castling"
    after = futility.after(board, move)
    checkers = after.checkers()
    direct = bool(checkers & chess.BB_SQUARES[move.to_square])
    return piece, {(False, 0): "none", (True, 1): "direct", (False, 1): "uncovered", (True, 2): "double"}[direct, len(checkers)]


def generated():
    chosen = random.Random(SEED)
    for number in range(GAMES):
        if number % 2:
            board = chess.Board()
        else:
            board = chess.Board(WITH_CASTLING)
            for _ in range(chosen.randrange(6, 16)):
                square = chosen.randrange(8, 56)
                piece = chosen.choice((chess.PAWN, chess.PAWN, chess.PAWN, chess.KNIGHT, chess.BISHOP, chess.ROOK, chess.QUEEN))
                board.set_piece_at(square, chess.Piece(piece, chosen.random() < 0.5))
            if not board.is_valid():
                continue
        for _ in range(chosen.randrange(PLIES)):
            moves = sorted(board.legal_moves, key=chess.Move.uci)
            if not moves or board.halfmove_clock >= 99:
                break
            yield board.copy(stack=False)
            board.push(chosen.choice(moves))


def judged(board):
    """(move, E, check) for each such move, worked out twice."""
    fen, told = board.fen(en_passant="fen"), []
    for move in quiet(board):
        worth, check = futility.resulting(board, move), board.gives_check(move)
        if plain.predicted(fen, move.uci()) != (worth, check) or check != futility.after(board, move).is_check():
            raise ValueError(f"{move} in {fen}: {plain.predicted(fen, move.uci())} and {worth}, {check}")
        told.append((move.uci(), worth, check))
    return told


def main(check):
    held, seen, asked, checked = [], Counter(), 0, 0
    for number, board in enumerate(generated()):
        kinds = {kind(board, move) for move in quiet(board)}
        new = [each for each in kinds if seen[each] < MOST]
        # Keep what shows a kind of move that is still rare, and judge every fifth one all the same.
        if new and not board.is_check() and len(held) < KEPT:
            held.append(board)
            seen.update(kinds)
        elif number % 5:
            continue
        told = judged(board)
        asked, checked = asked + 1, checked + len(told)
    found = []
    for number, board in enumerate(held, 1):
        for name, at in ((f"generated-{number}", board), (f"generated-{number}-mirrored", board.mirror())):
            told = judged(at)
            found.append(dict(zip(COLUMNS, (name, at.fen(), str(at.halfmove_clock), ", ".join(
                f"{move} {worth}{' check' if gives else ''}" for move, worth, gives in told)))))
    write(HERE, "corpus.tsv", COLUMNS, found, COMMENT, check)
    print(f"{checked} moves of {asked} generated positions agree in both readings; kept {len(held)} for "
          + ", ".join(f"{piece} {how} {count}" for (piece, how), count in sorted(seen.items())))


if __name__ == "__main__":
    main("--check" in sys.argv)

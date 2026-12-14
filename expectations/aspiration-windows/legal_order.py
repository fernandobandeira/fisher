"""Fisher's legal order, written again in Python from the rules that make
it, for the ties of D73 in the aspiration-window cases.

Written on 2026-12-14 by the stager of fisher-2a6.3, who implements neither
fisher-2a6.3's checks nor fisher-2a6.4. Nothing here was printed by fisher.
The order is read from the source of the `rules` crate at
7227b198ffa057e2f643f428eb4549f217b141cd (`crates/rules/src/legal_moves.rs`
and `Square::all` in `crates/rules/src/lib.rs`, unchanged since
9e7dad8a6a02876fce514dec05a507627d4671d0):

- origin squares a1, b1, ..., h1, a2, ..., h8 (rank by rank, file by file
  within a rank), and for each piece of the side to move on that square:
- a pawn: the single advance (promotions queen, rook, bishop, knight), the
  double advance, then the capture towards the a-file and the capture
  towards the h-file (each with promotions in that order, or en passant);
- a knight: offsets (-2,-1), (-2,1), (-1,-2), (-1,2), (1,-2), (1,2),
  (2,-1), (2,1), as (file, rank);
- a bishop: rays (-1,-1), (-1,1), (1,-1), (1,1), each square outwards;
- a rook: rays (-1,0), (0,-1), (0,1), (1,0);
- a queen: the bishop's rays, then the rook's;
- a king: steps (-1,-1), (-1,1), (1,-1), (1,1), then (-1,0), (0,-1),
  (0,1), (1,0), then castling kingside, then queenside;

and the moves that leave the king in check are filtered out without
changing the order. `order` checks that the set it gives is python-chess's
set of legal moves, and `derive.py` checks it against the lists printed
from the `rules` crate for ../principal-variation-search/derive.py.
"""

import chess

KNIGHT = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)]
DIAGONALS = [(-1, -1), (-1, 1), (1, -1), (1, 1)]
ORTHOGONALS = [(-1, 0), (0, -1), (0, 1), (1, 0)]
PROMOTIONS = [chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT]


def offset(square, file, rank):
    f, r = chess.square_file(square) + file, chess.square_rank(square) + rank
    return chess.square(f, r) if 0 <= f < 8 and 0 <= r < 8 else None


def pseudo(board, square, piece):
    """The candidate moves of one piece, in the rules crate's order."""
    color = piece.color
    own = board.occupied_co[color]
    theirs = board.occupied_co[not color]
    moves = []

    def pawn_to(to):
        if chess.square_rank(to) in (0, 7):
            moves.extend(chess.Move(square, to, promotion) for promotion in PROMOTIONS)
        else:
            moves.append(chess.Move(square, to))

    if piece.piece_type == chess.PAWN:
        advance = 1 if color == chess.WHITE else -1
        home = 1 if color == chess.WHITE else 6
        to = offset(square, 0, advance)
        if to is not None and not board.piece_at(to):
            pawn_to(to)
            double = offset(to, 0, advance)
            if chess.square_rank(square) == home and double is not None and not board.piece_at(double):
                moves.append(chess.Move(square, double))
        for file in (-1, 1):
            to = offset(square, file, advance)
            if to is None:
                continue
            if theirs & chess.BB_SQUARES[to]:
                pawn_to(to)
            elif not board.piece_at(to) and board.ep_square == to:
                moves.append(chess.Move(square, to))
        return moves

    def leap(steps):
        for file, rank in steps:
            to = offset(square, file, rank)
            if to is not None and not own & chess.BB_SQUARES[to]:
                moves.append(chess.Move(square, to))

    def slide(rays):
        for file, rank in rays:
            to = offset(square, file, rank)
            while to is not None:
                if own & chess.BB_SQUARES[to]:
                    break
                moves.append(chess.Move(square, to))
                if theirs & chess.BB_SQUARES[to]:
                    break
                to = offset(to, file, rank)

    kind = piece.piece_type
    if kind == chess.KNIGHT:
        leap(KNIGHT)
    elif kind == chess.BISHOP:
        slide(DIAGONALS)
    elif kind == chess.ROOK:
        slide(ORTHOGONALS)
    elif kind == chess.QUEEN:
        slide(DIAGONALS)
        slide(ORTHOGONALS)
    elif kind == chess.KING:
        leap(DIAGONALS)
        leap(ORTHOGONALS)
        home = chess.E1 if color == chess.WHITE else chess.E8
        if square == home:
            for rook, to in ((chess.H1, chess.G1), (chess.A1, chess.C1)) if color == chess.WHITE \
                    else ((chess.H8, chess.G8), (chess.A8, chess.C8)):
                # python-chess spells a castling move as the king's two-square step.
                move = chess.Move(square, to)
                if board.is_castling(move) and board.is_legal(move):
                    moves.append(move)
    return moves


def order(board):
    """Every legal move of `board` in fisher's legal order."""
    result = []
    for square in chess.SQUARES:  # a1, b1, ..., h1, a2, ..., h8
        piece = board.piece_at(square)
        if piece is None or piece.color != board.turn:
            continue
        result.extend(move for move in pseudo(board, square, piece) if board.is_legal(move))
    legal = list(board.legal_moves)
    if sorted(result, key=chess.Move.uci) != sorted(legal, key=chess.Move.uci):
        raise SystemExit(f"legal_order.py and python-chess disagree on the legal moves of {board.fen()}")
    return result


def index(board):
    """{move: its place in fisher's legal order}."""
    return {move: place for place, move in enumerate(order(board))}

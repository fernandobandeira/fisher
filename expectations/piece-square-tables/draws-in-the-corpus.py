"""The roots of the comparison corpus where the draws by rule change a score.

Written on 2026-12-06 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4, for the successor of `tests::draws::the_draws_change_no_score_in_the_corpus`
(the owner's decision of 2026-12-06 on fisher-b2e.3). That check compares, at
every root and depth of `visit_comparison_corpus`, plain minimax that knows
no draw by rule with plain minimax that scores D119's draws 0 at every
position but the root (`plain_minimax` and `plain_minimax_after` with no
earlier positions), on the root's score and every root move's score. By the
material count the two never differ; under PeSTO's tables they differ where
a draw by rule is reached, since the evaluation there is not 0.

It reads no part of fisher. python-chess 1.11.2 plays the moves and judges
the draws; `pesto.py` (or the material count) scores the horizon. Usage,
from this directory:

    python3 -I draws-in-the-corpus.py --evaluation=tables > draws-in-the-corpus.tsv
    python3 -I draws-in-the-corpus.py --evaluation=material   # the header alone

After a header of comments, it prints one line per root and depth where a
score differs, in the order the corpus visits them, as `<FEN>\\t<depth>` with
the FEN as fisher writes it (the en passant square kept after every
two-square pawn move). By the material count no line follows the header,
which is why `the_draws_change_no_score_in_the_corpus` holds today.

**The corpus**, as `visit_comparison_corpus` in
`crates/search/src/tests/comparison.rs` builds it:

1. the six positions of `../perft.epd` at depths 1 to 3;
2. the seeded walks of seeds 1 to 3: twelve plies from the starting
   position, each move the one at index `(seed >> 32) % moves` of fisher's
   legal moves after `seed = seed * 6364136223846793005 + 1` (wrapping at
   2^64), every position of each walk at depths 1 and 2;
3. the eight examples of `EXAMPLES` at depths 1 to 3;
4. the positions of `../../test-data/open-scores.txt` at depths 1 to 4;
5. the published mate in two `000Zo` of `../mate-in-two.tsv` at depth 4;
6. the first ten published mates in two at depth 3.

**Plain minimax** is `../searchmoves/reference.py` without
`--past-the-horizon`: every move to the depth, the horizon scored by the
evaluation, checkmate and stalemate below it. With the draws, every
position but the root first scores 0 at a third occurrence in the game, a
halfmove clock of 100 or more without checkmate, or insufficient material.

**Which roots are searched.** A root and depth can differ only if some
position after the root and within the depth is a draw by rule. With no
earlier positions a third occurrence needs eight plies, beyond every depth
here. A halfmove clock of 100 needs the root's clock to be at least 100 less
the depth. Insufficient material needs every pawn, rook and queen gone, so at
least that many captures, and promotions only add pieces. A root where
neither can happen gives the same scores both ways; this script searches
every other root, both ways. `--every-root` searches every root of the
corpus instead; on 2026-12-06 that took five minutes and printed the same
lines as the two seconds without it.
"""

import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pesto  # noqa: E402

MATE = 100_000
VALUES = {chess.PAWN: 100, chess.KNIGHT: 300, chess.BISHOP: 300,
          chess.ROOK: 500, chess.QUEEN: 900, chess.KING: 0}
KNIGHT = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)]
DIAGONAL = [(-1, -1), (-1, 1), (1, -1), (1, 1)]
ORTHOGONAL = [(-1, 0), (0, -1), (0, 1), (1, 0)]
EXAMPLES = [
    "7k/q7/8/8/8/8/8/R6K w - - 0 1",
    "7k/n7/6r1/8/8/8/8/RNBQ3K w - - 0 1",
    "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1",
    "k7/8/1p6/1Q6/8/8/8/7K w - - 0 1",
    "k7/1Q6/2K5/8/8/8/8/8 b - - 0 1",
    "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1",
    "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
    "k7/8/1QK5/8/8/8/8/8 w - - 0 1",
]
EVALUATION = "material"


def evaluation(board):
    if EVALUATION == "tables":
        return pesto.evaluate(board)
    return sum(VALUES[p.piece_type] * (1 if p.color == board.turn else -1)
               for p in board.piece_map().values())


def fisher_order(board):
    """Legal moves in the order of `Position::legal_moves` (crates/rules):
    squares a1 to h8, each piece's targets in its offset order, promotions
    queen first."""
    rank, n = {}, 0
    for square in range(64):
        piece = board.piece_at(square)
        if not piece or piece.color != board.turn:
            continue
        f, r = chess.square_file(square), chess.square_rank(square)
        targets = []

        def ray(df, dr, slide):
            nf, nr = f + df, r + dr
            while 0 <= nf < 8 and 0 <= nr < 8:
                targets.append(chess.square(nf, nr))
                if not slide or board.piece_at(chess.square(nf, nr)):
                    break
                nf += df
                nr += dr

        kind = piece.piece_type
        offsets = {chess.KNIGHT: (KNIGHT, False), chess.BISHOP: (DIAGONAL, True),
                   chess.ROOK: (ORTHOGONAL, True), chess.QUEEN: (DIAGONAL + ORTHOGONAL, True),
                   chess.KING: (DIAGONAL + ORTHOGONAL, False)}
        if kind in offsets:
            directions, slide = offsets[kind]
            for d in directions:
                ray(*d, slide)
            if kind == chess.KING:
                targets += [chess.square(6, r), chess.square(2, r)]
        else:
            step = 1 if piece.color else -1
            for to in (r + step, r + 2 * step):
                if 0 <= to < 8:
                    targets.append(chess.square(f, to))
            for df in (-1, 1):
                if 0 <= f + df < 8 and 0 <= r + step < 8:
                    targets.append(chess.square(f + df, r + step))
        for to in targets:
            for promotion in (chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT, None):
                rank.setdefault((square, to, promotion), n)
                n += 1
    return sorted(board.legal_moves, key=lambda m: rank[(m.from_square, m.to_square, m.promotion)])


def drawn(board):
    """D119 at a position other than the root; python-chess keeps the game
    in the board's move stack."""
    return (board.is_repetition(3)
            or (board.halfmove_clock >= 100 and not board.is_checkmate())
            or board.is_insufficient_material())


def negamax(board, remaining, ply, draws):
    if draws and ply > 0 and drawn(board):
        return 0
    if remaining == 0:
        return evaluation(board)
    moves = list(board.legal_moves)
    if not moves:
        return -(MATE - ply) if board.is_check() else 0
    best = None
    for move in moves:
        board.push(move)
        score = -negamax(board, remaining - 1, ply + 1, draws)
        board.pop()
        best = score if best is None else max(best, score)
    return best


def root_scores(board, depth, draws):
    scores = {}
    for move in board.legal_moves:
        board.push(move)
        scores[move] = -negamax(board, depth - 1, 1, draws)
        board.pop()
    return scores


def may_reach_a_draw(board, depth):
    if board.halfmove_clock + depth >= 100:
        return True
    heavy = sum(1 for p in board.piece_map().values()
                if p.piece_type in (chess.PAWN, chess.ROOK, chess.QUEEN))
    return heavy <= depth


def corpus():
    lines = [line for line in (HERE.parent / "perft.epd").read_text().splitlines()
             if line.strip() and not line.startswith("#")]
    for line in lines:
        fen = line.split(";")[0].strip()
        for depth in (1, 2, 3):
            yield chess.Board(fen), depth
    for seed in (1, 2, 3):
        board = chess.Board()
        for _ in range(12):
            moves = fisher_order(board)
            if not moves:
                break
            seed = (seed * 6364136223846793005 + 1) % 2 ** 64
            board.push(moves[(seed >> 32) % len(moves)])
            position = chess.Board(board.fen(en_passant="fen"))
            for depth in (1, 2):
                yield position, depth
    for fen in EXAMPLES:
        for depth in (1, 2, 3):
            yield chess.Board(fen), depth
    open_scores = (HERE.parent.parent / "test-data" / "open-scores.txt").read_text()
    for fen in open_scores.splitlines():
        if fen and not fen.startswith("#"):
            for depth in (1, 2, 3, 4):
                yield chess.Board(fen), depth
    mates = [line.split("\t") for line in (HERE.parent / "mate-in-two.tsv").read_text().splitlines()
             if line.strip() and not line.startswith("#")]
    for record in mates:
        if record[0] == "000Zo":
            yield chess.Board(record[1]), 4
    for record in mates[:10]:
        yield chess.Board(record[1]), 3


HEADER = """\
# The roots and depths of the comparison corpus where the draws by rule of
# D119 change a score of plain minimax under PeSTO's tables: FEN, then depth.
# Written by draws-in-the-corpus.py --evaluation=tables (fisher-b2e.3);
# under --evaluation=material it writes no line."""


def main():
    global EVALUATION
    every_root = False
    for argument in sys.argv[1:]:
        name, _, value = argument.partition("=")
        if argument == "--every-root":
            every_root = True
        elif name == "--evaluation" and value in ("material", "tables"):
            EVALUATION = value
        else:
            raise SystemExit(__doc__)
    print(HEADER, flush=True)
    for board, depth in corpus():
        if not every_root and not may_reach_a_draw(board, depth):
            continue
        without = root_scores(board, depth, False)
        with_draws = root_scores(board, depth, True)
        if without != with_draws:
            print(f"{board.fen(en_passant='fen')}\t{depth}", flush=True)


if __name__ == "__main__":
    main()

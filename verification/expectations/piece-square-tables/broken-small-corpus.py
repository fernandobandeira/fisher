"""The first error of each broken reference on the small corpus, and of each
broken copy of the form with cutoffs inside the depth.

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4, for the successors of three release-mode checks in
`crates/search/src/tests/past_the_horizon/`:

- `staged::stopping_at_the_horizon_fails_the_comparison_on_the_small_corpus`
  (the reference that stops at the horizon standing in for the search);
- `staged::every_broken_reference_fails_the_comparison_on_the_small_corpus`
  (the four broken references of `Breakage::ALL`);
- `cutoffs_inside::every_broken_cutoff_fails_against_each_slower_form`
  (the two broken copies of `CutoffBreakage::ALL`, against the form without
  cutoffs on the small corpus and against the form with cutoffs past the
  horizon on the comparison corpus).

It reads no part of fisher. It imports `broken-exchanges.py` from this
directory for the reference past the horizon, its broken copies, the
comparison of `past_the_horizon.rs` and the replay. To those it adds the
reference that stops at the horizon (`Horizon::Material`), the form with
cutoffs inside the depth with its two breakages, and `pin` of
`cutoffs_inside.rs`, copied from the tests' rules: alpha-beta inside the
depth and past the horizon, the Capture group first, most valuable capture
first by the material values of `promise` and the lesser piece first, then
the quiet moves that caused a cutoff at the ply (newest first, two kept),
then legal order; each root move with a full window. Usage, from this
directory:

    python3 -I broken-small-corpus.py --evaluation=material
    python3 -I broken-small-corpus.py --evaluation=tables

By the material count it prints the three tests' `STOPPING` and `BROKEN` as
committed at ec5c37f; that is the confidence check. Each first error must
come before the cases of the small corpus that carry earlier positions,
which this script does not follow; it stops if one does not.
"""

import importlib.util
import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("broken_exchanges", HERE / "broken-exchanges.py")
B = importlib.util.module_from_spec(spec)
spec.loader.exec_module(B)

CHECKMATE = B.CHECKMATE
VALUE = {chess.PAWN: 100, chess.KNIGHT: 300, chess.BISHOP: 300,
         chess.ROOK: 500, chess.QUEEN: 900, chess.KING: 0}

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
STARTPOS = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
PERFT_3 = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"


def small_corpus():
    """`staged::small_corpus`, the roots given alone, in its order; then a
    marker for the cases with earlier positions (`ROOTS`, `CHOSEN`)."""
    cases = [(STARTPOS, d) for d in (1, 2)]
    cases += [(PERFT_3, d) for d in (1, 2, 3)]
    cases += [("8/8/8/5p2/8/8/7k/Q2K4 w - - 98 1", 3)]
    for fen in EXAMPLES:
        cases += [(fen, d) for d in (1, 2, 3)]
    for fen in ["3Q4/k7/1N6/3K4/8/1R6/8/8 b - - 2 2",
                "8/8/3P1B2/6K1/4k3/8/5Q2/4N3 b - - 0 1",
                "7k/8/5K1Q/8/8/8/8/8 b - - 0 1"]:
        cases += [(fen, d) for d in (1, 2, 3)]
    return cases


def perft_corpus():
    """The start of `visit_comparison_corpus`: the perft positions of
    verification/expectations/perft/perft.epd at depths 1 to 3, perft position 2 at depth 3
    left out as `first_difference_on_the_corpus` leaves it."""
    lines = [line for line in (HERE.parent / "perft/perft.epd").read_text().splitlines()
             if line.strip() and not line.startswith("#")]
    fens = [line.split(";")[0].strip() for line in lines]
    for index, fen in enumerate(fens):
        for depth in (1, 2, 3):
            if index == 1 and depth == 3:
                continue
            yield fen, depth


class AtTheHorizon(B.Walk):
    """`Horizon::Material`: the horizon scored by the evaluation, nothing past
    it."""

    def look_past(self, ply):
        return B.evaluation(self.board), []


def promise(board, move):
    """`promise` of the tests: what the move takes and promotes to, by the material
    values, and the negated value of the piece that moves."""
    captured = board.piece_type_at(move.to_square)
    taken = 100 if board.is_en_passant(move) else (VALUE[captured] if captured else 0)
    if move.promotion:
        taken += VALUE[move.promotion]
    return taken, -VALUE[board.piece_type_at(move.from_square)]


class CutoffsInside(B.Walk):
    """`Horizon::LookPastWithCutoffsInside`, or with `breakage` one of
    `CutoffBreakage`: `RootMovesBounded`, `StandingPatDroppedAtACutoff`."""

    def __init__(self, game, root, breakage):
        super().__init__(game, root, None)
        self.cutoff_breakage = breakage
        self.cutoff_moves = {}

    def order_inside(self, legal, ply):
        board = self.board
        slots = self.cutoff_moves.get(ply, [None, None])
        ranked = []
        for move in legal:
            if B.capture_group(board, move):
                taken, taker = promise(board, move)
                rank = (0, -taken, -taker)
            elif (move.from_square, move.to_square, move.promotion) in slots:
                rank = (1, slots.index((move.from_square, move.to_square, move.promotion)), 0)
            else:
                rank = (2, 0, 0)
            ranked.append((rank, move))
        ranked.sort(key=lambda pair: pair[0])
        return [(move, rank[0] != 0) for rank, move in ranked]

    def remember_cutoff(self, move, ply):
        key = (move.from_square, move.to_square, move.promotion)
        slots = self.cutoff_moves.setdefault(ply, [None, None])
        if slots[0] != key:
            self.cutoff_moves[ply] = [key, slots[0]]

    def search_within(self, ply, remaining, alpha, beta):
        if remaining == 0:
            return self.look_past_within(ply, alpha, beta)
        best = None
        for move, quiet in self.order_inside(B.legal_in_fisher_order(self.board), ply):
            lower = alpha if best is None else max(best[0], alpha)
            if lower >= beta:
                break
            score, replies = self.play(
                move, ply + 1,
                lambda lower=lower: self.search_within(ply + 1, remaining - 1, -beta, -lower))
            score = -score
            if best is None or score > best[0]:
                best = (score, [move] + replies)
            if quiet and score >= beta:
                self.remember_cutoff(move, ply)
        return best if best is not None else (self.no_legal_move(ply), [])

    def look_past_within(self, ply, alpha, beta):
        board = self.board
        legal = B.legal_in_fisher_order(board)
        if not legal:
            return self.no_legal_move(ply), []
        if board.is_check():
            best, moves = (None, []), legal
        else:
            captures = [m for m in legal if B.capture_group(board, m)]
            standing_pat = B.evaluation(board)
            dropped = (self.cutoff_breakage == "StandingPatDroppedAtACutoff"
                       and standing_pat >= beta and captures)
            best, moves = ((None if dropped else standing_pat), []), captures
        moves = sorted(moves, key=lambda m: promise(board, m), reverse=True)
        for move in moves:
            bound = alpha if best[0] is None else max(best[0], alpha)
            if best[0] is not None and best[0] >= beta:
                break
            score, replies = self.play(
                move, ply + 1, lambda bound=bound: self.look_past_within(ply + 1, -beta, -bound))
            score = -score
            if best[0] is None or score > best[0]:
                best = (score, [move] + replies)
        return best

    def root_moves(self, depth):
        root_moves, variations = [], []
        lower = -CHECKMATE
        for move in B.legal_in_fisher_order(self.board):
            score, replies = self.play(
                move, 1,
                lambda lower=lower: self.search_within(1, depth - 1, -CHECKMATE, -lower))
            if self.cutoff_breakage == "RootMovesBounded":
                lower = max(lower, -score)
            root_moves.append((move, -score))
            variations.append([move] + replies)
        score = max(s for _, s in root_moves) if root_moves else self.no_legal_move(0)
        return {"score": score, "root_moves": root_moves, "variations": variations,
                "nodes": self.nodes, "deepest": self.deepest}


class CutoffsPast(CutoffsInside):
    """`Horizon::LookPastWithCutoffs`: plain minimax inside the depth, and
    alpha-beta from each position at the horizon with no bound, so every root
    move's score is exact (the form `first_difference_on_the_corpus` asks)."""

    def __init__(self, game, root):
        super().__init__(game, root, None)

    def look_past(self, ply):
        return self.look_past_within(ply, -CHECKMATE, CHECKMATE)

    def root_moves(self, depth):
        return B.Walk.root_moves(self, depth)


def compare_standing_in(walk_class, board, depth):
    """`compare` with `walk_class` standing in for the search, as
    `first_error_standing_in` asks."""
    saved = B.answer

    def broken_answer(earlier, b, d, breakage=None, root=None):
        if breakage == "AtTheHorizon":
            return AtTheHorizon(list(earlier) + [b], len(earlier) if root is None else root,
                                None).root_moves(d)
        return saved(earlier, b, d, breakage, root)

    B.answer = broken_answer
    try:
        return B.compare(board, depth, walk_class)
    finally:
        B.answer = saved


def pin(slower, board, depth, breakage):
    """`pin` of `cutoffs_inside.rs`: the broken copy against `slower`."""
    case = f"{B.fisher_fen(board)} after 0 earlier positions at depth {depth}"
    fast = CutoffsInside([board], 0, breakage).root_moves(depth)
    if slower == "LookPast":
        slow = B.answer([], board, depth)
    else:
        slow = CutoffsPast([board], 0).root_moves(depth)
    if len(fast["root_moves"]) != len(slow["root_moves"]):
        return f"{case}: {len(fast['root_moves'])} root moves, {slower} has {len(slow['root_moves'])}"
    for (move, score), (expected_move, expected) in zip(fast["root_moves"], slow["root_moves"]):
        if move != expected_move:
            return f"{case}: root move {move.uci()} where {slower} has {expected_move.uci()}"
        if score != expected:
            return f"{case}: {move.uci()} scores {B.uci(score)}, {slower} {B.uci(expected)}"
    if fast["score"] != slow["score"]:
        return f"{case}: the root scores {B.uci(fast['score'])}, {slower} {B.uci(slow['score'])}"
    if slower == "LookPast" and fast["nodes"] > slow["nodes"]:
        return f"{case}: {fast['nodes']} nodes, more than the {slow['nodes']} of {slower}"
    if len(fast["variations"]) != len(fast["root_moves"]):
        return f"{case}: {len(fast['variations'])} variations for {len(fast['root_moves'])} root moves"
    for (move, score), variation in zip(fast["root_moves"], fast["variations"]):
        if not variation or variation[0] != move:
            actual = variation[0].uci() if variation else "nothing"
            return f"{case}: the variation of {move.uci()} starts with {actual}"
        error = B.replay([], board, depth, score, variation, 0)
        if error:
            return f"{case}: {error}"
    return None


def first(cases, check):
    for fen, depth in cases:
        error = check(chess.Board(fen), depth)
        if error:
            return error
    raise SystemExit("no error before the cases with earlier positions; follow them first")


def main():
    arguments = [a for a in sys.argv[1:]]
    for argument in arguments:
        name, _, value = argument.partition("=")
        if name != "--evaluation" or value not in ("material", "tables"):
            raise SystemExit(__doc__)
        B.EVALUATION = value
    corpus = small_corpus()
    print("# STOPPING (staged.rs)")
    print(repr(first(corpus, lambda b, d: compare_standing_in("AtTheHorizon", b, d))))
    print("# BROKEN (staged.rs)")
    for breakage in B.BREAKAGES:
        print(repr(first(corpus, lambda b, d: compare_standing_in(breakage, b, d))))
    print("# BROKEN (cutoffs_inside.rs)")
    for breakage in ["RootMovesBounded", "StandingPatDroppedAtACutoff"]:
        print(repr(first(corpus, lambda b, d: pin("LookPast", b, d, breakage))))
        print(repr(first(list(perft_corpus()),
                         lambda b, d: pin("LookPastWithCutoffs", b, d, breakage))))


if __name__ == "__main__":
    main()

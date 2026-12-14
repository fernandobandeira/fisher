"""A second plain minimax for the aspiration-window cases, which also says
where each score comes from.

Written on 2026-12-14 by the stager of fisher-2a6.3, who implements neither
fisher-2a6.3's checks nor fisher-2a6.4, on python-chess 1.11.2 and Python
3.9.6. It reads no part of fisher's search and no candidate. It is written
from the rules the existing references document, not copied from them:

- the evaluation: PeSTO's, through ../piece-square-tables/pesto.py (D162);
- the draws by rule of D119 (a third occurrence, a halfmove clock of 100 or
  more without checkmate, insufficient material as python-chess decides
  it) and the second occurrence after the root of D121, at every position
  but the root, inside the depth and past it, before anything else;
- past the horizon (D141, D142, D143, D151): a position with no legal move
  is checkmate or stalemate; not in check, the side to move takes the best
  of standing pat and every capture (en passant included) and promotion to
  a queen; in check, every legal move and no standing pat; no table is
  probed there;
- the Syzygy tables of D128, D137 and D155: inside the depth, at a position
  with a remaining depth of at least one ply, no more pieces than the limit
  in use, a remaining depth of at least the probe depth in use when its
  pieces equal that limit, a halfmove clock of 0 and no castling right, the
  WDL table is probed. A draw, a cursed win or a blessed loss is exact
  (0, 1 and -1 under the fifty-move rule) and the position is not searched;
  a win is a lower bound of 20000 - ply and a loss an upper bound of
  -(20000 - ply), and the position is searched and keeps the larger (win)
  or the smaller (loss) of its bound and the searched score;
- a checkmate scores -(100000 - ply) for the side checkmated, fisher's
  CHECKMATE of 100,000 counted in plies from the root.

Where a score comes from (its origin) is the set of tags of every line
that reaches it, so a score two kinds of line reach carries both tags:

    eval       PeSTO's evaluation, at the horizon or in standing pat
    rule       a draw by rule (D119: the glossary's third occurrence, fifty-move
               rule or insufficient material)
    second-occurrence  the second occurrence after the root (D121), which
               the glossary does not count as a draw by rule
    stalemate  a position with no legal move, not in check
    mate       a checkmate
    tb-exact   a table's draw, cursed win or blessed loss (0, 1, -1)
    tb-bound   a table's win or loss bound, where it decides the score

The search is alpha-beta between closed bounds: a value inside or on
either bound is exact, with the tags of every line that reaches it; a
value beyond a bound is only a bound. Nothing is pruned that could reach a
bound, so ties keep every line. With bounds that are infinite on both
sides it is plain minimax, and `derive.py` checks every staged score
against the plain minimax of ../searchmoves/reference.py and
../syzygy/search/reference.py as well.
"""

from pathlib import Path
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "piece-square-tables"))
import pesto  # noqa: E402

CHECKMATE = 100_000
TABLEBASE_WIN = 20_000
INFINITE = 2**31 - 1  # i32::MAX
ORDINARY = frozenset({"eval", "rule"})


class Tables:
    """Loaded Syzygy tables and the options in use (D155): the limit in use
    is the smaller of SyzygyProbeLimit and the largest table; the probe
    depth in use is 0 when the limit exceeds the largest table."""

    def __init__(self, directories, probe_depth=1, rule50=True, limit=7, dtz=True):
        self.tablebase = chess.syzygy.Tablebase()
        self.largest = 0
        for directory in directories:
            self.tablebase.add_directory(str(directory), load_dtz=dtz)
            for path in Path(directory).iterdir():
                if path.suffix == ".rtbw":
                    self.largest = max(self.largest, len(path.stem) - 1)
        self.limit = min(limit, self.largest)
        self.probe_depth = 0 if limit > self.largest else probe_depth
        self.rule50 = rule50
        self.hits = 0

    def probe(self, board, remaining, ply):
        """None, or (kind, value) with kind exact, lower or upper."""
        pieces = len(board.piece_map())
        if self.limit == 0 or pieces > self.limit:
            return None
        if pieces == self.limit and remaining < self.probe_depth:
            return None
        if board.halfmove_clock != 0 or board.castling_rights:
            return None
        try:
            wdl = self.tablebase.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            return None
        self.hits += 1
        win = TABLEBASE_WIN - ply
        if wdl == 2 or (wdl == 1 and not self.rule50):
            return "lower", win
        if wdl == -2 or (wdl == -1 and not self.rule50):
            return "upper", -win
        return "exact", wdl if self.rule50 else 0


class Minimax:
    """Scores below one root. `root_index` is the length of the board's
    move stack at the root, so earlier positions of the game may precede
    it on the stack."""

    def __init__(self, tables=None, evaluate=None):
        self.tables = tables
        self.evaluate = evaluate or pesto.evaluate
        self.root_index = 0
        self.nodes = 0

    def drawn(self, board):
        """None, "rule" for a draw by rule of D119 (a third occurrence, the
        fifty-move rule, insufficient material: the glossary's draw by rule)
        or "second-occurrence" for D121 alone."""
        if board.is_repetition(3):
            return "rule"
        if board.halfmove_clock >= 100 and not board.is_checkmate():
            return "rule"
        if board.is_insufficient_material():
            return "rule"
        after_root = len(board.move_stack) - self.root_index
        if after_root > 1 and board.copy(stack=after_root - 1).is_repetition(2):
            return "second-occurrence"
        return None

    def child(self, board, move, remaining, ply, alpha, beta):
        """The score of `move` for the side that plays it, between alpha and beta."""
        board.push(move)
        self.nodes += 1
        try:
            drawn = self.drawn(board)
            if drawn:
                return 0, frozenset({drawn})
            if remaining == 0:
                value, tags = self.past_the_horizon(board, ply + 1, -beta, -alpha)
            else:
                value, tags = self.inside(board, remaining, ply + 1, -beta, -alpha)
            return -value, tags
        finally:
            board.pop()

    def past_the_horizon(self, board, ply, alpha, beta):
        moves = list(board.legal_moves)
        if not moves:
            return terminal(board, ply)
        if board.is_check():
            best, tags = None, frozenset()
        else:
            best, tags = self.evaluate(board), frozenset({"eval"})
            if best > beta:
                return best, tags
            moves = [m for m in moves if board.is_capture(m) or m.promotion == chess.QUEEN]
        for move in ordered(board, moves):
            low = alpha if best is None else max(alpha, best)
            value, below = self.child(board, move, 0, ply, low, beta)
            if best is None or value > best:
                best, tags = value, below
            elif value == best:
                tags = tags | below
            if best > beta:
                break
        return best, tags

    def inside(self, board, remaining, ply, alpha, beta):
        moves = list(board.legal_moves)
        if not moves:
            # A checkmate or stalemate scores as such whatever a table says:
            # a table's loss bound is above any checkmate and its draw is 0.
            return terminal(board, ply)
        lower = upper = None
        if self.tables is not None:
            probe = self.tables.probe(board, remaining, ply)
            if probe is not None:
                kind, value = probe
                if kind == "exact":
                    return value, frozenset({"tb-exact"})
                if kind == "lower":
                    lower = value
                else:
                    upper = value
        value, tags = self.best_of(board, moves, remaining, ply, alpha if lower is None else max(alpha, lower),
                                   beta if upper is None else min(beta, upper))
        if lower is not None:
            if value < lower:
                return lower, frozenset({"tb-bound"})
            if value == lower:
                return lower, tags | {"tb-bound"}
        if upper is not None:
            if value > upper:
                return upper, frozenset({"tb-bound"})
            if value == upper:
                return upper, tags | {"tb-bound"}
        return value, tags

    def best_of(self, board, moves, remaining, ply, alpha, beta):
        best, tags = None, frozenset()
        for move in ordered(board, moves):
            low = alpha if best is None else max(alpha, best)
            value, below = self.child(board, move, remaining - 1, ply, low, beta)
            if best is None or value > best:
                best, tags = value, below
            elif value == best:
                tags = tags | below
            if best > beta:
                break
        return best, tags

    def root_moves(self, board, depth, eligible=(), exact=True):
        """[(move, score, tags)] in python-chess's legal order: every
        eligible root move with its exact score, or with exact False only
        the root's best score exact (others may be bounds at or below it)."""
        self.root_index = len(board.move_stack)
        legal = list(board.legal_moves)
        moves = [m for m in legal if m in eligible] or legal if eligible else legal
        results = []
        best = None
        for move in moves:
            low = -INFINITE if exact or best is None else best
            value, tags = self.child(board, move, depth - 1, 0, low, INFINITE)
            results.append((move, value, tags))
            best = value if best is None else max(best, value)
        return results


def terminal(board, ply):
    if board.is_check():
        return ply - CHECKMATE, frozenset({"mate"})
    return 0, frozenset({"stalemate"})


VICTIM = {chess.PAWN: 1, chess.KNIGHT: 3, chess.BISHOP: 3, chess.ROOK: 5, chess.QUEEN: 9, chess.KING: 0}


def ordered(board, moves):
    """Captures first, most valuable victim first; only for speed: the
    order never changes a value or a tag, as nothing is pruned that could
    reach a bound."""
    def key(move):
        if board.is_en_passant(move):
            return -1
        victim = board.piece_type_at(move.to_square)
        return -VICTIM[victim] if victim else (0 if move.promotion else 1)
    return sorted(moves, key=key)


def best(results):
    """The best score among root moves, the moves that reach it and the union
    of their tags."""
    top = max(value for _, value, _ in results)
    moves = [move for move, value, _ in results if value == top]
    tags = frozenset().union(*(tags for _, value, tags in results if value == top))
    return top, moves, tags

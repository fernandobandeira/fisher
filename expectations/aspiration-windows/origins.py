"""The origin of one root move's score, a second time, without pruning.

Written on 2026-12-14 by the stager of fisher-2a6.3, who implements neither
fisher-2a6.3's checks nor fisher-2a6.4, on python-chess 1.11.2 and Python
3.9.6. minimax.py gives every origin in runs.tsv with alpha-beta between
closed bounds. This file gives the origin a window reads (the score of the
move a depth keeps first under D73) again, by another route: the plain
negamax of ../syzygy/search/reference.py, with no bounds and no pruning,
rewritten to carry the set of origins of every variation that reaches the score
instead of the variations. Its rules are that reference's own functions
(draw_by_rule, Tables.wdl, Tables.bound, the evaluation, in_capture_group),
with D121 added as derive.py adds it, so the score it returns must equal
the reference's, and derive.py checks that it does.

Tags are those of minimax.py: eval, rule, second-occurrence, stalemate,
mate, tb-exact, tb-bound. A table bound that equals the searched score
keeps both the searched tags and tb-bound, as minimax.py does.
"""


class Origins:
    """Origins below one root, on the reference module `reference`
    (../syzygy/search/reference.py with EVALUATION "tables" and
    PAST_THE_HORIZON True) and its Tables object `tables`."""

    def __init__(self, reference, tables, root_index, second_occurrence):
        self.reference = reference
        self.tables = tables
        self.root_index = root_index
        self.second_occurrence = second_occurrence

    def drawn(self, board):
        if self.reference.draw_by_rule(board):
            return "rule"
        if self.second_occurrence(board, self.root_index):
            return "second-occurrence"
        return None

    def terminal(self, board, ply):
        if board.is_check():
            return -(self.reference.MATE - ply), frozenset({"mate"})
        return 0, frozenset({"stalemate"})

    def past_the_horizon(self, board, ply):
        moves = list(board.legal_moves)
        if not moves:
            return self.terminal(board, ply)
        if board.is_check():
            best, tags = None, frozenset()
        else:
            best, tags = self.reference.evaluation(board), frozenset({"eval"})
            moves = [m for m in moves if self.reference.in_capture_group(board, m)]
        for move in moves:
            board.push(move)
            drawn = self.drawn(board)
            if drawn:
                child, below = 0, frozenset({drawn})
            else:
                child, below = self.past_the_horizon(board, ply + 1)
            board.pop()
            child = -child
            if best is None or child > best:
                best, tags = child, below
            elif child == best:
                tags = tags | below
        return best, tags

    def negamax(self, board, remaining, ply):
        drawn = self.drawn(board)
        if drawn:
            return 0, frozenset({drawn})
        if remaining == 0:
            return self.past_the_horizon(board, ply)
        lower = upper = None
        wdl = self.tables.wdl(board, remaining)
        if wdl is not None:
            kind, bound = self.tables.bound(wdl, ply)
            if kind == "lower":
                lower = bound
            elif kind == "upper":
                upper = bound
            else:
                return bound, frozenset({"tb-exact"})
        moves = list(board.legal_moves)
        if not moves:
            score, tags = self.terminal(board, ply)
        else:
            score, tags = None, frozenset()
            for move in moves:
                board.push(move)
                child, below = self.negamax(board, remaining - 1, ply + 1)
                board.pop()
                child = -child
                if score is None or child > score:
                    score, tags = child, below
                elif child == score:
                    tags = tags | below
        if lower is not None and score <= lower:
            return lower, (tags | {"tb-bound"}) if score == lower else frozenset({"tb-bound"})
        if upper is not None and score >= upper:
            return upper, (tags | {"tb-bound"}) if score == upper else frozenset({"tb-bound"})
        return score, tags

    # ------------------------------------------------------------ variations

    def variations_past_the_horizon(self, board, ply):
        """(score, [(moves, source)]): every optimal variation from here."""
        moves = list(board.legal_moves)
        if not moves:
            value, tags = self.terminal(board, ply)
            return value, [([], next(iter(tags)))]
        if board.is_check():
            best, found = None, []
        else:
            # Standing pat ends the variation here, with the evaluation.
            best, found = self.reference.evaluation(board), [([], "eval")]
            moves = [m for m in moves if self.reference.in_capture_group(board, m)]
        for move in moves:
            board.push(move)
            drawn = self.drawn(board)
            if drawn:
                child, below = 0, [([], drawn)]
            else:
                child, below = self.variations_past_the_horizon(board, ply + 1)
            board.pop()
            child = -child
            extended = [([move] + variation, source) for variation, source in below]
            if best is None or child > best:
                best, found = child, extended
            elif child == best:
                found = found + extended
        return best, found

    def variations_inside(self, board, remaining, ply):
        """(score, [(moves, source)]): every optimal variation from here, as
        negamax scores it. A variation that ends at a table's answer ends at the
        position probed."""
        drawn = self.drawn(board)
        if drawn:
            return 0, [([], drawn)]
        if remaining == 0:
            return self.variations_past_the_horizon(board, ply)
        lower = upper = None
        wdl = self.tables.wdl(board, remaining)
        if wdl is not None:
            kind, bound = self.tables.bound(wdl, ply)
            if kind == "lower":
                lower = bound
            elif kind == "upper":
                upper = bound
            else:
                return bound, [([], "tb-exact")]
        moves = list(board.legal_moves)
        if not moves:
            value, tags = self.terminal(board, ply)
            score, found = value, [([], next(iter(tags)))]
        else:
            score, found = None, []
            for move in moves:
                board.push(move)
                child, below = self.variations_inside(board, remaining - 1, ply + 1)
                board.pop()
                child = -child
                extended = [([move] + variation, source) for variation, source in below]
                if score is None or child > score:
                    score, found = child, extended
                elif child == score:
                    found = found + extended
        for bound, beyond in ((lower, lambda s, b: s < b), (upper, lambda s, b: s > b)):
            if bound is None:
                continue
            if beyond(score, bound):
                return bound, [([], "tb-bound")]
            if score == bound:
                return bound, found + [([], "tb-bound")]
        return score, found

    def root_move_variations(self, board, move, depth):
        """(score for the root's side, [(moves from the root, source)]):
        every optimal variation of `move` at `depth`, through its leaf."""
        board.push(move)
        try:
            score, found = self.variations_inside(board, depth - 1, 1)
        finally:
            board.pop()
        return -score, [([move] + variation, source) for variation, source in found]

    def root_move(self, board, move, depth):
        """(score for the side to move at the root, origin tags) of `move`."""
        board.push(move)
        try:
            score, tags = self.negamax(board, depth - 1, 1)
        finally:
            board.pop()
        return -score, tags

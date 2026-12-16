"""Writes the expected values for aspiration windows (fisher-2a6.3).

Written on 2026-12-14 by the stager of fisher-2a6.3, who implements neither
the checks of fisher-2a6.3 nor fisher-2a6.4, on python-chess 1.11.2 and
Python 3.9.6. No value comes from fisher's search or from any candidate.

    python3 -I derive.py            # writes roots.tsv, runs.tsv, worked.tsv
    python3 -I derive.py --check    # exits 1 if any file differs from what it writes
    python3 -I derive.py --controls # each broken rule and reference changes a staged line

Every score is the root's plain minimax (D35) at the same depth, evaluation
(PeSTO, D162), draws by rule (D119, D121), horizon (D141, D142, D143, D151)
and Syzygy rules (D128, D137, D155), from two implementations that must
agree on every root move at every staged depth:

- minimax.py in this directory, which also gives the origin of each score;
- the plain minimax of ../searchmoves/reference.py (no tables) or
  ../syzygy/search/reference.py (with tables), both with --past-the-horizon
  and --evaluation=tables, with D121 added as
  ../past-the-horizon/second-occurrence.py adds it.

The attempts come from rule.py, the coordinator's rule of 2026-12-14 06:07
UTC (fisher-2a6.3, Beads comment 80c773b8), applied to those scores. The
origin a window reads is that of the selected finished score: the score of
the move the depth before keeps first under D73, ties broken by fisher's
legal order (legal_order.py), as the coordinator read the rule on
2026-12-14 at 13:18 UTC (Beads comment 3f90c89e). origins.py gives that
origin a second time, without pruning, on the reference's rules.
"""

import ast
from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
REPOSITORY = HERE.parents[2]
sys.path.insert(0, str(HERE))
import legal_order  # noqa: E402
import minimax  # noqa: E402
import origins  # noqa: E402
import rule  # noqa: E402

TABLES = {
    "none": [],
    "syzygy": [REPOSITORY / "verification/fixtures" / "syzygy"],
    "cursed-win": [REPOSITORY / "verification/fixtures" / "syzygy" / "cursed-win"],
}

# The roots. name: (FEN, deepest depth, tables, what it is for). Every root
# but the first two of the cursed-win tables comes from scanning positions one
# ply from the random positions of ../syzygy/random-3.tsv to random-5.tsv
# with minimax.py (README.md, "How the roots were found").
ROOTS = {
    "fail-high": ("8/4p3/1k2P3/4KP2/8/8/8/8 w - - 0 1", 6, "none",
                  "depth 5 fails high once (174 to 265); depth 6 twice (265 to 886)"),
    "fail-low": ("8/8/8/8/3K1p2/6k1/5nP1/8 w - - 0 1", 5, "none",
                 "depth 5 fails low once (-309 to -369)"),
    "fail-low-twice": ("8/7k/8/8/p7/2p5/1P5K/8 w - - 0 1", 5, "none",
                       "depth 5 fails low twice (-160 to -827)"),
    "mate-entry": ("3k4/8/3KP3/7N/8/3p4/8/8 w - - 0 1", 6, "none",
                   "depth 5 fails high twice (1099 to 1264); depth 6 finds a mate after an ordinary score"),
    "mated-entry": ("3k4/4P3/3K4/7N/8/3p4/8/8 b - - 0 1", 6, "none",
                    "depth 5 finds the root mated after an ordinary score; depth 6 starts on a mate distance"),
    "upper-equality": ("8/8/8/8/p1p5/5k1K/1P6/8 w - - 0 1", 5, "none",
                       "depth 5 equals the first upper bound (-173 to -141)"),
    "lower-equality": ("3b4/4k3/3r4/4K3/8/1p6/8/8 w - - 0 1", 5, "none",
                       "depth 5 equals the first lower bound (-1763 to -1795), three moves tied best"),
    "inside": ("5K2/6p1/4k2p/7P/8/8/8/8 b - - 0 1", 6, "none",
               "depths 5 and 6 end inside the first bounds"),
    "one-legal-move": ("8/6k1/8/5q2/7K/6P1/8/8 w - - 0 1", 6, "none",
                       "one legal move; depth 6 fails low once"),
    "evaluated-one": ("8/2k5/1p6/1P6/8/2K5/1n6/8 w - - 0 1", 5, "none",
                      "depth 4 is an evaluation of 1"),
    "drawn-by-rule": ("8/8/1p6/P7/1k6/4p1K1/8/8 w - - 0 1", 5, "none",
                      "depth 4 is 0 by insufficient material, a draw by rule"),
    "mates-next": ("6k1/8/6K1/8/8/8/8/1R6 w - - 0 1", 5, "none",
                   "the root checkmates at once from depth 1: a mate distance for the root"),
    "mated-next": ("7k/8/6K1/8/8/8/8/1R6 b - - 0 1", 5, "none",
                   "the root is checkmated two plies on from depth 2: a mate distance against the root"),
    "stalemate": ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 5, "none",
                  "a terminal root: stalemate"),
    "tablebase-loss-entry": ("8/8/8/8/3K1p2/6k1/5nP1/8 w - - 0 1", 5, "syzygy",
                             "fail-low with the tables: depth 5 enters a table loss (-320 to -19996)"),
    "tablebase-win-entry": ("8/5k2/8/8/6K1/6p1/5pP1/8 b - - 0 1", 5, "syzygy",
                            "depth 5 enters a table win (1143 to 19996)"),
    "tablebase-draw": ("6K1/6p1/3k3p/7P/8/8/8/8 b - - 0 1", 5, "syzygy",
                       "depth 4 is 0 from a table draw"),
    "tablebase-win": ("8/8/8/8/p1p1k3/7K/1P6/8 b - - 0 1", 5, "syzygy",
                      "depth 4 is a table win, 19997 in centipawns"),
    "drawn-by-rule-with-tables": ("8/8/k4pPK/8/8/8/4b3/8 w - - 0 1", 5, "syzygy",
                                  "depth 4 is 0 by insufficient material with the tables loaded"),
    "ambiguous-draw": ("8/8/2k3P1/5pK1/8/8/8/5b2 w - - 0 1", 5, "syzygy",
                       "depth 4 is 0 both by a draw by rule and by a table draw"),
    "unrelated-probes": ("3b4/4k3/3r4/4K3/8/1p6/8/8 w - - 0 1", 5, "syzygy",
                         "lower-equality with the tables: probes answer, the score is an evaluation"),
    "ranked": ("7k/4R3/5K2/8/8/8/8/8 w - - 0 1", 6, "syzygy",
               "a root the tables rank"),
    "blessed-loss": ("8/3B4/8/1R6/5N2/5r2/3K4/5k2 b - - 0 1", 5, "cursed-win",
                     "depth 4 is -1 from a blessed loss (blessed-capture of ../syzygy/options)"),
    "cursed-win": ("8/3B2R1/8/6q1/2r5/4K3/8/6k1 w - - 0 1", 5, "cursed-win",
                   "depth 4 is 1 from a cursed win (cursed-capture of ../syzygy/options with a queen for the knight)"),
    # Added on 2026-12-14 after the expectation review, before any check
    # existed: one ply (a4a3) from random-5:848 of ../syzygy/random-5.tsv,
    # found by scanning every position of random-3 to random-5 and one ply
    # from them for a tie at depth 4 whose kept move is ordinary while a
    # tied move is not (README.md, "Selected origin").
    "selected-origin": ("8/8/8/n7/8/p5k1/1R6/2K5 w - - 0 1", 5, "syzygy",
                        "under searchmoves b2b5 c1b1 both score 0 at depths 3 to 5; D73 keeps b2b5, a draw by rule, "
                        "while c1b1 is reached by a draw by rule and a table draw"),
}

# The runs. Each is one go, or one memory of the search crate, on one table:
# name: (root, MultiPV, searchmoves, table, depths, standing, what it shows).
# depths: the depths searched in order on that memory, e.g. "1-6" or "1-3,5".
# table: "none" (no slot), "empty" (slots, no entry) or "after <run>" (the
# table that run left, searched again by a new go).
# standing: "settled", "settled: <reading>" where the run rests on a
# reading of the rule the coordinator gave in 3f90c89e, or "conditional:
# ..." where a depth's start follows the variation selected at d-1 (variations.tsv).
# No run is open.
RUNS = {
    "fail-high": ("fail-high", 1, (), "none", "1-6", "settled", "one failure at 5, two at 6"),
    "fail-high-empty": ("fail-high", 1, (), "empty", "1-6", "settled", "the same with an empty table"),
    "fail-high-again": ("fail-high", 1, (), "after fail-high-empty", "1-6", "settled",
                        "a second go on the table the first left: its root entry (886 at depth 6) does not centre depth 5"),
    "fail-high-two-variations": ("fail-high", 2, (), "empty", "1-6", "settled", "two variations: full bounds"),
    "fail-high-fresh": ("fail-high", 1, (), "none", "5", "settled", "depth 5 first in its memory: full bounds"),
    "fail-high-gap": ("fail-high", 1, (), "none", "1-3,5", "settled", "depth 4 missing: full bounds at 5"),
    "fail-high-gap-6": ("fail-high", 1, (), "none", "1-4,6", "settled", "depth 5 missing: full bounds at 6"),
    "fail-high-restricted": ("fail-high", 1, ("e5d5", "e5d4"), "empty", "1-6", "settled",
                             "searchmoves e5d5 e5d4: the window is about the eligible score, and no root entry"),
    "fail-low": ("fail-low", 1, (), "none", "1-5", "settled", "one failure at the lower bound"),
    "fail-low-twice": ("fail-low-twice", 1, (), "none", "1-5", "settled", "two failures at the lower bound"),
    "mate-entry": ("mate-entry", 1, (), "none", "1-6", "settled", "into the mate band after an ordinary score"),
    "mate-entry-empty": ("mate-entry", 1, (), "empty", "1-6", "settled", "the same with an empty table"),
    "mated-entry": ("mated-entry", 1, (), "none", "1-6", "settled", "the root mated: into the band, then full on the mate"),
    "upper-equality": ("upper-equality", 1, (), "none", "1-5", "settled", "the result equals the upper bound and fails"),
    "lower-equality": ("lower-equality", 1, (), "none", "1-5", "settled", "the result equals the lower bound and fails"),
    "inside": ("inside", 1, (), "none", "1-6", "settled", "one attempt at each windowed depth"),
    "one-legal-move": ("one-legal-move", 1, (), "none", "1-6", "settled", "one variation requested at a root with one move"),
    "one-legal-move-two-variations": ("one-legal-move", 2, (), "none", "1-6", "settled",
                                      "two requested at a root with one move: read before clipping, full bounds"),
    "evaluated-one": ("evaluated-one", 1, (), "none", "1-5", "settled", "an evaluation of 1 starts a window"),
    "drawn-by-rule": ("drawn-by-rule", 1, (), "none", "1-5", "settled", "a draw by rule at 0 starts a window"),
    "mates-next": ("mates-next", 1, (), "none", "1-5", "settled", "a mate distance for the root: full bounds"),
    "mated-next": ("mated-next", 1, (), "none", "1-5", "settled", "a mate distance against the root: full bounds"),
    "stalemate": ("stalemate", 1, (), "none", "1-5", "settled", "a terminal root: nothing is searched"),
    "tablebase-loss-entry": ("tablebase-loss-entry", 1, (), "none", "1-5", "settled", "into the table band, losing"),
    "tablebase-win-entry": ("tablebase-win-entry", 1, (), "none", "1-5", "settled", "into the table band, winning"),
    "tablebase-draw": ("tablebase-draw", 1, (), "none", "1-5", "settled", "a table draw at 0: full bounds"),
    "tablebase-win": ("tablebase-win", 1, (), "none", "1-5", "settled", "a table win in centipawns: full bounds"),
    "drawn-by-rule-with-tables": ("drawn-by-rule-with-tables", 1, (), "none", "1-5", "settled",
                                  "a draw by rule at 0 with tables loaded starts a window"),
    "ambiguous-draw": ("ambiguous-draw", 1, (), "none", "1-5",
                       "settled: 3f90c89e reading 1 (the kept move g5f5 is a table draw)",
                       "0 with two origins at depth 4; the kept move's own is a table draw"),
    "unrelated-probes": ("unrelated-probes", 1, (), "none", "1-5",
                         "settled: 3f90c89e reading 2 (a probe elsewhere is no reason to bypass a window)",
                         "the tables answer probes; the score is an evaluation"),
    "ranked": ("ranked", 1, (), "none", "1-6", "settled", "a ranked root: full bounds at every depth"),
    "blessed-loss": ("blessed-loss", 1, (), "none", "1-5", "settled", "-1 from a blessed loss: full bounds"),
    "cursed-win": ("cursed-win", 1, (), "none", "1-5", "settled", "1 from a cursed win: full bounds"),
    # Added on 2026-12-14 after the expectation review, before any check
    # existed (README.md, "Added after the expectation review").
    "mates-next-restricted": ("mates-next", 1, ("b1a1", "b1b2", "b1c1"), "none", "1-5", "settled",
                              "searchmoves b1a1 b1b2 b1c1: depth 5 ties all three at a mate; D73 keeps b1c1, "
                              "last in legal order, first; no root entry"),
    "mates-next-restricted-two-variations": ("mates-next", 2, ("b1a1", "b1b2", "b1c1"), "none", "1-5", "settled",
                                             "the same with two variations: b1c1, then b1a1 first in legal order; "
                                             "b1b2, tied, is third and left out"),
    "selected-origin": ("selected-origin", 1, ("b2b5", "c1b1"), "none", "1-5", "settled",
                        "the kept move b2b5 is a draw by rule while the tied c1b1 is also a table draw: a window "
                        "starts at depth 5 (the union of origins would give full bounds)"),
    "ambiguous-draw-restricted": ("ambiguous-draw", 1, ("g6g7", "g5f4"), "none", "1-5",
                                  "conditional: depth 5 follows the source of the variation selected at depth 4 (variations.tsv)",
                                  "searchmoves g6g7 g5f4: D73 keeps g6g7, whose optimal variations at depth 4 end in a "
                                  "table draw or a draw by rule; depth 5 is full or narrow by the variation selected"),
    "ranked-empty": ("ranked", 1, (), "empty", "1-6", "settled",
                     "a ranked root with slots: full bounds, and no exact root write at any depth"),
    "fail-high-fresh-again": ("fail-high", 1, (), "after fail-high-empty", "5", "settled",
                              "depth 5 first in a new go on the table fail-high-empty left: the root entry there "
                              "(886 at depth 6) never centres it, so full bounds"),
}

# The deepest depth at which the plain minimax of the existing references,
# which prunes nothing, is run for a root whose tree is too large for it
# below; deeper scores rest on minimax.py alone (README.md, "Limits").
EXHAUSTIVE_LIMIT = {}

# Interruptions: (run, depth, attempt): a refusal inside that attempt.
INTERRUPTS = [
    ("fail-high", 5, 1), ("fail-high", 5, 2), ("fail-high", 6, 2), ("fail-high", 6, 3),
    ("fail-low", 5, 2), ("fail-low-twice", 5, 3), ("mate-entry", 6, 3), ("tablebase-loss-entry", 5, 3),
    # Added after the expectation review: retries with a transposition
    # table. Each named attempt finishes exact, so it plays every one of the
    # root's five moves: an ask after an accepted play inside it exists
    # whatever the table holds (README.md, item 7).
    ("fail-high-empty", 5, 2), ("fail-high-empty", 6, 3), ("fail-high-again", 5, 2), ("fail-high-again", 6, 3),
]

# Broken copies of this file's reading of the rule, beside rule.FAULTS:
# each must change something a check observes (--controls).
DERIVE_FAULTS = {
    "union-origin": "the origin a window reads is the union over every tied best move, not the kept move's own",
    "no-retention": "ties are ranked in legal order alone: the move of the last finished depth is not kept first (D73)",
    "python-chess-order": "ties follow python-chess's legal order instead of fisher's",
    "mixed-always-full": "a kept move whose optimal variations have different sources gives full bounds whatever variation was "
                         "selected (the reading of 330c285f)",
    "mixed-always-narrow": "a kept move whose optimal variations have different sources starts a window whatever variation was "
                           "selected",
}


def depths_of(text):
    result = []
    for part in text.split(","):
        first, _, last = part.partition("-")
        result.extend(range(int(first), int(last or first) + 1))
    return result


# ---------------------------------------------------------------- scores


class Scores:
    """Every root move's exact score and origin at each depth, from
    minimax.py, cross-checked against the existing plain minimax."""

    def __init__(self, name, cross_check=True):
        fen, deepest, tables, _ = ROOTS[name]
        self.board = chess.Board(fen)
        self.tables = tables
        self.order = legal_order.index(self.board)
        self.python_chess_order = {move: place for place, move in enumerate(self.board.legal_moves)}
        self.depths = {}
        self.hits = {}
        # A root with a tablebase rank is judged by the existing checks of
        # its ranks; only its full bounds are staged here.
        for depth in range(1, 0 if self.ranked() else deepest + 1):
            searcher = minimax.Minimax(minimax.Tables(TABLES[tables]) if TABLES[tables] else None)
            moves = searcher.root_moves(self.board, depth)
            self.depths[depth] = moves
            self.hits[depth] = searcher.tables.hits if searcher.tables else 0
            if cross_check and depth <= EXHAUSTIVE_LIMIT.get(name, deepest):
                check_against_reference(name, self.board, depth, tables, moves)

    def eligible(self, depth, searchmoves):
        moves = self.depths[depth]
        chosen = [m for m in moves if m[0].uci() in searchmoves]
        return chosen or moves

    def ranked(self):
        if not TABLES[self.tables]:
            return False
        reference = syzygy_reference()
        tables = reference.Tables(TABLES[self.tables])
        return not reference.probes_inside(self.board, tables)


def searchmoves_reference():
    sys.path.insert(0, str(HERE.parent / "searchmoves"))
    import reference
    reference.EVALUATION = "tables"
    reference.PAST_THE_HORIZON = True
    return reference


def syzygy_reference():
    path = str(HERE.parent / "syzygy" / "search")
    if path not in sys.path:
        sys.path.insert(0, path)
    import importlib.util
    spec = importlib.util.spec_from_file_location("syzygy_reference", HERE.parent / "syzygy" / "search" / "reference.py")
    module = sys.modules.get("syzygy_reference")
    if module is None:
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        sys.modules["syzygy_reference"] = module
    module.EVALUATION = "tables"
    module.PAST_THE_HORIZON = True
    return module


def second_occurrence(board, root):
    """D121 as ../past-the-horizon/second-occurrence.py asks it."""
    after_root = len(board.move_stack) - root
    return after_root > 1 and board.copy(stack=after_root - 1).is_repetition(2)


def to_fisher(score, mate):
    """The references count a checkmate from 1,000,000; fisher from 100,000."""
    if score > mate - 1000:
        return minimax.CHECKMATE - (mate - score)
    if score < -(mate - 1000):
        return -minimax.CHECKMATE + (mate + score)
    return score


REFERENCE = {}


def check_against_reference(name, board, depth, tables, moves):
    root = len(board.move_stack)
    if TABLES[tables]:
        reference = syzygy_reference()
        d119 = reference.draw_by_rule
        reference.draw_by_rule = lambda b: d119(b) or second_occurrence(b, root)
        try:
            directories = [str(d) for d in TABLES[tables]]
            given = reference.root_scores(board, depth, reference.Tables(directories))
        finally:
            reference.draw_by_rule = d119
        expected = {move: to_fisher(score, reference.MATE) for score, move, _ in given}
    else:
        reference = searchmoves_reference()
        d119 = reference.drawn_by_rule
        reference.drawn_by_rule = lambda b: d119(b) or second_occurrence(b, root)
        try:
            given, _ = reference.root(board, depth, set())
        finally:
            reference.drawn_by_rule = d119
        expected = {move: to_fisher(score, reference.MATE) for score, move, _ in given}
    REFERENCE[name, depth] = expected
    mine = {move: score for move, score, _ in moves}
    if mine != expected:
        differ = {m.uci(): (expected.get(m), mine.get(m)) for m in set(mine) | set(expected) if mine.get(m) != expected.get(m)}
        raise SystemExit(f"{name} depth {depth}: minimax.py and the reference differ: {differ}")


def check_legal_order():
    """legal_order.py, written from the rules crate's source, must give the
    order recorded from the rules crate itself: every position of
    ../legal-move-order/moves.tsv (guarded on main by
    crates/rules/tests/legal_move_order.rs, D179) and the three lists of
    ../principal-variation-search/derive.py. Returns the counts checked."""
    positions, current = {}, None
    for line in (HERE.parent / "legal-move-order" / "moves.tsv").read_text().splitlines():
        fields = line.split("\t")
        if fields[0] == "position":
            current = fields[1]
            positions[current] = (fields[2], [])
        elif fields[0] == "move":
            positions[current][1].append(fields[1])
    source = (HERE.parent / "principal-variation-search" / "derive.py").read_text()
    start = source.index("LEGAL_ORDER = {") + len("LEGAL_ORDER = ")
    recorded_lists = ast.literal_eval(source[start:source.index("}\n", start) + 1])
    for fen, text in recorded_lists.items():
        positions[f"principal-variation-search {fen}"] = (fen, text.split())
    for name, (fen, recorded) in positions.items():
        mine = [move.uci() for move in legal_order.order(chess.Board(fen))]
        if mine != recorded:
            raise SystemExit(f"legal_order.py differs from the recorded order of {name}: {mine} against {recorded}")
    return len(positions), sum(len(moves) for _, moves in positions.values())


def verify_origins(scores):
    """origins.py gives every kept score a window reads again, without
    pruning, on the rules of ../syzygy/search/reference.py: its score must
    equal minimax.py's (and so the references') and its origin tags
    minimax.py's. It stops at the first difference."""
    reference = syzygy_reference()
    checked = []
    for root, depth, move in sorted(SELECTED, key=lambda item: (item[0], item[1], item[2].uci())):
        board = scores[root].board
        directories = [str(d) for d in TABLES[ROOTS[root][2]]]
        tables = reference.Tables(directories) if directories else reference.NO_TABLES
        if not reference.probes_inside(board, tables):
            tables = reference.NO_TABLES
        finder = origins.Origins(reference, tables, len(board.move_stack), second_occurrence)
        value, tags = finder.root_move(board, move, depth)
        value = to_fisher(value, reference.MATE)
        mine = {m: (v, t) for m, v, t in scores[root].depths[depth]}[move]
        if (value, tags) != mine:
            raise SystemExit(f"{root} depth {depth} {move.uci()}: origins.py gives {value}/{'+'.join(sorted(tags))}, "
                             f"minimax.py {mine[0]}/{'+'.join(sorted(mine[1]))}")
        checked.append(f"{root} {depth} {move.uci()}={value}/{'+'.join(sorted(tags))}")
    return checked


# ---------------------------------------------------------------- runs


def uci_list(moves):
    return ",".join(move.uci() for move in moves) or "-"


def ranking(moves, kept, order, fault=None):
    """D73: [(move, score, tags, why)], best first. Among equal-best moves the
    move of the last finished depth (`kept`) stays first, and the others
    keep legal order (`order`, {move: place}); below the best, a higher
    score comes first and equal scores keep legal order."""
    top = max(value for _, value, _ in moves)
    retained = kept if fault != "no-retention" else None
    tied = [move for move, value, _ in moves if value == top]

    def key(entry):
        move, value, _ = entry
        return (-value, 0 if move == retained and value == top else 1, order[move])

    result = []
    for place, (move, value, tags) in enumerate(sorted(moves, key=key), 1):
        same = sum(1 for _, other, _ in moves if other == value)
        if place == 1 and len(tied) == 1:
            why = "the only best"
        elif place == 1 and move == retained:
            why = "kept from the last finished depth (D73)"
        elif place == 1:
            why = "first of the tied in legal order"
        elif same > 1:
            why = "tied, legal order"
        else:
            why = "score"
        result.append((move, value, tags, why))
    return result


# The kept move whose score a window reads, per (root, depth, move), for
# origins.py to give again (verify_origins).
SELECTED = set()


# The optimal variations of a kept move, per (root, depth, move), from origins.py.
VARIATIONS = {}


def kept_variations(scores, root, depth, move):
    """Every optimal variation of the kept `move` at `depth`, each checked on its
    own (check_line), as [(moves, source)]."""
    key = (root, depth, move)
    if key not in VARIATIONS:
        reference = syzygy_reference()
        board = scores[root].board
        directories = [str(d) for d in TABLES[ROOTS[root][2]]]
        tables = reference.Tables(directories) if directories else reference.NO_TABLES
        if not reference.probes_inside(board, tables):
            tables = reference.NO_TABLES
        finder = origins.Origins(reference, tables, len(board.move_stack), second_occurrence)
        value, found = finder.root_move_variations(board, move, depth)
        value = to_fisher(value, reference.MATE)
        mine = {m: v for m, v, _ in scores[root].depths[depth]}[move]
        if value != mine:
            raise SystemExit(f"{root} depth {depth} {move.uci()}: the variations score {value}, minimax.py {mine}")
        for moves, source in found:
            check_variation(root, board, depth, moves, source, value)
        VARIATIONS[key] = found
    return VARIATIONS[key]


def check_variation(root, board, depth, moves, source, score):
    """A variation's endpoint, checked on python-chess and the tables directly:
    every move is legal; no position before the leaf ends the variation (a draw
    by rule, a second occurrence, or a table's exact answer inside the
    depth); past the horizon a move is a capture or a promotion to a queen,
    or the side to move is in check; the leaf is what `source` says; and the
    leaf's value, seen from the root, is `score`."""
    def fail(why):
        raise SystemExit(f"{root} depth {depth} variation {' '.join(m.uci() for m in moves)} ({source}): {why}")
    directories = TABLES[ROOTS[root][2]]
    tables = minimax.Tables(directories) if directories else None
    searcher = minimax.Minimax(tables)
    position = board.copy()
    searcher.root_index = len(position.move_stack)
    for ply, move in enumerate(moves, 1):
        if move not in position.legal_moves:
            fail(f"{move.uci()} is not legal")
        if ply > depth and not (position.is_check() or position.is_capture(move) or move.promotion == chess.QUEEN):
            fail(f"{move.uci()} is past the horizon and neither a capture, a promotion to a queen nor out of check")
        position.push(move)
        last = ply == len(moves)
        drawn = searcher.drawn(position)
        probe = None
        if tables is not None and depth - ply >= 1 and not drawn:
            probe = tables.probe(position, depth - ply, ply)
        if not last and (drawn or (probe and probe[0] == "exact")):
            fail(f"the variation should end after {move.uci()}")
    ply = len(moves)
    if source in ("rule", "second-occurrence"):
        if searcher.drawn(position) != source:
            fail("the leaf is not that draw")
        leaf = 0
    elif source == "tb-exact":
        probe = tables.probe(position, depth - ply, ply) if tables is not None and depth - ply >= 1 else None
        if not probe or probe[0] != "exact":
            fail("the leaf is not a table's exact answer inside the depth")
        leaf = probe[1]
    elif source in ("mate", "stalemate"):
        if position.legal_moves.count() or (source == "mate") != position.is_check():
            fail("the leaf is not that terminal position")
        leaf = ply - minimax.CHECKMATE if source == "mate" else 0
    elif source == "eval":
        if ply < depth or position.is_check():
            fail("standing pat needs the horizon and no check")
        leaf = minimax.pesto.evaluate(position)
    else:
        fail("no check for this source")
    if (leaf if ply % 2 == 0 else -leaf) != score:
        fail(f"the leaf gives {leaf}, not {score} from the root")


def run_lines(name, scores, fault=None, conditional=None):
    """The lines of one run: per depth, its start, attempts, finish and the
    ranked places it reports. A depth whose start depends on which optimal
    variation of the kept move at d-1 the search selected (coordinator,
    2026-12-14, after 330c285f) puts that move's variations and one branch of
    attempts per source in `conditional` (variations.tsv); runs.tsv keeps the
    branch with full bounds."""
    if conditional is None:
        conditional = []
    root, requested, searchmoves, table, depths, _, _ = RUNS[name]
    board = scores[root].board
    lines = []
    if not any(board.legal_moves):
        lines.append(("terminal", name, "-", "no depth is searched; depth 0 is reported"))
        return lines
    ranked = scores[root].ranked()
    order = scores[root].python_chess_order if fault == "python-chess-order" else scores[root].order
    searched = depths_of(depths)
    previous = None
    kept = None
    for depth in searched:
        if ranked:
            attempts = rule.depth_attempts(depth, requested, requested, True, previous, None, fault)
            for number, (low, high, outcome, reason) in enumerate(attempts, 1):
                lines.append(("attempt", name, str(depth), str(number), str(low), str(high), outcome, "-", reason))
            lines.append(("finish", name, str(depth), "-", "-", "none"))
            previous = {"depth": depth, "score": None, "tags": frozenset(), "pv": True}
            continue
        moves = scores[root].eligible(depth, searchmoves)
        restricted = len(moves) < len(scores[root].depths[depth])
        clipped = min(requested, len(moves))
        top, best, tags = minimax.best(moves)
        attempts = rule.depth_attempts(depth, requested, clipped, False, previous, top, fault)
        if previous is not None and previous.get("variations") and previous["depth"] == depth - 1:
            attempts = conditional_attempts(name, depth, requested, clipped, previous, top, fault, conditional)
        for number, (low, high, outcome, reason) in enumerate(attempts, 1):
            lines.append(("attempt", name, str(depth), str(number), str(low), str(high), outcome, str(top), reason))
        entry = "none" if restricted else f"exact {top} at depth {depth}"
        lines.append(("finish", name, str(depth), str(top), uci_list(best), entry))
        places = ranking(moves, kept, order, fault)
        for place, (move, value, own, why) in enumerate(places[:clipped], 1):
            lines.append(("rank", name, str(depth), str(place), move.uci(), str(value), "+".join(sorted(own)), why))
        kept = places[0][0]
        if fault is None and depth + 1 in searched and depth + 1 >= 5:
            SELECTED.add((root, depth, kept))
        # The origin a window reads is the kept move's own (3f90c89e), not
        # the union over the tied moves that roots.tsv shows.
        read = tags if fault == "union-origin" else places[0][2]
        previous = {"depth": depth, "score": top, "tags": read, "pv": True,
                    "hits": scores[root].hits[depth], "restricted": restricted}
        # A kept score whose optimal variations have sources of more than one
        # kind: the source is the variation the search selected, so the next
        # depth is conditional on it (variations.tsv).
        if (fault != "union-origin" and depth + 1 in searched and depth + 1 >= 5
                and len(read) > 1 and not read <= rule.ORDINARY):
            previous["variations"] = (kept, kept_variations(scores, root, depth, kept))
    for run, depth, number in INTERRUPTS:
        if run != name:
            continue
        index = depths_of(depths).index(depth)
        attempted = [line for line in lines if line[0] == "attempt" and line[2] == str(depth)]
        if number > len(attempted):
            # Only a broken rule (--controls) leaves the staged attempt out.
            assert fault is not None, (run, depth, number)
            lines.append(("interrupt", name, str(depth), str(number), "no such attempt"))
            continue
        before = depths_of(depths)[index - 1]
        finish = [line for line in lines if line[0] == "finish" and line[2] == str(before)][0]
        lines.append(("interrupt", name, str(depth), str(number), str(before), finish[3], finish[4], finish[5]))
    return lines


def conditional_attempts(name, depth, requested, clipped, previous, top, fault, conditional):
    """One branch of attempts per source of the kept move's variations at d-1.
    Returns the branch runs.tsv shows: the first with full bounds, or the
    only one if every branch starts alike."""
    kept, found = previous["variations"]
    sources = list(dict.fromkeys(source for _, source in found))
    mixed = any(source in rule.ORDINARY for source in sources) and any(s not in rule.ORDINARY for s in sources)
    branches = {}
    for source in sources:
        read = frozenset({source})
        if fault == "mixed-always-full" and mixed:
            read = frozenset(sources)
        if fault == "mixed-always-narrow" and mixed:
            read = frozenset({"eval"})
        given = dict(previous, tags=read)
        branches[source] = rule.depth_attempts(depth, requested, clipped, False, given, top, fault)
    starts = {source: "full" if attempts[0][3].startswith("full") else "narrow" for source, attempts in branches.items()}
    if len(set(starts.values())) == 1:
        return branches[sources[0]]
    for number, (moves, source) in enumerate(found, 1):
        conditional.append(("variation", name, str(depth - 1), kept.uci(), str(number), " ".join(m.uci() for m in moves),
                            source, starts[source]))
    for source in sources:
        for number, (low, high, outcome, reason) in enumerate(branches[source], 1):
            conditional.append(("branch", name, str(depth), source, str(number), str(low), str(high), outcome,
                                str(top), reason))
    shown = next(source for source in sources if starts[source] == "full")
    return [(low, high, outcome, f"{reason} (if the variation selected at d-1 ends in {shown}; variations.tsv)")
            for low, high, outcome, reason in branches[shown]]


def roots_lines(scores):
    lines = []
    for name, (fen, deepest, tables, what) in ROOTS.items():
        lines.append(("root", name, fen, tables, str(deepest), what))
        if scores[name].ranked():
            continue
        for depth in range(1, deepest + 1):
            moves = scores[name].depths[depth]
            if not moves:
                lines.append(("depth", name, str(depth), "-", "-", "terminal", "-"))
                continue
            top, best, tags = minimax.best(moves)
            every = " ".join(f"{m.uci()}={v}/{'+'.join(sorted(t))}" for m, v, t in moves)
            lines.append(("depth", name, str(depth), str(top), uci_list(best), "+".join(sorted(tags)), every))
    return lines


# ---------------------------------------------------------------- worked controls

# Rule arithmetic alone, on scores chosen by hand. These are not positions:
# they show what the rule gives for each kind of start and each place of
# the score against the bounds, including the equalities and the extremes.
WORKED_STARTS = [
    # depth, requested, clipped, ranked, previous (depth, score, tags) or None, what
    (4, 1, 1, False, (3, 50, "eval"), "depth 4 never narrows"),
    (5, 1, 1, False, (4, 50, "eval"), "depth 5 after depth 4 of the same go"),
    (6, 1, 1, False, (5, 50, "eval"), "depth 6 after depth 5"),
    (5, 1, 1, False, None, "depth 5 with no finished depth in this go"),
    (6, 1, 1, False, (4, 50, "eval"), "depth 6 after depth 4: a gap"),
    (5, 2, 2, False, (4, 50, "eval"), "two variations"),
    (5, 2, 1, False, (4, 50, "eval"), "two variations requested, one eligible move: read before clipping"),
    (5, 1, 1, True, (4, 50, "eval"), "a ranked root"),
    (5, 1, 1, False, (4, 99995, "mate"), "a mate distance the root gives"),
    (5, 1, 1, False, (4, -99996, "mate"), "a mate distance against the root"),
    (5, 1, 1, False, (4, 19996, "tb-bound"), "a tablebase win in centipawns"),
    (5, 1, 1, False, (4, -19996, "tb-bound"), "a tablebase loss in centipawns"),
    (5, 1, 1, False, (4, 0, "tb-exact"), "a tablebase draw"),
    (5, 1, 1, False, (4, 1, "tb-exact"), "a cursed win"),
    (5, 1, 1, False, (4, -1, "tb-exact"), "a blessed loss"),
    (5, 1, 1, False, (4, 0, "eval"), "an evaluation of 0"),
    (5, 1, 1, False, (4, 1, "eval"), "an evaluation of 1"),
    (5, 1, 1, False, (4, -1, "eval"), "an evaluation of -1"),
    (5, 1, 1, False, (4, 0, "rule"), "a draw by rule"),
    (5, 1, 1, False, (4, 0, "unresolved"), "0 whose selected variation is not known: no verified source "
     "(staged at c925dbda as eval+tb-exact)"),
    (5, 1, 1, False, (4, 0, "stalemate"), "0 from a stalemate (origin not named by the rule)"),
    (5, 1, 1, False, (4, 0, "second-occurrence"), "0 from a second occurrence (D121), not a draw by rule"),
    (5, 1, 1, False, (4, 0, "unresolved"), "the kept move's 0 with no verified source for its selected variation "
     "(staged at 330c285f as rule+tb-exact)"),
    (5, 1, 1, False, (4, 12751, "eval"), "the largest evaluation"),
    (5, 1, 1, False, (4, -12751, "eval"), "the smallest evaluation"),
]

# The selection of the origin a window reads (3f90c89e): every move here
# scores 0 at depth 4 and ties at the best; a, b, c are moves in fisher's
# legal order. kept: the first move of depth 3, or None. Then depth 5 starts.
WORKED_SELECTIONS = [
    ("b", (("a", "tb-exact"), ("b", "rule")), "kept b is a draw by rule; a, first in legal order, is a table draw"),
    ("a", (("a", "tb-exact"), ("b", "rule")), "kept a is a table draw; b is a draw by rule"),
    (None, (("a", "rule"), ("b", "tb-exact")), "no kept move: legal order keeps a, a draw by rule"),
    (None, (("a", "tb-exact"), ("b", "rule")), "no kept move: legal order keeps a, a table draw"),
    ("c", (("a", "rule"), ("b", "tb-exact")), "kept c is no longer best: legal order keeps a"),
    ("b", (("a", "eval"), ("b", "unresolved")), "kept b's selected variation is not known: unresolved "
     "(staged at 330c285f as rule+tb-exact)"),
    ("a", (("a", "eval"), ("b", "second-occurrence")), "kept a is an evaluation of 0; b a second occurrence"),
    ("b", (("a", "stalemate"), ("b", "rule")), "kept b is a draw by rule; a ends in stalemate"),
]

# The source of the kept move's score is that of the variation the search
# selected among its optimal variations (coordinator, 2026-12-14, after
# 330c285f): (sources of the optimal variations, source of the selected variation or
# "unresolved", what). Depth 5 then starts from depth 4 at 0.
WORKED_VARIATIONS = [
    (("rule", "tb-exact"), "rule", "the selected variation is a draw by rule; another is a table draw"),
    (("rule", "tb-exact"), "tb-exact", "the selected variation is a table draw; another is a draw by rule"),
    (("eval", "tb-exact"), "eval", "the selected variation stands pat; another is a table draw"),
    (("eval", "tb-exact"), "tb-exact", "the selected variation is a table draw; another stands pat"),
    (("rule", "second-occurrence"), "rule", "the selected variation is a draw by rule; another a second occurrence"),
    (("rule", "second-occurrence"), "second-occurrence", "the selected variation is a second occurrence"),
    (("eval", "stalemate"), "eval", "the selected variation stands pat; another ends in stalemate"),
    (("eval", "rule"), "eval", "both sources ordinary"),
    (("rule", "tb-exact"), "unresolved", "the selected variation is not known"),
]

WORKED_SCORES = [0, 1, -1, 150, -12751, 12751]
WORKED_OFFSETS = [0, 31, -31, 32, -32, 33, -33, 127, -127, 128, -128, 129, -129]


def evaluation_bound():
    """The largest magnitude PeSTO's evaluation can take (README.md, "The
    rule"). It is a weighted mean of the opening and endgame differences,
    so it is at most the larger of the two. Each is at most: the side's own
    king on its best square, less the other king on its worst; eight pawns,
    each a pawn or a promoted queen on its best square; one queen, two rooks,
    two bishops and two knights on their best squares. Every other piece of
    the other side subtracts its value and entry, at least 47, and two
    pieces sharing a square only lowers what this counts."""
    pesto = minimax.pesto
    largest = []
    for phase in pesto.PHASES:
        def best(kind):
            return pesto.VALUES[phase, kind] + max(pesto.PIECE_SQUARE[phase, kind])
        worst_king = pesto.VALUES[phase, chess.KING] + min(pesto.PIECE_SQUARE[phase, chess.KING])
        least = min(pesto.VALUES[phase, kind] + min(pesto.PIECE_SQUARE[phase, kind])
                    for kind in chess.PIECE_TYPES if kind != chess.KING)
        assert least > 0, (phase, least)
        largest.append(best(chess.KING) - worst_king + 8 * max(best(chess.PAWN), best(chess.QUEEN))
                       + best(chess.QUEEN) + 2 * (best(chess.ROOK) + best(chess.BISHOP) + best(chess.KNIGHT)))
    return max(largest)


def worked_lines(fault=None):
    lines = []
    for depth, requested, clipped, ranked, previous, what in WORKED_STARTS:
        given = None
        if previous is not None:
            given = {"depth": previous[0], "score": previous[1], "tags": frozenset(previous[2].split("+")), "pv": True}
        kind, reasons = rule.start(depth, requested, clipped, ranked, given, fault)
        shown = "-" if previous is None else f"{previous[0]}:{previous[1]}:{previous[2]}"
        lines.append(("start", str(depth), str(requested), str(clipped), "yes" if ranked else "no", shown,
                      kind, "; ".join(reasons) or "-", what))
    for kept, tied, what in WORKED_SELECTIONS:
        order = {move: place for place, (move, _) in enumerate(tied)}
        moves = [(move, 0, frozenset(tags.split("+"))) for move, tags in tied]
        if kept is not None and kept not in order:
            order[kept] = len(order)
        first = ranking(moves, kept, order, fault)[0]
        union = frozenset().union(*(tags for _, _, tags in moves))
        read = union if fault == "union-origin" else first[2]
        given = {"depth": 4, "score": 0, "tags": read, "pv": True}
        kind, reasons = rule.start(5, 1, 1, False, given, fault)
        lines.append(("select", kept or "-", " ".join(f"{move}={tags}" for move, tags in tied), first[0],
                      "+".join(sorted(first[2])), kind, "; ".join(reasons) or "-", what))
    for sources, selected, what in WORKED_VARIATIONS:
        mixed = any(s in rule.ORDINARY for s in sources) and any(s not in rule.ORDINARY for s in sources)
        read = frozenset({selected})
        if fault == "mixed-always-full" and mixed:
            read = frozenset(sources)
        if fault == "mixed-always-narrow" and mixed:
            read = frozenset({"eval"})
        given = {"depth": 4, "score": 0, "tags": read, "pv": True}
        kind, reasons = rule.start(5, 1, 1, False, given, fault)
        lines.append(("variation", ",".join(sources), selected, kind, "; ".join(reasons) or "-", what))
    finals = [99995, -99995, 19996, -19996]
    for s in WORKED_SCORES:
        for v in [s + offset for offset in WORKED_OFFSETS] + finals:
            attempts = rule.attempts(s, v, fault)
            shown = " ".join(f"({low},{high}):{outcome}" for low, high, outcome, _ in attempts)
            lines.append(("attempts", str(s), str(v), str(len(attempts)), shown))
    return lines


# ---------------------------------------------------------------- files

HEADERS = {
    "roots.tsv": [
        "# Roots and their plain minimax scores for fisher-2a6.3 (aspiration windows).",
        "# Written by derive.py on python-chess 1.11.2 and Python 3.9.6; see README.md.",
        "# root  name  FEN  tables  deepest-depth  what",
        "# depth  name  depth  score  best-moves  union-origin  every-root-move=score/origin",
        "# Scores are fisher's: centipawns, or +-(100000 - plies) for a mate distance.",
        "# Moves are in python-chess's legal order. union-origin is the union over every tied best move: an",
        "# aggregate, not the origin a window reads, which is the kept move's own (rank lines of runs.tsv).",
    ],
    "runs.tsv": [
        "# Runs, their attempts and what each depth finishes, for fisher-2a6.3.",
        "# Written by derive.py from roots.tsv and rule.py; see README.md.",
        "# run  name  root  multipv  searchmoves  table  depths  standing  what",
        "# attempt  run  depth  number  low  high  outcome  exact-score-of-the-depth  reason",
        "# finish  run  depth  score  best-moves  root-entry",
        "# interrupt  run  depth  inside-attempt  keeps-depth  its-score  its-best-moves  its-root-entry",
        "# rank  run  depth  place  move  score  origin-of-this-move  why   (D73, fisher's legal order; place 1 is kept)",
        "# The root entry is the exact write the search offers for the root, not what a slot holds.",
    ],
    "variations.tsv": [
        "# Depths whose start depends on the variation the search selected at d-1, for fisher-2a6.3.",
        "# Written by derive.py from origins.py and rule.py; see README.md, \"Conditional starts\".",
        "# variation  run  depth(d-1)  kept-move  number  moves(from the root, space-separated UCI, through the leaf)  source  start-at-d",
        "# branch  run  depth(d)  source  number  low  high  outcome  exact-score-of-the-depth  reason",
        "# The reported variation of depth d-1 must equal one complete variation; depth d must then follow that source's branch.",
    ],
    "worked.tsv": [
        "# The rule's arithmetic on chosen numbers, not positions, for fisher-2a6.3.",
        "# Written by derive.py from rule.py; see README.md.",
        "# start  depth  requested  clipped  ranked  previous(depth:score:origin)  start  reasons  what",
        "# attempts  s  v  count  (low,high):outcome ...",
        "# select  kept-at-depth-3  tied-at-depth-4(move=origin, legal order)  kept-at-depth-4  its-origin  start  reasons  what",
        "# variation  sources-of-the-kept-move's-optimal-variations(comma-separated)  source-of-the-selected-variation  start  reasons  what",
        "# The origin unresolved means the selected score's source is not known, never that other variations exist.",
    ],
}


def run_header_lines():
    lines = []
    for name, (root, requested, searchmoves, table, depths, standing, what) in RUNS.items():
        lines.append(("run", name, root, str(requested), ",".join(searchmoves) or "-", table, depths, standing, what))
    return lines


def render(name, lines):
    return "\n".join(HEADERS[name] + ["\t".join(line) for line in lines]) + "\n"


def all_scores():
    scores = {}
    for name in ROOTS:
        print(f"scores for {name}", file=sys.stderr, flush=True)
        scores[name] = Scores(name)
    return scores


def files(scores, fault=None):
    runs = run_header_lines()
    conditional = []
    for name in RUNS:
        runs.extend(run_lines(name, scores, fault, conditional))
    return {
        "roots.tsv": render("roots.tsv", roots_lines(scores)),
        "runs.tsv": render("runs.tsv", runs),
        "worked.tsv": render("worked.tsv", worked_lines(fault)),
        "variations.tsv": render("variations.tsv", conditional),
    }


def main():
    arguments = sys.argv[1:]
    if arguments == ["--controls"]:
        return controls()
    bound = evaluation_bound()
    if bound != max(WORKED_SCORES) or bound + rule.WIDTHS[-1] >= 19_745:
        raise SystemExit(f"the evaluation's bound is {bound}, not the 12751 the rule and worked.tsv use")
    count, moves = check_legal_order()
    print(f"legal order agrees on {count} positions and {moves} moves", file=sys.stderr, flush=True)
    scores = all_scores()
    written = files(scores)
    for line in verify_origins(scores):
        print(f"origin agrees: {line}", file=sys.stderr, flush=True)
    if arguments == ["--check"]:
        differ = [name for name, text in written.items() if (HERE / name).read_text() != text]
        for name in differ:
            print(f"{name} differs from what derive.py writes")
        print("unchanged" if not differ else "", end="\n" if not differ else "")
        return 1 if differ else 0
    if arguments:
        raise SystemExit("usage: derive.py [--check | --controls]")
    for name, text in written.items():
        (HERE / name).write_text(text)
    return 0


def decisive(name, text):
    """The lines of a value file without the reasons, which explain an
    attempt and decide nothing a check observes: an attempt keeps its run,
    depth, number, bounds, outcome and score; a start keeps whether it is
    narrow or full."""
    lines = []
    for line in text.splitlines():
        fields = line.split("\t")
        if name == "runs.tsv" and fields[0] == "attempt":
            fields = fields[:-1]
        if name == "runs.tsv" and fields[0] == "rank":
            fields = fields[:6]
        if name == "worked.tsv" and fields[0] == "start":
            fields = fields[:7]
        if name == "worked.tsv" and fields[0] == "select":
            fields = fields[:4] + fields[5:6]
        if name == "worked.tsv" and fields[0] == "variation":
            fields = fields[:4]
        if name == "variations.tsv" and fields[0] == "branch":
            fields = fields[:-1]
        lines.append("\t".join(fields))
    return lines


def first_difference(old, new):
    for index, (a, b) in enumerate(zip(old, new)):
        if a != b:
            return f"{a}  becomes  {b}"
    return f"{len(old)} lines become {len(new)}" if len(old) != len(new) else None


def controls():
    """Each broken copy of the rule (rule.FAULTS) and of this file's reading
    (DERIVE_FAULTS) changes what a check observes (attempts, bounds,
    outcomes, narrow or full, a reported place) in runs.tsv or, failing
    that, in worked.tsv; a change of reason alone does not count. Each
    broken copy of minimax.py is refused by the reference."""
    scores = all_scores()
    staged = files(scores)
    failed = 0
    for fault, what in list(rule.FAULTS.items()) + list(DERIVE_FAULTS.items()):
        broken = files(scores, fault)
        found = {name: first_difference(decisive(name, staged[name]), decisive(name, broken[name]))
                 for name in ("runs.tsv", "variations.tsv", "worked.tsv")}
        reason_only = not any(found.values()) and any(staged[name] != broken[name] for name in found)
        if found["runs.tsv"]:
            status, first = "caught by runs.tsv", found["runs.tsv"]
        elif found["variations.tsv"]:
            status, first = "caught by variations.tsv", found["variations.tsv"]
        elif found["worked.tsv"]:
            status, first = "worked only", found["worked.tsv"]
        else:
            failed += 1
            status, first = "NOT CAUGHT" + (" (reasons alone change)" if reason_only else ""), "-"
        kind = "rule" if fault in rule.FAULTS else "reading"
        print(f"{kind} fault {fault} ({what}): {status}; first: {first[:220]}", flush=True)
    for fault in MINIMAX_FAULTS:
        caught = minimax_fault_caught(fault)
        if caught is None:
            failed += 1
        print(f"minimax fault {fault}: {'refused at ' + caught if caught else 'NOT REFUSED'}", flush=True)
    return 1 if failed else 0


# ---------------------------------------------------------------- broken copies of minimax.py


class Broken(minimax.Minimax):
    """minimax.py with one rule broken, for --controls."""

    def __init__(self, fault, tables=None):
        evaluate = (lambda board: minimax.pesto.evaluate(board, "floored")) if fault == "evaluation-floored" else None
        super().__init__(tables, evaluate)
        self.fault = fault

    def drawn(self, board):
        drawn = super().drawn(board)
        if self.fault == "no-second-occurrence" and drawn == "second-occurrence":
            return None
        if self.fault == "no-insufficient-material" and drawn == "rule" and board.is_insufficient_material():
            if board.is_repetition(3) or (board.halfmove_clock >= 100 and not board.is_checkmate()):
                return "rule"
            after_root = len(board.move_stack) - self.root_index
            return "second-occurrence" if after_root > 1 and board.copy(stack=after_root - 1).is_repetition(2) else None
        return drawn

    def past_the_horizon(self, board, ply, alpha, beta):
        if self.fault == "checks-past-the-horizon" and not board.is_check() and any(board.legal_moves):
            best, tags = self.evaluate(board), frozenset({"eval"})
            if best > beta:
                return best, tags
            moves = [m for m in board.legal_moves
                     if board.is_capture(m) or m.promotion == chess.QUEEN or board.gives_check(m)]
            for move in minimax.ordered(board, moves):
                value, below = self.child(board, move, 0, ply, max(alpha, best), beta)
                if value > best:
                    best, tags = value, below
                if best > beta:
                    break
            return best, tags
        return super().past_the_horizon(board, ply, alpha, beta)


class BrokenTables(minimax.Tables):
    def __init__(self, fault, directories):
        super().__init__(directories)
        self.fault = fault

    def probe(self, board, remaining, ply):
        probe = super().probe(board, remaining, ply)
        if probe is None:
            return None
        kind, value = probe
        if self.fault == "cursed-win-two" and kind == "exact" and value != 0:
            return kind, 2 * value
        if self.fault == "win-a-ply-short" and kind != "exact":
            return kind, value - 1 if kind == "lower" else value + 1
        return probe


MINIMAX_FAULTS = ["no-second-occurrence", "no-insufficient-material", "checks-past-the-horizon",
                  "evaluation-floored", "cursed-win-two", "win-a-ply-short"]


def minimax_fault_caught(fault):
    """The first staged root and depth, shallowest depths first, where the
    broken minimax.py and the reference disagree, or None."""
    for (name, depth), expected in sorted(REFERENCE.items(), key=lambda item: (item[0][1], item[0][0])):
        fen, _, tables, _ = ROOTS[name]
        board = chess.Board(fen)
        directories = TABLES[tables]
        if fault in ("cursed-win-two", "win-a-ply-short"):
            if not directories:
                continue
            searcher = Broken(None, BrokenTables(fault, directories))
        else:
            searcher = Broken(fault, minimax.Tables(directories) if directories else None)
        moves = searcher.root_moves(board, depth)
        mine = {move: score for move, score, _ in moves}
        if mine != expected:
            move = next(m for m in expected if mine.get(m) != expected[m])
            return f"{name} depth {depth}: {move.uci()} reference {expected[move]}, broken {mine.get(move)}"
    return None


if __name__ == "__main__":
    sys.exit(main())

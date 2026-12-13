"""Derive the staged values of the node check of fisher-r6y D190.

Written on 2026-12-13 for fisher-3zv7 by an author who implements neither
principal variation search nor aspiration windows and writes no check of
`search`. It uses python-chess 1.11.2 and the rules quoted in README.md, and
nothing of fisher: no crate, no test, no output of a search, no prototype.
It imports only `chess` and the standard library.

    uv run --no-project --with chess==1.11.2 python -I -B expectations/past-the-horizon/node-check/derive.py --check

With --check it derives every file again and fails unless the bytes on disk
are the same. With --write it replaces the files. README.md says what each
file holds and where each rule comes from.

The variations are the moves plain minimax plays when it looks past the
horizon without cutoffs (README.md of the directory above, "The rule"):

- inside the depth, every legal move;
- at the horizon and past it, every legal move when the side to move is in
  check, and otherwise every capture, en passant included, and every
  promotion to a queen;
- below a position other than the root that is drawn by rule (D119: a third
  occurrence counting the earlier positions, a halfmove clock of 100 or more
  without checkmate, insufficient material) or that occurred before at a
  position after the root (D121), no move.

No score is computed: without cutoffs the moves played do not depend on the
evaluation.

Added later on 2026-12-13, by the same author, after the coordinator and a
reviewer found that the derivation of traces.tsv counted the plays of a
variation over a whole search, and so accepted a retry seen where it covers
nothing. A trace is now judged search by search (README.md, "Where a repeat
must lie"). Every line of the files staged before stands; lines are added.
"""

import hashlib
import sys
from collections import Counter
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
STAGED = "2026-12-13"
FORTRESS = "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K w - - 0 1"
FORTRESS_BLACK = "k2b4/p1pPp3/P1P1P3/8/8/8/8/7K b - - 0 1"
PROMOTION = "2r4k/1P6/8/8/8/8/8/K7 w - - 0 1"
LAST_PAWN = "7k/8/8/8/8/8/1p6/K1B5 w - - 0 1"

# (name, FEN, earlier moves from the FEN to the root, depth). The root is
# the position after the earlier moves.
CASES = [
    ("fortress-depth-4", FORTRESS, "-", 4),
    ("fortress-depth-6", FORTRESS, "-", 6),
    ("fortress-after-a-return-depth-6", FORTRESS, "h1g1 a8b8 g1h1 b8a8", 6),
    ("fortress-black-to-move-depth-3", FORTRESS_BLACK, "-", 3),
    ("promotion-depth-1", PROMOTION, "-", 1),
    ("promotion-depth-2", PROMOTION, "-", 2),
    ("checkmate-on-the-hundredth-ply-depth-2", "6k1/8/6K1/8/8/8/8/R7 w - - 99 71", "-", 2),
    ("halfmove-clock-of-100-at-the-root-depth-2", "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 100 80", "-", 2),
    ("third-occurrence-at-the-root-depth-1", "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 0 72",
     "e1d1 e5f5 d1e1 f5e5 e1d1 e5f5 d1e1 f5e5", 1),
    ("last-pawn-depth-3", LAST_PAWN, "-", 3),
    # Added for the whole search with one retry inside another.
    ("fortress-black-to-move-depth-5", FORTRESS_BLACK, "-", 5),
]

# What is played below the position a variation reaches.
MOVES = "moves"
ONLY_QUIET = "only-quiet-moves"
CHECKMATE = "checkmate"
STALEMATE = "stalemate"
THIRD = "third-occurrence"
CLOCK = "halfmove-clock"
MATERIAL = "insufficient-material"
SECOND = "second-occurrence"
BELOW = [MOVES, ONLY_QUIET, CHECKMATE, STALEMATE, THIRD, CLOCK, MATERIAL, SECOND]


def identity(board):
    """What makes two positions the same for repetition: the pieces on their
    squares, the side to move, the castling rights and the en passant square
    when a legal en passant capture exists. No clock."""
    return board.epd()


def draw(board, seen, root):
    """The draw that ends the variation at the newest position, or None.

    `seen` holds the identity of every position from the FEN to the newest
    one, and `seen[root]` is the root's. D119 comes first, in the order of
    ../../searchmoves/reference.py, then D121."""
    newest = seen[-1]
    if seen.count(newest) >= 3:
        return THIRD
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return CLOCK
    if board.is_insufficient_material():
        return MATERIAL
    if newest in seen[root + 1:-1]:
        return SECOND
    return None


def same_draws_by_python_chess(board, root):
    """The two repetition rules again, by python-chess's own repetition
    count: a third occurrence over the whole game, and a second occurrence
    over a copy whose moves reach back only to the first position after the
    root (as ../second-occurrence.py asks it)."""
    after_root = len(board.move_stack) - root
    third = board.is_repetition(3)
    second = after_root > 1 and board.copy(stack=after_root - 1).is_repetition(2)
    return third, second


def tried(board, ply, depth):
    """The moves plain minimax plays from a position that is not drawn."""
    moves = list(board.legal_moves)
    if ply >= depth and not board.is_check():
        moves = [move for move in moves
                 if board.is_capture(move) or move.promotion == chess.QUEEN]
    return moves


def walk(board, seen, root, depth, ply, prefix, found):
    """Plays every move of `tried` and records each variation with what is
    played below it. Returns the number of moves played from here."""
    moves = tried(board, ply, depth)
    for move in moves:
        board.push(move)
        seen.append(identity(board))
        variation = prefix + (move.uci(),)
        ended = draw(board, seen, root)
        third, second = same_draws_by_python_chess(board, root)
        assert third == (seen.count(seen[-1]) >= 3), variation
        assert second == (seen[-1] in seen[root + 1:-1]), variation
        if ended is None:
            entry = len(found)
            found.append(None)
            played = walk(board, seen, root, depth, ply + 1, variation, found)
            if played:
                below = MOVES
            elif not any(board.legal_moves):
                below = CHECKMATE if board.is_check() else STALEMATE
            else:
                # A legal move exists and none was played: only possible at
                # the horizon or past it, out of check.
                assert ply + 1 >= depth and not board.is_check(), variation
                below = ONLY_QUIET
            found[entry] = (variation, below, board.fen())
        else:
            found.append((variation, ended, board.fen()))
        board.pop()
        seen.pop()
    return len(moves)


def root_of(fen, earlier):
    """The board at the root, the identities seen so far and the root's index."""
    board = chess.Board(fen)
    assert board.is_valid(), fen
    seen = [identity(board)]
    for move in [] if earlier == "-" else earlier.split():
        board.push_uci(move)
        seen.append(identity(board))
    return board, seen, len(seen) - 1


def variations_of(fen, earlier, depth):
    """Every variation of the case with what is played below it and the FEN
    it reaches, sorted by its moves."""
    board, seen, root = root_of(fen, earlier)
    found = []
    walk(board, seen, root, depth, 0, (), found)
    found.sort()
    moves = [variation for variation, _, _ in found]
    assert len(set(moves)) == len(moves)
    # Every variation but a root move extends another by one move.
    assert all(len(v) == 1 or v[:-1] in set(moves) for v in moves)
    # The order is the order of the lines as bytes.
    lines = [" ".join(v) for v in moves]
    assert lines == sorted(lines, key=lambda line: line.encode())
    return found


def header(*lines):
    return "".join(f"# {line}\n" for line in lines)


PROVENANCE = (
    f"Staged on {STAGED} for fisher-3zv7 (fisher-r6y D190) by an author who implements",
    "neither principal variation search nor aspiration windows and writes no check.",
    "Written by derive.py on python-chess 1.11.2. Nothing here came from fisher.",
)


def case_file(name, fen, earlier, depth, found):
    text = header(
        *PROVENANCE,
        f"Case {name}: {fen}, earlier moves {earlier}, depth {depth}.",
        "Every variation from the root that plain minimax plays when it looks past the",
        "horizon without cutoffs (D119 and D121), one per line: its moves in UCI form",
        "separated by one space, a tab, and what is played below it (README.md). The",
        "lines are sorted as bytes; the order says nothing about a search.",
    )
    return text + "".join(f"{' '.join(v)}\t{below}\n" for v, below, _ in found)


def cases_file(derived):
    text = header(
        *PROVENANCE,
        "One case per line: name, FEN, the earlier moves from the FEN to the root (- for",
        "none), depth, the number of variations in variations/<name>.tsv, the deepest ply,",
        "the number of variations at each ply from ply 1, the number of different positions",
        "the variations reach (pieces, side to move, castling rights and legal en passant;",
        "no clock), and the number of variations for each thing played below them.",
    )
    for name, fen, earlier, depth, found in derived:
        plies = Counter(len(v) for v, _, _ in found)
        deepest = max(plies)
        by_ply = " ".join(str(plies[ply]) for ply in range(1, deepest + 1))
        positions = len({" ".join(reached.split()[:4]) for _, _, reached in found})
        below = Counter(b for _, b, _ in found)
        by_below = " ".join(f"{b}={below[b]}" for b in BELOW if below[b])
        text += (f"{name}\t{fen}\t{earlier}\t{depth}\t{len(found)}\t{deepest}\t{by_ply}"
                 f"\t{positions}\t{by_below}\n")
    return text


SAME_POSITION_CASE = "fortress-depth-4"


def same_position_file(found):
    """The variations of the prototype case that reach a position another of
    its variations reaches, with all six fields of the FEN equal."""
    reached = {}
    for variation, _, fen in found:
        reached.setdefault(fen, []).append(variation)
    text = header(
        *PROVENANCE,
        f"Case {SAME_POSITION_CASE}: each variation that reaches a position another of its",
        "variations reaches, all six fields of the FEN equal. One variation per line: the",
        "FEN reached, a tab, the variation. Each stays its own variation: nothing is",
        "merged by position or by position hash (D190).",
    )
    groups = sorted((fen, sorted(vs)) for fen, vs in reached.items() if len(vs) > 1)
    for fen, variations in groups:
        text += "".join(f"{fen}\t{' '.join(v)}\n" for v in variations)
    return text


# Variations no case plays, chosen by hand next to ones it does: (case,
# variation, why it is outside).
QUIET_PAST = "a-quiet-move-past-the-horizon"
NOT_LEGAL = "not-a-legal-move"
OUTSIDE = [
    ("fortress-depth-4", "h1g1 a8b8 g1h1 b8a8 h1g1", QUIET_PAST),
    ("fortress-depth-4", "h1g1 a8a7", NOT_LEGAL),
    ("fortress-black-to-move-depth-3", "a8b8 h1g1 b8a8 g1f1", QUIET_PAST),
    # The position after f1g1 occurred at ply 1, after the root: D121.
    ("fortress-depth-6", "h1g1 a8b8 g1f1 b8a8 f1g1 a8b8", "below-a-" + SECOND),
    # After the return the root is a second occurrence, and ply 4 a third.
    ("fortress-after-a-return-depth-6", "h1g1 a8b8 g1h1 b8a8 h1g1", "below-a-" + THIRD),
    ("fortress-after-a-return-depth-6", "h1g1 a8b8 g1f1 b8a8 f1g1 a8b8", "below-a-" + THIRD),
    ("fortress-after-a-return-depth-6", "h1g2 a8b8 g2f1 b8a8 f1g2 a8b8", "below-a-" + SECOND),
    ("promotion-depth-1", "b7b8q c8b8 a1a2", QUIET_PAST),
    ("promotion-depth-1", "b7b8", NOT_LEGAL),
    # Past the horizon a promotion to a rook that takes nothing is quiet.
    ("promotion-depth-2", "a1a2 h8g8 b7b8r", QUIET_PAST),
    ("promotion-depth-2", "a1a2 h8g8 b7c8b g8f7", "below-" + MATERIAL),
    ("checkmate-on-the-hundredth-ply-depth-2", "a1a2 g8f8", "below-a-" + CLOCK + "-of-100"),
    ("checkmate-on-the-hundredth-ply-depth-2", "a1a8 g8h7", NOT_LEGAL),
    ("halfmove-clock-of-100-at-the-root-depth-2", "h1h2 e5e4", "below-a-" + CLOCK + "-of-100"),
    ("third-occurrence-at-the-root-depth-1", "e1d1 c2c1", "below-a-" + THIRD),
    ("last-pawn-depth-3", "c1b2 h8g8", "below-" + MATERIAL),
    ("last-pawn-depth-3", "a1a2 b2c1n a2b1", "below-" + MATERIAL),
]


# Variations the cases do play, chosen by hand, with what is played below
# them: the points README.md makes about the draws. (case, variation, below).
PLAYED = [
    # The root comes back at ply 4. Its earlier occurrence is the root, which
    # does not count for D121, so the variation goes on.
    ("fortress-depth-6", "h1g1 a8b8 g1h1 b8a8", MOVES),
    ("fortress-depth-6", "h1g1 a8b8 g1f1 b8a8 f1g1", SECOND),
    # The position after h1g1 is among the earlier positions: a second
    # occurrence in the game, and none after the root.
    ("fortress-after-a-return-depth-6", "h1g1", MOVES),
    ("fortress-after-a-return-depth-6", "h1g1 a8b8 g1h1", MOVES),
    ("fortress-after-a-return-depth-6", "h1g1 a8b8 g1h1 b8a8", THIRD),
    ("fortress-after-a-return-depth-6", "h1g1 a8b8 g1f1 b8a8 f1g1", THIRD),
    ("fortress-after-a-return-depth-6", "h1g2 a8b8 g2f1 b8a8 f1g2", SECOND),
    ("promotion-depth-1", "b7c8q", MOVES),
    ("promotion-depth-1", "b7c8n", MATERIAL),
    ("promotion-depth-2", "a1a2 h8g8 b7b8q", MOVES),
    ("promotion-depth-2", "a1a2 h8g8 b7c8r", MOVES),
    ("checkmate-on-the-hundredth-ply-depth-2", "a1a8", CHECKMATE),
    ("checkmate-on-the-hundredth-ply-depth-2", "a1a2", CLOCK),
    ("halfmove-clock-of-100-at-the-root-depth-2", "c1c2", MOVES),
    ("halfmove-clock-of-100-at-the-root-depth-2", "h1h2", CLOCK),
    ("third-occurrence-at-the-root-depth-1", "e1d1", THIRD),
    ("last-pawn-depth-3", "a1a2 b2c1q", MOVES),
    ("last-pawn-depth-3", "a1a2 b2c1n", MATERIAL),
    ("last-pawn-depth-3", "c1b2", MATERIAL),
    # The root comes back at ply 4 and the variation goes on. The reply then
    # reaches the position of ply 1, which is after the root: D121.
    ("fortress-black-to-move-depth-5", "a8b8 h1g2 b8a8 g2h1", MOVES),
    ("fortress-black-to-move-depth-5", "a8b8 h1g2 b8a8 g2h1 a8b8", SECOND),
    ("fortress-black-to-move-depth-5", "a8b8 h1g1 b8a8 g1h1 a8b8", SECOND),
    ("fortress-black-to-move-depth-5", "a8b8 h1h2 b8a8 h2h1 a8b8", SECOND),
    ("fortress-black-to-move-depth-5", "a8b8 h1g2 b8a8 g2f3 a8b8", ONLY_QUIET),
]


def check_played(derived):
    cases = {name: {v: b for v, b, _ in found} for name, _, _, _, found in derived}
    for case, variation, below in PLAYED:
        assert cases[case].get(tuple(variation.split())) == below, (case, variation)


def why_outside(fen, earlier, depth, variation, inside):
    """Why plain minimax does not play `variation` in the case."""
    moves = tuple(variation.split())
    assert moves not in inside, variation
    longest = max((v for v in inside if moves[:len(v)] == v), key=len, default=())
    board, _, _ = root_of(fen, earlier)
    for move in longest:
        board.push_uci(move)
    # Each is one move beyond a variation the case plays, or a root move.
    assert len(moves) == len(longest) + 1, variation
    move = chess.Move.from_uci(moves[-1])
    if move not in board.legal_moves:
        return NOT_LEGAL
    below = inside[longest] if longest else MOVES
    if below == ONLY_QUIET or (below == MOVES and len(longest) >= depth):
        assert not board.is_check()
        assert not board.is_capture(move) and move.promotion != chess.QUEEN
        return QUIET_PAST
    return {THIRD: "below-a-" + THIRD, SECOND: "below-a-" + SECOND,
            CLOCK: "below-a-" + CLOCK + "-of-100", MATERIAL: "below-" + MATERIAL}[below]


def outside_file(derived):
    cases = {name: (fen, earlier, depth, {v: b for v, b, _ in found})
             for name, fen, earlier, depth, found in derived}
    text = header(
        *PROVENANCE,
        "Variations plain minimax does not play, chosen by hand beside ones it does. One",
        "per line: the case, the variation, and why it is outside: the move after its",
        "longest part that is played is not legal, is a quiet move at the horizon or past",
        "it with the side to move out of check, or follows a position drawn by rule or at",
        "its second occurrence. derive.py finds each reason again from the case.",
    )
    for case, variation, why in OUTSIDE:
        fen, earlier, depth, inside = cases[case]
        derived_why = why_outside(fen, earlier, depth, variation, inside)
        assert derived_why == why, (case, variation, derived_why, why)
        text += f"{case}\t{variation}\t{why}\n"
    return text


# The retry rule of fisher-2a6, "Principal variation search", clause by
# clause. Every number is seen by the side to move at the parent.
DEPTH = "root-depth-below-3"
AT_ROOT = "parent-is-the-root"
PAST = "parent-at-the-horizon-or-past-it"
FIRST = "move-tried-first"
ADJACENT = "no-room-between-lower-and-beta"
NOT_NARROW = "first-search-not-between-lower-and-lower-plus-1"
NO_RESULT = "no-result-of-the-first-search"
AT_LOWER = "result-at-or-below-lower"
AT_BETA = "result-at-or-above-beta"
OTHER_BOUNDS = "second-search-not-between-lower-and-beta"
OTHER_DEPTH = "remaining-depth-changed"

WIDE = 30000
A = "fortress-black-to-move-depth-3"
B = "fortress-black-to-move-depth-5"

# (name, case, parent, move, tried, lower, beta, first search (lower, upper,
# remaining depth) or None, result or None, second search (lower, upper,
# remaining depth), verdict, why), each verdict reasoned by hand in
# README.md.
RETRIES = [
    ("beats-the-best-so-far", A, "a8b8", "h1g2", 2, -180, WIDE,
     (-180, -179, 1), -150, (-180, WIDE, 1), True, []),
    ("one-point-above-lower", A, "a8b8", "h1h2", 3, -151, WIDE,
     (-151, -150, 1), -150, (-151, WIDE, 1), True, []),
    ("one-point-below-beta", A, "a8b8", "h1g2", 2, -180, -100,
     (-180, -179, 1), -101, (-180, -100, 1), True, []),
    ("two-points-between-lower-and-beta", A, "a8b8", "h1g2", 2, 0, 2,
     (0, 1, 1), 1, (0, 2, 1), True, []),
    ("the-shape-of-the-prototype-case", "fortress-depth-4", "h1g1 a8b8", "g1g2", 2, -190, WIDE,
     (-190, -189, 1), -170, (-190, WIDE, 1), True, []),
    ("outer-of-two", "fortress-depth-6", "h1g1 a8b8", "g1g2", 2, -190, WIDE,
     (-190, -189, 3), -170, (-190, WIDE, 3), True, []),
    ("inner-of-two", "fortress-depth-6", "h1g1 a8b8 g1g2 b8a8", "g2f3", 2, -175, WIDE,
     (-175, -174, 1), -160, (-175, WIDE, 1), True, []),
    ("with-captures-below", "last-pawn-depth-3", "a1a2", "h8g7", 2, 300, WIDE,
     (300, 301, 1), 450, (300, WIDE, 1), True, []),
    ("reaching-the-horizon", "last-pawn-depth-3", "a1a2 h8g7", "a2a3", 2, -450, -300,
     (-450, -449, 0), -420, (-450, -300, 0), True, []),
    ("result-at-lower", A, "a8b8", "h1g2", 2, -180, WIDE,
     (-180, -179, 1), -180, (-180, WIDE, 1), False, [AT_LOWER]),
    ("result-below-lower", A, "a8b8", "h1g2", 2, -180, WIDE,
     (-180, -179, 1), -230, (-180, WIDE, 1), False, [AT_LOWER]),
    ("result-at-beta", A, "a8b8", "h1g2", 2, -180, -100,
     (-180, -179, 1), -100, (-180, -100, 1), False, [AT_BETA]),
    ("result-above-beta", A, "a8b8", "h1g2", 2, -180, -100,
     (-180, -179, 1), -60, (-180, -100, 1), False, [AT_BETA]),
    ("the-move-tried-first", A, "a8b8", "h1g1", 1, -WIDE, WIDE,
     (-WIDE, WIDE, 1), -180, (-WIDE, WIDE, 1), False, [FIRST]),
    ("one-point-between-lower-and-beta", A, "a8b8", "h1g2", 2, -180, -179,
     (-180, -179, 1), -179, (-180, -179, 1), False, [ADJACENT]),
    ("first-search-with-the-full-bounds", A, "a8b8", "h1g2", 2, -180, WIDE,
     (-180, WIDE, 1), -150, (-180, WIDE, 1), False, [NOT_NARROW]),
    ("no-first-search-seen", A, "a8b8", "h1g2", 2, -180, WIDE,
     None, None, (-180, WIDE, 1), False, [NOT_NARROW, NO_RESULT]),
    ("second-search-from-the-result", A, "a8b8", "h1g2", 2, -180, WIDE,
     (-180, -179, 1), -150, (-151, WIDE, 1), False, [OTHER_BOUNDS]),
    ("second-search-with-wider-bounds", A, "a8b8", "h1g2", 2, -180, -100,
     (-180, -179, 1), -150, (-WIDE, WIDE, 1), False, [OTHER_BOUNDS]),
    ("second-search-deeper", A, "a8b8", "h1g2", 2, -180, WIDE,
     (-180, -179, 1), -150, (-180, WIDE, 2), False, [OTHER_DEPTH]),
    ("second-search-shallower", "fortress-depth-6", "h1g1 a8b8", "g1g2", 2, -190, WIDE,
     (-190, -189, 3), -170, (-190, WIDE, 2), False, [OTHER_DEPTH]),
    ("at-the-root", "fortress-depth-4", "-", "h1g2", 2, -190, WIDE,
     (-190, -189, 3), -170, (-190, WIDE, 3), False, [AT_ROOT]),
    ("at-depth-2", "promotion-depth-2", "a1a2", "h8g7", 2, -500, WIDE,
     (-500, -499, 0), -450, (-500, WIDE, 0), False, [DEPTH]),
    ("past-the-horizon", "last-pawn-depth-3", "a1a2 h8g7 a2a3", "b2c1q", 2, 300, WIDE,
     (300, 301, 0), 450, (300, WIDE, 0), False, [PAST]),
    # The two retries of one whole search (README.md, "One retry inside
    # another"). Unlike the rows above, their numbers agree with each other
    # and with one evaluation of the case: `check_whole_searches` says so.
    ("outer-in-one-search", B, "a8b8", "h1g2", 2, 60, WIDE,
     (60, 61, 3), 90, (60, WIDE, 3), True, []),
    ("inner-in-one-search", B, "a8b8 h1g2 b8a8", "g2f3", 3, 60, WIDE,
     (60, 61, 1), 90, (60, WIDE, 1), True, []),
]


def retry_faults(depth, parent_ply, tried_at, lower, beta, first, result, second):
    """Every clause of the rule the retry breaks, among those that apply."""
    faults = []
    if depth < 3:
        faults.append(DEPTH)
    if parent_ply == 0:
        faults.append(AT_ROOT)
    if parent_ply >= depth:
        faults.append(PAST)
    if tried_at == 1:
        # The move tried first is searched between the existing bounds; the
        # clauses about a later move do not apply to it.
        return faults + [FIRST]
    if not lower + 1 < beta:
        # The existing bounds are used, and no result lies between them.
        return faults + [ADJACENT]
    if first is None or first[:2] != (lower, lower + 1):
        faults.append(NOT_NARROW)
    if result is None:
        faults.append(NO_RESULT)
    elif result <= lower:
        faults.append(AT_LOWER)
    elif result >= beta:
        faults.append(AT_BETA)
    if second[:2] != (lower, beta):
        faults.append(OTHER_BOUNDS)
    if first is not None and second[2] != first[2]:
        faults.append(OTHER_DEPTH)
    return faults


def number(value):
    return "-" if value is None else str(value)


def retries_file(derived):
    cases = {name: (depth, {v: b for v, b, _ in found})
             for name, _, _, depth, found in derived}
    text = header(
        *PROVENANCE,
        "Retries a search might be seen to make, each judged by the rule of fisher-2a6",
        "(\"Principal variation search\"), by hand, and again by derive.py. One per line:",
        "name, case, root depth, the variation from the root to the parent (- for the",
        "root), the move, its place among the moves tried at the parent (1 is the move",
        "tried first), lower and beta when the move is tried, the first search of the",
        "position after the move (lower, upper, remaining depth), its result, the second",
        "search (lower, upper, remaining depth), the verdict, and every clause broken",
        "(- for none). Every bound and result is seen by the side to move at the parent;",
        "the position after the move is entered with the signs reversed. A dash stands",
        "for something not seen.",
        "Each row is judged alone: would a retry with these numbers, at this parent, be",
        "permitted. The numbers are not scores of the positions, and two rows need not",
        "agree: no search is claimed to show them together. Only the two rows named",
        "*-in-one-search were chosen to come from one search (README.md).",
    )
    for (name, case, parent, move, tried_at, lower, beta, first, result, second,
         permitted, why) in RETRIES:
        depth, inside = cases[case]
        parent_moves = () if parent == "-" else tuple(parent.split())
        assert not parent_moves or parent_moves in inside, name
        position = parent_moves + (move,)
        assert position in inside, name
        # The parent tries at least `tried_at` moves in the case.
        siblings = [v for v in inside if v[:-1] == parent_moves]
        assert len(siblings) >= tried_at, name
        # The remaining depth of the position after the move.
        if first is not None:
            assert first[2] == max(depth - len(position), 0), name
        faults = retry_faults(depth, len(parent_moves), tried_at, lower, beta,
                              first, result, second)
        assert faults == why and permitted == (not faults), (name, faults)
        first_fields = [number(None)] * 3 if first is None else [str(f) for f in first]
        fields = [name, case, str(depth), parent, move, str(tried_at), str(lower), str(beta),
                  *first_fields, number(result), *[str(f) for f in second],
                  "permitted" if permitted else "not-permitted",
                  ", ".join(why) or "-"]
        text += "\t".join(fields) + "\n"
    return text


# How often one variation may be played: once, and once more for each
# permitted retry of a move strictly above it.
NO_RETRY = "no-retry"
NOT_PERMITTED = "retry-not-permitted"
NOT_ABOVE = "retry-not-above-the-variation"
TOO_MANY = "more-plays-than-the-retries-allow"

# (name, case, variation, plays, retries named in RETRIES, verdict, why).
REPEATS = [
    ("a-reply-once", A, "a8b8 h1g2 b8a8", 1, [], True, []),
    ("a-reply-again-under-its-retry", A, "a8b8 h1g2 b8a8", 2,
     ["beats-the-best-so-far"], True, []),
    ("a-reply-again-with-no-retry", A, "a8b8 h1g2 b8a8", 2, [], False, [NO_RETRY]),
    ("a-reply-again-under-a-retry-at-beta", A, "a8b8 h1g2 b8a8", 2,
     ["result-at-beta"], False, [NOT_PERMITTED]),
    ("a-reply-again-under-the-retry-of-another-move", A, "a8b8 h1h2 b8a8", 2,
     ["beats-the-best-so-far"], False, [NOT_ABOVE]),
    ("the-retried-move-itself-again", A, "a8b8 h1g2", 2,
     ["beats-the-best-so-far"], False, [NOT_ABOVE]),
    ("a-reply-three-times-under-one-retry", A, "a8b8 h1g2 b8a8", 3,
     ["beats-the-best-so-far"], False, [TOO_MANY]),
    ("the-reply-of-the-prototype-case", "fortress-depth-4", "h1g1 a8b8 g1g2 b8a8", 2,
     ["the-shape-of-the-prototype-case"], True, []),
    ("the-reply-of-the-prototype-case-with-no-retry", "fortress-depth-4",
     "h1g1 a8b8 g1g2 b8a8", 2, [], False, [NO_RETRY]),
    ("three-plays-under-two-retries", "fortress-depth-6",
     "h1g1 a8b8 g1g2 b8a8 g2f3 a8b8", 3, ["outer-of-two", "inner-of-two"], True, []),
    ("the-inner-move-again-under-the-outer-retry", "fortress-depth-6",
     "h1g1 a8b8 g1g2 b8a8 g2f3", 2, ["outer-of-two", "inner-of-two"], True, []),
    ("the-inner-move-three-times", "fortress-depth-6",
     "h1g1 a8b8 g1g2 b8a8 g2f3", 3, ["outer-of-two", "inner-of-two"], False, [NOT_ABOVE]),
    ("a-capture-past-the-horizon-again", "last-pawn-depth-3", "a1a2 h8g7 a2a3 b2c1q", 2,
     ["with-captures-below"], True, []),
    ("a-capture-past-the-horizon-three-times", "last-pawn-depth-3", "a1a2 h8g7 a2a3 b2c1q", 3,
     ["with-captures-below", "reaching-the-horizon"], True, []),
]


def retry_named(name):
    return next(retry for retry in RETRIES if retry[0] == name)


def repeat_faults(case, variation, plays, retries):
    """Why the plays of one variation are not all permitted."""
    moves = tuple(variation.split())
    allowed, faults = 1, []
    for name in retries:
        _, its_case, parent, move, *_, permitted, _ = retry_named(name)
        above = (() if parent == "-" else tuple(parent.split())) + (move,)
        if not permitted:
            faults.append(NOT_PERMITTED)
        elif its_case != case or len(above) >= len(moves) or moves[:len(above)] != above:
            faults.append(NOT_ABOVE)
        else:
            allowed += 1
    if plays <= allowed:
        return []
    if not retries:
        return [NO_RETRY]
    return faults or [TOO_MANY]


def repeats_file(derived):
    cases = {name: {v for v, _, _ in found} for name, _, _, _, found in derived}
    text = header(
        *PROVENANCE,
        "How often one variation may be played, judged by D190 by hand and again by",
        "derive.py: once, and once more for each permitted retry of a move strictly above",
        "it. One per line: name, case, the variation, the times it is played, the retries",
        "seen (names of retries.tsv, separated by one space, - for none), the verdict, and",
        "why not (- when permitted).",
        "Each row judges a count alone, taking every retry it names as seen once and in",
        "its place. More plays than this are never permitted. As many or fewer are",
        "permitted only where no two of them lie in one search of the parent: that is",
        "judged on a whole search, in traces.tsv (README.md, \"Where a repeat must",
        "lie\"). A row that names two retries does not claim one search shows both.",
    )
    for name, case, variation, plays, retries, permitted, why in REPEATS:
        assert tuple(variation.split()) in cases[case], name
        faults = repeat_faults(case, variation, plays, retries)
        assert faults == why and permitted == (not faults), (name, faults)
        text += "\t".join([name, case, variation, str(plays), " ".join(retries) or "-",
                           "permitted" if permitted else "not-permitted",
                           ", ".join(why) or "-"]) + "\n"
    return text


# Whole searches, as a check might see them.
ACCEPTED = "accepted"
OUTSIDE_REFERENCE = "a-variation-outside-the-reference"
COUNTED_NOT_PLAYED = "a-node-counted-with-no-move-played"
PLAYED_NOT_COUNTED = "a-move-played-and-not-counted"
PLAYED_NOT_ASKED = "a-move-played-without-asking"
ASKED_NOT_PLAYED = "allowed-and-no-move-played"
REFUSED_PLAYED = "a-refused-move-played"
REFUSED_CHARGED = "a-refused-move-charged"
REPEAT = "a-variation-played-again-with-no-permitted-retry"

ALLOWED = ("ask", "allowed")
REFUSED = ("ask", "refused")
ONCE = ["a8b8", "a8b8 h1g1", "a8b8 h1g1 b8a8", "a8b8 h1g2", "a8b8 h1g2 b8a8",
        "a8b8 h1h2", "a8b8 h1h2 b8a8"]
AGAIN = ONCE[:5] + ["a8b8 h1g2 b8a8"] + ONCE[5:]
THRICE = ONCE[:5] + ["a8b8 h1g2 b8a8"] * 2 + ONCE[5:]
DUE = ("retry", "beats-the-best-so-far")


def asked(variations):
    """Each move asked about, allowed and played."""
    return [event for variation in variations for event in (ALLOWED, ("play", variation))]


def retry_before(events, index, name):
    """`events`, with the retry `name` seen before the event at `index`."""
    return events[:index] + [("retry", name)] + events[index:]


def with_retry(name):
    """`AGAIN`, with the retry `name` seen before the reply is played again."""
    return retry_before(asked(AGAIN), 10, name)


def without(events, index):
    return events[:index] + events[index + 1:]


# The search of `B` with one retry inside another, written by hand from
# README.md, "One retry inside another". White's three moves at ply 1 are
# tried as g1, g2, h2.
G1, G2, H2 = "a8b8 h1g1 b8a8", "a8b8 h1g2 b8a8", "a8b8 h1h2 b8a8"


def each_with_its_reply(parent, moves):
    """Each of White's `moves` at `parent`, followed by Black's one reply."""
    return [variation for move in moves.split()
            for variation in (f"{parent} {move}", f"{parent} {move} a8b8")]


# The move tried first, between the widest bounds: nothing is asked twice.
MOVE_TRIED_FIRST = (["a8b8", "a8b8 h1g1", G1]
                    + each_with_its_reply(G1, "g1g2 g1f1 g1f2 g1h1 g1h2"))
# h1g2 between 60 and 61: the third move below it reaches 61 and ends it.
FIRST_SEARCH = ["a8b8 h1g2", G2] + each_with_its_reply(G2, "g2f1 g2f2 g2f3")
# h1g2 again between 60 and the widest bound, as far as the first search of g2f3.
SECOND_SEARCH = [G2] + each_with_its_reply(G2, "g2f1 g2f2 g2f3")
# g2f3 again between 60 and the widest bound, then White's other five moves.
INNER_AND_REST = [f"{G2} g2f3 a8b8"] + each_with_its_reply(G2, "g2g1 g2g3 g2h1 g2h2 g2h3")
# h1h2 between 90 and 91: no move reaches 91.
LAST_MOVE = ["a8b8 h1h2", H2] + each_with_its_reply(H2, "h2g1 h2g2 h2g3 h2h1 h2h3")
OUTER, INNER = ("retry", "outer-in-one-search"), ("retry", "inner-in-one-search")
NESTED = (asked(MOVE_TRIED_FIRST + FIRST_SEARCH) + [OUTER] + asked(SECOND_SEARCH) + [INNER]
          + asked(INNER_AND_REST + LAST_MOVE) + [("finished", 51)])
# The same plays, with the inner retry seen under the play of g2f3 that the
# first search of h1g2 makes, and none where the reply is played again.
NESTED_MISPLACED = (asked(MOVE_TRIED_FIRST + FIRST_SEARCH) + [INNER, OUTER]
                    + asked(SECOND_SEARCH + INNER_AND_REST + LAST_MOVE) + [("finished", 51)])

# Review of 5d1d1ad1: move the inner retry and its reply just after the
# outer retry. Play 22 then has no play of g2f3 in the new search to follow.
NESTED_STALE = (asked(MOVE_TRIED_FIRST + FIRST_SEARCH) + [OUTER, INNER]
                + asked(INNER_AND_REST[:1] + SECOND_SEARCH + INNER_AND_REST[1:] + LAST_MOVE)
                + [("finished", 51)])

# (name, case, events, verdict, the plays no retry covers). A play is named
# by its number among the plays of the trace, from 1; each was found by hand.
# The first thirteen are the traces staged first, with their verdicts.
TRACES = [
    ("every-variation-once", A, asked(ONCE) + [("finished", 7)], ACCEPTED, []),
    ("a-charge-too-many", A, asked(ONCE) + [("finished", 8)], COUNTED_NOT_PLAYED, []),
    ("a-charge-missing", A, asked(ONCE) + [("finished", 6)], PLAYED_NOT_COUNTED, []),
    ("a-move-played-without-asking", A, without(asked(ONCE), 8) + [("finished", 7)],
     PLAYED_NOT_ASKED, []),
    ("allowed-and-not-played", A, asked(ONCE) + [ALLOWED, ("finished", 7)],
     ASKED_NOT_PLAYED, []),
    ("a-refusal-ends-the-search", A, asked(ONCE[:4]) + [REFUSED, ("interrupted", 4)],
     ACCEPTED, []),
    ("a-refused-move-charged", A, asked(ONCE[:4]) + [REFUSED, ("interrupted", 5)],
     REFUSED_CHARGED, []),
    ("a-refused-move-played", A,
     asked(ONCE[:4]) + [REFUSED, ("play", ONCE[4]), ("interrupted", 5)], REFUSED_PLAYED, []),
    ("a-quiet-move-past-the-horizon-in-place-of-a-reply", A,
     asked(ONCE[:3] + ["a8b8 h1g1 b8a8 g1f1"] + ONCE[3:6]) + [("finished", 7)],
     OUTSIDE_REFERENCE, []),
    ("a-reply-again-under-a-permitted-retry", A,
     with_retry("beats-the-best-so-far") + [("finished", 8)], ACCEPTED, []),
    ("a-reply-again-with-no-retry", A, asked(AGAIN) + [("finished", 8)], REPEAT, [6]),
    ("a-reply-again-under-a-retry-at-beta", A,
     with_retry("result-at-beta") + [("finished", 8)], REPEAT, [6]),
    ("a-reply-again-and-not-counted", A,
     with_retry("beats-the-best-so-far") + [("finished", 7)], PLAYED_NOT_COUNTED, []),
    # Added: the plays and the retry of the control, with the retry seen
    # elsewhere. Both plays of the reply then lie in one search of its parent.
    ("a-retry-seen-after-both-plays-of-the-reply", A,
     retry_before(asked(AGAIN), 12, DUE[1]) + [("finished", 8)], REPEAT, [6]),
    ("a-retry-seen-before-either-play-of-the-reply", A,
     retry_before(asked(AGAIN), 8, DUE[1]) + [("finished", 8)], REPEAT, [6]),
    ("a-retry-seen-after-the-next-move-is-searched", A,
     retry_before(asked(AGAIN), 16, DUE[1]) + [("finished", 8)], REPEAT, [6]),
    # One play of the move has one second search, however often the retry is seen.
    ("the-same-retry-seen-twice-and-the-reply-played-three-times", A,
     retry_before(retry_before(asked(THRICE), 12, DUE[1]), 10, DUE[1]) + [("finished", 9)],
     REPEAT, [7]),
    # The retried move is played once in one search of its parent.
    ("the-retried-move-played-again-for-its-retry", A,
     asked(ONCE[:5]) + [DUE] + asked(ONCE[3:]) + [("finished", 9)], REPEAT, [6]),
    ("a-reply-three-times-under-a-retry-inside-a-retry", B, NESTED, ACCEPTED, []),
    ("the-inner-retry-seen-in-the-first-search-of-the-outer-move", B, NESTED_MISPLACED,
     REPEAT, [29]),
    ("the-inner-retry-before-its-parent-is-reached-again", B, NESTED_STALE, REPEAT, [22]),
]


def plays_no_retry_covers(case, events):
    """Number plays from 1. Report each play whose parent is no longer
    on the line or whose move was already played in this parent search.

    One search of a position plays each move from it at most once. A play
    is followed by one search of the position it reaches. A permitted retry
    of that move, seen while the play is still on the line, ends that
    search and begins a second, and nothing begins a third. A retry seen
    anywhere else, or not permitted, begins no search.

    `line` is the root and then each play still on the line: the variation,
    the variations played so far in the search of it now running, and
    whether that search is its second."""
    line = [[(), set(), False]]
    faults, number = [], 0
    for kind, argument in events:
        if kind == "play":
            number += 1
            moves = tuple(argument.split())
            # A reply cannot follow a move from a search that has ended.
            if not any(entry[0] == moves[:-1] for entry in line):
                faults.append(number)
                continue
            while line[-1][0] != moves[:-1]:
                line.pop()
            if moves in line[-1][1]:
                faults.append(number)
            line[-1][1].add(moves)
            line.append([moves, set(), False])
        elif kind == "retry":
            _, its_case, parent, move, *_, permitted, _ = retry_named(argument)
            position = (() if parent == "-" else tuple(parent.split())) + (move,)
            at = next((index for index, entry in enumerate(line) if entry[0] == position), None)
            if at is not None and its_case == case and permitted and not line[at][2]:
                # The first search has returned, including all its descendants.
                del line[at + 1:]
                line[at][1:] = [set(), True]
    return faults


def trace_faults(case, events, inside):
    """Every condition of D190 the trace breaks."""
    faults = []
    plays = []
    pending = refused = False
    after_refusal = 0
    for kind, argument in events[:-1]:
        if kind == "ask":
            if pending:
                faults.append(ASKED_NOT_PLAYED)
            pending = argument == "allowed"
            refused = refused or argument == "refused"
        elif kind == "play":
            plays.append(argument)
            if refused:
                after_refusal += 1
            elif not pending:
                faults.append(PLAYED_NOT_ASKED)
            pending = False
        else:
            # No trace shows a retry between a callback and its play.
            assert kind == "retry" and not pending
    if pending:
        faults.append(ASKED_NOT_PLAYED)
    if after_refusal:
        faults.append(REFUSED_PLAYED)
    end, nodes = events[-1]
    assert (end == "interrupted") == refused
    if nodes > len(plays):
        faults.append(REFUSED_CHARGED if refused else COUNTED_NOT_PLAYED)
    if nodes < len(plays):
        faults.append(PLAYED_NOT_COUNTED)
    if any(tuple(play.split()) not in inside for play in plays):
        faults.append(OUTSIDE_REFERENCE)
    if plays_no_retry_covers(case, events[:-1]):
        faults.append(REPEAT)
    return faults


def traces_file(derived):
    inside = {name: {v for v, _, _ in found} for name, _, _, _, found in derived}
    text = header(
        *PROVENANCE,
        f"Whole searches of the case {A}, as a check of D190 might see them,",
        "each judged by hand and again by derive.py. One event per line: the trace, the",
        "event and its argument. `case` names the case. `ask` is the callback before a",
        "node, `allowed` or `refused`. `play` is a move actually played, as the variation",
        "it completes. `retry` names a retry of retries.tsv seen at that point. `finished`",
        "is the node count the search reports, `interrupted` the nodes it had counted when",
        "it was refused. `verdict` is `accepted` or the one condition broken. The order of",
        "the moves at a position is an example and no part of any verdict.",
        "Seven traces were added after the first thirteen, the last two of them of the case",
        f"{B}. A `retry` is seen where the first search of the",
        "position after its move has returned and the second begins: the plays below the",
        "move before it are the first search's, and those after it the second's. Where it",
        "is seen is part of the verdict (README.md, \"Where a repeat must lie\").",
        "Review of the nested control supplied one more trace of that same case.",
    )
    for name, case, events, verdict, not_covered in TRACES:
        faults = trace_faults(case, events, inside[case])
        assert faults == ([] if verdict == ACCEPTED else [verdict]), (name, faults)
        assert plays_no_retry_covers(case, events[:-1]) == not_covered, name
        rows = [("case", case), *events, ("verdict", verdict)]
        text += "".join(f"{name}\t{kind}\t{argument}\n" for kind, argument in rows)
    return text


# One evaluation, chosen by hand, for each accepted trace: the score, for
# White, of every position where nothing is played and no draw applies, by
# the square of White's king. They are not fisher's scores. Then the parents
# whose first move tried is not the first in the order of the variations.
WHOLE_SEARCHES = [
    ("every-variation-once", {"g1": -150, "g2": -180, "h2": -200}, {}),
    ("a-reply-again-under-a-permitted-retry", {"g1": -180, "g2": -150, "h2": -200}, {}),
    ("a-reply-three-times-under-a-retry-inside-a-retry",
     {"g2": 60, "f1": 40, "f2": 50, "h2": 45, "f3": 90, "g1": 70, "g3": 80, "h3": 65},
     {G1: "g1g2"}),
]


def searched_by_the_rule(depth, found, evaluation, tried_first):
    """The plays and retries of one search of a case that follows the rule of
    fisher-2a6 quoted in README.md, on the scores of `evaluation`, with no
    table and no allowance for a tie. Only for a case with one root move
    and nothing played at the horizon or past it.

    It is here to show that the numbers of an accepted trace agree with
    each other. It is no search of fisher's and judges none."""
    inside = {variation: below for variation, below, _ in found}
    reached = {variation: fen for variation, _, fen in found}
    replies = {}
    for variation in sorted(inside):
        replies.setdefault(variation[:-1], []).append(variation)
    for parent, move in tried_first.items():
        first = tuple(parent.split()) + (move,)
        replies[first[:-1]].remove(first)
        replies[first[:-1]].insert(0, first)
    assert depth >= 3 and len(replies[()]) == 1
    events, scored = [], set()

    def score(variation):
        """For the side to move where nothing is played below: a draw is 0."""
        if inside[variation] in (THIRD, CLOCK, MATERIAL, SECOND):
            return 0
        board = chess.Board(reached[variation])
        assert inside[variation] == ONLY_QUIET and board.turn == chess.WHITE, variation
        scored.add((chess.square_name(board.king(chess.WHITE)), board.king(chess.BLACK)))
        return evaluation[chess.square_name(board.king(chess.WHITE))]

    def search(variation, lower, upper):
        """The result for the side to move, asked between `lower` and `upper`."""
        if variation and inside[variation] != MOVES:
            return score(variation)
        assert len(variation) < depth, variation
        best = -WIDE
        for place, reply in enumerate(replies[variation], 1):
            effective = max(lower, best)
            remaining = depth - len(reply)
            events.append(("play", " ".join(reply)))
            if not variation or place == 1 or not effective + 1 < upper:
                result = -search(reply, -upper, -effective)
            else:
                result = -search(reply, -effective - 1, -effective)
                if effective < result < upper:
                    events.append(("retry", (" ".join(variation), reply[-1], place, effective,
                                             upper, (effective, effective + 1, remaining),
                                             result, (effective, upper, remaining))))
                    result = -search(reply, -upper, -effective)
            best = max(best, result)
            if best >= upper:
                break
        return best

    search((), -WIDE, WIDE)
    # One evaluation of the position: Black's king stands on one square in
    # every position scored, and every score chosen is used.
    assert len({black for _, black in scored}) == 1
    assert {white for white, _ in scored} == set(evaluation)
    return events


def check_whole_searches(derived):
    """Each accepted trace named in WHOLE_SEARCHES is the search the rule
    makes on its evaluation: the same plays in the same order, and each
    retry where its row of RETRIES says, with that row's numbers."""
    cases = {name: (depth, found) for name, _, _, depth, found in derived}
    for name, evaluation, tried_first in WHOLE_SEARCHES:
        _, case, events, verdict, _ = next(trace for trace in TRACES if trace[0] == name)
        assert verdict == ACCEPTED, name
        seen = []
        for kind, argument in events:
            if kind == "retry":
                _, its_case, parent, move, *numbers, permitted, _ = retry_named(argument)
                assert its_case == case and permitted, argument
                seen.append((kind, (parent, move, *numbers)))
            elif kind == "play":
                seen.append((kind, argument))
        assert events[-1] == ("finished", sum(kind == "play" for kind, _ in seen)), name
        assert seen == searched_by_the_rule(*cases[case], evaluation, tried_first), name


def files():
    """Every derived file: its path below this directory and its text."""
    derived = [(name, fen, earlier, depth, variations_of(fen, earlier, depth))
               for name, fen, earlier, depth in CASES]
    check_played(derived)
    written = {"cases.tsv": cases_file(derived)}
    for name, fen, earlier, depth, found in derived:
        written[f"variations/{name}.tsv"] = case_file(name, fen, earlier, depth, found)
    prototype = next(found for name, _, _, _, found in derived if name == SAME_POSITION_CASE)
    written["same-position.tsv"] = same_position_file(prototype)
    written["outside.tsv"] = outside_file(derived)
    written["retries.tsv"] = retries_file(derived)
    written["repeats.tsv"] = repeats_file(derived)
    written["traces.tsv"] = traces_file(derived)
    check_whole_searches(derived)
    return written


def digests(written):
    """SHA256SUMS: the derived files and the two scripts, as `shasum -a 256` prints them."""
    texts = {path: text.encode() for path, text in written.items()}
    for script in ("derive.py", "cross-check.py"):
        texts[script] = (HERE / script).read_bytes()
    return "".join(f"{hashlib.sha256(texts[path]).hexdigest()}  {path}\n"
                   for path in sorted(texts))


def main():
    if sys.argv[1:] not in (["--check"], ["--write"]):
        raise SystemExit("usage: derive.py --check | --write")
    assert chess.__version__ == "1.11.2", chess.__version__
    written = files()
    written["SHA256SUMS"] = digests(written)
    if sys.argv[1] == "--write":
        for path, text in written.items():
            target = HERE / path
            target.parent.mkdir(exist_ok=True)
            target.write_bytes(text.encode())
        print(f"wrote {len(written)} files")
        return
    wrong = [path for path, text in written.items()
             if not (HERE / path).is_file() or (HERE / path).read_bytes() != text.encode()]
    extra = sorted(str(path.relative_to(HERE)) for path in (HERE / "variations").iterdir()
                   if str(path.relative_to(HERE)) not in written)
    if wrong or extra:
        raise SystemExit(f"differs from the derivation: {wrong + extra}")
    print(f"{len(written)} files are as derived")


if __name__ == "__main__":
    main()

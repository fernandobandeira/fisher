"""Write the value files of this directory. README.md describes them.

    python3 -I -B derive.py <tables>            # write them
    python3 -I -B derive.py <tables> --check    # exit 1 if any differs

<tables> is a directory holding the six tables tables.sha256 names. The other
tables come from ../../fixtures/syzygy. Written for fisher-d4k.2.3 on
2026-12-23 on python-chess 1.11.2 by an author who writes no verifier, test or
production code in iteration 18. Nothing here came from fisher.

The positions below are inputs. Every other value is worked out: legal moves
and checks by python-chess, evaluations by ../piece-square-tables/pesto.py,
scores by rule.py, mate distances by the exhaustive walk here, which has no
evaluation, and table results by python-chess's Syzygy reader. Each row marked
"-mirrored" is its partner with the ranks mirrored and the colors exchanged,
worked out again from the start. A position given by its game is mirrored by
playing the mirrored moves, so its counters are those that game gives.
"""

import hashlib
from pathlib import Path
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rule  # noqa: E402

FIXTURES = HERE.parents[1] / "fixtures" / "syzygy"
STAGED = (
    "# Staged for fisher-d4k.2.3 on 2026-12-23 by an author who writes no verifier,\n"
    "# test or production code in iteration 18. Dormant: nothing reads this file.\n"
    "# Written by derive.py on python-chess 1.11.2. README.md gives the sources and\n"
    "# says what each column means. No value came from fisher.\n"
)
YES = {True: "yes", False: "no"}

# ---------------------------------------------------------------------------
# Eligibility. (id, FEN, moves played from it)
MATED = "4k3/1ppp4/8/8/8/8/1PPP4/1NK1r3 w - - 0 1"
ELIGIBILITY = [
    ("start", chess.STARTING_FEN),
    ("eight", "1Nk5/K2p4/3P4/8/1p6/1P3p2/8/8 w - - 0 1"),
    ("seven", "1Nk5/K2p4/3P4/8/8/1P3p2/8/8 w - - 0 1"),
    ("nine", "1Nk5/K2p4/3P4/8/1p6/1P3p2/5P2/8 w - - 0 1"),
    ("eight-before-a-capture", "8/3n4/8/3p1k2/3P1p2/5K1N/5p2/8 w - - 0 1"),
    ("seven-after-the-capture", "8/3n4/8/3p1k2/3P1p2/5K1N/5p2/8 w - - 0 1", "h3f2"),
    ("eight-before-en-passant", "4k1n1/8/8/2pPp3/8/8/4P3/4K1N1 w - e6 0 2"),
    ("seven-after-en-passant", "4k1n1/8/8/2pPp3/8/8/4P3/4K1N1 w - e6 0 2", "d5e6"),
    ("two-kings", "4k3/8/8/8/8/8/8/4K3 w - - 0 1"),
    ("pawns-alone", "4k3/1ppp4/8/8/8/8/1PPP4/4K3 w - - 0 1"),
    ("pawns-and-a-knight", "4k3/1ppp4/8/8/8/8/1PPP4/4K1N1 w - - 0 1"),
    ("pawns-and-a-bishop", "4k3/1ppp4/8/8/8/8/1PPP4/4KB2 w - - 0 1"),
    ("pawns-and-a-rook", "4k3/1ppp4/8/8/8/8/1PPP4/R3K3 w - - 0 1"),
    ("pawns-and-a-queen", "4k3/1ppp4/8/8/8/8/1PPP4/3QK3 w - - 0 1"),
    ("pawns-against-a-knight", "4k1n1/1ppp4/8/8/8/8/1PPP4/4K3 w - - 0 1"),
    ("pawns-against-a-queen", "3qk3/1ppp4/8/8/8/8/1PPP4/4K3 w - - 0 1"),
    ("king-alone", "r3k3/ppppp3/8/8/8/8/8/7K w - - 0 1"),
    ("king-alone-to-face", "4k3/8/8/8/8/8/PPPPP3/R5K1 w - - 0 1"),
    ("before-a-promotion", "6k1/1P3ppp/8/8/8/8/5PPP/6K1 w - - 0 1"),
    ("after-a-promotion", "6k1/1P3ppp/8/8/8/8/5PPP/6K1 w - - 0 1", "b7b8n g8h8"),
    ("after-the-other-color-promoted", "4k3/1ppp4/8/8/8/6K1/pPPP4/8 b - - 0 1", "a2a1q"),
    ("promoted-bishop", "4k3/1ppp4/8/8/8/7K/pPPP4/8 b - - 0 1", "a2a1b h3g3"),
    ("seven-pawns-alone", "4k3/1ppp4/8/8/8/8/1PP5/4K3 w - - 0 1"),
    ("in-check", "4k3/1ppp4/8/8/4r3/8/1PPP4/R3K3 w - - 0 1"),
    ("not-in-check", "4k3/1ppp4/8/8/5r2/8/1PPP4/R3K3 w - - 0 1"),
    ("in-double-check", "4k3/1ppp4/8/8/4r3/5n2/1PPP4/R3K3 w - - 0 1"),
    ("in-check-by-a-pawn", "4k1n1/1pp5/8/8/8/8/1PPp4/R3K3 w - - 0 1"),
    ("in-check-pawns-alone", "4k3/1ppp4/8/8/4r3/8/1PPP4/4K3 w - - 0 1"),
    ("in-check-seven", "4k3/2pp4/8/8/4r3/8/2P5/R3K3 w - - 0 1"),
    ("all-three", "4k3/2pp4/8/8/4r3/8/2PP4/4K3 w - - 0 1"),
    ("stalemate", "7k/8/8/p7/P7/5p1p/5P1P/6BK w - - 0 1"),
    ("in-check-with-one-escape", "4k3/1ppp4/8/8/8/8/PPP5/R1K1r3 w - - 0 1"),
    ("checkmate", MATED),
]


def eligibility():
    yield ("id fen start earlier-moves side pieces piece-besides-king-and-pawns in-check legal-moves "
           "terminal forbidden-by").split()
    for name, start, *moves in ELIGIBILITY:
        for name, board in both(name, played(start, *moves)):
            seen = rule.facts(board)
            terminal = "no" if seen["legal"] else "checkmate" if seen["check"] else "stalemate"
            yield [
                name, board.fen(), *game(board), "w" if board.turn else "b", seen["pieces"], YES[seen["piece"]],
                YES[seen["check"]], seen["legal"], terminal, ",".join(rule.safeguards(board)) or "none",
            ]


def played(start, moves=""):
    board = chess.Board(start)
    for move in moves.split():
        board.push_uci(move)
    return board


def game(board):
    """The start and the moves, where the position is given by its game."""
    if not board.move_stack:
        return "-", "-"
    return board.root().fen(), " ".join(move.uci() for move in board.move_stack)


def both(name, board):
    if not board.is_valid():
        raise SystemExit(f"{name}: {board.fen()} is not a position a game can hold: {board.status()!r}")
    yield name, board
    yield name + "-mirrored", mirrored(board)


def mirrored(board):
    """The mirror image, played again when there are earlier positions."""
    start = board.root().mirror()
    for move in board.move_stack:
        start.push(chess.Move(chess.square_mirror(move.from_square), chess.square_mirror(move.to_square), move.promotion))
    return start


# ---------------------------------------------------------------------------
# Cutoffs. CONTROL meets every condition with these values.
CONTROL = "1Nk5/K2p4/3P4/8/1p6/1P3p2/8/8 w - - 0 1"
DEFAULT = {"ply": 1, "below": False, "remaining": 3, "wide": None, "earlier": None}


def case(name, fen, beta, refused, **changes):
    return {**DEFAULT, "name": name, "fen": fen, "beta": beta, "refused": refused, **changes}


REPEATED = "8/1B2nk1p/7P/3p4/3P4/3K4/8/8 w - - 0 1"
ROUND = "b7c8 f7e8 c8b7 e8f7"  # back to the same position
TRIANGLE = "b7c8 f7g6 c8b7 g6f6"  # the same with the black king one move behind
THERE_AND_BACK = "a7a6 c8d8 a6a7 d8c8"  # in CONTROL, back to the same position
ONLY_A_MATE = "kN6/b2N4/Kp6/1P6/2p5/2P5/8/8 w - - 99 80"
MATE_OR_NOT = "kN6/b2N4/Kp6/1P6/2pN4/2P5/8/8 w - - 99 80"
CUTOFFS = [
    case("control", CONTROL, 145, []),
    case("control-lower-beta", CONTROL, 100, []),
    case("control-deeper", CONTROL, 67, [], remaining=4),
    case("control-tried-and-failed", CONTROL, 68, [], remaining=4),
    case("tried-and-failed-then-a-move", "1K6/1n6/8/p7/P7/2p3p1/2P5/2k5 b - - 0 1", 526, []),
    case("remaining-depth-2", CONTROL, 145, ["remaining-depth"], remaining=2),
    case("remaining-depth-1", CONTROL, 161, ["remaining-depth", "evaluation"], remaining=1),
    case("evaluation-one-below", CONTROL, 146, ["evaluation"]),
    case("evaluation-below-beta", "2K5/1p6/1P6/B3k3/p7/Pp6/1P6/8 w - - 0 1", 356, ["evaluation"], remaining=4),
    case("wider-window", CONTROL, 145, ["window"], wide=-54),
    case("window-of-two", CONTROL, 145, ["window"], wide=143),
    case("beta-12751", "8/8/3p4/1N1P4/4n3/p5p1/P5P1/5k1K w - - 0 1", -12751, []),
    case("beta-12752", "8/8/3p4/1N1P4/4n3/p5p1/P5P1/5k1K w - - 0 1", -12752, ["beta"]),
    case("no-legal-move", "7k/8/8/p7/P7/5p1p/5P1P/6BK w - - 0 1", 154, ["no-legal-move"]),
    case("checkmated", MATED, -278, ["no-legal-move", "in-check"]),
    case("third-occurrence", CONTROL, 145, [], earlier=(CONTROL, f"{THERE_AND_BACK} {THERE_AND_BACK}")),
    case("fifty-move-draw", CONTROL.replace("0 1", "100 80"), 145, []),
    case("one-ply-before-the-draw", CONTROL.replace("0 1", "99 80"), 145, []),
    case("seven-pieces", "1Nk5/K2p4/3P4/8/8/1P3p2/8/8 w - - 0 1", 262, ["seven-or-fewer"]),
    case("capture-leaves-seven", "8/3n4/8/3p1k2/3P1p2/5K1N/5p2/8 w - - 0 1", -113, ["evaluation"], remaining=4),
    case("king-and-pawns", "2k5/K2p4/3P4/8/1p6/1P3p2/P7/8 w - - 0 1", 9, ["king-and-pawns"]),
    case("in-check", "8/6p1/2b1k1P1/8/3R4/8/1b6/1B5K w - - 0 1", 199, ["in-check"]),
    case("below-a-null-move", CONTROL, 145, ["below-a-null-move"], below=True),
    case("no-second-null-move-after-a-reply", "8/B7/2p2p2/2P2P2/3K4/2p5/2k5/8 w - - 0 1", 146, [], remaining=7),
    case("root", CONTROL, 145, ["root"], ply=0),
    case("less-3-not-2", "8/8/4P3/1p1K4/1P5k/4p3/4Pb2/8 b - - 0 1", 73, [], remaining=4),
    case("less-3-not-2-refuted", "7b/1N4kP/7p/7P/1p6/1P5K/8/8 w - - 0 1", 31, [], remaining=4),
    case("less-3-not-4", "1N6/8/7k/8/1pP5/1P6/1P6/4n2K b - - 0 1", -126, [], remaining=4),
    case("repeated-across", "8/1B2n2p/5k1P/3p4/3P4/3K4/8/8 w - - 0 1", 84, [], remaining=4,
         earlier=(REPEATED, f"{ROUND} {TRIANGLE}")),
    case("same-without-earlier-positions", "8/1B2n2p/5k1P/3p4/3P4/3K4/8/8 w - - 0 1", 84, [], remaining=4),
    case("only-a-mate-reaches-beta", ONLY_A_MATE, 250, [], remaining=5),
    case("no-mate-within-three-plies", "k7/b2N4/Kp6/1P6/2p5/2P5/8/8 w - - 0 1", rule.MATE - 3, ["beta", "evaluation"], remaining=5),
    case("mate-that-is-farther", "8/8/3p4/3P4/4Pp2/4PP1K/7B/5N1k w - - 0 1", rule.MATE - 3, ["beta", "evaluation"], remaining=5),
    case("zugzwang.002-reached", "1q1k4/2Rr4/7K/2Q5/8/8/8/8 b - - 1 1", -94, ["seven-or-fewer"],
         earlier=("1q1k4/2Rr4/8/2Q3K1/8/8/8/8 w - - 0 1", "g5h6")),
    case("pawn-root-reached", "8/8/8/3pK3/2kP4/8/8/8 b - - 0 1", -2, ["seven-or-fewer", "king-and-pawns"],
         earlier=("8/8/8/3pK3/2k5/8/3P4/8 w - - 0 1", "d2d4")),
    case("morphy-reached", "kbK5/pp6/RP6/8/8/8/8/8 b - - 1 1", -232, ["seven-or-fewer"],
         earlier=("kbK5/pp6/1P6/8/8/8/R7/8 w - - 0 1", "a2a6")),
]


def position(row):
    if not row["earlier"]:
        return chess.Board(row["fen"])
    board = played(*row["earlier"])
    if board.board_fen() != row["fen"].split()[0]:
        raise SystemExit(f"{row['name']}: the moves lead to {board.fen()}")
    return board


def asked(row, board, **options):
    alpha = row["beta"] - 1 if row["wide"] is None else row["wide"]
    return rule.answer(board, row["remaining"], alpha, row["beta"], row["ply"], row["below"], **options)


def reached(answer):
    """The answer as a caller can tell it apart: beta from a null move and
    beta from a move are both beta or more."""
    return "at least" if answer == "beta" else answer


def cutoffs():
    yield ("id fen start earlier-moves ply below-a-null-move remaining alpha beta pieces evaluation "
           "after-null-move null-move-score exact-score forbidden-by null-move exact-search selective-search cutoff-score").split()
    for row in CUTOFFS:
        for name, board in both(row["name"], position(row)):
            alpha, beta = row["beta"] - 1 if row["wide"] is None else row["wide"], row["beta"]
            refused = rule.refusals(board, row["remaining"], alpha, beta, row["ply"], row["below"])
            if refused != row["refused"]:
                raise SystemExit(f"{name}: forbidden by {refused}, not {row['refused']}")
            by_rule = bool(row["ply"]) and rule.drawn(board, 0)
            answer = asked(row, board)
            if answer == "either" or asked(row, board, second=False) != answer:
                raise SystemExit(f"{name}: the answer depends on the order of moves or on D121")
            exact = 0 if by_rule else rule.score(board, row["remaining"])
            if exact != (0 if by_rule else rule.score(board, row["remaining"], second=False)):
                raise SystemExit(f"{name}: the exact score depends on D121")
            if alpha < exact < beta:
                plain = str(exact)
            else:
                plain = "at least" if exact >= beta else "below"
            null = rule.null_score(board, row["remaining"])
            tried = "not tried" if refused or by_rule else "cuts off" if answer == "beta" else "fails"
            after = rule.switched(board)
            yield [
                name, board.fen(), *game(board), row["ply"], YES[row["below"]],
                row["remaining"], centipawns(alpha), centipawns(beta), chess.popcount(board.occupied), rule.pesto.evaluate(board),
                after.fen() if after else "none", "none" if null is None else centipawns(null), centipawns(exact),
                "draw-by-rule" if by_rule else ",".join(refused) or "none", tried, plain, reached(answer),
                centipawns(beta) if answer == "beta" else "-",
            ]


def centipawns(found):
    """A mate as its distance in plies from the position."""
    if abs(found) <= rule.MATES:
        return found
    return f"{'mates' if found > 0 else 'mated'}-in-{rule.MATE - abs(found)}-plies"


# ---------------------------------------------------------------------------
# Mates behind a null move that has met every condition. (id, FEN, beta)
HIDDEN = [("only-a-mate-reaches-beta", ONLY_A_MATE, 250), ("mate-or-an-ordinary-score", MATE_OR_NOT, 468)]


def hidden_mates():
    """Every answer to the only reply to a null move, at a remaining depth of
    5: 2 after the null move, 1 after the reply and 0 after the answer."""
    yield "id fen beta evaluation exact-score after-null-move only-reply answer score reaches-beta comes-back selective-search".split()
    for name, fen, beta in HIDDEN:
        for name, board in both(name, chess.Board(fen)):
            if rule.refusals(board, 5, beta - 1, beta):
                raise SystemExit(f"{name}: a null move is forbidden")
            answers = {rule.answer(board, 5, beta - 1, beta, second=second) for second in (True, False)}
            kinds = rule.Selective(board.turn).null_kinds(board, 5, beta)
            after = rule.switched(board)
            (reply,) = after.legal_moves
            replied = after.copy()
            replied.push(reply)
            for move in list(replied.legal_moves):
                replied.push(move)
                # Two plies nearer the position than the answer's own.
                found = 0 if rule.drawn(replied, 0) else -rule.farther(rule.score(replied, 0))
                replied.pop()
                found = rule.farther(found)
                yield [
                    name, board.fen(), beta, rule.pesto.evaluate(board), rule.score(board, 5), after.fen(), reply.uci(),
                    move.uci(), centipawns(found), YES[found >= beta], ",".join(sorted(kinds)), *answers,
                ]


# ---------------------------------------------------------------------------
# Nodes. (id, FEN, remaining depth, beta). A null move cuts off in each, and
# the nodes below it are the same in whatever order the replies are tried.
NODES = [
    ("no-reply-played", CONTROL, 3, 145),
    ("two-replies", CONTROL, 4, 67),
    ("ten-replies", "8/1B2n2p/5k1P/3p4/3P4/3K4/8/8 w - - 0 1", 4, 84),
]
# What a wrong rule does to the null move: (charges a node, adds a ply).
COUNTED = {"right": (False, False), "extra-ply": (False, True), "extra-node": (True, False), "as-a-move": (True, True)}


def replies(name, board, remaining, beta):
    """The replies to the null move that are played when nothing stops the
    search: all or none, whatever their order."""
    after, left = rule.switched(board), remaining - rule.REDUCTION
    if left == 0:
        # The other color may stand pat at the horizon and has nothing to try.
        if any(rule.in_capture_group(after, move) for move in after.legal_moves) or not any(after.legal_moves):
            raise SystemExit(f"{name}: a capture could be tried")
        return after, []
    if left != 1:
        raise SystemExit(f"{name}: the count would depend on the order")
    moves = list(after.legal_moves)
    for move in moves:
        after.push(move)
        # Every reply fails, so every reply is played. Each leaves a position
        # at the horizon that stands pat at beta or more and plays nothing.
        if after.is_check() or not any(after.legal_moves) or rule.drawn(after, 0) or rule.pesto.evaluate(after) < beta:
            raise SystemExit(f"{name}: {move.uci()} does not end at once")
        after.pop()
    return after, moves


def walk(after, moves, limit, charges, adds_ply):
    """(nodes, finishes, deepest ply), asking before each node is entered. A
    refusal ends the walk. A ply is reached only by a node that was entered."""
    nodes = deepest = 0
    ply = 1 if adds_ply else 0
    if charges:
        if nodes == limit:
            return nodes, False, deepest
        nodes, deepest = nodes + 1, ply
    for move in moves:
        if nodes == limit:
            return nodes, False, deepest
        after.push(move)
        nodes, deepest = nodes + 1, max(deepest, ply + 1)
        after.pop()
    return nodes, True, deepest


def nodes():
    columns = ("nodes", "finishes", "deepest-ply")
    yield "id fen remaining beta after-null-move replies node-limit".split() + [
        column if rule_name == "right" else f"{rule_name}-{column}" for rule_name in COUNTED for column in columns
    ] + [f"{rule_name}-shows-in" for rule_name in COUNTED if rule_name != "right"]
    for name, fen, remaining, beta in NODES:
        for name, board in both(name, chess.Board(fen)):
            if rule.answer(board, remaining, beta - 1, beta) != "beta":
                raise SystemExit(f"{name}: no cutoff")
            after, moves = replies(name, board, remaining, beta)
            for limit in [None, *range(len(moves) + 2)]:
                found = {}
                for rule_name, wrong in COUNTED.items():
                    entered, finishes, deepest = walk(after, moves, limit, *wrong)
                    found[rule_name] = (str(entered), YES[finishes], f"+{deepest}")
                shows = [
                    ",".join(column for column, right, wrong in zip(columns, found["right"], found[rule_name]) if right != wrong) or "-"
                    for rule_name in COUNTED if rule_name != "right"
                ]
                yield [
                    name, board.fen(), remaining, beta, after.fen(), len(moves), "none" if limit is None else limit,
                    *(value for values in found.values() for value in values), *shows,
                ]


# ---------------------------------------------------------------------------
# Mates. (id, source, FEN, the most depths scored)
SUITE = "../mate-in-two/mate-in-two.tsv"
PROVED = 7  # plies from the root, the seventh included: no mate a row here reports is longer
MATES = [
    ("mate-in-two-00Bse", SUITE + " 00Bse", "8/5p2/1R6/6pk/8/3r2PP/5K2/8 w - - 4 41", 3),
    ("mate-in-two-00PvX", SUITE + " 00PvX", "8/n7/P7/K2k4/P7/7P/5PP1/8 b - - 1 53", 3),
    ("mate-in-three", "composed", "4N2k/4p3/p3P1KB/P5P1/8/8/8/8 w - - 0 1", 5),
    ("mates-in-one-two-and-three", "composed", "8/8/3p4/3P4/2P5/1RR5/r7/k1K5 w - - 0 1", 4),
    ("mated-in-two", "composed", "8/8/8/2p5/1BPP4/1R6/2K5/k2B4 b - - 0 1", 5),
    ("mated-below-the-first-place", "composed", "4N3/7k/8/1p3K2/1Pp2R2/p1P5/P7/8 b - - 0 1", 6),
    ("mates-and-mated", "composed", "8/p7/P7/p7/P7/K7/2rR4/k7 w - - 0 1", 4),
    ("no-mate-in-seven-plies", "composed", "k7/b2N4/Kp6/1P6/2p5/2P5/8/8 w - - 0 1", 5),
    ("mate-in-three-sooner-after-a-null-move", "composed", "8/8/3p4/3P4/4Pp2/4PP1K/7B/5N1k w - - 0 1", 5),
]


KNOWN = {}


def mated_within(board, plies):
    """Every legal move loses to a checkmate at most `plies` plies away."""
    moves = list(board.legal_moves)
    if not moves:
        return board.is_check()
    return plies >= 2 and all(after(board, move, mates_within, plies - 1) for move in moves)


def mates_within(board, plies):
    """Some legal move forces a checkmate at most `plies` plies away."""
    return plies >= 1 and any(after(board, move, mated_within, plies - 1) for move in list(board.legal_moves))


def after(board, move, ask, plies):
    """No draw by rule cuts these walks short. A root has a halfmove clock below
    90 and pieces that can checkmate, a third occurrence needs eight plies, and
    a shortest mate repeats no position."""
    board.push(move)
    key = (ask, board._transposition_key(), plies)
    if key not in KNOWN:
        KNOWN[key] = ask(board, plies)
    board.pop()
    return KNOWN[key]


def distance(board, most):
    """(+plies) mates, (-plies) mated, or None, within `most` plies."""
    for plies in range(most + 1):
        if plies % 2 and mates_within(board, plies):
            return plies
        if plies % 2 == 0 and mated_within(board, plies):
            return -plies if plies else 0
    return None


def uci_mate(plies, winning):
    return f"mate {(plies + 1) // 2}" if winning else f"mate -{plies // 2}"


def in_plies(found):
    return "none" if found is None else f"mates in {found}" if found > 0 else f"mated in {-found}"


def root_move(board, depth):
    """The score of the move just played at the root, by exact search. The
    position is at ply 1, the first one D121 counts."""
    return 0 if rule.drawn(board, 0) else -rule.farther(rule.score(board, depth - 1))


def root_distances(board, most):
    for move in list(board.legal_moves):
        board.push(move)
        found = distance(board, most - 1)
        board.pop()
        # A mated reply (0 or less) is a mate for the color that moved.
        yield move, None if found is None else 1 - found if found <= 0 else -(1 + found)


def lower_places(places, count):
    """go mate with a variation for every root move, where a mate below the first
    place comes sooner than one at it. Only depths 1 to 3, alike in both
    searches."""
    for limit in (1, 2, 3):
        within = {
            depth: [(place, move, uci_mate(plies, wins)) for place, (move, plies, wins) in enumerate(ranked) if plies <= 2 * limit]
            for depth, ranked in places.items() if depth <= 3
        }
        at_first = next((depth for depth, found in within.items() if found and found[0][0] == 0), None)
        at_any = next((depth for depth, found in within.items() if found), None)
        if at_any is None or at_any == at_first:
            continue
        report = "-" if at_first is None else within[at_first][0][2]
        lower = ",".join(f"{move} {spelled}" for _, move, spelled in within[at_any])
        yield [f"go mate {limit}" + ("" if at_first else " depth 3"), count, "both", at_first or 3, report, lower, at_any]


def mates():
    """The roots, their moves, the scores and the commands, in one walk."""
    roots = ["id source fen pieces plies-looked-at best report after-null-move null-move-would-claim".split()]
    moves = ["id move plies-looked-at result report".split()]
    scores = ["id depth holds-for move score".split()]
    commands = ["id command multipv holds-for last-depth report lower-mate any-place-would-stop-at".split()]
    most = PROVED
    for name, source, fen, depths in MATES:
        for name, board in both(name, chess.Board(fen)):
            if rule.facts(board)["pieces"] <= rule.MOST_PIECES_FORBIDDEN:
                raise SystemExit(f"{name}: too few pieces for a null move")
            found = dict(root_distances(board, most))
            best = distance(board, most)
            switched = rule.switched(board)
            claim = distance(switched, 2) if switched else None
            claims = "-" if claim is None or claim > 0 else f"mate for the color that did not move, {-claim} plies on"
            roots.append([
                name, source, board.fen(), rule.facts(board)["pieces"], most, in_plies(best),
                "none" if best is None else uci_mate(abs(best), best > 0), switched.fen(), claims,
            ])
            for move, plies in found.items():
                moves.append([name, move.uci(), most, in_plies(plies), "none" if plies is None else uci_mate(abs(plies), plies > 0)])
            first, places = {}, {}
            for depth in range(1, depths + 1):
                ranked = []
                for move in board.legal_moves:
                    board.push(move)
                    value = root_move(board, depth)
                    board.pop()
                    ranked.append((value, move.uci()))
                ranked.sort(key=lambda entry: (-entry[0], entry[1]))
                for value, move in ranked:
                    plies = rule.MATE - abs(value)
                    report = uci_mate(plies, value > 0) if plies < 1_000 else f"cp {value}"
                    proved = found[chess.Move.from_uci(move)]
                    if plies < 1_000 and (proved is None or (proved > 0) != (value > 0) or abs(proved) > plies):
                        raise SystemExit(f"{name}: {move} at depth {depth} reports an unproved {report}")
                    scores.append([name, depth, "both" if depth <= 3 else "exact", move, report])
                places[depth] = [(move, rule.MATE - abs(value), value > 0) for value, move in ranked]
                value = ranked[0][0]
                plies = rule.MATE - abs(value)
                if plies < 1_000:
                    for limit in range((plies + 1) // 2, 4):
                        first.setdefault(limit, (depth, uci_mate(plies, value > 0)))
            for limit in (1, 2, 3):
                if limit in first:
                    depth, report = first[limit]
                    commands.append([name, f"go mate {limit}", 1, "both" if depth <= 3 else "exact", depth, report, "-", "-"])
                else:
                    if best is not None and (abs(best) + 1) // 2 <= limit:
                        raise SystemExit(f"{name}: go mate {limit} should end at a mate")
                    if 2 * limit > most:
                        raise SystemExit(f"{name}: go mate {limit} is past what is proved")
                    commands.append([name, f"go mate {limit} depth {depths}", 1, "both", depths, "-", "-", "-"])
            commands.extend([name, *row] for row in lower_places(places, len(found)))
            for limit in (1, 100, 5_000):
                commands.append([name, f"go nodes {limit}", len(found), "both", "-", "-", "-", "-"])
    return roots, moves, scores, commands


# ---------------------------------------------------------------------------
# Endgames.
WIKI = "https://www.chessprogramming.org/Null_Move_Test-Positions"
ZUGZWANG = "https://en.wikipedia.org/w/index.php?title=Zugzwang&oldid=1390511732"
ENDGAMES = [
    # id, source, FEN, published or derived best move, how it is proved, depths
    ("zugzwang.002", WIKI + " zugzwang.002", "1q1k4/2Rr4/8/2Q3K1/8/8/8/8 w - - 0 1", "g5h6", "tables", 5),
    ("pawn-root", "derived here, one move before the trebuchet of " + ZUGZWANG, "8/8/8/3pK3/2k5/8/3P4/8 w - - 0 1", "d2d4", "tables", 6),
    ("morphy", ZUGZWANG + " credited there to Morphy", "kbK5/pp6/1P6/8/8/8/R7/8 w - - 0 1", "a2a6", "mate", 5),
]
RESULTS = {2: "win", 1: "cursed-win", 0: "draw", -1: "blessed-loss", -2: "loss"}


def opened(directory):
    pinned = {}
    for line in (HERE / "tables.sha256").read_text().splitlines():
        if line and not line.startswith("#"):
            digest, name = line.split()
            pinned[name] = digest
    for name, digest in pinned.items():
        if hashlib.sha256((Path(directory) / name).read_bytes()).hexdigest() != digest:
            raise SystemExit(f"{name} is not the table tables.sha256 names")
    tables = chess.syzygy.Tablebase()
    tables.add_directory(str(FIXTURES))
    tables.add_directory(str(directory))
    return tables


def endgames(directory):
    tables = opened(directory)
    roots = [("id source fen pieces best-move proof root-result reached reached-pieces reached-has-a-piece "
              "must-move not-moving forbidden-by").split()]
    moves = ["id move result dtz".split()]
    scores = ["id depth best-move score next-best-score".split()]
    for name, source, fen, best, proof, depths in ENDGAMES:
        for name, board in both(name, chess.Board(fen)):
            best_move = chess.Move.from_uci(best)
            if name.endswith("-mirrored"):
                best_move = chess.Move(chess.square_mirror(best_move.from_square), chess.square_mirror(best_move.to_square))
            if best_move not in board.legal_moves:
                raise SystemExit(f"{name}: {best_move} is not legal")
            results = {}
            if proof == "tables":
                root_result = RESULTS[tables.probe_wdl(board)]
                for move in board.legal_moves:
                    board.push(move)
                    results[move.uci()] = (RESULTS[-tables.probe_wdl(board)], -tables.probe_dtz(board))
                    board.pop()
                good = [move for move, (result, _) in results.items() if result == "win"]
            else:
                root_result = in_plies(distance(board, 3))
                for move, plies in root_distances(board, 3):
                    results[move.uci()] = (in_plies(plies) if plies is not None else "no mate in 3", "-")
                good = [move for move, (result, _) in results.items() if result == "mates in 3"]
            if good != [best_move.uci()]:
                raise SystemExit(f"{name}: the moves that do it are {good}")
            for move, (result, dtz) in results.items():
                moves.append([name, move, result, dtz])
            reached_board = board.copy(stack=False)
            reached_board.push(best_move)
            reached_board.clear_stack()
            switched = rule.switched(reached_board)
            if proof == "tables":
                must, may = RESULTS[tables.probe_wdl(reached_board)], RESULTS[-tables.probe_wdl(switched)]
            else:
                must = in_plies(distance(reached_board, 2))
                may = "no mate in 1" if not mates_within(switched, 1) else "mated"
            order = ["loss", "blessed-loss", "draw", "cursed-win", "win"]
            better = order.index(may) > order.index(must) if proof == "tables" else (must, may) == ("mated in 2", "no mate in 1")
            if not better:
                raise SystemExit(f"{name}: not moving is no better, {must} and {may}")
            seen = rule.facts(reached_board)
            roots.append([
                name, source, board.fen(), rule.facts(board)["pieces"], best_move.uci(), proof, root_result,
                reached_board.fen(), seen["pieces"], YES[seen["piece"]], must, may, ",".join(rule.safeguards(reached_board)),
            ])
            for depth in range(3, depths + 1):
                ranked = []
                for move in board.legal_moves:
                    board.push(move)
                    value = root_move(board, depth)
                    board.pop()
                    ranked.append((value, move.uci()))
                ranked.sort(key=lambda entry: (-entry[0], entry[1]))
                if ranked[0][1] != best_move.uci() or ranked[0][0] == ranked[1][0]:
                    raise SystemExit(f"{name}: depth {depth} does not choose {best_move}")
                scores.append([name, depth, ranked[0][1], centipawns(ranked[0][0]), centipawns(ranked[1][0])])
    return roots, moves, scores


def text(rows):
    return STAGED + "".join("\t".join(map(str, row)) + "\n" for row in rows)


def main():
    if len(sys.argv) not in (2, 3) or sys.argv[2:] not in ([], ["--check"]):
        raise SystemExit("usage: derive.py <tables> [--check]")
    endgame_roots, endgame_moves, endgame_scores = endgames(sys.argv[1])
    mate_roots, mate_moves, mate_scores, mate_commands = mates()
    files = {
        "eligibility.tsv": eligibility(),
        "endgames.tsv": endgame_roots,
        "endgame-moves.tsv": endgame_moves,
        "endgame-scores.tsv": endgame_scores,
        "cutoff.tsv": cutoffs(),
        "mate-behind-a-null-move.tsv": hidden_mates(),
        "nodes.tsv": nodes(),
        "mates.tsv": mate_roots,
        "mate-moves.tsv": mate_moves,
        "mate-scores.tsv": mate_scores,
        "mate-commands.tsv": mate_commands,
    }
    differ = []
    for name, rows in files.items():
        wanted = text(rows)
        if sys.argv[2:]:
            if (HERE / name).read_text() != wanted:
                differ.append(name)
        else:
            (HERE / name).write_text(wanted)
    if differ:
        raise SystemExit(f"differ: {' '.join(differ)}")
    print(f"{len(files)} files {'match' if sys.argv[2:] else 'written'}")


if __name__ == "__main__":
    main()

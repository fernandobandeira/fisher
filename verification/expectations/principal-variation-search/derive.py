"""Writes the staged values of principal variation search (fisher-2a6.1).

Written on 2026-12-13 by an agent that implements neither fisher-2a6.2 nor
fisher-2a6.4, without running or reading any implementation of principal
variation search. Every score comes from python-chess 1.11.2 through
../searchmoves/reference.py with --past-the-horizon and
--evaluation=tables: plain minimax with nothing pruned (fisher-r6y D35 and
rule 7 of fisher-2aj), the rules past the horizon of D141 to D143 and D151,
the draws by rule of D119 and PeSTO's evaluation (D162). The windows each
search must use come from the rule recorded on fisher-2a6 (see README.md,
"The rule"), applied by hand below to those scores. Usage, from this
directory:

    python3 -I derive.py            # writes narrow-windows.tsv, nodes.tsv and plays.tsv
    python3 -I derive.py --check    # exits 1 if any of the three files differs

Each run produces the same three files byte for byte.
"""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "searchmoves"))

import chess  # noqa: E402

import reference  # noqa: E402

reference.PAST_THE_HORIZON = True
reference.EVALUATION = "tables"

# fisher's constants: CHECKMATE in crates/search/src/lib.rs, and the full
# window -i32::MAX..i32::MAX that the search starts from.
CHECKMATE = 100_000
INFINITE = 2**31 - 1
FULL = (-INFINITE, INFINITE)

# Every node here is entered one ply below a root, as the seam of the tests
# of `search` enters it, so its replies stand at ply 2.
PLY = 1

# The order of the legal moves, which principal variation search does not
# change, is fisher's (fisher-r6y D179): Position::legal_moves() of the
# rules crate at 9e7dad8a6a02876fce514dec05a507627d4671d0, printed by a
# throwaway test that was not committed. derive checks each list against
# python-chess's set of legal moves. Only the quiet moves' order matters:
# captures are tried before them in an order of their own (`fisher_order`).
LEGAL_ORDER = {
    "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1": (
        "e1d1 e1c1 e1b1 e1a1 e1e2 e1e3 e1e4 e1e5 e1e6 e1e7 e1e8 e1f1 g1f2 g1h2"
        " g1f1 g1g2 g1h1 d8c7 d8b6 d8a5 d8e7 d8f6 d8g5 d8h4"
    ),
    "3n3k/6pp/8/8/8/8/K7/3RR3 w - - 0 1": (
        "d1c1 d1b1 d1a1 d1d2 d1d3 d1d4 d1d5 d1d6 d1d7 d1d8 e1e2 e1e3 e1e4 e1e5"
        " e1e6 e1e7 e1e8 e1f1 e1g1 e1h1 a2b1 a2b3 a2a1 a2a3 a2b2"
    ),
    "4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6 0 1": (
        "g1f2 g1h2 g1f1 g1g2 g1h1 e2c1 e2c3 e2d4 e2g3 f4f5 e5e6 e5d6"
    ),
}

# Each node whose searches of its moves the trace in nodes.tsv fixes: a
# name, the FEN, the remaining depth, the window it is entered with, and the
# move a table entry hands it first, if any (README.md, "The nodes").
NODES = [
    ("later-capture-mates", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", 2, FULL, None),
    ("later-capture-mates-deeper", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", 3, FULL, None),
    ("cutoff-at-beta", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", 2,
     (-INFINITE, CHECKMATE - 2), None),
    ("cutoff-above-beta", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", 2,
     (-INFINITE, 1_000), None),
    ("one-point-left", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", 2,
     (-INFINITE, 328), None),
    ("tie-after-table-move", "3n3k/6pp/8/8/8/8/K7/3RR3 w - - 0 1", 2, FULL, "e1e8"),
    ("quiet-moves-improve", "4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6 0 1", 2, FULL, None),
]

# The roots of the narrow windows: each legal move of a root leads to a node
# entered at ply 1, whose score with `remaining` plies left nodes.tsv's
# check asks with windows one point wide on either side of it. The second
# of each pair is the first with the colors exchanged (python-chess's
# Board.mirror), so every node has a twin with the other side to move.
ROOTS = [
    ("capture-mates", "3Bb2k/6pp/8/q7/8/8/8/4R1K1 w - - 0 1", 2),
    ("rook-takes-knight", "1k1r4/8/7p/3n4/3R4/3R4/8/2B3K1 w - - 0 1", 2),
    ("en-passant-opens-a-file", "4r2k/8/8/3pP3/5P2/8/4N3/6K1 w - d6 0 1", 2),
    ("mated-next", "7k/8/6K1/8/8/8/8/1R6 b - - 0 1", 3),
    ("mates-next", "6k1/8/6K1/8/8/8/8/1R6 w - - 0 1", 3),
]

VALUES = {chess.PAWN: 1, chess.KNIGHT: 2, chess.BISHOP: 2, chess.ROOK: 3,
          chess.QUEEN: 4, chess.KING: 5}


def fisher_score(score):
    """The reference's score as fisher holds it: a mate counts its plies
    from the root as reference.py does, against fisher's CHECKMATE."""
    if abs(score) > reference.MATE - 1_000:
        plies = reference.MATE - abs(score)
        return CHECKMATE - plies if score > 0 else plies - CHECKMATE
    return score


def node_score(board, remaining, ply):
    """Plain minimax of `board`, entered `ply` plies below a root."""
    assert not reference.drawn_by_rule(board), board.fen()
    return fisher_score(reference.negamax(board, remaining, ply)[0])


def move_scores(board, remaining, ply):
    """Each legal move's score from the side to move at `board`."""
    scores = {}
    for move in board.legal_moves:
        board.push(move)
        # No move of a staged node may reach a draw by rule: the search
        # would score it without entering the position the trace records.
        if reference.drawn_by_rule(board):
            raise AssertionError((board.fen(), move.uci()))
        score = -reference.negamax(board, remaining - 1, ply + 1)[0]
        terminal = not any(board.legal_moves)
        board.pop()
        scores[move.uci()] = (fisher_score(score), terminal)
    return scores


def capture_key(board, move):
    """fisher's capture priority (move_order.rs): the piece taken, highest
    first, then the piece that takes, lowest first; None for a quiet move.
    A queen promotion on an empty square comes after every capture."""
    if board.is_en_passant(move):
        return (VALUES[chess.PAWN], -VALUES[chess.PAWN])
    taken = board.piece_at(move.to_square)
    if taken:
        return (VALUES[taken.piece_type], -VALUES[board.piece_at(move.from_square).piece_type])
    if move.promotion == chess.QUEEN:
        return (0, 0)
    return None


def fisher_order(board, table_move):
    """The order a node with no killer move and no history tries its moves
    in: the table's move, captures by `capture_key`, then the quiet moves in
    fisher's legal order."""
    legal = LEGAL_ORDER[board.fen()].split()
    assert sorted(legal) == sorted(move.uci() for move in board.legal_moves), board.fen()
    index = {text: number for number, text in enumerate(legal)}
    rest = [text for text in legal if text != table_move]
    captures = [text for text in rest if capture_key(board, chess.Move.from_uci(text))]
    captures.sort(key=lambda text: (
        tuple(-part for part in capture_key(board, chess.Move.from_uci(text))), index[text]))
    quiet = [text for text in rest if text not in captures]
    return ([table_move] if table_move else []) + captures + quiet, index


def trace(name, fen, remaining, window, table_move):
    """The searches of each move of one node, as the rule recorded on
    fisher-2a6 makes them, from the node's side to move."""
    board = chess.Board(fen)
    scores = move_scores(board, remaining, PLY)
    order, index = fisher_order(board, table_move)
    alpha, beta = window
    best, best_move, table_best = -INFINITE, None, False
    lines = []

    def add(move, kind, low, high, result):
        lines.append(("search", name, str(len(lines) + 1), move, kind, str(low), str(high),
                     str(remaining - 1), result))

    for number, move in enumerate(order):
        score, terminal = scores[move]
        quiet = capture_key(board, chess.Move.from_uci(move)) is None
        # The one-point allowance of `wins_tie` in `search`: while the move
        # the table handed first is the best so far, a capture, or a quiet
        # move earlier in legal order, may take its place on an equal score.
        wins_tie = (table_best and best > alpha
                    and (not quiet or index[move] < index[table_move]))
        if number == 0:
            low, high, kind = alpha, beta, "first"
        else:
            low = max(alpha, best) - int(wins_tie)
            high = low + 1 if low + 1 < beta else beta
            kind = "narrow" if low + 1 < beta else "bounds"
        if score <= low:
            add(move, kind, low, high, "at-most-low")
            continue
        if kind == "narrow":
            if score >= beta:
                # Above the narrow window, the result lies from low + 1 up to
                # the score. Only an exact score settles whether it reaches
                # beta; every node here has one where it matters.
                assert terminal, (name, move)
                add(move, kind, low, high, f"exact {score}")
                best, best_move = score, move
                break
            add(move, kind, low, high, f"from-high-to {score}")
            low, high, kind = low, beta, "again"
        if score >= high:
            add(move, kind, low, high, f"at-least-high {score}" if not terminal else f"exact {score}")
            best, best_move = score, move
            break
        add(move, kind, low, high, f"exact {score}")
        if score > best or (score == best and wins_tie):
            best, best_move = score, move
            table_best = move == table_move
    result = ("node", name, fen, str(remaining), str(alpha), str(beta), table_move or "-",
              str(best), best_move or "-")
    moves = [("score", name, move, str(scores[move][0])) for move in order]
    return [result] + moves + lines


def narrow_lines(name, fen, remaining):
    """For each legal move of the root `fen`, the node it leads to and that
    node's score with `remaining` plies left, entered at ply 1."""
    lines = []
    for suffix, root in (("", chess.Board(fen)), ("-mirrored", chess.Board(fen).mirror())):
        for move in root.legal_moves:
            root.push(move)
            if not reference.drawn_by_rule(root):
                score = node_score(root, remaining, PLY)
                lines.append((name + suffix, root.root().fen(), move.uci(), root.fen(),
                             str(remaining), str(score)))
            root.pop()
    return lines


def reply_scores(board, remaining):
    """Each reply's score at `board`, entered at ply PLY + 1, from the side
    to move at the node above it (the side the reply is played against)."""
    scores = []
    for reply in board.legal_moves:
        board.push(reply)
        if reference.drawn_by_rule(board):
            score = 0
        else:
            score = reference.negamax(board, remaining - 2, PLY + 2)[0]
        board.pop()
        scores.append((reply.uci(), fisher_score(score)))
    return scores


def first_reply(board):
    """The reply a node with no table move, no remembered move and no
    killer move tries first, if it has a capture: the capture first in
    `capture_key` order (`fisher_order`). None when
    the reply has no capture, so killer moves decide, and when two
    captures share the first key, so fisher's legal order decides."""
    keys = sorted(((capture_key(board, move), move.uci()) for move in board.legal_moves
                   if capture_key(board, move)), reverse=True)
    if not keys or (len(keys) > 1 and keys[0][0] == keys[1][0]):
        return None
    return keys[0][1]


def child_kind(scores, low):
    """What one search of a move between `low` and its high bound, from the
    node's side to move, must play one ply below the move. A reply cuts the
    search of the move off exactly when its exact score, from the node's
    side, is at or below `low`: an alpha-beta search returns a value at or
    below low only for an exact score at or below low, and between low and
    high only for that exact score (fail-soft, as `search` at the base).

    - every: no reply's score is at or below low, so no reply cuts off and
      every reply is played once;
    - cutoff: every reply's score is at or below low, so the first reply
      played cuts off and it is the only one;
    - open: some reply cuts off and some does not, so the count depends on
      the order: at least one reply and at most all of them."""
    if all(score > low for _, score in scores):
        return "every"
    if all(score <= low for _, score in scores):
        return "cutoff"
    return "open"


def plays(name, fen, remaining, trace_lines):
    """The moves a node's search must play, from its trace: each move of
    the node once (D38), and what each search of it plays one ply below."""
    board = chess.Board(fen)
    searches = {}
    order = []
    for line in trace_lines:
        if line[0] != "search":
            continue
        move, low = line[3], int(line[5])
        if move not in searches:
            searches[move] = []
            order.append(move)
        searches[move].append(low)
    lines = []
    for move in order:
        board.push(chess.Move.from_uci(move))
        scores = reply_scores(board, remaining)
        kinds = [child_kind(scores, low) if scores else "every" for low in searches[move]]
        first = first_reply(board) if "cutoff" in kinds else None
        board.pop()
        lines.append(("play", name, move, str(len(searches[move])), ",".join(kinds),
                      str(len(scores)), first or "-"))
        lines += [("reply", name, move, reply, str(score)) for reply, score in scores]
    return lines


# The node whose later move a table entry answers in its search between
# L and L + 1, but not in its second search (README.md, "The variation
# comes from the second search"): quiet-moves-improve's best move e2d4,
# searched between -118 and -117 and again between -118 and beta. The
# entry, for the position e2d4 leads to, holds that position's exact score
# from its own side to move as an upper bound at its remaining depth, 1.
SEEDED = ("quiet-moves-improve", "e2d4")


def seeded(nodes_lines):
    """The entry that answers the first search of SEEDED's move, and the
    bounds that show it answers that search and not the second."""
    name, move = SEEDED
    node = next(line for line in nodes_lines if line[0] == "node" and line[1] == name)
    fen, remaining = node[2], int(node[3])
    board = chess.Board(fen)
    board.push(chess.Move.from_uci(move))
    child_score = node_score(board, remaining - 1, PLY + 1)
    searches = [line for line in nodes_lines
                if line[0] == "search" and line[1] == name and line[3] == move]
    kinds = [line[4] for line in searches]
    assert kinds == ["narrow", "again"], kinds
    narrow_low, narrow_high = int(searches[0][5]), int(searches[0][6])
    again_low, again_high = int(searches[1][5]), int(searches[1][6])
    # From the position's own side: the first search's bounds are
    # (-narrow_high, -narrow_low) and the second's (-again_high, -again_low).
    # An upper bound u ends a search exactly when u <= its lower bound.
    assert child_score <= -narrow_high, (child_score, narrow_high)
    assert child_score > -again_high, (child_score, again_high)
    # The first search's result, -u, lies strictly between L and beta, so
    # the rule searches the move again.
    assert again_low < -child_score < again_high
    return [("seed", name, move, board.fen(), str(remaining - 1), str(child_score), "upper")]


HEADER = """\
# Staged for fisher-2a6.1 on 2026-12-13 by an agent that implements neither
# fisher-2a6.2 nor fisher-2a6.4. Written by derive.py with python-chess 1.11.2
# and ../searchmoves/reference.py --past-the-horizon --evaluation=tables.
# README.md says what each field means and which check reads it.
"""


def write(path, lines, fields):
    text = HEADER + "# Fields: " + fields + "\n"
    text += "".join("\t".join(line) + "\n" for line in lines)
    if "--check" in sys.argv:
        if path.read_text() != text:
            raise SystemExit(f"{path.name} differs from what derive.py writes")
        print(f"{path.name}: {len(lines)} lines, unchanged")
    else:
        path.write_text(text)
        print(f"{path.name}: {len(lines)} lines")


def main():
    narrow = [line for name, fen, remaining in ROOTS for line in narrow_lines(name, fen, remaining)]
    write(HERE / "narrow-windows.tsv", narrow,
          "name, root FEN, root move, node FEN, remaining depth, score")
    traces = [(node, trace(*node)) for node in NODES]
    nodes = [line for _, lines in traces for line in lines]
    write(HERE / "nodes.tsv", nodes,
          "node: name, FEN, remaining depth, alpha, beta, table move, score, best move;"
          " score: name, move, score;"
          " search: name, number, move, kind, low, high, remaining depth below, result")
    played = [line for (name, fen, remaining, _, _), lines in traces
              for line in plays(name, fen, remaining, lines)]
    write(HERE / "plays.tsv", played + seeded(nodes),
          "play: name, move, searches, what each search plays below the move, replies,"
          " first reply or -;"
          " reply: name, move, reply, its score from the node's side to move;"
          " seed: name, move, FEN after the move, remaining depth, score from its side"
          " to move, bound")


if __name__ == "__main__":
    main()

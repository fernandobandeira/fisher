"""Writes tablebase-bound.tsv for principal variation search (fisher-2a6.1).

Written on 2026-12-13 by an agent that implements neither fisher-2a6.2 nor
fisher-2a6.4, without running or reading any implementation of principal
variation search. The overall coordinator (fisher-x1an) proposed this
witness from its own probe before any candidate; every value here is
derived again from python-chess 1.11.2, the committed tables in
verification/fixtures/syzygy and the rules of fisher-r6y D128, and the rule of
fisher-2a6 is applied to them by hand below.

The witness: the root 6kB/8/8/8/8/8/8/KR6 b - - 0 1 restricted to g8h8,
searched to depth 3 with SyzygyProbeLimit 3 and every other option at its
default, from a transposition table of no entries. The root has four
pieces, more than the limit, so it is not ranked. After Kxh8 the node at
ply 1 has three pieces, a halfmove clock of 0 and no castling right, so
the search probes it (D128): a win for its side to move is a lower bound
of 20000 - 1 = 19999. That raises the node's lower bound and its best
score so far to 19999 before its first move. Every move of the node then
scores below 19999 (none is a capture or a pawn move, so no position below
it is probed; no position below it within the depth is checkmate, stalemate
or a draw by rule), so:

- the first move is searched between 19999 and beta;
- each later move between L = 19999 and 20000, once: its result is at or
  below L, so it needs no second search;
- the node's score is 19999, and the root's -19999.

Usage, from this directory:

    python3 -I tablebase.py            # writes tablebase-bound.tsv
    python3 -I tablebase.py --check    # exits 1 if it differs
"""

from pathlib import Path
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
TABLES = HERE.parents[2] / "verification/fixtures" / "syzygy"

ROOT = "6kB/8/8/8/8/8/8/KR6 b - - 0 1"
ROOT_MOVE = "g8h8"
PROBE_LIMIT = 3
DEPTH = 3
# D128 scores a win in the tables as a lower bound of 20000 - ply
# (`TABLEBASE_WIN` in crates/search/src/syzygy.rs, Stockfish's
# VALUE_TB_WIN_IN_MAX_PLY convention in fisher's units).
TABLEBASE_WIN = 20_000
INFINITE = 2**31 - 1


def pieces(board):
    return len(board.piece_map())


def main():
    root = chess.Board(ROOT)
    move = chess.Move.from_uci(ROOT_MOVE)
    assert move in root.legal_moves, "the root move is not legal"
    assert pieces(root) > PROBE_LIMIT, "the root would be ranked"
    node = root.copy()
    node.push(move)
    ply = 1
    remaining = DEPTH - ply
    assert pieces(node) <= PROBE_LIMIT and node.halfmove_clock == 0
    assert not node.has_castling_rights(chess.WHITE)
    assert not node.has_castling_rights(chess.BLACK)
    assert remaining >= 1
    with chess.syzygy.open_tablebase(str(TABLES)) as tables:
        wdl = tables.probe_wdl(node)
        dtz = tables.probe_dtz(node)
    assert wdl == 2, f"WDL {wdl}: not a win for the side to move"
    bound = TABLEBASE_WIN - ply

    moves = []
    replies = 0
    for each in node.legal_moves:
        assert not node.is_capture(each)
        assert node.piece_type_at(each.from_square) != chess.PAWN
        after = node.copy()
        after.push(each)
        # Not probed below: the clock is not 0.
        assert after.halfmove_clock != 0
        assert not after.is_checkmate() and not after.is_stalemate()
        assert not after.is_insufficient_material()
        for reply in after.legal_moves:
            assert not after.is_capture(reply)
            below = after.copy()
            below.push(reply)
            assert below.halfmove_clock != 0
            assert not below.is_checkmate() and not below.is_stalemate()
            # At the horizon, the side to move has no capture and is not in
            # check, so quiescence search returns the evaluation.
            assert not below.is_check()
            assert not any(below.is_capture(m) for m in below.legal_moves)
        count = after.legal_moves.count()
        replies += count
        moves.append((each.uci(), count))

    lines = [
        "# Staged for fisher-2a6.1 on 2026-12-13 by tablebase.py (README.md,",
        "# tablebase-bound.tsv): one node whose lower bound a tablebase win",
        "# raises, from python-chess 1.11.2, verification/fixtures/syzygy and fisher-r6y D128.",
        "# root: FEN, root move, probe limit, depth.",
        "# probe: FEN at ply 1, ply, WDL, DTZ, bound, kind.",
        "# move: a move of that node and its number of legal replies.",
        "# search: which searches the rule makes of its moves, from its side to",
        "# move: kind, low, high, how many, remaining depth below.",
        "# score: the root move's score from the root's side to move.",
        "\t".join(["root", ROOT, ROOT_MOVE, str(PROBE_LIMIT), str(DEPTH)]),
        "\t".join(["probe", node.fen(), str(ply), str(wdl), str(dtz), str(bound), "lower"]),
    ]
    lines += ["\t".join(["move", text, str(count)]) for text, count in moves]
    lines += [
        "\t".join(["search", "first", str(bound), str(INFINITE), "1", str(remaining - 1)]),
        "\t".join(
            ["search", "narrow", str(bound), str(bound + 1), str(len(moves) - 1), str(remaining - 1)]
        ),
        "\t".join(["search", "again", "-", "-", "0", "-"]),
        "\t".join(["score", str(-bound)]),
    ]
    assert len(moves) == 15 and replies == 39, (len(moves), replies)
    text = "\n".join(lines) + "\n"
    path = HERE / "tablebase-bound.tsv"
    if "--check" in sys.argv:
        if path.read_text() != text:
            raise SystemExit(f"{path.name} differs from what tablebase.py writes")
    else:
        path.write_text(text)


if __name__ == "__main__":
    main()

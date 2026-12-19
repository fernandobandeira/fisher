"""The rules proof behind cases.tsv, from the rules of chess alone.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2. Nothing here came from fisher, and no
evaluation is used: every statement is about checkmate, the fifty-move rule
(GLOSSARY: a draw after 100 plies without a pawn move or a capture; a
checkmate on the hundredth ply stands), insufficient material and the Syzygy
fixture tables.

    python3 -I rules.py > rules.txt

Every legal move is enumerated at each step named below; nothing is sampled.
"""

from functools import lru_cache
from pathlib import Path

import chess
import chess.syzygy

SYZYGY = Path(__file__).resolve().parents[2] / "fixtures" / "syzygy"


def resets(board, move):
    return board.is_capture(move) or board.piece_type_at(move.from_square) == chess.PAWN


def ended(board):
    """'mate', 'draw' or None, at a position other than the root."""
    if board.is_checkmate():
        return "mate"
    if board.is_stalemate() or board.is_insufficient_material():
        return "draw"
    if board.halfmove_clock >= 100:
        return "draw"
    return None


@lru_cache(maxsize=None)
def forces_mate(fen, plies):
    """The side to move can force checkmate within `plies` plies."""
    board = chess.Board(fen)
    if ended(board) or plies < 1:
        return False
    for move in board.legal_moves:
        board.push(move)
        e = ended(board)
        if e == "mate" or (e is None and plies >= 3 and cannot_escape(board.fen(), plies - 1)):
            return True
        board.pop()
    return False


@lru_cache(maxsize=None)
def cannot_escape(fen, plies):
    board = chess.Board(fen)
    for move in board.legal_moves:
        board.push(move)
        e = ended(board)
        board_fen = board.fen()
        board.pop()
        if e is not None or not forces_mate(board_fen, plies - 1):
            return False
    return True


def shortest_mate(board, limit):
    for plies in range(1, limit + 1, 2):
        if forces_mate(board.fen(), plies):
            return plies
    return None


def after(fen, *moves):
    board = chess.Board(fen)
    for m in moves:
        board.push_uci(m)
    return board


def sans(board, moves):
    return " ".join(m.uci() for m in moves)


def material_of(board, color):
    return sorted(chess.piece_name(p.piece_type) for p in board.piece_map().values() if p.color == color)


def holding(b):
    """After the attacker's reply, with the defender to move: why the attacker
    has no forced checkmate. Every reply of the attacker passes through here."""
    attacker = not b.turn
    if b.is_checkmate():
        return "CHECKMATE (the claim fails)"
    if b.halfmove_clock >= 100:
        return "clock 100 and not checkmate: a draw by the fifty-move rule"
    replies = list(b.legal_moves)
    quiet = [m for m in replies if not resets(b, m)]
    if quiet and b.halfmove_clock + 1 >= 100:
        b.push(quiet[0])
        mate = b.is_checkmate()
        b.pop()
        if not mate:
            return (f"clock {b.halfmove_clock}{', in check' if b.is_check() else ''}; {len(quiet)} of {len(replies)} "
                    f"replies reach clock 100 without checkmate, e.g. {quiet[0].uci()}: a draw by the fifty-move rule")
    for m in replies:
        b.push(m)
        left = material_of(b, attacker)
        if left in (["bishop", "king"], ["king"]):
            mate9 = forces_mate(b.fen(), 9)
            b.pop()
            return (f"clock {b.halfmove_clock}{', in check' if b.is_check() else ''}; "
                    f"{'no reply reaches clock 100; ' if not (quiet and b.halfmove_clock + 1 >= 100) else ''}"
                    f"{m.uci()} leaves the attacker {left}; its forced checkmate within 9 plies: {mate9}")
        b.pop()
    return "NO HOLDING REPLY FOUND (the claim is unproved)"


def w1(out, mirrored=False):
    root = "q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - {} 1"
    mv = lambda u: u
    if mirrored:
        def mv(u):
            m = chess.Move.from_uci(u)
            return chess.Move(chess.square_mirror(m.from_square), chess.square_mirror(m.to_square)).uci()
    fen_at = lambda c: chess.Board(root.format(c)).mirror().fen() if mirrored else root.format(c)
    tag = " (mirrored)" if mirrored else ""
    out(f"## Witness 1{tag}")
    for clock in (95, 96, 97, 98, 99):
        for move in ("a5a4", "d8d5", "d8e8"):
            b = after(fen_at(clock), mv(move))
            plies = shortest_mate(b, 9)
            out(f"clock {clock}, {mv(move)}: the other color's shortest forced checkmate within 9 plies: "
                f"{plies if plies else 'none'}" + (f" (mate -{(plies + 1) // 2} for the root side)" if plies else ""))
    # The forced lines, every branch: a5a4 at any clock, d8d5 at clock 96.
    for clock, move in ((97, "a5a4"), (96, "d8d5")):
        b = after(fen_at(clock), mv(move))
        out(f"After {mv(move)} at root clock {clock} (clock {b.halfmove_clock}), no reply checkmates at once: "
            f"{not any(after(b.fen(), m.uci()).is_checkmate() for m in b.legal_moves)}")
        b.push_uci(mv("c1b2"))
        out(f"    {mv('c1b2')}: check {b.is_check()}, clock {b.halfmove_clock}; every legal reply: {sans(b, b.legal_moves)}")
        for r in list(b.legal_moves):
            b.push(r)
            mates = [m.uci() for m in b.legal_moves if after(b.fen(), m.uci()).is_checkmate()]
            out(f"        after {r.uci()} (clock {b.halfmove_clock}): checkmating replies {mates}")
            b.pop()
    # d8d5 from clock 97: every reply of the other color, and one that holds.
    for clock in (97, 98, 99):
        b = after(fen_at(clock), mv("d8d5"))
        out(f"After {mv('d8d5')} at root clock {clock} (clock {b.halfmove_clock}), every reply of the other color, and a reply that holds against it:")
        if b.halfmove_clock >= 100:
            out("    none is played: the position is a draw by the fifty-move rule and not checkmate")
            continue
        for r in list(b.legal_moves):
            b.push(r)
            out(f"    {r.uci()}: {holding(b)}")
            b.pop()
    b = after(fen_at(98), mv("d8e8"), mv("c1b2"))
    out(f"Hundredth ply: after {mv('d8e8')} {mv('c1b2')} from clock 98 the clock is {b.halfmove_clock} "
        f"and the position is checkmate: {b.is_checkmate()}; the checkmate stands.")
    out("")


def w2(out):
    out("## Witness 2")
    root = "3K4/1k6/8/8/2B2r2/8/8/8 b - - 0 1"
    b = after(root, "f4f3", "c4d5")
    out(f"After f4f3 c4d5: check {b.is_check()}; every legal reply: {sans(b, b.legal_moves)}")
    for r in list(b.legal_moves):
        b.push(r)
        cap = after(b.fen(), "d5f3")
        out(f"    after {r.uci()}: d5f3 legal {chess.Move.from_uci('d5f3') in b.legal_moves}; then insufficient material {cap.is_insufficient_material()}")
        b.pop()
    for clock in (97, 98, 99):
        seed = chess.Board(f"3K4/1k6/8/8/2B4r/8/8/8 w - - {clock} 1")
        total = reach = captures = resets_seen = 0
        for m in seed.legal_moves:
            seed.push(m)
            resets_seen += seed.halfmove_clock == 0
            for r in seed.legal_moves:
                total += 1
                if resets(seed, r):
                    captures += 1
                elif seed.halfmove_clock + 1 >= 100:
                    reach += 1
            seed.pop()
        out(f"Seed at clock {clock}: {seed.legal_moves.count()} White moves, {resets_seen} reset the clock; "
            f"of {total} two-ply sequences, {reach} reach clock 100 without a capture or pawn move and "
            f"{captures} end in a Black capture")
    child = after(root, "f4h4")
    out(f"After f4h4 from the root the clock is {child.halfmove_clock}: the seed's placement at another clock "
        f"(seed {chess.Board('3K4/1k6/8/8/2B4r/8/8/8 w - - 98 1').board_fen() == child.board_fen()})")
    out("")


def w3(out):
    out("## Witness 3")
    for clock in (96, 97, 98):
        seed = chess.Board(f"1K6/8/1k6/1r6/8/2B5/8/8 w - - {clock} 1")
        out(f"Seed at clock {clock}:")
        b = seed.copy()
        b.push_uci("c3d4")
        out(f"    c3d4: check {b.is_check()}, clock {b.halfmove_clock}; every legal reply: {sans(b, b.legal_moves)}")
        for r in list(b.legal_moves):
            b.push(r)
            replies = list(b.legal_moves)
            quiet = [m.uci() for m in replies if not resets(b, m)]
            loud = [m.uci() for m in replies if resets(b, m)]
            out(f"        {r.uci()}: gives check {b.is_check()}, clock {b.halfmove_clock}; White replies "
                f"without capture or pawn move (to clock {b.halfmove_clock + 1}): {quiet}; resetting: {loud}")
            b.pop()
        # The whole tree to three plies: lines that reach 100 before any reset.
        lines = drawn = 0
        for m in seed.legal_moves:
            seed.push(m)
            for r in seed.legal_moves:
                seed.push(r)
                for s in seed.legal_moves:
                    lines += 1
                    seed.push(s)
                    if seed.halfmove_clock >= 100 and not seed.is_checkmate():
                        drawn += 1
                    seed.pop()
                seed.pop()
            seed.pop()
        out(f"    whole three-ply tree: {lines} sequences, {drawn} end in a draw by the fifty-move rule")
    child = after("1K6/8/1k6/3r4/8/2B5/8/8 b - - 0 1", "d5b5")
    out(f"After d5b5 from the root the clock is {child.halfmove_clock} and the placement is the seed's: "
        f"{child.board_fen() == chess.Board('1K6/8/1k6/1r6/8/2B5/8/8 w - - 97 1').board_fen()}")
    out("")


def w4(out):
    out("## Witness 4 (tables)")
    base = chess.syzygy.open_tablebase(str(SYZYGY))
    largest = max(len(p.stem) - 1 for p in SYZYGY.glob("*.rtbw"))
    g1 = after("8/5R2/8/8/6r1/3K4/k7/8 b - - 0 1", "a2a3")
    g2 = after("8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1", "a2a3")
    out(f"Largest table in verification/fixtures/syzygy: {largest} pieces")
    out(f"Seed child after a2a3: {g1.fen()} (clock {g1.halfmove_clock})")
    out(f"Root child after a2a3: {g2.fen()} (clock {g2.halfmove_clock}; a capture)")
    out(f"Same placement and side to move: {g1.board_fen() == g2.board_fen() and g1.turn == g2.turn}")
    out(f"WDL {base.probe_wdl(g2)}, DTZ {base.probe_dtz(g2)} for the side to move (0: draw)")
    out(f"Root pieces {len(chess.Board('8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1').piece_map())} > {largest}: "
        f"the root is not in the tables, so probing below it stays on (D137)")
    out("D128 probes a position inside the depth with a halfmove clock of 0: the root child at clock 0, "
        "remaining depth 1, is probed and scores exactly 0; the seed child at clock 1 is not probed.")
    g = after("8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1", "g4g3")
    zero = [m.uci() for m in g.legal_moves if resets(g, m)]
    out(f"After g4g3: clock {g.halfmove_clock}, {len(g.piece_map())} pieces, check {g.is_check()}; replies that "
        f"reset the clock: {zero or 'none'}. No position inside the depth below g4g3 has a clock of 0, so no "
        f"table is probed there (D128); a capture past the horizon is never probed (D142).")
    base.close()
    out("")


def main():
    print("# The rules proof for cases.tsv. Produced on 2026-12-19 by rules.py, python-chess 1.11.2.")
    print("# Nothing here came from fisher.")
    w1(print)
    w1(print, mirrored=True)
    w2(print)
    w3(print)
    w4(print)


if __name__ == "__main__":
    main()

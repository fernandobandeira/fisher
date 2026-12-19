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


BOUND = 9  # plies after the root move; every "no forced checkmate" below is within this bound only


def material_of(board, color):
    return sorted(chess.piece_name(p.piece_type) for p in board.piece_map().values() if p.color == color)


def branch(b, left):
    """After the attacker's reply, with the defender to move and `left` plies
    of the bound remaining: the finite reason this branch holds no forced
    checkmate for the attacker within the bound. Every branch passes through
    here; a failure is printed, never hidden."""
    attacker = not b.turn
    if b.is_checkmate():
        return "CHECKMATE (the claim fails)"
    if b.halfmove_clock >= 100:
        return (f"clock {b.halfmove_clock}, not checkmate: a draw by the fifty-move rule at this position "
                f"(terminal: the defender has {b.legal_moves.count()} legal moves and none is played)")
    replies = list(b.legal_moves)
    quiet = [m for m in replies if not resets(b, m)]
    check = "in check, " if b.is_check() else ""
    if quiet and b.halfmove_clock + 1 >= 100:
        b.push(quiet[0])
        mate = b.is_checkmate()
        b.pop()
        if not mate:
            return (f"clock {b.halfmove_clock}, {check}{len(quiet)} of {len(replies)} defending replies make "
                    f"neither a capture nor a pawn move, e.g. {quiet[0].uci()}: clock 100 without checkmate, "
                    f"a draw by the fifty-move rule")
    held = []
    for m in replies:
        b.push(m)
        mate = forces_mate(b.fen(), left - 1)
        rest = material_of(b, attacker)
        b.pop()
        held.append(f"{m.uci()} (attacker left with {'+'.join(rest)}; its forced checkmate within "
                    f"{left - 1} plies: {mate})")
    if any(h.endswith("False)") for h in held):
        return (f"clock {b.halfmove_clock}, {check}no defending reply avoids a capture or pawn move; every "
                f"reply: {'; '.join(held)}")
    return "NO DEFENDING REPLY HOLDS (the claim fails)"


def w1(out, mirrored=False):
    root = "q2r3k/8/4Q1K1/p7/8/8/8/2B5 b - - {} 1"
    seed = "q6k/8/4Q1K1/p2r4/8/8/8/2B5 w - - {} 1"
    mv = lambda u: u
    if mirrored:
        def mv(u):
            m = chess.Move.from_uci(u)
            return chess.Move(chess.square_mirror(m.from_square), chess.square_mirror(m.to_square)).uci()
    flip = (lambda f: chess.Board(f).mirror().fen()) if mirrored else (lambda f: f)
    fen_at = lambda c: flip(root.format(c))
    seed_at = lambda c: flip(seed.format(c))
    tag = " (mirrored)" if mirrored else ""
    out(f"## Witness 1{tag}")
    out(f"Every statement that no forced checkmate exists is bounded: within {BOUND} plies of the root move.")
    out("")
    out("### The root boundary")
    for clock in (95, 96, 97, 98, 99):
        for move in ("a5a4", "d8d5", "d8e8"):
            b = after(fen_at(clock), mv(move))
            plies = shortest_mate(b, BOUND)
            out(f"root clock {clock}, {mv(move)} (clock {b.halfmove_clock}): shortest forced checkmate against the "
                f"root side within {BOUND} plies: {plies if plies else 'none'}"
                + (f" (mate -{(plies + 1) // 2})" if plies else ""))
    out("")
    out("### The seed boundary (the placement after d8d5, the other color to move)")
    for clock in (95, 96, 97, 98, 99):
        s = chess.Board(seed_at(clock))
        plies = shortest_mate(s, BOUND)
        out(f"seed clock {clock}: shortest forced checkmate for the side to move within {BOUND} plies: "
            f"{plies if plies else 'none'}")
        s.push_uci(mv("c1b2"))
        if s.halfmove_clock >= 100:
            out(f"    {mv('c1b2')} (check, clock {s.halfmove_clock}): not checkmate "
                f"({s.is_checkmate()}), a draw by the fifty-move rule; no reply is played")
            continue
        for r in list(s.legal_moves):
            s.push(r)
            mates = [m.uci() for m in s.legal_moves if after(s.fen(), m.uci()).is_checkmate()]
            state = ("clock 100, not checkmate: a draw by the fifty-move rule before any capture"
                     if s.halfmove_clock >= 100 else f"clock {s.halfmove_clock}; checkmating captures {mates}")
            s.pop()
            out(f"    {mv('c1b2')} (check, clock {s.halfmove_clock}) {r.uci()}: {state}")
    out("")
    out("### The forced lines, every branch")
    for clock, move in ((97, "a5a4"), (96, "d8d5")):
        b = after(fen_at(clock), mv(move))
        out(f"{mv(move)} at root clock {clock} (clock {b.halfmove_clock}): no reply checkmates at once: "
            f"{not any(after(b.fen(), m.uci()).is_checkmate() for m in b.legal_moves)}")
        b.push_uci(mv("c1b2"))
        out(f"    {mv('c1b2')}: check {b.is_check()}, clock {b.halfmove_clock}; every legal reply: {sans(b, b.legal_moves)}")
        for r in list(b.legal_moves):
            b.push(r)
            mates = [m.uci() for m in b.legal_moves if after(b.fen(), m.uci()).is_checkmate()]
            out(f"        after {r.uci()} (clock {b.halfmove_clock}): checkmating replies {mates}")
            b.pop()
    out("")
    out(f"### {mv('d8d5')} from root clock 97: every reply of the other color (finite, within {BOUND} plies)")
    for clock in (97, 98, 99):
        b = after(fen_at(clock), mv("d8d5"))
        out(f"{mv('d8d5')} at root clock {clock} (clock {b.halfmove_clock}):")
        if b.halfmove_clock >= 100:
            out(f"    terminal: clock 100 and not checkmate ({b.is_checkmate()}), a draw by the fifty-move rule; "
                f"no reply is played")
            continue
        for r in list(b.legal_moves):
            b.push(r)
            out(f"    {r.uci()}: {branch(b, BOUND - 1)}")
            b.pop()
    b = after(fen_at(98), mv("d8e8"), mv("c1b2"))
    out(f"Hundredth ply: after {mv('d8e8')} {mv('c1b2')} from root clock 98 the clock is {b.halfmove_clock} "
        f"and the position is checkmate: {b.is_checkmate()}; the checkmate stands.")
    out("")


def first_terminal(board):
    """The kind of terminal position, checked in this order, or None: a
    checkmate first (a checkmate on the hundredth ply stands), then
    stalemate, the fifty-move rule, insufficient material."""
    if board.is_checkmate():
        return "checkmate"
    if board.is_stalemate():
        return "stalemate"
    if board.halfmove_clock >= 100:
        return "fifty-move rule"
    if board.is_insufficient_material():
        return "insufficient material"
    return None


def walk(board, plies, ply=1, counts=None):
    """Every sequence of up to `plies` plies from `board`, stopped at its first
    terminal position. Counts (kind, ply): a terminal kind at the ply it is
    reached, or "live" at `plies`."""
    counts = {} if counts is None else counts
    for move in list(board.legal_moves):
        board.push(move)
        kind = first_terminal(board)
        if kind is None and ply < plies:
            walk(board, plies, ply + 1, counts)
        else:
            key = (kind or "live", ply)
            counts[key] = counts.get(key, 0) + 1
        board.pop()
    return counts


def shown_counts(counts):
    total = sum(counts.values())
    parts = [f"{n} {kind} at ply {ply}" for (kind, ply), n in sorted(counts.items(), key=lambda kv: (kv[0][1], kv[0][0]))]
    return f"{total} sequences: " + ", ".join(parts)


def w2(out):
    out("## Witness 2")
    root = "3K4/1k6/8/8/2B2r2/8/8/8 b - - 0 1"
    b = after(root, "f4f3", "c4d5")
    out(f"After f4f3 c4d5: check {b.is_check()}; every legal reply: {sans(b, b.legal_moves)}")
    for r in list(b.legal_moves):
        b.push(r)
        cap = after(b.fen(), "d5f3")
        out(f"    after {r.uci()}: d5f3 legal {chess.Move.from_uci('d5f3') in b.legal_moves}; "
            f"then {first_terminal(cap)}")
        b.pop()
    out("The seed's two-ply tree, each sequence stopped at its first terminal position:")
    for clock in (97, 98, 99):
        seed = chess.Board(f"3K4/1k6/8/8/2B4r/8/8/8 w - - {clock} 1")
        out(f"    seed clock {clock}: {shown_counts(walk(seed, 2))}")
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
            kind = first_terminal(b)
            if kind:
                out(f"        {r.uci()}: clock {b.halfmove_clock}, {kind}: terminal, no White reply is played")
            else:
                replies = list(b.legal_moves)
                quiet = [m.uci() for m in replies if not resets(b, m)]
                loud = [m.uci() for m in replies if resets(b, m)]
                out(f"        {r.uci()}: gives check {b.is_check()}, clock {b.halfmove_clock}; White replies "
                    f"without capture or pawn move (to clock {b.halfmove_clock + 1}): {quiet}; resetting: {loud}")
            b.pop()
        out(f"    the whole three-ply tree, each sequence stopped at its first terminal position: "
            f"{shown_counts(walk(seed, 3))}")
    child = after("1K6/8/1k6/3r4/8/2B5/8/8 b - - 0 1", "d5b5")
    out(f"After d5b5 from the root the clock is {child.halfmove_clock} and the placement is the seed's: "
        f"{child.board_fen() == chess.Board('1K6/8/1k6/1r6/8/2B5/8/8 w - - 97 1').board_fen()}")
    out("")


def w4(out):
    out("## Witness 4 (tables)")
    base = chess.syzygy.open_tablebase(str(SYZYGY))
    largest = max(len(p.stem) - 1 for p in SYZYGY.glob("*.rtbw"))
    seed_root = chess.Board("8/5R2/8/8/6r1/3K4/k7/8 b - - 0 1")
    root = chess.Board("8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1")
    g1 = after(seed_root.fen(), "a2a3")
    g2 = after(root.fen(), "a2a3")
    out(f"Largest table in verification/fixtures/syzygy: {largest} pieces")
    out(f"Seed child after a2a3: {g1.fen()} (clock {g1.halfmove_clock}, a quiet king move)")
    out(f"Root child after a2a3: {g2.fen()} (clock {g2.halfmove_clock}, a capture)")
    out(f"Same placement and side to move: {g1.board_fen() == g2.board_fen() and g1.turn == g2.turn}")
    out(f"WDL {base.probe_wdl(g2)}, DTZ {base.probe_dtz(g2)} for the side to move (0: draw)")
    # The seed root is in the tables: D137 asks a probe after every root move.
    probes = []
    for m in list(seed_root.legal_moves):
        seed_root.push(m)
        kind = "WDL" if seed_root.halfmove_clock == 0 else "DTZ"
        try:
            value = base.probe_wdl(seed_root) if kind == "WDL" else base.probe_dtz(seed_root)
            probes.append(f"{m.uci()} {kind} {value}")
        except chess.syzygy.MissingTableError:
            probes.append(f"{m.uci()} {kind} missing")
        seed_root.pop()
    ok = not any(p.endswith("missing") for p in probes)
    out(f"Seed root: {len(seed_root.piece_map())} pieces, no castling right: in the tables. Root probes "
        f"after each of its {len(probes)} moves: {'; '.join(probes)}")
    out(f"Every root probe succeeds: {ok}. So D137 (rank_root_moves) ranks the seed root by the tables and "
        f"turns probing below it off: the seed child is searched without the tables, whatever its clock.")
    out(f"Root: {len(root.piece_map())} pieces > {largest}: not in the tables, so probing below it stays on "
        f"(D137). Its child after a2a3 has a clock of 0, four pieces and a remaining depth of 1: D128 "
        f"probes it, and the draw scores exactly 0.")
    out("The seed child differs from the root child in two things at once: the probing context (D137 off "
        "against on) and the clock (1 against 0). This case cannot isolate the clock.")
    g = after(root.fen(), "g4g3")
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

"""The rules proof behind cases.tsv, from the rules of chess alone.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv, on python-chess 1.11.2. Nothing here came from fisher, and no
evaluation is used: every statement is about checkmate, the fifty-move rule
(GLOSSARY: a draw after 100 plies without a pawn move or a capture; a
checkmate on the hundredth ply stands), insufficient material and the Syzygy
fixture tables pinned.py lists, read from a directory that holds only them.
The run stops, printing no conclusion, if a probe it relies on fails.

    python3 -I rules.py > rules.txt

Every legal move is enumerated at each step named below; nothing is sampled.
"""

import sys
from functools import lru_cache
from pathlib import Path

import chess
import chess.syzygy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pinned  # noqa: E402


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
    holds = 0
    for m in replies:
        b.push(m)
        mate = forces_mate(b.fen(), left - 1)
        rest = material_of(b, attacker)
        b.pop()
        holds += not mate
        held.append(f"{m.uci()} (attacker left with {'+'.join(rest)}; its forced checkmate within "
                    f"{left - 1} plies: {mate})")
    if not holds:
        return "NO DEFENDING REPLY HOLDS (the claim fails)"
    if quiet and b.halfmove_clock + 1 < 100:
        reach = (f"{len(quiet)} of {len(replies)} defending replies make neither a capture nor a pawn move "
                 f"({', '.join(m.uci() for m in quiet)}; each to clock {b.halfmove_clock + 1}, short of 100), "
                 f"so the fifty-move rule does not decide this branch")
    elif quiet:
        reach = (f"{len(quiet)} of {len(replies)} defending replies make neither a capture nor a pawn move, "
                 f"and the first of them, {quiet[0].uci()}, is checkmate, which stands")
    else:
        reach = f"0 of {len(replies)} defending replies make neither a capture nor a pawn move"
    return (f"clock {b.halfmove_clock}, {check}{reach}; {holds} of {len(replies)} replies leave the attacker "
            f"no forced checkmate within {left - 1} plies; every reply: {'; '.join(held)}")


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
            kind = first_terminal(s)  # checkmate is tested before the fifty-move rule
            if kind:
                # Terminal: no continuation is generated, so none is discarded.
                state = f"clock {s.halfmove_clock}, {kind}: terminal, no reply is played"
            else:
                mates = [m.uci() for m in s.legal_moves if after(s.fen(), m.uci()).is_checkmate()]
                state = f"clock {s.halfmove_clock}; checkmating replies {mates}"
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
            kind = first_terminal(b)
            if kind:
                out(f"        after {r.uci()} (clock {b.halfmove_clock}): {kind}, terminal (THE LINE IS NOT FORCED)")
            else:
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


W4_SEED = "8/5R2/8/8/6r1/3K4/k7/8 b - - 0 1"
W4_ROOT = "8/5R2/8/8/6r1/B2K4/k7/8 b - - 0 1"


def probe_after(base, board, move):
    """The probe root_probe asks after `move` (WDL after a capture or pawn
    move, DTZ otherwise), as 'WDL v' or 'DTZ v', or None if a table is
    missing."""
    board.push(move)
    try:
        if board.halfmove_clock == 0:
            return f"WDL {base.probe_wdl(board)}"
        return f"DTZ {base.probe_dtz(board)}"
    except chess.syzygy.MissingTableError:
        return None
    finally:
        board.pop()


def w4_probes(directory):
    """Every probe witness 4 relies on, from the tables in `directory` alone:
    after each legal move of the seed root, and WDL and DTZ of the root child
    after a2a3. Returns (results, failed)."""
    base = chess.syzygy.open_tablebase(directory)
    seed_root = chess.Board(W4_SEED)
    results, failed = {}, []
    for m in list(seed_root.legal_moves):
        value = probe_after(base, seed_root, m)
        results[f"seed {m.uci()}"] = value
        if value is None:
            failed.append(f"seed {m.uci()}")
    child = after(W4_ROOT, "a2a3")
    for name, probe in (("WDL", base.probe_wdl), ("DTZ", base.probe_dtz)):
        try:
            results[f"root child {name}"] = probe(child)
        except chess.syzygy.MissingTableError:
            results[f"root child {name}"] = None
            failed.append(f"root child {name}")
    base.close()
    return results, failed


def w4(out):
    out("## Witness 4 (tables)")
    out(f"Tables read: only {', '.join(pinned.TABLES)}, each checked against sources.sha256 and copied into a "
        f"directory that holds nothing else (pinned.py). Every probe below fails the run if a table is missing.")
    out("")
    out("### Controls: each listed table left out in turn")
    with pinned.listed() as directory:
        full, failed = w4_probes(directory)
    if failed:
        raise SystemExit(f"witness 4: probes failed with every listed table present: {failed}")
    for name in pinned.TABLES:
        with pinned.listed(tuple(t for t in pinned.TABLES if t != name)) as directory:
            results, failed = w4_probes(directory)
        changed = [k for k in full if results[k] is not None and results[k] != full[k]]
        required = name in pinned.REQUIRED
        out(f"without {name}: {len(failed)} probes fail{': ' + ', '.join(failed) if failed else ''}; "
            f"{len(changed)} answer differently")
        if changed:
            raise SystemExit(f"without {name} a probe answers differently: {changed}")
        if required and not failed:
            raise SystemExit(f"{name} is listed as required, but every probe succeeds without it")
        if not required and failed:
            raise SystemExit(f"{name} is listed as not required, but probes fail without it: {failed}")
    out(f"So {' and '.join(pinned.REQUIRED)} are required. Without KRvKR.rtbz every probe gives the same answer: "
        f"each DTZ asked here is 0 (a draw) or 1 (a win whose zeroing move is a capture), and python-chess "
        f"answers both from the WDL tables, the capture through KRvK.rtbw.")
    out("")
    results = full
    with pinned.listed() as directory:
        largest = max(len(p.stem) - 1 for p in Path(directory).glob("*.rtbw"))
    seed_root = chess.Board(W4_SEED)
    root = chess.Board(W4_ROOT)
    g1 = after(W4_SEED, "a2a3")
    g2 = after(W4_ROOT, "a2a3")
    out("### The two searches")
    out(f"Largest listed table: {largest} pieces")
    out(f"Seed child after a2a3: {g1.fen()} (clock {g1.halfmove_clock}, a quiet king move)")
    out(f"Root child after a2a3: {g2.fen()} (clock {g2.halfmove_clock}, a capture)")
    same = g1.board_fen() == g2.board_fen() and g1.turn == g2.turn
    if not same:
        raise SystemExit("witness 4: the two children differ in placement or side to move")
    out("Same placement and side to move: True")
    out(f"Root child: WDL {results['root child WDL']}, DTZ {results['root child DTZ']} for the side to move (0: draw)")
    seed_in = len(seed_root.piece_map()) <= largest and not seed_root.castling_rights
    if not seed_in:
        raise SystemExit("witness 4: the seed root is not in the tables")
    explored = [(k.split()[1], v) for k, v in results.items() if k.startswith("seed ")]
    out(f"Seed root: {len(seed_root.piece_map())} pieces, no castling right: in the tables.")
    out(f"Exploration, not the search: the probe after each of its {len(explored)} legal moves: "
        f"{'; '.join(f'{m} {v}' for m, v in explored)}. All {len(explored)} succeed. "
        f"(syzygy/search/reference.py's probes_inside asks all legal moves.)")
    listed_probe = results["seed a2a3"]
    out(f"The seed search is go depth 2 searchmoves a2a3. Stockfish 19 ranks only the listed root moves: "
        f"ThreadPool::start_thinking builds rootMoves from searchmoves and passes them to "
        f"Tablebases::rank_root_moves (src/thread.cpp lines 311 to 323 at sf_19). Under that reading the one "
        f"probe that decides D137 is the one after a2a3: {listed_probe}, which succeeds.")
    out("Under either reading every root probe succeeds, so D137 ranks the seed root by the tables and turns "
        "probing below it off: the seed child is searched without the tables, whatever its clock.")
    out(f"Root: {len(root.piece_map())} pieces > {largest}: not in the tables, so probing below it stays on "
        f"(D137). Its child after a2a3 has a clock of 0, four pieces and a remaining depth of 1: D128 "
        f"probes it, and the draw scores exactly 0.")
    out("The seed child differs from the root child in two things at once: the probing context (D137 off "
        "against on) and the clock (1 against 0). This case cannot isolate the clock.")
    g = after(W4_ROOT, "g4g3")
    zero = [m.uci() for m in g.legal_moves if resets(g, m)]
    out(f"After g4g3: clock {g.halfmove_clock}, {len(g.piece_map())} pieces, check {g.is_check()}; replies that "
        f"reset the clock: {zero or 'none'}. No position inside the depth below g4g3 has a clock of 0, so no "
        f"table is probed there (D128); a capture past the horizon is never probed (D142).")
    out("")


def main():
    # Everything is held until the end: a run that stops prints nothing.
    lines = []
    out = lines.append
    out("# The rules proof for cases.tsv. Produced on 2026-12-19 by rules.py, python-chess 1.11.2.")
    out("# Nothing here came from fisher.")
    w1(out)
    w1(out, mirrored=True)
    w2(out)
    w3(out)
    w4(out)
    print("\n".join(lines))


if __name__ == "__main__":
    main()

"""Derives the null move examples and the endgame contrasts of fisher-d4k.2.2 without running fisher.

Written on 2026-12-23 by an author who writes no verifier, test or production code in iteration 18
(fisher-r6y D192), on python-chess 1.11.2. README.md says what the values mean, how to build the witnesses
and where the sources are. From the repository root:

    python3 -I verification/expectations/null-move/derive.py SWAP STOCKFISH PROBE TABLES SOURCES --check
    python3 -I verification/expectations/null-move/derive.py SWAP STOCKFISH PROBE TABLES SOURCES OUT

SWAP is witnesses/shakmaty, STOCKFISH is witnesses/stockfish.cpp, PROBE is ../syzygy/shakmaty-probe,
TABLES holds the 5-piece tables and SOURCES the published sources, whose PDFs are read with pdftotext. The
first compares the bytes of the four generated files with the committed ones. The second writes them into
the directory OUT. Every check runs before anything is written.
"""

import hashlib
from pathlib import Path
import re
import subprocess
import sys

import chess
import chess.syzygy

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
FIXTURE = HERE.parents[1] / "fixtures" / "syzygy"
GENERATED = ("positions.tsv", "endgames.tsv", "witnesses.txt", "controls.txt")
FETCHED = ("KBPvKN", "KBPvKP", "KNPvKN", "KNPvKP", "KPPvKP", "KRPvKP", "KRPvKR")
U16, U32, U64 = 2**16 - 1, 2**32 - 1, 2**64 - 1
MADE = "Written for fisher-d4k.2.2 on 2026-12-23 by derive.py on python-chess " + chess.__version__


def need(condition, text):
    if not condition:
        raise SystemExit(f"{text}; nothing written")


# --- The rule, on the text of a FEN alone. No chess library is used in this part. ---

def squares(placement):
    """The board as {(file, rank): letter}, file and rank from 0."""
    board = {}
    for down, text in enumerate(placement.split("/")):
        file = 0
        for letter in text:
            if letter.isdigit():
                file += int(letter)
            else:
                board[file, 7 - down] = letter
                file += 1
        need(file == 8, f"{placement} has a rank that is not 8 squares")
    return board


STEPS = {"n": [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)],
         "r": [(1, 0), (-1, 0), (0, 1), (0, -1)], "b": [(1, 1), (1, -1), (-1, 1), (-1, -1)]}
STEPS["k"] = STEPS["q"] = STEPS["r"] + STEPS["b"]


def attackers(board, square, white):
    """How many pieces of the color `white` names attack `square`."""
    count = 0
    for (file, rank), letter in board.items():
        if letter.isupper() != white:
            continue
        kind = letter.lower()
        if kind == "p":
            up = 1 if white else -1
            count += square in ((file - 1, rank + up), (file + 1, rank + up))
            continue
        for across, up in STEPS[kind]:
            at = (file + across, rank + up)
            while kind in "rbq" and at != square and at not in board and 0 <= at[0] < 8 and 0 <= at[1] < 8:
                at = (at[0] + across, at[1] + up)
            count += at == square
    return count


def checkers(board, side):
    white = side == "w"
    king = next(at for at, letter in board.items() if letter == ("K" if white else "k"))
    return attackers(board, king, not white)


def captures_en_passant(fen):
    """The pawns beside the target, and those of them whose en passant capture is legal."""
    placement, side, _, target = fen.split()[:4]
    if target == "-":
        return 0, 0
    board, white = squares(placement), side == "w"
    file, rank = ord(target[0]) - 97, int(target[1]) - 1
    back = -1 if white else 1
    pawn = "P" if white else "p"
    need(board.get((file, rank + back)) == pawn.swapcase() and (file, rank) not in board
         and (file, rank - back) not in board, f"{fen}: no double step reaches this target")
    beside = [at for at in ((file - 1, rank + back), (file + 1, rank + back)) if board.get(at) == pawn]
    legal = 0
    for at in beside:
        after = {key: letter for key, letter in board.items() if key not in (at, (file, rank + back))}
        after[file, rank] = pawn
        legal += checkers(after, side) == 0
    return len(beside), legal


def null_move(fen):
    """D201: the side to move changes and the en passant target goes. None in check."""
    placement, side, castling, _, clock, number = fen.split()
    if checkers(squares(placement), side):
        return None
    return " ".join((placement, "b" if side == "w" else "w", castling, "-", clock, number))


def mirror(fen):
    """The same position with the colors exchanged. The two counters stay."""
    placement, side, castling, target, clock, number = fen.split()
    rights = "".join(right for right in "KQkq" if right in castling.swapcase()) or "-"
    if target != "-":
        target = target[0] + str(9 - int(target[1]))
    return " ".join(("/".join(reversed(placement.swapcase().split("/"))), "b" if side == "w" else "w",
                     rights, target, clock, number))


# --- The position examples. Each is staged with its mirror, whose id ends in -mirror. ---

START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"
KIWIPETE = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R"
BARE = "4k3/8/8/8/8/8/4P3/4K3 w - -"
SEEDS = [
    ("side-start", f"{START} w KQkq - 0 1"),
    ("side-kiwipete", f"{KIWIPETE} w KQkq - 0 1"),
    ("side-kings", "4k3/8/8/8/8/8/8/4K3 w - - 12 40"),
    ("side-pinned", "4k3/4r3/8/8/8/8/4R3/4K3 w - - 7 40"),
    ("ep-legal", "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3"),
    ("ep-legal-two", "4k3/8/8/2PpP3/8/8/8/4K3 w - d6 0 30"),
    ("ep-legal-a-file", "4k3/8/8/pP6/8/8/8/4K3 w - a6 0 30"),
    ("ep-legal-h-file", "4k3/8/8/6Pp/8/8/8/4K3 w - h6 0 30"),
    ("ep-no-pawn", "rnbqkbnr/ppp1pppp/8/3p4/8/5N2/PPPPPPPP/RNBQKB1R w KQkq d6 0 2"),
    ("ep-pinned-file", "4r1k1/8/8/3pP3/8/8/8/4K3 w - d6 0 30"),
    ("ep-pinned-diagonal", "6k1/b7/8/2Pp4/3K4/8/8/8 w - d6 0 30"),
    ("ep-both-leave-rank", "4k3/8/8/K2Pp2r/8/8/8/8 w - e6 0 30"),
    ("clock-1", f"{BARE} 1 30"),
    ("clock-99", f"{BARE} 99 60"),
    ("clock-100", f"{BARE} 100 60"),
    ("clock-150", f"{BARE} 150 90"),
    ("clock-32767", f"{BARE} 32767 20000"),
    ("clock-u32", f"{BARE} {U32} 4000000000"),
    ("clock-u64", f"{BARE} {U64} {U64}"),
    ("number-1", f"{BARE} 0 1"),
    ("number-2", f"{BARE} 0 2"),
    ("number-100000", f"{BARE} 0 100000"),
    ("number-u32", f"{BARE} 0 {U32}"),
    ("number-u64", f"{BARE} 0 {U64}"),
    ("check-rook", "4r1k1/8/8/8/8/8/8/R3K3 w Q - 5 30"),
    ("check-bishop", "6k1/8/8/8/1b6/8/8/R3K3 w Q - 5 30"),
    ("check-queen", "6k1/8/8/8/7q/8/8/R3K3 w Q - 5 30"),
    ("check-knight", "6k1/8/8/8/8/3n4/8/R3K3 w Q - 5 30"),
    ("check-pawn", "6k1/8/8/8/8/8/3p4/R3K3 w Q - 0 30"),
    ("check-ep-answers", "4k3/8/8/3pP3/4K3/8/8/8 w - d6 0 30"),
    ("check-double", "4r1k1/8/8/8/8/3n4/8/R3K3 w Q - 5 30"),
    ("check-mate", "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3"),
]


def rights_seeds():
    for bits in range(16):
        rights = "".join(right for place, right in enumerate("KQkq") if bits >> place & 1) or "-"
        yield f"rights-{rights if bits else 'none'}", f"r3k2r/8/8/8/8/8/8/R3K2R w {rights} - 20 40"


def expected_label(name, fen):
    """What a row's name promises, checked on the FEN: in check, a legal capture, or a target alone."""
    count, (beside, legal) = checkers(squares(fen.split()[0]), fen.split()[1]), captures_en_passant(fen)
    need((count > 0) == name.startswith("check-"), f"{name}: {count} checkers")
    need((count == 2) == name.startswith("check-double"), f"{name}: {count} checkers")
    if name.startswith("ep-") or name.startswith("check-ep"):
        need((legal > 0) == ("legal" in name or "answers" in name), f"{name}: {legal} legal captures")
        need((beside > 0) != ("no-pawn" in name), f"{name}: {beside} pawns beside the target")
    return "none" if fen.split()[3] == "-" else "legal" if legal else "not legal"


def positions():
    rows = []
    for name, fen in SEEDS[:12] + list(rights_seeds()) + SEEDS[12:]:
        need(mirror(mirror(fen)) == fen, f"{name}: the mirror of its mirror is another position")
        for row, before in ((name, fen), (name + "-mirror", mirror(fen))):
            rows.append((row, expected_label(name, before), before, null_move(before)))
        need(rows[-1][3] == (mirror(rows[-2][3]) if rows[-2][3] else None), f"{name}: the mirror differs")
    need(len({row[2] for row in rows}) == len(rows), "a position is staged twice")
    return rows


# --- The witnesses of the position examples ---

def run(program, *arguments, lines):
    done = subprocess.run([program, *arguments], input="".join(f"{line}\n" for line in lines),
                          capture_output=True, text=True, check=True)
    answers = [line.split("\t") for line in done.stdout.splitlines()]
    need([answer[0] for answer in answers] == list(lines), f"{program} answered other lines")
    return [answer[1:] for answer in answers]


def witness_python_chess(name, target, before, after):
    """Everything but the counters, which python-chess advances on a null move."""
    board = chess.Board(before)
    need(board.status() == chess.STATUS_VALID, f"{name}: python-chess finds {board.status()!r}")
    need(board.fen(en_passant="fen") == before, f"{name}: python-chess reads {board.fen(en_passant='fen')}")
    need(board.is_check() == (after is None), f"{name}: python-chess has check {board.is_check()}")
    need(board.has_legal_en_passant() == (target == "legal"), f"{name}: python-chess differs on en passant")
    if after is None:
        return
    clock, number, side = board.halfmove_clock, board.fullmove_number, board.turn
    board.push(chess.Move.null())
    need(board.fen().split()[:4] == after.split()[:4], f"{name}: python-chess gives {board.fen()}")
    need((board.halfmove_clock, board.fullmove_number) == (clock + 1, number + (side == chess.BLACK)),
         f"{name}: python-chess no longer advances the counters")
    board.pop()
    need(board.fen(en_passant="fen") == before, f"{name}: python-chess does not take the null move back")


def witness_shakmaty(name, before, after, answer):
    """All six fields, for counters up to 2^32 - 1. Above that shakmaty stops at 2^32 - 1."""
    clock, number = map(int, before.split()[4:])
    if max(clock, number) > U32:
        fields = after.split()
        need(answer == " ".join(fields[:4] + [str(min(clock, U32)), str(min(number, U32))]) or answer == "unread",
             f"{name}: shakmaty gives {answer}")
        return "four fields" if answer != "unread" else "unread"
    need(answer == (after or "refused"), f"{name}: shakmaty gives {answer}")
    return "six fields" if after else "refused"


def witness_stockfish(name, before, after, answer):
    """Every field but the fullmove number, which Stockfish works out from a ply count it leaves alone."""
    clock, number = map(int, before.split()[4:])
    if clock > 32767 or number > 100000:
        need(answer == ["unread"], f"{name}: Stockfish gives {answer}")
        return "unread", "-", "-"
    if after is None:
        need(answer == ["in check"], f"{name}: Stockfish gives {answer}")
        return "in check", "-", "-"
    fen, plies, undone = answer
    white = before.split()[1] == "w"
    ply = 2 * (number - 1) + (not white)
    need(fen.split()[:5] == after.split()[:5], f"{name}: Stockfish gives {fen}")
    need(plies == f"{ply} {ply}" and undone == "same", f"{name}: Stockfish has plies {plies}, undone {undone}")
    printed = int(fen.split()[5])
    need(printed == (max(number - 1, 1) if white else number), f"{name}: Stockfish prints {printed}")
    return "five fields", plies, str(printed)


def witnesses(rows, swap, stockfish):
    fens = [row[2] for row in rows]
    lines = []
    for row, swapped, played in zip(rows, run(swap, lines=fens), run(stockfish, lines=fens)):
        name, target, before, after = row
        witness_python_chess(name, target, before, after)
        lines.append("\t".join((name, witness_shakmaty(name, before, after, swapped[0]),
                                *witness_stockfish(name, before, after, played), before.split()[5])))
    return lines


# --- The faults the position examples must catch ---

def with_fields(**change):
    """A wrong rule: the right answer with some fields set by functions of the FEN before."""
    def rule(before):
        after = null_move(before)
        if after is None:
            return None
        fields = after.split()
        for place, value in change.items():
            fields["placement side castling target clock number".split().index(place)] = str(value(before.split()))
        return " ".join(fields)
    return rule


def drop(right):
    return lambda fields: fields[2].replace(right, "") or "-"


def one_color(side):
    return lambda before: null_move(before) if before.split()[1] == side else before


def answered_in_check(least, most=9):
    def rule(before):
        placement, side, castling, _, clock, number = before.split()
        if least <= checkers(squares(placement), side) <= most:
            return " ".join((placement, "b" if side == "w" else "w", castling, "-", clock, number))
        return null_move(before)
    return rule


def refused_when_pinned(before):
    """Takes the pinned rook of side-pinned for a check: it looks through the mover's own pieces."""
    placement, side = before.split()[:2]
    board = {at: letter for at, letter in squares(placement).items()
             if letter in "Kk" or letter.isupper() != (side == "w")}
    return None if checkers(board, side) else null_move(before)


def legal_target(before):
    return captures_en_passant(before)[1] > 0


ANSWERS = [
    ("the side to move is kept", with_fields(side=lambda f: f[1])),
    ("the en passant target is kept", with_fields(target=lambda f: f[3])),
    ("the target is kept where a capture was legal",
     with_fields(target=lambda f: f[3] if legal_target(" ".join(f)) else "-")),
    ("the target is kept where no capture was legal",
     with_fields(target=lambda f: "-" if legal_target(" ".join(f)) else f[3])),
    *((f"the castling right {right} is dropped", with_fields(castling=drop(right))) for right in "KQkq"),
    ("the mover's castling rights are dropped", with_fields(castling=lambda f: "".join(
        right for right in f[2] if right.isupper() != (f[1] == "w")) or "-")),
    ("the halfmove clock advances", with_fields(clock=lambda f: int(f[4]) + 1)),
    ("the halfmove clock returns to 0", with_fields(clock=lambda f: 0)),
    ("the halfmove clock stops at 100", with_fields(clock=lambda f: min(int(f[4]), 100))),
    ("the halfmove clock keeps 16 bits", with_fields(clock=lambda f: int(f[4]) & U16)),
    ("the halfmove clock keeps 32 bits", with_fields(clock=lambda f: int(f[4]) & U32)),
    ("the fullmove number advances after Black", with_fields(number=lambda f: int(f[5]) + (f[1] == "b"))),
    ("the fullmove number advances after White", with_fields(number=lambda f: int(f[5]) + (f[1] == "w"))),
    ("the fullmove number is the one Stockfish prints",
     with_fields(number=lambda f: max(int(f[5]) - (f[1] == "w"), 1))),
    ("the fullmove number keeps 16 bits", with_fields(number=lambda f: int(f[5]) & U16)),
    ("the fullmove number keeps 32 bits", with_fields(number=lambda f: int(f[5]) & U32)),
    ("only White can make a null move", one_color("w")),
    ("only Black can make a null move", one_color("b")),
    ("a null move is answered in check", answered_in_check(1)),
    ("a null move is answered in a single check", answered_in_check(1, 1)),
    ("a null move is answered in a double check", answered_in_check(2)),
    ("a pinned piece is taken for a check", refused_when_pinned),
]
# What the position before reads once the null move is made and taken back. The right answer is itself.
KEPT = [
    ("the position before is overwritten and never restored", lambda f, after: after or f),
    ("taking back restores the side to move alone",
     lambda f, after: f if after is None else " ".join([f.split()[0], f.split()[1], *after.split()[2:]])),
    ("a refused null move still changes the side to move",
     lambda f, after: f if after else " ".join([f.split()[0], "b" if f.split()[1] == "w" else "w", *f.split()[2:]])),
]


def position_controls(rows):
    lines = []
    wrong = [(text, [row for row in rows if rule(row[2]) != row[3]]) for text, rule in ANSWERS]
    wrong += [(text, [row for row in rows if left(row[2], row[3]) != row[2]]) for text, left in KEPT]
    for text, caught in wrong:
        need(caught, f"no row catches: {text}")
        white = sum(row[2].split()[1] == "w" for row in caught)
        lines.append(f"{text}\t{white}\t{len(caught) - white}\t{', '.join(row[0] for row in caught[:3])}")
    return lines


# --- The endgames: a FEN, the source, and what it says of the side to move and of the contrast ---
# "?" means that the source says nothing. The contrast is the position after a null move.

ENDGAMES = [
    # Moving is worse: the side to move has its king and pawns, or its king alone.
    ("gain", "kpk-hooper-w", "2k5/2P5/1K6/8/8/8/8/8 w - -", "hooper", "draw", "win"),
    ("gain", "kpk-hooper-b", "2k5/2P5/1K6/8/8/8/8/8 b - -", "hooper", "loss", "draw"),
    ("gain", "kpk-z01-w", "1k6/1P6/2K5/8/8/8/8/8 w - -", "zugzwangs Z01", "draw", "win"),
    ("gain", "kpkp-trebuchet-w", "8/8/8/3pK3/2kP4/8/8/8 w - -", "flear-13", "loss", "win"),
    ("gain", "kpkp-trebuchet-b", "8/8/8/3pK3/2kP4/8/8/8 b - -", "flear-13", "loss", "win"),
    ("gain", "kpkp-z03-w", "8/1pK5/kP6/8/8/8/8/8 w - -", "zugzwangs Z03", "loss", "win"),
    ("gain", "krkp-b", "8/K7/8/k7/1p6/8/8/1R6 b - -", "mzugs KRKP ww", "loss", "draw"),
    ("gain", "kppkp-z04-b", "8/8/8/3k4/2pP4/2K5/1P6/8 b - d3", "zugzwangs Z04", "loss", "draw"),
    ("gain", "kppkp-n02-b", "3K4/8/3k4/8/3Pp3/4P3/8/8 b - -", "zugzwangs N02", "loss", "draw"),
    # Moving is worse: the side to move also has a piece that is not a pawn.
    ("gain", "kbkp-z02-w", "8/8/8/8/8/8/1pK5/kB6 w - -", "zugzwangs Z02", "loss", "draw"),
    ("gain", "knkp-ww-w", "8/8/8/8/8/p7/k2N4/2K5 w - -", "mzugs KNKP ww", "draw", "win"),
    ("gain", "knkp-bw-w", "8/K7/N1k5/p7/8/8/8/8 w - -", "mzugs KNKP bw", "loss", "draw"),
    ("gain", "krkb-w", "8/8/1b6/5R2/8/3K4/8/2k5 w - -", "mzugs KRKB ww", "draw", "win"),
    ("gain", "krkb-b", "8/8/1b6/5R2/8/3K4/8/2k5 b - -", "mzugs KRKB ww", "loss", "draw"),
    ("gain", "krkn-w", "8/8/8/6n1/3K4/4R3/3k4/8 w - -", "mzugs KRKN ww", "draw", "win"),
    ("gain", "krkn-b", "8/8/8/6n1/3K4/4R3/3k4/8 b - -", "mzugs KRKN ww", "loss", "draw"),
    ("gain", "krkn-katai-b", "8/8/8/8/3k1K2/4R3/8/6n1 b - -", "katai", "loss", "?"),
    ("gain", "krkp-w", "8/K7/8/k7/1p6/8/8/1R6 w - -", "mzugs KRKP ww", "draw", "win"),
    ("gain", "kbpkp-w", "8/8/8/8/8/k1p5/2P5/1BK5 w - -", "mzugs KBPKP fp", "loss", "win"),
    ("gain", "knpkp-w", "8/8/8/8/8/1k2p3/4P3/KN6 w - -", "mzugs KNPKP fp", "loss", "win"),
    ("gain", "krpkp-w", "8/8/8/8/8/2p5/1kP5/2RK4 w - -", "mzugs KRPKP fp", "loss", "win"),
    ("gain", "krpkr-25-w", "2k5/2P5/rRK5/8/8/8/8/8 w - -", "krpkr-25", "draw", "win"),
    ("gain", "krpkr-25-b", "2k5/2P5/rRK5/8/8/8/8/8 b - -", "krpkr-25", "loss", "draw"),
    ("gain", "krpkr-karpov-b", "8/3k4/8/4R1P1/4K3/8/8/5r2 b - -", "krpkr-karpov", "loss", "draw"),
    ("gain", "knpkn-s08-b", "8/8/8/5KPk/8/8/8/5N1n b - -", "zugzwangs S08", "loss", "draw"),
    # Boundaries: a source discusses the obligation to move, or the pieces are those of a gain, and not moving
    # does not help.
    ("boundary", "kqkr-philidor-b", "1k6/1r6/2K5/Q7/8/8/8/8 b - -", "pawnless", "loss", "loss"),
    ("boundary", "kbpkn-taimanov-b", "8/8/5K2/5BnP/5k2/8/8/8 b - -", "taimanov", "loss", "?"),
    ("boundary", "kppkp-n09-w", "8/8/8/3k2P1/4pKP1/8/8/8 w - -", "zugzwangs N09", "win", "win"),
    ("boundary", "kppkp-n10-b", "8/8/3k4/1K1p4/1P6/1P6/8/8 b - -", "zugzwangs N10", "draw", "draw"),
    ("boundary", "kppkp-n02-ep-b", "3K4/8/3k4/8/3Pp3/4P3/8/8 b - d3", "zugzwangs N02", "?", "?"),
    ("boundary", "kpk-near-hooper-w", "2k5/2P5/8/1K6/8/8/8/8 w - -", "none", "?", "?"),
    ("boundary", "krkn-near-w", "8/8/8/6n1/2K5/4R3/3k4/8 w - -", "none", "?", "?"),
    ("boundary", "krpkr-near-25-w", "2k5/2P5/rR6/2K5/8/8/8/8 w - -", "none", "?", "?"),
    # Positive controls: moving is at least as good as not moving.
    ("control", "krkn-s01-w", "8/8/8/2k1K3/8/3R4/4n3/8 w - -", "zugzwangs S01", "win", "?"),
    ("control", "kpk-ece-w", "8/8/8/1p6/1k6/8/8/1K6 w - -", "ece", "draw", "?"),
    ("control", "kpk-marshall-b", "8/8/8/6p1/7k/8/6K1/8 b - -", "marshall", "win", "?"),
    ("control", "kpk-sixth-rank-w", "7k/8/6K1/6P1/8/8/8/8 w - -", "sixth-rank", "win", "win"),
    ("control", "kpk-sixth-rank-b", "7k/8/6K1/6P1/8/8/8/8 b - -", "sixth-rank", "loss", "loss"),
    ("control", "kqkr-philidor-w", "1k6/1r6/2K5/Q7/8/8/8/8 w - -", "pawnless", "win", "win"),
]
RESULT = {2: "win", 0: "draw", -2: "loss"}

# --- What the sources print. Every published placement above is compared with this. ---

SOURCES = {
    "zugzwang.wiki": "969ff447e17924dce25637cbbb7ef9458489ef8ccf09e3cdef56b7c489beda0c",
    "rook-and-pawn.wiki": "208cb839e19e2621425d198023640bb78f1bcf2dad4d5f7fec0c144a1dc0b729",
    "king-and-pawn.wiki": "bcb1fd336a891fa6589999c7aa39ae679f38de818ed1b09d0e7268ca8f85def8",
    "pawnless.wiki": "bfbf60be04e04d25bf23183b6a46a9a0836e418488c84f5ee7bb2a11f4874dab",
    "mzugs.pdf": "3f0112edd3a6a4abd0797ddfa97269f2f07c73d5b66a955056f88d27b910f9f8",
    "zugzwangs.pdf": "215a1cf01de482c32676adcadeee08274a2d316685849c1e1914a009aa43c896",
}
# The article and the whole caption of each diagram: the text above the board, then the text below it.
DIAGRAMS = {
    "hooper": ("zugzwang.wiki", "Hooper 1970, p. 21 / Reciprocal zugzwang, White to move draws, Black to move loses."),
    "flear-13": ("zugzwang.wiki",
                 "Flear 2004, p. 13 / ''Trébuchet'' (extreme mutual zugzwang), whoever moves loses."),
    "katai": ("zugzwang.wiki", "Katai, 9th century / White to move and win"),
    "taimanov": ("zugzwang.wiki",
                 "Fischer vs. Taimanov, 1971, game 2 / Position after 85.Bf5, Black is in zugzwang."),
    "krpkr-25": ("rook-and-pawn.wiki", "Easy-to-understand zugzwang <br />(Haworth № KRPKR-00025)"
                 " / White to move draws, Black to move loses."),
    "krpkr-karpov": ("rook-and-pawn.wiki", "Kalashnikov vs. Karpov <br />(analysis position) / After alternate 49th"
                     " move for Black. Mutual zugzwang: White to move draws, Black to move loses."),
    "ece": ("king-and-pawn.wiki", "''ECE'' vol 1, #17 (reversed) / King in front of pawn, White to move draws"),
    "marshall": ("king-and-pawn.wiki", "Maróczy vs. Marshall, 1903 / Black to move wins"),
    "sixth-rank": ("king-and-pawn.wiki", "White wins with either side to move"),
    "pawnless": ("pawnless.wiki", "Philidor, 1777 / White wins with either side to move"),
}
# The row is the position after these moves from the diagram, which the article prints in this form.
KATAI = ":'''1. Re3 Ng1'''\n:'''2. Kf5 Kd4'''\n:'''3. Kf4'''\nputs Black in zugzwang"
# What the 2001 paper says of its three types (page 226): the mover's result, and the other side's turn.
TYPES = {("ww", "w"): ("draw", "win"), ("ww", "b"): ("loss", "draw"), ("bw", "w"): ("loss", "draw"),
         ("bw", "b"): ("draw", "win"), ("fp", "w"): ("loss", "win"), ("fp", "b"): ("loss", "win")}


def diagrams(text):
    """{caption: placement} for the chess diagrams of an article's wikitext. A repeated caption gives None."""
    found = {}
    for part in text.split("{{Chess diagram")[1:]:
        ranks, caption = [], []
        for line in part.split("\n")[1:]:
            cells = [cell.strip() for cell in line.replace("}}", "").split("|")[1:]]
            if len(cells) >= 8 and all(re.fullmatch("([kqrbnp][ld])?", cell) for cell in cells):
                # A letter names the piece, then l is White and d is Black.
                rank = "".join("1" if not c else c[0].upper() if c[1] == "l" else c[0] for c in cells[:8])
                ranks.append(re.sub("1+", lambda run: str(len(run[0])), rank))
            else:
                caption.append("|".join(cells))
            if "}}" in line:
                break
        caption = " / ".join(text for text in caption if text and not text.startswith("float"))
        found[caption] = None if caption in found else "/".join(ranks)
    return found


def printed_rows(directory):
    """{source: (placement, side, target, moves, stays)} as printed. None where the source does not say."""
    for name, digest in SOURCES.items():
        need(hashlib.sha256((directory / name).read_bytes()).hexdigest() == digest, f"{name} is another source")
    text = {name: (directory / name).read_text(encoding="utf-8") if name.endswith(".wiki") else subprocess.run(
        ["pdftotext", "-layout", "-enc", "UTF-8", str(directory / name), "-"], capture_output=True, check=True,
        ).stdout.decode() for name in SOURCES}
    printed = {}
    for source, (article, caption) in DIAGRAMS.items():
        placement = diagrams(text[article]).get(caption)
        need(placement, f"{article} has no single diagram with the caption: {caption}")
        printed[source] = (placement, None, None, None, None)
    need(KATAI in text["zugzwang.wiki"], "the moves after the diagram of katai are others")
    board = chess.Board(printed["katai"][0] + " w - - 0 1")
    for move in "Re3 Ng1 Kf5 Kd4 Kf4".split():
        board.push_san(move)
    printed["katai"] = (board.board_fen(), "b", None, None, None)
    # Table 2 of the 2001 paper: cm marks a position that is maximal in both of its metrics. The pieces of the
    # FEN name the endgame, White's first. pdftotext puts a space after each P, inside the FENs too.
    entry = re.compile(r"\bcm +(ww|bw|fp) +[\d+]+ +[\d+]+ +((?:[1-8KQRBNPkqrbnp ]+/){7}(?:[1-8KQRBNPkqrbnp]+ ?)+)")
    for kind, placement in entry.findall(text["mzugs.pdf"]):
        placement = placement.replace(" ", "")
        pieces = sorted((c for c in placement if c.isalpha()), key=lambda c: (c.islower(), "KQRBNP".index(c.upper())))
        name = f"mzugs {''.join(pieces).upper()} {kind}"
        need(name not in printed and len(squares(placement)) == len(pieces), f"{name} is printed twice")
        printed[name] = (placement, None, None, None, None)
    # Tables 1 and 5 of the 2010 paper value p1 and p2 for the player who moves first in p1.
    entry = re.compile(r"([ZNS]\d\d) +\S+ +(\S+/\S+) ([wb])(?: - (-|[a-h][36]))?(?: +(?:[AB]\d(?: \d{3})?|C) +(\S+)"
                       r" +(\S+))?(?= |$)")
    word = {"-": "loss", "=": "draw", "+": "win"}
    for line in text["zugzwangs.pdf"].splitlines():
        if found := entry.match(line):
            name, placement, side, target, *values = found.groups()
            printed[f"zugzwangs {name}"] = (placement, side, target or "-", *(value and word.get(value[0])
                                                                            for value in values))
    return printed


def disagreement(row, printed):
    """How a row of ENDGAMES differs from what its source prints, or None."""
    _, name, fen, source, says, says_not = row
    if source == "none":
        return None
    placement, side, _, target = fen.split()
    if source not in printed:
        return f"{name}: {source} is not in the sources"
    there = printed[source]
    if source.startswith("mzugs"):
        there = (there[0], None, None, *TYPES[source.split()[2], side])
    if name == "kppkp-n02-ep-b":
        # The paper prints this position without a target and says that an added one ends the zugzwang.
        there = (*there[:2], None, None, None)
    for what, ours, theirs in zip(("placement", "side", "target", "result", "result of the contrast"),
                                  (placement, side, target, says, says_not), there):
        if theirs is not None and ours != theirs:
            return f"{name}: the {what} is {ours}, {source} prints {theirs}"
    return None


def source_control(printed, program, directory):
    """The first transcription of kbpkn-taimanov-b. Its results are right, so only its source refuses it."""
    row = next(row for row in ENDGAMES if row[1] == "kbpkn-taimanov-b")
    wrong = (*row[:2], "8/8/6K1/5BnP/5k2/8/8/8 b - -", *row[3:])
    pairs = [(f"{fen} 0 1", null_move(f"{fen} 0 1")) for fen in (row[2], wrong[2])]
    values = probe([fen for pair in pairs for fen in pair], program, directory)
    need(values[:2] == values[2:], "the probe tells the first transcription from the source")
    need(disagreement(wrong, printed), "no source refuses the first transcription of kbpkn-taimanov-b")
    return ["the white king of kbpkn-taimanov-b stands on g6, not f6, with the same WDL and DTZ\t1\t" + row[1]]


ORDER = ("loss", "draw", "win")


def table_name(placement):
    """The Syzygy name of the pieces, the stronger color first, and whether White comes first."""
    sides = ["".join(sorted((c for c in placement if c.isalpha() and c.isupper() == white),
                            key=lambda c: "KQRBNP".index(c.upper()))).upper() for white in (True, False)]
    ranked = sorted(sides, key=lambda side: (-len(side), ["KQRBNP".index(c) for c in side]))
    return "v".join(ranked)


def check_tables(directory):
    lists = {line.split()[1]: line.split()[0] for line in (FIXTURE / "SHA256SUMS").read_text().splitlines()}
    manifest = (FIXTURE / "download.tsv").read_text().splitlines()
    fetched = {row[0]: row[2] for row in (line.split("\t") for line in manifest if line and line[0] != "#")}
    for name in FETCHED:
        lists.update({f"{name}{end}": fetched[f"{name}{end}"] for end in (".rtbw", ".rtbz")})
    for name, digest in lists.items():
        path = (directory if name.split(".")[0] in FETCHED else FIXTURE) / name
        need(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"{path} is not the published table")


def probe(fens, program, directory):
    """WDL and DTZ for each FEN's side to move, where python-chess and shakmaty-syzygy agree."""
    with chess.syzygy.open_tablebase(str(FIXTURE)) as tables:
        tables.add_directory(str(directory))
        ours = [(tables.probe_wdl(board), tables.probe_dtz(board)) for board in map(chess.Board, fens)]
    theirs = [tuple(map(int, answer)) for answer in run(program, str(FIXTURE), str(directory), lines=fens)]
    for fen, one, two in zip(fens, ours, theirs):
        need(one == two, f"{fen}: python-chess gives {one}, shakmaty-syzygy {two}")
    return ours


def endgames(program, directory, printed):
    check_tables(directory)
    for row in ENDGAMES:
        need(not (wrong := disagreement(row, printed)), wrong)
    fens = [f"{row[2]} 0 1" for row in ENDGAMES]
    contrasts = [null_move(fen) for fen in fens]
    for fen, contrast in zip(fens, contrasts):
        need(contrast, f"{fen} is in check")
        for text in (fen, contrast):
            need(chess.Board(text).status() == chess.STATUS_VALID, f"{text} is not a legal position")
        need(any(chess.Board(fen).legal_moves), f"{fen} has no legal move")
        need(fen.split()[3] == "-" or legal_target(fen), f"{fen}: the target cannot be captured")
    values = probe(fens + contrasts, program, directory)
    rows = []
    for (kind, name, *_, source, says, says_not), fen, contrast, one, two in zip(
            ENDGAMES, fens, contrasts, values, values[len(fens):]):
        # Both values are for the side to move of their own FEN. `stays` turns the second round.
        moves, stays = RESULT[one[0]], RESULT[-two[0]]
        need(says in ("?", moves) and says_not in ("?", stays),
             f"{name}: {moves} and {stays}, the source has {says} and {says_not}")
        change = ORDER.index(stays) - ORDER.index(moves)
        gain = "better" if change > 0 else "worse" if change < 0 else "same"
        need((gain == "better") == (kind == "gain"), f"{name} is a {kind} and not moving is {gain}")
        placement, side = fen.split()[:2]
        letters = [c for c in placement if c.isalpha() and c.isupper() == (side == "w") and c not in "Kk"]
        has = "king alone" if not letters else "king and pawns" if set(letters) <= set("Pp") else "a piece"
        table = table_name(placement)
        rows.append((name, kind, has, fen, contrast, *map(str, one), *map(str, two), moves, stays, gain,
                     table, "fetched" if table in FETCHED else "committed", source, says, says_not))
    for has in ("king and pawns", "a piece"):
        for wanted in ("better", "same", "worse"):
            need(any(row[2] == has and row[11] == wanted for row in rows), f"{has}: no row is {wanted}")
    return rows


def endgame_controls(rows):
    """Wrong readings of the same probes. Each must differ on a named row.

    The first three give better, same or worse, and are compared with `gain`. The others only say whether not
    moving helps, and are compared with whether `gain` is better.
    """
    def gain(moves, stays):
        return "better" if stays > moves else "worse" if stays < moves else "same"
    def from_white(row):
        return gain(int(row[5]), -int(row[7])) if row[3].split()[1] == "w" else gain(-int(row[5]), int(row[7]))
    lines = []
    readings = [
        ("the contrast is read from its own side to move", lambda r: gain(int(r[5]), int(r[7]))),
        ("the two positions are exchanged", lambda r: gain(-int(r[7]), int(r[5]))),
        ("both are read from White's side", from_white),
        ("not moving always helps", lambda r: True),
        ("not moving never helps", lambda r: False),
        ("not moving helps exactly when the mover has no piece", lambda r: r[2] != "a piece"),
    ]
    for text, reading in readings:
        caught = [row[0] for row in rows if reading(row) not in (row[11], row[11] == "better")]
        need(caught, f"no endgame catches: {text}")
        lines.append(f"{text}\t{len(caught)}\t{', '.join(caught[:3])}")
    return lines


def table_text(notes, header, rows):
    return "".join([f"# {note}\n" for note in notes] + ["\t".join(row) + "\n" for row in [header, *rows]])


def derive(swap, stockfish, program, directory, sources):
    rows = positions()
    seen = witnesses(rows, swap, stockfish)
    printed = printed_rows(sources)
    endings = endgames(program, directory, printed)
    faults = position_controls(rows) + endgame_controls(endings) + source_control(printed, program, directory)
    return {
        "positions.tsv": table_text(
            [MADE + ". README.md has the rule and the sources.",
             "before: the position. target: whether its en passant target can be captured legally. after: the",
             "position after a null move, or rejected. Made and taken back, and when rejected, the position",
             "before still reads as before."],
            ("id", "target", "before", "after"),
            [(name, target, before, after or "rejected") for name, target, before, after in rows]),
        "endgames.tsv": table_text(
            [MADE + ", with shakmaty-syzygy 0.28.1.",
             "dtz and contrast-dtz are the signed values the tables store, with Syzygy's rounding.",
             "wdl and dtz are for the side to move of fen, contrast-wdl and contrast-dtz for the side to move of",
             "contrast. moves and stays are both for the side to move of fen: its result when it moves, and its",
             "result when the other color moves instead. gain compares stays with moves. source-moves and",
             "source-stays are what the source in README.md says, ? where it says nothing."],
            ("id", "kind", "mover-has", "fen", "contrast", "wdl", "dtz", "contrast-wdl", "contrast-dtz", "moves",
             "stays", "gain", "table", "table-is", "source", "source-moves", "source-stays"), endings),
        "witnesses.txt": table_text(
            [MADE + ".",
             "shakmaty 0.30.3 swap_turn: the fields that agree with after, or refused in check. Stockfish 19",
             "do_null_move at edb0d9db6731067ec50ce619ff372b463bc4dd5d: the fields that agree, all but the fullmove",
             "number, gamePly before and after, and the fullmove number Position::fen prints. fullmove: the one staged."],
            ("id", "shakmaty", "stockfish", "gamePly", "printed", "fullmove"),
            [line.split("\t") for line in seen]),
        "controls.txt": table_text(
            [MADE + ".",
             "Positions: a wrong rule, the rows with White and with Black to move that differ, the first three.",
             "Endgames: a wrong reading, the rows it gets wrong, the first three. Three readings say better, same or",
             "worse. The three that start with not moving say only whether it helps. Last, a wrong transcription."],
            ("fault", "rows"), [line.split("\t") for line in faults]),
    }


def main():
    need(len(sys.argv) == 7, "usage: derive.py SWAP STOCKFISH PROBE TABLES SOURCES --check|OUT")
    need(chess.__version__ == "1.11.2", f"python-chess {chess.__version__}")
    swap, stockfish, program, directory, sources, out = sys.argv[1:]
    files = {name: text.encode() for name, text in
             derive(swap, stockfish, program, Path(directory), Path(sources)).items()}
    if out == "--check":
        for name in GENERATED:
            need((HERE / name).read_bytes() == files[name], f"{name} differs from the derivation")
        print(f"{len(GENERATED)} files match the derivation byte for byte")
        return
    for name in GENERATED:
        (Path(out) / name).write_bytes(files[name])


if __name__ == "__main__":
    main()

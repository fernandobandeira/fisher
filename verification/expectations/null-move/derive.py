"""Derives the null move examples and the endgame contrasts of fisher-d4k.2.2 without running fisher.

Written on 2026-12-23 by an author who writes no verifier, test or production code in iteration 18
(fisher-r6y D192), on python-chess 1.11.2. README.md says what the values mean and how to build the
witnesses. From the repository root:

    python3 -I verification/expectations/null-move/derive.py SWAP STOCKFISH PROBE TABLES --check
    python3 -I verification/expectations/null-move/derive.py SWAP STOCKFISH PROBE TABLES OUT

SWAP is witnesses/shakmaty, STOCKFISH is witnesses/stockfish.cpp, PROBE is ../syzygy/shakmaty-probe and
TABLES holds the 5-piece tables. The first compares the four generated files with the committed ones byte
for byte. The second writes them into the directory OUT. Every check runs before anything is written.
"""

import hashlib
from pathlib import Path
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
    ("boundary", "kbpkn-taimanov-b", "8/8/6K1/5BnP/5k2/8/8/8 b - -", "taimanov", "loss", "?"),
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


def endgames(program, directory):
    check_tables(directory)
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
    """Wrong readings of the same probes. Each must change the `gain` of a named row."""
    def gain(moves, stays):
        return "better" if stays > moves else "worse" if stays < moves else "same"
    def from_white(row):
        return gain(int(row[5]), -int(row[7])) if row[3].split()[1] == "w" else gain(-int(row[5]), int(row[7]))
    lines = []
    readings = [
        ("the contrast is read from its own side to move", lambda r: gain(int(r[5]), int(r[7]))),
        ("the two positions are exchanged", lambda r: gain(-int(r[7]), int(r[5]))),
        ("both are read from White's side", from_white),
        ("not moving always helps", lambda r: "better"),
        ("not moving never helps", lambda r: "same"),
        ("not moving helps exactly when the mover has no piece", lambda r: "same" if r[2] == "a piece" else "better"),
    ]
    for text, reading in readings:
        caught = [row[0] for row in rows if reading(row) != row[11]]
        need(caught, f"no endgame catches: {text}")
        lines.append(f"{text}\t{len(caught)}\t{', '.join(caught[:3])}")
    return lines


def table_text(notes, header, rows):
    return "".join([f"# {note}\n" for note in notes] + ["\t".join(row) + "\n" for row in [header, *rows]])


def derive(swap, stockfish, program, directory):
    rows = positions()
    seen = witnesses(rows, swap, stockfish)
    endings = endgames(program, directory)
    faults = position_controls(rows) + endgame_controls(endings)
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
             "Endgames: a wrong reading, the rows whose gain differs, the first three."],
            ("fault", "rows"), [line.split("\t") for line in faults]),
    }


def main():
    need(len(sys.argv) == 6, "usage: derive.py SWAP STOCKFISH PROBE TABLES --check|OUT")
    need(chess.__version__ == "1.11.2", f"python-chess {chess.__version__}")
    swap, stockfish, program, directory, out = sys.argv[1:]
    files = derive(swap, stockfish, program, Path(directory))
    if out == "--check":
        for name in GENERATED:
            need((HERE / name).read_text() == files[name], f"{name} differs from the derivation")
        print(f"{len(GENERATED)} files match the derivation byte for byte")
        return
    for name in GENERATED:
        (Path(out) / name).write_text(files[name])


if __name__ == "__main__":
    main()

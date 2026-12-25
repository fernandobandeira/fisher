"""The hand-written cases: histories and reads. derive.py checks and prints them.

Written for fisher-wrmg.1 on 2026-12-25 from the owner's rule (README.md), the
rules of chess, D117, D128, D137 and D200 (fisher-r6y). Nothing here came from fisher.

Plies count from the supplied FEN at ply 0.
"""

START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - {} 1"
KNIGHTS_OUT = "r1bqkbnr/pppppppp/8/1N6/1n6/8/PPPPPPPP/R1BQKBNR w KQkq - 0 1"
ROOKS = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1"
CAPTURE = "4k3/8/8/3p4/8/2N5/8/4K1N1 w - - 0 1"
SMALL = "4k3/p7/8/8/8/8/P7/4K3 w - - 0 1"
EP = "rnbqkbnr/ppp1pppp/8/8/3p4/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
WITNESS = "8/8/8/Q7/8/b2Q4/8/1k4K1 b - - 0 1"

# Eight plies from the starting position to all four knights out: one route
# repeats nothing, the other goes through the starting position twice.
ONCE = "b1a3 b8a6 a3b5 a6b4 b5c3 b4c6 g1f3 g8f6"
TWICE = "g1f3 g8f6 f3g1 f6g8 b1c3 b8c6 g1f3 g8f6"
SHUFFLE = "g1f3 g8f6 f3g1 f6g8"


def split(moves, root):
    moves = moves.split()
    return " ".join(moves[:root]), " ".join(moves[root:])


def history(name, fen, line, root, pairs, reach, why):
    game, path = split(line, root)
    return dict(name=name, fen=fen, game=game, path=path, pairs=pairs, reach=reach, why=why)


# pairs: every position since the last capture or pawn move that occurs more
# than once, as the plies of its occurrences. reach: whether a search reads the
# table at the current position, or has already scored it as a draw.
HISTORIES = [
    # The same current position, clock and receiving ply, with and without a repeat.
    history("unique-ply3", START.format(0), ONCE, 5, "-", "read", "control for the next row"),
    history("earlier-ply3", START.format(0), TWICE, 5, "0=4", "read", "both occurrences before the root"),
    history("unique-ply4", START.format(0), ONCE, 4, "-", "read", "control for the next row"),
    history("game-and-root", START.format(0), TWICE, 4, "0=4", "read", "the root is the second occurrence"),
    history("unique-ply7", START.format(0), ONCE, 1, "-", "read", "control for the next row"),
    history("game-and-path", START.format(0), TWICE, 1, "0=4", "read", "one before the root, one on the path"),
    history("unique-ply8", START.format(0), ONCE, 0, "-", "read", "control for the next row"),
    history("root-and-path", START.format(0), TWICE, 0, "0=4", "read", "the root and a position on the path"),
    history("unique-ply2", KNIGHTS_OUT, "b5c3 b4c6 c3b1 c6b8", 2, "-", "read", "control for the next row"),
    history("game-and-current", START.format(0), SHUFFLE, 2, "0=4", "read", "the current position is the second occurrence"),
    history("root-and-current", START.format(0), SHUFFLE, 0, "0=4", "read", "the current position repeats the root"),
    # Captures and pawn moves.
    history("pawn-reset-game", START.format(0), SHUFFLE + " e2e4 e7e5 g1f3", 6, "-", "read", "a pawn move in the game ends the repeat"),
    history("pawn-reset-path", START.format(0), SHUFFLE + " e2e4 e7e5 g1f3", 4, "-", "read", "a pawn move on the path ends the repeat"),
    history("pawn-reset-current", START.format(0), SHUFFLE + " e2e4", 4, "-", "read", "the pawn move reaches the current position, clock 0"),
    history("pawn-reset-small", SMALL, "e1d1 e8d8 d1e1 d8e8 a2a4", 4, "-", "read", "the same with 4 pieces"),
    history("capture-reset-game", CAPTURE, "g1f3 e8e7 f3g1 e7e8 c3d5 e8f7 g1f3", 6, "-", "read", "a capture in the game ends the repeat"),
    history("capture-reset-path", CAPTURE, "g1f3 e8e7 f3g1 e7e8 c3d5 e8f7 g1f3", 4, "-", "read", "a capture on the path ends the repeat"),
    history("capture-reset-current", CAPTURE, "g1f3 e8e7 f3g1 e7e8 c3d5", 4, "-", "read", "the capture reaches the current position, clock 0"),
    history("repeat-after-pawn", START.format(0), SHUFFLE + " e2e4 g8f6 g1f3 f6g8 f3g1 b8c6", 9, "5=9", "read", "a new repeat after the reset; its first occurrence is the position the pawn move reached"),
    history("repeat-after-capture", CAPTURE, "g1f3 e8e7 f3g1 e7e8 c3d5 e8f7 g1f3 f7e8 f3g1 e8d7", 9, "5=9", "read", "a new repeat after the reset; its first occurrence is the position the capture reached"),
    # What the supplied FEN gives.
    history("fen-clock-unique", START.format(20), ONCE, 5, "-", "read", "the clock counts plies before the FEN; no position is known there"),
    history("fen-clock-earlier", START.format(20), TWICE, 5, "0=4", "read", "the FEN's own position counts"),
    history("near-hundred-unique", START.format(90), ONCE, 5, "-", "read", "clock 98"),
    history("near-hundred-earlier", START.format(90), TWICE, 5, "0=4", "read", "clock 98"),
    # The same placement that is not the same position.
    history("castling-lost", ROOKS, "h1g1 h8g8 g1h1 g8h8 e1d1", 4, "-", "read", "same placement, castling rights lost"),
    history("castling-same", ROOKS, "h1g1 h8g8 g1h1 g8h8 h1g1 h8g8 g1h1", 6, "2=6,3=7", "read", "castling rights equal at plies 2 and 6, and at 3 and 7"),
    history("other-side-to-move", SMALL, "e1d1 e8d8 d1d2 d8e8 d2e1", 3, "-", "read", "same placement at plies 0 and 5, the other side to move"),
    history("en-passant-gone", EP, "e2e4 g8f6 g1f3 f6g8 f3g1 b8c6", 5, "-", "read", "d4e3 is legal at ply 1 and gone at ply 5"),
    # Few pieces, for the probing rules.
    history("small-unique", SMALL, "e1e2 e8e7 e2d2 e7d7 d2d1 d7d8", 3, "-", "read", "control for the next row"),
    history("small-earlier", SMALL, "e1d1 e8d8 d1e1 d8e8 e1d1 e8d8", 3, "0=4,1=5,2=6", "read", "4 pieces"),
    # The nodes of the three sessions where the independent defence stands.
    history("black-session", WITNESS, "b1a2 d3d2 a2b1 d2d3 b1a2 d3d2 a2b1", 6, "0=4,1=5,2=6,3=7", "read", "after a2b1 in the first session"),
    history("white-session", WITNESS, "b1a2 d3d2 a2b1 d2d3 b1a2 d3d2 a2b1", 5, "0=4,1=5,2=6,3=7", "read", "after d3d2 a2b1 in the second session"),
    history("third-session", WITNESS, "b1b2 d3d4 b2b1 d4d3 b1a2 d3d1 a2b2 d1e2 b2b1", 7, "0=4", "read", "after d1e2 b2b1 in the MultiPV session"),
    # Repeats that end the search first. No read can be observed there.
    history("path-and-current", START.format(0), "b1c3 " + "g8f6 g1f3 f6g8 f3g1", 0, "1=5", "drawn", "second occurrence after the root (D121): scored 0 before any read"),
    history("third-occurrence", START.format(0), SHUFFLE + " " + SHUFFLE, 6, "0=4=8,1=5,2=6,3=7", "drawn", "third occurrence (D119): scored 0 before any read"),
]

# (unique, repeated) histories that share the current position, clock and ply.
PAIRS = [
    ("unique-ply3", "earlier-ply3"), ("unique-ply4", "game-and-root"),
    ("unique-ply7", "game-and-path"), ("unique-ply8", "root-and-path"),
    ("unique-ply2", "game-and-current"), ("fen-clock-unique", "fen-clock-earlier"),
    ("near-hundred-unique", "near-hundred-earlier"),
    ("small-unique", "small-earlier"),
]

MATE = 100_000   # a checkmate at the position the score belongs to
EDGE = 99_745    # the longest mate distance the table keeps, 255 plies

DIRECT = "b1c3 b8c6 g1f3 g8f6"  # the direct route to PAIRS[6]'s position, at clock 94

READS = []


def read(group, name, value, bound, expect, **change):
    """One stored score and one read of it. Everything not named fits."""
    row = dict(group=group, history=name, value=value, bound=bound, expect=expect, kind="ordinary",
               stored_depth=1, read_depth=1, stored_clock=None, plies=0, stored_probing="off",
               read_probing="off", within_limit="no", window=None)
    row.update(change)
    READS.append(row)


# 1. The range, both signs, every bound, at receiving ply 3, unique then repeated.
for magnitude in (MATE, MATE - 5, EDGE + 1, EDGE, EDGE - 1, 20_000, 12_751, 1):
    for sign in (1, -1):
        for bound in ("exact-high", "exact-low", "lower", "upper"):
            read("range", "unique-ply3", sign * magnitude, bound, "used")
            read("range", "earlier-ply3", sign * magnitude, bound,
                 "withheld" if magnitude >= EDGE else "used")
for bound in ("exact-high", "exact-low", "lower", "upper"):
    read("range", "unique-ply3", 0, bound, "used")
    read("range", "earlier-ply3", 0, bound, "used")

# 2. Every history that a search reads at, with a mate for each side and an
# ordinary score that is the nearest one to a mate.
for row in HISTORIES:
    if row["reach"] == "read":
        repeated = row["pairs"] != "-"
        for value, bound in ((MATE - 3, "lower"), (2 - MATE, "upper"), (EDGE - 1, "lower"), (1 - EDGE, "upper")):
            mate = abs(value) >= EDGE
            read("history", row["name"], value, bound, "withheld" if mate and repeated else "used")

# 3. The rules that stay (D117, D200, D128), each on both histories of a pair.
# A mate that they refuse is refused with no repeat. An ordinary score that
# they allow is used despite one.
for value, bound in ((MATE - 3, "lower"), (2 - MATE, "upper"), (150, "lower"), (-150, "upper")):
    mate = abs(value) >= EDGE

    def both(pair, good, **change):
        for name in pair:
            repeated = name == pair[1]
            read("kept-rules", name, value, bound,
                 good if good != "used" else ("withheld" if mate and repeated else "used"), **change)

    ply3, small, late = PAIRS[0], PAIRS[7], PAIRS[6]
    both(ply3, "depth", stored_depth=2)
    both(ply3, "depth", read_depth=2)
    both(ply3, "used", stored_depth=2, read_depth=2)
    both(ply3, "used", stored_clock=3, plies=91)         # 8 + 91 = 99
    both(ply3, "clock", stored_clock=3, plies=92)        # 8 + 92 = 100
    both(ply3, "used", stored_clock=50, plies=49)        # 50 + 49 = 99
    both(ply3, "clock", stored_clock=50, plies=50)       # 50 + 50 = 100
    both(ply3, "used", stored_clock=8, plies=92)         # the same clock needs no sum
    both(ply3, "used", stored_clock=0, plies=0)          # outside the probe limit
    both(ply3, "probing", stored_probing="on")
    both(ply3, "probing", read_probing="on")
    both(ply3, "used", stored_probing="on", read_probing="on")
    probing = dict(stored_probing="on", read_probing="on")
    both(small, "clock", stored_clock=0, within_limit="yes", **probing)   # 0 and a positive clock
    both(small, "used", stored_clock=3, within_limit="yes", **probing)
    both(small, "used", stored_clock=0, **probing)
    both(late, "used")                                   # 98 + 1 = 99
    # 98 + 2 = 100 refuses the read. 94 + 2 = 96 let the score be stored.
    both(late, "guard", stored_depth=2, read_depth=2, stored_clock=94)
    both(ply3, "window", window="below" if bound == "lower" else "above")

# 4. A direct probe. It never holds a mate, and it is read only at clock 0,
# where the current position is the only one since the reset. It is stored 6
# deeper than it was made, so at 7 or more. Probing off leaves no probe limit.
for value, bound in ((20_000, "lower"), (-20_000, "upper")):
    probe = dict(kind="probe", stored_clock=0, stored_probing="-", within_limit="yes")
    for name in ("capture-reset-current", "pawn-reset-small"):
        read("probe", name, value, bound, "used", read_probing="on", stored_depth=7, **probe)
        read("probe", name, value, bound, "used", read_probing="on", stored_depth=7, read_depth=7, **probe)
        read("probe", name, value, bound, "probing", read_probing="off", stored_depth=7, **{**probe, "within_limit": "no"})
        read("probe", name, value, bound, "depth", read_probing="on", stored_depth=7, read_depth=8, **probe)
    for name in PAIRS[7]:
        read("probe", name, value, bound, "clock", read_probing="on", stored_depth=7, **probe)

# 5. An exact mate inside the window ends no search: no score, and the move.
for value in (MATE - 3, 2 - MATE):
    for name in PAIRS[0]:
        read("inside", name, value, "exact", "withheld" if name == PAIRS[0][1] else "window", window="inside")

# 6. A repeat that is not 4 plies from its first occurrence, as every one above
# is. It is the only repeat in its history. Both lines are added here so that
# the rows above keep their numbers.
SIX = "e1d1 e8d8 d1d2 d8d7 {} d7e8 {}"
TWELVE = "e1d1 e8d8 d1d2 d8e8 d2e1 e8d8 e1d1 d8e8 d1d2 e8d8 {} d8e8 {}"
FAR = [
    history("six-unique", SMALL, SIX.format("d2e2", "e2f1"), 6, "-", "read", "control for the next row"),
    history("six-apart", SMALL, SIX.format("d2e1", "e1f1"), 6, "0=6", "read", "the root repeats the supplied position after 6 plies, and nothing repeats after 4"),
    history("twelve-unique", SMALL, TWELVE.format("d2e2", "e2f1"), 12, "-", "read", "control for the next row"),
    history("twelve-apart", SMALL, TWELVE.format("d2e1", "e1f1"), 12, "0=12", "read", "the same after 12 plies, and nothing repeats sooner"),
]
HISTORIES += FAR
PAIRS += [("six-unique", "six-apart"), ("twelve-unique", "twelve-apart")]
for row in FAR:
    for value, bound in ((MATE - 3, "lower"), (2 - MATE, "upper"), (EDGE - 1, "lower"), (1 - EDGE, "upper")):
        read("spacing", row["name"], value, bound, "withheld" if abs(value) >= EDGE and row["pairs"] != "-" else "used")

# One table and no write after the first. Each sequence writes through
# SearchProgress under one history of a pair, then reads under both. The score
# must still be there after a refusal.
SEQUENCES = []
for number, (once, twice) in enumerate(PAIRS):
    scores = [(MATE - 3, "lower"), (2 - MATE, "upper")]
    if number == 0:
        scores += [(MATE - 3, "exact-high"), (MATE - 3, "exact-low"), (2 - MATE, "exact-high"), (2 - MATE, "exact-low"),
                   (150, "lower"), (-150, "upper")]
    for value, bound in scores:
        refused = "withheld" if abs(value) >= EDGE else "used"
        SEQUENCES.append((value, bound, twice, [(twice, refused), (once, "used"), (twice, refused)]))
        SEQUENCES.append((value, bound, once, [(once, "used"), (twice, refused), (once, "used")]))

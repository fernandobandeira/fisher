"""Plain minimax with the draws by rule and the Syzygy tables of D128.

Written by fisher-wkh.4 on 2026-11-30, by an author who implements none of
fisher-wkh.5 or fisher-wkh.6 (fisher-r6y D134), without reading fisher's
search. It is verification/expectations/draws/reference.py (fisher-2aj rules 1 to 7 and
the draws of D119, on python-chess 1.11.2) with the tables of fisher-r6y
D128 added, probed through python-chess's chess.syzygy. The numbers are
Stockfish 19's, read at tag sf_19 (edb0d9db6731067ec50ce619ff372b463bc4dd5d)
on 2026-11-30; README.md gives the lines.

At every position except the root, in this order:

1. A draw by rule scores 0 (D119, as in verification/expectations/draws/reference.py).
2. At the horizon (a remaining depth of 0) the position is scored by
   material, and no table is probed.
3. The WDL table is probed when the position has no more pieces than the
   largest table loaded, a halfmove clock of 0 and no castling right
   (search.cpp lines 922 to 929). A table that is not loaded is no probe.
   - A draw scores 0, a cursed win 1 and a blessed loss -1, and the
     position is not searched (an exact bound returns at once).
   - A win is a lower bound of TB - ply and a loss an upper bound of
     -(TB - ply), where TB is 20000 and ply the distance from the root
     (search.cpp line 944, uci.cpp line 574). With no window, neither bound
     cuts, so both are kept as Stockfish keeps them at a PV node
     (search.cpp lines 964 to 970 and 1611 to 1612): the position is
     searched, a win scores the larger of its bound and the searched score,
     and a loss the smaller.
   - Where the bound decides the score, the variation ends at the table
     position: only a searched score beyond the bound (a checkmate inside
     the depth) carries a variation past it.
4. Otherwise the position is searched as without tables.

The root is never probed and never scored as a draw. With no table loaded,
step 3 never applies, and every score is that of
verification/expectations/draws/reference.py.

When the root is itself in the tables, step 3 is turned off as Stockfish 19's
Tablebases::rank_root_moves turns it off (src/syzygy/tbprobe.cpp lines 1904
to 1960; fisher-r6y D137): when every root move's DTZ probe succeeds, or when
DTZ is missing and the best root move does not win (a win or a cursed win).
See probes_inside.

Usage:

    python3 -I reference.py [--wdl-only] '<fen>' <depth> [DIRECTORY...]

For each depth from 1 to <depth> it prints every root move with its exact
score, best first, and the principal variation of each root move when
exactly one variation reaches its score ("{pv}" otherwise). With no
directory, no table is loaded. With --wdl-only, the DTZ files of the
directories are not loaded. It is a module too: search.py imports it.

The switch --past-the-horizon, added by fisher-esh.8 on 2026-12-02 by an
author who implements none of fisher-esh.5, replaces step 2 with the rule
of fisher-r6y D141, D142 and D151, as ../../searchmoves/reference.py
--past-the-horizon applies it (verification/expectations/past-the-horizon/README.md):

    python3 -I reference.py --past-the-horizon [--wdl-only] '<fen>' <depth> [DIRECTORY...]

- A position at the horizon or past it with no legal move is checkmate (in
  check) or stalemate (0), with no standing pat.
- Not in check, the side to move takes the best of standing pat on its
  material and every capture (en passant included) and promotion to a
  queen. In check it takes the best of every legal move and may not stand
  pat. A move that gives check is not tried for that reason alone.
- A draw by rule scores 0 at every position past the horizon too (D119).
- No table is probed at the horizon or past it (D128 asks for a ply of
  depth; D142): step 3 applies inside the depth only, as before.
- A tie keeps standing pat, as Stockfish's qsearch takes a move only when
  it scores more. A checkmate past the horizon is a mate score at its
  distance from the root (D143).

Without the switch the output is what it was before, byte for byte.

The options of fisher-a2q.10 to fisher-a2q.12 (fisher-r6y D155 to D159),
added by the stager of those tickets on 2026-12-03, who implements none of
them, follow Stockfish 19's Tablebases::rank_root_moves (tbprobe.cpp lines
1904 to 1960) and the probe of search.cpp lines 922 to 953:

    python3 -I reference.py [--past-the-horizon] [--wdl-only]
        [--probe-depth N] [--no-rule50] [--limit N] '<fen>' <depth> [DIRECTORY...]

- The limit in use (Stockfish's cardinality) is the smaller of --limit
  (SyzygyProbeLimit, default 7) and the largest table loaded. When --limit
  exceeds the largest table, the probe depth in use is 0; otherwise it is
  --probe-depth (SyzygyProbeDepth, default 1).
- Step 3 asks, besides the halfmove clock and the castling rights, that the
  position has no more pieces than the limit in use, and that its remaining
  depth is at least the probe depth in use when its pieces equal that
  limit. A limit in use of 0 probes nothing. Step 2 still comes first, so
  nothing is probed at the horizon (Stockfish's qsearch probes nothing).
- With --no-rule50 (Syzygy50MoveRule false), drawScore is 0: a cursed win
  is a lower bound of TB - ply and a blessed loss an upper bound of
  -(TB - ply), as a win and a loss are. The draws by rule of step 1 are
  unchanged (D119; Stockfish's Position::is_draw does not read the option).
- probes_inside uses the limit in use for "the root is in the tables", and
  without the fifty-move rule a root move to a halfmove clock of 100 is
  probed by DTZ rather than taken as a draw, as root_probe does (line 1819).

With the defaults every output is what it was before, byte for byte.

The switch --evaluation=tables, added by fisher-b2e.2 on 2026-12-05 by an
author who implements none of fisher-b2e.4 (fisher-r6y D162), scores every
position this script scored by its material by PeSTO's evaluation instead,
for the side to move: at the horizon and, past it, in standing pat. It reads
the tables through ../../piece-square-tables/pesto.py
(verification/expectations/piece-square-tables/README.md). It may stand anywhere among the
arguments, and combines with the other switches. --evaluation=material, the
default, keeps the output what it was before, byte for byte. A script that
imports this module sets EVALUATION = "tables" instead.
"""

from pathlib import Path
import sys

import chess
import chess.syzygy

VALUES = {
    chess.PAWN: 100,
    chess.KNIGHT: 300,
    chess.BISHOP: 300,
    chess.ROOK: 500,
    chess.QUEEN: 900,
    chess.KING: 0,
}
MATE = 1_000_000
# Stockfish 19's TB_CP (uci.cpp line 567): a win the table gives at ply p is
# written as cp 20000 - p.
TB = 20_000


class Tables:
    """The tables of some directories, the largest number of pieces, and the
    three options of D155 (SyzygyProbeDepth, Syzygy50MoveRule and
    SyzygyProbeLimit), at Stockfish 19's defaults unless given."""

    def __init__(self, directories, dtz=True, probe_depth=1, rule50=True, limit=7):
        self.largest = 0
        self.probes = 0
        self.rule50 = rule50
        self.tablebase = chess.syzygy.Tablebase()
        for directory in directories:
            self.tablebase.add_directory(str(directory), load_dtz=dtz)
            for path in Path(directory).iterdir():
                if path.suffix == ".rtbw":
                    self.largest = max(self.largest, len(path.stem) - 1)
        # Tablebases::rank_root_moves, tbprobe.cpp lines 1916 to 1927.
        self.cardinality = min(limit, self.largest)
        self.probe_depth = 0 if limit > self.largest else probe_depth

    def may_probe(self, board, remaining=1):
        """search.cpp lines 923 to 929, at a position that is not the root,
        with `remaining` plies of depth (at least 1: nothing is probed at the
        horizon)."""
        pieces = len(board.piece_map())
        if self.cardinality == 0 or pieces > self.cardinality:
            return False
        if pieces == self.cardinality and remaining < self.probe_depth:
            return False
        return board.halfmove_clock == 0 and not board.castling_rights

    def wdl(self, board, remaining=1):
        """The WDL of a position that meets the conditions, or None."""
        if not self.may_probe(board, remaining):
            return None
        try:
            wdl = self.tablebase.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            return None
        self.probes += 1
        return wdl

    def bound(self, wdl, ply):
        """search.cpp lines 942 to 953 in fisher's units (D128): ("exact",
        score), ("lower", score) or ("upper", score). drawScore is 1 under
        Syzygy50MoveRule and 0 without it."""
        draw_score = 1 if self.rule50 else 0
        if wdl > draw_score:
            return "lower", TB - ply
        if wdl < -draw_score:
            return "upper", -(TB - ply)
        # VALUE_DRAW + 2 * wdl * drawScore internal units: 0, 1 or -1 here.
        return "exact", wdl * draw_score


NO_TABLES = Tables([])


def probes_inside(board, tables):
    """D137: whether the search probes below the root `board`, as Stockfish
    19's rank_root_moves decides (tbprobe.cpp lines 1904 to 1960).

    A root with more pieces than the largest table or a castling right is not
    in the tables (line 1932). Otherwise root_probe (lines 1790 to 1863) asks,
    for each root move, the WDL after a capture or pawn move, nothing after a
    draw by the fifty-move rule or repetition, and the DTZ after any other
    move. If every probe succeeds, nothing is probed below (line 1954). If one
    fails, root_probe_wdl (lines 1870 to 1902) asks the WDL after each move;
    if those succeed, probing stays on only when the best is above a draw, a
    win or a cursed win (tbScore VALUE_DRAW + 2, line 146)."""
    if len(board.piece_map()) > tables.cardinality or board.castling_rights:
        return True
    moves = list(board.legal_moves)

    def drawn(child):
        return (child.halfmove_clock >= 100 and not child.is_checkmate()) or child.is_repetition(3)

    def drawn_for_dtz(child):
        # root_probe, line 1819: (rule50 && pos.is_draw(1)) || pos.is_repetition(1).
        return (tables.rule50 and drawn(child)) or child.is_repetition(3)

    def dtz_ok(move):
        board.push(move)
        try:
            if board.halfmove_clock == 0:
                tables.tablebase.probe_wdl(board)
            elif not drawn_for_dtz(board):
                tables.tablebase.probe_dtz(board)
            return True
        except chess.syzygy.MissingTableError:
            return False
        finally:
            board.pop()

    if all(dtz_ok(move) for move in moves):
        return False
    best = None
    for move in moves:
        board.push(move)
        try:
            wdl = 0 if drawn(board) else -tables.tablebase.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            return True
        finally:
            board.pop()
        best = wdl if best is None else max(best, wdl)
    return best is not None and best > 0


def material(board):
    """Rule 2: the side to move's material minus the other color's."""
    total = 0
    for piece in board.piece_map().values():
        value = VALUES[piece.piece_type]
        total += value if piece.color == board.turn else -value
    return total


# The switch --evaluation=tables (fisher-b2e.2, fisher-r6y D162) scores a
# position by PeSTO's tables wherever it was scored by its material.
EVALUATION = "material"


def evaluation(board):
    """The material count, or with --evaluation=tables PeSTO's evaluation
    (../piece-square-tables/pesto.py), for the side to move."""
    if EVALUATION == "tables":
        return _pesto().evaluate(board)
    return material(board)


def _pesto():
    directory = str(Path(__file__).resolve().parents[2] / "piece-square-tables")
    if directory not in sys.path:
        sys.path.insert(0, directory)
    import pesto
    return pesto


def evaluation_switch(arguments):
    """Applies and removes --evaluation=material or --evaluation=tables."""
    global EVALUATION
    rest = []
    for argument in arguments:
        if argument.startswith("--evaluation"):
            # Exactly --evaluation=material or --evaluation=tables: a bare
            # --evaluation, or one spelled otherwise, is never read as a path.
            name, _, value = argument.partition("=")
            if name != "--evaluation" or value not in ("material", "tables"):
                raise SystemExit(f"{argument!r}: use --evaluation=material or --evaluation=tables")
            EVALUATION = value
        else:
            rest.append(argument)
    return rest


def draw_by_rule(board):
    """D119 at a position other than the root: True when it scores 0.

    verification/expectations/draws/reference.py's rule, without its count of
    checkmates at a clock of 100: a checkmate there is scored as one.
    """
    if board.is_repetition(3):
        return True
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return True
    return board.is_insufficient_material()


PAST_THE_HORIZON = False


def in_capture_group(board, move):
    """A capture, en passant included, or a promotion to a queen (D142)."""
    return board.is_capture(move) or move.promotion == chess.QUEEN


def past_the_horizon(board, ply):
    """D141, D142 and D151 at a position at the horizon or past it, never a
    draw by rule. Returns (score, variations) as negamax does. No table is
    probed here."""
    moves = list(board.legal_moves)
    if not moves:
        return (-(MATE - ply) if board.is_check() else 0), [[]]
    if board.is_check():
        best, variations = None, []
    else:
        best, variations = evaluation(board), [[]]
        moves = [move for move in moves if in_capture_group(board, move)]
    for move in moves:
        board.push(move)
        if draw_by_rule(board):
            child, below = 0, [[]]
        else:
            child, below = past_the_horizon(board, ply + 1)
        board.pop()
        child = -child
        if best is None or child > best:
            best = child
            variations = []
        # Standing pat keeps a tie: its variation, which ends here, stays the
        # only one.
        if child == best and variations != [[]] and len(variations) < 2:
            variations.extend([[move] + v for v in below][: 2 - len(variations)])
    return best, variations


def at_the_horizon(board, ply):
    """Step 2: the material, or with --past-the-horizon the rule past it."""
    if PAST_THE_HORIZON:
        return past_the_horizon(board, ply)
    return evaluation(board), [[]]


def negamax(board, remaining, ply, tables):
    """Returns (score, variations) for the side to move.

    variations is the list of principal variations reaching the score,
    capped at two: the caller only needs to know whether one is unique.
    """
    if draw_by_rule(board):
        return 0, [[]]
    if remaining == 0:
        return at_the_horizon(board, ply)
    lower = upper = None
    wdl = tables.wdl(board, remaining)
    if wdl is not None:
        kind, bound = tables.bound(wdl, ply)
        if kind == "lower":
            lower = bound
        elif kind == "upper":
            upper = bound
        else:
            # A draw, a cursed win or a blessed loss: 0, 1 or -1, exact.
            return bound, [[]]
    moves = list(board.legal_moves)
    if not moves:
        score = -(MATE - ply) if board.is_check() else 0
        variations = [[]]
    else:
        score = None
        variations = []
        for move in moves:
            board.push(move)
            child, below = negamax(board, remaining - 1, ply + 1, tables)
            board.pop()
            child = -child
            if score is None or child > score:
                score = child
                variations = []
            if child == score and len(variations) < 2:
                variations.extend([[move] + v for v in below][: 2 - len(variations)])
    if lower is not None and score <= lower:
        return lower, [[]]
    if upper is not None and score >= upper:
        return upper, [[]]
    return score, variations


def uci_score(score):
    """Rule 10 and the glossary's mate distance, in UCI moves."""
    if score > MATE - 1000:
        return f"mate {(MATE - score + 1) // 2}"
    if score < -(MATE - 1000):
        return f"mate -{(MATE + score) // 2}"
    return f"cp {score}"


def root_scores(board, depth, tables=NO_TABLES):
    """Every root move at one depth: (score, move, unique variation or None),
    best first, keeping the legal order among equal scores."""
    if not probes_inside(board, tables):
        tables = NO_TABLES
    results = []
    for move in list(board.legal_moves):
        board.push(move)
        score, below = negamax(board, depth - 1, 1, tables)
        board.pop()
        unique = [move] + below[0] if len(below) == 1 else None
        results.append((-score, move, unique))
    results.sort(key=lambda r: -r[0])
    return results


def options_text(tables):
    """The options in use, printed only when one was given."""
    return (f"; limit in use {tables.cardinality}, probe depth in use {tables.probe_depth}, "
            f"Syzygy50MoveRule {'true' if tables.rule50 else 'false'}")


def main():
    global PAST_THE_HORIZON
    arguments = evaluation_switch(sys.argv[1:])
    if arguments[:1] == ["--past-the-horizon"]:
        PAST_THE_HORIZON = True
        arguments = arguments[1:]
    dtz = arguments[:1] != ["--wdl-only"]
    if not dtz:
        arguments = arguments[1:]
    settings = {}
    while arguments[:1] in (["--probe-depth"], ["--no-rule50"], ["--limit"]):
        if arguments[0] == "--no-rule50":
            settings["rule50"] = False
            arguments = arguments[1:]
        else:
            settings[arguments[0][2:].replace("-", "_")] = int(arguments[1])
            arguments = arguments[2:]
    fen, depth, directories = arguments[0], int(arguments[1]), arguments[2:]
    board = chess.Board(fen)
    tables = Tables(directories, dtz, **settings)
    print(f"python-chess {chess.__version__}")
    print(f"root {board.fen()}")
    print(f"tables {' '.join(directories) if directories else '(none)'}, up to {tables.largest} pieces"
          f"{'' if dtz else ', WDL only'}; probing below the root: {probes_inside(board, tables)}"
          f"{'; past the horizon' if PAST_THE_HORIZON else ''}"
          f"{options_text(tables) if settings else ''}")
    for d in range(1, depth + 1):
        print(f"depth {d}")
        for score, move, unique in root_scores(board, d, tables):
            pv = " ".join(m.uci() for m in unique) if unique else "{pv}"
            print(f"    {move.uci()} {uci_score(score)} pv {pv}")
    print(f"probes {tables.probes}")


if __name__ == "__main__":
    main()

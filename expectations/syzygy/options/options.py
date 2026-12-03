"""The expected values for SyzygyProbeDepth, Syzygy50MoveRule and
SyzygyProbeLimit (fisher-a2q.10, fisher-a2q.11, fisher-a2q.12).

Written on 2026-12-03 by the stager of those tickets, who implements none of
them (fisher-r6y D159), on python-chess 1.11.2. Nothing here comes from
fisher. The rules are Stockfish 19's, read at tag sf_19 (revision
edb0d9db6731067ec50ce619ff372b463bc4dd5d): the probe of search.cpp lines 922
to 953, Tablebases::rank_root_moves, root_probe and root_probe_wdl
(src/syzygy/tbprobe.cpp lines 1790 to 1960), as README.md gives them. The
scores of every search come from ../search/reference.py, plain minimax with
the draws by rule (D119) and the tables (D128, D137), given the options.

Commands, run from this directory:

    python3 -I options.py positions PROBE
        Checks the committed KRBvKR pair against its published sha256, then
        probes every chosen root and every position after each of its root
        moves with python-chess and with the shakmaty-syzygy probe PROBE
        (../shakmaty-probe), the two witnesses of D131. Stops if they
        disagree; otherwise writes positions.tsv and root-moves.tsv.

    python3 -I options.py sessions [--past-the-horizon]
        Writes the search sessions of uci/ (or past-the-horizon/uci/ for a
        search that looks past the horizon, fisher-esh.5), root-scores.tsv
        and reference.txt (or their namesakes under past-the-horizon/), and
        the defaults sessions of uci/defaults/. Every command checks what it
        writes and writes nothing when a check fails.
"""

from pathlib import Path
import hashlib
import re
import subprocess
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
sys.path.insert(0, str(HERE.parent / "search"))
import reference  # noqa: E402

COMMITTED = "test-data/syzygy"
CURSED = "test-data/syzygy/cursed-win"
# The pair of D158 and its published sha256 (test-data/syzygy/download.tsv,
# and https://tablebase.lichess.ovh/tables/standard/sha256).
PAIR = {
    "KRBvKR.rtbw": (2035280, "6343cff1ca9d4026aed57ede37ebd29004d11c9d8ec932351b04b4e8018ce8b9"),
    "KRBvKR.rtbz": (575440, "e6ee6691bde20eceedd44b26adab5b3328d9ca758153693775b65d3a51ae11cb"),
}

PATHS = {
    "committed": (COMMITTED, [COMMITTED]),
    "cursed": (f"{COMMITTED}:{CURSED}", [COMMITTED, CURSED]),
}
FOUND = {
    "committed": "< info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).",
    "cursed": "< info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man).",
}

DEFAULTS = {"probe_depth": 1, "rule50": True, "limit": 7}
OPTION_NAMES = {
    "probe_depth": "SyzygyProbeDepth",
    "rule50": "Syzygy50MoveRule",
    "limit": "SyzygyProbeLimit",
}

# The roots, each with the reason it was chosen.
WON_CAPTURE = "8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1"
WON_CAPTURE_CASTLING = "4k3/8/8/8/8/8/7p/4K2R w K - 0 1"
RANKED_3 = "8/8/2p5/8/8/8/k7/4K3 b - - 0 1"
RANKED_4 = "8/8/8/6K1/1Nk5/4p3/8/8 b - - 0 1"
CURSED_CAPTURE = "8/3B2R1/8/6n1/2r5/4K3/8/6k1 w - - 0 1"
BLESSED_CAPTURE = "8/3B4/8/1R6/5N2/5r2/3K4/5k2 b - - 0 1"
CURSED_ROOT = "8/3B4/8/1R6/5r2/8/3K4/5k2 w - - 0 1"
BLESSED_ROOT = "8/3B4/8/1R6/5r2/4K3/8/5k2 b - - 0 1"
FIFTY_MOVES = "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 99 80"

# The roots positions.tsv records, with both witnesses' results.
CHOSEN = [
    ("cursed-root", CURSED_ROOT),
    ("blessed-root", BLESSED_ROOT),
    ("cursed-capture", CURSED_CAPTURE),
    ("blessed-capture", BLESSED_CAPTURE),
]

# The search sessions: name, root, depth, path, options other than the
# defaults, MultiPV "best" or "all", and what the session pins. root-scores.tsv
# goes on to SCORED_DEPTH where that is deeper than the session.
SESSIONS = [
    ("probe-depth-2", WON_CAPTURE, 4, "committed", {"probe_depth": 2, "limit": 4}, "best", """
won-capture of ../search/README.md with SyzygyProbeLimit 4, the largest
table loaded, so the probe depth in use is SyzygyProbeDepth's 2 (D159:
Stockfish's rank_root_moves keeps it when the limit does not exceed the
largest table). d4e5 (Kxe5) leaves 4 pieces, the limit in use, so the
position after it is probed only with at least 2 plies of depth below it:
from depth 3, not at depth 2, where won-capture.uci scores it cp 19999 and
here the search below it gives cp 100 to d4e3. Nothing is probed within
depth 2, so tbhits is 0 there.
"""),
    ("probe-depth-3-fewer-pieces", WON_CAPTURE_CASTLING, 4, "committed", {"probe_depth": 3, "limit": 4}, "best", """
won-capture-castling of ../search/README.md, 4 pieces with a castling right,
with SyzygyProbeLimit 4 and SyzygyProbeDepth 3. h1h2 (Rxh2) leaves 3
pieces, fewer than the limit in use, so the probe depth does not apply to
it (search.cpp line 928: piecesCount < cardinality): it is probed with a
ply of depth below it, cp 19999 from depth 2, as in
won-capture-castling.uci.
"""),
    ("probe-depth-2-limit-above", WON_CAPTURE, 4, "committed", {"probe_depth": 2}, "best", """
won-capture with SyzygyProbeDepth 2 and the default SyzygyProbeLimit 7, which
exceeds the largest table loaded (4 pieces): Stockfish's rank_root_moves then
sets the probe depth to 0 (tbprobe.cpp lines 1923 to 1927), so every record
is won-capture.uci's.
"""),
    ("limit-3", WON_CAPTURE, 2, "committed", {"limit": 3}, "best", """
won-capture with SyzygyProbeLimit 3: the position after d4e5 (Kxe5), 4
pieces, is above the limit and never probed, though a table holds it, so at
depth 2 d4e3 is chosen at cp 300, where won-capture.uci chooses d4e5 at cp
19999. The session stops at depth 2: from depth 3 a 3-piece position the
search may or may not reach is probed, so tbhits is neither surely 0 nor
surely positive. root-scores.tsv goes on to depth 4 for the tests of search.
"""),
    ("limit-0", WON_CAPTURE, 4, "committed", {"limit": 0}, "best", """
won-capture with SyzygyProbeLimit 0, sent before the path: every probe is
off, inside the search and at the root, while the tables stay loaded (D159).
The Found line is still sent, tbhits is still written (tables are loaded,
D130) and is 0 at every depth, and every score is won-capture-no-path.uci's.
"""),
    ("limit-0-ranked-root", RANKED_3, 3, "committed", {"limit": 0}, "best", """
random-3:320 of ../search/root-ranks.tsv, a won root the tables rank (D154
scores it cp 20000 there), with SyzygyProbeLimit 0: the root is not ranked,
every root move is searched, and the scores are by material.
"""),
    ("limit-3-ranked-root", RANKED_4, 3, "committed", {"limit": 3}, "best", """
random-4:136 of ../search/root-ranks.tsv, a 4-piece won root the tables rank,
with SyzygyProbeLimit 3: the root has more pieces than the limit, so it is
not ranked (no cp 20000 of D154), every root move is searched, and the
position after c4b4 (Kxb4), 3 pieces, is probed inside the search: the win
at ply 1, cp 19999, from depth 2.
"""),
    ("cursed-capture", CURSED_CAPTURE, 3, "cursed", {}, "best", """
White to move with king, rook and bishop against king, rook and knight: 6
pieces, outside the tables. g7g5 (Rxg5) leaves KRBvKR with Black to move, a
blessed loss for Black in the committed 5-piece pair (D158): a cursed win
for White. With the default Syzygy50MoveRule it scores cp 1 from depth 2
(D128), and at depth 3 e3d3 scores more by material.
"""),
    ("cursed-capture-rule-off", CURSED_CAPTURE, 3, "cursed", {"rule50": False}, "best", """
cursed-capture.uci with Syzygy50MoveRule false: the cursed win counts as a
win (Stockfish's drawScore 0, search.cpp line 942), so g7g5 scores cp 19999,
the win at ply 1, from depth 2 and is chosen at depth 3.
"""),
    ("blessed-capture", BLESSED_CAPTURE, 3, "cursed", {}, "best", """
Black to move with king and rook against king, rook, bishop and knight: 6
pieces, outside the tables. f3f4 (Rxf4) leaves KRBvKR with White to move,
the cursed win of ../../../test-data/syzygy/cursed-win/README.md's
published position: a blessed loss for Black. With the default
Syzygy50MoveRule it scores cp -1 from depth 2 (D128) and is chosen.
"""),
    ("blessed-capture-rule-off", BLESSED_CAPTURE, 3, "cursed", {"rule50": False}, "best", """
blessed-capture.uci with Syzygy50MoveRule false: the blessed loss counts as
a loss, cp -19999 at ply 1 from depth 2, and another move is chosen.
"""),
    ("fifty-moves-rule-off", FIFTY_MOVES, 3, "committed", {"rule50": False}, "all", """
The root of ../../uci/draws/fifty-moves.uci, at a halfmove clock of 99, with
the tables and Syzygy50MoveRule false. Every root move but c1c2 (Rxc2)
reaches a halfmove clock of 100 and scores 0: the fifty-move draw by rule is
unchanged without the rule in the tables (D119, D159; Stockfish's
Position::is_draw does not read the option). c1c2 leaves 4 pieces, a win in
the table: cp 19999 from depth 2.
"""),
]

# The roots the tables rank (D154): name, root, depth, options other than
# the defaults, and what the session pins.
RANKED_SESSIONS = [
    ("cursed-root", CURSED_ROOT, 2, {}, """
The cursed win of the published longest-win list for KRBvKR
(../../../test-data/syzygy/cursed-win/README.md), White to move: the tables
rank its root moves by DTZ (D128, D137). Only d2e3 keeps the cursed win; it
is the move of the best rank and the move searched, and D154 scores it cp 1.
"""),
    ("cursed-root-rule-off", CURSED_ROOT, 2, {"rule50": False}, """
cursed-root.uci with Syzygy50MoveRule false: root_probe's bound is 1, so
d2e3's rank, which is unchanged, scores as a win, cp 20000 (D154, D159).
"""),
    ("blessed-root", BLESSED_ROOT, 2, {}, """
The position after d2e3 in cursed-root.uci, Black to move: a blessed loss.
The tables rank its root moves by DTZ and D154 scores the best of them cp -1.
"""),
    ("blessed-root-rule-off", BLESSED_ROOT, 2, {"rule50": False}, """
blessed-root.uci with Syzygy50MoveRule false: the same move of the best rank
scores as a loss, cp -20000 (D154, D159).
"""),
]

SCORED_DEPTH = {"limit-3": 4}

TBHITS_POSITIVE = "{tbhits}"
TBHITS_NONE = "0"
INFO = (
    "< info depth {d} multipv {k} score {s} nodes {{nodes}} nps {{nps}}"
    " tbhits {tbhits} time {{time}} pv {pv}"
)
SOURCE = (
    "# Written by the stager of fisher-a2q.10 to fisher-a2q.12 on 2026-12-03 "
    f"with options.py on python-chess {chess.__version__}.\n"
)
PAST_SOURCE = (
    "# Written by the stager of fisher-a2q.10 to fisher-a2q.12 on 2026-12-03 "
    f"with options.py sessions --past-the-horizon on python-chess {chess.__version__}.\n"
)

COMMON = """
Run from the repository root. Staged for fisher-a2q.10 to fisher-a2q.12
(fisher-r6y D155 to D159); see README.md. The option lines are D155's; an
option fisher does not declare yet is ignored, so this session fails today.
Scores: ../search/reference.py with the options (README.md, The rules),
plain minimax with the draws of D119 and the tables of D128 and D137
probed by python-chess 1.11.2; its output is in reference.txt. The
reference in the tests of search, probing by shakmaty-syzygy 0.28.1, gives
every score of root-scores.tsv.
MultiPV 1 unless said: the best variation alone, its score literal because
no remembered score can change it (../search/README.md, Remembered scores;
options.py counts a position probed on one path and not on another,
including where its remaining depth decides). The pv and bestmove are
literal where one root move holds the best score whatever is remembered and
one variation reaches it, and {pv} and {legal} otherwise. tbhits is 0 where
no position the search can reach is probed, and {tbhits} where a root move
enters a probed table position. {nodes} at every depth.
Produced by options.py sessions; do not edit by hand.
"""

RANKED_COMMON = """
Run from the repository root. Staged for fisher-a2q.10 to fisher-a2q.12
(fisher-r6y D155 to D159); see README.md.
At a root the tables rank, fisher searches only the moves of the best rank
and reports each one's table score (D154): Stockfish 19's root_probe
(tbprobe.cpp lines 1790 to 1863) with rule50 as set, in fisher's units
(cp 20000 for a win, 1 for a cursed win, 0, -1, -20000). The ranks and
scores are in root-moves.tsv, from both witnesses. The variation is
searched below the root with nothing probed (D137) and is left open ({pv});
tbhits counts the ranked root moves (D154, search.cpp line 2282), so it is
{tbhits}.
Produced by options.py sessions; do not edit by hand.
"""

PAST_PREFACE = """
Successor of ../../uci/{name} for a search that looks past the horizon
(fisher-esh.5, fisher-r6y D141 to D143, D151): staged with it, to replace it
if fisher-esh.5 has landed when fisher-a2q.10 to fisher-a2q.12 are
activated. No table is probed at the horizon or past it (D142).
"""


# The headers name files relative to this directory; a session lies one or
# more directories below it, so each path is moved down to where it lies.
PATH = re.compile(r"(?<![\w/.])((?:\.\./)+|(?=(?:README\.md|reference\.txt|root-scores\.tsv|"
                  r"root-moves\.tsv|positions\.tsv)\b))")


def relocate(text, levels):
    return PATH.sub(lambda m: "../" * levels + m.group(1), text)


# Past the horizon (fisher-esh.5) the sessions whose story changes say so.
PAST_HEADERS = {
    "probe-depth-2": """
won-capture with SyzygyProbeLimit 4 and SyzygyProbeDepth 2, as in
../../uci/probe-depth-2.uci. d4e5 (Kxe5) leaves 4 pieces, the limit in use,
and is probed only with 2 plies of depth below it: from depth 3 (cp 19999).
At depths 1 and 2 nothing is probed and past the horizon the best scores
are cp 300 and cp 400, by material after the exchanges D142 tries.
""",
    "probe-depth-2-limit-above": """
won-capture with SyzygyProbeDepth 2 and the default SyzygyProbeLimit 7,
which exceeds the largest table loaded: the probe depth in use is 0, and
every record is that of the successor of won-capture.uci past the horizon
(../../../../past-the-horizon/syzygy/uci/won-capture.uci).
""",
    "limit-3": """
won-capture with SyzygyProbeLimit 3: the position after d4e5 (Kxe5), 4
pieces, is never probed. At depth 2 f2d3 is chosen at cp 400, where the
successor of won-capture.uci past the horizon chooses d4e5 at cp 19999. The
session stops at depth 2, as ../../uci/limit-3.uci does.
""",
    "limit-0": """
won-capture with SyzygyProbeLimit 0, sent before the path: nothing is
probed, the Found line is still sent, tbhits is 0 at every depth, and every
score is that of no path past the horizon.
""",
    "cursed-capture": """
The root of ../../uci/cursed-capture.uci. g7g5 (Rxg5) enters a cursed win
for White in the committed pair: cp 1 from depth 2, with the default
Syzygy50MoveRule. Past the horizon e3d3 no longer wins material at depth 3,
so g7g5 is chosen there too.
""",
    "cursed-capture-rule-off": """
../../uci/cursed-capture-rule-off.uci past the horizon: g7g5 scores cp
19999 from depth 2 and is chosen. At depth 1 several moves share cp 300.
""",
    "blessed-capture-rule-off": """
../../uci/blessed-capture-rule-off.uci past the horizon: f3f4 (Rxf4) scores
cp -19999 from depth 2, and the best of the other moves is cp -600 at
depths 2 and 3, shared by several.
""",
}


def comment(text):
    return "".join(f"# {line}\n" if line else "#\n" for line in text.strip("\n").split("\n"))


def option_commands(options):
    """The setoption commands of the options other than the defaults, in
    D155's order."""
    out = []
    for key in ("probe_depth", "rule50", "limit"):
        if key in options:
            value = options[key]
            text = ("true" if value else "false") if key == "rule50" else str(value)
            out.append(f"> setoption name {OPTION_NAMES[key]} value {text}")
    return out


def tables_for(path, options, dtz=True):
    settings = dict(DEFAULTS)
    settings.update(options)
    directories = [ROOT / d for d in PATHS[path][1]]
    return reference.Tables(directories, dtz, **settings)


# Remembered scores, as ../search/search.py counts them, with the options:
# a position is "mixed" when the search probes it on one path and not on
# another, which now also depends on the remaining depth (SyzygyProbeDepth).

def tree_keys(board, remaining, tables, seen):
    for move in list(board.legal_moves):
        board.push(move)
        drawn = reference.draw_by_rule(board)
        if remaining > 1:
            probed = tables.may_probe(board, remaining - 1)
            seen.setdefault(board._transposition_key(), set()).add((drawn, probed))
        if not drawn and remaining > 1:
            tree_keys(board, remaining - 1, tables, seen)
        board.pop()


def below_root(board, tables):
    return tables if reference.probes_inside(board, tables) else reference.NO_TABLES


def mixed_keys(board, depth, tables):
    seen = {}
    tree_keys(board, depth, below_root(board, tables), seen)
    mixed = {key for key, v in seen.items() if len({p for _, p in v}) > 1}
    drawn = sum(1 for v in seen.values() if len({d for d, _ in v}) > 1)
    return mixed, seen, drawn


def interval(board, remaining, ply, tables, mixed):
    if reference.draw_by_rule(board):
        return 0, 0
    if remaining == 0:
        m, _ = reference.at_the_horizon(board, ply)
        return m, m
    if board._transposition_key() in mixed:
        options = [scored_interval(board, remaining, ply, tables, mixed, probe)
                   for probe in (True, False)]
        return min(o[0] for o in options), max(o[1] for o in options)
    return scored_interval(board, remaining, ply, tables, mixed,
                           tables.may_probe(board, remaining))


def scored_interval(board, remaining, ply, tables, mixed, probe):
    lower = upper = None
    if probe and tables.cardinality:
        try:
            wdl = tables.tablebase.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            wdl = None
        if wdl is not None:
            kind, bound = tables.bound(wdl, ply)
            if kind == "exact":
                return bound, bound
            if kind == "lower":
                lower = bound
            else:
                upper = bound
    moves = list(board.legal_moves)
    if not moves:
        score = -(reference.MATE - ply) if board.is_check() else 0
        low = high = score
    else:
        low = high = None
        for move in moves:
            board.push(move)
            child_low, child_high = interval(board, remaining - 1, ply + 1, tables, mixed)
            board.pop()
            low = -child_high if low is None else max(low, -child_high)
            high = -child_low if high is None else max(high, -child_low)
    if lower is not None:
        low, high = max(low, lower), max(high, lower)
    if upper is not None:
        low, high = min(low, upper), min(high, upper)
    return low, high


def root_intervals(board, depth, tables, mixed):
    tables = below_root(board, tables)
    out = {}
    for move in list(board.legal_moves):
        board.push(move)
        low, high = interval(board, depth - 1, 1, tables, mixed)
        board.pop()
        out[move] = (-high, -low)
    return out


def root_move_probed(board, tables, depth):
    """Whether a root move reaches a position the search must probe at this
    depth: every search visits each root move, so it probes that position
    when the options allow it with depth - 1 plies below it."""
    if depth < 2 or not reference.probes_inside(board, tables):
        return False
    for move in list(board.legal_moves):
        board.push(move)
        try:
            counted = tables.probes
            held = not reference.draw_by_rule(board) and tables.wdl(board, depth - 1) is not None
            tables.probes = counted
            if held:
                return True
        finally:
            board.pop()
    return False


def tbhits_token(board, depth, tables, probes):
    if root_move_probed(board, tables, depth):
        return TBHITS_POSITIVE
    if probes == 0:
        return TBHITS_NONE
    raise SystemExit(f"{board.fen()} at depth {depth}: tbhits is neither surely positive "
                     "nor 0; nothing written")


# The root ranking of D154 with the options: Stockfish 19's rank_root_moves,
# root_probe and root_probe_wdl (tbprobe.cpp lines 1790 to 1960).

MAX_DTZ = 1 << 18
WDL_TO_RANK = {-2: -MAX_DTZ, -1: -MAX_DTZ + 101, 0: 0, 1: MAX_DTZ - 101, 2: MAX_DTZ}
# WDL_to_value (line 145) in fisher's units (D128, D154).
WDL_TO_SCORE = {-2: -20000, -1: -1, 0: 0, 1: 1, 2: 20000}


def dtz_before_zeroing(wdl):
    return {2: 1, 1: 101, 0: 0, -1: -101, -2: -1}[wdl]


def drawn_at_ply_one(child):
    """Stockfish's is_draw(1) after a root move, with no earlier positions:
    a halfmove clock of 100 or more without checkmate."""
    return child.halfmove_clock >= 100 and not child.is_checkmate()


def rank_root(board, probe, rule50):
    """Each root move's (rank, D154 score) and how the root was ranked
    ("dtz" or "wdl"), or None when it is not. `probe(child)` gives the
    child's (WDL, DTZ), either None when no table holds it."""
    cnt50 = board.halfmove_clock
    moves = list(board.legal_moves)
    bound = MAX_DTZ // 2 - 100 if rule50 else 1
    ranked = {}
    for move in moves:
        board.push(move)
        child = board.copy()
        board.pop()
        wdl, dtz = probe(child)
        if child.halfmove_clock == 0:
            if wdl is None:
                ranked = None
                break
            value = dtz_before_zeroing(-wdl)
        elif rule50 and drawn_at_ply_one(child):
            value = 0
        else:
            if dtz is None:
                ranked = None
                break
            value = -dtz
            value = value + 1 if value > 0 else value - 1 if value < 0 else 0
        if child.is_check() and value == 2 and not any(child.legal_moves):
            value = 1
        if value > 0:
            r = (MAX_DTZ - 0 if value + cnt50 <= 99 else MAX_DTZ // 2 - (value + cnt50))
        elif value < 0:
            r = (-MAX_DTZ if -value * 2 + cnt50 < 100 else -MAX_DTZ // 2 + (-value + cnt50))
        else:
            r = 0
        score = (20000 if r >= bound else 1 if r > 0 else 0 if r == 0
                 else -1 if r > -bound else -20000)
        ranked[move] = (r, score)
    if ranked is not None:
        return ranked, "dtz"
    ranked = {}
    for move in moves:
        board.push(move)
        child = board.copy()
        board.pop()
        wdl, _ = probe(child)
        if drawn_at_ply_one(child):
            value = 0
        elif wdl is None:
            return None, None
        else:
            value = -wdl
        shown = value if rule50 else (2 if value > 0 else -2 if value < 0 else 0)
        ranked[move] = (WDL_TO_RANK[value], WDL_TO_SCORE[shown])
    return ranked, "wdl"


def python_probe(tablebase):
    def probe(child):
        try:
            wdl = tablebase.probe_wdl(child)
        except chess.syzygy.MissingTableError:
            return None, None
        try:
            dtz = tablebase.probe_dtz(child)
        except chess.syzygy.MissingTableError:
            dtz = None
        return wdl, dtz
    return probe


def check_pair():
    for name, (size, digest) in PAIR.items():
        data = (ROOT / CURSED / name).read_bytes()
        if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
            raise SystemExit(f"{CURSED}/{name} does not match its published size and sha256")


def witness_rows(probe_binary, fens):
    """shakmaty-syzygy's WDL and DTZ for each FEN, as the probe prints them."""
    directories = [str(ROOT / d) for d in PATHS["cursed"][1]]
    result = subprocess.run([probe_binary, *directories], input="\n".join(fens) + "\n",
                            capture_output=True, text=True, check=True)
    rows = {}
    for line in result.stdout.splitlines():
        fen, wdl, dtz = line.split("\t")
        rows[fen] = (None if wdl.startswith("error") else int(wdl),
                     None if dtz.startswith("error") else int(dtz))
    return rows


def command_positions(probe_binary):
    check_pair()
    tablebase = chess.syzygy.Tablebase()
    for directory in PATHS["cursed"][1]:
        tablebase.add_directory(str(ROOT / directory))
    python = python_probe(tablebase)
    fens = []
    for _, fen in CHOSEN:
        board = chess.Board(fen)
        fens.append(board.fen())
        for move in list(board.legal_moves):
            board.push(move)
            fens.append(board.fen())
            board.pop()
    shakmaty = witness_rows(probe_binary, fens)
    for fen in fens:
        ours = python(chess.Board(fen))
        if shakmaty.get(fen) != ours:
            raise SystemExit(f"{fen}: python-chess gives {ours}, shakmaty-syzygy "
                             f"{shakmaty.get(fen)}; nothing written")
    positions = [
        "# The chosen roots of options.py in the committed KRBvKR pair (D158), with",
        "# both witnesses' results: python-chess 1.11.2's chess.syzygy and",
        "# shakmaty-syzygy 0.28.1 (../shakmaty-probe), which agree on every root and",
        "# every position after a root move (root-moves.tsv). Fields split at tabs:",
        "# id, FEN, WDL (2 win, 1 cursed win, 0 draw, -1 blessed loss, -2 loss, for",
        "# the side to move, as if the halfmove clock were 0), DTZ, and the",
        "# KRBvKR position the root's capture enters, or - for a root in KRBvKR. A",
        "# 6-piece root is in no table: its WDL and DTZ are -.",
        SOURCE.rstrip("\n"),
        "id\tfen\twdl\tdtz\tenters",
    ]
    moves = [
        "# Every root move of positions.tsv: the WDL and DTZ of the position after",
        "# it from both witnesses (equal), and, for the roots the tables hold, its",
        "# rank and D154 score from Stockfish 19's root_probe with Syzygy50MoveRule",
        "# true and false (README.md, The root ranking). Fields split at tabs: id,",
        "# move, child WDL, child DTZ, by (dtz or wdl), rank, score with the rule,",
        "# score without it; - where the root is outside the tables.",
        SOURCE.rstrip("\n"),
        "id\tmove\tchild-wdl\tchild-dtz\tby\trank\tscore-rule50\tscore-no-rule50",
    ]
    for name, fen in CHOSEN:
        board = chess.Board(fen)
        wdl, dtz = python(board)
        enters = "-"
        if len(board.piece_map()) == 6:
            for move in board.legal_moves:
                if board.is_capture(move):
                    board.push(move)
                    enters = f"{move.uci()} {board.fen()} wdl {python(board)[0]}"
                    board.pop()
        positions.append("\t".join([name, fen, "-" if wdl is None else str(wdl),
                                     "-" if dtz is None else str(dtz), enters]))
        on = off = (None, None)
        if len(board.piece_map()) <= 5:
            on = rank_root(board, python, True)
            off = rank_root(board, python, False)
            witnessed = (rank_root(board, lambda c: shakmaty[c.fen()], True),
                         rank_root(board, lambda c: shakmaty[c.fen()], False))
            if witnessed != (on, off):
                raise SystemExit(f"{name}: the ranks differ between the witnesses; nothing written")
            if on[1] != "dtz" or off[1] != "dtz":
                raise SystemExit(f"{name}: not ranked by DTZ; nothing written")
            if [m for m in on[0] if on[0][m][0] != off[0][m][0]]:
                raise SystemExit(f"{name}: Syzygy50MoveRule changed a rank; nothing written")
        for move in list(board.legal_moves):
            board.push(move)
            child_wdl, child_dtz = python(board)
            board.pop()
            if on[0] is None:
                rest = ["-", "-", "-", "-"]
            else:
                rest = [on[1], str(on[0][move][0]), str(on[0][move][1]), str(off[0][move][1])]
            moves.append("\t".join([name, move.uci(), str(child_wdl), str(child_dtz), *rest]))
    expected = {"cursed-root": 1, "blessed-root": -1}
    for name, fen in CHOSEN:
        wdl = python(chess.Board(fen))[0]
        if name in expected and wdl != expected[name]:
            raise SystemExit(f"{name} has WDL {wdl}; nothing written")
    (HERE / "positions.tsv").write_text("\n".join(positions) + "\n")
    (HERE / "root-moves.tsv").write_text("\n".join(moves) + "\n")
    print(f"positions.tsv: {len(CHOSEN)} roots; root-moves.tsv: "
          f"{sum(1 for m in moves if not m.startswith('#')) - 1} root moves")


def literal_slots(results):
    slots = []
    for score, move, unique in results:
        tied = sum(1 for s, _, _ in results if s == score) > 1
        pv = " ".join(m.uci() for m in unique) if unique and not tied else "{pv}"
        slots.append((score, pv, move))
    return slots


def search_session(name, fen, depth, path, options, shown, past, text, scores):
    board = chess.Board(fen)
    tables = tables_for(path, options)
    mixed, seen, drawn = mixed_keys(board, depth, tables)
    if drawn:
        raise SystemExit(f"{name}: a position is drawn on one path and not another; nothing written")
    multipv = board.legal_moves.count() if shown == "all" else 1
    settings = ", ".join(f"{OPTION_NAMES[k]} {v}" for k, v in options.items()) or "defaults"
    text.append(f"session {name}\nroot {board.fen()}\npath {PATHS[path][0]}; {settings}; "
                f"limit in use {tables.cardinality}, probe depth in use {tables.probe_depth}; "
                f"probing below the root: {reference.probes_inside(board, tables)}")
    text.append(f"legal root moves {board.legal_moves.count()}; positions in the tree: "
                f"{len(seen)}; probed on one path and not another: {len(mixed)}")
    session = [f"> setoption name MultiPV value {multipv}"]
    sends = option_commands(options)
    path_commands = [f"> setoption name SyzygyPath value {PATHS[path][0]}", FOUND[path]]
    # limit-0 sends the limit before the path: the Found line still comes.
    session += (sends + path_commands) if name == "limit-0" else (path_commands + sends)
    session += [f"> position fen {fen}", f"> go depth {depth}"]
    best = "{legal}"
    for d in range(1, max(depth, SCORED_DEPTH.get(name, depth)) + 1):
        before = tables.probes
        results = reference.root_scores(board, d, tables)
        probes = tables.probes - before
        if d > depth:
            mixed_deeper, _, _ = mixed_keys(board, d, tables)
            ranges = root_intervals(board, d, tables, mixed_deeper)
            text.append(f"depth {d} (root-scores.tsv only); probes {probes}")
        else:
            tbhits = tbhits_token(board, d, tables, probes)
            ranges = root_intervals(board, d, tables, mixed)
            text.append(f"depth {d}; probes {probes}; tbhits {tbhits}")
        slots = literal_slots(results)
        for k, (score, pv, move) in enumerate(slots, 1):
            low, high = ranges[move]
            if not low <= score <= high:
                raise SystemExit(f"{name} depth {d} {move}: {score} outside [{low}, {high}]")
            robust = "yes" if low == high else "no"
            unique = results[k - 1][2]
            full = " ".join(m.uci() for m in unique) if unique else "{pv}"
            note = "" if robust == "yes" else (
                f" (a remembered score could give {reference.uci_score(low)}"
                f" to {reference.uci_score(high)})")
            text.append(f"    {k:2} {move.uci()} {reference.uci_score(score)} pv {full}{note}")
            scores.append("\t".join([name, fen, PATHS[path][0], options_label(options), str(d),
                                     move.uci(), reference.uci_score(score), full, robust]))
        if d > depth:
            continue
        top_score, top_move, top_unique = results[0]
        others = [ranges[m][1] for _, m, _ in results[1:]]
        held = ranges[top_move] == (top_score, top_score) and all(h < top_score for h in others)
        if shown == "all":
            if any(lo != hi for lo, hi in ranges.values()):
                raise SystemExit(f"{name} depth {d}: a root move's score is not robust")
            for k, (score, pv, move) in enumerate(slots, 1):
                session.append(INFO.format(d=d, k=k, s=reference.uci_score(score), pv=pv,
                                           tbhits=tbhits))
        else:
            if not (max(lo for lo, _ in ranges.values()) == top_score
                    == max(hi for _, hi in ranges.values())):
                raise SystemExit(f"{name} depth {d}: the best score is not robust; nothing written")
            pv = " ".join(m.uci() for m in top_unique) if held and top_unique else "{pv}"
            session.append(INFO.format(d=d, k=1, s=reference.uci_score(top_score), pv=pv,
                                       tbhits=tbhits))
        top = [m for s, m, _ in results if s == top_score]
        best = top_move.uci() if len(top) == 1 and held else "{legal}"
    session.append(f"< bestmove {best}")
    session += ["> quit", "! exit"]
    text.append(f"probes {tables.probes}\n")
    return session


def options_label(options):
    if not options:
        return "defaults"
    return " ".join(f"{OPTION_NAMES[k]}={('true' if v else 'false') if k == 'rule50' else v}"
                    for k, v in options.items())


def ranked_session(name, fen, depth, options, text):
    board = chess.Board(fen)
    tables = tables_for("cursed", options)
    if reference.probes_inside(board, tables):
        raise SystemExit(f"{name}: the root is not in the tables; nothing written")
    tablebase = tables.tablebase
    ranked, by = rank_root(board, python_probe(tablebase), tables.rule50)
    best_rank = max(r for r, _ in ranked.values())
    best = [m for m in board.legal_moves if ranked[m][0] == best_rank]
    if len(best) != 1:
        raise SystemExit(f"{name}: {len(best)} moves share the best rank; nothing written")
    move = best[0]
    score = ranked[move][1]
    # D154 reports the table score unless the search finds a mate: none here.
    for d in range(1, depth + 1):
        for searched, root_move, _ in reference.root_scores(board, d, reference.NO_TABLES):
            if root_move == move and abs(searched) > reference.MATE - 1000:
                raise SystemExit(f"{name}: {move} is a mate at depth {d}; nothing written")
    text.append(f"session {name}\nroot {board.fen()}\npath {PATHS['cursed'][0]}; "
                f"{options_label(options)}; ranked by {by}")
    for m in board.legal_moves:
        text.append(f"    {m.uci()} rank {ranked[m][0]} score {ranked[m][1]}")
    text.append("")
    session = ["> setoption name MultiPV value 1",
               f"> setoption name SyzygyPath value {PATHS['cursed'][0]}", FOUND["cursed"]]
    session += option_commands(options)
    session += [f"> position fen {fen}", f"> go depth {depth}"]
    for d in range(1, depth + 1):
        pv = move.uci() if d == 1 else "{pv}"
        session.append(INFO.format(d=d, k=1, s=f"cp {score}", pv=pv, tbhits=TBHITS_POSITIVE))
    session += [f"< bestmove {move.uci()}", "> quit", "! exit"]
    return session


def records(text):
    return [line for line in text.split("\n") if line and not line.startswith("#")]


def command_sessions(past):
    check_pair()
    reference.PAST_THE_HORIZON = past
    home = HERE / "past-the-horizon" if past else HERE
    source = PAST_SOURCE if past else SOURCE
    text = [source.rstrip("\n").lstrip("# "), ""]
    scores = [
        "# Every root move's exact score from ../search/reference.py"
        + (" --past-the-horizon" if past else "") + " with the options, for",
        "# the search tests. Fields split at tabs: session, root FEN, SyzygyPath,",
        "# options other than the defaults, depth, root move, score as UCI writes",
        "# it, the principal variation when exactly one reaches the score ({pv}",
        "# otherwise), and robust: yes when no remembered score can change it.",
        source.rstrip("\n"),
    ]
    written = {}
    for name, fen, depth, path, options, shown, header in SESSIONS:
        session = search_session(name, fen, depth, path, options, shown, past, text, scores)
        if past:
            # PAST_PREFACE and PAST_HEADERS name files from where the session lies.
            body = (PAST_PREFACE.format(name=f"{name}.uci")
                    + PAST_HEADERS.get(name, relocate(header, 2))
                    + relocate(COMMON.replace("Produced by options.py sessions;",
                                              "Produced by options.py sessions --past-the-horizon;"), 2))
        else:
            body = relocate(header + COMMON, 1)
        content = source + comment(body) + "\n" + "\n".join(session) + "\n"
        if past:
            before = HERE / "uci" / f"{name}.uci"
            if not before.exists():
                raise SystemExit(f"{before} is missing: run sessions first; nothing written")
            if records(content) == records(before.read_text()):
                text.append(f"(uci/{name}.uci holds past the horizon: not written)\n")
                continue
        written[home / "uci" / f"{name}.uci"] = content
    if not past:
        for name, fen, depth, options, header in RANKED_SESSIONS:
            session = ranked_session(name, fen, depth, options, text)
            body = relocate(header + RANKED_COMMON, 1)
            content = SOURCE + comment(body) + "\n" + "\n".join(session) + "\n"
            written[HERE / "uci" / f"{name}.uci"] = content
        written.update(defaults_sessions())
    (home / "uci").mkdir(parents=True, exist_ok=True)
    for path, content in written.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
    (home / "root-scores.tsv").write_text("\n".join(scores) + "\n")
    (home / "reference.txt").write_text("\n".join(text))
    print(f"{len(written)} sessions; {sum(1 for s in scores if not s.startswith('#'))} root moves")


# "Setting the default value explicitly changes no staged search session"
# (D155): each active search session with SyzygyPath, and its successor past
# the horizon, with the three defaults sent after the path.
DEFAULTS_FROM = ROOT / "expectations" / "uci" / "syzygy" / "search"
DEFAULTS_PAST_FROM = ROOT / "expectations" / "past-the-horizon" / "syzygy" / "uci"
DEFAULT_COMMANDS = [
    "> setoption name SyzygyProbeDepth value 1",
    "> setoption name Syzygy50MoveRule value true",
    "> setoption name SyzygyProbeLimit value 7",
]
DEFAULTS_HEADER = """
Staged by the stager of fisher-a2q.10 to fisher-a2q.12 on 2026-12-03
(fisher-r6y D155). The session
{source}
with the three options set to their defaults after the path, which must
change nothing. Every other record is that session's, byte for byte; the
README.md of this staging names the test that compares the two sessions'
responses.
"""


def defaults_sessions():
    out = {}
    for directory, target, source_dir in (
        (DEFAULTS_FROM, HERE / "uci" / "defaults", "../../../../uci/syzygy/search"),
        (DEFAULTS_PAST_FROM, HERE / "past-the-horizon" / "uci" / "defaults",
         "../../../../../past-the-horizon/syzygy/uci"),
    ):
        for session in sorted(directory.glob("*.uci")):
            if session.name.endswith("-no-path.uci"):
                continue
            original = session.read_text()
            lines = original.split("\n")
            found = [i for i, line in enumerate(lines) if line.startswith("< info string Found ")]
            if len(found) != 1:
                raise SystemExit(f"{session}: expected one Found line; nothing written")
            at = found[0] + 1
            lines[at:at] = DEFAULT_COMMANDS
            header = comment(DEFAULTS_HEADER.format(source=f"{source_dir}/{session.name}"))
            out[target / session.name] = header + "#\n" + "\n".join(lines)
    return out


def main():
    arguments = sys.argv[1:]
    if arguments[:1] == ["positions"] and len(arguments) == 2:
        command_positions(arguments[1])
    elif arguments[:1] == ["sessions"] and arguments[1:] in ([], ["--past-the-horizon"]):
        command_sessions(arguments[1:] == ["--past-the-horizon"])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

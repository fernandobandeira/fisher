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

    python3 -IB options.py active-sessions OUTPUT
        Reproduces the generated sessions of verification/expectations/syzygy/sessions/options/,
        including defaults/, in a new or empty directory outside this checkout.
        Requires chess 1.11.2. Applies the past-the-horizon and PeSTO successors
        in landing order and writes the comments as they appear after activation.

--evaluation=tables (fisher-b2e.2, 2026-12-05) is passed to ../search/reference.py: every
score then comes from PeSTO's evaluation where it came from material
(../../piece-square-tables/README.md). It may stand anywhere among the
arguments to positions or sessions. --evaluation=material, the default, changes nothing.
"""

from pathlib import Path
import hashlib
import re
import subprocess
import sys

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "search"))
import reference  # noqa: E402

COMMITTED = "verification/fixtures/syzygy"
CURSED = "verification/fixtures/syzygy/cursed-win"
# The same WDL file without its DTZ file: a root in KRBvKR is then ranked by
# root_probe_wdl (review of #239).
CURSED_WDL = "verification/fixtures/syzygy/cursed-win-wdl"
# The pair of D158 and its published sha256 (verification/fixtures/syzygy/download.tsv,
# and https://tablebase.lichess.ovh/tables/standard/sha256).
PAIR = {
    "KRBvKR.rtbw": (2035280, "6343cff1ca9d4026aed57ede37ebd29004d11c9d8ec932351b04b4e8018ce8b9"),
    "KRBvKR.rtbz": (575440, "e6ee6691bde20eceedd44b26adab5b3328d9ca758153693775b65d3a51ae11cb"),
}

PATHS = {
    "committed": (COMMITTED, [COMMITTED]),
    "cursed": (f"{COMMITTED}:{CURSED}", [COMMITTED, CURSED]),
    "cursed-wdl": (f"{COMMITTED}:{CURSED_WDL}", [COMMITTED, CURSED_WDL]),
}
FOUND = {
    "committed": "< info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man).",
    "cursed": "< info string Found 36 WDL and 36 DTZ tablebase files (up to 5-man).",
    "cursed-wdl": "< info string Found 36 WDL and 35 DTZ tablebase files (up to 5-man).",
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
# The same at a halfmove clock of 99: every root move reaches 100 (review of
# #239), where Syzygy50MoveRule changes the rank, not only the score.
CURSED_ROOT_99 = "8/3B4/8/1R6/5r2/8/3K4/5k2 w - - 99 1"
BLESSED_ROOT = "8/3B4/8/1R6/5r2/4K3/8/5k2 b - - 0 1"
FIFTY_MOVES = "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 99 80"

# The roots positions.tsv records, with both witnesses' results.
CHOSEN = [
    ("cursed-root", CURSED_ROOT),
    ("cursed-root@99", CURSED_ROOT_99),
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
the cursed win of ../../../fixtures/syzygy/cursed-win/README.md's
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
    ("cursed-root", CURSED_ROOT, 2, "cursed", {}, """
The cursed win of the published longest-win list for KRBvKR
(../../../fixtures/syzygy/cursed-win/README.md), White to move: the tables
rank its root moves by DTZ (D128, D137). Only d2e3 keeps the cursed win; it
is the move of the best rank and the move searched, and D154 scores it cp 1.
"""),
    ("cursed-root-rule-off", CURSED_ROOT, 2, "cursed", {"rule50": False}, """
cursed-root.uci with Syzygy50MoveRule false, sent as "syzygy50moverule"
"FALSE": the name and the value match in any case (D155, D110). At a
halfmove clock of 0 root_probe gives d2e3 the same rank, and its bound of 1
shows it as a win, cp 20000 (D154, D159). Ignoring the command, or reading
FALSE as anything but false, gives cp 1.
"""),
    ("cursed-root-wdl-only", CURSED_ROOT, 2, "cursed-wdl", {}, """
cursed-root.uci without KRBvKR's DTZ file: root_probe fails on the quiet
root moves, and root_probe_wdl ranks them (tbprobe.cpp lines 1929 to 1941).
d2e3 keeps the cursed-win rank, MAX_DTZ - 101, and WDL_to_value shows it as
cp 1. With DTZ missing and the best root move above a draw, probing stays
on inside the search (D137).
"""),
    ("cursed-root-wdl-only-rule-off", CURSED_ROOT, 2, "cursed-wdl", {"rule50": False}, """
cursed-root-wdl-only.uci with Syzygy50MoveRule false: root_probe_wdl keeps
d2e3's cursed-win rank and shows it as a win (tbprobe.cpp line 1896), cp
20000.
"""),
    ("cursed-root-clock-99", CURSED_ROOT_99, 2, "cursed", {}, """
cursed-root.uci at a halfmove clock of 99: every root move reaches a clock of
100 without checkmate. With the rule, root_probe takes each as a draw
(tbprobe.cpp line 1819): every rank is 0, D154 scores cp 0, and every root
move is searched, so the move is left open.
"""),
    ("cursed-root-clock-99-rule-off", CURSED_ROOT_99, 2, "cursed", {"rule50": False}, """
cursed-root-clock-99.uci with Syzygy50MoveRule false: root_probe probes DTZ
after each root move instead (line 1819). d2e3's DTZ from the root is 116,
and its rank is MAX_DTZ / 2 - (116 + 99) = 130857: the only move above 0, so
the rank changes with the option, not only the score. D154 shows it as a
win, cp 20000. The search below it still scores the clock of 100 as a draw
(D119), which D154 does not report.
"""),
    ("cursed-root-clock-99-wdl-only", CURSED_ROOT_99, 2, "cursed-wdl", {}, """
cursed-root-clock-99.uci without KRBvKR's DTZ file. With the rule,
root_probe needs no DTZ: every root move is a draw by the fifty-move rule
(line 1819). Every rank is 0 and D154 scores cp 0.
"""),
    ("cursed-root-clock-99-wdl-only-rule-off", CURSED_ROOT_99, 2, "cursed-wdl", {"rule50": False}, """
cursed-root-clock-99-wdl-only.uci with Syzygy50MoveRule false: root_probe
needs DTZ for d2e3 and fails, and root_probe_wdl takes every root move to a
clock of 100 as a draw whatever the option (is_draw(1), line 1884): every
rank is 0 and D154 scores cp 0, where the same root with DTZ scores cp
20000.
"""),
    ("blessed-root", BLESSED_ROOT, 2, "cursed", {}, """
The position after d2e3 in cursed-root.uci, Black to move: a blessed loss.
The tables rank its root moves by DTZ and D154 scores the best of them cp -1.
"""),
    ("blessed-root-rule-off", BLESSED_ROOT, 2, "cursed", {"rule50": False}, """
blessed-root.uci with Syzygy50MoveRule false: the same move of the best rank
scores as a loss, cp -20000 (D154, D159).
"""),
]

# Option commands spelled otherwise than option_commands writes them: the
# name and a check's value match in any case (D155, D110), and a session
# where the option changes the result shows that the spelling was applied.
SPELLED = {
    "cursed-root-rule-off": {"rule50": "> setoption name syzygy50moverule value FALSE"},
    "limit-3": {"limit": "> setoption name SYZYGYPROBELIMIT value 3"},
}

SCORED_DEPTH = {"limit-3": 4}

# A second search in the same session (review of #239): the session's name,
# then the name of its rows in root-scores.tsv, the commands between the two
# searches, the options of the second, and its depth. limit-0 sets the
# limit back to 7 without sending SyzygyPath again: the tables stayed loaded.
# Hash 1 empties the transposition table (D104), so no score the first
# search remembered with nothing probed can stand for a probe in the second.
CONTINUATIONS = {
    "limit-0": ("limit-0-then-limit-7", [
        "> setoption name SyzygyProbeLimit value 7",
        "> setoption name Hash value 1",
    ], {}, 2),
}

# The searches during which an option is sent (review of #239): name, the
# commands sent idle before the search, the option sent during it, the path
# and root of the search after stop, its depth, the options that must hold
# for it (the option was rejected) and those it would have if the option had
# been applied. Each case changes one option, so none masks another.
DURING = [
    ("during-search-limit", [], "> setoption name SyzygyProbeLimit value 0",
     "committed", WON_CAPTURE, 2, {}, {"limit": 0}),
    ("during-search-probe-depth", ["> setoption name SyzygyProbeLimit value 4"],
     "> setoption name SyzygyProbeDepth value 2",
     "committed", WON_CAPTURE, 2, {"limit": 4}, {"limit": 4, "probe_depth": 2}),
    ("during-search-rule", [], "> setoption name Syzygy50MoveRule value false",
     "cursed", CURSED_CAPTURE, 2, {}, {"rule50": False}),
]
REPEATED = ("<* info depth {depth} multipv 1 score {score} nodes {nodes} nps {nps}"
            " time {time} pv {pv}")
INFINITE_FEN = "7k/8/5K1Q/8/8/8/8/8 b - - 0 1"


def infinite_opening():
    """The depth-1 score of the go infinite position, h8g8 its sole root move,
    from the reference with no table loaded and the selected evaluation (cp
    -900 by material; fisher-b2e.2)."""
    results = reference.root_scores(chess.Board(INFINITE_FEN), 1, reference.Tables([]))
    if [move.uci() for _, move, _ in results] != ["h8g8"]:
        raise SystemExit(f"{INFINITE_FEN}: h8g8 is not the sole root move; nothing written")
    return reference.uci_score(results[0][0])


def infinite_lines(score):
    return [
        f"> position fen {INFINITE_FEN}",
        "> go infinite",
        f"< info depth 1 multipv 1 score {score} nodes {{nodes}} nps {{nps}} time {{time}} pv h8g8",
    ]


DURING_HEADER = """
D46 and D159: {option} sent during a search gets the busy diagnostic and
changes nothing. The search runs with no table loaded, at the first position
of ../../uci/go-infinite.uci (sole root move h8g8, {opening} at depth 1). After
stop the path is set, and the search after it tells the value kept from the
one rejected: with the value kept it gives the records below, and with the
value applied {applied} (reference.txt). Each option has its own session,
so no other option can hide the one rejected. The session during-search.uci
beside this one holds the values that would end fisher when idle.
"""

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
Run from the repository root. The transcript tests replay this session.
The option lines are D155's. See README.md for the option rules
(fisher-r6y D155 to D159).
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

# What D137 says of the search below a ranked root: nothing is probed when
# root_probe ranked it with DTZ, or when the best move by WDL is no better
# than a draw; otherwise probing stays on (tbprobe.cpp lines 1953 to 1955).
BELOW_NOT_PROBED = "with nothing probed (D137)"
BELOW_PROBED = ("with probing on: DTZ is missing and the best root move is\n"
                "above a draw (D137)")

RANKED_COMMON = """
Run from the repository root. Staged for fisher-a2q.10 to fisher-a2q.12
(fisher-r6y D155 to D159); see README.md.
At a root the tables rank, fisher searches only the moves of the best rank
and reports each one's table score (D154): Stockfish 19's root_probe
(tbprobe.cpp lines 1790 to 1863), or root_probe_wdl (lines 1870 to 1902)
when it fails, with rule50 as set, in fisher's units
(cp 20000 for a win, 1 for a cursed win, 0, -1, -20000). The ranks and
scores are in root-moves.tsv, from both witnesses. The variation is
searched below the root {below}. It is left open ({{pv}}).
tbhits counts the ranked root moves (D154, search.cpp line 2282), so it is
{{tbhits}}.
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


# fisher-b2e.3, 2026-12-05: under --evaluation=tables, the paragraphs above
# that quote a material count give way to these, with the values of
# reference.txt under the tables. Keyed by session; the form past the horizon
# reads TABLES_PAST_HEADERS, the ordinary form TABLES_SESSION_HEADERS.
TABLES_PREFACE_START = """
Restaged by fisher-b2e.3 on 2026-12-05 for fisher-b2e.4, which moves this
file over its namesake in verification/expectations/syzygy/sessions/options/. The search then
evaluates a position by PeSTO's piece-square tables (fisher-r6y D162, D163):
the scores that are not table results come from them, not from the material
"""
TABLES_PREFACE = TABLES_PREFACE_START + """\
count. verification/expectations/piece-square-tables/uci/README.md lists each changed
value, old and new.
"""
ACTIVE_TABLES_PREFACE = TABLES_PREFACE_START + """\
count. The records are those options.py --evaluation=tables sessions writes
(with --past-the-horizon where the session is past the horizon's);
verification/expectations/piece-square-tables/uci/README.md lists each changed value.
"""
TABLES_PAST_HEADERS = {
    "probe-depth-2": """
won-capture with SyzygyProbeLimit 4 and SyzygyProbeDepth 2, as in
../../uci/probe-depth-2.uci. d4e5 (Kxe5) leaves 4 pieces, the limit in use,
and is probed only with 2 plies of depth below it: from depth 3 (cp 19999).
At depths 1 and 2 nothing is probed, and f2d3 is best, cp 314 and cp 398.
""",
    "limit-3": """
won-capture with SyzygyProbeLimit 3: the position after d4e5 (Kxe5), 4
pieces, is never probed. At depth 2 f2d3 is chosen at cp 398, where the
successor of won-capture.uci past the horizon chooses d4e5 at cp 19999. The
session stops at depth 2, as ../../uci/limit-3.uci does.
""",
    "cursed-capture": """
The root of ../../uci/cursed-capture.uci. g7g5 (Rxg5) enters a cursed win
for White in the committed pair: cp 1 from depth 2, with the default
Syzygy50MoveRule. Under the tables d7f5 scores more at depths 2 and 3 (cp
33), so the best variation is d7f5's and g7g5's cp 1 is not shown here;
../root-scores.tsv holds it, and cursed-capture-rule-off.uci shows the same
capture scored as a win.
""",
    "cursed-capture-rule-off": """
../../uci/cursed-capture-rule-off.uci past the horizon: g7g5 scores cp
19999 from depth 2 and is chosen. At depth 1 g7g5 is best too, at cp 289.
""",
    "blessed-capture-rule-off": """
../../uci/blessed-capture-rule-off.uci past the horizon: f3f4 (Rxf4) scores
cp -19999 from depth 2, and the best of the other moves is f1f2, cp -583 at
depth 2 and cp -572 at depth 3.
""",
}
TABLES_SESSION_HEADERS = {
    "limit-0-ranked-root": """
random-3:320 of ../search/root-ranks.tsv, a won root the tables rank (D154
scores it cp 20000 there), with SyzygyProbeLimit 0: the root is not ranked,
every root move is searched, and the scores are by the evaluation.
""",
}

def comment(text):
    return "".join(f"# {line}\n" if line else "#\n" for line in text.strip("\n").split("\n"))


def option_commands(options, name=None):
    """The setoption commands of the options other than the defaults, in
    D155's order, spelled as SPELLED gives them for session `name`."""
    out = []
    for key in ("probe_depth", "rule50", "limit"):
        if key in options:
            value = options[key]
            text = ("true" if value else "false") if key == "rule50" else str(value)
            spelled = SPELLED.get(name, {}).get(key)
            out.append(spelled or f"> setoption name {OPTION_NAMES[key]} value {text}")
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
    files = [(CURSED, name) for name in PAIR] + [(CURSED_WDL, "KRBvKR.rtbw")]
    for directory, name in files:
        size, digest = PAIR[name]
        data = (ROOT / directory / name).read_bytes()
        if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
            raise SystemExit(f"{directory}/{name} does not match its published size and sha256")
    if (ROOT / CURSED_WDL / "KRBvKR.rtbz").exists():
        raise SystemExit(f"{CURSED_WDL} must hold no DTZ file")


def witness_rows(probe_binary, fens, path):
    """shakmaty-syzygy's WDL and DTZ for each FEN, as the probe prints them,
    with the tables of `path`."""
    directories = [str(ROOT / d) for d in PATHS[path][1]]
    result = subprocess.run([probe_binary, *directories], input="\n".join(fens) + "\n",
                            capture_output=True, text=True, check=True)
    rows = {}
    for line in result.stdout.splitlines():
        fen, wdl, dtz = line.split("\t")
        rows[fen] = (None if wdl.startswith("error") else int(wdl),
                     None if dtz.startswith("error") else int(dtz))
    return rows


# The rankings root-moves.tsv records: the tables of a path, and the rule.
RANKINGS = [("cursed", True), ("cursed", False), ("cursed-wdl", True), ("cursed-wdl", False)]


def command_positions(probe_binary):
    check_pair()
    fens = []
    for _, fen in CHOSEN:
        board = chess.Board(fen)
        fens.append(board.fen())
        for move in list(board.legal_moves):
            board.push(move)
            fens.append(board.fen())
            board.pop()
    witnesses = {}
    for path in ("cursed", "cursed-wdl"):
        tablebase = chess.syzygy.Tablebase()
        for directory in PATHS[path][1]:
            tablebase.add_directory(str(ROOT / directory))
        python = python_probe(tablebase)
        shakmaty = witness_rows(probe_binary, fens, path)
        for fen in fens:
            ours = python(chess.Board(fen))
            if shakmaty.get(fen) != ours:
                raise SystemExit(f"{fen} with {path}: python-chess gives {ours}, shakmaty-syzygy "
                                 f"{shakmaty.get(fen)}; nothing written")
        witnesses[path] = (python, lambda child, rows=shakmaty: rows[child.fen()])
    python = witnesses["cursed"][0]
    positions = [
        "# The chosen roots of options.py in the committed KRBvKR pair (D158), with",
        "# both witnesses' results: python-chess 1.11.2's chess.syzygy and",
        "# shakmaty-syzygy 0.28.1 (../shakmaty-probe), which agree on every root and",
        "# every position after a root move (root-moves.tsv), with the pair and with",
        "# its WDL file alone. Fields split at tabs: id, FEN, WDL (2 win, 1 cursed",
        "# win, 0 draw, -1 blessed loss, -2 loss, for the side to move, as if the",
        "# halfmove clock were 0), DTZ, and the KRBvKR position the root's capture",
        "# enters, or - for a root in KRBvKR. A 6-piece root is in no table: its",
        "# WDL and DTZ are -.",
        SOURCE.rstrip("\n"),
        "id\tfen\twdl\tdtz\tenters",
    ]
    moves = [
        "# Every root move of positions.tsv: the WDL and DTZ of the position after",
        "# it from both witnesses (equal), and, for the roots the tables hold, how",
        "# Stockfish 19's rank_root_moves ranks it in four cases (README.md, The",
        "# rules): with the pair (cursed-win/) and with its WDL file alone",
        "# (cursed-win-wdl/), each with Syzygy50MoveRule true and false. Each case",
        "# is three words: dtz or wdl (root_probe or root_probe_wdl), the rank, and",
        "# the D154 score; - where the root is outside the tables. Both witnesses",
        "# give every case. Fields split at tabs: id, move, child WDL, child DTZ,",
        "# then the four cases.",
        SOURCE.rstrip("\n"),
        "id\tmove\tchild-wdl\tchild-dtz\tdtz-rule50\tdtz-no-rule50\twdl-only-rule50"
        "\twdl-only-no-rule50",
    ]
    ranks = {}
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
        cases = []
        if len(board.piece_map()) <= 5:
            for path, rule50 in RANKINGS:
                first, second = (rank_root(board, w, rule50) for w in witnesses[path])
                if first != second or first[0] is None:
                    raise SystemExit(f"{name}: {path}, rule {rule50}: the witnesses differ "
                                     "or the root is not ranked; nothing written")
                cases.append(first)
            ranks[name] = cases
        for move in list(board.legal_moves):
            board.push(move)
            child_wdl, child_dtz = python(board)
            board.pop()
            rest = [f"{by} {ranked[move][0]} {ranked[move][1]}" for ranked, by in cases] or ["-"] * 4
            moves.append("\t".join([name, move.uci(), str(child_wdl), str(child_dtz), *rest]))
    expected = {"cursed-root": 1, "cursed-root@99": 1, "blessed-root": -1}
    for name, fen in CHOSEN:
        wdl = python(chess.Board(fen))[0]
        if name in expected and wdl != expected[name]:
            raise SystemExit(f"{name} has WDL {wdl}; nothing written")
    # At a halfmove clock of 0 the rule changes no rank with DTZ; at 99 it does.
    for name, changes in (("cursed-root", False), ("blessed-root", False), ("cursed-root@99", True)):
        (on, _), (off, _) = ranks[name][0], ranks[name][1]
        if any(on[m][0] != off[m][0] for m in on) != changes:
            raise SystemExit(f"{name}: the rule {'changed' if not changes else 'kept'} the ranks")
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


def search_session(name, fen, depth, path, options, shown, text, scores):
    board = chess.Board(fen)
    multipv = board.legal_moves.count() if shown == "all" else 1
    session = [f"> setoption name MultiPV value {multipv}"]
    sends = option_commands(options, name)
    path_commands = [f"> setoption name SyzygyPath value {PATHS[path][0]}", FOUND[path]]
    # limit-0 sends the limit before the path: the Found line still comes.
    session += (sends + path_commands) if name == "limit-0" else (path_commands + sends)
    session += search_block(name, fen, depth, path, options, shown, text, scores)
    if name in CONTINUATIONS:
        then, commands, then_options, then_depth = CONTINUATIONS[name]
        text.append(f"then, in the same session: {' '.join(c[2:] for c in commands)}")
        session += commands
        session += search_block(then, fen, then_depth, path, then_options, shown, text, scores)
    session += ["> quit", "! exit"]
    return session


def search_block(name, fen, depth, path, options, shown, text, scores):
    """The position and go of one search, its finished depths and bestmove,
    from the reference under `options`; rows for root-scores.tsv go to
    `scores` and its account to `text`."""
    board = chess.Board(fen)
    tables = tables_for(path, options)
    mixed, seen, drawn = mixed_keys(board, depth, tables)
    if drawn:
        raise SystemExit(f"{name}: a position is drawn on one path and not another; nothing written")
    settings = ", ".join(f"{OPTION_NAMES[k]} {v}" for k, v in options.items()) or "defaults"
    text.append(f"session {name}\nroot {board.fen()}\npath {PATHS[path][0]}; {settings}; "
                f"limit in use {tables.cardinality}, probe depth in use {tables.probe_depth}; "
                f"probing below the root: {reference.probes_inside(board, tables)}")
    text.append(f"legal root moves {board.legal_moves.count()}; positions in the tree: "
                f"{len(seen)}; probed on one path and not another: {len(mixed)}")
    session = [f"> position fen {fen}", f"> go depth {depth}"]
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
    text.append(f"probes {tables.probes}\n")
    return session


def options_label(options):
    if not options:
        return "defaults"
    return " ".join(f"{OPTION_NAMES[k]}={('true' if v else 'false') if k == 'rule50' else v}"
                    for k, v in options.items())


def during_session(name, before, sent, path, fen, depth, kept, applied, text, scores):
    """The session, and as its last element what the search after stop would
    give with the value applied, to name in the header."""
    session = list(before) + infinite_lines(infinite_opening()) + [
        sent, "> isready", REPEATED, "< info string setoption rejected: waiting for stop",
        REPEATED, "< readyok", "> stop", REPEATED, "< bestmove h8g8",
        f"> setoption name SyzygyPath value {PATHS[path][0]}", FOUND[path],
    ]
    block = search_block(name, fen, depth, path, kept, "best", text, scores)
    other = search_block(f"{name} (if applied)", fen, depth, path, applied, "best", [], [])
    if block == other:
        raise SystemExit(f"{name}: the search after stop does not tell the values apart")
    infos = [line for line in other if line.startswith("< info depth")]
    shown = ", ".join(line.split(" score ")[1].split(" nodes ")[0] + " at depth "
                      + line.split()[3] for line in infos)
    return session + block + ["> quit", "! exit", f"gives {shown}"]


def ranked_session(name, fen, depth, path, options, text):
    board = chess.Board(fen)
    tables = tables_for(path, options)
    ranked, by = rank_root(board, python_probe(tables.tablebase), tables.rule50)
    if ranked is None:
        raise SystemExit(f"{name}: the root is not in the tables; nothing written")
    best_rank = max(r for r, _ in ranked.values())
    best = [m for m in board.legal_moves if ranked[m][0] == best_rank]
    scores = {ranked[m][1] for m in best}
    if len(scores) != 1:
        raise SystemExit(f"{name}: the moves of the best rank score differently; nothing written")
    score = scores.pop()
    # D154 reports the table score unless the search finds a mate: none here.
    for d in range(1, depth + 1):
        for searched, root_move, _ in reference.root_scores(board, d, tables):
            if root_move in best and abs(searched) > reference.MATE - 1000:
                raise SystemExit(f"{name}: {root_move} is a mate at depth {d}; nothing written")
    text.append(f"session {name}\nroot {board.fen()}\npath {PATHS[path][0]}; "
                f"{options_label(options)}; ranked by {by}; probing below the root: "
                f"{reference.probes_inside(board, tables)}")
    for m in board.legal_moves:
        text.append(f"    {m.uci()} rank {ranked[m][0]} score {ranked[m][1]}")
    text.append("")
    session = ["> setoption name MultiPV value 1",
               f"> setoption name SyzygyPath value {PATHS[path][0]}", FOUND[path]]
    session += option_commands(options, name)
    session += [f"> position fen {fen}", f"> go depth {depth}"]
    unique = best[0].uci() if len(best) == 1 else None
    for d in range(1, depth + 1):
        pv = unique if d == 1 and unique else "{pv}"
        session.append(INFO.format(d=d, k=1, s=f"cp {score}", pv=pv, tbhits=TBHITS_POSITIVE))
    session += [f"< bestmove {unique or '{legal}'}", "> quit", "! exit"]
    return session


def records(text):
    return [line for line in text.split("\n") if line and not line.startswith("#")]


def generate_sessions(past, ordinary_records=None):
    """Generate the search sessions and accounts without writing files."""
    reference.PAST_THE_HORIZON = past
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
    if reference.EVALUATION == "tables":
        # fisher-b2e.3: say how a table scored by the tables was written.
        scores.append("# Restaged by fisher-b2e.3 on 2026-12-05 with options.py sessions"
                      + (" --past-the-horizon" if past else "")
                      + " --evaluation=tables (PeSTO's tables, verification/expectations/piece-square-tables/README.md).")
    written = {}
    for name, fen, depth, path, options, shown, header in SESSIONS:
        session = search_session(name, fen, depth, path, options, shown, text, scores)
        tables_evaluated = reference.EVALUATION == "tables"
        if tables_evaluated:
            header = TABLES_SESSION_HEADERS.get(name, header)
        if past:
            # PAST_PREFACE and PAST_HEADERS name files from where the session lies.
            body = ((TABLES_PREFACE if tables_evaluated else "")
                    + PAST_PREFACE.format(name=f"{name}.uci")
                    + ((tables_evaluated and TABLES_PAST_HEADERS.get(name))
                       or PAST_HEADERS.get(name, relocate(header, 2)))
                    + relocate(COMMON.replace("Produced by options.py sessions;",
                                              "Produced by options.py sessions --past-the-horizon;"), 2))
        else:
            body = (TABLES_PREFACE if tables_evaluated else "") + relocate(header + COMMON, 1)
        content = source + comment(body) + "\n" + "\n".join(session) + "\n"
        if past and records(content) == ordinary_records(name):
            text.append(f"(uci/{name}.uci holds past the horizon: not written)\n")
            continue
        written[name] = content
    for name, before, sent, path, fen, depth, kept, applied in DURING:
        session = during_session(name, before, sent, path, fen, depth, kept, applied, text, scores)
        option = sent.split()[3]
        applied_text = session.pop()
        common = COMMON.replace("Produced by options.py sessions;",
                                "Produced by options.py sessions --past-the-horizon;") if past else COMMON
        body = relocate(DURING_HEADER.format(option=option, applied=applied_text,
                                             opening=infinite_opening()) + common,
                        2 if past else 1)
        if past:
            body = PAST_PREFACE.format(name=f"{name}.uci") + body
        if reference.EVALUATION == "tables":
            body = TABLES_PREFACE + body
        content = source + comment(body) + "\n" + "\n".join(session) + "\n"
        if past and records(content) == ordinary_records(name):
            text.append(f"(uci/{name}.uci holds past the horizon: not written)\n")
            continue
        written[name] = content
    if not past:
        for name, fen, depth, path, options, header in RANKED_SESSIONS:
            session = ranked_session(name, fen, depth, path, options, text)
            probing = reference.probes_inside(chess.Board(fen), tables_for(path, options))
            below = (BELOW_PROBED if probing else BELOW_NOT_PROBED)
            body = relocate(header + RANKED_COMMON.format(below=below), 1)
            content = SOURCE + comment(body) + "\n" + "\n".join(session) + "\n"
            written[name] = content
    return written, text, scores


def staged_ordinary_records(name):
    before = HERE / "uci" / f"{name}.uci"
    if not before.exists():
        raise SystemExit(f"{before} is missing: run sessions first; nothing written")
    return records(before.read_text())


def command_sessions(past):
    if past:
        require_same_evaluation()
    check_pair()
    home = HERE / "past-the-horizon" if past else HERE
    sessions, text, scores = generate_sessions(past, staged_ordinary_records)
    written = {home / "uci" / f"{name}.uci": content for name, content in sessions.items()}
    if not past:
        written.update(defaults_sessions())
    if reference.EVALUATION == "tables":
        # The switch may stand anywhere among the arguments.
        written = {path: content.replace("Produced by options.py sessions",
                                         "Produced by options.py --evaluation=tables sessions")
                   for path, content in written.items()}
    (home / "uci").mkdir(parents=True, exist_ok=True)
    for path, content in written.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
    (home / "root-scores.tsv").write_text("\n".join(scores) + "\n")
    (home / "reference.txt").write_text(evaluation_line() + "\n".join(text))
    print(f"{len(written)} sessions; {sum(1 for s in scores if not s.startswith('#'))} root moves")


# "Setting the default value explicitly changes no staged search session"
# (D155): each active search session with SyzygyPath, and its successor past
# the horizon, with the three defaults sent after the path.
DEFAULTS_FROM = ROOT / "verification/expectations/syzygy/sessions/search"
DEFAULTS_PAST_FROM = ROOT / "verification/expectations" / "past-the-horizon" / "syzygy" / "uci"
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


# Under --evaluation=tables (fisher-b2e.3, 2026-12-05) the defaults sessions
# copy the successors of the search sessions that fisher-b2e.3 staged for the
# tables, where one exists; the other search sessions hold under the tables as
# committed (search.py sessions --past-the-horizon --evaluation=tables writes
# the same records).
TABLES_DEFAULTS_FROM = ROOT / "verification/expectations" / "piece-square-tables" / "uci" / "syzygy" / "search"
# Under the tables the first line of reference.txt says so, so that a run
# past the horizon never compares against an ordinary run scored otherwise.
# Under material nothing is added, and the output stays as committed.
EVALUATION_LINE = "# Evaluation: {}"


def evaluation_line():
    return "" if reference.EVALUATION == "material" else EVALUATION_LINE.format(reference.EVALUATION) + "\n"


def require_same_evaluation():
    """A run past the horizon compares its sessions with those the ordinary
    run wrote beside this script: both must use the same evaluation."""
    written = HERE / "reference.txt"
    text = written.read_text() if written.exists() else ""
    marked = text.split("\n", 1)[0] if text.startswith("# Evaluation: ") else ""
    if not text or marked != evaluation_line().rstrip("\n"):
        raise SystemExit(
            f"{written} was not written by options.py sessions --evaluation={reference.EVALUATION}: "
            "run sessions with the same evaluation first; nothing written")


def search_sources(directory):
    """The search sessions to copy: under the tables, the staged successor of
    a session where one exists, the active session otherwise."""
    sessions = sorted(directory.glob("*.uci"))
    if reference.EVALUATION == "tables" and directory == DEFAULTS_FROM:
        return [(TABLES_DEFAULTS_FROM / s.name) if (TABLES_DEFAULTS_FROM / s.name).exists() else s
                for s in sessions]
    return sessions


def defaults_session(session, original, header):
    lines = original.split("\n")
    found = [i for i, line in enumerate(lines) if line.startswith("< info string Found ")]
    if len(found) != 1:
        raise SystemExit(f"{session}: expected one Found line; nothing written")
    at = found[0] + 1
    lines[at:at] = DEFAULT_COMMANDS
    return comment(header) + "#\n" + "\n".join(lines)


def defaults_sessions():
    out = {}
    for directory, target, source_dir in (
        (DEFAULTS_FROM, HERE / "uci" / "defaults", "../../../../uci/syzygy/search"),
        (DEFAULTS_PAST_FROM, HERE / "past-the-horizon" / "uci" / "defaults",
         "../../../../../past-the-horizon/syzygy/uci"),
    ):
        for session in search_sources(directory):
            if session.name.endswith("-no-path.uci"):
                continue
            original = session.read_text()
            if reference.EVALUATION == "tables":
                # The copied fisher-b2e.3 preface names where its successor
                # goes; this copy goes to uci/syzygy/options/defaults/.
                original = original.replace(
                    "file over its namesake in verification/expectations/syzygy/sessions/search/. The search then",
                    "file over its namesake in verification/expectations/syzygy/sessions/options/defaults/. The search then", 1)
            header = DEFAULTS_HEADER.format(source=f"{source_dir}/{session.name}")
            out[target / session.name] = defaults_session(session, original, header)
    return out


def selected_search_sessions(evaluation):
    reference.EVALUATION = evaluation
    ordinary, _, _ = generate_sessions(False)
    past, _, _ = generate_sessions(True, lambda name: records(ordinary[name]))
    return ordinary | past, past.keys()


def active_search_session(name, content, past, restaged):
    # #240 and #235 moved the option sessions out of their staging trees.
    # #266 brought their common comments back into line with the generator.
    header, blank, body = content.partition("\n\n")
    staged = "../../" if past else "../"
    options = "../../../syzygy/options/"
    account = options + ("past-the-horizon/" if past else "")
    for old, new in (
        (f"{staged}../search/", "../../../syzygy/search/"),
        (f"{staged}../../uci/draws/fifty-moves.uci", "../../../draws/sessions/fifty-moves.uci"),
        (f"{staged}../../uci/go-infinite.uci", "../../../uci/sessions/go-infinite.uci"),
        (f"{staged}README.md", f"{options}README.md"),
        (f"{staged}root-moves.tsv", f"{options}root-moves.tsv"),
        (f"{staged}reference.txt", f"{account}reference.txt"),
        (f"{staged}root-scores.tsv", f"{account}root-scores.tsv"),
    ):
        header = header.replace(old, new)
    if past:
        header = header.replace(f"../../uci/{name}.uci", "the depth-limited session")
        header = header.replace("../../../../past-the-horizon/syzygy/uci/", "../search/")
        if name == "cursed-capture" and restaged:
            header = header.replace(
                "# ../root-scores.tsv holds it, and cursed-capture-rule-off.uci shows the same\n"
                "# capture scored as a win.",
                f"# {account}root-scores.tsv holds it, and\n"
                "# cursed-capture-rule-off.uci shows the same capture scored as a win.")
    if restaged:
        # #277 kept each existing header, with the revised account of the
        # search under PeSTO and a preface giving the records' provenance.
        header = header.replace(comment(TABLES_PREFACE) + "#\n", "", 1)
        header = comment(ACTIVE_TABLES_PREFACE) + "#\n" + header
    return header + blank + body


def active_defaults_session(session):
    # These copies start from the already activated, independently staged
    # search sessions. Only the comment links and the three commands differ.
    header, blank, body = session.read_text(encoding="utf-8").partition("\n\n")
    header = header.replace(
        "file over its namesake in verification/expectations/syzygy/sessions/search/. The search then",
        "file over its namesake in verification/expectations/syzygy/sessions/options/defaults/. The search then", 1)
    header = header.replace(" ../found-files.uci", " ../../found-files.uci")
    for link in ("../../../uci/syzygy/found-files.uci", "../../uci/found-files.uci"):
        header = header.replace(link, "../../found-files.uci")
    header = header.replace("(../../../syzygy/search/README.md, Remembered scores)",
                            "(../../../../syzygy/search/README.md, Remembered scores)")
    header = header.replace("(README.md, Remembered scores)",
                            "(../../../../syzygy/search/README.md, Remembered scores)")
    for filename in ("reference.txt", "root-scores.tsv"):
        header = header.replace(f" ../{filename}", f" ../../../../past-the-horizon/syzygy/{filename}")
        header = header.replace(f" {filename}", f" ../../../../syzygy/search/{filename}")
    preface = DEFAULTS_HEADER.format(source=f"../../search/{session.name}").replace(
        "README.md of this staging", "../../../../syzygy/options/README.md")
    return defaults_session(session, header + blank + body, preface)


def command_active_sessions(output):
    output = Path(output).resolve()
    # A resolved path can still spell the checkout with different case.
    in_checkout = any(path.exists() and path.samefile(ROOT)
                      for path in (output, *output.parents))
    if in_checkout or (
        output.exists() and (not output.is_dir() or any(output.iterdir()))
    ):
        raise SystemExit(f"{output}: use a new or empty directory outside the checkout")
    if chess.__version__ != "1.11.2":
        raise SystemExit("active-sessions requires chess 1.11.2; nothing written")
    check_pair()
    material, material_past = selected_search_sessions("material")
    tables, tables_past = selected_search_sessions("tables")
    written = {}
    for name, content in tables.items():
        restaged = records(content) != records(material[name])
        if restaged:
            session = active_search_session(name, content, name in tables_past, restaged=True)
        else:
            session = active_search_session(name, material[name], name in material_past, restaged=False)
        written[Path(f"{name}.uci")] = session
    for session in sorted(DEFAULTS_FROM.glob("*.uci")):
        if not session.name.endswith("-no-path.uci"):
            written[Path("defaults") / session.name] = active_defaults_session(session)
    for path, content in written.items():
        target = output / path
        target.parent.mkdir(parents=True, exist_ok=True)
        with target.open("xb") as stream:
            stream.write(content.encode("utf-8"))
    print(f"{len(written)} active generated sessions")


def main():
    arguments = sys.argv[1:]
    if arguments[:1] == ["active-sessions"] and len(arguments) == 2:
        command_active_sessions(arguments[1])
        return
    arguments = reference.evaluation_switch(arguments)
    if arguments[:1] == ["positions"] and len(arguments) == 2:
        command_positions(arguments[1])
    elif arguments[:1] == ["sessions"] and arguments[1:] in ([], ["--past-the-horizon"]):
        command_sessions(arguments[1:] == ["--past-the-horizon"])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

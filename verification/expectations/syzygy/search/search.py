"""Write the expected values of fisher-wkh.4 for the search with the tables.

Written by fisher-wkh.4 on 2026-11-30, by an author who implements none of
fisher-wkh.5 or fisher-wkh.6 (fisher-r6y D134). python-chess 1.11.2 and
shakmaty-syzygy 0.28.1 are the witnesses of D131; see README.md.

Usage, from this directory:

    python3 -I search.py sessions TABLES
    python3 -I search.py sessions --past-the-horizon TABLES
    python3 -I search.py ranks PROBE TABLES DOWNLOAD
    python3 -I search.py won PROBE TABLES DOWNLOAD

TABLES is verification/fixtures/syzygy, DOWNLOAD the directory scripts/maintenance/fetch-syzygy
fills, PROBE the shakmaty-probe binary of ../shakmaty-probe/.

- sessions: the search sessions under uci/, root-scores.tsv and
  reference.txt, from reference.py with the tables of TABLES and with none.
  With --past-the-horizon (fisher-esh.8, 2026-12-02, by an author who
  implements none of fisher-esh.5), the same from reference.py
  --past-the-horizon, written to past-the-horizon/ beside this script, for
  fisher-esh.5: the search that looks past the horizon (fisher-r6y D141 to
  D143, D151), where nothing is probed or remembered (D142). A session
  whose records equal those of uci/ beside this script, which sessions
  writes, is left out, so run sessions first. README.md says how to compare
  both with ../../past-the-horizon/syzygy/.
- ranks: root-moves.tsv and root-ranks.tsv, the root moves of table roots
  ranked by Stockfish 19's root_probe and root_probe_wdl, from the results
  both witnesses agree on.
- won: won-roots.tsv, the won roots self-play.py plays.

Each command checks what it writes and writes nothing if a check fails.

--evaluation=tables (fisher-b2e.2, 2026-12-05) is passed to reference.py: every
score then comes from PeSTO's evaluation where it came from material
(../../piece-square-tables/README.md). It may stand anywhere among the
arguments. --evaluation=material, the default, changes nothing.
"""

import random
import subprocess
import sys
from pathlib import Path

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import reference  # noqa: E402

SOURCE = (
    "# Written by fisher-wkh.4 on 2026-11-30 with search.py on python-chess "
    f"{chess.__version__}.\n"
)

# The search sessions: name, root FEN, the depth of the session and the
# depth of its rows in root-scores.tsv.
ROOTS = [
    ("won-capture", "8/8/4p3/4P3/3k4/6K1/5n2/8 b - - 0 1", 4, 4),
    ("won-capture-mate", "8/k6p/5R2/7R/2K5/8/8/8 w - - 0 1", 4, 4),
    ("won-capture-castling", "4k3/8/8/8/8/8/7p/4K2R w K - 0 1", 4, 4),
    ("drawn-capture", "8/8/7k/n3P3/8/3n4/4K3/8 b - - 0 1", 4, 4),
    ("lost-capture", "8/8/P1R5/2k4P/7K/8/8/8 b - - 0 1", 4, 4),
    # At depth 4 a remembered score could change the best score here, so the
    # session stops at depth 3; root-scores.tsv has depth 4 for a search that
    # remembers no score.
    ("castling-right-kept", "4k3/8/8/8/8/1p6/P7/4K2R b K - 0 1", 3, 4),
]

# What each command writes, checked before anything is written: the root
# moves of root-scores.tsv, the roots of root-ranks.tsv and of won-roots.tsv.
ROOT_SCORE_ROWS = 688
RANKED_ROOTS = 103
WON_ROOTS = 29
FOUND = "< info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man)."
# tbhits, totaled since go as nodes are (D130): a positive count where the
# search must have probed a table, 0 where no position it can reach is probed.
TBHITS_POSITIVE = "{tbhits}"
TBHITS_NONE = "0"
INFO = (
    "< info depth {d} multipv {k} score {s} nodes {{nodes}} nps {{nps}}"
    "{tbhits} time {{time}} pv {pv}"
)

HEADERS = {
    "won-capture": """
Black to move, a knight and a pawn against a pawn: 5 pieces, outside the
3 and 4 piece tables. d4e5 (Kxe5) leaves a king, knight and pawn against a
king, and White's king then takes the knight (g3xf2) within two plies: by
material, d4e3, which guards the knight, is better from depth 2. The table
says the position after d4e5 is a win for Black whatever White plays, so
with the tables d4e5 scores cp 19999 from depth 2: the win at ply 1.
""",
    "won-capture-mate": """
White to move, two rooks against a pawn: 5 pieces. h5h7 (Rxh7+) leaves two
rooks against a king, a win in the table, and mates on the next move but
one. At depths 2 and 3 the mate lies past the horizon and h5h7 scores cp
19999, the win at ply 1. At depth 4 the search below the table position
finds the checkmate at ply 3: a score beyond the table's bound keeps its
variation, and h5h7 scores mate 2.
""",
    "won-capture-castling": """
White to move with king and rook against king and pawn, and White keeps the
kingside castling right: 4 pieces, but outside the tables at the root,
because no table holds a castling right. h1h2 (Rxh2) leaves a king and rook
against a king, a win in the table at ply 1. Every other root move is a king
or rook move that loses the castling right without a capture, so the
halfmove clock is 1 after it and no position after it is probed until a
capture or a pawn move.
""",
    "drawn-capture": """
Black to move, two knights against a pawn. d3e5 (Nxe5) wins the pawn and
leaves two knights against a king: by material the best move (cp 600), but a
draw in the table, so D128 scores it cp 0 from depth 2 and the variation
ends there. With the tables, the moves that keep White's pawn on the board,
5 pieces and outside the tables, score by material.
""",
    "lost-capture": """
Black to move with king alone against rook and two pawns. c5c6 (Kxc6) takes
the rook and leaves a king against two pawns: by material the best move,
but a loss in the table, so D128 scores it cp -19999 from depth 2, the loss
at ply 1, and a move that keeps 5 pieces on the board is chosen instead.
""",
    "castling-right-kept": """
Black to move against king, rook and pawn, with White's kingside castling
right. b3a2 (bxa2) leaves 4 pieces after a capture, but White keeps the
castling right, so no table holds the position and D128 does not probe it:
every score is the one without tables. White's moves after it lose the
right without a capture or a pawn move, so nothing below is probed either.
A search that probed despite the castling right would read KRvKP.
""",
}

COMMON = """
Scores: reference.py, plain minimax with the draws of D119 and the tables of
D128 probed by python-chess 1.11.2, and its output in reference.txt. The
reference in the tests of search, probing by shakmaty-syzygy 0.28.1, gives
every score of root-scores.tsv.
Produced by search.py sessions; do not edit by hand.
"""

WITH_TABLES = """
Run from the repository root: SyzygyPath verification/fixtures/syzygy is the 3 and 4
piece set of D131. The Found line is Stockfish's (D130, as in
../../uci/found-files.uci). tbhits is written while tables are loaded
(D130), after nps, and totals the successful probes since go, as nodes
does. It is 0 at a depth where no position the search can reach is probed,
and {tbhits}, a positive count, from the depth where a root move enters a
table position: the search visits every root move, and probes the position
it reaches once a ply of depth remains below it.
MultiPV 1: the best variation alone. Its score is literal at every depth,
because no remembered score can change it (README.md, Remembered scores).
The pv and bestmove are literal where one root move holds the best score
whatever is remembered and one variation reaches it, and {pv} and {legal}
otherwise. {nodes} at every depth: they depend on cutoffs.
"""

WITHOUT_TABLES = """
The same root with no SyzygyPath: no table is loaded, nothing is probed, and
every score, variation and bestmove is the one plain minimax with the draws
gives, as fisher gives today (fisher-wkh's claim "With no path set, nothing
changes"). No tbhits.
Root moves: every legal root move in its own variation (MultiPV, D12, D13),
so every root move's score is shown, best first. Ties leave the moves open
(D48); a literal pv only where one root move holds the score and one
variation reaches it. {nodes} at every depth, as for MultiPV above 1.
"""


# fisher-esh.8: the comments of the sessions --past-the-horizon writes.
PAST_PREFACE = """
Restaged by fisher-esh.8 on 2026-12-02 for fisher-esh.5, which moves this
file over its namesake in verification/expectations/syzygy/sessions/search/, where the
transcript runner plays it. The search then looks past the horizon
(fisher-r6y D141 to D143, D151), where no table is probed (D142) and nothing
is remembered.
verification/expectations/past-the-horizon/README.md lists each changed value, old and
new, and its source.
Successor of {name}, staged by fisher-wkh.4 on 2026-11-30 for fisher-wkh.5
and fisher-a2q.7, whose sources stand: fisher-r6y D128, D130, D131, D137.
"""

# The roots whose sessions with the tables keep every record keep their
# comments: only their sessions without a path change.
PAST_HEADERS = dict(HEADERS)
PAST_HEADERS["won-capture"] = """
Black to move, a knight and a pawn against a pawn: 5 pieces, outside the
3 and 4 piece tables. d4e5 (Kxe5) leaves a king, knight and pawn against a
king, a win in the table, so with the tables d4e5 scores cp 19999 from
depth 2, the win at ply 1, as before. At depth 1 nothing is probed, and
past the horizon White's king takes the knight after d4e5 (g3f2): d4e5
scores cp 100, not the cp 400 of the material it leaves, and five root moves
that keep the knight share cp 300 (d4e3, f2e4, f2d3, f2h1, f2d1).
"""
PAST_HEADERS["won-capture-mate"] = """
White to move, two rooks against a pawn: 5 pieces. h5h7 (Rxh7+) leaves two
rooks against a king, a win in the table, and mates on the next move but
one. At depth 2 the mate lies past the horizon, where only captures,
promotions to a queen and replies to check are tried, and h5h7 scores cp
19999, the win at ply 1. From depth 3 the checkmate at ply 3 is found on
the horizon (D141), beyond the table's bound, and h5h7 scores mate 2; a
search that stops at the horizon scored it by material there, and found it
at depth 4. At depth 1 f6f7 and h5h7 share cp 1000.
"""
PAST_HEADERS["lost-capture"] = """
Black to move with king alone against rook and two pawns. c5c6 (Kxc6) takes
the rook and leaves a king against two pawns: by material the best move at
depth 1, but a loss in the table, so D128 scores it cp -19999 from depth 2,
the loss at ply 1, and a move that keeps 5 pieces on the board is chosen
instead. Past the horizon the best of those scores cp -1000 at depth 3, not
cp -700, and cp -1500 at depth 4, as before.
"""

# fisher-b2e.3: the comments of the sessions --past-the-horizon
# --evaluation=tables writes, where a score of the paragraphs above would be a
# material count. The values are those of reference.txt under the tables.
TABLES_PREFACE = """
Restaged by fisher-b2e.3 on 2026-12-05 for fisher-b2e.4, which moves this
file over its namesake in verification/expectations/syzygy/sessions/search/. The search then
evaluates a position by PeSTO's piece-square tables (fisher-r6y D162, D163):
the scores below that are not table results come from them, not from the
material count. verification/expectations/piece-square-tables/uci/README.md lists each
changed value, old and new.
"""
TABLES_HEADERS = dict(PAST_HEADERS)
TABLES_HEADERS["won-capture"] = """
Black to move, a knight and a pawn against a pawn: 5 pieces, outside the
3 and 4 piece tables. d4e5 (Kxe5) leaves a king, knight and pawn against a
king, a win in the table, so with the tables d4e5 scores cp 19999 from
depth 2, the win at ply 1, as before. At depth 1 nothing is probed, and
past the horizon White's king takes the knight after d4e5 (g3f2): d4e5
scores cp 117, with d4d5 and d4e4, and f2d3 alone is best (cp 314).
"""
TABLES_HEADERS["won-capture-mate"] = """
White to move, two rooks against a pawn: 5 pieces. h5h7 (Rxh7+) leaves two
rooks against a king, a win in the table, and mates on the next move but
one. At depth 2 the mate lies past the horizon, where only captures,
promotions to a queen and replies to check are tried, and h5h7 scores cp
19999, the win at ply 1. From depth 3 the checkmate at ply 3 is found on
the horizon (D141), beyond the table's bound, and h5h7 scores mate 2. At
depth 1 nothing is probed: h5h7 scores cp 1062 and f6f7 cp 1053.
"""
TABLES_HEADERS["drawn-capture"] = """
Black to move, two knights against a pawn. d3e5 (Nxe5) wins the pawn and
leaves two knights against a king: at depth 1, where nothing is probed, the
best move (cp 551), but a draw in the table, so D128 scores it cp 0 from
depth 2 and the variation ends there. With the tables, the moves that keep
White's pawn on the board, 5 pieces and outside the tables, score by the
evaluation: d3c5 and d3f4 share cp 448 at depth 2, and d3c5 alone is best
at depths 3 and 4 (cp 486).
"""
TABLES_HEADERS["lost-capture"] = """
Black to move with king alone against rook and two pawns. c5c6 (Kxc6) takes
the rook and leaves a king against two pawns: the best move at depth 1,
where nothing is probed (cp -277), but a loss in the table, so D128 scores
it cp -19999 from depth 2, the loss at ply 1, and a move that keeps 5
pieces on the board is chosen instead: cp -851 at depth 2, cp -1010 at
depth 3 and cp -1517 at depth 4.
"""

PAST_WITHOUT_TABLES = """
The same root with no SyzygyPath: no table is loaded, nothing is probed, and
every score, variation and bestmove is the one plain minimax with the draws
gives, looking past the horizon (fisher-wkh's claim "With no path set,
nothing changes", once fisher-esh.5 has changed the search). No tbhits.
Root moves: every legal root move in its own variation (MultiPV, D12, D13),
so every root move's score is shown, best first. Ties leave the moves open
(D48); a literal pv only where one root move holds the score and one
variation reaches it. A variation may run past the depth (D143). {nodes} at
every depth, as for MultiPV above 1.
"""

PAST_COMMON = """
Scores: reference.py --past-the-horizon, plain minimax with the draws of
D119 and the tables of D128 probed by python-chess 1.11.2 inside the depth
only, and its output in ../reference.txt. The reference in the tests of
search that looks past the horizon, probing by shakmaty-syzygy 0.28.1, gives
every score of ../root-scores.tsv.
Produced by search.py sessions --past-the-horizon; do not edit by hand.
"""

def literal_slots(results):
    """Per slot: (score, literal variation or "{pv}", move)."""
    slots = []
    for score, move, unique in results:
        tied = sum(1 for s, _, _ in results if s == score) > 1
        pv = " ".join(m.uci() for m in unique) if unique and not tied else "{pv}"
        slots.append((score, pv, move))
    return slots


def below_root(board, tables):
    """The tables the search probes below the root `board`: `tables`, or none
    when D137 turns probing inside the tree off (reference.probes_inside).
    Every calculation of a score interval or of tbhits goes through it, as
    reference.root_scores does."""
    return tables if reference.probes_inside(board, tables) else reference.NO_TABLES


def tree_keys(board, remaining, largest, seen):
    """Every position below the root to `remaining` plies, by python-chess's
    sameness (the key of a position hash): the set of (draw, may probe)
    pairs it meets on different paths. May probe is whether D128's
    conditions on the position hold: no more than `largest` pieces (0 when
    nothing is probed below the root), a halfmove clock of 0, no castling
    right. Positions at the horizon are left out: nothing is probed or
    remembered there."""
    for move in list(board.legal_moves):
        board.push(move)
        drawn = reference.draw_by_rule(board)
        probed = (
            len(board.piece_map()) <= largest
            and board.halfmove_clock == 0
            and not board.castling_rights
        )
        if remaining > 1:
            seen.setdefault(board._transposition_key(), set()).add((drawn, probed))
        if not drawn and remaining > 1:
            tree_keys(board, remaining - 1, largest, seen)
        board.pop()


def mixed_keys(board, depth, tables):
    """The positions met on two paths, below the root and above the
    horizon, where D128's conditions hold on one and not on the other, with
    the tables probed below the root."""
    seen = {}
    tree_keys(board, depth, below_root(board, tables).largest, seen)
    return {key for key, v in seen.items() if len({p for _, p in v}) > 1}, seen


def interval(board, remaining, ply, tables, mixed):
    """reference.negamax's score as an interval: at a position of `mixed`,
    either the score probed or the score not probed, as a remembered score
    from the other path could give. Returns (low, high)."""
    if reference.draw_by_rule(board):
        return 0, 0
    if remaining == 0:
        # Nothing is probed or remembered at the horizon or past it, so the
        # score there is one score: the material, or past the horizon the
        # rule of reference.past_the_horizon.
        m, _ = reference.at_the_horizon(board, ply)
        return m, m
    if board._transposition_key() in mixed:
        options = [scored_interval(board, remaining, ply, tables, mixed, probe)
                   for probe in (True, False)]
        return min(o[0] for o in options), max(o[1] for o in options)
    probe = (len(board.piece_map()) <= tables.largest and board.halfmove_clock == 0
             and not board.castling_rights)
    return scored_interval(board, remaining, ply, tables, mixed, probe)


def scored_interval(board, remaining, ply, tables, mixed, probe):
    lower = upper = None
    if probe and tables.largest:
        try:
            wdl = tables.tablebase.probe_wdl(board)
        except chess.syzygy.MissingTableError:
            wdl = None
        if wdl in (-1, 0, 1):
            return wdl, wdl
        if wdl == 2:
            lower = reference.TB - ply
        elif wdl == -2:
            upper = -(reference.TB - ply)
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
    """Each root move's score interval, from the root's color, with the
    tables probed below the root (D137)."""
    tables = below_root(board, tables)
    out = {}
    for move in list(board.legal_moves):
        board.push(move)
        low, high = interval(board, depth - 1, 1, tables, mixed)
        board.pop()
        out[move] = (-high, -low)
    return out


def root_move_probed(board, tables):
    """Whether some root move reaches a position that D128 probes once a ply
    of depth remains below it, and that a loaded table holds: every search
    visits each root move, so it probes that position from depth 2. False
    when D137 turns probing below the root off."""
    if not reference.probes_inside(board, tables):
        return False
    for move in list(board.legal_moves):
        board.push(move)
        try:
            counted = tables.probes
            held = not reference.draw_by_rule(board) and tables.wdl(board) is not None
            tables.probes = counted
            if held:
                return True
        finally:
            board.pop()
    return False


def tbhits_token(board, depth, tables, probes):
    """The tbhits of a finished depth: TBHITS_POSITIVE where a probe must have
    succeeded, TBHITS_NONE where the reference's whole tree to that depth
    probes nothing (any search visits part of that tree)."""
    if depth >= 2 and root_move_probed(board, tables):
        return TBHITS_POSITIVE
    if probes == 0:
        return TBHITS_NONE
    raise SystemExit(f"{board.fen()} at depth {depth}: tbhits is neither surely positive nor 0; nothing written")


# D137's check, on a root the tables hold (fisher-wkh.4's review): random-3:320
# of root-ranks.tsv at depth 2. With DTZ, nothing is probed below it and
# c6c5 is scored by the evaluation with nothing probed; with the WDL files
# alone the root is won, probing stays on, and c6c5 scores cp 19999. With
# nothing probed, c6c5 is the plain minimax score of the evaluation:
# cp 100 by material, and cp 65 under --evaluation=tables (fisher-b2e.3,
# 2026-12-05, from ../../searchmoves/reference.py at depth 2 with and
# without --past-the-horizon, both --evaluation=tables; no capture or check
# is in reach, so both forms agree).
D137_ROOT = "8/8/2p5/8/8/8/k7/4K3 b - - 0 1"
D137_UNPROBED = {"material": "cp 100", "tables": "cp 65"}
D137_CASES = [
    # (DTZ loaded, c6c5's score by evaluation, tbhits at depth 2)
    (True, D137_UNPROBED, TBHITS_NONE),
    (False, {"material": "cp 19999", "tables": "cp 19999"}, TBHITS_POSITIVE),
]


def check_d137(tables_dir):
    """The intervals and tbhits of command_sessions follow D137 as
    reference.root_scores does, with DTZ and with the WDL files alone:
    every root move's score lies in its interval, which is exact, and
    tbhits is the token D137 gives. Raises SystemExit if not."""
    board = chess.Board(D137_ROOT)
    for dtz, c6c5, hits in D137_CASES:
        tables = reference.Tables([tables_dir], dtz=dtz)
        kind = "DTZ" if dtz else "WDL only"
        mixed, _ = mixed_keys(board, 2, tables)
        before = tables.probes
        results = reference.root_scores(board, 2, tables)
        probes = tables.probes - before
        ranges = root_intervals(board, 2, tables, mixed)
        for score, move, _ in results:
            low, high = ranges[move]
            if not low == score == high:
                raise SystemExit(
                    f"D137 ({kind}) on {D137_ROOT} at depth 2: {move.uci()} scores "
                    f"{reference.uci_score(score)}, outside its interval "
                    f"[{reference.uci_score(low)}, {reference.uci_score(high)}]; nothing written")
        scored = {move.uci(): reference.uci_score(score) for score, move, _ in results}
        expected = c6c5[reference.EVALUATION]
        if scored["c6c5"] != expected:
            raise SystemExit(f"D137 ({kind}): c6c5 scores {scored['c6c5']}, not {expected}; nothing written")
        token = tbhits_token(board, 2, tables, probes)
        if token != hits:
            raise SystemExit(f"D137 ({kind}): tbhits {token} at depth 2, not {hits}; nothing written")


def records(session):
    """The lines of a session that are not comments."""
    return [line for line in session.split("\n") if line and not line.startswith("#")]


def comment(text):
    return "".join(f"# {line}\n" if line else "#\n" for line in text.strip("\n").split("\n"))


# Where --past-the-horizon writes, and what it says about itself.
PAST = HERE / "past-the-horizon"
PAST_SOURCE = (
    "# Written by fisher-esh.8 on 2026-12-02 with search.py sessions "
    f"--past-the-horizon on python-chess {chess.__version__}.\n"
)


def command_sessions(tables_dir, past=False):
    reference.PAST_THE_HORIZON = past
    tables = reference.Tables([tables_dir])
    assert tables.largest == 4, tables.largest
    check_d137(tables_dir)
    source = PAST_SOURCE if past else SOURCE
    scores = [
        "# Every root move's exact score from reference.py"
        + (" --past-the-horizon, for the" if past else ", for the search test of"),
        ("# search tests of fisher-esh.5" if past else "# fisher-wkh.5")
        + ". Fields split at tabs: session, root FEN, tables",
        "# (verification/fixtures/syzygy, or - for none), depth, root move, score as UCI writes",
        "# it, the principal variation when exactly one reaches the score ({pv}",
        "# otherwise), and robust: yes when no remembered score can change the",
        "# score, no when a position below is probed on one path and not on",
        "# another (" + ("../../syzygy/search/" if past else "") + "README.md, Remembered scores).",
        source.rstrip("\n"),
    ]
    if reference.EVALUATION == "tables":
        # fisher-b2e.3: say how a table scored by the tables was written.
        scores.append("# Restaged by fisher-b2e.3 on 2026-12-05 with search.py sessions"
                      + (" --past-the-horizon" if past else "")
                      + " --evaluation=tables (PeSTO's tables, verification/expectations/piece-square-tables/README.md).")
    text = []
    home = PAST if past else HERE
    out = home / "uci"
    written = {}
    for name, fen, depth, scored_depth in ROOTS:
        board = chess.Board(fen)
        multipv = board.legal_moves.count()
        mixed, seen = mixed_keys(board, scored_depth, tables)
        mixed_draw = sum(1 for v in seen.values() if len({d for d, _ in v}) > 1)
        assert mixed_draw == 0, (name, mixed_draw)
        for with_tables in (True, False):
            used = tables if with_tables else reference.NO_TABLES
            session_name = name if with_tables else f"{name}-no-path"
            label = "verification/fixtures/syzygy" if with_tables else "-"
            text.append(f"session {session_name}\nroot {board.fen()}\ntables {label}")
            text.append(
                f"legal root moves {multipv}; positions in the tree to depth {scored_depth}: "
                f"{len(seen)}; drawn on one path and not another: {mixed_draw}; "
                f"probed on one path and not another: {len(mixed) if with_tables else 0}"
            )
            # Without tables every root move is shown, as fisher shows it
            # today; with them, the best variation alone (see COMMON).
            shown = multipv if not with_tables else 1
            session = [f"> setoption name MultiPV value {shown}"]
            if with_tables:
                session.append("> setoption name SyzygyPath value verification/fixtures/syzygy")
                session.append(FOUND)
            session.append(f"> position fen {fen}")
            session.append(f"> go depth {depth}")
            before = used.probes
            best = "{legal}"
            for d in range(1, scored_depth + 1):
                probes_before = used.probes
                results = reference.root_scores(board, d, used)
                probes = used.probes - probes_before
                tbhits = (f" tbhits {tbhits_token(board, d, used, probes)}"
                          if with_tables and d <= depth else "")
                ranges = root_intervals(board, d, used, mixed if with_tables else set())
                text.append(f"depth {d}" + ("" if d <= depth else
                            " (root-scores.tsv only: past the session's depth)")
                            + (f"; probes {probes}" if with_tables else "")
                            + (f"; tbhits {tbhits.split()[-1]}" if tbhits else ""))
                slots = literal_slots(results)
                for k, (score, pv, move) in enumerate(slots, 1):
                    low, high = ranges[move]
                    assert low <= score <= high, (session_name, d, move, low, score, high)
                    robust = "yes" if low == high else "no"
                    unique = results[k - 1][2]
                    full = " ".join(m.uci() for m in unique) if unique else "{pv}"
                    note = "" if robust == "yes" else (
                        f" (a remembered score could give {reference.uci_score(low)}"
                        f" to {reference.uci_score(high)})")
                    text.append(f"    {k:2} {move.uci()} {reference.uci_score(score)} pv {full}{note}")
                    scores.append(
                        "\t".join([session_name, fen, label, str(d), move.uci(),
                                   reference.uci_score(score), full, robust])
                    )
                if d > depth:
                    continue
                top_score, top_move, top_unique = results[0]
                others = [ranges[m][1] for _, m, _ in results[1:]]
                held = ranges[top_move] == (top_score, top_score) and all(h < top_score for h in others)
                if with_tables:
                    # The best score holds whatever is remembered when no root
                    # move's interval reaches past it.
                    assert max(lo for lo, _ in ranges.values()) == top_score == max(
                        hi for _, hi in ranges.values()), (session_name, d)
                    pv = " ".join(m.uci() for m in top_unique) if held and top_unique else "{pv}"
                    session.append(INFO.format(
                        d=d, k=1, s=reference.uci_score(top_score), pv=pv, tbhits=tbhits))
                else:
                    for k, (score, pv, move) in enumerate(slots, 1):
                        session.append(INFO.format(
                            d=d, k=k, s=reference.uci_score(score), pv=pv, tbhits=tbhits))
                top = [m for s, m, _ in results if s == top_score]
                best = top_move.uci() if len(top) == 1 and (held or not with_tables) else "{legal}"
            text.append(f"probes {used.probes - before}\n")
            session.append(f"< bestmove {best}")
            session += ["> quit", "! exit"]
            if past:
                tables_evaluated = reference.EVALUATION == "tables"
                header = (
                    (TABLES_PREFACE if tables_evaluated else "")
                    + PAST_PREFACE.format(name=f"{session_name}.uci")
                    + (TABLES_HEADERS if tables_evaluated else PAST_HEADERS)[name]
                    + (WITH_TABLES if with_tables else PAST_WITHOUT_TABLES)
                    .replace("../../uci/found-files.uci", "../../../uci/syzygy/found-files.uci")
                    .replace("(README.md,", "(../../../syzygy/search/README.md,")
                    + (PAST_COMMON.replace("--past-the-horizon; do not edit",
                                           "--past-the-horizon\n--evaluation=tables; do not edit")
                       if tables_evaluated else PAST_COMMON)
                )
            else:
                header = (
                    "Staged by fisher-wkh.4 on 2026-11-30 for fisher-wkh.5 and fisher-a2q.7.\n"
                    + HEADERS[name]
                    + (WITH_TABLES if with_tables else WITHOUT_TABLES)
                    + COMMON
                )
            content = comment(header) + "\n" + "\n".join(session) + "\n"
            at_the_horizon = HERE / "uci" / f"{session_name}.uci"
            if past and not at_the_horizon.exists():
                raise SystemExit(f"{at_the_horizon} is missing: run sessions first; nothing written")
            if past and records(content) == records(at_the_horizon.read_text()):
                # Every record holds whether the search stops at the horizon
                # or looks past it: the session stays as it is.
                text.append(f"(uci/{session_name}.uci holds past the horizon: not written)\n")
                continue
            written[out / f"{session_name}.uci"] = content
    rows = sum(1 for line in scores if not line.startswith("#"))
    if rows != ROOT_SCORE_ROWS:
        raise SystemExit(f"root-scores.tsv would hold {rows} root moves, not {ROOT_SCORE_ROWS}; nothing written")
    out.mkdir(parents=True, exist_ok=True)
    for path, content in written.items():
        path.write_text(content)
    (home / "root-scores.tsv").write_text("\n".join(scores) + "\n")
    (home / "reference.txt").write_text(
        "# reference.py's output for every session, written by search.py sessions"
        + (" --past-the-horizon" if past else "") + ".\n"
        + source + "\n" + "\n".join(text)
    )


# Root ranking, Stockfish 19 src/syzygy/tbprobe.cpp at sf_19.
MAX_DTZ = 1 << 18  # line 106
WDL_TO_RANK = {-2: -MAX_DTZ, -1: -MAX_DTZ + 101, 0: 0, 1: MAX_DTZ - 101, 2: MAX_DTZ}  # line 1872


def dtz_before_zeroing(wdl):
    """tbprobe.cpp lines 177 to 183."""
    return {2: 1, 1: 101, -1: -101, -2: -1}.get(wdl, 0)


def dtz_is_dtm(board):
    """position.h lines 346 to 349: pawnless, and 3 pieces, or 4 with no
    queen and no rook."""
    pieces = len(board.piece_map())
    return not board.pawns and (
        pieces == 3 or (pieces == 4 and not (board.queens | board.rooks))
    )


class Witnesses:
    """python-chess and shakmaty-syzygy, asked the same positions."""

    def __init__(self, probe, directories):
        self.tablebase = chess.syzygy.Tablebase()
        for directory in directories:
            self.tablebase.add_directory(str(directory))
        self.probe = probe
        self.directories = [str(d) for d in directories]
        self.cache = {}

    def ask(self, boards):
        """WDL (after zeroing) and DTZ of each board; both witnesses agree."""
        fens = [b.fen() for b in boards if b.fen() not in self.cache]
        if fens:
            out = subprocess.run(
                [self.probe, *self.directories],
                input="\n".join(fens) + "\n",
                capture_output=True,
                text=True,
                check=True,
            ).stdout
            theirs = {}
            for line in out.splitlines():
                fen, wdl, dtz = line.split("\t")
                theirs[fen] = (int(wdl), int(dtz))
            for fen in fens:
                board = chess.Board(fen)
                ours = (self.tablebase.probe_wdl(board), self.tablebase.probe_dtz(board))
                if ours != theirs[fen]:
                    raise SystemExit(f"the witnesses disagree on {fen}: python-chess {ours}, shakmaty-syzygy {theirs[fen]}; nothing written")
                self.cache[fen] = ours
        return [self.cache[b.fen()] for b in boards]


def rank_root_moves(board, witnesses):
    """Every root move with Stockfish 19's root_probe (rankDTZ as the search
    calls it: false, or true when dtz_is_dtm) and root_probe_wdl, both with
    Syzygy50MoveRule true and no earlier positions.

    Returns (rank_dtz, rows): rows of (move, zeroing, child WDL, child DTZ,
    dtz, DTZ rank, WDL rank)."""
    rank_dtz = dtz_is_dtm(board)
    cnt50 = board.halfmove_clock
    rows = []
    children = []
    for move in board.legal_moves:
        board.push(move)
        children.append(board.copy(stack=False))
        board.pop()
    results = witnesses.ask(children)
    for move, child, (child_wdl, child_dtz) in zip(list(board.legal_moves), children, results):
        zeroing = child.halfmove_clock == 0
        # tbprobe.cpp lines 1812 to 1835. No earlier positions: is_repetition(1)
        # is false; is_draw(1) is a clock of 100 or more without checkmate.
        if zeroing:
            dtz = dtz_before_zeroing(-child_wdl)
        elif child.halfmove_clock >= 100 and not child.is_checkmate():
            dtz = 0
        else:
            dtz = -child_dtz
            dtz = dtz + 1 if dtz > 0 else dtz - 1 if dtz < 0 else 0
        if child.is_check() and dtz == 2 and not any(child.legal_moves):
            dtz = 1
        # Lines 1844 to 1848, rep false.
        if dtz > 0:
            r = MAX_DTZ - (dtz if rank_dtz else 0) if dtz + cnt50 <= 99 else MAX_DTZ // 2 - (dtz + cnt50)
        elif dtz < 0:
            r = -MAX_DTZ - (dtz if rank_dtz else 0) if -dtz * 2 + cnt50 < 100 else -MAX_DTZ // 2 + (-dtz + cnt50)
        else:
            r = 0
        # root_probe_wdl, lines 1884 to 1894: is_draw(1) gives a draw.
        if child.halfmove_clock >= 100 and not child.is_checkmate():
            wdl = 0
        else:
            wdl = -child_wdl
        rows.append((move, zeroing, child_wdl, child_dtz, dtz, r, WDL_TO_RANK[wdl]))
    return rank_dtz, rows


ROOT_KINDS = {2: "won", 1: "cursed", 0: "drawn", -1: "blessed", -2: "lost"}


# 4-piece roots of minor pieces alone, where root_probe ranks by DTZ
# (dtz_is_dtm): random-4.tsv holds no won or lost one.
CHOSEN = [
    ("chosen:1", 4, "won", "8/8/8/4k3/8/8/8/KBN5 w - - 0 1"),
    ("chosen:2", 4, "lost", "8/8/8/4k3/8/8/8/KBN5 b - - 0 1"),
    ("chosen:3", 4, "won", "8/8/8/4k3/8/8/2B5/K1B5 w - - 0 1"),
]


def pick_roots(rng, per_kind):
    """From the staged random rows: per piece count and kind, `per_kind`
    roots with legal moves, chosen with the seed."""
    picked = []
    for pieces in (3, 4, 5):
        lines = [l.rstrip("\n").split("\t") for l in (HERE.parent / f"random-{pieces}.tsv").open()
                 if l.strip() and not l.startswith("#")]
        head, rows = lines[0], lines[1:]
        by_kind = {}
        for row in rows:
            record = dict(zip(head, row))
            if record["kind"] in ("checkmate", "stalemate"):
                continue
            by_kind.setdefault(int(record["wdl"]), []).append(record)
        for wdl in (2, 1, 0, -1, -2):
            candidates = by_kind.get(wdl, [])
            rng.shuffle(candidates)
            for record in candidates[:per_kind]:
                picked.append((record["id"], pieces, ROOT_KINDS[wdl], record["fen"]))
    return picked


def command_ranks(probe, tables_dir, download):
    witnesses = Witnesses(probe, [tables_dir, download])
    rng = random.Random(20261130)
    roots = pick_roots(rng, 8) + CHOSEN
    # The same won and lost roots at a halfmove clock where the fifty-move
    # rule changes the ranks: cnt50 enters both formulas.
    clocked = []
    for rid, pieces, kind, fen in roots:
        if kind in ("won", "lost") and pieces >= 4 and len([c for c in clocked if c[1] == pieces and c[2] == kind]) < 3:
            board = chess.Board(fen)
            dtz = witnesses.ask([board])[0][1]
            clock = max(0, 100 - abs(dtz) - 2) if kind == "won" else max(0, 100 - 2 * abs(dtz))
            if 0 < clock < 100:
                board.halfmove_clock = clock
                clocked.append((f"{rid}@{clock}", pieces, kind, board.fen()))
    moves_rows = [
        "# Every root move of every root in root-ranks.tsv, ranked as Stockfish 19's",
        "# Tablebases::root_probe and root_probe_wdl rank it (src/syzygy/tbprobe.cpp",
        "# at sf_19), from the WDL and DTZ both witnesses give the position after it.",
        "# Fields split at tabs: root id, move, zeroing (a capture or pawn move),",
        "# child-wdl and child-dtz (after the move, for the side to move there),",
        "# dtz (root_probe's DTZ for the move, from the root), dtz-rank, wdl-rank.",
        SOURCE.rstrip("\n") + " and shakmaty-syzygy 0.28.1.",
        "root\tmove\tzeroing\tchild-wdl\tchild-dtz\tdtz\tdtz-rank\twdl-rank",
    ]
    roots_rows = [
        "# Roots inside the tables and the root moves of the best rank. Fields split",
        "# at tabs: id (the row of random-P.tsv, with @clock when the halfmove clock",
        "# was set), pieces, kind (the root's WDL), fen, wdl and dtz (both witnesses),",
        "# rank-dtz (whether root_probe ranks by DTZ: dtz_is_dtm), best-dtz (the root",
        "# moves of the best root_probe rank) and best-wdl (of the best",
        "# root_probe_wdl rank), in python-chess's legal order, space-separated.",
        SOURCE.rstrip("\n") + " and shakmaty-syzygy 0.28.1.",
        "id\tpieces\tkind\tfen\twdl\tdtz\trank-dtz\tbest-dtz\tbest-wdl",
    ]
    if len(roots + clocked) != RANKED_ROOTS:
        raise SystemExit(f"root-ranks.tsv would hold {len(roots + clocked)} roots, not {RANKED_ROOTS}; nothing written")
    for rid, pieces, kind, fen in roots + clocked:
        board = chess.Board(fen)
        wdl, dtz = witnesses.ask([board])[0]
        rank_dtz, rows = rank_root_moves(board, witnesses)
        best_dtz = max(r[5] for r in rows)
        best_wdl = max(r[6] for r in rows)
        for move, zeroing, cw, cd, d, rd, rw in rows:
            moves_rows.append("\t".join(map(str, [rid, move.uci(), "yes" if zeroing else "no", cw, cd, d, rd, rw])))
        roots_rows.append("\t".join([
            rid, str(pieces), kind, fen, str(wdl), str(dtz), "yes" if rank_dtz else "no",
            " ".join(r[0].uci() for r in rows if r[5] == best_dtz),
            " ".join(r[0].uci() for r in rows if r[6] == best_wdl),
        ]))
        check_ranks(board, wdl, rows)
    (HERE / "root-moves.tsv").write_text("\n".join(moves_rows) + "\n")
    (HERE / "root-ranks.tsv").write_text("\n".join(roots_rows) + "\n")


def check_ranks(board, wdl, rows):
    """The best rank keeps the root's result: a won root's best moves win,
    a drawn root's draw, a lost root's moves all lose."""
    best = max(r[6] for r in rows)
    expected = WDL_TO_RANK[wdl] if board.halfmove_clock == 0 else None
    if expected is not None and best != expected:
        raise SystemExit(f"{board.fen()}: best WDL rank {best}, root WDL {wdl}; nothing written")


def command_won(probe, tables_dir, download):
    """Won roots for self-play: the side to move wins (WDL 2), from the
    staged random rows with 3, 4 and 5 pieces, chosen with the seed."""
    witnesses = Witnesses(probe, [tables_dir, download])
    rng = random.Random(20261201)
    lines = [
        "# Won roots for self-play.py: the side to move wins under the fifty-move",
        "# rule (WDL 2, both witnesses): the chosen roots of minor pieces, then for",
        "# each piece count the longest win (largest DTZ) of each set of pieces among",
        "# the random rows, longest first. Fields split at tabs: id (the row of",
        "# random-P.tsv, or chosen:N of root-ranks.tsv), pieces, fen, dtz (both",
        "# witnesses), tables (committed:",
        "# verification/fixtures/syzygy alone; download: also the directory",
        "# scripts/maintenance/fetch-syzygy fills).",
        SOURCE.rstrip("\n") + " and shakmaty-syzygy 0.28.1.",
        "id\tpieces\tfen\tdtz\ttables",
    ]
    for rid, pieces, kind, fen in CHOSEN:
        if kind == "won":
            wdl, dtz = witnesses.ask([chess.Board(fen)])[0]
            assert wdl == 2, fen
            lines.append("\t".join([rid, str(pieces), fen, str(dtz), "committed"]))
    for pieces, count in ((3, 6), (4, 12), (5, 12)):
        rows = [l.rstrip("\n").split("\t") for l in (HERE.parent / f"random-{pieces}.tsv").open()
                if l.strip() and not l.startswith("#")]
        head, rows = rows[0], rows[1:]
        records = [dict(zip(head, row)) for row in rows]
        won = [r for r in records if r["wdl"] == "2" and r["kind"] == "random"]
        rng.shuffle(won)
        # The longest win of each set of pieces, then the longest of those:
        # the self-play has to make progress before the fifty-move rule.
        longest = {}
        for record in won:
            material = board_material(chess.Board(record["fen"]))
            if material not in longest or int(record["dtz"]) > int(longest[material]["dtz"]):
                longest[material] = record
        chosen = sorted(longest.values(), key=lambda r: -int(r["dtz"]))[:count]
        for record in chosen:
            board = chess.Board(record["fen"])
            wdl, dtz = witnesses.ask([board])[0]
            assert wdl == 2, record
            lines.append("\t".join([record["id"], str(pieces), record["fen"], str(dtz),
                                    "committed" if pieces <= 4 else "download"]))
    won = sum(1 for line in lines if not line.startswith("#")) - 1
    if won != WON_ROOTS:
        raise SystemExit(f"won-roots.tsv would hold {won} roots, not {WON_ROOTS}; nothing written")
    (HERE / "won-roots.tsv").write_text("\n".join(lines) + "\n")


def board_material(board):
    """The pieces of each color, the side to move's first, as KQRvKP."""
    order = "KQRBNP"
    def side(color):
        return "".join(sorted((p.symbol().upper() for p in board.piece_map().values() if p.color == color), key=order.index))
    return side(board.turn) + "v" + side(not board.turn)


def main():
    sys.argv[1:] = reference.evaluation_switch(sys.argv[1:])
    command = sys.argv[1] if len(sys.argv) > 1 else ""
    if command == "sessions" and len(sys.argv) == 3:
        command_sessions(sys.argv[2])
    elif command == "sessions" and len(sys.argv) == 4 and sys.argv[2] == "--past-the-horizon":
        command_sessions(sys.argv[3], past=True)
    elif command == "ranks" and len(sys.argv) == 5:
        command_ranks(*sys.argv[2:])
    elif command == "won" and len(sys.argv) == 5:
        command_won(*sys.argv[2:])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

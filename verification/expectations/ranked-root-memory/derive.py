"""Derives the expected values of fisher-18i8.1 without running fisher.

Written on 2026-12-19 for fisher-18i8.1 by an author who implements nothing in
fisher-18i8 (fisher-r6y D192). Nothing here comes from fisher's output: the
fisher runs that found and reproduce the cases are in discovery.txt, apart from
this derivation.

Every score is a score of plain minimax under fisher's rules at main
2f507150316536277c01e3fe6514d5bb8dd2738b, taken twice:

- the staged reference ../syzygy/search/reference.py with --past-the-horizon
  and --evaluation=tables (D119, D128, D137, D141, D142, D151, D162), given
  the rule of D198 by the one filter that
  ../past-the-horizon/iteration-17/DERIVATION.md adds to its line 320;
- `Minimax` below, written for this ticket from the same decisions, which
  shares only PeSTO (../piece-square-tables/pesto.py), the D196 exchange value
  (../static-exchange-evaluation/exchange.py) and the table files with it.

Every table result comes from python-chess 1.11.2 (chess.syzygy) and from
shakmaty-syzygy through ../syzygy/shakmaty-probe, which must agree on every
position probed. The root ranks are those of Stockfish 19's
Tablebases::rank_root_moves as ../syzygy/search/search.py applies them
(rank_root_moves), and the root scores at a ranked root are D154's.

Usage, from the repository root, with python-chess 1.11.2 and the probe built
as ../syzygy/README.md says:

    python3 -I verification/expectations/ranked-root-memory/derive.py PROBE OUT
    python3 -I verification/expectations/ranked-root-memory/derive.py PROBE --check

The first writes the generated files into the directory OUT. The second
writes them into a temporary directory and compares them byte for byte with
the committed ones. Every cross-check, the sessions' included, runs before the
first file is written, so either stops without writing when one fails.
"""

import filecmp
import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

import chess
import chess.syzygy

HERE = Path(__file__).resolve().parent
EXPECTATIONS = HERE.parent
ROOT = EXPECTATIONS.parent.parent
FIXTURE = ROOT / "verification" / "fixtures" / "syzygy"
FIXTURE_NAME = "verification/fixtures/syzygy"
sys.path.insert(0, str(EXPECTATIONS / "syzygy" / "search"))
sys.path.insert(0, str(EXPECTATIONS / "static-exchange-evaluation"))
sys.path.insert(0, str(EXPECTATIONS / "piece-square-tables"))
import exchange  # noqa: E402
import pesto  # noqa: E402
import reference  # noqa: E402
import search  # noqa: E402

GENERATED = ("root-scores.tsv", "tables.tsv", "ranks.tsv", "sessions.tsv", "derivation.txt")

# The staged reference, past the horizon, with PeSTO and with D198: the filter
# of ../past-the-horizon/iteration-17/DERIVATION.md. reference.py calls
# in_capture_group only in the comprehension that line names, so narrowing it
# is the same filter.
reference.PAST_THE_HORIZON = True
reference.EVALUATION = "tables"
_in_capture_group = reference.in_capture_group


def _d198(board, move):
    return _in_capture_group(board, move) and (
        not board.is_capture(move) or exchange.value(board, move) >= 0
    )


reference.in_capture_group = _d198
MATE = reference.MATE
TB = reference.TB

# The cases. Each pair is played in one session: the first search, then the
# second, with the transposition table kept between them.
SHARED = "8/8/4K3/k7/8/1p6/2P5/8 w - - 0 2"
FORWARD_FIRST = ("8/8/4K3/k7/1p6/8/2P5/8 b - - 0 1", 2, ("b4b3",))
FORWARD_SECOND = ("8/8/4K3/k7/2p5/1P6/2P5/8 b - - 0 1", 2, ("a5b4", "c4b3"))
FORWARD_SECOND_ALL = ("8/8/4K3/k7/2p5/1P6/2P5/8 b - - 0 1", 2, ())
FORWARD_FIRST_OTHER = ("8/8/4K3/k7/1p6/8/2P5/8 b - - 0 1", 2, ("a5b6",))
FORWARD_FIRST_SHALLOW = ("8/8/4K3/k7/1p6/8/2P5/8 b - - 0 1", 1, ("b4b3",))
REVERSE_FIRST = ("8/4p3/3k4/5p2/8/8/8/1QK5 w - - 0 1", 3, ("b1f5",))
REVERSE_SECOND = ("8/4p3/3k4/5Q2/8/8/8/2K5 b - - 0 1", 2, ())
# C2, found by Fable (Claude Fable 5.2) for the coordinator: a forward case
# whose second search is unrestricted.
C2_SHARED = "8/8/1K6/2n5/5k2/5P2/8/8 b - - 0 1"
C2_FIRST = ("8/8/1K6/2n5/5k2/8/5P2/8 w - - 0 1", 2, ("f2f3",))
C2_SECOND = ("8/8/1K6/2n5/5k2/5p2/4P3/8 w - - 0 1", 2, ())


# Why a table result was read. root-ranking: the root moves a search may play
# (after searchmoves), which is what it ranks and what decides whether its
# root is ranked (D137, D154), as Stockfish 19's root_probe ranks its root
# moves. root-inventory, supplemental: every legal root move, searched or not,
# which the shared reference's probes_inside and search.py's rank_root_moves
# ask (their all-legal limitation); no engine ranks the excluded moves.
# eligible-walk: a position inside
# the depth that D128 makes eligible (at most 4 pieces, clock 0, no castling
# right, a remaining depth of at least 1, below a root that is not ranked), in
# the walk of a searched root move. fact: a statement of derivation.txt.
# hypothesis: H1 and H2 only, never an expected value.
USES = ("root-ranking", "root-inventory", "eligible-walk", "fact", "hypothesis")
LOG = []


class Recorded:
    """reference.py's tablebase, recording every successful read so that
    derive() can ask both witnesses about it."""

    def __init__(self, inner, use):
        self.inner = inner
        self.use = use

    def probe_wdl(self, board):
        value = self.inner.probe_wdl(board)
        LOG.append((self.use, board.fen(), "wdl", value))
        return value

    def probe_dtz(self, board):
        value = self.inner.probe_dtz(board)
        LOG.append((self.use, board.fen(), "dtz", value))
        return value


def tables_for(use):
    """reference.Tables on the fixture, its reads recorded under `use`."""
    loaded = reference.Tables([str(FIXTURE)])
    loaded.tablebase = Recorded(loaded.tablebase, use)
    return loaded


class Probe:
    """Both table witnesses. Every position asked is asked of both."""

    def __init__(self, probe):
        self.probe = probe
        self.tablebase = chess.syzygy.open_tablebase(str(FIXTURE))
        self.asked = {}
        self.uses = {}
        # Every request as it is made, (use, full FEN), before the cache is
        # consulted, so that a repeated request is recorded too.
        self.requests = []

    def ask(self, board, use):
        """(wdl, dtz) from python-chess, after shakmaty-syzygy agrees. `use`
        says why the derivation needed it (USES)."""
        fen = board.fen()
        if use not in USES:
            raise SystemExit(f"unknown use {use}")
        self.requests.append((use, fen))
        self.uses.setdefault(fen, set()).add(use)
        if fen not in self.asked:
            ours = (self.tablebase.probe_wdl(board), self.tablebase.probe_dtz(board))
            if parse_answer(fen, f"{fen}\t{ours[0]}\t{ours[1]}\n") != ours:
                fail(f"python-chess gives an invalid answer for {fen}: {ours}")
            run = subprocess.run([self.probe, str(FIXTURE)], input=fen + "\n", capture_output=True, text=True)
            if run.returncode != 0:
                fail(f"shakmaty-probe exits with {run.returncode} on {fen}: {run.stderr.strip()}")
            theirs = parse_answer(fen, run.stdout)
            if ours != theirs:
                fail(f"the witnesses disagree on {fen}: {ours} and {theirs}")
            self.asked[fen] = ours
        return self.asked[fen]


def parse_answer(fen, stdout):
    """shakmaty-probe's answer for one requested FEN, accepted only in the
    form ../syzygy/shakmaty-probe/src/main.rs writes it: exactly one line of
    three tab-separated fields, the requested full FEN echoed, a WDL from -2
    to 2 and an integer DTZ that agrees with it (0 for a draw, otherwise of
    the WDL's sign)."""
    lines = stdout.split("\n")
    if len(lines) != 2 or lines[1] != "":
        fail(f"shakmaty-probe gives {len(stdout.splitlines())} lines for {fen}, not one")
    fields = lines[0].split("\t")
    if len(fields) != 3:
        fail(f"shakmaty-probe gives {len(fields)} fields for {fen}, not three")
    if fields[0] != fen:
        fail(f"shakmaty-probe answers for {fields[0]!r}, not the requested {fen}")
    try:
        wdl, dtz = int(fields[1]), int(fields[2])
    except ValueError:
        fail(f"shakmaty-probe gives no integer WDL and DTZ for {fen}: {fields[1:]}")
    if fields[1] != str(wdl) or fields[2] != str(dtz):
        fail(f"shakmaty-probe spells its numbers for {fen} unusually: {fields[1:]}")
    if wdl not in (-2, -1, 0, 1, 2):
        fail(f"shakmaty-probe gives WDL {wdl} for {fen}")
    if (wdl == 0) != (dtz == 0) or (wdl > 0) != (dtz > 0):
        fail(f"shakmaty-probe gives WDL {wdl} with DTZ {dtz} for {fen}")
    return wdl, dtz


# Malformed answers that parse_answer must refuse, checked on every run before
# anything is probed: (what is wrong, the answer to FEN_CONTROL).
FEN_CONTROL = "8/8/4K3/k7/8/1p6/2P5/8 w - - 0 2"
MALFORMED = (
    ("no line", ""),
    ("two lines", f"{FEN_CONTROL}\t0\t0\n{FEN_CONTROL}\t0\t0\n"),
    ("no line ending", f"{FEN_CONTROL}\t0\t0"),
    ("two fields", f"{FEN_CONTROL}\t0\n"),
    ("four fields", f"{FEN_CONTROL}\t0\t0\t0\n"),
    ("another FEN echoed", "8/8/4K3/k7/8/1p6/2P5/8 w - - 1 2\t0\t0\n"),
    ("an error in place of the WDL", f"{FEN_CONTROL}\terror Missing table\t0\n"),
    ("a WDL out of range", f"{FEN_CONTROL}\t3\t0\n"),
    ("a padded number", f"{FEN_CONTROL}\t 0\t0\n"),
    ("a DTZ against the WDL", f"{FEN_CONTROL}\t0\t5\n"),
    ("a DTZ of the other sign", f"{FEN_CONTROL}\t2\t-3\n"),
)


def check_parse_answer():
    if parse_answer(FEN_CONTROL, f"{FEN_CONTROL}\t0\t0\n") != (0, 0):
        raise SystemExit("parse_answer refuses a well-formed answer; nothing written")
    for what, answer in MALFORMED:
        try:
            parse_answer(FEN_CONTROL, answer)
        except SystemExit:
            continue
        raise SystemExit(f"parse_answer accepts {what}; nothing written")
    return len(MALFORMED)


class Minimax:
    """Plain minimax under D119, D128, D137, D141, D142, D151 and D198, written
    for this ticket. `probing` is False below a ranked root (D137)."""

    def __init__(self, probe, tables, probing, use="eligible-walk"):
        self.use = use
        self.probe = probe
        self.tables = tables
        self.probing = probing and tables

    def score(self, board, remaining, ply):
        if ply > 0:
            # D119: a third occurrence, the fifty-move rule, insufficient material.
            if board.is_repetition(2):
                raise SystemExit(f"a position repeats below a root: {board.fen()}")
            if (board.halfmove_clock >= 100 and not board.is_checkmate()) or board.is_insufficient_material():
                return 0
        if remaining == 0:
            return self.past_the_horizon(board, ply)
        floor = ceiling = None
        if self.probing and ply > 0 and len(board.piece_map()) <= 4 and board.halfmove_clock == 0 and not board.castling_rights:
            wdl, _ = self.probe.ask(board, self.use)
            if wdl == 2:
                floor = TB - ply
            elif wdl == -2:
                ceiling = -(TB - ply)
            else:
                return wdl  # D128: a draw 0, a cursed win 1, a blessed loss -1
        moves = list(board.legal_moves)
        if not moves:
            return -(MATE - ply) if board.is_check() else 0
        best = max(self.child(board, move, remaining - 1, ply) for move in moves)
        if floor is not None:
            best = max(best, floor)
        if ceiling is not None:
            best = min(best, ceiling)
        return best

    def child(self, board, move, remaining, ply):
        board.push(move)
        try:
            return -self.score(board, remaining, ply + 1)
        finally:
            board.pop()

    def past_the_horizon(self, board, ply):
        moves = list(board.legal_moves)
        if not moves:
            return -(MATE - ply) if board.is_check() else 0
        if board.is_check():
            best, tried = None, moves
        else:
            best = pesto.evaluate(board)
            tried = [
                m for m in moves
                if (board.is_capture(m) or m.promotion == chess.QUEEN)
                and (not board.is_capture(m) or exchange.value(board, m) >= 0)
            ]
        for move in tried:
            board.push(move)
            if board.is_repetition(2):
                raise SystemExit(f"a position repeats past the horizon: {board.fen()}")
            drawn = (board.halfmove_clock >= 100 and not board.is_checkmate()) or board.is_insufficient_material()
            value = 0 if drawn else -self.past_the_horizon(board, ply + 1)
            board.pop()
            best = value if best is None else max(best, value)
        return best


def uci(score):
    return reference.uci_score(score)


def legal(board, restrict):
    moves = list(board.legal_moves)
    if restrict:
        chosen = [chess.Move.from_uci(m) for m in restrict]
        if any(m not in moves for m in chosen):
            raise SystemExit(f"searchmoves {restrict} not legal in {board.fen()}")
        moves = [m for m in moves if m in chosen]
    return moves


def ranked(board, probe, eligible):
    """Whether the root is ranked (D137, DTZ files loaded), from the moves the
    search may play: ranked_by_rule. Both walks take this one decision. The
    shared reference's probes_inside asks every legal move instead (its
    all-legal limitation, a supplemental check); here it must agree."""
    mine = ranked_by_rule(board, probe, eligible)
    if mine != (not reference.probes_inside(board.copy(), tables_for("root-inventory"))):
        raise SystemExit(f"{board.fen()}: ranked_by_rule and the all-legal reference.probes_inside disagree")
    return mine


def ranked_by_rule(board, probe, eligible):
    """D137 with the DTZ files loaded: the root has at most 4 pieces and no
    castling right, and after every root move the search may play the tables
    answer (WDL after a capture or pawn move, DTZ otherwise, nothing after a
    draw by the fifty-move rule), as Stockfish 19's root_probe asks of its
    root moves after searchmoves. The fallback to WDL alone, where a win keeps
    probing on, needs missing DTZ files and does not arise here."""
    if len(board.piece_map()) > 4 or board.castling_rights:
        return False
    for move in eligible:
        board.push(move)
        try:
            if board.halfmove_clock and board.halfmove_clock >= 100 and not board.is_checkmate():
                continue
            probe.ask(board, "root-ranking")
        except chess.syzygy.MissingTableError:
            return False
        finally:
            board.pop()
    return True


def d154(rank):
    """The D154 score of a root move's rank, under Syzygy50MoveRule true
    (search.cpp lines 2282 to 2298 in fisher's units)."""
    bound = search.MAX_DTZ // 2 - 100
    if rank >= bound:
        return TB
    if rank > 0:
        return 1
    if rank == 0:
        return 0
    if rank > -bound:
        return -1
    return -TB


class Witnesses:
    """search.rank_root_moves's interface on the two witnesses of Probe."""

    def __init__(self, probe):
        self.probe = probe

    def ask(self, boards):
        return [self.probe.ask(b, "root-inventory") for b in boards]


def reference_child(board, move, remaining, loaded):
    """reference.py's score and unique variation for one root move, as its
    root_scores gives them, without walking the root moves not searched."""
    board.push(move)
    try:
        score, below = reference.negamax(board, remaining, 1, loaded)
    finally:
        board.pop()
    return -score, ([move] + below[0] if len(below) == 1 else None)


COMPARED = []


def root_scores(probe, fen, depth, restrict, tables):
    """Rows of (depth, move, score, variation or {pv}, origin) for every root
    move searched, best first, ties in python-chess's legal order, with both
    minimax implementations agreeing on every score; for each depth, the
    positions the walks probe; and for each (depth, move), the positions the
    walk of that move probes. Both walk the searched moves only, and for every
    searched move at every depth they must probe exactly the same positions."""
    board = chess.Board(fen)
    rows = []
    searched = legal(board, restrict)
    is_ranked = tables and ranked(board, probe, searched)
    rank = {}
    if is_ranked:
        # search.py ranks every legal move (supplemental); each move's rank is
        # its own, so the eligible moves' ranks are read from it. These cases
        # need one rank among the eligible moves: Stockfish 19 fills MultiPV
        # places rank by rank, which nothing here stages.
        _, ranks = search.rank_root_moves(board, Witnesses(probe))
        rank = {r[0].uci(): r[5] for r in ranks if r[0] in searched}
        if len(set(rank.values())) != 1:
            fail(f"{fen}: the eligible root moves have ranks {sorted(set(rank.values()))}, not one rank")
    probed = {}
    by_move = {}
    for d in range(1, depth + 1):
        loaded = tables_for("eligible-walk") if tables and not is_ranked else reference.NO_TABLES
        mine = Minimax(probe, tables, not is_ranked)
        scored = []
        walked = set()
        for move in searched:
            # Each walk's reads of this move alone, as actually requested: the
            # reference's through Recorded, Minimax's at Probe.ask, cached
            # answers included, up to the comparison.
            start = len(LOG)
            theirs = reference_child(board, move, d - 1, loaded)
            their_slice = LOG[start:]
            first = len(probe.requests)
            score = mine.child(board, move, d - 1, 0)
            my_slice = probe.requests[first:]
            if any(use != "eligible-walk" for use, _, _, _ in their_slice) or any(
                use != "eligible-walk" for use, _ in my_slice
            ):
                raise SystemExit(f"{fen} depth {d} {move}: a read for another use inside the walk; nothing written")
            reads = {f for _, f, _, _ in their_slice}
            mine_reads = {f for _, f in my_slice}
            if theirs[0] != score:
                raise SystemExit(f"{fen} depth {d} {move}: reference {theirs[0]}, Minimax {score}; nothing written")
            if reads != mine_reads:
                raise SystemExit(
                    f"{fen} depth {d} {move}: the walks probe different positions: {sorted(reads ^ mine_reads)}"
                )
            COMPARED.append((fen, tables, d, move.uci()))
            by_move[(d, move.uci())] = reads
            walked |= reads
            variation = " ".join(m.uci() for m in theirs[1]) if theirs[1] else "{pv}"
            scored.append((score, move, variation))
        probed[d] = walked
        scored.sort(key=lambda r: -r[0])
        for score, move, variation in scored:
            how = origin(board, move, d, tables and not is_ranked, probe, by_move[(d, move.uci())])
            rows.append((d, move.uci(), score, variation, how))
    return is_ranked, rows, probed, by_move, rank


def origin(board, move, depth, probing, probe, walked):
    """What decides the score of a root move: `table-exact` when the position
    after it is probed and gives a draw, `table-bound` when its win or loss
    bound decides the score, `ordinary` otherwise. `walked` is what the walk
    of this move alone probes."""
    if not probing or depth < 2:
        return "ordinary"
    board.push(move)
    try:
        if len(board.piece_map()) > 4 or board.halfmove_clock or board.castling_rights:
            return "ordinary"
        if board.fen() not in walked:
            raise SystemExit(f"{board.fen()} was not probed by the walk of {move}")
        wdl, _ = probe.ask(board, "eligible-walk")
        if wdl in (-1, 0, 1):
            return "table-exact"
        start = len(LOG)
        with_tables = reference.negamax(board, depth - 1, 1, tables_for("eligible-walk"))[0]
        if not {fen for _, fen, _, _ in LOG[start:]} <= walked:
            raise SystemExit(f"origin of {move} probes outside the walk")
        without = reference.negamax(board, depth - 1, 1, reference.NO_TABLES)[0]
        return "table-bound" if with_tables != without else "ordinary"
    finally:
        board.pop()


def go_text(depth, restrict):
    return f"go depth {depth}" + (" searchmoves " + " ".join(restrict) if restrict else "")


def derive(probe_path, out):
    notes = []
    note = notes.append
    note(f"parse_answer refuses each of {check_parse_answer()} malformed shakmaty-probe answers and accepts a well-formed one.")
    probe = Probe(probe_path)

    # The shared position: both forward routes reach one full FEN.
    routes = []
    for fen, move in ((FORWARD_FIRST[0], "b4b3"), (FORWARD_SECOND[0], "c4b3")):
        board = chess.Board(fen)
        board.push_uci(move)
        routes.append(board.fen())
    if routes != [SHARED, SHARED]:
        raise SystemExit(f"the routes reach {routes}, not {SHARED}")
    note(f"b4b3 from the first root and c4b3 from the second both reach {SHARED} (halfmove clock 0).")
    board = chess.Board(REVERSE_FIRST[0])
    board.push_uci("b1f5")
    if board.fen() != REVERSE_SECOND[0]:
        raise SystemExit(f"b1f5 reaches {board.fen()}, not {REVERSE_SECOND[0]}")
    note(f"b1f5 from {REVERSE_FIRST[0]} reaches {REVERSE_SECOND[0]}, the second root of the reverse case.")
    # The positions below the second root, reached through b1f5 in the first
    # search and from the root in the second, have the same full FEN.
    via, root = chess.Board(REVERSE_FIRST[0]), chess.Board(REVERSE_SECOND[0])
    via.push_uci("b1f5")
    compared = 0
    clocks = {}
    for first in list(root.legal_moves):
        for a, b in ((via, root),):
            a.push(first)
            b.push(first)
            compared += a.fen() == b.fen() or fail(f"after {first}: {a.fen()} and {b.fen()}")
            clocks[b.halfmove_clock] = clocks.get(b.halfmove_clock, 0) + 1
            for second in list(b.legal_moves):
                a.push(second)
                b.push(second)
                compared += a.fen() == b.fen() or fail(f"after {first} {second}: {a.fen()} and {b.fen()}")
                clocks[b.halfmove_clock] = clocks.get(b.halfmove_clock, 0) + 1
                a.pop()
                b.pop()
            a.pop()
            b.pop()
    note(
        f"Reverse: the {compared} positions one and two plies below the second root have the same full FEN on both routes, "
        "clock included; their halfmove clocks: "
        + ", ".join(f"{clocks[c]} at {c}" for c in sorted(clocks)) + "."
    )
    c2_routes = []
    for fen, move in ((C2_FIRST[0], "f2f3"), (C2_SECOND[0], "e2f3")):
        board = chess.Board(fen)
        board.push_uci(move)
        c2_routes.append(board.fen())
    if c2_routes != [C2_SHARED, C2_SHARED]:
        raise SystemExit(f"the C2 routes reach {c2_routes}, not {C2_SHARED}")
    note(f"C2: f2f3 from the first root and e2f3 from the second both reach {C2_SHARED} (halfmove clock 0).")

    # The shared position's ordinary score and table result.
    shared = chess.Board(SHARED)
    for remaining in (0, 1):
        ordinary = Minimax(probe, False, False).score(shared, remaining, 1)
        if ordinary != reference.negamax(shared, remaining, 1, reference.NO_TABLES)[0]:
            raise SystemExit("the ordinary score of the shared position differs")
        note(f"Ordinary score of the shared position at ply 1, remaining depth {remaining}, for White: {ordinary}.")
    wdl, dtz = probe.ask(shared, "fact")
    note(f"Shared position: WDL {wdl}, DTZ {dtz} (a draw), so D128 scores it 0 exactly where it is probed.")

    # Root scores.
    cases = (
        ("forward", "first", FORWARD_FIRST),
        ("forward", "second", FORWARD_SECOND),
        ("forward-all", "second", FORWARD_SECOND_ALL),
        ("control-other-move", "first", FORWARD_FIRST_OTHER),
        ("control-shallow", "first", FORWARD_FIRST_SHALLOW),
        ("reverse", "first", REVERSE_FIRST),
        ("reverse", "second", REVERSE_SECOND),
        ("c2", "first", C2_FIRST),
        ("c2", "second", C2_SECOND),
    )
    lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py on python-chess "
        f"{chess.__version__}, from ../syzygy/search/reference.py (with D198) and derive.py's Minimax, which agree on every row.",
        "# tables: the SyzygyPath of the search, or none. ranked: whether the root has a tablebase rank from the moves the search may",
        "# play (D137 turns probing below it off). score: plain minimax in fisher's units, the score of the search below the root. At a",
        "# ranked root UCI reports d154 instead (D154). variation: the search's own full line where it is unique, past the horizon",
        "# included, or {pv}. At a ranked root it is not the reported variation: D154 ends that within the depth, and sessions.tsv gives",
        "# the cut line where it is proved unique (so b4b3 c2b3 at depth 1 is the search's line, and b4b3 the reported one).",
        "# origin: ordinary (no probe decides it), table-exact (a draw probed at ply 1), table-bound (a win or loss bound probed at ply 1 decides it).",
        "case\tsearch\troot\tgo\ttables\tranked\tdepth\tmove\tscore\tuci\td154\tvariation\torigin",
    ]
    ranks_lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py: supplemental, every legal root move of the three ranked roots, with",
        "# Stockfish 19's root_probe arithmetic (../syzygy/search/search.py rank_root_moves; rankDTZ false, Syzygy50MoveRule true) on",
        "# both witnesses, and its D154 score. A search ranks only the moves it may play: the forward first search ranks b4b3 alone,",
        "# the C2 first search f2f3 alone, and the reverse second search all four of its legal moves, which share one rank. best: the",
        "# top rank among every legal move listed here, an inventory no engine ranks when searchmoves leaves moves out.",
        "root\tmove\tzeroing\tchild-wdl\tchild-dtz\tdtz\trank\tbest\td154",
    ]
    results = {}
    walks = {}
    for case, which, (fen, depth, restrict) in cases:
        for tables in (True, False):
            is_ranked, rows, probed, by_move, rank = root_scores(probe, fen, depth, restrict, tables)
            walks[(case, which, tables)] = {
                "fen": fen, "tables": tables, "ranked": is_ranked, "probed": probed, "by_move": by_move, "rank": rank,
                "origin": {(d, move): how for d, move, _, _, how in rows},
            }
            d154_scores = {}
            if is_ranked:
                _, ranks = search.rank_root_moves(chess.Board(fen), Witnesses(probe))
                top = max(r[5] for r in ranks)
                for move, zeroing, cw, cd, dz, rank, _ in ranks:
                    d154_scores[move.uci()] = d154(rank)
                    if case in ("forward", "reverse", "c2") and not tables_written(ranks_lines, fen, move):
                        ranks_lines.append(
                            f"{fen}\t{move.uci()}\t{'yes' if zeroing else 'no'}\t{cw}\t{cd}\t{dz}\t{rank}\t"
                            f"{'yes' if rank == top else 'no'}\t{uci(d154(rank))}"
                        )
            results[(case, which, tables)] = [
                (d, move, score, uci(score), uci(d154_scores[move]) if move in d154_scores else "-", variation)
                for d, move, score, variation, _ in rows
            ]
            for d, move, score, variation, how in rows:
                lines.append(
                    f"{case}\t{which}\t{fen}\t{go_text(depth, restrict)}\t{FIXTURE_NAME if tables else 'none'}\t"
                    f"{'yes' if is_ranked else 'no'}\t{d}\t{move}\t{score}\t{uci(score)}\t"
                    f"{uci(d154_scores[move]) if move in d154_scores else '-'}\t{variation}\t{how}"
                )

    # Hypothesis H1, not an expected value: the second search of the forward
    # case reads the shared position's ordinary score at remaining depth 1.
    second = chess.Board(FORWARD_SECOND[0])
    ordinary_shared = reference.negamax(shared, 1, 1, reference.NO_TABLES)[0]
    note(
        "H1 (hypothesis, not expected): if the second search reads the ordinary score at remaining depth 1 for the "
        f"shared position, c4b3 scores {uci(-ordinary_shared)} at depth 2 instead of cp 0."
    )
    loaded = tables_for("hypothesis")
    for restrict in (FORWARD_SECOND[2], ()):
        scored = []
        for m in legal(second, restrict):
            s = reference_child(second, m, 1, loaded)[0]
            scored.append((-ordinary_shared if m.uci() == "c4b3" else s, m.uci()))
        scored.sort(key=lambda r: -r[0])
        note(f"  H1 with {go_text(2, restrict)}: best {scored[0][1]} {uci(scored[0][0])}; expected best is c4b3 cp 0.")

    c2_shared = chess.Board(C2_SHARED)
    c2_ordinary = reference.negamax(c2_shared, 1, 1, reference.NO_TABLES)[0]
    wdl, dtz = probe.ask(c2_shared, "fact")
    c2_second = chess.Board(C2_SECOND[0])
    scored = sorted(
        (
            (-c2_ordinary if m.uci() == "e2f3" else reference_child(c2_second, m, 1, loaded)[0], m.uci())
            for m in legal(c2_second, ())
        ),
        key=lambda r: -r[0],
    )
    note(
        f"C2 shared position: WDL {wdl}, DTZ {dtz}; ordinary score at remaining depth 1 for Black {c2_ordinary}. "
        f"H1 for C2: e2f3 would score {uci(-c2_ordinary)}, best {scored[0][1]} {uci(scored[0][0])}; expected best is e2f3 cp 0."
    )

    # Hypothesis H2, not an expected value: the reverse case's second root
    # scored with probing below it on, as the first search's entries were made.
    rb = chess.Board(REVERSE_SECOND[0])
    _, ranks = search.rank_root_moves(rb, Witnesses(probe))
    top = max(r[5] for r in ranks)
    best_rank = [r[0] for r in ranks if r[5] == top]
    probing_on = sorted(
        ((Minimax(probe, True, True, "hypothesis").child(rb, m, 1, 0), m.uci()) for m in best_rank), key=lambda r: -r[0]
    )
    note(
        "H2 (hypothesis, not expected): below the reverse case's ranked root with probing on, as in the first search, "
        "the best-rank moves score " + ", ".join(f"{m} {uci(s)}" for s, m in probing_on) + " at depth 2."
    )

    # The sessions, with their own checks, before anything is counted or written.
    session_notes = []
    session_lines = sessions(probe, results, walks, session_notes)
    note("Session lines (sessions.tsv): reported variations at ranked roots, places of equal score, and tbhits after a ranked seed:")
    notes.extend(dict.fromkeys(session_notes))
    note(f"Per root move and depth, both walks probe the same positions: {len(COMPARED)} pairs, one for each row of root-scores.tsv.")
    if len(COMPARED) != len(lines) - sum(1 for line in lines if line.startswith("#")) - 1:
        raise SystemExit("the per-move comparisons do not cover every row; nothing written")

    # Every read reference.py made is asked of both witnesses and must agree.
    for use, fen, kind, value in list(LOG):
        w, d = probe.ask(chess.Board(fen), use)
        if value != (w if kind == "wdl" else d):
            raise SystemExit(f"reference.py read {kind} {value} for {fen}, the witnesses {w}, {d}; nothing written")
    for use in USES:
        count = sum(1 for fen in probe.uses if use in probe.uses[fen])
        note(f"Table positions read for {use}: {count}.")
    note(f"Table positions read in all, each asked of both witnesses: {len(probe.asked)}.")
    eligible = {fen for fen, uses in probe.uses.items() if "eligible-walk" in uses}
    walked = set().union(*(p for walk in walks.values() for p in walk["probed"].values()))
    if eligible != walked:
        raise SystemExit("the eligible-walk positions differ from the positions the walks probe")
    tables_lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py: every position whose table result any part of derive.py read,",
        f"# with python-chess {chess.__version__} and shakmaty-syzygy (../syzygy/shakmaty-probe), which agree on each.",
        "# uses: root-ranking (after a root move the search may play, which decides and gives its root ranking), root-inventory",
        "# (supplemental: after every legal root move, as the shared reference's all-legal check asks; no engine ranks the excluded",
        "# moves), eligible-walk (probed inside the depth below a root that is not ranked, on a searched root move, by both minimax",
        "# walks), fact, hypothesis (H1 and H2 only). shakmaty-probe's answer is accepted only as parse_answer in derive.py says.",
        "fen\tpieces\twdl\tdtz\tuses",
    ]
    for fen in sorted(probe.asked):
        w, d = probe.asked[fen]
        uses = ",".join(u for u in USES if u in probe.uses[fen])
        tables_lines.append(f"{fen}\t{len(chess.Board(fen).piece_map())}\t{w}\t{d}\t{uses}")

    # Every file is complete, and every check above and in sessions() has
    # passed, before the first one is written.
    files = {
        "root-scores.tsv": lines,
        "ranks.tsv": ranks_lines,
        "tables.tsv": tables_lines,
        "sessions.tsv": session_lines,
        "derivation.txt": [f"python-chess {chess.__version__}"] + notes,
    }
    for name in GENERATED:
        write(out, name, files[name])


def fail(message):
    raise SystemExit(message + "; nothing written")


def tables_written(lines, fen, move):
    return any(line.startswith(f"{fen}\t{move.uci()}\t") for line in lines)


TB_SET = f"setoption name SyzygyPath value {FIXTURE_NAME}"
FOUND = "info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man)."


def position(fen):
    return f"position fen {fen}"


def load_legal_order():
    """../aspiration-windows/legal_order.py: fisher's legal order, written
    again from the source of the rules crate by the stager of fisher-2a6.3."""
    spec = importlib.util.spec_from_file_location("legal_order", EXPECTATIONS / "aspiration-windows" / "legal_order.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


LEGAL_ORDER = load_legal_order()


def order_places(walk, at, previous_best, notes):
    """The rows of one finished depth in the order of their places. A better
    score comes first. Among equal scores (at a ranked root, equal tablebase
    rank and equal score below the root), the root move of the last finished
    depth of this go keeps the first place if it is among the equal best (D73),
    and the others keep fisher's legal order (D48, D73), from legal_order.py."""
    board = chess.Board(walk["fen"])
    index = {m.uci(): i for m, i in LEGAL_ORDER.index(board).items()}
    if walk["ranked"] and len({walk["rank"][r[1]] for r in at}) != 1:
        fail(f"{walk['fen']}: searched root moves of different ranks")
    best = max(r[2] for r in at)

    def key(row):
        kept = row[2] == best and row[1] == previous_best
        return (-row[2], 0 if kept else 1, index[row[1]])

    ordered = sorted(at, key=key)
    for score in sorted({r[2] for r in at}, reverse=True):
        group = [r[1] for r in ordered if r[2] == score]
        if len(group) > 1:
            rule = "the move of the last finished depth first (D73), then legal order" if (
                score == best and previous_best in group
            ) else "legal order (D48, D73)" + ("; no earlier depth in this go" if previous_best is None else "")
            notes.append(
                f"  {walk['fen']} ({'ranked' if walk['ranked'] else 'tables' if walk['tables'] else 'no tables'}) "
                f"depth {at[0][0]}: {', '.join(group)} tie at {uci(score)} below the root"
                + (f", rank {walk['rank'][group[0]]}" if walk["ranked"] else "")
                + f"; places {', '.join(str(ordered.index(r) + 1) for r in ordered if r[2] == score)} by {rule}."
            )
    return ordered


def prefixes(mm, board, remaining, ply):
    """(score, every best variation cut at the horizon) below a ranked root,
    where nothing is probed (D137): plain minimax enumerating each move that
    reaches the best score at every ply inside the depth."""
    if ply > 0:
        if board.is_repetition(2):
            fail(f"a position repeats below a root: {board.fen()}")
        if (board.halfmove_clock >= 100 and not board.is_checkmate()) or board.is_insufficient_material():
            return 0, {()}
    if remaining == 0:
        return mm.past_the_horizon(board, ply), {()}
    moves = list(board.legal_moves)
    if not moves:
        return (-(MATE - ply) if board.is_check() else 0), {()}
    best, found = None, set()
    for move in moves:
        board.push(move)
        score, below = prefixes(mm, board, remaining - 1, ply + 1)
        board.pop()
        score = -score
        if best is None or score > best:
            best, found = score, set()
        if score == best:
            found |= {(move.uci(),) + v for v in below}
    return best, found


def ranked_variation(probe, walk, depth, move, score):
    """The variation fisher reports for a root move of a ranked root, which
    ends within the depth (D154), when it is proved unique: every best line
    of plain minimax, cut at the depth, is one line, and reference.py's best
    lines, cut the same way, are that line. Otherwise None."""
    board = chess.Board(walk["fen"])
    root = chess.Move.from_uci(move)
    board.push(root)
    try:
        mine, lines = prefixes(Minimax(probe, True, False), board, depth - 1, 1)
        theirs, below = reference.negamax(board, depth - 1, 1, reference.NO_TABLES)
    finally:
        board.pop()
    if -mine != score or -theirs != score:
        fail(f"{walk['fen']} depth {depth} {move}: prefixes {-mine}, reference {-theirs}, rows {score}")
    if len(lines) != 1:
        return None
    (line,) = lines
    if any(tuple(m.uci() for m in v)[: depth - 1] != line for v in below):
        fail(f"{walk['fen']} depth {depth} {move}: reference.py's best lines do not begin with {line}")
    return " ".join((move,) + line)


def retained_hits(walks, seed, key, depth, at, notes):
    """{tbhits} for a finished depth of a go below a root outside the tables
    that follows `seed` in the same table, where these premises hold and are
    checked here: the seed's root is ranked with the DTZ files, so nothing
    inside its search is probed (D137) and it leaves no probe answer and only
    scores found with probing off, which D200 keeps from this go; root ranking
    stores no probe answer (Stockfish 19's rank_root_moves writes no table
    entry; a premise, not checked here); no earlier depth of this go probes
    anything (depth 1 reaches the horizon); and at this depth the best root
    move is unique, and its score comes from the probe of the position after
    it, a value no ordinary search of that position gives. So the go must
    probe it, and tbhits, which totals the probes since go (D130, as
    Stockfish), is positive on every line from this depth, at every place."""
    walk, first = walks[key], walks[seed]
    why = f"{key[0]} {key[1]} depth {depth} after {seed[0]} {seed[1]}"
    if not first["ranked"] or any(first["probed"].values()):
        fail(f"{why}: the seed probes inside its search, so no positive count is derived")
    if any(walk["probed"][d] for d in walk["probed"] if d < depth):
        fail(f"{why}: an earlier depth probes, so no positive count is derived")
    best = max(r[2] for r in at)
    winners = [r for r in at if r[2] == best]
    how = walk["origin"][(depth, winners[0][1])]
    if len(winners) != 1 or how == "ordinary":
        fail(f"{why}: the best root move is not a unique table result, so no positive count is derived")
    board = chess.Board(walk["fen"])
    board.push_uci(winners[0][1])
    child = board.fen()
    ordinary = -Minimax(None, False, False).score(board, depth - 1, 1)
    if child not in walk["by_move"][(depth, winners[0][1])] or ordinary == best:
        fail(f"{why}: the best score does not need the probe of {child}")
    notes.append(
        f"  {why}: the seed is ranked and probes nothing inside; depths below {depth} probe nothing; "
        f"{winners[0][1]} is the unique best at {uci(best)} ({how}), from the probe of {child}, "
        f"where an ordinary search gives {uci(ordinary)}: tbhits {{tbhits}}."
    )
    return " tbhits {tbhits}"


def info_lines(probe, results, walks, key, multipv, seed, notes):
    """The expected info lines of one go, every finished depth and place, and
    its bestmove, from the rows of root-scores.tsv for `key`: (text, the root
    move at that place). `seed` is the go before it in the same table, or None
    after ucinewgame."""
    case, which, tables = key
    walk = walks[key]
    rows = results[key]
    lines = []
    previous_best = None
    for depth in sorted({r[0] for r in rows}):
        at = order_places(walk, [r for r in rows if r[0] == depth], previous_best, notes)
        if sum(1 for r in at if r[2] == at[0][2]) > 1:
            fail(f"{key} depth {depth}: a tie for the best score is not staged")
        if not tables:
            hits = ""
        elif walk["ranked"]:
            hits = " tbhits {tbhits}"  # fisher-wkh.6 (comment 1a8e12fe): one hit per ranked root move, once per go
        elif not walk["probed"][depth]:
            hits = " tbhits 0"  # nothing inside the depth is eligible
        elif seed is None:
            hits = " tbhits {tbhits}"  # after ucinewgame, as ../syzygy/search/README.md says
        else:
            hits = retained_hits(walks, seed, key, depth, at, notes)
        for place, (_, move, score, text, reported, variation) in enumerate(at[:multipv], start=1):
            tied = sum(1 for r in at if r[2] == score) > 1
            if tied:
                pv = "{pv}"  # D5, D48: the move at this place is checked apart from the runner
            elif walk["ranked"]:
                pv = ranked_variation(probe, walk, depth, move, score) or "{pv}"
                notes.append(
                    f"  {walk['fen']} (ranked) depth {depth} {move}: "
                    + (f"reported variation {pv}, every best line cut at the depth" if pv != "{pv}" else
                       "more than one best line within the depth: {pv}")
                    + f" (root-scores.tsv: {variation})."
                )
            else:
                pv = variation
            shown = reported if walk["ranked"] else text
            lines.append((
                f"info depth {depth} seldepth {{seldepth}} multipv {place} score {shown} "
                f"nodes {{nodes}} nps {{nps}}{hits} time {{time}} pv {pv}",
                move,
            ))
        previous_best = at[0][1]
    lines.append((f"bestmove {previous_best}", previous_best))
    return lines


def sessions(probe, results, walks, notes):
    """Every record of each session form, in order: what to send and every line
    fisher must answer, from the rows of root-scores.tsv."""
    def go(key, root):
        fen, depth, restrict = root
        return [("position", fen), ("go", key, go_text(depth, restrict))]

    tb, new = [("tables",)], [("newgame",)]
    fwd_first = tb + new + go(("forward", "first", True), FORWARD_FIRST)
    fwd_first_none = new + go(("forward", "first", False), FORWARD_FIRST)
    fwd = go(("forward", "second", True), FORWARD_SECOND)
    fwd_none = go(("forward", "second", False), FORWARD_SECOND)
    fwd_all = go(("forward-all", "second", True), FORWARD_SECOND_ALL)
    fwd_all_none = go(("forward-all", "second", False), FORWARD_SECOND_ALL)
    rev_first = tb + new + go(("reverse", "first", True), REVERSE_FIRST)
    rev_first_none = new + go(("reverse", "first", False), REVERSE_FIRST)
    rev = go(("reverse", "second", True), REVERSE_SECOND)
    rev_none = go(("reverse", "second", False), REVERSE_SECOND)
    c2_first = tb + new + go(("c2", "first", True), C2_FIRST)
    c2_first_none = new + go(("c2", "first", False), C2_FIRST)
    c2 = go(("c2", "second", True), C2_SECOND)
    c2_none = go(("c2", "second", False), C2_SECOND)
    forms = [
        ("forward-retained", 1, fwd_first + fwd),
        ("forward-cleared", 1, fwd_first + new + fwd),
        ("forward-fresh", 1, tb + new + fwd),
        ("forward-retained-multipv2", 2, fwd_first + fwd),
        ("forward-fresh-multipv2", 2, tb + new + fwd),
        ("forward-all-retained", 1, fwd_first + fwd_all),
        ("forward-all-cleared", 1, fwd_first + new + fwd_all),
        ("forward-all-fresh", 1, tb + new + fwd_all),
        ("forward-all-retained-multipv2", 2, fwd_first + fwd_all),
        ("forward-all-fresh-multipv2", 2, tb + new + fwd_all),
        ("forward-all-no-tables-retained", 1, fwd_first_none + fwd_all_none),
        ("forward-all-no-tables-cleared", 1, fwd_first_none + new + fwd_all_none),
        ("control-no-tables-retained", 1, fwd_first_none + fwd_none),
        ("control-no-tables-cleared", 1, fwd_first_none + new + fwd_none),
        ("control-other-move", 1, tb + new + go(("control-other-move", "first", True), FORWARD_FIRST_OTHER) + fwd),
        ("control-shallow", 1, tb + new + go(("control-shallow", "first", True), FORWARD_FIRST_SHALLOW) + fwd),
        ("reverse-retained", 1, rev_first + rev),
        ("reverse-cleared", 1, rev_first + new + rev),
        ("reverse-fresh", 1, tb + new + rev),
        ("reverse-retained-multipv2", 2, rev_first + rev),
        ("reverse-fresh-multipv2", 2, tb + new + rev),
        ("reverse-no-tables-retained", 1, rev_first_none + rev_none),
        ("reverse-no-tables-cleared", 1, rev_first_none + new + rev_none),
        ("c2-retained", 1, c2_first + c2),
        ("c2-cleared", 1, c2_first + new + c2),
        ("c2-fresh", 1, tb + new + c2),
        ("c2-retained-multipv2", 2, c2_first + c2),
        ("c2-fresh-multipv2", 2, tb + new + c2),
        ("c2-no-tables-retained", 1, c2_first_none + c2_none),
        ("c2-no-tables-cleared", 1, c2_first_none + new + c2_none),
    ]
    lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py from root-scores.tsv. Dormant: not a .uci transcript, registered nowhere.",
        "# One fresh fisher process per form, default Hash, from the repository root, after the uci handshake. Every go is waited on",
        "# until bestmove. record: send (a command) or expect (the next line fisher writes). role: witness for the lines of the last go's",
        "# last finished depth and its bestmove, context for the others. Every slot is the runner's: {seldepth}, {nodes}, {nps}, {time},",
        "# {pv}, and {tbhits}, a positive count. tbhits is absent without tables, a literal 0 where nothing inside the depth is eligible,",
        "# and {tbhits} at a ranked root (D154), in a go after ucinewgame that probes, and in a go after a ranked seed where",
        "# derivation.txt shows the premises that make the count positive. No count is pinned.",
        f"# `{FOUND}` follows SyzygyPath and every ucinewgame while it is set (found-files.uci).",
        "# Scores are literal: plain minimax, or D154's table score at a ranked root. A variation is literal where it is proved unique:",
        "# below a root outside the tables, root-scores.tsv's line; at a ranked root, the line cut at the depth (D154) when every best",
        "# line of plain minimax gives it. Otherwise {pv}. move: the root move at each place, for a check apart from the runner. Places",
        "# with equal scores (at a ranked root, equal rank and equal score below the root) follow D48 and D73 with legal_order.py; such",
        "# a place has {pv}, and its move is checked against that rule (derivation.txt), not pinned as a variation.",
        "form\tmultipv\tstep\trecord\ttext\trole\tmove",
    ]
    for name, multipv, steps in forms:
        records = [("send", f"setoption name MultiPV value {multipv}", "context", "-")]
        tables = False
        seed = None
        gos = [i for i, step in enumerate(steps) if step[0] == "go"]
        for index, step in enumerate(steps):
            if step[0] == "tables":
                tables = True
                records += [("send", TB_SET, "context", "-"), ("expect", FOUND, "context", "-")]
            elif step[0] == "newgame":
                seed = None
                records.append(("send", "ucinewgame", "context", "-"))
                if tables:
                    records.append(("expect", FOUND, "context", "-"))
            elif step[0] == "position":
                records.append(("send", position(step[1]), "context", "-"))
            else:
                key = step[1]
                if key[2] != tables:
                    raise SystemExit(f"{name}: rows for {key} in a session with tables {tables}")
                records.append(("send", step[2], "context", "-"))
                found = info_lines(probe, results, walks, key, multipv, seed, notes)
                last_depth = max(r[0] for r in results[key])
                for text, move in found:
                    witness = index == gos[-1] and (text.startswith("bestmove") or text.startswith(f"info depth {last_depth} "))
                    records.append(("expect", text, "witness" if witness else "context", move))
                seed = key
        for number, (record, text, role, move) in enumerate(records, start=1):
            lines.append(f"{name}\t{multipv}\t{number}\t{record}\t{text}\t{role}\t{move}")
    return lines


def write(out, name, lines):
    (out / name).write_text("\n".join(lines) + "\n")


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    if sys.argv[2] == "--check":
        with tempfile.TemporaryDirectory() as scratch:
            out = Path(scratch)
            derive(sys.argv[1], out)
            differ = [n for n in GENERATED if not filecmp.cmp(out / n, HERE / n, shallow=False)]
        if differ:
            raise SystemExit("differs from the committed files: " + ", ".join(differ))
        print("every generated file matches")
    else:
        out = Path(sys.argv[2])
        out.mkdir(parents=True, exist_ok=True)
        derive(sys.argv[1], out)


if __name__ == "__main__":
    main()

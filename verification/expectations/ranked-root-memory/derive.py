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
the committed ones. Either stops without writing when a cross-check fails.
"""

import filecmp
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


class Probe:
    """Both table witnesses. Every position asked is asked of both."""

    def __init__(self, probe):
        self.probe = probe
        self.tablebase = chess.syzygy.open_tablebase(str(FIXTURE))
        self.asked = {}

    def ask(self, board):
        """(wdl, dtz) from python-chess, after shakmaty-syzygy agrees."""
        fen = board.fen()
        if fen not in self.asked:
            ours = (self.tablebase.probe_wdl(board), self.tablebase.probe_dtz(board))
            out = subprocess.run(
                [self.probe, str(FIXTURE)], input=fen + "\n", capture_output=True, text=True, check=True
            ).stdout.split("\t")
            theirs = (int(out[1]), int(out[2]))
            if ours != theirs:
                raise SystemExit(f"the witnesses disagree on {fen}: {ours} and {theirs}; nothing written")
            self.asked[fen] = ours
        return self.asked[fen]


class Minimax:
    """Plain minimax under D119, D128, D137, D141, D142, D151 and D198, written
    for this ticket. `probing` is False below a ranked root (D137)."""

    def __init__(self, probe, tables, probing):
        self.probe = probe
        self.tables = tables
        self.probing = probing and tables
        self.probed = []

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
            wdl, _ = self.probe.ask(board)
            self.probed.append(board.fen())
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


def ranked(board, probe):
    """Whether the root is ranked (reference.probes_inside is False)."""
    tables = reference.Tables([str(FIXTURE)])
    return not reference.probes_inside(board.copy(), tables)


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
        return [self.probe.ask(b) for b in boards]


def root_scores(probe, fen, depth, restrict, tables):
    """Rows of (depth, move, score, variation or {pv}, origin) for every root
    move searched, best first, ties in python-chess's legal order, with both
    minimax implementations agreeing on every score."""
    board = chess.Board(fen)
    loaded = reference.Tables([str(FIXTURE)]) if tables else reference.NO_TABLES
    is_ranked = tables and ranked(board, probe)
    rows = []
    searched = legal(board, restrict)
    if is_ranked:
        _, ranks = search.rank_root_moves(board, Witnesses(probe))
        top = max(r[5] for r in ranks if r[0] in searched)
        searched = [r[0] for r in ranks if r[0] in searched and r[5] == top]
    for d in range(1, depth + 1):
        theirs = {m: (s, v) for s, m, v in reference.root_scores(board.copy(), d, loaded)}
        mine = Minimax(probe, tables, not is_ranked)
        scored = []
        for move in searched:
            score = mine.child(board, move, d - 1, 0)
            if theirs[move][0] != score:
                raise SystemExit(f"{fen} depth {d} {move}: reference {theirs[move][0]}, Minimax {score}; nothing written")
            variation = " ".join(m.uci() for m in theirs[move][1]) if theirs[move][1] else "{pv}"
            scored.append((score, move, variation))
        scored.sort(key=lambda r: -r[0])
        for score, move, variation in scored:
            rows.append((d, move.uci(), score, variation, origin(board, move, d, tables and not is_ranked, probe)))
    return is_ranked, rows


def origin(board, move, depth, probing, probe):
    """What decides the score of a root move: `table-exact` when the position
    after it is probed and gives a draw, `table-bound` when its win or loss
    bound decides the score, `ordinary` otherwise."""
    if not probing or depth < 2:
        return "ordinary"
    board.push(move)
    try:
        if len(board.piece_map()) > 4 or board.halfmove_clock or board.castling_rights:
            return "ordinary"
        wdl, _ = probe.ask(board)
        if wdl in (-1, 0, 1):
            return "table-exact"
        loaded = reference.Tables([str(FIXTURE)])
        with_tables = reference.negamax(board, depth - 1, 1, loaded)[0]
        without = reference.negamax(board, depth - 1, 1, reference.NO_TABLES)[0]
        return "table-bound" if with_tables != without else "ordinary"
    finally:
        board.pop()


def go_text(depth, restrict):
    return f"go depth {depth}" + (" searchmoves " + " ".join(restrict) if restrict else "")


def derive(probe_path, out):
    probe = Probe(probe_path)
    notes = []
    note = notes.append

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
    wdl, dtz = probe.ask(shared)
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
        "# tables: the SyzygyPath of the search, or none. ranked: whether the root has a tablebase rank (D137 turns probing below it off).",
        "# score: plain minimax in fisher's units, the score of the search below the root. At a ranked root UCI reports d154 instead (D154).",
        "# origin: ordinary (no probe decides it), table-exact (a draw probed at ply 1), table-bound (a win or loss bound probed at ply 1 decides it).",
        "case\tsearch\troot\tgo\ttables\tranked\tdepth\tmove\tscore\tuci\td154\tvariation\torigin",
    ]
    ranks_lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py: every root move of the ranked roots, with Stockfish 19's root_probe",
        "# (../syzygy/search/search.py rank_root_moves; rankDTZ false, Syzygy50MoveRule true) on both witnesses, and its D154 score.",
        "root\tmove\tzeroing\tchild-wdl\tchild-dtz\tdtz\trank\tbest\td154",
    ]
    results = {}
    for case, which, (fen, depth, restrict) in cases:
        for tables in (True, False):
            is_ranked, rows = root_scores(probe, fen, depth, restrict, tables)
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
    loaded = reference.Tables([str(FIXTURE)])
    for restrict in (FORWARD_SECOND[2], ()):
        scored = []
        for s, m, _ in reference.root_scores(second.copy(), 2, loaded):
            if restrict and m.uci() not in restrict:
                continue
            scored.append((-ordinary_shared if m.uci() == "c4b3" else s, m.uci()))
        scored.sort(key=lambda r: -r[0])
        note(f"  H1 with {go_text(2, restrict)}: best {scored[0][1]} {uci(scored[0][0])}; expected best is c4b3 cp 0.")

    c2_shared = chess.Board(C2_SHARED)
    c2_ordinary = reference.negamax(c2_shared, 1, 1, reference.NO_TABLES)[0]
    wdl, dtz = probe.ask(c2_shared)
    scored = sorted(
        ((-c2_ordinary if m.uci() == "e2f3" else s, m.uci()) for s, m, _ in reference.root_scores(chess.Board(C2_SECOND[0]), 2, loaded)),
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
        ((Minimax(probe, True, True).child(rb, m, 1, 0), m.uci()) for m in best_rank), key=lambda r: -r[0]
    )
    note(
        "H2 (hypothesis, not expected): below the reverse case's ranked root with probing on, as in the first search, "
        "the best-rank moves score " + ", ".join(f"{m} {uci(s)}" for s, m in probing_on) + " at depth 2."
    )

    note("Probed positions, each asked of both witnesses: " + str(len(probe.asked)) + ".")
    tables_lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py: every position derive.py asked the tables,",
        f"# with python-chess {chess.__version__} and shakmaty-syzygy (../syzygy/shakmaty-probe), which agree on each.",
        "fen\tpieces\twdl\tdtz",
    ]
    for fen in sorted(probe.asked):
        w, d = probe.asked[fen]
        tables_lines.append(f"{fen}\t{len(chess.Board(fen).piece_map())}\t{w}\t{d}")

    write(out, "root-scores.tsv", lines)
    write(out, "ranks.tsv", ranks_lines)
    write(out, "tables.tsv", tables_lines)
    write(out, "sessions.tsv", sessions(results))
    write(out, "derivation.txt", [f"python-chess {chess.__version__}"] + notes)


def tables_written(lines, fen, move):
    return any(line.startswith(f"{fen}\t{move.uci()}\t") for line in lines)


TB_SET = f"setoption name SyzygyPath value {FIXTURE_NAME}"
FOUND = "info string Found 35 WDL and 35 DTZ tablebase files (up to 4-man)."


def position(fen):
    return f"position fen {fen}"


def expect(results, key, multipv):
    """The required result of the last go of a form, from the rows of
    root-scores.tsv for `key` (case, search, tables) at its last depth: the
    first `multipv` places and bestmove. A place whose score equals the next
    one's is a tie the rows cannot order (D66/D73 use fisher's legal order)."""
    rows = results[key]
    last = max(r[0] for r in rows)
    rows = [r for r in rows if r[0] == last]
    parts = []
    for place in range(multipv):
        _, move, score, text, reported, variation = rows[place]
        tied = place + 1 < len(rows) and rows[place + 1][2] == score
        shown = reported if reported != "-" else text
        parts.append(
            f"depth {last} multipv {place + 1} score {shown} " + ("{tie}" if tied else f"pv {variation}")
        )
    tied = len(rows) > 1 and rows[1][2] == rows[0][2]
    return ("bestmove {tie}" if tied else f"bestmove {rows[0][1]}") + "; " + ", ".join(parts)


def sessions(results):
    """Each session form: the commands in order and what its last go must
    give, from the rows of root-scores.tsv."""
    f1, d1, r1 = FORWARD_FIRST
    f2, d2, r2 = FORWARD_SECOND
    a, da, ra = REVERSE_FIRST
    b, db, rb = REVERSE_SECOND
    first = [TB_SET, "ucinewgame", position(f1), go_text(d1, r1)]
    rev = [TB_SET, "ucinewgame", position(a), go_text(da, ra)]
    second = [position(f2), go_text(d2, r2)]
    second_all = [position(f2), "go depth 2"]
    rev_second = [position(b), go_text(db, rb)]
    fwd = ("forward", "second", True)
    fwd_all = ("forward-all", "second", True)
    fwd_none = ("forward", "second", False)
    rev_key = ("reverse", "second", True)
    rev_none = ("reverse", "second", False)
    c2_key = ("c2", "second", True)
    c2_none = ("c2", "second", False)
    c1, dc1, rc1 = C2_FIRST
    c2, dc2, rc2 = C2_SECOND
    c2_first = [TB_SET, "ucinewgame", position(c1), go_text(dc1, rc1)]
    c2_second = [position(c2), go_text(dc2, rc2)]
    forms = [
        ("forward-retained", 1, first + second, fwd),
        ("forward-cleared", 1, first + ["ucinewgame"] + second, fwd),
        ("forward-fresh", 1, [TB_SET, "ucinewgame"] + second, fwd),
        ("forward-retained-multipv2", 2, first + second, fwd),
        ("forward-fresh-multipv2", 2, [TB_SET, "ucinewgame"] + second, fwd),
        ("forward-all-retained", 1, first + second_all, fwd_all),
        ("forward-all-cleared", 1, first + ["ucinewgame"] + second_all, fwd_all),
        ("control-no-tables-retained", 1, ["ucinewgame", position(f1), go_text(d1, r1)] + second, fwd_none),
        ("control-no-tables-cleared", 1, ["ucinewgame", position(f1), go_text(d1, r1), "ucinewgame"] + second, fwd_none),
        ("control-other-move", 1, [TB_SET, "ucinewgame", position(f1), go_text(2, ("a5b6",))] + second, fwd),
        ("control-shallow", 1, [TB_SET, "ucinewgame", position(f1), go_text(1, r1)] + second, fwd),
        ("reverse-retained", 1, rev + rev_second, rev_key),
        ("reverse-cleared", 1, rev + ["ucinewgame"] + rev_second, rev_key),
        ("reverse-fresh", 1, [TB_SET, "ucinewgame"] + rev_second, rev_key),
        ("reverse-retained-multipv2", 2, rev + rev_second, rev_key),
        ("reverse-fresh-multipv2", 2, [TB_SET, "ucinewgame"] + rev_second, rev_key),
        ("reverse-no-tables-retained", 1, ["ucinewgame", position(a), go_text(da, ra)] + rev_second, rev_none),
        ("reverse-no-tables-cleared", 1, ["ucinewgame", position(a), go_text(da, ra), "ucinewgame"] + rev_second, rev_none),
        ("c2-retained", 1, c2_first + c2_second, c2_key),
        ("c2-cleared", 1, c2_first + ["ucinewgame"] + c2_second, c2_key),
        ("c2-fresh", 1, [TB_SET, "ucinewgame"] + c2_second, c2_key),
        ("c2-retained-multipv2", 2, c2_first + c2_second, c2_key),
        ("c2-fresh-multipv2", 2, [TB_SET, "ucinewgame"] + c2_second, c2_key),
        ("c2-no-tables-retained", 1, ["ucinewgame", position(c1), go_text(dc1, rc1)] + c2_second, c2_none),
        ("c2-no-tables-cleared", 1, ["ucinewgame", position(c1), go_text(dc1, rc1), "ucinewgame"] + c2_second, c2_none),
    ]
    lines = [
        "# Written for fisher-18i8.1 on 2026-12-19 by derive.py. Dormant: not a .uci transcript and registered nowhere.",
        "# One fresh fisher process per form, default Hash, run from the repository root: uci, setoption name MultiPV value <multipv>,",
        f"# then the commands in order, each go waited on until bestmove. After `{TB_SET}` fisher sends `{FOUND}`",
        "# expect: the last go's last finished depth, from root-scores.tsv. At a ranked root the score is D154's and the variation",
        "# the searched one below it (D137). {tie}: equal scores the rows do not order.",
        "form\tmultipv\tcommands\texpect",
    ]
    for name, multipv, commands, key in forms:
        lines.append(f"{name}\t{multipv}\t{' | '.join(commands)}\t{expect(results, key, multipv)}")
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

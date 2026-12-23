"""Derives the two contrasts of fisher-18i8.2 without running fisher.

Written on 2026-12-22 by an author who writes neither the verifier nor the fix
(fisher-r6y D192), on python-chess 1.11.2. Nothing here comes from fisher's
output, and fisher's search was not read. README.md says what the values mean.

From the repository root, with PROBE built as README.md says:

    python3 -I verification/expectations/probing-below-the-root/derive.py PROBE --check
    python3 -I verification/expectations/probing-below-the-root/derive.py PROBE --controls
    python3 -I verification/expectations/probing-below-the-root/derive.py PROBE OUT

The first compares bounds.tsv and eligible-moves.tsv with the committed files
byte for byte. The second breaks one rule at a time in memory and prints what
stops. The third writes both files into the directory OUT. Every check runs
before anything is written.
"""

import hashlib
import importlib.util
import itertools
from pathlib import Path
import subprocess
import sys
import tempfile

import chess
import chess.syzygy

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
EXPECTATIONS = HERE.parent
FIXTURE = EXPECTATIONS.parent / "fixtures" / "syzygy"
for _name in ("piece-square-tables", "static-exchange-evaluation"):
    sys.path.insert(0, str(EXPECTATIONS / _name))
import exchange  # noqa: E402
import pesto  # noqa: E402

MATE, TB, INF = 1_000_000, 20_000, 2**31 - 1

# Contrast 1.
NODE = "8/4p3/3k4/5Q2/8/8/8/2K5 b - - 1 1"
REMAINING, PLY = 2, 1
WINDOW = (-883, -882)
# Contrast 2: random-3:320 of ../syzygy/random-3.tsv, and the root moves each search may play.
ROOT_ID = "random-3:320"
ROOT = "8/8/2p5/8/8/8/k7/4K3 b - - 0 1"
LISTS = ("all", "c6c5", "c6c5 a2b3")
GENERATED = ("bounds.tsv", "eligible-moves.tsv")


def need(condition, text):
    if not condition:
        raise SystemExit(f"{text}; nothing written")


def check_sources():
    """The merged inputs of sources.sha256, and every table of the fixture against its own list."""
    for line in (HERE / "sources.sha256").read_text().splitlines():
        digest, name = line.split("  ")
        need(hashlib.sha256((HERE / name).read_bytes()).hexdigest() == digest, f"{name} changed")
    listed = dict(reversed(line.split("  ")) for line in (FIXTURE / "SHA256SUMS").read_text().splitlines())
    files = {p.name for p in FIXTURE.iterdir() if p.suffix in (".rtbw", ".rtbz")}
    need(files == {n for n in listed if "/" not in n}, "the fixture's tables are not those of its SHA256SUMS")
    for name in files:
        need(hashlib.sha256((FIXTURE / name).read_bytes()).hexdigest() == listed[name], f"{name} changed")
    return sorted(files)


def load_reference():
    """../syzygy/search/reference.py with D198, as the merged tables.py loads it."""
    spec = importlib.util.spec_from_file_location("merged_tables", EXPECTATIONS / "halfmove-clock-reuse/tables.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.REFERENCE


class Witnesses:
    """python-chess and shakmaty-syzygy on one directory. They must agree, on a missing DTZ file too."""

    def __init__(self, probe, directory):
        self.probe, self.directory = probe, str(directory)
        self.tables = chess.syzygy.open_tablebase(self.directory)

    def ask(self, board):
        """(WDL, DTZ), the DTZ None when it needs a file that is not there."""
        fen = board.fen()
        wdl = self.tables.probe_wdl(board)
        try:
            dtz = self.tables.probe_dtz(board)
        except chess.syzygy.MissingTableError:
            dtz = None
        run = subprocess.run([self.probe, self.directory], input=fen + "\n", capture_output=True, text=True)
        fields = run.stdout.rstrip("\n").split("\t")
        agreed = run.returncode == 0 and len(fields) == 3 and fields[:2] == [fen, str(wdl)] and (
            fields[2].startswith("error ") if dtz is None else fields[2] == str(dtz))
        need(agreed, f"the witnesses disagree on {fen}: {wdl}, {dtz} and {run.stdout!r}")
        return wdl, dtz


class Search:
    """Fail-soft alpha-beta under D119, D128, D141, D142, D151, D162 and D198, written for this file. With
    the widest window it is plain minimax. It remembers nothing. `on` says whether it probes. The limit in
    use is 4, the largest table, and the probe depth in use 0, from the defaults (D155, D159)."""

    LIMIT = 4

    def __init__(self, witnesses, on):
        self.witnesses, self.on, self.probes = witnesses, on, []

    def eligible(self, board, remaining):
        return (self.on and remaining >= 1 and len(board.piece_map()) <= self.LIMIT
                and board.halfmove_clock == 0 and not board.castling_rights)

    def table(self, board, remaining, ply):
        if not self.eligible(board, remaining):
            return None
        wdl, _ = self.witnesses.ask(board)
        answer = {2: ("Lower", TB - ply), -2: ("Upper", ply - TB)}.get(wdl) or ("Exact", wdl)
        self.probes.append((board.fen(), ply, remaining, *answer))
        return answer

    def score(self, board, remaining, ply, alpha=-INF, beta=INF, order=None):
        if self.drawn(board):
            return 0
        if remaining == 0:
            return self.horizon(board, ply)
        kind, bound = self.table(board, remaining, ply) or (None, None)
        if kind == "Exact" or (kind == "Lower" and bound >= beta) or (kind == "Upper" and bound <= alpha):
            return bound
        moves = list(order or board.legal_moves)
        if not moves:
            return ply - MATE if board.is_check() else 0
        best = bound if kind == "Lower" else -INF
        for move in moves:
            board.push(move)
            best = max(best, -self.score(board, remaining - 1, ply + 1, -beta, -max(alpha, best)))
            board.pop()
            if best >= beta:
                break
        return min(best, bound) if kind == "Upper" else best

    def horizon(self, board, ply):
        if not any(board.legal_moves):
            return ply - MATE if board.is_check() else 0
        best = -INF if board.is_check() else pesto.evaluate(board)
        for move in self.past_horizon(board):
            board.push(move)
            best = max(best, 0 if self.drawn(board) else -self.horizon(board, ply + 1))
            board.pop()
        return best

    def past_horizon(self, board):
        return [m for m in board.legal_moves if board.is_check() or (
            exchange.value(board, m) >= 0 if board.is_capture(m) else m.promotion == chess.QUEEN)]

    @staticmethod
    def drawn(board):
        return (board.halfmove_clock >= 100 and not board.is_checkmate()) or board.is_repetition(3) \
            or board.is_insufficient_material()


def plain(witnesses, reference, on):
    """[(move, score, how its child is scored)] and the node's score, from both walks, best first."""
    tables = reference.Tables([str(FIXTURE)]) if on else reference.NO_TABLES
    board, rows = chess.Board(NODE), []
    for move in list(board.legal_moves):
        board.push(move)
        search = Search(witnesses, on)
        score = -search.score(board, REMAINING - 1, PLY + 1)
        theirs = -reference.negamax(board, REMAINING - 1, PLY + 1, tables)[0]
        need(score == theirs, f"probing {on}, {move}: Search {score}, reference {theirs}")
        own = [p for p in search.probes if p[0] == board.fen()]
        rows.append((move.uci(), score, f"direct probe, {own[0][3]} {own[0][4]}" if own else "ordinary"))
        board.pop()
    search = Search(witnesses, on)
    score = search.score(board, REMAINING, PLY)
    need(score == reference.negamax(board, REMAINING, PLY, tables)[0] == max(s for _, s, _ in rows), "node scores")
    need(NODE not in [p[0] for p in search.probes], "the node itself is probed")
    return sorted(rows, key=lambda r: -r[1]), score


def bounds(witnesses, reference):
    alpha, beta = WINDOW
    out, exact = [], {}
    for on in (False, True):
        rows, exact[on] = plain(witnesses, reference, on)
        fails_high = exact[on] > alpha
        board = chess.Board(NODE)
        for order in itertools.permutations(board.legal_moves):
            search = Search(witnesses, on)
            got = search.score(board, REMAINING, PLY, alpha, beta, order)
            # A bound is sound: a Lower never passes the plain score, nor does an Upper fall below it.
            sound = beta <= got <= exact[on] if fails_high else exact[on] <= got <= alpha
            need(sound, f"probing {on}: {got} from {WINDOW} with plain score {exact[on]}")
            answers = {(p[0], *p[3:]) for p in search.probes}
            if on:
                # A fail low refutes every reply, so with nothing remembered both pawn moves are probed.
                need(len(answers) == 2 and all(a[1:] == ("Lower", TB - PLY - 1) for a in answers), f"{answers}")
            else:
                need(not answers, f"probing off asks {answers}")
        enough = [m for m, s, _ in rows if s >= beta]
        need(enough == (["e7e6"] if fails_high else []), f"replies that reach {beta}: {enough}")
        for move, score, how in rows:
            out.append(("on" if on else "off", move, score, how))
        out.append(("on" if on else "off", "node", exact[on],
                    f"ordinary, Lower >= {beta}" if fails_high else f"ordinary, Upper <= {alpha}"))
    need(exact[True] <= alpha and exact[False] >= beta, f"{WINDOW} does not separate {exact}")
    return out


def rule_state(moves):
    """D137, from the data of the moves the search may play: (state, why). `moves` holds, for each,
    (move, zeroing, WDL for the mover, whether a DTZ file is missing for it)."""
    missing = [m for m, _, _, lost in moves if lost]
    best = max(wdl for _, _, wdl, _ in moves)
    if not missing:
        return "off", "every eligible move is ranked without a DTZ file"
    if best > 0:
        return "on", "ranked by WDL and won; DTZ missing after " + " ".join(missing)
    return "off", "ranked by WDL and not won"


def child_data(witnesses):
    """After every legal root move, with the WDL files alone. A pawn move or capture is ranked from the WDL
    after it. Any other move needs the DTZ after it, which a draw and a position whose best move is a
    capture or pawn move give without a file."""
    board, out = chess.Board(ROOT), {}
    for move in list(board.legal_moves):
        zeroing = board.is_zeroing(move)
        board.push(move)
        wdl, dtz = witnesses.ask(board)
        out[move.uci()] = (board.fen(), zeroing, -wdl, not zeroing and dtz is None)
        board.pop()
    return out


def eligible_moves(witnesses):
    ids = [line.split("\t")[:2] for line in (EXPECTATIONS / "syzygy/random-3.tsv").read_text().splitlines()]
    need([ROOT_ID, ROOT] in ids, f"{ROOT_ID} is not {ROOT}")
    need(len(chess.Board(ROOT).piece_map()) == 3 and not chess.Board(ROOT).castling_rights, "root not in the tables")
    data = child_data(witnesses)
    seen = {}
    for line in (HERE / "stockfish.txt").read_text().splitlines():
        if not line.startswith("#"):
            listed, total, ranked = line.split("\t")
            seen[listed] = "on" if int(total) > int(ranked) else "off"
    need(tuple(seen) == LISTS, f"stockfish.txt holds {list(seen)}")
    children = [("child", m, "zeroing" if z else "quiet", wdl, "missing" if lost else "not needed", fen)
                for m, (fen, z, wdl, lost) in data.items()]
    states = []
    for listed in LISTS:
        eligible = list(data) if listed == "all" else listed.split()
        state, why = rule_state([(m, *data[m][1:]) for m in eligible])
        need(state == seen[listed], f"{listed}: derived {state}, Stockfish 19 {seen[listed]}")
        states.append(("state", listed, state, why))
    return children, states


def derive(probe):
    names = check_sources()
    with_dtz = Witnesses(probe, FIXTURE)
    first = bounds(with_dtz, load_reference())
    with tempfile.TemporaryDirectory() as directory:
        for name in names:
            if name.endswith(".rtbw"):
                (Path(directory) / name).symlink_to(FIXTURE / name)
        second = eligible_moves(Witnesses(probe, directory))
    head = "# Written for fisher-18i8.2 on 2026-12-22 by derive.py on python-chess 1.11.2 and shakmaty-syzygy\n"
    bounds_text = (
        head + f"# 0.28.1. Node {NODE}, ply {PLY}, remaining depth {REMAINING},\n"
        f"# window {WINDOW}, verification/fixtures/syzygy with the default options. Scores are plain minimax's for\n"
        "# the side to move, best first. The node line gives the bound the window must leave. README.md explains it.\n"
        "probing\tmove\tplain-score\tkind\n" + "".join("\t".join(map(str, r)) + "\n" for r in first))
    children, states = second
    eligible_text = (
        head + f"# 0.28.1. Root {ROOT_ID}, {ROOT}, with the WDL files of\n"
        "# verification/fixtures/syzygy alone. child: root move, capture or pawn move (zeroing) or not (quiet), WDL for\n"
        "# the mover, whether ranking it misses a DTZ file, FEN after it. state: the root moves the search may play,\n"
        "# whether it probes below the root (D137), why.\n"
        + "".join("\t".join(map(str, r)) + "\n" for r in children + states))
    return dict(zip(GENERATED, (bounds_text, eligible_text)))


def controls(probe):
    good = derive(probe)
    need(all((HERE / n).read_text() == t for n, t in good.items()), "the intact files differ")
    print("intact: both files match")
    eligible, table, past, data, rule = (
        Search.eligible, Search.table, Search.past_horizon, child_data, rule_state)

    def any_clock(self, board, remaining):
        return self.on and remaining >= 1 and len(board.piece_map()) <= 4 and not board.castling_rights

    def quiet_is_free(witnesses):
        return {m: (*row[:3], False) for m, row in data(witnesses).items()}

    def pawn_needs_dtz(witnesses):
        return {m: (*row[:3], True) for m, row in data(witnesses).items()}

    everything = []

    def all_legal(moves):
        everything.append(moves) if not everything else None
        return rule(everything[0])

    faults = (
        ("a positive clock is probed", Search, "eligible", any_clock),
        ("nothing is probed", Search, "eligible", lambda self, board, remaining: False),
        ("a table score one ply off", Search, "table", lambda self, b, r, ply: table(self, b, r, ply + 1)),
        ("quiet captures left out past the horizon", Search, "past_horizon",
         lambda self, board: [] if not board.is_check() else past(self, board)),
        ("the state from every legal root move", None, "rule_state", all_legal),
        ("the state from the path alone", None, "rule_state", lambda moves: ("on", "")),
        ("any ranked root is off", None, "rule_state", lambda moves: ("off", "")),
        ("a pawn move needs a DTZ file", None, "child_data", pawn_needs_dtz),
        ("a quiet move needs no DTZ file", None, "child_data", quiet_is_free),
    )
    for name, owner, attribute, broken in faults:
        kept = globals()[attribute] if owner is None else getattr(owner, attribute)
        put = (lambda v, a=attribute: globals().__setitem__(a, v)) if owner is None else (
            lambda v, o=owner, a=attribute: setattr(o, a, v))
        put(broken)
        try:
            result = "NOT CAUGHT" if derive(probe) == good else "the files change"
        except SystemExit as error:
            result = f"stops: {error}"
        finally:
            put(kept)
        print(f"{name}: {result}")


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    probe, what = sys.argv[1:]
    if what == "--controls":
        controls(probe)
        return
    texts = derive(probe)
    for name, text in texts.items():
        if what == "--check":
            need((HERE / name).read_text() == text, f"{name} differs")
        else:
            (Path(what) / name).write_text(text)
    print("every generated file matches" if what == "--check" else f"wrote {' and '.join(texts)}")


if __name__ == "__main__":
    main()

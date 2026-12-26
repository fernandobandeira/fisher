"""A shorter reply that returns a known tablebase origin outside both bands.
Writes origin.tsv and origin-trace.tsv.

The cases were found by building positions backwards from KRBvKR endings that
the committed table calls a cursed win or a blessed loss. That search is not
kept: a case stands on what this file derives from it, not on how it was found.

    python3 origin.py [--check] [--witness SHAKMATY_PROBE]
"""

import subprocess
import sys

import chess

import model
from model import HERE
from tables import write

FIXTURES = HERE.parents[1] / "fixtures/syzygy"
DIRECTORIES = (FIXTURES, FIXTURES / "cursed-win")

# id, position before the previous move, the previous move, beta, the move that
# is retried, and the score its shorter reply returns to the mover.
CASES = (
    ("cursed-win-king", "4b3/5Nk1/3K2P1/6B1/2R5/8/8/1r6 b - - 0 1", "b1b7", 488, "d6e6", 1),
    ("cursed-win-rook", "Rr6/1k3B2/8/K2R4/6R1/8/8/2r5 b - - 0 1", "c1c2", 857, "d5d8", 1),
    ("blessed-loss-knight", "7B/8/3Br2n/4r1R1/8/1K6/8/k7 w - - 0 1", "b3c4", 80, "h6f7", -1),
    ("blessed-loss-rook", "6b1/1B5r/8/1R1r4/5K2/8/8/3B3k w - - 0 1", "d1b3", 156, "h7h3", -1),
    ("table-draw-rook", "4K3/8/1R6/4B1B1/1n5r/8/5r2/1k6 w - - 0 1", "e8d7", 205, "f2f5", 0),
)
REMAINING = 6
WARMED_AT = 5


def mirrored(fen, *moves):
    board = chess.Board(fen).mirror()
    board.fullmove_number = 1
    turned = [chess.Move(chess.square_mirror(move.from_square), chess.square_mirror(move.to_square), move.promotion)
              for move in map(chess.Move.from_uci, moves)]
    return (board.fen(), *(move.uci() for move in turned))


def cases():
    for name, start, entered, beta, move, sign in CASES:
        yield name, start, entered, beta, move, sign
        start, entered, move = mirrored(start, entered, move)
        yield name + "-mirrored", start, entered, beta, move, sign


class Trace:
    """The searches of replies at the question, and what each returned, with
    the plays between them."""

    def __init__(self):
        self.path, self.done, self.probed, self.verdicts, self.asked = [], {}, {}, [], []
        self.moved = {}

    def __call__(self, kind, facts):
        if kind == "ask":
            self.path.append((facts["move"].uci(), facts["attempt"]))
            if len(self.path) == 1:
                self.asked.append((facts["move"].uci(), facts["attempt"], facts["remaining"]))
        elif kind == "answer":
            self.done[tuple(self.path)] = (facts["board"].fen(), facts["ply"], facts["remaining"], facts["window"],
                                           facts["value"])
            self.path.pop()
        elif kind == "probe":
            self.probed[tuple(self.path)] = facts["board"].fen(), facts["score"]
        elif kind == "move" and not self.path:
            self.moved[facts["move"].uci()] = facts["place"], facts["reduced"], facts["refused"]
        elif kind == "verdict" and len(self.path) == 0:
            self.verdicts.append((facts["move"].uci(), facts["score"], facts["origin"], facts["why"]))


def ask(board, earlier, beta, remaining, memory, tables, faults=()):
    search = model.Search(memory=memory, tables=tables, faults=faults)
    trace = Trace()
    search.watch = trace
    value, _ = model.direct(search, board, 1, remaining, beta - 1, beta, earlier)
    return value, trace


def memories(board, earlier, beta, tables, leaf, sign):
    """Cold, warmed by the same question one depth sooner, and the contrast:
    the table's own answer already remembered, so that nobody probes."""
    cold = model.Memory(model.Table(4096))
    warm = model.Memory(model.Table(4096))
    ask(board, earlier, beta, WARMED_AT, warm, tables)
    known = model.Memory(model.Table(4096))
    last = chess.Board(leaf)
    known.table.put(last, model.Entry(None, 7, model.Stored(model.Tables.wdl(tables, last), model.EXACT, True, None, 0, 0)))
    return (("cold", cold), ("warm", warm), ("leaf-remembered", known))


COLUMNS = ("id memory start previous-move fen pieces ply remaining alpha beta evaluation move place group line "
           "table-position wdl shorter-remaining shorter-score shorter-origin below-beta in-a-band retried-for "
           "full-attempts other-retries without-the-origin-rule").split()
TRACE = "id memory ply after position remaining window score-for-the-side-to-move origin".split()


def derive(tables):
    found, traced = [], []
    for name, start, entered, beta, move, sign in cases():
        board, earlier = model.game(start, [entered])
        _, first = ask(board, earlier, beta, REMAINING, model.Memory(model.Table(4096)), tables)
        line = [move]
        shorter = ((move, "shorter"),)
        # The line of captures below the shorter reply, by the probes it made.
        under = [path for path in first.probed if path[:1] == shorter and len(path) == 4]
        chosen = [path for path in under if chains(first, path)]
        if not chosen:
            raise ValueError(f"{name}: no probe reaches the question")
        path = chosen[0]
        line = [step[0] for step in path]
        leaf = first.probed[path][0]
        for memory, held in memories(board, earlier, beta, tables, leaf, sign):
            before = held.copy()
            _, trace = ask(board, earlier, beta, REMAINING, held, tables)
            _, faulty = ask(board, earlier, beta, REMAINING, before, tables, ("no-tablebase-origin",))
            verdict = next(verdict for verdict in trace.verdicts if verdict[0] == move)
            others = [other for other in trace.verdicts if other[3] and other[0] != move]
            attempts = [entry for entry in trace.asked if entry[:2] == (move, "full")]
            blind = [entry for entry in faulty.asked if entry[:2] == (move, "full")]
            place, reduced, refused = trace.moved[move]
            if not reduced or refused:
                raise ValueError(f"{name} {memory}: {move} keeps its full search: {refused}")
            entry = next(entry for entry in model.ordered(board, None, (), [], {}) if entry.move.uci() == move)
            found.append(dict(zip(COLUMNS, map(str, (
                name, memory, start, entered, board.fen(), chess.popcount(board.occupied), 1, REMAINING, beta - 1, beta,
                model.evaluate(board), move, place,
                "quiet" if entry.group == model.QUIET else "other", " ".join(line), leaf, tables.wdl(chess.Board(leaf)),
                REMAINING - 2, verdict[1], verdict[2], "yes" if verdict[1] < beta else "no",
                "yes" if model.in_mate_band(verdict[1]) or model.in_tablebase_band(verdict[1]) else "no",
                ",".join(verdict[3]) or "-", len(attempts), len(others),
                f"{len(blind)} full attempts")))))
            for depth in range(1, 5):
                facts = trace.done.get(path[:depth])
                if facts is None:
                    continue
                reached, ply, remaining, window, value = facts
                traced.append(dict(zip(TRACE, map(str, (
                    name, memory, ply, " ".join(line[:depth]), reached, remaining, f"{window[0]}..{window[1]}",
                    value.score, value.origin)))))
    return found, traced


def shown(tables, fault):
    """The questions where a fault takes the full attempt away, each with its
    nodes under the approved rule and under the fault."""
    leaves = {row["id"]: row["table-position"] for row in derive(tables)[0]}
    for name, start, entered, beta, move, sign in cases():
        board, earlier = model.game(start, [entered])
        for memory, held in memories(board, earlier, beta, tables, leaves[name], sign):
            nodes, attempts = [], []
            for faults in ((), (fault,)):
                search = model.Search(held.copy(), tables=tables, faults=faults)
                trace = search.watch = Trace()
                model.direct(search, board, 1, REMAINING, beta - 1, beta, earlier)
                nodes.append(search.nodes)
                attempts.append(trace.asked.count((move, "full", REMAINING - 1)))
            if attempts == [1, 0]:
                yield f"{name}, {memory}", *nodes


def chains(trace, path):
    """Whether the table's score is what every search above it received."""
    score = trace.probed[path][1]
    for depth in range(len(path), 0, -1):
        value = trace.done[path[:depth]][4]
        if value.score != (score if (len(path) - depth) % 2 == 0 else -score) or value.origin != model.TABLEBASE:
            return False
    return True


WITNESS = "position wdl dtz".split()
READ_BY = """\
Read for fisher-d4k.3.1 on 2026-12-26 by ../syzygy/shakmaty-probe (shakmaty-syzygy, the version in its Cargo.lock)
from the committed KRBvKR.rtbw and KRBvKR.rtbz. origin.py --witness writes it and compares it with python-chess."""
COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by origin.py on python-chess 1.11.2, never from fisher.
README.md gives the sources and says what each column means. KRBvKR.rtbw is a committed fixture."""


def eligible(row):
    """Whether the move may be reduced, by python-chess and the row alone: what
    model.py says of it is not asked."""
    board, move = chess.Board(row["fen"]), chess.Move.from_uci(row["move"])
    after = board.copy()
    after.push(move)
    return (move in board.legal_moves and not board.is_check() and not after.is_check()
            and not board.is_capture(move) and not move.promotion and len(board.piece_map()) > 7
            and any(board.pieces(kind, board.turn) for kind in (chess.KNIGHT, chess.BISHOP, chess.ROOK, chess.QUEEN))
            and int(row["place"]) >= 4 and int(row["remaining"]) >= 3 and int(row["ply"]) >= 1
            and int(row["beta"]) - int(row["alpha"]) == 1 and abs(int(row["beta"])) <= model.ORDINARY)


def holds(found):
    """What the ticket asks of these rows. Raises where one does not hold."""
    signs = {name: sign for name, *_, sign in cases()}
    for row in found:
        sign = signs[row["id"]]
        want = (("tablebase", "tablebase-origin", "1") if row["memory"] != "leaf-remembered" else ("unresolved", "-", "0"))
        got = row["shorter-origin"], row["retried-for"], row["full-attempts"]
        if (got != want or not eligible(row) or int(row["wdl"]) != sign or int(row["shorter-score"]) != sign or row["below-beta"] != "yes" or row["in-a-band"] != "no"
                or row["without-the-origin-rule"] != "0 full attempts" or row["other-retries"] != "0"
                or row["group"] != "quiet" or row["pieces"] != "8"):
            raise ValueError(f"{row['id']} {row['memory']}: {row}")


def witnessed(found, probe):
    """Every table position's WDL and DTZ by shakmaty-syzygy, which stops this
    file where it does not agree with python-chess's WDL."""
    fens = sorted({row["table-position"] for row in found})
    out = subprocess.run([probe, *map(str, DIRECTORIES)], input="\n".join(fens) + "\n", capture_output=True, text=True,
                         check=True).stdout
    wanted = {row["table-position"]: row["wdl"] for row in found}
    got = {fen: wdl for fen, wdl, _ in (line.split("\t") for line in out.splitlines())}
    if got != wanted:
        raise ValueError(f"the two readers disagree: {got} and {wanted}")
    return [dict(zip(WITNESS, line.split("\t"), strict=True)) for line in out.splitlines()]


if __name__ == "__main__":
    rows, trace = derive(model.Tables(*DIRECTORIES))
    holds(rows)
    if "--witness" in sys.argv:
        read = witnessed(rows, sys.argv[sys.argv.index("--witness") + 1])
        write(HERE, "origin-witness.tsv", WITNESS, read, READ_BY, "--check" in sys.argv)
    write(HERE, "origin.tsv", COLUMNS, rows, COMMENT, "--check" in sys.argv)
    write(HERE, "origin-trace.tsv", TRACE, trace, COMMENT, "--check" in sys.argv)

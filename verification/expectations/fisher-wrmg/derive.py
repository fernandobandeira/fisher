"""Derive and check the staged files of fisher-wrmg.1. Nothing here reads fisher.

Written on 2026-12-25 on python-chess 1.11.2 by the author of the expected
values, who writes no verifier and no production code for fisher-wrmg (D192).

    python3 -I derive.py --write      # write the .tsv files beside this script
    python3 -I derive.py --check      # derive again and compare byte for byte
    python3 -I derive.py --controls   # break one rule at a time; every one must be caught
    python3 -I derive.py --claim ROOT PLACE MOVE MATE   # judge one reported mate

--claim prints true, false or indeterminate, with exit status 0, 4 or 3, and 2
for input it cannot read. Status 1 is a crash, not an answer. It searches at most DEEPEST plies and remembers at
most MEMORY positions for each root move. Past either it is indeterminate.
"""

import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import histories as cases  # noqa: E402
import king_and_queen  # noqa: E402

assert chess.__version__ == "1.11.2", chess.__version__

FEN = cases.WITNESS
BOUND = 9  # plies from the root to checkmate that root-mates.tsv decides
DEEPEST = 15       # plies that --claim searches
MEMORY = 400_000   # positions it remembers, about a minute and a half

# ---------------------------------------------------------------- mate proofs


def played(fen, moves):
    board = chess.Board(fen)
    for move in moves.split():
        board.push(board.parse_uci(move))
    return board


def drawn(board, second_from=None):
    """A draw by rule at a position that is not checkmate. The third occurrence
    counts the supplied FEN and every played move. With second_from, a second
    occurrence whose first lies after that ply is a draw too (D121)."""
    if board.is_stalemate() or board.is_insufficient_material() or board.halfmove_clock >= 100:
        return True
    if board.is_repetition(3):
        return True
    if second_from is None:
        return False
    here, back, count = board._transposition_key(), board.copy(), 0
    while back.move_stack and back.ply() - 1 > second_from:
        back.pop()
        count += back._transposition_key() == here
    return count > 0


class Literal:
    """Plays every line on the board with its whole move stack. No memory, no
    ordering, and draws counted afresh at every position."""

    def __init__(self, second=False):
        self.second = second

    def distance(self, board, move, limit):
        """Plies from the root to the shortest forced checkmate after `move`:
        positive when the mover gives it, negative when the mover suffers it."""
        root = board.ply() if self.second else None
        board.push(move)
        try:
            if board.is_checkmate():
                return 1
            if drawn(board, root):
                return "draw"
            for plies in range(1, limit):
                if plies % 2 and self.wins(board, plies, root):
                    return -(plies + 1)
                if plies % 2 == 0 and self.loses(board, plies, root):
                    return plies + 1
            return None
        finally:
            board.pop()

    def wins(self, board, plies, root):
        for move in list(board.legal_moves):
            if plies == 1 and not board.gives_check(move):
                continue
            board.push(move)
            good = board.is_checkmate() or (plies >= 3 and not drawn(board, root) and self.loses(board, plies - 1, root))
            board.pop()
            if good:
                return True
        return False

    def loses(self, board, plies, root):
        for move in list(board.legal_moves):
            board.push(move)
            holds = board.is_checkmate() or drawn(board, root) or not self.wins(board, plies - 1, root)
            board.pop()
            if holds:
                return False
        return True


class TooLarge(Exception):
    """The search stopped at its limit, so it decided nothing."""


class Remembering:
    """The same question with a memory. A position that occurred twice up to the
    root is a draw when it occurs again. A forced mate of shortest length never
    visits one position twice after the root, because the plies left fall at
    every step, so those two occurrences are the only ones that can matter."""

    def __init__(self, board, repetition=True):
        count, back = {}, board.copy()
        for _ in range(board.halfmove_clock + 1):
            key = back._transposition_key()
            count[key] = count.get(key, 0) + 1
            if not back.move_stack:
                break
            back.pop()
        self.twice = {key for key, times in count.items() if times >= 2} if repetition else set()
        self.memory = {}

    def draw(self, board):
        return board._transposition_key() in self.twice or board.is_stalemate() or board.is_insufficient_material()

    def distance(self, board, move, limit):
        assert board.halfmove_clock + limit < 100
        board.push(move)
        try:
            if board.is_checkmate():
                return 1
            if self.draw(board):
                return "draw"
            for plies in range(1, limit):
                if plies % 2 and self.wins(board, plies):
                    return -(plies + 1)
                if plies % 2 == 0 and self.loses(board, plies):
                    return plies + 1
            return None
        finally:
            board.pop()

    def wins(self, board, plies):
        key = board._transposition_key(), plies
        if key not in self.memory:
            if len(self.memory) >= MEMORY:
                raise TooLarge
            self.memory[key] = (plies > 1 and self.wins(board, plies - 2)) or self.tries(board, plies)
        return self.memory[key]

    def tries(self, board, plies):
        for move in sorted(board.legal_moves, key=lambda m: not board.gives_check(m)):
            if plies == 1 and not board.gives_check(move):
                return False
            board.push(move)
            good = board.is_checkmate() or (plies >= 3 and not self.draw(board) and self.loses(board, plies - 1))
            board.pop()
            if good:
                return True
        return False

    def loses(self, board, plies):
        for move in list(board.legal_moves):
            board.push(move)
            holds = board.is_checkmate() or self.draw(board) or not self.wins(board, plies - 1)
            board.pop()
            if holds:
                return False
        return True


# name, moves from FEN, the only root moves the search may play (or all)
ROOTS = [
    ("black", "b1a2 d3d2 a2b1 d2d3 b1a2 d3d2", ""),
    ("white", "b1a2 d3d2 a2b1 d2d3 b1a2", "d3d2"),
    ("third", "b1b2 d3d4 b2b1 d4d3 b1a2 d3d1 a2b2", ""),
    # The positions after the defence, with the whole game and with none of it repeated.
    ("after-defence", "b1a2 d3d2 a2b1 d2d3 b1a2 d3d2 a2b1", ""),
    ("after-defence-short", "b1a2 d3d2 a2b1", ""),
    ("after-third-defence", "b1b2 d3d4 b2b1 d4d3 b1a2 d3d1 a2b2 d1e2 b2b1", ""),
]


# The positions the earlier searches of the sessions start from.
EARLIER = [("earlier-black", "b1a2 d3d2", ""), ("earlier-white", "b1b2", "")]


def mirror_moves(moves):
    turned = []
    for text in moves.split():
        move = chess.Move.from_uci(text)
        turned.append(chess.Move(chess.square_mirror(move.from_square), chess.square_mirror(move.to_square)).uci())
    return " ".join(turned)


def mirror_fen(fen):
    return chess.Board(fen).mirror().fen()


def roots():
    for name, moves, only in ROOTS:
        yield name, FEN, moves, only
    for name, moves, only in ROOTS[:3]:
        yield name + "-mirror", mirror_fen(FEN), mirror_moves(moves), mirror_moves(only)
    for name, moves, only in EARLIER:
        yield name, FEN, moves, only
        yield name + "-mirror", mirror_fen(FEN), mirror_moves(moves), mirror_moves(only)


def uci(plies):
    return (plies + 1) // 2 if plies > 0 else -(-plies // 2)


def distances(fen, moves, solver=None):
    board = played(fen, moves)
    solver = solver or Remembering(board)
    return {move.uci(): solver.distance(board, move, BOUND) for move in board.legal_moves}


def judge(table, only, place, move, mate, bound=BOUND):
    """Whether `score mate <mate>` on the line at `place` that starts with
    `move` is proved. True or False only on a mate, a draw or a claim within
    `bound`. None where the table found no mate and the claim reaches further:
    that absence neither proves nor disproves it."""
    eligible = [m for m in table if not only or m in only.split()]
    if move not in eligible:
        return False, "not an eligible move"
    limit = 2 * mate - 1 if mate > 0 else 2 * -mate
    decisive = [move] if mate > 0 or place > 1 else eligible
    unknown = None
    for candidate in decisive:
        found = table[candidate]
        if found is None and limit > bound:
            unknown = f"{candidate}: no mate within {bound} plies"
        elif not isinstance(found, int) or (found > 0) != (mate > 0) or abs(found) > limit:
            text = "no mate within %d plies" % limit if found is None else found if found == "draw" else f"mate {uci(found)}"
            return False, f"{candidate}: {text}"
    return (None, unknown) if unknown else (True, "proved")


def decide_claim(name, place, move, mate):
    """judge, searched as far as the claim needs and no further than DEEPEST."""
    fen, moves, only = next((f, m, o) for n, f, m, o in roots() if n == name)
    board = played(fen, moves)
    limit = min(DEEPEST, 2 * abs(mate))
    table = {m.uci(): None for m in board.legal_moves}
    for text in table:
        if text == move or (mate < 0 and place == 1 and (not only or text in only.split())):
            try:
                table[text] = Remembering(board).distance(board, chess.Move.from_uci(text), limit)
            except TooLarge:
                return None, f"{text}: more than {MEMORY} positions"
    return judge(table, only, place, move, mate, limit)


def root_mates():
    head = ["root", "moves", "root_move", "eligible", "shortest_plies", "uci"]
    rows = []
    for name, fen, moves, only in roots():
        for move, found in distances(fen, moves).items():
            allowed = "yes" if not only or move in only.split() else "no"
            if isinstance(found, int):
                rows.append([name, moves, move, allowed, str(found), f"mate {uci(found)}"])
            else:
                rows.append([name, moves, move, allowed, found or f"none-{BOUND}", "-"])
    return head, rows


# root, place, move, claimed mate, expected verdict, where the claim comes from.
CLAIMS = [
    ("black", 1, "a2b3", -2, "false", "observed on bd232365 (fisher-wrmg)"),
    ("black", 1, "a2b1", -2, "false", "stager"),
    ("black", 1, "a2b1", -3, "true", "stager"),
    ("black", 1, "a2b3", -3, "true", "stager"),
    ("black", 2, "a2b3", -2, "true", "stager"),
    ("black", 2, "a2b1", -2, "false", "stager"),
    ("black", 1, "a2b1", 3, "false", "stager"),
    ("white", 1, "d3d2", 3, "false", "observed on bd232365 (fisher-wrmg)"),
    ("white", 1, "d3d2", 4, "true", "stager"),
    ("white", 1, "d3d2", 5, "true", "stager"),
    ("white", 1, "a5a3", 1, "false", "stager"),
    ("third", 3, "d1e2", 3, "false", "observed on bd232365 (fisher-wrmg)"),
    ("third", 1, "d1e2", 3, "false", "stager"),
    ("third", 3, "d1e2", 4, "true", "stager"),
    ("third", 3, "g1f1", 3, "true", "observed on bd232365 with no earlier search (fisher-wrmg)"),
    ("third", 1, "a5d2", 1, "true", "stager"),
    ("third", 2, "a5e5", 2, "true", "stager"),
    ("third", 2, "a5e5", 1, "false", "stager"),
    ("after-defence", 1, "d2d3", 2, "false", "stager"),
    ("after-defence-short", 1, "d2d3", 2, "true", "stager"),
    ("after-third-defence", 1, "e2d3", 2, "false", "stager"),
    # Exactly 9 plies, the last distance the table holds, and one move shorter.
    ("third", 3, "a5d8", 5, "true", "stager"),
    ("third", 3, "a5d8", 4, "false", "stager"),
    # Exactly 15 plies. The table says none-9, which decides only the first.
    ("third", 3, "a5a3", 5, "false", "stager"),
    ("third", 3, "a5a3", 7, "false", "stager"),
    ("third", 3, "a5a3", 8, "true", "stager"),
    ("third", 3, "a5a3", 47, "true", "stager"),
    # The earlier searches.
    ("earlier-black", 1, "a2b3", -2, "true", "stager"),
    ("earlier-black", 1, "a2b1", -1, "false", "stager"),
    ("earlier-white", 1, "a5a3", 1, "true", "stager"),
    ("earlier-white", 2, "a5c3", 2, "true", "stager"),
    ("earlier-white", 2, "a5c3", 1, "false", "stager"),
]


def claims():
    head = ["root", "place", "root_move", "claim", "verdict", "reason", "claim_from", "decided_by"]
    rows, tables = [], {name: (distances(fen, moves), only) for name, fen, moves, only in roots()}
    for name, place, move, mate, expected, source in CLAIMS:
        for suffix in ("", "-mirror"):
            if name + suffix not in tables:
                continue
            table, only = tables[name + suffix]
            move_here = mirror_moves(move) if suffix else move
            verdict, reason = judge(table, only, place, move_here, mate)
            source_of = "root-mates.tsv"
            if verdict is None:
                verdict, reason = decide_claim(name + suffix, place, move_here, mate)
                source_of = "derive.py --claim"
            assert verdict is (expected == "true"), (name + suffix, place, move, mate, verdict, reason)
            rows.append([name + suffix, str(place), move_here, f"mate {mate}", expected, reason, "mirrored" if suffix else source, source_of])
    return head, rows


# name, root, MultiPV for the earlier search and for the judged one, earlier
# search, judged go. Both settings of SelectiveSearch run each.
SESSIONS = [
    ("black-depth", "black", "1", "1", "b1a2 d3d2", "go depth 2", "go depth 2"),
    ("black-mate", "black", "1", "1", "b1a2 d3d2", "go depth 2", "go mate 3 depth 5"),
    ("white-depth", "white", "1", "1", "b1a2 d3d2", "go depth 2", "go depth 3 searchmoves d3d2"),
    ("white-mate", "white", "1", "1", "b1a2 d3d2", "go depth 2", "go mate 3 depth 5 searchmoves d3d2"),
    ("third-place", "third", "2", "3", "b1b2", "go depth 3", "go depth 3"),
]


SESSIONS_EARLIER = {session[0]: session[4] for session in SESSIONS}


def sessions():
    head = ["name", "root", "earlier_root", "earlier_multipv", "multipv", "earlier_position", "earlier_go", "position", "go",
            "depth", "shortest_root_mate", "stop_before_depth"]
    rows, table = [], {name: (fen, moves, only) for name, fen, moves, only in roots()}
    for name, root, before, now, earlier, earlier_go, go in SESSIONS:
        for suffix in ("", "-mirror"):
            fen, moves, only = table[root + suffix]
            found = distances(fen, moves)
            eligible = [found[m] for m in found if not only or m in only.split()]
            winning = [d for d in eligible if isinstance(d, int) and d > 0]
            losing = all(isinstance(d, int) and d < 0 for d in eligible)
            shortest = min(winning) if winning else min(eligible) if losing else None
            assert shortest is not None
            words = go.split()
            depth = words[words.index("depth") + 1]
            stop = "-"
            if "mate" in words:
                asked = int(words[words.index("mate") + 1])
                stop = f"only after mate {uci(shortest)}" if abs(uci(shortest)) <= asked else "never"
            if suffix:
                earlier = mirror_moves(earlier)
                if only:
                    go = go.replace(ROOTS[1][2], only)
            start = next(n for n, m, _ in EARLIER if m == SESSIONS_EARLIER[name])
            rows.append([name + suffix, root + suffix, start + suffix, before, now, f"position fen {fen} moves {earlier}", earlier_go,
                         f"position fen {fen} moves {moves}", go, depth, f"mate {uci(shortest)}", stop])
    return head, rows


# ---------------------------------------------------------- histories and reads


def key(board):
    """GLOSSARY, Repetition: pieces, side to move, castling rights and a legal
    en passant capture, as text."""
    return " ".join(board.fen(en_passant="legal").split()[:4])


def positions(row):
    board = chess.Board(row["fen"])
    boards = [board.copy()]
    for move in (row["game"] + " " + row["path"]).split():
        board.push(board.parse_uci(move))
        boards.append(board.copy())
    return boards


def repeats(boards):
    """Plies since the last capture or pawn move, grouped where equal."""
    first = max(0, len(boards) - 1 - boards[-1].halfmove_clock)
    places = {}
    for ply in range(first, len(boards)):
        places.setdefault(key(boards[ply]), []).append(ply)
    return ["=".join(map(str, plies)) for plies in places.values() if len(plies) > 1], first


def fate(row, boards):
    here, root, now = key(boards[-1]), len(row["game"].split()), len(boards) - 1
    first = max(0, now - boards[-1].halfmove_clock)
    before = [ply for ply in range(first, now) if key(boards[ply]) == here]
    if len(before) >= 2 or any(ply > root for ply in before) or drawn(boards[-1]):
        return "drawn"
    return "read"


def staged_histories():
    head = ["name", "fen", "game", "path", "ply", "clock", "current", "since_reset", "repeats", "repeated", "reach", "why"]
    rows, pairs = [], {}
    for row in cases.HISTORIES:
        boards = positions(row)
        found, first = repeats(boards)
        assert ",".join(found) == (row["pairs"].replace("-", "")), (row["name"], found)
        # python-chess's own count, position by position, must say the same.
        assert bool(found) == any(b.is_repetition(2) for b in boards[first:]), row["name"]
        assert fate(row, boards) == row["reach"], row["name"]
        for ply in range(len(row["game"].split()) + 1, len(boards) - 1):  # the search went past these
            assert fate(row, boards[:ply + 1]) == "read", (row["name"], ply)
        assert not boards[-1].is_game_over()
        ply = str(len(row["path"].split()))
        clock = str(boards[-1].halfmove_clock)
        pairs[row["name"]] = (key(boards[-1]), clock, ply, bool(found))
        rows.append([row["name"], row["fen"], row["game"] or "-", row["path"], ply, clock, boards[-1].fen(en_passant="legal"),
                     str(first), row["pairs"], "yes" if found else "no", row["reach"], row["why"]])
    for once, twice in cases.PAIRS:
        assert pairs[once][:3] == pairs[twice][:3] and not pairs[once][3] and pairs[twice][3], (once, twice)
    return head, rows


def adjust(value, ply):
    """Mate and table scores count from the root, so they lose the receiving
    ply. Judged on the stored value."""
    size = abs(value)
    if size >= cases.EDGE or 19_745 <= size <= 20_000:
        return value - ply if value > 0 else value + ply
    return value


def decide(read, facts, guard=100, edge=100, probe_gap=0):
    """The rules as README.md states them, in one place."""
    ply, clock, repeated = facts
    reasons = []
    if read["kind"] == "probe":
        if clock != 0:
            reasons.append("clock")
        if read["read_probing"] != "on":
            reasons.append("probing")
        if read["stored_depth"] < read["read_depth"] + probe_gap:
            reasons.append("depth")
    else:
        stored = clock if read["stored_clock"] is None else read["stored_clock"]
        if read["stored_depth"] != read["read_depth"]:
            reasons.append("depth")
        if clock + read["read_depth"] >= guard:
            reasons.append("guard")
        if stored != clock and (max(stored, clock) + read["plies"] >= edge
                                or (0 in (stored, clock) and read["within_limit"] == "yes")):
            reasons.append("clock")
        if read["stored_probing"] != read["read_probing"]:
            reasons.append("probing")
        if abs(read["value"]) >= cases.EDGE and repeated:
            reasons.append("withheld")
    score = adjust(read["value"], ply)
    alpha, beta = window(read, score)
    high, low = score >= beta, score <= alpha
    if not {"lower": high, "upper": low}.get(read["bound"], high or low):
        reasons.append("window")
    return reasons, score, alpha, beta


def window(read, score):
    if read["window"] == "inside":
        return score - 1, score + 1
    if read["window"] == "below":
        return score, score + 1   # a lower bound one short of beta
    if read["window"] == "above":
        return score - 1, score   # an upper bound one above alpha
    return (score - 1, score) if read["bound"] in ("exact-high", "lower") else (score, score + 1)


PROBE_EXTRA = 6         # a direct probe is stored this much deeper than it was made
LARGEST_TABLE = 4       # pieces, in verification/fixtures/syzygy


def write_call(read, clock):
    """The arguments that install the entry, from ply 0, where a score counted
    from the root and one counted from the position are the same."""
    value = read["value"]
    if read["kind"] == "probe":
        return dict(writer="remember_probe", ply=0, depth=read["stored_depth"] - PROBE_EXTRA, value=value, alpha=None, beta=None)
    alpha, beta = {"lower": (value - 1, value), "upper": (value, value + 1)}.get(read["bound"], (value - 1, value + 1))
    return dict(writer="remember_value", ply=0, depth=read["stored_depth"], value=value, alpha=alpha, beta=beta)


def slot(call, read, clock):
    """What the table holds after the call: score, bound and depth, or None
    where it stores no score. D117 for the guard; the rest is the writer's."""
    value, size = call["value"], abs(call["value"])
    if size >= cases.EDGE or 19_745 <= size <= 20_000:
        value += call["ply"] if value > 0 else -call["ply"]
    if call["writer"] == "remember_probe":
        return (value, read["bound"], min(call["depth"] + PROBE_EXTRA, 254)) if clock == 0 and call["depth"] >= 1 else None
    if clock + call["depth"] >= 100:
        return None
    bound = "upper" if call["value"] <= call["alpha"] else "lower" if call["value"] >= call["beta"] else "exact"
    return value, bound, call["depth"]


def setup_faults(read, clock, pieces):
    """Why the entry cannot be stored as staged, or the read cannot be made."""
    faults = []
    stored = clock if read["stored_clock"] is None else read["stored_clock"]
    wanted = read["value"], read["bound"].split("-")[0], read["stored_depth"]
    if slot(write_call(read, stored), read, stored) != wanted:
        faults.append("the writer does not store it")
    if stored + read["plies"] > 100:
        faults.append("more plies than the fifty-move rule leaves")
    if read["read_depth"] < 1:
        faults.append("no table read at the horizon")
    if read["within_limit"] == "yes" and (read["read_probing"] != "on" or pieces > LARGEST_TABLE):
        faults.append("within a probe limit that is not there")
    if read["kind"] == "probe" and (pieces > LARGEST_TABLE or (read["read_probing"] == "on") != (read["within_limit"] == "yes")):
        faults.append("a direct probe outside the tables")
    return faults


def facts_of(histories_rows):
    return {row[0]: (int(row[4]), int(row[5]), row[9] == "yes") for row in histories_rows}


def staged_reads(decider=decide, keep_move=True):
    head = ["id", "group", "history", "kind", "stored_score", "bound", "stored_depth", "stored_clock", "stored_plies",
            "stored_probing", "stored_move", "writer", "write_ply", "write_depth", "write_value", "write_alpha",
            "write_beta", "read_depth", "read_probing", "within_probe_limit", "alpha", "beta",
            "refused_by", "score", "move"]
    rows, facts = [], facts_of(staged_histories()[1])
    last = {row["name"]: positions(row)[-1] for row in cases.HISTORIES}
    moves = {name: min(m.uci() for m in board.legal_moves) for name, board in last.items()}
    late = next(row for row in cases.HISTORIES if row["name"] == cases.PAIRS[6][0])
    direct = played(late["fen"], cases.DIRECT)
    assert key(direct) == key(last[late["name"]]) and direct.halfmove_clock == 94
    for number, read in enumerate(cases.READS, 1):
        ply, clock, _ = facts[read["history"]]
        reasons, score, alpha, beta = decider(read, facts[read["history"]])
        expected = read["expect"]
        if decider is decide:
            assert ("used" if not reasons else expected if expected in reasons else reasons[0]) == expected, (number, read, reasons)
        move = moves[read["history"]] if read["kind"] == "ordinary" else "-"
        stored = clock if read["stored_clock"] is None else read["stored_clock"]
        faults = setup_faults(read, clock, len(last[read["history"]].piece_map()))
        assert not faults, (number, read, faults)
        call = write_call(read, stored)
        rows.append([f"r{number:03}", read["group"], read["history"], read["kind"], str(read["value"]), read["bound"].split("-")[0],
                     str(read["stored_depth"]), str(stored), str(read["plies"]), read["stored_probing"], move,
                     call["writer"], str(call["ply"]), str(call["depth"]), str(call["value"]),
                     *("-" if edge is None else str(edge) for edge in (call["alpha"], call["beta"])),
                     str(read["read_depth"]), read["read_probing"], read["within_limit"], str(alpha), str(beta),
                     "+".join(reasons) or "-", "-" if reasons else str(score), move if keep_move or not reasons else "-"])
    return head, rows


def staged_sequences(fault=None):
    """Each write as SearchProgress makes it: at the receiving ply, with the
    score counted from the root. `fault` breaks the table or the rule."""
    head = ["sequence", "step", "action", "history", "ply", "clock", "depth", "value", "alpha", "beta",
            "stored_score", "stored_bound", "stored_depth", "stored_clock", "stored_plies", "stored_move",
            "refused_by", "score", "move"]
    rows, facts = [], facts_of(staged_histories()[1])
    boards = {row["name"]: positions(row)[-1] for row in cases.HISTORIES}
    for number, (stored, bound, writer, reads) in enumerate(cases.SEQUENCES, 1):
        ply, clock, writer_repeats = facts[writer]
        move = min(m.uci() for m in boards[writer].legal_moves)
        value = adjust(stored, ply)
        side = bound.split("-")[0]
        alpha, beta = {"lower": (value - 1, value), "upper": (value, value + 1)}.get(side, (value - 1, value + 1))
        call = dict(writer="remember_value", ply=ply, depth=1, value=value, alpha=alpha, beta=beta)
        assert slot(call, dict(bound=side), clock) == (stored, side, 1), (number, value)
        entry = [str(stored), side, "1", str(clock), "0", move]
        if fault == "the write is suppressed" and writer_repeats and abs(stored) >= cases.EDGE:
            entry[:5] = ["-"] * 5
        rows.append([f"s{number:02}", "1", "write", writer, str(ply), str(clock), "1", str(value), str(alpha), str(beta), *entry, "-", "-", move])
        for step, (name, expected) in enumerate(reads, 2):
            assert key(boards[name]) == key(boards[writer]) and facts[name][:2] == (ply, clock)
            row = dict(kind="ordinary", value=stored, bound=bound, stored_depth=1, read_depth=1, stored_clock=clock, plies=0,
                       stored_probing="off", read_probing="off", within_limit="no", window=None)
            repeats = writer_repeats if fault == "the writer's history is judged" else facts[name][2]
            reasons, score, low, high = decide(row, (ply, clock, repeats))
            if fault is None:
                assert (reasons or ["used"]) == [expected], (number, step, reasons)
            if entry[0] == "-":
                reasons = reasons or ["nothing stored"]
            if reasons and fault == "a refusal deletes the score":
                entry = ["-"] * 5 + entry[5:]
            if reasons and fault == "a refusal deletes the entry":
                entry = ["-"] * 6
            rows.append([f"s{number:02}", str(step), "read", name, str(ply), str(clock), "1", "-", str(low), str(high), *entry,
                         "+".join(reasons) or "-", "-" if reasons else str(score), entry[5]])
    return head, rows


# ------------------------------------------------------------------ controls


OUTCOME = -2  # score and move, the last two columns. A changed reason alone does not count.


def rule_controls():
    """Wrong forms of the owner's rule. Each must change the outcome of a read."""
    boards = {row["name"]: positions(row) for row in cases.HISTORIES}
    rootply = {row["name"]: len(row["game"].split()) for row in cases.HISTORIES}

    def duplicate(keys):
        return len(set(keys)) < len(keys)

    def apart(keys, counts):
        return any(keys[i] == keys[j] and counts(j - i) for j in range(len(keys)) for i in range(j))

    def since(name):
        b = boards[name]
        return max(0, len(b) - 1 - b[-1].halfmove_clock)

    def keys(name, form=key, start=None, stop=None):
        return [form(b) for b in boards[name][since(name) if start is None else start:stop]]

    def placement(*fields):
        return lambda board: tuple(key(board).split()[i] for i in fields)

    histories = {
        "no refusal at all": lambda n: False,
        "every history repeats": lambda n: True,
        "the current position alone": lambda n: key(boards[n][-1]) in keys(n, stop=-1),
        "all but the current position": lambda n: duplicate(keys(n, stop=-1)),
        "positions before the root alone": lambda n: duplicate(keys(n, stop=rootply[n])),
        "positions up to the root": lambda n: duplicate(keys(n, stop=rootply[n] + 1)),
        "the root and the path alone": lambda n: duplicate(keys(n, start=max(since(n), rootply[n]))),
        "the path after the root alone": lambda n: duplicate(keys(n, start=max(since(n), rootply[n] + 1))),
        "the root left out": lambda n: duplicate([k for i, k in enumerate(keys(n), since(n)) if i != rootply[n]]),
        "captures and pawn moves ignored": lambda n: duplicate(keys(n, start=0)),
        "a reset counted only up to the root": lambda n: duplicate(keys(n, start=max(0, rootply[n] - boards[n][rootply[n]].halfmove_clock))),
        "only a pawn move resets": lambda n: duplicate(keys(n, start=since(n) if not n.startswith("capture-reset") else 0)),
        "only a capture resets": lambda n: duplicate(keys(n, start=since(n) if not n.startswith("pawn-reset") else 0)),
        "the position after the reset left out": lambda n: duplicate(keys(n, start=since(n) + 1)),
        "the supplied FEN left out": lambda n: duplicate(keys(n, start=max(1, since(n)))),
        "a repeat at any time forbids for good": lambda n: any(duplicate([key(b) for b in boards[n][max(0, i - b.halfmove_clock):i + 1]]) for i, b in enumerate(boards[n])),
        "three occurrences needed": lambda n: any(keys(n).count(k) > 2 for k in keys(n)),
        "a repeat 4 plies back alone": lambda n: apart(keys(n), lambda gap: gap == 4),
        "a repeat at a multiple of 4 plies alone": lambda n: apart(keys(n), lambda gap: gap % 4 == 0),
        "a repeat up to 6 plies back alone": lambda n: apart(keys(n), lambda gap: gap <= 6),
        "a repeat up to 10 plies back alone": lambda n: apart(keys(n), lambda gap: gap <= 10),
        "castling rights ignored": lambda n: duplicate(keys(n, placement(0, 1, 3))),
        "side to move ignored": lambda n: duplicate(keys(n, placement(0, 2, 3))),
        "en passant ignored": lambda n: duplicate(keys(n, placement(0, 1, 2))),
        "the current position counted twice": lambda n: duplicate(keys(n) + keys(n, start=len(boards[n]) - 1)),
        "the root counted twice": lambda n: since(n) <= rootply[n] or duplicate(keys(n)),
    }
    base = [row[OUTCOME:] for row in staged_reads()[1]]

    def caught(decider):
        return [r[0] for r, good in zip(staged_reads(decider)[1], base) if r[OUTCOME:] != good]

    results = []
    for name, repeated in histories.items():
        by_name = {n: repeated(n) for n in boards}
        results.append((name, caught(lambda read, facts: decide(read, facts[:2] + (by_name[read["history"]],)))))

    def ranged(inside):
        def decider(read, facts):
            reasons, *rest = decide(read, facts)
            reasons = [r for r in reasons if r != "withheld"]
            if read["kind"] == "ordinary" and facts[2] and inside(read, facts[0]):
                reasons.append("withheld")
            return (reasons, *rest)
        return decider

    def stays(read, ply):
        return abs(read["value"]) >= cases.EDGE

    ranges = {
        "every score withheld": lambda r, p: True,
        "judged after the receiving ply": lambda r, p: abs(adjust(r["value"], p)) >= cases.EDGE,
        "the lowest mate value left out": lambda r, p: abs(r["value"]) > cases.EDGE,
        "the highest mate value left out": lambda r, p: cases.EDGE <= abs(r["value"]) < cases.MATE,
        "one ordinary value too many": lambda r, p: abs(r["value"]) >= cases.EDGE - 1,
        "table scores withheld": lambda r, p: abs(r["value"]) >= 19_745,
        "the winning side alone": lambda r, p: r["value"] >= cases.EDGE,
        "the losing side alone": lambda r, p: r["value"] <= -cases.EDGE,
        "exact scores alone": lambda r, p: stays(r, p) and r["bound"].startswith("exact"),
        "bounds alone": lambda r, p: stays(r, p) and not r["bound"].startswith("exact"),
        "lower bounds let through": lambda r, p: stays(r, p) and r["bound"] != "lower",
        "upper bounds let through": lambda r, p: stays(r, p) and r["bound"] != "upper",
    }
    results += [(name, caught(ranged(inside))) for name, inside in ranges.items()]

    def without(reason):
        def decider(read, facts):
            reasons, *rest = decide(read, facts)
            return ([r for r in reasons if r != reason or (abs(read["value"]) < cases.EDGE)], *rest)
        return decider

    results += [(f"a unique history skips the {reason} rule for a mate", caught(without(reason)))
                for reason in ("depth", "guard", "clock", "probing", "window")]
    limits = {
        "the read guard one ply late": dict(guard=101),
        "the read guard one ply early": dict(guard=99),
        "the clock rule one ply late": dict(edge=101),
        "the clock rule one ply early": dict(edge=99),
        "a direct probe needs a greater depth": dict(probe_gap=1),
        "a direct probe may be one ply short": dict(probe_gap=-1),
    }
    results += [(name, caught(lambda read, facts: decide(read, facts, **change))) for name, change in limits.items()]

    def inside(read, facts):
        reasons, *rest = decide(read, facts)
        return ([r for r in reasons if r != "window" or read["bound"] != "exact"], *rest)

    results.append(("an exact score inside the window ends the search", caught(inside)))
    results.append(("a refusal drops the move", [r[0] for r, good in zip(staged_reads(keep_move=False)[1], base) if r[OUTCOME:] != good]))
    sound = staged_sequences()[1]
    for name in ("the write is suppressed", "a refusal deletes the score", "a refusal deletes the entry", "the writer's history is judged"):
        results.append((name, [f"{r[0]}.{r[1]}" for r, good in zip(staged_sequences(name)[1], sound) if r[OUTCOME:] != good[OUTCOME:]]))
    return results


def setup_controls():
    """The inputs that 47f1c524 staged by mistake, each of which must be refused."""
    late, reset, plain = (dict(next(r for r in cases.READS if r["group"] == group and r["expect"] == expect))
                          for group, expect in (("kept-rules", "guard"), ("probe", "used"), ("probe", "probing")))
    return [("a score stored at clock 98 and depth 2", setup_faults({**late, "stored_clock": 98}, 98, 32)),
            ("a direct probe stored at depth 1", setup_faults({**reset, "stored_depth": 1}, 0, 4)),
            ("a probe limit with probing off", setup_faults({**plain, "within_limit": "yes"}, 0, 4))]


def solver_controls():
    """Without the repetition rule each observed false claim would be true, so
    the verdicts rest on the supplied history."""
    out = []
    for name, move, mate in (("black", "a2b3", -2), ("white", "d3d2", 3), ("third", "d1e2", 3)):
        moves, only = next((m, o) for n, m, o in ROOTS if n == name)
        board = played(FEN, moves)
        table = distances(FEN, moves, Remembering(board, repetition=False))
        verdict, _ = judge(table, only, 1, move, mate)
        out.append((f"{name}: mate {mate} with repetition ignored", verdict))
    return out


def last_of_the_line():
    """The 15 plies of a5a3 by another method. Its only legal reply, b2a3, leaves
    a king and queen against a king, and king_and_queen.py gives White's exact
    distance there."""
    won, lost = king_and_queen.solve()
    assert max(won.values()) == 19 and len(won) == 144_508
    moves = next(m for n, m, _ in ROOTS if n == "third")
    board = played(FEN, moves + " a5a3")
    assert [move.uci() for move in board.legal_moves] == ["b2a3"]
    board.push_uci("b2a3")
    (queen,) = board.pieces(chess.QUEEN, chess.WHITE)
    assert len(board.piece_map()) == 3
    left = won[board.king(chess.WHITE), queen, board.king(chess.BLACK)]
    assert 2 + left == 15, left
    return left


def literal_agrees():
    """The walk with the whole move stack gives the same distances, to 5 plies
    for a win and 6 for a loss, and to 7 for the two disputed moves, the two
    where Stockfish found only a longer mate and a5d8, whose mate takes 9. It is run with the third
    occurrence alone and with D121's second occurrence too."""
    deeper = {("white", "d3d2"), ("third", "d1e2"), ("third", "a5d8"), ("after-defence", "d2f4"), ("after-defence-short", "d2g5")}
    count = 0
    for name, moves, _ in ROOTS + EARLIER:
        board = played(FEN, moves)
        quick = distances(FEN, moves)
        for second in (False, True):
            for move in list(board.legal_moves):
                limit = 7 if (name, move.uci()) in deeper else 6 if board.turn == chess.BLACK else 5
                slow = Literal(second).distance(board, move, limit)
                fast = quick[move.uci()]
                if isinstance(fast, int) and abs(fast) > limit:
                    fast = None
                assert slow == fast, (name, move.uci(), second, slow, fast)
                count += 1
    return count


def refutations():
    """Every White move after the defence, against a mate in the three plies left."""
    out = []
    for name in ("after-defence", "after-third-defence", "after-defence-short"):
        moves = next(m for n, m, _ in ROOTS if n == name)
        table = distances(FEN, moves)
        good = sorted(m for m, d in table.items() if isinstance(d, int) and 0 < d <= 3)
        out.append((name, len(table), good))
    return out


# ---------------------------------------------------------------------- files

FILES = {
    "root-mates.tsv": (root_mates, "# The shortest forced checkmate after each root move, with the supplied game counted.\n"),
    "claims.tsv": (claims, "# Reported mates and whether each is proved. A verifier's judge must agree with every row.\n"),
    "sessions.tsv": (sessions, "# The sessions to run, and what a search for a mate may stop on.\n"),
    "histories.tsv": (staged_histories, "# Receiving histories. repeats lists the plies at which one position since the last reset recurs.\n"),
    "reads.tsv": (staged_reads, "# One stored score and one read of it for each row, and what the read must give.\n"),
    "sequences.tsv": (staged_sequences, "# One table for each sequence: a write, then three reads and no other write.\n"),
}
NOTE = ("# Derived for fisher-wrmg.1 on 2026-12-25 by derive.py on python-chess 1.11.2 (https://pypi.org/project/chess/1.11.2/),\n"
        "# never from fisher. README.md names the rule, the decisions and the sources.\n")


def text(name):
    make, about = FILES[name]
    head, rows = make()
    assert all(len(row) == len(head) and all(row) and "\t" not in "".join(row) for row in rows), name
    return NOTE + about + "\n".join("\t".join(row) for row in [head, *rows]) + "\n"


def claim(name, place, move, mate):
    """Print one verdict and exit with it. See the top of this file."""
    known = {n: (f, m) for n, f, m, _ in roots()}
    problem = None
    if name not in known:
        problem = f"root is one of {' '.join(known)}"
    elif not (place.isascii() and place.isdigit() and 1 <= int(place) <= 218):
        problem = "place is a number from 1 to 218"
    elif not (mate.lstrip("-").isascii() and mate.lstrip("-").isdigit() and mate.count("-") <= 1 and 1 <= abs(int(mate)) <= 127):
        problem = "mate is a number of moves from 1 to 127, with - for a loss"
    elif move not in {m.uci() for m in played(*known[name]).legal_moves}:
        problem = f"{move} is not legal there"
    if problem:
        print(f"cannot read the claim: {problem}", file=sys.stderr)
        sys.exit(2)
    verdict, reason = decide_claim(name, int(place), move, int(mate))
    print({True: "true", False: "false", None: "indeterminate"}[verdict], reason, sep="\t")
    sys.exit({True: 0, False: 4, None: 3}[verdict])


def main(arguments):
    if arguments[:1] == ["--write"]:
        for name in FILES:
            (HERE / name).write_text(text(name))
    elif arguments[:1] == ["--check"]:
        for name in FILES:
            assert (HERE / name).read_text() == text(name), f"{name} differs"
            print(f"{name}: same, {len(FILES[name][0]()[1])} rows")
        print(f"literal walk: {literal_agrees()} of the same distances")
        print(f"a5a3 b2a3, king and queen against king: {last_of_the_line()} more plies, so mate 8")
        for name, total, good in refutations():
            print(f"{name}: {total} moves, mate within 3 plies by: {' '.join(good) or 'none'}")
    elif arguments[:1] == ["--controls"]:
        failed = False
        for name, rows in rule_controls():
            failed |= not rows
            print(f"{'caught' if rows else 'MISSED'}\t{name}\t{len(rows)} reads, first {rows[0] if rows else '-'}")
        for name, faults in setup_controls():
            failed |= len(faults) == 0
            print(f"{'refused' if faults else 'MISSED'}\t{name}\t{'; '.join(faults)}")
        for name, verdict in solver_controls():
            failed |= verdict is not True
            print(f"{'changes' if verdict else 'MISSED'}\t{name}")
        sys.exit(failed)
    elif arguments[:1] == ["--claim"] and len(arguments) == 5:
        claim(*arguments[1:])
    else:
        print(__doc__, file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main(sys.argv[1:])

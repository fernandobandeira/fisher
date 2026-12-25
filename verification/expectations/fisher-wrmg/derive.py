"""Derive and check the staged files of fisher-wrmg.1. Nothing here reads fisher.

Written on 2026-12-25 on python-chess 1.11.2 by the author of the expected
values, who writes no verifier and no production code for fisher-wrmg (D192).

    python3 -I derive.py --write      # write the .tsv files beside this script
    python3 -I derive.py --check      # derive again and compare byte for byte
    python3 -I derive.py --controls   # break one rule at a time; every one must be caught
    python3 -I derive.py --claim ROOT PLACE MOVE MATE   # judge one reported mate
"""

import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import histories as cases  # noqa: E402

assert chess.__version__ == "1.11.2", chess.__version__

FEN = cases.WITNESS
BOUND = 9  # plies from the root to checkmate that root-mates.tsv decides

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


def uci(plies):
    return (plies + 1) // 2 if plies > 0 else -(-plies // 2)


def distances(fen, moves, solver=None):
    board = played(fen, moves)
    solver = solver or Remembering(board)
    return {move.uci(): solver.distance(board, move, BOUND) for move in board.legal_moves}


def judge(table, only, place, move, mate):
    """Whether `score mate <mate>` on the line at `place` that starts with
    `move` is proved. None when the shortest mate is beyond BOUND."""
    eligible = [m for m in table if not only or m in only.split()]
    if move not in eligible:
        return False, "not an eligible move"
    limit = 2 * mate - 1 if mate > 0 else 2 * -mate
    decisive = [move] if mate > 0 or place > 1 else eligible
    for candidate in decisive:
        found = table[candidate]
        if found is None and limit > BOUND:
            return None, f"beyond {BOUND} plies"
        if not isinstance(found, int) or (found > 0) != (mate > 0) or abs(found) > limit:
            text = "no mate within %d plies" % BOUND if found is None else found if found == "draw" else f"mate {uci(found)}"
            return False, f"{candidate}: {text}"
    return True, "proved"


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
]


def claims():
    head = ["root", "place", "root_move", "claim", "verdict", "reason", "claim_from"]
    rows, tables = [], {name: (distances(fen, moves), only) for name, fen, moves, only in roots()}
    for name, place, move, mate, expected, source in CLAIMS:
        for suffix in ("", "-mirror"):
            if name + suffix not in tables:
                continue
            table, only = tables[name + suffix]
            move_here = mirror_moves(move) if suffix else move
            verdict, reason = judge(table, only, place, move_here, mate)
            assert verdict is (expected == "true"), (name + suffix, place, move, mate, verdict, reason)
            rows.append([name + suffix, str(place), move_here, f"mate {mate}", expected, reason, "mirrored" if suffix else source])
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


def sessions():
    head = ["name", "root", "earlier_multipv", "multipv", "earlier_position", "earlier_go", "position", "go",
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
            rows.append([name + suffix, root + suffix, before, now, f"position fen {fen} moves {earlier}", earlier_go,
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


def decide(read, facts):
    """The rules as README.md states them, in one place."""
    ply, clock, repeated = facts
    reasons = []
    if read["kind"] == "probe":
        if clock != 0:
            reasons.append("clock")
        if read["read_probing"] != "on":
            reasons.append("probing")
        if read["stored_depth"] < read["read_depth"]:
            reasons.append("depth")
    else:
        stored = clock if read["stored_clock"] is None else read["stored_clock"]
        if read["stored_depth"] != read["read_depth"]:
            reasons.append("depth")
        if clock + read["read_depth"] >= 100:
            reasons.append("guard")
        if stored != clock and (max(stored, clock) + read["plies"] >= 100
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
    if read["window"] == "below":
        return score, score + 1   # a lower bound one short of beta
    if read["window"] == "above":
        return score - 1, score   # an upper bound one above alpha
    return (score - 1, score) if read["bound"] in ("exact-high", "lower") else (score, score + 1)


def facts_of(histories_rows):
    return {row[0]: (int(row[4]), int(row[5]), row[9] == "yes") for row in histories_rows}


def staged_reads(decider=decide):
    head = ["id", "group", "history", "kind", "stored_score", "bound", "stored_depth", "stored_clock", "stored_plies",
            "stored_probing", "stored_move", "read_depth", "read_probing", "within_probe_limit", "alpha", "beta",
            "refused_by", "score", "move"]
    rows, facts = [], facts_of(staged_histories()[1])
    moves = {row["name"]: min(m.uci() for m in positions(row)[-1].legal_moves) for row in cases.HISTORIES}
    for number, read in enumerate(cases.READS, 1):
        ply, clock, _ = facts[read["history"]]
        reasons, score, alpha, beta = decider(read, facts[read["history"]])
        expected = read["expect"]
        if decider is decide:
            assert ("used" if not reasons else expected if expected in reasons else reasons[0]) == expected, (number, read, reasons)
        move = moves[read["history"]] if read["kind"] == "ordinary" else "-"
        stored = clock if read["stored_clock"] is None else read["stored_clock"]
        rows.append([f"r{number:03}", read["group"], read["history"], read["kind"], str(read["value"]), read["bound"].split("-")[0],
                     str(read["stored_depth"]), str(stored), str(read["plies"]), read["stored_probing"], move,
                     str(read["read_depth"]), read["read_probing"], read["within_limit"], str(alpha), str(beta),
                     "+".join(reasons) or "-", "-" if reasons else str(score), move])
    return head, rows


# ------------------------------------------------------------------ controls


def rule_controls():
    """Wrong forms of the owner's rule. Each must change the outcome of a read."""
    boards = {row["name"]: positions(row) for row in cases.HISTORIES}
    rootply = {row["name"]: len(row["game"].split()) for row in cases.HISTORIES}

    def duplicate(keys):
        return len(set(keys)) < len(keys)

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
        "castling rights ignored": lambda n: duplicate(keys(n, placement(0, 1, 3))),
        "side to move ignored": lambda n: duplicate(keys(n, placement(0, 2, 3))),
        "en passant ignored": lambda n: duplicate(keys(n, placement(0, 1, 2))),
        "the current position counted twice": lambda n: duplicate(keys(n) + keys(n, start=len(boards[n]) - 1)),
        "the root counted twice": lambda n: since(n) <= rootply[n] or duplicate(keys(n)),
    }
    base = [row[16:] for row in staged_reads()[1]]

    def caught(decider):
        return [r[0] for r, good in zip(staged_reads(decider)[1], base) if r[16:] != good]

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
    return results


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


def literal_agrees():
    """The walk with the whole move stack gives the same distances, to 5 plies
    for a win and 6 for a loss, and to 7 for the two disputed moves and the two
    where Stockfish found only a longer mate. It is run with the third
    occurrence alone and with D121's second occurrence too."""
    deeper = {("white", "d3d2"), ("third", "d1e2"), ("after-defence", "d2f4"), ("after-defence-short", "d2g5")}
    count = 0
    for name, moves, _ in ROOTS:
        board = played(FEN, moves)
        quick = distances(FEN, moves)
        for second in (False, True):
            for move in list(board.legal_moves):
                limit = 7 if (name, move.uci()) in deeper else 6 if name == "black" else 5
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
}
NOTE = "# Derived for fisher-wrmg.1 on 2026-12-25 by derive.py on python-chess 1.11.2, never from fisher. See README.md.\n"


def text(name):
    make, about = FILES[name]
    head, rows = make()
    assert all(len(row) == len(head) and all(row) and "\t" not in "".join(row) for row in rows), name
    return NOTE + about + "\n".join("\t".join(row) for row in [head, *rows]) + "\n"


def main(arguments):
    if arguments[:1] == ["--write"]:
        for name in FILES:
            (HERE / name).write_text(text(name))
    elif arguments[:1] == ["--check"]:
        for name in FILES:
            assert (HERE / name).read_text() == text(name), f"{name} differs"
            print(f"{name}: same, {len(FILES[name][0]()[1])} rows")
        print(f"literal walk: {literal_agrees()} of the same distances")
        for name, total, good in refutations():
            print(f"{name}: {total} moves, mate within 3 plies by: {' '.join(good) or 'none'}")
    elif arguments[:1] == ["--controls"]:
        failed = False
        for name, rows in rule_controls():
            failed |= not rows
            print(f"{'caught' if rows else 'MISSED'}\t{name}\t{len(rows)} reads, first {rows[0] if rows else '-'}")
        for name, verdict in solver_controls():
            failed |= verdict is not True
            print(f"{'changes' if verdict else 'MISSED'}\t{name}")
        sys.exit(failed)
    elif arguments[:1] == ["--claim"] and len(arguments) == 5:
        name, place, move, mate = arguments[1:]
        fen, moves, only = next((f, m, o) for n, f, m, o in roots() if n == name)
        global BOUND
        BOUND = max(BOUND, 2 * abs(int(mate)))
        print(*judge(distances(fen, moves), only, int(place), move, int(mate)))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])

"""The selective search with late move reduction, written again in Python.

Written for fisher-d4k.3.1 on 2026-12-26 on python-chess 1.11.2, by an author
who writes no verifier, test or production code in iteration 19 (D192). No
value in it came from fisher's output. With the reduction off it was compared
with the node counts fisher keeps, once it was written: README.md, Sources.

What it is written from:

- the reduction: the 2026-12-25 specification on fisher-d4k.3 and comment
  6834548d there;
- null moves: D201 and D202; remembered scores: D117, D200 and D204; draws:
  D119 and D121; probing: D128 and D137; past the horizon: D141, D142, D151 and
  D198; the windows of principal variation search: D181; move order: the
  glossary (Capture, Quiet move, Killer move, History, Static exchange
  evaluation) and ../legal-move-order/;
- crates/search/src at caa096f4cfca4181bc4ec0f78470e12a92f50ecf, read for what
  a return says about where its score came from, for what an entry of the
  transposition table keeps, and for which ties are asked again. That source
  has no late move reduction. README.md says what that reading can and cannot
  hide.

A score is the side to move's. A mate is CHECKMATE less the plies from the
root, as the search holds it. Where a return's score came from is its origin:

    evaluation, terminal, draw, second, tablebase, unresolved

`unresolved` is a score the transposition table gave, a null move's cutoff, or
nothing known. Only `tablebase` is a known tablebase origin.
"""

from collections import namedtuple
from pathlib import Path
import sys

import chess
import chess.polyglot
import chess.syzygy

HERE = Path(__file__).resolve().parent
for folder in ("aspiration-windows", "piece-square-tables", "static-exchange-evaluation"):
    sys.path.insert(0, str(HERE.parent / folder))
import exchange  # noqa: E402
import legal_order  # noqa: E402
import pesto  # noqa: E402

CHECKMATE = 100_000
TABLEBASE_WIN = 20_000
SPAN = 255  # Both bands reach this far below their greatest magnitude.
ORDINARY = 12_751
FIFTY = 100
INFINITE = 2**31 - 1

EVALUATION, TERMINAL, DRAW, SECOND, TABLEBASE, UNRESOLVED = (
    "evaluation", "terminal", "draw", "second", "tablebase", "unresolved")
UPPER, LOWER, EXACT = "upper", "lower", "exact"

Value = namedtuple("Value", "score length origin")
Entry = namedtuple("Entry", "move depth stored")
Stored = namedtuple("Stored", "score bound probe probing clock length")


class Refused(Exception):
    """The caller refused a play: a limit or an interrupt."""


class BrokenTable(Exception):
    """A probe could not read its table."""


def in_mate_band(score):
    return CHECKMATE - SPAN <= abs(score) <= CHECKMATE


def in_tablebase_band(score):
    return TABLEBASE_WIN - SPAN <= abs(score) <= TABLEBASE_WIN


def _tables():
    """What each piece adds on each square, opening and endgame, White less Black."""
    table = {}
    for color in chess.COLORS:
        for kind in chess.PIECE_TYPES:
            for square in chess.SQUARES:
                index = pesto.entry_index(square, color)
                table[color, kind, square] = tuple(
                    pesto.VALUES[phase, kind] + pesto.PIECE_SQUARE[phase, kind][index]
                    for phase in ("opening", "endgame"))
    return table


SQUARE_VALUES = _tables()


def evaluate(board):
    """PeSTO's evaluation, compared by selftest.py with ../piece-square-tables/."""
    opening = endgame = phase = 0
    for square in chess.scan_forward(board.occupied):
        kind, color = board.piece_type_at(square), board.color_at(square)
        first, last = SQUARE_VALUES[color, kind, square]
        sign = 1 if color == board.turn else -1
        opening += sign * first
        endgame += sign * last
        phase += pesto.WEIGHTS[kind]
    phase = min(phase, pesto.MAXIMUM)
    return pesto.truncate(opening * phase + endgame * (pesto.MAXIMUM - phase), pesto.MAXIMUM)


def key(board):
    """What the position hash covers: no halfmove clock, no fullmove number."""
    return board._transposition_key()


# Move order. The groups, best first.
TABLE, PREVIOUS, WINNING, EQUAL, QUEENING, KILLER, OLDER_KILLER, HISTORY, QUIET, LOSING = range(10)
QUIETS = (KILLER, OLDER_KILLER, HISTORY, QUIET)
ORDER_VALUE = {chess.PAWN: 1, chess.KNIGHT: 2, chess.BISHOP: 2, chess.ROOK: 3, chess.QUEEN: 4, chess.KING: 5}


def group(board, move):
    """The group a capture or a promotion to a queen is in, and its place
    there: the piece taken, greatest first, then the piece taking, least
    first. A quiet move is in QUIET."""
    if board.is_capture(move):
        taken = chess.PAWN if board.is_en_passant(move) else board.piece_type_at(move.to_square)
        worth = exchange.value(board, move)
        place = (-ORDER_VALUE[taken], ORDER_VALUE[board.piece_type_at(move.from_square)])
        return (WINNING if worth > 0 else EQUAL if worth == 0 else LOSING), place
    return (QUEENING if move.promotion == chess.QUEEN else QUIET), (0, 0)


Ordered = namedtuple("Ordered", "index move group place previous")
_known = {}


def legal(board):
    """(move, group, place) for every legal move, in legal order. Worked out
    once for a position, because nothing remembered changes it."""
    now = key(board)
    if now not in _known:
        _known[now] = [(move, *group(board, move)) for move in legal_order.order(board)]
    return _known[now]


def ordered(board, table_move, previous, killers, history):
    """Every legal move in search order. `index` is its place in legal order,
    `previous` whether it is the previous variation's move."""
    follows = previous[0] if previous else None
    found = []
    for index, (move, where, place) in enumerate(legal(board)):
        if move == table_move:
            where, place = TABLE, (0, 0)
        elif move == follows:
            where, place = PREVIOUS, (0, 0)
        elif where == QUIET:
            if killers and move == killers[0]:
                where = KILLER
            elif len(killers) > 1 and move == killers[1]:
                where = OLDER_KILLER
            else:
                worth = history.get((board.turn, move.from_square, move.to_square))
                if worth is not None:
                    where, place = HISTORY, (-worth, 0)
        found.append(((where, place, index), Ordered(index, move, where, place, move == follows)))
    return [entry for _, entry in sorted(found, key=lambda pair: pair[0])]


_hashes = {}


def position_hash(board):
    """The position hash of D86: the published Polyglot numbers, with the file
    of an en passant capture only when one is legal. selftest.py compares it
    with ../position-hash/."""
    now = key(board)
    if now not in _hashes:
        numbers = chess.polyglot.POLYGLOT_RANDOM_ARRAY
        value = 0
        for square in chess.scan_forward(board.occupied):
            color, kind = board.color_at(square), board.piece_type_at(square)
            value ^= numbers[64 * ((kind - 1) * 2 + color) + square]
        rights = board.clean_castling_rights()
        for number, corner in enumerate((chess.BB_H1, chess.BB_A1, chess.BB_H8, chess.BB_A8)):
            if rights & corner:
                value ^= numbers[768 + number]
        if board.has_legal_en_passant():
            value ^= numbers[772 + chess.square_file(board.ep_square)]
        if board.turn:
            value ^= numbers[780]
        _hashes[now] = value
    return _hashes[now]


class Table:
    """The transposition table: four slots to a cluster, chosen by the position
    hash. With no size, every position keeps its own entry."""

    SLOTS = 4

    def __init__(self, entries=None, kept=None):
        self.entries, self.now = entries, 0
        self.slots = {place: list(slots) for place, slots in (kept or {}).items()}

    def copy(self):
        table = Table(self.entries, self.slots)
        table.now = self.now
        return table

    def next_go(self):
        self.now += 1

    def _cluster(self, board):
        if self.entries is None:
            return self.slots.setdefault(key(board), [None])
        place = position_hash(board) % (self.entries // self.SLOTS)
        return self.slots.setdefault(place, [None] * self.SLOTS)

    def get(self, board):
        if self.entries == 0:
            return None
        now = key(board)
        return next((slot[1] for slot in self._cluster(board) if slot and slot[0] == now), None)

    def put(self, board, entry):
        """The position's own slot, then an empty one, then the one worth
        least: the shallowest, each go since it was written taking eight off."""
        if self.entries == 0:
            return
        now, cluster = key(board), self._cluster(board)

        def worth(slot):
            if slot is None:
                return 1, 0
            if slot[0] == now:
                return 0, 0
            return 2, slot[1].depth - 8 * ((self.now - slot[2]) % 32)

        place = min(range(len(cluster)), key=lambda index: worth(cluster[index]))
        cluster[place] = (now, entry, self.now)


class Memory:
    """What outlasts one question: the table, killer moves and history."""

    def __init__(self, table=None, killers=None, history=None):
        self.table = table.copy() if table else Table()
        self.killers = {ply: list(moves) for ply, moves in (killers or {}).items()}
        self.history = dict(history or {})

    def copy(self):
        return Memory(self.table, self.killers, self.history)


def stored_distance(score, plies):
    """A mate or a table win, moved by `plies` between root and position."""
    if in_mate_band(score) or CHECKMATE < abs(score) or in_tablebase_band(score):
        return score + plies if score > 0 else score - plies
    return score


class Search:
    """One search with its memory. `faults` names deliberate faults, each one
    departure from the approved rule, and is empty for that rule. README.md
    lists them."""

    def __init__(self, memory=None, selective=True, tables=None, probe_limit=7, probe_depth=1,
                 fifty=True, reduce=True, faults=(), allowance=None, killer_plies=255):
        self.memory = memory or Memory()
        self.selective, self.reduce = selective, reduce
        self.tables, self.fifty = tables, fifty
        largest = tables.largest if tables else 0
        self.probe_limit = min(probe_limit, largest)
        self.probe_depth = 0 if probe_limit > largest else probe_depth
        self.faults = frozenset(faults)
        self.allowance = allowance
        self.nodes = self.hits = self.deepest = 0
        self.path = []  # keys: earlier positions, the root and the path
        self.below_null = False
        self.null_root = 1  # Positions on the path when the null move's search began.
        self.unread = False  # A fault: the next position is not looked up.
        self.killer_plies = killer_plies
        self.watch = None  # called with every event

    # Events ----------------------------------------------------------------
    def tell(self, kind, **facts):
        if self.watch:
            self.watch(kind, facts)

    # Draws -----------------------------------------------------------------
    def draw(self, board, ply):
        """D119 and D121, before anything else at a position below the root."""
        now, distance, seen = key(board), 0, []
        for earlier in reversed(self.path[max(0, len(self.path) - board.halfmove_clock):]):
            distance += 1
            if earlier == now:
                seen.append(distance)
        if len(seen) >= 2:
            return DRAW
        if board.halfmove_clock >= FIFTY and not board.is_checkmate():
            return DRAW
        if board.is_insufficient_material():
            return DRAW
        if seen and seen[0] < ply:
            return SECOND
        return None

    def repeated(self, board):
        """D204: a position occurred twice since the last pawn move or capture.
        The position in hand is on the path."""
        since = self.path[max(0, len(self.path) - board.halfmove_clock - 1):]
        return len(set(since)) < len(since)

    # Tables ----------------------------------------------------------------
    def probes(self):
        return self.probe_limit != 0

    def within(self, board):
        return self.probe_limit != 0 and chess.popcount(board.occupied) <= self.probe_limit

    def probe(self, board, ply, remaining):
        """(score, bound) from the WDL table, or None."""
        if self.below_null or not self.within(board) or board.halfmove_clock:
            return None
        if chess.popcount(board.occupied) == self.probe_limit and remaining < self.probe_depth:
            return None
        result = self.tables.wdl(board)
        if result is None:
            return None
        self.hits += 1
        win = TABLEBASE_WIN - ply
        if result == 2 or (result == 1 and not self.fifty):
            return win, LOWER
        if result == -2 or (result == -1 and not self.fifty):
            return -win, UPPER
        return result, EXACT

    # The transposition table -----------------------------------------------
    def read(self, board, ply, remaining, alpha, beta):
        entry = self.memory.table.get(board)
        if entry is None:
            return None, None
        if self.below_null or entry.stored is None:
            return entry.move, None
        stored, clock = entry.stored, board.halfmove_clock
        if stored.probe:
            usable = self.probes() and clock == 0 and entry.depth >= remaining
        else:
            same = stored.clock == clock
            room = max(stored.clock, clock) + stored.length < FIFTY
            unmixed = (stored.clock and clock) or not self.within(board)
            usable = (stored.probing == self.probes() and entry.depth == remaining and clock + remaining < FIFTY
                      and (same or (room and unmixed)))
        if not usable:
            return entry.move, None
        score = stored_distance(stored.score, -ply)
        ends = {UPPER: score <= alpha, LOWER: score >= beta, EXACT: score <= alpha or score >= beta}[stored.bound]
        if not ends or (not stored.probe and in_mate_band(stored.score) and self.repeated(board)):
            return entry.move, None
        return entry.move, Value(score, stored.length, UNRESOLVED)

    def write(self, board, ply, remaining, move, value, alpha, beta):
        if self.below_null:
            return
        clock, old = board.halfmove_clock, self.memory.table.get(board)
        move = move or (old.move if old else None)
        if clock + remaining >= FIFTY:
            if old and old.stored:
                self.memory.table.put(board, Entry(move, old.depth, old.stored))
            else:
                self.memory.table.put(board, Entry(move, remaining, None))
            return
        bound = UPPER if value.score <= alpha else LOWER if value.score >= beta else EXACT
        stored = Stored(stored_distance(value.score, ply), bound, False, self.probes(), clock, value.length)
        entry = Entry(move, remaining, stored)
        self.memory.table.put(board, entry)
        self.tell("write", board=board, ply=ply, remaining=remaining, entry=entry)

    def write_probe(self, board, ply, remaining, score, bound):
        old = self.memory.table.get(board)
        stored = Stored(stored_distance(score, ply), bound, True, None, 0, 0)
        self.memory.table.put(board, Entry(old.move if old else None, remaining + 6, stored))

    def credit(self, board, ply, move, where, remaining):
        """A quiet cutoff is remembered by killer moves and history."""
        if self.below_null or where not in QUIETS or ply >= self.killer_plies:
            return
        killers = self.memory.killers.setdefault(ply, [])
        if not killers or killers[0] != move:
            killers[:] = [move] + killers[:1]
        bonus = min(190 * remaining - 108, 1596)
        slot = (board.turn, move.from_square, move.to_square)
        worth = self.memory.history.get(slot)
        if worth is None:
            self.memory.history[slot] = bonus
        else:
            self.memory.history[slot] = worth + bonus - worth * bonus // 7183
        self.tell("credit", board=board, ply=ply, move=move, remaining=remaining)

    # Plays -----------------------------------------------------------------
    def play(self, board, move, ply, ask):
        """One legal play: admitted and charged once, drawn or not once, one
        path for every search `ask` makes of the reply. `ply` is the ply after
        the move."""
        if self.allowance is not None and self.nodes >= self.allowance:
            raise Refused(board.fen())
        self.nodes += 1
        self.deepest = max(self.deepest, ply)
        self.tell("play", board=board, move=move, ply=ply, nodes=self.nodes)
        board.push(move)
        try:
            drawn = self.draw(board, ply)
            self.tell("reached", board=board, ply=ply, drawn=drawn)
            if drawn:
                value = Value(0, 0, drawn)
            else:
                self.path.append(key(board))
                try:
                    value = ask()
                finally:
                    self.path.pop()
            length = 0 if board.halfmove_clock == 0 else value.length + 1
            return value._replace(length=length)
        finally:
            board.pop()

    # The reduction ----------------------------------------------------------
    def position_refuses(self, board, ply, remaining, alpha, beta):
        """The conditions on the position that keep every move of it from a
        shorter search."""
        kinds = board.occupied_co[board.turn] & ~(board.kings | board.pawns)
        found = [
            ("exact-search", not self.selective),
            ("root", ply == 0),
            ("below-a-null-move", self.below_null and not self.guard_ends()),
            ("in-check", board.is_check()),
            ("seven-or-fewer", chess.popcount(board.occupied) <= self.edge("pieces", 7)),
            ("king-and-pawns", not kinds),
            ("remaining-depth", remaining < self.edge("remaining", 3)),
            ("window", beta - alpha > self.edge("window", 1)),
            ("beta", abs(beta) > self.edge("beta", ORDINARY)),
            ("evaluation", "only-below-beta" in self.faults and evaluate(board) >= beta),
        ]
        return [name for name, refuses in found if refuses and "no-" + name not in self.faults]

    def guard_ends(self):
        """Two faults: the guard holds right after the null move alone, or only
        once a reply was played."""
        replied = len(self.path) > self.null_root
        return ("null-guard-ends-after-a-reply" if replied else "null-guard-starts-after-a-reply") in self.faults

    def edge(self, name, value):
        """A boundary, moved by one where a fault says so."""
        return value + (f"{name}-more" in self.faults) - (f"{name}-less" in self.faults)

    def move_refuses(self, board, place, entry):
        """The conditions on one move. `place` counts from 1 over every legal
        move in search order."""
        found = [
            ("place", place < self.edge("place", 4)),
            ("table-move", entry.group == TABLE),
            ("previous-variation", entry.previous),
            ("killer-move", entry.group in (KILLER, OLDER_KILLER)),
            ("capture", board.is_capture(entry.move)),
            ("promotion", bool(entry.move.promotion)),
            ("gives-check", self.checks(board, entry.move)),
        ]
        return [name for name, refuses in found if refuses and "no-" + name not in self.faults]

    def checks(self, board, move):
        """Whether a move leaves the other king in check, by any piece. One fault
        looks at the moved piece alone: a discovered check and the rook of a
        castling are missed."""
        if "only-direct-checks" not in self.faults:
            return board.gives_check(move)
        after = board.copy(stack=False)
        after.push(move)
        return after.king(after.turn) in after.attacks(move.to_square)

    def retries(self, score, origin, beta):
        """Why the reply is searched again, by the mover's score. Empty for a
        dismissal."""
        found = []
        if "the-reply-s-sign" in self.faults:
            score = -score
        if score >= beta + ("only-above-beta" in self.faults):
            found.append("at-least-beta")
        judged = min(score, 0) if "no-winning-bands" in self.faults else score
        if in_mate_band(judged):
            found.append("mate-band")
        if in_tablebase_band(judged):
            found.append("tablebase-band")
        if origin == TABLEBASE and (score or "no-tablebase-origin-at-zero" not in self.faults):
            found.append("tablebase-origin")
        if "always-retry" in self.faults:
            found.append("always")
        if "retry-after-a-stalemate" in self.faults and origin == TERMINAL and score == 0:
            found.append("stalemate")
        return [why for why in found if "no-" + why not in self.faults and "never-retry" not in self.faults]

    # The search -------------------------------------------------------------
    def position(self, board, ply, remaining, alpha, beta, previous=()):
        """The value and the variation of a position the draws did not end."""
        if remaining == 0:
            return self.horizon(board, ply, alpha, beta)
        table_move, known = (None, None) if self.unread else self.read(board, ply, remaining, alpha, beta)
        if self.unread:
            self.unread = False
        else:
            self.tell("lookup", board=board, ply=ply, remaining=remaining, move=table_move, value=known)
        if known:
            self.tell("table", board=board, ply=ply, remaining=remaining, value=known)
            return known, []
        if not any(board.legal_moves):
            return Value(ply - CHECKMATE if board.is_check() else 0, 0, TERMINAL), []
        probed = self.probe(board, ply, remaining)
        if probed:
            score, bound = probed
            if bound == EXACT or (score >= beta if bound == LOWER else score <= alpha):
                self.write_probe(board, ply, remaining, score, bound)
                self.tell("probe", board=board, ply=ply, remaining=remaining, score=score)
                return Value(score, 0, TABLEBASE), []
        cut, null_length = self.null_move(board, ply, remaining, alpha, beta)
        if cut:
            return cut, []
        lower = probed[0] if probed and probed[1] == LOWER else None
        upper = probed[0] if probed and probed[1] == UPPER else None
        window = (alpha, beta)
        alpha = alpha if lower is None else max(alpha, lower)
        best, origin = (-INFINITE, UNRESOLVED) if lower is None else (lower, TABLEBASE)
        variation, improved, length = [], None, 0
        best_quiet = best_table = None
        killers = [] if self.below_null else self.memory.killers.get(ply, []) if ply < self.killer_plies else []
        moves = ordered(board, table_move, previous, killers, self.memory.history)
        self.tell("order", board=board, ply=ply, remaining=remaining, window=window, moves=moves,
                  below_null=self.below_null)
        whole = self.position_refuses(board, ply, remaining, *window)
        for tried, entry in enumerate(moves):
            quiet = entry.group in QUIETS
            place = (QUIET, (0, 0)) if quiet else (entry.group, entry.place)
            wins_tie = best > alpha and (
                (best_table is not None and (place, entry.index) < best_table)
                or (quiet and best_quiet is not None and entry.index < best_quiet))
            floor = max(alpha, best) - wins_tie
            narrow = ply + remaining >= 3 and tried > 0 and beta - floor >= 2
            count = tried + 1
            if "counts-legal-order" in self.faults:
                count = entry.index + 1
            if "counts-quiet-moves" in self.faults:
                count = sum(turn.group in (HISTORY, QUIET) for turn in moves[:tried + 1])
            refused = whole if whole and not self.watch else whole + self.move_refuses(board, count, entry)
            reduced = self.reduce and not refused
            value, replies = self.move(board, entry, ply + 1, remaining - 1, floor, beta, narrow, reduced,
                                       previous[1:] if entry.previous else (), refused, tried + 1)
            score = -value.score
            length = max(length, value.length)
            if score >= beta:
                where = group(board, entry.move)[0] if entry.group == TABLE else entry.group
                self.credit(board, ply, entry.move, where, remaining)
                best, origin, improved = score, value.origin, entry.move
                break
            if score > best or (score == best and wins_tie):
                best, origin = score, value.origin
                improved = entry.move if score > alpha else None
                best_quiet = entry.index if entry.group in (KILLER, OLDER_KILLER, HISTORY) else None
                if entry.group == TABLE:
                    where, inner = (PREVIOUS, (0, 0)) if entry.previous else group(board, entry.move)
                    best_table = ((where, inner), entry.index)
                else:
                    best_table = None
                variation = [entry.move] + replies
        if upper is not None and best >= upper:
            best, origin, variation = upper, TABLEBASE, []
        null_length = 0 if "null-length-forgotten" in self.faults else null_length
        null_length += "null-length-adds-one" in self.faults and null_length > 0
        value = Value(best, max(length, null_length), origin)
        self.write(board, ply, remaining, improved, value, alpha, beta)
        return value, variation

    def move(self, board, entry, ply, remaining, floor, beta, narrow, reduced, previous, refused, place=0):
        """The reply to one move, by the searches the rules ask for. `remaining`
        is the reply's full remaining depth, R - 1, and `place` the move's own."""
        replies = []

        def ask(low, high, left, attempt):
            nonlocal replies
            before, path = self.nodes, self.path
            if f"path-twice-for-the-{attempt}-attempt" in self.faults:
                self.path = path + path[-1:]
            if f"path-without-the-reply-for-the-{attempt}-attempt" in self.faults:
                self.path = path[:-1]
            facts = dict(board=board, move=entry.move, ply=ply, remaining=left, window=(low, high), attempt=attempt,
                         below_null=self.below_null, path=tuple(self.path))
            self.unread = f"no-lookup-for-the-{attempt}-attempt" in self.faults
            self.tell("ask", **facts)
            value, replies = self.position(board, ply, left, low, high, previous)
            self.path = path
            self.tell("answer", value=value, nodes=self.nodes - before, **facts)
            return value

        def searches():
            nonlocal replies
            if reduced:
                first = ask(-beta, -floor, max(0, remaining - 1 - ("two-shorter" in self.faults)), "shorter")
                found = replies
                why = self.retries(-first.score, first.origin, beta)
                self.tell("verdict", board=board, move=entry.move, ply=ply, score=-first.score, origin=first.origin,
                          beta=beta, why=why)
                if not why or "cut-off-by-the-shorter" in self.faults and -first.score >= beta:
                    return first
                if "charge-each-attempt" in self.faults:
                    self.nodes += 1
                second = ask(-beta, -floor, remaining - ("retry-no-deeper" in self.faults), "full")
                length = max(first.length, second.length)
                for fault, kept in (("shorter-length-only", first.length), ("full-length-only", second.length),
                                    ("lengths-added", first.length + second.length)):
                    length = kept if fault in self.faults else length
                if "shorter-variation" in self.faults:
                    replies = found
                if "shorter-origin" in self.faults:
                    second = second._replace(origin=first.origin)
                if "shorter-score" in self.faults:
                    second = second._replace(score=first.score)
                return second._replace(length=length)
            if narrow:
                first = ask(-floor - 1, -floor, remaining, "narrow")
                if first.score <= -beta or first.score >= -floor:
                    return first
                second = ask(-beta, -floor, remaining, "wide")
                return second._replace(length=max(first.length, second.length))
            return ask(-beta, -floor, remaining, "only")

        self.tell("move", board=board, move=entry.move, ply=ply, reduced=reduced, refused=refused, group=entry.group,
                  below_null=self.below_null, window=(-beta, -floor), place=place, remaining=remaining)
        value = self.play(board, entry.move, ply, searches)
        return value, replies

    def null_move(self, board, ply, remaining, alpha, beta):
        """(the cutoff's value or None, the length it adds)."""
        kinds = board.occupied_co[board.turn] & ~(board.kings | board.pawns)
        if (not self.selective or self.below_null or ply == 0 or remaining < 3 or abs(beta) > ORDINARY
                or beta - alpha != 1 or evaluate(board) < beta or chess.popcount(board.occupied) <= 7
                or not kinds or board.is_check()):
            return None, 0
        after = board.copy(stack=False)
        after.turn, after.ep_square = not after.turn, None
        path, self.path, self.below_null = self.path, [key(after)], True
        self.null_root = 1
        try:
            value, _ = self.position(after, ply, remaining - 3, -beta, -alpha)
        finally:
            self.path, self.below_null = path, False
        score = -value.score
        self.tell("null", board=board, ply=ply, remaining=remaining, score=score, beta=beta, length=value.length)
        if score >= beta and abs(score) <= ORDINARY and value.origin != TABLEBASE:
            return Value(beta, value.length, UNRESOLVED), 0
        return None, value.length

    def horizon(self, board, ply, alpha, beta):
        """D141, D142, D151 and D198, at and past the horizon."""
        moves = legal(board)
        check = board.is_check()
        if not moves:
            return Value(ply - CHECKMATE if check else 0, 0, TERMINAL), []
        best, origin, variation, length = -INFINITE if check else evaluate(board), EVALUATION, [], 0
        if best >= beta:
            return Value(best, 0, origin), []
        # Captures go by the pieces alone here, with no exchange value in the order.
        turns = {WINNING: 0, EQUAL: 0, LOSING: 0, QUEENING: 1, QUIET: 2}
        found = [((turns[where], place, index), move) for index, (move, where, place) in enumerate(moves)
                 if check or where not in (LOSING, QUIET)]
        for _, move in sorted(found, key=lambda pair: pair[0]):
            replies = []

            def ask():
                nonlocal replies
                value, replies = self.horizon(board, ply + 1, -beta, -max(alpha, best))
                return value

            value = self.play(board, move, ply + 1, ask)
            score = -value.score
            length = max(length, value.length)
            if score >= beta:
                return Value(score, length, value.origin), []
            if score > best:
                best, origin, variation = score, value.origin, [move] + replies
        return Value(best, length, origin), variation


class Tables:
    """The WDL tables of some directories, by python-chess's reader. Where two
    directories hold the same table it takes the later one. A position whose own
    table is not there gives nothing, whatever a capture would lead to (D139).
    A table that cannot be read raises BrokenTable, and only when a probe opens
    it: a capture that wins answers without it."""

    def __init__(self, *directories):
        self.reader = chess.syzygy.open_tablebase(str(directories[0]), load_dtz=False)
        for directory in directories[1:]:
            self.reader.add_directory(str(directory), load_dtz=False)
        self.largest = max(sum(name.count(letter) for letter in "KQRBNP") for name in self.reader.wdl)

    def wdl(self, board):
        if chess.syzygy.calc_key(board) not in self.reader.wdl:
            return None
        try:
            return self.reader.probe_wdl(board)
        except KeyError:
            return None
        except OSError as unreadable:
            raise BrokenTable(str(unreadable).split(":")[0]) from unreadable


def game(start, moves=()):
    """The board after a game, with the keys of every position before it."""
    board = chess.Board(start)
    earlier = []
    for text in moves:
        move = chess.Move.from_uci(text)
        if move not in board.legal_moves:
            raise ValueError(f"{text} is not legal in {board.fen()}")
        earlier.append(key(board))
        board.push(move)
    return board, earlier


def direct(search, board, ply, remaining, alpha, beta, earlier=(), previous=()):
    """One question put to a position itself, as a search would reach it there:
    its earlier positions and itself are on the path."""
    search.path = list(earlier) + [key(board)]
    search.null_root = len(search.path)
    return search.position(board, ply, remaining, alpha, beta, tuple(previous))


# The root --------------------------------------------------------------------
Line = namedtuple("Line", "score origin index moves")
Depth = namedtuple("Depth", "depth lines nodes deepest attempts")


def reported(score):
    """A score as an info line gives it: `mate N` or `cp N`."""
    if CHECKMATE - abs(score) <= SPAN:
        plies = CHECKMATE - abs(score)
        return f"mate {(plies + 1) // 2}" if score > 0 else f"mate {-(plies // 2)}"
    return f"cp {score}"


class Go:
    """One `go`: finished depths of one root, one after the other, with the
    table, killer moves, history and first variation kept between them. No root
    here is ranked by tables, so a root the tables cover is refused."""

    def __init__(self, board, earlier=(), table=None, selective=True, requested=1, eligible=(), **settings):
        self.board, self.earlier = board, list(earlier)
        self.memory = Memory()
        self.memory.table = table if table is not None else Table()
        self.memory.table.next_go()
        self.requested, self.settings = requested, dict(settings, selective=selective)
        self.previous, self.last = [], None  # last: (depth, score, origin)
        self.nodes, self.watch = 0, None
        self.moves = [entry for entry in legal(board)]
        self.restricted = False
        if eligible:
            kept = [entry for entry in self.moves if entry[0].uci() in eligible]
            if kept and len(kept) < len(self.moves):
                self.moves, self.restricted = kept, True

    def depth(self, depth):
        settings = dict(self.settings)
        if settings.get("allowance") is not None:
            settings["allowance"] -= self.nodes
        search = Search(self.memory, killer_plies=depth, **settings)
        if search.within(self.board):
            raise ValueError("the tables rank this root")
        search.watch = self.watch
        search.path = self.earlier + [key(self.board)]
        self.search = search
        for ply in [ply for ply in self.memory.killers if ply >= depth]:
            del self.memory.killers[ply]
        window = self.start(depth)
        length, attempts = 0, []
        try:
            while True:
                low, high = (-INFINITE, INFINITE) if window is None else (window[0] - window[1], window[0] + window[1])
                attempts.append((low, high))
                score, lines, plies = self.attempt(search, depth, low, high)
                length = max(length, plies)
                if window is None or low < score < high:
                    break
                window = (window[0], 128) if window[1] == 32 else None
        finally:
            self.nodes += search.nodes
        if not self.restricted:
            search.write(self.board, 0, depth, lines[0].moves[0], Value(lines[0].score, length, None),
                         -INFINITE, INFINITE)
        self.last = depth, lines[0].score, lines[0].origin
        self.previous = lines[0].moves
        return Depth(depth, lines, search.nodes, search.deepest, attempts)

    def start(self, depth):
        """The centre and half width of an aspiration window, or None."""
        if depth < 5 or self.requested > 1 or not self.previous or not self.last or self.last[0] + 1 != depth:
            return None
        _, score, origin = self.last
        if CHECKMATE - abs(score) <= SPAN or origin not in (EVALUATION, DRAW):
            return None
        return score, 32

    def attempt(self, search, depth, low, high):
        count, board = min(self.requested, len(self.moves)), self.board
        order = {move: index for index, (move, _, _) in enumerate(self.moves)}
        first = order.get(self.previous[0]) if self.previous else None
        entry = search.memory.table.get(board) if first is None else None
        moves = [turn for turn in ordered(board, entry.move if entry else None, self.previous, [], search.memory.history)
                 if turn.move in order]
        ranked, best, length = [], -INFINITE, 0
        search.tell("order", board=board, ply=0, remaining=depth, window=(low, high), moves=moves, below_null=False)
        for turn in moves:
            index = order[turn.move]
            alpha = low
            if len(ranked) == count:
                last = ranked[-1]
                alpha = max(low, last.score - (first != last.index and index < last.index))
            value, replies = search.move(board, turn, 1, depth - 1, alpha, high, False, False,
                                         self.previous[1:] if turn.previous else (), ["root"])
            score, length = -value.score, max(length, value.length)
            if score >= high:
                return score, ranked, length
            best = max(best, score)
            if score <= alpha:
                continue
            if ranked and score > ranked[0].score:
                first = None
            ranked.append(Line(score, value.origin, index, [turn.move] + replies))
            ranked.sort(key=lambda line: (-line.score, line.index != first, line.index))
            del ranked[count:]
        return best, ranked, length

    def run(self, last, mate=None):
        """Finished depths up to `last`, or to the first whose first place is a
        mate within `mate` moves, or to the last one the allowance lets finish."""
        finished = []
        for depth in range(1, last + 1):
            try:
                found = self.depth(depth)
            except Refused:
                break
            finished.append(found)
            plies = CHECKMATE - abs(found.lines[0].score)
            if mate and plies <= SPAN and (plies + 1) // 2 <= mate:
                break
        return finished

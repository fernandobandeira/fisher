"""Plays one question of questions.py with model.py and says what happened at
its own moves, below them, and to the memory."""

from collections import Counter

import chess

import model


class Watcher:
    """What a search did at the question itself, move by move, a count of the
    shorter attempts below it, and what the guard of a null move kept."""

    def __init__(self, ply, below):
        self.ply, self.below, self.inside = ply, below, 0
        self.moves, self.null, self.null_length, self.ended = [], "not tried", None, ""
        self.deeper = Counter()
        self.shorter_below_null, self.guarded, self.pending = 0, [], None
        self.order, self.unread, self.paths = [], False, []

    def guards(self, kind, facts):
        """Below a null move, the question's own or one above it: each shorter
        attempt, which the rule never allows, and each move that nothing but the
        null move keeps from one."""
        if kind == "ask":
            self.shorter_below_null += facts["attempt"] == "shorter"
            if self.pending:
                self.pending["asked"].append((facts["attempt"], facts["remaining"]))
            self.pending = None
        else:
            self.pending = None
            if facts["refused"] == ["below-a-null-move"]:
                self.pending = dict(fen=facts["board"].fen(), ply=facts["ply"] - 1, remaining=facts["remaining"] + 1,
                                    window=facts["window"], place=facts["place"], move=facts["move"].uci(), asked=[])
                self.guarded.append(self.pending)

    def __call__(self, kind, facts):
        if facts.get("below_null") and kind in ("ask", "move"):
            self.guards(kind, facts)
        if kind == "ask":
            self.inside += 1
            self.unread = self.inside == 1
            if self.inside > 1 and facts["attempt"] == "shorter":
                self.deeper[facts["ply"], facts["remaining"]] += 1
            if self.inside == 1 and self.moves:
                self.moves[-1]["paths"].append(facts["path"])
        elif kind == "lookup" and self.unread:
            self.unread = False
            told = "score" if facts["value"] else f"move {facts['move'].uci()}" if facts["move"] else "nothing"
            if self.moves:
                self.moves[-1]["lookups"].append((facts["remaining"], told))
        elif kind == "answer":
            self.inside -= 1
            self.unread = False
            if not self.inside:
                self.moves[-1]["asked"].append((facts["attempt"], facts["remaining"], facts["window"], facts["value"],
                                               facts["nodes"]))
        elif kind == "order" and not self.inside and facts["below_null"] == self.below and not self.order:
            self.order, self.moves = facts["moves"], []
        elif self.inside:
            return
        elif kind == "null":
            cuts = facts["score"] >= facts["beta"] and abs(facts["score"]) <= model.ORDINARY
            self.null, self.null_length = "cuts off" if cuts else "fails", facts["length"]
            self.moves = []
        elif kind == "move":
            self.moves.append(dict(move=facts["move"], reduced=facts["reduced"], refused=facts["refused"], asked=[],
                                   lookups=[], paths=[],
                                   why=[], drawn="", score=None, group=facts["group"]))
        elif kind == "reached" and self.moves and facts["drawn"]:
            self.moves[-1]["drawn"] = facts["drawn"]
        elif kind == "verdict":
            self.moves[-1]["why"], self.moves[-1]["score"] = facts["why"], facts["score"]
        elif kind in ("table", "probe") and not self.moves:
            self.ended = kind


class Played:
    """One question, its answer and its memory before and after."""

    def __init__(self, question, tables=None, faults=(), **limits):
        board, earlier = model.game(question.start, question.moves)
        self.question, self.board, self.earlier = question, board, earlier
        self.memory = remembered(question, board, earlier, faults)
        self.before = self.memory.copy()
        self.search = model.Search(self.memory, selective=question.selective, faults=faults,
                                   tables=tables if question.tables else None,
                                   killer_plies=question.ply + question.remaining + 1, **limits)
        self.search.below_null = question.below_null
        self.watch = self.search.watch = Watcher(question.ply, question.below_null)
        self.value, self.variation, self.stopped = None, [], None
        try:
            self.value, self.variation = model.direct(
                self.search, board, question.ply, question.remaining, question.beta - question.width, question.beta,
                earlier, tuple(chess.Move.from_uci(move) for move in question.previous))
        except (model.Refused, model.BrokenTable) as stopped:
            self.stopped = type(stopped).__name__
        self.path = list(self.search.path)

    @property
    def answer(self):
        if self.value is None:
            return "none"
        return "at least" if self.value.score >= self.question.beta else (
            "below" if self.value.score <= self.question.beta - self.question.width else "inside")

    @property
    def ended(self):
        if self.watch.ended:
            return self.watch.ended
        if self.watch.null == "cuts off":
            return "null move"
        return "" if any(self.board.legal_moves) else "terminal"

    def moves(self):
        return [entry["move"].uci() for entry in self.watch.moves]


def after(board, line):
    board = board.copy()
    for move in line.split():
        board.push_uci(move)
    return board


def installed(question, board):
    """The table entries a question starts with, as the table stores them:
    (position, remaining, stored entry). A score is given for the side to move
    at its own ply, and a mate or a table win is stored from the position."""
    found = []
    if question.table_move:
        found.append((board, model.Entry(chess.Move.from_uci(question.table_move), question.remaining - 1,
                                         model.Stored(0, model.EXACT, False, False, board.halfmove_clock, 0))))
    for line, remaining, score, bound, length in question.seeds:
        there = after(board, line)
        ply = question.ply + len(line.split())
        stored = model.Stored(model.stored_distance(score, ply), bound, False, question.tables,
                              there.halfmove_clock, length)
        found.append((there, model.Entry(None, remaining, stored)))
    return found


def remembered(question, board, earlier, faults=()):
    """The memory a question starts with: earlier questions first, then what is
    put there by hand."""
    memory = model.Memory(model.Table(4096))
    for remaining, beta in question.before:
        search = model.Search(memory, faults=faults, killer_plies=question.ply + question.remaining + 1)
        model.direct(search, board, question.ply, remaining, beta - 1, beta, earlier)
    for there, entry in installed(question, board):
        memory.table.put(there, entry)
    for place, text in enumerate(question.history):
        move = chess.Move.from_uci(text)
        memory.history[board.turn, move.from_square, move.to_square] = 1000 - 100 * place
    for place, text in enumerate(question.reply_history):
        move = chess.Move.from_uci(text)
        memory.history[not board.turn, move.from_square, move.to_square] = 1000 - 100 * place
    if question.killers:
        memory.killers[question.ply] = [chess.Move.from_uci(text) for text in question.killers]
    return memory


def differences(played):
    """Where the play is not the outcome written by hand."""
    question, watch, wrong = played.question, played.watch, []

    def same(what, got, want):
        if got != want:
            wrong.append(f"{what}: {got}, not {want}")

    same("answer", played.answer, question.answer)
    same("null move", watch.null, question.null)
    same("ended", played.ended, question.ended)
    same("shorter attempts below a null move", watch.shorter_below_null, 0)
    same("moves the null move alone keeps", "some" if watch.guarded else "none", question.guarded)
    if question.deeper != "-":
        same("reductions below the question", "some" if watch.deeper else "none", question.deeper)
    if question.ended:
        same("moves", played.moves(), [])
        return wrong
    order = [entry.move.uci() for entry in watch.order]
    same("order", tuple(order[:len(question.leading)]), question.leading)
    same("moves counted", sorted(order), sorted(move.uci() for move in played.board.legal_moves))
    wanted = order[:order.index(question.cuts) + 1] if question.cuts else order
    same("moves played", played.moves(), wanted)
    if len(question.leading) < 4 and (question.cuts or not question.leading):
        wrong.append("the outcome does not name the fourth move")
    for place, entry in enumerate(watch.moves, 1):
        name = entry["move"].uci()
        reasons = [why for why in entry["refused"] if why != "place"]
        expected = question.whole.split("+") if question.whole else []
        given = question.refused.get(name, "")
        if place > 3:
            expected += given.split("+") if given else []
            same(f"{name} at place {place}, refused by", reasons, expected)
        elif not expected and entry["reduced"]:
            wrong.append(f"{name} is reduced at place {place}")
        shorter = place > 3 and not expected
        same(f"{name} reduced", entry["reduced"], shorter)
        attempts = [attempt for attempt, *_ in entry["asked"]]
        same(f"{name} lookups", [remaining for remaining, _ in entry["lookups"]],
             [remaining for _, remaining, *_ in entry["asked"]])
        # One path for every attempt: the reply once, after the question and what came before it.
        there = after(played.board, name)
        for path in entry["paths"]:
            same(f"{name} path", path, (*played.earlier, model.key(played.board), model.key(there)))
        same(f"{name} drawn", bool(entry["drawn"]), name in question.drawn)
        if entry["drawn"]:
            same(f"{name} attempts", attempts, [])
        elif shorter:
            same(f"{name} reasons", tuple(entry["why"]), question.retried.get(name, ()))
            same(f"{name} attempts", attempts, ["shorter", "full"] if name in question.retried else ["shorter"])
        else:
            same(f"{name} attempts", {"shorter", "full"} & set(attempts), set())
    free = {entry["move"].uci() for entry in watch.moves if entry["reduced"] and entry["asked"]
            and not entry["asked"][0][4]}
    if question.free is not None:
        same("shorter attempts the table answers", sorted(free), sorted(question.free))
    if question.variation:
        same("variation", tuple(move.uci() for move in played.variation), question.variation)
    if question.length >= 0:
        same("length", played.value.length, question.length)
    for name in question.retried:
        if name not in played.moves():
            wrong.append(f"{name} is not played")
    return wrong

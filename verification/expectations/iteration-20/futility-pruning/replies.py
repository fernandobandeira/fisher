"""Null moves that still play every reply under futility pruning (D218, D220).
Writes nodes.tsv and windows.tsv, whose columns are those of ../../iteration-18's
nodes.tsv and cutoff.tsv, replies.tsv, repetitions.tsv and forms.tsv.

    python3 replies.py [--check]

Scores come from ../../iteration-18/rule.py, a plain minimax that shares no search
with ../../iteration-19/model.py. The search of futility.py answers every
row too, with the rule and without it, and has to agree.
"""

import sys

import chess

import futility
from futility import HERE, model
import plain
import successors
from tables import write

earlier = successors.iteration_18()
rule = earlier.rule
COMMENT = """\
Derived for fisher-d4k.4.1 on 2026-12-28 by replies.py on python-chess 1.11.2, never from fisher.
README.md gives the sources and says what each column means."""
REMAINING = 4
# id, position with White to move, and beta.
FAMILIES = (
    ("eight-king-replies", "8/3p4/3P1p2/1k3PpB/6P1/4K3/8/8 w - - 0 1", 290),
    ("ten-quiet-replies", "8/r7/k1P2P2/2P5/8/5p1p/5P1P/6BK w - - 99 80", -100),
)
# The last reply of each trial that keeps the clock running, as D220 names them. last_reply() derives each from
# its own order. The mirror of a move is no substitute: a7h7 becomes a2h2, which is eighth of ten there.
LAST = {"eight-king-replies": "b5c5", "eight-king-replies-mirrored": "b4c4",
        "ten-quiet-replies": "a7h7", "ten-quiet-replies-mirrored": "a3a4"}
SHORT = "h5e8 a4a3 e8h5 a3a4 h5e8 a4b4 e8h5 b4b5"
GAMES = (
    ("king-repeated-across", "8/3p4/3P1p2/5PpB/k5P1/4K3/8/8 w - - 0 1", SHORT),
    ("king-repeated-across-long", "4B3/3p4/3P1p2/5Pp1/6P1/1k2K3/8/8 w - - 0 1", "e8h5 b3a4 " + SHORT),
)
REPEATING = "b5a4"
# What a search keeps across the null move: the earlier positions, and the switched one.
FORMS = {"right": (False, True), "keeps-earlier": (True, False), "keeps-earlier-and-switched": (True, True),
         "keeps-nothing": (False, False)}


def turned(move):
    return "".join(str(9 - int(letter)) if letter.isdigit() else letter for letter in move)


class Search(futility.Search):
    """futility.py's search, with the wrong forms that concern a null move."""

    form = "right"
    seed = None  # A killer move, and whether it is held at the ply or the one after.

    def null_move(self, board, ply, remaining, alpha, beta):
        self.outer, self.starts = list(self.path), True
        cut, length = super().null_move(board, ply, remaining, alpha, beta)
        if cut and "cutoff-returns-the-score" in self.faults:
            cut = cut._replace(score=self.trial[0].score * -1)
        if cut and "cutoff-without-length" in self.faults:
            cut = cut._replace(length=0)
        if cut and "null-move-counts-in-the-length" in self.faults:
            cut = cut._replace(length=cut.length + 1)
        return cut, length

    def position(self, board, ply, remaining, alpha, beta, previous=()):
        if not (self.below_null and self.starts):
            return super().position(board, ply, remaining, alpha, beta, previous)
        self.starts = False
        keeps, adds = FORMS[self.form]
        self.path = (self.outer if keeps else []) + ([model.key(board)] if adds else [])
        plainly = model.ordered
        read = {"killer-of-the-ply": 0, "killer-of-the-next-ply": 1}
        slots = [slot for fault, slot in read.items() if fault in self.faults]

        def ordered(at, table_move, follows, killers, history):
            if slots and at == board:
                killers = self.memory.killers.get(ply + slots[0], [])
            return plainly(at, table_move, follows, killers, history)

        model.ordered = ordered
        try:
            self.trial = super().position(board, ply, remaining, alpha, beta, previous)
            return self.trial
        finally:
            model.ordered = plainly

    def read(self, board, ply, remaining, alpha, beta):
        if "table-below-a-null-move" not in self.faults or not self.below_null:
            return super().read(board, ply, remaining, alpha, beta)
        self.below_null = False
        try:
            return super().read(board, ply, remaining, alpha, beta)
        finally:
            self.below_null = True


def asked(board, history, beta, killer=None, seeded=None, faults=(), form="right", limit=None, prune=True):
    """One direct question at ply 1. (answer or None, plays, trial's own return, omissions, search)."""
    memory = model.Memory(model.Table(4096))
    if killer:
        move, ply = killer
        memory.killers[ply] = [chess.Move.from_uci(move)]
    if seeded:
        memory.table.put(*seeded)
    search = Search(memory, faults=faults, allowance=limit, prune=prune)
    search.form, search.trial = form, None
    plays, omitted = [], []

    def watch(kind, facts):
        if kind == "play":
            plays.append(dict(fen=facts["board"].fen(), move=facts["move"].uci(), ply=facts["ply"], charged=facts["nodes"] - 1))
        elif kind == "reached":
            plays[-1] |= dict(reached=facts["board"].fen(), drawn=facts["drawn"])
        elif kind == "omitted":
            omitted.append(facts["move"].uci())

    search.watch = watch
    try:
        value, _ = model.direct(search, board, 1, REMAINING, beta - 1, beta, history)
    except model.Refused:
        value = None
    return value, plays, search.trial and search.trial[0], omitted, search


def families():
    for name, fen, beta in FAMILIES:
        for name, board in ((name, chess.Board(fen)), (name + "-mirrored", chess.Board(fen).mirror())):
            board.fullmove_number = int(fen.split()[-1])
            yield name, board, beta


def endings(name, after, beta):
    """The condition under which every reply is played and ends at once. The
    merged iteration 18 derive.py refuses a reply that draws; here each does one
    of two things, the same for all replies of a family."""
    told = []
    for move in after.legal_moves:
        reached = after.copy()
        reached.push(move)
        piece = after.piece_at(move.from_square)
        plainly = not after.is_capture(move) and piece.piece_type != chess.PAWN and not reached.is_check() and any(reached.legal_moves)
        drawn = reached.halfmove_clock == 100
        pat = reached.halfmove_clock < 100 and rule.pesto.evaluate(reached) >= beta
        if not plainly or drawn == pat or drawn != rule.drawn(reached, 0):
            raise ValueError(f"{name}: {move} does not end at once")
        if plain.omits(after.fen(), move.uci(), False, True, 1, 1, -beta, 1 - beta):
            raise ValueError(f"{name}: {move} would be left out")
        told.append("fifty-move draw" if drawn else "stands pat")
    if len(set(told)) != 1:
        raise ValueError(f"{name}: {told}")
    return told[0]


def nodes(name, board, beta):
    after = rule.switched(board)
    endings(name, after, beta)
    moves = list(after.legal_moves)
    if rule.answer(board, REMAINING, beta - 1, beta) != "beta":
        raise ValueError(f"{name}: no cutoff")
    for limit in [None, *range(len(moves) + 2)]:
        row = successors.walked(earlier, {
            "id": name, "fen": board.fen(), "remaining": REMAINING, "beta": beta, "after-null-move": after.fen(),
            "replies": len(moves), "node-limit": "none" if limit is None else limit}, after, moves, limit)
        for prune in (True, False):
            value, plays, *_, search = asked(board, (), beta, limit=limit, prune=prune)
            got = str(len(plays)), earlier.YES[value is not None], f"+{max(search.deepest - 1, 0)}"
            if got != (row["nodes"], row["finishes"], row["deepest-ply"]) or value and value != (beta, 1, model.UNRESOLVED):
                raise ValueError(f"{name}, limit {limit}: {got}, {value}")
        yield row


def window(name, board, beta, repeats=False):
    """A row of cutoff.tsv, by the functions that write that file."""
    case = earlier.case(name, "", beta, [], remaining=REMAINING)
    answer, null, exact = earlier.asked(case, board), rule.null_score(board, REMAINING), rule.score(board, REMAINING)
    refused = rule.refusals(board, REMAINING, beta - 1, beta)
    if refused or answer != "beta" or earlier.asked(case, board, second=False) != answer or \
            exact != rule.score(board, REMAINING, second=False):
        raise ValueError(f"{name}: {refused}, {answer}")
    history = [model.key(at) for at in positions(board)[:-1]]
    for prune in (True, False):
        value, *_ = asked(board, history, beta, prune=prune)
        if value != (beta, 1, model.UNRESOLVED):
            raise ValueError(f"{name}: {value}")
    found = model.direct(model.Search(selective=False), board, 1, REMAINING, -model.INFINITE, model.INFINITE, history)[0].score
    if found != exact:
        raise ValueError(f"{name}: the exact score is {exact} and {found}")
    start, moves = earlier.game(board)
    yes, plainly = earlier.YES, "at least" if exact >= beta else "below"
    return dict(zip(WINDOWS, map(str, (
        name, board.fen(), start, moves, 1, yes[False], REMAINING, beta - 1, beta, chess.popcount(board.occupied),
        rule.pesto.evaluate(board), rule.switched(board).fen(), null, exact, "none", "cuts off", plainly, "at least", beta))))


WINDOWS = next(iter(earlier.cutoffs()))
NODES = next(iter(earlier.nodes()))


def positions(board):
    """Every position of the game up to this one."""
    again, found = board.root(), []
    for move in board.move_stack:
        found.append(again.copy())
        again.push(move)
    return found + [again]


def games():
    for name, start, moves in GAMES:
        whole = earlier.played(start, moves)
        for name, board in earlier.both(name, whole):
            yield name, board, True
            yield name.replace("repeated-across", "same-without-earlier-positions"), chess.Board(board.fen()), False


REPLIES = ("id place reply piece position reached halfmove-clock ends-by score origin length refused-at-limit ply "
           "charged-when-refused").split()


def replies(name, board, beta):
    """Each reply in the order the search tries it, what it returns to the side
    that plays it, and the request that a limit refuses there."""
    after = rule.switched(board)
    value, plays, trial, omitted, _ = asked(board, (), beta)
    order = [entry.move.uci() for entry in model.ordered(after, None, (), [], {})]
    if omitted or [entry["move"] for entry in plays] != order or trial.score != -rule.null_score(board, REMAINING) \
            or trial.length != 1 or value.score != beta:
        raise ValueError(f"{name}: {plays}, {trial}")
    for place, entry in enumerate(plays, 1):
        limited, before, *_ = asked(board, (), beta, limit=place - 1)
        if limited is not None or [each["move"] for each in before] != order[:place - 1]:
            raise ValueError(f"{name}: limit {place - 1}")
        reached = chess.Board(entry["reached"])
        ends = endings(name, after, beta)
        score = 0 if entry["drawn"] else -rule.pesto.evaluate(reached)
        yield dict(zip(REPLIES, map(str, (
            name, place, entry["move"], chess.piece_name(after.piece_type_at(chess.Move.from_uci(entry["move"]).from_square)),
            entry["fen"], entry["reached"], reached.halfmove_clock, ends, score, "draw" if entry["drawn"] else "evaluation", 1,
            place - 1, entry["ply"], entry["charged"]))))


REPETITIONS = ("id fen halfmove-clock start earlier-moves beta repeating-reply earlier-occurrences search answer").split()


def repetitions(name, board, history):
    """What each way to keep earlier positions across the null move answers."""
    beta = FAMILIES[0][2]
    reply = REPEATING if "mirrored" not in name else turned(REPEATING)
    keys = [model.key(at) for at in positions(board)[:-1]]
    reached = rule.switched(board)
    reached.push_uci(reply)
    for form in FORMS:
        value, *_ = asked(board, keys, beta, form=form)
        answer = "at least" if value.score >= beta else "below"
        want = "below" if history and (form == "keeps-earlier" or form.endswith("switched") and "long" in name) else "at least"
        if answer != want:
            raise ValueError(f"{name}, {form}: {answer}")
        start, moves = earlier.game(board)
        yield dict(zip(REPETITIONS, map(str, (
            name, board.fen(), board.halfmove_clock, start, moves, beta, reply, keys.count(model.key(reached)), form, answer))))


FORMS_SHOWN = "id form what-it-does right wrong shown".split()
WRONG = {
    "killer-of-the-ply": "the trial reads the killer move of its own ply",
    "killer-of-the-next-ply": "the trial reads the killer move one ply further",
    "table-below-a-null-move": "the trial takes a score from the transposition table",
    "cutoff-returns-the-score": "the cutoff returns the trial's score, not beta",
    "cutoff-without-length": "the cutoff forgets the replies' length",
    "null-move-counts-in-the-length": "the null move counts as a legal ply",
    "futile-no-king-and-pawns": "a king and pawns are pruned too",
    "futile-no-clock": "a move at a clock of 99 is pruned too",
    "limit-ignored": "a play is not refused at its limit",
}
SHOWN_BY = {"cutoff-returns-the-score": "both", "futile-no-king-and-pawns": "eight", "futile-no-clock": "ten",
            "table-below-a-null-move": "eight"}


def ordinary(after, killer=None):
    """The order in which the ordinary exact search tries the switched position."""
    memory, orders = model.Memory(model.Table(4096)), []
    if killer:
        memory.killers[1] = [chess.Move.from_uci(killer)]
    search = model.Search(memory, selective=False)
    search.watch = lambda kind, facts: orders.append([entry.move.uci() for entry in facts["moves"]]) if kind == "order" else None
    model.direct(search, after, 1, 1, -model.INFINITE, model.INFINITE)
    return orders[0]


def last_reply(name, board, beta, named):
    """The trial's own order and its last reply that keeps the clock running and is
    later in the ordinary search too, which is how the killer test selects its seed.
    It has to be the last of all, the one named, and first once it is a killer move there."""
    after = rule.switched(board)
    order, usual = [entry["move"] for entry in asked(board, (), beta)[1]], ordinary(after)
    last = next(move for move in reversed(order[1:]) if move in usual[1:] and not after.is_zeroing(chess.Move.from_uci(move)))
    if last != named or last != order[-1] or len(order) != after.legal_moves.count() or ordinary(after, last)[0] != last:
        raise ValueError(f"{name}: {last} is the last reply of {order}, and {named} is named")
    return order, last


def forms(name, board, beta):
    """Each wrong form against the right one, by what a caller can observe."""
    after, (order, last) = rule.switched(board), last_reply(name, board, beta, LAST[name])
    for form, what in WRONG.items():
        killer = seeded = None
        if form.startswith("killer"):
            killer = last, 2 if "next" in form else 1
        if form.startswith("table"):
            stored = model.Stored(beta, model.LOWER, False, False, after.halfmove_clock, 0)
            seeded = after, model.Entry(None, 1, stored)

        def told(faults, limit=None):
            value, plays, trial, _, search = asked(board, (), beta, killer, seeded, faults, limit=limit)
            moves = " ".join(entry["move"] for entry in plays)
            got = f"{value.score} length {value.length}" if value else "refused"
            return f"{moves or 'no reply'}, {got}"

        right = told((), 2 if form == "limit-ignored" else None)
        wrong = told((form,)) if form != "limit-ignored" else told(())
        shown = right != wrong
        if shown != (SHOWN_BY.get(form, "both") in ("both", name.split("-")[0])):
            raise ValueError(f"{name}, {form}: {right} and {wrong}")
        if killer and (right.split(",")[0].split() != order or wrong.split(",")[0].split() != [last, *order[:-1]]):
            raise ValueError(f"{name}, {form}: {right} and {wrong}")
        yield dict(zip(FORMS_SHOWN, (name, form, what, right, wrong, earlier.YES[shown])))


def composed(name, board):
    """What README.md says of ten-quiet-replies: the side that makes the null move
    has two legal moves, both of a pawn, so none keeps the clock. Its bishop
    stands where only the squares of two pawns that never moved lead."""
    if not name.startswith("ten"):
        return
    moves = [board.piece_type_at(move.from_square) for move in board.legal_moves]
    bishop, = board.pieces(chess.BISHOP, board.turn)
    home = board.pieces_mask(chess.PAWN, board.turn) & (chess.BB_RANK_2 if board.turn else chess.BB_RANK_7)
    if moves != [chess.PAWN] * 2 or chess.BB_KING_ATTACKS[bishop] & board.attacks_mask(bishop) & ~home:
        raise ValueError(f"{name}: {moves}, a bishop on {chess.square_name(bishop)}")


if __name__ == "__main__":
    check, found = "--check" in sys.argv, [[], [], [], [], []]
    for name, board, beta in families():
        composed(name, board)
        found[0] += nodes(name, board, beta)
        found[1].append(window(name, board, beta))
        found[2] += replies(name, board, beta)
        found[4] += forms(name, board, beta)
    for name, board, history in games():
        found[1].append(window(name, board, FAMILIES[0][2]))
        found[3] += repetitions(name, board, history)
    for name, columns, told in zip(("nodes", "windows", "replies", "repetitions", "forms"),
                                   (NODES, WINDOWS, REPLIES, REPETITIONS, FORMS_SHOWN), found):
        write(HERE, name + ".tsv", columns, [{key: str(value) for key, value in row.items()} for row in told], COMMENT, check)

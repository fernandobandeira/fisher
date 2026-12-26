"""Plays the direct questions of questions.py and writes questions.tsv,
moves.tsv, effects.tsv, below-null.tsv and stops.tsv. Stops where the play is
not the outcome written by hand.

    python3 derive.py [--check]    write the five tables, or compare them
    python3 derive.py --faults     break one rule at a time; writes faults.tsv
"""

import sys

import chess

import model
import origin
import questions
from model import HERE
from play import Played, differences, installed
from tables import write

COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by derive.py on python-chess 1.11.2, never from fisher.
README.md gives the sources and says what each column means. questions.py holds each outcome, written by hand."""

QUESTIONS = ("id group fen start moves-played ply remaining alpha beta pieces evaluation selective-search below-a-null-move "
             "tables table-entries previous-variation killer-moves history asked-first claim").split()
MOVES = ("id place move legal-place group reduced refused-by drawn attempts window plays first-to-beta first-band "
         "first-origin retried-for second-to-beta lookups").split()
BELOW_NULL = "id fen ply remaining window place move attempts".split()
EFFECTS = ("id answer ended-by null-move nodes length origin variation entry killer-moves-at-ply credited "
           "replies-remembered shorter-attempts-below killer-moves-one-ply-below history-of-the-other-side").split()
GROUPS = {model.TABLE: "table", model.PREVIOUS: "previous", model.WINNING: "winning-capture", model.EQUAL: "equal-capture",
          model.QUEENING: "queening", model.KILLER: "killer", model.OLDER_KILLER: "older-killer",
          model.HISTORY: "history", model.QUIET: "quiet", model.LOSING: "losing-capture"}


def described(position, entry):
    move, stored = entry.move.uci() if entry.move else "-", entry.stored
    if stored is None:
        return f"{position} {entry.depth} {move} no score"
    kind = "probe" if stored.probe else f"clock {stored.clock} length {stored.length}"
    return f"{position} remaining {entry.depth} {move} {stored.bound} {stored.score} {kind}"


def asked(question, board):
    """The columns that set a question up."""
    entries = []
    if question.table_move:
        entries.append("the question")
    entries += ["after " + line if line else "the question" for line, *_ in question.seeds]
    texts = [described(name, entry) for name, (_, entry) in zip(entries, installed(question, board), strict=True)]
    history = [f"{move} {1000 - 100 * place}" for moves in (question.history, question.reply_history)
               for place, move in enumerate(moves)]
    return dict(zip(QUESTIONS, map(str, (
        question.id, question.group, board.fen(), chess.Board(question.start).fen(), " ".join(question.moves) or "-",
        question.ply, question.remaining, question.beta - question.width, question.beta,
        chess.popcount(board.occupied), model.evaluate(board), "on" if question.selective else "off",
        "yes" if question.below_null else "no", "syzygy, cursed-win" if question.tables else "none",
        "; ".join(texts) or "-", " ".join(question.previous) or "-", " ".join(question.killers) or "-",
        ", ".join(history) or "-",
        ", ".join(f"R {remaining} beta {beta}" for remaining, beta in question.before) or "-", question.claim))))


def relation(score, beta):
    return "below" if score < beta else "equal" if score == beta else "above"


def band(score):
    return "mate" if model.in_mate_band(score) else "tablebase" if model.in_tablebase_band(score) else "none"


def moved(played):
    """One row for each move played at the question."""
    question = played.question
    legal = {entry.move: entry.index + 1 for entry in played.watch.order}
    for place, entry in enumerate(played.watch.moves, 1):
        attempts = entry["asked"]
        first = attempts[0][3] if attempts else None
        reduced = entry["reduced"] and attempts
        second = attempts[1][3] if reduced and len(attempts) > 1 else None
        windows = {f"{low}..{high}" for _, _, (low, high), *_ in attempts}
        yield dict(zip(MOVES, map(str, (
            question.id, place, entry["move"].uci(), legal[entry["move"]], GROUPS[entry["group"]],
            "yes" if entry["reduced"] else "no", "+".join(entry["refused"]) or "-", entry["drawn"] or "-",
            " then ".join(f"{name} {remaining}" for name, remaining, *_ in attempts) or "-",
            " then ".join(sorted(windows)) if question.width == 1 and attempts else "-",
            " then ".join(str(1 + nodes if not turn else nodes) for turn, (*_, nodes) in enumerate(attempts)) or "1",
            relation(-first.score, question.beta) if reduced else "-", band(-first.score) if reduced else "-",
            ("tablebase" if first.origin == model.TABLEBASE else "not tablebase") if reduced else "-",
            "+".join(entry["why"]) or "-",
            relation(-second.score, question.beta) if second else "-",
            " then ".join(told for _, told in entry["lookups"]) or "-"))))


def guarded(played):
    """The moves below a null move that meet every other condition. Nothing but
    the null move keeps them, so each names the attempts it gets instead."""
    for entry in played.watch.guarded:
        yield dict(zip(BELOW_NULL, map(str, (
            played.question.id, entry["fen"], entry["ply"], entry["remaining"], "..".join(map(str, entry["window"])),
            entry["place"], entry["move"],
            " then ".join(f"{name} {remaining}" for name, remaining in entry["asked"]) or "none, a draw"))))


def remembered(played):
    """What the memory holds after a question that finished."""
    question, board, memory = played.question, played.board, played.memory
    entry = memory.table.get(board)
    replies = []
    for turn in played.watch.moves:
        after = board.copy(stack=False)
        after.push(turn["move"])
        kept = memory.table.get(after)
        if kept and kept.stored and not kept.stored.probe:
            replies.append(f"{turn['move'].uci()} {kept.depth}")
    side = board.turn
    credited = [f"{chess.Move(source, target).uci()} {worth}" for (color, source, target), worth in memory.history.items()
                if color == side and worth != played.before.history.get((color, source, target))
                and chess.Move(source, target) == (played.watch.moves[-1]["move"] if played.watch.moves else None)]
    killers = [move.uci() for move in memory.killers.get(question.ply, [])]
    if entry and entry.stored:
        move = entry.move.uci() if entry.move else "no move"
        kept = f"remaining {entry.depth}, {move}, {entry.stored.bound}, length {entry.stored.length}"
    else:
        kept = f"remaining {entry.depth}, no score" if entry else "none"
    return (kept, " ".join(killers) or "none",
            ", ".join(credited) or "none", ", ".join(replies) or "none")


def effects(played):
    question = played.question
    return dict(zip(EFFECTS, map(str, (
        question.id, played.answer, played.ended or "its moves", played.watch.null, played.search.nodes,
        played.value.length, played.value.origin, " ".join(question.variation) or "not said", *remembered(played),
        sum(played.watch.deeper.values()), *below(played)))))


def below(played):
    """What the replies left in killer moves and history, both attempts
    included. Said where no reply is searched deeper than 2."""
    question, memory = played.question, played.memory
    if question.remaining > 3:
        return "not said", "not said"
    killers = [move.uci() for move in memory.killers.get(question.ply + 1, [])]
    other = [f"{chess.Move(source, target).uci()} {worth}" for (color, source, target), worth
             in sorted(memory.history.items()) if color != played.board.turn]
    return " ".join(killers) or "none", ", ".join(other) or "none"


STOPS = ("id stop refused-play charged where first-of-its-attempt moves-answered entry-of-the-question "
         "killer-moves-at-ply earlier-positions answer").split()
STOPPED = ("equal-to-beta", "confirmed-by-play", "overturned-by-play", "full-variation-stands", "fifty-moves")


class Marks:
    """Where each play of a question falls."""

    def __init__(self, inner):
        self.inner, self.depth, self.plays, self.attempt, self.fresh = inner, 0, [], None, False

    def __call__(self, kind, facts):
        if kind == "ask":
            self.depth += 1
            if self.depth == 1:
                self.attempt, self.fresh = (facts["move"].uci(), facts["attempt"]), True
        elif kind == "answer":
            self.depth -= 1
            if not self.depth:
                self.attempt = None
        elif kind == "play":
            if self.depth:
                self.plays.append((*self.attempt, self.fresh))
                self.fresh = False
            else:
                self.plays.append((facts["move"].uci(), "the move itself", True))
        self.inner(kind, facts)


def stops(question, tables):
    """A refusal at the plays that matter: a reduced move itself, the first and
    last play of each attempt, and the play after the last."""
    whole = Played(question, tables)
    marks = marked(question, tables)
    wanted = {}
    reduced = {entry["move"].uci() for entry in whole.watch.moves if entry["reduced"]}
    retried = {entry["move"].uci() for entry in whole.watch.moves if entry["why"]}
    chosen = [move for move in (entry["move"].uci() for entry in whole.watch.moves)
              if move in (retried or reduced)][:2]
    for number, (move, attempt, first) in enumerate(marks, 1):
        if move in chosen:
            wanted.setdefault((move, attempt), []).append(number)
    numbers = sorted({number for found in wanted.values() for number in (found[0], found[-1])} | {len(marks)})
    for number in numbers + [len(marks) + 1]:
        stopped = Played(question, tables, allowance=number - 1)
        finishes = number > len(marks)
        if (stopped.stopped is None) != finishes or stopped.search.nodes != min(number - 1, len(marks)):
            raise ValueError(f"{question.id}: play {number} is not refused as it should be")
        yield stop(stopped, "refused play", number, "after the last play" if finishes else
                   f"{marks[number - 1][0]}, {marks[number - 1][1]}", "-" if finishes else marks[number - 1][2])


def stop(stopped, what, number, where, first):
    question, board = stopped.question, stopped.board
    before, after = stopped.before.table.get(board), stopped.memory.table.get(board)
    kept = "as it was" if before == after else "written"
    killers = "as they were" if stopped.before.killers.get(question.ply) == stopped.memory.killers.get(question.ply) \
        else "credited"
    path = "as they were" if stopped.path == list(stopped.earlier) + [model.key(board)] else "changed"
    answered = sum(1 for entry in stopped.watch.moves if entry["asked"] or entry["drawn"])
    if stopped.stopped and stopped.watch.moves and stopped.watch.inside:
        answered -= bool(stopped.watch.moves[-1]["asked"])
    return dict(zip(STOPS, map(str, (
        question.id, what, number, stopped.search.nodes, where, {True: "yes", False: "no"}.get(first, first),
        answered, kept, killers, path, stopped.answer))))


def marked(question, tables):
    """The plays of a finished question in order."""
    found = []

    class Kept(Marks):
        def __init__(self, inner):
            super().__init__(inner)
            found.append(self)

    import play
    plain = play.Watcher
    play.Watcher = lambda ply, below: Kept(plain(ply, below))
    try:
        Played(question, tables)
    finally:
        play.Watcher = plain
    return found[0].plays


def play_all(tables, faults=()):
    for question in questions.every():
        yield Played(question, tables, faults)


FAULTS = {
    "no-exact-search": "the exact search reduces too", "no-root": "ply 0 reduces",
    "no-below-a-null-move": "reductions below a null move", "no-in-check": "evasions are reduced",
    "no-seven-or-fewer": "no piece count", "pieces-more": "eight pieces are too few", "pieces-less": "seven pieces are enough",
    "no-king-and-pawns": "a king and pawns are enough", "no-remaining-depth": "no least depth",
    "remaining-less": "R = 2 is enough", "remaining-more": "R = 3 is not enough", "no-window": "any window",
    "window-more": "a window two wide", "no-beta": "any beta", "beta-more": "beta 12752", "beta-less": "beta 12750 at most",
    "only-below-beta": "an evaluation threshold", "place-less": "from the third move", "place-more": "from the fifth move",
    "counts-legal-order": "the place in legal order", "counts-quiet-moves": "only quiet moves counted",
    "no-killer-move": "killer moves are reduced", "no-capture": "captures are reduced",
    "no-promotion": "promotions are reduced", "no-gives-check": "checks are reduced",
    "only-direct-checks": "only a check by the moved piece itself keeps the move",
    "the-reply-s-sign": "the reply's sign for the mover's", "only-above-beta": "equality is dismissed",
    "always-retry": "a dismissal is searched again", "never-retry": "nothing is searched again",
    "no-at-least-beta": "beta alone retries nothing", "no-mate-band": "the mate band retries nothing",
    "no-tablebase-band": "the tablebase band retries nothing", "no-tablebase-origin": "the origin retries nothing",
    "no-tablebase-origin-at-zero": "the origin retries nothing at a score of 0",
    "two-shorter": "R - 3", "retry-no-deeper": "the second attempt at R - 2",
    "cut-off-by-the-shorter": "the shorter attempt establishes a cutoff", "charge-each-attempt": "two charges",
    "shorter-length-only": "only the shorter attempt's length", "full-length-only": "only the full attempt's length",
    "lengths-added": "the two lengths added", "shorter-variation": "the shorter attempt's variation",
    "shorter-origin": "the shorter attempt's origin", "shorter-score": "the shorter attempt's score",
    "null-length-forgotten": "a failed null move's length forgotten",
    "null-length-adds-one": "a failed null move counted as a ply",
    "null-guard-ends-after-a-reply": "reductions return once a reply follows the null move",
    "null-guard-starts-after-a-reply": "reductions right after the null move",
    "no-lookup-for-the-shorter-attempt": "the shorter attempt never reads its own position",
    "no-lookup-for-the-full-attempt": "the full attempt never reads its own position",
    "path-twice-for-the-shorter-attempt": "the reply is on the path twice in the shorter attempt",
    "path-twice-for-the-full-attempt": "the reply is on the path twice in the full attempt",
    "path-without-the-reply-for-the-shorter-attempt": "the reply is not on the path in the shorter attempt",
    "path-without-the-reply-for-the-full-attempt": "the reply is not on the path in the full attempt",
    "retry-after-a-stalemate": "a stalemate is searched again",
}
# What no question can show, and why a rule that leaves it out is the same rule.
SAME = {
    "no-table-move": "the table move is always first, so its place keeps it",
    "no-previous-variation": "the previous variation's move is first or second, so its place keeps it",
    "no-winning-bands": "a win in either band is above any beta that allows a reduction",
}
FAULTY = "fault what-it-does questions-that-show-it with-another-node-count the-first-ones".split()


def seen(played):
    """What a verifier can observe of a question. The reasons a rule gives and
    incidental scores are left out: a fault must change the play."""
    told = ("refused-by", "retried-for")
    rows = tuple(tuple(value for name, value in row.items() if name not in told) for row in moved(played))
    return (rows, played.answer, played.search.nodes, played.value.length,
            played.value.origin, played.ended, played.watch.null, played.watch.shorter_below_null,
            tuple(played.variation) if played.question.variation else (), remembered(played), below(played))


def faults(tables):
    """How many questions show each wrong form, and how many of them by the node
    count alone. The rest need the events of a move: its attempts or lookups.
    The origin rule is asked at the questions of origin.tsv as well, since only
    those reach it."""
    right = [(played.question.id, seen(played), played.search.nodes) for played in play_all(tables)]

    def shown(name):
        found, counted = [], 0
        for (identity, was, nodes), played in zip(right, play_all(tables, (name,)), strict=True):
            if seen(played) != was:
                found.append(identity)
            counted += played.search.nodes != nodes
        return found, counted

    for name, what in FAULTS.items():
        found, counted = shown(name)
        if name.startswith("no-tablebase-origin"):
            told = list(origin.shown(tables, name))
            found += [identity for identity, *_ in told]
            counted += sum(nodes != other for _, nodes, other in told)
        if not found:
            sys.exit(f"no question shows the fault {name}")
        yield dict(zip(FAULTY, (name, what, str(len(found)), str(counted), ", ".join(found[:3]))))
    for name, why in SAME.items():
        found, _ = shown(name)
        if found:
            sys.exit(f"{name} is not the same rule: {found}")
        yield dict(zip(FAULTY, (name, why, "0", "0", "none: the same rule")))


if __name__ == "__main__":
    check = "--check" in sys.argv
    held = model.Tables(*origin.DIRECTORIES)
    if "--faults" in sys.argv:
        write(HERE, "faults.tsv", FAULTY, list(faults(held)), COMMENT, check)
        sys.exit()
    rows, moves, after, below_null = [], [], [], []
    for played in play_all(held):
        wrong = differences(played)
        if wrong:
            sys.exit(f"{played.question.id}: " + "; ".join(wrong))
        rows.append(asked(played.question, played.board))
        moves += moved(played)
        after.append(effects(played))
        below_null += guarded(played)
    refused = [row for question in questions.every() if question.id.removesuffix("-mirrored") in STOPPED
               for row in stops(question, held)]
    write(HERE, "questions.tsv", QUESTIONS, rows, COMMENT, check)
    write(HERE, "moves.tsv", MOVES, moves, COMMENT, check)
    write(HERE, "effects.tsv", EFFECTS, after, COMMENT, check)
    write(HERE, "below-null.tsv", BELOW_NULL, below_null, COMMENT, check)
    write(HERE, "stops.tsv", STOPS, refused, COMMENT, check)

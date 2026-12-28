"""The direct questions of D216 section 6, each written by hand with the outcome
the decision asks for. Writes cases.tsv, case-faults.tsv with
--faults, and retained-faults.tsv with --retained-faults.

    python3 cases.py [--faults | --retained-faults] [--check]

An outcome names the later moves that are played and every reason for it. All
other later moves are left unplayed. It also names the move that cuts off, the
answer and, where it matters, the variation and the length. The file stops where
the search of futility.py departs from an outcome, or where plain.py, which
knows neither python-chess nor that search, judges a move otherwise.
"""

from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, field, replace
import re
import sys

import chess

import futility
from futility import HERE, model
import plain
import play
import questions
from tables import rows, write

JOBS = 10  # Processes at once.

COMMENT = """\
Derived for fisher-d4k.4.1 on 2026-12-28 by cases.py on python-chess 1.11.2, never from fisher.
README.md says what each column means. cases.py holds each outcome, written by hand."""


@dataclass(frozen=True)
class Case(questions.Question):
    remaining: int = 1
    first: str = ""  # The first move tried, where the case says.
    keeps: dict = field(default_factory=dict)  # The later moves played, each with its reasons.
    every: str = ""  # The reasons on the position that keep every move played.
    missed: tuple = ()  # A draw the rule misses: the move, and how the retained search ends it, "" for a stalemate.
    mated: str = ""  # The capture that mates after the first move. Such a case gives its score and plays by hand too.
    score: int = 0
    plays: int = 0


MIDDLE = "r4rk1/pp3ppp/2n5/8/8/2N5/PP3PPP/R4RK1 w - - 0 1"  # Alike for both colors. a1b1 is tried first.
NAMED = re.compile(r"\b[a-h][1-8][a-h][1-8][qrbn]?\b")  # A move in the text of a claim.
PAWNS = "4k3/1ppp4/8/8/8/8/1PPP4/4K1N1 w - - 0 1"
KNIGHT_SHUFFLE = ("g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8")  # From the position after g1f3.
ROOK_SHUFFLE = ("f1e1", "f8e8", "e1f1", "e8f8")


def case(name, claim, start=MIDDLE, beta=400, **changes):
    return Case(name, "", start, beta=beta, claim=claim, **changes)


def positions():
    """The conditions on the position. Each differs from a case that prunes in one."""
    yield case("control", "every condition holds: the first move is played and no later one")
    yield case("ply-2", "any ply below the root", ply=2)
    yield case("ply-5", "any ply below the root", ply=5)
    yield case("exact-search", "the exact search leaves nothing unplayed", selective=False, every="exact-search")
    yield case("root", "the root plays every move", ply=0, every="root")
    yield case("remaining-2", "two plies of remaining depth prune nothing here", remaining=2, every="remaining-depth",
               beta=4000)
    yield case("window-of-two", "a wider window prunes nothing", width=2, every="window")
    yield case("window-of-300", "a wider window prunes nothing", width=300, every="window")
    yield case("beta-12751", "the greatest beta that prunes", beta=12751)
    yield case("beta-12752", "one more prunes nothing", beta=12752, every="beta")
    yield case("beta-less-12751", "at the least beta no evaluation is as low as alpha", beta=-12751, cuts="a1b1", answer="at least",
               mirror=dict(cuts="c6a5"))
    yield case("beta-less-12752", "one less is outside, with the same play", beta=-12752, every="beta", cuts="a1b1", answer="at least",
               mirror=dict(cuts="c6a5"))
    behind = "rnbq1rk1/pppppppp/8/8/8/8/6PP/1N5K w - - 0 1"
    yield case("beta-less-2700", "far below zero the rule is the same: the unplayed b1c3 leads to -2741, the best score", behind, -2700,
               variation=("b1c3",))
    yield case("beta-less-2745", "b1c3 leads to -2741, is played and cuts off, behind moves that lead to less and are not", behind, -2745,
               table_move="h1g1", first="h1g1", keeps={"b1c3": "evaluation"}, cuts="b1c3", answer="at least")
    yield case("in-check", "an evasion is always played", "4k3/1ppp4/8/8/4r3/8/1PPP4/R3K3 w - - 0 1", 900, every="in-check")
    yield case("seven-pieces", "seven pieces, kings included, prune nothing", "4k3/1ppp4/8/8/8/8/1P6/4K1N1 w - - 0 1", 900,
               every="seven-or-fewer")
    yield case("eight-pieces", "the same with one pawn more", "4k3/1ppp4/8/8/8/8/1PP5/4K1N1 w - - 0 1", 900)
    yield case("king-and-pawns", "the other side's knight does not count", "4k1n1/1ppp4/8/8/8/8/1PPP4/4K3 w - - 0 1", 900,
               every="king-and-pawns")
    yield case("knight", "a knight is enough, and the other side needs none", PAWNS, 900)
    yield case("bishop", "a bishop is enough", "4k3/1ppp4/8/8/8/8/1PPP4/4KB2 w - - 0 1", 900)
    yield case("rook", "a rook is enough", "4k3/1ppp4/8/8/8/8/1PPP4/R3K3 w - - 0 1", 900, keeps={"a1a8": "gives-check"})
    yield case("queen", "a queen is enough", "4k3/1ppp4/8/8/8/8/1PPP4/3QK3 w - - 0 1", 1900, keeps={"d1h5": "gives-check"},
               mirror=dict(keeps={"d8e7": "gives-check", "d8h4": "gives-check"}))
    yield case("below-a-null-move", "a null move above changes nothing", below_null=True)
    yield case("null-move-above", "the reply's side prunes after a null move that the question makes",
               "8/1B2n2p/5k1P/3p4/3P4/3K4/8/8 w - - 0 1", 84, remaining=4, null="cuts off", answer="at least")
    yield case("null-move-above-decides", "below the question's null move, the evaluation decides which later replies are played",
               questions.FORK.replace(" w ", " b "), -593, remaining=4, null="cuts off", answer="at least")
    confirmed = next(one for one in questions.every() if one.id == "confirmed-by-play")
    yield case("shorter-attempt", "a late move reduction reaches one ply of remaining depth sooner, and prunes there too",
               confirmed.start, confirmed.beta, remaining=3, history=confirmed.history, every="remaining-depth",
               null="fails", cuts="c3b5", answer="at least")


def moves():
    """The conditions on the move, each alone where a position allows it."""
    yield case("captures", "a capture is played, whatever it wins or loses", questions.CAPTURES, 3000,
               keeps={"d4a4": "capture", "d4h4": "capture", "d4g7": "capture", "d4d7": "capture+gives-check",
                      "d4c3": "gives-check", "d4c4": "gives-check", "d4c5": "gives-check"}, first="d4a7")
    yield case("en-passant", "so is an en passant capture", "4k1n1/pp6/8/2pP4/8/8/PP5P/4KN2 w - c6 0 2", 900, table_move="h2h3",
               first="h2h3", keeps={"d5c6": "capture"})
    yield case("promotions", "so is every promotion", "8/P5pp/7k/8/8/8/1P4PP/6KN w - - 0 1", 3000, table_move="h2h3", first="h2h3",
               keeps={"a7a8q": "promotion", "a7a8r": "promotion", "a7a8b": "promotion", "a7a8n": "promotion"})
    yield case("direct-checks", "a check by the moved piece, a pawn's too", "8/pp4p1/7k/8/6P1/2B5/PP5P/3R2K1 w - - 0 1", 3000,
               keeps={"c3d2": "gives-check", "d1d6": "gives-check", "g4g5": "gives-check", "c3g7": "capture+gives-check"},
               first="d1c1", mirror=dict(first="g5g4", claim="a check by the moved piece. The pawn's check is the first move here"))
    yield case("uncovered-checks", "a knight's move uncovers the rook's check", "4k3/pp4pp/8/8/4N3/8/PP2R1PP/4K3 w - - 0 1", 3000,
               keeps={f"e4{square}": "gives-check" for square in ("c3", "c5", "d2", "d6", "f2", "f6", "g3", "g5")},
               mirror=dict(first="e5c4", claim="a knight's move uncovers the rook's check: seven later ones, and the first move is another"))
    yield case("the-king-uncovers-a-check", "so does a king move that leaves the file, and no other",
               "4k3/pp4pp/8/8/8/8/PP2K1PP/4R1N1 w - - 0 1", 3000,
               keeps={f"e2{square}": "gives-check" for square in ("d1", "d2", "d3", "f1", "f2", "f3")})
    yield case("a-pawn-uncovers-a-check", "a pawn move uncovers the bishop's check", "8/pp4pk/8/8/8/3P4/PPB3PP/6K1 w - - 0 1", 3000,
               keeps={"d3d4": "gives-check"},
               mirror=dict(first="d6d5", claim="the pawn move that uncovers the bishop's check is the first move here, and played for that too"))
    yield case("castling-gives-check", "the castling rook gives check on the queen's side", "3k4/pp4pp/8/8/8/8/PP4PP/R3K2R w KQ - 0 1", 3000,
               keeps={"e1c1": "gives-check", "a1d1": "gives-check"})
    yield case("castling-gives-check-short", "the castling rook gives check on the king's side",
               "5k2/pp4pp/8/8/8/8/PP4PP/R3K2R w KQ - 0 1", 3000, keeps={"e1g1": "gives-check", "h1f1": "gives-check"})
    yield case("castling-without-check", "castling is no exception by itself", "7k/pp4pp/8/8/8/8/PP4PP/R3K2R w KQ - 0 1", 3000)
    at_second = dict(killers=("g1h1", "a1d1"), first="g1h1", answer="at least")  # a1d1 is second in both colors.
    later = dict(keeps={"c3d5": "evaluation"}, cuts="c3d5", **at_second)
    yield case("evaluation-below-alpha", "alpha 20, and a1d1 leads to 19", beta=21, **later)
    yield case("evaluation-equal-to-alpha", "alpha 19: equality leaves a1d1 unplayed", beta=20, **later)
    yield case("evaluation-above-alpha", "alpha 18: one centipawn more and a1d1 is played, and cuts off", beta=19,
               keeps={"a1d1": "evaluation"}, cuts="a1d1", **at_second)
    # Both pieces are attacked, so every move played fails and the evaluation alone decides which are.
    above = ("e3e4", "c3b5", "e3e1", "h2h4", "e3e5", "e3e6", "g1g2", "e3e7", "g1f2", "c3e4", "c3d5")
    yield case("evaluation-decides-many", "alpha 593: e3e4 leads to 594 and is played, h2h3, a2a4 and e3d3 lead to 593 and are not",
               questions.FORK, 594, history=("g1h1",), first="g1h1",
               keeps={move: "evaluation" for move in above} | {"e3e8": "gives-check+evaluation", "e3g3": "gives-check"})


def order():
    """What the search remembers changes which move is first, and exempts no later one."""
    yield case("first-killer-move", "the killer move is first, and played for that alone", killers=("a2a3", "h2h3"), first="a2a3")
    yield case("first-history", "so is the move history puts first", history=("h2h3", "a2a3"), first="h2h3")
    yield case("first-previous-variation", "so is the previous variation's move", previous=("c3e2",), first="c3e2")
    yield case("every-priority", "behind the table move no remembered move is kept", table_move="g1h1", previous=("c3e2",),
               killers=("a2a3", "h2h3"), history=("f2f4", "b2b3"), first="g1h1")
    yield case("every-priority-that-captures", "remembered or not, a capture is played", questions.CAPTURES, 3000,
               table_move="g1h1", previous=("d4a7",), killers=("g1f2",), first="g1h1",
               keeps={"d4a4": "capture", "d4h4": "capture", "d4g7": "capture", "d4a7": "capture", "d4d7": "capture+gives-check",
                      "d4c3": "gives-check", "d4c4": "gives-check", "d4c5": "gives-check"})


def results():
    """What an unplayed move gives the question."""
    yield case("best-is-unplayed", "the score is the unplayed c3d5's evaluation, and it is the whole variation",
               variation=("c3d5",), length=1)
    yield case("best-is-played", "an unplayed move that is no better changes nothing", table_move="c3d5", first="c3d5",
               variation=("c3d5",), length=1)
    yield case("earlier-tie-stands", "g1e2 and g1f3 both lead to 281, and the earlier one stands", PAWNS, 900, variation=("g1e2",),
               length=1, mirror=dict(variation=("g8e7",)))
    yield case("pawn-moves-count-nothing", "every move is a pawn's, unplayed ones too",
               "8/r7/k1P2P2/2P5/8/5p1p/5P1P/6BK w - - 0 1", 3000, length=0)
    yield case("an-unplayed-move-counts-one", "a pawn move is played, and the unplayed piece moves give the length",
               "r4rk1/pp3ppp/2n5/8/8/2N5/PP3PPP/R4RK1 w - - 7 9", table_move="a2a3", first="a2a3", length=1)
    yield case("a-later-mate-cuts-off", "f7e8 mates behind moves that are left unplayed", "7k/1p3Q2/6K1/8/8/8/PPPP4/8 w - - 0 1", 3001,
               keeps={"f7e8": "gives-check"}, answer="at least", cuts="f7e8",
               mirror=dict(claim="f2e1 mates as the second move, and no move is left unplayed before it"))
    yield case("a-later-mate-on-the-last-rank", "a1a8 mates behind moves that are left unplayed",
               "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1", 601, keeps={"a1a8": "gives-check"}, answer="at least", cuts="a1a8")
    yield case("first-move-loses-by-mate", "the first move is mated by the reply, and the later ones are left unplayed all the same: "
               "a1a6 gives the score", "4r1k1/p4ppp/8/8/8/3p4/3P1PPP/R3B1K1 w - - 0 1", 201, first="a1a7",
               mated="e8e1", score=155, variation=("a1a6",), length=1, plays=2)
    yield case("asked-again", "the score is kept, and the second question plays nothing", before=((1, 400),), ended="table")


def draws():
    """An unplayed move is never found to be a draw. D216 accepts what that misses.
    None of these questions is a draw itself."""
    stalemate = "k7/n2K4/8/4p2p/4p2p/4p2p/4P2P/R7 w - - 10 40"
    lost = "r4rk1/pp3ppp/2n5/8/8/8/PP3PPP/R4RK1 w - - {} 80"
    yield case("stalemate-below-beta", "d7c7 would be a stalemate, and is scored by its evaluation", stalemate, 1,
               keeps={"a1a7": "capture+gives-check+evaluation"})
    yield case("stalemate-at-beta", "the stalemate by d7c7 would reach beta, and is missed", stalemate, 0, missed=("d7c7", ""),
               keeps={"a1a7": "capture+gives-check+evaluation"})
    yield case("third-occurrence", "g1f3 would be a third occurrence that reaches beta, and is missed",
               "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/1NBQKB1R b Kkq - 1 1", -100, moves=KNIGHT_SHUFFLE, missed=("g1f3", model.DRAW))
    yield case("second-occurrence", "f1e1 at ply 5 would repeat ply 1, a draw that reaches beta, and is missed", lost.format(0), -100, ply=4,
               moves=ROOK_SHUFFLE, missed=("f1e1", model.SECOND))
    yield case("clock-98", "one ply before the limit a rook move is left unplayed", lost.format(98), -100, table_move="h2h3",
               first="h2h3")
    yield case("clock-99", "at 99 a rook move is played, and its draw cuts off", lost.format(99), -100, table_move="h2h3",
               first="h2h3", keeps={"a1b1": "clock"}, cuts="a1b1", answer="at least")
    yield case("clock-99-pawns", "at 99 a pawn move is still left unplayed", lost.format(99), 400,
               table_move="a1b1", first="a1b1", keeps={move: "clock" for move in ("a1c1", "a1d1", "a1e1", "f1e1", "f1d1", "f1c1", "f1b1", "g1h1")})


GROUPS = (positions, moves, order, results, draws)


def everything():
    for group in GROUPS:
        for one in group():
            one = replace(one, group=group.__name__)
            yield one
            yield turned(one)


def turned(one):
    other = questions.mirrored(one)
    other = replace(other, first=questions.turned(one.first), claim=NAMED.sub(lambda move: questions.turned(move[0]), one.claim),
                    missed=(questions.turned(one.missed[0]), one.missed[1]) if one.missed else (),
                    mated=questions.turned(one.mated), keeps={questions.turned(move): why for move, why in one.keeps.items()})
    return replace(other, **one.mirror)  # Legal order differs between the colors, and with it some first moves.


class Watcher(play.Watcher):
    """iteration 19's, and every decision the rule makes at the question."""

    def __init__(self, ply, below):
        super().__init__(ply, below)
        self.decided, self.deeper_ones = [], []

    def __call__(self, kind, facts):
        if kind in ("kept", "omitted"):
            own = not self.inside and facts["below_null"] == self.below
            (self.decided if own else self.deeper_ones).append(
                dict(facts, board=None, fen=facts["board"].fen(), omitted=kind == "omitted", move=facts["move"].uci()))
        super().__call__(kind, facts)


def ask(one, faults=(), **limits):
    play.Watcher = Watcher
    return play.Played(one, None, faults, **limits)


def differences(one, played):
    """Where the search is not the outcome written by hand, or plain.py differs."""
    wrong, decided = judged(one, played), played.watch.decided

    def same(what, got, want):
        if got != want:
            wrong.append(f"{what}: {got}, not {want}")

    same("answer", played.answer, one.answer)
    same("ended", played.ended, one.ended or ("null move" if one.null == "cuts off" else ""))
    same("null move", played.watch.null, one.null)
    if played.ended:
        return wrong
    if one.first:
        same("first", decided[0]["move"], one.first)
    for place, told in enumerate(decided, 1):
        if one.every:
            same(told["move"], told["why"], one.every.split("+"))
            continue
        want = one.keeps.get(told["move"], "").split("+") if one.keeps.get(told["move"]) else []
        same(told["move"], [why for why in told["why"] if why != "first"], want) if place > 1 else None
        if place == 1 and "first" not in told["why"]:
            wrong.append(f"{told['move']} is first and not kept for it")
    last = decided[-1]["move"]
    if one.cuts:
        same("the move that cuts off", last, one.cuts)
    else:
        same("moves asked", len(decided), sum(1 for _ in played.board.legal_moves))
    if one.variation:
        same("variation", tuple(move.uci() for move in played.variation), one.variation)
    if one.length >= 0:
        same("length", played.value.length, one.length)
    if one.mated:
        same("score, origin and plays", (played.value.score, played.value.origin, played.search.nodes),
             (one.score, model.EVALUATION, one.plays))
    return wrong


def living(one, before, played):
    """A caller asks no search of a draw by rule, so no question may be one. Where
    the outcome names a missed draw, the retained search ends that move as told and
    cuts off by it, and python-chess counts its occurrences itself."""
    wrong, board = [], played.board
    history = model.game(one.start, one.moves)[1]
    asks = model.Search()
    asks.path = list(history)
    if one.ply and (asks.draw(board, one.ply) or board.is_repetition(3)):
        wrong.append("the question itself is a draw")
    legal = {move.uci() for move in board.legal_moves}
    wrong += [f"the claim names {move}, which is not legal here" for move in NAMED.findall(one.claim) if move not in legal]
    if one.mated:
        reached, reply = futility.after(board, chess.Move.from_uci(one.first)), chess.Move.from_uci(one.mated)
        if reply not in reached.legal_moves or not reached.is_capture(reply) or not futility.after(reached, reply).is_checkmate():
            wrong.append(f"{one.mated} does not take and mate after {one.first}")
    if one.missed:
        move, how = one.missed
        last = before.watch.moves[-1]
        reached = futility.after(board, chess.Move.from_uci(move))
        times = 1 + history.count(model.key(reached))
        if (last["move"].uci(), last["drawn"], before.answer) != (move, how, "at least") or played.answer != "below" or \
                [each["omitted"] for each in played.watch.decided if each["move"] == move] != [True] or \
                times != {"": 1, model.SECOND: 2, model.DRAW: 3}[how] or not how and not reached.is_stalemate():
            wrong.append(f"{move} is no missed draw: {last}, {before.answer}, {times} occurrences")
    return wrong


def judged(one, played):
    """Every decision of the search, at every depth, by plain.py."""
    wrong = []
    for told in played.watch.decided + played.watch.deeper_ones:
        out = plain.omits(told["fen"], told["move"], told["place"] == 1, one.selective, told["ply"] - 1, told["remaining"],
                          *told["window"])
        worth, check = plain.predicted(told["fen"], told["move"])
        gives = chess.Board(told["fen"]).gives_check(chess.Move.from_uci(told["move"]))
        if out != told["omitted"] or check != gives or told["worth"] not in (None, worth):
            wrong.append(f"{told['move']} in {told['fen']}: plain.py says {out}, {worth}, {check}")
    return wrong


CASES = ("id group fen start moves-played ply remaining alpha beta selective-search below-a-null-move table-move "
         "previous-variation killer-moves history asked-first pieces evaluation played unplayed unplayed-below answer score "
         "length origin variation nodes nodes-without-the-rule answer-without-the-rule claim").split()


def row(one):
    """The case played with the rule, without it, and at the limits around its end."""
    played = ask(one)
    wrong = differences(one, played)
    whole = play.model.Search
    play.model.Search = futility.model.Search.__mro__[1]
    try:
        before = ask(one)
    finally:
        play.model.Search = whole
    wrong += living(one, before, played)
    nodes = played.search.nodes
    if ask(one, allowance=nodes).stopped or nodes and not ask(one, allowance=nodes - 1).stopped:
        wrong.append("the last request is not the last play")
    if wrong:
        return f"{one.id}: " + "; ".join(wrong)
    told = played.watch.decided
    return dict(zip(CASES, map(str, (
        one.id, one.group, played.board.fen(), chess.Board(one.start).fen(), " ".join(one.moves) or "-", one.ply, one.remaining,
        one.beta - one.width, one.beta, "on" if one.selective else "off", "yes" if one.below_null else "no", one.table_move or "-",
        " ".join(one.previous) or "-", " ".join(one.killers) or "-", " ".join(one.history) or "-",
        ", ".join(f"R {remaining} beta {beta}" for remaining, beta in one.before) or "-", chess.popcount(played.board.occupied),
        model.evaluate(played.board), ", ".join(f"{each['move']} {'+'.join(each['why'])}" for each in told if not each["omitted"]) or "-",
        ", ".join(f"{each['move']} {each['worth']}" for each in told if each["omitted"]) or "-", sum(each["omitted"] for each in played.watch.deeper_ones),
        played.answer, played.value.score, played.value.length, played.value.origin,
        " ".join(move.uci() for move in played.variation) if played.answer != "at least" and played.variation else "-", nodes, before.search.nodes, before.answer, one.claim))))


FAULTS = {
    "futile-no-exact-search": "the exact search prunes too", "futile-no-root": "the root prunes",
    "futile-no-remaining-depth": "any remaining depth prunes", "at-remaining-2": "two plies of remaining depth prune",
    "futile-no-window": "any window prunes", "futile-no-beta": "any beta prunes", "beta-12750": "beta 12750 at most",
    "futile-no-in-check": "evasions are pruned", "futile-no-seven-or-fewer": "no piece count",
    "nine-pieces": "eight pieces are too few", "futile-no-king-and-pawns": "a king and pawns are enough",
    "not-below-a-null-move": "nothing is pruned below a null move",
    "not-in-a-shorter-attempt": "nothing is pruned in the shorter attempt of a late move reduction",
    "futile-no-first": "the first move is pruned too", "futile-no-capture": "captures are pruned",
    "futile-no-promotion": "promotions are pruned", "futile-no-gives-check": "checks are pruned",
    "direct-checks-only": "only a check by the moved piece itself is a check", "every-castling-checks": "castling is always played",
    "futile-no-clock": "the halfmove clock is not asked", "clock-limit-98": "the clock keeps a move one ply too soon",
    "clock-limit-100": "the clock keeps a move one ply too late", "clock-holds-pawns": "the clock keeps pawn moves too",
    "futile-no-evaluation": "the evaluation is not asked", "margin-one": "alpha + 1 is still pruned",
    "strictly-below": "equality with alpha is played", "killers-played": "killer moves are played",
    "history-played": "moves with history are played", "previous-played": "the previous variation's move is played",
    "castling-played": "castling is played", "beta-less-1000": "nothing is pruned at a beta below -1000",
    "second-occurrence-played": "a move that makes a second occurrence after the root is played",
    "third-occurrence-played": "a move that makes a third occurrence is played",
    "played-while-losing-by-mate": "nothing is left unplayed while the best score so far loses by mate",
    "omission-charged": "an unplayed move is a node", "omission-without-length": "an unplayed move gives no length",
    "pawn-omission-counts": "an unplayed pawn move gives a length", "omission-scores-alpha": "an unplayed move scores alpha",
    "omission-ignored": "an unplayed move gives no score", "omission-without-origin": "an unplayed move gives no origin",
}
# What no case can show, and why a rule that leaves it out is the same rule.
SAME = {"omission-deepens": "the first move of the position is played before any is left out, and reaches the same ply"}
FAULTY = "fault what-it-does cases-that-show-it with-another-node-count the-first-ones".split()
RETAINED_FAULTS = "fault questions-that-show-it questions-in-iteration-19 the-first-ones".split()


def seen(played):
    """What a caller can observe. The reasons the rule gives are left out, and so is
    the variation after a cutoff: the caller may find an earlier line there."""
    watch, variation = played.watch, tuple(played.variation) if played.answer != "at least" else ()
    return (tuple((told["move"], told["omitted"]) for told in watch.decided), played.answer, played.value, played.search.nodes,
            played.search.deepest, variation, sum(told["omitted"] for told in watch.deeper_ones))


def shown(name):
    """The cases that show one wrong form."""
    futility.installed()
    found, counted = [], 0
    for one in everything():
        right, wrong = ask(one), ask(one, (name,))
        if seen(right) != seen(wrong):
            found.append(one.id)
        counted += right.search.nodes != wrong.search.nodes
    return dict(zip(FAULTY, (name, (FAULTS | SAME)[name], str(len(found)), str(counted), ", ".join(found[:3]) or "none")),
                colors=sorted({name.endswith("-mirrored") for name in found}))


def shown_before(names):
    """Iteration 19's questions that show some of its own wrong forms, asked with
    futility pruning, by the function that wrote its faults.tsv."""
    futility.installed()
    import derive
    import origin
    whole = derive.FAULTS, derive.SAME
    derive.FAULTS, derive.SAME = ({name: what for name, what in told.items() if name in names} for told in whole)
    try:
        return list(derive.faults(model.Tables(*origin.DIRECTORIES)))
    finally:
        derive.FAULTS, derive.SAME = whole  # This process may be given another share.


def faults(check):
    with ProcessPoolExecutor(JOBS) as pool:
        found = list(pool.map(shown, [*FAULTS, *SAME]))
    for row in found:
        colors = row.pop("colors")
        if colors != ([] if row["fault"] in SAME else [False, True]):
            sys.exit(f"{row['fault']}: shown by {row['the-first-ones']}")
    write(HERE, "case-faults.tsv", FAULTY, found, COMMENT, check)


def retained_faults(check):
    import derive
    before = {row["fault"]: row for row in rows(futility.RETAINED / "faults.tsv")}
    names = [*derive.FAULTS, *derive.SAME]
    if set(names) != set(before):
        raise ValueError("faults.tsv names other wrong forms than derive.py")
    with ProcessPoolExecutor(JOBS) as pool:
        parts = [pool.submit(shown_before, names[part::JOBS]) for part in range(JOBS)]
        after = {row["fault"]: row for part in parts for row in part.result()}
    write(HERE, "retained-faults.tsv", RETAINED_FAULTS, [dict(zip(RETAINED_FAULTS, (
        name, after[name]["questions-that-show-it"], before[name]["questions-that-show-it"], after[name]["the-first-ones"])))
        for name in names], COMMENT, check)


if __name__ == "__main__":
    futility.installed()
    check = "--check" in sys.argv
    if "--faults" in sys.argv:
        faults(check)
        sys.exit()
    if "--retained-faults" in sys.argv:
        retained_faults(check)
        sys.exit()
    found = [row(one) for one in everything()]
    wrong = [text for text in found if isinstance(text, str)]
    if wrong:
        sys.exit("\n".join(wrong))
    write(HERE, "cases.tsv", CASES, found, COMMENT, check)

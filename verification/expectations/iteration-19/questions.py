"""The direct questions of iteration 19, each written by hand with the outcome
the approved rule asks for. derive.py plays every one of them, also with the
colors exchanged, and stops where the play and the outcome written here differ.

A question names a position and what a search holds there. Its outcome names

- `leading`: the first moves in search order. Moves up to the third are never
  reduced, so an outcome that reaches the fourth move says which one it is;
- `refused`: the later moves that keep their full search, each with the one
  condition that keeps it. Every other later move is searched shorter first;
- `drawn`: the moves whose reply is a draw, which no attempt searches;
- `retried`: the reduced moves searched again, with every reason;
- `cuts`: the move that ends the question, if one does;
- `answer`: whether the question's score is below beta or at least beta;
- `guarded`: whether some move below a null move meets every other condition, so
  that only the null move keeps it from a shorter attempt.
"""

from dataclasses import dataclass, field, replace

import chess


@dataclass(frozen=True)
class Question:
    id: str
    group: str
    start: str
    leading: tuple = ()
    refused: dict = field(default_factory=dict)
    whole: str = ""  # The condition on the position that keeps every move from a shorter search, or several.
    drawn: tuple = ()
    retried: dict = field(default_factory=dict)
    cuts: str = ""
    answer: str = "below"
    ended: str = ""  # What answers the question before any move is played.
    null: str = "not tried"
    deeper: str = "-"  # Whether a reply is searched shorter below the question: some, none, or not judged.
    beta: int = 400
    width: int = 1  # beta - alpha
    ply: int = 1
    remaining: int = 3
    moves: tuple = ()  # Moves from `start` to the question.
    selective: bool = True
    below_null: bool = False
    history: tuple = ()  # Quiet moves in the order history puts them.
    reply_history: tuple = ()  # The same for the other side.
    killers: tuple = ()  # At the question's own ply, the newer first.
    previous: tuple = ()
    table_move: str = ""  # Remembered with no usable score.
    seeds: tuple = ()  # (moves from the question, remaining depth, score there, bound, length)
    before: tuple = ()  # Questions asked first with the same memory: (remaining, beta).
    tables: bool = False
    mirror: dict = field(default_factory=dict)  # What legal order makes different with the colors exchanged.
    length: int = -1  # Plies before the first pawn move or capture, where the outcome says.
    free: tuple | None = ()  # Reduced moves whose shorter attempt the table answers, playing nothing. None: not said.
    variation: tuple = ()  # What a question that fails low keeps, where the outcome says.
    guarded: str = "none"  # Whether the null move alone keeps some move below it from a shorter attempt: some, none.
    claim: str = ""


def turned(text):
    """A square, a move or a line with the colors exchanged."""
    return " ".join("".join(str(9 - int(letter)) if letter.isdigit() else letter for letter in word)
                    for word in text.split(" "))


def mirrored(question):
    board = chess.Board(question.start).mirror()
    board.fullmove_number = 1

    def each(moves):
        return tuple(turned(move) for move in moves)

    other = replace(
        question, id=question.id + "-mirrored", start=board.fen(),
        leading=each(question.leading),
        refused={turned(move): why for move, why in question.refused.items()}, drawn=each(question.drawn),
        retried={turned(move): why for move, why in question.retried.items()}, cuts=turned(question.cuts),
        variation=each(question.variation),
        free=None if question.free is None else each(question.free),
        moves=each(question.moves), history=each(question.history),
        reply_history=each(question.reply_history), killers=each(question.killers),
        previous=each(question.previous), table_move=turned(question.table_move),
        seeds=tuple((turned(line), *rest) for line, *rest in question.seeds))
    return replace(other, **question.mirror)


# Eight pieces: a knight, two pawns and a king each. White has 11 quiet moves
# and no capture, check or promotion.
KNIGHTS = "1n4k1/p6p/8/8/8/8/P6P/1N4K1 w - - 0 1"
FIRST = ("g1h1", "a2a3", "h2h3", "g1f1")
BASE = Question("", "", KNIGHTS, leading=FIRST, history=FIRST)

# A black pawn attacks a rook and a knight, so passing loses one of them.
FORK = "6k1/2n5/8/8/3p4/2N1R3/P6P/6K1 w - - 0 1"
FORK_FIRST = ("g1h1", "h2h3", "a2a3", "g1f2")
FORKED = Question("", "", FORK, leading=FORK_FIRST, history=FORK_FIRST, null="fails",
                  refused={"e3e8": "gives-check", "e3g3": "gives-check"})

# Black mates on e1 unless White meets it.
THREAT = "4r1k1/8/8/8/8/8/P4PPP/1N4K1 w - - 0 1"
THREAT_FIRST = ("a2a3", "b1a3", "b1c3", "a2a4", "g1f1")

# A queen that takes four loose pawns, and one the king protects.
CAPTURES = "2k5/p2p2p1/8/8/p2Q3p/8/8/6K1 w - - 0 1"
CHECKS = {"d4c3": "gives-check", "d4c4": "gives-check", "d4c5": "gives-check"}


def ask(name, base=BASE, **changes):
    return replace(base, id=name, **changes)


def eligibility():
    """Each question differs from one that reduces in one condition."""
    yield ask("control", claim="every condition holds: the fourth and later moves are searched shorter")
    yield ask("exact-search", selective=False, whole="exact-search", claim="the exact search reduces nothing")
    yield ask("direct-ply-0", ply=0, whole="root", claim="a question at ply 0 is the root's")
    yield ask("ply-2", ply=2, claim="ply 1 is not the only one")
    yield ask("ply-5", ply=5, claim="ply 1 is not the only one")
    yield ask("below-a-null-move", below_null=True, whole="below-a-null-move", guarded="some",
              history=(), leading=("b1a3", "b1c3", "b1d2", "g1f2"), mirror=dict(leading=("a7a6", "a7a5", "h7h6", "h7h5")),
              claim="nothing below a null move is reduced")
    yield ask("seven-pieces", start="1n4k1/p7/8/8/8/8/P6P/1N4K1 w - - 0 1", whole="seven-or-fewer",
              claim="seven pieces, kings included, reduce nothing")
    yield ask("eight-pieces-of-seven-and-a-pawn", start="1n4k1/p7/7p/8/8/8/P6P/1N4K1 w - - 0 1",
              claim="the same with one pawn more")
    yield ask("king-and-pawns", start="1n4k1/p6p/8/8/8/8/P1P4P/6K1 w - - 0 1", whole="king-and-pawns",
              claim="the side to move needs a piece, and the other side's does not count")
    yield ask("knight-against-pawns", start="6k1/p1p4p/8/8/8/8/P6P/1N4K1 w - - 0 1", beta=900,
              claim="a knight is enough, and the other side needs none")
    yield ask("bishop", start="1n4k1/p6p/8/8/8/8/P6P/1B4K1 w - - 0 1", beta=2000,
              refused={"b1h7": "capture+gives-check"}, claim="a bishop is enough")
    yield ask("rook", start="1n4k1/p6p/8/8/8/8/P6P/1R4K1 w - - 0 1", beta=2000,
              leading=("b1b8", "g1h1", "a2a3", "h2h3"), claim="a rook is enough")
    yield ask("queen", start="1n4k1/p6p/8/8/8/8/P6P/1Q4K1 w - - 0 1", beta=3000,
              leading=("b1b8", "g1h1", "a2a3", "h2h3"),
              refused={"b1g6": "gives-check", "b1b3": "gives-check", "b1h7": "capture+gives-check"},
              claim="a queen is enough")
    yield ask("remaining-2", remaining=2, whole="remaining-depth", claim="R = 2 reduces nothing")
    yield ask("remaining-4", remaining=4, claim="R = 4 reduces")
    yield ask("replies-of-replies", FORKED, beta=592, remaining=5, deeper="some", retried={"e3e7": ("at-least-beta",)},
              refused={}, cuts="e3e7", answer="at least", free=None,
              claim="a reply is a question of its own and reduces its moves too")
    yield ask("window-2", width=2, whole="window", claim="a window two wide reduces nothing")
    yield ask("narrow-inside-wide", remaining=4, width=800, whole="window", deeper="some", answer="inside",
              claim="a wide question reduces nothing, and the narrow questions inside it do")
    yield ask("in-check", start="k5r1/p7/8/8/8/8/P3N2P/5BK1 w - - 0 1", beta=1500, whole="in-check",
              history=("g1f2", "g1h1", "f1g2", "e2g3"), leading=("g1f2", "g1h1", "f1g2", "e2g3"),
              claim="an evasion is not reduced")
    yield ask("not-in-check", start="k5r1/p7/8/8/8/8/P3N2P/5B1K w - - 0 1", beta=1500,
              history=("h2h3", "a2a3", "h2h4", "e2c3"), leading=("h2h3", "a2a3", "h2h4", "e2c3"),
              refused={"f1g2": "gives-check"}, claim="the same pieces out of check")
    yield ask("beta-12751", beta=12751, claim="the greatest beta")
    yield ask("beta-12752", beta=12752, whole="beta", claim="one more")
    threat = Question("", "", THREAT, remaining=4, history=THREAT_FIRST, leading=THREAT_FIRST, cuts="g1f1",
                      answer="at least")
    yield ask("beta-minus-12751", threat, beta=-12751, null="fails",
              retried={"a2a4": ("mate-band",), "g1f1": ("at-least-beta",)}, claim="the least beta")
    yield ask("beta-minus-12752", threat, beta=-12752, whole="beta", claim="one less")
    yield ask("evaluation-below-beta", FORKED, beta=593, null="not tried", claim="an evaluation of 592 below beta")
    yield ask("evaluation-at-beta", FORKED, beta=592, claim="the same evaluation equal to beta")
    yield ask("evaluation-above-beta", FORKED, beta=591, claim="the same evaluation above beta: it is no condition")
    yield ask("after-a-failed-null-move", FORKED, beta=592, remaining=6, deeper="some",
              retried={"e3e7": ("at-least-beta",)},
              claim="the moves after the null move are reduced. The position right after it ends with its first move, so "
                    "nothing below it asks for the guard")
    yield Question("below-a-null-move-after-a-reply", "", "6k1/p5p1/8/2pp4/8/2N1R3/7P/6K1 w - - 0 1", beta=258,
                   remaining=7, null="cuts off", ended="null move", answer="at least", guarded="some",
                   claim="after the null move Black, with a king and pawns, plays d5d4, and White's moves there meet every "
                         "other condition: the guard outlasts a reply")


def crossed():
    """The remaining depth, the window and beta together: all three or nothing."""
    for remaining in (2, 3):
        for width in (1, 2):
            for beta in (12751, 12752):
                refuses = [why for why, applies in (("remaining-depth", remaining < 3), ("window", width > 1),
                                                    ("beta", beta > 12751)) if applies]
                yield ask(f"remaining-{remaining}-window-{width}-beta-{beta}", remaining=remaining, width=width,
                          beta=beta, whole="+".join(refuses), claim="refused by " + (" and ".join(refuses) or "nothing"))
    first = ("a2a3", "b1a3", "b1c3", "a2a4", "g1f1")
    for beta, whole in ((-12751, "remaining-depth"), (-12752, "remaining-depth+beta")):
        yield Question(f"remaining-2-window-1-beta-minus-{-beta}", "", THREAT, remaining=2, history=first, leading=first,
                       beta=beta, whole=whole, cuts="g1f1", answer="at least",
                       claim="refused by " + whole.replace("+", " and "))


def checking():
    """Any check keeps a move, whichever piece gives it. In both questions the
    fourth move meets every other condition, and the piece that moves attacks no
    king. h1f1 is the plain check beside it."""
    order = ("e1d1", "h2h3", "h2h4", "d6b5")
    knight = {move: "gives-check" for move in ("d6b5", "d6b7", "d6c4", "d6c8", "d6e4", "d6e8", "d6f5", "d6f7", "h1f1")}
    yield ask("discovered-check", start="5k2/p6p/3N4/8/8/B7/P6P/4K2R w - - 0 1", beta=2000, history=order, leading=order,
              refused=knight, claim="d6b5 opens the diagonal of the bishop on a3, as every move of the knight does")
    order = ("e1d1", "a2a3", "h2h3", "e1g1")
    yield ask("castling-that-checks", start="5k2/p6p/8/8/8/8/P6P/1N2K2R w K - 0 1", beta=2000, history=order,
              leading=order, refused={"e1g1": "gives-check", "h1f1": "gives-check"},
              claim="the king moves and the rook gives the check")


def earlier_returns():
    """What answers the position first leaves no move to reduce."""
    yield ask("table-return", seeds=(("", 3, 120, "upper", 2),), ended="table", leading=(),
              claim="a remembered score that ends the question")
    yield ask("checkmate", start="R5k1/5ppp/8/8/8/8/5PPP/6K1 b - - 0 1", history=(), ended="terminal", leading=(),
              claim="a checkmate")
    yield ask("stalemate", start="7k/5K2/6Q1/8/p6p/P6P/1p6/1B6 b - - 0 1", history=(), ended="terminal",
              leading=(), claim="a stalemate")
    yield ask("probe-return", start="8/5rk1/4K3/6B1/2R5/8/8/8 w - - 0 1", history=(), ended="probe", leading=(),
              tables=True, claim="a table's answer")
    yield ask("null-move-return", beta=-100, null="cuts off", ended="null move", answer="at least", leading=(),
              claim="a null move's cutoff")


def counting():
    """Every legal move counts, in search order, whatever keeps it."""
    yield ask("other-search-order", history=("g1f1", "h2h3", "a2a3", "g1h1"), leading=("g1f1", "h2h3", "a2a3", "g1h1"),
              claim="the same legal moves in another order: g1h1 is fourth now, and g1f1 first")
    yield ask("legal-order", history=(), leading=("b1a3", "b1c3", "b1d2", "g1f2"),
              mirror=dict(leading=("a7a6", "a7a5", "h7h6", "h7h5")), claim="with nothing remembered legal order decides")
    yield ask("table-move", table_move="g1f1", leading=("g1f1", "g1h1", "a2a3", "h2h3"),
              claim="the table move is first and counts")
    yield ask("previous-variation", previous=("g1f1",), leading=("g1f1", "g1h1", "a2a3", "h2h3"),
              claim="the previous variation's move is first and counts")
    yield ask("table-move-and-previous-variation", table_move="h2h4", previous=("g1g2",),
              leading=("h2h4", "g1g2", "g1h1", "a2a3"), claim="both distinct: first and second, never fourth")
    yield ask("table-move-is-previous-variation", table_move="h2h4", previous=("h2h4",),
              leading=("h2h4", "g1h1", "a2a3", "h2h3"), claim="one move that is both counts once")
    yield ask("killers-third-and-fourth", table_move="h2h4", previous=("g1g2",), killers=("a2a4", "g1f2"),
              leading=("h2h4", "g1g2", "a2a4", "g1f2", "g1h1"), refused={"g1f2": "killer-move"},
              claim="the older killer move is fourth and keeps its full search")
    yield ask("winning-captures", start=CAPTURES, history=(), beta=2500, leading=("d4a7", "d4g7", "d4a4", "d4h4", "g1f2"),
              mirror=dict(leading=("d5a2", "d5g2", "d5a5", "d5h5", "d5c4")),
              refused={"d4h4": "capture", "d4d7": "capture+gives-check", **CHECKS},
              claim="the fourth capture is no quiet move, and the captures before a quiet move count")
    yield ask("killers-after-captures", start=CAPTURES, history=(), killers=("d4e3", "d4b2"), beta=2500,
              leading=("d4a7", "d4g7", "d4a4", "d4h4", "d4e3", "d4b2", "g1f2"),
              mirror=dict(leading=("d5a2", "d5g2", "d5a5", "d5h5", "d5e6", "d5b7", "d5c4")),
              refused={"d4h4": "capture", "d4e3": "killer-move", "d4b2": "killer-move", "d4d7": "capture+gives-check",
                       **CHECKS}, claim="neither killer move is reduced")
    yield ask("losing-captures", start="6k1/pb3p1p/2p5/3p4/8/1BN5/P6P/6K1 w - - 0 1", beta=2500,
              refused={"b3d5": "capture", "c3d5": "capture"}, claim="losing captures come last and are not reduced")
    yield ask("en-passant", start="2k5/p3p1p1/8/4Pp2/p2Q3p/8/8/6K1 w - f6 0 2", history=(), beta=2500,
              leading=("d4a7", "d4a4", "d4h4", "e5f6", "g1f2"), mirror=dict(leading=("d5a2", "d5a5", "d5h5", "e4f3", "e4e3")),
              refused={"e5f6": "capture", "d4d7": "gives-check", "d4d8": "gives-check", **CHECKS},
              claim="an en passant capture is a capture")
    yield ask("promotions", start="8/p2p2P1/2k5/8/p2Q3p/8/8/6K1 w - - 0 1", history=(), beta=3000,
              leading=("d4a7", "d4a4", "d4h4", "g7g8q"), mirror=dict(leading=("d5a2", "d5a5", "d5h5", "g2g1q")),
              refused={"g7g8q": "promotion", "g7g8r": "promotion", "g7g8b": "promotion", "g7g8n": "promotion",
                       "d4c3": "gives-check", "d4c5": "gives-check", "d4b6": "gives-check", "d4f6": "gives-check",
                       "d4c4": "gives-check", "d4d5": "gives-check", "d4d6": "gives-check", "d4e4": "gives-check",
                       "d4d7": "capture+gives-check"},
              claim="no promotion is reduced, the quiet ones to a lesser piece included")
    yield ask("castling", start="1n4k1/p6p/8/8/8/8/P6P/4K2R w K - 0 1", beta=1500,
              history=("e1d1", "a2a3", "h2h3", "e1g1"), leading=("e1d1", "a2a3", "h2h3", "e1g1"),
              refused={"h1g1": "gives-check"}, claim="castling is a quiet move like any other")


# The reply to g1f1, the fourth move, remembered at R - 2 with a score for the
# side to move there, so the shorter attempt returns it. The full one plays.
def attempts():
    """What one shorter attempt returns decides whether a second is made. The
    scores are the mover's. The full search of g1f1 scores 60 or less than 400."""
    def one(name, score, why, claim):
        return ask(name, seeds=(("g1f1", 1, -score, "exact", 0),), free=("g1f1",),
                   retried={"g1f1": why} if why else {}, claim=claim)

    yield one("one-below-beta", 399, (), "below beta: dismissed")
    yield one("equal-to-beta", 400, ("at-least-beta",), "equal to beta: searched again, and the full search overturns it")
    yield one("one-above-beta", 401, ("at-least-beta",), "above beta")
    yield one("far-above-beta", 5000, ("at-least-beta",), "the full score stands, not the shorter one")
    yield one("mated-one-outside-the-band", -99744, (), "outside the mate band and below beta: dismissed")
    yield one("mated-at-the-edge", -99745, ("mate-band",), "the edge of the mate band, below beta")
    yield one("mated-as-soon-as-can-be", -99998, ("mate-band",), "the soonest mate a reply at ply 2 can have")
    yield one("mate-one-outside-the-band", 99744, ("at-least-beta",), "retried for beta alone")
    yield one("mate-at-the-edge", 99745, ("at-least-beta", "mate-band"), "a positive band is always above beta")
    yield one("mate-as-soon-as-can-be", 99997, ("at-least-beta", "mate-band"), "the soonest mate after a reply at ply 2")
    yield one("table-loss-one-outside-the-band", -19744, (), "outside the tablebase band and below beta: dismissed")
    yield one("table-loss-at-the-edge", -19745, ("tablebase-band",), "the edge of the tablebase band, below beta")
    yield one("table-loss-at-ply-2", -19998, ("tablebase-band",), "the greatest table loss at ply 2")
    yield one("table-loss-past-the-band", -20001, (), "past the other edge: arithmetic only, no probe gives it")
    yield one("table-win-one-outside-the-band", 19744, ("at-least-beta",), "retried for beta alone")
    yield one("table-win-at-the-edge", 19745, ("at-least-beta", "tablebase-band"), "always above beta")
    yield one("table-win-at-ply-2", 19998, ("at-least-beta", "tablebase-band"), "the greatest table win at ply 2")
    reaches = dict(history=("g1h1", "a2a3", "h2h3", "b1c3"), leading=("g1h1", "a2a3", "h2h3", "b1c3"), beta=20)
    yield ask("dismissed-though-a-full-search-reaches-beta", **reaches,
              claim="b1c3 scores 0 at R - 2 and 24 at R - 1: the dismissal stands")
    for name, score, why, claim in (
            ("confirmed-at-beta", 20, "at-least-beta", "the full search reaches beta too and ends the question"),
            ("overturned-from-a-mate", -99745, "mate-band", "a full search can end a question the shorter one lost")):
        yield ask(name, **reaches, seeds=(("b1c3", 1, -score, "exact", 0),), retried={"b1c3": (why,)}, cuts="b1c3", free=("b1c3",),
                  answer="at least", claim=claim)
    yield ask("full-variation-stands", **reaches | dict(beta=25), seeds=(("b1c3", 1, -25, "exact", 0),), free=("b1c3",),
              retried={"b1c3": ("at-least-beta",)}, variation=("b1c3", "b8a6", "h2h3"),
              mirror=dict(variation=("b8c6", "b1a3", "h7h6")),
              claim="b1c3 is best with 24, by the full attempt's replies. The shorter one had none to give")
    order = ("c6d6", "c6d5", "c6c5", "c6b6")
    yield Question("a-stalemate-is-dismissed", "", "k7/P7/2K5/8/5p1p/5P1P/8/7N w - - 0 1", beta=2000,
                   history=order, leading=order, free=("c6b6",),
                   claim="c6b6 stalemates. Its 0 is below beta, in no band and no table's, so there is one attempt")
    order = ("g1h1", "h2h3", "a2a3", "c3b5")
    yield ask("confirmed-by-play", FORKED, beta=300, history=order, leading=order, refused={}, cuts="c3b5",
              retried={"c3b5": ("at-least-beta",)}, answer="at least", claim="both attempts play, and both reach beta")
    yield Question("overturned-by-play", "", "2K5/1p6/1P6/B3k3/p7/Pp6/1P6/8 w - - 0 1", beta=356, remaining=4,
                   leading=("c8b7", "a5b4", "a5c3", "a5d2"), retried={move: ("at-least-beta",)
                                                                       for move in ("a5d2", "c8b8", "c8c7")},
                   mirror=dict(leading=("c1b2", "c1d2", "c1b1", "c1c2"), refused={"a4c6": "gives-check"},
                               retried={move: ("at-least-beta",) for move in ("c1c2", "a4b5", "a4d7")}),
                   claim="evaluation-below-beta of ../iteration-18/cutoff.tsv, whose answer stands in the real order. "
                         "Below a5b4, mirrored a4b5, only a king and pawns answer, so e5e4, mirrored e4e5, is searched "
                         "in full")


LATER = ("g1f1", "b1a3", "b1c3", "b1d2", "g1f2", "g1g2", "a2a4", "h2h4")


def memory():
    """What the table answers for each attempt."""
    yield ask("warm-from-one-depth-sooner", before=((2, 400),), free=LATER,
              claim="R = 2 wrote every reply at 1, so the table answers every shorter attempt and none plays a move")
    yield ask("warm-from-a-shorter-attempt", before=((3, 400),), table_move="g1h1",
              free=("g1f1", "g1f2", "g1g2", "a2a4", "h2h4"),
              mirror=dict(free=("g8f8", "g8f7", "g8g7", "h7h5", "b8a6", "b8c6", "b8d7")),
              claim="an attempt wrote its reply at R - 2, and the next question at R reads it there. The first question "
                    "has no history, so legal order gave other moves its first three places and wrote them at R - 1. "
                    "Its own score is taken away, or it would answer the second")
    yield ask("deeper-entry", seeds=(("g1f1", 2, -500, "exact", 0),),
              claim="an entry at R - 1 answers no shorter attempt, though its score is above beta")
    repeated = ("b1c3", "g8h8", "c3b1", "h8g8", "b1c3", "g8h8", "c3b1")
    order = ("a7a6", "a7a5", "h7h6", "h8g7")
    withheld = dict(history=order, leading=order, seeds=(("h8g7", 1, 99745, "exact", 0),))
    yield ask("mate-withheld-after-a-repeat", moves=repeated, drawn=("h8g8",), **withheld,
              claim="D204 withholds the remembered mate, so the shorter attempt plays and is dismissed")
    yield ask("mate-read-without-a-repeat", start="1n5k/p6p/8/8/8/8/P6P/1N4K1 b - - 7 4", **withheld, free=("h8g7",),
              retried={"h8g7": ("mate-band",)}, claim="the same position, clock and entry with nothing repeated")
    order = ("c1b1", "c1d1", "c1a1", "h2h3", "f2f3")
    yield Question("full-attempt-reads-the-shorter-one-s-move", "", "6k1/1b6/8/6q1/8/8/5PPP/2R3K1 w - - 0 1", beta=-2500,
                   history=order, leading=order, null="fails", cuts="f2f3", answer="at least",
                   retried={"h2h3": ("mate-band",), "f2f3": ("at-least-beta",)},
                   claim="after h2h3 the shorter attempt leaves g5g2, mate, in the table, and the full one plays it first")
    # One path for both attempts. D204 withholds a remembered mate once a position repeats, so the replies
    # after g1f1 say how often each attempt holds the position it searches.
    mate = dict(retried={"g1f1": ("at-least-beta",)}, free=("g1f1",))
    known = ("g1f1", 1, -400, "exact", 0)
    yield ask("full-attempt-holds-the-reply-once", seeds=(known, ("g1f1 g8h8", 1, 99745, "exact", 0)),
              reply_history=("g8h8",), **mate,
              claim="nothing repeats, so the full attempt reads the mate after g8h8 and needs another reply")
    yield ask("shorter-attempt-holds-the-reply-once", remaining=4, seeds=(("g1f1 g8h8", 1, 99745, "exact", 0),),
              reply_history=("g8h8",), claim="the same in a shorter attempt")
    again = dict(start="1n4k1/p6p/8/8/8/8/P4K1P/1N6 w - - 0 1", moves=("f2f1", "g8h8", "f1g1", "h8g8"),
                 reply_history=("g8g7",))
    yield ask("full-attempt-holds-the-reply", **again, seeds=(known, ("g1f1 g8g7", 1, 99745, "exact", 0)), **mate,
              claim="g1f1 repeats a position of the game, so the full attempt plays on after g8g7, its first reply")
    yield ask("shorter-attempt-holds-the-reply", **again, remaining=4, seeds=(("g1f1 g8g7", 1, 99745, "exact", 0),),
              claim="the same in a shorter attempt")


COUNTED = "1n4k1/p6p/8/8/8/8/P6P/1N4K1 w - - 10 20"
SHORT = tuple((move, 2 if move == "g1h1" else 1, 50, "exact", 0)
              for move in ("g1h1", "b1a3", "b1c3", "b1d2", "g1f2", "g1g2"))
SHORT_FREE = ("b1a3", "b1c3", "b1d2", "g1f2", "g1g2")


def lengths():
    """D200: the most plies before the first pawn move or capture, over both
    attempts, every other move and a failed null move."""
    base = Question("", "", COUNTED, leading=FIRST, history=FIRST, reply_history=("b8c6",))
    retried = {"g1f1": ("at-least-beta",)}
    yield ask("shorter-attempt-is-longer", base, seeds=(*SHORT, ("g1f1", 1, -400, "exact", 9)), retried=retried,
              free=("g1f1", *SHORT_FREE), length=10, claim="9 plies in the shorter attempt, and the move")
    yield ask("full-attempt-is-longer", base, seeds=(*SHORT, ("g1f1", 1, -400, "exact", 0)), retried=retried,
              free=("g1f1", *SHORT_FREE), length=3, claim="2 plies in the full attempt, and the move, once")
    yield ask("another-move-is-longer", base,
              seeds=(("g1h1", 2, 50, "exact", 20), *SHORT[1:], ("g1f1", 1, -400, "exact", 9)), retried=retried,
              free=("g1f1", *SHORT_FREE), length=21, claim="20 plies after g1h1, and the move")
    yield ask("dismissed-attempt-counts", base, seeds=(*SHORT, ("g1f1", 1, 50, "exact", 9)),
              free=("g1f1", *SHORT_FREE), length=10, claim="a dismissed attempt is the move's length")
    order = ("g1h1", "a2a3", "h2h3", "a2a4")
    yield ask("pawn-move-resets", base, history=order, leading=order,
              seeds=(*SHORT, ("g1f1", 1, 50, "exact", 0), ("a2a4", 1, -400, "exact", 9)),
              retried={"a2a4": ("at-least-beta",)}, free=("a2a4", "g1f1", *SHORT_FREE), length=1,
              claim="a2a4 resets the count, so its 9 plies are not counted")
    order = ("g1h1", "b1a3", "b1c3", "b1d2")
    yield Question("failed-null-move-is-longer", "", THREAT[:-3] + "10 20", history=order, leading=order, beta=100,
                   remaining=5, null="fails", length=2, free=("b1d2", "g1f1"),
                   retried={"a2a3": ("mate-band",), "a2a4": ("mate-band",)},
                   seeds=tuple((move, left, 50, "exact", 0) for move, left in (
                       ("g1h1", 4), ("b1a3", 4), ("b1c3", 4), ("b1d2", 3), ("g1f1", 3))),
                   claim="2 plies after the null move, which adds none, and 1 after every other move")


def draws():
    """A draw ends the play: it is charged once and no attempt is made."""
    yield ask("fifty-moves", start="1n4k1/p6p/8/8/8/8/P6P/1N4K1 w - - 99 80",
              drawn=("g1h1", "g1f1", "b1a3", "b1c3", "b1d2", "g1f2", "g1g2"),
              claim="a hundredth ply without a pawn move or capture")
    yield ask("one-before-fifty-moves", start="1n4k1/p6p/8/8/8/8/P6P/1N4K1 w - - 98 80",
              claim="one ply sooner every move is searched as usual, and a second one draws")
    order = ("a6a5", "h7h6", "h7h5", "h8g8")
    yield ask("second-occurrence", moves=("a2a3", "a7a6", "b1c3", "g8h8", "c3b1"), ply=5, history=order, leading=order,
              drawn=("h8g8",), claim="h8g8 returns to a position after the root")
    order = ("a7a6", "a7a5", "h7h6", "h8g8")
    yield ask("third-occurrence", moves=("b1c3", "g8h8", "c3b1", "h8g8", "b1c3", "g8h8", "c3b1"), history=order,
              leading=order, drawn=("h8g8",), claim="h8g8 returns to a position for the third time in the game")


GROUPS = {"eligibility": eligibility, "checks": checking, "crossed": crossed,
          "earlier returns": earlier_returns, "counting": counting,
          "attempts": attempts, "memory": memory, "lengths": lengths, "draws": draws}


def every():
    """Each question and the same with the colors exchanged."""
    for group, questions in GROUPS.items():
        for question in questions():
            question = replace(question, group=group)
            yield question
            yield mirrored(question)

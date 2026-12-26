"""Which commands of a UCI session fisher obeys, and on which position, told from
the session's own expected replies.

A session file shows a refusal: a command that is turned down is answered by one
`info string`, and the position before it stays. follow() works out which commands
are refused from their text and from whether a search is running or its move is
held. It then counts the refusals the file shows for the same lines, and stops
where the two differ. So neither a missed reply nor a missed rule can move a `go`
to another position unseen.
"""

from collections import Counter
import re

import chess

SPACES = " \t\n\r\f\x0b"
REPLY = re.compile(r"<\*? (.*)")


def decoded(text):
    """A sent line with its escapes: \\t, \\r, \\\\ and \\xHH, one letter for a byte."""
    return re.sub(r"\\(x[0-9a-fA-F]{2}|.)", lambda found: chr(int(found[1][1:], 16)) if found[1][0] == "x"
                  else {"t": "\t", "r": "\r", "\\": "\\"}[found[1]], text)


def words(text):
    """The words of a sent line. Vertical tab separates words, and nothing past
    ASCII does (the first letters of \\xc2\\xa0 are part of a word)."""
    return [word for word in re.split(f"[{SPACES}]+", text) if word]


def command(text):
    """The first command word of a line and what follows it. Unknown words before
    it are passed over. setoption, debug and register take the rest of the line."""
    found = words(text)
    for place, word in enumerate(found):
        if word in ("uci", "isready", "ucinewgame", "position", "go", "ponderhit", "stop", "quit", "setoption", "debug",
                    "register"):
            return word, found[place + 1:]
    return "", []


def overfull(board):
    """More pieces of a color than its promotions explain. Stockfish 19 refuses
    this and a `~` in the board, as ../uci/sessions/fen-boards/ cites it, and
    python-chess reads both."""
    for color in chess.COLORS:
        count = {kind: len(board.pieces(kind, color)) for kind in chess.PIECE_TYPES}
        extra = sum(max(count[kind] - had, 0) for kind, had in ((chess.QUEEN, 1), (chess.ROOK, 2), (chess.BISHOP, 2),
                                                               (chess.KNIGHT, 2)))
        if extra + count[chess.PAWN] > 8:
            return True
    return False


def position(arguments):
    """The board a position command asks for and its moves, or None where the
    text or a move is wrong. Six fields of a FEN are read, and two are enough."""
    source, rest = arguments[:1], arguments[1:]
    listed = rest.index("moves") if "moves" in rest else len(rest)
    fields, moves = rest[:listed], [move.lower() for move in rest[listed + 1:]]
    if source == ["startpos"] and not fields:
        fields = chess.STARTING_FEN.split()
    elif source != ["fen"] or len(fields) < 2:
        return None
    given = fields[:6] + ["-", "-", "0", "1"][len(fields[:6]) - 2:]
    try:
        board = chess.Board(" ".join(given))
        if not board.is_valid() or "~" in given[0] or overfull(board):
            return None
        for move in moves:
            # python-chess would also take the king to its own rook for castling.
            board.push(next(each for each in board.legal_moves if each.uci() == move))
    except (ValueError, StopIteration):
        return None
    return board, tuple(moves)


def blocks(text):
    """Sent lines with the replies that follow them, as the file has them:
    [(line number, text), ...] and [reply, ...]."""
    sent, replies = [], []
    for number, line in enumerate(text.splitlines(), 1):
        reply, order = REPLY.fullmatch(line), re.match(r">(?:CR)? (.*)", line)
        if order:
            if replies:
                yield sent, replies
                sent, replies = [], []
            sent.append((number, decoded(order[1])))
        elif reply:
            replies.append(reply[1])
    yield sent, replies


def told(replies):
    """How many refusals of each kind the replies hold: a position or a go while a
    search runs or its move is held, and a position whose text is wrong. Option
    and table messages are left out."""
    counted = Counter()
    for reply in replies:
        found = re.fullmatch(r"info string (?:\{message:?(.*)\}|(.*))", reply)
        if found:
            text = found[1] if found[1] is not None else found[2]
            if text in ("position rejected: waiting for stop", "go rejected: waiting for stop"):
                counted[text.split()[0], "busy"] += 1
            elif not text.startswith(("setoption", "Found", "MultiPV", "Ponder")):
                counted["position", "text"] += 1
    return counted


def follow(text):
    """Every position and go command in order: (line number, kind, what follows
    it, why it is refused or "", the board and the moves in place after it)."""
    board, moves = chess.Board(), ()
    running, unread = False, 0  # A search the next command would meet, and bestmoves still to come.
    for sent, replies in blocks(text):
        refused = Counter()
        for number, line in sent:
            kind, rest = command(line)
            if kind == "stop":
                running = False
            if kind not in ("position", "go"):
                continue
            asked = position(rest) if kind == "position" else True
            why = "busy" if running else "text" if asked is None else ""
            if why:
                refused[kind, why] += 1
            elif kind == "position":
                board, moves = asked
            else:
                running, unread = True, unread + 1
            yield number, kind, rest, why, board, moves
        if refused != told(replies):
            raise ValueError(f"lines {sent[0][0]} to {sent[-1][0]}: the rules refuse {dict(refused)}, "
                             f"and the replies {dict(told(replies))}")
        for reply in replies:
            if reply.startswith("bestmove"):
                unread -= 1
                running = running and unread > 0
    if unread:
        raise ValueError(f"{unread} searches never answer")

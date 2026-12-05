"""Restage the literal searched values of UCI sessions under an evaluation.

Written by fisher-b2e.3 on 2026-12-05, by an author who implements none of
fisher-b2e.4 (fisher-r6y D162, D168), to restage the sessions of
expectations/uci/ for a search that evaluates by PeSTO's tables. It replaces
../past-the-horizon/sessions.py for that work: four reviews of fisher-b2e.2
found values that driver wrote without establishing them, and this script is
built so that it cannot. Usage, from the repository root, with python-chess
1.11.2 and Python 3.9.6:

    python3 -I expectations/piece-square-tables/restage.py --evaluation=tables <session.uci>...
    python3 -I expectations/piece-square-tables/restage.py --evaluation=tables --write=<dir> <session.uci>...
    python3 -I expectations/piece-square-tables/restage.py --evaluation=material <session.uci>...

--evaluation is required and is exactly --evaluation=material or
--evaluation=tables. Every session is read in full before anything is
written. A session is either ACCEPTED, and every searched value in it is
derived below, or REFUSED with the line and the reason, and nothing of it is
written. With --write=<dir>, each accepted session whose records change is
written to <dir> at its path relative to expectations/uci/ (README,
"Restaged sessions"). The exit status is 1 if any session was refused, so a
refusal cannot pass unseen. --evaluation=material is the confidence check:
on an accepted session it must reproduce every record as committed.

What it accepts (anything else refuses the whole session):

- Lines: blank lines, comments (#), `> ` sends, `< ` replies, `! eof`,
  `! exit`, `! fail`. A repeated record (`<* `), `>CR`, and a send whose
  decoded text holds anything but printable ASCII words separated by single
  spaces are refused: the runner splits such sends in ways this script does
  not follow.
- Commands: `uci`, `isready`, `ucinewgame`, `quit`, `setoption name MultiPV
  value N`, `setoption name Hash value N`, `setoption name Ponder value
  true|false`, `position startpos [moves ...]`, `position fen <six fields>
  [moves ...]` and `go` or `go depth N`. A command the engine would reject,
  or any other command (`go infinite`, `go nodes`, `go ponder`, `stop`,
  `ponderhit`, Syzygy options, unknown words), refuses the session.
- Positions: the castling field is `-` or letters of KQkq in that order; the
  six fields are what python-chess 1.11.2 reads, is_valid, with no more
  pieces than promotions allow; the word `moves` exactly, each move in
  lowercase UCI and legal. A session with any `info string` reply is refused,
  because such a reply is how fisher rejects a command, so the position that
  a later search starts from is not certain (requirements 2 and 4 of the
  fisher-b2e.2 comments on fisher-b2e.3). `ucinewgame` keeps a position set
  up without moves; after moves it leaves the position unknown until the
  next `position`, and a `go` from an unknown position is refused.
- Searches: after a `go`, no send until its `bestmove` reply. The replies of
  a `go depth N` (bare `go` is depth 4, D28) are exactly, in order, for each
  depth from 1 to N, one full-spelling searched info record for each
  variation 1 to min(MultiPV, legal moves), then one `bestmove`. A root with
  no legal move answers `info depth 0 score mate 0` or `cp 0`, then
  `bestmove 0000`. Any other shape, any reply after the `bestmove`, or a
  searched record outside a search, is refused (requirements 5 and 6).
- Searched records: `info depth D [seldepth {seldepth}] multipv K score S
  nodes N nps {nps} time {time} pv P`. A literal seldepth, nps or time, a
  tbhits field, or a repeated record is refused (requirements 1 and 6).

How each value is derived, with the draws by rule of D119 and the second
occurrence after the root of D121, the horizon looked past (D141, D142),
and the evaluation chosen, by the rules of ../searchmoves/reference.py
(whose evaluation, draws by rule and capture group this script imports):

- Every root move's exact score, by a negamax with cutoffs written here
  (`value`), searched from that root move with a full window. Cutoffs change
  how many positions are visited, not the value returned inside the window.
  `--self-test` compares it with reference.py's search without cutoffs,
  score and variations, on positions of every session it accepts.
- A score: the K-th best root score. Always literal; a `{score}` stays.
- A principal variation stays literal only where one root move holds the
  K-th place (no other root move has its score) and exactly one variation
  reaches its score; otherwise it reads `{pv}`. A `{pv}` stays.
- A node total stays literal only where the reference settles it alone:
  at depth 1, or at depth 2 below a root with one legal move, and only where
  no position at the horizon of any depth up to the record's has a capture,
  a promotion to a queen, a check or no legal move (D145); then it is the
  count of the search without cutoffs since the `go`, which the committed
  literal must equal. Otherwise it reads `{nodes}` (requirement 3: under the
  tables, the count past the first reply depends on the order of cutoffs).
- `bestmove M` at the last depth of the `go` (requirement 5): literal where
  one root move has the best score, otherwise `{legal}`. A literal `ponder
  P` stays only where every variation of M has the second move P; otherwise
  the record reads `bestmove M` and the runner takes the ponder move from
  the search's own line.

Comments are not rewritten. A comment that mentions a value that changed is
listed as PROSE so that it can be rewritten by hand (the fifth item of the
fisher-b2e.2 comments).
"""

import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
USAGE = ("usage: restage.py --evaluation=material|tables [--write=<dir>] [--sessions=<dir>] [--self-test] "
         "<session.uci>...")


def arguments(argv):
    evaluation = None
    write = None
    sessions = HERE.parent / "uci"  # --write keeps each session's path relative to it
    self_test = False
    paths = []
    for argument in argv:
        if argument.startswith("--evaluation"):
            name, _, value = argument.partition("=")
            if name != "--evaluation" or value not in ("material", "tables"):
                raise SystemExit(f"{argument!r}: use --evaluation=material or --evaluation=tables")
            if evaluation is not None and evaluation != value:
                raise SystemExit("--evaluation given twice with different values")
            evaluation = value
        elif argument.startswith("--write="):
            write = argument[len("--write="):]
            if not write:
                raise SystemExit(USAGE)
        elif argument.startswith("--sessions="):
            sessions = Path(argument[len("--sessions="):])
        elif argument == "--self-test":
            self_test = True
        elif argument.startswith("--"):
            raise SystemExit(f"{argument!r}: {USAGE}")
        else:
            paths.append(argument)
    if evaluation is None:
        raise SystemExit(f"--evaluation is required. {USAGE}")
    if not paths:
        raise SystemExit(USAGE)
    return evaluation, write, sessions, self_test, paths


# Imported (by the tests), nothing is read from the command line.
EVALUATION, WRITE, SESSIONS, SELF_TEST, PATHS = (
    arguments(sys.argv[1:]) if __name__ == "__main__" else (None, None, None, False, []))

sys.path.insert(0, str(HERE.parent / "searchmoves"))
import chess  # noqa: E402
import reference as R  # noqa: E402

INFINITY = 10 * R.MATE
BY_RULE = R.drawn_by_rule  # D119, kept before --self-test hands reference.py this script's draws
DEFAULT_DEPTH = 4  # D28: a go without a limit searches to depth 4.


def use_evaluation(name):
    R.EVALUATION = name
    _EVALUATED.clear()


_EVALUATED = {}


def evaluation(board):
    """reference.py's evaluation, remembered by the pieces and the side to move."""
    key = (board.pawns, board.knights, board.bishops, board.rooks, board.queens, board.kings,
           board.occupied_co[chess.WHITE], board.turn)
    score = _EVALUATED.get(key)
    if score is None:
        score = R.evaluation(board)
        _EVALUATED[key] = score
    return score


class Rules:
    """D119 everywhere below the root, and D121: a second occurrence counts
    when the earlier one lies after the root (../past-the-horizon/
    second-occurrence.py has the same test)."""

    def __init__(self, root_length):
        self.root_length = root_length

    def drawn(self, board):
        if BY_RULE(board):
            return True
        after = len(board.move_stack) - self.root_length
        # A position recurs at least four plies later, all of them reversible,
        # and the earlier one must lie at ply 1 or later: so after >= 5 and a
        # halfmove clock of at least 4. Below that the test below is False.
        if after < 5 or board.halfmove_clock < 4:
            return False
        return board.copy(stack=after - 1).is_repetition(2)


def mate_against(ply):
    return -(R.MATE - ply)


def ordered(board, moves):
    """Captures first, for speed only: the value inside the window does not
    depend on the order of moves."""
    return sorted(moves, key=lambda m: 0 if R.in_capture_group(board, m) else 1)


def quiescence(board, rules, ply, alpha, beta):
    """D141, D142 with cutoffs: stand pat on the evaluation unless in check;
    the capture group, or every move in check; a draw by rule scores 0."""
    moves = list(board.legal_moves)
    if not moves:
        return mate_against(ply) if board.is_check() else 0
    if board.is_check():
        best = -INFINITY
    else:
        best = evaluation(board)
        if best >= beta:
            return best
        moves = [m for m in moves if R.in_capture_group(board, m)]
    for move in ordered(board, moves):
        board.push(move)
        if rules.drawn(board):
            score = 0
        else:
            score = -quiescence(board, rules, ply + 1, -beta, -max(alpha, best))
        board.pop()
        if score > best:
            best = score
            if best >= beta:
                return best
    return best


def value(board, rules, remaining, ply, alpha, beta):
    """reference.py's negamax with cutoffs (fail-soft): the exact value when
    it lies strictly inside (alpha, beta), otherwise a bound on the right
    side of the window."""
    if ply > 0 and rules.drawn(board):
        return 0
    if remaining == 0:
        return quiescence(board, rules, ply, alpha, beta)
    moves = list(board.legal_moves)
    if not moves:
        return mate_against(ply) if board.is_check() else 0
    best = -INFINITY
    for move in ordered(board, moves):
        board.push(move)
        score = -value(board, rules, remaining - 1, ply + 1, -beta, -max(alpha, best))
        board.pop()
        if score > best:
            best = score
            if best >= beta:
                return best
    return best


def exactly(board, rules, remaining, ply, target):
    """Whether the exact value is target: the window (target - 1, target + 1)
    holds only target, and inside the window the value is exact."""
    return value(board, rules, remaining, ply, target - 1, target + 1) == target


def lines(board, rules, remaining, ply, target, cap):
    """Every variation that reaches target, in legal order, at most cap, as
    reference.py collects them: a draw or a position with no legal move ends
    the line; past the horizon standing pat keeps a tie with every capture."""
    if ply > 0 and rules.drawn(board):
        return [[]]
    moves = list(board.legal_moves)
    if not moves:
        return [[]]
    if remaining == 0:
        if not board.is_check():
            if evaluation(board) == target:
                return [[]]
            moves = [m for m in moves if R.in_capture_group(board, m)]
    found = []
    for move in moves:
        board.push(move)
        if remaining == 0:
            if rules.drawn(board):
                reaches = target == 0
                below = [[]] if reaches else []
            else:
                reaches = -quiescence(board, rules, ply + 1, -target - 1, -target + 1) == target
                below = lines(board, rules, 0, ply + 1, -target, cap - len(found)) if reaches else []
        else:
            reaches = -value(board, rules, remaining - 1, ply + 1, -target - 1, -target + 1) == target
            below = lines(board, rules, remaining - 1, ply + 1, -target, cap - len(found)) if reaches else []
        board.pop()
        found.extend([move] + line for line in below)
        if len(found) >= cap:
            return found[:cap]
    return found


class RootMove:
    def __init__(self, move, score, variations):
        self.move = move
        self.score = score
        self.variations = variations  # at most CAP, each starting with move


CAP = 4  # reference.py's PV_CAP
PONDER_CAP = 64  # more variations than this leave a ponder move unsettled


def root_moves(board, depth):
    """Every root move, in legal order, with its exact score and the
    variations that reach it (at most CAP)."""
    rules = Rules(len(board.move_stack))
    result = []
    for move in board.legal_moves:
        board.push(move)
        score = -value(board, rules, depth - 1, 1, -INFINITY, INFINITY)
        variations = [[move] + line for line in lines(board, rules, depth - 1, 1, -score, CAP)]
        board.pop()
        result.append(RootMove(move, score, variations))
    return result


def best_first(moves):
    return sorted(moves, key=lambda root: -root.score)  # stable: ties keep legal order


def node_count(board, rules, remaining, ply):
    """The nodes of reference.py's search without cutoffs (rule 7, D144)."""
    if ply > 0 and rules.drawn(board):
        return 0
    if remaining == 0:
        return quiescence_count(board, rules)
    total = 0
    for move in board.legal_moves:
        board.push(move)
        total += 1 + node_count(board, rules, remaining - 1, ply + 1)
        board.pop()
    return total


def quiescence_count(board, rules):
    moves = list(board.legal_moves)
    if not board.is_check():
        moves = [m for m in moves if R.in_capture_group(board, m)]
    total = 0
    for move in moves:
        board.push(move)
        total += 1 + (0 if rules.drawn(board) else quiescence_count(board, rules))
        board.pop()
    return total


def horizon_quiet(board, rules, depth):
    """D145: no position at the horizon (not drawn) is in check, has no legal
    move, or has a move of the capture group, in the tree of every move."""

    def visit(remaining, ply):
        if ply > 0 and rules.drawn(board):
            return True
        moves = list(board.legal_moves)
        if remaining == 0:
            if board.is_check() or not moves:
                return False
            return not any(R.in_capture_group(board, m) for m in moves)
        for move in moves:
            board.push(move)
            quiet = visit(remaining - 1, ply + 1)
            board.pop()
            if not quiet:
                return False
        return True

    return visit(depth, 0)


# ---------------------------------------------------------------------------
# Reading a session.


class Refused(Exception):
    def __init__(self, number, reason):
        super().__init__(f"line {number}: {reason}")
        self.number = number
        self.reason = reason


INFO = re.compile(
    r"^< info depth (?P<depth>[1-9][0-9]*)(?: seldepth (?P<seldepth>\S+))? multipv (?P<multipv>[1-9][0-9]*) "
    r"score (?P<score>cp (?:0|-?[1-9][0-9]*)|mate -?[1-9][0-9]*|\{score\}) "
    r"nodes (?P<nodes>0|[1-9][0-9]*|\{nodes\}) nps (?P<nps>\S+) time (?P<time>\S+) "
    r"pv (?P<pv>\{pv\}|[a-h][1-8][a-h][1-8][qrbn]?(?: [a-h][1-8][a-h][1-8][qrbn]?)*)$"
)
TERMINAL = re.compile(r"^< info depth 0 score (?:mate 0|cp 0)$")
BEST = re.compile(r"^< bestmove (?P<move>\{legal\}|0000|[a-h][1-8][a-h][1-8][qrbn]?)(?: ponder (?P<ponder>[a-h][1-8][a-h][1-8][qrbn]?))?$")
QUIET_REPLY = re.compile(r"^< (?:uciok|readyok|id name fisher \{version\}|id author .+|option name .+)$")
WORD = re.compile(r"^[\x21-\x7e]+$")
MOVE = re.compile(r"^[a-h][1-8][a-h][1-8][qrbn]?$")


def excess_material(board):
    """fisher-qy2: more pieces than promotions could give."""
    for color in (chess.WHITE, chess.BLACK):
        pawns = len(board.pieces(chess.PAWN, color))
        extra = sum(max(0, len(board.pieces(kind, color)) - n) for kind, n in
                    ((chess.QUEEN, 1), (chess.ROOK, 2), (chess.BISHOP, 2), (chess.KNIGHT, 2)))
        if pawns > 8 or pawns + extra > 8:
            return True
    return False


def set_position(words, number):
    """The position of an accepted `position` command, or Refused."""
    if words[:1] == ["startpos"]:
        board = chess.Board()
        rest = words[1:]
    elif words[:1] == ["fen"]:
        fields = words[1:7]
        rest = words[7:]
        if len(fields) < 6 or "moves" in fields:
            raise Refused(number, "a FEN of fewer than six fields")
        if fields[2] != "-" and not re.fullmatch(r"K?Q?k?q?", fields[2]):
            raise Refused(number, f"castling field {fields[2]!r} is not - or KQkq letters")
        try:
            board = chess.Board(" ".join(fields))
        except ValueError as error:
            raise Refused(number, f"python-chess rejects the FEN: {error}")
        if not board.is_valid() or excess_material(board):
            raise Refused(number, "a position fisher rejects")
        if board.fen() != " ".join(fields):
            raise Refused(number, f"python-chess reads the FEN as {board.fen()!r}")
    else:
        raise Refused(number, "position without startpos or fen")
    if rest:
        if rest[0] != "moves":
            raise Refused(number, f"{rest[0]!r} where the exact word moves stands")
        for text in rest[1:]:
            if not MOVE.match(text):
                raise Refused(number, f"move {text!r} is not lowercase UCI")
            move = chess.Move.from_uci(text)
            if move not in board.legal_moves:
                raise Refused(number, f"move {text} is illegal")
            board.push(move)
    return board


class Search:
    def __init__(self, number, board, depth, multipv):
        self.number = number
        self.board = board
        self.depth = depth
        self.multipv = multipv
        self.records = []  # (line number, match or "terminal", kind)
        self.best = None  # (line number, match)


def read(path):
    """Every search of the session, or Refused."""
    text = Path(path).read_text(encoding="utf-8")
    if text.endswith("\n"):
        text = text[:-1]
    board = chess.Board()
    multipv = 1
    searches = []
    search = None  # the search whose replies are being read
    ended = False
    for number, raw in enumerate(text.split("\n"), 1):
        if raw == "" or raw.startswith("#"):
            continue
        if ended:
            raise Refused(number, "a record after the end of the session")
        if raw.startswith("<*"):
            raise Refused(number, "a repeated record")
        if raw.startswith(">CR"):
            raise Refused(number, "a send ended by CR")
        if raw.startswith("> "):
            if search is not None:
                raise Refused(number, "a command sent while a search runs")
            command = raw[2:]
            if "\\" in command or not command or command != command.strip() or "  " in command:
                raise Refused(number, f"a send this script does not split: {command!r}")
            words = command.split(" ")
            if not all(WORD.match(w) for w in words):
                raise Refused(number, f"a send with bytes other than printable ASCII: {command!r}")
            verb = words[0]
            if verb in ("uci", "isready", "quit") and len(words) == 1:
                continue
            if verb == "ucinewgame" and len(words) == 1:
                # Sent while idle it keeps the position (the runner retains
                # it). Whether it keeps the earlier positions is not read
                # here, so a position reached by moves becomes unknown.
                if board is not None and board.move_stack:
                    board = None
                continue
            if verb == "setoption":
                if len(words) == 5 and words[1] == "name" and words[3] == "value":
                    if words[2] == "MultiPV" and re.fullmatch(r"[1-9][0-9]*", words[4]) and int(words[4]) <= 500:
                        multipv = int(words[4])
                        continue
                    if words[2] == "Hash" and re.fullmatch(r"[1-9][0-9]*", words[4]):
                        continue
                    if words[2] == "Ponder" and words[4] in ("true", "false"):
                        continue
                raise Refused(number, f"setoption this script does not follow: {command!r}")
            if verb == "position":
                board = set_position(words[1:], number)
                continue
            if verb == "go":
                if len(words) == 1:
                    depth = DEFAULT_DEPTH
                elif len(words) == 3 and words[1] == "depth" and re.fullmatch(r"[1-9][0-9]?", words[2]):
                    depth = int(words[2])
                else:
                    raise Refused(number, f"a go other than go or go depth N: {command!r}")
                if board is None:
                    raise Refused(number, "a go from a position ucinewgame left unknown")
                search = Search(number, board.copy(stack=True), depth, multipv)
                searches.append(search)
                continue
            raise Refused(number, f"a command this script does not follow: {command!r}")
        if raw.startswith("< "):
            if raw.startswith("< info string"):
                raise Refused(number, "an info string reply: the engine may have rejected a command")
            info = INFO.match(raw)
            if info:
                if search is None:
                    raise Refused(number, "a searched record outside a search")
                for field in ("nps", "time"):
                    if info.group(field) != "{" + field + "}":
                        raise Refused(number, f"a literal {field}")
                if info.group("seldepth") not in (None, "{seldepth}"):
                    raise Refused(number, "a literal seldepth")
                search.records.append((number, info))
                continue
            if TERMINAL.match(raw):
                if search is None:
                    raise Refused(number, "a depth-0 record outside a search")
                search.records.append((number, "terminal"))
                continue
            best = BEST.match(raw)
            if best:
                if search is None:
                    raise Refused(number, "a bestmove outside a search")
                search.best = (number, best)
                search = None
                continue
            if QUIET_REPLY.match(raw):
                if search is not None:
                    raise Refused(number, "a reply inside a search")
                continue
            raise Refused(number, f"a reply this script does not read: {raw!r}")
        if raw in ("! eof", "! exit", "! fail"):
            if search is not None:
                raise Refused(number, "the session ends while a search runs")
            if raw != "! eof":
                ended = True
            continue
        raise Refused(number, f"a record this script does not read: {raw!r}")
    if search is not None:
        raise Refused(search.number, "a search without bestmove")
    for search in searches:
        check_shape(search)
    return searches


def check_shape(search):
    legal = list(search.board.legal_moves)
    if not legal:
        if [kind for _, kind in search.records] != ["terminal"] or search.best[1].group("move") != "0000" \
                or search.best[1].group("ponder"):
            raise Refused(search.number, "a root with no legal move needs depth 0 and bestmove 0000")
        return
    width = min(search.multipv, len(legal))
    expected = [(d, k) for d in range(1, search.depth + 1) for k in range(1, width + 1)]
    found = []
    for number, info in search.records:
        if info == "terminal":
            raise Refused(number, "a depth-0 record at a root with legal moves")
        found.append((int(info.group("depth")), int(info.group("multipv"))))
    if found != expected:
        raise Refused(search.number, f"the go's records are depth, multipv {found}, not {expected}")
    if search.best[1].group("move") == "0000":
        raise Refused(search.best[0], "bestmove 0000 at a root with legal moves")


# ---------------------------------------------------------------------------
# Deriving the values.


class Change:
    def __init__(self, number, old, new, reasons):
        self.number = number
        self.old = old
        self.new = new
        self.reasons = reasons


def restage(search, changes, mentions):
    board = search.board
    if not list(board.legal_moves):
        return
    rules = Rules(len(board.move_stack))
    single = board.legal_moves.count() == 1
    by_depth = {}

    def at(depth):
        if depth not in by_depth:
            by_depth[depth] = best_first(root_moves(board, depth))
        return by_depth[depth]

    for number, info in search.records:
        depth = int(info.group("depth"))
        k = int(info.group("multipv"))
        ranked = at(depth)
        place = ranked[k - 1]
        tied = [root for root in ranked if root.score == place.score]
        line = info.group(0)
        reasons = []
        old_score = info.group("score")
        if old_score != "{score}":
            new_score = R.uci_score(place.score)
            if new_score != old_score:
                line = line.replace(f" score {old_score} ", f" score {new_score} ", 1)
                reasons.append(f"score {old_score} -> {new_score}")
                mentions.add(old_score)
        old_pv = info.group("pv")
        if old_pv != "{pv}":
            unique = len(tied) == 1 and len(place.variations) == 1
            new_pv = " ".join(m.uci() for m in place.variations[0]) if unique else "{pv}"
            if new_pv != old_pv:
                line = line[: line.rindex(" pv ")] + " pv " + new_pv
                why = "" if unique else (" (tied root moves)" if len(tied) > 1 else " (several variations)")
                reasons.append(f"pv {old_pv} -> {new_pv}{why}")
                mentions.update(old_pv.split())
        old_nodes = info.group("nodes")
        if old_nodes != "{nodes}":
            settled = (depth == 1 or (depth == 2 and single)) and all(
                horizon_quiet(board, rules, d) for d in range(1, depth + 1))
            if settled:
                count = sum(node_count(board, rules, d, 0) for d in range(1, depth + 1))
                if str(count) != old_nodes:
                    raise Refused(number, f"literal nodes {old_nodes}, but the search without cutoffs counts {count}")
            else:
                line = line.replace(f" nodes {old_nodes} ", " nodes {nodes} ", 1)
                reasons.append(f"nodes {old_nodes} -> {{nodes}} (D145 or the order of cutoffs)")
        if reasons:
            changes.append(Change(number, info.group(0), line, reasons))

    number, best = search.best
    old = best.group(0)
    move, ponder = best.group("move"), best.group("ponder")
    if move == "{legal}":
        if ponder:
            raise Refused(number, "a literal ponder move after {legal}")
        return
    ranked = at(search.depth)
    top = [root for root in ranked if root.score == ranked[0].score]
    if len(top) == 1:
        new = f"< bestmove {top[0].move.uci()}"
        if ponder:
            seconds = second_moves(board, rules, search.depth, top[0])
            if seconds is not None and len(seconds) == 1:
                new += f" ponder {seconds[0].uci()}"
    else:
        new = "< bestmove {legal}"
    if new != old:
        changes.append(Change(number, old, new, [f"bestmove at depth {search.depth}: {old[2:]} -> {new[2:]}"]))
        mentions.add(move)
        if ponder:
            mentions.add(ponder)


def second_moves(board, rules, depth, root):
    """The second moves of every variation of the root move, or None if a
    variation has only one move or there are too many to list."""
    board.push(root.move)
    try:
        found = lines(board, rules, depth - 1, 1, -root.score, PONDER_CAP)
    finally:
        board.pop()
    if len(found) >= PONDER_CAP or any(not line for line in found):
        return None
    return sorted({line[0] for line in found}, key=lambda m: m.uci())


# ---------------------------------------------------------------------------
# The check of the search with cutoffs against reference.py's.


def self_test(board, depth):
    """Raises if any root move's score or variations differ from reference.py."""
    rules = Rules(len(board.move_stack))
    original = R.drawn_by_rule

    def drawn(position):
        return rules.drawn(position)

    R.drawn_by_rule = drawn
    R.PAST_THE_HORIZON = True
    try:
        expected, _ = R.root(board, depth, None)
    finally:
        R.drawn_by_rule = original
    mine = root_moves(board, depth)
    for (score, move, variations), root in zip(expected, mine):
        assert move == root.move
        if score != root.score or variations != root.variations:
            raise AssertionError(
                f"{board.fen()} after {[m.uci() for m in board.move_stack]} depth {depth} {move.uci()}: "
                f"reference.py {score} {[' '.join(m.uci() for m in v) for v in variations]}, "
                f"here {root.score} {[' '.join(m.uci() for m in v) for v in root.variations]}")


def main():
    use_evaluation(EVALUATION)
    refused = 0
    for path in PATHS:
        try:
            searches = read(path)
            changes = []
            mentions = set()
            for search in searches:
                restage(search, changes, mentions)
                if SELF_TEST and list(search.board.legal_moves):
                    # reference.py plays every move: depth 3 only where few
                    # pieces keep that within minutes (D152).
                    small = len(search.board.piece_map()) <= 12
                    self_test(search.board, min(search.depth, 3 if small else 2))
        except Refused as refusal:
            refused += 1
            print(f"REFUSED {path}: {refusal}")
            continue
        print(f"ACCEPTED {path}: {len(searches)} searches, {len(changes)} records change")
        for change in changes:
            print(f"  {change.number}: {'; '.join(change.reasons)}")
            print(f"      - {change.old}")
            print(f"      + {change.new}")
        lines_of = Path(path).read_text(encoding="utf-8").split("\n")
        for number, raw in enumerate(lines_of, 1):
            if raw.startswith("#") and changes:
                said = [m for m in sorted(mentions) if re.search(r"(?<![\w-])" + re.escape(m) + r"(?![\w])", raw)]
                if said:
                    print(f"  PROSE {number}: mentions {', '.join(said)}: {raw}")
        if WRITE and changes:
            for change in changes:
                assert lines_of[change.number - 1] == change.old
                lines_of[change.number - 1] = change.new
            relative = Path(path).resolve().relative_to(SESSIONS.resolve())
            target = Path(WRITE) / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("\n".join(lines_of), encoding="utf-8")
            print(f"  WROTE {target}")
    if refused:
        print(f"{refused} of {len(PATHS)} sessions refused; nothing of them written")
        sys.exit(1)


if __name__ == "__main__":
    main()
